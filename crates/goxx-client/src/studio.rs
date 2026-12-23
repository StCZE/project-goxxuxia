//! Studio: stavění, vlastnosti, skripty a zkoušení hry.

mod land;
pub mod ribbon;
pub mod sounds;
pub mod world_tab;

use crate::code;
use crate::game::{Loading, Out, Session};
use crate::i18n::{self, t};
use crate::render::{Camera, Frame as Scene3, Target};
use crate::scene::Scene;
use crate::store::{Store, new_path};
use crate::tr;
use crate::ui::{self, *};
use eframe::egui::{self, *};
use goxx_core::physics::Physics;
use goxx_core::world::Level;
use goxx_core::{CF, Class, Dm, Id, Prop, Quat, Value, Vec3, vec3};
use land::Brush;
#[cfg(test)]
pub use land::WORLDS;
use ribbon::dock_title;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Move,
    Scale,
    Rotate,
}

enum Drag {
    /// Posun, velikost nebo otočení podle osy; drží původní rámce dílů.
    Axis { axis: Vec3, sign: f32, index: usize, from: f32, pivot: Vec3, parts: Vec<(Id, CF, Vec3)> },
    /// Volné tažení po povrchu ostatních dílů.
    Free { grab: Vec3, half: Vec3, center: Vec3, parts: Vec<(Id, CF, Vec3)>, moved: bool },
}

pub enum End {
    Stay,
    Close,
}

pub struct Studio {
    dm: Dm,
    path: Option<PathBuf>,
    dirty: bool,
    scene: Scene,
    phys: Physics,
    frame: Scene3,
    target: Option<Target>,
    cam: Vec3,
    yaw: f32,
    pitch: f32,
    sel: Vec<Id>,
    tool: Tool,
    snap: f32,
    angle: f32,
    undo: Vec<Dm>,
    redo: Vec<Dm>,
    edit_key: Option<(Id, String, Instant)>,
    drag: Option<Drag>,
    open: HashSet<Id>,
    filter: String,
    rename: Option<(Id, String, bool)>,
    tree_drag: Option<Id>,
    reveal: bool,
    clip: Vec<serde_json::Value>,
    tabs: Vec<Id>,
    tab: Option<Id>,
    log: Vec<(Level, String)>,
    show_log: bool,
    loading: Option<Loading>,
    play: Option<Box<Session>>,
    meta_open: bool,
    quit: bool,
    script_first: bool,
    look_drag: bool,
    /// Otevřená karta na pásu.
    ribbon: usize,
    panels: Panels,
    /// Barva a materiál pro nové díly a štětec.
    paint: Option<[f32; 3]>,
    material: Option<u8>,
    brush: Option<Brush>,
    brush_size: f32,
    stroking: bool,
    /// Výška, na kterou se právě zarovnává.
    flat_at: Option<f32>,
    /// Materiál terénu pro štětec.
    land_mat: u8,
    obj_filter: String,
    pick_new: bool,
    prop_filter: String,
    folded: HashSet<&'static str>,
    command: String,
    history: Vec<String>,
    history_at: usize,
    world: world_tab::WorldTab,
    snd: sounds::SoundBox,
}

/// Které panely jsou vidět.
struct Panels {
    objects: bool,
    explorer: bool,
    props: bool,
    command: bool,
}

const SHOWN: &[Class] = &[Class::Workspace, Class::Terrain, Class::Lighting, Class::ReplicatedStorage, Class::ServerStorage, Class::ServerScriptService, Class::StarterPack, Class::Teams];
const INSERT: &[Class] = &[
    Class::Script, Class::Model, Class::Folder, Class::Tool, Class::PointLight, Class::ParticleEmitter, Class::BillboardGui, Class::SurfaceGui, Class::ClickDetector, Class::Sound,
    Class::Hint, Class::Humanoid, Class::BoolValue, Class::IntValue, Class::NumberValue, Class::StringValue, Class::Part, Class::SpawnLocation, Class::TrussPart,
    Class::Seat, Class::VehicleSeat, Class::GravityZone, Class::Team,
];

