//! Erreurs du langage et des appels venus du PC. Codes et positions sont fixés par
//! `docs/NOVA-0.md` à `docs/NOVA-4.md`, `docs/NOVA-NEXT.md` et `docs/APPEL.md`, le texte des
//! messages est libre.

use std::fmt;

use nova_vm::{Failure, is_misleading};

/// Emplacement d'un caractère dans les sources d'un programme. Lignes et colonnes commencent
/// à 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Rang du fichier, dans l'ordre de lecture. Le fichier principal est le premier, 0.
    pub file: u16,
    pub line: u32,
    pub column: u32,
}

impl Position {
    /// Début du fichier principal.
    pub const START: Position = Position::start_of(0);

    pub(crate) const fn start_of(file: u16) -> Position {
        Position {
            file,
            line: 1,
            column: 1,
        }
    }
}

/// Ligne et colonne, sans le fichier : seul le [`Project`](crate::Project) connaît son nom.
impl fmt::Display for Position {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    SourceTooLarge,
    InvalidEncoding,
    UnexpectedCharacter,
    MalformedInteger,
    IntegerOutOfRange,
    WordTooLong,
    UnclosedText,
    UnknownEscape,
    TextTooLong,
    ExpectedStatement,
    MissingSymbol,
    ExpectedExpression,
    ExpectedName,
    NestingTooDeep,
    TooManyBlocks,
    MisplacedWord,
    ExpectedType,
    ExpectedMeasure,
    ExpectedLength,
    ExpectedOperation,
    UnknownName,
    DuplicateName,
    TooManyVariables,
    ImmutableVariable,
    WrongType,
    WrongKindOfName,
    WrongArgumentCount,
    MissingReturn,
    CyclicCall,
    TooManyCalls,
    UnknownOperation,
    UnknownField,
    WrongFields,
    MissingCase,
    UselessCase,
    LostResult,
    UnknownKind,
    InfiniteType,
    Conflict,
    Unavailable,
    NotConstant,
    StatementOutsideFunctions,
    UnknownFunction,
    WrongValueCount,
    MalformedValue,
    ValueOutOfRange,
    WrongValueType,
    UnreadableModule,
    CyclicImport,
    StatementInModule,
    TooManySources,
    MisplacedSource,
    WrongCaseCount,
    WrongSetting,
    UnexpectedReply,
    WrongLayout,
    /// Erreur survenue pendant l'exécution.
    Execution(Failure),
    /// De même dans un programme moderne, avec son code.
    Stopped(&'static str),
}

impl Code {
    pub const fn as_str(self) -> &'static str {
        match self {
            Code::SourceTooLarge => "N101",
            Code::InvalidEncoding => "N102",
            Code::UnexpectedCharacter => "N201",
            Code::MalformedInteger => "N202",
            Code::IntegerOutOfRange => "N203",
            Code::WordTooLong => "N204",
            Code::UnclosedText => "N205",
            Code::UnknownEscape => "N206",
            Code::TextTooLong => "N207",
            Code::ExpectedStatement => "N301",
            Code::MissingSymbol => "N302",
            Code::ExpectedExpression => "N303",
            Code::ExpectedName => "N304",
            Code::NestingTooDeep => "N305",
            Code::TooManyBlocks => "N306",
            Code::MisplacedWord => "N307",
            Code::ExpectedType => "N308",
            Code::ExpectedMeasure => "N309",
            Code::ExpectedLength => "N310",
            Code::ExpectedOperation => "N311",
            Code::UnknownName => "N401",
            Code::DuplicateName => "N402",
            Code::TooManyVariables => "N403",
            Code::ImmutableVariable => "N404",
            Code::WrongType => "N405",
            Code::WrongKindOfName => "N406",
            Code::WrongArgumentCount => "N407",
            Code::MissingReturn => "N408",
            Code::CyclicCall => "N409",
            Code::TooManyCalls => "N410",
            Code::UnknownOperation => "N411",
            Code::UnknownField => "N412",
            Code::WrongFields => "N413",
            Code::MissingCase => "N414",
            Code::UselessCase => "N415",
            Code::LostResult => "N416",
            Code::UnknownKind => "N417",
            Code::InfiniteType => "N418",
            Code::Conflict => "N419",
            Code::Unavailable => "N420",
            Code::NotConstant => "N421",
            Code::StatementOutsideFunctions => "N601",
            Code::UnknownFunction => "N602",
            Code::WrongValueCount => "N603",
            Code::MalformedValue => "N604",
            Code::ValueOutOfRange => "N605",
            Code::WrongValueType => "N606",
            Code::UnreadableModule => "N701",
            Code::CyclicImport => "N702",
            Code::StatementInModule => "N703",
            Code::TooManySources => "N704",
            Code::MisplacedSource => "N801",
            Code::WrongCaseCount => "N802",
            Code::WrongSetting => "N803",
            Code::UnexpectedReply => "N804",
            Code::WrongLayout => "N901",
            Code::Execution(failure) => failure.code(),
            Code::Stopped(code) => code,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: Code,
    pub position: Position,
    /// Nombre de caractères concernés, 0 pour un point d'insertion.
    pub width: u32,
    pub message: String,
    pub help: Option<String>,
}

/// Au-delà, montrer la ligne n'aide plus personne.
const MAX_EXCERPT_CHARS: usize = 160;

impl Diagnostic {
    pub fn new(code: Code, position: Position, width: u32, message: impl Into<String>) -> Self {
        Diagnostic {
            code,
            position,
            width,
            message: message.into(),
            help: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Caractère qui suit le dernier en faute, toujours sur la même ligne.
    pub fn end(&self) -> Position {
        Position {
            column: self.position.column + self.width,
            ..self.position
        }
    }

    /// Erreur d'exécution. `position` désigne l'opérateur, l'indice, ou la boucle en cours
    /// quand le budget est épuisé.
    pub(crate) fn execution(failure: Failure, position: Position) -> Self {
        let help = match failure {
            Failure::Overflow { .. } | Failure::NegationOverflow => {
                format!("les entiers vont de {} à {}", i64::MIN, i64::MAX)
            }
            Failure::DivisionByZero { .. } => {
                "contrôlez le diviseur avant de diviser, par exemple avec if".to_string()
            }
            Failure::MissingCell { .. } => {
                "la première case a le numéro 0, comparez l'indice à .length".to_string()
            }
            Failure::BudgetExhausted { .. } => {
                "si le calcul doit bien finir, accordez plus d'étapes avec --budget".to_string()
            }
            Failure::UnknownText { .. } | Failure::UnknownArray { .. } => {
                unreachable!("seul un bytecode fabriqué confond un nombre avec un texte")
            }
        };
        Diagnostic::new(Code::Execution(failure), position, 1, failure.to_string()).with_help(help)
    }

    /// Texte complet pour un humain : emplacement, message, extrait, conseil.
    pub fn render(&self, path: &str, source: &[u8]) -> String {
        let Position { line, column, .. } = self.position;
        let mut text = format!(
            "{path}:{line}:{column}: erreur[{}]: {}\n",
            self.code.as_str(),
            self.message
        );
        let margin = " ".repeat(line.to_string().len());
        if let Some(excerpt) = self.excerpt(source) {
            let before = excerpt.chars().take(column as usize - 1);
            let indent: String = before.map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
            let carets = "^".repeat(self.width.max(1) as usize);
            text += &format!("{margin} |\n{line} | {excerpt}\n{margin} | {indent}{carets}\n");
        }
        if let Some(help) = &self.help {
            text += &format!("{margin} = conseil : {help}\n");
        }
        text
    }

    /// Ligne fautive, sans les caractères qui pourraient dérégler un terminal.
    fn excerpt(&self, source: &[u8]) -> Option<String> {
        if self.code == Code::SourceTooLarge {
            return None;
        }
        let source = source.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(source);
        let line = source
            .split(|&byte| byte == b'\n')
            .nth(self.position.line as usize - 1)?;
        let line = String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line));
        (line.chars().count() <= MAX_EXCERPT_CHARS).then(|| {
            line.chars()
                .map(|c| if is_misleading(c) { '·' } else { c })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostic(line: u32, column: u32, width: u32) -> Diagnostic {
        Diagnostic::new(
            Code::UnknownName,
            Position {
                line,
                column,
                ..Position::START
            },
            width,
            "message",
        )
    }

    #[test]
    fn renders_position_excerpt_and_help() {
        let text = diagnostic(2, 7, 4)
            .with_help("un conseil")
            .render("a.nova", b"let x = 1;\r\nprint(tour * 7);\r\n");
        assert_eq!(
            text,
            "a.nova:2:7: erreur[N401]: message\n  |\n2 | print(tour * 7);\n  |       ^^^^\n  = conseil : un conseil\n"
        );
    }

    #[test]
    fn insertion_point_gets_one_caret_after_the_line() {
        let text = diagnostic(1, 9, 0).render("a.nova", b"print(1)\nprint(2);\n");
        assert!(text.ends_with("1 | print(1)\n  |         ^\n"), "{text}");
    }

    #[test]
    fn tabs_keep_the_caret_aligned() {
        let text = diagnostic(1, 3, 1).render("a.nova", b"\t\tx\n");
        assert!(text.ends_with("1 | \t\tx\n  | \t\t^\n"), "{text}");
    }

    #[test]
    fn excerpt_never_forwards_terminal_control_sequences() {
        let text = diagnostic(1, 1, 1).render("a.nova", "\u{1b}[31mx\u{202e}y\n".as_bytes());
        assert!(text.contains("1 | ·[31mx·y\n"), "{text}");
    }

    #[test]
    fn very_long_lines_are_not_shown() {
        let text = diagnostic(1, 1, 1).render("a.nova", &[b'1'; 5000]);
        assert_eq!(text.lines().count(), 1, "{text}");
    }
}
