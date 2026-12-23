//! Skutečný server + boti připojení přes TCP v každém vestavěném místě.

use goxx_core::avatar::Avatar;
use goxx_core::client::{ClientEvent, GameClient};
use goxx_core::controller::Input;
use goxx_core::net::C2S;
use goxx_core::server::{self, Level, ServerConfig, ServerHandle};
use goxx_core::{Class, Id, Prop, Value, Vec3, places, vec3};
use std::time::{Duration, Instant};

fn serve(id: &str) -> ServerHandle {
    serve_in(id, None)
}
fn serve_in(id: &str, save_dir: Option<std::path::PathBuf>) -> ServerHandle {
    let p = places::builtin().iter().find(|p| p.id == id).unwrap();
    server::start(ServerConfig {
        place: p.dm(),
        place_id: id.into(),
        port: 0,
        lan: false,
        max_players: 4,
        save_dir,
        host_name: "test".into(),
    })
    .unwrap()
}
fn join(h: &ServerHandle, name: &str) -> GameClient {
    GameClient::connect(&format!("127.0.0.1:{}", h.port), name, &Avatar::default()).unwrap()
}
/// Krokuje klienta v reálném čase, dokud `f` nevrátí None (úspěch) nebo nevyprší čas.
fn play(c: &mut GameClient, secs: f32, mut f: impl FnMut(&mut GameClient) -> Option<Input>) -> bool {
    let end = Instant::now() + Duration::from_secs_f32(secs);
    let mut last = Instant::now();
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(8));
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let Some(i) = f(c) else { return true };
        c.update(dt, i);
        assert!(c.closed.is_none(), "odpojen: {:?}", c.closed);
    }
    false
}
fn me_pos(c: &GameClient) -> Vec3 {
    c.ctl.as_ref().map(|c| c.feet).unwrap_or_default()
}
fn flat_dist(a: Vec3, b: Vec3) -> f32 {
    vec3(a.x - b.x, 0.0, a.z - b.z).length()
}
fn stat(c: &GameClient, name: &str) -> f32 {
    let ls = c.dm.find_child(c.me.unwrap_or(0), "leaderstats");
    ls.and_then(|l| c.dm.find_child(l, name)).and_then(|v| c.dm.get(v)).map(|v| v.num(Prop::Value)).unwrap_or(-1.0)
}
fn walk_to(c: &GameClient, to: Vec3) -> Input {
    let d = to - me_pos(c);
    Input { dir: vec3(d.x, 0.0, d.z).normalize_or_zero(), ..Input::default() }
}
fn by_name(c: &GameClient, name: &str) -> Vec<Id> {
    c.dm.iter().filter(|i| i.name == name).map(|i| i.id).collect()
}
fn no_errors(h: &ServerHandle) {
    let bad: Vec<String> = h.log.try_iter().filter(|l| l.0 != Level::Info).map(|l| l.1).collect();
    assert!(bad.is_empty(), "chyby skriptů: {bad:#?}");
}
fn spawned(c: &mut GameClient) {
    let ok = play(c, 5.0, |c| (!c.ctl.as_ref().is_some_and(|k| k.grounded)).then(Input::default));
    assert!(ok, "postava se neobjevila na zemi: já={:?} instancí={} místo={:?} kde={:?}", c.me, c.dm.len(), c.place, c.ctl.as_ref().map(|k| (k.feet, k.state)));
}

#[test]
fn builtin_files_are_valid() {
    assert_eq!(places::builtin().len(), 7);
    for p in places::builtin() {
        let dm = p.dm();
        assert!(!dm.meta.title.is_empty() && dm.len() > 50, "{}", p.id);
        assert!(dm.iter().any(|i| i.class == Class::SpawnLocation), "{} nemá start", p.id);
    }
}

#[test]
fn plaza_coin_chat_and_second_player() {
    let h = serve("namesti");
    let mut a = join(&h, "Anna");
    let mut b = join(&h, "Bara");
    spawned(&mut a);
    spawned(&mut b);
    b.send(&C2S::Chat("ahoj".into()));
    let mut said = false;
    // Dojdi k nejbližší minci; když postava stojí na překážce, skáče.
    let got = play(&mut a, 16.0, |c| {
        said |= c.events.drain(..).any(|e| matches!(e, ClientEvent::Chat { ref from, ref text } if from == "Bara" && text == "ahoj"));
        if stat(c, "Mince") >= 1.0 && said {
            return None;
        }
        let me = me_pos(c);
        let coins = by_name(c, "Mince").into_iter().filter_map(|i| c.dm.get(i)).filter(|i| i.class == Class::Part).map(|i| i.cf().p);
        let t = coins.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me);
        let mut i = walk_to(c, t);
        i.jump = c.ctl.as_ref().is_some_and(|k| vec3(k.vel.x, 0.0, k.vel.z).length() < 4.0);
        Some(i)
    });
    let near: Vec<Vec3> = by_name(&a, "Mince").into_iter().filter_map(|i| a.dm.get(i)).map(|i| i.cf().p).filter(|p| p.distance(me_pos(&a)) < 25.0).collect();
    let log: Vec<_> = h.log.try_iter().collect();
    assert!(got, "mince={} chat={said} kde={:?} blízko={near:?} log={log:?}", stat(&a, "Mince"), me_pos(&a));
    let bid = a.dm.find_child(a.dm.service(Class::Players), "Bara").expect("Anna vidí Baru");
    assert!(a.view(bid).is_some());
    drop(b);
    assert!(play(&mut a, 3.0, |c| c.dm.exists(bid).then(Input::default)), "Bara po odchodu zmizí");
    no_errors(&h);
}

