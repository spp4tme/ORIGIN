//! Étapes 1 et 2 : des octets au texte, puis du texte aux jetons.

use std::fmt;

use nova_vm::format::MAX_TEXT_BYTES;
use nova_vm::{is_allowed_in_text, is_misleading};

use crate::diagnostic::{Code, Diagnostic, Position};

pub const MAX_SOURCE_BYTES: usize = 65_536;
pub const MAX_WORD_CHARS: usize = 64;

/// Mots qui ne peuvent rien nommer. La seconde ligne n'a pas encore de rôle. `int`, `bool` et
/// `text` n'en sont pas : ils ne désignent un type qu'à la place d'un type.
#[rustfmt::skip]
const RESERVED_WORDS: [&str; 16] = [
    "break", "continue", "else", "false", "fn", "if", "import", "let", "mut", "print", "return", "true", "while",
    "_", "for", "struct",
];

/// Les plus longs d'abord : `<=` se lit avant `<`.
#[rustfmt::skip]
const SYMBOLS: [&str; 26] = [
    "&&", "||", "==", "!=", "<=", ">=", "->",
    "+", "-", "*", "/", "%", "<", ">", "!", "=", "(", ")", "{", "}", "[", "]", ",", ":", ";", ".",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind<'s> {
    /// Mot réservé ou symbole.
    Fixed(&'static str),
    Name(&'s str),
    Integer(i64),
    /// Ce qui est écrit entre les guillemets. [`unescape`] en donne la valeur.
    Text(&'s str),
    EndOfFile,
}

/// Commentaire, barres comprises et fin de ligne exclue.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Comment<'s> {
    pub text: &'s str,
    pub position: Position,
}

/// Lit un texte et ses guillemets au début de `source`. Renvoie sa valeur et ce qui le suit.
pub(crate) fn read_text(source: &str) -> Result<(String, &str), Diagnostic> {
    let mut lexer = Lexer::new(source, Position::START);
    let written = lexer.text()?;
    Ok((unescape(written), lexer.rest))
}

/// Valeur d'un texte, d'après ce qui est écrit entre ses guillemets.
pub(crate) fn unescape(written: &str) -> String {
    let mut characters = written.chars();
    let mut value = String::with_capacity(written.len());
    while let Some(c) = characters.next() {
        value.extend(if c == '\\' {
            characters.next()
        } else {
            Some(c)
        });
    }
    value
}

/// Désignation dans un message, par exemple « l'entier 7 ».
impl fmt::Display for TokenKind<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::Fixed(text) => write!(formatter, "« {text} »"),
            TokenKind::Name(name) => write!(formatter, "le nom « {name} »"),
            TokenKind::Integer(value) => write!(formatter, "l'entier {value}"),
            TokenKind::Text(_) => formatter.write_str("un texte"),
            TokenKind::EndOfFile => formatter.write_str("la fin du fichier"),
        }
    }
}

/// Un jeton tient toujours sur une seule ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Token<'s> {
    pub kind: TokenKind<'s>,
    pub position: Position,
    pub width: u32,
}

impl Token<'_> {
    /// Point d'insertion : colonne qui suit le dernier caractère du jeton.
    pub(crate) fn end(&self) -> Position {
        Position {
            column: self.position.column + self.width,
            ..self.position
        }
    }
}

/// Étape 1. Le BOM éventuel est retiré, il ne compte pas dans les colonnes. `file` est le rang
/// du fichier dans le programme.
pub(crate) fn decode(source: &[u8], file: u16) -> Result<&str, Diagnostic> {
    decode_within(source, file, MAX_SOURCE_BYTES)
}

