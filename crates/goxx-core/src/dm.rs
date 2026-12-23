//! Datový model: strom instancí s vlastnostmi. Vše (svět, hráči, skripty) je instance.

use crate::math::{CF, rgb};
use crate::sound::{self, Clip, Tone};
use crate::terrain::{self, Terrain, Touched};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use std::collections::HashMap;
use std::sync::OnceLock;

pub type Id = u32;

macro_rules! named_enum {
    ($name:ident { $($v:ident),* $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum $name { $($v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub fn name(self) -> &'static str { match self { $($name::$v => stringify!($v)),* } }
            pub fn from_name(s: &str) -> Option<$name> {
                match s { $(stringify!($v) => Some($name::$v),)* _ => None }
            }
        }
    };
}

named_enum!(Class {
    DataModel, Workspace, Players, Lighting, ReplicatedStorage, ServerStorage,
    ServerScriptService, StarterPack, RunService, Teams, Terrain, Debris,
    Part, SpawnLocation, TrussPart, Seat, VehicleSeat, GravityZone, Model, Folder, Script, Tool,
    PointLight, ParticleEmitter, BillboardGui, SurfaceGui, Hint, Sound, ClickDetector,
    Humanoid, Player, Team,
    BoolValue, IntValue, NumberValue, StringValue,
});

named_enum!(Prop {
    Anchored, CanCollide, CFrame, Size, Color, Material, Transparency, Reflectance, Shape,
    Velocity, Friction, Elasticity, Studs, CastShadow, Loose, Rigid,
    Source, Disabled, Enabled, Brightness, Range, Rate, Lifetime, Speed, ParticleSize, Style,
    Text, Offset, MaxDistance, TextSize, SoundId, Volume, Pitch, Value,
    Health, MaxHealth, WalkSpeed, JumpPower, UserId, Avatar, Character, RespawnLocation,
    Gravity, FallHeight, ClockTime, Ambient, FogColor, FogEnd, SkyTop, SkyHorizon, Clouds,
    ToolTip, Cooldown,
    Team, Occupant, MaxSpeed, Torque, TurnSpeed, Face,
    Density, Floats, WaterEnabled, WaterLevel, WaterColor, WaterTransparency, WaveSize, WaveSpeed, GrassBlades,
    Emote, Outfit,
    DayLength, SunSize, SunColor, MoonSize, Stars, SkyImage, SkyAuthor, SkyLicense,
    Weather, WeatherPower, WeatherMinutes, Wind,
    SoundFile, Looped, Playing,
});

pub const MATERIALS: &[&str] = &[
    "Plastic", "SmoothPlastic", "Wood", "Grass", "Brick", "Concrete", "Metal", "Neon", "Ice",
    "Glass", "Sand", "Slate", "Lava", "Water", "Rock", "Ground", "Snow", "Leaves",
];
pub const SHAPES: &[&str] = &["Block", "Ball", "Cylinder", "Wedge"];
pub const FACES: &[&str] = &["Front", "Back", "Left", "Right", "Top", "Bottom"];
pub const PARTICLE_STYLES: &[&str] = &["Fire", "Smoke", "Sparkles"];
pub const SOUNDS: &[&str] = &[
    "click", "coin", "jump", "land", "hit", "boom", "win", "lose", "swing", "pop", "buy",
    "checkpoint", "spring", "alarm", "death", "notify", "engine", "horn", "sizzle", "bell",
    "splash", "dig", "rain", "wind", "thunder", "growl",
    // Tyhle navazují samy na sebe, takže se hodí dokola.
    "waves", "birds", "crickets", "fountain", "fire", "machine", "rumble",
    "music_town", "music_climb", "music_cafe", "music_night",
];

impl Prop {
    /// Povolené názvy hodnot pro výčtové vlastnosti.
    pub fn variants(self) -> &'static [&'static str] {
        match self {
            Prop::Material => MATERIALS,
            Prop::Shape => SHAPES,
            Prop::Style => PARTICLE_STYLES,
            Prop::Face => FACES,
            Prop::SoundId => SOUNDS,
            Prop::Weather => crate::weather::WEATHERS,
            Prop::SkyLicense => crate::weather::LICENSES,
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Bool(bool),
    Num(f64),
    Str(String),
    V3(Vec3),
    CF(CF),
    Color([f32; 3]),
    Enum(u8),
    Ref(Option<Id>),
}

impl Value {
    fn same_kind(&self, o: &Value) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }
    fn is_finite(&self) -> bool {
        match self {
            Value::Num(n) => n.is_finite(),
            Value::V3(v) => v.is_finite(),
            Value::CF(c) => c.is_finite(),
            Value::Color(c) => c.iter().all(|x| x.is_finite()),
            _ => true,
        }
    }
}

fn enum_of(p: Prop, name: &str) -> Value {
    Value::Enum(p.variants().iter().position(|v| *v == name).unwrap_or(0) as u8)
}

impl Class {
    pub fn is_part(self) -> bool {
        matches!(self, Class::Part | Class::SpawnLocation | Class::TrussPart | Class::Seat | Class::VehicleSeat | Class::GravityZone)
    }
    pub fn is_seat(self) -> bool {
        matches!(self, Class::Seat | Class::VehicleSeat)
    }
    pub fn is_service(self) -> bool {
        (self as u8) <= Class::Debris as u8
    }
    pub fn is_a(self, name: &str) -> bool {
        self.name() == name
            || name == "Instance"
            || (name == "BasePart" && self.is_part())
            || (name == "Part" && self.is_part())
            || (name == "ValueBase"
                && matches!(self, Class::BoolValue | Class::IntValue | Class::NumberValue | Class::StringValue))
    }
    /// Třídy, které smí uživatel vložit ve Studiu nebo skriptem.
    pub fn creatable(self) -> bool {
        !self.is_service() && self != Class::Player
    }
    pub fn defaults(self) -> &'static [(Prop, Value)] {
        static T: OnceLock<Vec<Vec<(Prop, Value)>>> = OnceLock::new();
        &T.get_or_init(|| Class::ALL.iter().map(|c| build_defaults(*c)).collect())[self as usize]
    }
    pub fn has(self, p: Prop) -> bool {
        self.defaults().iter().any(|(q, _)| *q == p)
    }
}

fn build_defaults(c: Class) -> Vec<(Prop, Value)> {
    use Prop as P;
    use Value::*;
    let part = |size: Vec3, color: u32, material: &str| {
        vec![
            (P::CFrame, CF(crate::math::CF::xyz(0.0, 5.0, 0.0))),
            (P::Size, V3(size)),
            (P::Color, Color(rgb(color))),
            (P::Material, enum_of(P::Material, material)),
            (P::Shape, Enum(0)),
            (P::Transparency, Num(0.0)),
            (P::Reflectance, Num(0.0)),
            (P::Studs, Bool(false)),
            (P::CastShadow, Bool(true)),
            (P::Anchored, Bool(false)),
            (P::CanCollide, Bool(true)),
            (P::Velocity, V3(Vec3::ZERO)),
            (P::Friction, Num(0.5)),
            (P::Elasticity, Num(0.2)),
            (P::Density, Num(0.0)),
            (P::Loose, Bool(false)),
        ]
    };
    match c {
        Class::Workspace => vec![(P::Gravity, Num(196.2)), (P::FallHeight, Num(-120.0))],
        Class::Lighting => vec![
            (P::ClockTime, Num(14.0)),
            (P::Brightness, Num(1.0)),
            (P::Ambient, Color(rgb(0x808890))),
            (P::FogColor, Color(rgb(0xC4DCEF))),
            (P::FogEnd, Num(900.0)),
            (P::SkyTop, Color(rgb(0x3A78C8))),
            (P::SkyHorizon, Color(rgb(0xBFDDF2))),
            (P::Clouds, Num(0.5)),
            // Kolik minut trvá celý den; 0 = čas stojí.
            (P::DayLength, Num(0.0)),
            (P::SunSize, Num(1.0)),
            (P::SunColor, Color([1.0; 3])),
            (P::MoonSize, Num(1.0)),
            (P::Stars, Num(1.0)),
            // Panorama jako text (JPEG nebo PNG v base64); prázdné = vypočítaná obloha.
            (P::SkyImage, Str(String::new())),
            (P::SkyAuthor, Str(String::new())),
            (P::SkyLicense, Enum(0)),
            (P::Weather, Enum(0)),
            (P::WeatherPower, Num(0.7)),
            // Po kolika minutách se počasí samo změní; 0 = nemění se.
            (P::WeatherMinutes, Num(0.0)),
            (P::Wind, V3(Vec3::ZERO)),
        ],
        Class::Part => part(Vec3::new(4.0, 1.0, 2.0), 0xA3A2A5, "Plastic"),
        Class::SpawnLocation => {
            let mut v = part(Vec3::new(8.0, 1.0, 8.0), 0x4FA3E0, "Plastic");
            v.push((P::Enabled, Bool(true)));
            for (p, x) in v.iter_mut() {
                if *p == P::Anchored {
                    *x = Bool(true);
                }
            }
            v
        }
        // Uvnitř platí vlastní gravitace. Ve hře se dá schovat průhledností 1.
        Class::GravityZone => {
            let mut v = part(Vec3::new(20.0, 20.0, 20.0), 0x8E7BE0, "SmoothPlastic");
            for (p, x) in v.iter_mut() {
                match p {
                    P::Anchored => *x = Bool(true),
                    P::CanCollide | P::CastShadow => *x = Bool(false),
                    P::Transparency => *x = Num(0.8),
                    _ => {}
                }
            }
            v.push((P::Gravity, Num(40.0)));
            v
        }
        Class::TrussPart => {
            let mut v = part(Vec3::new(2.0, 10.0, 2.0), 0x8C8F94, "Metal");
            for (p, x) in v.iter_mut() {
                if *p == P::Anchored {
                    *x = Bool(true);
                }
            }
            v
        }
        Class::Seat | Class::VehicleSeat => {
            let mut v = part(Vec3::new(3.0, 1.0, 3.0), 0x3A3F47, "Plastic");
            for (p, x) in v.iter_mut() {
                if *p == P::Anchored {
                    *x = Bool(true);
                }
            }
            v.push((P::Occupant, Ref(None)));
            v.push((P::Enabled, Bool(true)));
            if c == Class::VehicleSeat {
                v.extend([(P::MaxSpeed, Num(50.0)), (P::Torque, Num(28.0)), (P::TurnSpeed, Num(1.7)), (P::Floats, Bool(false))]);
            }
            v
        }
        // Moře sahá do nekonečna ve výšce WaterLevel; samotné voxely drží `Dm::terrain`.
        Class::Terrain => vec![
            (P::WaterEnabled, Bool(false)),
            (P::WaterLevel, Num(0.0)),
            (P::WaterColor, Color(rgb(0x1C6E86))),
            (P::WaterTransparency, Num(0.6)),
            (P::WaveSize, Num(0.6)),
            (P::WaveSpeed, Num(1.0)),
            (P::GrassBlades, Bool(true)),
        ],
        Class::Team => vec![(P::Color, Color(rgb(0x4FA3E0)))],
        Class::Model => vec![(P::Rigid, Bool(false))],
        Class::Script => vec![
            (P::Source, Str("print(\"Ahoj, Goxxuxie!\")\n".into())),
            (P::Disabled, Bool(false)),
        ],
        Class::Tool => vec![
            (P::ToolTip, Str(String::new())),
            (P::Cooldown, Num(0.4)),
            (P::Enabled, Bool(true)),
        ],
        Class::PointLight => vec![
            (P::Color, Color(rgb(0xFFE6B8))),
            (P::Brightness, Num(1.5)),
            (P::Range, Num(20.0)),
            (P::Enabled, Bool(true)),
        ],
        Class::ParticleEmitter => vec![
            (P::Style, Enum(0)),
            (P::Color, Color(rgb(0xFF9A2E))),
            (P::Rate, Num(20.0)),
            (P::Lifetime, Num(1.2)),
            (P::Speed, Num(4.0)),
            (P::ParticleSize, Num(1.2)),
            (P::Enabled, Bool(true)),
        ],
        Class::BillboardGui => vec![
            (P::Text, Str("Popisek".into())),
            (P::Color, Color([1.0, 1.0, 1.0])),
            (P::Offset, V3(Vec3::new(0.0, 3.0, 0.0))),
            (P::TextSize, Num(20.0)),
            (P::MaxDistance, Num(120.0)),
            (P::Enabled, Bool(true)),
        ],
        // Nápis nalepený na stěnu dílu. TextSize je výška řádku ve studech, 0 = vyplnit celou stěnu.
        Class::SurfaceGui => vec![
            (P::Text, Str("Cedule".into())),
            (P::Color, Color([1.0, 1.0, 1.0])),
            (P::Face, Enum(0)),
            (P::TextSize, Num(0.0)),
            (P::MaxDistance, Num(160.0)),
            (P::Enabled, Bool(true)),
        ],
        Class::Hint => vec![(P::Text, Str(String::new()))],
        // SoundFile je název zvuku vloženého do hry; prázdný = hraje SoundId.
        Class::Sound => vec![
            (P::SoundId, Enum(0)),
            (P::Volume, Num(0.6)),
            (P::Pitch, Num(1.0)),
            (P::SoundFile, Str(String::new())),
            (P::Looped, Bool(false)),
            (P::Playing, Bool(false)),
            (P::MaxDistance, Num(sound::RANGE as f64)),
        ],
        Class::ClickDetector => vec![(P::MaxDistance, Num(32.0))],
        Class::Humanoid => vec![
            (P::Health, Num(100.0)),
            (P::MaxHealth, Num(100.0)),
            (P::WalkSpeed, Num(16.0)),
            (P::JumpPower, Num(50.0)),
            (P::Emote, Str(String::new())),
        ],
        Class::Player => vec![
            (P::UserId, Num(0.0)),
            (P::Avatar, Str(String::new())),
            (P::Outfit, Str(String::new())),
            (P::Character, Ref(None)),
            (P::RespawnLocation, Ref(None)),
            (P::Team, Ref(None)),
        ],
        Class::BoolValue => vec![(P::Value, Bool(false))],
        Class::IntValue | Class::NumberValue => vec![(P::Value, Num(0.0))],
        Class::StringValue => vec![(P::Value, Str(String::new()))],
        _ => vec![],
    }
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub id: Id,
    pub class: Class,
    pub name: String,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    pub props: Vec<(Prop, Value)>,
}

impl Inst {
    pub fn get(&self, p: Prop) -> Option<&Value> {
        self.props.iter().find(|(q, _)| *q == p).map(|(_, v)| v)
    }
    pub fn bool(&self, p: Prop) -> bool {
        matches!(self.get(p), Some(Value::Bool(true)))
    }
    pub fn num(&self, p: Prop) -> f32 {
        if let Some(Value::Num(n)) = self.get(p) { *n as f32 } else { 0.0 }
    }
    pub fn v3(&self, p: Prop) -> Vec3 {
        if let Some(Value::V3(v)) = self.get(p) { *v } else { Vec3::ZERO }
    }
    pub fn color(&self, p: Prop) -> [f32; 3] {
        if let Some(Value::Color(c)) = self.get(p) { *c } else { [1.0; 3] }
    }
    pub fn text(&self, p: Prop) -> &str {
        if let Some(Value::Str(s)) = self.get(p) { s } else { "" }
    }
    pub fn enumv(&self, p: Prop) -> u8 {
        if let Some(Value::Enum(e)) = self.get(p) { *e } else { 0 }
    }
    pub fn enum_name(&self, p: Prop) -> &'static str {
        p.variants().get(self.enumv(p) as usize).copied().unwrap_or("")
    }
    pub fn refv(&self, p: Prop) -> Option<Id> {
        if let Some(Value::Ref(r)) = self.get(p) { *r } else { None }
    }
    pub fn cf(&self) -> CF {
        if let Some(Value::CF(c)) = self.get(Prop::CFrame) { *c } else { CF::IDENTITY }
    }
    pub fn size(&self) -> Vec3 {
        self.v3(Prop::Size)
    }
}