#[test]
fn obby_checkpoint_and_lava() {
    let h = serve("veze");
    let mut c = join(&h, "Skokan");
    spawned(&mut c);
    // Proskákej první stupeň: skok vždy těsně před hranou.
    let ok = play(&mut c, 14.0, |c| {
        if stat(c, "Stupeň") >= 2.0 {
            return None;
        }
        let k = c.ctl.as_ref().unwrap();
        let ahead = k.feet + vec3(0.0, 1.0, -1.0);
        let edge = c.phys.raycast(ahead, Vec3::NEG_Y, 3.0, true, &|_| false).is_none();
        Some(Input { dir: vec3((-k.feet.x).clamp(-0.3, 0.3), 0.0, -1.0).normalize(), jump: k.grounded && edge, ..Input::default() })
    });
    assert!(ok, "stupeň={} kde={:?}", stat(&c, "Stupeň"), me_pos(&c));
    // Pád do lávy: smrt a návrat na druhý stupeň.
    let mut died = false;
    let back = play(&mut c, 12.0, |c| {
        let hp = c.humanoid(c.me.unwrap()).map(|h| h.num(Prop::Health)).unwrap_or(0.0);
        died |= hp <= 0.0;
        if died && hp > 0.0 && c.ctl.as_ref().unwrap().grounded {
            return None;
        }
        Some(Input { dir: if died { Vec3::ZERO } else { Vec3::X }, ..Input::default() })
    });
    assert!(back && (me_pos(&c).z + 55.0).abs() < 8.0, "umřel={died} kde={:?}", me_pos(&c));
    no_errors(&h);
}

#[test]
fn tycoon_claim_buy_and_earn() {
    let h = serve("tovarna");
    let mut c = join(&h, "Tovarnik");
    spawned(&mut c);
    // Ke vchodu pozemku 1 (−46, −19), pak k tlačítku prvního stroje a počkat na výdělek.
    let goals = [vec3(-14.0, 0.0, -10.0), vec3(-46.0, 0.0, -10.0), vec3(-46.0, 0.0, -19.0), vec3(-36.0, 0.0, -49.0)];
    let mut leg = 0;
    let earned = play(&mut c, 26.0, |c| {
        if stat(c, "Peníze") >= 10.0 {
            return None;
        }
        let near = flat_dist(me_pos(c), goals[leg]) < 1.5;
        if near && leg + 1 < goals.len() {
            leg += 1;
        }
        Some(if near { Input::default() } else { walk_to(c, goals[leg]) })
    });
    assert!(earned, "peníze={} úsek={leg} kde={:?}", stat(&c, "Peníze"), me_pos(&c));
    no_errors(&h);
}

#[test]
fn zombies_come_and_sword_hits() {
    let h = serve("zombici");
    let mut c = join(&h, "Bojovnik");
    spawned(&mut c);
    let me = c.me.unwrap();
    let mut last = Instant::now();
    let mut equipped = false;
    let ok = play(&mut c, 26.0, |c| {
        if stat(c, "Zásahy") >= 1.0 {
            return None;
        }
        if !equipped {
            if let Some((t, _)) = c.tools(me).first().copied() {
                c.send(&C2S::Equip(Some(t)));
                equipped = true;
            }
        }
        let at = me_pos(c);
        let near = by_name(c, "Zombíci").first().copied().and_then(|f| {
            let roots = c.dm.children(f).iter().filter_map(|z| c.dm.get(c.dm.character_root(*z)?));
            roots.map(|r| r.cf().p).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
        });
        let Some(z) = near else { return Some(Input::default()) };
        if z.distance(at) < 7.0 && last.elapsed().as_millis() > 480 {
            last = Instant::now();
            c.send(&C2S::Activate(z));
        }
        let mut i = walk_to(c, z);
        i.dir *= if z.distance(at) < 5.0 { 0.15 } else { 1.0 };
        Some(i)
    });
    assert!(ok, "zásahy={}", stat(&c, "Zásahy"));
    no_errors(&h);
}

#[test]
fn disaster_round_runs() {
    let h = serve("katastrofy");
    let mut c = join(&h, "Prezivsi");
    spawned(&mut c);
    let mut started = false;
    let ok = play(&mut c, 32.0, |c| {
        let hint = c.dm.iter().find(|i| i.class == Class::Hint).map(|i| i.text(Prop::Text).to_string()).unwrap_or_default();
        started |= hint.contains("naživu 1");
        if started && (hint.contains(" 28 s") || hint.contains("Přežili") || hint.contains("nikdo")) {
            return None;
        }
        Some(Input::default())
    });
    assert!(ok && started, "kolo nezačalo");
    no_errors(&h);
}

#[test]
fn scripted_platforms_move_smoothly() {
    let h = serve("veze");
    let mut c = join(&h, "Divak");
    spawned(&mut c);
    let id = by_name(&c, "Jezdící")[0];
    let (mut last, mut worst, mut n) = (None::<f32>, 0.0f32, 0);
    play(&mut c, 2.5, |c| {
        let x = c.dm.get(id).unwrap().cf().p.x;
        if let Some(l) = last {
            worst = worst.max((x - l).abs());
            n += (x != l) as u32;
        }
        last = Some(x);
        Some(Input::default())
    });
    // Plošina jede nejvýš ~10 studů/s, takže mezi snímky smí být jen malý posun.
    assert!(n > 60 && worst < 0.8, "pohybů={n} největší skok={worst}");
}

