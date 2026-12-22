//! Čtyři hráči najednou vyřídí v pizzerii objednávku od pokladny až ke dveřím zákazníka.

use goxx_core::avatar::Avatar;
use goxx_core::client::{ClientEvent, GameClient};
use goxx_core::controller::Input;
use goxx_core::net::C2S;
use goxx_core::server::{self, Level, ServerConfig, ServerHandle};
use goxx_core::{Class, Id, Prop, Vec3, places, vec3};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

struct Bot<'a> {
    c: GameClient,
    last: Instant,
    end: Instant,
    stop: &'a AtomicBool,
    log: Vec<ClientEvent>,
}
impl Drop for Bot<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.stop.store(true, Relaxed);
        }
    }
}
impl Bot<'_> {
    fn step(&mut self, i: Input) {
        std::thread::sleep(Duration::from_millis(8));
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.c.update(dt, i);
        self.log.append(&mut self.c.events);
        assert!(self.c.closed.is_none(), "odpojen: {:?}", self.c.closed);
        assert!(!self.stop.load(Relaxed), "jiný hráč selhal");
        if Instant::now() > self.end {
            let notes: Vec<_> = self.log.iter().filter_map(|e| if let ClientEvent::Notice(t) = e { Some(t.as_str()) } else { None }).collect();
            panic!("{} nestíhá: stojí {:?}, drží {:?}, zprávy {notes:?}", self.c.dm.name(self.c.me.unwrap()), self.pos(), self.held());
        }
    }
    fn pos(&self) -> Vec3 {
        self.c.ctl.as_ref().map(|c| c.feet).unwrap_or_default()
    }
    /// Totéž pro věci, které mají přijít hned: při chybě nečeká do konce testu.
    fn soon<T>(&mut self, what: &str, f: impl Fn(&GameClient) -> Option<T>) -> T {
        let since = Instant::now();
        self.until(|c| f(c).map(Some).or_else(|| (since.elapsed().as_secs() >= 5).then_some(None))).unwrap_or_else(|| panic!("nepřišlo: {what}"))
    }
    fn until<T>(&mut self, f: impl Fn(&GameClient) -> Option<T>) -> T {
        loop {
            if let Some(r) = f(&self.c) {
                return r;
            }
            self.step(Input::default());
        }
    }
    fn go(&mut self, way: &[(f32, f32)]) {
        for (x, z) in way {
            let (mut near, mut since) = (f32::INFINITY, Instant::now());
            loop {
                let d = vec3(*x, 0.0, *z) - self.pos().with_y(0.0);
                if d.length() < 1.2 {
                    break;
                }
                if d.length() < near - 0.3 {
                    (near, since) = (d.length(), Instant::now());
                }
                // Když překáží strom nebo lampa, obejde je.
                let stuck = since.elapsed().as_secs_f32() > 0.4;
                let side = if stuck { vec3(-d.z, 0.0, d.x) * 1.5 } else { Vec3::ZERO };
                self.step(Input { dir: (d + side).normalize(), jump: stuck, ..Input::default() });
                if stuck && since.elapsed().as_secs_f32() > 1.0 {
                    (near, since) = (f32::INFINITY, Instant::now());
                }
            }
        }
    }
    fn click(&mut self, path: &str) {
        let id = find(&self.c, path).unwrap_or_else(|| panic!("chybí {path}"));
        self.c.send(&C2S::Click(id));
        for _ in 0..25 {
            self.step(Input::default());
        }
    }
    fn held(&self) -> Option<&str> {
        held(&self.c)
    }
    fn money(&self) -> f32 {
        let ls = self.c.dm.find_child(self.c.me.unwrap(), "leaderstats");
        ls.and_then(|l| self.c.dm.find_child(l, "Peníze")).and_then(|v| self.c.dm.get(v)).map_or(-1.0, |v| v.num(Prop::Value))
    }
    /// Z odpočívárny na kruh profese a pak do kuchyně.
    fn job(&mut self, team: &str, x: f32) {
        self.go(&[(x, -22.0)]);
        let me = self.c.me.unwrap();
        self.until(|c| c.dm.get(me)?.refv(Prop::Team).filter(|t| c.dm.name(*t) == team));
        self.go(&[(x, -17.0), (-48.0, -4.0), (-39.0, -3.0), (-30.0, -3.0)]);
    }
}
fn held(c: &GameClient) -> Option<&str> {
    let ch = c.dm.get(c.me?)?.refv(Prop::Character)?;
    c.dm.child_of_class(ch, Class::Tool).map(|t| c.dm.name(t))
}
fn find(c: &GameClient, path: &str) -> Option<Id> {
    path.split('/').try_fold(c.dm.workspace(), |at, n| c.dm.find_child(at, n))
}
fn text(c: &GameClient, path: &str) -> Option<String> {
    let p = find(c, path)?;
    let g = c.dm.children(p).iter().find_map(|g| c.dm.get(*g).filter(|i| matches!(i.class, Class::SurfaceGui | Class::BillboardGui)))?;
    Some(g.text(Prop::Text).to_string())
}

