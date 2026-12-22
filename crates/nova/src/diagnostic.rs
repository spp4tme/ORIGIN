//! Erreurs du langage. Codes et positions sont fixés par `docs/NOVA-0.md`,
//! le texte des messages est libre.

/// Emplacement d'un caractère. Lignes et colonnes commencent à 1.
///
/// Le source est borné à 64 Kio, un `u32` suffit donc toujours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

impl Position {
    pub const START: Position = Position { line: 1, column: 1 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    SourceTooLarge,
    InvalidEncoding,
    UnexpectedCharacter,
    MalformedInteger,
    IntegerOutOfRange,
    WordTooLong,
    ExpectedStatement,
    MissingSymbol,
    ExpectedExpression,
    ExpectedName,
    NestingTooDeep,
    UnknownName,
    DuplicateName,
    TooManyVariables,
    Overflow,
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
            Code::ExpectedStatement => "N301",
            Code::MissingSymbol => "N302",
            Code::ExpectedExpression => "N303",
            Code::ExpectedName => "N304",
            Code::NestingTooDeep => "N305",
            Code::UnknownName => "N401",
            Code::DuplicateName => "N402",
            Code::TooManyVariables => "N403",
            Code::Overflow => "N501",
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

    /// Texte complet pour un humain : emplacement, message, extrait, conseil.
    pub fn render(&self, path: &str, source: &[u8]) -> String {
        let Position { line, column } = self.position;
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
                .map(|c| if is_displayable(c) { c } else { '·' })
                .collect()
        })
    }
}

/// Vrai si le caractère peut être montré tel quel dans un message.
pub(crate) fn is_displayable(c: char) -> bool {
    c == ' ' || c == '\t' || c.is_ascii_graphic() || c.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostic(line: u32, column: u32, width: u32) -> Diagnostic {
        Diagnostic::new(
            Code::UnknownName,
            Position { line, column },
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
