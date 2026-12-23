//! Appel d'une fonction avec des valeurs venues du PC. Le contrat est `docs/APPEL.md`.
//!
//! Une valeur ne passe jamais par le texte d'un programme : elle prend directement la place
//! du paramètre.

use std::ffi::OsStr;
use std::fmt;

use nova_vm::format::MAX_TEXT_BYTES;
use nova_vm::{is_allowed_in_text, is_misleading};

use crate::ast::{Function, Program, Simple, Type};
use crate::checker::MAX_VARIABLES;
use crate::diagnostic::{Code, Diagnostic};
use crate::interpreter;
use crate::lexer::read_text;

/// Valeur donnée à une fonction, ou rendue par elle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Integer(i64),
    Boolean(bool),
    Text(String),
    /// Une fonction en reçoit, mais n'en rend jamais.
    Array(Vec<Value>),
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
    program: &'p Program,
    function: &'p Function,
}

/// Appel accepté : ces valeurs conviennent à cette fonction.
#[derive(Clone, Copy, Debug)]
pub struct Call<'p> {
    program: &'p Program,
    function: &'p Function,
    values: &'p [Value],
}

/// Au-delà, une valeur mal écrite n'est montrée qu'en partie.
const MAX_SHOWN_CHARS: usize = 40;

impl Value {
    /// Lit une valeur tapée dans un terminal. Son type attendu dit comment la lire, sans qu'elle
    /// soit forcément du bon type.
    fn read(text: &str, expected: Option<Type>) -> Result<Value, Refusal> {
        match expected {
            Some(Type::TEXT) => Value::read_text(text),
            Some(Type::Array(cells)) if text.starts_with('[') => Value::read_array(text, cells),
            _ => Value::read_simple(text),
        }
    }

    /// Un entier ou un booléen.
    fn read_simple(text: &str) -> Result<Value, Refusal> {
        match text {
            "true" => return Ok(Value::Boolean(true)),
            "false" => return Ok(Value::Boolean(false)),
            _ => {}
        }
        let digits = text.strip_prefix('-').unwrap_or(text);
        let has_only_digits = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        if !has_only_digits || (digits.starts_with('0') && digits != "0") {
            return Err(malformed(
                text,
                "écrivez un entier comme 42 ou -7, true ou false",
            ));
        }
        text.parse().map(Value::Integer).map_err(|_| {
            let message = format!("« {} » dépasse 64 bits", excerpt(text));
            let help = format!("les entiers vont de {} à {}", i64::MIN, i64::MAX);
            refuse(Code::ValueOutOfRange, message, help)
        })
    }

    /// Un texte est pris tel quel, sans guillemets.
    fn read_text(text: &str) -> Result<Value, Refusal> {
        if !text.chars().all(is_allowed_in_text) {
            let help = "un texte tient sur une ligne, sans tabulation ni signe de commande";
            return Err(malformed(text, help));
        }
        if text.len() > MAX_TEXT_BYTES {
            let message = format!("« {} » occupe {} octets", excerpt(text), text.len());
            let help = format!("un texte en a {MAX_TEXT_BYTES} au plus");
            return Err(refuse(Code::ValueOutOfRange, message, help));
        }
        Ok(Value::Text(text.to_string()))
    }

    /// Des valeurs entre crochets, comme dans un source.
    fn read_array(text: &str, cells: Simple) -> Result<Value, Refusal> {
        let not_an_array = || {
            malformed(
                text,
                "écrivez un tableau comme [12, 19] ou [\"oui\", \"non\"]",
            )
        };
        let after_spaces = |text: &'_ str| text.len() - text.trim_start_matches(' ').len();
        let mut rest = &text[1..];
        let mut values = Vec::new();
        rest = &rest[after_spaces(rest)..];
        while !(values.is_empty() && rest.starts_with(']')) {
            let value = if rest.starts_with('"') {
                let (value, after) = read_text(rest).map_err(|error| match error.code {
                    Code::TextTooLong => {
                        refuse(Code::ValueOutOfRange, error.message, "raccourcissez-le")
                    }
                    _ => not_an_array(),
                })?;
                rest = after;
                Value::Text(value)
            } else {
                let end = rest.find([',', ']', ' ']).ok_or_else(not_an_array)?;
                let (value, after) = rest.split_at(end);
                rest = after;
                Value::read_simple(value).map_err(|error| match (error.code, cells) {
                    // PowerShell 5.1 les retire sans rien dire.
                    (Code::MalformedValue, Simple::Text) => malformed(
                        value,
                        "entre crochets, un texte garde ses guillemets, écrits \\\" dans PowerShell",
                    ),
                    _ => error,
                })?
            };
            values.push(value);
            rest = &rest[after_spaces(rest)..];
            let Some(next) = rest.strip_prefix(',') else {
                break;
            };
            rest = &next[after_spaces(next)..];
        }
        if rest == "]" {
            Ok(Value::Array(values))
        } else {
            Err(not_an_array())
        }
    }

