//! Síťový protokol: zprávy, rámcování přes TCP a hledání serverů v místní síti.

use crate::avatar::Avatar;
use crate::controller::CharState;
use crate::dm::{Class, Id, Prop, Value};
use crate::math::CF;
use crate::sound::{ClipInfo, Tone};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::time::{Duration, Instant};

pub const PROTOCOL: u32 = 7;
pub const DEFAULT_PORT: u16 = 53640;
const DISCOVERY_PORTS: std::ops::Range<u16> = 53650..53658;
const QUERY: &[u8] = b"GOXX-HLEDAM-1";
/// Limity velikosti zprávy: klient smí serveru poslat jen malé zprávy.
pub const MAX_C2S: usize = 64 * 1024;
pub const MAX_S2C: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum C2S {
    Hello { protocol: u32, name: String, avatar: Avatar },
    State { seq: u32, pos: Vec3, yaw: f32, vel: Vec3, state: CharState },
    Chat(String),
    Click(Id),
    Equip(Option<Id>),
    Activate(Vec3),
    Reset,
    Ping(u32),
    /// Žádost o přátelství; `yes: false` odmítne čekající žádost od hráče.
    Friend { to: Id, yes: bool },
    /// Hlášení pro toho, kdo server spustil. `who: None` = hlášení na hru samotnou.
    Report { who: Option<Id>, reason: u8, text: String },
    /// Vyhození hráče, platí jen od hostitele.
    Kick(Id),
    /// Poloha řízeného auta (rámec sedačky řidiče).
    Drive { seq: u32, seat: Id, cf: CF },
    /// Vstát ze sedačky.
    Stand,
    /// Zavření panelu s textem; `ok` = hráč stiskl tlačítko, ne křížek.
    Panel { id: String, ok: bool },
    /// Pustit emote podle příkazu z [`crate::emote::EMOTES`].
    Emote(String),
    /// Hráč chce slyšet zvuky vložené do hry; server mu je pošle jen jednou.
    WantSounds,
}

