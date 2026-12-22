//! Programmes NOVA livrés avec l'image. Ils s'exécutent avec les droits du noyau, sans
//! isolation.

use core::fmt::{self, Display, Write};
use core::iter;

use nova_vm::{DEFAULT_BUDGET, Machine, Output, Program, Progress, Stop};
use origin_system::Ink::{Error, Quiet, Text};
use origin_system::{Count, Key};

use crate::File;
use crate::machine::clock::{self, TICKS_PER_SECOND};
use crate::machine::{Keyboard, Reserved, Serial};
use crate::terminal::Terminal;

/// Programme de la validation automatique.
pub const PATH: &str = "\\ORIGIN\\INIT.NVC";
/// Dossier des programmes que l'utilisateur peut lancer.
pub const FOLDER: &str = "\\ORIGIN\\PROGRAMS";

/// Étapes entre deux regards sur l'horloge et le clavier. Une fraction de milliseconde sous
/// QEMU, un peu plus si le programme écrit beaucoup.
const SLICE: u64 = 1_000;

const BROKEN: &str = "défaut de la machine virtuelle sur un fichier accepté";

static MACHINE: Reserved<Machine> = Reserved::new(Machine::new());

/// Machine qui exécute les programmes l'un après l'autre. Elle ne se prête qu'une fois.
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

/// Exécute un programme tant que `go_on`, appelée après chaque tranche, le permet.
fn follow<O: Output>(
    machine: &mut Machine,
    program: &Program,
    output: &mut O,
    mut go_on: impl FnMut(&mut O) -> bool,
) -> Result<Progress, Stop<O::Error>> {
    machine.restart();
    while machine.advance(program, output, SLICE)? == Progress::Paused {
        if !go_on(output) {
            return Ok(Progress::Paused);
        }
    }
    Ok(Progress::Finished)
}

/// Exécute un programme devant l'utilisateur, jusqu'à sa fin ou jusqu'à Ctrl+C. Les erreurs
/// ont le même texte que celles de `nova exec`.
pub fn run(
    file: &[u8],
    machine: &mut Machine,
    terminal: &mut Terminal,
    keyboard: &mut Keyboard,
) -> fmt::Result {
    const REFRESH: u64 = 4; // tops d'horloge laissés au programme entre deux images
    let program = match Program::load(file) {
        Ok(program) => program,
        Err(refusal) => return writeln!(terminal, "{Error}{refusal}{Text}"),
    };
    let mut next = clock::ticks() + REFRESH;
    let result = follow(machine, &program, terminal, |terminal| {
        if clock::ticks() >= next {
            terminal.refresh(false);
            next = clock::ticks() + REFRESH;
        }
        // Les autres touches tapées pendant un programme sont perdues.
        !iter::from_fn(|| keyboard.read()).any(|key| key == Key::Control('c'))
    });
    let steps = Count(machine.steps());
    match result {
        Ok(Progress::Finished) => writeln!(terminal, "{Quiet}Terminé. Étapes : {steps}.{Text}"),
        Ok(Progress::Paused) => {
            writeln!(terminal, "{Quiet}^C\nInterrompu. Étapes : {steps}.{Text}")
        }
        Err(Stop::Failed { place, failure }) => {
            let code = failure.code();
            writeln!(terminal, "{Error}{place}: erreur[{code}]: {failure}{Text}")
        }
        Err(Stop::Output(error)) => Err(error),
        Err(Stop::Broken) => panic!("{BROKEN}"),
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
            match follow(machine, &program, serial, |_| clock::ticks() < end) {
                Ok(Progress::Paused) => {
                    return writeln!(serial, "ORIGIN programme interrompu apres {seconds} s");
                }
                result => result.map(|_| ()),
            }
        }
    };
    match result {
        Ok(()) => writeln!(serial, "ORIGIN programme fini {} etapes", machine.steps()),
        Err(Stop::Failed { place, failure }) => {
            let code = failure.code();
            writeln!(
                serial,
                "ORIGIN programme arrete {place}: erreur[{code}]: {failure}"
            )
        }
        Err(Stop::Output(error)) => Err(error),
        Err(Stop::Broken) => panic!("{BROKEN}"),
    }
}
