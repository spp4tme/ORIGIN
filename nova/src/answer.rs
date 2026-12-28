//! Réponses de `nova call` et de `nova check`, et leur écriture en JSON, fixée par
//! `docs/APPEL.md` et `docs/VERIFIER.md`.

use std::fmt::{Display, Write};

use crate::call::Value;
use crate::command::exit;
use crate::diagnostic::Position;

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
    /// Premier caractère en faute, puis celui qui suit le dernier.
    pub place: Option<(Position, Position)>,
    pub message: String,
    pub help: Option<String>,
    /// Tout ce qui précède, tel qu'on l'écrit pour un humain.
    pub text: String,
}

/// Réponse de `nova check` : les modules lus, puis les erreurs s'il y en a.
pub fn check_to_json(modules: &[String], faults: &[Box<Fault>]) -> String {
    let modules: Vec<String> = modules.iter().map(|path| quoted(path)).collect();
    let errors: Vec<String> = faults.iter().map(|fault| error(fault)).collect();
    format!(
        "{{\"version\":1,\"verdict\":\"{}\",\"modules\":[{}],\"diagnostics\":[{}]}}\n",
        faults.first().map_or("ok", |fault| verdict(fault)),
        modules.join(","),
        errors.join(","),
    )
}

/// Réponse de `nova call` : un objet sur une seule ligne, toujours avec les mêmes clés.
pub fn call_to_json(answer: &Answer) -> String {
    let (verdict, kind, value, steps, error) = match answer {
        Ok((value, steps)) => {
            let written = match value {
                Value::Text(text) => quoted(text),
                _ => value.to_string(),
            };
            ("ok", quoted(value.type_name()), written, steps, null())
        }
        Err(fault) => (verdict(fault), null(), null(), &fault.steps, error(fault)),
    };
    format!(
        "{{\"version\":1,\"verdict\":\"{verdict}\",\"type\":{kind},\"value\":{value},\
         \"steps\":{steps},\"error\":{error}}}\n"
    )
}

fn verdict(fault: &Fault) -> &'static str {
    match fault.exit {
        exit::REFUSED => "refused",
        exit::INPUT_OUTPUT => "unreadable",
        exit::RUNTIME => "failed",
        _ => "misused",
    }
}

fn error(fault: &Fault) -> String {
    let (start, end) = fault.place.unzip();
    format!(
        "{{\"code\":{},\"file\":{},\"line\":{},\"column\":{},\"end_line\":{},\
         \"end_column\":{},\"message\":{},\"help\":{}}}",
        fault.code.map_or_else(null, quoted),
        fault.module.as_deref().map_or_else(null, quoted),
        or_null(start.map(|place| place.line)),
        or_null(start.map(|place| place.column)),
        or_null(end.map(|place| place.line)),
        or_null(end.map(|place| place.column)),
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
