//! Étape 5 : interpréteur de référence. Il parcourt l'arbre directement et définit le
//! bon résultat pour tous les autres moteurs, nombre d'étapes compris.

use std::io::{self, Write};
use std::mem;
use std::ops::Range;

use nova_vm::{Failure, negate, print_steps};

use crate::ast::{
    Access, Binary, Content, Expression, Function, Guarded, Located, Measure, Name, Operation,
    Program, Sign, Simple, Statement,
};
use crate::call::Value;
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
    interpret_counting(program, output, budget).0
}

/// Même chose. Renvoie aussi les étapes faites, même en cas d'échec.
pub(crate) fn interpret_counting(
    program: &Program,
    output: &mut impl Write,
    budget: u64,
) -> (Run<()>, u64) {
    let mut interpreter = Interpreter::new(program, output, budget);
    interpreter.variables = vec![0; program.variables];
    let result = interpreter.block(&program.statements).map(drop);
    (result, interpreter.steps)
}

/// Appelle une fonction avec des valeurs qui lui conviennent déjà. Renvoie aussi les étapes
/// faites, même en cas d'échec.
pub(crate) fn call(
    program: &Program,
    function: &Function,
    values: &[Value],
    budget: u64,
) -> (Result<Value, Diagnostic>, u64) {
    let mut output = io::sink();
    let mut interpreter = Interpreter::new(program, &mut output, budget);
    for value in values {
        let value = interpreter.receive(value);
        interpreter.variables.push(value);
    }
    let result = interpreter.enter(function, 0).map_err(|error| match error {
        RunError::Language(diagnostic) => diagnostic,
        RunError::Output(_) => unreachable!("une fonction n'affiche rien"),
    });
    let result = result.map(|value| match function.result {
        Simple::Integer => Value::Integer(value),
        Simple::Boolean => Value::Boolean(value != 0),
        Simple::Text => Value::Text(interpreter.texts[value as usize].to_string()),
    });
    (result, interpreter.steps)
}

struct Interpreter<'p, 'o, W> {
    functions: &'p [Function],
    /// Variables du programme, puis de chaque appel en cours. `false` vaut 0 et `true` vaut 1,
    /// un texte et un tableau valent leur rang dans les listes qui suivent : les types ont déjà
    /// été contrôlés.
    variables: Vec<i64>,
    /// Où commencent celles de l'appel en cours, les seules qu'il puisse atteindre.
    first_variable: usize,
    /// Aucun texte n'y est deux fois.
    texts: Vec<&'p str>,
    /// Cases de chaque tableau, parmi toutes celles qui suivent. Une fonction n'est jamais deux
    /// fois en cours : les mêmes cases servent à chaque passage.
    arrays: Vec<Range<usize>>,
    cells: Vec<i64>,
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
    fn new(program: &'p Program, output: &'o mut W, budget: u64) -> Self {
        Interpreter {
            functions: &program.functions,
            variables: Vec::new(),
            first_variable: 0,
            texts: program.texts.iter().map(String::as_str).collect(),
            arrays: program.arrays.clone(),
            cells: vec![0; program.arrays.last().map_or(0, |cells| cells.end)],
            output,
            budget,
            steps: 0,
            current_loop: Position::START,
        }
    }

    /// Valeur venue du PC, sous la forme qu'emploie le programme.
    fn receive(&mut self, value: &'p Value) -> i64 {
        let rank = match value {
            Value::Integer(value) => return *value,
            Value::Boolean(value) => return i64::from(*value),
            Value::Text(text) => {
                let known = self.texts.iter().position(|known| known == text);
                known.unwrap_or_else(|| {
                    self.texts.push(text);
                    self.texts.len() - 1
                })
            }
            Value::Array(values) => {
                let start = self.cells.len();
                for value in values {
                    let value = self.receive(value);
                    self.cells.push(value);
                }
                self.arrays.push(start..self.cells.len());
                self.arrays.len() - 1
            }
        };
        rank as i64
    }

    /// Compte une étape, avant de faire ce qu'elle représente.
    fn step(&mut self) -> Run<()> {
        self.count(1)
    }

    fn count(&mut self, steps: u64) -> Run<()> {
        if steps > self.budget - self.steps {
            self.steps = self.budget;
            let failure = Failure::BudgetExhausted {
                budget: self.budget,
            };
            return Err(failed(failure, self.current_loop));
        }
        self.steps += steps;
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
            Statement::Store { name, index, value } => {
                self.step()?;
                let array = *self.variable(name);
                let rank = self.evaluate(&index.value)?;
                let value = self.evaluate(value)?;
                self.step()?;
                let cell = self.find_cell(array, rank, index.position)?;
                self.cells[cell] = value;
            }
            Statement::Print { value, kind, .. } => {
                let value = self.evaluate(value)?;
                self.print(value, *kind)?;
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

    fn print(&mut self, value: i64, kind: Simple) -> Run<()> {
        let written = match kind {
            Simple::Integer | Simple::Boolean => {
                self.step()?;
                match kind {
                    Simple::Integer => writeln!(self.output, "{value}"),
                    _ => writeln!(self.output, "{}", value != 0),
                }
            }
            Simple::Text => {
                let text = self.texts[value as usize];
                self.count(print_steps(text.len()))?;
                writeln!(self.output, "{text}")
            }
        };
        written.map_err(RunError::Output)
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
    fn call(&mut self, name: &Name, arguments: &[Located]) -> Run<i64> {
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
                ..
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
            Expression::Array {
                content, number, ..
            } => {
                self.fill(self.arrays[usize::from(*number)].clone(), content)?;
                self.step()?;
                Ok(i64::from(*number))
            }
            Expression::Access { base, accesses } => {
                let mut value = self.evaluate(base)?;
                for access in accesses {
                    value = self.access(value, access)?;
                }
                Ok(value)
            }
        }
    }

    /// Calcule le contenu d'un tableau et le range dans ses cases, de gauche à droite.
    fn fill(&mut self, cells: Range<usize>, content: &Content) -> Run<()> {
        match content {
            Content::Each(values) => {
                for (cell, value) in cells.zip(values) {
                    let value = self.evaluate(&value.value)?;
                    self.step()?;
                    self.cells[cell] = value;
                }
            }
            Content::Same { value, .. } => {
                let value = self.evaluate(&value.value)?;
                self.count(cells.len() as u64)?;
                self.cells[cells].fill(value);
            }
        }
        Ok(())
    }

    /// Ce que donne un crochet ou un point, après une valeur déjà calculée.
    fn access(&mut self, value: i64, access: &Access) -> Run<i64> {
        match access {
            Access::Cell { index, .. } => {
                let rank = self.evaluate(&index.value)?;
                self.step()?;
                let cell = self.find_cell(value, rank, index.position)?;
                Ok(self.cells[cell])
            }
            Access::Measure { measure, .. } => {
                self.step()?;
                let length = match measure {
                    Measure::Length => self.arrays[value as usize].len(),
                    Measure::Bytes => self.texts[value as usize].len(),
                    Measure::Characters => self.texts[value as usize].chars().count(),
                };
                Ok(length as i64)
            }
        }
    }

    /// Rang d'une case parmi toutes, si le tableau en a bien une à cet indice.
    fn find_cell(&self, array: i64, index: i64, position: Position) -> Run<usize> {
        let cells = &self.arrays[array as usize];
        let length = cells.len();
        let rank = usize::try_from(index).ok().filter(|rank| *rank < length);
        let missing = || failed(Failure::MissingCell { index, length }, position);
        Ok(cells.start + rank.ok_or_else(missing)?)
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
