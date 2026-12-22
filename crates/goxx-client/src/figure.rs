//! Postavička: kostra, animace a předměty z katalogu.

use crate::mesh::Mesh;
use crate::moves::{self, Rig};
use crate::render::{Frame, Inst, lin};
use goxx_core::avatar::{Avatar, Outfit};
use goxx_core::controller::CharState;
use goxx_core::{CF, Vec3, math::rgb, vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const MAT_PLASTIC: f32 = 1.0;
const MAT_METAL: f32 = 6.0;
const MAT_NEON: f32 = 7.0;
const MAT_FACE: f32 = 20.0;
const MAT_SHIRT: f32 = 21.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Hat,
    Face,
    Back,
}

/// Jeden díl předmětu: tvar, posun, velikost, natočení ve stupních, barva, materiál.
type Piece = (Mesh, [f32; 3], [f32; 3], [f32; 3], u32, f32);

pub struct Item {
    pub id: u16,
    pub name: &'static str,
    pub price: u32,
    pub slot: Slot,
    pieces: &'static [Piece],
}

use Mesh::{Ball, Cube, Cylinder as Cyl, Round, Wedge};
const Z: [f32; 3] = [0.0; 3];
/// Klobouky mají střed v temeni hlavy, brýle ve středu hlavy, věci na záda ve středu zad.
pub const ITEMS: &[Item] = &[
    Item { id: 1, name: "Kšiltovka", price: 0, slot: Slot::Hat, pieces: &[
        (Ball, [0.0, -0.05, 0.0], [1.42, 0.95, 1.42], Z, 0xE0533D, 0.0),
        (Round, [0.0, -0.13, -0.82], [1.1, 0.12, 0.8], [-8.0, 0.0, 0.0], 0xB23A28, 0.0),
        (Ball, [0.0, 0.42, 0.0], [0.18, 0.12, 0.18], Z, 0xFFFFFF, 0.0),
    ] },
    Item { id: 2, name: "Cylindr", price: 60, slot: Slot::Hat, pieces: &[
        (Cyl, [0.0, 0.02, 0.0], [1.95, 0.1, 1.95], Z, 0x24262C, 1.0),
        (Cyl, [0.0, 0.62, 0.0], [1.25, 1.2, 1.25], Z, 0x24262C, 1.0),
        (Cyl, [0.0, 0.22, 0.0], [1.28, 0.24, 1.28], Z, 0xC7402F, 1.0),
    ] },
    Item { id: 3, name: "Královská koruna", price: 400, slot: Slot::Hat, pieces: &[
        (Cyl, [0.0, 0.12, 0.0], [1.3, 0.34, 1.3], Z, 0xFFC93C, MAT_METAL),
        (Cube, [0.52, 0.42, 0.0], [0.12, 0.34, 0.26], Z, 0xFFC93C, MAT_METAL),
        (Cube, [-0.52, 0.42, 0.0], [0.12, 0.34, 0.26], Z, 0xFFC93C, MAT_METAL),
        (Cube, [0.0, 0.42, 0.52], [0.26, 0.34, 0.12], Z, 0xFFC93C, MAT_METAL),
        (Cube, [0.0, 0.42, -0.52], [0.26, 0.34, 0.12], Z, 0xFFC93C, MAT_METAL),
        (Ball, [0.0, 0.2, -0.65], [0.22, 0.22, 0.14], Z, 0xE0342D, MAT_NEON),
        (Ball, [0.65, 0.2, 0.0], [0.14, 0.2, 0.2], Z, 0x2F8FE0, MAT_NEON),
        (Ball, [-0.65, 0.2, 0.0], [0.14, 0.2, 0.2], Z, 0x2F8FE0, MAT_NEON),
    ] },
    Item { id: 4, name: "Dopravní kužel", price: 35, slot: Slot::Hat, pieces: &[
        (Round, [0.0, 0.04, 0.0], [1.5, 0.12, 1.5], Z, 0xF26B21, 0.0),
        (Cyl, [0.0, 0.28, 0.0], [1.0, 0.4, 1.0], Z, 0xF26B21, 0.0),
        (Cyl, [0.0, 0.62, 0.0], [0.76, 0.34, 0.76], Z, 0xFFFFFF, 0.0),
        (Cyl, [0.0, 0.94, 0.0], [0.52, 0.34, 0.52], Z, 0xF26B21, 0.0),
        (Cyl, [0.0, 1.22, 0.0], [0.3, 0.26, 0.3], Z, 0xF26B21, 0.0),
    ] },
    Item { id: 5, name: "Kuchařská čepice", price: 45, slot: Slot::Hat, pieces: &[
        (Cyl, [0.0, 0.2, 0.0], [1.28, 0.46, 1.28], Z, 0xFFFFFF, 1.0),
        (Ball, [0.0, 0.72, 0.0], [1.6, 0.9, 1.6], Z, 0xFAFAFA, 1.0),
        (Ball, [0.38, 0.82, 0.1], [0.9, 0.7, 0.9], Z, 0xFFFFFF, 1.0),
        (Ball, [-0.32, 0.86, -0.15], [0.9, 0.7, 0.9], Z, 0xFFFFFF, 1.0),
    ] },
    Item { id: 6, name: "Čarodějný klobouk", price: 120, slot: Slot::Hat, pieces: &[
        (Cyl, [0.0, 0.03, 0.0], [2.2, 0.1, 2.2], Z, 0x4B3A8C, 1.0),
        (Cyl, [0.0, 0.32, 0.0], [1.2, 0.55, 1.2], Z, 0x4B3A8C, 1.0),
        (Cyl, [0.0, 0.78, 0.04], [0.86, 0.5, 0.86], [6.0, 0.0, 0.0], 0x4B3A8C, 1.0),
        (Cyl, [0.0, 1.2, 0.13], [0.52, 0.46, 0.52], [14.0, 0.0, 0.0], 0x4B3A8C, 1.0),
        (Cyl, [0.0, 1.53, 0.27], [0.26, 0.36, 0.26], [28.0, 0.0, 0.0], 0x4B3A8C, 1.0),
        (Cyl, [0.0, 0.18, 0.0], [1.24, 0.18, 1.24], Z, 0xF2B632, MAT_NEON),
    ] },
    Item { id: 7, name: "Dračí rohy", price: 90, slot: Slot::Hat, pieces: &[
        (Cyl, [0.5, 0.1, 0.0], [0.34, 0.5, 0.34], [0.0, 0.0, -35.0], 0xEFE6D0, 1.0),
        (Cyl, [0.74, 0.44, 0.0], [0.24, 0.42, 0.24], [0.0, 0.0, -10.0], 0xEFE6D0, 1.0),
        (Cyl, [0.76, 0.76, 0.0], [0.13, 0.32, 0.13], [0.0, 0.0, 14.0], 0xD9C9A0, 1.0),
        (Cyl, [-0.5, 0.1, 0.0], [0.34, 0.5, 0.34], [0.0, 0.0, 35.0], 0xEFE6D0, 1.0),
        (Cyl, [-0.74, 0.44, 0.0], [0.24, 0.42, 0.24], [0.0, 0.0, 10.0], 0xEFE6D0, 1.0),
        (Cyl, [-0.76, 0.76, 0.0], [0.13, 0.32, 0.13], [0.0, 0.0, -14.0], 0xD9C9A0, 1.0),
    ] },
    Item { id: 8, name: "Svatozář", price: 150, slot: Slot::Hat, pieces: &[
        (Round, [0.0, 0.62, 0.55], [0.95, 0.12, 0.16], Z, 0xFFE27A, MAT_NEON),
        (Round, [0.0, 0.62, -0.55], [0.95, 0.12, 0.16], Z, 0xFFE27A, MAT_NEON),
        (Round, [0.55, 0.62, 0.0], [0.16, 0.12, 0.95], Z, 0xFFE27A, MAT_NEON),
        (Round, [-0.55, 0.62, 0.0], [0.16, 0.12, 0.95], Z, 0xFFE27A, MAT_NEON),
    ] },
    Item { id: 9, name: "Květináč", price: 25, slot: Slot::Hat, pieces: &[
        (Cyl, [0.0, 0.3, 0.0], [1.0, 0.6, 1.0], Z, 0xB8603A, 0.0),
        (Cyl, [0.0, 0.62, 0.0], [1.2, 0.2, 1.2], Z, 0xB8603A, 0.0),
        (Cyl, [0.0, 0.73, 0.0], [1.0, 0.04, 1.0], Z, 0x4A3323, 0.0),
        (Cyl, [0.0, 1.05, 0.0], [0.1, 0.7, 0.1], Z, 0x3F8F3A, 0.0),
        (Ball, [0.0, 1.5, 0.0], [0.34, 0.34, 0.34], Z, 0xFFD23C, 0.0),
        (Ball, [0.26, 1.5, 0.0], [0.34, 0.3, 0.2], Z, 0xF26FA0, 0.0),
        (Ball, [-0.26, 1.5, 0.0], [0.34, 0.3, 0.2], Z, 0xF26FA0, 0.0),
        (Ball, [0.0, 1.76, 0.0], [0.3, 0.34, 0.2], Z, 0xF26FA0, 0.0),
        (Ball, [0.0, 1.24, 0.0], [0.3, 0.34, 0.2], Z, 0xF26FA0, 0.0),
    ] },
    Item { id: 10, name: "Sluchátka", price: 80, slot: Slot::Hat, pieces: &[
        (Round, [0.0, 0.1, 0.0], [1.5, 0.14, 0.24], Z, 0x2A2D33, 1.0),
        (Round, [0.72, -0.28, 0.0], [0.14, 0.72, 0.22], Z, 0x2A2D33, 1.0),
        (Round, [-0.72, -0.28, 0.0], [0.14, 0.72, 0.22], Z, 0x2A2D33, 1.0),
        (Cyl, [0.76, -0.62, 0.0], [0.66, 0.24, 0.66], [0.0, 0.0, 90.0], 0x2FA6A0, MAT_NEON),
        (Cyl, [-0.76, -0.62, 0.0], [0.66, 0.24, 0.66], [0.0, 0.0, 90.0], 0x2FA6A0, MAT_NEON),
    ] },
    Item { id: 11, name: "Sluneční brýle", price: 30, slot: Slot::Face, pieces: &[
        (Round, [0.31, 0.13, -0.66], [0.52, 0.3, 0.08], Z, 0x16181C, 9.0),
        (Round, [-0.31, 0.13, -0.66], [0.52, 0.3, 0.08], Z, 0x16181C, 9.0),
        (Cube, [0.0, 0.2, -0.66], [0.2, 0.06, 0.06], Z, 0x16181C, 1.0),
        (Cube, [0.6, 0.19, -0.3], [0.1, 0.08, 0.74], Z, 0x16181C, 1.0),
        (Cube, [-0.6, 0.19, -0.3], [0.1, 0.08, 0.74], Z, 0x16181C, 1.0),
    ] },
    Item { id: 12, name: "Knír", price: 20, slot: Slot::Face, pieces: &[
        (Round, [0.18, -0.06, -0.66], [0.38, 0.13, 0.12], [0.0, 0.0, -16.0], 0x4A2E1E, 0.0),
        (Round, [-0.18, -0.06, -0.66], [0.38, 0.13, 0.12], [0.0, 0.0, 16.0], 0x4A2E1E, 0.0),
    ] },
    Item { id: 13, name: "Školní batoh", price: 50, slot: Slot::Back, pieces: &[
        (Round, [0.0, 0.05, 0.42], [1.5, 1.6, 0.75], Z, 0x3D7BE0, 0.0),
        (Round, [0.0, -0.25, 0.86], [1.1, 0.8, 0.3], Z, 0x2F62B8, 0.0),
        (Cube, [0.0, 0.45, 0.81], [1.3, 0.08, 0.04], Z, 0xF2B632, 1.0),
    ] },
    Item { id: 14, name: "Hrdinský plášť", price: 110, slot: Slot::Back, pieces: &[
        (Round, [0.0, 0.92, 0.1], [1.9, 0.2, 0.3], Z, 0xF2B632, MAT_METAL),
        (Cube, [0.0, -0.15, 0.24], [1.8, 2.1, 0.08], [-8.0, 0.0, 0.0], 0xC7302F, 0.0),
        (Cube, [0.0, -1.6, 0.53], [1.9, 0.92, 0.08], [-20.0, 0.0, 0.0], 0xC7302F, 0.0),
    ] },
    Item { id: 15, name: "Neonová křídla", price: 600, slot: Slot::Back, pieces: &[
        (Round, [0.95, 0.75, 0.35], [1.7, 0.2, 0.12], [0.0, 18.0, 28.0], 0x54E0C7, MAT_NEON),
        (Round, [-0.95, 0.75, 0.35], [1.7, 0.2, 0.12], [0.0, -18.0, -28.0], 0x54E0C7, MAT_NEON),
        (Wedge, [1.35, 0.35, 0.45], [0.1, 1.5, 1.3], [0.0, 72.0, 0.0], 0xBFF7EC, 9.0),
        (Wedge, [-1.35, 0.35, 0.45], [0.1, 1.5, 1.3], [0.0, -72.0, 0.0], 0xBFF7EC, 9.0),
        (Round, [0.8, 0.1, 0.35], [1.3, 0.14, 0.1], [0.0, 18.0, -6.0], 0x54E0C7, MAT_NEON),
        (Round, [-0.8, 0.1, 0.35], [1.3, 0.14, 0.1], [0.0, -18.0, 6.0], 0x54E0C7, MAT_NEON),
    ] },
];

