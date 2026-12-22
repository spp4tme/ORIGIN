//! Commandes du terminal.

use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Clear,
    Version,
    Memory,
    Uptime,
    Reboot,
    Shutdown,
}

/// Nom et rôle de chaque commande, dans l'ordre où `help` les montre.
pub const COMMANDS: [(Command, &str, &str); 7] = [
    (Command::Help, "help", "montre cette liste"),
    (Command::Clear, "clear", "vide l'écran"),
    (
        Command::Version,
        "version",
        "versions du système et de NOVA",
    ),
    (
        Command::Memory,
        "memory",
        "mémoire libre et mémoire occupée",
    ),
    (
        Command::Uptime,
        "uptime",
        "temps écoulé depuis le démarrage",
    ),
    (Command::Reboot, "reboot", "redémarre la machine"),
    (Command::Shutdown, "shutdown", "éteint la machine"),
];

/// Mot tapé par l'utilisateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word<'a>(&'a [char]);

/// Pourquoi une ligne n'est pas une commande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal<'a> {
    Unknown(Word<'a>),
    /// Mot de trop après une commande qui se suffit.
    Extra(&'static str, Word<'a>),
}

/// Comprend une ligne. Une ligne blanche ne demande rien. Les majuscules ne comptent pas.
pub fn parse(line: &[char]) -> Result<Option<Command>, Refusal<'_>> {
    let mut words = line
        .split(|&sign| sign == ' ')
        .filter(|word| !word.is_empty())
        .map(Word);
    let Some(first) = words.next() else {
        return Ok(None);
    };
    let known = COMMANDS.iter().find(|(_, name, _)| first.is(name));
    let &(command, name, _) = known.ok_or(Refusal::Unknown(first))?;
    match words.next() {
        Some(extra) => Err(Refusal::Extra(name, extra)),
        None => Ok(Some(command)),
    }
}

impl Word<'_> {
    fn is(self, name: &str) -> bool {
        let signs = self.0.iter().map(char::to_ascii_lowercase);
        signs.eq(name.chars())
    }
}

impl fmt::Display for Word<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|&sign| fmt::Write::write_char(formatter, sign))
    }
}

impl fmt::Display for Refusal<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unknown(word) => write!(formatter, "Commande inconnue : « {word} »."),
            Refusal::Extra(name, word) => {
                write!(formatter, "« {word} » est de trop : {name} se tape seul.")
            }
        }
    }
}