/// Hotové stavebnice: název a skript, který je poskládá. Texty v «» se při vložení přeloží.
pub const KITS: &[(&str, &str)] = &[
    ("Strom", "local m=Instance.new('Model') m.Name='Strom'
      local function p(n,s,y,c,k) local d=Instance.new('Part') d.Name=n d.Size=s d.Position=Vector3.new(0,y,0) d.Anchored=true d.Color=Color3.fromHex(c) d.Material=k d.Parent=m end
      p('Kmen',Vector3.new(1.6,7,1.6),3.5,'6B4429','Wood') p('Listy',Vector3.new(7,3.4,7),8,'3F9440','Grass') p('Listy',Vector3.new(4.6,3,4.6),11,'4BA64B','Grass') m.Parent=workspace"),
    ("Lampa", "local m=Instance.new('Model') m.Name='Lampa'
      local a=Instance.new('Part') a.Name='Sloup' a.Shape='Cylinder' a.Size=Vector3.new(0.6,10,0.6) a.Position=Vector3.new(0,5,0) a.Anchored=true a.Material='Metal' a.Color=Color3.fromHex('3A4454') a.Parent=m
      local b=Instance.new('Part') b.Name='Světlo' b.Shape='Ball' b.Size=Vector3.new(1.8,1.8,1.8) b.Position=Vector3.new(0,10.6,0) b.Anchored=true b.Material='Neon' b.Color=Color3.fromHex('FFE9B0') b.Parent=m
      local l=Instance.new('PointLight') l.Range=26 l.Brightness=1.6 l.Parent=b m.Parent=workspace"),
    ("Trampolína", "local d=Instance.new('Part') d.Name='Trampolína' d.Shape='Cylinder' d.Size=Vector3.new(9,1,9) d.Position=Vector3.new(0,0.5,0) d.Anchored=true d.Material='Neon' d.Color=Color3.fromHex('E0457B') d.Elasticity=1.4 d.Parent=workspace"),
    ("Smrtící kostka", "local d=Instance.new('Part') d.Name='Smrtící kostka' d.Size=Vector3.new(8,1,8) d.Position=Vector3.new(0,0.5,0) d.Anchored=true d.Material='Lava' d.Color=Color3.fromHex('FF5A1F') d.Parent=workspace
      local s=Instance.new('Script') s.Name='Skript' s.Parent=d s.Source=[[
-- «Kdo se dotkne, rozpadne se na kostky.»
script.Parent.Touched:Connect(function(part)
	local humanoid = part.Parent and part.Parent:FindFirstChildOfClass(\"Humanoid\")
	if humanoid then
		humanoid.Health = 0
	end
end)
]]"),
    ("Mince", "local d=Instance.new('Part') d.Name='Mince' d.Shape='Cylinder' d.Size=Vector3.new(2.4,0.4,2.4) d.CFrame=CFrame.new(0,2.5,0)*CFrame.Angles(math.rad(90),0,0) d.Anchored=true d.CanCollide=false d.Material='Neon' d.Color=Color3.fromHex('FFC93C') d.Parent=workspace
      local s=Instance.new('Script') s.Name='Skript' s.Parent=d s.Source=[[
-- «Mince přidá bod do tabulky hráčů a za chvíli se vrátí.»
local coin = script.Parent
local ready = true

coin.Touched:Connect(function(part)
	local player = game.Players:GetPlayerFromCharacter(part.Parent)
	if not player or not ready then
		return
	end
	ready = false
	local stats = player:FindFirstChild(\"leaderstats\")
	if not stats then
		stats = Instance.new(\"Folder\")
		stats.Name = \"leaderstats\"
		stats.Parent = player
	end
	local coins = stats:FindFirstChild(\"«Mince»\")
	if not coins then
		coins = Instance.new(\"IntValue\")
		coins.Name = \"«Mince»\"
		coins.Parent = stats
	end
	coins.Value = coins.Value + 1
	workspace:PlaySound(\"coin\", coin.Position)
	coin.Transparency = 1
	wait(5)
	coin.Transparency = 0
	ready = true
end)

while true do
	coin.CFrame = coin.CFrame * CFrame.Angles(0, 0, math.rad(6))
	wait()
end
]]"),
    ("Pohyblivá plošina", "local d=Instance.new('Part') d.Name='Pohyblivá plošina' d.Size=Vector3.new(8,1,8) d.Position=Vector3.new(0,0.5,0) d.Anchored=true d.Material='Metal' d.Color=Color3.fromHex('4F9BD9') d.Parent=workspace
      local s=Instance.new('Script') s.Name='Skript' s.Parent=d s.Source=[[
-- «Jezdí tam a zpátky. Změň směr nebo čas a zkus to znovu.»
local platform = script.Parent
local start = platform.CFrame
local target = start * CFrame.new(20, 0, 0)

while true do
	platform:TweenTo(target, 3)
	wait(4)
	platform:TweenTo(start, 3)
	wait(4)
end
]]"),
    ("Tlačítko", "local d=Instance.new('Part') d.Name='Tlačítko' d.Size=Vector3.new(3,3,1) d.Position=Vector3.new(0,2.5,0) d.Anchored=true d.Material='SmoothPlastic' d.Color=Color3.fromHex('2FA84F') d.Parent=workspace
      local c=Instance.new('ClickDetector') c.Parent=d
      local b=Instance.new('BillboardGui') b.Name='Popisek' b.Text=\"«Klikni!»\" b.Parent=d
      local s=Instance.new('Script') s.Name='Skript' s.Parent=d s.Source=[[
-- «Po kliknutí změní barvu a napíše do výstupu, kdo klikl.»
local button = script.Parent

button.ClickDetector.MouseClick:Connect(function(player)
	print(player.Name)
	button.Color = Color3.fromHSV(math.random(), 0.7, 0.9)
end)
]]"),
    ("Domek", "local m=Instance.new('Model') m.Name='Domek'
      local function p(n,s,x,y,z,c,k,sh,r) local d=Instance.new('Part') d.Name=n d.Shape=sh or 'Block' d.Size=s d.CFrame=CFrame.new(x,y,z)*CFrame.Angles(0,r or 0,0) d.Anchored=true d.Color=Color3.fromHex(c) d.Material=k d.Parent=m end
      p('Podlaha',Vector3.new(22,1,18),0,0.5,0,'9A6B3F','Wood') p('Zeď',Vector3.new(22,10,1),0,6,8.5,'C9B48C','Brick')
      p('Zeď',Vector3.new(1,10,16),-10.5,6,0,'C9B48C','Brick') p('Zeď',Vector3.new(1,10,16),10.5,6,0,'C9B48C','Brick')
      p('Zeď',Vector3.new(8,10,1),-7,6,-8.5,'C9B48C','Brick') p('Zeď',Vector3.new(8,10,1),7,6,-8.5,'C9B48C','Brick') p('Překlad',Vector3.new(6,2,1),0,10,-8.5,'C9B48C','Brick')
      p('Střecha',Vector3.new(24,6,10),0,14,-5,'9E3B31','Slate','Wedge') p('Střecha',Vector3.new(24,6,10),0,14,5,'9E3B31','Slate','Wedge',math.pi) m.Parent=workspace"),
    ("Auto", "local m=Instance.new('Model') m.Name='Auto'
      local function p(n,s,x,y,z,c,k,sh,r,cl) local d=Instance.new(cl or 'Part') d.Name=n d.Shape=sh or 'Block' d.Size=s d.CFrame=CFrame.new(x,y,z)*(r or CFrame.new()) d.Anchored=true d.Color=Color3.fromHex(c) d.Material=k d.Parent=m return d end
      p('Podvozek',Vector3.new(7,1.4,15),0,1.9,0,'D0503A','SmoothPlastic') p('Kapota',Vector3.new(7,1.2,4.6),0,3.2,-5.2,'D0503A','SmoothPlastic') p('Kufr',Vector3.new(7,1.2,3.6),0,3.2,5.7,'D0503A','SmoothPlastic')
      for _,x in ipairs({-3.25,3.25}) do p('Dveře',Vector3.new(0.5,1.2,6.8),x,3.2,0.5,'D0503A','SmoothPlastic') for _,z in ipairs({-4.8,4.8}) do p('Kolo',Vector3.new(2.8,1,2.8),x*1.04,1.4,z,'23262B','Plastic','Cylinder',CFrame.Angles(0,0,math.pi/2)) end end
      local g=p('Sklo',Vector3.new(6.4,1.9,0.25),0,4.6,-2.7,'BFE3F5','Glass','Block',CFrame.Angles(-0.35,0,0)) g.Transparency=0.55 g.CanCollide=false
      p('VehicleSeat',Vector3.new(2.6,0.6,2.8),-1.6,2.9,1,'2B2F36','Plastic','Block',nil,'VehicleSeat') p('Seat',Vector3.new(2.6,0.6,2.8),1.6,2.9,1,'2B2F36','Plastic','Block',nil,'Seat') m.Parent=workspace"),
];

/// Postaví stavebnici v jazyce, který má hráč zrovna zapnutý.
fn build_kit(n: usize) -> Result<Dm, String> {
    let mut src = String::new();
    for (i, part) in KITS[n].1.split(['«', '»']).enumerate() {
        src.push_str(if i % 2 == 1 { i18n::raw(part) } else { part });
    }
    let mut dm = goxx_core::server::build_place(&src, KITS[n].0)?;
    crate::site::localize_names(&mut dm);
    Ok(dm)
}

/// Skupina, pod kterou se vlastnost ukazuje.
const GROUPS: [&str; 4] = ["Údaje", "Vzhled", "Poloha a rozměry", "Chování"];
fn prop_group(p: Prop) -> usize {
    match p {
        Prop::CFrame | Prop::Size | Prop::Offset | Prop::Range | Prop::MaxDistance => 2,
        Prop::Color | Prop::Material | Prop::Shape | Prop::Transparency | Prop::Reflectance | Prop::Studs | Prop::CastShadow | Prop::Brightness | Prop::Ambient => 1,
        Prop::FogColor | Prop::FogEnd | Prop::SkyTop | Prop::SkyHorizon | Prop::Clouds | Prop::ClockTime | Prop::Style | Prop::Text | Prop::Face | Prop::TextSize | Prop::ToolTip => 1,
        Prop::WaterColor | Prop::WaterTransparency | Prop::WaveSize | Prop::GrassBlades => 1,
        Prop::SunSize | Prop::SunColor | Prop::MoonSize | Prop::Stars | Prop::SkyImage | Prop::SkyAuthor | Prop::SkyLicense => 1,
        Prop::Source | Prop::Value | Prop::SoundFile | Prop::SoundId => 0,
        _ => 3,
    }
}

#[cfg(test)]
pub fn prop_helps() -> Vec<&'static str> {
    Prop::ALL.iter().map(|p| prop_help(*p)).collect()
}
fn prop_help(p: Prop) -> &'static str {
    match p {
        Prop::Anchored => "Drží na místě a nepadá.",
        Prop::CanCollide => "Vypnuté: dá se jím projít.",
        Prop::CFrame => "Poloha a natočení.",
        Prop::Size => "Velikost ve studech.",
        Prop::Color => "Barva.",
        Prop::Material => "Povrch dílu.",
        Prop::Transparency => "0 = plný, 1 = neviditelný.",
        Prop::Reflectance => "Jak moc odráží oblohu.",
        Prop::Shape => "Tvar dílu.",
        Prop::Velocity => "U ukotveného dílu funguje jako pohyblivý pás.",
        Prop::Friction => "Tření, menší klouže.",
        Prop::Elasticity => "Odraz; od 1 výš funguje jako trampolína.",
        Prop::Studs => "Čepy na horní ploše.",
        Prop::CastShadow => "Vrhá stín.",
        Prop::Loose => "Oddělí se od pevného modelu a hýbe se sám.",
        Prop::Rigid => "Celý model drží pohromadě jako jedno těleso.",
        Prop::Disabled => "Vypnutý skript se nespustí.",
        Prop::Gravity => "Síla gravitace. Země má 196, Měsíc 32, záporná táhne vzhůru.",
        Prop::DayLength => "Kolik minut trvá celý den, 0 = čas stojí.",
        Prop::SunSize => "Velikost slunce, 0 ho schová.",
        Prop::SunColor => "Barva slunečního světla.",
        Prop::MoonSize => "Velikost měsíce, 0 ho schová.",
        Prop::Stars => "Kolik hvězd je v noci vidět.",
        Prop::SkyImage => "Vlastní obrázek oblohy, vkládá se na kartě Svět.",
        Prop::SkyAuthor => "Kdo obrázek oblohy vytvořil.",
        Prop::SkyLicense => "Za jakých podmínek se obrázek smí používat.",
        Prop::Weather => "Počasí ve hře.",
        Prop::WeatherPower => "Síla počasí 0 až 1.",
        Prop::WeatherMinutes => "Po kolika minutách se počasí samo změní, 0 = nikdy.",
        Prop::Wind => "Směr a rychlost větru.",
        Prop::Density => "Hustota proti vodě: pod 1 plave, 0 = podle materiálu.",
        Prop::Floats => "Sedadlo řídí loď místo auta.",
        Prop::WaterEnabled => "Moře po celém světě.",
        Prop::WaterLevel => "Výška hladiny moře.",
        Prop::WaterColor => "Barva hluboké vody.",
        Prop::WaterTransparency => "0 = kalná, 1 = průzračná.",
        Prop::WaveSize => "Výška vln ve studech.",
        Prop::WaveSpeed => "Rychlost vln.",
        Prop::GrassBlades => "Na trávě rostou stébla.",
        Prop::Emote => "Pohyb postavy, třeba dance nebo wave.",
        Prop::Outfit => "Pracovní oblečení přes vzhled hráče (JSON).",
        Prop::FallHeight => "Pod touto výškou se postava rozpadne.",
        Prop::ClockTime => "Hodina ve hře, 0 až 24.",
        Prop::Offset => "Posun popisku od dílu.",
        Prop::MaxDistance => "Na jakou vzdálenost funguje.",
        Prop::Cooldown => "Prodleva mezi použitími v sekundách.",
        Prop::ToolTip => "Nápověda u nástroje.",
        Prop::WalkSpeed => "Rychlost chůze.",
        Prop::JumpPower => "Síla skoku.",
        Prop::Clouds => "Oblačnost 0 až 1.",
        Prop::FogEnd => "Kde končí dohled.",
        Prop::Face => "Na které stěně dílu nápis je.",
        Prop::Occupant => "Kdo tu právě sedí.",
        Prop::MaxSpeed => "Nejvyšší rychlost auta.",
        Prop::SoundFile => "Vložený zvuk, který má hrát.",
        Prop::SoundId => "Zvuk z programu; platí, když není vybraný vložený.",
        Prop::Looped => "Hraje pořád dokola.",
        Prop::Playing => "Hraje hned od začátku hry.",
        Prop::Volume => "Hlasitost, 1 = běžná.",
        Prop::Pitch => "Rychlost a výška, 1 = běžná.",
        Prop::Torque => "Jak rychle auto zrychluje.",
        Prop::TurnSpeed => "Jak ostře auto zatáčí.",
        _ => "",
    }
}

fn icon(c: Class) -> (&'static str, Color32) {
    let h = |x: u32| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
    match c {
        Class::Workspace => ("🌍", h(0x3B8F3E)),
        Class::Lighting => ("☀", h(0xE0A010)),
        Class::Terrain => ("⛰", h(0x5B8A3A)),
        Class::Part | Class::SpawnLocation => ("■", h(0x4A90D0)),
        Class::TrussPart => ("▤", h(0x7A828C)),
        Class::GravityZone => ("⬇", h(0x8E7BE0)),
        Class::Seat | Class::VehicleSeat => ("🚗", h(0xD0503A)),
        Class::Team | Class::Teams => ("⚑", h(0x2FA84F)),
        Class::Model => ("❒", h(0xC07A28)),
        Class::Folder | Class::ReplicatedStorage | Class::ServerStorage => ("📁", h(0xD8A33A)),
        Class::Script | Class::ServerScriptService => ("📄", h(0x3E6FB8)),
        Class::Tool | Class::StarterPack => ("🔧", h(0x7A5AB8)),
        Class::PointLight => ("💡", h(0xE0A010)),
        Class::ParticleEmitter => ("✨", h(0xE06A20)),
        Class::BillboardGui | Class::SurfaceGui | Class::Hint => ("💬", h(0x3E9C9C)),
        Class::Sound => ("♪", h(0x9C3E8C)),
        Class::ClickDetector => ("☝", h(0x3E9C5C)),
        Class::Humanoid => ("☺", h(0xC05050)),
        _ => ("#", h(0x7A828C)),
    }
}

impl Studio {
    pub fn new(dm: Dm, path: Option<PathBuf>) -> Self {
        let mut s = Studio {
            scene: Scene::default(),
            phys: Physics::new(true),
            frame: Scene3::default(),
            target: None,
            cam: dm.meta.cam_from,
            yaw: 0.0,
            pitch: -0.4,
            sel: vec![],
            tool: Tool::Select,
            snap: 1.0,
            angle: 15.0,
            undo: vec![],
            redo: vec![],
            edit_key: None,
            drag: None,
            open: [dm.workspace()].into(),
            filter: String::new(),
            rename: None,
            tree_drag: None,
            reveal: false,
            clip: vec![],
            tabs: vec![],
            tab: None,
            log: vec![],
            show_log: false,
            loading: None,
            play: None,
            meta_open: false,
            quit: false,
            script_first: false,
            look_drag: false,
            ribbon: 0,
            panels: Panels { objects: true, explorer: true, props: true, command: true },
            paint: None,
            material: None,
            brush: None,
            brush_size: 18.0,
            stroking: false,
            flat_at: None,
            land_mat: 0,
            obj_filter: String::new(),
            pick_new: true,
            prop_filter: String::new(),
            folded: HashSet::new(),
            command: String::new(),
            history: vec![],
            history_at: 0,
            world: Default::default(),
            snd: Default::default(),
            dirty: path.is_none(),
            path,
            dm,
        };
        s.aim(s.dm.meta.cam_to - s.cam);
        s.rebuild();
        s
    }

    fn aim(&mut self, d: Vec3) {
        if d.length() > 0.01 {
            let d = d.normalize();
            self.yaw = (-d.x).atan2(-d.z);
            self.pitch = d.y.asin().clamp(-1.5, 1.5);
        }
    }

    fn rebuild(&mut self) {
        self.dm.changes.clear();
        self.scene.reload(&self.dm);
        self.phys.reload(&self.dm);
        self.phys.refresh_queries();
    }

    fn sync(&mut self) {
        let ch = std::mem::take(&mut self.dm.changes);
        if !ch.is_empty() {
            self.phys.sync(&self.dm, &ch);
            self.phys.refresh_queries();
            self.scene.sync(&self.dm, &ch, &[]);
            self.dirty = true;
        }
    }

    // ── Historie ────────────────────────────────────────────────────────

    fn mark(&mut self) {
        let mut c = self.dm.clone();
        c.changes.clear();
        self.undo.push(c);
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.edit_key = None;
    }
    /// Souvislé úpravy téže vlastnosti (tažení posuvníku, psaní) tvoří jeden krok zpět.
    fn mark_edit(&mut self, id: Id, key: &str) {
        let same = self.edit_key.as_ref().is_some_and(|(i, k, t)| *i == id && k == key && t.elapsed().as_secs_f32() < 1.2);
        if !same {
            self.mark();
        }
        self.edit_key = Some((id, key.into(), Instant::now()));
    }
    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(d) = from.pop() {
            to.push(std::mem::replace(&mut self.dm, d));
            self.after_swap();
        }
    }
    /// Po výměně celého stromu (krok zpět, příkaz) srovná scénu, výběr a karty.
    fn after_swap(&mut self) {
        self.edit_key = None;
        self.rebuild();
        self.dirty = true;
        let dm = &self.dm;
        self.sel.retain(|i| dm.exists(*i));
        self.tabs.retain(|i| dm.exists(*i));
        self.tab = self.tab.filter(|i| dm.exists(*i));
    }

    // ── Úpravy ──────────────────────────────────────────────────────────

    /// Všechny díly ve výběru i uvnitř vybraných modelů.
    fn sel_parts(&self) -> Vec<Id> {
        let mut v = vec![];
        let mut seen = HashSet::new();
        for s in &self.sel {
            for d in self.dm.subtree(*s) {
                if self.dm.class(d).is_some_and(|c| c.is_part()) && self.dm.is_descendant(d, self.dm.workspace()) && seen.insert(d) {
                    v.push(d);
                }
            }
        }
        v
    }

    fn sel_bounds(&self) -> Option<(Vec3, Vec3)> {
        self.sel_parts().iter().filter_map(|i| self.dm.bounds(*i)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    fn delete(&mut self) {
        let ids: Vec<Id> = self.sel.iter().copied().filter(|i| !self.dm.class(*i).is_none_or(|c| c.is_service())).collect();
        if ids.is_empty() {
            return;
        }
        self.mark();
        for i in ids {
            self.dm.destroy(i);
        }
        let dm = &self.dm;
        self.sel.clear();
        self.tabs.retain(|i| dm.exists(*i));
        self.tab = self.tab.filter(|i| dm.exists(*i));
    }

    fn copy(&mut self) {
        // Potomci vybraných věcí se zkopírují s nimi, zvlášť by se zdvojili.
        let v: Vec<Id> = self
            .sel
            .iter()
            .copied()
            .filter(|i| !self.dm.class(*i).is_none_or(|c| c.is_service()) && !self.sel.iter().any(|o| o != i && self.dm.is_descendant(*i, *o)))
            .collect();
        if !v.is_empty() {
            self.clip = v.into_iter().map(|i| self.dm.inst_json(i)).collect();
        }
    }

    fn paste(&mut self, parent: Option<Id>) {
        if self.clip.is_empty() {
            return;
        }
        self.mark();
        let p = parent.unwrap_or(self.dm.workspace());
        let clip = self.clip.clone();
        self.sel = clip.iter().filter_map(|j| self.dm.load_inst(j, p, 0)).collect();
        self.reveal = true;
    }

    fn duplicate(&mut self) {
        let parent = self.sel.first().and_then(|s| self.dm.parent(*s));
        let old = std::mem::take(&mut self.clip);
        self.copy();
        self.paste(parent);
        self.clip = old;
    }

    fn group(&mut self) {
        let v: Vec<Id> = self.sel.iter().copied().filter(|i| !self.dm.class(*i).is_none_or(|c| c.is_service())).collect();
        let Some(parent) = v.first().and_then(|i| self.dm.parent(*i)) else { return };
        self.mark();
        let m = self.dm.create_in(Class::Model, "Model", parent);
        for i in v {
            self.dm.set_parent(i, Some(m));
        }
        self.sel = vec![m];
        self.reveal = true;
    }

    fn ungroup(&mut self) {
        let ms: Vec<Id> = self.sel.iter().copied().filter(|i| matches!(self.dm.class(*i), Some(Class::Model | Class::Folder))).collect();
        if ms.is_empty() {
            return;
        }
        self.mark();
        self.sel.clear();
        for m in ms {
            let p = self.dm.parent(m);
            for c in self.dm.children(m).to_vec() {
                self.dm.set_parent(c, p);
                self.sel.push(c);
            }
            self.dm.destroy(m);
        }
    }

    /// Kam položit novou věc: na povrch uprostřed pohledu.
    fn drop_point(&self) -> Vec3 {
        let d = self.look();
        match self.phys.raycast(self.cam, d, 120.0, false, &|_| false) {
            Some(h) => h.point,
            None => self.cam + d * 30.0,
        }
    }

    fn snap3(&self, v: Vec3) -> Vec3 {
        if self.snap <= 0.0 { v } else { (v / self.snap).round() * self.snap }
    }

    fn insert_part(&mut self, class: Class, shape: u8, size: Vec3) {
        self.mark();
        let at = self.drop_point();
        let ws = self.dm.workspace();
        let id = self.dm.create(class);
        self.dm.put(id, Prop::Size, Value::V3(size));
        if class == Class::Part {
            self.dm.put(id, Prop::Shape, Value::Enum(shape));
            self.dm.put(id, Prop::Anchored, Value::Bool(true));
            if let Some(c) = self.paint {
                self.dm.put(id, Prop::Color, Value::Color(c));
            }
            if let Some(m) = self.material {
                self.dm.put(id, Prop::Material, Value::Enum(m));
            }
        }
        let mut p = self.snap3(at);
        p.y = at.y + size.y * 0.5;
        self.dm.put(id, Prop::CFrame, Value::CF(CF::at(p)));
        self.dm.set_parent(id, Some(ws));
        self.sel = vec![id];
        self.reveal = true;
    }

    fn insert_kit(&mut self, n: usize) {
        let dm = match build_kit(n) {
            Ok(d) => d,
            Err(e) => return self.log.push((Level::Error, e)),
        };
        self.mark();
        let at = self.drop_point();
        let ws = self.dm.workspace();
        let base = vec3(self.snap3(at).x, at.y, self.snap3(at).z);
        self.sel = dm.children(dm.workspace()).iter().filter_map(|c| self.dm.load_inst(&dm.inst_json(*c), ws, 0)).collect();
        for p in self.sel_parts() {
            let mut c = self.dm.get(p).unwrap().cf();
            c.p += base;
            self.dm.put(p, Prop::CFrame, Value::CF(c));
        }
        self.reveal = true;
    }

    fn insert_class(&mut self, class: Class, parent: Id) {
        if class.is_part() {
            let size = if class == Class::TrussPart { vec3(2.0, 10.0, 2.0) } else if class == Class::SpawnLocation { vec3(8.0, 1.0, 8.0) } else if class.is_seat() { vec3(3.0, 1.0, 3.0) } else { vec3(4.0, 1.0, 2.0) };
            self.insert_part(class, 0, size);
            return;
        }
        self.mark();
        // Týmy fungují jen ve své službě.
        let parent = if class == Class::Team { self.dm.service(Class::Teams) } else { parent };
        let id = self.dm.create_in(class, class.name(), parent);
        self.open.insert(parent);
        self.sel = vec![id];
        self.reveal = true;
        if class == Class::Script {
            self.dm.put(id, Prop::Source, Value::Str(format!("print({:?})\n", i18n::raw("Ahoj, Goxxuxie!"))));
            self.open_script(id);
        }
    }

    fn open_script(&mut self, id: Id) {
        if !self.tabs.contains(&id) {
            self.tabs.push(id);
        }
        self.tab = Some(id);
    }

    fn save(&mut self, store: &mut Store) -> bool {
        let p = self.path.clone().unwrap_or_else(|| new_path(&self.dm.meta.title));
        match store.save_place(&self.dm, &p) {
            Ok(_) => {
                self.path = Some(p);
                self.dirty = false;
                store.toast(t("Uloženo"), tr!("Hra „{}“ je v Moje hry.", self.dm.meta.title));
                true
            }
            Err(e) => {
                store.toast(t("Uložení se nepovedlo"), e);
                false
            }
        }
    }

    // ── Zkoušení ────────────────────────────────────────────────────────

    pub fn testing(&self) -> bool {
        self.play.is_some() || self.loading.is_some()
    }
    pub fn start_test(&mut self, store: &Store) {
        self.log.clear();
        self.show_log = true;
        self.tab = None;
        self.brush = None;
        self.snd.hush();
        let mut dm = self.dm.clone();
        dm.changes.clear();
        self.loading = Some(Loading::test(store, dm));
    }

    fn stop_test(&mut self, store: &mut Store, ctx: &Context) {
        if let Some(mut p) = self.play.take() {
            self.drain(&p);
            p.close(store);
        }
        self.loading = None;
        ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
        ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
    }

    fn drain(&mut self, p: &Session) {
        if let Some(s) = &p.server {
            self.log.extend(s.log.try_iter().map(|(l, x)| (l, i18n::script_log(&x))));
        }
        if self.log.len() > 2000 {
            let n = self.log.len() - 2000;
            self.log.drain(..n);
        }
    }

    /// Připraví stav pro kontrolní snímek.
    pub fn demo(&mut self, what: &str, store: &Store) {
        match what {
            "skript" => self.script_first = true,
            "zkouska" => self.start_test(store),
            "model" => self.ribbon = 1,
            "zvuky" | "zvuk" => self.sound_demo(what == "zvuk", what == "zvuky"),
            "zvuky-program" => {
                self.sound_demo(false, false);
                self.snd.show_built();
            }
            "stavebnice" => {
                for n in 0..KITS.len() {
                    self.insert_kit(n);
                    let at = vec3((n % 4) as f32 * 26.0 - 40.0, 0.0, (n / 4) as f32 * -30.0);
                    for p in self.sel_parts() {
                        let mut c = self.dm.get(p).unwrap().cf();
                        c.p += at;
                        self.dm.put(p, Prop::CFrame, Value::CF(c));
                    }
                }
                self.tool = Tool::Move;
            }
            "otoceni" | "velikost" => {
                self.insert_part(Class::Part, 0, vec3(10.0, 5.0, 7.0));
                self.focus();
                self.tool = if what == "velikost" { Tool::Scale } else { Tool::Rotate };
            }
            "louka" | "kopce" | "hory" | "ostrov" | "souostrovi" => {
                (self.ribbon, self.brush) = (2, Some(Brush::Grow));
                let far = if what.starts_with("ost") || what.starts_with("sou") { 2.6f32 } else { 1.0 };
                self.cam = vec3(95.0, 80.0 / far.sqrt(), 125.0) * far;
                self.aim(vec3(0.0, 10.0, 0.0) - self.cam);
                self.make_land(["louka", "kopce", "hory", "ostrov", "souostrovi"].iter().position(|k| *k == what).unwrap());
            }
            _ => {}
        }
    }

    // ── Obrazovka ───────────────────────────────────────────────────────

    pub fn show(&mut self, ui: &mut Ui, store: &mut Store) -> End {
        let ctx = ui.ctx().clone();
        if self.script_first {
            self.script_first = false;
            let script = self.dm.iter().find(|i| i.class == Class::Script).map(|i| i.id);
            if let Some(s) = script {
                self.open_script(s);
                self.sel = vec![s];
                self.reveal = true;
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.quit = true;
        }
        self.keys(&ctx, store);
        let bar = |c: u32, x: i8, y: i8| egui::Frame::new().fill(Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)).inner_margin(Margin::symmetric(x, y));
        ui::need(&ctx, &self.dm.meta.title);
        let mut close = false;
        egui::Panel::top("studio-zalozky").resizable(false).frame(egui::Frame::new().fill(Color32::from_rgb(0xE9, 0xEC, 0xF0)).inner_margin(Margin { left: 6, right: 6, top: 4, bottom: 0 })).show(ui, |ui| close = self.tab_row(ui, store));
        egui::Panel::top("studio-pas").resizable(false).frame(bar(0xFFFFFF, 8, 5)).show(ui, |ui| self.ribbon(ui, store));
        let testing = self.testing();
        if !testing && self.panels.command {
            egui::Panel::bottom("studio-prikaz").resizable(false).frame(bar(0xFFFFFF, 8, 4)).show(ui, |ui| self.command_bar(ui));
        }
        if self.show_log {
            egui::Panel::bottom("studio-vystup").default_size(130.0).size_range(70.0..=400.0).resizable(true).frame(bar(0xF4F5F7, 6, 4)).show(ui, |ui| self.output(ui));
        }
        if !testing && self.panels.objects {
            egui::Panel::left("studio-objekty").default_size(188.0).size_range(150.0..=360.0).resizable(true).frame(bar(0xF7F8FA, 5, 4)).show(ui, |ui| self.objects(ui));
        }
        if !testing && (self.panels.explorer || self.panels.props) {
            egui::Panel::right("studio-pravy").default_size(300.0).size_range(230.0..=520.0).resizable(true).frame(bar(0xF7F8FA, 5, 4)).show(ui, |ui| {
                let h = ui.available_height();
                match (self.panels.explorer, self.panels.props) {
                    (true, true) => {
                        egui::Panel::bottom("studio-vlastnosti").default_size(h * 0.52).size_range(120.0..=(h - 120.0).max(121.0)).resizable(true).frame(egui::Frame::new()).show(ui, |ui| self.properties(ui));
                        CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| self.explorer(ui));
                    }
                    (true, _) => self.explorer(ui),
                    _ => self.properties(ui),
                }
            });
        }
        CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0xD8, 0xDB, 0xDF))).show(ui, |ui| {
            if let Some(l) = &mut self.loading {
                match l.show(ui, store) {
                    Some(Ok(s)) => {
                        self.play = Some(Box::new(s));
                        self.loading = None;
                    }
                    Some(Err(e)) => {
                        self.log.push((Level::Error, e));
                        self.loading = None;
                    }
                    None => {}
                }
            } else if let Some(mut p) = self.play.take() {
                let out = p.show(ui, store);
                self.drain(&p);
                self.play = Some(p);
                if let Out::Leave(why) = out {
                    if let Some(w) = why {
                        self.log.push((Level::Error, w));
                    }
                    self.stop_test(store, &ctx);
                }
            } else {
                if !self.tabs.is_empty() {
                    self.tab_strip(ui);
                }
                match self.tab {
                    Some(id) => self.editor(ui, id),
                    None => self.viewport(ui, store),
                }
            }
        });
        self.sync();
        self.meta_dialog(&ctx, store);
        self.sky_dialog(&ctx, store);
        self.sound_dialogs(&ctx, store);
        if close {
            self.quit = true;
        }
        if self.quit {
            return self.quit_dialog(&ctx, store);
        }
        End::Stay
    }

    pub fn close(&mut self, store: &mut Store, ctx: &Context) {
        self.stop_test(store, ctx);
        if let Some(t) = self.target.as_mut().and_then(|t| t.egui_id.take()) {
            store.r.rs.renderer.write().free_texture(&t);
        }
    }

    fn keys(&mut self, ctx: &Context, store: &mut Store) {
        let testing = self.play.is_some() || self.loading.is_some();
        let (f5, save) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::F5), i.consume_key(Modifiers::COMMAND, Key::S)));
        if f5 {
            if testing { self.stop_test(store, ctx) } else { self.start_test(store) }
            return;
        }
        if save && !testing {
            self.save(store);
        }
        if testing || self.tab.is_some() || ctx.egui_wants_keyboard_input() || self.meta_open || self.quit || self.snd.busy() {
            return;
        }
        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if cmd(Key::Z) {
            self.step(true);
        }
        if cmd(Key::Y) {
            self.step(false);
        }
        if cmd(Key::D) {
            self.duplicate();
        }
        if cmd(Key::G) {
            self.group();
        }
        if cmd(Key::U) {
            self.ungroup();
        }
        if cmd(Key::A) {
            self.sel = self.dm.children(self.dm.workspace()).to_vec();
        }
        // Kopírování a vkládání hlásí systém jako samostatné události.
        let (mut copy, mut cut, mut paste) = (false, false, false);
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    Event::Copy => copy = true,
                    Event::Cut => cut = true,
                    Event::Paste(_) => paste = true,
                    Event::Key { key: Key::V, pressed: true, modifiers, .. } if modifiers.command => paste = true,
                    _ => {}
                }
            }
        });
        if copy || cut {
            self.copy();
        }
        if cut {
            self.delete();
        }
        if paste {
            self.paste(None);
        }
        let key = |k: Key| ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none());
        if key(Key::Delete) || key(Key::Backspace) {
            self.delete();
        }
        if key(Key::F) {
            self.focus();
        }
        if key(Key::F2) {
            if let Some(i) = self.sel.first() {
                self.rename = Some((*i, self.dm.name(*i).into(), true));
            }
        }
        if key(Key::Escape) && self.brush.take().is_none() {
            self.sel.clear();
        }
        for (k, t) in [(Key::Num1, Tool::Select), (Key::Num2, Tool::Move), (Key::Num3, Tool::Scale), (Key::Num4, Tool::Rotate)] {
            let hit = ctx.input(|i| i.modifiers.is_none() && i.events.iter().any(|e| matches!(e, Event::Key { key, physical_key, pressed: true, .. } if *key == k || *physical_key == Some(k))));
            if hit {
                self.tool = t;
                self.brush = None;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::R) && i.modifiers.command) {
            self.turn(Vec3::Y);
        }
        if ctx.input(|i| i.key_pressed(Key::T) && i.modifiers.command) {
            self.turn(Vec3::X);
        }
    }

    /// Otočí výběr o 90° kolem středu.
    fn turn(&mut self, axis: Vec3) {
        let Some((a, b)) = self.sel_bounds() else { return };
        self.mark();
        let (c, q) = ((a + b) * 0.5, Quat::from_axis_angle(axis, std::f32::consts::FRAC_PI_2));
        for p in self.sel_parts() {
            let f = self.dm.get(p).unwrap().cf();
            self.dm.put(p, Prop::CFrame, Value::CF(CF::new(c + q * (f.p - c), (q * f.r).normalize())));
        }
    }

    fn focus(&mut self) {
        if let Some((a, b)) = self.sel_bounds() {
            self.cam = (a + b) * 0.5 - self.look() * ((b - a).length() * 1.1 + 6.0);
        }
    }

    fn output(&mut self, ui: &mut Ui) {
        if dock_title(ui, t("Výstup")) {
            self.show_log = false;
        }
        if ui.put(Rect::from_min_size(pos2(ui.max_rect().right() - 120.0, ui.max_rect().top() + 1.0), vec2(90.0, 19.0)), Button::new(RichText::new(t("Vyčistit")).font(font(12.0))).frame(false)).clicked() {
            self.log.clear();
        }
        ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show_rows(ui, 17.0, self.log.len(), |ui, r| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (l, t) in &self.log[r] {
                let c = match l {
                    Level::Info => TEXT,
                    Level::Warn => Color32::from_rgb(0xB0, 0x6A, 0x00),
                    Level::Error => RED,
                };
                ui.add(Label::new(RichText::new(t.replace('\n', "  ")).font(FontId::monospace(13.0)).color(c)).truncate().selectable(true)).on_hover_text(t);
            }
        });
    }

    // ── Průzkumník ──────────────────────────────────────────────────────

    fn rows(&self) -> Vec<(Id, u32, bool)> {
        fn walk(s: &Studio, id: Id, d: u32, q: &str, out: &mut Vec<(Id, u32, bool)>) {
            let kids = s.dm.children(id);
            if q.is_empty() {
                out.push((id, d, !kids.is_empty()));
                if s.open.contains(&id) {
                    kids.iter().for_each(|k| walk(s, *k, d + 1, q, out));
                }
            } else {
                if s.dm.name(id).to_lowercase().contains(q) || s.dm.class(id).is_some_and(|c| c.name().to_lowercase().contains(q)) {
                    out.push((id, 0, false));
                }
                kids.iter().for_each(|k| walk(s, *k, d + 1, q, out));
            }
        }
        let mut v = vec![];
        let q = self.filter.trim().to_lowercase();
        for c in SHOWN {
            walk(self, self.dm.service(*c), 0, &q, &mut v);
        }
        v
    }

    fn explorer(&mut self, ui: &mut Ui) {
        if dock_title(ui, t("Průzkumník")) {
            self.panels.explorer = false;
        }
        ui.add(TextEdit::singleline(&mut self.filter).hint_text(t("Hledat v průzkumníku")).desired_width(f32::INFINITY));
        let reveal = std::mem::take(&mut self.reveal);
        if reveal {
            for s in self.sel.clone() {
                let mut c = self.dm.parent(s);
                while let Some(p) = c {
                    self.open.insert(p);
                    c = self.dm.parent(p);
                }
            }
        }
        let rows = self.rows();
        const H: f32 = 22.0;
        let mut area = ScrollArea::vertical().id_salt("strom").auto_shrink(false);
        if reveal {
            if let Some(n) = self.sel.first().and_then(|s| rows.iter().position(|r| r.0 == *s)) {
                area = area.vertical_scroll_offset((n as f32 * H - 80.0).max(0.0));
            }
        }
        let mut drop_on = None;
        area.show_rows(ui, H, rows.len(), |ui, r| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (id, depth, kids) in rows[r].iter().copied() {
                let Some((name, class)) = self.dm.get(id).map(|i| (i.name.clone(), i.class)) else { continue };
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::click_and_drag());
                let on = self.sel.contains(&id);
                let p = ui.painter();
                if on || resp.hovered() {
                    p.rect_filled(r, 2.0, if on { Color32::from_rgb(0xBF, 0xDD, 0xF7) } else { Color32::from_rgb(0xE6, 0xEC, 0xF2) });
                }
                let x = r.left() + 4.0 + depth as f32 * 15.0;
                let arrow = Rect::from_min_size(pos2(x, r.top()), vec2(16.0, H));
                if kids {
                    let c = arrow.center();
                    let tri = if self.open.contains(&id) { [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.5)] } else { [vec2(-2.0, -4.0), vec2(3.5, 0.0), vec2(-2.0, 4.0)] };
                    p.add(Shape::convex_polygon(tri.map(|v| c + v).to_vec(), Color32::from_gray(110), Stroke::NONE));
                }
                let (g, col) = icon(class);
                p.text(pos2(x + 25.0, r.center().y), Align2::CENTER_CENTER, g, font(14.0), col);
                let tr = Rect::from_min_max(pos2(x + 37.0, r.top() + 1.0), r.max - vec2(2.0, 1.0));
                if let Some((rid, text, first)) = self.rename.as_mut().filter(|n| n.0 == id) {
                    let e = ui.put(tr, TextEdit::singleline(text).margin(Margin::symmetric(3, 0)));
                    if std::mem::take(first) {
                        e.request_focus();
                    }
                    if e.lost_focus() {
                        let (rid, text) = (*rid, text.trim().to_string());
                        let cancel = ui.input(|i| i.key_pressed(Key::Escape));
                        self.rename = None;
                        if !text.is_empty() && !cancel && text != name && !class.is_service() {
                            self.mark();
                            self.dm.set_name(rid, &text);
                        }
                    }
                    continue;
                }
                ui::clipped(p, tr.min + vec2(0.0, 1.0), &i18n::shown(name.clone()), font(14.0), TEXT, tr.width(), 1);
                let ptr = ui.input(|i| i.pointer.interact_pos());
                if resp.clicked() {
                    if kids && ptr.is_some_and(|q| arrow.contains(q)) {
                        if !self.open.remove(&id) {
                            self.open.insert(id);
                        }
                    } else {
                        let multi = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                        self.pick(id, multi);
                        if class != Class::Script && self.tab.is_some() {
                            self.tab = None;
                        }
                    }
                }
                if resp.double_clicked() {
                    if class == Class::Script {
                        self.open_script(id);
                    } else if !class.is_service() {
                        self.rename = Some((id, name.clone(), true));
                    }
                }
                if resp.drag_started() && !class.is_service() {
                    self.tree_drag = Some(id);
                }
                if let (Some(d), Some(q)) = (self.tree_drag, ptr) {
                    if r.contains(q) && d != id {
                        ui.painter().rect_stroke(r, 2.0, Stroke::new(1.5, ORANGE), StrokeKind::Inside);
                        if ui.input(|i| i.pointer.any_released()) {
                            drop_on = Some((d, id));
                        }
                    }
                }
                resp.context_menu(|ui| {
                    if !self.sel.contains(&id) {
                        self.sel = vec![id];
                    }
                    ui.menu_button(t("Přidat"), |ui| {
                        for c in INSERT {
                            if ui.button(c.name()).clicked() {
                                self.insert_class(*c, id);
                                ui.close();
                            }
                        }
                    });
                    if class == Class::Script && ui.button(t("Otevřít skript")).clicked() {
                        self.open_script(id);
                        ui.close();
                    }
                    if ui.button(t("Vložit sem ze schránky")).clicked() {
                        self.paste(Some(id));
                        ui.close();
                    }
                    if !class.is_service() {
                        for (n, a) in [("Přejmenovat", 0), ("Kopírovat", 1), ("Duplikovat", 2), ("Seskupit", 3), ("Rozdělit", 4), ("Smazat", 5)] {
                            if ui.button(t(n)).clicked() {
                                match a {
                                    0 => self.rename = Some((id, name.clone(), true)),
                                    1 => self.copy(),
                                    2 => self.duplicate(),
                                    3 => self.group(),
                                    4 => self.ungroup(),
                                    _ => self.delete(),
                                }
                                ui.close();
                            }
                        }
                    }
                });
            }
        });
        if let Some((d, to)) = drop_on {
            let list = if self.sel.contains(&d) { self.sel.clone() } else { vec![d] };
            self.mark();
            for i in list {
                if !self.dm.class(i).is_none_or(|c| c.is_service()) && i != to && !self.dm.is_descendant(to, i) {
                    self.dm.set_parent(i, Some(to));
                }
            }
            self.open.insert(to);
        }
        if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
            self.tree_drag = None;
        }
    }

    fn pick(&mut self, id: Id, multi: bool) {
        if multi {
            if self.sel.contains(&id) {
                self.sel.retain(|x| *x != id);
            } else {
                self.sel.push(id);
            }
        } else {
            self.sel = vec![id];
        }
    }

    // ── Vlastnosti ──────────────────────────────────────────────────────

    fn properties(&mut self, ui: &mut Ui) {
        let first = self.sel.first().and_then(|i| self.dm.get(*i)).cloned();
        let title = match &first {
            Some(i) if self.sel.len() > 1 => format!("{} – {} (+{})", t("Vlastnosti"), i.class.name(), self.sel.len() - 1),
            Some(i) => format!("{} – {}", t("Vlastnosti"), i.class.name()),
            None => t("Vlastnosti").to_string(),
        };
        if dock_title(ui, &title) {
            self.panels.props = false;
        }
        let Some(first) = first else {
            ui::para(ui, i18n::raw("Klikni na díl ve světě nebo v průzkumníku."), font(13.5), DIM);
            return;
        };
        ui.add(TextEdit::singleline(&mut self.prop_filter).hint_text(t("Hledat vlastnost")).desired_width(f32::INFINITY));
        let q = self.prop_filter.trim().to_lowercase();
        let fits = |n: &str| q.is_empty() || n.to_lowercase().contains(&q);
        let mut set: Vec<(Prop, Value)> = vec![];
        ScrollArea::vertical().id_salt("vlastnosti").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            let row = |ui: &mut Ui, name: &str, tip: &str, add: &mut dyn FnMut(&mut Ui)| {
                ui.horizontal(|ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(104.0, 20.0), Sense::hover());
                    ui::clipped(ui.painter(), r.min + vec2(2.0, 1.0), name, font(13.5), TEXT, 102.0, 1);
                    if !tip.is_empty() {
                        resp.on_hover_text(tip);
                    }
                    add(ui);
                });
            };
            for (g, group) in GROUPS.iter().enumerate() {
                let list: Vec<Prop> = first.class.defaults().iter().map(|d| d.0).filter(|p| prop_group(*p) == g && (fits(p.name()) || *p == Prop::CFrame && (fits("Position") || fits("Orientation")))).collect();
                let name = g == 0 && !first.class.is_service() && fits("Name");
                if list.is_empty() && !name {
                    continue;
                }
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
                let shut = self.folded.contains(group) && q.is_empty();
                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0xE6, 0xEA, 0xEE));
                let c = r.left_center() + vec2(9.0, 0.0);
                let tri = if shut { [vec2(-2.0, -4.0), vec2(3.5, 0.0), vec2(-2.0, 4.0)] } else { [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.5)] };
                ui.painter().add(Shape::convex_polygon(tri.map(|v| c + v).to_vec(), DIM, Stroke::NONE));
                ui.painter().text(r.left_center() + vec2(19.0, 0.0), Align2::LEFT_CENTER, t(group), bold(12.5), TEXT);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, t(group)));
                if resp.clicked() && !self.folded.remove(group) {
                    self.folded.insert(group);
                }
                if shut {
                    continue;
                }
                if name {
                    let mut n = first.name.clone();
                    let mut hit = false;
                    row(ui, "Name", t("Jméno, pod kterým díl najdou skripty."), &mut |ui| hit = ui.add(TextEdit::singleline(&mut n).desired_width(f32::INFINITY)).changed());
                    if hit {
                        self.mark_edit(first.id, "Name");
                        self.dm.set_name(first.id, &n);
                    }
                }
                for p in list {
                    let Some(v) = first.get(p).cloned() else { continue };
                    let mut out = None;
                    match v {
                        Value::CF(c) => {
                            let (mut pos, mut rot) = (c.p, c.euler_deg());
                            row(ui, "Position", t("Poloha středu ve studech."), &mut |ui| {
                                if vec_edit(ui, &mut pos, 0.1) {
                                    out = Some(Value::CF(CF::new(pos, c.r)));
                                }
                            });
                            row(ui, "Orientation", t("Natočení ve stupních."), &mut |ui| {
                                if vec_edit(ui, &mut rot, 1.0) {
                                    out = Some(Value::CF(CF::with_euler_deg(c.p, rot)));
                                }
                            });
                        }
                        Value::Str(_) if p == Prop::Source => row(ui, "Source", t("Zdrojový kód v Lua."), &mut |ui| {
                            if ui.button(t("Otevřít skript")).clicked() {
                                self.open_script(first.id);
                            }
                        }),
                        Value::Str(ref s) if p == Prop::SoundFile => row(ui, p.name(), t(prop_help(p)), &mut |ui| out = self.sound_choice(ui, s).map(Value::Str)),
                        // Obrázek je dlouhý text, do políčka nepatří.
                        Value::Str(ref s) if p == Prop::SkyImage => row(ui, p.name(), t(prop_help(p)), &mut |ui| {
                            ui.label(RichText::new(if s.is_empty() { "–".into() } else { format!("{} kB", s.len() * 3 / 4096) }).color(DIM));
                        }),
                        _ => row(ui, p.name(), t(prop_help(p)), &mut |ui| out = value_edit(ui, p, &v)),
                    }
                    if let Some(v) = out {
                        set.push((p, v));
                    }
                }
            }
        });
        for (p, v) in set {
            self.mark_edit(first.id, p.name());
            for id in self.sel.clone() {
                if self.dm.class(id).is_some_and(|c| c.has(p)) {
                    let mut v = v.clone();
                    // U více dílů se poloha mění každému zvlášť o stejný rozdíl.
                    if let (Value::CF(new), Some(i)) = (&v, self.dm.get(id)) {
                        let old = first.cf();
                        if id != first.id {
                            v = Value::CF(CF::new(i.cf().p + new.p - old.p, i.cf().r));
                        }
                    }
                    let _ = self.dm.set(id, p, v);
                }
            }
        }
    }

    // ── Skripty ─────────────────────────────────────────────────────────

    fn tab_strip(&mut self, ui: &mut Ui) {
        let mut close = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let tab = |ui: &mut Ui, name: String, on: bool, x: bool| {
                let g = ui.painter().layout_no_wrap(name, if on { bold(14.0) } else { font(14.0) }, TEXT);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + if x { 44.0 } else { 24.0 }, 28.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, if on { Color32::WHITE } else { Color32::from_rgb(0xC6, 0xCB, 0xD1) });
                ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y * 0.5), g, TEXT);
                let xr = Rect::from_center_size(r.right_center() - vec2(14.0, 0.0), Vec2::splat(18.0));
                if x {
                    for s in [-1.0, 1.0] {
                        ui.painter().line_segment([xr.center() + vec2(-4.0, -4.0 * s), xr.center() + vec2(4.0, 4.0 * s)], Stroke::new(1.5, DIM));
                    }
                }
                let on_x = x && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| xr.contains(p));
                (resp.clicked() && !on_x, resp.clicked() && on_x || resp.middle_clicked() && x)
            };
            if tab(ui, t("Svět").into(), self.tab.is_none(), false).0 {
                self.tab = None;
            }
            for id in self.tabs.clone() {
                let par = self.dm.parent(id).map(|p| self.dm.name(p).to_string()).unwrap_or_default();
                let (a, b) = tab(ui, format!("{par} / {}", self.dm.name(id)), self.tab == Some(id), true);
                if a {
                    self.tab = Some(id);
                }
                if b {
                    close = Some(id);
                }
            }
        });
        if let Some(c) = close {
            self.tabs.retain(|t| *t != c);
            if self.tab == Some(c) {
                self.tab = None;
            }
        }
    }

    fn editor(&mut self, ui: &mut Ui, id: Id) {
        let Some(old) = self.dm.get(id).map(|i| i.text(Prop::Source).to_string()) else { return };
        let mut text = old.clone();
        if code::editor(ui, id, &mut text) {
            self.mark_edit(id, "Source");
            let _ = self.dm.set(id, Prop::Source, Value::Str(text));
        }
    }

    // ── Svět ────────────────────────────────────────────────────────────

    fn look(&self) -> Vec3 {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        vec3(-sy * cp, sp, -cy * cp)
    }

    fn viewport(&mut self, ui: &mut Ui, store: &mut Store) {
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        let resp = ui.interact(rect, egui::Id::unique("studio-svet"), Sense::click_and_drag());
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let typing = ctx.egui_wants_keyboard_input();

        // Let kamerou: pravé tlačítko rozhlížení, WASD a QE pohyb, kolečko dopředu.
        let look = self.look();
        let cf = CF::look_at(Vec3::ZERO, look);
        let mut go = Vec3::ZERO;
        ctx.input(|i| {
            if !typing && !i.modifiers.command {
                let k = |a| i.key_down(a) as i32 as f32;
                go += look * (k(Key::W) - k(Key::S)) + cf.right() * (k(Key::D) - k(Key::A)) + Vec3::Y * (k(Key::E) - k(Key::Q));
                go *= if i.modifiers.shift { 12.0 } else { 45.0 } * dt;
            }
            if resp.contains_pointer() {
                go += look * i.smooth_scroll_delta().y * 0.12;
            }
        });
        if resp.dragged_by(PointerButton::Middle) {
            let d = resp.drag_delta();
            go += (cf.up() * d.y - cf.right() * d.x) * 0.06;
        }
        let looking = resp.dragged_by(PointerButton::Secondary);
        if looking {
            let d = ctx.input(|i| i.pointer.motion().unwrap_or(i.pointer.delta())) * 0.0045 * store.profile.settings.sensitivity;
            self.yaw -= d.x;
            self.pitch = (self.pitch - d.y).clamp(-1.54, 1.54);
        }
        if looking != self.look_drag {
            self.look_drag = looking;
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(if looking { CursorGrab::Locked } else { CursorGrab::None }));
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(!looking));
        }
        self.cam = (self.cam + go).clamp(Vec3::splat(-5000.0), Vec3::splat(5000.0));
        if go != Vec3::ZERO {
            ctx.request_repaint();
        }

        let cam = Camera { cf: CF::new(self.cam, CF::look_at(Vec3::ZERO, self.look()).r), fov: 60f32.to_radians() };
        let v = View { cam, rect };
        let mut spot = None;
        match self.brush {
            Some(b) => spot = self.brushing(b, &resp, &v, &ctx, dt, store),
            None => self.manipulate(ui, &resp, &v, &ctx),
        }
        self.sync();

        let ppp = ctx.pixels_per_point();
        let px = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        if self.target.as_ref().is_none_or(|t| t.size != px) {
            let old = self.target.take().and_then(|t| t.egui_id);
            let mut t = store.r.target(px.0, px.1);
            store.r.register(&mut t, old);
            self.target = Some(t);
        }
        self.frame.reset();
        self.scene.sky.fast = true;
        self.scene.sky.calm = !store.profile.settings.flashes;
        self.scene.draw_world(&self.dm, self.cam, dt, &mut self.frame);
        self.scene.draw_signs(&self.dm, self.cam, ui.ctx(), &mut self.frame);
        self.scene.draw_npcs(&self.dm, &HashSet::new(), 0.0, &mut self.frame);
        let tg = self.target.as_ref().unwrap();
        let mut env = self.scene.sky.env(&self.dm);
        if let Some(h) = &mut self.world.run {
            // Celý den za 24 vteřin.
            *h = (*h + dt).rem_euclid(24.0);
            (env.clock, env.runs) = (*h, true);
        }
        store.r.draw(tg, &cam, &env, &mut self.frame);
        let p = ui.painter_at(rect);
        p.image(tg.egui_id.unwrap(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        self.draw_gizmos(&p, &v, ctx.input(|i| i.pointer.hover_pos()));
        if let Some(at) = spot {
            for w in ring_points(at + Vec3::Y * 0.3, Vec3::Y, self.brush_size).windows(2) {
                v.line(&p, w[0], w[1], Stroke::new(2.5, if self.stroking { ORANGE } else { Color32::WHITE }));
            }
        }
        let hint = if self.brush.is_some() { t("Táhni levým tlačítkem po krajině · Esc: konec štětce") } else { t("Pravé tlačítko: rozhlížení · WASD QE: pohyb · F: přiblížit výběr · Alt + klik: jeden díl z modelu") };
        ui::outlined(&p, rect.left_bottom() + vec2(10.0, -8.0), Align2::LEFT_BOTTOM, hint, font(12.5), Color32::WHITE);
        // Oheň, voda a láva se hýbou, stačí ale nižší tempo.
        ctx.request_repaint_after(std::time::Duration::from_millis(if self.drag.is_some() || self.stroking { 5 } else { 33 }));
    }

    /// Úchyty aktuálního nástroje: (střed, osa, znaménko, index osy, poloha).
    fn handles(&self) -> Vec<(Vec3, f32, usize, Vec3)> {
        let Some((a, b)) = self.sel_bounds() else { return vec![] };
        let parts = self.sel_parts();
        let one = (parts.len() == 1).then(|| self.dm.get(parts[0])).flatten();
        let mut v = vec![];
        match self.tool {
            Tool::Move => {
                let (c, h) = ((a + b) * 0.5, (b - a) * 0.5);
                let gap = 1.0 + c.distance(self.cam) * 0.05;
                for (i, ax) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                    for s in [-1.0, 1.0] {
                        v.push((ax, s, i, c + ax * s * (h[i] + gap)));
                    }
                }
            }
            Tool::Scale => {
                if let Some(p) = one {
                    let (cf, h) = (p.cf(), p.size() * 0.5);
                    let gap = 0.4 + cf.p.distance(self.cam) * 0.02;
                    for (i, ax) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                        for s in [-1.0, 1.0] {
                            let d = cf.r * ax;
                            v.push((d, s, i, cf.p + d * s * (h[i] + gap)));
                        }
                    }
                }
            }
            _ => {}
        }
        v
    }

    fn ring(&self) -> Option<(Vec3, f32)> {
        let (a, b) = self.sel_bounds()?;
        let c = (a + b) * 0.5;
        Some((c, ((b - a).length() * 0.5 + 0.5).max(c.distance(self.cam) * 0.09)))
    }

    fn hot(&self, v: &View, at: Pos2) -> Option<(Vec3, f32, usize, Vec3)> {
        if self.tool == Tool::Rotate {
            let (c, r) = self.ring()?;
            return [Vec3::X, Vec3::Y, Vec3::Z]
                .into_iter()
                .enumerate()
                .filter_map(|(i, ax)| {
                    let d = ring_points(c, ax, r).windows(2).filter_map(|w| Some(seg_dist(at, v.project(w[0])?, v.project(w[1])?))).fold(f32::MAX, f32::min);
                    // Kuličky mají přednost před cizím kroužkem, který vede těsně vedle.
                    let ball = ring_balls(c, i, r).iter().filter_map(|b| Some(v.project(*b)?.distance(at) - 9.0)).fold(f32::MAX, f32::min);
                    let d = d.min(ball);
                    (d < 9.0).then_some((d, (ax, 1.0, i, c)))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|x| x.1);
        }
        self.handles()
            .into_iter()
            .filter_map(|h| Some((v.project(h.3)?.distance(at), h)))
            .filter(|h| h.0 < 14.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|h| h.1)
    }

    fn manipulate(&mut self, ui: &Ui, resp: &Response, v: &View, ctx: &Context) {
        let Some(at) = ctx.input(|i| i.pointer.interact_pos()) else { return };
        let ray = v.ray(at);
        let grab = |s: &Self| -> Vec<(Id, CF, Vec3)> { s.sel_parts().into_iter().filter_map(|i| s.dm.get(i).map(|p| (i, p.cf(), p.size()))).collect() };
        let pressed = resp.contains_pointer() && ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
        if pressed && self.drag.is_none() {
            if let Some((axis, sign, index, pos)) = self.hot(v, at) {
                let from = if self.tool == Tool::Rotate { ring_angle(pos, axis, ray) } else { axis_param(pos, axis, ray) };
                if let Some(from) = from {
                    self.mark();
                    self.drag = Some(Drag::Axis { axis, sign, index, from, pivot: pos, parts: grab(self) });
                }
            } else {
                let land = self.dm.service(Class::Terrain);
                let hit = self.phys.raycast(ray.0, ray.1, 3000.0, false, &|_| false).filter(|h| h.id != land);
                let (multi, alone) = ui.input(|i| (i.modifiers.command || i.modifiers.shift, i.modifiers.alt));
                match hit {
                    Some(h) => {
                        let id = if alone { h.id } else { self.top_model(h.id) };
                        let was = self.sel.contains(&id);
                        if multi || !was {
                            self.pick(id, multi);
                            self.reveal = true;
                        }
                        if !multi && self.tool != Tool::Rotate {
                            if let Some((a, b)) = self.sel_bounds() {
                                self.drag = Some(Drag::Free { grab: h.point, half: (b - a) * 0.5, center: (a + b) * 0.5, parts: grab(self), moved: false });
                            }
                        }
                    }
                    None if !multi => self.sel.clear(),
                    None => {}
                }
            }
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            if let Some(d) = self.drag.take() {
                self.drag = Some(self.pull(d, ray, resp.drag_delta() != Vec2::ZERO));
            }
        } else {
            self.drag = None;
        }
    }

    fn top_model(&self, id: Id) -> Id {
        let ws = self.dm.workspace();
        let (mut cur, mut best) = (id, id);
        while let Some(p) = self.dm.parent(cur).filter(|p| *p != ws) {
            if self.dm.class(p) == Some(Class::Model) {
                best = p;
            }
            cur = p;
        }
        best
    }

    fn pull(&mut self, d: Drag, ray: (Vec3, Vec3), dragging: bool) -> Drag {
        let step = |v: f32, s: f32| if s > 0.0 { (v / s).round() * s } else { v };
        match d {
            Drag::Axis { axis, sign, index, from, pivot, parts } => {
                match self.tool {
                    Tool::Rotate => {
                        if let Some(a) = ring_angle(pivot, axis, ray) {
                            let k = step((a - from).to_degrees(), self.angle).to_radians();
                            let q = Quat::from_axis_angle(axis, k);
                            for (id, c, _) in &parts {
                                self.dm.put(*id, Prop::CFrame, Value::CF(CF::new(pivot + q * (c.p - pivot), (q * c.r).normalize())));
                            }
                        }
                    }
                    Tool::Scale => {
                        if let (Some(t), Some((id, c, s))) = (axis_param(pivot, axis, ray), parts.first()) {
                            let grow = step((t - from) * sign, self.snap).max(0.1 - s[index]);
                            let mut n = *s;
                            n[index] = (s[index] + grow).max(0.1);
                            // Koule a válec mají kruhový průřez, rozměry se mění společně.
                            match self.dm.get(*id).map(|i| i.enumv(Prop::Shape)) {
                                Some(1) => n = Vec3::splat(n[index]),
                                Some(2) if index != 1 => (n.x, n.z) = (n[index], n[index]),
                                _ => {}
                            }
                            self.dm.put(*id, Prop::Size, Value::V3(n));
                            self.dm.put(*id, Prop::CFrame, Value::CF(CF::new(c.p + axis * sign * (n[index] - s[index]) * 0.5, c.r)));
                        }
                    }
                    _ => {
                        if let Some(t) = axis_param(pivot, axis, ray) {
                            let k = step(t - from, self.snap);
                            for (id, c, _) in &parts {
                                self.dm.put(*id, Prop::CFrame, Value::CF(CF::new(c.p + axis * k, c.r)));
                            }
                        }
                    }
                }
                Drag::Axis { axis, sign, index, from, pivot, parts }
            }
            Drag::Free { grab, half, center, parts, mut moved } => {
                if dragging || moved {
                    let ids: HashSet<Id> = parts.iter().map(|p| p.0).collect();
                    let hit = self.phys.raycast(ray.0, ray.1, 600.0, false, &|i| ids.contains(&i));
                    // Mimo ostatní díly se táhne ve vodorovné rovině, kde byl díl uchopen.
                    let to = match hit {
                        Some(h) => {
                            // Na svahu díl zůstane rovně a jen se položí na zem.
                            let n = if self.dm.class(h.id) == Some(Class::Terrain) { Vec3::Y } else { h.normal };
                            let mut c = h.point + n * half.dot(n.abs());
                            for i in 0..3 {
                                if n[i].abs() < 0.7 {
                                    c[i] = center[i] + step(h.point[i] - grab[i], self.snap);
                                }
                            }
                            Some(c)
                        }
                        None if ray.1.y.abs() > 0.02 => {
                            let t = (grab.y - ray.0.y) / ray.1.y;
                            (t > 0.0 && t < 600.0).then(|| {
                                let p = ray.0 + ray.1 * t;
                                vec3(center.x + step(p.x - grab.x, self.snap), center.y, center.z + step(p.z - grab.z, self.snap))
                            })
                        }
                        None => None,
                    };
                    if let Some(c) = to {
                        if !moved {
                            self.mark();
                            moved = true;
                        }
                        for (id, o, _) in &parts {
                            self.dm.put(*id, Prop::CFrame, Value::CF(CF::new(o.p + c - center, o.r)));
                        }
                    }
                }
                Drag::Free { grab, half, center, parts, moved }
            }
        }
    }

    fn draw_gizmos(&self, p: &Painter, v: &View, at: Option<Pos2>) {
        let blue = Stroke::new(1.6, Color32::from_rgb(0x2F, 0xA8, 0xFF));
        let parts = self.sel_parts();
        for id in parts.iter().take(400) {
            let Some(i) = self.dm.get(*id) else { continue };
            box_lines(p, v, &i.cf(), i.size() * 0.5 + 0.03, blue);
        }
        let colors = [Color32::from_rgb(0xE8, 0x45, 0x3C), Color32::from_rgb(0x46, 0xB8, 0x4B), Color32::from_rgb(0x3D, 0x7B, 0xF0)];
        let hot = match &self.drag {
            Some(Drag::Axis { index, sign, .. }) => Some((*index, *sign)),
            Some(_) => None,
            None => at.and_then(|a| self.hot(v, a)).map(|h| (h.2, h.1)),
        };
        if self.tool == Tool::Rotate {
            if let Some((c, r)) = self.ring() {
                for (i, ax) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                    let on = hot.is_some_and(|h| h.0 == i);
                    let k = if on { ORANGE } else { colors[i] };
                    for w in ring_points(c, ax, r).windows(2) {
                        v.line(p, w[0], w[1], Stroke::new(if on { 3.0 } else { 1.4 }, k));
                    }
                    for b in ring_balls(c, i, r).iter().filter_map(|b| v.project(*b)) {
                        p.circle(b, if on { 9.0 } else { 7.5 }, k, Stroke::new(1.0, shade(k, 0.7)));
                        p.circle_filled(b - vec2(2.2, 2.4), 2.2, shade(k, 1.5));
                    }
                }
            }
        }
        for (ax, s, i, pos) in self.handles() {
            let on = hot == Some((i, s));
            let c = if on { ORANGE } else { colors[i] };
            let Some(a) = v.project(pos) else { continue };
            if self.tool == Tool::Scale {
                p.circle_filled(a, if on { 8.0 } else { 6.5 }, c);
                p.circle_stroke(a, if on { 8.0 } else { 6.5 }, Stroke::new(1.0, Color32::WHITE));
            } else {
                let k = pos.distance(self.cam) * 0.028;
                let (Some(b), Some(e)) = (v.project(pos - ax * s * k), v.project(pos + ax * s * k)) else { continue };
                p.line_segment([b, a], Stroke::new(if on { 5.0 } else { 3.5 }, c));
                let d = (e - a).normalized();
                let n = vec2(-d.y, d.x) * if on { 9.0 } else { 7.5 };
                let tip = a + d * 16.0;
                p.add(Shape::convex_polygon(vec![a + n, tip, a - n], c, Stroke::NONE));
            }
        }
    }

    // ── Dialogy ─────────────────────────────────────────────────────────

    fn meta_dialog(&mut self, ctx: &Context, store: &mut Store) {
        if !self.meta_open {
            return;
        }
        let mut done = false;
        let mut m = self.dm.meta.clone();
        let r = Modal::new(egui::Id::unique("udaje")).frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(24.0)).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(t("Údaje o hře")).font(font(24.0)));
            ui.add_space(6.0);
            ui.label(t("Název"));
            ui.add(TextEdit::singleline(&mut m.title).char_limit(50).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
            ui.label(t("Popis"));
            ui.add(TextEdit::multiline(&mut m.description).char_limit(1000).desired_rows(4).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
            ui.horizontal(|ui| {
                ui.label(t("Žánr"));
                ComboBox::from_id_salt("zanr").selected_text(i18n::game(&m.genre)).show_ui(ui, |ui| {
                    for g in ["Městečko", "Překážky", "Tycoon", "Přežití", "Boj", "Závody", "Hádanky", "Ostatní"] {
                        ui.selectable_value(&mut m.genre, g.into(), t(g));
                    }
                });
                ui.add_space(16.0);
                ui.label(t("Nejvíc hráčů"));
                ui.add(DragValue::new(&mut m.max_players).range(1..=50));
            });
            ui.add_space(8.0);
            if button(ui, t("Náhledový obrázek z tohoto pohledu"), Kind::Plain).on_hover_text(t("Hra se na domovské stránce ukáže tak, jak ji teď vidíš ve Studiu.")).clicked() {
                (m.cam_from, m.cam_to) = (self.cam, self.cam + self.look() * 30.0);
                store.toast(t("Náhled nastaven"), t("Projeví se po uložení hry."));
            }
            ui.add_space(12.0);
            done = button_sized(ui, t("Hotovo"), Kind::Blue, vec2(130.0, 38.0), 16.0).clicked();
        });
        if m != self.dm.meta {
            self.dm.meta = m;
            self.dirty = true;
        }
        if done || r.should_close() {
            if self.dm.meta.title.trim().is_empty() {
                self.dm.meta.title = i18n::raw("Moje hra").into();
            }
            self.meta_open = false;
        }
    }

    fn quit_dialog(&mut self, ctx: &Context, store: &mut Store) -> End {
        if !self.dirty {
            return End::Close;
        }
        let mut end = End::Stay;
        let r = Modal::new(egui::Id::unique("konec")).frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(24.0)).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(t("Uložit změny?")).font(font(24.0)));
            ui.label(RichText::new(tr!("Hra „{}“ má neuložené úpravy.", self.dm.meta.title)).color(DIM));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if button_sized(ui, t("Uložit"), Kind::Blue, vec2(110.0, 38.0), 16.0).clicked() && self.save(store) {
                    end = End::Close;
                }
                if button_sized(ui, t("Neukládat"), Kind::Plain, vec2(120.0, 38.0), 16.0).clicked() {
                    self.dirty = false;
                    end = End::Close;
                }
                if button_sized(ui, t("Zpět do Studia"), Kind::Plain, vec2(140.0, 38.0), 16.0).clicked() {
                    self.quit = false;
                }
            });
        });
        if r.should_close() {
            self.quit = false;
        }
        end
    }
}

