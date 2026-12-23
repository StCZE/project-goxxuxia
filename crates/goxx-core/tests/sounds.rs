//! Zvuky vložené do hry od serveru až k hráčům.

use goxx_core::avatar::Avatar;
use goxx_core::client::{ClientEvent, GameClient};
use goxx_core::controller::Input;
use goxx_core::net::{C2S, MAX_C2S, S2C, encode, read_msg};
use goxx_core::server::{self, Level, ServerConfig, ServerHandle};
use goxx_core::sound::{Clip, ClipInfo, License, Tone};
use goxx_core::{Class, Dm, Prop, Value};
use std::io::Write;
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// Soubor s platným začátkem a obsahem, který se pozná.
fn file(n: usize) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WAVE".to_vec();
    b.extend((0..n).map(|i| (i * 7 + i / 251) as u8));
    b
}
fn clip(name: &str, license: License, data: Vec<u8>) -> Clip {
    let info = ClipInfo { name: name.into(), license, author: "Ada".into(), source: "https://example.org/zvuk".into(), seconds: 12.0, end: 12.0, size: data.len() as u32, ..ClipInfo::default() };
    Clip { info, data: data.into() }
}
/// Hra se zvukem dokola a se skriptem, který pouští druhý zvuk.
fn place(script: &str) -> Dm {
    let mut dm = Dm::new();
    assert!(dm.add_sound(clip("Hudba", License::By, file(700_000))));
    assert!(dm.add_sound(clip("Dveře", License::Own, file(100))));
    let ws = dm.workspace();
    dm.create_in(Class::SpawnLocation, "Start", ws);
    let s = dm.create_in(Class::Sound, "Kapela", ws);
    dm.put(s, Prop::SoundFile, Value::Str("Hudba".into()));
    dm.put(s, Prop::Looped, Value::Bool(true));
    dm.put(s, Prop::Playing, Value::Bool(true));
    let d = dm.create_in(Class::Sound, "Vrzání", ws);
    dm.put(d, Prop::SoundFile, Value::Str("Dveře".into()));
    let sss = dm.service(Class::ServerScriptService);
    let x = dm.create_in(Class::Script, "Main", sss);
    dm.put(x, Prop::Source, Value::Str(script.into()));
    // Hráči dostanou hru přesně tak, jak se uložila do souboru.
    Dm::from_json(&dm.to_json().to_string()).unwrap()
}
fn serve(place: Dm, lan: bool) -> Result<ServerHandle, String> {
    server::start(ServerConfig { place, place_id: "zvuky".into(), port: 0, lan, max_players: 4, save_dir: None, host_name: "test".into() })
}
fn join(port: u16, name: &str) -> GameClient {
    GameClient::connect(&format!("127.0.0.1:{port}"), name, &Avatar::default()).unwrap()
}
fn until(c: &mut GameClient, secs: f32, mut ok: impl FnMut(&mut GameClient) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs_f32(secs);
    while Instant::now() < end {
        c.update(0.008, Input::default());
        if ok(c) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    false
}
fn whole(c: &GameClient) -> bool {
    c.dm.sounds.len() == 2 && c.dm.sounds.iter().all(|s| !s.data.is_empty())
}

#[test]
fn every_player_gets_the_sounds_once() {
    let dm = place("print('nic')");
    let h = serve(dm.clone(), false).unwrap();
    let mut a = join(h.port, "Anna");
    let mut b = join(h.port, "Bara");
    for c in [&mut a, &mut b] {
        assert!(until(c, 5.0, |c| c.ctl.is_some()), "hráč je ve hře dřív, než zvuky dorazí");
        assert_eq!(c.dm.sounds[0].info, dm.sounds[0].info, "údaje o autorovi zná hráč i bez souboru");
        assert!(c.dm.sounds.iter().all(|s| s.data.is_empty()));
        c.want_sounds();
        assert!(until(c, 10.0, |c| whole(c)));
        assert!(c.dm.sounds == dm.sounds, "soubor dorazil bajt po bajtu stejný");
        assert_eq!(c.events.drain(..).filter(|e| matches!(e, ClientEvent::Clip(_))).count(), 2);
        // Hudba dokola je vidět ve světě, takže začne hrát i tomu, kdo přišel později.
        let s = c.dm.find_child(c.dm.workspace(), "Kapela").unwrap();
        assert!(c.dm.get(s).unwrap().bool(Prop::Playing) && c.dm.tone(s) == Some(Tone::File(0)));
        // Druhá žádost už nic nepřinese.
        c.want_sounds();
        c.send(&C2S::WantSounds);
        assert!(!until(c, 0.5, |c| c.events.drain(..).any(|e| matches!(e, ClientEvent::Clip(_)))));
        assert!(c.closed.is_none());
    }
}

#[test]
fn scripts_play_loop_and_stop() {
    let h = serve(
        place(
            "local w = workspace
             game:GetService('Players').PlayerAdded:Connect(function(p)
                 p.Chatted:Connect(function(t)
                     if t == 'dveře' then w['Vrzání']:Play()
                     elseif t == 'ticho' then w.Kapela:Stop() w['Vrzání']:Stop()
                     elseif t == 'znovu' then w.Kapela:Play()
                     elseif t == 'jméno' then w:PlaySound('Dveře', Vector3.new(1, 2, 3))
                     elseif t == 'chyba' then
                         print(pcall(function() w:PlaySound('Neznámý') end))
                         w['Vrzání'].SoundFile = 'Neznámý'
                         print(pcall(function() w['Vrzání']:Play() end))
                     end
                 end)
             end)",
        ),
        false,
    )
    .unwrap();
    let mut c = join(h.port, "Anna");
    assert!(until(&mut c, 5.0, |c| c.ctl.is_some()));
    let id = |c: &GameClient, n: &str| c.dm.find_child(c.dm.workspace(), n).unwrap();
    let (band, door) = (id(&c, "Kapela"), id(&c, "Vrzání"));
    let on = |c: &GameClient| c.dm.get(band).unwrap().bool(Prop::Playing);
    let say = |c: &GameClient, t: &str| c.send(&C2S::Chat(t.into()));
    say(&c, "dveře");
    assert!(until(&mut c, 3.0, |c| c.events.drain(..).any(|e| matches!(e, ClientEvent::Sound { tone: Tone::File(1), pos: None, of, .. } if of == Some(door)))));
    say(&c, "ticho");
    assert!(until(&mut c, 3.0, |c| c.events.drain(..).any(|e| matches!(e, ClientEvent::SoundStop(i) if i == door)) && !on(c)));
    say(&c, "znovu");
    assert!(until(&mut c, 3.0, |c| on(c)));
    say(&c, "jméno");
    assert!(until(&mut c, 3.0, |c| c.events.drain(..).any(|e| matches!(e, ClientEvent::Sound { tone: Tone::File(1), pos: Some(p), .. } if p.z == 3.0))));
    say(&c, "chyba");
    let mut log = vec![];
    until(&mut c, 1.5, |_| {
        log.extend(h.log.try_iter().filter(|l| l.1.contains("Neznámý")).map(|l| l.1));
        log.len() == 2
    });
    assert!(log.len() == 2 && log.iter().all(|l| l.starts_with("false") && l.contains("neexistuje")), "{log:?}");
}

#[test]
fn unknown_origin_stays_at_home() {
    let mut dm = place("");
    assert!(dm.add_sound(clip("Odněkud", License::Unknown, file(10))));
    assert!(serve(dm.clone(), true).is_err_and(|e| e.contains("Odněkud") && e.contains("neznámý původ")));
    // Sám pro sebe si ji autor pustit může.
    let h = serve(dm, false).unwrap();
    let mut c = join(h.port, "Anna");
    assert!(until(&mut c, 5.0, |c| c.ctl.is_some()) && c.dm.sounds.len() == 3);
    assert!(h.log.try_iter().all(|l| l.0 != Level::Error));
}

/// Cizí server si může vymýšlet: posílá víc, než ohlásil, cizí čísla a data, o která nikdo nestál.
#[test]
fn lying_server_cannot_flood_the_client() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut send = |m: S2C| s.write_all(&encode(&m)).unwrap();
        let info = |name: &str, size: usize| ClipInfo { name: name.into(), size: size as u32, seconds: f32::NAN, ..ClipInfo::default() };
        send(S2C::SoundData { n: 0, part: vec![1; 50] });
        let mut list = vec![info("a", 100), info("obr", 900 << 20), info(&"x".repeat(9000), 10), info("b", 40)];
        list.extend((0..500).map(|_| info("", 1)));
        send(S2C::Sounds(list));
        let mut r = s.try_clone().unwrap();
        while !matches!(read_msg::<C2S>(&mut r, MAX_C2S).unwrap(), C2S::WantSounds) {}
        let mut send = |m: S2C| s.write_all(&encode(&m)).unwrap();
        for (n, k) in [(0, 60), (0, 60), (1, 1000), (77, 5), (3, 40), (3, 40), (9999, 1)] {
            send(S2C::SoundData { n, part: vec![7; k] });
        }
        std::thread::sleep(Duration::from_millis(600));
    });
    let mut c = join(port, "Anna");
    assert!(until(&mut c, 3.0, |c| !c.dm.sounds.is_empty()));
    assert_eq!(c.dm.sounds.len(), goxx_core::sound::MAX_COUNT);
    assert!(c.dm.sounds.iter().all(|s| s.info.name.chars().count() <= 40 && s.info.seconds == 0.0));
    c.want_sounds();
    assert!(until(&mut c, 3.0, |c| !c.dm.sounds[3].data.is_empty()));
    until(&mut c, 0.3, |_| false);
    assert!(c.dm.sounds[0].data.is_empty() && c.dm.sounds[1].data.is_empty(), "přetečení i obří soubor se zahodí");
    assert_eq!(c.dm.sounds[3].data.len(), 40);
    assert_eq!(c.events.iter().filter(|e| matches!(e, ClientEvent::Clip(_))).count(), 1);
    t.join().unwrap();
}