/// Pracovní oblečení, které hráči navléká skript hry (vlastnost `Outfit`). V obchodě se neprodává.
const UNIFORMS: &[Item] = &[
    Item { id: 101, name: "", price: 0, slot: Slot::Hat, pieces: &[
        (Ball, [0.0, -0.05, 0.0], [1.42, 0.95, 1.42], Z, 0x3D7BE0, 0.0),
        (Round, [0.0, -0.13, -0.82], [1.1, 0.12, 0.8], [-8.0, 0.0, 0.0], 0x2B5CB0, 0.0),
        (Cyl, [0.0, 0.14, -0.62], [0.5, 0.08, 0.5], [68.0, 0.0, 0.0], 0xFFD25E, 1.0),
    ] },
    // Papírová lodička baličů.
    Item { id: 103, name: "", price: 0, slot: Slot::Hat, pieces: &[
        (Round, [0.0, 0.12, 0.0], [1.0, 0.5, 1.5], Z, 0xE8A92C, 0.0),
        (Round, [0.0, 0.02, 0.0], [1.12, 0.26, 1.62], Z, 0xFFF3D6, 0.0),
    ] },
    // Přilba rozvozu.
    Item { id: 104, name: "", price: 0, slot: Slot::Hat, pieces: &[
        (Ball, [0.0, -0.06, 0.05], [1.62, 1.25, 1.66], Z, 0x2FA36B, 1.0),
        (Round, [0.0, 0.42, 0.05], [0.34, 0.34, 1.3], Z, 0xFFFFFF, 1.0),
        (Round, [0.0, -0.22, -0.78], [1.16, 0.34, 0.1], [-14.0, 0.0, 0.0], 0x1D232B, 9.0),
    ] },
    // Přilba skladníků.
    Item { id: 105, name: "", price: 0, slot: Slot::Hat, pieces: &[
        (Ball, [0.0, 0.0, 0.0], [1.5, 1.1, 1.55], Z, 0x9A5BD0, 1.0),
        (Cyl, [0.0, -0.12, -0.06], [1.78, 0.1, 1.86], Z, 0x8248B8, 1.0),
        (Round, [0.0, 0.3, 0.0], [0.24, 0.54, 1.36], Z, 0xB98AE2, 1.0),
    ] },
    // Zástěry a vesty: střed je na zádech trupu, předek je o hloubku trupu dál.
    Item { id: 111, name: "", price: 0, slot: Slot::Back, pieces: APRON_WHITE },
    Item { id: 112, name: "", price: 0, slot: Slot::Back, pieces: APRON_YELLOW },
    Item { id: 113, name: "", price: 0, slot: Slot::Back, pieces: APRON_BLUE },
    Item { id: 114, name: "", price: 0, slot: Slot::Back, pieces: &[
        (Cube, [0.0, 0.38, -1.05], [2.06, 0.2, 0.06], Z, 0xE8F26B, MAT_NEON),
        (Cube, [0.0, -0.3, -1.05], [2.06, 0.2, 0.06], Z, 0xE8F26B, MAT_NEON),
        (Cube, [0.0, 0.38, 0.04], [2.06, 0.2, 0.06], Z, 0xE8F26B, MAT_NEON),
        (Cube, [0.0, -0.3, 0.04], [2.06, 0.2, 0.06], Z, 0xE8F26B, MAT_NEON),
    ] },
];
const APRON_WHITE: &[Piece] = &apron(0xF7F7F4, 0xD9DCE0);
const APRON_YELLOW: &[Piece] = &apron(0xF2BE4A, 0xC98F1C);
const APRON_BLUE: &[Piece] = &apron(0x5C94EE, 0x2B5CB0);
const fn apron(c: u32, dark: u32) -> [Piece; 5] {
    [
        (Round, [0.0, 0.28, -1.05], [1.3, 1.1, 0.08], Z, c, 1.0),
        (Round, [0.0, -0.62, -1.06], [1.9, 0.86, 0.1], Z, c, 1.0),
        (Round, [0.0, -0.62, -1.13], [0.9, 0.4, 0.05], Z, dark, 1.0),
        (Cube, [0.0, -0.24, 0.04], [2.04, 0.14, 0.05], Z, dark, 1.0),
        (Cube, [0.0, -0.24, -1.1], [2.04, 0.14, 0.05], Z, dark, 1.0),
    ]
}

