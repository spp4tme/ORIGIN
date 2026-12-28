//! Du texte aux jetons, pour l'édition moderne.
//!
//! Une fin de ligne y termine une instruction, sauf entre parenthèses ou crochets et après une
//! virgule. Un texte peut contenir des calculs entre accolades : il devient alors plusieurs
//! jetons, avec ceux des calculs entre eux.

use std::fmt;

use nova_vm::{is_allowed_in_text, is_misleading};

use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Comment, MAX_WORD_CHARS};

/// Au-delà, montrer d'autres erreurs n'aide plus personne.
pub(crate) const MAX_ERRORS: usize = 20;

/// Mots qui ne peuvent rien nommer. Les noms de types, de variantes et d'opérations n'en sont
/// pas.
#[rustfmt::skip]
const RESERVED_WORDS: [&str; 31] = [
    "and", "at", "becomes", "bring", "case", "choice", "constant", "each", "else", "end", "false",
    "give", "gives", "in", "inspect", "is", "not", "of", "or", "shape", "skip", "state", "stop",
    "to", "true", "try", "until", "when", "while", "with", "_",
];

/// Mots qui commencent toujours une ligne. Une parenthèse encore ouverte y est donc oubliée.
#[rustfmt::skip]
const LINE_WORDS: [&str; 13] = [
    "bring", "case", "choice", "constant", "each", "end", "give", "inspect", "shape", "skip",
    "state", "stop", "while",
];

