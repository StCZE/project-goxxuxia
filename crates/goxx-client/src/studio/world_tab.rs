//! Karta Svět: denní doba, obloha, počasí a gravitace.

use super::land::WORLDS;
use super::ribbon::{BLUE, Ico, big, group};
use super::*;
use goxx_core::math::rgb;
use goxx_core::weather::LICENSES;
use std::sync::mpsc::{Receiver, channel};

/// Názvy počasí ve stejném pořadí jako `weather::WEATHERS`.
pub const WEATHER: [&str; 7] = ["Jasno", "Zataženo", "Déšť", "Bouřka", "Sníh", "Mlha", "Písečná bouře"];
/// Názvy licencí ve stejném pořadí jako `weather::LICENSES`.
pub const RIGHTS: [&str; 4] = ["Moje vlastní dílo", "CC0 (volné dílo)", "CC BY", "CC BY-SA"];

/// Hotová obloha na jedno kliknutí.
pub struct Look {
    pub name: &'static str,
    clock: f64,
    top: u32,
    hor: u32,
    fog: u32,
    end: f64,
    ambient: u32,
    clouds: f64,
    sun: (f64, u32),
    moon: f64,
    stars: f64,
    weather: u8,
}
const DAY: Look = Look { name: "Jasný den", clock: 14.0, top: 0x3A78C8, hor: 0xBFDDF2, fog: 0xC4DCEF, end: 900.0, ambient: 0x808890, clouds: 0.5, sun: (1.0, 0xFFFFFF), moon: 1.0, stars: 1.0, weather: 0 };
pub const LOOKS: [Look; 6] = [
    DAY,
    Look { name: "Západ slunce", clock: 17.5, top: 0x4A6FB5, hor: 0xF7C590, fog: 0xF2C9A4, clouds: 0.45, sun: (1.6, 0xFFE2B8), ..DAY },
    Look { name: "Hvězdná noc", clock: 22.5, clouds: 0.25, moon: 1.4, stars: 1.8, ..DAY },
    Look { name: "Pod mrakem", clock: 13.0, weather: goxx_core::weather::CLOUDY, ..DAY },
    Look { name: "Vesmír", clock: 15.0, top: 0x020308, hor: 0x070914, fog: 0x05060C, end: 5000.0, ambient: 0x6A7080, clouds: 0.0, sun: (0.8, 0xFFFFFF), moon: 2.5, stars: 2.6, ..DAY },
    Look { name: "Cizí planeta", clock: 16.2, top: 0x5B2A6E, hor: 0xF0915A, fog: 0xD98A6A, end: 1100.0, ambient: 0x8C7C8E, clouds: 0.35, sun: (3.2, 0xFFC08A), moon: 3.5, ..DAY },
];

/// Obrázek čekající na jméno autora a licenci.
pub struct SkyAsk {
    text: String,
    author: String,
    right: usize,
}
type Picked = Result<String, String>;

/// Přečte a zmenší soubor mimo hlavní vlákno, velký obrázek by Studio na chvíli zastavil.
fn load(path: PathBuf) -> Picked {
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > 60 << 20 {
        return Err(i18n::raw("Soubor je moc velký, nejvýš 60 MB.").into());
    }
    crate::sky::make_pano(&std::fs::read(&path).map_err(|e| e.to_string())?)
}

fn choose() -> Receiver<Picked> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        if let Some(p) = ask_file(Files::Pictures) {
            let _ = tx.send(load(p));
        }
    });
    rx
}
/// Které soubory okno pro výběr nabídne.
pub(super) enum Files {
    Pictures,
    Sounds,
}

/// Systémové okno pro výběr souboru.
#[cfg(windows)]
pub(super) fn ask_file(kind: Files) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    use windows::core::{PCWSTR, PWSTR};
    let filter = match kind {
        Files::Pictures => "PNG, JPG\0*.png;*.jpg;*.jpeg\0\0",
        Files::Sounds => "WAV, OGG, MP3\0*.wav;*.ogg;*.mp3\0\0",
    };
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let mut name = [0u16; 2048];
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(name.as_mut_ptr()),
        nMaxFile: name.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: ukazatele míří na pole, která žijí déle než volání, a délky odpovídají.
    let ok = unsafe { GetOpenFileNameW(&mut o) }.as_bool();
    let n = name.iter().position(|c| *c == 0)?;
    (ok && n > 0).then(|| std::ffi::OsString::from_wide(&name[..n]).into())
}
#[cfg(not(windows))]
pub(super) fn ask_file(_: Files) -> Option<PathBuf> {
    None
}

