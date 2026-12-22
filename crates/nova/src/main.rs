//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use nova::{MAX_SOURCE_BYTES, RunError};

const USAGE: &str = "\
Utilisation :
  nova run <fichier.nova>   exécute un programme avec l'interpréteur de référence
  nova --help               affiche cette aide
  nova --version            affiche la version
";

/// Codes de retour, fixés par `docs/NOVA-0.md`.
mod exit {
    pub const SUCCESS: u8 = 0;
    pub const REFUSED: u8 = 1;
    pub const USAGE: u8 = 2;
    pub const INPUT_OUTPUT: u8 = 3;
    pub const RUNTIME: u8 = 4;
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let is = |index: usize, word: &str| arguments.get(index).is_some_and(|given| given == word);
    ExitCode::from(match arguments.len() {
        1 if is(0, "--help") => print_text(USAGE),
        1 if is(0, "--version") => print_text(concat!("nova ", env!("CARGO_PKG_VERSION"), "\n")),
        2 if is(0, "run") => run(Path::new(&arguments[1])),
        _ => {
            report(USAGE);
            exit::USAGE
        }
    })
}

fn run(path: &Path) -> u8 {
    let source = match read_source(path) {
        Ok(source) => source,
        Err(error) => {
            report(&format!(
                "nova: lecture de « {} » impossible : {error}\n",
                path.display()
            ));
            return exit::INPUT_OUTPUT;
        }
    };
    let name = path.display().to_string();
    let program = match nova::analyze(&source) {
        Ok(program) => program,
        Err(diagnostic) => {
            report(&diagnostic.render(&name, &source));
            return exit::REFUSED;
        }
    };
    let mut output = BufWriter::new(io::stdout().lock());
    let result = nova::interpret(&program, &mut output);
    // Les affichages déjà faits sortent avant le message d'erreur.
    let flushed = output.flush();
    match (result, flushed) {
        (Ok(()), Ok(())) => exit::SUCCESS,
        (Err(RunError::Language(diagnostic)), Ok(())) => {
            report(&diagnostic.render(&name, &source));
            exit::RUNTIME
        }
        (Err(RunError::Output(error)), _) | (_, Err(error)) => {
            report(&format!(
                "nova: écriture de la sortie impossible : {error}\n"
            ));
            exit::INPUT_OUTPUT
        }
    }
}

/// Lit au plus un octet de trop, assez pour constater qu'un source est trop
/// grand sans charger un fichier énorme.
fn read_source(path: &Path) -> io::Result<Vec<u8>> {
    let mut source = Vec::new();
    File::open(path)?
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut source)?;
    Ok(source)
}

fn print_text(text: &str) -> u8 {
    match io::stdout().write_all(text.as_bytes()) {
        Ok(()) => exit::SUCCESS,
        Err(_) => exit::INPUT_OUTPUT,
    }
}

/// Écrit sur la sortie d'erreur. Si elle est fermée, il n'y a plus personne à prévenir.
fn report(message: &str) {
    let _ = io::stderr().write_all(message.as_bytes());
}
