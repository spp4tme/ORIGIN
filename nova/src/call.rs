//! Appel d'une fonction avec des valeurs venues du PC. Le contrat est `docs/APPEL.md`.
//!
//! Une valeur ne passe jamais par le texte d'un programme : elle prend directement la place
//! du paramètre.

use std::fmt;

use crate::ast::{Function, Program, Type};
use crate::diagnostic::{Code, Diagnostic, is_misleading};
use crate::interpreter;

/// Valeur donnée à une fonction, ou rendue par elle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Integer(i64),
    Boolean(bool),
}

/// Demande refusée. C'est elle qui est en faute, pas le source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: Code,
    pub message: String,
    pub help: Option<String>,
}

/// Ce que donne un appel accepté.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub result: Result<Value, Diagnostic>,
    pub steps: u64,
}

/// Fonction d'un programme, qui attend ses valeurs.
#[derive(Clone, Copy, Debug)]
pub struct Callable<'p> {
    functions: &'p [Function],
    function: &'p Function,
}

/// Au-delà, une valeur mal écrite n'est montrée qu'en partie.
const MAX_SHOWN_CHARS: usize = 40;

impl Value {
    /// Lit une valeur tapée dans un terminal.
    pub fn parse(text: &str) -> Result<Value, Refusal> {
        match text {
            "true" => return Ok(Value::Boolean(true)),
            "false" => return Ok(Value::Boolean(false)),
            _ => {}
        }
        let digits = text.strip_prefix('-').unwrap_or(text);
        let has_only_digits = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        if !has_only_digits || (digits.starts_with('0') && digits != "0") {
            let message = format!("« {} » n'est pas une valeur", shown(text));
            let help = "écrivez un entier comme 42 ou -7, true ou false";
            return Err(refuse(Code::MalformedValue, message, help));
        }
        text.parse().map(Value::Integer).map_err(|_| {
            let message = format!("« {} » dépasse 64 bits", shown(text));
            let help = format!("les entiers vont de {} à {}", i64::MIN, i64::MAX);
            refuse(Code::ValueOutOfRange, message, help)
        })
    }

    /// Mot qui désigne son type dans une signature.
    pub const fn type_name(self) -> &'static str {
        self.kind().word()
    }

    const fn kind(self) -> Type {
        match self {
            Value::Integer(_) => Type::Integer,
            Value::Boolean(_) => Type::Boolean,
        }
    }
}

/// Même écriture que `print`.
impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Integer(value) => value.fmt(formatter),
            Value::Boolean(value) => value.fmt(formatter),
        }
    }
}

impl Program {
    /// Refuse un programme qui a des instructions hors de ses fonctions : un appel ne les
    /// exécuterait pas.
    pub fn check_definitions_only(&self) -> Result<(), Diagnostic> {
        let Some(position) = self.start else {
            return Ok(());
        };
        let message = "instruction hors d'une fonction, un appel ne l'exécuterait pas";
        let error = Diagnostic::new(Code::StatementOutsideFunctions, position, 1, message);
        Err(error.with_help("pour tout exécuter, employez nova run"))
    }

    pub fn function(&self, name: &str) -> Result<Callable<'_>, Refusal> {
        let named = |function: &&Function| function.name.text == name;
        if let Some(function) = self.functions.iter().find(named) {
            return Ok(Callable {
                functions: &self.functions,
                function,
            });
        }
        let message = format!("aucune fonction « {} » dans ce fichier", shown(name));
        let known: Vec<_> = self.functions.iter().map(|one| &*one.name.text).collect();
        let help = match known.as_slice() {
            [] => "il n'en contient aucune, elles commencent par fn".to_string(),
            [only] => format!("il contient seulement {only}"),
            [first @ .., last] if known.len() <= 12 => {
                format!("il contient {} et {last}", first.join(", "))
            }
            _ => format!("il en contient {}", known.len()),
        };
        Err(refuse(Code::UnknownFunction, message, help))
    }
}

impl Callable<'_> {
    /// Calcule la fonction avec ces valeurs, en `budget` étapes au plus.
    pub fn call(&self, values: &[Value], budget: u64) -> Result<Outcome, Refusal> {
        let Function {
            name, parameters, ..
        } = self.function;
        let (expected, found) = (parameters.len(), values.len());
        if found != expected {
            let plural = if expected > 1 { "s" } else { "" };
            let message = format!(
                "« {} » attend {expected} valeur{plural}, pas {found}",
                name.text
            );
            return Err(refuse(Code::WrongValueCount, message, self.signature()));
        }
        for (parameter, value) in parameters.iter().zip(values) {
            let (expected, found) = (parameter.kind, value.kind());
            if found != expected {
                let message = format!("« {} » est {expected}, pas {found}", parameter.name.text);
                return Err(refuse(Code::WrongValueType, message, self.signature()));
            }
        }
        let values = values.iter().map(|value| match *value {
            Value::Integer(value) => value,
            Value::Boolean(value) => i64::from(value),
        });
        let (result, steps) =
            interpreter::call(self.functions, self.function, values.collect(), budget);
        let result = result.map(|value| match self.function.result {
            Type::Integer => Value::Integer(value),
            Type::Boolean => Value::Boolean(value != 0),
        });
        Ok(Outcome { result, steps })
    }

    /// La première ligne de sa définition, comme `duree(postes: int) -> int`.
    fn signature(&self) -> String {
        let parameters = self.function.parameters.iter();
        let parameters: Vec<_> = parameters
            .map(|one| format!("{}: {}", one.name.text, one.kind.word()))
            .collect();
        format!(
            "{}({}) -> {}",
            self.function.name.text,
            parameters.join(", "),
            self.function.result.word()
        )
    }
}

fn refuse(code: Code, message: String, help: impl Into<String>) -> Refusal {
    Refusal {
        code,
        message,
        help: Some(help.into()),
    }
}

/// Texte reçu, raccourci et sans les caractères qui pourraient dérégler un terminal.
fn shown(text: &str) -> String {
    let mut characters = text.chars();
    let mut shown: String = characters
        .by_ref()
        .take(MAX_SHOWN_CHARS)
        .map(|c| if is_misleading(c) { '·' } else { c })
        .collect();
    if characters.next().is_some() {
        shown.push('…');
    }
    shown
}