/// Postup hráče přežije odchod i restart serveru.
#[test]
fn player_data_survives_restart() {
    let dir = std::env::temp_dir().join(format!("goxx-test-{}", std::process::id()));
    let h = serve_in("namesti", Some(dir.clone()));
    let mut a = join(&h, "Dana");
    spawned(&mut a);
    let got = play(&mut a, 16.0, |c| {
        if stat(c, "Mince") >= 1.0 {
            return None;
        }
        let me = me_pos(c);
        let coins = by_name(c, "Mince").into_iter().filter_map(|i| c.dm.get(i)).filter(|i| i.class == Class::Part).map(|i| i.cf().p);
        let t = coins.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me);
        let mut i = walk_to(c, t);
        i.jump = c.ctl.as_ref().is_some_and(|k| k.vel.length() < 4.0);
        Some(i)
    });
    assert!(got, "bot nesebral minci");
    let had = stat(&a, "Mince");
    drop(a);
    std::thread::sleep(Duration::from_millis(400));
    drop(h);
    let h = serve_in("namesti", Some(dir.clone()));
    let mut a = join(&h, "Dana");
    spawned(&mut a);
    assert!(play(&mut a, 3.0, |c| (stat(c, "Mince") < had).then(Input::default)), "po restartu má {} místo {had}", stat(&a, "Mince"));
    no_errors(&h);
    drop(h);
    let _ = std::fs::remove_dir_all(dir);
}

/// Přátelství vznikne až po souhlasu obou, hlášení dojde hostiteli a uloží se, hostitel smí vyhazovat.
#[test]
fn friends_reports_and_kick() {
    let dir = std::env::temp_dir().join(format!("goxx-hlaseni-{}", std::process::id()));
    let h = serve_in("namesti", Some(dir.clone()));
    let (mut a, mut b) = (join(&h, "Ada"), join(&h, "Bob"));
    spawned(&mut a);
    spawned(&mut b);
    let (ia, ib) = (a.me.unwrap(), b.me.unwrap());
    let wait = |a: &mut GameClient, b: &mut GameClient, f: &dyn Fn(&ClientEvent) -> bool, who: usize| {
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
            a.update(0.01, Input::default());
            b.update(0.01, Input::default());
            let c = if who == 0 { &mut *a } else { &mut *b };
            if std::mem::take(&mut c.events).iter().any(|e| f(e)) || c.closed.is_some() {
                return true;
            }
        }
        false
    };
    a.send(&C2S::Friend { to: ib, yes: true });
    assert!(wait(&mut a, &mut b, &|e| matches!(e, ClientEvent::FriendAsk(p) if *p == ia), 1), "žádost nedošla");
    b.send(&C2S::Friend { to: ia, yes: true });
    assert!(wait(&mut a, &mut b, &|e| matches!(e, ClientEvent::FriendOk(p) if *p == ib), 0), "souhlas nedošel");
    b.send(&C2S::Report { who: Some(ia), reason: 1, text: "léta\n nahoru".into() });
    assert!(wait(&mut a, &mut b, &|e| matches!(e, ClientEvent::Notice(t) if t == "Hlášení od Bob na Ada: Podvádění"), 0), "hlášení nedošlo");
    let saved = std::fs::read_to_string(dir.join("hlaseni.txt")).unwrap();
    assert!(saved.contains("Hlášení od Bob na Ada: Podvádění. léta nahoru") && saved.lines().count() == 1, "{saved}");
    assert!(a.host);
    a.send(&C2S::Kick(ib));
    assert!(wait(&mut a, &mut b, &|_| false, 1), "vyhození nedošlo");
    assert_eq!(b.closed.as_deref(), Some("Hostitel tě vyhodil ze hry."));
    drop(h);
    let _ = std::fs::remove_dir_all(dir);
}

