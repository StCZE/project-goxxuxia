//! Skriptování: Lua (dialekt Luau) v sandboxu, plánovač vláken a API nad datovým modelem.

use crate::dm::{Class, Id, Prop, Value};
use crate::math::CF;
use crate::net::S2C;
use crate::sound::{RANGE, Tone};
use crate::world::{Arg, Level, Tween, World, sound_id};
use glam::Vec3;
use mlua::{
    AnyUserData, FromLua, Function, IntoLua, Lua, LuaOptions, MultiValue, StdLib, Table, Thread, UserData,
    UserDataFields, UserDataMethods, Value as LV, Variadic, VmState,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

type LR<T> = mlua::Result<T>;
type W = Rc<RefCell<World>>;
/// Jak dlouho smí skript běžet bez `wait()`, než ho server zastaví.
const MAX_SLICE: Duration = Duration::from_millis(1500);
const MEMORY_LIMIT: usize = 256 * 1024 * 1024;

fn err<T>(s: impl Into<String>) -> LR<T> {
    Err(mlua::Error::RuntimeError(s.into()))
}

struct InstRef(Id);
struct Signal(Id, &'static str);
struct Connection(u64);
#[derive(Clone, Copy)]
struct LV3(Vec3);
#[derive(Clone, Copy)]
struct LCF(CF);
#[derive(Clone, Copy)]
struct LC3([f32; 3]);
/// Instance jako parametr nebo návratová hodnota.
#[derive(Clone, Copy)]
struct I(Id);

impl IntoLua for I {
    fn into_lua(self, lua: &Lua) -> LR<LV> {
        let cache: Table = lua.named_registry_value("inst_cache")?;
        let v: LV = cache.raw_get(self.0)?;
        if !v.is_nil() {
            return Ok(v);
        }
        let u = lua.create_userdata(InstRef(self.0))?;
        cache.raw_set(self.0, &u)?;
        Ok(LV::UserData(u))
    }
}
impl FromLua for I {
    fn from_lua(v: LV, _: &Lua) -> LR<Self> {
        match &v {
            LV::UserData(u) if u.is::<InstRef>() => Ok(I(u.borrow::<InstRef>()?.0)),
            _ => err(format!("očekávána instance, dostal jsem {}", v.type_name())),
        }
    }
}
macro_rules! copy_from_lua {
    ($t:ident, $name:literal) => {
        impl FromLua for $t {
            fn from_lua(v: LV, _: &Lua) -> LR<Self> {
                match &v {
                    LV::UserData(u) if u.is::<$t>() => Ok(*u.borrow::<$t>()?),
                    _ => err(format!("očekáván typ {}, dostal jsem {}", $name, v.type_name())),
                }
            }
        }
    };
}
copy_from_lua!(LV3, "Vector3");
copy_from_lua!(LCF, "CFrame");
copy_from_lua!(LC3, "Color3");

fn number(v: &LV) -> Option<f64> {
    match v {
        LV::Integer(i) => Some(*i as f64),
        LV::Number(n) => Some(*n),
        _ => None,
    }
}
fn as_v3(v: &LV) -> Option<Vec3> {
    if let LV::UserData(u) = v { u.borrow::<LV3>().ok().map(|x| x.0) } else { None }
}

impl UserData for LV3 {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Vector3");
        for (n, i) in [("X", 0), ("Y", 1), ("Z", 2), ("x", 0), ("y", 1), ("z", 2)] {
            f.add_field_method_get(n, move |_, v| Ok(v.0[i]));
        }
        for n in ["Magnitude", "magnitude"] {
            f.add_field_method_get(n, |_, v| Ok(v.0.length()));
        }
        for n in ["Unit", "unit"] {
            f.add_field_method_get(n, |_, v| Ok(LV3(v.0.normalize_or_zero())));
        }
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Dot", |_, a, b: LV3| Ok(a.0.dot(b.0)));
        m.add_method("Cross", |_, a, b: LV3| Ok(LV3(a.0.cross(b.0))));
        m.add_method("Lerp", |_, a, (b, t): (LV3, f32)| Ok(LV3(a.0.lerp(b.0, t))));
        m.add_meta_function("__add", |_, (a, b): (LV3, LV3)| Ok(LV3(a.0 + b.0)));
        m.add_meta_function("__sub", |_, (a, b): (LV3, LV3)| Ok(LV3(a.0 - b.0)));
        m.add_meta_function("__unm", |_, a: LV3| Ok(LV3(-a.0)));
        m.add_meta_function("__eq", |_, (a, b): (LV3, LV3)| Ok(a.0 == b.0));
        m.add_meta_function("__mul", |_, (a, b): (LV, LV)| match (as_v3(&a), as_v3(&b), number(&a), number(&b)) {
            (Some(x), Some(y), _, _) => Ok(LV3(x * y)),
            (Some(x), _, _, Some(n)) => Ok(LV3(x * n as f32)),
            (_, Some(y), Some(n), _) => Ok(LV3(y * n as f32)),
            _ => err("Vector3 lze násobit jen číslem nebo Vector3"),
        });
        m.add_meta_function("__div", |_, (a, b): (LV3, f32)| Ok(LV3(a.0 / b)));
        m.add_meta_method("__tostring", |_, a, ()| Ok(format!("{}, {}, {}", a.0.x, a.0.y, a.0.z)));
    }
}

impl UserData for LCF {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "CFrame");
        for n in ["p", "Position"] {
            f.add_field_method_get(n, |_, c| Ok(LV3(c.0.p)));
        }
        for (n, i) in [("X", 0), ("Y", 1), ("Z", 2), ("x", 0), ("y", 1), ("z", 2)] {
            f.add_field_method_get(n, move |_, c| Ok(c.0.p[i]));
        }
        for n in ["LookVector", "lookVector"] {
            f.add_field_method_get(n, |_, c| Ok(LV3(c.0.look())));
        }
        f.add_field_method_get("RightVector", |_, c| Ok(LV3(c.0.right())));
        f.add_field_method_get("UpVector", |_, c| Ok(LV3(c.0.up())));
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        for n in ["Inverse", "inverse"] {
            m.add_method(n, |_, c, ()| Ok(LCF(c.0.inverse())));
        }
        m.add_method("Lerp", |_, a, (b, t): (LCF, f32)| Ok(LCF(a.0.lerp(&b.0, t))));
        m.add_method("PointToWorldSpace", |_, a, v: LV3| Ok(LV3(a.0.point(v.0))));
        m.add_method("PointToObjectSpace", |_, a, v: LV3| Ok(LV3(a.0.inverse().point(v.0))));
        m.add_method("ToWorldSpace", |_, a, b: LCF| Ok(LCF(a.0 * b.0)));
        m.add_method("ToObjectSpace", |_, a, b: LCF| Ok(LCF(a.0.inverse() * b.0)));
        m.add_meta_function("__mul", |lua, (a, b): (LCF, LV)| {
            if let Some(v) = as_v3(&b) {
                return LV3(a.0.point(v)).into_lua(lua);
            }
            LCF(a.0 * LCF::from_lua(b, lua)?.0).into_lua(lua)
        });
        m.add_meta_function("__add", |_, (a, b): (LCF, LV3)| Ok(LCF(CF::new(a.0.p + b.0, a.0.r))));
        m.add_meta_function("__sub", |_, (a, b): (LCF, LV3)| Ok(LCF(CF::new(a.0.p - b.0, a.0.r))));
        m.add_meta_function("__eq", |_, (a, b): (LCF, LCF)| Ok(a.0 == b.0));
        m.add_meta_method("__tostring", |_, a, ()| Ok(format!("CFrame({}, {}, {})", a.0.p.x, a.0.p.y, a.0.p.z)));
    }
}

impl UserData for LC3 {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Color3");
        for (n, i) in [("R", 0), ("G", 1), ("B", 2), ("r", 0), ("g", 1), ("b", 2)] {
            f.add_field_method_get(n, move |_, c| Ok(c.0[i]));
        }
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Lerp", |_, a, (b, t): (LC3, f32)| Ok(LC3(std::array::from_fn(|i| a.0[i] + (b.0[i] - a.0[i]) * t))));
        m.add_meta_function("__eq", |_, (a, b): (LC3, LC3)| Ok(a.0 == b.0));
        m.add_meta_method("__tostring", |_, a, ()| Ok(format!("{}, {}, {}", a.0[0], a.0[1], a.0[2])));
    }
}

