//! Vestavěná místa. Zdrojové popisy jsou v `places/src/*.lua`, sestavené soubory v `places/*.goxx`.

use crate::dm::Dm;

pub struct Builtin {
    pub id: &'static str,
    json: &'static str,
}
impl Builtin {
    pub fn dm(&self) -> Dm {
        Dm::from_json(self.json).expect("vestavěné místo je platné (hlídá test)")
    }
}

pub fn builtin() -> &'static [Builtin] {
    const ALL: &[Builtin] = &[
        Builtin { id: "namesti", json: include_str!("../../../places/namesti.goxx") },
        Builtin { id: "ostrovy", json: include_str!("../../../places/ostrovy.goxx") },
        Builtin { id: "veze", json: include_str!("../../../places/veze.goxx") },
        Builtin { id: "tovarna", json: include_str!("../../../places/tovarna.goxx") },
        Builtin { id: "katastrofy", json: include_str!("../../../places/katastrofy.goxx") },
        Builtin { id: "pizzerie", json: include_str!("../../../places/pizzerie.goxx") },
        Builtin { id: "zombici", json: include_str!("../../../places/zombici.goxx") },
    ];
    ALL
}
