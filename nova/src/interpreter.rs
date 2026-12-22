//! Étape 5 : interpréteur de référence. Il parcourt l'arbre directement et définit le
//! bon résultat pour tous les autres moteurs, nombre d'étapes compris.

use std::io::{self, Write};
use std::mem;

use nova_vm::{Failure, negate};

use crate::ast::{Binary, Expression, Guarded, Operation, Program, Sign, Statement};
use crate::diagnostic::{Diagnostic, Position};

#[derive(Debug)]
pub enum RunError {
    /// Erreur du langage. Les affichages précédents sont déjà écrits.
    Language(Diagnostic),
    /// La sortie a refusé l'écriture.
    Output(io::Error),
}

type Run<T> = Result<T, RunError>;

/// Exécute un programme en `budget` étapes au plus.
pub fn interpret(program: &Program, output: &mut impl Write, budget: u64) -> Run<()> {
    let mut interpreter = Interpreter {
        variables: vec![0; program.variables],
        output,
        budget,
        steps: 0,
        current_loop: Position::START,
    };
    interpreter.block(&program.statements)?;
    Ok(())
}

struct Interpreter<'o, W> {
    /// Valeurs rangées par numéro. `false` vaut 0 et `true` vaut 1, comme dans la
    /// machine virtuelle : les types ont déjà été contrôlés.
    variables: Vec<i64>,
    output: &'o mut W,
    budget: u64,
    steps: u64,
    /// Boucle la plus intérieure, là où un budget épuisé est signalé.
    current_loop: Position,
}

/// Manière dont un bloc se termine.
#[derive(PartialEq, Eq)]
enum Flow {
    Normal,
    Break,
    Continue,
}

impl<W: Write> Interpreter<'_, W> {
    /// Compte une étape, avant de faire ce qu'elle représente.
    fn step(&mut self) -> Run<()> {
        if self.steps == self.budget {
            let failure = Failure::BudgetExhausted {
                budget: self.budget,
            };
            return Err(failed(failure, self.current_loop));
        }
        self.steps += 1;
        Ok(())
    }

    fn block(&mut self, statements: &[Statement]) -> Run<Flow> {
        for statement in statements {
            let flow = self.statement(statement)?;
            if flow != Flow::Normal {
                return Ok(flow);
            }
        }
        Ok(Flow::Normal)
    }

    fn statement(&mut self, statement: &Statement) -> Run<Flow> {
        match statement {
            Statement::Let { name, value, .. } | Statement::Assign { name, value } => {
                let value = self.evaluate(value)?;
                self.step()?;
                self.variables[usize::from(name.number)] = value;
            }
            Statement::Print { value, is_boolean } => {
                let value = self.evaluate(value)?;
                self.step()?;
                let written = if *is_boolean {
                    writeln!(self.output, "{}", value != 0)
                } else {
                    writeln!(self.output, "{value}")
                };
                written.map_err(RunError::Output)?;
            }
            Statement::If {
                branches,
                otherwise,
            } => return self.choose(branches, otherwise.as_deref()),
            Statement::While(guarded) => self.repeat(guarded)?,
            Statement::Break => {
                self.step()?;
                return Ok(Flow::Break);
            }
            Statement::Continue => {
                self.step()?;
                return Ok(Flow::Continue);
            }
        }
        Ok(Flow::Normal)
    }

    fn choose(&mut self, branches: &[Guarded], otherwise: Option<&[Statement]>) -> Run<Flow> {
        for (index, branch) in branches.iter().enumerate() {
            if !self.condition(&branch.condition)? {
                continue;
            }
            let flow = self.block(&branch.body)?;
            let has_more = index + 1 < branches.len() || otherwise.is_some();
            if flow == Flow::Normal && has_more {
                self.step()?; // passe par-dessus la suite du choix
            }
            return Ok(flow);
        }
        self.block(otherwise.unwrap_or_default())
    }

    fn repeat(&mut self, guarded: &Guarded) -> Run<()> {
        let outer = mem::replace(&mut self.current_loop, guarded.position);
        while self.condition(&guarded.condition)? {
            match self.block(&guarded.body)? {
                Flow::Normal => self.step()?, // revient à la condition
                Flow::Continue => {}
                Flow::Break => break,
            }
        }
        self.current_loop = outer;
        Ok(())
    }

    fn condition(&mut self, condition: &Expression) -> Run<bool> {
        let value = self.evaluate(condition)?;
        self.step()?;
        Ok(value != 0)
    }

    fn evaluate(&mut self, expression: &Expression) -> Run<i64> {
        match expression {
            Expression::Integer(value) => {
                self.step()?;
                Ok(*value)
            }
            Expression::Boolean(value) => {
                self.step()?;
                Ok(i64::from(*value))
            }
            Expression::Variable(name) => {
                self.step()?;
                Ok(self.variables[usize::from(name.number)])
            }
            Expression::Signed {
                sign,
                position,
                operand,
            } => {
                let value = self.evaluate(operand)?;
                self.step()?;
                match sign {
                    Sign::Minus => negate(value).map_err(|failure| failed(failure, *position)),
                    Sign::Not => Ok(i64::from(value == 0)),
                }
            }
            Expression::Chain { first, rest } => {
                let mut total = self.evaluate(first)?;
                for operation in rest {
                    total = self.operate(total, operation)?;
                }
                Ok(total)
            }
        }
    }

    fn operate(&mut self, left: i64, operation: &Operation) -> Run<i64> {
        let Operation {
            operator,
            position,
            operand,
        } = operation;
        let left_suffices = match operator {
            Binary::Calculate(operator) => {
                let right = self.evaluate(operand)?;
                self.step()?;
                let result = operator.apply(left, right);
                return result.map_err(|failure| failed(failure, *position));
            }
            Binary::And => left == 0,
            Binary::Or => left != 0,
        };
        self.step()?;
        if left_suffices {
            Ok(left)
        } else {
            self.evaluate(operand)
        }
    }
}

fn failed(failure: Failure, position: Position) -> RunError {
    RunError::Language(Diagnostic::execution(failure, position))
}
