//! Suite de cas qui vérifie une bibliothèque NOVA. Le contrat est `docs/TESTER.md`.
//!
//! Une suite ne contient que des valeurs. La lire n'exécute rien et n'ouvre aucun fichier.

use std::fmt;

use nova_vm::DEFAULT_BUDGET;

use crate::ast::Program;
use crate::call::{Call, Outcome, Refusal, Value, shown};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Token, TokenKind, decode, tokenize_suite, unescape};
use crate::parser::{Parser, unexpected};
use crate::project::Unreadable;

pub const MAX_CASES: usize = 1_000;

/// Erreurs par lesquelles une fonction acceptée peut finir.
const FAILURES: [&str; 4] = ["N501", "N502", "N503", "B301"];

/// Au-delà, un cas n'est montré qu'en partie.
const MAX_SHOWN_CHARS: usize = 100;

/// Suite bien écrite, pas encore comparée à son source.
#[derive(Clone, Debug)]
pub struct Suite {
    source: String,
    source_place: Place,
    cases: Vec<Case>,
}

#[derive(Clone, Debug)]
struct Case {
    function: String,
    values: Vec<Value>,
    expected: Reply,
    budget: u64,
    call_place: Place,
    reply_place: Place,
}

/// Réponse attendue, ou obtenue. Deux réponses de types différents ne sont jamais égales.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Value(Value),
    Failure(&'static str),
}

/// Cas accepté : la fonction existe et ces valeurs lui conviennent.
#[derive(Clone, Copy, Debug)]
pub struct Check<'p> {
    call: Call<'p>,
    case: &'p Case,
}

/// Ce que donne un cas.
#[derive(Clone, Debug)]
pub struct Verdict {
    pub steps: u64,
    pub reply: Reply,
    /// Endroit de la suite où la réponse diffère.
    pub mismatch: Option<Diagnostic>,
    /// Endroit du source où le calcul s'est arrêté.
    pub stop: Option<Diagnostic>,
}

/// Morceau de la suite, montré avec une erreur.
#[derive(Clone, Copy, Debug)]
struct Place {
    position: Position,
    width: u32,
}

impl Place {
    /// Du premier jeton au dernier, ou le premier seul s'ils ne sont pas sur la même ligne.
    fn between(first: Token, last: Token) -> Place {
        let (position, end) = (first.position, last.end());
        let width = if end.line == position.line {
            end.column - position.column
        } else {
            first.width
        };
        Place { position, width }
    }

    fn refuse(self, code: Code, message: String, help: Option<String>) -> Diagnostic {
        Diagnostic {
            help,
            ..Diagnostic::new(code, self.position, self.width, message)
        }
    }
}

impl Suite {
    pub fn read(content: &[u8]) -> Result<Suite, Diagnostic> {
        let tokens = tokenize_suite(decode(content, 0)?)?;
        let mut parser = Parser::new(&tokens);
        let (source, source_place) = source(&mut parser)?;
        let (mut cases, mut budget) = (Vec::new(), DEFAULT_BUDGET);
        while parser.peek().kind != TokenKind::EndOfFile {
            let word = parser.advance();
            let name = match (word.kind, parser.peek().kind) {
                (TokenKind::Name("source"), TokenKind::Text(_)) => {
                    let message = "une suite n'a qu'un source, écrit en premier";
                    return Err(misplaced(Code::MisplacedSource, word, message));
                }
                (TokenKind::Name("budget"), next) if next != TokenKind::Fixed("(") => {
                    budget = steps(&mut parser)?;
                    continue;
                }
                (TokenKind::Name(name), _) => name,
                _ => {
                    let error = unexpected(Code::ExpectedStatement, "cas attendu", word);
                    return Err(error.with_help("par exemple duree(30, 4, 12) == 96;"));
                }
            };
            if cases.len() == MAX_CASES {
                let message = format!("plus de {MAX_CASES} cas");
                let error = misplaced(Code::WrongCaseCount, word, &message);
                return Err(error.with_help("répartissez-les en plusieurs suites"));
            }
            cases.push(case(&mut parser, word, name, budget)?);
        }
        if cases.is_empty() {
            let error = misplaced(Code::WrongCaseCount, parser.peek(), "aucun cas à vérifier");
            return Err(error.with_help("par exemple duree(30, 4, 12) == 96;"));
        }
        Ok(Suite {
            source,
            source_place,
            cases,
        })
    }

    /// Chemin du source, à partir du dossier de la suite.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Erreur à montrer quand ce source ne se lit pas.
    pub fn unreadable_source(&self, reason: Unreadable) -> Diagnostic {
        let Unreadable { message, help, .. } = reason;
        self.source_place
            .refuse(Code::MisplacedSource, message, help)
    }

    /// Contrôle chaque cas avant d'en exécuter un seul.
    pub fn prepare<'p>(&'p self, program: &'p Program) -> Result<Vec<Check<'p>>, Diagnostic> {
        let prepare = |case: &'p Case| {
            let refuse = |place: Place| {
                move |refusal: Refusal| place.refuse(refusal.code, refusal.message, refusal.help)
            };
            let function = program.function(&case.function);
            let function = function.map_err(refuse(case.call_place))?;
            let call = function.prepare(&case.values);
            let call = call.map_err(refuse(case.call_place))?;
            if let Reply::Value(value) = &case.expected {
                let fits = function.check_result(value);
                fits.map_err(refuse(case.reply_place))?;
            }
            Ok(Check { call, case })
        };
        self.cases.iter().map(prepare).collect()
    }
}

