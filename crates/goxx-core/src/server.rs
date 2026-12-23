//! Herní server: přijímá spojení, krokuje svět 60× za sekundu a rozesílá změny.
//! Stejný kód běží pro hru jednoho hráče (vlákno uvnitř klienta) i na dedikovaném serveru.

use crate::avatar::clean_name;
use crate::dm::{Dm, Id};
use crate::filter::{Filter, Record, Verdict};
use crate::net::{self, Beacon, C2S, LanInfo, MAX_C2S, Outbox, PROTOCOL, S2C, encode, read_msg, spawn_writer};
use crate::script::Host;
use crate::sound::{self, CHUNK};
pub use crate::world::Level;
use crate::world::{Arg, World};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 60.0;

pub struct ServerConfig {
    pub place: Dm,
    /// Klíč pro ukládání dat hráčů.
    pub place_id: String,
    /// 0 = libovolný volný port.
    pub port: u16,
    /// Přijímat hráče ze sítě (jinak jen tento počítač).
    pub lan: bool,
    pub max_players: usize,
    pub save_dir: Option<PathBuf>,
    pub host_name: String,
}

pub struct ServerHandle {
    pub port: u16,
    pub log: Receiver<(Level, String)>,
    pub players: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ServerHandle {
    pub fn is_running(&self) -> bool {
        self.join.as_ref().is_some_and(|j| !j.is_finished())
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

enum Event {
    Open(TcpStream, Outbox),
    Msg(C2S),
    Closed,
}

struct Client {
    stream: TcpStream,
    tx: Outbox,
    player: Option<Id>,
    opened: Instant,
    chat_budget: f32,
    dead: bool,
    /// Spojení ze stejného počítače, tedy ten, kdo server spustil.
    host: bool,
    last_report: Option<Instant>,
    /// Podle čeho se pozná při návratu: adresa, na stejném počítači jméno.
    ip: String,
    /// Kolikátý vložený zvuk se hráči právě posílá a kolik z něj už odešlo.
    clip: Option<(usize, usize)>,
}

/// Prohřešky v chatu podle adresy hráče; přežijí odpojení.
type Records = HashMap<String, Record>;

pub fn start(cfg: ServerConfig) -> Result<ServerHandle, String> {
    // Zvuk bez jasného původu smí slyšet jen ten, kdo hru staví.
    if let Some((name, why)) = sound::blocked(&cfg.place.sounds).filter(|_| cfg.lan) {
        return Err(format!("Hru nejde pustit do sítě kvůli zvuku „{name}“: {why}"));
    }
    let ip = if cfg.lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = TcpListener::bind((ip, cfg.port)).map_err(|e| format!("port {} nejde otevřít: {e}", cfg.port))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let players = Arc::new(AtomicU32::new(0));
    let (ltx, lrx) = channel();
    let (etx, erx) = channel();
    let s = stop.clone();
    std::thread::spawn(move || accept_loop(listener, etx, s));
    let (s, p) = (stop.clone(), players.clone());
    let join = std::thread::Builder::new()
        .name("goxx-server".into())
        .stack_size(8 << 20)
        .spawn(move || run(cfg, port, erx, ltx, s, p))
        .map_err(|e| e.to_string())?;
    Ok(ServerHandle { port, log: lrx, players, stop, join: Some(join) })
}

fn accept_loop(l: TcpListener, tx: Sender<(u64, Event)>, stop: Arc<AtomicBool>) {
    let mut next = 0u64;
    while !stop.load(Ordering::Relaxed) {
        let Ok((s, _)) = l.accept() else {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_nodelay(true);
        let (Ok(ws), Ok(mut rs)) = (s.try_clone(), s.try_clone()) else { continue };
        next += 1;
        let id = next;
        if tx.send((id, Event::Open(s, spawn_writer(ws, 512)))).is_err() {
            break;
        }
        let tx = tx.clone();
        std::thread::spawn(move || {
            let (mut window, mut count) = (Instant::now(), 0u32);
            while let Ok(m) = read_msg::<C2S>(&mut rs, MAX_C2S) {
                if window.elapsed() > Duration::from_secs(1) {
                    (window, count) = (Instant::now(), 0);
                }
                count += 1;
                // Záplava zpráv = odpojit.
                if count > 1000 || tx.send((id, Event::Msg(m))).is_err() {
                    break;
                }
            }
            let _ = tx.send((id, Event::Closed));
        });
    }
}

fn save_path(cfg: &ServerConfig) -> Option<PathBuf> {
    let safe: String = cfg.place_id.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
    Some(cfg.save_dir.as_ref()?.join(format!("{safe}.json")))
}

fn save_data(cfg: &ServerConfig, w: &World) {
    let Some(p) = save_path(cfg) else { return };
    if w.data.is_empty() {
        return;
    }
    let Ok(text) = serde_json::to_string_pretty(&w.data) else { return };
    let tmp = p.with_extension("tmp");
    let r = p.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, &p));
    if let Err(e) = r {
        eprintln!("uložení dat hráčů selhalo: {e}");
    }
}

/// Překlad hlášení do jazyka hráče, u kterého server běží. Samostatný server ho nenastavuje.
pub static TRANSLATE: std::sync::OnceLock<fn(&str) -> String> = std::sync::OnceLock::new();

/// Slova, která si hostitel přidal do filtru (soubor `filtr.txt` vedle uložených dat hráčů).
fn own_words(cfg: &ServerConfig) -> String {
    cfg.save_dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("filtr.txt")).ok()).unwrap_or_default()
}