/// Důvody hlášení; po síti se posílá pořadí.
pub const REASONS: [&str; 6] = ["Urážky a šikana", "Podvádění", "Nevhodný chat", "Nevhodné jméno", "Nevhodná hra", "Něco jiného"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstMsg {
    pub id: Id,
    pub class: Class,
    pub name: String,
    pub parent: Option<Id>,
    pub props: Vec<(Prop, Value)>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CharMsg {
    pub player: Id,
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub state: CharState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum S2C {
    /// `host`: hráč je u počítače, na kterém server běží.
    Welcome { player: Id, place: String, host: bool },
    Tree(Vec<InstMsg>),
    Remove(Vec<Id>),
    Props(Vec<(Id, Prop, Value)>),
    Names(Vec<(Id, String)>),
    Parents(Vec<(Id, Option<Id>)>),
    Motion { time: f32, parts: Vec<(Id, Vec3, [i16; 4])>, chars: Vec<CharMsg> },
    /// Přesun vlastní postavy, nebo auta, které hráč řídí (`car` = sedačka řidiče).
    Teleport { seq: u32, cf: CF, car: Option<Id> },
    Launch(Vec3),
    Chat { from: String, text: String },
    /// Zvuk, který jednou zazní. `of` je objekt Sound, který ho pustil a smí ho zastavit.
    Sound { tone: Tone, pos: Option<Vec3>, volume: f32, pitch: f32, range: f32, of: Option<Id> },
    Boom { pos: Vec3, radius: f32 },
    ToolUsed(Id),
    Badge { id: String, title: String, reward: u32 },
    Notice(String),
    Kick(String),
    Pong(u32),
    FriendAsk(Id),
    FriendOk(Id),
    /// Vyskakovací odměna v rohu obrazovky („+10“).
    Popup { text: String, color: [f32; 3] },
    /// Panel s textem a tlačítkem; prázdný text ho zavře.
    Panel { id: String, title: String, text: String, button: String },
    /// Ukazatel k místu ve světě.
    Mark { pos: Option<Vec3>, text: String },
    /// Zabalené bloky terénu; prázdná data = blok zmizel.
    Terrain(Vec<(crate::terrain::Key, Vec<u8>)>),
    /// Něco spadlo do vody.
    Splash { pos: Vec3, speed: f32 },
    /// Údaje o zvucích vložených do hry, bez souborů.
    Sounds(Vec<ClipInfo>),
    /// Další kousek souboru zvuku číslo `n`.
    SoundData { n: u16, part: Vec<u8> },
    /// Utišit všechno, co pustil objekt Sound.
    SoundStop(Id),
}

pub fn pack_quat(q: Quat) -> [i16; 4] {
    [q.x, q.y, q.z, q.w].map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
}
pub fn unpack_quat(q: [i16; 4]) -> Quat {
    let f = q.map(|v| v as f32 / 32767.0);
    let q = Quat::from_xyzw(f[0], f[1], f[2], f[3]);
    if q.length_squared() > 0.5 { q.normalize() } else { Quat::IDENTITY }
}

pub fn encode<T: Serialize>(m: &T) -> Vec<u8> {
    let mut v = vec![0u8; 4];
    let body = postcard::to_stdvec(m).expect("zprávu lze vždy zakódovat");
    v.extend_from_slice(&body);
    v[..4].copy_from_slice(&(body.len() as u32).to_le_bytes());
    v
}

pub fn read_msg<T: DeserializeOwned>(s: &mut impl Read, max: usize) -> io::Result<T> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "příliš velká zpráva"));
    }
    let mut buf = vec![0; len];
    s.read_exact(&mut buf)?;
    postcard::from_bytes(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// Fronta zpráv k odeslání, která ví, kolik bajtů v ní čeká.
pub struct Outbox {
    tx: SyncSender<Arc<Vec<u8>>>,
    waiting: Arc<AtomicUsize>,
}
impl Outbox {
    /// Vrací false, když je fronta plná nebo spojení skončilo.
    pub fn send(&self, b: Arc<Vec<u8>>) -> bool {
        let n = b.len();
        self.waiting.fetch_add(n, Ordering::Relaxed);
        let ok = self.tx.try_send(b).is_ok();
        if !ok {
            self.waiting.fetch_sub(n, Ordering::Relaxed);
        }
        ok
    }
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::Relaxed)
    }
}

/// Spustí zapisovací vlákno. Fronta je omezená, takže pomalý protějšek nezahltí paměť.
pub fn spawn_writer(mut s: TcpStream, depth: usize) -> Outbox {
    let (tx, rx) = sync_channel::<Arc<Vec<u8>>>(depth);
    let waiting = Arc::new(AtomicUsize::new(0));
    let left = waiting.clone();
    std::thread::spawn(move || {
        while let Ok(b) = rx.recv() {
            let ok = s.write_all(&b).is_ok();
            left.fetch_sub(b.len(), Ordering::Relaxed);
            if !ok {
                break;
            }
        }
        let _ = s.shutdown(std::net::Shutdown::Both);
    });
    Outbox { tx, waiting }
}

/// Klientská strana spojení.
pub struct ClientConn {
    tx: Outbox,
    pub rx: Receiver<Result<S2C, String>>,
}

