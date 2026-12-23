//! Podepisování vydání. Pouští ho jen autor hry na svém počítači, hráči ho nedostávají.
//!
//! goxx-podpis novy-klic
//! goxx-podpis podepsat <balik.zip> <verze> <novinky.json>
//! goxx-podpis overit <update.txt> <balik.zip>

use goxx_update::{Manifest, crypto, zip};
use std::path::{Path, PathBuf};

/// Veřejná část klíče, kterou má v sobě hra.
fn public_path() -> PathBuf {
    std::env::var_os("GOXX_KLIC_VEREJNY").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../goxx-client/update-key.pub").into(), PathBuf::from)
}

/// Soukromý klíč leží ve složce uživatele, mimo projekt, takže se nemůže dostat na GitHub.
fn key_path() -> PathBuf {
    match std::env::var_os("GOXX_KLIC") {
        Some(p) => p.into(),
        None => PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default()).join("goxxuxia-klic").join("podpisovy-klic.txt"),
    }
}
fn read_key() -> Result<crypto::Key, String> {
    let p = key_path();
    let text = std::fs::read_to_string(&p).map_err(|_| format!("Klíč {} nejde přečíst. Vrať ho ze zálohy, nebo na ni ukaž proměnnou GOXX_KLIC. První klíč vytvoří příkaz novy-klic.", p.display()))?;
    text.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()).and_then(crypto::Key::from_text).ok_or_else(|| format!("Klíč {} je poškozený, vrať ho ze zálohy.", p.display()))
}
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{p}: {e}"))
}

fn new_key() -> Result<(), String> {
    let p = key_path();
    let e = |e: std::io::Error| e.to_string();
    if p.exists() {
        // Přepsat klíč by znamenalo, že hráči už nikdy nedostanou aktualizaci.
        let k = read_key()?;
        std::fs::write(public_path(), format!("{}\n", k.public())).map_err(e)?;
        println!("Klíč už máš v {}, zůstává beze změny.\nJeho veřejná část je zapsaná do hry.", p.display());
        return Ok(());
    }
    // Hra už svůj klíč má a tady jen chybí jeho soukromá část. Nový by vydané verze odřízl od aktualizací.
    if std::fs::read_to_string(public_path()).is_ok_and(|s| !s.trim().is_empty()) {
        return Err(format!(
            "Hra už klíč má, jen není v {}.\nVrať ho tam ze zálohy, nebo na zálohu ukaž proměnnou GOXX_KLIC. Nový klíč se nevytvořil.\nKdyby se opravdu ztratil, vyprázdni soubor update-key.pub a spusť příkaz znovu.",
            p.display()
        ));
    }
    let k = crypto::Key::generate();
    std::fs::create_dir_all(p.parent().ok_or("špatná cesta ke klíči")?).map_err(e)?;
    let text = format!("# Podpisový klíč Goxxuxie. Nikomu ho neposílej a nedávej na GitHub.\n# Zálohuj ho třeba na flashku: bez něj hráčům nepůjde poslat aktualizaci.\n{}\n", k.text());
    use std::io::Write;
    std::fs::File::options().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes())).map_err(e)?;
    let back = read_key()?;
    std::fs::write(public_path(), format!("{}\n", back.public())).map_err(e)?;
    println!("Hotovo, klíč je v {}\nZálohuj ho (třeba na flashku) a nikomu ho neposílej.\nVeřejná část je zapsaná do hry, ta tajná není.", p.display());
    Ok(())
}

fn sign(pack: &str, version: &str, news: &str) -> Result<(), String> {
    let key = read_key()?;
    let in_game = std::fs::read_to_string(public_path()).unwrap_or_default();
    if in_game.trim() != key.public() {
        return Err("Hra má v sobě jiný veřejný klíč. Spusť novy-klic a sestav ji znovu.".into());
    }
    let bytes = read(pack)?;
    zip::read(&bytes).map_err(|_| format!("{pack} není balík hry"))?;
    let m = Manifest {
        version: version.into(),
        file: Path::new(pack).file_name().and_then(|n| n.to_str()).unwrap_or_default().into(),
        size: bytes.len() as u64,
        sha256: crypto::to_hex(&crypto::sha256(&bytes)),
        notes: serde_json::from_slice(&read(news)?).map_err(|e| format!("{news}: {e}"))?,
    };
    let text = m.write(&key);
    Manifest::read(&text, &key.public()).map_err(|_| "Popis verze není v pořádku (název balíku, číslo verze nebo velikost).")?;
    let out = Path::new(pack).with_file_name("update.txt");
    std::fs::write(&out, text).map_err(|e| e.to_string())?;
    println!("Podepsáno: {}\nNahraj ho k vydání {version} spolu s balíkem {}.", out.display(), m.file);
    Ok(())
}

fn check(text: &str, pack: &str) -> Result<(), String> {
    let public = std::fs::read_to_string(public_path()).map_err(|_| "Hra ještě nemá veřejný klíč.")?;
    let m = Manifest::read(&read(text)?, &public).map_err(|e| e.text())?;
    if !m.matches(&read(pack)?) {
        return Err("Balík neodpovídá podepsanému popisu.".into());
    }
    println!("V pořádku: verze {}, balík {}, podpis sedí.", m.version, m.file);
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    let r = match a[..] {
        ["novy-klic"] => new_key(),
        ["podepsat", pack, version, news] => sign(pack, version, news),
        ["overit", text, pack] => check(text, pack),
        _ => Err("goxx-podpis novy-klic\ngoxx-podpis podepsat <balik.zip> <verze> <novinky.json>\ngoxx-podpis overit <update.txt> <balik.zip>".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
