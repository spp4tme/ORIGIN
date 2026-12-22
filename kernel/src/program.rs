//! Programmes NOVA livrés avec l'image, et compte rendu de celui de la validation automatique.

use core::fmt::{self, Display, Write};
use core::ops::ControlFlow;

use nova_vm::DEFAULT_BUDGET;
use nova_vm::format::checksum;
use origin_system::Ink::{Error, Quiet, Text};
use origin_system::{Count, End, State};

use crate::Boot;
use crate::machine::Serial;
use crate::machine::clock::{self, TICKS_PER_SECOND};
use crate::process::{Failure, Process};

/// Programme de la validation automatique.
pub const PATH: &str = "\\ORIGIN\\INIT.NVC";
/// Dossier des programmes que l'utilisateur peut lancer.
pub const FOLDER: &str = "\\ORIGIN\\PROGRAMS";

/// Dernière ligne d'un programme : comment il a fini, après combien d'étapes. Les erreurs ont
/// le même texte que celles de `nova exec`.
pub struct Conclusion(pub End<Failure>, pub u64);

impl Display for Conclusion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Conclusion(end, steps) = self;
        let steps = Count(*steps);
        match end {
            End::Finished => write!(formatter, "{Quiet}Terminé. Étapes : {steps}.{Text}"),
            End::Stopped => write!(formatter, "{Quiet}Interrompu. Étapes : {steps}.{Text}"),
            End::Failed(failure) => write!(formatter, "{Error}{failure}{Text}"),
        }
    }
}

/// Ce qui arrête un programme trop long pendant une validation automatique.
pub struct Limit {
    /// Comptées par l'exécuteur, comme avec `nova exec` : toujours au même endroit.
    pub steps: u64,
    /// Comptées par le noyau, quoi que fasse l'exécuteur.
    pub seconds: u64,
}

impl Limit {
    pub const USUAL: Limit = Limit {
        steps: DEFAULT_BUDGET,
        seconds: 60,
    };
}

/// Exécute le programme de l'image, s'il existe, et rend compte sur le port série.
pub fn report(boot: &mut Boot, serial: &mut Serial, limit: Limit) -> fmt::Result {
    let file = match boot.program {
        Ok(Some(file)) => file,
        Ok(None) => return writeln!(serial, "ORIGIN programme absent"),
        Err(status) => return writeln!(serial, "ORIGIN programme illisible {status:#x}"),
    };
    let runner = match &boot.runner {
        Ok(runner) => runner,
        Err(unusable) => return writeln!(serial, "ORIGIN programme impossible {unusable}"),
    };
    // La somme rangée à la fin de tout fichier entier, calculée ici d'après le reste.
    let (content, _) = file.split_at(file.len().saturating_sub(size_of::<u32>()));
    writeln!(serial, "ORIGIN programme {:08X}", checksum(content))?;
    let process = Process::new(runner, file, limit.steps, &mut boot.memory);
    let mut process = process.expect("pas assez de mémoire pour un programme");
    let last_tick = clock::ticks() + limit.seconds * TICKS_PER_SECOND;
    let end = loop {
        let turn = process.advance(|line| writeln!(serial, "{line}").map(|()| State::Ready));
        match turn {
            ControlFlow::Break(end) => break end,
            ControlFlow::Continue(_) if clock::ticks() < last_tick => {}
            ControlFlow::Continue(_) => break End::Stopped,
        }
    };
    let (steps, seconds) = (process.steps, limit.seconds);
    process.free(&mut boot.memory);
    match end {
        End::Finished => writeln!(serial, "ORIGIN programme fini {steps} etapes"),
        End::Stopped => writeln!(serial, "ORIGIN programme interrompu apres {seconds} s"),
        End::Failed(Failure::Refused(text)) => writeln!(serial, "ORIGIN programme refuse {text}"),
        End::Failed(Failure::Unshown) => Err(fmt::Error),
        End::Failed(failure) => writeln!(serial, "ORIGIN programme arrete {failure}"),
    }
}