/// Les plus longs d'abord : `<=` se lit avant `<`.
#[rustfmt::skip]
const SYMBOLS: [&str; 18] = [
    "!=", "<=", ">=",
    ":", ",", ".", "(", ")", "[", "]", "+", "-", "*", "/", "%", "=", "<", ">",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind<'s> {
    /// Mot réservé ou symbole.
    Fixed(&'static str),
    /// Commence par une minuscule : variable, opération, champ, variante, module ou type simple.
    Name(&'s str),
    /// Commence par une majuscule : une forme, un choix ou un type au choix de l'appelant.
    TypeName(&'s str),
    /// Jusqu'à 2^63 compris. Cette dernière valeur n'est permise qu'après un signe.
    Integer(u64),
    Real(f64),
    /// Ce qui est écrit entre deux guillemets, ou entre un guillemet et une accolade.
    Text(&'s str, Part),
    /// Fin d'une ligne logique.
    NewLine,
    End,
}

/// Place d'un morceau dans son texte. `"a{x}b"` a un début, puis une fin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Whole,
    Start,
    Middle,
    End,
}

/// Désignation dans un message.
impl fmt::Display for Kind<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::Fixed(text) => write!(formatter, "« {text} »"),
            Kind::Name(name) => write!(formatter, "le nom « {name} »"),
            Kind::TypeName(name) => write!(formatter, "le type « {name} »"),
            Kind::Integer(value) => write!(formatter, "l'entier {value}"),
            Kind::Real(value) => write!(formatter, "le réel {value:?}"),
            Kind::Text(..) => formatter.write_str("un texte"),
            Kind::NewLine => formatter.write_str("la fin de la ligne"),
            Kind::End => formatter.write_str("la fin du fichier"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Token<'s> {
    pub kind: Kind<'s>,
    /// Tel qu'il est écrit, guillemets et accolades compris.
    pub raw: &'s str,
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

#[derive(Debug)]
pub(crate) struct Tokens<'s> {
    /// Se termine toujours par [`Kind::End`], juste après une fin de ligne s'il y a des jetons.
    pub tokens: Vec<Token<'s>>,
    pub comments: Vec<Comment<'s>>,
}

/// Jetons d'un source déjà décodé, ou toutes ses fautes d'écriture.
pub(crate) fn tokenize(text: &str, file: u16) -> Result<Tokens<'_>, Vec<Diagnostic>> {
    let start = Position::start_of(file);
    let mut lexer = Lexer {
        rest: text,
        position: start,
        tokens: Vec::new(),
        comments: Vec::new(),
        errors: Vec::new(),
        groups: 0,
        awaited: 0,
        texts: Vec::new(),
    };
    while lexer.errors.len() < MAX_ERRORS && lexer.skip_blanks() {
        if let Err(error) = lexer.token() {
            lexer.errors.push(error);
        }
    }
    lexer.close_text();
    if !lexer.errors.is_empty() {
        lexer.errors.truncate(MAX_ERRORS);
        return Err(lexer.errors);
    }
    lexer.groups = 0;
    lexer.end_line();
    let position = lexer.tokens.last().map_or(start, Token::end);
    lexer.tokens.push(Token {
        kind: Kind::End,
        raw: "",
        position,
        width: 0,
    });
    Ok(Tokens {
        tokens: lexer.tokens,
        comments: lexer.comments,
    })
}

/// Valeur d'un morceau de texte, d'après ce qui est écrit. Ses `\` ont déjà été contrôlés.
pub(crate) fn unescape(written: &str) -> String {
    let mut value = String::with_capacity(written.len());
    let mut rest = written;
    while let Some((before, after)) = rest.split_once('\\') {
        value += before;
        let (c, length) = read_escape(after).unwrap_or(('\\', 0));
        value.push(c);
        rest = &after[length..];
    }
    value + rest
}

/// Caractère que désigne ce qui suit un `\`, et le nombre d'octets de cette écriture.
fn read_escape(after: &str) -> Option<(char, usize)> {
    let c = match after.as_bytes().first()? {
        c @ (b'"' | b'\\' | b'{' | b'}') => char::from(*c),
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'u' => {
            let (digits, _) = after.strip_prefix("u{")?.split_once('}')?;
            let is_number = digits.len() <= 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
            let number = u32::from_str_radix(digits, 16).ok().filter(|_| is_number)?;
            return Some((char::from_u32(number)?, digits.len() + 3));
        }
        _ => return None,
    };
    Some((c, 1))
}

struct Lexer<'s> {
    rest: &'s str,
    position: Position,
    tokens: Vec<Token<'s>>,
    comments: Vec<Comment<'s>>,
    errors: Vec<Diagnostic>,
    /// Parenthèses et crochets ouverts.
    groups: usize,
    /// `when` de l'instruction en cours qui choisissent entre deux valeurs, sans leur `else`.
    awaited: usize,
    /// Textes interrompus par une accolade : leur guillemet ouvrant et les groupes d'alors.
    texts: Vec<(Position, usize)>,
}

impl<'s> Lexer<'s> {
    /// Passe les espaces, les commentaires et les fins de ligne. Renvoie faux à la fin.
    fn skip_blanks(&mut self) -> bool {
        loop {
            let line_end = match self.rest.as_bytes() {
                [] => return false,
                [b' ' | b'\t', ..] => {
                    self.take(1);
                    continue;
                }
                [b'/', b'/', ..] => {
                    self.comment();
                    continue;
                }
                [b'\n', ..] => 1,
                [b'\r', b'\n', ..] => 2,
                _ => return true,
            };
            self.close_text();
            self.take(line_end);
            self.position.line += 1;
            self.position.column = 1;
            self.end_line();
        }
    }

    /// Une fin de ligne ne termine rien dans un groupe, après une virgule ou après une autre. Elle
    /// ne termine rien non plus avant l'`else` qu'attend `a when condition`.
    fn end_line(&mut self) {
        let line = self.rest.trim_start_matches([' ', '\t']);
        let word = line.split(|c: char| !is_word(c)).next().unwrap_or_default();
        if self.awaited > 0 && word == "else" {
            return;
        }
        if self.groups > 0 {
            if !LINE_WORDS.contains(&word) {
                return;
            }
            self.groups = 0;
        }
        let Some(last) = self.tokens.last() else {
            return;
        };
        if matches!(last.kind, Kind::NewLine | Kind::Fixed(",")) {
            return;
        }
        let position = last.end();
        self.awaited = 0;
        self.tokens.push(Token {
            kind: Kind::NewLine,
            raw: "",
            position,
            width: 0,
        });
    }

    /// Un texte et ses accolades tiennent sur une seule ligne.
    fn close_text(&mut self) {
        if let Some((opening, groups)) = self.texts.first().copied() {
            self.texts.clear();
            self.groups = groups;
            self.errors.push(unclosed(opening));
        }
    }

    /// Un commentaire ne doit rien cacher à la personne qui relit le source.
    fn comment(&mut self) {
        let text = match self.rest.split_once('\n') {
            Some((line, _)) => line.strip_suffix('\r').unwrap_or(line),
            None => self.rest,
        };
        let position = self.position;
        self.comments.push(Comment { text, position });
        for c in text.chars() {
            if is_misleading(c) {
                self.errors.push(unexpected_character(c, self.position));
            }
            self.position.column += 1;
        }
        self.rest = &self.rest[text.len()..];
    }

    /// Consomme `length` caractères ASCII.
    fn take(&mut self, length: usize) -> &'s str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        self.position.column += length as u32;
        taken
    }

    /// Consomme un caractère, quel que soit son nombre d'octets.
    fn take_character(&mut self) -> char {
        let c = self.rest.chars().next().unwrap_or_default();
        self.rest = &self.rest[c.len_utf8()..];
        self.position.column += 1;
        c
    }

    /// Consomme la plus longue suite de lettres, chiffres et `_`.
    fn take_word(&mut self) -> &'s str {
        let end = self.rest.find(|c| !is_word(c));
        self.take(end.unwrap_or(self.rest.len()))
    }

    /// Passe la fin d'un mot mal écrit, accents compris. Renvoie faux s'il n'y a pas de lettre.
    fn skip_letters(&mut self) -> bool {
        let start = self.rest.len();
        while self.rest.starts_with(|c| is_word(c) || c.is_alphabetic()) {
            self.take_character();
        }
        self.rest.len() < start
    }

    fn token(&mut self) -> Result<(), Diagnostic> {
        let (position, start) = (self.position, self.rest);
        let kind = match start.chars().next().unwrap_or_default() {
            '0'..='9' => self.number()?,
            'a'..='z' | 'A'..='Z' | '_' => self.word()?,
            '"' => {
                self.take(1);
                self.text(position, true)?
            }
            '}' if !self.texts.is_empty() => {
                let (opening, groups) = self.texts.pop().unwrap_or((position, 0));
                self.take(1);
                if self.groups > groups {
                    self.groups = groups;
                    self.skip_text();
                    let message = "parenthèse non refermée avant « } »";
                    return Err(Diagnostic::new(Code::MissingSymbol, position, 1, message));
                }
                self.text(opening, false)?
            }
            _ => self.symbol()?,
        };
        match kind {
            Kind::Fixed("when") if !self.starts_statement() => self.awaited += 1,
            Kind::Fixed("else") => self.awaited = self.awaited.saturating_sub(1),
            _ => {}
        }
        self.tokens.push(Token {
            kind,
            raw: &start[..start.len() - self.rest.len()],
            position,
            width: self.position.column - position.column,
        });
        Ok(())
    }

    /// Vrai si le prochain jeton commence une instruction, ou suit l'`else` qui en commence une.
    fn starts_statement(&self) -> bool {
        let is_end = |token: &Token<'_>| token.kind == Kind::NewLine;
        match &self.tokens[..] {
            [] => true,
            [.., last] if is_end(last) => true,
            [before @ .., last] => last.raw == "else" && before.last().is_none_or(is_end),
        }
    }

    /// Entier, entier en base 16, ou réel. `_` sépare deux chiffres.
    fn number(&mut self) -> Result<Kind<'s>, Diagnostic> {
        let (position, start) = (self.position, self.rest);
        let next_is_digit = |text: &str| text[1..].starts_with(|c: char| c.is_ascii_digit());
        let is_hexadecimal = start.starts_with("0x");
        let has_exponent = |word: &str| !is_hexadecimal && word.contains(['e', 'E']);
        let mut word = self.take_word();
        let mut is_real = has_exponent(word);
        if !is_real && self.rest.starts_with('.') && next_is_digit(self.rest) {
            self.take(1);
            word = self.take_word();
            is_real = true;
        }
        // Le signe d'un exposant n'est pas une lettre : `1.5e-3`.
        let is_cut = has_exponent(word) && word.ends_with(['e', 'E']);
        if is_cut && self.rest.starts_with(['+', '-']) && next_is_digit(self.rest) {
            self.take(1);
            self.take_word();
        }
        let written = &start[..start.len() - self.rest.len()];
        let width = self.position.column - position.column;
        let error = |code, message: &str, help: &str| {
            Err(Diagnostic::new(code, position, width, message).with_help(help))
        };
        let malformed = |help| error(Code::MalformedInteger, "nombre mal écrit", help);

        let bytes = written.as_bytes();
        let is_digit = |byte: Option<&u8>| match is_hexadecimal {
            true => byte.is_some_and(u8::is_ascii_hexdigit),
            false => byte.is_some_and(u8::is_ascii_digit),
        };
        let separators = (1..bytes.len()).filter(|&at| bytes[at] == b'_');
        let mut separators = separators.map(|at| [bytes.get(at - 1), bytes.get(at + 1)]);
        if separators.any(|around| !around.into_iter().all(is_digit)) {
            return malformed("un « _ » se place entre deux chiffres, comme 1_000");
        }
        let digits = written.replace('_', "");
        if is_real {
            return match digits.parse::<f64>() {
                Ok(value) if value.is_finite() => Ok(Kind::Real(value)),
                Ok(_) => {
                    let help = "les réels vont jusqu'à environ 1.8e308";
                    error(Code::IntegerOutOfRange, "réel trop grand", help)
                }
                Err(_) => malformed("un réel s'écrit comme 12.5 ou 1.5e-3"),
            };
        }
        let parsed = match (digits.strip_prefix("0x"), digits.strip_prefix("0b")) {
            (Some(digits), _)
                if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                u64::from_str_radix(digits, 16)
            }
            (Some(_), _) => {
                return malformed("après 0x viennent des chiffres de 0 à 9 et de a à f");
            }
            (_, Some(digits))
                if !digits.is_empty() && digits.bytes().all(|b| matches!(b, b'0' | b'1')) =>
            {
                u64::from_str_radix(digits, 2)
            }
            (_, Some(_)) => return malformed("après 0b viennent des 0 et des 1"),
            _ if !digits.bytes().all(|b| b.is_ascii_digit()) => {
                return malformed("séparez le nombre du mot qui le suit");
            }
            _ if digits.len() > 1 && digits.starts_with('0') => {
                return malformed("retirez les zéros en tête");
            }
            _ => digits.parse(),
        };
        match parsed {
            Ok(value) if value <= i64::MIN.unsigned_abs() => Ok(Kind::Integer(value)),
            _ => {
                let message = format!("entier supérieur au maximum {}", i64::MAX);
                let help = "les entiers tiennent sur 64 bits, signe compris";
                error(Code::IntegerOutOfRange, &message, help)
            }
        }
    }

    fn word(&mut self) -> Result<Kind<'s>, Diagnostic> {
        let position = self.position;
        let word = self.take_word();
        if let Some(c) = self.rest.chars().next().filter(|c| c.is_alphabetic()) {
            let error = unexpected_character(c, self.position);
            self.skip_letters();
            return Err(error);
        }
        if word.len() > MAX_WORD_CHARS {
            let message = format!("mot de plus de {MAX_WORD_CHARS} caractères");
            let width = word.len() as u32;
            return Err(Diagnostic::new(Code::WordTooLong, position, width, message));
        }
        let mut reserved = RESERVED_WORDS.into_iter();
        Ok(match reserved.find(|reserved| *reserved == word) {
            Some(reserved) => Kind::Fixed(reserved),
            None if word.starts_with(|c: char| c.is_ascii_uppercase()) => Kind::TypeName(word),
            None => Kind::Name(word),
        })
    }

    /// La suite d'un texte, après son guillemet ouvrant ou après l'accolade d'un calcul.
    fn text(&mut self, opening: Position, is_first: bool) -> Result<Kind<'s>, Diagnostic> {
        let inside = self.rest;
        let is_last = loop {
            let position = self.position;
            match self.rest.as_bytes() {
                [b'"', ..] => break true,
                [b'{', ..] => break false,
                [] | [b'\n', ..] | [b'\r', b'\n', ..] => return Err(unclosed(opening)),
                [b'}', ..] => {
                    self.skip_text();
                    let message = "« } » dans un texte";
                    let error = Diagnostic::new(Code::UnknownEscape, position, 1, message);
                    return Err(error.with_help("une accolade s'écrit \\{ ou \\} dans un texte"));
                }
                [b'\\', ..] => {
                    let Some((_, length)) = read_escape(&self.rest[1..]) else {
                        self.skip_text();
                        let message = "« \\ » suivi d'une écriture inconnue";
                        let error = Diagnostic::new(Code::UnknownEscape, position, 1, message);
                        return Err(error.with_help(
                            "les écritures connues sont \\\" \\\\ \\{ \\} \\n \\r \\t et \\u{e9}",
                        ));
                    };
                    self.take(1 + length);
                }
                _ => {
                    let c = self.take_character();
                    if !is_allowed_in_text(c) {
                        self.skip_text();
                        let error = unexpected_character(c, position);
                        return Err(match c {
                            '\t' => error.with_help("dans un texte, une tabulation s'écrit \\t"),
                            _ => error,
                        });
                    }
                }
            }
        };
        let written = &inside[..inside.len() - self.rest.len()];
        self.take(1);
        if !is_last {
            self.texts.push((opening, self.groups));
        }
        let part = match (is_first, is_last) {
            (true, true) => Part::Whole,
            (true, false) => Part::Start,
            (false, false) => Part::Middle,
            (false, true) => Part::End,
        };
        Ok(Kind::Text(written, part))
    }

    /// Après une faute dans un texte, va à son guillemet fermant ou à la fin de la ligne.
    fn skip_text(&mut self) {
        while let Some(c) = self.rest.chars().next().filter(|&c| c != '\n') {
            self.take_character();
            match c {
                '\\' if self.rest.starts_with('"') => {
                    self.take(1);
                }
                '"' => return,
                _ => {}
            }
        }
    }

    fn symbol(&mut self) -> Result<Kind<'s>, Diagnostic> {
        let mut known = SYMBOLS.into_iter();
        let Some(symbol) = known.find(|symbol| self.rest.starts_with(symbol)) else {
            let error =
                unexpected_character(self.rest.chars().next().unwrap_or_default(), self.position);
            if !self.skip_letters() {
                self.take_character();
            }
            return Err(error);
        };
        self.take(symbol.len());
        match symbol {
            "(" | "[" => self.groups += 1,
            ")" | "]" => self.groups = self.groups.saturating_sub(1),
            _ => {}
        }
        Ok(Kind::Fixed(symbol))
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn unclosed(opening: Position) -> Diagnostic {
    let message = "texte sans guillemet fermant sur sa ligne";
    let error = Diagnostic::new(Code::UnclosedText, opening, 1, message);
    error.with_help("un guillemet dans un texte s'écrit \\\", une accolade \\{")
}

