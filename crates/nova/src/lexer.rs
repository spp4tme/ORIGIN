//! Étapes 1 et 2 : des octets au texte, puis du texte aux jetons.

use crate::diagnostic::{Code, Diagnostic, Position, is_displayable};

pub const MAX_SOURCE_BYTES: usize = 65_536;
pub const MAX_WORD_CHARS: usize = 64;

/// Mots sans rôle dans NOVA-0, retenus pour les versions suivantes.
const RESERVED_WORDS: [&str; 14] = [
    "_", "break", "continue", "else", "false", "fn", "for", "if", "import", "mut", "return",
    "struct", "true", "while",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Let,
    Print,
    Reserved(String),
    Name(String),
    Integer(i64),
    Plus,
    Minus,
    Star,
    LeftParen,
    RightParen,
    Equal,
    Semicolon,
    EndOfFile,
}

impl TokenKind {
    /// Désignation dans un message, par exemple « l'entier 7 ».
    pub(crate) fn describe(&self) -> String {
        match self {
            TokenKind::Let => "« let »".into(),
            TokenKind::Print => "« print »".into(),
            TokenKind::Reserved(word) => format!("le mot réservé « {word} »"),
            TokenKind::Name(name) => format!("le nom « {name} »"),
            TokenKind::Integer(value) => format!("l'entier {value}"),
            TokenKind::Plus => "« + »".into(),
            TokenKind::Minus => "« - »".into(),
            TokenKind::Star => "« * »".into(),
            TokenKind::LeftParen => "« ( »".into(),
            TokenKind::RightParen => "« ) »".into(),
            TokenKind::Equal => "« = »".into(),
            TokenKind::Semicolon => "« ; »".into(),
            TokenKind::EndOfFile => "la fin du fichier".into(),
        }
    }
}

/// Un jeton tient toujours sur une seule ligne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub position: Position,
    pub width: u32,
}

impl Token {
    /// Point d'insertion : colonne qui suit le dernier caractère du jeton.
    pub(crate) fn end(&self) -> Position {
        Position {
            line: self.position.line,
            column: self.position.column + self.width,
        }
    }
}

/// Étape 1. Le BOM éventuel est retiré, il ne compte pas dans les colonnes.
pub(crate) fn decode(source: &[u8]) -> Result<&str, Diagnostic> {
    if source.len() > MAX_SOURCE_BYTES {
        let message = format!("source de plus de {MAX_SOURCE_BYTES} octets");
        return Err(Diagnostic::new(
            Code::SourceTooLarge,
            Position::START,
            0,
            message,
        ));
    }
    let error = match std::str::from_utf8(source) {
        Ok(text) => return Ok(without_bom(text)),
        Err(error) => error,
    };
    let valid =
        without_bom(std::str::from_utf8(&source[..error.valid_up_to()]).unwrap_or_default());
    let last_line = valid.rsplit('\n').next().unwrap_or_default();
    let position = Position {
        line: valid.matches('\n').count() as u32 + 1,
        column: last_line.chars().count() as u32 + 1,
    };
    let help = if source.starts_with(b"\xFF\xFE") || source.starts_with(b"\xFE\xFF") {
        "ce fichier est en UTF-16, enregistrez-le en UTF-8"
    } else {
        "enregistrez ce fichier en UTF-8"
    };
    Err(Diagnostic::new(
        Code::InvalidEncoding,
        position,
        1,
        "encodage invalide, UTF-8 attendu",
    )
    .with_help(help))
}

fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{FEFF}').unwrap_or(text)
}

/// Étape 2. La liste se termine toujours par [`TokenKind::EndOfFile`], placé
/// juste après le dernier jeton.
pub(crate) fn tokenize(text: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut lexer = Lexer {
        rest: text,
        position: Position::START,
    };
    let mut tokens: Vec<Token> = Vec::new();
    loop {
        lexer.skip_blanks();
        let position = lexer.position;
        let Some(first) = lexer.rest.chars().next() else {
            break;
        };
        let kind = match first {
            '0'..='9' => lexer.integer()?,
            'A'..='Z' | 'a'..='z' | '_' => lexer.word()?,
            _ => lexer.symbol(first)?,
        };
        tokens.push(Token {
            kind,
            position,
            width: lexer.position.column - position.column,
        });
    }
    let end = tokens.last().map_or(Position::START, Token::end);
    tokens.push(Token {
        kind: TokenKind::EndOfFile,
        position: end,
        width: 0,
    });
    Ok(tokens)
}

struct Lexer<'s> {
    rest: &'s str,
    position: Position,
}

impl<'s> Lexer<'s> {
    fn skip_blanks(&mut self) {
        loop {
            let line_end = match self.rest.as_bytes() {
                [b' ' | b'\t', ..] => {
                    self.take(1);
                    continue;
                }
                [b'\n', ..] => 1,
                [b'\r', b'\n', ..] => 2,
                _ => return,
            };
            self.take(line_end);
            self.position = Position {
                line: self.position.line + 1,
                column: 1,
            };
        }
    }

