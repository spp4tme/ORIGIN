//! Étape 3 : des jetons à l'arbre. Une fonction par règle de la grammaire, sauf pour
//! les opérateurs, décrits par la table des priorités.

use crate::ast::{Binary, Expression, Guarded, Name, Operation, Sign, Statement};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Token, TokenKind};
use TokenKind::{EndOfFile, Fixed, Integer};
use nova_vm::Operator;

/// Borne des parenthèses ouvertes à la fois, et celle des blocs imbriqués.
pub const MAX_NESTING: usize = 64;

/// Opérateurs, de la priorité la plus faible à la plus forte.
const LEVELS: [&[Binary]; 5] = [
    &[Binary::Or],
    &[Binary::And],
    COMPARISONS,
    &[
        Binary::Calculate(Operator::Add),
        Binary::Calculate(Operator::Subtract),
    ],
    &[
        Binary::Calculate(Operator::Multiply),
        Binary::Calculate(Operator::Divide),
        Binary::Calculate(Operator::Remainder),
    ],
];

const COMPARISONS: &[Binary] = &[
    Binary::Calculate(Operator::Equal),
    Binary::Calculate(Operator::NotEqual),
    Binary::Calculate(Operator::Less),
    Binary::Calculate(Operator::LessOrEqual),
    Binary::Calculate(Operator::Greater),
    Binary::Calculate(Operator::GreaterOrEqual),
];

type Parsed<T> = Result<T, Diagnostic>;

/// `tokens` se termine par `EndOfFile`, comme le garantit `lexer::tokenize`.
pub(crate) fn parse(tokens: &[Token]) -> Parsed<Vec<Statement>> {
    let mut parser = Parser {
        tokens,
        index: 0,
        parentheses: 0,
        blocks: 0,
        loops: 0,
    };
    let mut statements = Vec::new();
    while parser.peek().kind != EndOfFile {
        statements.push(parser.statement()?);
    }
    Ok(statements)
}

struct Parser<'t> {
    tokens: &'t [Token<'t>],
    index: usize,
    /// Parenthèses d'expression, blocs et boucles actuellement ouverts.
    parentheses: usize,
    blocks: usize,
    loops: usize,
}