fn event_name(c: Class, key: &str) -> Option<&'static str> {
    let list: &[&'static str] = match c {
        c if c.is_part() && !c.is_seat() => &["Touched", "TouchEnded"],
        Class::Players => &["PlayerAdded", "PlayerRemoving"],
        Class::Player => &["CharacterAdded", "Chatted", "PanelClosed", "Emoted"],
        Class::Seat | Class::VehicleSeat => &["Touched", "TouchEnded", "Occupied", "Vacated"],
        Class::Humanoid => &["Died", "HealthChanged"],
        Class::Tool => &["Activated", "Equipped", "Unequipped"],
        Class::ClickDetector => &["MouseClick"],
        Class::RunService => &["Heartbeat"],
        Class::Lighting => &["Sunrise", "Sunset", "WeatherChanged"],
        _ => &[],
    };
    let any: &[&'static str] = &["Changed", "ChildAdded"];
    list.iter().chain(any).copied().find(|e| *e == key || (e.eq_ignore_ascii_case(key) && key.starts_with(|c: char| c.is_lowercase())))
}

fn to_lua(lua: &Lua, p: Prop, v: &Value) -> LR<LV> {
    match v {
        Value::Bool(b) => Ok(LV::Boolean(*b)),
        Value::Num(n) => Ok(LV::Number(*n)),
        Value::Str(s) => s.as_str().into_lua(lua),
        Value::V3(v) => LV3(*v).into_lua(lua),
        Value::CF(c) => LCF(*c).into_lua(lua),
        Value::Color(c) => LC3(*c).into_lua(lua),
        Value::Enum(e) => p.variants().get(*e as usize).copied().unwrap_or("").into_lua(lua),
        Value::Ref(None) => Ok(LV::Nil),
        Value::Ref(Some(i)) => I(*i).into_lua(lua),
    }
}
fn from_lua(lua: &Lua, p: Prop, kind: &Value, v: LV) -> LR<Value> {
    Ok(match kind {
        Value::Bool(_) => match v {
            LV::Boolean(b) => Value::Bool(b),
            _ => return err(format!("{} čeká true nebo false", p.name())),
        },
        Value::Num(_) => match number(&v) {
            Some(n) => Value::Num(n),
            None => return err(format!("{} čeká číslo", p.name())),
        },
        Value::Str(_) => match lua.coerce_string(v)? {
            Some(s) => Value::Str(s.to_string_lossy()),
            None => return err(format!("{} čeká text", p.name())),
        },
        Value::V3(_) => Value::V3(LV3::from_lua(v, lua)?.0),
        Value::CF(_) => Value::CF(LCF::from_lua(v, lua)?.0),
        Value::Color(_) => Value::Color(LC3::from_lua(v, lua)?.0),
        Value::Enum(_) => {
            let s = String::from_lua(v, lua)?;
            match p.variants().iter().position(|x| *x == s) {
                Some(i) => Value::Enum(i as u8),
                None => return err(format!("{} nezná hodnotu \"{s}\" (povolené: {})", p.name(), p.variants().join(", "))),
            }
        }
        Value::Ref(_) => match v {
            LV::Nil => Value::Ref(None),
            v => Value::Ref(Some(I::from_lua(v, lua)?.0)),
        },
    })
}

fn world(lua: &Lua) -> W {
    lua.app_data_ref::<W>().expect("svět je nastavený při startu").clone()
}

fn inst_index(lua: &Lua, id: Id, key: &str) -> LR<LV> {
    let w = world(lua);
    let b = w.borrow();
    let dm = &b.dm;
    let methods: Table = lua.named_registry_value("inst_methods")?;
    let Some(i) = dm.get(id) else {
        return match key {
            "Parent" => Ok(LV::Nil),
            "Destroy" | "Remove" | "remove" | "destroy" => methods.raw_get(key),
            _ => err(format!("instance už byla smazaná (čtení \"{key}\")")),
        };
    };
    match key {
        "Name" => return i.name.as_str().into_lua(lua),
        "ClassName" => return i.class.name().into_lua(lua),
        "Parent" => return i.parent.map(I).into_lua(lua),
        "Position" if i.class.is_part() => return LV3(i.cf().p).into_lua(lua),
        "Rotation" | "Orientation" if i.class.is_part() => return LV3(i.cf().euler_deg()).into_lua(lua),
        "Terrain" if i.class == Class::Workspace => return I(dm.service(Class::Terrain)).into_lua(lua),
        "NumPlayers" if i.class == Class::Players => return (b.players.len() as f64).into_lua(lua),
        _ => {}
    }
    if let Some(p) = Prop::from_name(key) {
        if let Some(v) = i.get(p) {
            return to_lua(lua, p, v);
        }
    }
    let m: LV = methods.raw_get(key)?;
    if !m.is_nil() {
        return Ok(m);
    }
    if let Some(e) = event_name(i.class, key) {
        return lua.create_userdata(Signal(id, e))?.into_lua(lua);
    }
    if let Some(c) = dm.find_child(id, key) {
        return I(c).into_lua(lua);
    }
    err(format!("{key} není platný člen {} \"{}\"", i.class.name(), dm.full_name(id)))
}

fn inst_newindex(lua: &Lua, id: Id, key: &str, v: LV) -> LR<()> {
    let w = world(lua);
    let mut b = w.borrow_mut();
    let Some(i) = b.dm.get(id) else {
        return err(format!("instance už byla smazaná (zápis \"{key}\")"));
    };
    let class = i.class;
    match key {
        "Name" => {
            let s = String::from_lua(v, lua)?;
            b.dm.set_name(id, &s);
            return Ok(());
        }
        "Parent" => {
            if class.is_service() || class == Class::Player {
                return err(format!("{} nelze přesunout", class.name()));
            }
            let p = match v {
                LV::Nil => None,
                v => Some(I::from_lua(v, lua)?.0),
            };
            if !b.dm.set_parent(id, p) {
                return err("Parent: neplatný rodič (smazaná instance nebo cyklus)");
            }
            return Ok(());
        }
        "Position" if class.is_part() => {
            let c = CF::new(LV3::from_lua(v, lua)?.0, i.cf().r);
            return b.dm.set(id, Prop::CFrame, Value::CF(c)).or_else(err);
        }
        "Rotation" | "Orientation" if class.is_part() => {
            let c = CF::with_euler_deg(i.cf().p, LV3::from_lua(v, lua)?.0);
            return b.dm.set(id, Prop::CFrame, Value::CF(c)).or_else(err);
        }
        _ => {}
    }
    let Some((p, kind)) = Prop::from_name(key).and_then(|p| i.get(p).map(|k| (p, k.clone()))) else {
        return err(format!("{key} není zapisovatelná vlastnost {} \"{}\"", class.name(), b.dm.full_name(id)));
    };
    let v = from_lua(lua, p, &kind, v)?;
    b.dm.set(id, p, v).or_else(err)
}

impl UserData for InstRef {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Instance");
    }
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method("__index", |lua, t, k: String| inst_index(lua, t.0, &k));
        m.add_meta_method("__newindex", |lua, t, (k, v): (String, LV)| inst_newindex(lua, t.0, &k, v));
        m.add_meta_function("__eq", |_, (a, b): (I, I)| Ok(a.0 == b.0));
        m.add_meta_method("__tostring", |lua, t, ()| Ok(world(lua).borrow().dm.name(t.0).to_string()));
    }
}
impl UserData for Signal {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method("__index", |lua, _, k: String| {
            let t: Table = lua.named_registry_value("signal_methods")?;
            t.raw_get::<LV>(k)
        });
    }
}
impl UserData for Connection {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        for n in ["Disconnect", "disconnect"] {
            m.add_method(n, |lua, c, ()| {
                let s = lua.app_data_ref::<Rc<RefCell<Sched>>>().unwrap().clone();
                for v in s.borrow_mut().conns.values_mut() {
                    v.retain(|x| x.id != c.0);
                }
                Ok(())
            });
        }
    }
}