/// De même, pour une édition qui accepte `limit` octets.
pub(crate) fn decode_within(source: &[u8], file: u16, limit: usize) -> Result<&str, Diagnostic> {
    if source.len() > limit {
        let message = format!("source de plus de {limit} octets");
        return Err(Diagnostic::new(
            Code::SourceTooLarge,
            Position::start_of(file),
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
        file,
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
pub(crate) fn tokenize(text: &str, file: u16) -> Result<Vec<Token<'_>>, Diagnostic> {
    read_tokens(text, file, false).map(|(tokens, _)| tokens)
}

/// Les mêmes jetons, avec les commentaires que l'analyse ignore.
pub(crate) fn tokenize_with_comments(text: &str) -> Result<Elements<'_>, Diagnostic> {
    read_tokens(text, 0, false)
}

/// Jetons d'une suite de cas. Elle ne calcule rien : `-5` y est un seul entier, ce qui permet
/// d'écrire le plus petit.
pub(crate) fn tokenize_suite(text: &str) -> Result<Vec<Token<'_>>, Diagnostic> {
    read_tokens(text, 0, true).map(|(tokens, _)| tokens)
}

/// Jetons, puis commentaires, chacun dans l'ordre du source.
type Elements<'s> = (Vec<Token<'s>>, Vec<Comment<'s>>);

fn read_tokens(text: &str, file: u16, signed: bool) -> Result<Elements<'_>, Diagnostic> {
    let start = Position::start_of(file);
    let mut lexer = Lexer::new(text, start);
    let mut tokens: Vec<Token> = Vec::new();
    loop {
        lexer.skip_blanks()?;
        let position = lexer.position;
        let Some(first) = lexer.rest.chars().next() else {
            break;
        };
        let kind = match first {
            '0'..='9' => lexer.integer()?,
            '-' if signed && lexer.rest[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                lexer.integer()?
            }
            'A'..='Z' | 'a'..='z' | '_' => lexer.word()?,
            '"' => TokenKind::Text(lexer.text()?),
            _ => lexer.symbol()?,
        };
        tokens.push(Token {
            kind,
            position,
            width: lexer.position.column - position.column,
        });
    }
    let end = tokens.last().map_or(start, Token::end);
    tokens.push(Token {
        kind: TokenKind::EndOfFile,
        position: end,
        width: 0,
    });
    Ok((tokens, lexer.comments))
}

struct Lexer<'s> {
    rest: &'s str,
    position: Position,
    comments: Vec<Comment<'s>>,
}

impl<'s> Lexer<'s> {
    fn new(rest: &'s str, position: Position) -> Self {
        Lexer {
            rest,
            position,
            comments: Vec::new(),
        }
    }

    /// Espaces, fins de ligne et commentaires.
    fn skip_blanks(&mut self) -> Result<(), Diagnostic> {
        loop {
            let line_end = match self.rest.as_bytes() {
                [b' ' | b'\t', ..] => {
                    self.take(1);
                    continue;
                }
                [b'/', b'/', ..] => {
                    self.comment()?;
                    continue;
                }
                [b'\n', ..] => 1,
                [b'\r', b'\n', ..] => 2,
                _ => return Ok(()),
            };
            self.take(line_end);
            self.position.line += 1;
            self.position.column = 1;
        }
    }

