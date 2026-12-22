//! Programmes sans droits. Chacun s'exécute dans sa propre mémoire, au niveau de privilège le
//! plus bas. Le noyau lui donne du temps et répond à ses demandes. Le contrat est
//! `docs/SEPARATION.md`.

use core::fmt::{self, Display};
use core::ops::ControlFlow::{self, Break, Continue};
use core::ptr;

use origin_system::service::{Request, Text};
use origin_system::{Candidate, Defect, End, Fault, Runner, Space, State};

use crate::File;
use crate::machine::{Context, Memory, Pause, clock};

/// Seul fichier que le processeur exécute, à part le noyau. Il contient la machine NOVA.
pub const PATH: &str = "\\ORIGIN\\RUNNER.BIN";

/// Exécuteur installé, ou la raison de son absence.
pub type Installed = Result<Runner<'static>, Unusable>;

/// Pourquoi aucun programme ne peut s'exécuter.
#[derive(Clone, Copy)]
pub enum Unusable {
    Absent,
    /// Code du micrologiciel.
    Unreadable(usize),
    Damaged(Defect),
}

impl Display for Unusable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unusable::Absent => formatter.write_str("Exécuteur absent de cette image."),
            Unusable::Unreadable(status) => {
                write!(formatter, "Exécuteur illisible, code {status:#x}.")
            }
            Unusable::Damaged(defect) => write!(formatter, "Exécuteur refusé : {defect}."),
        }
    }
}

/// Contrôle l'exécuteur et l'installe.
pub fn install(file: File, memory: &mut Memory) -> Installed {
    let file = file.map_err(Unusable::Unreadable)?;
    let candidate = Candidate::read(file.ok_or(Unusable::Absent)?).map_err(Unusable::Damaged)?;
    let pages = memory.lend(candidate.pages());
    let pages = pages.expect("pas assez de mémoire pour l'exécuteur");
    let runner = candidate.settle(pages, memory.kernel());
    Ok(runner.expect("la machine occupe les adresses des programmes"))
}

pub struct Process {
    context: Context,
    space: Space<'static>,
    /// Étapes faites, d'après lui. Le noyau les montre, sans jamais s'y fier.
    pub steps: u64,
}

/// Pourquoi un programme s'est arrêté avant sa fin.
pub enum Failure {
    /// Ce n'est pas un programme NOVA.
    Refused(Text),
    /// Erreur du programme NOVA.
    Failed(Text),
    /// Le processeur l'a arrêté.
    Fault(Fault),
    /// Personne n'a pu montrer ce qu'il affichait.
    Unshown,
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Refused(text) | Failure::Failed(text) => text.fmt(formatter),
            Failure::Fault(fault) => write!(formatter, "faute {fault}"),
            Failure::Unshown => formatter.write_str("affichage refusé par la sortie"),
        }
    }
}

impl Process {
    /// Prépare un programme NOVA, qui fera `budget` étapes au plus. Rend `None` s'il ne reste
    /// pas assez de mémoire.
    pub fn new(
        runner: &Runner<'static>,
        file: &[u8],
        budget: u64,
        memory: &mut Memory,
    ) -> Option<Self> {
        let pages = memory.lend(runner.pages_for(file.len()))?;
        let space = runner.prepare(pages, file);
        Some(Process {
            context: Context::new(space.start, budget),
            space,
            steps: 0,
        })
    }

    /// Adresse de sa mémoire pour le noyau : ses tables de pages, puis tout le reste.
    pub fn address(&self) -> u64 {
        ptr::from_ref(self.space.first_table()) as u64
    }

    /// Lui donne un tour. `print` montre une ligne, puis dit si le programme peut continuer
    /// ou s'il doit attendre.
    pub fn advance(
        &mut self,
        mut print: impl FnMut(&Text) -> Result<State, fmt::Error>,
    ) -> ControlFlow<End<Failure>, State> {
        /// Un exécuteur ordinaire rend la main bien avant. Aux autres, elle est reprise.
        const TICKS: u64 = 2;
        let end = clock::ticks() + TICKS;
        while clock::ticks() < end {
            let call = match self.context.resume(&self.space) {
                Pause::Interrupted => continue,
                Pause::Asked(call) => call,
                Pause::Fault(fault) if fault.is_the_program_s() => {
                    return Break(End::Failed(Failure::Fault(fault)));
                }
                Pause::Fault(fault) => crate::fail(format_args!("faute {fault}")),
            };
            self.steps = call.steps;
            let request = call.understand(|address| self.space.read(address));
            self.context.reply(match request {
                Ok(_) => 0,
                Err(refusal) => refusal as u64,
            });
            match request {
                Err(_) => {}
                Ok(Request::Yield) => return Continue(State::Ready),
                Ok(Request::Print(text)) => match print(&text) {
                    Ok(State::Ready) => {}
                    Ok(State::Waiting) => return Continue(State::Waiting),
                    Err(fmt::Error) => return Break(End::Failed(Failure::Unshown)),
                },
                Ok(Request::Finish) => return Break(End::Finished),
                Ok(Request::Fail(text)) => return Break(End::Failed(Failure::Failed(text))),
                Ok(Request::Refuse(text)) => return Break(End::Failed(Failure::Refused(text))),
            }
        }
        Continue(State::Ready)
    }

    /// Rend toute sa mémoire.
    pub fn free(self, memory: &mut Memory) {
        for pages in self.space.into_pages() {
            memory.give_back(pages).expect("pages déjà rendues");
        }
    }
}