impl ClientConn {
    pub fn connect(addr: &str, name: &str, avatar: &Avatar) -> Result<ClientConn, String> {
        use std::net::ToSocketAddrs;
        let addr = if addr.contains(':') { addr.to_string() } else { format!("{addr}:{DEFAULT_PORT}") };
        let targets = addr.to_socket_addrs().map_err(|e| format!("neplatná adresa: {e}"))?;
        let mut last = "adresa nenalezena".to_string();
        for t in targets {
            match TcpStream::connect_timeout(&t, Duration::from_secs(5)) {
                Ok(s) => return Self::start(s, name, avatar),
                Err(e) => last = e.to_string(),
            }
        }
        Err(format!("nejde se připojit: {last}"))
    }
    fn start(s: TcpStream, name: &str, avatar: &Avatar) -> Result<ClientConn, String> {
        s.set_nodelay(true).ok();
        let mut rs = s.try_clone().map_err(|e| e.to_string())?;
        let tx = spawn_writer(s, 1024);
        let (itx, rx): (Sender<Result<S2C, String>>, _) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            loop {
                match read_msg::<S2C>(&mut rs, MAX_S2C) {
                    Ok(m) => {
                        if itx.send(Ok(m)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = itx.send(Err(format!("spojení se serverem skončilo ({})", e.kind())));
                        break;
                    }
                }
            }
        });
        let c = ClientConn { tx, rx };
        c.send(&C2S::Hello { protocol: PROTOCOL, name: name.into(), avatar: avatar.clone() });
        Ok(c)
    }
    pub fn send(&self, m: &C2S) {
        let _ = self.tx.send(Arc::new(encode(m)));
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LanInfo {
    pub place: String,
    pub host: String,
    pub players: u32,
    pub max_players: u32,
    pub port: u16,
    #[serde(default)]
    pub addr: String,
    /// Kdo na serveru je; seznam se zkracuje, aby se odpověď vešla do paketu.
    #[serde(default)]
    pub names: Vec<String>,
}

/// Odpovídač pro hledání v LAN.
pub struct Beacon(UdpSocket);
impl Beacon {
    pub fn open() -> Option<Beacon> {
        DISCOVERY_PORTS.clone().find_map(|p| {
            let s = UdpSocket::bind(("0.0.0.0", p)).ok()?;
            s.set_nonblocking(true).ok()?;
            Some(Beacon(s))
        })
    }
    pub fn poll(&self, info: &LanInfo) {
        let mut b = [0u8; 64];
        for _ in 0..16 {
            let Ok((n, from)) = self.0.recv_from(&mut b) else { break };
            if &b[..n] == QUERY {
                let _ = self.0.send_to(&serde_json::to_vec(info).unwrap_or_default(), from);
            }
        }
    }
}

/// Najde servery v místní síti (blokuje po dobu `wait`).
pub fn discover(wait: Duration) -> Vec<LanInfo> {
    let mut out: Vec<LanInfo> = vec![];
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return out };
    let _ = s.set_broadcast(true);
    let _ = s.set_read_timeout(Some(Duration::from_millis(80)));
    for p in DISCOVERY_PORTS {
        let _ = s.send_to(QUERY, ("255.255.255.255", p));
        let _ = s.send_to(QUERY, ("127.0.0.1", p));
    }
    let end = Instant::now() + wait;
    let mut b = [0u8; 2048];
    while Instant::now() < end {
        let Ok((n, from)) = s.recv_from(&mut b) else { continue };
        let Ok(mut i) = serde_json::from_slice::<LanInfo>(&b[..n]) else { continue };
        i.addr = SocketAddr::new(from.ip(), i.port).to_string();
        // Vlastní server odpoví přes loopback i přes síťovou kartu; ukázat jen jednou.
        if !out.iter().any(|o| o.port == i.port && o.host == i.host && o.place == i.place) {
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_roundtrip_and_limit() {
        let m = C2S::Chat("Ahoj světe".into());
        let b = encode(&m);
        let back: C2S = read_msg(&mut &b[..], MAX_C2S).unwrap();
        assert!(matches!(back, C2S::Chat(t) if t == "Ahoj světe"));
        assert!(read_msg::<C2S>(&mut &b[..], 3).is_err());
        assert!(read_msg::<C2S>(&mut &[4u8, 0, 0, 0, 255, 255, 255, 255][..], MAX_C2S).is_err());
    }
    #[test]
    fn quat_packing() {
        let q = Quat::from_rotation_y(1.234);
        assert!(unpack_quat(pack_quat(q)).dot(q).abs() > 0.99999);
        assert_eq!(unpack_quat([0; 4]), Quat::IDENTITY);
    }
}
