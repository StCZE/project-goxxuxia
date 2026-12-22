//! Výběr grafického rozhraní a pojistka pro případ, že se s ním program nespustí.

use crate::i18n;
use crate::profile::{Profile, root};
use eframe::{egui_wgpu, wgpu};
use std::path::PathBuf;

/// Kód v nastavení a název v nabídce. Prázdný kód nechá vybrat program.
pub const LIST: [(&str, &str); 4] = [("", "Automaticky"), ("dx12", "DirectX 12"), ("vulkan", "Vulkan"), ("gl", "OpenGL")];

/// Tudy si program při novém pokusu o start předá, s čím to má zkusit.
const FORCE: &str = "GOXX_GRAFIKA";

#[derive(Clone)]
pub struct Pick {
    code: String,
    forced: bool,
    /// Minulý start s vybranou grafikou nedoběhl.
    lost: bool,
}

fn mark() -> PathBuf {
    root().join("grafika.zkouska")
}

impl Pick {
    pub fn new(p: &mut Profile) -> Pick {
        if let Ok(code) = std::env::var(FORCE) {
            return Pick { code, forced: true, lost: true };
        }
        let lost = mark().exists();
        if lost {
            let _ = std::fs::remove_file(mark());
            p.settings.gfx.clear();
            p.save();
        }
        let code = p.settings.gfx.clone();
        if !code.is_empty() {
            let _ = std::fs::write(mark(), &code);
        }
        Pick { code, forced: false, lost }
    }

    pub fn setup(&self) -> egui_wgpu::WgpuSetup {
        let mut s = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
        let one = match self.code.as_str() {
            "dx12" => wgpu::Backends::DX12,
            "vulkan" => wgpu::Backends::VULKAN,
            "gl" => wgpu::Backends::GL,
            _ => s.instance_descriptor.backends,
        };
        if std::env::var_os("WGPU_BACKEND").is_none() {
            s.instance_descriptor.backends = one;
        }
        s.into()
    }

    /// Okno už kreslí, grafika tedy funguje. Vrací true, když se místo vybrané použila jiná.
    pub fn works(&self, p: &mut Profile) -> bool {
        let _ = std::fs::remove_file(mark());
        if self.forced {
            p.settings.gfx = if self.code == "gl" { "gl".into() } else { String::new() };
            p.save();
        }
        self.lost
    }

    /// Start selhal: zkusí to znovu jinak. Pořadí je vybraná grafika, automaticky, OpenGL.
    pub fn failed(&self, why: &str) {
        let _ = std::fs::remove_file(mark());
        let next = match (self.forced, self.code.as_str()) {
            (false, "") | (true, "auto") => "gl",
            (false, _) => "auto",
            _ => return complain(why),
        };
        let run = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args().skip(1)).env(FORCE, next).spawn());
        if run.is_err() {
            complain(why);
        }
    }
}

fn complain(why: &str) {
    let text = format!("{}\n\n{why}", i18n::raw("Program se nepodařilo spustit. Potřebuje grafiku s podporou DirectX 12, Vulkan nebo OpenGL 3.3."));
    eprintln!("{text}");
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        // SAFETY: obyčejné okno s textem, řetězce žijí po celou dobu volání.
        unsafe { MessageBoxW(None, &windows::core::HSTRING::from(text), windows::core::w!("Project Goxxuxia"), MB_OK | MB_ICONERROR) };
    }
}

pub fn index(code: &str) -> usize {
    LIST.iter().position(|l| l.0 == code).unwrap_or(0)
}

/// Rozhraní a karta, na kterých hra právě běží.
pub fn running(a: &wgpu::Adapter) -> String {
    let i = a.get_info();
    let api = match i.backend {
        wgpu::Backend::Dx12 => "DirectX 12",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Gl => "OpenGL",
        _ => "?",
    };
    format!("{api} · {}", i.name.split('/').next().unwrap_or_default())
}
