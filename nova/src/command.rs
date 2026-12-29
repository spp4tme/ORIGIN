//! Commandes de `nova`. Elles ne touchent ni au disque ni au terminal : la machine qui les
//! exécute leur fournit un [`Host`]. L'exécutable a le sien dans `main.rs`, le banc invité en a
//! un autre, qui garde tout en mémoire.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use nova_vm::format::MAX_FILE_BYTES;
use nova_vm::{DEFAULT_BUDGET, Machine, Program, Stop};

use crate::answer::{self, Answer, Fault};
use crate::diagnostic::{Diagnostic, Position};
use crate::layout::match_layout;
use crate::next::{self, Ending, Produced, Settings, System};
use crate::{Agreement, Edition, MAX_SOURCE_BYTES, Project, Refusal, RunError, Suite, Unreadable};

/// Ce que les commandes demandent à la machine qui les exécute, en plus de ce que demande un
/// programme.
pub trait Host: System {
    /// Lit un fichier. Peut s'arrêter un octet après `limit`.
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, String>;
    /// De même pour un module, désigné par son chemin dans la racine.
    fn read_module(
        &mut self,
        root: &Path,
        module: &str,
        limit: usize,
    ) -> Result<Vec<u8>, Unreadable>;
    /// Emplacement d'un fichier ordinaire, atteint sans suivre de lien.
    fn find(&mut self, root: &Path, file: &str) -> Result<PathBuf, Unreadable>;
    /// Chemin du fichier principal dans la racine, écrit comme celui d'un module. Rien s'il est
    /// ailleurs.
    fn path_in_root(&mut self, root: &Path, main: &Path) -> Option<String>;
    /// Crée ce fichier, ou remplace son contenu.
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()>;
    /// Crée ce dossier et ceux qui le contiennent, s'ils manquent.
    fn create_folder(&mut self, path: &Path) -> io::Result<()>;
    /// Crée ce dossier, et échoue s'il existe.
    fn create_new_folder(&mut self, path: &Path) -> io::Result<()>;
    /// Compile le Rust produit par `nova build` en un exécutable.
    fn build(&mut self, sources: &[Produced], target: &Path) -> Result<(), String>;
}

const USAGE: &str = "\
Utilisation :
  nova new <dossier>                             prépare un programme moderne dans un dossier neuf
  nova run [options] <fichier.nova> [valeur ...] exécute un source avec l'interpréteur de référence
  nova check [options] <fichier.nova>            cherche une erreur dans un source, sans l'exécuter
  nova compile [options] <source.nova> <sortie.nvc>
                                                 traduit un source en bytecode
  nova exec [options] <fichier.nvc>              exécute un bytecode avec la machine virtuelle
  nova build <source.nova> <sortie>              produit un exécutable de ce système, avec rustc
  nova build --rust <dossier> <source.nova>      écrit seulement le Rust dont il viendrait
  nova cost [options] <fichier.nova>             dit combien de parcours demande chaque chaîne d'étapes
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
  --root <dossier>     run, check, compile, build, cost, call, test, compare
                                                 où chercher les modules, sinon le dossier du source
  --json               check, call               répond par un objet JSON
  --check              fmt                       dit seulement si le source est déjà bien présenté
  --rust <dossier>     build                     où écrire le Rust produit, au lieu de le compiler
  --simple             build                     garde un parcours pour chaque étape d'une chaîne
  --count              build                     compte les copies de textes, et les montre à la fin

Un source qui commence par « nova next » suit l'édition moderne, les autres l'édition historique.
";

