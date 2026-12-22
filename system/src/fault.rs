//! Récit d'une faute du processeur : son nom, l'endroit et l'accès refusé.

use core::fmt;
use core::ops::Range;

/// Ce que le processeur et le noyau savent au moment de la faute.
#[derive(Clone, Debug)]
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
    /// Page interdite sous la pile du code fautif.
    pub guard: Range<u64>,
}

const DOUBLE: u64 = 8;
const MEMORY: u64 = 14;

/// Détails du code d'un accès refusé, un par bit.
const PRESENT: u64 = 1;
const WRITE: u64 = 1 << 1;
const FROM_PROGRAM: u64 = 1 << 2;
const BROKEN_TABLE: u64 = 1 << 3;
const EXECUTE: u64 = 1 << 4;

impl Fault {
    /// Vrai si une faute survenue pendant un programme est la sienne. Les autres viennent du
    /// noyau ou du matériel : elles restent des pannes de la machine.
    pub fn is_the_program_s(&self) -> bool {
        match self.vector {
            MEMORY => self.code & (FROM_PROGRAM | BROKEN_TABLE) == FROM_PROGRAM,
            // Alerte et panne du matériel, faute double, tâche invalide.
            2 | DOUBLE | 10 | 18 => false,
            0..=7 | 11..=13 | 16 | 17 | 19 => true,
            _ => false,
        }
    }
}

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

/// Adresse, comptée depuis le début du noyau si elle s'y trouve. Le micrologiciel le place
/// où il veut : un décalage se retrouve d'un démarrage à l'autre, pas une adresse.
struct Place<'a>(u64, &'a Range<u64>);

impl fmt::Display for Place<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Place(address, kernel) = self;
        if kernel.contains(address) {
            write!(formatter, "noyau+{:#x}", address - kernel.start)
        } else {
            write!(formatter, "{address:#x}")
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let instruction = Place(self.instruction, &self.kernel);
        write!(
            formatter,
            "{} {}, en {instruction}",
            self.vector,
            name(self.vector)
        )?;
        match self.vector {
            DOUBLE | MEMORY if self.guard.contains(&self.address) => {
                formatter.write_str(", pile épuisée")
            }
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
                let address = Place(self.address, &self.kernel);
                write!(formatter, ", {access} en {address}, page {page}")
            }
            _ if self.code != 0 => write!(formatter, ", code {:#x}", self.code),
            _ => Ok(()),
        }
    }
}