fn cashier(b: &mut Bot) {
    b.job("Pokladna", -74.0);
    b.go(&[(-26.0, -1.2)]);
    // Zákazník řekne, co chce, až dojde k pultu.
    let wish = b.until(|c| {
        let people = find(c, "Lidé")?;
        c.dm.children(people).iter().find_map(|m| {
            let root = c.dm.get(c.dm.find_child(*m, "HumanoidRootPart")?)?;
            let say = c.dm.get(c.dm.find_child(root.id, "Řeč")?)?.text(Prop::Text).to_string();
            ((root.cf().p.x + 26.0).abs() < 1.0 && ["Sýrová", "Šunková", "Hříbková", "Pálivá"].iter().any(|d| say.starts_with(d))).then_some(say)
        })
    });
    let kind = wish.split(" + ").next().unwrap();
    b.click(&format!("Stanice/Pokladna1/{kind}"));
    if wish.contains("malinovka") {
        b.click("Stanice/Pokladna1/Malinovka");
    }
    assert_eq!(text(&b.c, "Stanice/Pokladna1/Displej").as_ref(), Some(&wish));
    b.click("Stanice/Pokladna1/Zaplatit");
    // Za rychlou obsluhu je spropitné.
    assert!([8.0, 12.0].contains(&b.money()), "{wish}: {}", b.money());
}
fn cook(b: &mut Bot) {
    b.job("Kuchyně", -69.3);
    b.go(&[(-38.5, -3.0), (-38.5, -13.0), (-33.0, -18.0)]);
    let kind = b.until(|c| text(c, "Stanice/Tabule kuchyně")?.lines().nth(1)?.split_once(" × ").map(|k| k.0.to_string()));
    b.click("Stanice/Těsto/Podnos");
    assert_eq!(b.held(), Some("Těsto"));
    b.go(&[(-25.0, -18.0)]);
    // Robot dodělává svou pizzu na prvním prkně.
    let step = |b: &mut Bot, what: &str, then: &str| {
        b.click(what);
        assert_eq!(text(&b.c, "Stanice/Prkno2/Prkno").as_deref(), Some(then), "po kliknutí na {what}");
    };
    step(b, "Stanice/Prkno2/Prkno", "Vyválej těsto");
    assert_eq!(b.held(), None);
    step(b, "Stanice/Prkno2/Prkno", "Vyválej těsto");
    step(b, "Stanice/Prkno2/Prkno", "Vyválej těsto");
    step(b, "Stanice/Prkno2/Prkno", "Přidej omáčku");
    step(b, &format!("Stanice/Miska {kind}/Mísa"), "Přidej omáčku");
    step(b, "Stanice/Omáčka/Mísa", "Přidej přísady");
    step(b, &format!("Stanice/Miska {kind}/Mísa"), "Vezmi pizzu");
    step(b, "Stanice/Prkno2/Prkno", "Volné místo");
    assert_eq!(b.held(), Some("Syrová pizza"));
    let oven = b.until(|c| (1..=3).map(|i| format!("Stanice/Pec{i}/Vršek")).find(|p| text(c, p).as_deref() == Some("Volná pec")));
    b.click(&oven);
    assert_eq!(b.held(), None);
    b.until(|c| (text(c, &oven)? == "Hotovo!").then_some(()));
    b.click(&oven);
    assert!([10.0, 15.0].contains(&b.money()), "{}", b.money());
}
fn boxer(b: &mut Bot) {
    b.job("Balení", -64.6);
    b.go(&[(0.0, -4.0), (0.0, -18.0), (18.0, -18.0)]);
    b.until(|c| find(c, "Stanice/Pizza"));
    b.click("Stanice/Kartony/Karton");
    assert_eq!(b.held(), Some("Prázdná krabice"));
    b.click("Stanice/Pizza/Těsto");
    assert_eq!(b.held(), Some("Otevřená krabice"));
    b.go(&[(24.0, -18.0)]);
    // Nenakrájená pizza do regálu nesmí.
    b.click("Stanice/Regál/Police");
    assert_eq!(b.held(), Some("Otevřená krabice"));
    b.click("Stanice/Krájení/Prkno");
    assert_eq!(b.held(), Some("Zabalená pizza"));
    b.click("Stanice/Lednice/Skříň");
    b.click("Stanice/Regál/Police");
    assert!(b.held().is_none() && b.money() >= 10.0, "{:?} {}", b.held(), b.money());
}
fn driver(b: &mut Bot) {
    b.job("Rozvoz", -59.9);
    b.go(&[(-8.0, -3.0), (28.0, -5.0)]);
    b.until(|c| (1..=8).find(|i| find(c, &format!("Stanice/Regál/Slot{i}")).and_then(|s| c.dm.get(s)).is_some_and(|s| s.num(Prop::Transparency) < 0.5)));
    b.click("Stanice/Regál/Police");
    assert_eq!(b.held(), Some("Pizzy k rozvozu"));
    let (to, name) = b.until(|c| c.mark.clone().filter(|m| m.1.starts_with("Dům ")));
    b.go(&[(38.0, 0.0), (47.0, 0.0), (54.0, 0.0)]);
    if to.z.abs() > 100.0 || to.x > 0.0 {
        b.go(&[(54.0, 48.0 * to.z.signum())]);
    } else {
        b.go(&[(54.0, 48.0 * to.z.signum()), (0.0, 72.0 * to.z.signum()), (-110.0, 72.0 * to.z.signum())]);
    }
    b.go(&[(to.x, to.z)]);
    b.until(|c| held(c).is_none().then_some(()));
    assert!(b.money() >= 20.0, "{name}: {}", b.money());
    // Zákazník ve dveřích děkuje.
    b.until(|c| {
        let people = find(c, "Lidé")?;
        c.dm.children(people).iter().find(|m| {
            let root = c.dm.find_child(**m, "HumanoidRootPart").and_then(|r| c.dm.get(r));
            root.is_some_and(|r| (r.cf().p - to).with_y(0.0).length() < 3.0)
        })?;
        Some(())
    });
}

