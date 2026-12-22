//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

mod answer;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::{panic, thread};

use answer::{Answer, Fault};
use nova::diagnostic::Diagnostic;
use nova::{MAX_SOURCE_BYTES, Refusal, RunError, Value};
use nova_vm::format::MAX_FILE_BYTES;
use nova_vm::{DEFAULT_BUDGET, Machine, Program, Stop};

const USAGE: &str = "\
Utilisation :
  nova run [--budget <étapes>] <fichier.nova>    exécute un source avec l'interpréteur de référence
  nova compile <source.nova> <sortie.nvc>        traduit un source en bytecode
  nova exec [--budget <étapes>] <fichier.nvc>    exécute un bytecode avec la machine virtuelle
  nova dump <fichier.nvc>                        montre les instructions d'un bytecode
  nova call [--budget <étapes>] [--json] <fichier.nova> <fonction> [valeur ...]
                                                 calcule une fonction avec ces valeurs
  nova --help                                    affiche cette aide
  nova --version                                 affiche la version
";

/// Codes de retour, fixés par `docs/NOVA-0.md`, `docs/NVC-1.md` et `docs/APPEL.md`.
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

/// Le programme le plus profond que NOVA accepte demande 6 Mio de pile, et 60 sans
/// optimisation : 64 fonctions en cours, chacune au bout de ses blocs et de ses parenthèses.
/// Windows n'en donne qu'un au fil principal. Cette place est réservée, pas occupée.
const STACK_BYTES: usize = 128 << 20;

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
            let (budget, file) = (parse_budget(budget)?, Path::new(file));
            if command == "run" {
                run(file, budget)
            } else {
                exec(file, budget)
            }
        }
        [command, file] if command == "dump" => dump(Path::new(file)),
        [command, request @ ..] if command == "call" => call(request),
        _ => Err(fail(exit::USAGE, USAGE)),
    }
}

fn parse_budget(text: &OsStr) -> Result<u64, Failed> {
    let budget = text.to_str().and_then(|text| text.parse().ok());
    budget.ok_or_else(|| {
        let message = "nova: le budget doit être un nombre d'étapes\n";
        fail(exit::USAGE, message)
    })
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

/// Les options viennent avant le fichier : après lui, `-5` ou `--json` sont des valeurs.
fn call(mut request: &[OsString]) -> Result<(), Failed> {
    let (mut budget, mut json) = (DEFAULT_BUDGET, false);
    let answer = loop {
        match request {
            [option, rest @ ..] if option == "--json" => (json, request) = (true, rest),
            [option, value, rest @ ..] if option == "--budget" => {
                (budget, request) = (parse_budget(value)?, rest);
            }
            [file, function, values @ ..] if !file.as_encoded_bytes().starts_with(b"--") => {
                break compute(Path::new(file), function, values, budget);
            }
            _ => return Err(fail(exit::USAGE, USAGE)),
        }
    };
    if json {
        print_text(&answer::to_json(&answer))?;
        return answer.map(drop).map_err(|fault| fault.exit);
    }
    let (value, _) = answer.map_err(|fault| fail(fault.exit, &fault.text))?;
    print_text(&format!("{value}\n"))
}

/// Un texte qui n'est pas en Unicode devient un nom inconnu ou une valeur mal écrite.
fn compute(path: &Path, function: &OsStr, values: &[OsString], budget: u64) -> Answer {
    let source = open(path, MAX_SOURCE_BYTES).map_err(unreadable)?;
    let in_source = |exit, steps, diagnostic: Diagnostic| Fault {
        exit,
        steps,
        code: Some(diagnostic.code.as_str()),
        position: Some(diagnostic.position),
        text: diagnostic.render(&path.display().to_string(), &source),
        message: diagnostic.message,
        help: diagnostic.help,
    };
    let program = nova::analyze(&source)
        .and_then(|program| program.check_definitions_only().map(|()| program))
        .map_err(|diagnostic| in_source(exit::REFUSED, 0, diagnostic))?;
    let function = program.function(&function.to_string_lossy());
    let function = function.map_err(misused)?;
    let values = values
        .iter()
        .map(|text| Value::parse(&text.to_string_lossy()));
    let values: Vec<_> = values.collect::<Result<_, _>>().map_err(misused)?;
    let outcome = function.call(&values, budget).map_err(misused)?;
    match outcome.result {
        Ok(value) => Ok((value, outcome.steps)),
        Err(diagnostic) => Err(in_source(exit::RUNTIME, outcome.steps, diagnostic)),
    }
}

fn unreadable(message: String) -> Fault {
    Fault {
        exit: exit::INPUT_OUTPUT,
        steps: 0,
        code: None,
        position: None,
        text: format!("nova: {message}\n"),
        message,
        help: None,
    }
}

fn misused(refusal: Refusal) -> Fault {
    let code = refusal.code.as_str();
    let help = refusal.help.as_ref();
    let help = help.map_or_else(String::new, |help| format!("  = conseil : {help}\n"));
    Fault {
        exit: exit::USAGE,
        steps: 0,
        code: Some(code),
        position: None,
        text: format!("nova: erreur[{code}]: {}\n{help}", refusal.message),
        message: refusal.message,
        help: refusal.help,
    }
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
        Stop::Failed { .. } => fail(exit::RUNTIME, &format!("{path}:{stop}\n")),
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

fn read(path: &Path, max_bytes: usize) -> Result<Vec<u8>, Failed> {
    open(path, max_bytes).map_err(|message| fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n")))
}

/// Lit au plus un octet de trop, assez pour constater qu'un fichier est trop
/// grand sans le charger en entier.
fn open(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut content = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max_bytes as u64 + 1).read_to_end(&mut content))
        .map_err(|error| format!("lecture de « {} » impossible : {error}", path.display()))?;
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