impl Check<'_> {
    pub fn run(&self) -> Verdict {
        let Outcome { result, steps } = self.call.run(self.case.budget);
        let (reply, stop) = match result {
            Ok(value) => (Reply::Value(value), None),
            Err(error) => (Reply::Failure(error.code.as_str()), Some(error)),
        };
        let expected = &self.case.expected;
        let mismatch = (reply != *expected).then(|| {
            let message = format!("{expected} attendu, {reply} obtenu");
            let place = self.case.reply_place;
            place.refuse(Code::UnexpectedReply, message, None)
        });
        Verdict {
            steps,
            reply,
            mismatch,
            stop,
        }
    }
}

/// Le cas, comme il s'écrit dans une suite.
impl fmt::Display for Check<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Case {
            function, values, ..
        } = self.case;
        let values: Vec<_> = values.iter().map(Value::literal).collect();
        let call = format!("{function}({})", values.join(", "));
        write!(
            formatter,
            "{} == {}",
            shown(&call, MAX_SHOWN_CHARS),
            self.case.expected
        )
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reply::Value(value) => formatter.write_str(&shown(&value.literal(), MAX_SHOWN_CHARS)),
            Reply::Failure(code) => write!(formatter, "error {code}"),
        }
    }
}

/// `source "deploiement.nova";`
fn source(parser: &mut Parser) -> Result<(String, Place), Diagnostic> {
    let example = "par exemple source \"deploiement.nova\";";
    let word = parser.advance();
    if word.kind != TokenKind::Name("source") {
        let message = "une suite commence par le nom de son source";
        return Err(misplaced(Code::MisplacedSource, word, message).with_help(example));
    }
    let path = parser.advance();
    let TokenKind::Text(written) = path.kind else {
        let error = unexpected(
            Code::MisplacedSource,
            "chemin entre guillemets attendu",
            path,
        );
        return Err(error.with_help(example));
    };
    parser.expect(";")?;
    let source = unescape(written);
    let is_inside = |name: &str| !matches!(name, "" | "." | "..") && !name.contains(['\\', ':']);
    if !source.split('/').all(is_inside) {
        let message = "le chemin doit descendre depuis le dossier de la suite";
        let error = misplaced(Code::MisplacedSource, path, message);
        return Err(error.with_help("séparez les dossiers par /, sans .. ni lettre de disque"));
    }
    Ok((source, Place::between(path, path)))
}

/// La suite de `budget`, après ce mot.
fn steps(parser: &mut Parser) -> Result<u64, Diagnostic> {
    let token = parser.advance();
    let TokenKind::Integer(steps) = token.kind else {
        return Err(unexpected(
            Code::ExpectedExpression,
            "nombre d'étapes attendu",
            token,
        ));
    };
    parser.expect(";")?;
    let steps = u64::try_from(steps).ok();
    steps
        .filter(|steps| (1..=DEFAULT_BUDGET).contains(steps))
        .ok_or_else(|| {
            let message = format!("un budget va de 1 à {DEFAULT_BUDGET} étapes");
            misplaced(Code::WrongSetting, token, &message)
        })
}

/// La suite d'un cas, après le nom de sa fonction.
fn case(parser: &mut Parser, word: Token, name: &str, budget: u64) -> Result<Case, Diagnostic> {
    let opening = parser.expect("(")?;
    let values = parser.list(opening, ")", "une virgule", value)?;
    let call_place = Place::between(word, parser.previous());
    let comparison = parser.expect("==");
    comparison.map_err(|error| error.with_help("un cas compare une réponse exacte, avec =="))?;
    let first = parser.peek();
    let expected = reply(parser)?;
    let reply_place = Place::between(first, parser.previous());
    parser.expect(";")?;
    Ok(Case {
        function: name.to_string(),
        values,
        expected,
        budget,
        call_place,
        reply_place,
    })
}

fn reply(parser: &mut Parser) -> Result<Reply, Diagnostic> {
    if parser.peek().kind != TokenKind::Name("error") {
        return simple(parser).map(Reply::Value);
    }
    parser.advance();
    let token = parser.advance();
    let known = FAILURES.into_iter();
    let mut known = known.filter(|code| token.kind == TokenKind::Name(code));
    known.next().map(Reply::Failure).ok_or_else(|| {
        let message = "une fonction ne peut pas finir par cette erreur";
        let error = misplaced(Code::WrongSetting, token, message);
        error.with_help(format!("les codes possibles sont {}", FAILURES.join(", ")))
    })
}

fn value(parser: &mut Parser) -> Result<Value, Diagnostic> {
    if parser.peek().kind != TokenKind::Fixed("[") {
        return simple(parser);
    }
    let opening = parser.advance().position;
    let values = parser.list(opening, "]", "une virgule", simple)?;
    Ok(Value::Array(values))
}

fn simple(parser: &mut Parser) -> Result<Value, Diagnostic> {
    let token = parser.peek();
    let value = match token.kind {
        TokenKind::Integer(value) => Value::Integer(value),
        TokenKind::Fixed("true") => Value::Boolean(true),
        TokenKind::Fixed("false") => Value::Boolean(false),
        TokenKind::Text(written) => Value::Text(unescape(written)),
        kind => {
            let error = unexpected(Code::ExpectedExpression, "valeur attendue", token);
            return Err(if kind == TokenKind::Fixed("-") {
                error.with_help("un nombre négatif s'écrit sans espace, comme -5")
            } else {
                error
            });
        }
    };
    parser.advance();
    Ok(value)
}

fn misplaced(code: Code, token: Token, message: &str) -> Diagnostic {
    Diagnostic::new(code, token.position, token.width, message)
}
