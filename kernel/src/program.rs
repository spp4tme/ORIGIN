//! Programme NOVA livré avec l'image. Il s'exécute avec les droits du noyau, sans
//! isolation.

use core::fmt::{Display, Error, Result, Write};

use nova_vm::{DEFAULT_BUDGET, Machine, Output, Program, Stop};

use crate::File;
use crate::machine::{Reserved, Serial};

/// Emplacement du programme sur le volume de démarrage.
pub const PATH: &str = "\\ORIGIN\\INIT.NVC";

static MACHINE: Reserved<Machine> = Reserved::new(Machine::new());

impl Output for Serial {
    type Error = Error;

    fn print(&mut self, value: impl Display) -> Result {
        writeln!(self, "{value}")
    }
}

/// Rend compte du programme de l'image, s'il existe.
pub fn report(file: File, serial: &mut Serial) -> Result {
    match file {
        Ok(Some(file)) => run(file, serial),
        Ok(None) => writeln!(serial, "ORIGIN programme absent"),
        Err(status) => writeln!(serial, "ORIGIN programme illisible {status:#x}"),
    }
}

/// Contrôle le fichier, l'exécute et rend compte sur le port série. Les erreurs ont le
/// même texte que celles de `nova exec`.
fn run(file: &[u8], serial: &mut Serial) -> Result {
    let program = match Program::load(file) {
        Ok(program) => program,
        Err(refusal) => return writeln!(serial, "ORIGIN programme refuse {refusal}"),
    };
    writeln!(serial, "ORIGIN programme {:08X}", program.fingerprint())?;
    let machine = MACHINE.take().expect("un seul programme par démarrage");
    match machine.run(&program, serial, DEFAULT_BUDGET) {
        Ok(()) => writeln!(serial, "ORIGIN programme fini {} etapes", machine.steps()),
        Err(Stop::Failed { place, failure }) => {
            let code = failure.code();
            writeln!(
                serial,
                "ORIGIN programme arrete {place}: erreur[{code}]: {failure}"
            )
        }
        Err(Stop::Output(error)) => Err(error),
        Err(Stop::Broken) => panic!("défaut de la machine virtuelle sur un fichier accepté"),
    }
}
