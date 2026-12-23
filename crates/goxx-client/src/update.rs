//! Aktualizace z pohledu hráče: nejvýš jednou denně se zeptá na novou verzi, nabídne ji a až po souhlasu ji stáhne.

use crate::i18n::{self, t};
use crate::profile::{Profile, now, root};
use crate::tr;
use crate::ui::{self, *};
use eframe::egui::{self, *};
use goxx_update::swap::{Place, Start};
use goxx_update::zip::File;
use goxx_update::{EXE, Error, Manifest};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Číslo téhle verze. Při sestavení ho jde změnit jen kvůli zkoušce aktualizace.
pub const VERSION: &str = match option_env!("GOXX_TEST_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
const DAY: u64 = 86400;
/// Nadpisy výsledků: nic nového, nejde zkontrolovat, nejde aktualizovat.
pub const TITLES: [&str; 3] = ["Máš nejnovější verzi", "Kontrola se nepovedla", "Aktualizace se nepovedla"];

/// Vývojové sestavení si umí vzít adresu a klíč z prostředí, vydaná hra nikdy.
fn dev(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok().filter(|v| !v.is_empty()) } else { None }
}
fn base() -> String {
    dev("GOXX_UPDATE_BASE").unwrap_or_else(|| "https://github.com/StCZE/project-goxxuxia/releases".into())
}
fn key() -> String {
    dev("GOXX_UPDATE_KEY").unwrap_or_else(|| include_str!("../update-key.pub").trim().into())
}

/// Složka s programem se zjistí jen jednou: po výměně už by běžící program mohl hlásit cestu k odloženému souboru.
fn program() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default())
}
fn place() -> Place {
    Place { program: program().clone(), work: root().join("aktualizace") }
}
/// Umí se tahle hra sama aktualizovat? Bez klíče a ze složky překladače ne.
pub fn available() -> bool {
    cfg!(windows) && !key().is_empty() && !program().ancestors().any(|a| a.file_name().is_some_and(|n| n == "target"))
}

enum Phase {
    Idle,
    Checking,
    Offer(Manifest),
    Loading(Manifest),
    /// Staženo a ověřeno, soubory čekají na výměnu.
    Ready(Manifest, Vec<File>),
    /// Výsledek pro hráče: nadpis a text.
    Told(&'static str, String),
}
enum Event {
    Checked(Result<Option<Manifest>, Error>),
    Fetched(Manifest, Result<Vec<File>, Error>),
}

pub struct Updater {
    phase: Phase,
    rx: Option<Receiver<Event>>,
    /// Kontroluje se na přání hráče, takže se mu řekne i to, že nic nového není.
    by_hand: bool,
    stop: Arc<AtomicBool>,
    got: Arc<AtomicU64>,
    /// Hra se má zavřít a spustit v nové verzi.
    pub restart: bool,
}

/// Co se má stát na úplném začátku programu.
pub enum Boot {
    Go,
    /// Právě běží poprvé po aktualizaci na tuhle verzi.
    Fresh(String),
    /// Místo tohohle procesu už běží předchozí verze.
    Leave,
}
pub fn boot() -> Boot {
    program();
    match place().start() {
        Start::Normal => Boot::Go,
        Start::Fresh { version } => Boot::Fresh(version),
        Start::Returned { .. } => if run().is_some() { Boot::Leave } else { Boot::Go },
    }
}
fn run() -> Option<std::process::Child> {
    let mut c = std::process::Command::new(program().join(EXE));
    if let Some(a) = dev("GOXX_AFTER") {
        c.args(a.split('|'));
    }
    c.spawn().ok()
}
/// Spustí novou verzi a počká, jestli se rozběhla. Když spadne, vrátí a spustí tu starou.
pub fn relaunch() {
    let p = place();
    let Some(mut child) = run() else { return };
    if !p.watch(&mut child, Duration::from_secs(90)) {
        run();
    }
}
/// Nová verze kreslí, stará se může uklidit.
pub fn works() {
    place().confirm();
}
/// Číslo verze, která se nerozběhla; řekne se jen jednou.
pub fn returned() -> Option<String> {
    place().take_notice()
}

impl Default for Updater {
    fn default() -> Self {
        Updater { phase: Phase::Idle, rx: None, by_hand: false, stop: Default::default(), got: Default::default(), restart: false }
    }
}

impl Updater {
    pub fn check(&mut self, p: &mut Profile, by_hand: bool) {
        if self.rx.is_some() || !available() {
            return;
        }
        p.last_update = now();
        p.save();
        self.by_hand = by_hand;
        self.phase = Phase::Checking;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || tx.send(Event::Checked(goxx_update::check(&base(), &key(), VERSION))));
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn fetch(&mut self, m: Manifest) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.stop = Default::default();
        self.got = Default::default();
        let (stop, got, what) = (self.stop.clone(), self.got.clone(), m.clone());
        self.phase = Phase::Loading(m);
        std::thread::spawn(move || {
            let r = goxx_update::fetch(&base(), &what, &mut |n| {
                got.store(n, Ordering::Relaxed);
                !stop.load(Ordering::Relaxed)
            });
            tx.send(Event::Fetched(what, r))
        });
    }

