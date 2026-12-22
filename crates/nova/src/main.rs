//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::{panic, thread};

use nova::diagnostic::Diagnostic;
use nova::{MAX_SOURCE_BYTES, RunError};
use nova_vm::format::MAX_FILE_BYTES;
use nova_vm::{DEFAULT_BUDGET, Machine, Program, Stop};

const USAGE: &str = "\
Utilisation :
  nova run [--budget <étapes>] <fichier.nova>    exécute un source avec l'interpréteur de référence
  nova compile <source.nova> <sortie.nvc>        traduit un source en bytecode
  nova exec [--budget <étapes>] <fichier.nvc>    exécute un bytecode avec la machine virtuelle
  nova dump <fichier.nvc>                        montre les instructions d'un bytecode
  nova --help                                    affiche cette aide
  nova --version                                 affiche la version
";

/// Codes de retour, fixés par `docs/NOVA-0.md` et `docs/NVC-1.md`.
mod exit {
    pub const SUCCESS: u8 = 0;
    pub const REFUSED: u8 = 1;
    pub const USAGE: u8 = 2;
    pub const INPUT_OUTPUT: u8 = 3;
    pub const RUNTIME: u8 = 4;
    pub const BYTECODE: u8 = 5;
}

/// Code de retour d'un échec déjà expliqué sur la sortie d'erreur.
type Failed = u8;

/// Le programme le plus imbriqué que NOVA accepte demande environ 1,5 Mio de pile sans
/// optimisation. Windows n'en donne qu'un au fil principal.
const STACK_BYTES: usize = 8 << 20;

fn main() -> ExitCode {
    let worker = thread::Builder::new().stack_size(STACK_BYTES).spawn(work);
    match worker.expect("création du fil d'exécution").join() {
        Ok(result) => ExitCode::from(result.err().unwrap_or(exit::SUCCESS)),
        Err(defect) => panic::resume_unwind(defect),
    }
}

fn work() -> Result<(), Failed> {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [option] if option == "--help" => print_text(USAGE),
        [option] if option == "--version" => {
            print_text(concat!("nova ", env!("CARGO_PKG_VERSION"), "\n"))
        }
        [command, source] if command == "run" => run(Path::new(source), DEFAULT_BUDGET),
        [command, source, target] if command == "compile" => {
            compile(Path::new(source), Path::new(target))
        }
        [command, file] if command == "exec" => exec(Path::new(file), DEFAULT_BUDGET),
        [command, option, budget, file]
            if option == "--budget" && (command == "run" || command == "exec") =>
        {
            match budget.to_str().map(str::parse) {
                Some(Ok(budget)) if command == "run" => run(Path::new(file), budget),
                Some(Ok(budget)) => exec(Path::new(file), budget),
                _ => Err(fail(
                    exit::USAGE,
                    "nova: le budget doit être un nombre d'étapes\n",
                )),
            }
        }
        [command, file] if command == "dump" => dump(Path::new(file)),
        _ => Err(fail(exit::USAGE, USAGE)),
    }
}

fn run(path: &Path, budget: u64) -> Result<(), Failed> {
    let source = read(path, MAX_SOURCE_BYTES)?;
    let program = analyze(path, &source)?;
    let mut output = BufWriter::new(io::stdout().lock());
    let result = nova::interpret(&program, &mut output, budget);
    // Les affichages déjà faits sortent avant le message d'erreur.
    output.flush().map_err(output_failed)?;
    result.map_err(|error| match error {
        RunError::Language(diagnostic) => explain(exit::RUNTIME, path, &source, &diagnostic),
        RunError::Output(error) => output_failed(error),
    })
}

fn compile(path: &Path, target: &Path) -> Result<(), Failed> {
    if target
        .extension()
        .is_none_or(|extension| extension != "nvc")
    {
        return Err(fail(
            exit::USAGE,
            "nova: le fichier de sortie doit finir par .nvc\n",
        ));
    }
    let source = read(path, MAX_SOURCE_BYTES)?;
    let program = analyze(path, &source)?;
    fs::write(target, nova::compile(&program)).map_err(|error| {
        let message = format!(
            "nova: écriture de « {} » impossible : {error}\n",
            target.display()
        );
        fail(exit::INPUT_OUTPUT, &message)
    })
}

/// Affichages de la machine virtuelle, dans la forme de l'interpréteur.
struct Lines<W>(W);

impl<W: Write> nova_vm::Output for Lines<W> {
    type Error = io::Error;

    fn print(&mut self, value: impl fmt::Display) -> io::Result<()> {
        writeln!(self.0, "{value}")
    }
}

fn exec(path: &Path, budget: u64) -> Result<(), Failed> {
    let file = read(path, MAX_FILE_BYTES)?;
    let program = load(path, &file)?;
    let mut output = Lines(BufWriter::new(io::stdout().lock()));
    let result = Machine::new().run(&program, &mut output, budget);
    output.0.flush().map_err(output_failed)?;
    let path = path.display();
    result.map_err(|stop| match stop {
        Stop::Failed { place, failure } => {
            let code = failure.code();
            fail(
                exit::RUNTIME,
                &format!("{path}:{place}: erreur[{code}]: {failure}\n"),
            )
        }
        Stop::Output(error) => output_failed(error),
        Stop::Broken => unreachable!("défaut de la machine virtuelle sur un fichier accepté"),
    })
}

fn dump(path: &Path) -> Result<(), Failed> {
    let file = read(path, MAX_FILE_BYTES)?;
    let instructions = load(path, &file)?.instructions();
    let text: String = instructions.map(|placed| format!("{placed}\n")).collect();
    print_text(&text)
}

fn load<'f>(path: &Path, file: &'f [u8]) -> Result<Program<'f>, Failed> {
    Program::load(file)
        .map_err(|refusal| fail(exit::BYTECODE, &format!("{}:{refusal}\n", path.display())))
}

/// Lit au plus un octet de trop, assez pour constater qu'un fichier est trop
/// grand sans le charger en entier.
fn read(path: &Path, max_bytes: usize) -> Result<Vec<u8>, Failed> {
    let mut content = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max_bytes as u64 + 1).read_to_end(&mut content))
        .map_err(|error| {
            let message = format!(
                "nova: lecture de « {} » impossible : {error}\n",
                path.display()
            );
            fail(exit::INPUT_OUTPUT, &message)
        })?;
    Ok(content)
}

fn analyze(path: &Path, source: &[u8]) -> Result<nova::Program, Failed> {
    nova::analyze(source).map_err(|diagnostic| explain(exit::REFUSED, path, source, &diagnostic))
}

fn print_text(text: &str) -> Result<(), Failed> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(output_failed)
}

fn explain(code: Failed, path: &Path, source: &[u8], diagnostic: &Diagnostic) -> Failed {
    fail(
        code,
        &diagnostic.render(&path.display().to_string(), source),
    )
}

fn output_failed(error: io::Error) -> Failed {
    fail(
        exit::INPUT_OUTPUT,
        &format!("nova: écriture de la sortie impossible : {error}\n"),
    )
}

/// Écrit le message sur la sortie d'erreur et rend le code de retour. Si cette
/// sortie est fermée, il n'y a plus personne à prévenir.
fn fail(code: Failed, message: &str) -> Failed {
    let _ = io::stderr().write_all(message.as_bytes());
    code
}