    /// Consomme `length` caractères ASCII.
    fn take(&mut self, length: usize) -> &'s str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        self.position.column += length as u32;
        taken
    }

    /// Consomme la plus longue suite de lettres, chiffres et `_`.
    fn take_word(&mut self) -> &'s str {
        let is_word = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
        self.take(self.rest.bytes().take_while(is_word).count())
    }

    fn integer(&mut self) -> Result<TokenKind, Diagnostic> {
        let position = self.position;
        let literal = self.take_word();
        let error =
            |code, message: String| Diagnostic::new(code, position, literal.len() as u32, message);
        if !literal.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(error(Code::MalformedInteger, "entier mal écrit".into())
                .with_help("séparez le nombre du mot qui le suit"));
        }
        if literal.len() > 1 && literal.starts_with('0') {
            return Err(error(Code::MalformedInteger, "entier mal écrit".into())
                .with_help("retirez les zéros en tête"));
        }
        literal.parse().map(TokenKind::Integer).map_err(|_| {
            error(
                Code::IntegerOutOfRange,
                format!("entier supérieur au maximum {}", i64::MAX),
            )
        })
    }

    fn word(&mut self) -> Result<TokenKind, Diagnostic> {
        let position = self.position;
        let word = self.take_word();
        if word.len() > MAX_WORD_CHARS {
            let message = format!("mot de plus de {MAX_WORD_CHARS} caractères");
            return Err(Diagnostic::new(
                Code::WordTooLong,
                position,
                word.len() as u32,
                message,
            ));
        }
        Ok(match word {
            "let" => TokenKind::Let,
            "print" => TokenKind::Print,
            _ if RESERVED_WORDS.contains(&word) => TokenKind::Reserved(word.into()),
            _ => TokenKind::Name(word.into()),
        })
    }

    fn symbol(&mut self, symbol: char) -> Result<TokenKind, Diagnostic> {
        let kind = match symbol {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            '=' => TokenKind::Equal,
            ';' => TokenKind::Semicolon,
            _ => return Err(unexpected_character(symbol, self.position)),
        };
        self.take(1);
        Ok(kind)
    }
}

fn unexpected_character(c: char, position: Position) -> Diagnostic {
    let message = if is_displayable(c) {
        format!("caractère inattendu « {c} »")
    } else {
        format!("caractère inattendu U+{:04X}", c as u32)
    };
    let help = match c {
        '/' => "NOVA-0 n'a ni division ni commentaire",
        '\r' => "retour chariot isolé, une ligne se termine par LF ou CR LF",
        '\u{A0}' | '\u{202F}' => "espace insécable, remplacez-la par une espace ordinaire",
        _ if c.is_alphabetic() => "un nom s'écrit avec des lettres sans accent, des chiffres et _",
        _ => "les symboles de NOVA-0 sont + - * ( ) = ;",
    };
    Diagnostic::new(Code::UnexpectedCharacter, position, 1, message).with_help(help)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<TokenKind> {
        tokenize(text)
            .expect("jetons valides")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    fn failure(source: &[u8]) -> (&'static str, u32, u32) {
        let error = decode(source)
            .and_then(tokenize)
            .expect_err("refus attendu");
        (
            error.code.as_str(),
            error.position.line,
            error.position.column,
        )
    }

    #[test]
    fn splits_words_integers_and_symbols() {
        use TokenKind::*;
        assert_eq!(
            kinds("let x1=(6+7)-0*_y;"),
            [
                Let,
                Name("x1".into()),
                Equal,
                LeftParen,
                Integer(6),
                Plus,
                Integer(7),
                RightParen,
                Minus,
                Integer(0),
                Star,
                Name("_y".into()),
                Semicolon,
                EndOfFile
            ]
        );
    }

    #[test]
    fn reserved_words_are_case_sensitive_and_whole() {
        use TokenKind::*;
        assert_eq!(
            kinds("print printer Let if _"),
            [
                Print,
                Name("printer".into()),
                Name("Let".into()),
                Reserved("if".into()),
                Reserved("_".into()),
                EndOfFile
            ]
        );
    }

    #[test]
    fn positions_are_the_same_with_lf_and_crlf() {
        let positions = |text| -> Vec<_> {
            tokenize(text)
                .expect("jetons valides")
                .iter()
                .map(|t| (t.position, t.width))
                .collect()
        };
        assert_eq!(
            positions("let a = 6;\n\tprint(a);\n"),
            positions("let a = 6;\r\n\tprint(a);\r\n")
        );
        assert_eq!(
            positions("\tlet\n  abc")[1],
            (Position { line: 2, column: 3 }, 3)
        );
    }

    #[test]
    fn end_of_file_sits_right_after_the_last_token() {
        let tokens = tokenize("let\n\n\n").expect("jetons valides");
        assert_eq!(tokens[1].position, Position { line: 1, column: 4 });
        assert_eq!(
            tokenize("").expect("source vide")[0].position,
            Position::START
        );
    }

    #[test]
    fn invalid_encoding_is_located_after_the_valid_part() {
        assert_eq!(failure(b"a\nbc\xFF"), ("N102", 2, 3));
        assert_eq!(failure(b"\xEF\xBB\xBFab\xE9"), ("N102", 1, 3));
        let utf16 = decode(b"\xFF\xFEp\0").expect_err("UTF-16 refusé");
        assert!(utf16.help.is_some_and(|help| help.contains("UTF-16")));
    }

    #[test]
    fn size_limit_counts_every_byte() {
        assert!(decode(&vec![b' '; MAX_SOURCE_BYTES]).is_ok());
        assert_eq!(failure(&vec![b' '; MAX_SOURCE_BYTES + 1]), ("N101", 1, 1));
    }
}