/// Sprostá slova se nedostanou k nikomu, po třetím varování se chat na chvíli vypne a jméno se nahradí.
#[test]
fn chat_filter_masks_warns_and_mutes() {
    let dir = std::env::temp_dir().join(format!("goxx-filtr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("filtr.txt"), "brokolic*\n").unwrap();
    let h = serve_in("namesti", Some(dir.clone()));
    let (mut a, mut b) = (join(&h, "Ada"), join(&h, "PepaKurva"));
    spawned(&mut a);
    spawned(&mut b);
    assert_eq!(b.dm.name(b.me.unwrap()), "Host");
    b.events.clear();
    let mut heard = vec![];
    for t in ["ahoj", "ty kurvo", "nesnáším brokolici", "to je k u r v a", "slyší mě někdo?"] {
        b.send(&C2S::Chat(t.into()));
        play(&mut a, 0.3, |c| {
            heard.extend(c.events.drain(..).filter_map(|e| if let ClientEvent::Chat { from, text } = e { (from == "Host").then_some(text) } else { None }));
            Some(Input::default())
        });
    }
    assert_eq!(heard, ["ahoj", "ty #####", "nesnáším #########", "to je #########"]);
    play(&mut b, 0.3, |_| Some(Input::default()));
    let notes: Vec<String> = b.events.drain(..).filter_map(|e| if let ClientEvent::Notice(t) = e { Some(t) } else { None }).collect();
    assert_eq!(notes[..3], ["Mluv slušně, prosím. Varování, která zbývají: 2", "Mluv slušně, prosím. Varování, která zbývají: 1", "Chat se ti vypnul na 1 min."]);
    assert!(notes[3].starts_with("Chat máš vypnutý ještě "), "{notes:?}");
    no_errors(&h);
    drop(h);
    let _ = std::fs::remove_dir_all(dir);
}

/// Hráč nastoupí dotykem, jede, druhý to vidí, a vystoupí vedle auta. Týmy, panel a ukazatel dojdou ze skriptu.
#[test]
fn car_team_and_panel() {
    let src = r##"
        local V = Vector3.new
        local function part(class, pos, size, parent)
            local p = Instance.new(class) p.Anchored = true p.Size = size p.Position = pos p.Parent = parent return p
        end
        part("Part", V(0, -1, 0), V(500, 2, 500), workspace)
        part("SpawnLocation", V(0, 0.1, 0), V(4, 0.2, 4), workspace)
        local m = Instance.new("Model") m.Name = "Auto" m.Parent = workspace
        part("Part", V(12, 1.2, 0), V(6, 1.6, 12), m)
        local s = part("VehicleSeat", V(12, 2.3, 0), V(3, 0.6, 3), m)
        local t = Instance.new("Team") t.Name = "Rozvoz" t.Color = Color3.fromHex("#FF0000") t.Parent = game:GetService("Teams")
        local scr = Instance.new("Script")
        scr.Source = [[
            local s = workspace.Auto.VehicleSeat
            s.Occupied:Connect(function(p) p.Team = game:GetService("Teams").Rozvoz p:Popup("+10") p:PointAt(Vector3.new(1, 2, 3), "cíl") p:ShowPanel("a", "Titul", "Text") end)
            s.Vacated:Connect(function(p) print("vystoupil", p:GetSeat()) end)
            game:GetService("Players").PlayerAdded:Connect(function(p) p.PanelClosed:Connect(function(id, ok) print("panel", id, ok) end) end)
        ]]
        scr.Parent = game:GetService("ServerScriptService")
    "##;
    let place = server::build_place(src, "auto").unwrap();
    let h = server::start(ServerConfig { place, place_id: "auto".into(), port: 0, lan: false, max_players: 4, save_dir: None, host_name: "t".into() }).unwrap();
    let (mut a, mut b) = (join(&h, "Ridic"), join(&h, "Divak"));
    spawned(&mut a);
    spawned(&mut b);
    let me = a.me.unwrap();
    let seat = a.dm.iter().find(|i| i.class == Class::VehicleSeat).unwrap().id;
    // Vyskočí na auto a dosedne na sedačku.
    assert!(play(&mut a, 6.0, |c| c.seat(me).is_none().then(|| Input { jump: true, ..walk_to(c, vec3(12.0, 0.0, 0.0)) })), "nenastoupil: {:?}", me_pos(&a));
    play(&mut a, 1.5, |_| Some(Input { throttle: 1.0, ..Input::default() }));
    let at = a.dm.get(seat).unwrap().cf().p;
    assert!(at.z < -20.0 && (at.x - 12.0).abs() < 0.2, "auto nejelo: {at:?}");
    assert!(a.events.iter().any(|e| matches!(e, ClientEvent::Popup { text, .. } if text == "+10")));
    assert!(a.events.iter().any(|e| matches!(e, ClientEvent::Panel { title, .. } if title == "Titul")));
    assert_eq!(a.mark, Some((vec3(1.0, 2.0, 3.0), "cíl".into())));
    a.send(&C2S::Panel { id: "a".into(), ok: true });
    play(&mut a, 0.4, |_| Some(Input::default()));
    play(&mut b, 0.3, |_| Some(Input::default()));
    let (mine, theirs) = (a.view(me).unwrap(), b.view(me).unwrap());
    assert!(mine.cf.p.distance(theirs.cf.p) < 6.0 && theirs.state == goxx_core::controller::CharState::Sit, "{:?} {:?}", mine.cf.p, theirs.cf.p);
    let team = b.dm.get(me).unwrap().refv(Prop::Team).unwrap();
    assert_eq!(b.dm.name(team), "Rozvoz");
    assert!(play(&mut a, 3.0, |c| c.seat(me).is_some().then(|| Input { jump: true, ..Input::default() })), "nevystoupil");
    play(&mut a, 0.6, |_| Some(Input::default()));
    let car = a.dm.get(seat).unwrap().cf().p;
    let d = flat_dist(me_pos(&a), car);
    assert!(d > 3.5 && d < 8.0 && me_pos(&a).y.abs() < 0.2, "stojí {:?}, auto {car:?}", me_pos(&a));
    let log: Vec<String> = h.log.try_iter().filter(|l| l.1.starts_with("vystoupil") || l.1.starts_with("panel") || l.0 != Level::Info).map(|l| l.1).collect();
    assert_eq!(log, ["panel a true", "vystoupil nil"]);
}

#[test]
fn studio_command_edits_or_fails_cleanly() {
    let dm = places::builtin()[0].dm();
    let n = dm.len();
    let (out, log) = server::run_command(&dm, "local p = Instance.new('Part') p.Parent = workspace print('ok', #workspace:GetChildren() > 1)");
    assert_eq!((out.unwrap().len(), log[0].1.as_str()), (n + 1, "ok true"));
    let (out, log) = server::run_command(&dm, "workspace:ClearAllChildren() error('ne')");
    assert!(out.is_none() && log.last().unwrap().1.contains("ne") && dm.len() == n);
    let t = Instant::now();
    assert!(server::run_command(&dm, "while true do end").0.is_none() && t.elapsed() < Duration::from_secs(6));
}

#[test]
fn dates() {
    use goxx_core::math::utc;
    assert_eq!(utc(0, " ", ":"), "1970-01-01 00:00:00");
    assert_eq!(utc(1_456_790_399, " ", ":"), "2016-02-29 23:59:59");
    assert_eq!(utc(1_767_225_600, "_", "-"), "2026-01-01_00-00-00");
    // Místní čas se od UTC liší nejvýš o časové pásmo, tedy datum aspoň o den.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let here = goxx_core::math::local_now(" ", ":");
    assert!([now - 86400, now, now + 86400].iter().any(|d| utc(*d, " ", ":")[..10] == here[..10]), "{here}");
    assert_eq!(here.len(), 19);
}

/// Ostrovy s pomocným skriptem: hráč, který napíše „jdi x y z“, se tam přenese.
fn islands() -> ServerHandle {
    islands_with(|s| s)
}
/// Ostrovy s upraveným hlavním skriptem hry.
fn islands_with(change: impl Fn(String) -> String) -> ServerHandle {
    let mut place = places::builtin().iter().find(|p| p.id == "ostrovy").unwrap().dm();
    let scripts: Vec<Id> = place.iter().filter(|i| i.class == Class::Script).map(|i| i.id).collect();
    for id in scripts {
        let src = change(place.get(id).unwrap().text(Prop::Source).to_string());
        place.put(id, Prop::Source, Value::Str(src.into()));
    }
    let s = place.create(Class::Script);
    place.put(s, Prop::Source, Value::Str(
        "game.Players.PlayerAdded:Connect(function(p) p.Chatted:Connect(function(t)
            local x, y, z = string.match(t, 'jdi (%S+) (%S+) (%S+)')
            if x then p.Character:MoveTo(Vector3.new(tonumber(x), tonumber(y), tonumber(z))) end
        end) end)".into(),
    ));
    let sss = place.service(Class::ServerScriptService);
    place.set_parent(s, Some(sss));
    server::start(ServerConfig { place, place_id: "ostrovy".into(), port: 0, lan: false, max_players: 4, save_dir: None, host_name: "t".into() }).unwrap()
}
fn go(c: &mut GameClient, to: Vec3) {
    c.send(&C2S::Chat(format!("jdi {:.1} {:.1} {:.1}", to.x, to.y, to.z)));
    assert!(play(c, 4.0, |c| (flat_dist(me_pos(c), to) > 6.0).then(Input::default)), "nepřenesl se na {to:?}, je {:?}", me_pos(c));
}
fn pos_of(c: &GameClient, name: &str) -> Vec3 {
    c.dm.get(*by_name(c, name).first().unwrap_or_else(|| panic!("chybí {name}"))).unwrap().cf().p
}

