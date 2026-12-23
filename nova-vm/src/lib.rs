//! Format `.nvc` et machine virtuelle de NOVA. Les contrats sont `docs/NVC-1.md` à
//! `docs/NVC-4.md`, un par version du format.
//!
//! Ce paquet entre tel quel dans le noyau. Il n'utilise donc ni bibliothèque
//! standard, ni allocation, ni fichier, ni terminal : l'appelant fournit les
//! octets, la mémoire et la sortie.

#![no_std]

use core::fmt;

mod failure;
pub mod format;
mod instruction;
mod machine;
mod program;
mod tables;
mod verifier;

pub use failure::Failure;
pub use instruction::{Instruction, Operator, negate};
pub use machine::{Machine, Output, Place, Progress, Stop};
pub use program::{Fault, Placed, Program, Refusal};
pub use tables::{is_allowed_in_text, is_misleading, print_steps};

/// Étapes accordées à un programme quand personne n'en décide autrement, sur le PC
/// comme dans le noyau.
pub const DEFAULT_BUDGET: u64 = 10_000_000;

/// Emplacement d'un caractère dans un source. Lignes et colonnes commencent à 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

impl Position {
    pub const START: Position = Position { line: 1, column: 1 };
}

impl fmt::Display for Position {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}
