//! Demandes qu'un programme sans droits peut faire au noyau. Le contrat est
//! `docs/SEPARATION.md`. Le noyau et l'exécuteur le partagent.

use core::fmt;
use core::str;

/// Interruption par laquelle passent les demandes. Les seize précédentes sont au matériel.
pub const VECTOR: u8 = 48;
/// Octets d'un texte, au plus.
pub const MAX_TEXT_BYTES: usize = 256;

/// Numéro de chaque service. Zéro n'en est pas un : c'est la valeur d'un registre oublié.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Service {
    /// Rendre la main.
    Yield = 1,
    /// Afficher une ligne.
    Print = 2,
    /// Finir.
    Finish = 3,
    /// S'arrêter sur une erreur.
    Fail = 4,
    /// Dire que le fichier à exécuter n'est pas un programme.
    Refuse = 5,
}

/// Raison d'un refus. Le programme la reçoit et continue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Refusal {
    UnknownService = 1,
    TooLong = 2,
    /// Une partie au moins du texte n'est pas à lui.
    NotReadable = 3,
    /// Suite d'octets sans signification, ou signe de commande.
    NotText = 4,
}

/// Registres d'un programme au moment d'une demande. Rien n'y est encore contrôlé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub service: u64,
    /// Étapes faites, d'après le programme.
    pub steps: u64,
    /// Début d'un texte, puis son nombre d'octets.
    pub address: u64,
    pub bytes: u64,
}

/// Demande comprise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Yield,
    Print(Text),
    Finish,
    Fail(Text),
    Refuse(Text),
}

impl Call {
    /// Comprend une demande. `read` rend un octet de la mémoire du programme, s'il a le droit
    /// de le lire.
    pub fn understand(self, read: impl Fn(u64) -> Option<u8>) -> Result<Request, Refusal> {
        const YIELD: u64 = Service::Yield as u64;
        const PRINT: u64 = Service::Print as u64;
        const FINISH: u64 = Service::Finish as u64;
        const FAIL: u64 = Service::Fail as u64;
        const REFUSE: u64 = Service::Refuse as u64;
        let text = || Text::copy(self.address, self.bytes, read);
        match self.service {
            YIELD => Ok(Request::Yield),
            PRINT => text().map(Request::Print),
            FINISH => Ok(Request::Finish),
            FAIL => text().map(Request::Fail),
            REFUSE => text().map(Request::Refuse),
            _ => Err(Refusal::UnknownService),
        }
    }
}

/// Texte d'un programme, copié chez le noyau puis contrôlé. Il tient sur une ligne et ne
/// contient aucun signe de commande.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Text {
    bytes: [u8; MAX_TEXT_BYTES],
    length: usize,
}

impl Text {
    fn copy(address: u64, length: u64, read: impl Fn(u64) -> Option<u8>) -> Result<Self, Refusal> {
        if length > MAX_TEXT_BYTES as u64 {
            return Err(Refusal::TooLong);
        }
        let mut text = Text {
            bytes: [0; MAX_TEXT_BYTES],
            length: length as usize,
        };
        for (offset, byte) in (0..length).zip(&mut text.bytes) {
            let address = address.checked_add(offset);
            *byte = address.and_then(&read).ok_or(Refusal::NotReadable)?;
        }
        let signs = str::from_utf8(&text.bytes[..text.length]).map_err(|_| Refusal::NotText)?;
        if signs.chars().any(char::is_control) {
            return Err(Refusal::NotText);
        }
        Ok(text)
    }

    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.bytes[..self.length]).unwrap_or_default()
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(formatter)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(formatter)
    }
}