/// Záznam o změně stromu; čte ho fyzika, síť i Studio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Prop(Id, Prop),
    Name(Id),
    Parent(Id),
    Removed(Id),
    /// Změnily se voxely terénu; co přesně, zjistí příjemce porovnáním se svou kopií.
    Terrain,
}

/// Údaje o místě pro katalog her.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub creator: String,
    pub description: String,
    pub genre: String,
    pub max_players: u32,
    /// Kamera pro náhledový obrázek: odkud a kam se dívá.
    pub cam_from: Vec3,
    pub cam_to: Vec3,
}
impl Default for Meta {
    fn default() -> Self {
        Meta {
            title: "Bez názvu".into(),
            creator: String::new(),
            description: String::new(),
            genre: "Vlastní".into(),
            max_players: 12,
            cam_from: Vec3::new(40.0, 28.0, 40.0),
            cam_to: Vec3::new(0.0, 4.0, 0.0),
        }
    }
}

#[derive(Clone)]
pub struct Dm {
    pub meta: Meta,
    insts: HashMap<Id, Inst>,
    next: Id,
    pub root: Id,
    pub changes: Vec<Change>,
    pub terrain: Terrain,
    /// Zvuky, které autor do hry vložil ze souborů.
    pub sounds: Vec<Clip>,
    services: HashMap<Class, Id>,
}

