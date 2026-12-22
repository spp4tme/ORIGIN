//! Format `.nvc` et machine virtuelle de NOVA. Le contrat est `docs/NVC-1.md`.
//!
//! Ce paquet entre tel quel dans le noyau. Il n'utilise donc ni bibliothèque
//! standard, ni allocation, ni fichier, ni terminal : l'appelant fournit les
//! octets, la mémoire et la sortie.

#![no_std]

use core::fmt;

pub mod format;
mod instruction;
mod machine;
mod program;

pub use instruction::{Instruction, Operator};
pub use machine::{Machine, Output, Stop};
pub use program::{Fault, Instructions, Placed, Program, Refusal};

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

/// Calcul dont le résultat exact ne tient pas sur 64 bits, erreur N501.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow {
    pub operator: Operator,
    /// Emplacement de l'opérateur dans le source.
    pub position: Position,
    pub left: i64,
    pub right: i64,
}

impl fmt::Display for Overflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Overflow {
            operator,
            left,
            right,
            ..
        } = self;
        write!(
            formatter,
            "débordement, {left} {} {right} dépasse 64 bits",
            operator.symbol()
        )
    }
}
