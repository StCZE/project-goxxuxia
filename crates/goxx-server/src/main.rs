//! Dedikovaný server a nástroj na sestavování míst.

use goxx_core::dm::Dm;
use goxx_core::net::DEFAULT_PORT;
use goxx_core::places;
use goxx_core::server::{self, Level, ServerConfig};
use std::path::PathBuf;

const HELP: &str = "\
Project Goxxuxia – server

  goxxuxia-server list
      Vypíše vestavěná místa.
  goxxuxia-server run <místo> [--port N] [--players N] [--data SLOŽKA]
      Spustí server. <místo> je název vestavěného místa nebo cesta k souboru .goxx.
  goxxuxia-server build <vstup.lua>... --out SLOŽKA
      Sestaví místa z Lua popisu (soubor lib.lua ve stejné složce se připojí na začátek).
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(|s| s.as_str()) {
        Some("list") => {
            for p in places::builtin() {
                println!("{:<12} {}", p.id, p.dm().meta.title);
            }
            Ok(())
        }
        Some("run") => run(&args[1..]),
        Some("build") => build(&args[1..]),
        _ => {
            print!("{HELP}");
            Ok(())
        }
    };
    if let Err(e) = r {
        eprintln!("Chyba: {e}");
        std::process::exit(1);
    }
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn run(args: &[String]) -> Result<(), String> {
    let place = args.first().ok_or("chybí název místa")?;
    let (id, dm) = match places::builtin().iter().find(|p| p.id == place) {
        Some(p) => (p.id.to_string(), p.dm()),
        None => {
            let text = std::fs::read_to_string(place).map_err(|e| format!("{place}: {e}"))?;
            let id = PathBuf::from(place).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            (id, Dm::from_json(&text)?)
        }
    };
    let num = |n: &str, d: u32| opt(args, n).map(|v| v.parse::<u32>().map_err(|_| format!("{n} čeká číslo"))).unwrap_or(Ok(d));
    let port = u16::try_from(num("--port", DEFAULT_PORT as u32)?).map_err(|_| "port musí být 1–65535")?;
    let max_players = num("--players", dm.meta.max_players)? as usize;
    let title = dm.meta.title.clone();
    let h = server::start(ServerConfig {
        place: dm,
        place_id: id,
        port,
        lan: true,
        max_players,
        save_dir: Some(PathBuf::from(opt(args, "--data").unwrap_or_else(|| "server-data".into()))),
        host_name: "Dedikovaný server".into(),
    })?;
    println!("Server „{title}“ běží na portu {} (max {max_players} hráčů). Ukončíš ho Ctrl+C.", h.port);
    while h.is_running() {
        while let Ok((l, t)) = h.log.recv_timeout(std::time::Duration::from_millis(500)) {
            match l {
                Level::Info => println!("{t}"),
                Level::Warn => println!("[varování] {t}"),
                Level::Error => eprintln!("[chyba] {t}"),
            }
        }
    }
    Ok(())
}

fn build(args: &[String]) -> Result<(), String> {
    let out = PathBuf::from(opt(args, "--out").ok_or("chybí --out")?);
    for f in args.iter().take_while(|a| *a != "--out") {
        let p = PathBuf::from(f);
        if p.file_name().is_some_and(|n| n == "lib.lua") {
            continue;
        }
        let lib = std::fs::read_to_string(p.with_file_name("lib.lua")).unwrap_or_default();
        let src = std::fs::read_to_string(&p).map_err(|e| format!("{f}: {e}"))?;
        // Knihovna na jednom řádku navíc by posunula čísla řádků v chybách, proto ji vložíme bez konců řádků.
        let lib = lib.lines().map(|l| l.split("--").next().unwrap_or("").trim()).collect::<Vec<_>>().join(" ");
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        let dm = server::build_place(&format!("{lib} {src}"), &name)?;
        let json = serde_json_pretty(&dm);
        std::fs::write(out.join(format!("{name}.goxx")), json).map_err(|e| e.to_string())?;
        println!("{name}: {} instancí", dm.len());
    }
    Ok(())
}

fn serde_json_pretty(dm: &Dm) -> String {
    // Jedna instance na řádek: soubory jsou menší než plný pretty-print, ale pořád jdou porovnávat.
    dm.to_json().to_string().replace("{\"children\"", "\n{\"children\"").replace("{\"class\"", "\n{\"class\"")
}