fn unexpected_character(c: char, position: Position) -> Diagnostic {
    let message = if c.is_ascii_graphic() || c.is_alphanumeric() {
        format!("caractère inattendu « {c} »")
    } else {
        format!("caractère inattendu U+{:04X}", c as u32)
    };
    let help = match c {
        ';' => "une instruction finit avec sa ligne, sans « ; »",
        '{' | '}' => "un bloc commence à la ligne et finit par « end »",
        '&' => "« et » s'écrit and",
        '|' => "« ou » s'écrit or",
        '!' => "« non » s'écrit not, et « différent » !=",
        '\r' => "retour chariot isolé, une ligne se termine par LF ou CR LF",
        '\'' | '`' | '“' | '”' | '„' | '«' | '»' => {
            "un texte s'écrit entre guillemets droits, comme \"Durée\""
        }
        '\u{A0}' | '\u{202F}' => "espace insécable, remplacez-la par une espace ordinaire",
        _ if is_misleading(c) => {
            "ce caractère invisible peut fausser l'affichage du source, retirez-le"
        }
        _ if c.is_alphabetic() => "un nom s'écrit avec des lettres sans accent, des chiffres et _",
        _ => "les symboles de NOVA sont : , . ( ) [ ] + - * / % = != < <= > >=",
    };
    Diagnostic::new(Code::UnexpectedCharacter, position, 1, message).with_help(help)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<Token<'_>> {
        tokenize(text, 0).expect("jetons valides").tokens
    }

    /// Jetons tels qu'ils sont écrits. Une fin de ligne devient `;`.
    fn written(text: &str) -> String {
        let tokens = tokens(text);
        let raw = tokens.iter().map(|token| match token.kind {
            Kind::NewLine => ";",
            Kind::End => "$",
            _ => token.raw,
        });
        raw.collect::<Vec<_>>().join(" ")
    }

    fn failures(text: &str) -> Vec<(&'static str, u32, u32)> {
        let errors = tokenize(text, 0).expect_err("refus attendu");
        let place = |error: Diagnostic| {
            let Position { line, column, .. } = error.position;
            (error.code.as_str(), line, column)
        };
        errors.into_iter().map(place).collect()
    }

    #[test]
    fn a_line_ends_an_instruction() {
        for (text, expected) in [
            ("x is 1\n\n  // rien\n\ty", "x is 1 ; y ; $"),
            ("(1\n+ 2)\nf 3,\r\n4", "( 1 + 2 ) ; f 3 , 4 ; $"),
            ("[\n1,\n2\n]\n", "[ 1 , 2 ] ; $"),
            ("x is a when b\n  else c\ny", "x is a when b else c ; y ; $"),
            (
                "when b\nelse when c\nelse\nend",
                "when b ; else when c ; else ; end ; $",
            ),
            ("x is a when b\ny", "x is a when b ; y ; $"),
            // Ces mots commencent toujours une ligne : la parenthèse oubliée ne va pas plus loin.
            ("(1\nend\n", "( 1 ; end ; $"),
            ("// seul", "$"),
            ("", "$"),
        ] {
            assert_eq!(written(text), expected, "{text:?}");
        }
    }

    #[test]
    fn numbers_have_one_reading() {
        for (text, expected) in [
            ("0", Kind::Integer(0)),
            ("1_000_000", Kind::Integer(1_000_000)),
            ("0xFf", Kind::Integer(255)),
            ("0b1010_0001", Kind::Integer(161)),
            ("0x1e3", Kind::Integer(0x1e3)),
            ("9223372036854775808", Kind::Integer(1 << 63)),
            ("12.5", Kind::Real(12.5)),
            ("1.5e-3", Kind::Real(0.0015)),
            ("2e3", Kind::Real(2000.0)),
            ("2e-3", Kind::Real(0.002)),
        ] {
            let first = tokens(text)[0];
            assert_eq!(
                (first.kind, first.width),
                (expected, text.len() as u32),
                "{text}"
            );
        }
        assert_eq!(written("12.length"), "12 . length ; $");
        for (text, code) in [
            ("007", "N202"),
            ("12abc", "N202"),
            ("1__0", "N202"),
            ("1_", "N202"),
            ("0x", "N202"),
            ("0xG", "N202"),
            ("0b", "N202"),
            ("0b12", "N202"),
            ("1.5e", "N202"),
            ("9223372036854775809", "N203"),
            ("1e999", "N203"),
        ] {
            assert_eq!(failures(text), [(code, 1, 1)], "{text}");
        }
    }

    #[test]
    fn a_text_may_contain_calculations() {
        let text = r#""a{x : f "b"} c{1}""#;
        assert_eq!(written(text), r#""a{ x : f "b" } c{ 1 }" ; $"#);
        let parts = tokens(text)
            .into_iter()
            .filter_map(|token| match token.kind {
                Kind::Text(written, part) => Some((written, part)),
                _ => None,
            });
        let expected = [
            ("a", Part::Start),
            ("b", Part::Whole),
            (" c", Part::Middle),
            ("", Part::End),
        ];
        assert_eq!(parts.collect::<Vec<_>>(), expected);
        let written = r#"é \" \\ \{ \} \n\t \u{e9}"#;
        assert_eq!(unescape(written), "é \" \\ { } \n\t é");
    }

    #[test]
    fn a_faulty_text_is_located() {
        for (text, place) in [
            ("\"abc", ("N205", 1, 1)),
            ("x is \"a{1\n2", ("N205", 1, 6)),
            ("\"a}\"", ("N206", 1, 3)),
            (r#""\q""#, ("N206", 1, 2)),
            (r#""\u{110000}""#, ("N206", 1, 2)),
            (r#""\u{+1}""#, ("N206", 1, 2)),
            ("\"a\tb\"", ("N201", 1, 3)),
            ("\"{(1}\"", ("N302", 1, 5)),
        ] {
            assert_eq!(failures(text), [place], "{text}");
        }
    }

    #[test]
    fn every_faulty_line_is_reported() {
        let text = "x is 1;\ny is été\nz is a & b\n";
        let expected = [("N201", 1, 7), ("N201", 2, 6), ("N201", 3, 8)];
        assert_eq!(failures(text), expected);
        assert_eq!(failures(&"?\n".repeat(50)).len(), MAX_ERRORS);
    }

    #[test]
    fn positions_are_the_same_with_lf_and_crlf() {
        let places = |text| -> Vec<_> {
            let tokens = tokens(text).into_iter();
            tokens.map(|token| (token.position, token.width)).collect()
        };
        let unix = "x is 6\n\tx : show\n";
        assert_eq!(places(unix), places(&unix.replace('\n', "\r\n")));
    }
}
