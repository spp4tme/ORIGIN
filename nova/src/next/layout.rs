//! Présentation d'un source moderne : retrait, espaces et lignes vides. Comme pour l'édition
//! historique, le travail part des jetons et des commentaires, et rien n'est perdu.
//!
//! Les coupures de ligne à l'intérieur d'une instruction et les lignes vides restent le choix
//! de l'auteur.

use super::lexer::{Kind, Part, Token, tokenize};
use super::{MAX_SOURCE_BYTES, parser};
use crate::diagnostic::Diagnostic;
use crate::lexer::{Comment, decode_within};

const INDENT: &str = "    ";

/// Le même source, bien présenté. Il suffit que sa grammaire soit respectée.
pub fn format(source: &[u8]) -> Result<String, Vec<Diagnostic>> {
    let text = decode_within(source, 0, MAX_SOURCE_BYTES).map_err(|error| vec![error])?;
    let read = tokenize(text, 0)?;
    let (_, calls) = parser::parse_with_calls(&read.tokens)?;
    let formatted = Layout::new(&read.tokens, &read.comments, &calls).write();
    let again = tokenize(&formatted, 0).map(|again| content(&again.tokens, &again.comments));
    let before = content(&read.tokens, &read.comments);
    assert_eq!(again.as_ref(), Ok(&before), "défaut de la présentation");
    Ok(formatted)
}

/// Ce qu'un source contient, sans la place de chaque élément.
fn content(tokens: &[Token<'_>], comments: &[Comment<'_>]) -> Vec<String> {
    let tokens = tokens.iter().map(|token| match token.kind {
        Kind::NewLine => "\n".to_string(),
        _ => token.raw.to_string(),
    });
    let comments = comments
        .iter()
        .map(|comment| comment.text.trim_end().to_string());
    tokens.chain(comments).collect()
}

/// Un bloc ouvert. Dans `inspect`, chaque cas a le sien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Plain,
    Inspect,
    Case,
}

struct Layout<'t, 's> {
    tokens: &'t [Token<'s>],
    comments: &'t [Comment<'s>],
    /// Rang de chaque « : » qui commence une instruction.
    calls: &'t [usize],
    text: String,
    blocks: Vec<Block>,
    /// Bloc qu'ouvre l'instruction en cours, une fois finie.
    opened: Option<Block>,
    /// Retrait de la première ligne de l'instruction en cours.
    indent: usize,
    /// Dernière ligne du source déjà écrite.
    line: u32,
}

impl<'t, 's> Layout<'t, 's> {
    fn new(tokens: &'t [Token<'s>], comments: &'t [Comment<'s>], calls: &'t [usize]) -> Self {
        Layout {
            tokens,
            comments,
            calls,
            text: String::new(),
            blocks: Vec::new(),
            opened: None,
            indent: 0,
            line: 0,
        }
    }

    fn write(mut self) -> String {
        let mut starts_statement = true;
        for (at, token) in self.tokens.iter().enumerate() {
            if token.kind == Kind::NewLine {
                starts_statement = true;
                continue;
            }
            self.comments_before(at, starts_statement);
            if token.kind == Kind::End {
                break;
            }
            if token.position.line == self.line {
                if self.has_space_before(at) {
                    self.text.push(' ');
                }
            } else {
                let indent = self.indent_of(at, starts_statement);
                self.new_line(token.position.line, indent);
            }
            self.text.push_str(token.raw);
            starts_statement = false;
        }
        self.text.push('\n');
        self.text
    }

    /// Écrit les commentaires placés avant ce jeton.
    fn comments_before(&mut self, at: usize, starts_statement: bool) {
        let next = &self.tokens[at];
        let place = |line: u32, column: u32| (line, column);
        while let Some((comment, rest)) = self.comments.split_first() {
            let position = comment.position;
            let is_before = next.kind == Kind::End
                || place(position.line, position.column)
                    < place(next.position.line, next.position.column);
            if !is_before {
                return;
            }
            self.comments = rest;
            if position.line == self.line {
                self.text.push(' ');
            } else {
                let indent = self.indent_of_comment(at, starts_statement);
                self.new_line(position.line, indent);
            }
            self.text.push_str(comment.text.trim_end());
        }
    }

    /// Commence une ligne, après une ligne vide si le source en avait au moins une.
    fn new_line(&mut self, line: u32, indent: usize) {
        if !self.text.is_empty() {
            self.text.push('\n');
            if line > self.line + 1 {
                self.text.push('\n');
            }
        }
        self.text.push_str(&INDENT.repeat(indent));
        self.line = line;
    }

    /// Retrait d'une ligne qui commence par ce jeton. Tient à jour les blocs ouverts.
    fn indent_of(&mut self, at: usize, starts_statement: bool) -> usize {
        let word = self.tokens[at].raw;
        if !starts_statement {
            return self.indent + usize::from(!matches!(word, ")" | "]"));
        }
        if self.continues(at) {
            return self.indent + 1;
        }
        self.blocks.extend(self.opened.take());
        self.close(word);
        self.indent = match word {
            "else" if self.blocks.last() == Some(&Block::Plain) => self.blocks.len() - 1,
            _ => self.blocks.len(),
        };
        self.opened = match word {
            "case" => Some(Block::Case),
            "else" if self.blocks.last() == Some(&Block::Inspect) => Some(Block::Case),
            "inspect" => Some(Block::Inspect),
            "when" | "while" | "each" | "shape" | "choice" => Some(Block::Plain),
            _ => parser::is_rule(self.tokens, at).then_some(Block::Plain),
        };
        self.indent
    }

    /// Vrai si la ligne qui commence à ce jeton prolonge la précédente.
    fn continues(&self, at: usize) -> bool {
        let is_new = || self.calls.contains(&at) || parser::is_rule(self.tokens, at);
        self.tokens[at].raw == ":" && !is_new()
    }

    /// Ferme les blocs que termine ce mot.
    fn close(&mut self, word: &str) {
        if matches!(word, "case" | "else" | "end") && self.blocks.last() == Some(&Block::Case) {
            self.blocks.pop();
        }
        if word == "end" {
            self.blocks.pop();
        }
    }

    /// Un commentaire seul sur sa ligne s'aligne sur ce qui le suit, sauf avant la fin d'un
    /// bloc, dont il fait partie.
    fn indent_of_comment(&self, at: usize, starts_statement: bool) -> usize {
        let word = self.tokens[at].raw;
        if !starts_statement || self.continues(at) {
            return self.indent + 1;
        }
        let inside = self.blocks.len() + usize::from(self.opened.is_some());
        let is_last = self.opened.is_none() && self.blocks.last() == Some(&Block::Case)
            || self.opened == Some(Block::Case);
        match word {
            "case" | "else" if is_last => inside - 1,
            "else" => inside.saturating_sub(1),
            _ => inside,
        }
    }

    /// Vrai si le jeton à ce rang nomme l'opération d'une étape, donc suivie de ses valeurs.
    fn names_operation(&self, at: usize) -> bool {
        let is_name = |at: usize| matches!(self.tokens[at].kind, Kind::Name(_));
        let follows = |at: usize, word: &str| at > 0 && self.tokens[at - 1].raw == word;
        let has_module = || follows(at, ".") && is_name(at - 2) && follows(at - 2, ":");
        is_name(at) && (follows(at, ":") || has_module())
    }

    fn has_space_before(&self, at: usize) -> bool {
        let (before, next) = (&self.tokens[at - 1], &self.tokens[at]);
        let opens = matches!(before.raw, "(" | "[" | ".")
            || matches!(before.kind, Kind::Text(_, Part::Start | Part::Middle));
        let closes = matches!(next.raw, ")" | "]" | "," | ".")
            || matches!(next.kind, Kind::Text(_, Part::Middle | Part::End));
        // `values[0]` lit une case, `ok [1]` donne une liste à un cas.
        let is_index = next.raw == "[" && before.end() == next.position;
        let is_sign = before.raw == "-"
            && (at < 2 || !ends_value(&self.tokens[at - 2]) || self.names_operation(at - 2));
        !opens && !closes && !is_index && !is_sign
    }
}

