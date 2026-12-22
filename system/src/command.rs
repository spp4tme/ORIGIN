//! Commandes du terminal.

use core::fmt;

use crate::tasks::TaskId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Help,
    Clear,
    Programs,
    /// Exécuter le programme de ce nom, et attendre sa fin.
    Run(Word<'a>),
    /// Lancer le programme de ce nom, sans attendre.
    Start(Word<'a>),
    /// Montrer les programmes lancés sans attendre.
    Jobs,
    /// Arrêter l'un d'eux.
    Stop(TaskId),
    Version,
    Memory,
    Uptime,
    Reboot,
    Shutdown,
}

/// Usage et rôle de chaque commande, dans l'ordre où `help` les montre. Une tâche est un
/// programme lancé avec `start`.
pub const HELP: [(&str, &str); 12] = [
    ("help", "montre cette liste"),
    ("clear", "vide l'écran"),
    ("programs", "programmes NOVA de l'image"),
    ("run nom", "exécute un programme, Ctrl+C l'interrompt"),
    (
        "start nom",
        "lance une tâche : un programme en arrière-plan",
    ),
    ("jobs", "tâches en cours, avec leur numéro"),
    ("stop numéro", "arrête une tâche"),
    ("version", "versions du système et de NOVA"),
    ("memory", "mémoire libre et mémoire occupée"),
    ("uptime", "temps écoulé depuis le démarrage"),
    ("reboot", "redémarre la machine"),
    ("shutdown", "éteint la machine"),
];

/// Commandes qui se tapent seules.
const ALONE: [(&str, Command); 9] = [
    ("help", Command::Help),
    ("clear", Command::Clear),
    ("programs", Command::Programs),
    ("jobs", Command::Jobs),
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
    /// Cette commande attend un nom de programme.
    NoProgram(&'static str),
    /// `stop` sans numéro de tâche.
    NoTask,
    /// Ce n'est pas un nombre.
    NotANumber(Word<'a>),
    /// Zéro, ou un nombre négatif.
    TooSmall(Word<'a>),
    TooLarge(Word<'a>),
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
        Command::Run(words.next().ok_or(Refusal::NoProgram("run"))?)
    } else if name.is("start".chars()) {
        Command::Start(words.next().ok_or(Refusal::NoProgram("start"))?)
    } else if name.is("stop".chars()) {
        Command::Stop(words.next().ok_or(Refusal::NoTask)?.task()?)
    } else {
        let known = ALONE.iter().find(|(known, _)| name.is(known.chars()));
        known.ok_or(Refusal::Unknown(name))?.1
    };
    match words.next() {
        Some(extra) => Err(Refusal::Extra(extra)),
        None => Ok(Some(command)),
    }
}

impl<'a> Word<'a> {
    /// Compare à un nom. Les majuscules sans accent ne comptent pas.
    pub fn is(self, name: impl Iterator<Item = char>) -> bool {
        let signs = self.0.iter().map(char::to_ascii_lowercase);
        signs.eq(name.map(|sign| sign.to_ascii_lowercase()))
    }

    /// Lit un numéro de tâche. Il a pu servir ou non : seule la table des tâches le sait.
    fn task(self) -> Result<TaskId, Refusal<'a>> {
        let (digits, negative) = match self.0 {
            ['-', digits @ ..] => (digits, true),
            digits => (digits, false),
        };
        let mut number = Some(0_u32);
        for sign in digits {
            let digit = sign.to_digit(10).ok_or(Refusal::NotANumber(self))?;
            number = number.and_then(|number| number.checked_mul(10)?.checked_add(digit));
        }
        match number {
            _ if digits.is_empty() => Err(Refusal::NotANumber(self)),
            _ if negative => Err(Refusal::TooSmall(self)),
            None => Err(Refusal::TooLarge(self)),
            Some(number) => TaskId::new(number).ok_or(Refusal::TooSmall(self)),
        }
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
            Refusal::NoProgram(_) => "Tapez programs pour voir les programmes.",
            Refusal::NoTask
            | Refusal::NotANumber(_)
            | Refusal::TooSmall(_)
            | Refusal::TooLarge(_) => "Tapez jobs pour voir les tâches.",
        }
    }
}

impl fmt::Display for Refusal<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unknown(word) => write!(formatter, "Commande inconnue : « {word} »."),
            Refusal::Extra(word) => write!(formatter, "« {word} » est de trop."),
            Refusal::NoProgram(name) => write!(formatter, "{name} attend le nom d'un programme."),
            Refusal::NoTask => formatter.write_str("stop attend le numéro d'une tâche."),
            Refusal::NotANumber(word) => {
                write!(formatter, "« {word} » n'est pas un numéro de tâche.")
            }
            Refusal::TooSmall(word) => {
                write!(
                    formatter,
                    "« {word} » : les numéros de tâche commencent à 1."
                )
            }
            Refusal::TooLarge(word) => {
                write!(
                    formatter,
                    "« {word} » est trop grand pour un numéro de tâche."
                )
            }
        }
    }
}