    /// Un commentaire s'arrête avant la fin de la ligne. Il ne doit rien cacher à la
    /// personne qui relit le source.
    fn comment(&mut self) -> Result<(), Diagnostic> {
        let text = match self.rest.split_once('\n') {
            Some((line, _)) => line.strip_suffix('\r').unwrap_or(line),
            None => self.rest,
        };
        let position = self.position;
        self.comments.push(Comment { text, position });
        for c in text.chars() {
            if is_misleading(c) {
                return Err(unexpected_character(c, self.position));
            }
            self.position.column += 1;
        }
        self.rest = &self.rest[text.len()..];
        Ok(())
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

    /// Un entier, avec son signe s'il en a un.
    fn integer(&mut self) -> Result<TokenKind<'s>, Diagnostic> {
        let (position, written) = (self.position, self.rest);
        self.take(usize::from(written.starts_with('-')));
        let literal = self.take_word();
        let width = self.position.column - position.column;
        let error = |code, message: String| Diagnostic::new(code, position, width, message);
        if !literal.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(error(Code::MalformedInteger, "entier mal écrit".into())
                .with_help("séparez le nombre du mot qui le suit"));
        }
        if literal.len() > 1 && literal.starts_with('0') {
            return Err(error(Code::MalformedInteger, "entier mal écrit".into())
                .with_help("retirez les zéros en tête"));
        }
        let integer = written[..width as usize].parse();
        integer.map(TokenKind::Integer).map_err(|_| {
            let message = if written.starts_with('-') {
                format!("entier inférieur au minimum {}", i64::MIN)
            } else {
                format!("entier supérieur au maximum {}", i64::MAX)
            };
            error(Code::IntegerOutOfRange, message)
        })
    }

    fn word(&mut self) -> Result<TokenKind<'s>, Diagnostic> {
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
        let reserved = RESERVED_WORDS.into_iter().find(|known| *known == word);
        Ok(reserved.map_or(TokenKind::Name(word), TokenKind::Fixed))
    }

    /// Un texte va jusqu'au guillemet suivant, sur la même ligne. Il est lu de gauche à droite,
    /// sa longueur est contrôlée à la fin.
    fn text(&mut self) -> Result<&'s str, Diagnostic> {
        let opening = self.position;
        self.take(1);
        let inside = self.rest;
        let mut bytes = 0;
        loop {
            match self.rest.as_bytes() {
                [b'"', ..] => break,
                [] | [b'\n', ..] | [b'\r', b'\n', ..] => {
                    let message = "texte sans guillemet fermant sur sa ligne";
                    let error = Diagnostic::new(Code::UnclosedText, opening, 1, message);
                    return Err(error.with_help("un guillemet dans un texte s'écrit \\\""));
                }
                [b'\\', b'"' | b'\\', ..] => {
                    self.take(2);
                    bytes += 1;
                }
                [b'\\', ..] => {
                    let message = "« \\ » suivi d'autre chose que \" ou \\";
                    let error = Diagnostic::new(Code::UnknownEscape, self.position, 1, message);
                    return Err(error.with_help("une barre oblique inverse s'écrit \\\\"));
                }
                _ => {
                    let c = self.rest.chars().next().unwrap_or_default();
                    if !is_allowed_in_text(c) {
                        return Err(unexpected_character(c, self.position));
                    }
                    self.rest = &self.rest[c.len_utf8()..];
                    self.position.column += 1;
                    bytes += c.len_utf8();
                }
            }
        }
        let written = &inside[..inside.len() - self.rest.len()];
        self.take(1);
        if bytes > MAX_TEXT_BYTES {
            let width = self.position.column - opening.column;
            let message = format!("texte de {bytes} octets, au-delà de {MAX_TEXT_BYTES}");
            let error = Diagnostic::new(Code::TextTooLong, opening, width, message);
            return Err(error.with_help("affichez-le en plusieurs fois"));
        }
        Ok(written)
    }

    fn symbol(&mut self) -> Result<TokenKind<'s>, Diagnostic> {
        let known = SYMBOLS
            .into_iter()
            .find(|symbol| self.rest.starts_with(symbol));
        if let Some(symbol) = known {
            self.take(symbol.len());
            return Ok(TokenKind::Fixed(symbol));
        }
        let c = self.rest.chars().next().unwrap_or_default();
        Err(unexpected_character(c, self.position))
    }
}

