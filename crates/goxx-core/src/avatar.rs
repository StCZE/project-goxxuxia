use crate::math::rgb;
use serde::{Deserialize, Serialize};

/// Vzhled postavy hráče. Posílá se serveru při připojení a ukládá v profilu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Avatar {
    pub head: [f32; 3],
    pub torso: [f32; 3],
    pub arms: [f32; 3],
    pub legs: [f32; 3],
    /// Číslo obličeje kresleného shaderem.
    pub face: u8,
    /// Číslo vzoru trička (0 = bez vzoru).
    pub shirt: u8,
    pub shirt_color: [f32; 3],
    /// Číslo vzoru kalhot (0 = bez vzoru).
    pub pants: u8,
    pub pants_color: [f32; 3],
    /// Identifikátory předmětů z katalogu (klobouky a doplňky).
    pub items: Vec<u16>,
}

impl Default for Avatar {
    fn default() -> Self {
        Avatar {
            head: rgb(0xF2C9A0),
            torso: rgb(0xE8662A),
            arms: rgb(0xF2C9A0),
            legs: rgb(0x2F3B57),
            face: 0,
            shirt: 1,
            shirt_color: rgb(0xFFF3E0),
            pants: 0,
            pants_color: rgb(0xFFF3E0),
            items: vec![],
        }
    }
}

impl Avatar {
    /// Ořízne hodnoty přijaté po síti na bezpečný rozsah.
    pub fn sanitized(mut self) -> Self {
        for c in [&mut self.head, &mut self.torso, &mut self.arms, &mut self.legs, &mut self.shirt_color, &mut self.pants_color] {
            for v in c.iter_mut() {
                *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
            }
        }
        self.items.truncate(8);
        self
    }
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub fn decode(s: &str) -> Self {
        serde_json::from_str::<Avatar>(s).unwrap_or_default().sanitized()
    }
}

/// Pracovní oblečení, které hráči dá skript hry. Co chybí, zůstane hráčovo vlastní.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Outfit {
    pub torso: Option<[f32; 3]>,
    pub arms: Option<[f32; 3]>,
    pub legs: Option<[f32; 3]>,
    pub shirt: Option<u8>,
    pub shirt_color: Option<[f32; 3]>,
    pub pants: Option<u8>,
    pub pants_color: Option<[f32; 3]>,
    pub items: Vec<u16>,
}
impl Outfit {
    pub fn decode(s: &str) -> Option<Outfit> {
        serde_json::from_str(s).ok()
    }
}

pub fn clean_name(s: &str) -> String {
    let n: String = s.chars().filter(|c| c.is_alphanumeric() || *c == '_').take(20).collect();
    if n.is_empty() { "Host".into() } else { n }
}
