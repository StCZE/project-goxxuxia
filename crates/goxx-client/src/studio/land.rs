//! Krajina z hladkého terénu: vytvoření, štětce, moře a gravitace.

use super::*;
use goxx_core::terrain::{LANDS, MATERIALS as LAND_MATERIALS, material};

/// Podle této značky se pozná stará krajina ze sloupků, kterou nový terén nahradí.
const MARK: &str = "LandGrid";
/// Gravitace pro rychlý výběr: název a hodnota v Goxxuxii (Země = 196,2).
pub const WORLDS: [(&str, f64); 6] = [("Země", 196.2), ("Měsíc", 32.4), ("Mars", 74.4), ("Jupiter", 496.0), ("Slabá", 90.0), ("Stav beztíže", 0.0)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Grow,
    Erode,
    Smooth,
    Flatten,
    Paint,
}

/// Nejvyšší pevné místo terénu ve sloupci.
fn top_of(dm: &Dm, x: f32, z: f32) -> Option<f32> {
    let mut y = 700.0;
    while y > -200.0 {
        if dm.terrain.material_at(vec3(x, y, z)).is_some() {
            return Some(dm.terrain.surface_above(vec3(x, y, z)).y);
        }
        y -= 4.0;
    }
    None
}

impl Studio {
    /// Položí novou krajinu místo dosavadního terénu. Díly postavené hráčem zůstanou.
    pub(super) fn make_land(&mut self, kind: usize) {
        let seed = (crate::profile::now() as i32).wrapping_mul(31).wrapping_add(self.undo.len() as i32) & 0xFFFF;
        self.make_land_from(kind, seed);
    }
    fn make_land_from(&mut self, kind: usize, seed: i32) {
        self.mark();
        for m in self.dm.children(self.dm.workspace()).to_vec() {
            if self.dm.find_child(m, MARK).is_some() {
                self.dm.destroy(m);
            }
        }
        self.dm.sculpt(|t| t.generate(kind, seed));
        if LANDS[kind] == "Island" || LANDS[kind] == "Archipelago" {
            self.set_sea(true, Some(0.0));
        }
        // Start vytáhnout nad povrch, aby hráč nezačínal uvnitř kopce.
        for s in self.dm.iter().filter(|i| i.class == Class::SpawnLocation).map(|i| i.id).collect::<Vec<_>>() {
            let (c, size) = self.dm.get(s).map(|i| (i.cf(), i.size())).unwrap();
            let h = size * 0.5;
            let spots = [(0.0, 0.0), (-h.x, -h.z), (h.x, -h.z), (-h.x, h.z), (h.x, h.z)];
            let ground = spots.iter().filter_map(|(x, z)| top_of(&self.dm, c.p.x + x, c.p.z + z)).fold(f32::MIN, f32::max);
            if ground > c.p.y - h.y {
                self.dm.put(s, Prop::CFrame, Value::CF(CF::new(vec3(c.p.x, ground + h.y, c.p.z), c.r)));
            }
        }
        self.sel.clear();
        // Kamera nesmí zůstat uvnitř nového kopce.
        if let Some(y) = top_of(&self.dm, self.cam.x, self.cam.z).filter(|y| self.cam.y < y + 12.0) {
            self.cam.y = y + 45.0;
            self.aim(-vec3(self.cam.x, self.cam.y * 0.6, self.cam.z));
        }
    }

    fn terrain_id(&self) -> Id {
        self.dm.service(Class::Terrain)
    }
    /// Zapnuté moře a jeho hladina.
    pub(super) fn sea(&self) -> (bool, f32) {
        self.dm.get(self.terrain_id()).map_or((false, 0.0), |t| (t.bool(Prop::WaterEnabled), t.num(Prop::WaterLevel)))
    }
    pub(super) fn set_sea(&mut self, on: bool, level: Option<f32>) {
        let t = self.terrain_id();
        self.dm.put(t, Prop::WaterEnabled, Value::Bool(on));
        if let Some(l) = level {
            self.dm.put(t, Prop::WaterLevel, Value::Num(l as f64));
        }
    }
    pub(super) fn clear_land(&mut self) {
        self.mark();
        self.dm.sculpt(|t| t.clear());
    }

    /// Jeden tah štětcem v místě `at`; `dt` drží stejnou rychlost při různém počtu snímků.
    pub(super) fn stroke(&mut self, b: Brush, at: Vec3, dt: f32) {
        let (r, m) = (self.brush_size, self.land_mat);
        let floor = self.flat_at.unwrap_or(at.y);
        self.dm.sculpt(|t| match b {
            Brush::Grow if t.material_at(at - Vec3::Y).is_none() && t.surface_above(at) == at && t.is_empty() => t.ball(at, r * 0.5, Some(m)),
            Brush::Grow => {
                let mut e = t.grow(at, r, 3.2 * dt, Some(m));
                if e.data.is_empty() {
                    // Štětec míří na holý díl: založí se nový kopeček.
                    e = t.ball(at, (r * 0.35).max(5.0), Some(m));
                }
                e
            }
            Brush::Erode => t.grow(at, r, -3.2 * dt, None),
            Brush::Smooth => t.smooth(at, r, 7.0 * dt),
            Brush::Flatten => t.flatten(vec3(at.x, floor, at.z), r, 7.0 * dt, None),
            Brush::Paint => t.paint(at, r, m),
        });
    }

