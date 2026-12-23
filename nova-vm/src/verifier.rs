//! Contrôle du code en un seul parcours, dans l'ordre du fichier et sans mémoire à réserver.
//!
//! Le parcours suit la hauteur de la pile et les variables sans rien calculer. Un saut emploie
//! ce que la table annonce de son arrivée, un appel ce qu'elle annonce de la fonction, et
//! chaque annonce est comparée à la réalité en arrivant à cet endroit. Lire le code une fois
//! suffit donc à prouver tous les chemins.

use crate::format::{HEADER_BYTES, MAX_CALLS, MAX_STACK, MAX_VARIABLES};
use crate::instruction::first_version;
use crate::program::{Function, Target};
use crate::{Fault, Instruction, Position, Program, Refusal};

type Checked<T> = Result<T, Refusal>;

pub(crate) fn verify(program: &Program, version: u16) -> Checked<()> {
    let mut walk = Walk {
        program,
        version,
        place: 0,
        depth: 0,
        variables: 0,
        max_variables: MAX_VARIABLES - program.arrays.cells(),
        positions: 0,
        targets: 0,
        next_function: 0,
        chunk: Chunk::default(),
    };
    while !walk.advance()? {}
    Ok(())
}

struct Walk<'p> {
    program: &'p Program<'p>,
    version: u16,
    /// Instruction en cours, comptée depuis le début du code.
    place: usize,
    /// Hauteur de la pile, sans les valeurs laissées par l'appelant.
    depth: usize,
    /// Variables rencontrées depuis le début du code.
    variables: usize,
    /// Places que les cases des tableaux laissent aux variables.
    max_variables: usize,
    /// Entrées déjà employées dans les tables des positions et des arrivées.
    positions: usize,
    targets: u16,
    /// Fonction qui suit le morceau en cours. Aucune fonction n'est en cours tant qu'elle vaut 0.
    next_function: u16,
    chunk: Chunk,
}

/// Le programme ou une fonction : le code compris entre deux `HALT`.
#[derive(Default)]
struct Chunk {
    start: usize,
    first_variable: usize,
    /// Fonctions en cours et valeurs en attente, au plus, dans ce qui est déjà lu.
    calls: usize,
    values: usize,
}