impl<'t> Parser<'t> {
    fn peek(&self) -> Token<'t> {
        self.tokens[self.index]
    }

    /// Consomme le jeton courant, sauf la fin du fichier qui reste en place.
    fn advance(&mut self) -> Token<'t> {
        let token = self.peek();
        if token.kind != EndOfFile {
            self.index += 1;
        }
        token
    }

    /// Consomme ce mot ou ce symbole s'il est le prochain.
    fn accept(&mut self, text: &'static str) -> bool {
        let found = self.peek().kind == Fixed(text);
        if found {
            self.advance();
        }
        found
    }

    /// Exige ce symbole et renvoie son emplacement.
    fn expect(&mut self, symbol: &'static str) -> Parsed<Position> {
        let position = self.peek().position;
        if self.accept(symbol) {
            Ok(position)
        } else {
            Err(self.missing(symbol))
        }
    }

    /// Symbole absent, signalé juste après le dernier jeton lu.
    fn missing(&self, symbol: &str) -> Diagnostic {
        let next = self.peek().kind;
        // Un symbole n'est jamais exigé avant d'avoir lu au moins un jeton.
        let insertion = self.tokens[self.index.saturating_sub(1)].end();
        let message = format!("« {symbol} » attendu avant {next}");
        let error = Diagnostic::new(Code::MissingSymbol, insertion, 0, message);
        if next == Fixed("=") {
            error.with_help("pour comparer deux valeurs, écrivez ==")
        } else if operator_among(COMPARISONS, next).is_some() {
            error.with_help("une comparaison ne s'enchaîne pas, reliez-en deux avec && ou ||")
        } else {
            error
        }
    }

    fn statement(&mut self) -> Parsed<Statement> {
        let token = self.peek();
        let statement = match token.kind {
            Fixed("if") => return self.choice(),
            Fixed("while") => {
                self.loops += 1;
                let guarded = self.guarded()?;
                self.loops -= 1;
                return Ok(Statement::While(guarded));
            }
            TokenKind::Name(_) => {
                let name = self.name()?;
                self.expect("=").map_err(|error| {
                    error.with_help("pour changer une variable, écrivez nom = expression;")
                })?;
                let value = self.expression(0)?;
                Statement::Assign { name, value }
            }
            Fixed("let") => {
                self.advance();
                let mutable = self.accept("mut");
                let name = self.name()?;
                self.expect("=")?;
                let value = self.expression(0)?;
                Statement::Let {
                    name,
                    mutable,
                    value,
                }
            }
            Fixed("print") => {
                self.advance();
                let opening = self.expect("(")?;
                let value = self.expression(0)?;
                self.close(opening)?;
                Statement::Print {
                    value,
                    is_boolean: false,
                }
            }
            Fixed(word @ ("break" | "continue")) => {
                if self.loops == 0 {
                    let message = format!("« {word} » hors d'une boucle");
                    let error =
                        Diagnostic::new(Code::OutsideLoop, token.position, token.width, message);
                    return Err(error.with_help("ce mot n'a de sens que dans le bloc d'un while"));
                }
                self.advance();
                if word == "break" {
                    Statement::Break
                } else {
                    Statement::Continue
                }
            }
            kind => {
                let error = unexpected(Code::ExpectedStatement, "instruction attendue", token);
                return Err(error.with_help(match kind {
                    Fixed("}") => "cette accolade ne ferme aucun bloc",
                    Fixed("else") => "« else » suit directement le bloc d'un if",
                    Fixed("{") => "un bloc suit toujours if, else ou while",
                    Fixed(";") => "« ; » termine une instruction, jamais un bloc",
                    _ => "une instruction commence par let, print, if, while ou un nom",
                }));
            }
        };
        self.expect(";")?;
        Ok(statement)
    }

    /// Une suite de `else if` reste une liste et ne creuse pas l'arbre.
    fn choice(&mut self) -> Parsed<Statement> {
        let mut branches = vec![self.guarded()?];
        let mut otherwise = None;
        while otherwise.is_none() && self.accept("else") {
            if self.peek().kind == Fixed("if") {
                branches.push(self.guarded()?);
            } else {
                otherwise = Some(self.block()?);
            }
        }
        Ok(Statement::If {
            branches,
            otherwise,
        })
    }

    /// Le mot `if` ou `while`, sa condition et son bloc.
    fn guarded(&mut self) -> Parsed<Guarded> {
        Ok(Guarded {
            position: self.advance().position,
            condition: self.expression(0)?,
            body: self.block()?,
        })
    }

    fn block(&mut self) -> Parsed<Vec<Statement>> {
        let opening = self.expect("{")?;
        if self.blocks == MAX_NESTING {
            let message = format!("plus de {MAX_NESTING} blocs imbriqués");
            return Err(Diagnostic::new(Code::TooManyBlocks, opening, 1, message));
        }
        self.blocks += 1;
        let mut statements = Vec::new();
        while !self.accept("}") {
            if self.peek().kind == EndOfFile {
                return Err(opened(self.missing("}"), "accolade", opening));
            }
            statements.push(self.statement()?);
        }
        self.blocks -= 1;
        Ok(statements)
    }

    fn name(&mut self) -> Parsed<Name> {
        let token = self.peek();
        let TokenKind::Name(text) = token.kind else {
            let error = unexpected(Code::ExpectedName, "nom attendu", token);
            let is_word =
                matches!(token.kind, Fixed(text) if text.starts_with(|c: char| c.is_alphabetic()));
            return Err(if is_word {
                error.with_help("ce mot est réservé, choisissez un autre nom")
            } else {
                error
            });
        };
        self.advance();
        Ok(Name {
            text: text.into(),
            position: token.position,
            number: 0,
        })
    }

    /// Calcul dont les opérateurs sont au moins de priorité `level`.
    fn expression(&mut self, level: usize) -> Parsed<Expression> {
        let Some(&operators) = LEVELS.get(level) else {
            return self.factor();
        };
        let first = self.expression(level + 1)?;
        let mut rest = Vec::new();
        while let Some(operator) = operator_among(operators, self.peek().kind) {
            rest.push(Operation {
                operator,
                position: self.advance().position,
                operand: self.expression(level + 1)?,
            });
            if operators == COMPARISONS {
                break;
            }
        }
        if rest.is_empty() {
            return Ok(first);
        }
        Ok(Expression::Chain {
            first: Box::new(first),
            rest,
        })
    }

    fn factor(&mut self) -> Parsed<Expression> {
        let sign = match self.peek().kind {
            Fixed("-") => Sign::Minus,
            Fixed("!") => Sign::Not,
            _ => return self.value(),
        };
        Ok(Expression::Signed {
            sign,
            position: self.advance().position,
            operand: Box::new(self.value()?),
        })
    }

    fn value(&mut self) -> Parsed<Expression> {
        let token = self.peek();
        let value = match token.kind {
            Integer(value) => Expression::Integer(value),
            Fixed("true") => Expression::Boolean(true),
            Fixed("false") => Expression::Boolean(false),
            TokenKind::Name(_) => return self.name().map(Expression::Variable),
            Fixed("(") => return self.parenthesized(),
            kind => {
                let error = unexpected(Code::ExpectedExpression, "expression attendue", token);
                return Err(match kind {
                    Fixed("-" | "!") => {
                        error.with_help("un seul signe par valeur, ajoutez des parenthèses")
                    }
                    _ => error,
                });
            }
        };
        self.advance();
        Ok(value)
    }

    fn parenthesized(&mut self) -> Parsed<Expression> {
        let opening = self.peek().position;
        if self.parentheses == MAX_NESTING {
            let message = format!("plus de {MAX_NESTING} parenthèses ouvertes à la fois");
            let error = Diagnostic::new(Code::NestingTooDeep, opening, 1, message);
            return Err(error.with_help("passez par une variable intermédiaire"));
        }
        self.advance();
        self.parentheses += 1;
        let inner = self.expression(0)?;
        self.close(opening)?;
        self.parentheses -= 1;
        Ok(inner)
    }

    /// Exige la parenthèse qui referme celle située en `opening`.
    fn close(&mut self, opening: Position) -> Parsed<()> {
        if self.accept(")") {
            return Ok(());
        }
        let error = self.missing(")");
        Err(match self.peek().kind {
            _ if error.help.is_some() => error,
            Integer(_) | TokenKind::Name(_) | Fixed("(" | "true" | "false") => {
                error.with_help("il manque peut-être un opérateur")
            }
            _ => opened(error, "parenthèse", opening),
        })
    }
}

fn operator_among(operators: &[Binary], kind: TokenKind) -> Option<Binary> {
    let matches = |operator: &&Binary| kind == Fixed(operator.symbol());
    operators.iter().find(matches).copied()
}

fn unexpected(code: Code, expected: &str, token: Token) -> Diagnostic {
    let message = format!("{expected} avant {}", token.kind);
    Diagnostic::new(code, token.position, token.width, message)
}

/// Rappelle où s'ouvre ce qui n'est pas refermé.
fn opened(error: Diagnostic, what: &str, Position { line, column }: Position) -> Diagnostic {
    error.with_help(format!("{what} ouverte ligne {line}, colonne {column}"))
}
