//! Récit d'une faute du processeur : son nom, l'endroit et l'accès refusé.

use core::fmt;
use core::ops::Range;

/// Ce que le processeur et le noyau savent au moment de la faute.
pub struct Fault {
    pub vector: u64,
    /// Précision ajoutée par le processeur pour certaines fautes, zéro sinon.
    pub code: u64,
    /// Adresse de l'instruction qui n'a pas abouti.
    pub instruction: u64,
    /// Sommet de la pile à cet instant.
    pub stack: u64,
    /// Dernière adresse refusée par la mémoire.
    pub address: u64,
    /// Adresses occupées par le noyau.
    pub kernel: Range<u64>,
}

const DOUBLE: u64 = 8;
const MEMORY: u64 = 14;

/// Détails du code d'un accès refusé, un par bit.
const PRESENT: u64 = 1;
const WRITE: u64 = 1 << 1;
const EXECUTE: u64 = 1 << 4;

fn name(vector: u64) -> &'static str {
    match vector {
        0 => "division impossible",
        1 => "point d'observation",
        2 => "alerte du matériel",
        3 => "point d'arrêt",
        4 => "débordement",
        5 => "indice hors limites",
        6 => "instruction invalide",
        7 => "calcul flottant interdit",
        DOUBLE => "faute double",
        10 => "tâche invalide",
        11 => "segment absent",
        12 => "pile invalide",
        13 => "protection générale",
        MEMORY => "accès mémoire refusé",
        16 | 19 => "calcul flottant impossible",
        17 => "adresse mal alignée",
        18 => "panne du matériel",
        _ => "faute inconnue",
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}, en ", self.vector, name(self.vector))?;
        // Le micrologiciel place le noyau où il veut. Un décalage se retrouve d'un
        // démarrage à l'autre, pas une adresse.
        if self.kernel.contains(&self.instruction) {
            write!(
                formatter,
                "noyau+{:#x}",
                self.instruction - self.kernel.start
            )?;
        } else {
            write!(formatter, "{:#x}", self.instruction)?;
        }
        match self.vector {
            DOUBLE => write!(formatter, ", pile en {:#x}", self.stack),
            MEMORY => {
                let access = match self.code {
                    code if code & EXECUTE != 0 => "exécution",
                    code if code & WRITE != 0 => "écriture",
                    _ => "lecture",
                };
                let page = if self.code & PRESENT == 0 {
                    "absente"
                } else {
                    "protégée"
                };
                write!(formatter, ", {access} en {:#x}, page {page}", self.address)
            }
            _ if self.code != 0 => write!(formatter, ", code {:#x}", self.code),
            _ => Ok(()),
        }
    }
}
