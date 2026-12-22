//! Programme NOVA livré avec l'image. Il s'exécute avec les droits du noyau, sans
//! isolation.

use core::fmt::{Error, Result, Write};

use nova_vm::{Machine, Output, Program, Stop};

use crate::machine::{Reserved, Serial};

/// Emplacement du programme sur le volume de démarrage.
pub const PATH: &str = "\\ORIGIN\\INIT.NVC";

/// Même valeur par défaut que `nova exec`.
const BUDGET: u64 = 1_000_000;

static MACHINE: Reserved<Machine> = Reserved::new(Machine::new());

impl Output for Serial {
    type Error = Error;

    fn print(&mut self, value: i64) -> Result {
        writeln!(self, "{value}")
    }
}

/// Contrôle le fichier, l'exécute et rend compte sur le port série. Les erreurs ont le
/// même texte que celles de `nova exec`.
pub fn run(file: &[u8], serial: &mut Serial) -> Result {
    let program = match Program::load(file) {
        Ok(program) => program,
        Err(refusal) => return writeln!(serial, "ORIGIN programme refuse {refusal}"),
    };
    writeln!(serial, "ORIGIN programme {:08X}", program.fingerprint())?;
    let machine = MACHINE.take().expect("un seul programme par démarrage");
    match machine.run(&program, serial, BUDGET) {
        Ok(()) => writeln!(serial, "ORIGIN programme fini {} etapes", machine.steps()),
        Err(Stop::Overflow(overflow)) => {
            let position = overflow.position;
            writeln!(
                serial,
                "ORIGIN programme arrete {position}: erreur[N501]: {overflow}"
            )
        }
        Err(Stop::BudgetExhausted { offset }) => writeln!(
            serial,
            "ORIGIN programme arrete +{offset}: erreur[B301]: budget de {BUDGET} étapes épuisé"
        ),
        Err(Stop::Output(error)) => Err(error),
        Err(Stop::Broken) => panic!("défaut de la machine virtuelle sur un fichier accepté"),
    }
}
