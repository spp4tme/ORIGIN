//! Étape 5 : interpréteur de référence. Il parcourt l'arbre directement et définit le
//! bon résultat pour tous les autres moteurs, nombre d'étapes compris.

use std::io::{self, Write};
use std::mem;

use nova_vm::{Failure, negate};

use crate::ast::{
    Argument, Binary, Expression, Function, Guarded, Name, Operation, Program, Sign, Statement,
};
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
    let variables = vec![0; program.variables];
    Interpreter::new(&program.functions, variables, output, budget).block(&program.statements)?;
    Ok(())
}

/// Appelle une fonction avec des valeurs qui lui conviennent déjà. Renvoie aussi les étapes
/// faites, même en cas d'échec.
pub(crate) fn call(
    functions: &[Function],
    function: &Function,
    values: Vec<i64>,
    budget: u64,
) -> (Result<i64, Diagnostic>, u64) {
    let mut output = io::sink();
    let mut interpreter = Interpreter::new(functions, values, &mut output, budget);
    let result = interpreter.enter(function, 0).map_err(|error| match error {
        RunError::Language(diagnostic) => diagnostic,
        RunError::Output(_) => unreachable!("une fonction n'affiche rien"),
    });
    (result, interpreter.steps)
}

struct Interpreter<'p, 'o, W> {
    functions: &'p [Function],
    /// Variables du programme, puis de chaque appel en cours. `false` vaut 0 et `true` vaut 1,
    /// comme dans la machine virtuelle : les types ont déjà été contrôlés.
    variables: Vec<i64>,
    /// Où commencent celles de l'appel en cours, les seules qu'il puisse atteindre.
    first_variable: usize,
    output: &'o mut W,
    budget: u64,
    steps: u64,
    /// Boucle la plus intérieure, là où un budget épuisé est signalé. Une fonction garde celle
    /// de l'endroit où elle est appelée, tant qu'elle n'en commence pas une.
    current_loop: Position,
}

/// Manière dont un bloc se termine.
#[derive(PartialEq, Eq)]
enum Flow {
    Normal,
    Break,
    Continue,
    Return(i64),
}

impl<'p, 'o, W: Write> Interpreter<'p, 'o, W> {
    fn new(functions: &'p [Function], variables: Vec<i64>, output: &'o mut W, budget: u64) -> Self {
        Interpreter {
            functions,
            variables,
            first_variable: 0,
            output,
            budget,
            steps: 0,
            current_loop: Position::START,
        }
    }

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
                *self.variable(name) = value;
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
            Statement::While(guarded) => return self.repeat(guarded),
            Statement::Break => {
                self.step()?;
                return Ok(Flow::Break);
            }
            Statement::Continue => {
                self.step()?;
                return Ok(Flow::Continue);
            }
            Statement::Return { value, .. } => {
                let value = self.evaluate(value)?;
                self.step()?;
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Normal)
    }

    fn variable(&mut self, name: &Name) -> &mut i64 {
        &mut self.variables[self.first_variable + usize::from(name.number)]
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

    fn repeat(&mut self, guarded: &Guarded) -> Run<Flow> {
        let outer = mem::replace(&mut self.current_loop, guarded.position);
        let mut result = Flow::Normal;
        while self.condition(&guarded.condition)? {
            match self.block(&guarded.body)? {
                Flow::Normal => self.step()?, // revient à la condition
                Flow::Continue => {}
                Flow::Break => break,
                returned @ Flow::Return(_) => {
                    result = returned;
                    break;
                }
            }
        }
        self.current_loop = outer;
        Ok(result)
    }

    /// Les variables d'un appel suivent celles de l'appelant, paramètres d'abord. Un argument
    /// y prend sa place dès qu'il est calculé, même si le suivant contient d'autres appels.
    fn call(&mut self, name: &Name, arguments: &[Argument]) -> Run<i64> {
        let first_variable = self.variables.len();
        for argument in arguments {
            let value = self.evaluate(&argument.value)?;
            self.variables.push(value);
        }
        self.enter(&self.functions[usize::from(name.number)], first_variable)
    }

    /// Exécute une fonction dont les arguments sont déjà rangés, à partir de `first_variable`.
    fn enter(&mut self, function: &Function, first_variable: usize) -> Run<i64> {
        self.step()?;
        let end = first_variable + function.variables;
        self.variables.resize(end, 0);
        let caller = mem::replace(&mut self.first_variable, first_variable);
        let flow = self.block(&function.body)?;
        self.first_variable = caller;
        self.variables.truncate(first_variable);
        match flow {
            Flow::Return(value) => Ok(value),
            _ => unreachable!("fonction finie sans return, malgré le contrôle"),
        }
    }

    fn condition(&mut self, condition: &Expression) -> Run<bool> {
        let value = self.evaluate(condition)?;
        self.step()?;
        Ok(value != 0)
    }

    fn evaluate(&mut self, expression: &Expression) -> Run<i64> {
        match expression {
            Expression::Constant { value, .. } => {
                self.step()?;
                Ok(*value)
            }
            Expression::Variable(name) => {
                self.step()?;
                Ok(*self.variable(name))
            }
            Expression::Call {
                function,
                arguments,
            } => self.call(function, arguments),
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
