//! Commandes du terminal.

use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Help,
    Clear,
    Programs,
    /// Exécuter le programme de ce nom.
    Run(Word<'a>),
    Version,
    Memory,
    Uptime,
    Reboot,
    Shutdown,
}

/// Usage et rôle de chaque commande, dans l'ordre où `help` les montre.
pub const HELP: [(&str, &str); 9] = [
    ("help", "montre cette liste"),
    ("clear", "vide l'écran"),
    ("programs", "programmes NOVA de l'image"),
    ("run nom", "exécute un programme, Ctrl+C l'interrompt"),
    ("version", "versions du système et de NOVA"),
    ("memory", "mémoire libre et mémoire occupée"),
    ("uptime", "temps écoulé depuis le démarrage"),
    ("reboot", "redémarre la machine"),
    ("shutdown", "éteint la machine"),
];

/// Commandes qui se tapent seules.
const ALONE: [(&str, Command); 8] = [
    ("help", Command::Help),
    ("clear", Command::Clear),
    ("programs", Command::Programs),
    ("version", Command::Version),
    ("memory", Command::Memory),
    ("uptime", Command::Uptime),
    ("reboot", Command::Reboot),
    ("shutdown", Command::Shutdown),
];

/// Mot tapé par l'utilisateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word<'a>(pub &'a [char]);

/// Pourquoi une ligne n'est pas une commande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal<'a> {
    Unknown(Word<'a>),
    /// Mot de trop.
    Extra(Word<'a>),
    /// `run` sans nom de programme.
    NoProgram,
}

/// Comprend une ligne. Une ligne blanche ne demande rien.
pub fn parse(line: &[char]) -> Result<Option<Command<'_>>, Refusal<'_>> {
    let mut words = line
        .split(|&sign| sign == ' ')
        .filter(|word| !word.is_empty())
        .map(Word);
    let Some(name) = words.next() else {
        return Ok(None);
    };
    let command = if name.is("run".chars()) {
        Command::Run(words.next().ok_or(Refusal::NoProgram)?)
    } else {
        let known = ALONE.iter().find(|(known, _)| name.is(known.chars()));
        known.ok_or(Refusal::Unknown(name))?.1
    };
    match words.next() {
        Some(extra) => Err(Refusal::Extra(extra)),
        None => Ok(Some(command)),
    }
}

impl Word<'_> {
    /// Compare à un nom. Les majuscules sans accent ne comptent pas.
    pub fn is(self, name: impl Iterator<Item = char>) -> bool {
        let signs = self.0.iter().map(char::to_ascii_lowercase);
        signs.eq(name.map(|sign| sign.to_ascii_lowercase()))
    }
}

impl fmt::Display for Word<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|&sign| fmt::Write::write_char(formatter, sign))
    }
}

impl Refusal<'_> {
    /// Ce que l'utilisateur peut taper pour s'en sortir.
    pub fn advice(self) -> &'static str {
        match self {
            Refusal::Unknown(_) | Refusal::Extra(_) => "Tapez help pour voir les commandes.",
            Refusal::NoProgram => "Tapez programs pour voir les programmes.",
        }
    }
}

impl fmt::Display for Refusal<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unknown(word) => write!(formatter, "Commande inconnue : « {word} »."),
            Refusal::Extra(word) => write!(formatter, "« {word} » est de trop."),
            Refusal::NoProgram => formatter.write_str("run attend le nom d'un programme."),
        }
    }
}
