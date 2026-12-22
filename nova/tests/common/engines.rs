//! Les deux moteurs, observés de la même façon.

use std::convert::Infallible;
use std::fmt::Display;

use nova::RunError;
use nova_vm::format::{CHECKSUM_BYTES, checksum};
use nova_vm::{Machine, Output, Program, Progress, Stop};

pub const NO_LIMIT: u64 = u64::MAX;

/// Ce qu'un moteur laisse voir d'une exécution.
#[derive(Debug, PartialEq, Eq)]
pub struct Observed {
    /// `ok` ou un code d'erreur.
    pub result: String,
    pub position: String,
    pub message: String,
    pub output: String,
}

/// Sortie qui garde les affichages en mémoire.
#[derive(Default)]
struct Screen(String);

impl Output for Screen {
    type Error = Infallible;

    fn print(&mut self, value: impl Display) -> Result<(), Infallible> {
        self.0 += &format!("{value}\n");
        Ok(())
    }
}

/// Machine virtuelle, d'un seul trait.
pub fn execute(machine: &mut Machine, program: &Program, budget: u64) -> Observed {
    let mut screen = Screen::default();
    let result = machine.run(program, &mut screen, budget);
    observe(result, screen)
}

/// Machine virtuelle, arrêtée puis reprise toutes les `slice` étapes.
pub fn execute_in_slices(
    machine: &mut Machine,
    program: &Program,
    budget: u64,
    slice: u64,
) -> Observed {
    let mut screen = Screen::default();
    machine.restart();
    let result = loop {
        let steps = slice.min(budget - machine.steps());
        match machine.advance(program, &mut screen, steps) {
            Ok(Progress::Paused) if machine.steps() == budget => {
                break Err(machine.exhausted(budget));
            }
            Ok(Progress::Paused | Progress::Blocked) => {}
            Ok(Progress::Finished) => break Ok(()),
            Err(stop) => break Err(stop),
        }
    };
    observe(result, screen)
}

fn observe(result: Result<(), Stop<Infallible>>, screen: Screen) -> Observed {
    let (result, position, message) = match result {
        Ok(()) => ("ok", "-".to_string(), String::new()),
        Err(Stop::Failed { place, failure }) => {
            (failure.code(), place.to_string(), failure.to_string())
        }
        Err(Stop::Output(never)) => match never {},
        Err(Stop::Broken) => ("défaut interne", "-".to_string(), String::new()),
    };
    Observed {
        result: result.to_string(),
        position,
        message,
        output: screen.0,
    }
}

/// Interpréteur de référence. Un source refusé donne aussi une observation.
pub fn interpret(source: &[u8], budget: u64) -> Observed {
    let mut output = Vec::new();
    let result = nova::analyze(source).map_err(RunError::Language);
    let result = result.and_then(|program| nova::interpret(&program, &mut output, budget));
    let (result, position, message) = match result {
        Ok(()) => ("ok", "-".to_string(), String::new()),
        Err(RunError::Language(error)) => (
            error.code.as_str(),
            error.position.to_string(),
            error.message,
        ),
        Err(RunError::Output(error)) => panic!("écriture en mémoire refusée : {error}"),
    };
    Observed {
        result: result.to_string(),
        position,
        message,
        output: String::from_utf8(output).expect("sortie en UTF-8"),
    }
}

pub fn compile(source: &str) -> Vec<u8> {
    match nova::analyze(source.as_bytes()) {
        Ok(program) => nova::compile(&program),
        Err(error) => panic!("{}", error.render("source", source.as_bytes())),
    }
}

/// Recalcule la somme de contrôle d'un fichier modifié.
pub fn seal(file: &mut [u8]) {
    let end = file.len() - CHECKSUM_BYTES;
    let sum = checksum(&file[..end]);
    file[end..].copy_from_slice(&sum.to_le_bytes());
}