/// Codes de retour, fixés par `docs/NOVA-0.md`, `docs/NVC-1.md`, `docs/APPEL.md`,
/// `docs/VERIFIER.md`, `docs/TESTER.md`, `docs/PRESENTER.md` et `docs/COMPARER.md`.
pub mod exit {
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

/// Exécute une commande, sans le nom du programme, et rend son code de retour.
///
/// Le programme le plus profond que NOVA accepte demande beaucoup de pile. L'appelant en
/// prévoit [`STACK_BYTES`].
pub fn execute(arguments: &[OsString], host: &mut impl Host) -> u8 {
    let result = Commands { host }.execute(arguments);
    result.err().unwrap_or(exit::SUCCESS)
}

/// Le programme historique le plus profond demande 6 Mio de pile, et 60 sans optimisation : 64
/// fonctions en cours, chacune au bout de ses blocs et de ses parenthèses. Un programme moderne
/// peut avoir bien plus de règles en cours.
pub const STACK_BYTES: usize = 256 << 20;

/// Emplacement d'un module, écrit comme les autres chemins de ce système.
pub fn place(root: &Path, module: &str) -> PathBuf {
    root.join(module.split('/').collect::<PathBuf>())
}

/// Dossier de ce fichier. Les demandes du banc invité ont des « / », que son système ne lit pas
/// comme des séparateurs.
fn folder_of(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text| text.rsplit_once('/')) {
        Some((folder, _)) if cfg!(target_os = "uefi") => PathBuf::from(folder),
        _ => path.parent().unwrap_or(path).to_path_buf(),
    }
}

struct Options {
    budget: Option<u64>,
    root: Option<PathBuf>,
    /// Dossier où écrire le Rust produit.
    rust: Option<PathBuf>,
    json: bool,
    check: bool,
    /// Comment traduire un programme en Rust.
    manner: next::Manner,
}

impl Options {
    /// Étapes accordées à un programme historique, qui les compte toujours.
    fn steps(&self) -> u64 {
        self.budget.unwrap_or(DEFAULT_BUDGET)
    }
}

/// Programme et ses modules, tels qu'ils ont été lus.
struct Sources<'a> {
    main: &'a Path,
    /// Dossier où se cherchent les modules.
    root: PathBuf,
    project: Project,
}

impl Sources<'_> {
    fn analyze(&mut self, host: &mut impl Host) -> Result<crate::Program, Diagnostic> {
        let root = &self.root;
        self.project
            .analyze(|module| host.read_module(root, module, MAX_SOURCE_BYTES))
    }

    fn analyze_next(&mut self, host: &mut impl Host) -> Result<next::Program, Vec<Diagnostic>> {
        let root = &self.root;
        self.project
            .analyze_next(|module| host.read_module(root, module, next::MAX_SOURCE_BYTES))
    }

    /// Programme pour la machine virtuelle, avec celui dont il vient si l'édition est moderne.
    fn analyze_portable(
        &mut self,
        host: &mut impl Host,
    ) -> Result<(crate::Program, Option<next::Program>), Vec<Diagnostic>> {
        match self.project.edition() {
            Edition::Next => {
                let program = self.analyze_next(host)?;
                Ok((next::port(&program)?, Some(program)))
            }
            Edition::Historical => match self.analyze(host) {
                Ok(program) => Ok((program, None)),
                Err(error) => Err(vec![error]),
            },
        }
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
        let path = path.map_or_else(|| self.main.into(), |path| place(&self.root, path));
        diagnostic.render(&path.display().to_string(), &source.content)
    }

    fn render_all(&self, diagnostics: &[Diagnostic]) -> String {
        let texts: Vec<String> = diagnostics.iter().map(|one| self.render(one)).collect();
        texts.join("\n")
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

/// Sortie d'un programme historique, présentée comme un fichier.
struct Output<'h, H>(&'h mut H);

impl<H: Host> Write for Output<'_, H> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write_output(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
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

struct Commands<'h, H> {
    host: &'h mut H,
}

