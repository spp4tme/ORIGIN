//! Tâches : laquelle avance, ce qui la fait attendre, comment elle finit.
//!
//! Un seul cœur les fait avancer à tour de rôle, une courte tranche chacune. Ce module choisit
//! et range. Il ignore ce que fait une tâche : l'appelant la fait travailler, puis dit où elle
//! en est.

use core::num::NonZeroU32;
use core::ops::ControlFlow;
use core::{fmt, iter};

/// Numéro d'une tâche, dans l'ordre des lancements. Il ne sert qu'une fois : celui d'une tâche
/// finie n'en désigne jamais une autre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskId(NonZeroU32);

impl TaskId {
    pub const FIRST: TaskId = TaskId(NonZeroU32::MIN);

    pub fn new(number: u32) -> Option<Self> {
        NonZeroU32::new(number).map(TaskId)
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Ce qu'attend une tâche qui n'a pas fini.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Son tour.
    Ready,
    /// L'image suivante : celle-ci lui a déjà donné sa part de l'écran.
    Waiting,
}

/// Pourquoi une tâche a fini.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End<E> {
    /// Elle est allée au bout.
    Finished,
    /// Une erreur, la sienne ou celle de ce qui l'exécute.
    Failed(E),
    /// L'utilisateur l'a demandé.
    Stopped,
}

/// Tâche qui n'existe plus. Ce qu'elle utilisait revient à l'appelant.
#[derive(Debug, PartialEq, Eq)]
pub struct Ended<T, E> {
    pub id: TaskId,
    pub work: T,
    pub end: End<E>,
}

/// Pourquoi une tâche de plus est impossible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoom {
    /// Toutes les places sont prises. Il y en a tant.
    Full(usize),
    /// Tous les numéros ont servi.
    NoMoreIds,
}

/// Pourquoi un numéro ne désigne aucune tâche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Elle a fini.
    Over(TaskId),
    /// Aucune tâche n'a encore reçu ce numéro.
    Unused(TaskId),
}

#[derive(Debug)]
struct Task<T> {
    id: TaskId,
    state: State,
    work: T,
}

/// Tâches en cours, `CAPACITY` au plus. Elles forment une file : la première qui est prête a
/// son tour, puis passe derrière les autres. Une tâche prête attend donc au plus un tour de
/// chacune, quoi qu'il arrive.
pub struct Tasks<T, const CAPACITY: usize> {
    /// La file, puis les places libres.
    places: [Option<Task<T>>; CAPACITY],
    /// Numéro de la prochaine tâche, tant qu'il en reste.
    next: Option<TaskId>,
}

impl<T, const CAPACITY: usize> Tasks<T, CAPACITY> {
    /// Aucune tâche. La première aura le numéro `first`.
    pub const fn new(first: TaskId) -> Self {
        Tasks {
            places: [const { None }; CAPACITY],
            next: Some(first),
        }
    }

    /// Place d'une tâche de plus. Rien ne change tant qu'elle n'est pas remplie.
    pub fn vacancy(&mut self) -> Result<Vacancy<'_, T>, NoRoom> {
        let place = self.places.iter_mut().find(|place| place.is_none());
        let place = place.ok_or(NoRoom::Full(CAPACITY))?;
        let id = self.next.ok_or(NoRoom::NoMoreIds)?;
        Ok(Vacancy {
            place,
            next: &mut self.next,
            id,
        })
    }

    /// Donne son tour à la première tâche prête. `advance` la fait travailler et dit où elle en
    /// est. Rend la tâche si elle a fini.
    pub fn turn<E>(
        &mut self,
        advance: impl FnOnce(TaskId, &mut T) -> ControlFlow<End<E>, State>,
    ) -> Option<Ended<T, E>> {
        let first = self.find(|task| task.state == State::Ready)?;
        let last = self.places.iter().flatten().count() - 1;
        self.places[first..=last].rotate_left(1);
        let task = self.places[last].as_mut()?;
        match advance(task.id, &mut task.work) {
            ControlFlow::Continue(state) => {
                task.state = state;
                None
            }
            ControlFlow::Break(end) => self.remove(last, end),
        }
    }

    /// Met fin à une tâche, où qu'elle en soit. Un mauvais numéro ne change rien.
    pub fn stop<E>(&mut self, id: TaskId) -> Result<Ended<T, E>, Missing> {
        let missing = match self.next {
            Some(next) if id >= next => Missing::Unused(id),
            _ => Missing::Over(id),
        };
        let place = self.find(|task| task.id == id);
        place
            .and_then(|place| self.remove(place, End::Stopped))
            .ok_or(missing)
    }

    /// Une nouvelle image commence : les tâches qui l'attendaient sont prêtes.
    pub fn wake(&mut self) {
        for task in self.places.iter_mut().flatten() {
            task.state = State::Ready;
        }
    }

    /// Nombre de tâches prêtes. Autant de tours en donnent un à chacune.
    pub fn ready(&self) -> usize {
        let tasks = self.places.iter().flatten();
        tasks.filter(|task| task.state == State::Ready).count()
    }

    /// Tâches en cours, dans l'ordre des numéros.
    pub fn list(&self) -> impl Iterator<Item = (TaskId, State, &T)> {
        let mut last = None;
        iter::from_fn(move || {
            let tasks = self.places.iter().flatten();
            let rest = tasks.filter(|task| Some(task.id) > last);
            let task = rest.min_by_key(|task| task.id)?;
            last = Some(task.id);
            Some((task.id, task.state, &task.work))
        })
    }

    fn find(&self, wanted: impl Fn(&Task<T>) -> bool) -> Option<usize> {
        self.places.iter().flatten().position(wanted)
    }

    fn remove<E>(&mut self, place: usize, end: End<E>) -> Option<Ended<T, E>> {
        let Task { id, work, .. } = self.places[place].take()?;
        self.places[place..].rotate_left(1);
        Some(Ended { id, work, end })
    }
}

/// Place réservée à une tâche qui n'existe pas encore.
pub struct Vacancy<'a, T> {
    place: &'a mut Option<Task<T>>,
    next: &'a mut Option<TaskId>,
    id: TaskId,
}

impl<T> Vacancy<'_, T> {
    /// Crée la tâche. Elle est prête, derrière toutes les autres.
    pub fn fill(self, work: T) -> TaskId {
        *self.place = Some(Task {
            id: self.id,
            state: State::Ready,
            work,
        });
        *self.next = self.id.0.checked_add(1).map(TaskId);
        self.id
    }
}

impl NoRoom {
    /// Ce que l'utilisateur peut taper pour s'en sortir.
    pub fn advice(self) -> &'static str {
        match self {
            NoRoom::Full(_) => "Pour en arrêter une : stop, puis son numéro.",
            NoRoom::NoMoreIds => "Tapez reboot pour repartir de zéro.",
        }
    }
}

impl fmt::Display for NoRoom {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoRoom::Full(count) => write!(formatter, "Déjà {count} tâches en cours."),
            NoRoom::NoMoreIds => formatter.write_str("Tous les numéros de tâche ont servi."),
        }
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Missing::Over(id) => write!(formatter, "La tâche {id} a déjà fini."),
            Missing::Unused(id) => write!(formatter, "Aucune tâche n'a reçu le numéro {id}."),
        }
    }
}
