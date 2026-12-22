//! Exécution d'un programme déjà contrôlé.

use crate::format::{MAX_STACK, MAX_VARIABLES};
use crate::{Instruction, Operator, Overflow, Placed, Position, Program};

/// Destination des affichages : le terminal sur le PC, le port série dans le noyau.
pub trait Output {
    type Error;

    /// Affiche une valeur en décimal, puis passe à la ligne.
    fn print(&mut self, value: i64) -> Result<(), Self::Error>;
}

/// Arrêt avant la fin du programme. Les affichages déjà faits restent acquis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop<E> {
    Overflow(Overflow),
    /// Budget épuisé avant l'instruction placée à cet octet du fichier.
    BudgetExhausted {
        offset: usize,
    },
    /// La sortie a refusé une valeur.
    Output(E),
    /// Situation impossible après le contrôle du fichier. C'est un défaut de la
    /// machine, signalé au lieu de provoquer une panique.
    Broken,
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
    ///
    /// Les variables d'une exécution précédente ne sont pas effacées : un programme
    /// accepté écrit toujours une variable avant de la lire.
    pub fn run<O: Output>(
        &mut self,
        program: &Program,
        output: &mut O,
        budget: u64,
    ) -> Result<(), Stop<O::Error>> {
        self.depth = 0;
        self.steps = 0;
        for Placed {
            offset,
            instruction,
            position,
        } in program.instructions()
        {
            if instruction == Instruction::Halt {
                return Ok(());
            }
            if self.steps == budget {
                return Err(Stop::BudgetExhausted { offset });
            }
            self.steps += 1;
            match instruction {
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
                    let position = position.ok_or(Stop::Broken)?;
                    self.calculate(operator, position)?;
                }
                Instruction::Print => {
                    let value = self.pop()?;
                    output.print(value).map_err(Stop::Output)?;
                }
                Instruction::Halt => return Ok(()),
            }
        }
        Err(Stop::Broken)
    }

    fn calculate<E>(&mut self, operator: Operator, position: Position) -> Result<(), Stop<E>> {
        let right = self.pop()?;
        let left = self.pop()?;
        let result = match operator {
            Operator::Add => left.checked_add(right),
            Operator::Subtract => left.checked_sub(right),
            Operator::Multiply => left.checked_mul(right),
        };
        match result {
            Some(value) => self.push(value),
            None => Err(Stop::Overflow(Overflow {
                operator,
                position,
                left,
                right,
            })),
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