pub fn item(id: u16) -> Option<&'static Item> {
    ITEMS.iter().chain(UNIFORMS).find(|i| i.id == id)
}

/// Vzhled s pracovním oblečením ze hry navrch. Čepice nahradí čepici, brýle a podobné zůstanou.
pub fn dressed(a: &Avatar, outfit: &str) -> Avatar {
    let mut a = a.clone();
    let Some(o) = Outfit::decode(outfit) else { return a };
    let used: Vec<Slot> = o.items.iter().filter_map(|i| item(*i)).map(|i| i.slot).collect();
    a.items.retain(|i| item(*i).is_none_or(|i| !used.contains(&i.slot)));
    a.items.extend(o.items);
    for (to, from) in [(&mut a.torso, o.torso), (&mut a.arms, o.arms), (&mut a.legs, o.legs), (&mut a.shirt_color, o.shirt_color)] {
        *to = from.unwrap_or(*to);
    }
    a.shirt = o.shirt.unwrap_or(a.shirt);
    a.sanitized()
}

pub const FACES: &[(&str, u32)] = &[
    ("Pohodář", 0), ("Smíšek", 0), ("Frajer", 25), ("Údiv", 25), ("Šprýmař", 40), ("Zombík", 120), ("Robot", 90), ("Hvězdné oči", 150),
];
pub const SHIRTS: &[(&str, u32)] = &[
    ("Bez vzoru", 0), ("Goxx", 0), ("Proužky", 0), ("Potrhané", 30), ("Oblek", 80), ("Hvězda", 30), ("Mikina", 40), ("Kostky", 35),
];

