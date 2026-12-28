//! Fichiers, dossiers, connexions et attente, tels qu'un programme NOVA les demande au système.
//!
//! `host.rs` les réalise sur un PC. Le banc invité a sa propre réalisation, en mémoire. Rien ici
//! n'arrête un programme : ce qui échoue donne sa raison, la même sous tous les systèmes.
//! `nova build` joint ce fichier au programme qu'il produit.

use std::io::Read;

pub use super::runtime::reason;
use super::runtime::{Lines, Row};

/// Résultat, ou raison de l'échec.
pub type Answer<T> = Result<T, String>;

/// Ce qui arrive sur le réseau local. Le nombre est celui de la connexion.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Event {
    /// Rien pendant le délai.
    #[default]
    Quiet,
    Opened(i64),
    Received(i64, Vec<u8>),
    /// Avec la raison, vide si l'autre côté a fini normalement.
    Closed(i64, String),
}

/// Ce que devient un fichier qui existe déjà quand un programme l'écrit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Son contenu est remplacé d'un coup : un échec laisse intact le précédent.
    Replace,
    /// Il s'allonge.
    Append,
    /// Il reste tel quel, et l'écriture échoue.
    Create,
}

impl Mode {
    /// Les modules du langage donnent 0, 1 ou 2.
    pub fn of(rank: i64) -> Self {
        match rank {
            0 => Mode::Replace,
            1 => Mode::Append,
            _ => Mode::Create,
        }
    }
}

/// Octets qu'un programme peut confier à l'envoi en une fois.
pub const MAX_SENT: usize = 16 << 20;
/// Octets qui peuvent attendre qu'une connexion les accepte.
pub const MAX_PENDING: usize = 1 << 20;

pub trait Services {
    /// 0 si rien ne porte ce nom, 1 pour un fichier, 2 pour un dossier, 3 pour le reste.
    fn file_kind(&mut self, path: &str) -> i64;
    fn file_size(&mut self, path: &str) -> Answer<i64>;
    /// Contenu entier, refusé au-delà de `limit` octets.
    fn file_read(&mut self, path: &str, limit: usize) -> Answer<Vec<u8>>;
    fn file_open(&mut self, path: &str) -> Answer<Box<dyn Read>>;
    fn file_write(&mut self, path: &str, content: &[u8], mode: Mode) -> Answer<()>;
    /// Vrai si ces deux chemins mènent au même fichier.
    fn file_same(&mut self, path: &str, other: &str) -> bool;
    /// Ne remplace jamais une destination qui existe.
    fn file_move(&mut self, path: &str, target: &str) -> Answer<()>;
    /// Efface un fichier, ou un dossier vide.
    fn file_remove(&mut self, path: &str) -> Answer<()>;
    /// Noms triés, refusés au-delà de `limit`.
    fn folder_list(&mut self, path: &str, limit: usize) -> Answer<Vec<String>>;
    /// Vrai si le dossier manquait.
    fn folder_create(&mut self, path: &str) -> Answer<bool>;
    fn folder_temporary(&mut self, prefix: &str) -> Answer<String>;

    /// Port choisi. 0 en demande un libre.
    fn net_listen(&mut self, port: i64) -> Answer<i64>;
    fn net_stop(&mut self);
    fn net_connect(&mut self, port: i64, milliseconds: i64) -> Answer<i64>;
    fn net_send(&mut self, client: i64, content: &[u8]) -> Answer<()>;
    fn net_close(&mut self, client: i64);
    fn net_next(&mut self, milliseconds: i64) -> Event;

    fn sleep(&mut self, milliseconds: i64);
    /// Laisse finir les envois en cours, avant la fin du programme.
    fn finish(&mut self);
}

/// Lignes d'un fichier, lues une par une.
pub struct Rows {
    source: Answer<Box<dyn Read>>,
    lines: Lines,
    /// Octets d'une ligne, au plus.
    limit: usize,
}

impl Rows {
    pub fn new(source: Answer<Box<dyn Read>>, limit: usize) -> Self {
        Rows {
            source,
            lines: Lines::default(),
            limit,
        }
    }

    pub fn row(&mut self) -> Option<Row<'_>> {
        match &mut self.source {
            Ok(source) => self.lines.row(source, self.limit),
            // Un fichier qui ne s'ouvre pas le dit une fois.
            Err(reason) if reason.is_empty() => None,
            Err(reason) => Some(Row::Unreadable(std::mem::take(reason))),
        }
    }
}

/// Refus au-delà d'une limite. `what` est au singulier, comme « octet ».
pub fn too_many(limit: usize, what: &str) -> String {
    let mark = if limit > 1 { "s" } else { "" };
    format!("plus de {limit} {what}{mark}")
}

/// Numéro de port, si c'en est un.
pub fn port_of(port: i64) -> Answer<u16> {
    u16::try_from(port).map_err(|_| format!("{port} n'est pas un port, entre 0 et 65535 attendu"))
}

/// Vrai si ce début convient au nom d'un dossier, sous tous les systèmes.
pub fn is_plain_name(name: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    !name.is_empty() && name.len() <= 64 && name.chars().all(is_plain)
}

/// Refus d'un envoi, s'il ne peut pas être accepté.
pub fn check_sent(length: usize, pending: usize) -> Answer<()> {
    if length > MAX_SENT {
        return Err(format!("plus de {MAX_SENT} octets en une fois"));
    }
    if pending > 0 && pending.saturating_add(length) > MAX_PENDING {
        return Err(format!(
            "l'autre côté ne lit plus, {pending} octets attendent"
        ));
    }
    Ok(())
}