/// Kamera a výřez okna pro převody mezi světem a obrazovkou.
struct View {
    cam: Camera,
    rect: Rect,
}
impl View {
    fn clip(&self, w: Vec3) -> goxx_core::Vec4 {
        self.cam.view_proj(self.rect.width() / self.rect.height()) * w.extend(1.0)
    }
    fn screen(&self, c: goxx_core::Vec4) -> Pos2 {
        let r = self.rect;
        pos2(r.center().x + c.x / c.w * r.width() * 0.5, r.center().y - c.y / c.w * r.height() * 0.5)
    }
    fn project(&self, w: Vec3) -> Option<Pos2> {
        let c = self.clip(w);
        (c.w > 0.2).then(|| self.screen(c))
    }
    fn line(&self, p: &Painter, a: Vec3, b: Vec3, s: Stroke) {
        let (mut a, mut b) = (self.clip(a), self.clip(b));
        const N: f32 = 0.2;
        if a.w < N && b.w < N {
            return;
        }
        if a.w < N {
            a = a.lerp(b, (N - a.w) / (b.w - a.w));
        } else if b.w < N {
            b = b.lerp(a, (N - b.w) / (a.w - b.w));
        }
        p.line_segment([self.screen(a), self.screen(b)], s);
    }
    fn ray(&self, at: Pos2) -> (Vec3, Vec3) {
        let r = self.rect;
        let (x, y) = ((at.x - r.center().x) / r.width() * 2.0, (r.center().y - at.y) / r.height() * 2.0);
        let t = (self.cam.fov * 0.5).tan();
        let c = self.cam.cf;
        (c.p, (c.look() + c.right() * x * t * r.width() / r.height() + c.up() * y * t).normalize())
    }
}