/// Stav animace jedné postavy, žije mezi snímky.
#[derive(Clone, Default)]
pub struct Anim {
    phase: f32,
    run: f32,
    air: f32,
    climb: f32,
    hold: f32,
    sit: f32,
    swim: f32,
    /// Sklon těla při plavání (0 = svisle).
    tilt: f32,
    /// Zbývající čas máchnutí nástrojem.
    pub swing: f32,
    time: f32,
    /// Puštěný emote, čas od jeho začátku a jak moc je vidět.
    emote: Option<&'static goxx_core::emote::Emote>,
    since: f32,
    show: f32,
}

pub struct Pose<'a> {
    pub root: CF,
    pub vel: Vec3,
    pub state: CharState,
    pub avatar: &'a Avatar,
    /// Díly drženého nástroje (tvar, rámec vůči ruce, instance).
    pub tool: &'a [(Mesh, CF, Inst)],
    pub alpha: f32,
    /// Příkaz emotu (`dance`), prázdný = žádný.
    pub emote: &'a str,
}

impl Anim {
    pub fn update(&mut self, p: &Pose, dt: f32) {
        let k = |v: &mut f32, to: f32, s: f32| *v += (to - *v) * (1.0 - (-s * dt).exp());
        let speed = vec3(p.vel.x, 0.0, p.vel.z).length();
        self.time += dt;
        self.swing = (self.swing - dt).max(0.0);
        k(&mut self.run, if p.state == CharState::Run { (speed / 16.0).clamp(0.25, 1.35) } else { 0.0 }, 14.0);
        k(&mut self.air, matches!(p.state, CharState::Jump | CharState::Fall) as u8 as f32, 16.0);
        k(&mut self.climb, (p.state == CharState::Climb) as u8 as f32, 16.0);
        k(&mut self.sit, (p.state == CharState::Sit) as u8 as f32, 18.0);
        let swims = p.state == CharState::Swim;
        k(&mut self.swim, swims as u8 as f32, 9.0);
        let to = if swims && p.vel.length() > 2.0 { FRAC_PI_2 - (p.vel.y).atan2(speed.max(0.5)) } else { 0.1 };
        k(&mut self.tilt, to.clamp(0.0, 2.7) * (swims as u8 as f32) * if speed < 2.0 && p.vel.y > 0.0 { 0.0 } else { 1.0 }, 6.0);
        k(&mut self.hold, !p.tool.is_empty() as u8 as f32, 18.0);
        let on = goxx_core::emote::find(p.emote).filter(|_| p.state == CharState::Idle);
        self.since += dt;
        if let Some(e) = on.filter(|e| self.emote.is_none_or(|q| q.cmd != e.cmd)) {
            (self.emote, self.since) = (Some(e), 0.0);
        }
        let shown = on.is_some_and(|e| e.len == 0.0 || self.since < e.len);
        k(&mut self.show, shown as u8 as f32, if shown { 12.0 } else { 16.0 });
        if on.is_none() && self.show < 0.02 {
            self.emote = None;
        }
        self.phase += dt * if self.climb > 0.5 { p.vel.y * 0.75 } else { speed.max(6.0) * 0.62 };
    }

