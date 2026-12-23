//! Exécution d'un programme déjà contrôlé.

use core::fmt;

use crate::format::{HEADER_BYTES, MAX_CALLS, MAX_STACK, MAX_VARIABLES};
use crate::tables::print_steps;
use crate::{Failure, Instruction, Position, Program, negate};

/// Destination des affichages : le terminal sur le PC, le port série dans le noyau.
pub trait Output {
    type Error;

    /// Affiche un entier, un booléen ou un texte, puis passe à la ligne.
    fn print(&mut self, value: impl fmt::Display) -> Result<(), Self::Error>;

    /// Vrai si la machine doit rendre la main après cet affichage. Une sortie lente freine
    /// ainsi un programme bavard sans perdre une seule valeur.
    fn is_full(&self) -> bool {
        false
    }
}

/// Arrêt avant la fin du programme. Les affichages déjà faits restent acquis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop<'b, E> {
    Failed {
        place: Place<'b>,
        failure: Failure,
    },
    /// La sortie a refusé une valeur.
    Output(E),
    /// Situation impossible après le contrôle du fichier. C'est un défaut de la
    /// machine, signalé au lieu de provoquer une panique.
    Broken,
}

impl<E> fmt::Display for Stop<'_, E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Failed { place, failure } => {
                let code = failure.code();
                write!(formatter, "{place}: erreur[{code}]: {failure}")
            }
            Stop::Output(_) => formatter.write_str("affichage refusé par la sortie"),
            Stop::Broken => formatter.write_str("défaut interne de la machine virtuelle"),
        }
    }
}

/// Endroit signalé par un échec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<'b> {
    /// Opérateur qui n'a pas de résultat, ou indice d'une case qui n'existe pas. `file` est
    /// absent si la ligne est dans le fichier principal du source.
    Source {
        file: Option<&'b str>,
        position: Position,
    },
    /// Octet du fichier où commence l'instruction qui n'a pas pu s'exécuter.
    File(usize),
}

impl fmt::Display for Place<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Source { file, position } => {
                if let Some(file) = file {
                    write!(formatter, "{file}:")?;
                }
                position.fmt(formatter)
            }
            Place::File(offset) => write!(formatter, "+{offset}"),
        }
    }
}

/// Où en est un programme après une tranche. S'il n'a pas fini, `Machine::advance` reprend là
/// où elle s'est arrêtée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Finished,
    /// Ses étapes sont dépensées, et il lui en faut d'autres.
    Paused,
    /// La sortie est pleine.
    Blocked,
}

/// Mémoire d'une exécution, environ 10 Kio. L'appelant choisit où la placer et
/// peut la réutiliser pour un autre programme.
pub struct Machine {
    stack: [i64; MAX_STACK],
    depth: usize,
    /// Les variables au début, les cases des tableaux à la fin.
    variables: [i64; MAX_VARIABLES],
    /// Place où revenir, pour chaque fonction en cours.
    returns: [u32; MAX_CALLS],
    calls: usize,
    /// Prochaine instruction, comptée depuis le début du code.
    place: usize,
    /// Étapes qu'elle n'a plus à compter, si une tranche a fini pendant une instruction longue.
    paid: u64,
    steps: u64,
}

impl Machine {
    pub const fn new() -> Self {
        Machine {
            stack: [0; MAX_STACK],
            depth: 0,
            variables: [0; MAX_VARIABLES],
            returns: [0; MAX_CALLS],
            calls: 0,
            place: 0,
            paid: 0,
            steps: 0,
        }
    }

