//! Fichiers, dossiers, connexions et attente, tels qu'un programme NOVA les demande au système.
//!
//! `host.rs` les réalise sur un PC. Le banc invité a sa propre réalisation, en mémoire. Rien ici
//! n'arrête un programme : ce qui échoue donne sa raison, la même sous tous les systèmes.
//! `nova build` joint ce fichier au programme qu'il produit.

use std::io::{self, Read};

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
    /// Remplace le contenu, ou l'allonge. Un échec laisse intact le contenu précédent.
    fn file_write(&mut self, path: &str, content: &[u8], is_added: bool) -> Answer<()>;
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

/// Lignes d'un fichier, lues une par une. S'il ne s'ouvre pas ou ne se lit plus, une dernière
/// ligne donne la raison.
pub struct Rows {
    source: Answer<Box<dyn Read>>,
    lines: Lines,
    /// Octets d'une ligne, au plus.
    limit: usize,
    is_over: bool,
}

impl Rows {
    pub fn new(source: Answer<Box<dyn Read>>, limit: usize) -> Self {
        Rows {
            source,
            lines: Lines::default(),
            limit,
            is_over: false,
        }
    }

    /// Prochaine ligne, ou la raison pour laquelle elle est incorrecte.
    pub fn row(&mut self) -> Option<Result<&str, String>> {
        if self.is_over {
            return None;
        }
        let failure = match &mut self.source {
            Ok(source) => match self.lines.next(source, self.limit) {
                Ok(row) => {
                    return row.map(|row| match row {
                        Row::Line(line) => Ok(line),
                        refused => Err(refused.reason().to_string()),
                    });
                }
                Err(error) => reason(&error),
            },
            Err(reason) => std::mem::take(reason),
        };
        self.is_over = true;
        Some(Err(failure))
    }
}

/// Raison d'un échec du système, en peu de mots.
pub fn reason(error: &io::Error) -> String {
    use io::ErrorKind::*;
    let known = match error.kind() {
        NotFound => "introuvable",
        PermissionDenied => "accès refusé",
        AlreadyExists => "existe déjà",
        NotADirectory => "n'est pas un dossier",
        IsADirectory => "est un dossier",
        DirectoryNotEmpty => "n'est pas vide",
        StorageFull => "plus de place",
        ReadOnlyFilesystem => "en lecture seule",
        InvalidInput => "nom incorrect",
        ConnectionRefused => "connexion refusée",
        ConnectionReset | ConnectionAborted | BrokenPipe | NotConnected => "connexion coupée",
        AddrInUse => "port déjà pris",
        TimedOut | WouldBlock => "délai dépassé",
        _ => return error.to_string(),
    };
    known.to_string()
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
