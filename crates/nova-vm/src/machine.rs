//! Exécution d'un programme déjà contrôlé.

use core::fmt;

use crate::format::{HEADER_BYTES, MAX_STACK, MAX_VARIABLES};
use crate::{Failure, Instruction, Position, Program, negate};

/// Destination des affichages : le terminal sur le PC, le port série dans le noyau.
pub trait Output {
    type Error;

    /// Affiche un entier ou un booléen, puis passe à la ligne.
    fn print(&mut self, value: impl fmt::Display) -> Result<(), Self::Error>;
}

/// Arrêt avant la fin du programme. Les affichages déjà faits restent acquis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop<E> {
    Failed {
        place: Place,
        failure: Failure,
    },
    /// La sortie a refusé une valeur.
    Output(E),
    /// Situation impossible après le contrôle du fichier. C'est un défaut de la
    /// machine, signalé au lieu de provoquer une panique.
    Broken,
}

/// Endroit signalé par un échec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Opérateur qui n'a pas de résultat.
    Source(Position),
    /// Octet du fichier où commence l'instruction qui n'a pas pu s'exécuter.
    File(usize),
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Source(position) => position.fmt(formatter),
            Place::File(offset) => write!(formatter, "+{offset}"),
        }
    }
}

/// Mémoire d'une exécution, environ 10 Kio. L'appelant choisit où la placer et
/// peut la réutiliser pour un autre programme.
pub struct Machine {
    stack: [i64; MAX_STACK],
    depth: usize,
    variables: [i64; MAX_VARIABLES],
    steps: u64,
}

impl Machine {
    pub const fn new() -> Self {
        Machine {
            stack: [0; MAX_STACK],
            depth: 0,
            variables: [0; MAX_VARIABLES],
            steps: 0,
        }
    }

    /// Étapes comptées pendant la dernière exécution.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Exécute `program` depuis le début, en `budget` étapes au plus.
    pub fn run<O: Output>(
        &mut self,
        program: &Program,
        output: &mut O,
        budget: u64,
    ) -> Result<(), Stop<O::Error>> {
        self.depth = 0;
        self.variables.fill(0);
        self.steps = 0;
        let mut place = 0;
        loop {
            let instruction = program.instruction(place).ok_or(Stop::Broken)?;
            if instruction == Instruction::Halt {
                return Ok(());
            }
            if self.steps == budget {
                return Err(Stop::Failed {
                    place: Place::File(HEADER_BYTES + place),
                    failure: Failure::BudgetExhausted { budget },
                });
            }
            self.steps += 1;
            let mut next = place + instruction.size();
            let target = |number| match program.target(number) {
                Some(target) => Ok(target.place),
                None => Err(Stop::Broken),
            };
            let fail = |failure| match program.position(place) {
                Some(position) => Stop::Failed {
                    place: Place::Source(position),
                    failure,
                },
                None => Stop::Broken,
            };
            match instruction {
                Instruction::Halt => return Ok(()),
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
                Instruction::Print => output.print(self.pop()?).map_err(Stop::Output)?,
                Instruction::PrintBoolean => {
                    output.print(self.pop()? != 0).map_err(Stop::Output)?;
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
            }
            place = next;
        }
    }

    fn push<E>(&mut self, value: i64) -> Result<(), Stop<E>> {
        *self.stack.get_mut(self.depth).ok_or(Stop::Broken)? = value;
        self.depth += 1;
        Ok(())
    }

    fn pop<E>(&mut self) -> Result<i64, Stop<E>> {
        self.depth = self.depth.checked_sub(1).ok_or(Stop::Broken)?;
        self.stack.get(self.depth).copied().ok_or(Stop::Broken)
    }
}

impl Default for Machine {
    fn default() -> Self {
        Machine::new()
    }
}
