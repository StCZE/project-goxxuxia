//! Výměna souborů za běhu. Běžící program se ve Windows nedá přepsat, ale dá se přejmenovat,
//! proto se staré soubory odloží jako `.old` a smažou se, až se nová verze opravdu rozběhne.

use crate::{EXE, Error, zip::File};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Phase {
    /// Soubory se právě vyměňují.
    Swapping,
    /// Nová verze je na místě a čeká se, jestli se rozběhne.
    Waiting,
    /// Nová verze běží, staré soubory se můžou smazat.
    Fine,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct State {
    from: String,
    to: String,
    phase: Phase,
    /// Kolikrát se nová verze zkusila spustit.
    tries: u32,
    /// Soubory a jestli před nimi byl starší.
    files: Vec<(String, bool)>,
}

/// Kde co leží: složka s programem a pracovní složka v datech hráče.
#[derive(Clone)]
pub struct Place {
    pub program: PathBuf,
    pub work: PathBuf,
}

#[derive(Debug, PartialEq)]
pub enum Start {
    /// Žádná aktualizace neprobíhá.
    Normal,
    /// První spuštění nové verze; až se rozběhne, má zavolat `confirm`.
    Fresh { version: String },
    /// Nová verze se nerozběhla a vrátila se stará. Je třeba spustit program znovu.
    Returned { version: String },
}

fn with(p: &Path, end: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(end);
    s.into()
}
/// Smaže soubor; když ještě běží, uklidí se příště.
fn gone(p: &Path) -> bool {
    !p.exists() || fs::remove_file(p).is_ok()
}

impl Place {
    fn file(&self) -> PathBuf {
        self.work.join("stav.json")
    }
    fn load(&self) -> Option<State> {
        serde_json::from_slice(&fs::read(self.file()).ok()?).ok()
    }
    fn save(&self, s: &State) -> Result<(), Error> {
        let tmp = self.work.join("stav.tmp");
        fs::write(&tmp, serde_json::to_vec(s).unwrap()).and_then(|_| fs::rename(&tmp, self.file())).map_err(|_| Error::Folder)
    }

    /// Verze, která se už jednou nerozběhla; sama od sebe se znovu nenabízí.
    pub fn failed(&self) -> Option<String> {
        fs::read_to_string(self.work.join("nezdar.txt")).ok().map(|s| s.trim().to_string())
    }

    /// Vymění soubory hry. Když se cokoli nepovede, vrátí všechno zpátky.
    pub fn install(&self, files: &[File], from: &str, to: &str) -> Result<(), Error> {
        let bad = |_| Error::Folder;
        let fresh = self.work.join("nova");
        let _ = fs::remove_dir_all(&fresh);
        fs::create_dir_all(&fresh).map_err(bad)?;
        // Nejdřív se všechno zapíše bokem, aby plný disk nepoškodil hru.
        for f in files {
            let p = fresh.join(&f.path);
            fs::create_dir_all(p.parent().unwrap()).map_err(bad)?;
            fs::write(&p, &f.data).map_err(bad)?;
        }
        // Program až jako poslední: dokud není celý zbytek na místě, spouští se stará verze.
        let mut names: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        names.sort_by_key(|n| *n == EXE);
        // Zbytek po dřívější aktualizaci musí pryč předem, jinak by ho návrat vzal za starou verzi.
        if !names.iter().all(|n| gone(&with(&self.program.join(n), ".old"))) {
            let _ = fs::remove_dir_all(&fresh);
            return Err(Error::Folder);
        }
        let mut s = State { from: from.into(), to: to.into(), phase: Phase::Swapping, tries: 0, files: vec![] };
        s.files = names.iter().map(|n| (n.to_string(), self.program.join(n).exists())).collect();
        self.save(&s)?;
        let done = names.iter().try_for_each(|n| -> std::io::Result<()> {
            let (new, now) = (fresh.join(n), self.program.join(n));
            fs::create_dir_all(now.parent().unwrap())?;
            if now.exists() {
                fs::rename(&now, with(&now, ".old"))?;
            }
            // Data hráče můžou být na jiném disku, tam přejmenování nejde.
            fs::rename(&new, &now).or_else(|_| fs::copy(&new, &now).map(|_| ()))
        });
        let _ = fs::remove_dir_all(&fresh);
        if done.is_err() {
            self.back(&s);
            let _ = fs::remove_file(self.file());
            return Err(Error::Folder);
        }
        s.phase = Phase::Waiting;
        self.save(&s)
    }

    /// Vrátí staré soubory na místo.
    fn back(&self, s: &State) {
        for (n, had) in &s.files {
            let now = self.program.join(n);
            let (old, bad) = (with(&now, ".old"), with(&now, ".bad"));
            if *had && old.exists() {
                // Nový program může zrovna běžet, proto se jen přejmenuje.
                let _ = fs::remove_file(&bad);
                if now.exists() {
                    let _ = fs::rename(&now, &bad);
                }
                let _ = fs::rename(&old, &now);
                gone(&bad);
            } else if !*had && s.phase != Phase::Swapping {
                gone(&now);
            }
        }
    }
    fn give_up(&self, s: &State) -> Start {
        self.back(s);
        for n in ["nezdar.txt", "zprava.txt"] {
            let _ = fs::write(self.work.join(n), &s.to);
        }
        // Kdyby stav nešel smazat, program by se spouštěl pořád dokola.
        if fs::remove_file(self.file()).is_err() { Start::Normal } else { Start::Returned { version: s.to.clone() } }
    }
    /// Zpráva pro hráče, že se nová verze nerozběhla. Podruhé už se nevrátí.
    pub fn take_notice(&self) -> Option<String> {
        let p = self.work.join("zprava.txt");
        let v = fs::read_to_string(&p).ok()?;
        fs::remove_file(&p).ok().map(|_| v)
    }

    /// Volá se na začátku programu, ještě před oknem.
    pub fn start(&self) -> Start {
        let Some(mut s) = self.load() else {
            gone(&with(&self.program.join(EXE), ".bad"));
            return Start::Normal;
        };
        match s.phase {
            Phase::Swapping => self.give_up(&s),
            // Kvůli grafice se program může sám dvakrát spustit znovu, teprve pak je to opravdu nezdar.
            Phase::Waiting if s.tries >= 3 => self.give_up(&s),
            Phase::Waiting => {
                s.tries += 1;
                let _ = self.save(&s);
                Start::Fresh { version: s.to }
            }
            Phase::Fine => {
                self.clean(&s);
                Start::Normal
            }
        }
    }

    /// Nová verze běží: staré soubory už nejsou potřeba. Na jejich uklizení počká ve vlastním vlákně.
    pub fn confirm(&self) {
        let Some(mut s) = self.load().filter(|s| s.phase == Phase::Waiting) else { return };
        s.phase = Phase::Fine;
        if self.save(&s).is_err() {
            return;
        }
        let _ = fs::remove_file(self.work.join("nezdar.txt"));
        let me = self.clone();
        std::thread::spawn(move || {
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(400));
                if me.clean(&s) {
                    return;
                }
            }
        });
    }
    fn clean(&self, s: &State) -> bool {
        let ok = s.files.iter().fold(true, |ok, (n, _)| gone(&with(&self.program.join(n), ".old")) && ok);
        if ok {
            let _ = fs::remove_file(self.file());
        }
        ok
    }

    /// Stará verze hlídá první spuštění nové. Když nová spadne dřív, než se rozběhne, vrátí starou a řekne si o její spuštění.
    pub fn watch(&self, child: &mut Child, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
            let waits = self.load().filter(|s| s.phase == Phase::Waiting);
            let Some(s) = waits else { return true };
            if let Ok(Some(code)) = child.try_wait() {
                // Hráč mohl okno sám hned zavřít, to chyba není.
                if code.success() {
                    return true;
                }
                self.give_up(&s);
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("goxx-swap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("userdata/hry")).unwrap();
        for (n, t) in [(EXE, "stary program"), ("README.txt", "stary text"), ("userdata/profil.json", "profil"), ("vlastni.txt", "moje")] {
            fs::write(dir.join(n), t).unwrap();
        }
        Place { work: dir.join("userdata/aktualizace"), program: dir }
    }
    fn new_files() -> Vec<File> {
        [(EXE, "novy program"), ("README.txt", "novy text"), ("sub/pridane.txt", "pridane")].map(|(p, d)| File { path: p.into(), data: d.into() }).into()
    }
    fn text(p: &Place, n: &str) -> String {
        fs::read_to_string(p.program.join(n)).unwrap_or_else(|_| "–".into())
    }
    fn old_is_back(p: &Place) {
        assert_eq!([EXE, "README.txt", "sub/pridane.txt", "userdata/profil.json", "vlastni.txt"].map(|n| text(p, n)), ["stary program", "stary text", "–", "profil", "moje"]);
        assert!(!p.program.join("goxxuxia.exe.old").exists());
    }

    #[test]
    fn update_keeps_player_data_and_cleans_up() {
        let p = place("dobre");
        assert_eq!(p.start(), Start::Normal);
        p.install(&new_files(), "0.3.0", "0.3.1").unwrap();
        assert_eq!([EXE, "README.txt", "sub/pridane.txt", "userdata/profil.json", "vlastni.txt"].map(|n| text(&p, n)), ["novy program", "novy text", "pridane", "profil", "moje"]);
        assert_eq!(text(&p, "goxxuxia.exe.old"), "stary program", "stará verze zůstane, dokud se nová nerozběhne");
        assert_eq!(p.start(), Start::Fresh { version: "0.3.1".into() });
        p.confirm();
        let end = Instant::now() + Duration::from_secs(5);
        while p.program.join("goxxuxia.exe.old").exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!((text(&p, "goxxuxia.exe.old"), text(&p, "README.txt.old")), ("–".into(), "–".into()));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!((p.start(), p.failed()), (Start::Normal, None));
        fs::remove_dir_all(&p.program).unwrap();
    }

    #[test]
    fn version_that_never_starts_is_taken_back() {
        let p = place("spatne");
        p.install(&new_files(), "0.3.0", "0.3.1").unwrap();
        for _ in 0..3 {
            assert_eq!(p.start(), Start::Fresh { version: "0.3.1".into() });
        }
        assert_eq!(p.start(), Start::Returned { version: "0.3.1".into() });
        old_is_back(&p);
        assert_eq!((p.start(), p.failed().as_deref()), (Start::Normal, Some("0.3.1")));
        assert_eq!((p.take_notice().as_deref(), p.take_notice()), (Some("0.3.1"), None));
        fs::remove_dir_all(&p.program).unwrap();
    }

    #[test]
    fn power_cut_in_the_middle_is_taken_back() {
        let p = place("proud");
        p.install(&new_files(), "0.3.0", "0.3.1").unwrap();
        // Stav z poloviny výměny: README už je nové, program ještě starý.
        let mut s = p.load().unwrap();
        s.phase = Phase::Swapping;
        p.save(&s).unwrap();
        fs::remove_file(p.program.join(EXE)).unwrap();
        fs::rename(p.program.join("goxxuxia.exe.old"), p.program.join(EXE)).unwrap();
        fs::remove_file(p.program.join("sub/pridane.txt")).unwrap();
        assert_eq!(p.start(), Start::Returned { version: "0.3.1".into() });
        old_is_back(&p);
        fs::remove_dir_all(&p.program).unwrap();
    }

    #[test]
    fn locked_file_stops_the_update_and_nothing_changes() {
        let p = place("zamek");
        // Složka místo souboru README.txt.old: nejde ji smazat jako soubor, výměna tedy selže.
        fs::create_dir(p.program.join("README.txt.old")).unwrap();
        assert_eq!(p.install(&new_files(), "0.3.0", "0.3.1"), Err(Error::Folder));
        fs::remove_dir(p.program.join("README.txt.old")).unwrap();
        old_is_back(&p);
        assert_eq!(p.start(), Start::Normal);
        // Soubor na místě složky: README už se vyměnil, další soubor ale nejde zapsat.
        fs::write(p.program.join("sub"), "prekazka").unwrap();
        assert_eq!(p.install(&new_files(), "0.3.0", "0.3.1"), Err(Error::Folder));
        fs::remove_file(p.program.join("sub")).unwrap();
        old_is_back(&p);
        // A bez překážek stejná aktualizace projde.
        p.install(&new_files(), "0.3.0", "0.3.1").unwrap();
        assert_eq!(text(&p, "README.txt"), "novy text");
        fs::remove_dir_all(&p.program).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn watcher_returns_the_old_version_after_a_crash() {
        let run = |code: &str| std::process::Command::new("cmd").args(["/c", "exit", code]).spawn().unwrap();
        let p = place("hlidac");
        p.install(&new_files(), "0.3.0", "0.3.1").unwrap();
        assert!(!p.watch(&mut run("3"), Duration::from_secs(10)));
        old_is_back(&p);
        p.install(&new_files(), "0.3.0", "0.3.2").unwrap();
        assert!(p.watch(&mut run("0"), Duration::from_secs(10)), "zavřené okno není pád");
        assert_eq!(text(&p, EXE), "novy program");
        fs::remove_dir_all(&p.program).unwrap();
    }
}
