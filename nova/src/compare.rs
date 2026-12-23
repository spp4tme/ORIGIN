//! Les deux moteurs côte à côte, sur le même programme. Le contrat est `docs/COMPARER.md`.
//!
//! Ils avancent ensemble : un affichage est comparé dès qu'il existe, puis oublié. Un programme
//! bavard ne remplit donc pas la mémoire.

use std::fmt;
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use nova_vm::{Machine, Stop};

use crate::ast::Program;
use crate::diagnostic::Diagnostic;
use crate::interpreter::{RunError, interpret_counting};

/// Affichages gardés pour être montrés.
pub const MAX_KEPT_PRINTS: usize = 10;

/// Affichages que la machine peut avoir d'avance.
const WAITING_PRINTS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// Affichages identiques, avant la fin ou la première différence.
    pub prints: u64,
    /// Les premiers d'entre eux.
    pub kept: Vec<String>,
    pub agreement: Agreement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Agreement {
    Same(Ending),
    /// Ce que chaque moteur fait au moment où ils se séparent.
    Different {
        interpreter: Event,
        machine: Event,
    },
}

/// Ce qu'une personne peut observer d'un moteur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Print(String),
    End(Ending),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ending {
    pub steps: u64,
    /// Rien si le programme est allé au bout.
    pub stop: Option<Stopped>,
}

/// Erreur qui arrête un programme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub code: &'static str,
    /// Endroit du source. Rien pour un budget épuisé dans la machine, qui n'y connaît que le
    /// bytecode.
    pub place: Option<String>,
    pub message: String,
}

/// Exécute `program` avec l'interpréteur et `bytecode` avec la machine virtuelle, chacun en
/// `budget` étapes au plus.
pub fn compare(program: &Program, bytecode: &nova_vm::Program, budget: u64) -> Comparison {
    let (sender, receiver) = sync_channel(WAITING_PRINTS);
    thread::scope(|scope| {
        let machine = scope.spawn(move || run_machine(bytecode, sender, budget));
        let mut screen = Screen {
            machine: receiver,
            line: Vec::new(),
            prints: 0,
            kept: Vec::new(),
            split: None,
        };
        let (result, steps) = interpret_counting(program, &mut screen, budget);
        let Screen {
            machine: receiver,
            prints,
            kept,
            split,
            ..
        } = screen;
        let (interpreter, printed) = match split {
            Some((own, other)) => (Event::Print(own), other),
            None => {
                let stop = result.err().map(|error| stopped(program, error));
                (Event::End(Ending { steps, stop }), receiver.recv().ok())
            }
        };
        // La machine s'arrête si elle attendait encore de pouvoir afficher.
        drop(receiver);
        let ending = machine.join().expect("fil de la machine virtuelle");
        let machine = printed.map_or(Event::End(ending), Event::Print);
        let agreement = match (interpreter, machine) {
            (Event::End(own), Event::End(other)) if own.is_like(&other) => Agreement::Same(own),
            (interpreter, machine) => Agreement::Different {
                interpreter,
                machine,
            },
        };
        Comparison {
            prints,
            kept,
            agreement,
        }
    })
}

fn stopped(program: &Program, error: RunError) -> Stopped {
    match error {
        RunError::Language(Diagnostic {
            code,
            position,
            message,
            ..
        }) => {
            let place = format!("{}:{}", position.line, position.column);
            let place = match &*program.files[usize::from(position.file)].path {
                "" => place,
                module => format!("{module}:{place}"),
            };
            Stopped {
                code: code.as_str(),
                place: Some(place),
                message,
            }
        }
        RunError::Output(_) => unreachable!("la comparaison n'arrête que sur une différence"),
    }
}

/// Sortie de l'interpréteur. Compare chaque ligne à celle de la machine.
struct Screen {
    machine: Receiver<String>,
    /// Début d'une ligne pas encore finie.
    line: Vec<u8>,
    prints: u64,
    kept: Vec<String>,
    /// Ce que l'interpréteur affiche à la première différence, et la machine au même moment.
    split: Option<(String, Option<String>)>,
}