fn serve() -> ServerHandle {
    serve_in(None)
}
fn serve_in(save_dir: Option<std::path::PathBuf>) -> ServerHandle {
    let p = places::builtin().iter().find(|p| p.id == "pizzerie").unwrap();
    server::start(ServerConfig { place: p.dm(), place_id: "pizzerie".into(), port: 0, lan: false, max_players: 8, save_dir, host_name: "test".into() }).unwrap()
}

#[test]
fn four_players_finish_an_order() {
    let (h, stop) = (serve(), AtomicBool::new(false));
    let jobs: [(&str, fn(&mut Bot)); 4] = [("Ada", cashier), ("Bob", cook), ("Cyril", boxer), ("Dana", driver)];
    let left = std::sync::atomic::AtomicUsize::new(jobs.len());
    std::thread::scope(|s| {
        for (name, job) in jobs {
            let (port, stop, left) = (h.port, &stop, &left);
            s.spawn(move || {
                let c = GameClient::connect(&format!("127.0.0.1:{port}"), name, &Avatar::default()).unwrap();
                let now = Instant::now();
                let mut b = Bot { c, last: now, end: now + Duration::from_secs(85), stop, log: vec![] };
                b.until(|c| c.ctl.as_ref().filter(|k| k.grounded).map(|_| ()));
                job(&mut b);
                assert!(b.log.iter().any(|e| matches!(e, ClientEvent::Popup { .. })) && b.log.iter().any(|e| matches!(e, ClientEvent::Panel { .. })));
                left.fetch_sub(1, Relaxed);
                while left.load(Relaxed) > 0 {
                    b.step(Input::default());
                }
            });
        }
    });
    let bad: Vec<String> = h.log.try_iter().filter(|l| l.0 != Level::Info).map(|l| l.1).collect();
    assert!(bad.is_empty(), "chyby skriptů: {bad:#?}");
}