/// Parametr bodu na ose, který je nejblíž paprsku myši.
fn axis_param(o: Vec3, axis: Vec3, ray: (Vec3, Vec3)) -> Option<f32> {
    let w = o - ray.0;
    let (b, d, e) = (axis.dot(ray.1), axis.dot(w), ray.1.dot(w));
    let k = 1.0 - b * b;
    (k > 1e-3).then(|| (b * e - d) / k)
}

fn basis(axis: Vec3) -> (Vec3, Vec3) {
    let u = axis.any_orthonormal_vector();
    (u, axis.cross(u))
}
fn ring_points(c: Vec3, axis: Vec3, r: f32) -> Vec<Vec3> {
    let (u, w) = basis(axis);
    (0..=48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos()).map(|(s, k)| c + (u * k + w * s) * r).collect()
}
/// Dvě kuličky na kroužku; každá osa je má jinde, takže se nepřekrývají.
fn ring_balls(c: Vec3, i: usize, r: f32) -> [Vec3; 2] {
    let d = [Vec3::Y, Vec3::Z, Vec3::X][i] * r;
    [c + d, c - d]
}
fn ring_angle(c: Vec3, axis: Vec3, ray: (Vec3, Vec3)) -> Option<f32> {
    let k = ray.1.dot(axis);
    if k.abs() < 0.03 {
        return None;
    }
    let d = ray.0 + ray.1 * ((c - ray.0).dot(axis) / k) - c;
    let (u, w) = basis(axis);
    Some(d.dot(w).atan2(d.dot(u)))
}
fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (d, q) = (b - a, p - a);
    let t = (q.dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (q - d * t).length()
}

