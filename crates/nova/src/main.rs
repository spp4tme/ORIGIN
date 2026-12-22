//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use nova::ast;
use nova::diagnostic::Diagnostic;
use nova::{MAX_SOURCE_BYTES, RunError};
use nova_vm::format::MAX_FILE_BYTES;
use nova_vm::{Machine, Placed, Program, Stop};

const USAGE: &str = "\
Utilisation :
  nova run <fichier.nova>                        exécute un source avec l'interpréteur de référence
  nova compile <source.nova> <sortie.nvc>        traduit un source en bytecode
  nova exec [--budget <étapes>] <fichier.nvc>    exécute un bytecode avec la machine virtuelle
  nova dump <fichier.nvc>                        montre les instructions d'un bytecode
  nova --help                                    affiche cette aide
  nova --version                                 affiche la version
";

/// Budget de `nova exec` sans `--budget`. Aucun fichier NVC-1 ne l'atteint, faute
/// de boucles.
const DEFAULT_BUDGET: u64 = 1_000_000;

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

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let result = match arguments.as_slice() {
        [option] if option == "--help" => print_text(USAGE),
        [option] if option == "--version" => {
            print_text(concat!("nova ", env!("CARGO_PKG_VERSION"), "\n"))
        }
        [command, source] if command == "run" => run(Path::new(source)),
        [command, source, target] if command == "compile" => {
            compile(Path::new(source), Path::new(target))
        }
        [command, file] if command == "exec" => exec(Path::new(file), DEFAULT_BUDGET),
        [command, option, budget, file] if command == "exec" && option == "--budget" => {
            match budget.to_str().map(str::parse) {
                Some(Ok(budget)) => exec(Path::new(file), budget),
                _ => Err(fail(
                    exit::USAGE,
                    "nova: le budget doit être un nombre d'étapes\n",
                )),
            }
        }
        [command, file] if command == "dump" => dump(Path::new(file)),
        _ => Err(fail(exit::USAGE, USAGE)),
    };
    ExitCode::from(result.err().unwrap_or(exit::SUCCESS))
}

fn run(path: &Path) -> Result<(), Failed> {
    let source = read(path, MAX_SOURCE_BYTES)?;
    let program = analyze(path, &source)?;
    let mut output = BufWriter::new(io::stdout().lock());
    let result = nova::interpret(&program, &mut output);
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
    let bytecode = nova::compile(&program)
        .map_err(|diagnostic| explain(exit::REFUSED, path, &source, &diagnostic))?;
    fs::write(target, bytecode).map_err(|error| {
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

    fn print(&mut self, value: i64) -> io::Result<()> {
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
        Stop::Overflow(overflow) => {
            let position = overflow.position;
            fail(
                exit::RUNTIME,
                &format!("{path}:{position}: erreur[N501]: {overflow}\n"),
            )
        }
        Stop::BudgetExhausted { offset } => {
            let message = format!("budget de {budget} étapes épuisé");
            fail(
                exit::RUNTIME,
                &format!("{path}:+{offset}: erreur[B301]: {message}\n"),
            )
        }
        Stop::Output(error) => output_failed(error),
        Stop::Broken => unreachable!("défaut de la machine virtuelle sur un fichier accepté"),
    })
}

fn dump(path: &Path) -> Result<(), Failed> {
    let file = read(path, MAX_FILE_BYTES)?;
    let mut text = String::new();
    for Placed {
        offset,
        instruction,
        position,
    } in load(path, &file)?.instructions()
    {
        text += &format!("+{offset}\t{instruction}");
        if let Some(position) = position {
            text += &format!("\t{position}");
        }
        text.push('\n');
    }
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

fn analyze(path: &Path, source: &[u8]) -> Result<ast::Program, Failed> {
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
