//! Zvuky hry ve Studiu: vložení souboru, ukázka, ořez, hlasitost a údaje o licenci.

use super::ribbon::BLUE;
use super::world_tab::{Files, ask_file};
use super::*;
use crate::audio::{Cue, Voice};
use crate::decode::{self, Bad, Pcm};
use goxx_core::dm::SOUNDS;
use goxx_core::sound::{self, Clip, ClipInfo, License, VERSIONS, is_link};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const EXTENSIONS: [&str; 3] = ["wav", "ogg", "mp3"];

/// Co znamená licence pro toho, kdo zvuk vkládá.
pub fn about(l: License) -> &'static str {
    match l {
        License::Unknown => "Hru s tímhle zvukem nepůjde pustit do sítě. Staženo z internetu neznamená, že ho smíš použít.",
        License::Own => "Tvoje vlastní nahrávka nebo skladba. Hudba z rádia, z videa nebo od kapely sem nepatří.",
        License::Cc0 => "Autor se práv vzdal, zvuk smíš použít i upravit.",
        License::Public => "Práva k dílu už vypršela. Pozor: nová nahrávka staré skladby mívá práva vlastní.",
        License::By | License::BySa | License::ByNc | License::ByNcSa => "Zvuk smíš použít i upravit. Hráči uvidí jméno autora, odkaz na licenci a tvoje úpravy.",
        License::ByNd | License::ByNcNd => "Zvuk smíš použít jen tak, jak je. Hráči uvidí jméno autora a odkaz na licenci.",
    }
}
/// Omezení, na která je potřeba upozornit zvlášť.
pub fn limits(l: License) -> Vec<&'static str> {
    let mut v = vec![];
    if l.non_commercial() {
        v.push("NC: jen pro hry, které nemají vydělávat peníze.");
    }
    if l.share_alike() {
        v.push("SA: upravený zvuk musí zůstat pod stejnou licencí.");
    }
    if l.no_changes() {
        v.push("ND: zvuk se nesmí měnit, proto ho nejde oříznout.");
    }
    if l.no_changes() || l.share_alike() {
        v.push("Hudba sladěná s obrazem se podle Creative Commons počítá jako úprava. Při pochybnostech se zeptej autora.");
    }
    v
}

/// Délka jako minuty a sekundy, třeba 1:05; krátké zvuky s desetinou, třeba 0,4 s.
pub fn clock(s: f32) -> String {
    if s > 0.0 && s < 9.95 {
        return format!("{s:.1} s").replace('.', &i18n::number_style().0.to_string());
    }
    let s = s.round().max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Rozbalený soubor, který čeká na další krok.
struct Loaded {
    name: String,
    data: Arc<Vec<u8>>,
    pcm: Pcm,
}
#[derive(Clone, PartialEq)]
enum Why {
    New,
    Edit(usize),
    Play(String),
}

/// Zvuk, který se právě vkládá nebo upravuje.
struct Edit {
    /// Pořadí zvuku ve hře; `None` = nový.
    at: Option<usize>,
    info: ClipInfo,
    data: Arc<Vec<u8>>,
    pcm: Arc<Pcm>,
    peaks: Vec<f32>,
    /// Potvrzení, že zvuk vytvořil autor hry sám.
    mine: bool,
    around: bool,
    /// Kterou zarážku ořezu hráč drží (true = konec).
    grab: Option<bool>,
}

#[derive(Default)]
pub struct SoundBox {
    pub open: bool,
    built: bool,
    job: Option<(Receiver<Result<Loaded, String>>, Why)>,
    edit: Option<Edit>,
    voice: Option<(String, Voice)>,
}
impl SoundBox {
    pub fn busy(&self) -> bool {
        self.open || self.edit.is_some()
    }
    pub fn show_built(&mut self) {
        self.built = true;
    }
    pub fn hush(&mut self) {
        if let Some((_, v)) = self.voice.take() {
            v.stop();
        }
    }
    fn playing(&self, name: &str) -> bool {
        self.voice.as_ref().is_some_and(|(n, v)| n == name && !v.done())
    }
}
impl Drop for SoundBox {
    fn drop(&mut self) {
        self.hush();
    }
}

fn load(p: PathBuf) -> Result<Loaded, String> {
    let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
    if size > sound::MAX_FILE as u64 {
        return Err(i18n::raw(Bad::Big.text()).into());
    }
    let data = Arc::new(std::fs::read(&p).map_err(|e| e.to_string())?);
    let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    unpack(name, data)
}
fn unpack(name: String, data: Arc<Vec<u8>>) -> Result<Loaded, String> {
    decode::decode(&data).map(|pcm| Loaded { name, data, pcm }).map_err(|e| i18n::raw(e.text()).into())
}

/// Doplní k adrese začátek, který lidé při opisování vynechávají.
fn full_link(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.contains("://") { s.into() } else { format!("https://{s}") }
}

/// Volné jméno: dlouhé se zkrátí a obsazené dostane číslo.
fn free_name(dm: &Dm, want: &str, but: Option<usize>) -> String {
    let base: String = want.trim().chars().filter(|c| !c.is_control()).take(34).collect();
    let base = if base.trim().is_empty() { i18n::raw("Zvuk").to_string() } else { base.trim().to_string() };
    (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|n| !taken(dm, n, but)).unwrap()
}
fn taken(dm: &Dm, name: &str, but: Option<usize>) -> bool {
    SOUNDS.contains(&name) || dm.sounds.iter().enumerate().any(|(i, c)| Some(i) != but && c.info.name == name)
}

/// Upozornění v barevném rámečku.
pub fn warn(ui: &mut Ui, text: &str, c: Color32) {
    egui::Frame::new().fill(c.gamma_multiply(0.12)).stroke(Stroke::new(1.0, c.gamma_multiply(0.6))).corner_radius(4.0).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui::para(ui, text, font(13.5), TEXT);
    });
}