#[test]
fn islands_pearl_treasure_and_gravity() {
    let h = islands();
    let mut c = join(&h, "Potapec");
    spawned(&mut c);
    assert!(c.dm.terrain.len() > 300, "terén dorazil: {}", c.dm.terrain.len());
    // Perla na dně zálivu: skočí do vody a potopí se k ní.
    let pearl = pos_of(&c, "Perla 21");
    go(&mut c, vec3(pearl.x, 2.0, pearl.z));
    let mut swam = false;
    let ok = play(&mut c, 12.0, |c| {
        swam |= c.ctl.as_ref().unwrap().state == goxx_core::controller::CharState::Swim;
        (stat(c, "Perly") < 1.0).then(|| Input { dive: -1.0, ..walk_to(c, pearl) })
    });
    assert!(ok && swam, "perla={pearl:?} já={:?} plaval={swam}", me_pos(&c));
    // Poklad: kope pod křížkem, dokud truhlu neodkryje.
    let chest = pos_of(&c, "Truhla");
    go(&mut c, chest + vec3(5.0, 12.0, 0.0));
    let me = c.me.unwrap();
    let spade = c.tools(me).iter().find(|t| c.dm.name(t.0) == "Lopata").expect("lopata").0;
    c.send(&C2S::Equip(Some(spade)));
    play(&mut c, 0.6, |_| Some(Input::default()));
    let before = stat(&c, "Mince");
    let mut last = Instant::now();
    let mut digs = vec![];
    let ok = play(&mut c, 14.0, |c| {
        if stat(c, "Mince") >= before + 45.0 {
            return None;
        }
        if last.elapsed().as_secs_f32() > 0.45 {
            last = Instant::now();
            let from = vec3(chest.x, chest.y + 14.0, chest.z);
            if let Some(hit) = c.phys.raycast(from, Vec3::NEG_Y, 40.0, true, &|i| c.dm.class(i) != Some(Class::Terrain)) {
                c.send(&C2S::Activate(hit.point));
                digs.push(((chest.y - hit.point.y) * 10.0).round() / 10.0);
            }
        }
        Some(Input::default())
    });
    assert!(ok, "poklad se nevykopal, mince={} truhla={chest:?} terén={:?} já={:?} v ruce={:?} hloubky={digs:?} hlášky={:?} server={:?}", stat(&c, "Mince"), c.dm.terrain.material_at(chest), me_pos(&c), c.tools(me), c.events.iter().filter_map(|e| if let ClientEvent::Notice(t) = e { Some(t.clone()) } else { None }).collect::<Vec<_>>(), h.log.try_iter().map(|l| l.1).collect::<Vec<_>>());
    assert!(c.dm.terrain.material_at(chest).is_none(), "jáma se poslala i hráči");
    // Maják: na Měsíci se skočí mnohem výš.
    let lever = c.dm.iter().find(|i| i.name == "Měsíc").unwrap().id;
    go(&mut c, vec3(53.0, 86.0, 62.0));
    let jump = |c: &mut GameClient| {
        play(c, 2.0, |c| (!c.ctl.as_ref().unwrap().grounded).then(Input::default));
        let (y, mut top) = (me_pos(c).y, f32::MIN);
        play(c, 1.6, |c| {
            top = top.max(me_pos(c).y);
            Some(Input { jump: top < y + 0.5, ..Input::default() })
        });
        top - y
    };
    let earth = jump(&mut c);
    c.send(&C2S::Click(lever));
    assert!(play(&mut c, 2.0, |c| (c.dm.get(c.dm.workspace()).unwrap().num(Prop::Gravity) > 40.0).then(Input::default)), "gravitace se nezměnila");
    let moon = jump(&mut c);
    assert!(moon > earth * 2.0, "země {earth} měsíc {moon}");
    no_errors(&h);
}