/// Vedení dostává 3 peníze za každou doručenou pizzu, takže výplata znamená, že roboti zvládli celý řetěz sami.
#[test]
#[ignore = "trvá přes minutu; spusť ho přes --ignored"]
fn robots_finish_an_order_alone() {
    let (h, stop) = (serve(), AtomicBool::new(false));
    let c = GameClient::connect(&format!("127.0.0.1:{}", h.port), "Eva", &Avatar::default()).unwrap();
    let now = Instant::now();
    let mut b = Bot { c, last: now, end: now + Duration::from_secs(150), stop: &stop, log: vec![] };
    b.until(|c| c.ctl.as_ref().filter(|k| k.grounded).map(|_| ()));
    b.go(&[(-50.5, -22.0)]);
    while b.money() < 6.0 {
        b.step(Input::default());
    }
    println!("dvě doručení za {:.0} s", now.elapsed().as_secs_f32());
    let bad: Vec<String> = h.log.try_iter().filter(|l| l.0 != Level::Info).map(|l| l.1).collect();
    assert!(bad.is_empty(), "chyby skriptů: {bad:#?}");
}

fn noticed(b: &Bot, start: &str) -> bool {
    b.log.iter().any(|e| matches!(e, ClientEvent::Notice(t) if t.starts_with(start)))
}