const SERVICES: &[Class] = &[
    Class::Workspace, Class::Terrain, Class::Players, Class::Lighting, Class::ReplicatedStorage,
    Class::ServerStorage, Class::ServerScriptService, Class::StarterPack, Class::RunService,
    Class::Teams, Class::Debris,
];

impl Default for Dm {
    fn default() -> Self {
        Self::new()
    }
}

impl Dm {
    pub fn new() -> Self {
        let mut dm = Dm {
            meta: Meta::default(),
            insts: HashMap::new(),
            next: 1,
            root: 1,
            changes: vec![],
            terrain: Terrain::default(),
            sounds: vec![],
            services: HashMap::new(),
        };
        dm.root = dm.create(Class::DataModel);
        dm.insts.get_mut(&1).unwrap().name = "Game".into();
        for c in SERVICES {
            let id = dm.create(*c);
            dm.set_parent(id, Some(dm.root));
            dm.services.insert(*c, id);
        }
        dm.changes.clear();
        dm
    }
    /// Prázdný strom pro klienta; naplní ho data ze serveru.
    pub fn empty() -> Self {
        Dm { meta: Meta::default(), insts: HashMap::new(), next: 1, root: 1, changes: vec![], terrain: Terrain::default(), sounds: vec![], services: HashMap::new() }
    }
    pub fn len(&self) -> usize {
        self.insts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.insts.is_empty()
    }
    pub fn service(&self, c: Class) -> Id {
        self.services.get(&c).copied().unwrap_or(0)
    }
    pub fn workspace(&self) -> Id {
        self.service(Class::Workspace)
    }
    /// Pořadí vloženého zvuku podle názvu.
    pub fn sound(&self, name: &str) -> Option<u16> {
        self.sounds.iter().position(|c| c.info.name == name).map(|n| n as u16)
    }
    /// Vloží zvuk, jen když se vejde do mezí a název je volný.
    pub fn add_sound(&mut self, c: Clip) -> bool {
        !SOUNDS.contains(&c.info.name.as_str()) && sound::admit(&mut self.sounds, c)
    }
    /// Vloží nový zvuk, nebo nahradí ten na místě `at`. Když se nevejde, nic se nezmění.
    pub fn put_sound(&mut self, at: Option<usize>, c: Clip) -> bool {
        let old = at.filter(|n| *n < self.sounds.len()).map(|n| (n, self.sounds.remove(n)));
        let ok = self.add_sound(c);
        if let Some((n, old)) = old {
            let c = if ok { self.sounds.pop().unwrap() } else { old };
            self.sounds.insert(n, c);
        }
        ok
    }
    /// Co hraje objekt Sound; `None`, když odkazuje na zvuk, který ve hře není.
    pub fn tone(&self, id: Id) -> Option<Tone> {
        let s = self.get(id).filter(|i| i.class == Class::Sound)?;
        match s.text(Prop::SoundFile) {
            "" => Some(Tone::Built(s.enumv(Prop::SoundId))),
            n => self.sound(n).map(Tone::File),
        }
    }
    /// Upraví voxely terénu a zapíše to do deníku změn. Vrací, zda se něco změnilo.
    pub fn sculpt(&mut self, f: impl FnOnce(&mut Terrain) -> Touched) -> bool {
        let hit = !f(&mut self.terrain).data.is_empty();
        if hit && self.changes.last() != Some(&Change::Terrain) {
            self.changes.push(Change::Terrain);
        }
        hit
    }
    pub fn iter(&self) -> impl Iterator<Item = &Inst> {
        self.insts.values()
    }
    pub fn get(&self, id: Id) -> Option<&Inst> {
        self.insts.get(&id)
    }
    pub fn exists(&self, id: Id) -> bool {
        self.insts.contains_key(&id)
    }
    pub fn class(&self, id: Id) -> Option<Class> {
        self.insts.get(&id).map(|i| i.class)
    }
    pub fn name(&self, id: Id) -> &str {
        self.insts.get(&id).map(|i| i.name.as_str()).unwrap_or("")
    }
    pub fn parent(&self, id: Id) -> Option<Id> {
        self.insts.get(&id).and_then(|i| i.parent)
    }
    pub fn children(&self, id: Id) -> &[Id] {
        self.insts.get(&id).map(|i| i.children.as_slice()).unwrap_or(&[])
    }