fn unexpected_character(c: char, position: Position) -> Diagnostic {
    let message = if c.is_ascii_graphic() || c.is_alphanumeric() {
        format!("caractère inattendu « {c} »")
    } else {
        format!("caractère inattendu U+{:04X}", c as u32)
    };
    let help = match c {
        '&' => "« et » s'écrit &&".to_string(),
        '|' => "« ou » s'écrit ||".to_string(),
        '\r' => "retour chariot isolé, une ligne se termine par LF ou CR LF".to_string(),
        '\t' => "dans un texte, remplacez la tabulation par des espaces".to_string(),
        '\'' | '`' | '“' | '”' | '„' | '«' | '»' => {
            "un texte s'écrit entre guillemets droits, comme \"Durée\"".to_string()
        }
        '\u{A0}' | '\u{202F}' => {
            "espace insécable, remplacez-la par une espace ordinaire".to_string()
        }
        _ if is_misleading(c) => {
            "ce caractère invisible peut fausser l'affichage du source, retirez-le".to_string()
        }
        _ if c.is_alphabetic() => {
            "un nom s'écrit avec des lettres sans accent, des chiffres et _".to_string()
        }
        _ => format!("les symboles de NOVA sont {}", SYMBOLS.join(" ")),
    };
    Diagnostic::new(Code::UnexpectedCharacter, position, 1, message).with_help(help)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenize(text: &str) -> Result<Vec<Token<'_>>, Diagnostic> {
        super::tokenize(text, 0)
    }

    fn decode(source: &[u8]) -> Result<&str, Diagnostic> {
        super::decode(source, 0)
    }

    fn at(line: u32, column: u32) -> Position {
        Position {
            line,
            column,
            ..Position::START
        }
    }

    /// Jetons sous la forme employée dans les messages.
    fn described(text: &str) -> Vec<String> {
        let tokens = tokenize(text).expect("jetons valides");
        tokens.iter().map(|token| token.kind.to_string()).collect()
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
        let tokens = tokenize("let x1=(6+7)-0*_y;").expect("jetons valides");
        let kinds: Vec<_> = tokens.into_iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            [
                Fixed("let"),
                Name("x1"),
                Fixed("="),
                Fixed("("),
                Integer(6),
                Fixed("+"),
                Integer(7),
                Fixed(")"),
                Fixed("-"),
                Integer(0),
                Fixed("*"),
                Name("_y"),
                Fixed(";"),
                EndOfFile
            ]
        );
    }

    #[test]
    fn reserved_words_are_case_sensitive_and_whole() {
        let expected = "« print »|le nom « printer »|le nom « Let »|« if »|« _ »|la fin du fichier";
        assert_eq!(described("print printer Let if _").join("|"), expected);
    }

    #[test]
    fn a_symbol_extends_as_far_as_possible() {
        let expected =
            "« <= »|« < »|« = »|« == »|« = »|« != »|« ! »|« && »|« || »|la fin du fichier";
        assert_eq!(described("<=< = ===!=!&&||").join("|"), expected);
        assert_eq!(
            described("->--> - >").join("|"),
            "« -> »|« - »|« -> »|« - »|« > »|la fin du fichier"
        );
    }

    #[test]
    fn a_text_keeps_what_is_written() {
        let tokens = tokenize(r#""é // \" \\"."#).expect("jetons valides");
        let TokenKind::Text(written) = tokens[0].kind else {
            panic!("texte attendu");
        };
        assert_eq!(unescape(written), r#"é // " \"#);
        assert_eq!(tokens[0].width, 12);
        assert_eq!(tokens[1].kind, TokenKind::Fixed("."));
    }

    #[test]
    fn a_comment_ends_with_its_line() {
        for text in ["1// é — « 2 »\n3", "1 // 2\r\n3", "1\n3//", "1 3 // 2 // 4"] {
            assert_eq!(
                described(text).join("|"),
                "l'entier 1|l'entier 3|la fin du fichier",
                "{text:?}"
            );
        }
        assert_eq!(failure("1 // é\r".as_bytes()), ("N201", 1, 7));
        assert_eq!(failure("// ab\u{202E}".as_bytes()), ("N201", 1, 6));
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
        assert_eq!(positions("\tlet\n  abc")[1], (at(2, 3), 3));
    }

    #[test]
    fn end_of_file_sits_right_after_the_last_token() {
        let tokens = tokenize("let\n\n\n").expect("jetons valides");
        assert_eq!(tokens[1].position, at(1, 4));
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