/// Vedení, obchod a uložené peníze; potom autem po dně moře až k truhle na ostrově.
#[test]
fn manager_shop_and_hidden_island() {
    let dir = std::env::temp_dir().join(format!("goxx-pizzerie-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pizzerie.json"), r#"{"Eva":{"penize":500.0}}"#).unwrap();
    let stop = AtomicBool::new(false);
    let h = serve_in(Some(dir.clone()));
    let join = || {
        let now = Instant::now();
        let c = GameClient::connect(&format!("127.0.0.1:{}", h.port), "Eva", &Avatar::default()).unwrap();
        let mut b = Bot { c, last: now, end: now + Duration::from_secs(60), stop: &stop, log: vec![] };
        b.until(|c| c.ctl.as_ref().filter(|k| k.grounded).map(|_| ()));
        b.until(|c| c.dm.find_child(c.me?, "leaderstats"));
        b
    };
    let mut b = join();
    assert_eq!(b.money(), 500.0);
    // Emote hraje, dokud se hráč nepohne; vymyšlený se nepustí.
    let emote = |c: &GameClient| c.humanoid(c.me.unwrap()).map(|h| h.text(Prop::Emote).to_string());
    b.c.send(&C2S::Emote("dance2".into()));
    b.soon("tanec", |c| (emote(c)? == "dance2").then_some(()));
    b.c.send(&C2S::Emote("nesmysl".into()));
    for _ in 0..30 {
        b.step(Input::default());
    }
    assert_eq!(emote(&b.c).as_deref(), Some("dance2"));
    b.go(&[(-50.5, -22.0), (-52.0, 5.0)]);
    assert_eq!(emote(&b.c).as_deref(), Some(""));
    b.click("Stanice/Páka1");
    assert!(noticed(&b, "Běží reklama!"));
    b.click("Stanice/Páka3");
    assert!(noticed(&b, "Turbo pece!"));
    b.click("Stanice/Páka1");
    assert!(noticed(&b, "Znovu to půjde za "));
    b.go(&[(-60.0, 18.0)]);
    b.click("Stanice/Zboží3");
    assert_eq!(b.money(), 100.0);
    b.click("Stanice/Zboží3");
    assert!(noticed(&b, "Tohle už máš.") && b.money() == 100.0);
    b.click("Stanice/Zboží1");
    assert!(noticed(&b, "Chybí ti ještě 50 peněz.") && b.money() == 100.0);

    // Do auta a po silnici do moře.
    let me = b.c.me.unwrap();
    b.go(&[(-55.0, 14.0), (-55.0, -5.0), (-38.0, -4.0), (4.0, -5.0)]);
    // Kdo sáhne na cizí práci, může se k ní přidat.
    b.click("Stanice/Kartony/Karton");
    assert!(b.held().is_none());
    let id = b.log.iter().rev().find_map(|e| if let ClientEvent::Panel { id, .. } = e { Some(id.clone()) } else { None }).unwrap();
    b.c.send(&C2S::Panel { id, ok: true });
    b.soon("nová profese", |c| c.dm.get(me)?.refv(Prop::Team).filter(|t| c.dm.name(*t) == "Balení"));
    assert!(!b.c.dm.get(me).unwrap().text(Prop::Outfit).is_empty());
    b.click("Stanice/Kartony/Karton");
    assert_eq!(b.held(), Some("Prázdná krabice"));
    b.go(&[(38.0, -3.0), (47.0, 0.0), (62.0, -7.0)]);
    b.click("Auta/Auto2/Kufr");
    let seat = b.until(|c| c.seat(me));
    for (x, z) in [(150.0, 0.0), (285.0, 0.0), (330.0, -80.0), (404.0, -200.0), (410.0, -262.0), (410.0, -318.0)] {
        loop {
            let at = b.c.dm.get(seat).unwrap().cf();
            let d = vec3(x - at.p.x, 0.0, z - at.p.z);
            if d.length() < 9.0 {
                break;
            }
            let side = at.look().with_y(0.0).normalize_or_zero().cross(d.normalize()).y;
            b.step(Input { throttle: 1.0, steer: (side * 3.0).clamp(-1.0, 1.0), ..Input::default() });
        }
    }
    b.c.send(&C2S::Stand);
    b.until(|c| c.seat(me).is_none().then_some(()));
    b.until(|c| c.ctl.as_ref().filter(|k| k.grounded).map(|_| ()));
    b.go(&[(410.0, -330.0)]);
    b.click("Truhla/Bedna");
    assert!(b.log.iter().any(|e| matches!(e, ClientEvent::Badge { id, .. } if id == "ostrov")), "{:?}", b.pos());
    assert_eq!(b.money(), 300.0);
    drop(b);
    std::thread::sleep(Duration::from_millis(500));
    let b = join();
    assert_eq!(b.money(), 300.0);
    let bad: Vec<String> = h.log.try_iter().filter(|l| l.0 != Level::Info).map(|l| l.1).collect();
    assert!(bad.is_empty(), "chyby skriptů: {bad:#?}");
    drop((b, h));
    let _ = std::fs::remove_dir_all(dir);
}
