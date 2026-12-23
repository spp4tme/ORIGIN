//! Erreurs qui arrêtent un programme en cours d'exécution, communes aux deux moteurs.

use core::fmt;

use crate::Operator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Le résultat exact ne tient pas sur 64 bits.
    Overflow {
        left: i64,
        operator: Operator,
        right: i64,
    },
    /// De même pour l'opposé du plus petit entier, le seul à n'en pas avoir.
    NegationOverflow,
    /// L'opérateur est une division ou un reste.
    DivisionByZero {
        left: i64,
        operator: Operator,
    },
    /// `length` est le nombre de cases du tableau.
    MissingCell {
        index: i64,
        length: usize,
    },
    BudgetExhausted {
        budget: u64,
    },
    /// Dans un fichier fabriqué, une valeur prise pour un texte ou pour un tableau n'en
    /// désigne aucun.
    UnknownText {
        value: i64,
    },
    UnknownArray {
        value: i64,
    },
}

impl Failure {
    pub const fn code(self) -> &'static str {
        match self {
            Failure::Overflow { .. } | Failure::NegationOverflow => "N501",
            Failure::DivisionByZero { .. } => "N502",
            Failure::MissingCell { .. } => "N503",
            Failure::BudgetExhausted { .. } => "B301",
            Failure::UnknownText { .. } | Failure::UnknownArray { .. } => "B302",
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Overflow {
                left,
                operator,
                right,
            } => {
                let symbol = operator.symbol();
                write!(
                    formatter,
                    "débordement, {left} {symbol} {right} dépasse 64 bits"
                )
            }
            Failure::NegationOverflow => {
                write!(
                    formatter,
                    "débordement, l'opposé de {} dépasse 64 bits",
                    i64::MIN
                )
            }
            Failure::DivisionByZero { left, operator } => {
                write!(
                    formatter,
                    "division par zéro, {left} {} 0",
                    operator.symbol()
                )
            }
            Failure::MissingCell { index, length: 0 } => {
                write!(formatter, "case {index} absente, ce tableau est vide")
            }
            Failure::MissingCell { index, length } => {
                write!(formatter, "case {index} absente, ce tableau en a {length}")
            }
            Failure::BudgetExhausted { budget } => {
                write!(formatter, "budget de {budget} étapes épuisé")
            }
            Failure::UnknownText { value } => {
                write!(formatter, "la valeur {value} ne désigne aucun texte")
            }
            Failure::UnknownArray { value } => {
                write!(formatter, "la valeur {value} ne désigne aucun tableau")
            }
        }
    }
}