    pub fn create(&mut self, class: Class) -> Id {
        let id = self.next;
        self.next += 1;
        self.insts.insert(
            id,
            Inst {
                id,
                class,
                name: class.name().into(),
                parent: None,
                children: vec![],
                props: class.defaults().to_vec(),
            },
        );
        id
    }
    pub fn create_in(&mut self, class: Class, name: &str, parent: Id) -> Id {
        let id = self.create(class);
        self.set_name(id, name);
        self.set_parent(id, Some(parent));
        id
    }
    /// Vloží instanci s daným ID (replikace ze serveru).
    pub fn insert_raw(&mut self, id: Id, class: Class, name: String, parent: Option<Id>, props: Vec<(Prop, Value)>) {
        self.next = self.next.max(id + 1);
        let mut full = class.defaults().to_vec();
        for (p, v) in props {
            if let Some(slot) = full.iter_mut().find(|(q, _)| *q == p) {
                if slot.1.same_kind(&v) {
                    slot.1 = v;
                }
            }
        }
        if class.is_service() && class != Class::DataModel {
            self.services.insert(class, id);
        }
        if class == Class::DataModel {
            self.root = id;
        }
        self.insts.insert(id, Inst { id, class, name, parent: None, children: vec![], props: full });
        self.set_parent(id, parent);
        self.changes.push(Change::Parent(id));
    }