impl<H: Host> Commands<'_, H> {
    fn execute(&mut self, arguments: &[OsString]) -> Result<(), Failed> {
        let Some((command, rest)) = arguments.split_first() else {
            return Err(self.misuse());
        };
        let command = command.to_str().unwrap_or_default();
        let (options, rest) = self.options(
            rest,
            match command {
                "run" | "compare" => &["--budget", "--root"],
                "check" => &["--root", "--json"],
                "compile" | "test" => &["--root"],
                "build" => &["--root", "--rust", "--simple", "--count"],
                "cost" => &["--root"],
                "exec" => &["--budget"],
                "call" => &["--budget", "--root", "--json"],
                "fmt" => &["--check"],
                _ => &[],
            },
        )?;
        match (command, rest) {
            ("--help", []) => self.print_text(USAGE),
            ("--version", []) => self.print_text(concat!("nova ", env!("CARGO_PKG_VERSION"), "\n")),
            ("run", [source, values @ ..]) => self.run(Path::new(source), values, &options),
            ("check", [source]) => self.check(Path::new(source), &options),
            ("compile", [source, target]) => {
                self.compile(Path::new(source), Path::new(target), &options)
            }
            ("new", [folder]) => self.create(Path::new(folder)),
            ("build", [source]) if options.rust.is_some() => {
                self.build(Path::new(source), None, &options)
            }
            ("build", [source, target]) if options.rust.is_none() => {
                self.build(Path::new(source), Some(Path::new(target)), &options)
            }
            ("cost", [source]) => self.cost(Path::new(source), &options),
            ("exec", [file]) => self.exec(Path::new(file), options.steps()),
            ("dump", [file]) => self.dump(Path::new(file)),
            ("call", [file, function, values @ ..]) => {
                self.call(Path::new(file), function, values, &options)
            }
            ("test", [suite]) => self.test(Path::new(suite), &options),
            ("fmt", [source]) => self.present(Path::new(source), &options),
            ("compare", [source]) => self.compare(Path::new(source), None, &options),
            ("compare", [source, file]) => {
                self.compare(Path::new(source), Some(Path::new(file)), &options)
            }
            _ => Err(self.misuse()),
        }
    }

    /// Lit les options que cette commande accepte, et rend ce qui les suit. Elles viennent avant
    /// le fichier : après lui, `-5` ou `--json` sont des valeurs.
    fn options<'a>(
        &mut self,
        mut rest: &'a [OsString],
        accepted: &[&str],
    ) -> Result<(Options, &'a [OsString]), Failed> {
        let mut options = Options {
            budget: None,
            root: None,
            rust: None,
            json: false,
            check: false,
            manner: next::Manner::default(),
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
                (Some("--simple"), _) => {
                    options.manner.is_simple = true;
                    after
                }
                (Some("--count"), _) => {
                    options.manner.is_counted = true;
                    after
                }
                (Some("--check"), _) => {
                    options.check = true;
                    after
                }
                (Some("--budget"), [budget, after @ ..]) => {
                    options.budget = Some(self.parse_budget(budget)?);
                    after
                }
                (Some("--root"), [root, after @ ..]) => {
                    options.root = Some(PathBuf::from(root));
                    after
                }
                (Some("--rust"), [folder, after @ ..]) => {
                    options.rust = Some(PathBuf::from(folder));
                    after
                }
                _ => return Err(self.misuse()),
            };
        }
        Ok((options, rest))
    }

    fn parse_budget(&mut self, text: &OsStr) -> Result<u64, Failed> {
        let budget = text.to_str().and_then(|text| text.parse().ok());
        budget.ok_or_else(|| {
            let message = "nova: le budget doit être un nombre d'étapes\n";
            self.fail(exit::USAGE, message)
        })
    }

    // --- Sources ---

    /// Lit le fichier principal. Ses modules le seront pendant l'analyse.
    fn open<'a>(&mut self, main: &'a Path, options: &Options) -> Result<Sources<'a>, String> {
        let content = self.host.read(main, next::MAX_SOURCE_BYTES)?;
        let root = options.root.clone().unwrap_or_else(|| folder_of(main));
        let project = Project::new(self.host.path_in_root(&root, main), content);
        Ok(Sources {
            main,
            root,
            project,
        })
    }

    fn open_or_fail<'a>(
        &mut self,
        main: &'a Path,
        options: &Options,
    ) -> Result<Sources<'a>, Failed> {
        let sources = self.open(main, options);
        sources.map_err(|message| self.unreadable(&message))
    }

    /// Lit et analyse un programme pour la machine virtuelle. Renvoie aussi de quoi montrer ses
    /// erreurs d'exécution.
    fn analyze<'a>(
        &mut self,
        path: &'a Path,
        options: &Options,
    ) -> Result<(crate::Program, Sources<'a>), Failed> {
        let mut sources = self.open_or_fail(path, options)?;
        match sources.analyze_portable(self.host) {
            Ok((program, _)) => Ok((program, sources)),
            Err(errors) => Err(self.fail(exit::REFUSED, &sources.render_all(&errors))),
        }
    }

    // --- Commandes ---

    fn run(&mut self, path: &Path, values: &[OsString], options: &Options) -> Result<(), Failed> {
        let mut sources = match self.open(path, options) {
            Ok(sources) => sources,
            Err(_) if !values.is_empty() => return Err(self.misuse()),
            Err(message) => return Err(self.unreadable(&message)),
        };
        if sources.project.edition() == Edition::Next {
            return self.run_next(&mut sources, values, options);
        }
        // Un programme historique ne reçoit aucune valeur.
        if !values.is_empty() {
            return Err(self.misuse());
        }
        let program = sources.analyze(self.host);
        let program = program.map_err(|error| self.fail(exit::REFUSED, &sources.render(&error)))?;
        let mut output = BufWriter::new(Output(self.host));
        let result = crate::interpret(&program, &mut output, options.steps());
        // Les affichages déjà faits sortent avant le message d'erreur.
        let flushed = output.flush();
        drop(output);
        flushed.map_err(|error| self.output_failed(error))?;
        result.map_err(|error| match error {
            RunError::Language(diagnostic) => {
                self.fail(exit::RUNTIME, &sources.render(&diagnostic))
            }
            RunError::Output(error) => self.output_failed(error),
        })
    }

    fn run_next(
        &mut self,
        sources: &mut Sources<'_>,
        values: &[OsString],
        options: &Options,
    ) -> Result<(), Failed> {
        let program = sources.analyze_next(self.host);
        let program =
            program.map_err(|errors| self.fail(exit::REFUSED, &sources.render_all(&errors)))?;
        let values = values.iter().map(|value| value.to_string_lossy());
        let settings = Settings {
            budget: options.budget,
            arguments: values.map(String::from).collect(),
        };
        match next::interpret(&program, self.host, &settings) {
            Ending::Done(0) => Ok(()),
            Ending::Done(code) => Err(code),
            Ending::Stopped(error) => Err(self.fail(exit::RUNTIME, &sources.render(&error))),
            Ending::Output(error) => Err(self.output_failed(error)),
        }
    }

    fn check(&mut self, path: &Path, options: &Options) -> Result<(), Failed> {
        let (modules, faults) = match self.open(path, options) {
            Ok(mut sources) => {
                let errors = match sources.project.edition() {
                    Edition::Next => sources.analyze_next(self.host).err().unwrap_or_default(),
                    Edition::Historical => sources.analyze(self.host).err().into_iter().collect(),
                };
                let modules: Vec<String> = sources.project.modules().map(String::from).collect();
                let faults = errors.into_iter();
                let faults = faults.map(|error| sources.fault(exit::REFUSED, 0, error));
                (modules, faults.collect())
            }
            Err(message) => (Vec::new(), vec![unreadable(message)]),
        };
        let faults: Vec<Box<Fault>> = faults;
        let exit = faults.first().map(|fault| fault.exit);
        if options.json {
            self.print_text(&answer::check_to_json(&modules, &faults))?;
            return exit.map_or(Ok(()), Err);
        }
        if let Some(exit) = exit {
            let texts: Vec<&str> = faults.iter().map(|fault| &*fault.text).collect();
            return Err(self.fail(exit, &texts.join("\n")));
        }
        let modules = match modules.len() {
            0 => String::new(),
            1 => " et son module".to_string(),
            count => format!(" et ses {count} modules"),
        };
        self.print_text(&format!(
            "Aucune erreur dans {}{modules}.\n",
            path.display()
        ))
    }

    fn compile(&mut self, path: &Path, target: &Path, options: &Options) -> Result<(), Failed> {
        if target
            .extension()
            .is_none_or(|extension| extension != "nvc")
        {
            return Err(self.fail(
                exit::USAGE,
                "nova: le fichier de sortie doit finir par .nvc\n",
            ));
        }
        let (program, _) = self.analyze(path, options)?;
        let written = self.host.write(target, &crate::compile(&program));
        written.map_err(|error| {
            let message = format!(
                "nova: écriture de « {} » impossible : {error}\n",
                target.display()
            );
            self.fail(exit::INPUT_OUTPUT, &message)
        })
    }

    /// Écrit un premier programme et son module. Rien n'est écrit si le dossier existe déjà.
    fn create(&mut self, folder: &Path) -> Result<(), Failed> {
        let failed = |error: io::Error| {
            let folder = folder.display();
            format!("nova: dossier « {folder} » impossible à créer : {error}\n")
        };
        let created = self.host.create_new_folder(folder);
        created.map_err(|error| self.fail(exit::INPUT_OUTPUT, &failed(error)))?;
        for (name, text) in next::TEMPLATE {
            let written = self.host.write(&place(folder, name), text.as_bytes());
            written.map_err(|error| self.fail(exit::INPUT_OUTPUT, &failed(error)))?;
        }
        let main = place(folder, next::TEMPLATE[0].0);
        self.print_text(&format!(
            "Projet créé. Pour l'essayer :\n  nova run \"{0}\" 6 7\n  nova check \"{0}\"\n",
            main.display()
        ))
    }

    /// Dit quelles étapes un exécutable réunit en un parcours, et pourquoi les autres attendent.
    fn cost(&mut self, path: &Path, options: &Options) -> Result<(), Failed> {
        let mut sources = self.open_or_fail(path, options)?;
        if sources.project.edition() == Edition::Historical {
            let message = "nova: « nova cost » demande un source qui commence par « nova next »\n";
            return Err(self.fail(exit::USAGE, message));
        }
        let program = sources.analyze_next(self.host);
        let program =
            program.map_err(|errors| self.fail(exit::REFUSED, &sources.render_all(&errors)))?;
        let name = |rank: usize| {
            let position = Position {
                file: rank as u16,
                line: 1,
                column: 1,
            };
            let path = sources
                .module(position)
                .map(|path| place(&sources.root, path));
            let path = path.unwrap_or_else(|| sources.main.into());
            path.display().to_string()
        };
        let lines = next::describe(&program, name);
        let lines = match lines.is_empty() {
            true => "Aucune chaîne d'étapes à réunir.\n",
            false => &lines,
        };
        self.print_text(lines)
    }

    /// Produit un exécutable, ou seulement le Rust dont il viendrait.
    fn build(
        &mut self,
        path: &Path,
        target: Option<&Path>,
        options: &Options,
    ) -> Result<(), Failed> {
        let mut sources = self.open_or_fail(path, options)?;
        if sources.project.edition() == Edition::Historical {
            let message = "nova: « nova build » demande un source qui commence par « nova next »\n";
            return Err(self.fail(exit::USAGE, message));
        }
        let program = sources.analyze_next(self.host);
        let program =
            program.map_err(|errors| self.fail(exit::REFUSED, &sources.render_all(&errors)))?;
        // Une faute nomme le fichier, sans révéler le dossier où il a été compilé.
        let main = path.file_name().unwrap_or_default().to_string_lossy();
        let produced = next::translate(&program, &main, options.manner);
        if let Some(target) = target {
            return self.host.build(&produced, target).map_err(|message| {
                let kept =
                    "Aucun exécutable n'a été écrit, un fichier déjà présent n'a pas changé.";
                self.fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n{kept}\n"))
            });
        }
        let folder = options.rust.clone().unwrap_or_default();
        self.host.create_folder(&folder).map_err(|error| {
            let folder = folder.display();
            let message = format!("nova: dossier « {folder} » impossible à créer : {error}\n");
            self.fail(exit::INPUT_OUTPUT, &message)
        })?;
        for Produced { name, text } in &produced {
            let place = folder.join(name);
            self.host.write(&place, text.as_bytes()).map_err(|error| {
                let place = place.display();
                let message = format!("nova: écriture de « {place} » impossible : {error}\n");
                self.fail(exit::INPUT_OUTPUT, &message)
            })?;
        }
        Ok(())
    }

    fn call(
        &mut self,
        path: &Path,
        function: &OsStr,
        values: &[OsString],
        options: &Options,
    ) -> Result<(), Failed> {
        let answer = self.compute(path, function, values, options);
        if options.json {
            self.print_text(&answer::call_to_json(&answer))?;
            return answer.map(drop).map_err(|fault| fault.exit);
        }
        let (value, _) = answer.map_err(|fault| self.fail(fault.exit, &fault.text))?;
        self.print_text(&format!("{value}\n"))
    }

    /// Un nom de fonction qui n'est pas en Unicode devient un nom inconnu.
    fn compute(
        &mut self,
        path: &Path,
        function: &OsStr,
        values: &[OsString],
        options: &Options,
    ) -> Answer {
        let mut sources = self.open(path, options).map_err(unreadable)?;
        let program = sources
            .analyze_portable(self.host)
            .and_then(|(program, _)| {
                let checked = program.check_definitions_only();
                checked.map(|()| program).map_err(|error| vec![error])
            });
        let program = program.map_err(|errors| {
            let first = errors.into_iter().next();
            first.map(|error| sources.fault(exit::REFUSED, 0, error))
        });
        let program = match program {
            Ok(program) => program,
            Err(Some(fault)) => return Err(fault),
            Err(None) => unreachable!("un refus a toujours une raison"),
        };
        let function = program.function(&function.to_string_lossy());
        let function = function.map_err(misused)?;
        let values = function.read(values).map_err(misused)?;
        let call = function.prepare(&values).map_err(misused)?;
        let outcome = call.run(options.steps());
        match outcome.result {
            Ok(value) => Ok((value, outcome.steps)),
            Err(diagnostic) => Err(sources.fault(exit::RUNTIME, outcome.steps, diagnostic)),
        }
    }

    /// Exécute tous les cas dans l'ordre, puis détaille le premier échec.
    fn test(&mut self, path: &Path, options: &Options) -> Result<(), Failed> {
        let content = self.host.read(path, MAX_SOURCE_BYTES);
        let content = content.map_err(|message| self.unreadable(&message))?;
        let render = |error: &Diagnostic| error.render(&path.display().to_string(), &content);
        let suite = Suite::read(&content);
        let suite = suite.map_err(|error| self.fail(exit::USAGE, &render(&error)))?;
        let source = self
            .host
            .find(path.parent().unwrap_or(path), suite.source())
            .map_err(|reason| {
                let error = suite.unreadable_source(reason);
                self.fail(exit::USAGE, &render(&error))
            })?;
        let (program, sources) = self.analyze(&source, options)?;
        program
            .check_definitions_only()
            .map_err(|error| self.fail(exit::REFUSED, &sources.render(&error)))?;
        let checks = suite.prepare(&program);
        let checks = checks.map_err(|error| self.fail(exit::USAGE, &render(&error)))?;

        let (mut steps, mut passed, mut first_failure) = (0, 0, None);
        for check in &checks {
            let verdict = check.run();
            steps += verdict.steps;
            let Some(mismatch) = verdict.mismatch else {
                passed += 1;
                self.print_text(&format!("réussi  {check}\n"))?;
                continue;
            };
            self.print_text(&format!(
                "ÉCHEC   {check}, réponse obtenue : {}\n",
                verdict.reply
            ))?;
            first_failure.get_or_insert_with(|| {
                let stop = verdict.stop.map(|mut stop| {
                    if verdict.reply == crate::Reply::Failure("B301") {
                        stop.help =
                            Some("accordez plus d'étapes aux cas avec « budget »".to_string());
                    }
                    sources.render(&stop)
                });
                render(&mismatch) + &stop.unwrap_or_default()
            });
        }
        let plural = if passed > 1 { "s" } else { "" };
        let Some(failure) = first_failure else {
            return self.print_text(&format!("{passed} cas réussi{plural} en {steps} étapes.\n"));
        };
        let count = checks.len();
        self.print_text(&format!("{passed} cas réussi{plural} sur {count}.\n"))?;
        Err(self.fail(exit::UNMET, &failure))
    }

    fn present(&mut self, path: &Path, options: &Options) -> Result<(), Failed> {
        let source = self.host.read(path, next::MAX_SOURCE_BYTES);
        let source = source.map_err(|message| self.unreadable(&message))?;
        let render = |errors: Vec<Diagnostic>| {
            let path = path.display().to_string();
            let texts: Vec<String> = errors
                .iter()
                .map(|one| one.render(&path, &source))
                .collect();
            texts.join("\n")
        };
        let formatted = match Edition::of(&source) {
            Edition::Next => next::format(&source),
            Edition::Historical => crate::format(&source).map_err(|error| vec![error]),
        };
        let formatted = formatted.map_err(|errors| self.fail(exit::REFUSED, &render(errors)))?;
        if !options.check {
            return self.print_text(&formatted);
        }
        let checked = match_layout(&source, &formatted);
        checked.map_err(|error| self.fail(exit::UNMET, &render(vec![error])))?;
        self.print_text(&format!("{} est déjà bien présenté.\n", path.display()))
    }

    /// Le source est lu une seule fois. Sans bytecode donné, celui de ce source est comparé.
    fn compare(
        &mut self,
        path: &Path,
        bytecode: Option<&Path>,
        options: &Options,
    ) -> Result<(), Failed> {
        let mut sources = self.open_or_fail(path, options)?;
        let programs = sources.analyze_portable(self.host);
        let (program, modern) =
            programs.map_err(|errors| self.fail(exit::REFUSED, &sources.render_all(&errors)))?;
        let file = match bytecode {
            Some(bytecode) => self.read_bytecode(bytecode)?,
            None => crate::compile(&program),
        };
        let loaded = self.load(bytecode.unwrap_or(path), &file)?;
        let budget = options.steps();
        // Le rapport peut être transmis : il nomme les fichiers, pas leurs dossiers.
        let name = |path: &Path| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let with = bytecode.map_or_else(String::new, |bytecode| format!(" et {}", name(bytecode)));
        let title = format!("{}{with}, {budget} étapes au plus.\n", name(path));
        let (report, agrees) = if let Some(program) = modern {
            let comparison = next::compare(&program, &loaded, budget);
            (comparison.to_string(), comparison.agrees())
        } else {
            let comparison = crate::compare(&program, &loaded, budget);
            let agrees = matches!(comparison.agreement, Agreement::Same(_));
            (comparison.to_string(), agrees)
        };
        self.print_text(&(title + &report))?;
        if agrees { Ok(()) } else { Err(exit::UNMET) }
    }

    fn exec(&mut self, path: &Path, budget: u64) -> Result<(), Failed> {
        let file = self.read_bytecode(path)?;
        let program = self.load(path, &file)?;
        let mut output = Lines(BufWriter::new(Output(self.host)));
        let result = Machine::new().run(&program, &mut output, budget);
        let flushed = output.0.flush();
        drop(output);
        flushed.map_err(|error| self.output_failed(error))?;
        let path = path.display();
        result.map_err(|stop| match stop {
            Stop::Failed { .. } => self.fail(exit::RUNTIME, &format!("{path}:{stop}\n")),
            Stop::Output(error) => self.output_failed(error),
            Stop::Broken => unreachable!("défaut de la machine virtuelle sur un fichier accepté"),
        })
    }

    fn dump(&mut self, path: &Path) -> Result<(), Failed> {
        let file = self.read_bytecode(path)?;
        let instructions = self.load(path, &file)?.instructions();
        let text: String = instructions.map(|placed| format!("{placed}\n")).collect();
        self.print_text(&text)
    }

    fn load<'f>(&mut self, path: &Path, file: &'f [u8]) -> Result<Program<'f>, Failed> {
        Program::load(file).map_err(|refusal| {
            let message = format!("{}:{refusal}\n", path.display());
            self.fail(exit::BYTECODE, &message)
        })
    }

    fn read_bytecode(&mut self, path: &Path) -> Result<Vec<u8>, Failed> {
        let content = self.host.read(path, MAX_FILE_BYTES);
        content.map_err(|message| self.unreadable(&message))
    }

    // --- Messages ---

    fn print_text(&mut self, text: &str) -> Result<(), Failed> {
        let written = self.host.write_output(text.as_bytes());
        written.map_err(|error| self.output_failed(error))
    }

    fn misuse(&mut self) -> Failed {
        self.fail(exit::USAGE, USAGE)
    }

    fn unreadable(&mut self, message: &str) -> Failed {
        self.fail(exit::INPUT_OUTPUT, &format!("nova: {message}\n"))
    }

    fn output_failed(&mut self, error: io::Error) -> Failed {
        self.fail(
            exit::INPUT_OUTPUT,
            &format!("nova: écriture de la sortie impossible : {error}\n"),
        )
    }

    /// Écrit le message sur la sortie d'erreur et rend le code de retour. Si cette
    /// sortie est fermée, il n'y a plus personne à prévenir.
    fn fail(&mut self, code: Failed, message: &str) -> Failed {
        let _ = self.host.write_error(message.as_bytes());
        code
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