#[test]
fn islands_boat_and_floating_crates() {
    let h = islands();
    let mut c = join(&h, "Kapitan");
    spawned(&mut c);
    let me = c.me.unwrap();
    go(&mut c, vec3(12.0, 9.0, 226.0));
    let button = c.dm.iter().find(|i| i.name == "Shodit bedny").unwrap().id;
    c.send(&C2S::Click(button));
    play(&mut c, 9.0, |_| Some(Input::default()));
    let crate_y = |c: &GameClient, m: &str| {
        let i = by_name(c, "Bedna").into_iter().filter_map(|i| c.dm.get(i)).find(|i| i.enum_name(Prop::Material) == m).unwrap_or_else(|| panic!("bedna {m}"));
        i.cf().p.y
    };
    assert!(crate_y(&c, "Wood") > -2.5 && crate_y(&c, "Ice") > -3.5, "dřevo {} led {}", crate_y(&c, "Wood"), crate_y(&c, "Ice"));
    assert!(crate_y(&c, "Metal") < -6.0 && crate_y(&c, "Rock") < -6.0, "kov {} skála {}", crate_y(&c, "Metal"), crate_y(&c, "Rock"));
    // Člun: nastoupí kliknutím, vyjede ven ze zálivu a po celou dobu drží na hladině.
    let boat = c.dm.iter().find(|i| i.name == "Žlutý člun").unwrap().id;
    let seat = c.dm.find_child(boat, "Řidič").unwrap();
    go(&mut c, vec3(-5.0, 9.0, 280.0));
    c.send(&C2S::Click(c.dm.find_child(boat, "Trup").unwrap()));
    assert!(play(&mut c, 3.0, |c| c.seat(me).is_none().then(Input::default)), "nenastoupil");
    let from = c.dm.get(seat).unwrap().cf().p;
    let mut off = 0f32;
    play(&mut c, 2.6, |c| {
        let p = c.dm.get(seat).unwrap().cf().p;
        off = off.max((p.y - 1.8).abs());
        Some(Input { throttle: 1.0, ..Input::default() })
    });
    let to = c.dm.get(seat).unwrap().cf().p;
    assert!(to.z > from.z + 35.0 && (to.x - from.x).abs() < 3.0, "{from:?} → {to:?}");
    assert!(off < 3.0, "člun držel na hladině, odchylka {off}");
    no_errors(&h);
}

/// Nastoupí do člunu a řídí jako hráč podle šipky, dokud `end` neřekne dost.
/// Vrací počet projetých branek a největší výkyv sedadla od klidné hladiny.
fn sail(c: &mut GameClient, secs: f32, mut end: impl FnMut(&GameClient) -> bool) -> (usize, f32, bool) {
    let me = c.me.unwrap();
    let boat = c.dm.iter().find(|i| i.name == "Žlutý člun").unwrap().id;
    let seat = c.dm.find_child(boat, "Řidič").unwrap();
    go(c, vec3(-5.0, 9.0, 280.0));
    c.send(&C2S::Click(c.dm.find_child(boat, "Trup").unwrap()));
    assert!(play(c, 4.0, |c| c.seat(me).is_none().then(Input::default)), "nenastoupil");
    let (mut gates, mut mark, mut swing) = (0, None, 0f32);
    let done = play(c, secs, |c| {
        if end(c) {
            return None;
        }
        let cf = c.dm.get(seat).unwrap().cf();
        swing = swing.max((cf.p.y - 1.8).abs());
        if c.mark != mark {
            gates += 1;
            mark = c.mark.clone();
        }
        // Než závod začne, šipka není a jede se rovně z přístavu ke startu.
        let to = mark.as_ref().map_or(vec3(0.0, 0.0, 345.0), |m| m.0) - cf.p;
        let side = vec3(to.x, 0.0, to.z).normalize_or_zero().dot(cf.right());
        let ahead = to.dot(cf.look()) > 0.0;
        let steer = if ahead { (-side * 3.0).clamp(-1.0, 1.0) } else { -side.signum() };
        Some(Input { throttle: 1.0, steer, ..Input::default() })
    });
    (gates, swing, done)
}

