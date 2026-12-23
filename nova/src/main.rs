//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

mod answer;
mod disk;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{panic, thread};

use answer::{Answer, Fault};
use nova::diagnostic::{Diagnostic, Position};
use nova::{Agreement, MAX_SOURCE_BYTES, Project, Refusal, RunError, Suite};
use nova_vm::format::MAX_FILE_BYTES;
use nova_vm::{DEFAULT_BUDGET, Machine, Program, Stop};

const USAGE: &str = "\
Utilisation :
  nova run [options] <fichier.nova>              exécute un source avec l'interpréteur de référence
  nova check [options] <fichier.nova>            cherche une erreur dans un source, sans l'exécuter
  nova compile [options] <source.nova> <sortie.nvc>
                                                 traduit un source en bytecode
  nova exec [options] <fichier.nvc>              exécute un bytecode avec la machine virtuelle
  nova dump <fichier.nvc>                        montre les instructions d'un bytecode
  nova call [options] <fichier.nova> <fonction> [valeur ...]
                                                 calcule une fonction avec ces valeurs
  nova compare [options] <fichier.nova> [bytecode.nvc]
                                                 compare l'interpréteur et la machine virtuelle
  nova test [options] <suite.test>               compare les réponses des fonctions à celles attendues
  nova fmt [options] <fichier.nova>              affiche un source bien présenté, sans modifier le fichier
  nova --help                                    affiche cette aide
  nova --version                                 affiche la version

Options, toujours avant le fichier :
  --budget <étapes>    run, exec, call, compare  étapes accordées au programme
  --root <dossier>     run, check, compile, call, test, compare
                                                 où chercher les modules, sinon le dossier du source
  --json               check, call               répond par un objet JSON
  --check              fmt                       dit seulement si le source est déjà bien présenté
";

/// Codes de retour, fixés par `docs/NOVA-0.md`, `docs/NVC-1.md`, `docs/APPEL.md`,
/// `docs/VERIFIER.md`, `docs/TESTER.md`, `docs/PRESENTER.md` et `docs/COMPARER.md`.
mod exit {
    pub const SUCCESS: u8 = 0;
    pub const REFUSED: u8 = 1;
    pub const USAGE: u8 = 2;
    pub const INPUT_OUTPUT: u8 = 3;
    pub const RUNTIME: u8 = 4;
    pub const BYTECODE: u8 = 5;
    /// Le contrôle demandé a eu lieu, sa réponse est non.
    pub const UNMET: u8 = 6;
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
    let (command, rest) = arguments.split_first().ok_or_else(misuse)?;
    let command = command.to_str().unwrap_or_default();
    let (options, rest) = Options::read(
        rest,
        match command {
            "run" | "compare" => &["--budget", "--root"],
            "check" => &["--root", "--json"],
            "compile" | "test" => &["--root"],
            "exec" => &["--budget"],
            "call" => &["--budget", "--root", "--json"],
            "fmt" => &["--check"],
            _ => &[],
        },
    )?;
    match (command, rest) {
        ("--help", []) => print_text(USAGE),
        ("--version", []) => print_text(concat!("nova ", env!("CARGO_PKG_VERSION"), "\n")),
        ("run", [source]) => run(Path::new(source), &options),
        ("check", [source]) => check(Path::new(source), &options),
        ("compile", [source, target]) => compile(Path::new(source), Path::new(target), &options),
        ("exec", [file]) => exec(Path::new(file), options.budget),
        ("dump", [file]) => dump(Path::new(file)),
        ("call", [file, function, values @ ..]) => {
            call(Path::new(file), function, values, &options)
        }
        ("test", [suite]) => test(Path::new(suite), &options),
        ("fmt", [source]) => present(Path::new(source), &options),
        ("compare", [source]) => compare(Path::new(source), None, &options),
        ("compare", [source, file]) => compare(Path::new(source), Some(Path::new(file)), &options),
        _ => Err(misuse()),
    }
}

struct Options {
    budget: u64,
    root: Option<PathBuf>,
    json: bool,
    check: bool,
}