    pub fn draw(&self, p: &Pose, f: &mut Frame) {
        let a = p.avatar;
        let s = self.phase.sin();
        let mix = |x: f32, y: f32, t: f32| x + (y - x) * t;
        let breath = (self.time * 1.8).sin();
        // Úhly končetin: kladné = dopředu/nahoru.
        let mut leg = [s * 0.85 * self.run, -s * 0.85 * self.run];
        let mut arm = [-s * 0.85 * self.run + breath * 0.03, s * 0.85 * self.run - breath * 0.03];
        for (i, l) in leg.iter_mut().enumerate() {
            let dir = if i == 0 { 1.0 } else { -1.0 };
            *l = mix(*l, dir * 0.22, self.air);
            *l = mix(*l, 0.35 + s * dir * 0.5, self.climb);
            *l = mix(*l, FRAC_PI_2, self.sit);
            *l = mix(*l, 0.1 + (self.time * 9.0).sin() * dir * 0.42, self.swim);
        }
        for (i, x) in arm.iter_mut().enumerate() {
            let dir = if i == 0 { 1.0 } else { -1.0 };
            *x = mix(*x, 2.7 + breath * 0.08 * dir, self.air);
            *x = mix(*x, 2.5 - s * dir * 0.45, self.climb);
            *x = mix(*x, 1.05, self.sit);
            // Kraul: ruce se střídají nad hlavou; na místě jen šlapou vodu.
            let lying = (self.tilt / 1.2).clamp(0.0, 1.0);
            let crawl = 1.55 + (self.time * 4.6 + if i == 0 { 0.0 } else { PI }).sin() * 1.45;
            let tread = 0.95 + (self.time * 3.4).sin() * dir * 0.3;
            *x = mix(*x, mix(tread, crawl, lying), self.swim);
        }
        let swing = if self.swing > 0.0 { ((1.0 - self.swing / 0.28) * PI).sin() } else { 0.0 };
        arm[1] = mix(arm[1], FRAC_PI_2 - swing * 1.15 + if swing > 0.0 { 0.5 * (1.0 - swing) } else { 0.0 }, self.hold * (1.0 - self.climb));

        let bob = (self.phase * 2.0).cos().abs() * 0.10 * self.run;
        let out = 0.03 * (1.0 + self.air * 4.0);
        let mut rig = Rig {
            lift: vec3(0.0, bob, 0.0),
            turn: vec3(-0.06 * self.run - self.tilt, 0.0, 0.0),
            bend: 0.0,
            head: vec3(breath * 0.015 + 0.04 * self.run, 0.0, 0.0),
            arm: arm.map(|a| [a, out]),
            leg: leg.map(|l| [l, 0.0]),
        };
        if let Some(m) = self.emote.and_then(|e| moves::pose(e.cmd, self.since)) {
            rig = rig.mix(&m, self.show);
            // Věc v ruce zůstane vepředu.
            rig.arm[1][0] = mix(rig.arm[1][0], arm[1], self.hold);
        }
        let body = p.root * CF::xyz(rig.lift.x, rig.lift.y, rig.lift.z) * CF::angles(rig.turn.x, rig.turn.y, rig.turn.z);
        let top = body * CF::xyz(0.0, -0.6, 0.0) * CF::angles(rig.bend, 0.0, 0.0) * CF::xyz(0.0, 0.6, 0.0);
        let mut put = |m: Mesh, cf: CF, size: Vec3, color: [f32; 3], mat: f32, r: f32, e: [f32; 2]| {
            let mut i = Inst::new(&cf, size, color, mat).round(r).alpha(p.alpha);
            i.extra[1] = e[0];
            i.extra[2] = e[1];
            f.push(m, i);
        };
        let round = Mesh::Round;
        let torso = top * CF::xyz(0.0, 0.4, 0.0);
        let c2 = lin(a.shirt_color).map(|c| (c.powf(1.0 / 2.2) * 255.0).round() as u32);
        let packed = (c2[0] | c2[1] << 8 | c2[2] << 16) as f32;
        put(round, torso, vec3(2.0, 2.0, 1.02), a.torso, MAT_SHIRT, 0.13, [a.shirt as f32, packed]);
        let head = top * CF::xyz(0.0, 1.42, 0.0) * CF::angles(rig.head.x, rig.head.y, rig.head.z) * CF::xyz(0.0, 0.6, 0.0);
        put(round, top * CF::xyz(0.0, 1.42, 0.0), vec3(0.7, 0.2, 0.6), a.head.map(|c| c * 0.88), MAT_PLASTIC, 0.05, [0.0; 2]);
        put(round, head, vec3(1.26, 1.2, 1.26), a.head, MAT_FACE, 0.32, [a.face as f32, 0.0]);
        for i in 0..2 {
            let x = if i == 0 { -1.0 } else { 1.0 };
            // Paže: kloub v rameni, rukáv v barvě trička.
            let sh = top * CF::xyz(x * 1.5, 1.05, 0.0) * CF::angles(rig.arm[i][0], 0.0, x * rig.arm[i][1]);
            put(round, sh * CF::xyz(0.0, -0.68, 0.0), vec3(0.94, 1.96, 0.94), a.arms, MAT_PLASTIC, 0.14, [0.0; 2]);
            put(round, sh * CF::xyz(0.0, -0.06, 0.0), vec3(1.0, 0.82, 1.0), a.torso, MAT_PLASTIC, 0.14, [0.0; 2]);
            let hip = body * CF::xyz(x * 0.505, -0.6, 0.0) * CF::angles(rig.leg[i][0], 0.0, x * rig.leg[i][1]);
            put(round, hip * CF::xyz(0.0, -0.95, 0.0), vec3(0.97, 1.95, 0.97), a.legs, MAT_PLASTIC, 0.12, [0.0; 2]);
            put(round, hip * CF::xyz(0.0, -1.78, -0.07), vec3(1.03, 0.42, 1.18), a.legs.map(|c| c * 0.45), MAT_PLASTIC, 0.12, [0.0; 2]);
        }
        for it in a.items.iter().filter_map(|i| item(*i)) {
            let base = match it.slot {
                Slot::Hat => head * CF::xyz(0.0, 0.6, 0.0),
                Slot::Face => head,
                Slot::Back => torso * CF::xyz(0.0, 0.0, 0.5),
            };
            for (m, o, s, r, c, mat) in it.pieces {
                let l = CF::with_euler_deg(Vec3::from(*o), Vec3::from(*r));
                let rr = if *m == Mesh::Round { 0.06 } else { 0.0 };
                put(*m, base * l, Vec3::from(*s), rgb(*c), *mat, rr, [0.0; 2]);
            }
        }
        if !p.tool.is_empty() {
            // Úchop: konec pravé paže; nástroj míří dopředu, jeho +Y vzhůru.
            let sh = top * CF::xyz(1.5, 1.05, 0.0) * CF::angles(rig.arm[1][0], 0.0, 0.0);
            let grip = sh * CF::xyz(0.0, -1.55, 0.0) * CF::angles(-FRAC_PI_2 - 0.35, 0.0, 0.0);
            for (m, l, i) in p.tool {
                let mut i = *i;
                i.place(&(grip * *l));
                i.at[3] *= p.alpha;
                f.push(*m, i);
            }
        }
    }
}
