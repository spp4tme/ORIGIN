//! Présentation d'un source : retrait, espaces et fins de ligne. Le contrat est
//! `docs/PRESENTER.md`.
//!
//! Le travail part des jetons et des commentaires, pas de l'arbre, qui ne garde pas ces derniers.

use std::iter::Peekable;
use std::vec::IntoIter;

use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Comment, MAX_SOURCE_BYTES, Token, TokenKind, decode, tokenize_with_comments};
use crate::parser;
use TokenKind::{EndOfFile, Fixed, Integer, Name, Text};

const INDENT: &str = "    ";

/// Ce qu'un source contient, espaces et fins de ligne à part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item<'s> {
    Token(TokenKind<'s>),
    /// Barres comprises.
    Comment(&'s str),
}

/// Le même source, bien présenté. Il suffit que sa grammaire soit respectée.
pub fn format(source: &[u8]) -> Result<String, Diagnostic> {
    let text = decode(source, 0)?;
    let items = read(text)?;
    let mut layout = Layout::default();
    for &(item, position) in &items {
        layout.add(item, position.line);
    }
    let formatted = layout.finish();
    let only_items = |items: Vec<(_, _)>| items.into_iter().map(|(item, _)| item).collect();
    let before: Vec<Item> = only_items(items);
    let after: Result<Vec<Item>, _> = read(&formatted).map(only_items);
    assert_eq!(after.as_ref(), Ok(&before), "défaut de la présentation");
    if formatted.len() > MAX_SOURCE_BYTES {
        let message = format!("bien présenté, ce source dépasserait {MAX_SOURCE_BYTES} octets");
        return Err(Diagnostic::new(
            Code::SourceTooLarge,
            Position::START,
            0,
            message,
        ));
    }
    Ok(formatted)
}

/// Première ligne qui n'est pas présentée comme le ferait [`format`], s'il y en a une.
pub fn check_format(source: &[u8]) -> Result<(), Diagnostic> {
    match_layout(source, &format(source)?)
}

/// Première ligne d'un source qui n'est pas celle de sa version bien présentée.
pub(crate) fn match_layout(source: &[u8], formatted: &str) -> Result<(), Diagnostic> {
    let text = std::str::from_utf8(source).unwrap_or_default();
    if text == formatted {
        return Ok(());
    }
    let (mut actual, mut expected) = (text.split('\n'), formatted.split('\n'));
    let mut line = 1;
    let (found, wanted) = loop {
        match (actual.next(), expected.next()) {
            (found, wanted) if found != wanted => break (found, wanted),
            _ => line += 1,
        }
    };
    let help = match (found, wanted) {
        (Some(found), _) if found.starts_with('\u{FEFF}') => {
            "le fichier commence par une marque d'ordre inutile".to_string()
        }
        (Some(found), Some(wanted)) if found.strip_suffix('\r') == Some(wanted) => {
            "cette ligne finit par CR LF, LF suffit".to_string()
        }
        (None, _) => "il manque une fin de ligne".to_string(),
        (_, None | Some("")) => "cette ligne vide ou ces espaces sont en trop".to_string(),
        (_, Some(wanted)) => format!("attendu : {}", wanted.trim_start()),
    };
    let position = Position {
        line,
        ..Position::START
    };
    let error = Diagnostic::new(Code::WrongLayout, position, 1, "présentation à revoir");
    Err(error.with_help(help))
}

/// Jetons et commentaires, dans l'ordre du source.
fn read(text: &str) -> Result<Vec<(Item<'_>, Position)>, Diagnostic> {
    let (tokens, comments) = tokenize_with_comments(text)?;
    parser::parse(&tokens)?;
    let mut comments = comments.into_iter().peekable();
    let mut items = Vec::new();
    for token in tokens {
        take_before(&mut comments, &token, &mut items);
        if token.kind != EndOfFile {
            items.push((Item::Token(token.kind), token.position));
        }
    }
    Ok(items)
}

/// Prend les commentaires placés avant ce jeton. La fin du fichier les prend tous.
fn take_before<'s>(
    comments: &mut Peekable<IntoIter<Comment<'s>>>,
    token: &Token,
    items: &mut Vec<(Item<'s>, Position)>,
) {
    let place = |position: Position| (position.line, position.column);
    let is_before = |comment: &Comment| {
        token.kind == EndOfFile || place(comment.position) < place(token.position)
    };
    while let Some(comment) = comments.next_if(is_before) {
        items.push((Item::Comment(comment.text), comment.position));
    }
}

/// Texte en cours d'écriture.
#[derive(Default)]
struct Layout<'s> {
    text: String,
    /// Dernier élément écrit, et sa ligne dans le source.
    previous: Option<(Item<'s>, u32)>,
    blocks: usize,
    /// Parenthèses et crochets ouverts.
    groups: usize,
    /// Une instruction est commencée et pas finie.
    in_statement: bool,
    /// Le dernier signe n'a qu'un opérande, il s'y colle.
    after_sign: bool,
}

/// Ce qui sépare deux éléments.
enum Gap {
    Nothing,
    Space,
    /// Fin de ligne, puis ce retrait.
    Line(usize),
    /// Même chose, avec une ligne vide entre les deux.
    BlankLine(usize),
}

impl<'s> Layout<'s> {
    fn add(&mut self, item: Item<'s>, line: u32) {
        if item == Item::Token(Fixed("}")) {
            self.blocks -= 1;
        }
        match self.gap(item, line) {
            Gap::Nothing => {}
            Gap::Space => self.text.push(' '),
            Gap::Line(depth) => self.start_line(1, depth),
            Gap::BlankLine(depth) => self.start_line(2, depth),
        }
        match item {
            Item::Comment(text) | Item::Token(Fixed(text) | Name(text)) => self.text += text,
            Item::Token(Integer(value)) => self.text += &value.to_string(),
            Item::Token(Text(written)) => self.text.extend(["\"", written, "\""]),
            Item::Token(EndOfFile) => {}
        }
        if let Item::Token(token) = item {
            self.after_sign =
                matches!(token, Fixed("-" | "!")) && !self.previous.is_some_and(ends_operand);
            self.in_statement = match token {
                Fixed("{" | "}") => false,
                Fixed(";") => self.groups > 0,
                _ => true,
            };
            match token {
                Fixed("{") => self.blocks += 1,
                Fixed("(" | "[") => self.groups += 1,
                Fixed(")" | "]") => self.groups -= 1,
                _ => {}
            }
        }
        self.previous = Some((item, line));
    }

    fn start_line(&mut self, ends: usize, depth: usize) {
        self.text += &"\n".repeat(ends);
        self.text += &INDENT.repeat(depth);
    }

    fn gap(&self, item: Item, line: u32) -> Gap {
        let Some((previous, previous_line)) = self.previous else {
            return Gap::Nothing;
        };
        let is_new_line = line > previous_line;
        let after_comment = matches!(previous, Item::Comment(_));
        let Item::Token(token) = item else {
            return match () {
                _ if !is_new_line => Gap::Space,
                _ if self.in_statement => Gap::Line(self.blocks + 1),
                _ => self.between_statements(previous, line - previous_line),
            };
        };
        let opening = previous == Item::Token(Fixed("{"));
        match token {
            Fixed("}") if opening => Gap::Nothing,
            Fixed("}") => Gap::Line(self.blocks),
            Fixed("else") if !after_comment => Gap::Space,
            Fixed("{") if !after_comment => Gap::Space,
            Fixed("else" | "{") => Gap::Line(self.blocks),
            _ if !self.in_statement => self.between_statements(previous, line - previous_line),
            Fixed(")" | "]") if is_new_line => Gap::Line(self.blocks),
            _ if is_new_line && previous != Item::Token(Fixed("else")) => {
                Gap::Line(self.blocks + 1)
            }
            _ if self.is_joined(previous, token) => Gap::Nothing,
            _ => Gap::Space,
        }
    }

    /// Une ligne vide du source est gardée, sauf au début d'un bloc.
    fn between_statements(&self, previous: Item, lines: u32) -> Gap {
        if lines > 1 && previous != Item::Token(Fixed("{")) {
            Gap::BlankLine(self.blocks)
        } else {
            Gap::Line(self.blocks)
        }
    }

    /// Aucune espace entre ces deux éléments d'une même instruction.
    fn is_joined(&self, previous: Item, token: TokenKind) -> bool {
        let is_function = matches!(previous, Item::Token(Name(_) | Fixed("print")));
        match token {
            Fixed("," | ";" | ":" | ")" | "]" | ".") => true,
            _ if self.after_sign => true,
            _ if matches!(previous, Item::Token(Fixed("(" | "[" | "."))) => true,
            Fixed("(") => is_function,
            Fixed("[") => ends_operand((previous, 0)),
            _ => false,
        }
    }

    fn finish(mut self) -> String {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text
    }
}

/// Vrai si une valeur finit ici : un `-` qui suit est une soustraction, un crochet un indice.
fn ends_operand((item, _): (Item, u32)) -> bool {
    matches!(
        item,
        Item::Token(Name(_) | Integer(_) | Text(_) | Fixed(")" | "]" | "true" | "false"))
    )
}