/// Tlačítko přehrát a zastavit.
fn play_button(ui: &mut Ui, on: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let c = if on { RED } else { GREEN };
    ui.painter().circle_filled(r.center(), 13.0, if resp.hovered() { shade(c, 1.12) } else { c });
    let v = |x: f32, y: f32| r.center() + vec2(x, y);
    if on {
        ui.painter().rect_filled(Rect::from_center_size(r.center(), Vec2::splat(9.0)), 1.0, Color32::WHITE);
    } else {
        ui.painter().add(Shape::convex_polygon(vec![v(-3.5, -5.5), v(6.0, 0.0), v(-3.5, 5.5)], Color32::WHITE, Stroke::NONE));
    }
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
    resp.on_hover_text(tip).clicked()
}

/// Obrázek průběhu zvuku se zarážkami ořezu. Vrací čas, na který hráč klikl.
fn wave(ui: &mut Ui, e: &mut Edit, now: Option<f32>) -> Option<f32> {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::click_and_drag());
    let (p, all) = (ui.painter().clone(), e.info.seconds.max(0.01));
    let trim = !e.info.license.no_changes();
    p.rect_filled(r, 4.0, Color32::from_rgb(0x24, 0x2A, 0x33));
    let q = r.shrink2(vec2(8.0, 6.0));
    let x = |t: f32| q.left() + q.width() * (t / all).clamp(0.0, 1.0);
    let time = |at: Pos2| ((at.x - q.left()) / q.width()).clamp(0.0, 1.0) * all;
    let n = e.peaks.len().max(1) as f32;
    for (i, v) in e.peaks.iter().enumerate() {
        let (a, b) = (q.left() + q.width() * i as f32 / n, q.width() / n);
        let t = (i as f32 + 0.5) / n * all;
        let c = if t >= e.info.start && t <= e.info.end { Color32::from_rgb(0x5A, 0xC8, 0x8C) } else { Color32::from_gray(92) };
        let h = (v * q.height()).max(1.5);
        p.rect_filled(Rect::from_center_size(pos2(a + b * 0.5, q.center().y), vec2((b - 1.0).max(1.0), h)), 0.0, c);
    }
    if trim {
        if resp.drag_started() {
            let at = ui.ctx().input(|i| i.pointer.press_origin()).map_or(q.left(), |p| p.x);
            e.grab = Some((at - x(e.info.end)).abs() < (at - x(e.info.start)).abs());
        }
        if let (true, Some(end), Some(at)) = (resp.dragged(), e.grab, resp.interact_pointer_pos()) {
            let t = time(at);
            if end { e.info.end = t.max(e.info.start + 0.1).min(all) } else { e.info.start = t.min(e.info.end - 0.1).max(0.0) }
        }
        if resp.drag_stopped() {
            e.grab = None;
        }
        for (t, side) in [(e.info.start, 1.0), (e.info.end, -1.0)] {
            let x = x(t);
            p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(2.0, ORANGE));
            p.rect_filled(Rect::from_two_pos(pos2(x, r.top()), pos2(x + 9.0 * side, r.top() + 15.0)), 2.0, ORANGE);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
    }
    if let Some(t) = now {
        p.line_segment([pos2(x(t), r.top()), pos2(x(t), r.bottom())], Stroke::new(1.5, Color32::WHITE));
    }
    resp.widget_info(|| WidgetInfo::labeled(Role::Slider, true, t("Ořez zvuku")));
    resp.clicked().then(|| resp.interact_pointer_pos()).flatten().map(time)
}

