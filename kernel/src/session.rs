//! Mode interactif : l'écran de démarrage, puis un terminal qui répond aux commandes
//! jusqu'à l'extinction.

use core::fmt::{self, Result, Write};
use core::iter;
use core::ops::ControlFlow;

use origin_system::Ink::{Accent, Error, Quiet, Text};
use origin_system::command::{Command, HELP, Word, parse};
use origin_system::{CLEAR, Column, Duration, ERASE_REST, Edit, Editor, End, Key, Size, State};

use crate::jobs::Jobs;
use crate::machine::{self, Keyboard, Leave, Memory, Serial, clock};
use crate::process::{Installed, Process};
use crate::program::Conclusion;
use crate::terminal::Terminal;
use crate::{Boot, Programs, welcome};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Invite, suivie de la ligne que tape l'utilisateur.
const PROMPT: &str = "origin> ";

/// Répond à l'utilisateur jusqu'à ce qu'il éteigne ou redémarre la machine.
pub fn run(mut boot: Boot, serial: &mut Serial) -> Result {
    const PAUSE: u64 = 40;
    if let Some(screen) = &boot.screen {
        screen.keep_for_failures();
    }
    welcome::show(&mut boot, serial, PAUSE)?;
    let terminal = Terminal::open(boot.screen);
    let columns = terminal.columns().unwrap_or(usize::MAX);
    let mut session = Session {
        // La dernière colonne reste libre pour le curseur.
        editor: Editor::new(columns.saturating_sub(PROMPT.len() + 1)),
        terminal,
        free_before_jobs: boot.memory.free_kib(),
        memory: boot.memory,
        programs: boot.programs,
        runner: boot.runner,
        jobs: Jobs::new(),
        next_image: 0,
    };
    session.greet()?;
    match boot.keyboard {
        Some(mut keyboard) => loop {
            session.read_line(&mut keyboard)?;
            session.answer(&mut keyboard)?;
        },
        None => session.give_up(),
    }
}

struct Session {
    editor: Editor,
    terminal: Terminal,
    memory: Memory,
    /// Ce que les tâches occupent se mesure par rapport à cette quantité, en Kio.
    free_before_jobs: u64,
    programs: Programs,
    runner: Installed,
    jobs: Jobs,
    /// Top d'horloge de la prochaine image, quand des programmes avancent.
    next_image: u64,
}

impl Session {
    fn greet(&mut self) -> Result {
        let free = Size(self.memory.free_kib());
        writeln!(self.terminal, "{Accent}ORIGIN OS {VERSION}{Quiet}")?;
        writeln!(
            self.terminal,
            "{free} de mémoire libre. Tapez help pour voir les commandes.{Text}\n"
        )
    }

    /// Sans clavier, personne ne pourrait éteindre la machine.
    fn give_up(&mut self) -> Result {
        const SECONDS: u64 = 10;
        writeln!(
            self.terminal,
            "{Error}Aucun clavier ne répond. Extinction dans {SECONDS} secondes.{Text}"
        )?;
        self.terminal.refresh(false);
        clock::sleep(SECONDS * clock::TICKS_PER_SECOND);
        Ok(())
    }

    /// Montre l'invite et suit les touches jusqu'à une ligne validée.
    fn read_line(&mut self, keyboard: &mut Keyboard) -> Result {
        self.prompt()?;
        loop {
            let Some(key) = keyboard.read() else {
                self.wait_for_key()?;
                continue;
            };
            let end = Column(PROMPT.len() + self.editor.text().len());
            match self.editor.press(key) {
                Edit::Nothing => {}
                Edit::Added(sign) => self.terminal.write_char(sign)?,
                Edit::Changed => self.show_line()?,
                Edit::Entered => {
                    self.terminal.typing = false;
                    return writeln!(self.terminal);
                }
                Edit::Abandoned => {
                    writeln!(self.terminal, "{end}{Quiet}^C{Text}")?;
                    self.prompt()?;
                }
                Edit::ScreenCleared => {
                    self.terminal.write_str(CLEAR)?;
                    self.prompt()?;
                    self.show_line()?;
                }
            }
        }
    }