enum Handler {
    Call(Function),
    Resume(Thread),
}
struct Conn {
    id: u64,
    owner: Id,
    handler: Handler,
}
#[derive(Default)]
struct Sched {
    /// (čas probuzení, čas usnutí, vlákno, vlastník)
    timers: Vec<(f64, f64, Thread, Id)>,
    conns: HashMap<(Id, &'static str), Vec<Conn>>,
    ready: Vec<(Function, MultiValue, Id)>,
    next: u64,
    current: Id,
    stopped: HashSet<Id>,
    started: HashSet<Id>,
}

pub struct Host {
    lua: Lua,
    w: W,
    s: Rc<RefCell<Sched>>,
    deadline: Rc<Cell<Option<Instant>>>,
    shared: Table,
}

impl Drop for Host {
    fn drop(&mut self) {
        // Rozpojí cykly mezi Luou a plánovačem, aby se stav uvolnil.
        *self.s.borrow_mut() = Sched::default();
        self.lua.remove_app_data::<W>();
        self.lua.remove_app_data::<Rc<RefCell<Sched>>>();
    }
}

impl Host {
    pub fn new(w: W) -> LR<Host> {
        let libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::COROUTINE | StdLib::BIT | StdLib::UTF8;
        let lua = Lua::new_with(libs, LuaOptions::new())?;
        lua.set_memory_limit(MEMORY_LIMIT)?;
        let s: Rc<RefCell<Sched>> = Rc::default();
        lua.set_app_data(w.clone());
        lua.set_app_data(s.clone());
        let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
        let (d, n) = (deadline.clone(), Cell::new(0u32));
        lua.set_interrupt(move |_| {
            n.set(n.get().wrapping_add(1));
            if n.get() % 256 == 0 && d.get().is_some_and(|t| Instant::now() > t) {
                return err("skript běží moc dlouho bez wait() a byl zastaven");
            }
            Ok(VmState::Continue)
        });

        let cache = lua.create_table()?;
        let mt = lua.create_table()?;
        mt.raw_set("__mode", "v")?;
        cache.set_metatable(Some(mt))?;
        lua.set_named_registry_value("inst_cache", cache)?;

        let g = lua.globals();
        for n in ["loadstring", "load", "require", "dofile", "getfenv", "setfenv", "collectgarbage"] {
            g.raw_set(n, LV::Nil)?;
        }
        let im = lua.create_table()?;
        register_methods(&lua, &im)?;
        let sm = lua.create_table()?;
        for n in ["Connect", "connect"] {
            sm.raw_set(n, lua.create_function(connect)?)?;
        }
        lua.set_named_registry_value("inst_methods", &im)?;
        lua.set_named_registry_value("signal_methods", &sm)?;
        g.raw_set("__instance_methods", im)?;
        g.raw_set("__signal_methods", sm)?;
        register_globals(&lua, &g)?;
        lua.load(include_str!("prelude.lua")).set_name("=prelude").exec()?;
        for n in ["__instance_methods", "__signal_methods", "__sched_wait", "__sched_event", "__spawn", "__log"] {
            g.raw_set(n, LV::Nil)?;
        }
        lua.sandbox(true)?;
        let shared = lua.create_table()?;
        Ok(Host { lua, w, s, deadline, shared })
    }

    fn log_err(&self, e: &mlua::Error) {
        let text = e.to_string();
        let line = text
            .lines()
            .map(|l| l.trim_start_matches("runtime error: ").trim_start_matches("syntax error: "))
            .find(|l| !l.is_empty())
            .unwrap_or("neznámá chyba")
            .to_string();
        self.w.borrow_mut().info(Level::Error, line);
    }

    fn resume(&self, th: &Thread, args: MultiValue, owner: Id) {
        if self.s.borrow().stopped.contains(&owner) || !th.is_resumable() {
            return;
        }
        let prev = std::mem::replace(&mut self.s.borrow_mut().current, owner);
        self.deadline.set(Some(Instant::now() + MAX_SLICE));
        let r = th.resume::<MultiValue>(args);
        self.deadline.set(None);
        self.s.borrow_mut().current = prev;
        if let Err(e) = r {
            self.log_err(&e);
        }
    }

    fn run_ready(&self) {
        for _ in 0..1000 {
            let batch = std::mem::take(&mut self.s.borrow_mut().ready);
            if batch.is_empty() {
                break;
            }
            for (f, a, o) in batch {
                match self.lua.create_thread(f) {
                    Ok(t) => self.resume(&t, a, o),
                    Err(e) => self.log_err(&e),
                }
            }
        }
    }

    pub fn start_script(&self, id: Id) {
        let (src, name) = {
            let w = self.w.borrow();
            let Some(i) = w.dm.get(id) else { return };
            if i.class != Class::Script || i.bool(Prop::Disabled) {
                return;
            }
            let run = [Class::Workspace, Class::ServerScriptService, Class::Players];
            if !run.iter().any(|c| w.dm.is_descendant(id, w.dm.service(*c))) {
                return;
            }
            if !self.s.borrow_mut().started.insert(id) {
                return;
            }
            (i.text(Prop::Source).to_string(), w.dm.full_name(id))
        };
        let r = (|| -> LR<Function> {
            let env = self.lua.create_table()?;
            env.raw_set("script", I(id))?;
            env.raw_set("_G", &self.shared)?;
            env.raw_set("shared", &self.shared)?;
            let mt = self.lua.create_table()?;
            mt.raw_set("__index", self.lua.globals())?;
            env.set_metatable(Some(mt))?;
            self.lua.load(src).set_name(format!("={name}")).set_environment(env).into_function()
        })();
        match r.and_then(|f| self.lua.create_thread(f)) {
            Ok(t) => self.resume(&t, MultiValue::new(), id),
            Err(e) => self.log_err(&e),
        }
        self.run_ready();
    }

    fn args(&self, a: Vec<Arg>) -> LR<MultiValue> {
        a.into_iter()
            .map(|x| match x {
                Arg::Nil => Ok(LV::Nil),
                Arg::Inst(i) => I(i).into_lua(&self.lua),
                Arg::Num(n) => Ok(LV::Number(n)),
                Arg::Str(s) => s.into_lua(&self.lua),
                Arg::V3(v) => LV3(v).into_lua(&self.lua),
                Arg::Bool(b) => Ok(LV::Boolean(b)),
            })
            .collect()
    }

    fn fire(&self, id: Id, ev: &'static str, a: Vec<Arg>) {
        let (mut calls, mut wakes) = (vec![], vec![]);
        if let Some(list) = self.s.borrow_mut().conns.get_mut(&(id, ev)) {
            list.retain(|c| match &c.handler {
                Handler::Call(f) => {
                    calls.push((f.clone(), c.owner));
                    true
                }
                Handler::Resume(t) => {
                    wakes.push((t.clone(), c.owner));
                    false
                }
            });
        }
        if calls.is_empty() && wakes.is_empty() {
            return;
        }
        let args = match self.args(a) {
            Ok(a) => a,
            Err(e) => return self.log_err(&e),
        };
        for (f, o) in calls {
            match self.lua.create_thread(f) {
                Ok(t) => self.resume(&t, args.clone(), o),
                Err(e) => self.log_err(&e),
            }
        }
        for (t, o) in wakes {
            self.resume(&t, args.clone(), o);
        }
        self.run_ready();
    }

    /// Obslouží probuzená vlákna, nové skripty a čekající události.
    pub fn pump(&self, dt: f32) {
        let now = self.w.borrow().time;
        let mut due = vec![];
        self.s.borrow_mut().timers.retain(|t| {
            if t.0 <= now {
                due.push((t.0, t.1, t.2.clone(), t.3));
            }
            t.0 > now
        });
        due.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, from, th, o) in due {
            self.resume(&th, MultiValue::from_iter([LV::Number(now - from)]), o);
        }
        self.run_ready();
        let rs = self.w.borrow().dm.service(Class::RunService);
        self.w.borrow_mut().emit(rs, "Heartbeat", vec![Arg::Num(dt as f64)]);
        self.drain();
    }

