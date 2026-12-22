//! Tâches : programmes lancés avec `start`. Ils avancent à tour de rôle pendant que
//! l'utilisateur tape, ou pendant un programme lancé avec `run`. Ils s'exécutent encore avec
//! les droits du noyau, sans isolation.

use core::fmt::{self, Display, Write};
use core::ops::ControlFlow;

use nova_vm::{Machine, Output, Program, Progress, Stop};
use origin_system::Ink::{Accent, Error, Quiet, Text};
use origin_system::command::Word;
use origin_system::{Column, Count, End, Ended, State, TaskId, Tasks};

use crate::machine::{Lent, Memory};
use crate::program::{Conclusion, SLICE};
use crate::terminal::Terminal;

/// Tâches à la fois. Chacune prend 12 Kio et une part égale du temps.
const CAPACITY: usize = 8;

pub struct Jobs(Tasks<Job, CAPACITY>);

struct Job {
    name: Word<'static>,
    program: Program<'static>,
    /// Données de cette tâche, et sa place dans le programme.
    machine: Lent<Machine>,
}

/// Début d'une ligne écrite par une tâche.
struct Label(TaskId, Word<'static>);

impl Display for Label {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Label(id, name) = self;
        write!(formatter, "{Quiet}[{id} {name}]{Text}")
    }
}

/// Affichages d'une tâche pendant un tour : une ligne au plus. La tâche attend ensuite
/// l'image suivante, sans rien perdre. Un programme bavard ne noie donc ni l'écran, ni la
/// copie envoyée sur le port série.
struct Line<'a> {
    terminal: &'a mut Terminal,
    label: Label,
    written: bool,
}

impl Output for Line<'_> {
    type Error = fmt::Error;

    fn print(&mut self, value: impl Display) -> fmt::Result {
        self.written = true;
        let label = &self.label;
        self.terminal.insert(format_args!("{label} {value}"))
    }

    fn is_full(&self) -> bool {
        self.written
    }
}

impl Job {
    fn advance(
        &mut self,
        id: TaskId,
        terminal: &mut Terminal,
    ) -> ControlFlow<End<Stop<fmt::Error>>, State> {
        let mut line = Line {
            terminal,
            label: Label(id, self.name),
            written: false,
        };
        match self.machine.advance(&self.program, &mut line, SLICE) {
            Ok(Progress::Paused) if line.written => ControlFlow::Continue(State::Waiting),
            Ok(Progress::Paused) => ControlFlow::Continue(State::Ready),
            Ok(Progress::Finished) => ControlFlow::Break(End::Finished),
            Err(stop) => ControlFlow::Break(End::Failed(stop)),
        }
    }
}

impl Jobs {
    pub const fn new() -> Self {
        Jobs(Tasks::new(TaskId::FIRST))
    }

    /// Lance un programme et dit son numéro, ou pourquoi c'est impossible.
    pub fn start(
        &mut self,
        name: Word<'static>,
        file: &'static [u8],
        memory: &mut Memory,
        terminal: &mut Terminal,
    ) -> fmt::Result {
        let program = match Program::load(file) {
            Ok(program) => program,
            Err(refusal) => return writeln!(terminal, "{Error}{refusal}{Text}"),
        };
        let vacancy = match self.0.vacancy() {
            Ok(vacancy) => vacancy,
            Err(refusal) => {
                let advice = refusal.advice();
                return writeln!(terminal, "{Error}{refusal}{Text} {advice}");
            }
        };
        let Some(machine) = memory.keep(Machine::new) else {
            return writeln!(
                terminal,
                "{Error}Pas assez de mémoire pour une tâche de plus.{Text}"
            );
        };
        let id = vacancy.fill(Job {
            name,
            program,
            machine,
        });
        terminal.insert(format_args!("{} {Quiet}Lancé.{Text}", Label(id, name)))
    }

    /// Donne un tour à chaque tâche prête.
    pub fn round(&mut self, memory: &mut Memory, terminal: &mut Terminal) -> fmt::Result {
        for _ in 0..self.0.ready() {
            let ended = self.0.turn(|id, job| job.advance(id, terminal));
            if let Some(ended) = ended {
                conclude(ended, memory, terminal)?;
            }
        }
        Ok(())
    }

    /// Une nouvelle image commence : chaque tâche peut à nouveau écrire une ligne.
    pub fn wake(&mut self) {
        self.0.wake();
    }

    /// Vrai si une tâche peut avancer tout de suite.
    pub fn are_ready(&self) -> bool {
        self.0.ready() > 0
    }

    pub fn list(&self, terminal: &mut Terminal) -> fmt::Result {
        let names = self.0.list().map(|(_, _, job)| job.name.0.len());
        let Some(width) = names.max() else {
            return writeln!(
                terminal,
                "Aucune tâche en cours. Pour en lancer une : start, puis le nom d'un programme."
            );
        };
        for (id, state, job) in self.0.list() {
            let (name, after_names) = (job.name, Column(7 + width));
            let state = match state {
                State::Ready => "en cours",
                State::Waiting => "attend l'écran",
            };
            let steps = Count(job.machine.steps());
            writeln!(
                terminal,
                "{id:>3}  {Accent}{name}{Text}{after_names}{state}, étapes : {steps}"
            )?;
        }
        writeln!(
            terminal,
            "{Quiet}Pour en arrêter une : stop, puis son numéro.{Text}"
        )
    }

    /// Arrête une tâche et elle seule.
    pub fn stop(
        &mut self,
        id: TaskId,
        memory: &mut Memory,
        terminal: &mut Terminal,
    ) -> fmt::Result {
        match self.0.stop(id) {
            Ok(ended) => conclude(ended, memory, terminal),
            Err(missing) => writeln!(
                terminal,
                "{Error}{missing}{Text} Tapez jobs pour voir les tâches."
            ),
        }
    }
}

/// Rend la mémoire d'une tâche finie, puis dit comment elle a fini.
fn conclude(
    ended: Ended<Job, Stop<fmt::Error>>,
    memory: &mut Memory,
    terminal: &mut Terminal,
) -> fmt::Result {
    let Ended { id, work, end } = ended;
    let conclusion = Conclusion(end, work.machine.steps());
    memory.take_back(work.machine).expect("pages déjà rendues");
    terminal.insert(format_args!("{} {conclusion}", Label(id, work.name)))
}
