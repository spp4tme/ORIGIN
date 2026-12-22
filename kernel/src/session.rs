//! Mode interactif : l'écran de démarrage, puis un terminal qui répond aux commandes
//! jusqu'à l'extinction.

use core::fmt::{Result, Write};

use nova_vm::Machine;
use origin_system::Ink::{Accent, Error, Quiet, Text};
use origin_system::command::{Command, HELP, parse};
use origin_system::{CLEAR, Column, Duration, ERASE_REST, Edit, Editor, Size};

use crate::machine::{self, Keyboard, Leave, Memory, Serial, clock};
use crate::terminal::Terminal;
use crate::{Boot, Programs, program, welcome};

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
        memory: boot.memory,
        programs: boot.programs,
        machine: program::machine(),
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
    programs: Programs,
    machine: &'static mut Machine,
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
                self.terminal.refresh(true);
                clock::wait();
                continue;
            };
            let end = Column(PROMPT.len() + self.editor.text().len());
            match self.editor.press(key) {
                Edit::Nothing => {}
                Edit::Added(sign) => self.terminal.write_char(sign)?,
                Edit::Changed => self.show_line()?,
                Edit::Entered => return writeln!(self.terminal),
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

    fn prompt(&mut self) -> Result {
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
                    writeln!(terminal, "  {Accent}{usage:<10}{Text}{role}")?;
                }
                writeln!(
                    terminal,
                    "{Quiet}Flèches haut et bas : lignes précédentes. Ctrl+C : abandonner la ligne. Ctrl+L : vider l'écran.{Text}"
                )
            }
            Command::Clear => terminal.write_str(CLEAR),
            Command::Programs => list(terminal, self.programs),
            Command::Run(name) => match self.programs.map(|library| library.find(name)) {
                Ok(Some(file)) => program::run(file, self.machine, terminal, keyboard),
                Ok(None) => writeln!(
                    terminal,
                    "{Error}Programme inconnu : « {name} ».{Text} Tapez programs pour voir les programmes."
                ),
                Err(status) => report_unreadable(terminal, status),
            },
            Command::Version => {
                let bytecode = nova_vm::format::VERSION;
                writeln!(terminal, "ORIGIN OS {VERSION}, noyau x86-64")?;
                writeln!(terminal, "NOVA, bytecode NVC de version 1 à {bytecode}")
            }
            Command::Memory => {
                let (free, total) = (self.memory.free_kib(), self.memory.total_kib());
                writeln!(terminal, "Libre    {} sur {}", Size(free), Size(total))?;
                writeln!(terminal, "Occupée  {}", Size(total - free))
            }
            Command::Uptime => {
                let seconds = clock::ticks() / clock::TICKS_PER_SECOND;
                writeln!(terminal, "Démarré depuis {}", Duration(seconds))
            }
            Command::Reboot => self.leave("Redémarrage.", Leave::Restart),
            Command::Shutdown => self.leave("Extinction.", Leave::PowerOff),
        }
    }

    fn leave(&mut self, farewell: &str, how: Leave) -> Result {
        writeln!(self.terminal, "{farewell}")?;
        self.terminal.refresh(false);
        machine::leave(how)
    }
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
        "{Quiet}Pour en exécuter un : run, puis son nom.{Text}"
    )
}

fn report_unreadable(terminal: &mut Terminal, status: usize) -> Result {
    writeln!(
        terminal,
        "{Error}Programmes illisibles, code {status:#x}.{Text}"
    )
}