    pub fn drain(&self) {
        for _ in 0..50_000 {
            let news = std::mem::take(&mut self.w.borrow_mut().new_scripts);
            for id in news {
                self.start_script(id);
            }
            let gone = std::mem::take(&mut self.w.borrow_mut().removed);
            if !gone.is_empty() {
                let mut s = self.s.borrow_mut();
                let gone: HashSet<Id> = gone.into_iter().collect();
                s.conns.retain(|k, v| {
                    v.retain(|c| !gone.contains(&c.owner));
                    !gone.contains(&k.0) && !v.is_empty()
                });
                s.timers.retain(|t| !gone.contains(&t.3));
                s.stopped.extend(gone.iter().copied());
                self.w.borrow_mut().wanted.retain(|k| !gone.contains(&k.0));
            }
            let Some((id, ev, a)) = self.w.borrow_mut().events.pop_front() else { return };
            self.fire(id, ev, a);
        }
    }

    /// Spustí kousek kódu mimo strom (nástroj na sestavení míst, testy).
    pub fn run_chunk(&self, src: &str, name: &str) -> Result<(), String> {
        self.run_for(src, name, Duration::from_secs(20))
    }
    /// Totéž s časovým limitem, aby nekonečná smyčka nezamrzla Studio.
    pub fn run_for(&self, src: &str, name: &str, limit: Duration) -> Result<(), String> {
        self.deadline.set(Some(Instant::now() + limit));
        let r = self.lua.load(src).set_name(format!("={name}")).exec().map_err(|e| e.to_string());
        self.deadline.set(None);
        r
    }
}

fn connect(lua: &Lua, (sig, f): (AnyUserData, Function)) -> LR<AnyUserData> {
    let sig = sig.borrow::<Signal>()?;
    let s = lua.app_data_ref::<Rc<RefCell<Sched>>>().unwrap().clone();
    let mut s = s.borrow_mut();
    s.next += 1;
    let (id, owner) = (s.next, s.current);
    s.conns.entry((sig.0, sig.1)).or_default().push(Conn { id, owner, handler: Handler::Call(f) });
    world(lua).borrow_mut().wanted.insert((sig.0, sig.1));
    lua.create_userdata(Connection(id))
}

fn register_globals(lua: &Lua, g: &Table) -> LR<()> {
    let sched = |lua: &Lua| lua.app_data_ref::<Rc<RefCell<Sched>>>().unwrap().clone();
    g.raw_set("__sched_wait", lua.create_function(move |lua, (th, t): (Thread, f64)| {
        let now = world(lua).borrow().time;
        let s = sched(lua);
        let mut s = s.borrow_mut();
        let o = s.current;
        let t = if t.is_finite() { t.max(1.0 / 60.0) } else { 1.0 / 60.0 };
        s.timers.push((now + t, now, th, o));
        Ok(())
    })?)?;
    g.raw_set("__sched_event", lua.create_function(move |lua, (th, sig): (Thread, AnyUserData)| {
        let sig = sig.borrow::<Signal>()?;
        let s = sched(lua);
        let mut s = s.borrow_mut();
        s.next += 1;
        let (id, owner) = (s.next, s.current);
        s.conns.entry((sig.0, sig.1)).or_default().push(Conn { id, owner, handler: Handler::Resume(th) });
        world(lua).borrow_mut().wanted.insert((sig.0, sig.1));
        Ok(())
    })?)?;
    g.raw_set("__spawn", lua.create_function(move |lua, (f, a): (Function, Variadic<LV>)| {
        let s = sched(lua);
        let mut s = s.borrow_mut();
        if s.ready.len() > 10_000 {
            return err("příliš mnoho vláken najednou");
        }
        let o = s.current;
        s.ready.push((f, a.into_iter().collect(), o));
        Ok(())
    })?)?;
    g.raw_set("__log", lua.create_function(|lua, (l, s): (i32, String)| {
        world(lua).borrow_mut().info(if l == 1 { Level::Warn } else { Level::Info }, s);
        Ok(())
    })?)?;
    for n in ["tick", "time", "elapsedTime"] {
        g.raw_set(n, lua.create_function(|lua, ()| Ok(world(lua).borrow().time))?)?;
    }

    let t = lua.create_table()?;
    t.raw_set("new", lua.create_function(|_, (x, y, z): (Option<f32>, Option<f32>, Option<f32>)| {
        Ok(LV3(Vec3::new(x.unwrap_or(0.0), y.unwrap_or(0.0), z.unwrap_or(0.0))))
    })?)?;
    g.raw_set("Vector3", t)?;

    let t = lua.create_table()?;
    t.raw_set("new", lua.create_function(|lua, a: Variadic<LV>| {
        match (a.first(), a.get(1)) {
            (None, _) => Ok(LCF(CF::IDENTITY)),
            (Some(p @ LV::UserData(_)), None) => Ok(LCF(CF::at(LV3::from_lua(p.clone(), lua)?.0))),
            (Some(p @ LV::UserData(_)), Some(q)) => {
                Ok(LCF(CF::look_at(LV3::from_lua(p.clone(), lua)?.0, LV3::from_lua(q.clone(), lua)?.0)))
            }
            _ => {
                let n: Vec<f32> = a.iter().filter_map(number).map(|x| x as f32).collect();
                if n.len() != 3 {
                    return err("CFrame.new čeká (x, y, z), (Vector3) nebo (odkud, kam)");
                }
                Ok(LCF(CF::xyz(n[0], n[1], n[2])))
            }
        }
    })?)?;
    for n in ["Angles", "fromEulerAnglesXYZ"] {
        t.raw_set(n, lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(LCF(CF::angles(x, y, z))))?)?;
    }
    t.raw_set("lookAt", lua.create_function(|_, (a, b): (LV3, LV3)| Ok(LCF(CF::look_at(a.0, b.0))))?)?;
    g.raw_set("CFrame", t)?;

    let t = lua.create_table()?;
    t.raw_set("new", lua.create_function(|_, (r, gr, b): (f32, f32, f32)| Ok(LC3([r, gr, b])))?)?;
    t.raw_set("fromRGB", lua.create_function(|_, (r, gr, b): (f32, f32, f32)| Ok(LC3([r / 255.0, gr / 255.0, b / 255.0])))?)?;
    t.raw_set("fromHSV", lua.create_function(|_, (h, s, v): (f32, f32, f32)| {
        let f = |n: f32| {
            let k = (n + h.rem_euclid(1.0) * 6.0) % 6.0;
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        Ok(LC3([f(5.0), f(3.0), f(1.0)]))
    })?)?;
    t.raw_set("fromHex", lua.create_function(|_, s: String| match crate::dm::parse_hex(&s) {
        Some(c) => Ok(LC3(c)),
        None => err(format!("\"{s}\" není barva ve tvaru #RRGGBB")),
    })?)?;
    g.raw_set("Color3", t)?;

    let t = lua.create_table()?;
    t.raw_set("new", lua.create_function(|lua, (c, parent): (String, Option<I>)| {
        let Some(class) = Class::from_name(&c).filter(|c| c.creatable()) else {
            return err(format!("Instance.new: třída \"{c}\" neexistuje nebo nejde vytvořit"));
        };
        let w = world(lua);
        let mut w = w.borrow_mut();
        if w.dm.len() > 60_000 {
            return err("Instance.new: místo má příliš mnoho instancí (limit 60 000)");
        }
        let id = w.dm.create(class);
        if let Some(p) = parent {
            w.dm.set_parent(id, Some(p.0));
        }
        Ok(I(id))
    })?)?;
    g.raw_set("Instance", t)?;

    let w = world(lua);
    let (root, ws) = (w.borrow().dm.root, w.borrow().dm.workspace());
    g.raw_set("game", I(root))?;
    g.raw_set("workspace", I(ws))?;
    // Drží trvalé odkazy, aby slabá cache neztratila identitu služeb.
    lua.set_named_registry_value("keep_game", I(root))?;
    Ok(())
}