/// Připíše hlášení do souboru vedle uložených dat hráčů.
fn save_report(cfg: &ServerConfig, line: &str) {
    use std::io::Write;
    let Some(dir) = &cfg.save_dir else { return };
    let path = dir.join("hlaseni.txt");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 2 << 20) {
        return;
    }
    let r = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(&path))
        .and_then(|mut f| writeln!(f, "{} {}: {line}", crate::math::local_now(" ", ":"), cfg.place_id));
    if let Err(e) = r {
        eprintln!("hlášení nejde uložit: {e}");
    }
}

fn run(
    mut cfg: ServerConfig,
    port: u16,
    events: Receiver<(u64, Event)>,
    log: Sender<(Level, String)>,
    stop: Arc<AtomicBool>,
    count: Arc<AtomicU32>,
) {
    let title = cfg.place.meta.title.clone();
    let w = Rc::new(RefCell::new(World::new(std::mem::take(&mut cfg.place))));
    if let Some(d) = save_path(&cfg).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()) {
        w.borrow_mut().data = d;
    }
    let host = match Host::new(w.clone()) {
        Ok(h) => h,
        Err(e) => {
            let _ = log.send((Level::Error, format!("skripty nejdou spustit: {e}")));
            return;
        }
    };
    w.borrow_mut().filter = Filter::new(&own_words(&cfg));
    let mut records = Records::new();
    let beacon = if cfg.lan { Beacon::open() } else { None };
    let mut clients: HashMap<u64, Client> = HashMap::new();
    let mut moved: HashSet<Id> = HashSet::new();
    let mut next = Instant::now();
    let mut tick = 0u64;
    let mut last_save = Instant::now();
    host.drain();

    while !stop.load(Ordering::Relaxed) {
        while let Ok((cid, e)) = events.try_recv() {
            handle(&w, &host, &mut clients, cid, e, &cfg, &title, &mut records);
        }
        host.pump(DT);
        w.borrow_mut().tick(DT);
        host.drain();
        moved.extend(w.borrow().phys.moved.iter().copied());

        for (p, why) in std::mem::take(&mut w.borrow_mut().kicks) {
            for c in clients.values_mut().filter(|c| c.player == Some(p)) {
                send(c, &Arc::new(encode(&S2C::Kick(why.clone()))));
                c.dead = true;
            }
        }
        tick += 1;
        if tick % 2 == 0 {
            w.borrow_mut().apply_changes();
            flush(&w, &mut clients);
            moved.extend(w.borrow_mut().script_moved.drain(..));
            let m = Arc::new(encode(&w.borrow().motion(&moved)));
            moved.clear();
            for c in clients.values_mut().filter(|c| c.player.is_some()) {
                send(c, &m);
            }
        }
        for c in clients.values_mut() {
            send_clips(c, &w.borrow().dm.sounds);
            c.chat_budget = (c.chat_budget + DT * 1.5).min(6.0);
            if c.player.is_none() && c.opened.elapsed() > Duration::from_secs(10) {
                c.dead = true;
            }
        }
        let gone: Vec<u64> = clients.iter().filter(|c| c.1.dead).map(|c| *c.0).collect();
        for g in gone {
            drop_client(&w, &host, &mut clients, g, &cfg);
        }
        count.store(w.borrow().players.len() as u32, Ordering::Relaxed);
        if let Some(b) = &beacon {
            if tick % 6 == 0 {
                let w = w.borrow();
                let mut room = 900usize;
                let names = w.players.keys().map(|p| w.dm.name(*p).to_string()).take_while(|n| {
                    let fits = room > n.len() + 3;
                    room = room.saturating_sub(n.len() + 3);
                    fits
                });
                b.poll(&LanInfo {
                    place: title.clone(),
                    host: cfg.host_name.clone(),
                    players: w.players.len() as u32,
                    max_players: cfg.max_players as u32,
                    port,
                    addr: String::new(),
                    names: names.collect(),
                });
            }
        }
        for l in std::mem::take(&mut w.borrow_mut().log) {
            let _ = log.send(l);
        }
        if last_save.elapsed() > Duration::from_secs(60) {
            last_save = Instant::now();
            save_data(&cfg, &w.borrow());
        }

        next += Duration::from_secs_f32(DT);
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > Duration::from_millis(250) {
            next = now;
        }
    }
    let ids: Vec<u64> = clients.keys().copied().collect();
    let bye = Arc::new(encode(&S2C::Kick("Server byl ukončen.".into())));
    for c in clients.values_mut() {
        send(c, &bye);
    }
    for id in ids {
        drop_client(&w, &host, &mut clients, id, &cfg);
    }
    save_data(&cfg, &w.borrow());
}