    /// Obsluha štětce myší. Vrací místo pod kurzorem, kde se má kreslit kroužek.
    pub(super) fn brushing(&mut self, b: Brush, resp: &Response, v: &View, ctx: &Context, dt: f32, store: &mut Store) -> Option<Vec3> {
        let (down, pressed) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.button_pressed(PointerButton::Primary)));
        self.stroking &= down;
        if !self.stroking {
            self.flat_at = None;
        }
        let ray = v.ray(resp.hover_pos()?);
        let hit = self.phys.raycast(ray.0, ray.1, 3000.0, true, &|_| false)?.point;
        if pressed {
            if self.dm.terrain.is_empty() && b != Brush::Grow {
                store.toast(t("Zatím tu není krajina"), t("Nejdřív ji vytvoř na kartě Krajina."));
                return Some(hit);
            }
            self.mark();
            self.stroking = true;
            self.flat_at = Some(hit.y);
        }
        if self.stroking {
            self.stroke(b, hit, dt);
        }
        Some(hit)
    }

    /// Nabídka materiálů terénu s barvou podle skutečné textury.
    pub(super) fn land_materials(&mut self, ui: &mut Ui) {
        for (i, n) in LAND_MATERIALS.iter().enumerate() {
            let on = self.land_mat == i as u8;
            if ui.selectable_label(on, RichText::new(t(land_name(n))).font(font(14.0))).clicked() {
                self.land_mat = material(n).unwrap_or(0);
                // Výběr materiálu bez štětce by nic nedělal.
                self.brush.get_or_insert(Brush::Paint);
            }
        }
    }
    pub(super) fn land_color(&self) -> Color32 {
        const C: [u32; 8] = [0x5E8C33, 0x7C7E84, 0x7A5B3E, 0xD9C08D, 0xEDF2F7, 0x9CCBE0, 0x8C8B88, 0xE2551E];
        let c = C[self.land_mat as usize % 8];
        Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    }
}

/// České jméno materiálu terénu; stejné mají i díly.
pub fn land_name(n: &str) -> &'static str {
    goxx_core::dm::MATERIALS.iter().position(|m| *m == n).map_or("", |i| ribbon::SURFACES[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_is_made_shaped_and_undone() {
        let _g = i18n::test_lock("cs");
        for seed in 1..5 {
            let mut s = Studio::new(crate::site::template(0, "A"), None);
            let n = s.dm.len();
            s.make_land_from(1, seed);
            assert!(s.dm.terrain.len() > 100, "{}", s.dm.terrain.len());
            let top = |s: &Studio| top_of(&s.dm, 2.0, 2.0).unwrap();
            // Start stojí na povrchu.
            let spawn = s.dm.iter().find(|i| i.class == Class::SpawnLocation).unwrap();
            assert!(spawn.cf().p.y - spawn.size().y * 0.5 >= top(&s) - 0.01);
            let h = top(&s);
            for _ in 0..40 {
                s.stroke(Brush::Grow, vec3(2.0, top(&s), 2.0), 0.05);
            }
            assert!(top(&s) > h + 6.0, "{} {h}", top(&s));
            s.flat_at = Some(h);
            for _ in 0..20 {
                s.stroke(Brush::Flatten, vec3(2.0, h, 2.0), 0.05);
            }
            assert!((top(&s) - h).abs() < 3.0, "{} {h}", top(&s));
            s.stroke(Brush::Smooth, vec3(2.0, h, 2.0), 0.1);
            for _ in 0..12 {
                s.stroke(Brush::Erode, vec3(2.0, top(&s), 2.0), 0.05);
            }
            assert!(top(&s) < h - 3.0, "{} {h}", top(&s));
            s.land_mat = goxx_core::terrain::SAND;
            let at = vec3(2.0, top(&s) - 3.0, 2.0);
            s.stroke(Brush::Paint, at, 0.1);
            assert_eq!(s.dm.terrain.material_at(at), Some(goxx_core::terrain::SAND));
            // Krok zpět vrátí terén, moře i počet dílů, a kolize nového světa odpovídají terénu.
            s.make_land_from(3, seed);
            assert_eq!(s.sea(), (true, 0.0));
            s.step(true);
            assert_eq!(s.dm.terrain.material_at(at), Some(goxx_core::terrain::SAND));
            assert!(!s.sea().0);
            let hit = s.phys.raycast(vec3(2.0, 600.0, 2.0), Vec3::NEG_Y, 900.0, true, &|id| id != s.terrain_id()).unwrap();
            assert!((hit.point.y - top(&s)).abs() < 4.0, "{:?} {}", hit.point, top(&s));
            s.step(true);
            assert!(s.dm.terrain.is_empty());
            assert_eq!(s.dm.len(), n);
        }
    }

    #[test]
    fn brush_starts_land_on_a_bare_part() {
        let _g = i18n::test_lock("cs");
        let mut s = Studio::new(crate::site::template(0, "A"), None);
        s.stroke(Brush::Grow, Vec3::ZERO, 0.02);
        assert!(s.dm.terrain.material_at(vec3(1.0, 1.0, 1.0)).is_some());
        s.clear_land();
        assert!(s.dm.terrain.is_empty());
    }

    #[test]
    fn every_land_material_has_a_name() {
        for m in LAND_MATERIALS {
            assert!(!land_name(m).is_empty(), "{m}");
        }
    }
}