fn window(ctx: &Context, id: &str, w: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let tall = ctx.content_rect().height() - 80.0;
    Modal::new(egui::Id::unique(id))
        .frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(24.0))
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_max_height(tall);
            ScrollArea::vertical().max_height(tall).show(ui, |ui| {
                ui.set_width(w);
                add(ui);
            });
        })
        .should_close()
}

impl Studio {
    fn fetch(&mut self, why: Why, f: impl FnOnce() -> Option<Result<Loaded, String>> + Send + 'static) {
        let (tx, rx) = channel();
        std::thread::spawn(move || f().map(|r| tx.send(r)));
        self.snd.job = Some((rx, why));
    }

    /// Okna se zvuky a dokončení práce na pozadí.
    pub(super) fn sound_dialogs(&mut self, ctx: &Context, store: &mut Store) {
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| p.is_file()));
        if let Some(p) = dropped.filter(|p| !self.testing() && self.snd.edit.is_none() && p.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))) {
            self.fetch(Why::New, move || Some(load(p)));
        }
        if let Some((rx, why)) = &self.snd.job {
            match rx.try_recv() {
                Ok(r) => {
                    let why = why.clone();
                    self.snd.job = None;
                    match r {
                        Ok(l) => self.loaded(l, why, store),
                        Err(e) => store.toast(t("Zvuk nejde použít"), &e),
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Err(_) => self.snd.job = None,
            }
        }
        if self.snd.voice.as_ref().is_some_and(|v| v.1.done()) {
            self.snd.voice = None;
        }
        if self.snd.voice.is_some() {
            ctx.request_repaint();
        }
        if self.snd.edit.is_some() {
            self.edit_dialog(ctx, store);
        } else if self.snd.open {
            self.library(ctx, store);
        }
    }

    fn loaded(&mut self, l: Loaded, why: Why, store: &Store) {
        self.snd.hush();
        let pcm = Arc::new(l.pcm);
        let (at, info) = match why {
            Why::Play(name) => {
                let Some(c) = self.dm.sounds.iter().find(|c| c.info.name == name) else { return };
                let k = c.info.volume * store.audio.volume;
                let cue = Cue { span: pcm.span(c.info.start, c.info.end), ..Cue::once(pcm, [k; 2], 1.0) };
                self.snd.voice = store.audio.start(cue).map(|v| (name, v));
                return;
            }
            Why::New => {
                let name = free_name(&self.dm, &l.name, None);
                (None, ClipInfo { name, seconds: pcm.seconds(), end: pcm.seconds(), size: l.data.len() as u32, ..Default::default() })
            }
            Why::Edit(n) => match self.dm.sounds.get(n) {
                Some(c) => (Some(n), ClipInfo { seconds: pcm.seconds(), ..c.info.clone() }.clean()),
                None => return,
            },
        };
        let mine = at.is_some() && info.license == License::Own;
        self.snd.edit = Some(Edit { at, peaks: pcm.peaks(220), info, data: l.data, pcm, mine, around: false, grab: None });
    }

    fn library(&mut self, ctx: &Context, store: &mut Store) {
        let mut act: Option<(usize, u8)> = None;
        let (mut add, mut built, mut end) = (false, None, false);
        let mut tab = self.snd.built;
        let out = window(ctx, "zvuky", 640.0, |ui| {
            ui.label(RichText::new(t("Zvuky")).font(font(24.0)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut tab, false, t("Vložené do hry"));
                ui.selectable_value(&mut tab, true, t("Z programu"));
            });
            ui.add_space(6.0);
            if tab {
                ui::para(ui, i18n::raw("Tyhle zvuky počítá program sám, takže je smíš použít v každé hře bez uvádění autora."), font(13.5), DIM);
                ui.add_space(6.0);
                ScrollArea::vertical().id_salt("z-programu").max_height(330.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.columns(2, |cols| {
                        for (i, n) in SOUNDS.iter().enumerate() {
                            cols[i % 2].horizontal(|ui| {
                                let on = self.snd.playing(n);
                                if play_button(ui, on, if on { t("Zastavit") } else { t("Přehrát") }) {
                                    built = Some((i, false));
                                }
                                ui.allocate_ui(vec2(110.0, 28.0), |ui| {
                                    ui.set_width(110.0);
                                    ui.label(RichText::new(*n).font(font(14.0)));
                                });
                                if ui.button(t("Vložit do hry")).clicked() {
                                    built = Some((i, true));
                                }
                            });
                        }
                    });
                });
            } else {
                ui::para(ui, i18n::raw("Vlož soubor WAV, OGG nebo MP3. Uloží se do hry a uslyší ho každý, kdo ji hraje. Jde ho i přetáhnout do okna."), font(13.5), DIM);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(self.snd.job.is_none(), |ui| add = button(ui, t("Přidat zvuk…"), Kind::Blue).clicked());
                    if self.snd.job.is_some() {
                        ui.spinner();
                    }
                    let (bytes, secs) = self.dm.sounds.iter().fold((0.0, 0.0), |s, c| (s.0 + c.info.size as f64, s.1 + c.info.seconds));
                    let used = tr!("{} z {} zvuků · {} z {} MB · {} z {} min", self.dm.sounds.len(), sound::MAX_COUNT, ui::number((bytes / 1048576.0 * 10.0).ceil() / 10.0), sound::MAX_TOTAL >> 20, clock(secs), sound::MAX_ALL_SECONDS / 60.0);
                    ui.label(RichText::new(used).font(font(12.5)).color(DIM));
                });
                ui.add_space(6.0);
                if let Some((name, why)) = sound::blocked(&self.dm.sounds) {
                    ui::need(ui.ctx(), name);
                    warn(ui, &tr!("Hru zatím nejde pustit do sítě kvůli zvuku „{}“: {}", name, i18n::raw(why)), ORANGE);
                    ui.add_space(6.0);
                }
                ScrollArea::vertical().id_salt("vlozene").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (n, c) in self.dm.sounds.iter().enumerate() {
                        let i = &c.info;
                        ui::need(ui.ctx(), &format!("{}{}", i.name, i.author));
                        ui.horizontal(|ui| {
                            let on = self.snd.playing(&i.name);
                            if play_button(ui, on, if on { t("Zastavit") } else { t("Přehrát") }) {
                                act = Some((n, if on { 0 } else { 1 }));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(12.0);
                                for (k, s) in [(4, t("Smazat")), (3, t("Upravit")), (2, t("Vložit do hry"))] {
                                    if ui.button(s).clicked() {
                                        act = Some((n, k));
                                    }
                                }
                                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                                let w = r.width() - 6.0;
                                ui::clipped(ui.painter(), r.min + vec2(2.0, 1.0), &i.name, font(15.0), TEXT, w, 1);
                                let by = if i.author.is_empty() { String::new() } else { format!(" · {}", i.author) };
                                let line = i18n::shown(format!("{} · {}{by}", clock(i.length()), i18n::raw(i.license.title())));
                                ui::clipped(ui.painter(), r.min + vec2(2.0, 20.0), &line, font(12.5), if i.problem().is_some() { RED } else { DIM }, w, 1);
                            });
                        });
                        ui.separator();
                    }
                });
            }
            ui.add_space(10.0);
            end = button(ui, t("Zavřít"), Kind::Plain).clicked();
        });
        self.snd.built = tab;
        if add {
            self.snd.hush();
            self.fetch(Why::New, || ask_file(Files::Sounds).map(load));
        }
        if let Some((i, insert)) = built {
            let (name, on) = (SOUNDS[i], self.snd.playing(SOUNDS[i]));
            self.snd.hush();
            if insert {
                self.insert_sound(None, i as u8, store);
            } else if let Some(p) = store.audio.tone(i as u8).filter(|_| !on) {
                self.snd.voice = store.audio.start(Cue::once(p, [store.audio.volume * 0.8; 2], 1.0)).map(|v| (name.into(), v));
            }
        }
        if let Some((n, k)) = act {
            self.snd.hush();
            let c = self.dm.sounds[n].clone();
            match k {
                1 => self.fetch(Why::Play(c.info.name), move || Some(unpack(String::new(), c.data))),
                2 => self.insert_sound(Some(n), 0, store),
                3 => self.fetch(Why::Edit(n), move || Some(unpack(String::new(), c.data))),
                4 => {
                    self.mark();
                    self.dm.sounds.remove(n);
                    self.dirty = true;
                    store.toast(t("Zvuk smazán"), t("Ctrl+Z ho vrátí."));
                }
                _ => {}
            }
        }
        if end || out {
            self.snd.hush();
            self.snd.open = false;
        }
    }

    /// Přidá objekt Sound do vybraného dílu, nebo do světa. Dlouhé zvuky rovnou hrají dokola.
    fn insert_sound(&mut self, file: Option<usize>, built: u8, store: &mut Store) {
        self.mark();
        let host = self.sel.first().copied().filter(|i| self.dm.class(*i).is_some_and(|c| c.is_part())).unwrap_or(self.dm.workspace());
        let (name, long) = match file.and_then(|n| self.dm.sounds.get(n)) {
            Some(c) => (c.info.name.clone(), c.info.length() >= 10.0),
            None => (SOUNDS[built as usize].to_string(), crate::tones::is_loop(SOUNDS[built as usize])),
        };
        let id = self.dm.create_in(Class::Sound, &name, host);
        if file.is_some() {
            self.dm.put(id, Prop::SoundFile, Value::Str(name.clone()));
        }
        self.dm.put(id, Prop::SoundId, Value::Enum(built));
        self.dm.put(id, Prop::Looped, Value::Bool(long));
        self.dm.put(id, Prop::Playing, Value::Bool(long));
        self.open.insert(host);
        self.sel = vec![id];
        self.reveal = true;
        self.snd.open = false;
        let how = if host == self.dm.workspace() { t("Je slyšet všude stejně. Když chceš zvuk z jednoho místa, vyber nejdřív díl.").to_string() } else { tr!("Vychází z dílu {}, dál od něj slábne.", self.dm.name(host)) };
        store.toast(tr!("Zvuk {} je ve hře", name), how);
    }

    fn edit_dialog(&mut self, ctx: &Context, store: &mut Store) {
        let Some(mut e) = self.snd.edit.take() else { return };
        ui::need(ctx, &format!("{}{}{}", e.info.name, e.info.author, e.info.changes));
        let playing = self.snd.voice.as_ref().map(|v| v.1.now());
        let (mut start, mut stop, mut save, mut cancel) = (None, false, false, false);
        let before = (e.info.start, e.info.end);
        let mut missing = None;
        let out = window(ctx, "zvuk", 520.0, |ui| {
            ui.label(RichText::new(if e.at.is_none() { t("Nový zvuk") } else { t("Upravit zvuk") }).font(font(24.0)));
            ui.add_space(6.0);
            if let Some(at) = wave(ui, &mut e, playing) {
                start = Some(at);
            }
            ui.horizontal(|ui| {
                if play_button(ui, playing.is_some(), if playing.is_some() { t("Zastavit") } else { t("Přehrát") }) {
                    if playing.is_some() { stop = true } else { start = Some(e.info.start) }
                }
                ui.checkbox(&mut e.around, t("Dokola"));
                ui.add_space(8.0);
                let all = e.info.seconds;
                ui.add_enabled_ui(!e.info.license.no_changes(), |ui| {
                    let dot = i18n::number_style().0.to_string();
                    let secs = |ui: &mut Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>| {
                        let dot = dot.clone();
                        ui.add(DragValue::new(v).speed(0.05).range(r).suffix(" s").custom_formatter(move |n, _| format!("{n:.2}").replace('.', &dot)).custom_parser(|s| s.trim().replace(',', ".").parse().ok()));
                    };
                    let (from, to) = (e.info.start, e.info.end);
                    ui.label(t("Od"));
                    secs(ui, &mut e.info.start, 0.0..=(to - 0.1).max(0.0));
                    ui.label(t("Do"));
                    secs(ui, &mut e.info.end, (from + 0.1).min(all)..=all);
                });
                ui.label(RichText::new(tr!("Délka {}", clock(e.info.length()))).color(DIM));
            });
            ui.horizontal(|ui| {
                ui.label(tr!("Hlasitost: {} %", (e.info.volume * 100.0).round()));
                ui.spacing_mut().slider_width = 220.0;
                ui.add(Slider::new(&mut e.info.volume, 0.0..=2.0).step_by(0.05).show_value(false));
            });
            ui.add_space(6.0);
            let line = |ui: &mut Ui, name: &str, s: &mut String, max: usize, hint: &str| {
                ui.label(name);
                ui.add(TextEdit::singleline(s).char_limit(max).hint_text(hint).desired_width(f32::INFINITY));
            };
            line(ui, t("Název zvuku"), &mut e.info.name, 40, "");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(t("Licence"));
                ComboBox::from_id_salt("licence-zvuku").width(190.0).height(300.0).selected_text(t(e.info.license.title())).show_ui(ui, |ui| {
                    for l in License::ALL {
                        ui.selectable_value(&mut e.info.license, l, t(l.title()));
                    }
                });
                if e.info.license.credit() {
                    ComboBox::from_id_salt("vydani").width(60.0).selected_text(&e.info.version).show_ui(ui, |ui| {
                        for v in VERSIONS {
                            ui.selectable_value(&mut e.info.version, v.into(), v);
                        }
                    });
                }
            });
            let l = e.info.license;
            ui.add_space(2.0);
            ui::para(ui, i18n::raw(about(l)), font(13.5), if l == License::Unknown { RED } else { DIM });
            for s in limits(l) {
                ui.add_space(4.0);
                warn(ui, i18n::raw(s), ORANGE);
            }
            ui.add_space(4.0);
            match l {
                License::Own => {
                    if e.info.author.is_empty() && !e.mine {
                        e.info.author = store.profile.name.clone();
                    }
                    line(ui, t("Autor zvuku"), &mut e.info.author, 80, "");
                    ui.checkbox(&mut e.mine, t("Je to moje vlastní dílo a smím ho zveřejnit"));
                }
                License::Unknown => {}
                _ => {
                    line(ui, if l.credit() { t("Autor zvuku") } else { t("Autor zvuku (nepovinné)") }, &mut e.info.author, 80, "");
                    line(ui, t("Odkaz na stránku, odkud zvuk je"), &mut e.info.source, 300, "https://");
                    if !l.no_changes() {
                        line(ui, t("Tvoje další úpravy (nepovinné)"), &mut e.info.changes, 200, "");
                    }
                }
            }
            if l.no_changes() {
                (e.info.start, e.info.end) = (0.0, e.info.seconds);
            }
            let name = e.info.name.trim();
            let now = ClipInfo { source: full_link(&e.info.source), author: e.info.author.trim().into(), ..e.info.clone() };
            missing = if name.is_empty() {
                Some(t("Doplň název zvuku."))
            } else if taken(&self.dm, name, e.at) {
                Some(t("Tenhle název už má jiný zvuk."))
            } else if l == License::Own && !e.mine {
                Some(t("Potvrď, že je zvuk tvoje dílo."))
            } else if l != License::Unknown && now.author.is_empty() && (l == License::Own || l.credit()) {
                Some(t("Doplň jméno autora."))
            } else if !matches!(l, License::Unknown | License::Own) && !is_link(&now.source) {
                Some(t("Doplň odkaz na stránku, odkud zvuk je."))
            } else {
                None
            };
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(missing.is_none(), |ui| save = button(ui, t("Uložit"), Kind::Blue).clicked());
                cancel = button(ui, t("Zrušit"), Kind::Plain).clicked();
                if let Some(m) = missing {
                    ui.label(RichText::new(m).font(font(13.0)).color(DIM));
                }
            });
        });
        let k = [e.info.volume * store.audio.volume; 2];
        if stop || before != (e.info.start, e.info.end) {
            self.snd.hush();
        }
        if let Some(from) = start {
            self.snd.hush();
            let span = e.pcm.span(e.info.start, e.info.end);
            let skip = ((from - e.info.start).max(0.0) * e.pcm.rate) as usize;
            let cue = Cue { pcm: e.pcm.clone(), span, skip, looped: e.around, gain: k, speed: 1.0 };
            self.snd.voice = store.audio.start(cue).map(|v| (String::new(), v));
        } else if let Some((_, v)) = &self.snd.voice {
            v.set(k, 1.0);
        }
        if save {
            self.snd.hush();
            if !self.keep_sound(&e, &mut |a, b| store.toast(a, b)) {
                store.toast(t("Zvuk se do hry nevejde"), tr!("Nejvýš {} zvuků, {} MB a {} min dohromady.", sound::MAX_COUNT, sound::MAX_TOTAL >> 20, sound::MAX_ALL_SECONDS / 60.0));
            } else {
                self.snd.open = true;
                return;
            }
        } else if cancel || out {
            self.snd.hush();
            return;
        }
        self.snd.edit = Some(e);
    }

    /// Uloží zvuk do hry a při přejmenování opraví objekty, které ho hrají.
    fn keep_sound(&mut self, e: &Edit, say: &mut dyn FnMut(String, String)) -> bool {
        let mut info = ClipInfo { source: full_link(&e.info.source), size: e.data.len() as u32, ..e.info.clone() };
        if info.license == License::Unknown || info.license == License::Own {
            (info.source, info.changes) = Default::default();
        }
        if info.license == License::Unknown {
            info.author.clear();
        }
        let info = info.clean();
        let (name, old) = (info.name.clone(), e.at.and_then(|n| self.dm.sounds.get(n)).map(|c| c.info.name.clone()));
        let mut next = self.dm.clone();
        if !next.put_sound(e.at, Clip { info, data: e.data.clone() }) {
            return false;
        }
        self.mark();
        self.dm.sounds = next.sounds;
        self.dirty = true;
        if let Some(old) = old.filter(|o| *o != name) {
            let users: Vec<Id> = self.dm.iter().filter(|i| i.class == Class::Sound && i.text(Prop::SoundFile) == old).map(|i| i.id).collect();
            for id in users {
                self.dm.put(id, Prop::SoundFile, Value::Str(name.clone()));
            }
            let quoted = [format!("\"{old}\""), format!("'{old}'")];
            if self.dm.iter().any(|i| i.class == Class::Script && quoted.iter().any(|q| i.text(Prop::Source).contains(q))) {
                say(t("Uprav i skripty").into(), tr!("Některý skript volá zvuk starým názvem „{}“.", old));
            }
        }
        true
    }

    /// Výběr zvuku ve Vlastnostech: soubor z hry, nebo zvuk z programu.
    pub(super) fn sound_choice(&mut self, ui: &mut Ui, now: &str) -> Option<String> {
        let mut s = now.to_string();
        let shown = if now.is_empty() { t("Z programu").to_string() } else { now.to_string() };
        let lost = !now.is_empty() && self.dm.sound(now).is_none();
        ComboBox::from_id_salt("SoundFile").width(118.0).truncate().selected_text(RichText::new(shown).color(if lost { RED } else { TEXT })).show_ui(ui, |ui| {
            ui.selectable_value(&mut s, String::new(), t("Z programu"));
            for c in &self.dm.sounds {
                ui.selectable_value(&mut s, c.info.name.clone(), &c.info.name);
            }
        });
        if ui.button("♪").on_hover_text(t("Zvuky")).clicked() {
            self.snd.open = true;
        }
        (s != now).then_some(s)
    }

    /// Ukázkové zvuky pro kontrolní snímky; spočítá je program, nic se nečte z disku.
    pub(super) fn sound_demo(&mut self, edit: bool, bad: bool) {
        let wav = |v: Vec<f32>| {
            let mut b = b"RIFF".to_vec();
            b.extend((36 + v.len() as u32 * 2).to_le_bytes());
            b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xAC\0\0\x88\x58\x01\0\x02\0\x10\0data");
            b.extend((v.len() as u32 * 2).to_le_bytes());
            b.extend(v.iter().flat_map(|x| ((x * 32000.0) as i16).to_le_bytes()));
            Arc::new(b)
        };
        let list = [
            ("Hudba na náměstí", "music_town", License::BySa, "Jana Nováková", "https://example.org/hudba"),
            ("Dveře", "land", License::Own, "Ada", ""),
            ("Ptáci v parku", "birds", License::Cc0, "", "https://example.org/ptaci"),
            ("Hrom", "thunder", License::Unknown, "", ""),
        ];
        for (name, tone, license, author, source) in list.into_iter().take(if bad { 4 } else { 3 }) {
            let data = wav(crate::tones::make(tone));
            let seconds = (data.len() - 44) as f32 / 88200.0;
            let info = ClipInfo { name: name.into(), license, author: author.into(), source: source.into(), seconds, end: if license == License::BySa { seconds - 4.0 } else { seconds }, size: data.len() as u32, ..Default::default() };
            self.dm.add_sound(Clip { info, data });
        }
        self.dirty = true;
        self.snd.open = true;
        if edit {
            let c = self.dm.sounds[0].clone();
            self.fetch(Why::Edit(0), move || Some(unpack(String::new(), c.data)));
        }
    }
}