fn send(c: &mut Client, b: &Arc<Vec<u8>>) {
    // Plná fronta znamená, že klient nestíhá číst; odpojíme ho, ať nebrzdí ostatní.
    if !c.tx.send(b.clone()) {
        c.dead = true;
    }
}

/// Pošle další kousky vložených zvuků, ale jen tolik, aby na ně nečekaly zprávy hry.
fn send_clips(c: &mut Client, list: &[sound::Clip]) {
    while let Some((n, at)) = c.clip.filter(|_| !c.dead && c.tx.waiting() < 4 * CHUNK) {
        let Some(clip) = list.get(n) else { return };
        let end = (at + CHUNK).min(clip.data.len());
        if end > at {
            let part = clip.data[at..end].to_vec();
            send(c, &Arc::new(encode(&S2C::SoundData { n: n as u16, part })));
        }
        c.clip = Some(if end >= clip.data.len() { (n + 1, 0) } else { (n, end) });
    }
}

fn flush(w: &RefCell<World>, clients: &mut HashMap<u64, Client>) {
    for (to, m) in std::mem::take(&mut w.borrow_mut().out) {
        let b = Arc::new(encode(&m));
        for c in clients.values_mut() {
            if c.player.is_some() && (to.is_none() || to == c.player) {
                send(c, &b);
            }
        }
    }
}

fn drop_client(w: &RefCell<World>, host: &Host, clients: &mut HashMap<u64, Client>, id: u64, cfg: &ServerConfig) {
    let Some(c) = clients.remove(&id) else { return };
    if let Some(p) = c.player {
        let name = w.borrow().dm.name(p).to_string();
        {
            let mut w = w.borrow_mut();
            let ps = w.dm.service(crate::Class::Players);
            w.emit(ps, "PlayerRemoving", vec![Arg::Inst(p)]);
        }
        host.drain();
        let mut b = w.borrow_mut();
        b.remove_player(p);
        b.out.push((None, S2C::Chat { from: String::new(), text: format!("{name} odešel ze hry.") }));
        b.info(Level::Info, format!("{name} se odpojil"));
        save_data(cfg, &b);
    }
    // Zapisovač po uzavření fronty dopíše zbytek a spojení ukončí; čtení zavřeme hned.
    let _ = c.stream.shutdown(Shutdown::Read);
}