    /// Mot qui désigne son type dans une signature.
    pub const fn type_name(&self) -> &'static str {
        match self {
            Value::Integer(_) => Type::INTEGER.word(),
            Value::Boolean(_) => Type::BOOLEAN.word(),
            Value::Text(_) => Type::TEXT.word(),
            Value::Array(_) => "[]",
        }
    }

    /// Première valeur d'un autre type que celui attendu, parfois dans un tableau.
    fn misfit(&self, expected: Type) -> Option<&Value> {
        let fits = match (self, expected) {
            (Value::Array(values), Type::Array(cells)) => {
                let mut values = values.iter();
                return values.find_map(|value| value.misfit(Type::Simple(cells)));
            }
            (Value::Integer(_), Type::INTEGER)
            | (Value::Boolean(_), Type::BOOLEAN)
            | (Value::Text(_), Type::TEXT) => true,
            _ => false,
        };
        (!fits).then_some(self)
    }

    /// Désignation dans un message.
    fn description(&self) -> String {
        match self {
            Value::Integer(_) => Type::INTEGER.to_string(),
            Value::Boolean(_) => Type::BOOLEAN.to_string(),
            Value::Text(_) => Type::TEXT.to_string(),
            Value::Array(_) => "un tableau".to_string(),
        }
    }

    /// Écriture de cette valeur dans un source.
    pub(crate) fn literal(&self) -> String {
        match self {
            Value::Text(text) => {
                format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
            }
            Value::Array(values) => {
                let values: Vec<_> = values.iter().map(Value::literal).collect();
                format!("[{}]", values.join(", "))
            }
            _ => self.to_string(),
        }
    }

    /// Cases qu'elle occupe.
    fn cells(&self) -> usize {
        match self {
            Value::Array(values) => values.len(),
            _ => 0,
        }
    }
}

/// Même écriture que `print`. Un tableau s'écrit comme on le donne.
impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Integer(value) => value.fmt(formatter),
            Value::Boolean(value) => value.fmt(formatter),
            Value::Text(value) => value.fmt(formatter),
            Value::Array(values) => {
                let values: Vec<_> = values.iter().map(Value::to_string).collect();
                write!(formatter, "[{}]", values.join(", "))
            }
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

    /// Fonction du fichier principal. Celles de ses modules s'appellent en donnant leur fichier.
    pub fn function(&self, name: &str) -> Result<Callable<'_>, Refusal> {
        let is_here = |function: &&Function| function.name.position.file == 0;
        let functions = self.functions.iter().take_while(is_here);
        if let Some(function) = functions.clone().find(|one| one.name.text == name) {
            return Ok(Callable {
                program: self,
                function,
            });
        }
        let message = format!("aucune fonction « {} » dans ce fichier", excerpt(name));
        let known: Vec<_> = functions.map(|one| &*one.name.text).collect();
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

impl<'p> Callable<'p> {
    /// Lit des valeurs tapées dans un terminal, sans encore contrôler leur nombre ni leur type.
    /// Une valeur en trop se lit comme la dernière attendue.
    pub fn read(&self, texts: &[impl AsRef<OsStr>]) -> Result<Vec<Value>, Refusal> {
        let parameters = &self.function.parameters;
        let read = |(rank, text): (usize, &_)| {
            let text = AsRef::<OsStr>::as_ref(text);
            let parameter = parameters.get(rank).or(parameters.last());
            match text.to_str() {
                Some(text) => Value::read(text, parameter.map(|one| one.kind)),
                None => Err(malformed(
                    &text.to_string_lossy(),
                    "elle contient autre chose que de l'Unicode",
                )),
            }
        };
        texts.iter().enumerate().map(read).collect()
    }

    /// Refuse des valeurs qui ne conviennent pas : leur nombre, leurs types, puis leur place.
    pub fn prepare(&self, values: &'p [Value]) -> Result<Call<'p>, Refusal> {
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
            let (name, expected) = (&parameter.name.text, parameter.kind);
            if let Some(misfit) = value.misfit(expected) {
                let found = misfit.description();
                let message = if misfit == value {
                    format!("« {name} » est {expected}, pas {found}")
                } else {
                    format!("« {name} » est {expected}, une de ses valeurs est {found}")
                };
                return Err(refuse(Code::WrongValueType, message, self.signature()));
            }
        }
        // Un programme qui écrirait lui-même ces tableaux aurait la même limite.
        let left = MAX_VARIABLES - self.program.places;
        let cells: usize = values.iter().map(Value::cells).sum();
        if cells > left {
            let message = format!("{cells} valeurs dans des tableaux, il reste {left} places");
            let help = format!("un programme a {MAX_VARIABLES} places, variables comprises");
            return Err(refuse(Code::ValueOutOfRange, message, help));
        }
        Ok(Call {
            program: self.program,
            function: self.function,
            values,
        })
    }

    /// Refuse une réponse attendue que la fonction ne pourrait jamais rendre.
    pub(crate) fn check_result(&self, value: &Value) -> Result<(), Refusal> {
        let result = Type::Simple(self.function.result);
        if value.misfit(result).is_none() {
            return Ok(());
        }
        let (name, found) = (&self.function.name.text, value.description());
        let message = format!("« {name} » rend {result}, pas {found}");
        Err(refuse(Code::WrongValueType, message, self.signature()))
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
            Type::Simple(self.function.result).word()
        )
    }
}

impl Call<'_> {
    /// Calcule la fonction, en `budget` étapes au plus.
    pub fn run(&self, budget: u64) -> Outcome {
        let (result, steps) = interpreter::call(self.program, self.function, self.values, budget);
        Outcome { result, steps }
    }
}

fn malformed(text: &str, help: &str) -> Refusal {
    let message = format!("« {} » n'est pas une valeur", excerpt(text));
    refuse(Code::MalformedValue, message, help)
}

fn refuse(code: Code, message: String, help: impl Into<String>) -> Refusal {
    Refusal {
        code,
        message,
        help: Some(help.into()),
    }
}

fn excerpt(text: &str) -> String {
    shown(text, MAX_SHOWN_CHARS)
}

/// Les `max` premiers caractères, sans ceux qui pourraient dérégler un terminal.
pub(crate) fn shown(text: &str, max: usize) -> String {
    let mut characters = text.chars();
    let mut shown: String = characters
        .by_ref()
        .take(max)
        .map(|c| if is_misleading(c) { '·' } else { c })
        .collect();
    if characters.next().is_some() {
        shown.push('…');
    }
    shown
}