/// Zaregistruje metodu; svět je půjčený jen po dobu volání.
fn reg<A, R>(lua: &Lua, t: &Table, names: &[&str], f: impl Fn(&Lua, &mut World, A) -> LR<R> + 'static) -> LR<()>
where
    A: mlua::FromLuaMulti + 'static,
    R: mlua::IntoLuaMulti + 'static,
{
    let f = lua.create_function(move |lua, a: A| {
        let w = world(lua);
        let r = f(lua, &mut w.borrow_mut(), a);
        r
    })?;
    for n in names {
        t.raw_set(*n, &f)?;
    }
    Ok(())
}

fn need(w: &World, i: I, c: Class, m: &str) -> LR<()> {
    if w.dm.class(i.0) == Some(c) { Ok(()) } else { err(format!("{m} patří třídě {}", c.name())) }
}
/// Materiál terénu podle názvu; „Air“ znamená vyhloubit.
fn land_material(n: &str) -> LR<Option<u8>> {
    match crate::terrain::material(n) {
        None if n != "Air" => err(format!("terén nezná materiál \"{n}\" (povolené: Air, {})", crate::terrain::MATERIALS.join(", "))),
        m => Ok(m),
    }
}
fn need_part(w: &World, i: I, m: &str) -> LR<()> {
    if w.dm.class(i.0).is_some_and(|c| c.is_part()) { Ok(()) } else { err(format!("{m} jde volat jen na dílu")) }
}

fn move_model(w: &mut World, id: Id, f: impl Fn(CF) -> CF) {
    for d in w.dm.subtree(id) {
        if let Some(c) = w.dm.get(d).filter(|i| i.class.is_part()).map(|i| i.cf()) {
            let _ = w.dm.set(d, Prop::CFrame, Value::CF(f(c)));
        }
    }
}
fn pivot(w: &World, id: Id) -> Option<CF> {
    let i = w.dm.get(id)?;
    if i.class.is_part() {
        return Some(i.cf());
    }
    if let Some(r) = w.dm.character_root(id).and_then(|r| w.dm.get(r)) {
        return Some(r.cf());
    }
    w.dm.bounds(id).map(|(a, b)| CF::at((a + b) * 0.5))
}

fn register_methods(lua: &Lua, t: &Table) -> LR<()> {
    reg(lua, t, &["Destroy", "Remove", "destroy", "remove"], |_, w, i: I| {
        if w.dm.class(i.0) == Some(Class::Player) {
            return err("hráče nejde smazat, použij player:Kick()");
        }
        w.dm.destroy(i.0);
        Ok(())
    })?;
    reg(lua, t, &["Clone", "clone"], |_, w, i: I| Ok(w.dm.clone_tree(i.0).map(I)))?;
    reg(lua, t, &["FindFirstChild", "findFirstChild"], |_, w, (i, n, deep): (I, String, Option<bool>)| {
        if deep == Some(true) {
            return Ok(w.dm.descendants(i.0).into_iter().find(|d| w.dm.name(*d) == n).map(I));
        }
        Ok(w.dm.find_child(i.0, &n).map(I))
    })?;
    reg(lua, t, &["FindFirstChildOfClass"], |_, w, (i, n): (I, String)| {
        Ok(w.dm.children(i.0).iter().copied().find(|c| w.dm.class(*c).is_some_and(|c| c.is_a(&n))).map(I))
    })?;
    reg(lua, t, &["FindFirstAncestor"], |_, w, (i, n): (I, String)| {
        let mut cur = w.dm.parent(i.0);
        while let Some(c) = cur {
            if w.dm.name(c) == n {
                return Ok(Some(I(c)));
            }
            cur = w.dm.parent(c);
        }
        Ok(None)
    })?;
    reg(lua, t, &["GetChildren", "children", "getChildren"], |_, w, i: I| {
        Ok(w.dm.children(i.0).iter().map(|c| I(*c)).collect::<Vec<_>>())
    })?;
    reg(lua, t, &["GetDescendants"], |_, w, i: I| Ok(w.dm.descendants(i.0).into_iter().map(I).collect::<Vec<_>>()))?;
    reg(lua, t, &["ClearAllChildren"], |_, w, i: I| {
        for c in w.dm.children(i.0).to_vec() {
            if w.dm.class(c) != Some(Class::Player) {
                w.dm.destroy(c);
            }
        }
        Ok(())
    })?;
    reg(lua, t, &["IsA", "isA"], |_, w, (i, n): (I, String)| Ok(w.dm.class(i.0).is_some_and(|c| c.is_a(&n))))?;
    reg(lua, t, &["IsDescendantOf"], |_, w, (i, a): (I, I)| Ok(w.dm.is_descendant(i.0, a.0)))?;
    reg(lua, t, &["GetFullName"], |_, w, i: I| Ok(w.dm.full_name(i.0)))?;
    reg(lua, t, &["GetService", "getService"], |_, w, (_, n): (I, String)| {
        match Class::from_name(&n).filter(|c| c.is_service()).map(|c| w.dm.service(c)) {
            Some(i) if i != 0 => Ok(I(i)),
            _ => err(format!("služba \"{n}\" neexistuje")),
        }
    })?;

    // Modely a díly
    reg(lua, t, &["GetPivot"], |_, w, i: I| Ok(pivot(w, i.0).map(LCF)))?;
    reg(lua, t, &["PivotTo", "SetPrimaryPartCFrame"], |_, w, (i, c): (I, LCF)| {
        let Some(p) = pivot(w, i.0) else { return Ok(()) };
        let d = c.0 * p.inverse();
        move_model(w, i.0, |x| d * x);
        Ok(())
    })?;
    reg(lua, t, &["MoveTo"], |_, w, (i, v): (I, LV3)| {
        let Some(p) = pivot(w, i.0) else { return Ok(()) };
        move_model(w, i.0, |x| CF::new(x.p + v.0 - p.p, x.r));
        Ok(())
    })?;
    reg(lua, t, &["BreakJoints"], |_, w, i: I| {
        // Postava se rozpadne, díly se uvolní z tuhého modelu.
        if let Some(h) = w.dm.child_of_class(i.0, Class::Humanoid) {
            let _ = w.dm.set(h, Prop::Health, Value::Num(0.0));
            return Ok(());
        }
        for d in w.dm.subtree(i.0) {
            if w.dm.class(d).is_some_and(|c| c.is_part()) {
                let _ = w.dm.set(d, Prop::Loose, Value::Bool(true));
            }
        }
        Ok(())
    })?;
    reg(lua, t, &["ApplyImpulse"], |_, w, (i, v): (I, LV3)| {
        need_part(w, i, "ApplyImpulse")?;
        w.apply_changes();
        w.phys.impulse(i.0, v.0, None);
        Ok(())
    })?;
    reg(lua, t, &["GetMass"], |_, w, i: I| {
        w.apply_changes();
        Ok(w.phys.mass(i.0))
    })?;
    reg(lua, t, &["TweenTo"], |_, w, (i, c, d): (I, LCF, f64)| {
        need_part(w, i, "TweenTo")?;
        let from = w.dm.get(i.0).unwrap().cf();
        w.tweens.retain(|t| t.id != i.0);
        let start = w.time;
        w.tweens.push(Tween { id: i.0, from, to: c.0, start, dur: d.max(0.02) });
        Ok(())
    })?;

    // Workspace
    reg(lua, t, &["Raycast"], |lua, w, (_, o, d, skip): (I, LV3, LV3, Option<Vec<I>>)| {
        w.apply_changes();
        w.phys.refresh_land();
        let skip: HashSet<Id> = skip.unwrap_or_default().iter().flat_map(|i| w.dm.subtree(i.0)).collect();
        let Some(h) = w.phys.raycast(o.0, d.0, d.0.length(), true, &|i| skip.contains(&i)) else { return Ok(None) };
        let r = lua.create_table()?;
        r.set("Instance", I(h.id))?;
        r.set("Position", LV3(h.point))?;
        r.set("Normal", LV3(h.normal))?;
        r.set("Distance", h.dist)?;
        Ok(Some(r))
    })?;
    reg(lua, t, &["FindPartsInRadius"], |_, w, (_, c, r): (I, LV3, f32)| {
        w.apply_changes();
        Ok(w.phys.in_radius(c.0, r.clamp(0.0, 500.0)).into_iter().map(I).collect::<Vec<_>>())
    })?;
    // Terén a voda
    reg(lua, t, &["FillBall"], |_, w, (i, c, r, m): (I, LV3, f32, String)| {
        need(w, i, Class::Terrain, "FillBall")?;
        let m = land_material(&m)?;
        Ok(w.dm.sculpt(|t| t.ball(c.0, r.clamp(0.0, 400.0), m)))
    })?;
    reg(lua, t, &["FillBlock"], |_, w, (i, c, s, m): (I, LCF, LV3, String)| {
        need(w, i, Class::Terrain, "FillBlock")?;
        let m = land_material(&m)?;
        Ok(w.dm.sculpt(|t| t.block(c.0, s.0.clamp(Vec3::ZERO, Vec3::splat(1200.0)), m)))
    })?;
    reg(lua, t, &["FillCylinder"], |_, w, (i, c, h, r, m): (I, LCF, f32, f32, String)| {
        need(w, i, Class::Terrain, "FillCylinder")?;
        let m = land_material(&m)?;
        Ok(w.dm.sculpt(|t| t.cylinder(c.0, h.clamp(0.0, 800.0), r.clamp(0.0, 400.0), m)))
    })?;
    reg(lua, t, &["Paint"], |_, w, (i, c, r, m): (I, LV3, f32, String)| {
        need(w, i, Class::Terrain, "Paint")?;
        let Some(m) = land_material(&m)? else { return Ok(false) };
        Ok(w.dm.sculpt(|t| t.paint(c.0, r.clamp(0.0, 400.0), m)))
    })?;
    reg(lua, t, &["Flatten"], |_, w, (i, c, r, m): (I, LV3, f32, Option<String>)| {
        need(w, i, Class::Terrain, "Flatten")?;
        let m = m.map(|m| land_material(&m)).transpose()?.flatten();
        Ok(w.dm.sculpt(|t| t.flatten(c.0, r.clamp(0.0, 400.0), 1.0, m)))
    })?;
    reg(lua, t, &["Smooth"], |_, w, (i, c, r): (I, LV3, f32)| {
        need(w, i, Class::Terrain, "Smooth")?;
        Ok(w.dm.sculpt(|t| t.smooth(c.0, r.clamp(0.0, 200.0), 1.0)))
    })?;
    // Vrátí okolí bodu do podoby, jakou měl terén na začátku hry.
    reg(lua, t, &["Restore"], |_, w, (i, c, r): (I, LV3, f32)| {
        need(w, i, Class::Terrain, "Restore")?;
        let first = w.first_land.clone();
        Ok(w.dm.sculpt(|t| t.restore(&first, c.0, r.clamp(0.0, 400.0))))
    })?;
    reg(lua, t, &["Clear"], |_, w, i: I| {
        need(w, i, Class::Terrain, "Clear")?;
        Ok(w.dm.sculpt(|t| t.clear()))
    })?;
    reg(lua, t, &["Generate"], |_, w, (i, k, seed): (I, String, Option<i32>)| {
        need(w, i, Class::Terrain, "Generate")?;
        let Some(k) = crate::terrain::LANDS.iter().position(|l| *l == k) else {
            return err(format!("krajina \"{k}\" neexistuje (povolené: {})", crate::terrain::LANDS.join(", ")));
        };
        Ok(w.dm.sculpt(|t| t.generate(k, seed.unwrap_or(1))))
    })?;
    reg(lua, t, &["GetMaterial"], |_, w, (i, p): (I, LV3)| {
        need(w, i, Class::Terrain, "GetMaterial")?;
        Ok(w.dm.terrain.material_at(p.0).map_or("Air", |m| crate::terrain::MATERIALS[m as usize]))
    })?;
    // Výška povrchu terénu pod (nebo nad) bodem.
    reg(lua, t, &["GetHeight"], |_, w, (i, x, z): (I, f32, f32)| {
        need(w, i, Class::Terrain, "GetHeight")?;
        w.apply_changes();
        w.phys.refresh_land();
        // Paprsek přesně po hraně dvou trojúhelníků může projít mezi nimi, proto druhý pokus kousek vedle.
        let h = |d: f32| w.phys.raycast(Vec3::new(x + d, 1300.0, z + d * 0.7), Vec3::NEG_Y, 2100.0, true, &|h| h != i.0);
        Ok(h(0.0).or_else(|| h(0.03)).map(|h| h.point.y))
    })?;
    reg(lua, t, &["GetWaterHeight"], |_, w, (i, p): (I, LV3)| {
        need(w, i, Class::Workspace, "GetWaterHeight")?;
        w.apply_changes();
        Ok(w.phys.surface(&w.dm, p.0, 0.0, 0.0))
    })?;
    reg(lua, t, &["Explode"], |_, w, (_, c, r, p, crater): (I, LV3, Option<f32>, Option<f32>, Option<bool>)| {
        if crater == Some(true) {
            let r = r.unwrap_or(12.0).clamp(1.0, 100.0) * 0.55;
            w.dm.sculpt(|t| t.ball(c.0, r, None));
        }
        w.apply_changes();
        let (r, p) = (r.unwrap_or(12.0).clamp(1.0, 100.0), p.unwrap_or(80.0).clamp(0.0, 500.0));
        let hit = w.phys.explode(&w.dm, c.0, r, p);
        w.out.push((None, S2C::Boom { pos: c.0, radius: r }));
        for id in &hit {
            if !w.phys.is_character(*id) {
                continue;
            }
            let pl = w.dm.parent(*id).and_then(|m| w.player_of_character(m));
            if let (Some(pl), Some(at)) = (pl, w.dm.get(*id).map(|i| i.cf().p)) {
                let d = at - c.0;
                let k = 1.0 - (d.length() / r).clamp(0.0, 0.8);
                w.out.push((Some(pl), S2C::Launch((d.normalize_or(Vec3::Y) + Vec3::Y * 0.6) * p * k)));
            }
        }
        Ok(hit.into_iter().map(I).collect::<Vec<_>>())
    })?;
    reg(lua, t, &["PlaySound"], |_, w, (_, n, at, pitch): (I, String, Option<LV3>, Option<f32>)| {
        let tone = if crate::dm::SOUNDS.contains(&n.as_str()) { Some(Tone::Built(sound_id(&n))) } else { w.dm.sound(&n).map(Tone::File) };
        let Some(tone) = tone else { return err(format!("zvuk \"{n}\" neexistuje")) };
        w.out.push((None, S2C::Sound { tone, pos: at.map(|v| v.0), volume: 0.7, pitch: pitch.unwrap_or(1.0), range: RANGE, of: None }));
        Ok(())
    })?;
    reg(lua, t, &["Play", "play"], |_, w, i: I| {
        need(w, i, Class::Sound, "Play")?;
        let s = w.dm.get(i.0).unwrap();
        // Zvuk dokola je stav světa: uslyší ho i hráč, který se připojí později.
        if s.bool(Prop::Looped) {
            w.dm.put(i.0, Prop::Playing, Value::Bool(true));
            return Ok(());
        }
        let Some(tone) = w.dm.tone(i.0) else { return err(format!("zvuk \"{}\" neexistuje", s.text(Prop::SoundFile))) };
        let pos = s.parent.and_then(|p| w.dm.get(p)).filter(|p| p.class.is_part()).map(|p| p.cf().p);
        w.out.push((None, S2C::Sound { tone, pos, volume: s.num(Prop::Volume), pitch: s.num(Prop::Pitch), range: s.num(Prop::MaxDistance), of: Some(i.0) }));
        Ok(())
    })?;
    reg(lua, t, &["Stop", "stop"], |_, w, i: I| {
        need(w, i, Class::Sound, "Stop")?;
        w.dm.put(i.0, Prop::Playing, Value::Bool(false));
        w.out.push((None, S2C::SoundStop(i.0)));
        Ok(())
    })?;

    // Hráči a postavy
    reg(lua, t, &["GetPlayers", "getPlayers"], |_, w, _: I| Ok(w.players.keys().map(|p| I(*p)).collect::<Vec<_>>()))?;
    reg(lua, t, &["GetPlayerFromCharacter", "getPlayerFromCharacter"], |_, w, (_, c): (I, Option<I>)| {
        // Přijme i část postavy (třeba přímo `hit`).
        Ok(c.and_then(|c| w.dm.character_of(c.0)).and_then(|m| w.player_of_character(m)).map(I))
    })?;
    reg(lua, t, &["LoadCharacter"], |_, w, i: I| {
        need(w, i, Class::Player, "LoadCharacter")?;
        w.load_character(i.0);
        Ok(())
    })?;
    reg(lua, t, &["Kick"], |_, w, (i, m): (I, Option<String>)| {
        need(w, i, Class::Player, "Kick")?;
        w.kicks.push((i.0, m.unwrap_or_else(|| "Byl jsi vyhozen ze hry.".into())));
        Ok(())
    })?;
    reg(lua, t, &["Notify"], |_, w, (i, m): (I, String)| {
        need(w, i, Class::Player, "Notify")?;
        w.out.push((Some(i.0), S2C::Notice(m.chars().take(200).collect())));
        Ok(())
    })?;
    // Vyskakovací odměna v rohu obrazovky: p:Popup("+10", barva)
    reg(lua, t, &["Popup"], |_, w, (i, m, c): (I, String, Option<LC3>)| {
        need(w, i, Class::Player, "Popup")?;
        w.out.push((Some(i.0), S2C::Popup { text: m.chars().take(40).collect(), color: c.map_or([0.45, 0.95, 0.45], |c| c.0) }));
        Ok(())
    })?;
    // Panel s textem a tlačítkem; odpověď přijde událostí PanelClosed(id, ok).
    reg(lua, t, &["ShowPanel"], |_, w, (i, id, title, text, button): (I, String, String, String, Option<String>)| {
        need(w, i, Class::Player, "ShowPanel")?;
        let cut = |s: String, n: usize| s.chars().take(n).collect::<String>();
        let button = cut(button.unwrap_or_else(|| "Pokračovat".into()), 40);
        w.out.push((Some(i.0), S2C::Panel { id: cut(id, 60), title: cut(title, 60), text: cut(text, 600), button }));
        Ok(())
    })?;
    reg(lua, t, &["HidePanel"], |_, w, i: I| {
        need(w, i, Class::Player, "HidePanel")?;
        w.out.push((Some(i.0), S2C::Panel { id: String::new(), title: String::new(), text: String::new(), button: String::new() }));
        Ok(())
    })?;
    // Ukazatel k místu ve světě; bez polohy zmizí.
    reg(lua, t, &["PointAt"], |_, w, (i, at, m): (I, Option<LV3>, Option<String>)| {
        need(w, i, Class::Player, "PointAt")?;
        let pos = at.map(|v| v.0).filter(|v| v.is_finite());
        w.out.push((Some(i.0), S2C::Mark { pos, text: m.unwrap_or_default().chars().take(60).collect() }));
        Ok(())
    })?;
    // Sedačky a auta
    reg(lua, t, &["Sit"], |_, w, (s, p): (I, I)| {
        if !w.dm.class(s.0).is_some_and(|c| c.is_seat()) {
            return err("Sit jde volat jen na Seat nebo VehicleSeat");
        }
        need(w, p, Class::Player, "Sit")?;
        Ok(w.sit(p.0, s.0))
    })?;
    reg(lua, t, &["Stand"], |_, w, i: I| {
        need(w, i, Class::Player, "Stand")?;
        w.stand(i.0);
        Ok(())
    })?;
    reg(lua, t, &["GetSeat"], |_, w, i: I| {
        need(w, i, Class::Player, "GetSeat")?;
        Ok(w.players.get(&i.0).and_then(|p| p.seat).map(I))
    })?;
    // Skript smí zkontrolovat text, který si hráč napsal třeba na ceduli.
    reg(lua, t, &["FilterText"], |_, w, (_, s): (I, String)| Ok(w.filter.clean(&s).0))?;
    reg(lua, t, &["AwardBadge"], |_, w, (i, id, title, reward): (I, String, String, Option<u32>)| {
        need(w, i, Class::Player, "AwardBadge")?;
        w.out.push((Some(i.0), S2C::Badge { id, title, reward: reward.unwrap_or(10) }));
        Ok(())
    })?;
    reg(lua, t, &["SetData"], |_, w, (i, k, v): (I, String, LV)| {
        need(w, i, Class::Player, "SetData")?;
        let j = match &v {
            LV::Nil => serde_json::Value::Null,
            LV::Boolean(b) => (*b).into(),
            LV::String(s) => s.to_string_lossy().into(),
            v => match number(v) {
                Some(n) if n.is_finite() => n.into(),
                _ => return err("SetData ukládá jen čísla, texty a true/false"),
            },
        };
        let name = w.dm.name(i.0).to_string();
        let e = w.data.entry(name).or_default();
        if e.len() > 200 && !e.contains_key(&k) {
            return err("SetData: hráč má už 200 uložených klíčů");
        }
        e.insert(k.chars().take(64).collect(), j);
        Ok(())
    })?;
    reg(lua, t, &["GetData"], |lua, w, (i, k): (I, String)| {
        need(w, i, Class::Player, "GetData")?;
        Ok(match w.data.get(w.dm.name(i.0)).and_then(|m| m.get(&k)) {
            Some(serde_json::Value::Bool(b)) => LV::Boolean(*b),
            Some(serde_json::Value::Number(n)) => LV::Number(n.as_f64().unwrap_or(0.0)),
            Some(serde_json::Value::String(s)) => s.as_str().into_lua(lua)?,
            _ => LV::Nil,
        })
    })?;
    reg(lua, t, &["TakeDamage", "takeDamage"], |_, w, (i, n): (I, f64)| {
        need(w, i, Class::Humanoid, "TakeDamage")?;
        w.damage(i.0, n);
        Ok(())
    })?;
    reg(lua, t, &["Launch"], |_, w, (i, v): (I, LV3)| {
        need(w, i, Class::Humanoid, "Launch")?;
        if let Some(p) = w.dm.parent(i.0).and_then(|m| w.player_of_character(m)) {
            if v.0.is_finite() {
                w.out.push((Some(p), S2C::Launch(v.0.clamp_length_max(400.0))));
            }
        }
        Ok(())
    })?;
    // Popis místa (používá sestavovací nástroj): game:Describe{title=..., description=...}
    reg(lua, t, &["Describe"], |_, w, (_, d): (I, Table)| {
        let m = &mut w.dm.meta;
        for (k, slot) in [
            ("title", &mut m.title),
            ("creator", &mut m.creator),
            ("description", &mut m.description),
            ("genre", &mut m.genre),
        ] {
            if let Some(v) = d.get::<Option<String>>(k)? {
                *slot = v;
            }
        }
        if let Some(n) = d.get::<Option<u32>>("maxPlayers")? {
            m.max_players = n.clamp(1, 50);
        }
        if let Some(v) = d.get::<Option<LV3>>("camFrom")? {
            m.cam_from = v.0;
        }
        if let Some(v) = d.get::<Option<LV3>>("camTo")? {
            m.cam_to = v.0;
        }
        Ok(())
    })?;
    reg(lua, t, &["AddItem"], |_, w, (_, i, s): (I, I, Option<f64>)| {
        let at = w.time + s.unwrap_or(10.0).max(0.0);
        w.debris.push((at, i.0));
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avatar::Avatar;
    use crate::dm::Dm;

    fn game(src: &str) -> (W, Host) {
        let mut dm = Dm::new();
        let sss = dm.service(Class::ServerScriptService);
        let s = dm.create_in(Class::Script, "Main", sss);
        dm.put(s, Prop::Source, Value::Str(src.into()));
        let ws = dm.workspace();
        let f = dm.create_in(Class::SpawnLocation, "Spawn", ws);
        dm.put(f, Prop::CFrame, Value::CF(CF::xyz(0.0, 0.0, 0.0)));
        let w = Rc::new(RefCell::new(World::new(dm)));
        let h = Host::new(w.clone()).unwrap();
        (w, h)
    }
    fn run(w: &W, h: &Host, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            h.pump(1.0 / 60.0);
            w.borrow_mut().tick(1.0 / 60.0);
            h.drain();
        }
    }
    fn logs(w: &W) -> Vec<String> {
        w.borrow_mut().log.drain(..).map(|l| l.1).collect()
    }

    #[test]
    fn wait_spawn_and_types() {
        let (w, h) = game(
            r#"
            local v = Vector3.new(1, 2, 3) * 2 + Vector3.new(0, 1, 0)
            print(v, v.Magnitude > 8, typeof(v), 2 * Vector3.new(1,1,1))
            local c = CFrame.new(1, 0, 0) * CFrame.Angles(0, math.pi / 2, 0) * Vector3.new(0, 0, -1)
            print(math.floor(c.X + 0.5), math.floor(c.Y + 0.5), math.floor(c.Z + 0.5))
            spawn(function() wait(0.2) print("druhy") end)
            print("prvni")
            local dt = wait(0.5)
            print("treti", dt >= 0.5 and dt < 0.6)
            coroutine.wrap(function() wait(0.1) print("ctvrty") end)()
            "#,
        );
        run(&w, &h, 1.0);
        assert_eq!(logs(&w), ["2, 5, 6 true Vector3 2, 2, 2", "0 0 0", "prvni", "druhy", "treti true", "ctvrty"]);
    }

    #[test]
    fn instances_and_errors() {
        let (w, h) = game(
            r#"
            local p = Instance.new("Part")
            p.Name = "Kostka"
            p.Material = "Neon"
            p.Color = Color3.fromRGB(255, 0, 0)
            p.Position = Vector3.new(1, 50, 3)
            p.Parent = workspace
            print(workspace.Kostka == p, p.Parent.Name, p.Material, p.Color.R, p:IsA("BasePart"))
            local t = {} t[p] = "ok" print(t[workspace:FindFirstChild("Kostka")])
            print(pcall(function() p.Material = "Nesmysl" end) == false)
            print(pcall(function() return p.Neexistuje end) == false)
            print(pcall(function() workspace.Parent = p end) == false)
            print(io == nil, os == nil, loadstring == nil, _G ~= nil)
            p:Destroy()
            print(workspace:FindFirstChild("Kostka"), p.Parent)
            error("schválně")
            "#,
        );
        run(&w, &h, 0.1);
        let l = logs(&w);
        assert_eq!(l[0], "true Workspace Neon 1 true");
        assert_eq!(l[1], "ok");
        assert_eq!(&l[2..5], ["true", "true", "true"]);
        assert_eq!(l[5], "true true true true");
        assert_eq!(l[6], "nil nil");
        assert!(l[7].contains("schválně") && l[7].contains("Main"), "{l:?}");
    }

    #[test]
    fn terrain_water_and_craters() {
        let (w, h) = game(
            "local T = workspace.Terrain
             T:FillBlock(CFrame.new(0, -20, 0), Vector3.new(160, 40, 160), 'Rock')
             print(T.ClassName, T:GetMaterial(Vector3.new(0, -10, 0)), T:GetMaterial(Vector3.new(0, 10, 0)))
             print(math.abs(T:GetHeight(4, 4)) < 1.5, T:GetHeight(900, 0))
             T.WaterEnabled = true T.WaterLevel = 6 T.WaveSize = 0
             print(workspace:GetWaterHeight(Vector3.new(0, 2, 0)), workspace:GetWaterHeight(Vector3.new(0, 9, 0)))
             workspace:Explode(Vector3.new(0, 0, 0), 20, 50, true)
             print(T:GetMaterial(Vector3.new(0, -6, 0)))
             print(T:GetHeight(1, 1) < -8)
             T:Clear()
             print(T:GetMaterial(Vector3.new(0, -20, 0)))
             print(pcall(function() T:FillBall(Vector3.new(0, 0, 0), 5, 'Syr') end))
             print(pcall(function() workspace:FillBall(Vector3.new(0, 0, 0), 5, 'Rock') end))",
        );
        run(&w, &h, 0.1);
        let l = logs(&w);
        assert_eq!(l[..7], ["Terrain Rock Air", "true nil", "6 nil", "Air", "true", "Air"].map(String::from).into_iter().chain([l[6].clone()]).collect::<Vec<_>>()[..], "{l:?}");
        assert!(l[6].starts_with("false") && l[6].contains("Syr") && l[7].contains("Terrain"), "{l:?}");
        // Klientům se poslaly jen změněné bloky, na konci zmizely všechny.
        let b = w.borrow();
        assert!(b.dm.terrain.is_empty() && b.full_terrain().is_empty());
        assert!(b.out.iter().any(|m| matches!(&m.1, S2C::Terrain(k) if k.iter().any(|k| !k.1.is_empty()))));
    }

    #[test]
    fn days_and_weather_reach_scripts() {
        let (w, h) = game(
            r#"
            local L = game:GetService("Lighting")
            L.ClockTime = 5.5
            L.DayLength = 0.1
            L.Sunrise:Connect(function() print("svítá", math.floor(L.ClockTime)) end)
            L.Sunset:Connect(function() print("stmívá", math.floor(L.ClockTime)) end)
            L.WeatherChanged:Connect(function(k) print("počasí", k) end)
            L.Weather = "Rain"
            print(pcall(function() L.Weather = "Zmrzlina" end))
        "#,
        );
        run(&w, &h, 5.0);
        let l = logs(&w).join("\n");
        assert!(l.contains("svítá 6") && l.contains("stmívá 18") && l.contains("počasí Rain"), "{l}");
        assert_eq!(l.matches("svítá").count(), 1, "{l}");
        assert!(l.contains("false"), "{l}");
        // Náhodné střídání: za pár krátkých období se počasí samo změní.
        let id = w.borrow().dm.service(Class::Lighting);
        w.borrow_mut().dm.put(id, Prop::WeatherMinutes, Value::Num(0.1));
        run(&w, &h, 25.0);
        let l = logs(&w).join("\n");
        assert!(l.matches("počasí").count() >= 2, "{l}");
    }

    #[test]
    fn infinite_loop_is_stopped() {
        let (w, h) = game("while true do end");
        let t = Instant::now();
        run(&w, &h, 0.05);
        assert!(t.elapsed() < Duration::from_secs(4));
        assert!(logs(&w)[0].contains("moc dlouho"));
    }

    #[test]
    fn player_touch_death_and_respawn() {
        let (w, h) = game(
            r#"
            local lava = Instance.new("Part")
            lava.Anchored = true
            lava.Size = Vector3.new(10, 1, 10)
            lava.Position = Vector3.new(40, 0, 0)
            lava.Parent = workspace
            lava.Touched:Connect(function(hit)
                local h = hit.Parent:FindFirstChild("Humanoid")
                if h then h:TakeDamage(1000) end
            end)
            game:GetService("Players").PlayerAdded:Connect(function(p)
                local ls = Instance.new("Folder") ls.Name = "leaderstats"
                local v = Instance.new("IntValue") v.Name = "Smrti" v.Parent = ls
                ls.Parent = p
                p.CharacterAdded:Connect(function(c)
                    print("spawn", c.Name)
                    c:WaitForChild("Humanoid").Died:Connect(function() v.Value = v.Value + 1 print("smrt", v.Value) end)
                end)
            end)
            "#,
        );
        run(&w, &h, 0.1);
        let p = w.borrow_mut().add_player("Tester", Avatar::default());
        run(&w, &h, 0.5);
        assert_eq!(logs(&w), ["spawn Tester"]);
        assert!(w.borrow().humanoid(p).is_some());
        let seq = w.borrow().players[&p].tp_seq;
        assert!(seq > 0);
        // Skok na lávu: moc velký skok server odmítne, postupný přijme.
        w.borrow_mut().char_state(p, seq, Vec3::new(400.0, 3.0, 0.0), 0.0, Vec3::ZERO, CharState::Run);
        let r = w.borrow().char_root(p).unwrap();
        assert!(w.borrow().dm.get(r).unwrap().cf().p.x < 10.0, "teleport hack odmítnut");
        run(&w, &h, 0.1);
        for i in 0..80 {
            let seq = w.borrow().players[&p].tp_seq;
            w.borrow_mut().char_state(p, seq, Vec3::new(i as f32 * 0.5, 3.1, 0.0), 0.0, Vec3::ZERO, CharState::Run);
            run(&w, &h, 0.034);
        }
        assert_eq!(logs(&w), ["smrt 1"]);
        run(&w, &h, 3.5);
        assert_eq!(logs(&w), ["spawn Tester"]);
        w.borrow_mut().remove_player(p);
        run(&w, &h, 0.1);
        assert!(w.borrow().players.is_empty());
    }
    use crate::controller::CharState;
}