#[allow(clippy::too_many_arguments)]
fn handle(w: &RefCell<World>, host: &Host, clients: &mut HashMap<u64, Client>, cid: u64, e: Event, cfg: &ServerConfig, title: &str, records: &mut Records) {
    match e {
        Event::Open(stream, tx) => {
            if clients.len() < cfg.max_players + 8 {
                let ip = stream.peer_addr().ok().map(|a| a.ip());
                let host = ip.is_some_and(|a| a.is_loopback());
                let ip = ip.filter(|_| !host).map(|a| a.to_string()).unwrap_or_default();
                clients.insert(cid, Client { stream, tx, player: None, opened: Instant::now(), chat_budget: 5.0, dead: false, host, last_report: None, ip, clip: None });
            } else {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
        Event::Closed => drop_client(w, host, clients, cid, cfg),
        Event::Msg(m) => {
            let Some(player) = clients.get(&cid).map(|c| c.player) else { return };
            match (m, player) {
                (C2S::Hello { protocol, name, avatar }, None) => {
                    let full = w.borrow().players.len() >= cfg.max_players;
                    let refuse = if protocol != PROTOCOL {
                        Some("Server používá jinou verzi hry.")
                    } else if full {
                        Some("Server je plný.")
                    } else {
                        None
                    };
                    if let Some(r) = refuse {
                        let c = clients.get_mut(&cid).unwrap();
                        send(c, &Arc::new(encode(&S2C::Kick(r.into()))));
                        c.dead = true;
                        return;
                    }
                    w.borrow_mut().apply_changes();
                    flush(w, clients);
                    let c = clients.get_mut(&cid).unwrap();
                    let mut b = w.borrow_mut();
                    let name = clean_name(&name);
                    let polite = b.filter.name_ok(&name);
                    let id = b.add_player(if polite { &name } else { "Host" }, avatar.sanitized());
                    let name = b.dm.name(id).to_string();
                    if !polite {
                        b.out.push((Some(id), S2C::Notice(format!("Tvoje jméno filtr nepustil, v téhle hře jsi {name}."))));
                    }
                    send(c, &Arc::new(encode(&S2C::Welcome { player: id, place: title.into(), host: c.host })));
                    if !b.dm.sounds.is_empty() {
                        send(c, &Arc::new(encode(&S2C::Sounds(b.dm.sounds.iter().map(|c| c.info.clone()).collect()))));
                    }
                    send(c, &Arc::new(encode(&b.full_tree())));
                    for m in b.full_terrain() {
                        send(c, &Arc::new(encode(&m)));
                    }
                    c.player = Some(id);
                    b.out.push((None, S2C::Chat { from: String::new(), text: format!("{name} se připojil do hry.") }));
                    b.info(Level::Info, format!("{name} se připojil"));
                }
                (m, Some(p)) => {
                    let mut b = w.borrow_mut();
                    match m {
                        C2S::State { seq, pos, yaw, vel, state } => b.char_state(p, seq, pos, yaw, vel, state),
                        C2S::Click(id) => b.click(p, id),
                        C2S::Equip(t) => b.equip(p, t),
                        C2S::Activate(at) => b.activate(p, at),
                        C2S::Reset => {
                            if let Some(h) = b.humanoid(p) {
                                b.damage(h, f64::MAX);
                            }
                        }
                        C2S::Chat(t) => {
                            let c = clients.get_mut(&cid).unwrap();
                            let t: String = t.chars().filter(|c| !c.is_control()).take(200).collect();
                            if c.chat_budget >= 1.0 && !t.trim().is_empty() {
                                c.chat_budget -= 1.0;
                                let from = b.dm.name(p).to_string();
                                let rec = records.entry(if c.ip.is_empty() { from.clone() } else { c.ip.clone() }).or_default();
                                let now = Instant::now();
                                if let Some(s) = rec.muted(now) {
                                    b.out.push((Some(p), S2C::Notice(format!("Chat máš vypnutý ještě {s} s."))));
                                    return;
                                }
                                let (t, hits) = b.filter.clean(&t);
                                match rec.note(hits > 0, now) {
                                    Verdict::Ok => {}
                                    Verdict::Warn(n) => b.out.push((Some(p), S2C::Notice(format!("Mluv slušně, prosím. Varování, která zbývají: {n}")))),
                                    Verdict::Muted(m) => {
                                        b.out.push((Some(p), S2C::Notice(format!("Chat se ti vypnul na {m} min."))));
                                        b.info(Level::Info, format!("{from}: chat vypnutý na {m} min kvůli sprostým slovům"));
                                    }
                                }
                                b.emit(p, "Chatted", vec![Arg::Str(t.clone())]);
                                b.out.push((None, S2C::Chat { from, text: t }));
                            }
                        }
                        C2S::Friend { to, yes } => {
                            if to == p || !b.players.contains_key(&to) {
                                return;
                            }
                            // Souhlas je vzájemný: přátelství vznikne, až když chtějí oba.
                            let asked = b.friend_asks.remove(&(to, p));
                            if yes && asked {
                                b.out.push((Some(p), S2C::FriendOk(to)));
                                b.out.push((Some(to), S2C::FriendOk(p)));
                            } else if yes && b.friend_asks.insert((p, to)) {
                                b.out.push((Some(to), S2C::FriendAsk(p)));
                            }
                        }
                        C2S::Report { who, reason, text } => {
                            let c = clients.get_mut(&cid).unwrap();
                            if c.last_report.is_some_and(|t| t.elapsed() < Duration::from_secs(15)) {
                                return;
                            }
                            c.last_report = Some(Instant::now());
                            let from = b.dm.name(p).to_string();
                            let whom = who.filter(|w| b.players.contains_key(w)).map_or("celá hra".to_string(), |w| b.dm.name(w).to_string());
                            let reason = net::REASONS[(reason as usize).min(net::REASONS.len() - 1)];
                            let text: String = text.chars().filter(|c| !c.is_control()).take(300).collect();
                            let line = format!("Hlášení od {from} na {whom}: {reason}");
                            for h in clients.values().filter(|c| c.host).filter_map(|c| c.player) {
                                b.out.push((Some(h), S2C::Notice(line.clone())));
                            }
                            save_report(cfg, format!("{}. {text}", TRANSLATE.get().map_or_else(|| line.clone(), |f| f(&line))).trim_end());
                            b.info(Level::Warn, line);
                        }
                        C2S::Kick(who) => {
                            if clients.get(&cid).is_some_and(|c| c.host) && who != p && b.players.contains_key(&who) {
                                b.kicks.push((who, "Hostitel tě vyhodil ze hry.".into()));
                            }
                        }
                        C2S::Drive { seq, seat, cf } => b.drive(p, seq, seat, cf),
                        C2S::Stand => b.stand(p),
                        C2S::Emote(e) => b.emote(p, &e),
                        C2S::Panel { id, ok } => b.emit(p, "PanelClosed", vec![Arg::Str(id.chars().take(60).collect()), Arg::Bool(ok)]),
                        C2S::WantSounds => {
                            let c = clients.get_mut(&cid).unwrap();
                            c.clip.get_or_insert((0, 0));
                        }
                        C2S::Ping(n) => b.out.push((Some(p), S2C::Pong(n))),
                        C2S::Hello { .. } => {}
                    }
                }
                // Zpráva před přihlášením.
                _ => clients.get_mut(&cid).unwrap().dead = true,
            }
        }
    }
}

/// Spustí příkaz nad rozdělanou hrou ve Studiu. Vrací upravený strom a výpis; při chybě se strom nemění.
pub fn run_command(dm: &Dm, src: &str) -> (Option<Dm>, Vec<(Level, String)>) {
    let mut copy = dm.clone();
    copy.changes.clear();
    let w = Rc::new(RefCell::new(World::new(copy)));
    let r = Host::new(w.clone()).map_err(|e| e.to_string()).and_then(|h| h.run_for(src, "cmd", Duration::from_secs(3)));
    let mut w = w.borrow_mut();
    let mut log = std::mem::take(&mut w.log);
    let out = match r {
        Ok(()) => {
            let mut dm = std::mem::take(&mut w.dm);
            dm.changes.clear();
            Some(dm)
        }
        Err(e) => {
            log.push((Level::Error, e.lines().next().unwrap_or_default().trim_start_matches("runtime error: ").trim_start_matches("syntax error: ").to_string()));
            None
        }
    };
    (out, log)
}

/// Sestaví místo spuštěním Lua skriptu, který poskládá strom instancí.
pub fn build_place(src: &str, name: &str) -> Result<Dm, String> {
    let w = Rc::new(RefCell::new(World::new(Dm::new())));
    let host = Host::new(w.clone()).map_err(|e| e.to_string())?;
    host.run_chunk(src, name)?;
    drop(host);
    let mut dm = std::mem::take(&mut w.borrow_mut().dm);
    dm.changes.clear();
    Ok(dm)
}

pub fn lan_scan() -> Vec<LanInfo> {
    net::discover(Duration::from_millis(700))
}
