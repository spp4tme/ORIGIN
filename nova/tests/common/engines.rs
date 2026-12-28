//! Les deux moteurs, observés de la même façon.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt::Display;
use std::fs;
use std::path::Path;

use nova::diagnostic::Diagnostic;
use nova::{Project, RunError, Unreadable};
use nova_vm::format::{CHECKSUM_BYTES, checksum};
use nova_vm::{Machine, Output, Program, Progress, Stop};

use super::MAIN;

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

/// Fichiers d'un programme, d'après leur chemin dans la racine. Le principal est [`MAIN`].
#[derive(Default)]
pub struct Sources(pub BTreeMap<String, Vec<u8>>);

impl Sources {
    pub fn alone(source: &[u8]) -> Self {
        Sources::new(&[(MAIN, source)])
    }

    pub fn new(files: &[(&str, &[u8])]) -> Self {
        let file = |(path, content): &(&str, &[u8])| (path.to_string(), content.to_vec());
        Sources(files.iter().map(file).collect())
    }

    /// Un fichier seul, ou tous ceux du dossier d'un fichier principal.
    pub fn read(main: &Path) -> Self {
        if !main.ends_with(MAIN) {
            return Sources::alone(&fs::read(main).expect("programme du corpus"));
        }
        let mut sources = Sources::default();
        sources.gather(main.parent().expect("dossier du cas"), "");
        sources
    }

    fn gather(&mut self, folder: &Path, before: &str) {
        for entry in fs::read_dir(folder).expect("dossier du corpus") {
            let path = entry.expect("entrée lisible").path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let inside = format!("{before}{name}");
            if path.is_dir() {
                self.gather(&path, &format!("{inside}/"));
            } else {
                self.0
                    .insert(inside, fs::read(&path).expect("fichier du cas"));
            }
        }
    }

    pub fn analyze(&self) -> (Project, Result<nova::Program, Diagnostic>) {
        let mut project = Project::new(Some(MAIN.to_string()), self.0[MAIN].clone());
        let program = project.analyze(|path| {
            self.0.get(path).cloned().ok_or_else(|| Unreadable {
                message: "absent".to_string(),
                help: None,
                is_absent: true,
            })
        });
        (project, program)
    }

    pub fn compile(&self) -> Vec<u8> {
        let (project, program) = self.analyze();
        let program = program.unwrap_or_else(|error| {
            let source = project.source(error.position);
            panic!("{}", error.render("source", &source.content))
        });
        nova::compile(&program)
    }

    /// Interpréteur de référence. Un source refusé donne aussi une observation.
    pub fn interpret(&self, budget: u64) -> Observed {
        let mut output = Vec::new();
        let (project, program) = self.analyze();
        let result = program.map_err(RunError::Language);
        let result = result.and_then(|program| nova::interpret(&program, &mut output, budget));
        let (result, position, message) = match result {
            Ok(()) => ("ok", "-".to_string(), String::new()),
            Err(RunError::Language(error)) => {
                let path = project.source(error.position).path.as_ref();
                let position = match path.filter(|_| error.position.file > 0) {
                    Some(module) => format!("{module}:{}", error.position),
                    None => error.position.to_string(),
                };
                (error.code.as_str(), position, error.message)
            }
            Err(RunError::Output(error)) => panic!("écriture en mémoire refusée : {error}"),
        };
        Observed {
            result: result.to_string(),
            position,
            message,
            output: String::from_utf8(output).expect("sortie en UTF-8"),
        }
    }
}

/// Programme d'un seul fichier.
pub fn interpret(source: &[u8], budget: u64) -> Observed {
    Sources::alone(source).interpret(budget)
}

pub fn compile(source: &str) -> Vec<u8> {
    Sources::alone(source.as_bytes()).compile()
}
/// Recalcule la somme de contrôle d'un fichier modifié.
pub fn seal(file: &mut [u8]) {
    let end = file.len() - CHECKSUM_BYTES;
    let sum = checksum(&file[..end]);
    file[end..].copy_from_slice(&sum.to_le_bytes());
}
