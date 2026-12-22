//! Programmes NOVA livrés avec l'image. Ils s'exécutent avec les droits du noyau, sans
//! isolation.

use core::fmt::{self, Display, Write};

use nova_vm::{DEFAULT_BUDGET, Machine, Output, Program, Progress, Stop};
use origin_system::Ink::{Error, Quiet, Text};
use origin_system::{Count, End};

use crate::File;
use crate::machine::clock::{self, TICKS_PER_SECOND};
use crate::machine::{Reserved, Serial};
use crate::terminal::Terminal;

/// Programme de la validation automatique.
pub const PATH: &str = "\\ORIGIN\\INIT.NVC";
/// Dossier des programmes que l'utilisateur peut lancer.
pub const FOLDER: &str = "\\ORIGIN\\PROGRAMS";

/// Étapes d'un tour. Entre deux, le noyau regarde l'horloge et le clavier. Une fraction de
/// milliseconde sous QEMU, un peu plus si le programme écrit beaucoup.
pub const SLICE: u64 = 1_000;

static MACHINE: Reserved<Machine> = Reserved::new(Machine::new());

/// Machine des programmes que l'utilisateur attend, l'un après l'autre. Elle ne se prête
/// qu'une fois.
pub fn machine() -> &'static mut Machine {
    MACHINE.take().expect("machine NOVA déjà prêtée")
}

impl Output for Serial {
    type Error = fmt::Error;

    fn print(&mut self, value: impl Display) -> fmt::Result {
        writeln!(self, "{value}")
    }
}

impl Output for Terminal {
    type Error = fmt::Error;

    fn print(&mut self, value: impl Display) -> fmt::Result {
        writeln!(self, "{value}")
    }
}

/// Dernière ligne d'un programme : comment il a fini, après combien d'étapes. Les erreurs ont
/// le même texte que celles de `nova exec`.
pub struct Conclusion(pub End<Stop<fmt::Error>>, pub u64);

impl Display for Conclusion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Conclusion(end, steps) = self;
        let steps = Count(*steps);
        match end {
            End::Finished => write!(formatter, "{Quiet}Terminé. Étapes : {steps}.{Text}"),
            End::Stopped => write!(formatter, "{Quiet}Interrompu. Étapes : {steps}.{Text}"),
            End::Failed(stop) => write!(formatter, "{Error}{stop}{Text}"),
        }
    }
}

/// Ce qui arrête un programme trop long pendant une validation automatique.
pub enum Limit {
    /// Le nombre d'étapes, comme avec `nova exec` : toujours au même endroit.
    Steps,
    Seconds(u64),
}

/// Exécute le programme de l'image, s'il existe, et rend compte sur le port série.
pub fn report(file: File, serial: &mut Serial, limit: Limit) -> fmt::Result {
    let file = match file {
        Ok(Some(file)) => file,
        Ok(None) => return writeln!(serial, "ORIGIN programme absent"),
        Err(status) => return writeln!(serial, "ORIGIN programme illisible {status:#x}"),
    };
    let program = match Program::load(file) {
        Ok(program) => program,
        Err(refusal) => return writeln!(serial, "ORIGIN programme refuse {refusal}"),
    };
    writeln!(serial, "ORIGIN programme {:08X}", program.fingerprint())?;
    let machine = machine();
    let result = match limit {
        Limit::Steps => machine.run(&program, serial, DEFAULT_BUDGET),
        Limit::Seconds(seconds) => {
            let end = clock::ticks() + seconds * TICKS_PER_SECOND;
            machine.restart();
            loop {
                match machine.advance(&program, serial, SLICE) {
                    Ok(Progress::Paused) if clock::ticks() < end => {}
                    Ok(Progress::Paused) => {
                        return writeln!(serial, "ORIGIN programme interrompu apres {seconds} s");
                    }
                    Ok(Progress::Finished) => break Ok(()),
                    Err(stop) => break Err(stop),
                }
            }
        }
    };
    match result {
        Ok(()) => writeln!(serial, "ORIGIN programme fini {} etapes", machine.steps()),
        Err(stop @ Stop::Failed { .. }) => writeln!(serial, "ORIGIN programme arrete {stop}"),
        Err(Stop::Output(error)) => Err(error),
        Err(Stop::Broken) => panic!("défaut de la machine virtuelle sur un fichier accepté"),
    }
}