impl Options {
    /// Lit les options que cette commande accepte, et rend ce qui les suit. Elles viennent avant
    /// le fichier : après lui, `-5` ou `--json` sont des valeurs.
    fn read<'a>(
        mut rest: &'a [OsString],
        accepted: &[&str],
    ) -> Result<(Options, &'a [OsString]), Failed> {
        let mut options = Options {
            budget: DEFAULT_BUDGET,
            root: None,
            json: false,
            check: false,
        };
        while let [option, after @ ..] = rest {
            if !option.as_encoded_bytes().starts_with(b"--") {
                break;
            }
            let option = option.to_str().filter(|option| accepted.contains(option));
            rest = match (option, after) {
                (Some("--json"), _) => {
                    options.json = true;
                    after
                }
                (Some("--check"), _) => {
                    options.check = true;
                    after
                }
                (Some("--budget"), [budget, after @ ..]) => {
                    options.budget = parse_budget(budget)?;
                    after
                }
                (Some("--root"), [root, after @ ..]) => {
                    options.root = Some(PathBuf::from(root));
                    after
                }
                _ => return Err(misuse()),
            };
        }
        Ok((options, rest))
    }
}

fn parse_budget(text: &OsStr) -> Result<u64, Failed> {
    let budget = text.to_str().and_then(|text| text.parse().ok());
    budget.ok_or_else(|| {
        let message = "nova: le budget doit être un nombre d'étapes\n";
        fail(exit::USAGE, message)
    })
}

/// Programme et ses modules, lus sur le disque.
struct Sources<'a> {
    main: &'a Path,
    /// Dossier où se cherchent les modules.
    root: PathBuf,
    project: Project,
}

impl<'a> Sources<'a> {
    /// Lit le fichier principal. Ses modules le seront pendant l'analyse.
    fn open(main: &'a Path, options: &Options) -> Result<Self, String> {
        let content = disk::read(main, MAX_SOURCE_BYTES)?;
        let beside = || main.parent().unwrap_or(main).to_path_buf();
        let root = options.root.clone().unwrap_or_else(beside);
        let project = Project::new(disk::path_in_root(&root, main), content);
        Ok(Sources {
            main,
            root,
            project,
        })
    }

    fn analyze(&mut self) -> Result<nova::Program, Diagnostic> {
        let root = &self.root;
        self.project
            .analyze(|module| disk::read_module(root, module))
    }

    /// Module où se trouve cet emplacement, ou rien si c'est le fichier principal.
    fn module(&self, position: Position) -> Option<&str> {
        let source = self.project.source(position);
        source.path.as_deref().filter(|_| position.file > 0)
    }

    /// Texte complet d'une erreur. Le chemin d'un module y est écrit à partir de la racine, pour
    /// qu'un terminal ou un éditeur puisse l'ouvrir.
    fn render(&self, diagnostic: &Diagnostic) -> String {
        let source = self.project.source(diagnostic.position);
        let path = self.module(diagnostic.position);
        let path = path.map_or_else(|| self.main.into(), |path| disk::place(&self.root, path));
        diagnostic.render(&path.display().to_string(), &source.content)
    }

    fn fault(&self, exit: Failed, steps: u64, diagnostic: Diagnostic) -> Box<Fault> {
        Box::new(Fault {
            exit,
            steps,
            code: Some(diagnostic.code.as_str()),
            module: self.module(diagnostic.position).map(String::from),
            place: Some((diagnostic.position, diagnostic.end())),
            text: self.render(&diagnostic),
            message: diagnostic.message,
            help: diagnostic.help,
        })
    }
}