    /// Nastaví vlastnost. Vrací chybu, pokud vlastnost nebo typ nesedí.
    pub fn set(&mut self, id: Id, p: Prop, v: Value) -> Result<(), String> {
        if self.set_quiet(id, p, v)? {
            self.changes.push(Change::Prop(id, p));
        }
        Ok(())
    }
    /// Jako `set`, ale nezapíše změnu do deníku (používá fyzika). Vrací, zda se hodnota změnila.
    pub fn set_quiet(&mut self, id: Id, p: Prop, mut v: Value) -> Result<bool, String> {
        let inst = self.insts.get_mut(&id).ok_or("instance už neexistuje")?;
        if !v.is_finite() {
            return Err(format!("{} musí být konečné číslo", p.name()));
        }
        if p == Prop::Size {
            if let Value::V3(s) = &mut v {
                *s = s.clamp(Vec3::splat(0.05), Vec3::splat(4096.0));
            }
        }
        if let (Prop::CFrame, Value::CF(c)) = (p, &mut v) {
            c.r = c.r.normalize();
        }
        let class = inst.class;
        let slot = inst
            .props
            .iter_mut()
            .find(|(q, _)| *q == p)
            .ok_or_else(|| format!("{} nemá vlastnost {}", class.name(), p.name()))?;
        if !slot.1.same_kind(&v) {
            return Err(format!("špatný typ hodnoty pro {}", p.name()));
        }
        if slot.1 == v {
            return Ok(false);
        }
        slot.1 = v;
        Ok(true)
    }
    /// Pohodlné nastavení, které chybu ignoruje (interní kód s jistým typem).
    pub fn put(&mut self, id: Id, p: Prop, v: Value) {
        let r = self.set(id, p, v);
        debug_assert!(r.is_ok(), "{r:?}");
    }
    pub fn set_name(&mut self, id: Id, name: &str) {
        if let Some(i) = self.insts.get_mut(&id) {
            if i.name != name {
                i.name = name.chars().take(100).collect();
                self.changes.push(Change::Name(id));
            }
        }
    }
    pub fn is_descendant(&self, id: Id, anc: Id) -> bool {
        let mut cur = self.parent(id);
        while let Some(c) = cur {
            if c == anc {
                return true;
            }
            cur = self.parent(c);
        }
        false
    }
    /// Přesune instanci pod nového rodiče. Vrací false, pokud by vznikl cyklus.
    pub fn set_parent(&mut self, id: Id, parent: Option<Id>) -> bool {
        if !self.exists(id) {
            return false;
        }
        if let Some(p) = parent {
            if p == id || !self.exists(p) || self.is_descendant(p, id) {
                return false;
            }
        }
        let old = self.parent(id);
        if old == parent {
            return true;
        }
        if let Some(o) = old {
            if let Some(oi) = self.insts.get_mut(&o) {
                oi.children.retain(|c| *c != id);
            }
        }
        self.insts.get_mut(&id).unwrap().parent = parent;
        if let Some(p) = parent {
            self.insts.get_mut(&p).unwrap().children.push(id);
        }
        self.changes.push(Change::Parent(id));
        true
    }
    /// Instance a všichni potomci v pořadí rodič → dítě.
    pub fn subtree(&self, id: Id) -> Vec<Id> {
        let mut out = vec![];
        if self.exists(id) {
            out.push(id);
            let mut i = 0;
            while i < out.len() {
                out.extend_from_slice(self.children(out[i]));
                i += 1;
            }
        }
        out
    }
    pub fn descendants(&self, id: Id) -> Vec<Id> {
        let mut v = self.subtree(id);
        if !v.is_empty() {
            v.remove(0);
        }
        v
    }
    pub fn destroy(&mut self, id: Id) {
        if self.class(id).is_none_or(|c| c.is_service()) {
            return;
        }
        let all = self.subtree(id);
        self.set_parent(id, None);
        for x in all.into_iter().rev() {
            self.insts.remove(&x);
            self.changes.push(Change::Removed(x));
        }
    }
    pub fn clone_tree(&mut self, id: Id) -> Option<Id> {
        let class = self.class(id)?;
        if class.is_service() || class == Class::Player {
            return None;
        }
        let mut map = HashMap::new();
        for src in self.subtree(id) {
            let s = self.insts[&src].clone();
            let n = self.create(s.class);
            let i = self.insts.get_mut(&n).unwrap();
            i.name = s.name;
            i.props = s.props;
            map.insert(src, n);
            if let Some(p) = s.parent.and_then(|p| map.get(&p)).copied() {
                self.set_parent(n, Some(p));
            }
        }
        map.get(&id).copied()
    }
    pub fn find_child(&self, id: Id, name: &str) -> Option<Id> {
        self.children(id).iter().copied().find(|c| self.name(*c) == name)
    }
    pub fn child_of_class(&self, id: Id, class: Class) -> Option<Id> {
        self.children(id).iter().copied().find(|c| self.class(*c) == Some(class))
    }
    pub fn ancestor_of_class(&self, id: Id, class: Class) -> Option<Id> {
        let mut cur = self.parent(id);
        while let Some(c) = cur {
            if self.class(c) == Some(class) {
                return Some(c);
            }
            cur = self.parent(c);
        }
        None
    }
    pub fn full_name(&self, id: Id) -> String {
        let mut s = self.name(id).to_string();
        let mut cur = self.parent(id);
        while let Some(c) = cur {
            if c == self.root {
                break;
            }
            s = format!("{}.{}", self.name(c), s);
            cur = self.parent(c);
        }
        s
    }
    /// Kořenová část postavy, ke které instance patří (model s Humanoidem).
    pub fn character_of(&self, id: Id) -> Option<Id> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if self.class(c) == Some(Class::Model) && self.child_of_class(c, Class::Humanoid).is_some() {
                return Some(c);
            }
            cur = self.parent(c);
        }
        None
    }
    pub fn character_root(&self, model: Id) -> Option<Id> {
        self.find_child(model, "HumanoidRootPart")
    }
    /// Osově zarovnaný obal všech dílů v podstromu.
    pub fn bounds(&self, id: Id) -> Option<(Vec3, Vec3)> {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in self.subtree(id).into_iter().filter_map(|x| self.get(x)) {
            if i.class.is_part() {
                let (cf, h) = (i.cf(), i.size() * 0.5);
                let e = (cf.r * Vec3::X * h.x).abs() + (cf.r * Vec3::Y * h.y).abs() + (cf.r * Vec3::Z * h.z).abs();
                lo = lo.min(cf.p - e);
                hi = hi.max(cf.p + e);
            }
        }
        lo.is_finite().then_some((lo, hi))
    }

    // ── Ukládání míst ───────────────────────────────────────────────────

    pub fn to_json(&self) -> Json {
        let services: Vec<Json> = self
            .children(self.root)
            .iter()
            .filter(|c| !matches!(self.class(**c), Some(Class::Players | Class::RunService | Class::Debris)))
            .map(|c| self.inst_json(*c))
            .collect();
        let mut j = json!({ "format": "goxx-place", "version": 1, "meta": self.meta, "services": services });
        if !self.terrain.is_empty() {
            let mut keys: Vec<_> = self.terrain.keys().collect();
            keys.sort();
            let land = keys.iter().map(|k| (format!("{} {} {}", k[0], k[1], k[2]), terrain::to_text(&self.terrain.pack(*k)).into())).collect();
            j["terrain"] = Json::Object(land);
        }
        if !self.sounds.is_empty() {
            j["sounds"] = sound::to_json(&self.sounds);
        }
        j
    }
    pub fn inst_json(&self, id: Id) -> Json {
        let i = &self.insts[&id];
        let mut props = Map::new();
        for ((p, v), (_, d)) in i.props.iter().zip(i.class.defaults()) {
            if v != d {
                if let Some(j) = value_json(*p, v) {
                    props.insert(p.name().into(), j);
                }
            }
        }
        let mut o = Map::new();
        o.insert("class".into(), i.class.name().into());
        if i.name != i.class.name() {
            o.insert("name".into(), i.name.clone().into());
        }
        if !props.is_empty() {
            o.insert("props".into(), props.into());
        }
        if !i.children.is_empty() {
            o.insert("children".into(), i.children.iter().map(|c| self.inst_json(*c)).collect());
        }
        o.into()
    }
    pub fn from_json(text: &str) -> Result<Dm, String> {
        let j: Json = serde_json::from_str(text).map_err(|e| format!("neplatný soubor místa: {e}"))?;
        if j["format"] != "goxx-place" {
            return Err("tohle není soubor místa Goxxuxia".into());
        }
        let mut dm = Dm::new();
        dm.meta = serde_json::from_value(j["meta"].clone()).unwrap_or_default();
        for s in j["services"].as_array().into_iter().flatten() {
            let Some(class) = s["class"].as_str().and_then(Class::from_name) else { continue };
            let id = dm.service(class);
            if id == 0 {
                continue;
            }
            dm.load_props(id, s);
            for c in s["children"].as_array().into_iter().flatten() {
                dm.load_inst(c, id, 0);
            }
        }
        for (k, v) in j["terrain"].as_object().into_iter().flatten() {
            let n: Vec<i16> = k.split(' ').filter_map(|n| n.parse().ok()).collect();
            if let (Ok(k), Some(b)) = (n.try_into(), v.as_str().and_then(terrain::from_text)) {
                dm.terrain.unpack(k, &b);
            }
        }
        dm.sounds = sound::from_json(&j["sounds"]);
        dm.changes.clear();
        Ok(dm)
    }
    fn load_props(&mut self, id: Id, j: &Json) {
        for (k, v) in j["props"].as_object().into_iter().flatten() {
            let Some(p) = Prop::from_name(k) else { continue };
            let Some(cur) = self.insts[&id].get(p).cloned() else { continue };
            if let Some(v) = json_value(p, &cur, v) {
                let _ = self.set(id, p, v);
            }
        }
    }
    pub fn load_inst(&mut self, j: &Json, parent: Id, depth: u32) -> Option<Id> {
        let class = j["class"].as_str().and_then(Class::from_name)?;
        if !class.creatable() || depth > 64 {
            return None;
        }
        let id = self.create(class);
        if let Some(n) = j["name"].as_str() {
            self.set_name(id, n);
        }
        self.load_props(id, j);
        self.set_parent(id, Some(parent));
        for c in j["children"].as_array().into_iter().flatten() {
            self.load_inst(c, id, depth + 1);
        }
        Some(id)
    }
}

