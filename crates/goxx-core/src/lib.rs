//! Jádro Project Goxxuxia: datový model, fyzika, skripty, server a síťový protokol.
//! Nezávisí na grafice, takže stejný kód běží v klientovi, ve Studiu i na dedikovaném serveru.

pub mod avatar;
pub mod client;
pub mod controller;
pub mod dm;
pub mod drive;
pub mod emote;
pub mod filter;
pub mod math;
pub mod net;
pub mod physics;
pub mod places;
pub mod script;
pub mod server;
pub mod sound;
pub mod terrain;
pub mod water;
pub mod weather;
pub mod world;

pub use dm::{Change, Class, Dm, Id, Inst, Prop, Value};
pub use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
pub use math::CF;
pub use glam;