/// Ikona knihovny na pásu karet.
pub fn note() -> super::ribbon::Ico {
    super::ribbon::Ico::Glyph("♪", BLUE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OGG: &[u8] = include_bytes!("../../testdata/ton.ogg");

    fn edit(at: Option<usize>, name: &str, license: License) -> Edit {
        let l = unpack(name.into(), Arc::new(OGG.to_vec())).unwrap();
        let info = ClipInfo { name: name.into(), license, author: "Ada".into(), source: "example.org/a".into(), start: 0.2, end: 1.0, seconds: l.pcm.seconds(), ..Default::default() };
        Edit { at, info, data: l.data, peaks: l.pcm.peaks(8), pcm: Arc::new(l.pcm), mine: false, around: false, grab: None }
    }
    fn studio() -> Studio {
        Studio::new(crate::site::template(0, "Test"), None)
    }

    #[test]
    fn names_stay_unique_and_short() {
        let _g = i18n::test_lock("cs");
        let mut dm = Dm::new();
        assert_eq!(free_name(&dm, "coin", None), "coin 2", "jméno zvuku z programu je obsazené");
        assert_eq!(free_name(&dm, "  ", None).is_empty(), false);
        assert!(free_name(&dm, &"ž".repeat(90), None).chars().count() <= 40);
        dm.add_sound(Clip { info: ClipInfo { name: "Hudba".into(), ..Default::default() }, data: Default::default() });
        assert_eq!(free_name(&dm, "Hudba", None), "Hudba 2");
        assert_eq!(free_name(&dm, "Hudba", Some(0)), "Hudba");
        assert_eq!(full_link(" example.org/a "), "https://example.org/a");
        assert_eq!((full_link("http://a.cz"), full_link("")), ("http://a.cz".into(), String::new()));
        assert_eq!((clock(65.2), clock(0.0)), ("1:05".into(), "0:00".into()));
    }

    #[test]
    fn every_license_explains_itself() {
        for l in License::ALL {
            assert!(!about(l).is_empty());
            assert_eq!(limits(l).is_empty(), !(l.non_commercial() || l.no_changes() || l.share_alike()), "{l:?}");
        }
    }

    #[test]
    fn files_are_read_or_politely_refused() {
        let _g = i18n::test_lock("cs");
        let dir = std::env::temp_dir().join(format!("goxx-zvuky-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let put = |n: &str, b: &[u8]| {
            std::fs::write(dir.join(n), b).unwrap();
            dir.join(n)
        };
        let l = load(put("Moje hudba.ogg", OGG)).unwrap();
        assert!(l.name == "Moje hudba" && *l.data == OGG);
        assert_eq!(load(put("a.mp3", b"tohle neni zvuk")).err(), Some(i18n::raw(Bad::Kind.text()).into()));
        assert_eq!(load(put("b.ogg", &OGG[..60])).err(), Some(i18n::raw(Bad::Broken.text()).into()));
        assert_eq!(load(put("c.wav", &vec![0; sound::MAX_FILE + 1])).err(), Some(i18n::raw(Bad::Big.text()).into()));
        assert!(load(dir.join("chybi.wav")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn renaming_keeps_objects_playing_and_undo_returns_it() {
        let (mut s, mut said) = (studio(), None);
        let ws = s.dm.workspace();
        assert!(s.dm.put_sound(None, Clip { info: edit(None, "Hudba", License::By).info, data: Arc::new(OGG.to_vec()) }));
        let o = s.dm.create_in(Class::Sound, "Zvuk", ws);
        s.dm.put(o, Prop::SoundFile, Value::Str("Hudba".into()));
        let e = edit(Some(0), "Písnička", License::ByNd);
        assert!(s.keep_sound(&e, &mut |a, b| said = Some((a, b))));
        assert_eq!(s.dm.get(o).unwrap().text(Prop::SoundFile), "Písnička");
        let i = &s.dm.sounds[0].info;
        assert!(!i.trimmed() && i.source == "https://example.org/a", "ND nejde oříznout");
        assert!(said.is_none());
        s.step(true);
        assert_eq!((s.dm.sounds[0].info.name.as_str(), s.dm.get(o).unwrap().text(Prop::SoundFile)), ("Hudba", "Hudba"));
    }
}