/// Vrai si une valeur peut finir par ce jeton : le `-` qui le suit est alors une soustraction, sauf
/// après le nom d'une opération.
fn ends_value(token: &Token<'_>) -> bool {
    match token.kind {
        Kind::Fixed(word) => matches!(word, ")" | "]" | "true" | "false"),
        Kind::Text(_, part) => matches!(part, Part::Whole | Part::End),
        Kind::Name(_) | Kind::TypeName(_) | Kind::Integer(_) | Kind::Real(_) => true,
        Kind::NewLine | Kind::End => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(source: &str, expected: &str) {
        let formatted = format(source.as_bytes()).expect("source accepté");
        assert_eq!(formatted, expected);
        assert_eq!(format(formatted.as_bytes()).as_deref(), Ok(expected));
    }

    #[test]
    fn blocks_are_indented_and_spaces_are_regular() {
        check(
            "nova next\n\n\n\nn int:f  gives int\nwhen n>0//a\ngive -n+(-1)\nelse\ngive values [0]\nend\nend",
            "nova next\n\nn int : f gives int\n    when n > 0 //a\n        give -n + (-1)\n    else\n        give values [0]\n    end\nend\n",
        );
    }

    #[test]
    fn each_case_has_its_own_block() {
        check(
            "nova next\ninspect x\n// un\ncase some v\nv:show\n// deux\ncase none\n// fin\nend\n",
            "nova next\ninspect x\n    // un\n    case some v\n        v : show\n    // deux\n    case none\n        // fin\nend\n",
        );
    }

    #[test]
    fn a_calculation_may_continue_on_the_next_lines() {
        check(
            "nova next\nx\n:keep (n gives n>1) // b\n// c\n:map f\nvalues is [1,\n2,\n3\n]\n",
            "nova next\nx\n    : keep (n gives n > 1) // b\n    // c\n    : map f\nvalues is [1,\n    2,\n    3\n]\n",
        );
    }

    #[test]
    fn a_call_without_a_value_is_its_own_line() {
        check(
            "nova next\nwhen a\nb\nend\n: net.halt\ninspect e\ncase quiet\n:net.halt\nend\nx\n:f\n",
            "nova next\nwhen a\n    b\nend\n: net.halt\ninspect e\n    case quiet\n        : net.halt\nend\nx\n    : f\n",
        );
    }

    #[test]
    fn a_sign_touches_its_number() {
        check(
            "nova next\nx is v:between - 1,- 2\ny is a -b - (- 3)\nz is v:m.f -  c -1\n",
            "nova next\nx is v : between -1, -2\ny is a - b - (-3)\nz is v : m.f -c - 1\n",
        );
    }

    #[test]
    fn a_text_keeps_every_character() {
        check(
            "nova next\n\"a  {x:f  1}  b{ y }\":show\n",
            "nova next\n\"a  {x : f 1}  b{y}\" : show\n",
        );
    }
}