pub fn hour(h: f32) -> String {
    let m = (h.rem_euclid(24.0) * 60.0).round() as u32 % 1440;
    format!("{}:{:02}", m / 60, m % 60)
}

#[derive(Default)]
pub struct WorldTab {
    pick: Option<Receiver<Picked>>,
    ask: Option<SkyAsk>,
    /// Směr větru; pamatuje se, i když je vítr vypnutý.
    dir: f32,
    /// Hodina náhledu celého dne; rozdělaná hra se tím nemění.
    pub run: Option<f32>,
}

/// Nízký posuvník, aby se na pás vešly dva pod sebe. Vrací true, jen když s ním pohnul člověk;
/// zaokrouhlení na krok by jinak hru označilo za změněnou hned po otevření karty.
fn low_slider(ui: &mut Ui, s: Slider, on: bool) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = 112.0;
        ui.spacing_mut().interact_size.y = 13.0;
        ui.style_mut().text_styles.insert(TextStyle::Body, font(9.0));
        let r = ui.add_enabled(on, s.show_value(false));
        r.changed() && (r.is_pointer_button_down_on() || r.dragged() || r.drag_stopped() || r.clicked() || r.has_focus())
    })
    .inner
}

impl Studio {
    fn light(&self) -> Id {
        self.dm.service(Class::Lighting)
    }
    fn number(&self, id: Id, p: Prop) -> f64 {
        self.dm.get(id).map_or(0.0, |i| i.num(p) as f64)
    }
    /// Popisek a pod ním posuvník jedné vlastnosti.
    fn slide(&mut self, ui: &mut Ui, id: Id, p: Prop, label: String, range: std::ops::RangeInclusive<f64>, step: f64, log: bool) {
        ui.label(RichText::new(label).font(font(12.5)));
        let mut v = self.number(id, p).clamp(*range.start(), *range.end());
        if low_slider(ui, Slider::new(&mut v, range).step_by(step).logarithmic(log), true) {
            self.mark_edit(id, p.name());
            self.dm.put(id, p, Value::Num(v));
        }
    }
    fn tint(&mut self, ui: &mut Ui, id: Id, p: Prop, name: &str) {
        let mut c = self.dm.get(id).map_or([0.5; 3], |i| i.color(p));
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size = vec2(26.0, 18.0);
            if ui.color_edit_button_rgb(&mut c).changed() {
                self.mark_edit(id, p.name());
                self.dm.put(id, p, Value::Color(c));
            }
            ui.add_space(3.0);
            ui.label(RichText::new(t(name)).font(font(12.5)));
        });
    }

    pub(super) fn world_tab(&mut self, ui: &mut Ui) {
        // Pás se dá posouvat do strany, popisky se proto nikdy nelámou.
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        let l = self.light();
        ui.horizontal_top(|ui| {
            group(ui, t("Obloha"), |ui| {
                let b = big(ui, Ico::Glyph("⛅", BLUE), t("Předvolby"), false);
                Popup::menu(&b).show(|ui| {
                    for (i, k) in LOOKS.iter().enumerate() {
                        if ui.button(t(k.name)).clicked() {
                            self.use_look(i);
                            ui.close();
                        }
                    }
                });
                let has = self.dm.get(l).is_some_and(|i| !i.text(Prop::SkyImage).is_empty());
                let b = big(ui, Ico::Glyph("🖼", Color32::from_rgb(0xB0, 0x4A, 0xA0)), t("Vlastní obrázek"), has);
                Popup::menu(&b).show(|ui| {
                    if ui.button(t("Vybrat obrázek…")).on_hover_text(t("PNG nebo JPG, šířka dvakrát větší než výška. Jde ho i přetáhnout do okna.")).clicked() {
                        self.world.pick = Some(choose());
                        ui.close();
                    }
                    if has {
                        if let Some(i) = self.dm.get(l) {
                            let right = LICENSES.get(i.enumv(Prop::SkyLicense) as usize).copied().unwrap_or("");
                            ui.label(RichText::new(i18n::shown(format!("© {} · {}", i.text(Prop::SkyAuthor), right))).font(font(12.5)).color(DIM));
                        }
                        if ui.button(t("Odebrat obrázek")).clicked() {
                            self.mark();
                            self.dm.put(l, Prop::SkyImage, Value::Str(String::new()));
                            ui.close();
                        }
                    }
                });
                ui.vertical(|ui| {
                    self.tint(ui, l, Prop::SkyTop, "Nahoře");
                    self.tint(ui, l, Prop::SkyHorizon, "Obzor");
                    self.tint(ui, l, Prop::FogColor, "Mlha v dálce");
                });
                ui.vertical(|ui| {
                    let c = self.number(l, Prop::Clouds);
                    self.slide(ui, l, Prop::Clouds, tr!("Mraky: {} %", (c * 100.0).round()), 0.0..=1.0, 0.05, false);
                    let e = self.number(l, Prop::FogEnd);
                    self.slide(ui, l, Prop::FogEnd, tr!("Dohled: {}", e.round()), 60.0..=5000.0, 10.0, true);
                });
            });
            group(ui, t("Den a noc"), |ui| {
                ui.vertical(|ui| {
                    let h = self.number(l, Prop::ClockTime) as f32;
                    self.slide(ui, l, Prop::ClockTime, tr!("Hodina: {}", hour(h)), 0.0..=24.0, 0.25, false);
                    let d = self.number(l, Prop::DayLength);
                    let text = if d > 0.0 { tr!("Celý den trvá {} min", ui::number(d)) } else { t("Čas stojí").into() };
                    self.slide(ui, l, Prop::DayLength, text, 0.0..=60.0, 1.0, false);
                });
                let on = self.world.run.is_some();
                if big(ui, if on { Ico::Stop } else { Ico::Play }, t("Ukázat den"), on).on_hover_text(t("Přehraje celý den v náhledu, hru to nezmění.")).clicked() {
                    self.world.run = if on { None } else { Some(self.number(l, Prop::ClockTime) as f32) };
                }
            });
            group(ui, t("Slunce a hvězdy"), |ui| {
                ui.vertical(|ui| {
                    let v = self.number(l, Prop::SunSize);
                    self.slide(ui, l, Prop::SunSize, tr!("Slunce: {}", ui::number(v)), 0.0..=6.0, 0.1, false);
                    let v = self.number(l, Prop::MoonSize);
                    self.slide(ui, l, Prop::MoonSize, tr!("Měsíc: {}", ui::number(v)), 0.0..=6.0, 0.1, false);
                });
                ui.vertical(|ui| {
                    let v = self.number(l, Prop::Stars);
                    self.slide(ui, l, Prop::Stars, tr!("Hvězdy: {}", ui::number(v)), 0.0..=4.0, 0.1, false);
                    self.tint(ui, l, Prop::SunColor, "Barva slunce");
                });
            });
            group(ui, t("Počasí"), |ui| self.weather_group(ui, l));
            group(ui, t("Gravitace"), |ui| self.gravity_group(ui));
        });
    }

    fn weather_group(&mut self, ui: &mut Ui, l: Id) {
        let kind = self.dm.get(l).map_or(0, |i| i.enumv(Prop::Weather));
        ui.vertical(|ui| {
            let mut now = kind;
            ComboBox::from_id_salt("pocasi").width(112.0).selected_text(t(WEATHER[(kind as usize).min(WEATHER.len() - 1)])).show_ui(ui, |ui| {
                for (i, n) in WEATHER.iter().enumerate() {
                    ui.selectable_value(&mut now, i as u8, t(n));
                }
            });
            if now != kind {
                self.mark();
                self.dm.put(l, Prop::Weather, Value::Enum(now));
            }
            let v = self.number(l, Prop::WeatherPower);
            ui.add_enabled_ui(kind != 0, |ui| self.slide(ui, l, Prop::WeatherPower, tr!("Síla: {} %", (v * 100.0).round()), 0.0..=1.0, 0.05, false));
        });
        ui.vertical(|ui| {
            let w = self.dm.get(l).map_or(Vec3::ZERO, |i| i.v3(Prop::Wind));
            let mut speed = w.with_y(0.0).length();
            if speed > 0.1 {
                self.world.dir = (-w.x).atan2(-w.z).to_degrees().rem_euclid(360.0);
            }
            ui.label(RichText::new(tr!("Vítr: {}", speed.round())).font(font(12.5)));
            let a = low_slider(ui, Slider::new(&mut speed, 0.0..=60.0).step_by(1.0), true);
            ui.add_enabled_ui(speed > 0.1, |ui| ui.label(RichText::new(tr!("Směr větru: {}°", self.world.dir.round())).font(font(12.5))));
            let b = low_slider(ui, Slider::new(&mut self.world.dir, 0.0..=359.0).step_by(5.0), speed > 0.1);
            if a || b {
                self.mark_edit(l, "Wind");
                let r = self.world.dir.to_radians();
                self.dm.put(l, Prop::Wind, Value::V3(vec3(-r.sin(), 0.0, -r.cos()) * speed));
            }
        });
        ui.vertical(|ui| {
            let m = self.number(l, Prop::WeatherMinutes);
            let text = if m > 0.0 { tr!("Změní se po {} min", ui::number(m)) } else { t("Samo se nemění").into() };
            self.slide(ui, l, Prop::WeatherMinutes, text, 0.0..=30.0, 1.0, false);
        });
    }

    fn gravity_group(&mut self, ui: &mut Ui) {
        let ws = self.dm.workspace();
        let now = self.number(ws, Prop::Gravity);
        let name = WORLDS.iter().find(|w| (w.1 - now).abs() < 0.2).map_or(t("Vlastní"), |w| t(w.0));
        let b = big(ui, Ico::Glyph("⬇", BLUE), name, false);
        Popup::menu(&b).show(|ui| {
            for (n, g) in WORLDS {
                if ui.selectable_label((g - now).abs() < 0.2, t(n)).clicked() {
                    self.mark();
                    self.dm.put(ws, Prop::Gravity, Value::Num(g));
                    ui.close();
                }
            }
        });
        ui.vertical(|ui| {
            let mut v = now;
            ui.label(RichText::new(t("Celý svět")).font(font(12.5)));
            let a = low_slider(ui, Slider::new(&mut v, 0.0..=600.0).step_by(1.0).clamping(egui::SliderClamping::Never), true);
            let b = ui.add_sized([70.0, 19.0], DragValue::new(&mut v).speed(1.0).range(-600.0..=1000.0).max_decimals(1)).on_hover_text(t("Země má 196, Měsíc 32. Záporná táhne vzhůru.")).changed();
            if a || b {
                self.mark_edit(ws, "Gravity");
                self.dm.put(ws, Prop::Gravity, Value::Num(v));
            }
        });
        if big(ui, Ico::Cube(Color32::from_rgb(0x8E, 0x7B, 0xE0)), t("Zóna"), false).on_hover_text(t("Místo s vlastní gravitací. Ve hře ho schováš průhledností 1.")).clicked() {
            self.tab = None;
            self.insert_part(Class::GravityZone, 0, Vec3::splat(20.0));
        }
        let zones: Vec<Id> = self.sel_parts().into_iter().filter(|i| self.dm.class(*i) == Some(Class::GravityZone)).collect();
        if let Some(z) = zones.first().copied() {
            ui.vertical(|ui| {
                let g = self.number(z, Prop::Gravity);
                self.slide(ui, z, Prop::Gravity, tr!("V zóně: {}", g.round()), -200.0..=600.0, 1.0, false);
            });
        }
    }

    pub fn use_look(&mut self, i: usize) {
        let (k, l) = (&LOOKS[i], self.light());
        self.mark();
        self.world.run = None;
        for (p, v) in [(Prop::ClockTime, k.clock), (Prop::FogEnd, k.end), (Prop::Clouds, k.clouds), (Prop::SunSize, k.sun.0), (Prop::MoonSize, k.moon), (Prop::Stars, k.stars), (Prop::Brightness, 1.0)] {
            self.dm.put(l, p, Value::Num(v));
        }
        for (p, c) in [(Prop::SkyTop, k.top), (Prop::SkyHorizon, k.hor), (Prop::FogColor, k.fog), (Prop::Ambient, k.ambient), (Prop::SunColor, k.sun.1)] {
            self.dm.put(l, p, Value::Color(rgb(c)));
        }
        self.dm.put(l, Prop::Weather, Value::Enum(k.weather));
        self.dm.put(l, Prop::SkyImage, Value::Str(String::new()));
    }

    /// Dokončí vybírání obrázku: přetažený soubor, výsledek z vlákna a okno s autorem.
    pub(super) fn sky_dialog(&mut self, ctx: &Context, store: &mut Store) {
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| p.is_file()));
        if let Some(p) = dropped.filter(|p| !self.testing() && p.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x)))) {
            let (tx, rx) = channel();
            std::thread::spawn(move || tx.send(load(p)));
            self.world.pick = Some(rx);
        }
        if let Some(rx) = &self.world.pick {
            match rx.try_recv() {
                Ok(Ok(text)) => {
                    self.world.pick = None;
                    self.world.ask = Some(SkyAsk { text, author: store.profile.name.clone(), right: 0 });
                }
                Ok(Err(e)) => {
                    self.world.pick = None;
                    store.toast(t("Obrázek nejde použít"), &e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
                Err(_) => self.world.pick = None,
            }
        }
        let Some(ask) = &mut self.world.ask else { return };
        let (mut use_it, mut end) = (false, false);
        let r = Modal::new(egui::Id::unique("obrazek-oblohy")).frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(24.0)).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(t("Obrázek oblohy")).font(font(24.0)));
            ui.add_space(4.0);
            ui::para(ui, i18n::raw("Obrázek uvidí každý, kdo tvoji hru otevře. Použij jen takový, na který máš právo."), font(13.5), DIM);
            ui.add_space(6.0);
            ui.label(t("Autor obrázku"));
            ui.add(TextEdit::singleline(&mut ask.author).char_limit(60).desired_width(f32::INFINITY));
            ui.label(t("Licence"));
            ComboBox::from_id_salt("licence").width(200.0).selected_text(t(RIGHTS[ask.right])).show_ui(ui, |ui| {
                for (i, n) in RIGHTS.iter().enumerate() {
                    ui.selectable_value(&mut ask.right, i, t(n));
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!ask.author.trim().is_empty(), |ui| use_it = button(ui, t("Použít"), Kind::Blue).clicked());
                end = button(ui, t("Zrušit"), Kind::Plain).clicked();
            });
        });
        if use_it {
            let a = self.world.ask.take().unwrap();
            let l = self.light();
            self.mark();
            self.dm.put(l, Prop::SkyImage, Value::Str(a.text));
            self.dm.put(l, Prop::SkyAuthor, Value::Str(a.author.trim().into()));
            self.dm.put(l, Prop::SkyLicense, Value::Enum(a.right as u8));
        } else if end || r.should_close() {
            self.world.ask = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_are_readable() {
        assert_eq!([0.0, 6.5, 23.999, 24.0, 14.25].map(hour), ["0:00", "6:30", "0:00", "0:00", "14:15"]);
    }

    #[test]
    fn presets_change_only_the_sky() {
        let mut s = Studio::new(crate::site::template(0, "Test"), None);
        let (l, ws) = (s.light(), s.dm.workspace());
        let g = s.number(ws, Prop::Gravity);
        s.dm.put(l, Prop::SkyImage, Value::Str("x".into()));
        for (i, k) in LOOKS.iter().enumerate() {
            s.use_look(i);
            assert!((s.number(l, Prop::ClockTime) - k.clock).abs() < 0.01, "{}", k.name);
            assert_eq!(s.dm.get(l).unwrap().enumv(Prop::Weather), k.weather);
            assert!(s.dm.get(l).unwrap().text(Prop::SkyImage).is_empty());
            assert_eq!(s.number(ws, Prop::Gravity), g);
        }
        assert_eq!(s.undo.len(), LOOKS.len(), "každá předvolba jde vrátit jedním krokem");
    }

    #[test]
    fn picture_files_are_read_or_refused() {
        let dir = std::env::temp_dir().join(format!("goxx-obloha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |n: &str, w, h| {
            let p = dir.join(n);
            image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 90])).save(&p).unwrap();
            p
        };
        for n in ["a.png", "b.jpg"] {
            let text = load(save(n, 1024, 512)).unwrap();
            assert!(crate::sky::read_pano(&text).is_ok(), "{n}");
        }
        assert!(load(save("c.png", 600, 600)).is_err(), "čtverec není panorama");
        let bad = dir.join("d.jpg");
        std::fs::write(&bad, b"tohle neni obrazek").unwrap();
        assert!(load(bad).is_err());
        assert!(load(dir.join("chybi.png")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
