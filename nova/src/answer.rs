//! Réponse de `nova call` et son écriture en JSON, fixée par `docs/APPEL.md`.

use std::fmt::{Display, Write};

use nova::Value;
use nova::diagnostic::Position;

use crate::exit;

/// La valeur rendue et les étapes faites, ou ce qui l'a empêché.
pub type Answer = Result<(Value, u64), Box<Fault>>;

pub struct Fault {
    /// Code de retour de la commande.
    pub exit: u8,
    /// Étapes faites avant l'échec.
    pub steps: u64,
    pub code: Option<&'static str>,
    /// Module en faute, si ce n'est pas le fichier donné.
    pub module: Option<String>,
    pub position: Option<Position>,
    pub message: String,
    pub help: Option<String>,
    /// Tout ce qui précède, tel qu'on l'écrit pour un humain.
    pub text: String,
}

/// Un objet sur une seule ligne, toujours avec les mêmes clés.
pub fn to_json(answer: &Answer) -> String {
    let (verdict, kind, value, steps, error) = match answer {
        Ok((value, steps)) => {
            let written = match value {
                Value::Text(text) => quoted(text),
                _ => value.to_string(),
            };
            ("ok", quoted(value.type_name()), written, steps, null())
        }
        Err(fault) => {
            let verdict = match fault.exit {
                exit::REFUSED => "refused",
                exit::INPUT_OUTPUT => "unreadable",
                exit::RUNTIME => "failed",
                _ => "misused",
            };
            (verdict, null(), null(), &fault.steps, error(fault))
        }
    };
    format!(
        "{{\"version\":1,\"verdict\":\"{verdict}\",\"type\":{kind},\"value\":{value},\
         \"steps\":{steps},\"error\":{error}}}\n"
    )
}

fn error(fault: &Fault) -> String {
    format!(
        "{{\"code\":{},\"file\":{},\"line\":{},\"column\":{},\"message\":{},\"help\":{}}}",
        fault.code.map_or_else(null, quoted),
        fault.module.as_deref().map_or_else(null, quoted),
        or_null(fault.position.map(|position| position.line)),
        or_null(fault.position.map(|position| position.column)),
        quoted(&fault.message),
        fault.help.as_deref().map_or_else(null, quoted),
    )
}

fn or_null(value: Option<impl Display>) -> String {
    value.map_or_else(null, |value| value.to_string())
}

fn null() -> String {
    "null".to_string()
}

/// Chaîne JSON en ASCII pur, lisible quel que soit l'encodage du terminal.
fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            ' '..='~' => quoted.push(c),
            _ => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(quoted, "\\u{unit:04x}"); // jamais refusé en mémoire
                }
            }
        }
    }
    quoted.push('"');
    quoted
}