fn box_lines(p: &Painter, v: &View, cf: &CF, h: Vec3, s: Stroke) {
    let c = |i: usize| cf.point(vec3(if i & 1 == 0 { -h.x } else { h.x }, if i & 2 == 0 { -h.y } else { h.y }, if i & 4 == 0 { -h.z } else { h.z }));
    for i in 0..8 {
        for b in [1, 2, 4] {
            if i & b == 0 {
                v.line(p, c(i), c(i | b), s);
            }
        }
    }
}

fn vec_edit(ui: &mut Ui, v: &mut Vec3, speed: f32) -> bool {
    let w = (ui.available_width() - 14.0) / 3.0;
    let mut hit = false;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size = vec2(w.max(30.0), 20.0);
        for i in 0..3 {
            // Bez zaokrouhlení by se u otočení ukazovalo „-0“.
            let mut x = if v[i].abs() < 0.005 { 0.0 } else { v[i] };
            if ui.add(DragValue::new(&mut x).speed(speed).max_decimals(2)).changed() {
                v[i] = x;
                hit = true;
            }
        }
    });
    hit
}

fn value_edit(ui: &mut Ui, p: Prop, v: &Value) -> Option<Value> {
    match v {
        Value::Bool(b) => {
            let mut b = *b;
            ui.checkbox(&mut b, "").changed().then_some(Value::Bool(b))
        }
        Value::Num(n) => {
            let mut n = *n;
            let r = match p {
                Prop::Transparency | Prop::Reflectance | Prop::Clouds | Prop::WaterTransparency | Prop::WeatherPower => 0.0..=1.0,
                Prop::ClockTime => 0.0..=24.0,
                Prop::Friction | Prop::Elasticity | Prop::Volume => 0.0..=5.0,
                Prop::WaveSize | Prop::WaveSpeed => 0.0..=6.0,
                Prop::SunSize | Prop::MoonSize => 0.0..=12.0,
                Prop::Stars => 0.0..=4.0,
                Prop::DayLength | Prop::WeatherMinutes => 0.0..=1440.0,
                Prop::Gravity => -1000.0..=1000.0,
                Prop::Density => 0.0..=20.0,
                _ => -1e6..=1e6,
            };
            let speed = if *r.end() <= 1.0 { 0.01 } else if *r.end() <= 24.0 { 0.05 } else { 0.5 };
            ui.add_sized([90.0, 20.0], DragValue::new(&mut n).speed(speed).range(r).max_decimals(3)).changed().then_some(Value::Num(n))
        }
        Value::Str(s) => {
            let mut s = s.clone();
            ui.add(TextEdit::singleline(&mut s).desired_width(f32::INFINITY)).changed().then_some(Value::Str(s))
        }
        Value::V3(x) => {
            let mut x = *x;
            vec_edit(ui, &mut x, 0.1).then_some(Value::V3(x))
        }
        Value::Color(c) => {
            let mut c = *c;
            let a = ui.color_edit_button_rgb(&mut c).changed();
            let mut hex = c.iter().map(|v| format!("{:02X}", (v * 255.0).round() as u8)).collect::<String>();
            if ui.add(TextEdit::singleline(&mut hex).desired_width(70.0)).changed() {
                if let Some(x) = goxx_core::dm::parse_hex(&hex) {
                    return Some(Value::Color(x));
                }
            }
            a.then_some(Value::Color(c))
        }
        Value::Enum(e) => {
            let mut e = *e;
            let names = p.variants();
            ComboBox::from_id_salt(p.name()).selected_text(names.get(e as usize).copied().unwrap_or("?")).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut e, i as u8, *n);
                }
            });
            (Value::Enum(e) != *v).then_some(Value::Enum(e))
        }
        _ => {
            ui.label(RichText::new("–").color(DIM));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kits_build_and_their_scripts_run() {
        let _g = i18n::test_lock("cs");
        for (i, (n, _)) in KITS.iter().enumerate() {
            let dm = build_kit(i).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert!(!dm.children(dm.workspace()).is_empty(), "{n} nic nevložil");
        }
    }

    #[test]
    fn undo_redo_group_and_paste() {
        let mut s = Studio::new(crate::site::template(0, "A"), None);
        let n = s.dm.len();
        s.insert_part(Class::Part, 0, Vec3::splat(4.0));
        let a = s.sel[0];
        s.duplicate();
        assert_eq!(s.dm.len(), n + 2);
        s.sel.push(a);
        s.group();
        assert_eq!(s.dm.len(), n + 3);
        assert_eq!(s.sel_parts().len(), 2);
        s.ungroup();
        assert_eq!((s.dm.len(), s.sel.len()), (n + 2, 2));
        s.delete();
        assert_eq!(s.dm.len(), n);
        for _ in 0..5 {
            s.step(true);
        }
        assert_eq!(s.dm.len(), n);
        for _ in 0..4 {
            s.step(false);
        }
        assert_eq!(s.dm.len(), n + 2);
    }

    #[test]
    fn dragging_moves_scales_and_rotates() {
        let mut s = Studio::new(crate::site::template(2, "A"), None);
        s.insert_part(Class::Part, 0, Vec3::splat(4.0));
        let id = s.sel[0];
        s.dm.put(id, Prop::CFrame, Value::CF(CF::xyz(0.0, 10.0, 0.0)));
        let parts = vec![(id, CF::xyz(0.0, 10.0, 0.0), Vec3::splat(4.0))];
        let ax = |parts: &Vec<_>| Drag::Axis { axis: Vec3::X, sign: 1.0, index: 0, from: 0.0, pivot: vec3(0.0, 10.0, 0.0), parts: parts.clone() };
        let ray = |x: f32| (vec3(x, 10.0, 50.0), Vec3::NEG_Z);
        s.tool = Tool::Move;
        s.pull(ax(&parts), ray(3.2), true);
        assert_eq!(s.dm.get(id).unwrap().cf().p.x, 3.0);
        s.tool = Tool::Scale;
        s.pull(ax(&parts), ray(2.0), true);
        let i = s.dm.get(id).unwrap();
        assert_eq!((i.size().x, i.cf().p.x), (6.0, 1.0));
        s.tool = Tool::Rotate;
        let d = Drag::Axis { axis: Vec3::Y, sign: 1.0, index: 1, from: 0.0, pivot: vec3(0.0, 10.0, 0.0), parts };
        let (u, w) = basis(Vec3::Y);
        let to = u * 0.7f32.cos() + w * 0.7f32.sin();
        s.pull(d, (vec3(to.x, 40.0, to.z), Vec3::NEG_Y), true);
        // 0,7 rad je 40°, krok 15° zaokrouhlí na 45°.
        let r = s.dm.get(id).unwrap().cf().r;
        assert!((r.angle_between(Quat::IDENTITY).to_degrees() - 45.0).abs() < 0.1);
    }
}