    /// Emploie le temps avant la prochaine touche : les tâches avancent, l'écran suit. S'il
    /// n'y a rien à faire, le processeur se repose.
    fn wait_for_key(&mut self) -> Result {
        let image = self.image_is_due();
        self.jobs.round(&mut self.memory, &mut self.terminal)?;
        if !self.terminal.typing {
            self.prompt()?;
            self.show_line()?;
        }
        let rest = !self.jobs.are_ready();
        if image || rest {
            self.terminal.refresh(true);
        }
        if rest {
            clock::wait();
        }
        Ok(())
    }

    /// Vrai au début de chaque image. Une tâche qui attendait l'écran peut alors y écrire.
    fn image_is_due(&mut self) -> bool {
        const TICKS: u64 = 4; // laissés aux programmes entre deux images
        let now = clock::ticks();
        let due = now >= self.next_image;
        if due {
            self.next_image = now + TICKS;
            self.jobs.wake();
        }
        due
    }

    fn prompt(&mut self) -> Result {
        self.terminal.typing = true;
        write!(self.terminal, "{Accent}{PROMPT}{Text}")
    }

    /// Récrit la ligne en cours, puis replace le curseur.
    fn show_line(&mut self) -> Result {
        write!(self.terminal, "{}", Column(PROMPT.len()))?;
        for &sign in self.editor.text() {
            self.terminal.write_char(sign)?;
        }
        let cursor = Column(PROMPT.len() + self.editor.cursor());
        write!(self.terminal, "{ERASE_REST}{cursor}")
    }

    /// Répond à la dernière ligne validée.
    fn answer(&mut self, keyboard: &mut Keyboard) -> Result {
        let terminal = &mut self.terminal;
        let command = match parse(self.editor.entered()) {
            Ok(Some(command)) => command,
            Ok(None) => return Ok(()),
            Err(refusal) => {
                let advice = refusal.advice();
                return writeln!(terminal, "{Error}{refusal}{Text} {advice}");
            }
        };
        match command {
            Command::Help => {
                for (usage, role) in HELP {
                    writeln!(terminal, "  {Accent}{usage:<13}{Text}{role}")?;
                }
                writeln!(
                    terminal,
                    "{Quiet}Flèches haut et bas : lignes précédentes. Ctrl+L : vider l'écran."
                )?;
                writeln!(
                    terminal,
                    "Ctrl+C : interrompre un programme lancé avec run, ou abandonner la ligne. Les tâches continuent.{Text}"
                )
            }
            Command::Clear => terminal.write_str(CLEAR),
            Command::Programs => list(terminal, self.programs),
            Command::Run(name) => match find(terminal, self.programs, name)? {
                Some((_, file)) => self.run_in_front(file, keyboard),
                None => Ok(()),
            },
            Command::Start(name) => match (find(terminal, self.programs, name)?, &self.runner) {
                (None, _) => Ok(()),
                (Some(_), Err(unusable)) => writeln!(terminal, "{Error}{unusable}{Text}"),
                (Some(program), Ok(runner)) => {
                    let memory = &mut self.memory;
                    self.jobs.start(program, runner, memory, terminal)
                }
            },
            Command::Jobs => self.jobs.list(terminal),
            Command::Stop(id) => self.jobs.stop(id, &mut self.memory, terminal),
            Command::Version => {
                let bytecode = nova_vm::format::VERSION;
                writeln!(terminal, "ORIGIN OS {VERSION}, noyau x86-64")?;
                writeln!(terminal, "NOVA, bytecode NVC de version 1 à {bytecode}")
            }
            Command::Memory => {
                let (free, total) = (self.memory.free_kib(), self.memory.total_kib());
                let jobs = self.free_before_jobs - free;
                writeln!(terminal, "Libre    {} sur {}", Size(free), Size(total))?;
                writeln!(terminal, "Occupée  {}", Size(total - free))?;
                writeln!(terminal, "Tâches   {jobs} Kio")
            }
            Command::Uptime => {
                let seconds = clock::ticks() / clock::TICKS_PER_SECOND;
                writeln!(terminal, "Démarré depuis {}", Duration(seconds))
            }
            Command::Reboot => self.leave("Redémarrage.", Leave::Restart),
            Command::Shutdown => self.leave("Extinction.", Leave::PowerOff),
        }
    }