/// Lit et analyse un programme. Renvoie aussi de quoi montrer ses erreurs d'exécution.
fn analyze<'a>(path: &'a Path, options: &Options) -> Result<(nova::Program, Sources<'a>), Failed> {
    let mut sources = Sources::open(path, options)
        .map_err(|message| fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n")))?;
    match sources.analyze() {
        Ok(program) => Ok((program, sources)),
        Err(diagnostic) => Err(fail(exit::REFUSED, &sources.render(&diagnostic))),
    }
}

fn run(path: &Path, options: &Options) -> Result<(), Failed> {
    let (program, sources) = analyze(path, options)?;
    let mut output = BufWriter::new(io::stdout().lock());
    let result = nova::interpret(&program, &mut output, options.budget);
    // Les affichages déjà faits sortent avant le message d'erreur.
    output.flush().map_err(output_failed)?;
    result.map_err(|error| match error {
        RunError::Language(diagnostic) => fail(exit::RUNTIME, &sources.render(&diagnostic)),
        RunError::Output(error) => output_failed(error),
    })
}

fn check(path: &Path, options: &Options) -> Result<(), Failed> {
    let (modules, fault) = match Sources::open(path, options) {
        Ok(mut sources) => {
            let error = sources.analyze().err();
            let modules: Vec<String> = sources.project.modules().map(String::from).collect();
            (
                modules,
                error.map(|error| sources.fault(exit::REFUSED, 0, error)),
            )
        }
        Err(message) => (Vec::new(), Some(unreadable(message))),
    };
    if options.json {
        print_text(&answer::check_to_json(&modules, fault.as_deref()))?;
        return fault.map_or(Ok(()), |fault| Err(fault.exit));
    }
    if let Some(fault) = fault {
        return Err(fail(fault.exit, &fault.text));
    }
    let modules = match modules.len() {
        0 => String::new(),
        1 => " et son module".to_string(),
        count => format!(" et ses {count} modules"),
    };
    print_text(&format!(
        "Aucune erreur dans {}{modules}.\n",
        path.display()
    ))
}

fn compile(path: &Path, target: &Path, options: &Options) -> Result<(), Failed> {
    if target
        .extension()
        .is_none_or(|extension| extension != "nvc")
    {
        return Err(fail(
            exit::USAGE,
            "nova: le fichier de sortie doit finir par .nvc\n",
        ));
    }
    let (program, _) = analyze(path, options)?;
    fs::write(target, nova::compile(&program)).map_err(|error| {
        let message = format!(
            "nova: écriture de « {} » impossible : {error}\n",
            target.display()
        );
        fail(exit::INPUT_OUTPUT, &message)
    })
}

fn call(
    path: &Path,
    function: &OsStr,
    values: &[OsString],
    options: &Options,
) -> Result<(), Failed> {
    let answer = compute(path, function, values, options);
    if options.json {
        print_text(&answer::call_to_json(&answer))?;
        return answer.map(drop).map_err(|fault| fault.exit);
    }
    let (value, _) = answer.map_err(|fault| fail(fault.exit, &fault.text))?;
    print_text(&format!("{value}\n"))
}

/// Un nom de fonction qui n'est pas en Unicode devient un nom inconnu.
fn compute(path: &Path, function: &OsStr, values: &[OsString], options: &Options) -> Answer {
    let mut sources = Sources::open(path, options).map_err(unreadable)?;
    let program = sources
        .analyze()
        .and_then(|program| program.check_definitions_only().map(|()| program))
        .map_err(|diagnostic| sources.fault(exit::REFUSED, 0, diagnostic))?;
    let function = program.function(&function.to_string_lossy());
    let function = function.map_err(misused)?;
    let values = function.read(values).map_err(misused)?;
    let call = function.prepare(&values).map_err(misused)?;
    let outcome = call.run(options.budget);
    match outcome.result {
        Ok(value) => Ok((value, outcome.steps)),
        Err(diagnostic) => Err(sources.fault(exit::RUNTIME, outcome.steps, diagnostic)),
    }
}

/// Exécute tous les cas dans l'ordre, puis détaille le premier échec.
fn test(path: &Path, options: &Options) -> Result<(), Failed> {
    let content = disk::read(path, MAX_SOURCE_BYTES)
        .map_err(|message| fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n")))?;
    let render = |error: &Diagnostic| error.render(&path.display().to_string(), &content);
    let refuse = |error: Diagnostic| fail(exit::USAGE, &render(&error));
    let suite = Suite::read(&content).map_err(refuse)?;
    let source = disk::find(path.parent().unwrap_or(path), suite.source())
        .map_err(|reason| refuse(suite.unreadable_source(reason)))?;
    let (program, sources) = analyze(&source, options)?;
    program
        .check_definitions_only()
        .map_err(|error| fail(exit::REFUSED, &sources.render(&error)))?;
    let checks = suite.prepare(&program).map_err(refuse)?;

    let (mut steps, mut passed, mut first_failure) = (0, 0, None);
    for check in &checks {
        let verdict = check.run();
        steps += verdict.steps;
        let Some(mismatch) = verdict.mismatch else {
            passed += 1;
            print_text(&format!("réussi  {check}\n"))?;
            continue;
        };
        print_text(&format!(
            "ÉCHEC   {check}, réponse obtenue : {}\n",
            verdict.reply
        ))?;
        first_failure.get_or_insert_with(|| {
            let stop = verdict.stop.map(|mut stop| {
                if verdict.reply == nova::Reply::Failure("B301") {
                    stop.help = Some("accordez plus d'étapes aux cas avec « budget »".to_string());
                }
                sources.render(&stop)
            });
            render(&mismatch) + &stop.unwrap_or_default()
        });
    }
    let plural = if passed > 1 { "s" } else { "" };
    let Some(failure) = first_failure else {
        return print_text(&format!("{passed} cas réussi{plural} en {steps} étapes.\n"));
    };
    let count = checks.len();
    print_text(&format!("{passed} cas réussi{plural} sur {count}.\n"))?;
    Err(fail(exit::UNMET, &failure))
}

fn present(path: &Path, options: &Options) -> Result<(), Failed> {
    let source = disk::read(path, MAX_SOURCE_BYTES)
        .map_err(|message| fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n")))?;
    let render = |error: Diagnostic| error.render(&path.display().to_string(), &source);
    let formatted = nova::format(&source).map_err(|error| fail(exit::REFUSED, &render(error)))?;
    if !options.check {
        return print_text(&formatted);
    }
    nova::check_format(&source).map_err(|error| fail(exit::UNMET, &render(error)))?;
    print_text(&format!("{} est déjà bien présenté.\n", path.display()))
}

/// Le source est lu une seule fois. Sans bytecode donné, celui de ce source est comparé.
fn compare(path: &Path, bytecode: Option<&Path>, options: &Options) -> Result<(), Failed> {
    let (program, _) = analyze(path, options)?;
    let file = match bytecode {
        Some(bytecode) => read(bytecode)?,
        None => nova::compile(&program),
    };
    let loaded = load(bytecode.unwrap_or(path), &file)?;
    let comparison = nova::compare(&program, &loaded, options.budget);
    // Le rapport peut être transmis : il nomme les fichiers, pas leurs dossiers.
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let with = bytecode.map_or_else(String::new, |bytecode| format!(" et {}", name(bytecode)));
    let budget = options.budget;
    print_text(&format!(
        "{}{with}, {budget} étapes au plus.\n{comparison}",
        name(path)
    ))?;
    match comparison.agreement {
        Agreement::Same(_) => Ok(()),
        Agreement::Different { .. } => Err(exit::UNMET),
    }
}

fn unreadable(message: String) -> Box<Fault> {
    Box::new(Fault {
        exit: exit::INPUT_OUTPUT,
        steps: 0,
        code: None,
        module: None,
        place: None,
        text: format!("nova: {message}\n"),
        message,
        help: None,
    })
}

fn misused(refusal: Refusal) -> Box<Fault> {
    let code = refusal.code.as_str();
    let help = refusal.help.as_ref();
    let help = help.map_or_else(String::new, |help| format!("  = conseil : {help}\n"));
    Box::new(Fault {
        exit: exit::USAGE,
        steps: 0,
        code: Some(code),
        module: None,
        place: None,
        text: format!("nova: erreur[{code}]: {}\n{help}", refusal.message),
        message: refusal.message,
        help: refusal.help,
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
    let file = read(path)?;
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
    let file = read(path)?;
    let instructions = load(path, &file)?.instructions();
    let text: String = instructions.map(|placed| format!("{placed}\n")).collect();
    print_text(&text)
}

fn load<'f>(path: &Path, file: &'f [u8]) -> Result<Program<'f>, Failed> {
    Program::load(file)
        .map_err(|refusal| fail(exit::BYTECODE, &format!("{}:{refusal}\n", path.display())))
}

/// Lit un bytecode.
fn read(path: &Path) -> Result<Vec<u8>, Failed> {
    disk::read(path, MAX_FILE_BYTES)
        .map_err(|message| fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n")))
}

fn print_text(text: &str) -> Result<(), Failed> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(output_failed)
}

fn misuse() -> Failed {
    fail(exit::USAGE, USAGE)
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