impl Walk<'_> {
    /// Contrôle une instruction. Renvoie vrai après la dernière du fichier.
    fn advance(&mut self) -> Checked<bool> {
        let rest = self.program.code_from(self.place);
        let Some(&opcode) = rest.first() else {
            return Err(self.refuse(Fault::WrongEnd));
        };
        self.check_target()?;
        if self.version < first_version(opcode) {
            return Err(self.refuse(Fault::UnknownInstruction));
        }
        let instruction = Instruction::decode(rest).map_err(|fault| self.refuse(fault))?;
        let next = self.place + instruction.size();
        match instruction {
            Instruction::Halt => {
                if self.close_chunk(next)? {
                    return Ok(true);
                }
            }
            Instruction::Call(number) => self.check_call(number)?,
            Instruction::Return => self.check_return()?,
            _ => self.check_ordinary(instruction)?,
        }
        self.place = next;
        Ok(false)
    }

    /// Si la prochaine arrivée est ici ou avant, elle doit être ici, à la bonne hauteur.
    fn check_target(&mut self) -> Checked<()> {
        let here = Target {
            place: self.place,
            depth: self.depth,
        };
        match self.program.target(self.targets) {
            Some(target) if target.place <= self.place => {
                if target != here {
                    return Err(self.program.wrong_target(self.targets));
                }
                self.targets += 1;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn check_ordinary(&mut self, instruction: Instruction) -> Checked<()> {
        self.check_number(instruction)?;
        let (popped, pushed) = instruction.effect();
        let before = self.depth;
        self.pop(popped)?;
        self.check_variable(instruction)?;
        self.push(pushed)?;
        if let Some(number) = instruction.target() {
            let carried = match instruction {
                Instruction::And(_) | Instruction::Or(_) => before,
                _ => self.depth,
            };
            let here = self.chunk.start..self.chunk_end();
            let allowed = |target: Target| here.contains(&target.place) && target.depth == carried;
            if !self.program.target(number).is_some_and(allowed) {
                return Err(self.refuse(Fault::ForbiddenJump));
            }
        }
        if instruction.can_fail() {
            let Some((place, Position { line, column })) = self.program.entry(self.positions)
            else {
                return Err(self.refuse(Fault::WrongPosition));
            };
            if place != self.place || line == 0 || column == 0 {
                return Err(self.program.wrong_position(self.positions));
            }
            self.positions += 1;
        }
        Ok(())
    }

    /// Le texte, le tableau ou la case que nomme une instruction doit exister.
    fn check_number(&self, instruction: Instruction) -> Checked<()> {
        let Program { texts, arrays, .. } = self.program;
        let (number, count, fault) = match instruction {
            Instruction::Text(number) => (number, texts.count(), Fault::WrongText),
            Instruction::Array(number) | Instruction::Fill(number) => {
                (number, arrays.count(), Fault::WrongArray)
            }
            Instruction::Cell(number) => (number, arrays.cells(), Fault::WrongArray),
            _ => return Ok(()),
        };
        if usize::from(number) < count {
            Ok(())
        } else {
            Err(self.refuse(fault))
        }
    }

    fn check_variable(&mut self, instruction: Instruction) -> Checked<()> {
        let (number, writes) = match instruction {
            Instruction::Load(number) => (usize::from(number), false),
            Instruction::Store(number) => (usize::from(number), true),
            _ => return Ok(()),
        };
        if writes && number == self.variables && number < self.max_variables {
            self.variables += 1;
            return Ok(());
        }
        // En version 1, une variable ne change pas.
        let known = (self.chunk.first_variable..self.variables).contains(&number);
        if known && !(writes && self.version == 1) {
            Ok(())
        } else {
            Err(self.refuse(Fault::ForbiddenVariable))
        }
    }

    /// Une fonction n'appelle que celles qui la suivent : aucun cycle n'est donc possible.
    fn check_call(&mut self, number: u16) -> Checked<()> {
        let function = self.program.function(number);
        let Some(called) = function.filter(|_| number >= self.next_function) else {
            return Err(self.refuse(Fault::ForbiddenCall));
        };
        self.pop(called.parameters)?;
        let calls = usize::from(self.in_function()) + called.calls;
        self.chunk.calls = self.chunk.calls.max(calls);
        self.chunk.values = self.chunk.values.max(self.depth + called.values);
        if self.chunk.calls > MAX_CALLS || self.chunk.values > MAX_STACK {
            return Err(self.refuse(Fault::StackOverflow));
        }
        self.push(1)
    }

    fn check_return(&mut self) -> Checked<()> {
        if !self.in_function() {
            return Err(self.refuse(Fault::ForbiddenCall));
        }
        self.pop(1)?;
        if self.depth == 0 {
            Ok(())
        } else {
            Err(self.refuse(Fault::WrongEnd))
        }
    }

    /// Un `HALT` termine le programme ou une fonction. Renvoie vrai si c'est la fin du fichier.
    fn close_chunk(&mut self, next: usize) -> Checked<bool> {
        if self.depth != 0 {
            return Err(self.refuse(Fault::WrongEnd));
        }
        if self.in_function() {
            let number = self.next_function - 1;
            let found = (self.chunk.calls, self.chunk.values);
            let announced = self.program.function(number);
            if announced.is_none_or(|function| (function.calls, function.values) != found) {
                return Err(self.program.wrong_function(number));
            }
        }
        let Some(function) = self.program.function(self.next_function) else {
            return self.check_end(next).map(|()| true);
        };
        let Function {
            start,
            first_variable,
            parameters,
            ..
        } = function;
        if start != next
            || first_variable != self.variables
            || self.variables + parameters > self.max_variables
        {
            return Err(self.program.wrong_function(self.next_function));
        }
        self.variables += parameters;
        self.chunk = Chunk {
            start,
            first_variable,
            calls: 1,
            values: 0,
        };
        self.next_function += 1;
        Ok(false)
    }

    /// Rien ne doit rester dans le code ni dans les tables.
    fn check_end(&self, next: usize) -> Checked<()> {
        if !self.program.code_from(next).is_empty() {
            Err(self.refuse(Fault::WrongEnd))
        } else if self.program.entry(self.positions).is_some() {
            Err(self.program.wrong_position(self.positions))
        } else if self.program.target(self.targets).is_some() {
            Err(self.program.wrong_target(self.targets))
        } else {
            Ok(())
        }
    }

    fn in_function(&self) -> bool {
        self.next_function > 0
    }

    /// Place où finit le morceau en cours.
    fn chunk_end(&self) -> usize {
        match self.program.function(self.next_function) {
            Some(next) => next.start,
            None if self.version >= 3 => self.place + self.program.code_from(self.place).len(),
            // Avant NVC-3, une arrivée hors du code n'est signalée qu'à la fin.
            None => usize::MAX,
        }
    }

    fn pop(&mut self, count: usize) -> Checked<()> {
        let depth = self.depth.checked_sub(count);
        self.depth = depth.ok_or_else(|| self.refuse(Fault::StackUnderflow))?;
        Ok(())
    }

    fn push(&mut self, count: usize) -> Checked<()> {
        self.depth += count;
        self.chunk.values = self.chunk.values.max(self.depth);
        if self.depth > MAX_STACK {
            return Err(self.refuse(Fault::StackOverflow));
        }
        Ok(())
    }

    /// Défaut de l'instruction en cours.
    fn refuse(&self, fault: Fault) -> Refusal {
        Refusal {
            fault,
            offset: HEADER_BYTES + self.place,
        }
    }
}