fn round(v: f32) -> Json {
    json!((v as f64 * 100000.0).round() / 100000.0)
}

fn value_json(p: Prop, v: &Value) -> Option<Json> {
    Some(match v {
        Value::Bool(b) => json!(b),
        Value::Num(n) => json!(n),
        Value::Str(s) => json!(s),
        Value::V3(v) => json!([round(v.x), round(v.y), round(v.z)]),
        Value::CF(c) => json!([
            round(c.p.x), round(c.p.y), round(c.p.z), round(c.r.x), round(c.r.y), round(c.r.z), round(c.r.w)
        ]),
        Value::Color(c) => {
            let b = c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
            json!(format!("#{:02X}{:02X}{:02X}", b[0], b[1], b[2]))
        }
        Value::Enum(e) => json!(p.variants().get(*e as usize)?),
        Value::Ref(_) => return None,
    })
}

pub fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let h = s.trim().trim_start_matches('#');
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok().map(rgb)).flatten()
}

fn json_value(p: Prop, kind: &Value, j: &Json) -> Option<Value> {
    let arr = |n: usize| -> Option<Vec<f32>> {
        let a: Vec<f32> = j.as_array()?.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
        (a.len() == n).then_some(a)
    };
    Some(match kind {
        Value::Bool(_) => Value::Bool(j.as_bool()?),
        Value::Num(_) => Value::Num(j.as_f64()?),
        Value::Str(_) => Value::Str(j.as_str()?.into()),
        Value::V3(_) => Value::V3(Vec3::from_slice(&arr(3)?)),
        Value::CF(_) => {
            let a = arr(7)?;
            Value::CF(CF::new(Vec3::from_slice(&a), Quat::from_xyzw(a[3], a[4], a[5], a[6]).normalize()))
        }
        Value::Color(_) => Value::Color(parse_hex(j.as_str()?)?),
        Value::Enum(_) => {
            let s = j.as_str()?;
            Value::Enum(p.variants().iter().position(|v| *v == s)? as u8)
        }
        Value::Ref(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_roundtrip() {
        let mut dm = Dm::new();
        let ws = dm.workspace();
        let m = dm.create_in(Class::Model, "Dům", ws);
        let p = dm.create_in(Class::Part, "Zeď", m);
        dm.put(p, Prop::Size, Value::V3(Vec3::new(10.0, 8.0, 1.0)));
        dm.put(p, Prop::Material, enum_of(Prop::Material, "Brick"));
        dm.put(p, Prop::CFrame, Value::CF(CF::xyz(1.0, 2.0, 3.0) * CF::angles(0.1, 0.5, 0.0)));
        let s = dm.create_in(Class::Script, "Skript", p);
        dm.put(s, Prop::Source, Value::Str("print('ě\\n')".into()));
        let text = dm.to_json().to_string();
        let back = Dm::from_json(&text).unwrap();
        assert_eq!(back.to_json().to_string(), text);
        let m2 = back.find_child(back.workspace(), "Dům").unwrap();
        let p2 = back.get(back.find_child(m2, "Zeď").unwrap()).unwrap();
        assert_eq!(p2.enum_name(Prop::Material), "Brick");
        assert_eq!(p2.size(), Vec3::new(10.0, 8.0, 1.0));
    }

    #[test]
    fn terrain_survives_save() {
        let mut dm = Dm::new();
        assert!(dm.sculpt(|t| t.ball(Vec3::new(5.0, 0.0, 3.0), 20.0, Some(terrain::ROCK))));
        assert_eq!(dm.changes, [Change::Terrain]);
        let sea = dm.service(Class::Terrain);
        dm.put(sea, Prop::WaterEnabled, Value::Bool(true));
        let back = Dm::from_json(&dm.to_json().to_string()).unwrap();
        assert!(back.terrain.diff(&dm.terrain).data.is_empty() && !back.terrain.is_empty());
        assert!(back.get(back.service(Class::Terrain)).unwrap().bool(Prop::WaterEnabled));
        assert_eq!(back.to_json().to_string(), dm.to_json().to_string());
    }

    #[test]
    fn no_parent_cycles_and_destroy_removes_subtree() {
        let mut dm = Dm::new();
        let ws = dm.workspace();
        let a = dm.create_in(Class::Model, "A", ws);
        let b = dm.create_in(Class::Model, "B", a);
        assert!(!dm.set_parent(a, Some(b)));
        assert!(!dm.set_parent(a, Some(a)));
        let n = dm.len();
        dm.destroy(a);
        assert_eq!(dm.len(), n - 2);
        assert!(!dm.exists(b) && !dm.children(ws).contains(&a));
        dm.destroy(ws);
        assert!(dm.exists(ws), "služby nejde smazat");
    }

    #[test]
    fn rejects_bad_values() {
        let mut dm = Dm::new();
        let p = dm.create(Class::Part);
        assert!(dm.set(p, Prop::Transparency, Value::Num(f64::NAN)).is_err());
        assert!(dm.set(p, Prop::Transparency, Value::Bool(true)).is_err());
        assert!(dm.set(p, Prop::Health, Value::Num(1.0)).is_err());
        assert!(Dm::from_json("{}").is_err());
        assert!(Dm::from_json("nesmysl").is_err());
    }

    #[test]
    fn clone_copies_children() {
        let mut dm = Dm::new();
        let ws = dm.workspace();
        let a = dm.create_in(Class::Model, "A", ws);
        dm.create_in(Class::Part, "P", a);
        let c = dm.clone_tree(a).unwrap();
        assert_eq!(dm.parent(c), None);
        assert!(dm.find_child(c, "P").is_some());
        assert_ne!(dm.find_child(c, "P"), dm.find_child(a, "P"));
    }
}