#[test]
#[ignore = "trvá přes minutu; spusť ho přes --ignored"]
fn islands_race_from_start_to_finish() {
    let h = islands();
    let mut c = join(&h, "Zavodnik");
    spawned(&mut c);
    let coins = stat(&c, "Mince");
    let from = Instant::now();
    let (gates, swing, done) = sail(&mut c, 130.0, |c| stat(c, "Mince") >= coins + 80.0);
    println!("závod {:.0} s, branek {gates}, výkyv {swing:.1}", from.elapsed().as_secs_f32());
    assert!(done, "nedojel: šipka {:?}, změn šipky {gates}, člun {:?}", c.mark, me_pos(&c));
    play(&mut c, 1.0, |_| Some(Input::default()));
    let starts = c.events.iter().filter(|e| matches!(e, ClientEvent::Notice(t) if t.starts_with("Závod začal"))).count();
    assert_eq!(starts, 1, "po dojetí se nesmí hned spustit další závod");
    assert!(gates >= 15 && c.mark.is_none(), "změn šipky {gates}, zbylá šipka {:?}", c.mark);
    let board = c.dm.iter().any(|i| i.class == Class::SurfaceGui && i.text(Prop::Text).contains("Zavodnik"));
    assert!(board, "na tabuli není rekord");
    no_errors(&h);
}

#[test]
#[ignore = "trvá minutu; spusť ho přes --ignored"]
fn islands_storm_comes_and_passes() {
    let h = islands_with(|s| s.replace("wait(170)", "wait(5)"));
    let mut c = join(&h, "Namornik");
    spawned(&mut c);
    let wave = |c: &GameClient| c.dm.iter().find(|i| i.class == Class::Terrain).unwrap().num(Prop::WaveSize);
    let calm = wave(&c);
    let mut top = 0f32;
    // Vlny vystoupají na 3 a zase klesnou; člun mezitím normálně závodí.
    let (gates, swing, done) = sail(&mut c, 75.0, |c| {
        top = top.max(wave(c));
        top > 2.9 && !by_name(c, "Mušle").is_empty()
    });
    println!("klid {calm}, nejvyšší vlny {top}, branek {gates}, výkyv {swing:.1}");
    assert!(done, "bouře neskončila: nejvyšší vlny {top}, teď {}", wave(&c));
    play(&mut c, 0.5, |_| Some(Input::default()));
    assert!((wave(&c) - calm).abs() < 0.05, "vlny se nevrátily: {} místo {calm}", wave(&c));
    assert!(by_name(&c, "Mušle").len() >= 8, "mušlí {}", by_name(&c, "Mušle").len());
    assert!(gates >= 5 && swing < 9.0, "v bouři: branek {gates}, výkyv {swing}");
    no_errors(&h);
}

#[test]
#[ignore = "trvá půl minuty; spusť ho přes --ignored"]
fn islands_every_treasure_can_be_dug_up() {
    // Místo pěti náhodných pokladů je naráz obsazených všech 14 skrýší.
    let h = islands_with(|s| s.replace("for i = 1, 5 do poklady", "for i = 1, #schovky do poklady"));
    let mut c = join(&h, "Kopac");
    spawned(&mut c);
    let me = c.me.unwrap();
    let spade = c.tools(me).iter().find(|t| c.dm.name(t.0) == "Lopata").expect("lopata").0;
    let chests: Vec<Vec3> = by_name(&c, "Truhla").into_iter().map(|i| c.dm.get(i).unwrap().cf().p).collect();
    assert_eq!(chests.len(), 14);
    let mut stuck = vec![];
    for chest in chests {
        go(&mut c, chest + vec3(4.0, 13.0, 0.0));
        c.send(&C2S::Equip(Some(spade)));
        play(&mut c, 0.5, |_| Some(Input::default()));
        let (before, mut last, mut digs) = (stat(&c, "Mince"), Instant::now(), vec![]);
        let ok = play(&mut c, 5.0, |c| {
            if stat(c, "Mince") >= before + 45.0 {
                return None;
            }
            if last.elapsed().as_secs_f32() > 0.45 {
                last = Instant::now();
                if let Some(hit) = c.phys.raycast(chest + Vec3::Y * 16.0, Vec3::NEG_Y, 40.0, true, &|i| c.dm.class(i) != Some(Class::Terrain)) {
                    c.send(&C2S::Activate(hit.point));
                    let near = c.dm.terrain.material_at(hit.point - Vec3::Y * 1.5);
                    digs.push(((hit.point.y - chest.y) * 10.0).round() / 10.0 + if near.is_none() { 1000.0 } else { 0.0 });
                }
            }
            Some(Input::default())
        });
        if !ok || digs.len() > 6 {
            stuck.push((chest, digs, me_pos(&c)));
        }
    }
    assert!(stuck.is_empty(), "poklady, které nejdou vykopat: {stuck:?}");
    no_errors(&h);
}