    /// Étapes comptées depuis le début du programme.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Exécute `program` depuis le début, en `budget` étapes au plus.
    pub fn run<'b, O: Output>(
        &mut self,
        program: &Program<'b>,
        output: &mut O,
        budget: u64,
    ) -> Result<(), Stop<'b, O::Error>> {
        self.restart();
        loop {
            match self.advance(program, output, budget - self.steps)? {
                Progress::Finished => return Ok(()),
                Progress::Paused => return Err(self.exhausted(budget)),
                Progress::Blocked => {}
            }
        }
    }

    /// Erreur d'un programme en pause qui n'aura pas d'étapes de plus.
    pub fn exhausted<E>(&self, budget: u64) -> Stop<'static, E> {
        Stop::Failed {
            place: Place::File(HEADER_BYTES + self.place),
            failure: Failure::BudgetExhausted { budget },
        }
    }

    /// Prépare la machine à exécuter un programme depuis son début.
    pub fn restart(&mut self) {
        self.depth = 0;
        self.variables.fill(0);
        self.calls = 0;
        self.place = 0;
        self.paid = 0;
        self.steps = 0;
    }

    /// Avance d'au plus `steps` étapes dans `program`, puis rend la main. Elle la rend
    /// plus tôt si la sortie est pleine. Plusieurs tranches donnent le même résultat
    /// qu'une seule. Le programme reste le même depuis `restart`, et ne reprend pas après
    /// une erreur.
    pub fn advance<'b, O: Output>(
        &mut self,
        program: &Program<'b>,
        output: &mut O,
        steps: u64,
    ) -> Result<Progress, Stop<'b, O::Error>> {
        let end = self.steps.saturating_add(steps);
        loop {
            let place = self.place;
            let instruction = program.instruction(place).ok_or(Stop::Broken)?;
            if instruction == Instruction::Halt {
                return Ok(Progress::Finished);
            }
            if self.steps == end {
                return Ok(Progress::Paused);
            }
            self.steps += 1;
            let mut next = place + instruction.size();
            let target = |number| match program.target(number) {
                Some(target) => Ok(target.place),
                None => Err(Stop::Broken),
            };
            let fail = |failure| {
                let place = match failure {
                    Failure::UnknownText { .. } | Failure::UnknownArray { .. } => {
                        Some(Place::File(HEADER_BYTES + place))
                    }
                    _ => program.position(place).map(|position| Place::Source {
                        file: program.file_at(place),
                        position,
                    }),
                };
                place.map_or(Stop::Broken, |place| Stop::Failed { place, failure })
            };
            match instruction {
                Instruction::Halt => return Ok(Progress::Finished),
                Instruction::Push(value) => self.push(value)?,
                Instruction::Load(number) => {
                    let variable = self.variables.get(usize::from(number));
                    let value = *variable.ok_or(Stop::Broken)?;
                    self.push(value)?;
                }
                Instruction::Store(number) => {
                    let value = self.pop()?;
                    let variable = self.variables.get_mut(usize::from(number));
                    *variable.ok_or(Stop::Broken)? = value;
                }
                Instruction::Calculate(operator) => {
                    let right = self.pop()?;
                    let left = self.pop()?;
                    self.push(operator.apply(left, right).map_err(fail)?)?;
                }
                Instruction::Negate => {
                    let value = self.pop()?;
                    self.push(negate(value).map_err(fail)?)?;
                }
                Instruction::Not => {
                    let value = self.pop()?;
                    self.push(i64::from(value == 0))?;
                }
                Instruction::Print | Instruction::PrintBoolean | Instruction::PrintText => {
                    let value = self.pop()?;
                    let printed = match instruction {
                        Instruction::Print => output.print(value),
                        Instruction::PrintBoolean => output.print(value != 0),
                        _ => {
                            let text = program.texts.find(value);
                            let text = text.ok_or_else(|| fail(Failure::UnknownText { value }))?;
                            if !self.pay(print_steps(text.bytes.len()), end) {
                                self.push(value)?;
                                return Ok(Progress::Paused);
                            }
                            output.print(text.as_str().ok_or(Stop::Broken)?)
                        }
                    };
                    printed.map_err(Stop::Output)?;
                    if output.is_full() {
                        self.place = next;
                        return Ok(Progress::Blocked);
                    }
                }
                Instruction::Jump(number) => next = target(number)?,
                Instruction::JumpIfZero(number) => {
                    if self.pop()? == 0 {
                        next = target(number)?;
                    }
                }
                Instruction::And(number) | Instruction::Or(number) => {
                    let value = self.pop()?;
                    if (value != 0) == matches!(instruction, Instruction::Or(_)) {
                        self.push(value)?;
                        next = target(number)?;
                    }
                }
                Instruction::Call(number) => {
                    let function = program.function(number).ok_or(Stop::Broken)?;
                    let first = function.first_variable;
                    let parameters = self.variables.get_mut(first..first + function.parameters);
                    let below = self.depth.checked_sub(function.parameters);
                    let (parameters, below) = parameters.zip(below).ok_or(Stop::Broken)?;
                    parameters.copy_from_slice(&self.stack[below..self.depth]);
                    self.depth = below;
                    *self.returns.get_mut(self.calls).ok_or(Stop::Broken)? = next as u32;
                    self.calls += 1;
                    next = function.start;
                }
                Instruction::Return => {
                    self.calls = self.calls.checked_sub(1).ok_or(Stop::Broken)?;
                    next = *self.returns.get(self.calls).ok_or(Stop::Broken)? as usize;
                }
                Instruction::Text(number) | Instruction::Array(number) => {
                    self.push(i64::from(number))?;
                }
                Instruction::Cell(number) => {
                    let value = self.pop()?;
                    let cell = first_cell(program) + usize::from(number);
                    *self.variables.get_mut(cell).ok_or(Stop::Broken)? = value;
                }
                Instruction::Fill(number) => {
                    let cells = program.arrays.get(usize::from(number));
                    let cells = cells.ok_or(Stop::Broken)?;
                    if !self.pay(1 + cells.len() as u64, end) {
                        return Ok(Progress::Paused);
                    }
                    let value = self.pop()?;
                    let first = first_cell(program);
                    let cells = self
                        .variables
                        .get_mut(first + cells.start..first + cells.end);
                    cells.ok_or(Stop::Broken)?.fill(value);
                    self.push(i64::from(number))?;
                }
                Instruction::Get => {
                    let index = self.pop()?;
                    let array = self.pop()?;
                    let cell = find_cell(program, array, index).map_err(fail)?;
                    let value = *self.variables.get(cell).ok_or(Stop::Broken)?;
                    self.push(value)?;
                }
                Instruction::Set => {
                    let value = self.pop()?;
                    let index = self.pop()?;
                    let array = self.pop()?;
                    let cell = find_cell(program, array, index).map_err(fail)?;
                    *self.variables.get_mut(cell).ok_or(Stop::Broken)? = value;
                }
                Instruction::Length => {
                    let value = self.pop()?;
                    let cells = program.arrays.find(value);
                    let cells = cells.ok_or_else(|| fail(Failure::UnknownArray { value }))?;
                    self.push(cells.len() as i64)?;
                }
                Instruction::Bytes | Instruction::Characters => {
                    let value = self.pop()?;
                    let text = program.texts.find(value);
                    let text = text.ok_or_else(|| fail(Failure::UnknownText { value }))?;
                    self.push(match instruction {
                        Instruction::Bytes => text.bytes.len(),
                        _ => text.characters,
                    } as i64)?;
                }
            }
            self.place = next;
        }
    }

    /// Compte les `cost` étapes d'une instruction longue avant qu'elle agisse. La première l'est
    /// déjà. S'il en manque, renvoie faux : à la prochaine tranche, l'instruction recommence, et
    /// cette tranche compte encore une étape avant de venir ici.
    fn pay(&mut self, cost: u64, end: u64) -> bool {
        let missing = cost - 1 - self.paid;
        let granted = missing.min(end - self.steps);
        self.steps += granted;
        if granted < missing {
            self.paid += granted + 1;
            return false;
        }
        self.paid = 0;
        true
    }

    fn push<E>(&mut self, value: i64) -> Result<(), Stop<'static, E>> {
        *self.stack.get_mut(self.depth).ok_or(Stop::Broken)? = value;
        self.depth += 1;
        Ok(())
    }

    fn pop<E>(&mut self) -> Result<i64, Stop<'static, E>> {
        self.depth = self.depth.checked_sub(1).ok_or(Stop::Broken)?;
        self.stack.get(self.depth).copied().ok_or(Stop::Broken)
    }
}

/// Place de la première case dans la mémoire.
fn first_cell(program: &Program) -> usize {
    MAX_VARIABLES - program.arrays.cells()
}

/// Place d'une case dans la mémoire. Rien n'est encore sûr des deux valeurs : la première doit
/// désigner un tableau, la seconde une de ses cases.
fn find_cell(program: &Program, array: i64, index: i64) -> Result<usize, Failure> {
    let cells = program.arrays.find(array);
    let cells = cells.ok_or(Failure::UnknownArray { value: array })?;
    let length = cells.len();
    let rank = usize::try_from(index).ok().filter(|rank| *rank < length);
    let rank = rank.ok_or(Failure::MissingCell { index, length })?;
    Ok(first_cell(program) + cells.start + rank)
}

impl Default for Machine {
    fn default() -> Self {
        Machine::new()
    }
}