impl Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for &byte in bytes {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let own = String::from_utf8_lossy(&self.line).into_owned();
            self.line.clear();
            let other = self.machine.recv().ok();
            if other.as_ref() != Some(&own) {
                self.split = Some((own, other));
                return Err(io::Error::other("première différence"));
            }
            self.prints += 1;
            if self.kept.len() < MAX_KEPT_PRINTS {
                self.kept.push(own);
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Sortie de la machine : chaque affichage part vers l'interpréteur.
struct Sent(SyncSender<String>);

impl nova_vm::Output for Sent {
    type Error = ();

    fn print(&mut self, value: impl fmt::Display) -> Result<(), ()> {
        self.0.send(value.to_string()).map_err(drop)
    }
}

fn run_machine(bytecode: &nova_vm::Program, sender: SyncSender<String>, budget: u64) -> Ending {
    let mut machine = Machine::new();
    let stop = match machine.run(bytecode, &mut Sent(sender), budget) {
        // Personne n'écoute plus : la différence est déjà trouvée.
        Ok(()) | Err(Stop::Output(())) => None,
        Err(Stop::Failed { place, failure }) => Some(Stopped {
            code: failure.code(),
            place: matches!(place, nova_vm::Place::Source { .. }).then(|| place.to_string()),
            message: failure.to_string(),
        }),
        Err(Stop::Broken) => unreachable!("défaut de la machine virtuelle sur un fichier accepté"),
    };
    let steps = machine.steps();
    Ending { steps, stop }
}

impl Ending {
    /// Même fin. Un budget épuisé n'a pas d'endroit commun aux deux moteurs.
    fn is_like(&self, machine: &Ending) -> bool {
        let is_alike = match (&self.stop, &machine.stop) {
            (Some(own), Some(other)) => {
                own.code == other.code
                    && own.message == other.message
                    && (other.place.is_none() || own.place == other.place)
            }
            (own, other) => own.is_none() && other.is_none(),
        };
        is_alike && self.steps == machine.steps
    }
}

impl fmt::Display for Ending {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let plural = if self.steps > 1 { "s" } else { "" };
        match &self.stop {
            None => write!(formatter, "fin normale après {} étape{plural}", self.steps),
            Some(Stopped {
                code,
                place,
                message,
            }) => {
                let place = place.as_ref();
                let place = place.map_or_else(String::new, |place| format!(" en {place}"));
                let steps = self.steps;
                write!(
                    formatter,
                    "erreur[{code}]{place} après {steps} étape{plural}, {message}"
                )
            }
        }
    }
}

impl fmt::Display for Event {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::Print(value) => write!(formatter, "affiche {value}"),
            Event::End(ending) => ending.fmt(formatter),
        }
    }
}

/// Le rapport, sans le nom du fichier.
impl fmt::Display for Comparison {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (rank, value) in self.kept.iter().enumerate() {
            writeln!(formatter, "Affichage {} : {value}", rank + 1)?;
        }
        let hidden = self.prints - self.kept.len() as u64;
        if hidden > 0 {
            let plural = if hidden > 1 { "s" } else { "" };
            writeln!(formatter, "… et {hidden} autre{plural}, identique{plural}.")?;
        }
        match &self.agreement {
            Agreement::Same(ending) => {
                writeln!(formatter, "Arrêt : {ending}.")?;
                writeln!(
                    formatter,
                    "Aucune différence entre l'interpréteur et la machine virtuelle."
                )
            }
            Agreement::Different {
                interpreter,
                machine,
            } => {
                let plural = if self.prints > 1 { "s" } else { "" };
                let prints = self.prints;
                writeln!(
                    formatter,
                    "Première différence, après {prints} affichage{plural} identique{plural} :"
                )?;
                writeln!(formatter, "  interpréteur       {interpreter}")?;
                writeln!(formatter, "  machine virtuelle  {machine}")
            }
        }
    }
}