/// Ze židle uvnitř budovy se vstává vedle ní, ne ven za zeď domu.
#[test]
fn standing_up_stays_next_to_the_chair() {
    let src = r##"
        local V = Vector3.new
        local function part(class, pos, size, parent)
            local p = Instance.new(class) p.Anchored = true p.Size = size p.Position = pos p.Parent = parent return p
        end
        part("Part", V(0, -1, 0), V(500, 2, 500), workspace)
        part("SpawnLocation", V(0, 0.1, 0), V(4, 0.2, 4), workspace)
        local dum = Instance.new("Model") dum.Name = "Dům" dum.Parent = workspace
        for _, w in ipairs({ { 0, 30, 60, 1 }, { 0, -30, 60, 1 }, { 30, 0, 1, 60 }, { -30, 0, 1, 60 } }) do part("Part", V(w[1], 8, w[2]), V(w[3], 16, w[4]), dum) end
        part("Seat", V(10, 1.5, 10), V(2.6, 0.5, 2.6), dum).Name = "Volná"
        -- před druhou je stůl a vlevo hned zeď
        part("Seat", V(-28, 1.5, 10), V(2.6, 0.5, 2.6), dum).Name = "V rohu"
        part("Part", V(-28, 1.5, 6), V(5, 3, 5), dum)
        local s = Instance.new("Script")
        s.Source = [[game:GetService("Players").PlayerAdded:Connect(function(p) p.Chatted:Connect(function(t) workspace["Dům"][t]:Sit(p) end) end)]]
        s.Parent = game:GetService("ServerScriptService")
    "##;
    let place = server::build_place(src, "zidle").unwrap();
    let h = server::start(ServerConfig { place, place_id: "zidle".into(), port: 0, lan: false, max_players: 4, save_dir: None, host_name: "t".into() }).unwrap();
    let mut c = GameClient::connect(&format!("127.0.0.1:{}", h.port), "Ada", &Avatar::default()).unwrap();
    let mut now = Instant::now();
    let mut step = |c: &mut GameClient, s: f32| {
        let end = Instant::now() + Duration::from_secs_f32(s);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
            let dt = now.elapsed().as_secs_f32();
            now = Instant::now();
            c.update(dt, Input::default());
        }
    };
    step(&mut c, 0.8);
    for (chair, at) in [("Volná", vec3(10.0, 0.0, 10.0)), ("V rohu", vec3(-28.0, 0.0, 10.0))] {
        c.send(&C2S::Chat(chair.into()));
        step(&mut c, 0.5);
        assert!(c.seat(c.me.unwrap()).is_some(), "{chair}: hráč nesedí");
        c.send(&C2S::Stand);
        step(&mut c, 0.8);
        assert!(c.seat(c.me.unwrap()).is_none());
        let feet = c.ctl.as_ref().unwrap().feet;
        assert!(feet.distance(at) < 5.0 && feet.x > -29.5, "{chair}: hráč vstal na {feet}");
    }
}

/// Hodiny a počasí běží na serveru, takže všichni hráči vidí totéž, i ten, kdo přijde později.
#[test]
fn everyone_sees_the_same_sky() {
    let mut place = places::builtin().iter().find(|p| p.id == "namesti").unwrap().dm();
    let l = place.service(Class::Lighting);
    place.put(l, Prop::ClockTime, Value::Num(17.0));
    place.put(l, Prop::DayLength, Value::Num(0.5));
    place.put(l, Prop::WeatherMinutes, Value::Num(0.05));
    // Z jasna může vyjít znovu jasno, po bouřce ale vždycky přijde něco jiného.
    place.put(l, Prop::Weather, Value::Enum(goxx_core::weather::STORM));
    let h = server::start(ServerConfig { place, place_id: "namesti".into(), port: 0, lan: false, max_players: 4, save_dir: None, host_name: "t".into() }).unwrap();
    let sky = |c: &GameClient| {
        let l = c.dm.get(c.dm.service(Class::Lighting)).unwrap();
        (l.num(Prop::ClockTime) as f64, l.enumv(Prop::Weather))
    };
    let lit = |c: &GameClient| c.dm.iter().filter(|i| i.name == "Světlo" && c.dm.children(i.id).iter().any(|k| c.dm.get(*k).is_some_and(|k| k.class == Class::PointLight && k.num(Prop::Brightness) > 1.0))).count();
    let mut a = join(&h, "Ranní");
    spawned(&mut a);
    let mut kinds = std::collections::HashSet::new();
    let night = play(&mut a, 12.0, |c| {
        kinds.insert(sky(c).1);
        (lit(c) < 8 || kinds.len() < 2).then(Input::default)
    });
    assert!(night, "lampy svítí jen {} z 8, počasí {kinds:?}, hodina {}", lit(&a), sky(&a).0);
    let mut b = join(&h, "Pozdní");
    let (mut same, mut all, mut last) = (0, 0, sky(&a).0);
    let (mut now, start) = (Instant::now(), Instant::now());
    while now - start < Duration::from_secs(7) {
        std::thread::sleep(Duration::from_millis(10));
        let dt = now.elapsed().as_secs_f32();
        now = Instant::now();
        for c in [&mut a, &mut b] {
            c.update(dt, Input::default());
        }
        let (x, w) = sky(&a);
        let step = (x - last).rem_euclid(24.0);
        assert!(step < 0.6 + 1.6 * dt as f64 || step > 23.9, "hodiny skočily z {last} na {x}");
        last = x;
        // Nový hráč nejdřív dostane svět a srovná si hodiny, potom už musí vidět totéž.
        if now - start < Duration::from_secs(4) {
            continue;
        }
        let (y, v) = sky(&b);
        let off = (x - y).rem_euclid(24.0);
        all += 1;
        same += (off.min(24.0 - off) < 0.35 && w == v) as u32;
    }
    assert!(all > 20 && same * 10 >= all * 9, "obloha se shoduje jen {same}krát z {all}: {:?} a {:?}", sky(&a), sky(&b));
    no_errors(&h);
}
