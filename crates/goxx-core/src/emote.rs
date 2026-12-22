//! Emoty: krátké pohyby a tance, které hráč pustí v chatu (`/e dance`) nebo z nabídky.

/// Příkaz v chatu, název v nabídce a délka v sekundách (0 = opakuje se, dokud se hráč nepohne).
pub struct Emote {
    pub cmd: &'static str,
    pub name: &'static str,
    pub len: f32,
}
const fn e(cmd: &'static str, name: &'static str, len: f32) -> Emote {
    Emote { cmd, name, len }
}

pub static EMOTES: &[Emote] = &[
    e("dance", "Tanec", 0.0),
    e("dance2", "Tanec 2", 0.0),
    e("dance3", "Tanec 3", 0.0),
    e("dance4", "Tanec 4", 0.0),
    e("wave", "Mávání", 2.6),
    e("cheer", "Jásání", 2.6),
    e("clap", "Potlesk", 2.8),
    e("laugh", "Smích", 2.4),
    e("point", "Ukazování", 2.6),
    e("bow", "Poklona", 2.2),
    e("salute", "Zasalutování", 2.2),
    e("shrug", "Pokrčení ramen", 1.8),
    e("robot", "Robotí tanec", 0.0),
    e("think", "Přemýšlení", 0.0),
    e("sit", "Sezení na zemi", 0.0),
    e("sleep", "Spánek", 0.0),
];

pub fn find(cmd: &str) -> Option<&'static Emote> {
    EMOTES.iter().find(|e| e.cmd.eq_ignore_ascii_case(cmd.trim()))
}

/// Co chce hráč příkazem v chatu udělat.
#[derive(Debug, PartialEq)]
pub enum Command<'a> {
    Play(&'static str),
    /// Emote, který neexistuje; prázdný text = hráč si jen říká o seznam.
    Unknown(&'a str),
}

/// Rozpozná `/e dance` i `/emote dance`. `slash`: chat se otevřel lomítkem, takže první lomítko může chybět.
pub fn command(text: &str, slash: bool) -> Option<Command<'_>> {
    let t = text.trim();
    let rest = match t.strip_prefix('/') {
        Some(r) => r,
        None if slash => t,
        None => return None,
    };
    let (word, name) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if !word.eq_ignore_ascii_case("e") && !word.eq_ignore_ascii_case("emote") {
        return None;
    }
    let name = name.trim();
    Some(find(name).map_or(Command::Unknown(name), |e| Command::Play(e.cmd)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_commands_are_recognised() {
        assert_eq!(command("/e dance", false), Some(Command::Play("dance")));
        assert_eq!(command(" /E  Dance2 ", false), Some(Command::Play("dance2")));
        assert_eq!(command("/emote wave", false), Some(Command::Play("wave")));
        assert_eq!(command("e dance", true), Some(Command::Play("dance")));
        assert_eq!(command("e dance", false), None);
        assert_eq!(command("/e", false), Some(Command::Unknown("")));
        assert_eq!(command("/e nic", false), Some(Command::Unknown("nic")));
        assert_eq!(command("ahoj", true), None);
        assert_eq!(command("/ahoj", false), None);
        assert!(EMOTES.iter().all(|e| std::ptr::eq(find(e.cmd).unwrap(), e)));
    }
}
