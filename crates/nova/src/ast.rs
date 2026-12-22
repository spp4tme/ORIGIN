//! Représentation en arbre d'un programme NOVA.

use crate::diagnostic::Position;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Statement {
    Let {
        name: String,
        /// Emplacement du nom, pour signaler une redéclaration.
        position: Position,
        value: Expression,
    },
    Print {
        value: Expression,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
    Integer(i64),
    Variable {
        name: String,
        position: Position,
    },
    /// Opérations de même priorité, calculées de gauche à droite.
    ///
    /// `9 - 3 - 2` donne `first = 9` et `rest = [- 3, - 2]`. Une longue somme
    /// reste ainsi une liste : seules les parenthèses creusent l'arbre, et leur
    /// nombre est borné.
    Chain {
        first: Box<Expression>,
        rest: Vec<Operation>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub operator: Operator,
    /// Emplacement de l'opérateur, pour signaler un débordement.
    pub position: Position,
    pub operand: Expression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
}

impl Operator {
    pub const fn symbol(self) -> char {
        match self {
            Operator::Add => '+',
            Operator::Subtract => '-',
            Operator::Multiply => '*',
        }
    }
}
