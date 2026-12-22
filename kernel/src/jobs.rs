//! Tâches : programmes lancés avec `start`. Ils avancent à tour de rôle pendant que
//! l'utilisateur tape, ou pendant un programme lancé avec `run`.

use core::fmt::{self, Display, Write};

use origin_system::Ink::{Accent, Error, Quiet, Text};
use origin_system::command::Word;
use origin_system::{Column, Count, Ended, Runner, State, TaskId, Tasks};

use crate::machine::Memory;
use crate::process::{Failure, Process};
use crate::program::Conclusion;
use crate::terminal::Terminal;

/// Tâches à la fois. Chacune prend 40 Kio et une part égale du temps.
const CAPACITY: usize = 8;

pub struct Jobs(Tasks<Job, CAPACITY>);

struct Job {
    name: Word<'static>,
    process: Process,
}

/// Début d'une ligne écrite par une tâche.
struct Label(TaskId, Word<'static>);

impl Display for Label {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Label(id, name) = self;
        write!(formatter, "{Quiet}[{id} {name}]{Text}")
    }
}

impl Jobs {
    pub const fn new() -> Self {
        Jobs(Tasks::new(TaskId::FIRST))
    }

    /// Lance un programme et dit son numéro, ou pourquoi c'est impossible.
    pub fn start(
        &mut self,
        (name, file): (Word<'static>, &[u8]),
        runner: &Runner<'static>,
        memory: &mut Memory,
        terminal: &mut Terminal,
    ) -> fmt::Result {
        let vacancy = match self.0.vacancy() {
            Ok(vacancy) => vacancy,
            Err(refusal) => {
                let advice = refusal.advice();
                return writeln!(terminal, "{Error}{refusal}{Text} {advice}");
            }
        };
        let Some(process) = Process::new(runner, file, u64::MAX, memory) else {
            return writeln!(
                terminal,
                "{Error}Pas assez de mémoire pour une tâche de plus.{Text}"
            );
        };
        let id = vacancy.fill(Job { name, process });
        terminal.insert(format_args!("{} {Quiet}Lancé.{Text}", Label(id, name)))
    }

    /// Donne un tour à chaque tâche prête. Celle qui affiche une ligne attend ensuite l'image
    /// suivante, sans rien perdre : un programme bavard ne noie ni l'écran, ni la copie envoyée
    /// sur le port série.
    pub fn round(&mut self, memory: &mut Memory, terminal: &mut Terminal) -> fmt::Result {
        for _ in 0..self.0.ready() {
            let ended = self.0.turn(|id, job| {
                let label = Label(id, job.name);
                job.process.advance(|line| {
                    terminal.insert(format_args!("{label} {line}"))?;
                    Ok(State::Waiting)
                })
            });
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
            let steps = Count(job.process.steps);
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
    ended: Ended<Job, Failure>,
    memory: &mut Memory,
    terminal: &mut Terminal,
) -> fmt::Result {
    let Ended { id, work, end } = ended;
    let conclusion = Conclusion(end, work.process.steps);
    work.process.free(memory);
    terminal.insert(format_args!("{} {conclusion}", Label(id, work.name)))
}
