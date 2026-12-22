//! Étape 3 : des jetons à l'arbre. Une fonction par règle de la grammaire.

use crate::ast::{Expression, Operation, Operator, Program, Statement};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Token, TokenKind};

pub const MAX_NESTING: usize = 64;

type Parsed<T> = Result<T, Diagnostic>;

/// `tokens` se termine par `EndOfFile`, comme le garantit `lexer::tokenize`.
pub(crate) fn parse(tokens: &[Token]) -> Parsed<Program> {
    let mut parser = Parser {
        tokens,
        index: 0,
        nesting: 0,
    };
    let mut statements = Vec::new();
    while parser.peek().kind != TokenKind::EndOfFile {
        statements.push(parser.statement()?);
    }
    Ok(Program { statements })
}

struct Parser<'t> {
    tokens: &'t [Token],
    index: usize,
    /// Parenthèses d'expression actuellement ouvertes.
    nesting: usize,
}

impl<'t> Parser<'t> {
    fn peek(&self) -> &'t Token {
        &self.tokens[self.index]
    }

    /// Consomme le jeton courant, sauf la fin du fichier qui reste en place.
    fn advance(&mut self) -> &'t Token {
        let token = self.peek();
        if token.kind != TokenKind::EndOfFile {
            self.index += 1;
        }
        token
    }

    fn statement(&mut self) -> Parsed<Statement> {
        let token = self.advance();
        match &token.kind {
            TokenKind::Let => {
                let (name, position) = self.name()?;
                self.expect(&TokenKind::Equal)?;
                let value = self.expression()?;
                self.expect(&TokenKind::Semicolon)?;
                Ok(Statement::Let {
                    name,
                    position,
                    value,
                })
            }
            TokenKind::Print => {
                let opening = self.expect(&TokenKind::LeftParen)?;
                let value = self.expression()?;
                self.close(opening)?;
                self.expect(&TokenKind::Semicolon)?;
                Ok(Statement::Print { value })
            }
            kind => {
                let error = unexpected(Code::ExpectedStatement, "instruction attendue", token);
                Err(error.with_help(match kind {
                    TokenKind::Name(_) => "pour créer une variable, commencez par let",
                    _ => "une instruction commence par let ou print",
                }))
            }
        }
    }

    /// Nom qui suit `let`, avec son emplacement.
    fn name(&mut self) -> Parsed<(String, Position)> {
        let token = self.peek();
        match &token.kind {
            TokenKind::Name(name) => {
                self.advance();
                Ok((name.clone(), token.position))
            }
            kind => {
                let error = unexpected(Code::ExpectedName, "nom attendu", token);
                Err(match kind {
                    TokenKind::Let | TokenKind::Print | TokenKind::Reserved(_) => {
                        error.with_help("ce mot est réservé, choisissez un autre nom")
                    }
                    _ => error,
                })
            }
        }
    }

    fn expression(&mut self) -> Parsed<Expression> {
        self.chain(Self::term, |kind| match kind {
            TokenKind::Plus => Some(Operator::Add),
            TokenKind::Minus => Some(Operator::Subtract),
            _ => None,
        })
    }

    fn term(&mut self) -> Parsed<Expression> {
        self.chain(Self::factor, |kind| match kind {
            TokenKind::Star => Some(Operator::Multiply),
            _ => None,
        })
    }

    /// Opérandes séparés par des opérateurs de même priorité.
    fn chain(
        &mut self,
        operand: fn(&mut Self) -> Parsed<Expression>,
        operator: fn(&TokenKind) -> Option<Operator>,
    ) -> Parsed<Expression> {
        let first = operand(self)?;
        let mut rest = Vec::new();
        while let Some(operator) = operator(&self.peek().kind) {
            let position = self.advance().position;
            rest.push(Operation {
                operator,
                position,
                operand: operand(self)?,
            });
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
        let token = self.peek();
        match &token.kind {
            TokenKind::Integer(value) => {
                self.advance();
                Ok(Expression::Integer(*value))
            }
            TokenKind::Name(name) => {
                self.advance();
                Ok(Expression::Variable {
                    name: name.clone(),
                    position: token.position,
                })
            }
            TokenKind::LeftParen => {
                if self.nesting == MAX_NESTING {
                    let message = format!("plus de {MAX_NESTING} parenthèses ouvertes à la fois");
                    return Err(
                        Diagnostic::new(Code::NestingTooDeep, token.position, 1, message)
                            .with_help("passez par une variable intermédiaire"),
                    );
                }
                self.advance();
                self.nesting += 1;
                let inner = self.expression()?;
                self.close(token.position)?;
                self.nesting -= 1;
                Ok(inner)
            }
            _ => {
                let error = unexpected(Code::ExpectedExpression, "expression attendue", token);
                Err(match token.kind {
                    TokenKind::Minus => {
                        error.with_help("pas de signe unaire, écrivez 0 - 5 pour -5")
                    }
                    _ => error,
                })
            }
        }
    }

    /// Exige un symbole et renvoie son emplacement.
    fn expect(&mut self, symbol: &TokenKind) -> Parsed<Position> {
        let token = self.peek();
        if token.kind == *symbol {
            return Ok(self.advance().position);
        }
        // Un symbole n'est jamais exigé avant d'avoir lu au moins un jeton.
        let insertion = self.tokens[self.index.saturating_sub(1)].end();
        let message = format!(
            "{} attendu avant {}",
            symbol.describe(),
            token.kind.describe()
        );
        Err(Diagnostic::new(Code::MissingSymbol, insertion, 0, message))
    }

    /// Exige la parenthèse qui referme celle située en `opening`.
    fn close(&mut self, opening: Position) -> Parsed<()> {
        let next = &self.peek().kind;
        let help = match next {
            TokenKind::Integer(_) | TokenKind::Name(_) | TokenKind::LeftParen => {
                "il manque peut-être un opérateur + - *".to_string()
            }
            _ => format!(
                "parenthèse ouverte ligne {}, colonne {}",
                opening.line, opening.column
            ),
        };
        self.expect(&TokenKind::RightParen)
            .map(|_| ())
            .map_err(|error| error.with_help(help))
    }
}

fn unexpected(code: Code, expected: &str, token: &Token) -> Diagnostic {
    let message = format!("{expected} avant {}", token.kind.describe());
    Diagnostic::new(code, token.position, token.width, message)
}