    /// Exécute un programme devant l'utilisateur, jusqu'à sa fin ou jusqu'à Ctrl+C. Les
    /// tâches avancent autant que lui.
    fn run_in_front(&mut self, file: &[u8], keyboard: &mut Keyboard) -> Result {
        let runner = match &self.runner {
            Ok(runner) => runner,
            Err(unusable) => return writeln!(self.terminal, "{Error}{unusable}{Text}"),
        };
        let Some(mut process) = Process::new(runner, file, u64::MAX, &mut self.memory) else {
            return writeln!(
                self.terminal,
                "{Error}Pas assez de mémoire pour ce programme.{Text}"
            );
        };
        let end = loop {
            let terminal = &mut self.terminal;
            let turn = process.advance(|line| writeln!(terminal, "{line}").map(|()| State::Ready));
            if let ControlFlow::Break(end) = turn {
                break end;
            }
            let image = self.image_is_due();
            self.jobs.round(&mut self.memory, &mut self.terminal)?;
            if image {
                self.terminal.refresh(false);
            }
            // Les autres touches tapées pendant un programme sont perdues.
            if iter::from_fn(|| keyboard.read()).any(|key| key == Key::Control('c')) {
                writeln!(self.terminal, "{Quiet}^C{Text}")?;
                break End::Stopped;
            }
        };
        let conclusion = Conclusion(end, process.steps);
        process.free(&mut self.memory);
        writeln!(self.terminal, "{conclusion}")
    }

    fn leave(&mut self, farewell: &str, how: Leave) -> Result {
        writeln!(self.terminal, "{farewell}")?;
        self.terminal.refresh(false);
        machine::leave(how)
    }
}

/// Cherche un programme, ou dit qu'il n'existe pas.
fn find(
    terminal: &mut Terminal,
    programs: Programs,
    name: Word,
) -> core::result::Result<Option<(Word<'static>, &'static [u8])>, fmt::Error> {
    let found = match programs {
        Ok(library) => library.find(name),
        Err(status) => {
            report_unreadable(terminal, status)?;
            return Ok(None);
        }
    };
    if found.is_none() {
        writeln!(
            terminal,
            "{Error}Programme inconnu : « {name} ».{Text} Tapez programs pour voir les programmes."
        )?;
    }
    Ok(found)
}

/// Montre le nom et la taille de chaque programme.
fn list(terminal: &mut Terminal, programs: Programs) -> Result {
    let library = match programs {
        Ok(library) => library,
        Err(status) => return report_unreadable(terminal, status),
    };
    let names = library.programs().map(|(name, _)| name.0.len());
    let Some(width) = names.max() else {
        return writeln!(terminal, "Aucun programme dans cette image.");
    };
    for (name, file) in library.programs() {
        let (after_names, bytes) = (Column(2 + width), file.len());
        writeln!(
            terminal,
            "  {Accent}{name}{Text}{after_names}{bytes:>9} octets"
        )?;
    }
    let more = library.left_out();
    if more > 0 {
        writeln!(
            terminal,
            "{Error}Programmes de plus, sans place : {more}.{Text}"
        )?;
    }
    writeln!(
        terminal,
        "{Quiet}Pour en exécuter un : run, puis son nom. En arrière-plan : start, puis son nom.{Text}"
    )
}

fn report_unreadable(terminal: &mut Terminal, status: usize) -> Result {
    writeln!(
        terminal,
        "{Error}Programmes illisibles, code {status:#x}.{Text}"
    )
}
