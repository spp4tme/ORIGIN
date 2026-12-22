//! Étape 4 : noms et types. Vérifie le programme dans l'ordre du source, puis complète
//! l'arbre avec le numéro de chaque variable et le type de chaque affichage.

use std::collections::HashMap;
use std::fmt;

use nova_vm::Operator;

use crate::ast::{Binary, Expression, Guarded, Name, Operation, Sign, Statement};
use crate::diagnostic::{Code, Diagnostic, Position};

pub const MAX_VARIABLES: usize = 1_024;

type Checked<T> = Result<T, Diagnostic>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Type {
    Integer,
    Boolean,
}

impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Type::Integer => "un entier",
            Type::Boolean => "un booléen",
        })
    }
}

struct Variable {
    number: u16,
    kind: Type,
    mutable: bool,
    declaration: Position,
}

/// Renvoie le nombre de variables du programme.
pub(crate) fn check(statements: &mut [Statement]) -> Checked<usize> {
    let mut checker = Checker::default();
    checker.block(statements)?;
    Ok(checker.declarations)
}

#[derive(Default)]
struct Checker<'p> {
    /// Un nom visible ne peut pas être redéclaré : une seule table suffit.
    visible: HashMap<&'p str, Variable>,
    declarations: usize,
}

impl<'p> Checker<'p> {
    fn block(&mut self, statements: &'p mut [Statement]) -> Checked<()> {
        let mut declared_here = Vec::new();
        for statement in statements {
            match statement {
                Statement::Let {
                    name,
                    mutable,
                    value,
                } => {
                    self.check_declaration(name)?;
                    let kind = self.expression(value)?;
                    name.number = self.declarations as u16;
                    self.declarations += 1;
                    let variable = Variable {
                        number: name.number,
                        kind,
                        mutable: *mutable,
                        declaration: name.position,
                    };
                    self.visible.insert(&name.text, variable);
                    declared_here.push(&name.text);
                }
                Statement::Assign { name, value } => self.assignment(name, value)?,
                Statement::Print { value, is_boolean } => {
                    *is_boolean = self.expression(value)? == Type::Boolean;
                }
                Statement::If {
                    branches,
                    otherwise,
                } => {
                    for branch in branches {
                        self.guarded("if", branch)?;
                    }
                    if let Some(block) = otherwise {
                        self.block(block)?;
                    }
                }
                Statement::While(guarded) => self.guarded("while", guarded)?,
                Statement::Break | Statement::Continue => {}
            }
        }
        for name in declared_here {
            self.visible.remove(name.as_str());
        }
        Ok(())
    }

    fn check_declaration(&self, name: &Name) -> Checked<()> {
        if let Some(variable) = self.visible.get(name.text.as_str()) {
            let message = format!("variable « {} » déjà déclarée", name.text);
            let help = format!("première déclaration {}", place(variable.declaration));
            return Err(about(name, Code::DuplicateName, message).with_help(help));
        }
        if self.declarations == MAX_VARIABLES {
            let message = format!("plus de {MAX_VARIABLES} variables");
            return Err(about(name, Code::TooManyVariables, message));
        }
        Ok(())
    }

    fn assignment(&mut self, name: &mut Name, value: &mut Expression) -> Checked<()> {
        let &Variable {
            kind,
            mutable,
            declaration,
            ..
        } = self.resolve(name).map_err(|error| {
            error.with_help("pour créer une variable, commencez l'instruction par let")
        })?;
        if !mutable {
            let message = format!("variable « {} » déclarée sans mut", name.text);
            let help = format!(
                "pour la modifier, écrivez let mut {} dans sa déclaration {}",
                name.text,
                place(declaration)
            );
            return Err(about(name, Code::ImmutableVariable, message).with_help(help));
        }
        let found = self.expression(value)?;
        if found != kind {
            let message = format!("« {} » contient {kind}, pas {found}", name.text);
            return Err(about(name, Code::WrongType, message));
        }
        Ok(())
    }

    /// Condition de `if` ou de `while`, puis son bloc.
    fn guarded(&mut self, word: &str, guarded: &'p mut Guarded) -> Checked<()> {
        let kind = self.expression(&mut guarded.condition)?;
        if kind != Type::Boolean {
            let message = format!("la condition de « {word} » est {kind}, pas un booléen");
            let error = wrong_type(guarded.position, word, message);
            return Err(error.with_help("comparez deux valeurs, par exemple n != 0"));
        }
        self.block(&mut guarded.body)
    }

    fn expression(&self, expression: &mut Expression) -> Checked<Type> {
        match expression {
            Expression::Integer(_) => Ok(Type::Integer),
            Expression::Boolean(_) => Ok(Type::Boolean),
            Expression::Variable(name) => Ok(self.resolve(name)?.kind),
            Expression::Signed {
                sign,
                position,
                operand,
            } => {
                let found = self.expression(operand)?;
                let expected = match sign {
                    Sign::Minus => Type::Integer,
                    Sign::Not => Type::Boolean,
                };
                if found == expected {
                    return Ok(expected);
                }
                let symbol = sign.symbol();
                let message = format!("« {symbol} » s'applique à {expected}, pas à {found}");
                Err(wrong_type(*position, symbol, message))
            }
            Expression::Chain { first, rest } => {
                let mut left = self.expression(first)?;
                for Operation {
                    operator,
                    position,
                    operand,
                } in rest
                {
                    let right = self.expression(operand)?;
                    left = combine(*operator, left, right)
                        .map_err(|message| wrong_type(*position, operator.symbol(), message))?;
                }
                Ok(left)
            }
        }
    }

    /// Variable désignée par ce nom, dont le numéro est complété au passage.
    fn resolve(&self, name: &mut Name) -> Checked<&Variable> {
        let Some(variable) = self.visible.get(name.text.as_str()) else {
            let message = format!("variable « {} » inconnue ici", name.text);
            let help = "déclarez-la plus haut avec let, dans ce bloc ou autour de lui";
            return Err(about(name, Code::UnknownName, message).with_help(help));
        };
        name.number = variable.number;
        Ok(variable)
    }
}

/// Type du résultat, ou message si les opérandes ne conviennent pas.
fn combine(operator: Binary, left: Type, right: Type) -> Result<Type, String> {
    use Operator::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual, NotEqual};
    let (expected, result) = match operator {
        Binary::And | Binary::Or => (Type::Boolean, Type::Boolean),
        Binary::Calculate(Equal | NotEqual) => (left, Type::Boolean),
        Binary::Calculate(Less | LessOrEqual | Greater | GreaterOrEqual) => {
            (Type::Integer, Type::Boolean)
        }
        Binary::Calculate(_) => (Type::Integer, Type::Integer),
    };
    if (left, right) == (expected, expected) {
        return Ok(result);
    }
    let symbol = operator.symbol();
    Err(match operator {
        Binary::Calculate(Equal | NotEqual) => {
            format!("« {symbol} » compare deux valeurs de même type, pas {left} et {right}")
        }
        _ => format!("« {symbol} » s'applique à deux fois {expected}, pas à {left} et {right}"),
    })
}

/// Erreur qui porte sur un nom.
fn about(name: &Name, code: Code, message: String) -> Diagnostic {
    Diagnostic::new(code, name.position, name.text.len() as u32, message)
}

/// Erreur de type sur un opérateur ou un mot.
fn wrong_type(position: Position, text: &str, message: String) -> Diagnostic {
    Diagnostic::new(Code::WrongType, position, text.len() as u32, message)
}

fn place(Position { line, column }: Position) -> String {
    format!("ligne {line}, colonne {column}")
}
