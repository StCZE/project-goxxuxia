//! Profil hráče a uživatelská data na disku.

use goxx_core::avatar::Avatar;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f32,
    /// Hudba, která ve hrách hraje dokola a je slyšet všude stejně.
    pub music: f32,
    /// Zvuky, které do her vložili jejich autoři; 0 = nestahovat a nehrát.
    pub files: f32,
    pub sensitivity: f32,
    pub fov: f32,
    pub shadows: bool,
    pub grass: bool,
    /// Kapky a vločky: 0 žádné, 1 méně, 2 všechny.
    pub drops: u8,
    /// Záblesky při bouřce.
    pub flashes: bool,
    /// Jednou denně se zeptat na novou verzi.
    pub updates: bool,
    pub theme: usize,
    /// Grafické rozhraní: dx12, vulkan, gl; prázdné = vybere program.
    pub gfx: String,
    /// Kód jazyka; prázdný = podle systému.
    pub lang: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { volume: 0.6, music: 1.0, files: 1.0, sensitivity: 1.0, fov: 70.0, shadows: true, grass: true, drops: 2, flashes: true, updates: true, theme: 0, gfx: String::new(), lang: String::new() }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub last: u64,
    pub seconds: u64,
    pub visits: u32,
    pub favorite: bool,
}

/// Přítel z některé hry. Účty neexistují, pozná se podle jména.
#[derive(Clone, Serialize, Deserialize)]
pub struct Friend {
    pub name: String,
    pub avatar: Avatar,
    pub since: u64,
    pub seen: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Badge {
    pub place: String,
    pub id: String,
    pub title: String,
    pub when: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub avatar: Avatar,
    pub goxy: u32,
    pub items: BTreeSet<u16>,
    pub faces: BTreeSet<u8>,
    pub shirts: BTreeSet<u8>,
    pub pants: BTreeSet<u8>,
    pub played: BTreeMap<String, Played>,
    pub badges: Vec<Badge>,
    pub friends: Vec<Friend>,
    pub settings: Settings,
    pub last_daily: u64,
    /// Kdy se naposledy hledala nová verze.
    pub last_update: u64,
    pub last_address: String,
    pub created: u64,
}
impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: String::new(),
            avatar: Avatar::default(),
            goxy: 100,
            items: [1].into(),
            faces: [0, 1].into(),
            shirts: [0, 1, 2].into(),
            pants: [0, 1].into(),
            played: BTreeMap::new(),
            badges: vec![],
            friends: vec![],
            settings: Settings::default(),
            last_daily: 0,
            last_update: 0,
            last_address: String::new(),
            created: now(),
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Složka s daty: vedle programu, při vývoji v kořeni projektu.
pub fn root() -> PathBuf {
    if let Some(p) = std::env::var_os("GOXX_HOME") {
        return p.into();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(PathBuf::from).unwrap_or_default();
    match dir.ancestors().find(|a| a.file_name().is_some_and(|n| n == "target")).and_then(|t| t.parent()) {
        Some(p) => p.join("userdata"),
        None => dir.join("userdata"),
    }
}

/// Zapíše soubor přes dočasný, aby pád programu nezničil původní data.
pub fn write_safe(path: &PathBuf, text: &str) -> Result<(), String> {
    let r = (|| {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    })();
    r.map_err(|e: std::io::Error| format!("{}: {e}", path.display()))
}

impl Profile {
    fn path() -> PathBuf {
        root().join("profil.json")
    }
    pub fn load() -> Profile {
        let p = Self::path();
        let Ok(text) = std::fs::read_to_string(&p) else { return Profile::default() };
        match serde_json::from_str::<Profile>(&text) {
            Ok(mut x) => {
                x.avatar = x.avatar.sanitized();
                x.settings.volume = x.settings.volume.clamp(0.0, 1.0);
                x.settings.music = x.settings.music.clamp(0.0, 1.0);
                x.settings.files = x.settings.files.clamp(0.0, 1.0);
                x.settings.fov = x.settings.fov.clamp(50.0, 110.0);
                x.settings.sensitivity = x.settings.sensitivity.clamp(0.2, 4.0);
                x
            }
            Err(_) => {
                // Poškozený profil nemazat, jen odložit.
                let _ = std::fs::rename(&p, p.with_extension("poskozeny.json"));
                Profile::default()
            }
        }
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            if let Err(e) = write_safe(&Self::path(), &t) {
                eprintln!("profil nejde uložit: {e}");
            }
        }
    }
    pub fn is_friend(&self, name: &str) -> bool {
        self.friends.iter().any(|f| f.name == name)
    }
    /// Přidá přítele, nebo mu obnoví podobu a čas posledního setkání.
    pub fn meet(&mut self, name: &str, avatar: Avatar, add: bool) {
        let room = self.friends.len() < 500;
        match self.friends.iter_mut().find(|f| f.name == name) {
            Some(f) => (f.avatar, f.seen) = (avatar, now()),
            None if add && room => self.friends.push(Friend { name: name.into(), avatar, since: now(), seen: now() }),
            None => {}
        }
    }
    /// Denní odměna; vrací true, pokud dnes ještě nebyla vyzvednutá.
    pub fn claim_daily(&mut self) -> bool {
        let day = now() / 86400;
        if self.last_daily == day {
            return false;
        }
        self.last_daily = day;
        self.goxy = self.goxy.saturating_add(25);
        true
    }
    pub fn has_badge(&self, place: &str, id: &str) -> bool {
        self.badges.iter().any(|b| b.place == place && b.id == id)
    }
    /// Zapíše odznak. Odměna se vyplatí jen jednou a je zastropovaná, protože ji navrhuje server.
    pub fn award(&mut self, place: &str, id: &str, title: &str, reward: u32) -> Option<u32> {
        if self.has_badge(place, id) || self.badges.len() > 5000 {
            return None;
        }
        let r = reward.min(100);
        self.goxy = self.goxy.saturating_add(r);
        let cut = |s: &str, n| s.chars().take(n).collect::<String>();
        self.badges.push(Badge { place: place.into(), id: cut(id, 64), title: cut(title, 100), when: now() });
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badge_pays_once_and_is_capped() {
        let mut p = Profile::default();
        assert_eq!(p.award("a", "x", "X", 9999), Some(100));
        assert_eq!(p.award("a", "x", "X", 50), None);
        assert_eq!(p.goxy, 200);
        assert!(p.claim_daily());
        assert!(!p.claim_daily());
    }

    #[test]
    fn friends_are_kept_once() {
        let mut p = Profile::default();
        p.meet("Ada", Avatar::default(), false);
        assert!(!p.is_friend("Ada"));
        p.meet("Ada", Avatar::default(), true);
        p.meet("Ada", Avatar { face: 3, ..Avatar::default() }, true);
        assert_eq!((p.friends.len(), p.friends[0].avatar.face), (1, 3));
    }
}