    /// Zpracuje výsledky z vláken a občas se sám zeptá. Volá se jen na stránkách, nikdy uprostřed hry.
    pub fn tick(&mut self, ctx: &Context, p: &mut Profile) {
        if p.settings.updates && self.rx.is_none() && matches!(self.phase, Phase::Idle) && now().abs_diff(p.last_update) >= DAY {
            self.check(p, false);
        }
        let Some(rx) = &self.rx else { return };
        let e = match rx.try_recv() {
            Ok(e) => e,
            Err(TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => {
                (self.rx, self.phase) = (None, Phase::Idle);
                return;
            }
        };
        self.rx = None;
        self.phase = match e {
            // Verze, která se tu už jednou nerozběhla, se sama znovu nenabízí.
            Event::Checked(Ok(Some(m))) if self.by_hand || place().failed().as_deref() != Some(&m.version) => Phase::Offer(m),
            Event::Checked(Ok(None)) if self.by_hand => Phase::Told(TITLES[0], tr!("Verze {}", VERSION)),
            Event::Checked(Err(e)) if self.by_hand => Phase::Told(TITLES[1], t(e.text()).into()),
            Event::Checked(_) | Event::Fetched(_, Err(Error::Canceled)) => Phase::Idle,
            Event::Fetched(m, Ok(files)) => Phase::Ready(m, files),
            Event::Fetched(_, Err(e)) => Phase::Told(TITLES[2], t(e.text()).into()),
        };
    }

    /// Okno s nabídkou, průběhem a výsledkem.
    pub fn window(&mut self, ctx: &Context) {
        if matches!(self.phase, Phase::Idle | Phase::Checking) {
            return;
        }
        let (mut yes, mut no) = (false, false);
        let r = Modal::new(egui::Id::unique("aktualizace")).frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(26.0)).show(ctx, |ui| {
            ui.set_width(430.0);
            let title = |ui: &mut Ui, s: String| {
                ui.label(RichText::new(s).font(font(24.0)));
                ui.add_space(4.0);
            };
            match &self.phase {
                Phase::Offer(m) => {
                    title(ui, tr!("Je tu nová verze {}", m.version));
                    ui::para(ui, &i18n::fill(i18n::raw("Teď máš verzi {}. Tvoje postava, goxy i vlastní hry zůstanou."), &[&VERSION]), font(14.5), DIM);
                    let note = m.note(i18n::lang().code).trim();
                    if !note.is_empty() {
                        ui.add_space(8.0);
                        ScrollArea::vertical().max_height(220.0).show(ui, |ui| ui::para(ui, &note.chars().take(3000).collect::<String>(), font(15.0), TEXT));
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        yes = button_sized(ui, t("Aktualizovat"), Kind::Green, vec2(180.0, 38.0), 16.0).clicked();
                        no = button_sized(ui, t("Později"), Kind::Plain, vec2(130.0, 38.0), 16.0).clicked();
                    });
                }
                Phase::Loading(m) => {
                    title(ui, tr!("Stahuje se verze {}", m.version));
                    let got = self.got.load(Ordering::Relaxed);
                    let mb = |n: u64| format!("{:.1}", n as f64 / 1048576.0);
                    ui.label(tr!("{} z {} MB", mb(got), mb(m.size)));
                    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                    ui.painter().rect_filled(bar, 5.0, LINE);
                    let k = (got as f32 / m.size as f32).clamp(0.0, 1.0);
                    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, bar.height())), 5.0, GREEN);
                    ui.add_space(14.0);
                    no = button_sized(ui, t("Zrušit"), Kind::Plain, vec2(130.0, 38.0), 16.0).clicked();
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
                Phase::Ready(m, _) => {
                    title(ui, tr!("Instaluje se verze {}", m.version));
                    ui::para(ui, i18n::raw("Hra se hned sama znovu spustí."), font(14.5), DIM);
                    ctx.request_repaint();
                }
                Phase::Told(a, b) => {
                    title(ui, t(a).into());
                    ui.label(RichText::new(b).font(font(15.0)));
                    ui.add_space(14.0);
                    no = button_sized(ui, t("Rozumím"), Kind::Blue, vec2(130.0, 38.0), 16.0).clicked();
                }
                _ => {}
            }
        });
        let close = r.should_close();
        self.phase = match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Offer(m) if yes => return self.fetch(m),
            Phase::Offer(_) | Phase::Told(..) if no || close => Phase::Idle,
            Phase::Loading(m) => {
                if no {
                    self.stop.store(true, Ordering::Relaxed);
                }
                Phase::Loading(m)
            }
            Phase::Ready(m, files) => match place().install(&files, VERSION, &m.version) {
                Ok(()) => {
                    self.restart = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    Phase::Idle
                }
                Err(e) => Phase::Told(TITLES[2], t(e.text()).into()),
            },
            p => p,
        };
    }

    /// Část stránky Nastavení.
    pub fn settings(&mut self, ui: &mut Ui, p: &mut Profile) {
        ui.label(RichText::new(t("Aktualizace")).font(bold(16.0)));
        ui.label(tr!("Verze {}", VERSION));
        if !available() {
            ui.label(RichText::new(t("Tahle verze se sama neaktualizuje.")).font(font(13.0)).color(DIM));
            return;
        }
        ui.checkbox(&mut p.settings.updates, t("Jednou denně hledat novou verzi"));
        ui::para(ui, i18n::raw("Hra se jen zeptá GitHubu, jestli je nová verze. Nic o tobě neposílá a bez tvého souhlasu nic nestáhne."), font(13.0), DIM);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.busy(), |ui| {
                if button(ui, if self.busy() { t("Hledá se…") } else { t("Zkontrolovat teď") }, Kind::Plain).clicked() {
                    self.check(p, true);
                }
            });
        });
    }
}

/// Je zpráva o odpojení způsobená jinou verzí hry na serveru?
pub fn other_version(error: &str) -> bool {
    error == "Server používá jinou verzi hry."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_uses_only_the_built_in_address() {
        // Klíč ve hře je buď prázdný (aktualizace vypnuté), nebo celý veřejný klíč P-256.
        let k = include_str!("../update-key.pub").trim();
        assert!(k.is_empty() || goxx_update::crypto::from_hex(k).is_some_and(|b| b.len() == 64), "vadný update-key.pub");
        assert!(goxx_update::newer("99.0.0", VERSION) && !goxx_update::newer(VERSION, VERSION), "číslo verze {VERSION}");
        assert!(!available(), "sestavení ze složky překladače se aktualizovat nesmí");
        assert!(base().starts_with("https://github.com/StCZE/project-goxxuxia/"));
    }
}
