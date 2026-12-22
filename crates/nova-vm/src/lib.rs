//! Format `.nvc` de NOVA. Le contrat est `docs/NVC-1.md`.
//!
//! Ce paquet entrera tel quel dans le noyau. Il n'utilise donc ni bibliothèque
//! standard, ni allocation, ni fichier, ni terminal.

#![no_std]

pub mod format;
mod instruction;

pub use instruction::{Instruction, Operator};

/// Emplacement d'un caractère dans un source. Lignes et colonnes commencent à 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

impl Position {
    pub const START: Position = Position { line: 1, column: 1 };
}
