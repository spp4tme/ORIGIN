//! Tâches à tour de rôle : la table face à un modèle naïf, puis de vrais programmes NOVA.

mod common;

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::fmt::Display;
use std::ops::ControlFlow::{self, Break, Continue};
use std::ops::Range;

use common::Random;
use nova_vm::{Machine, Output, Program, Progress, Stop};
use origin_system::{End, Ended, FreePages, Missing, NoRoom, State, TaskId, Tasks};

fn id(number: u32) -> TaskId {
    TaskId::new(number).expect("les numéros commencent à 1")
}

/// Ajoute une tâche, ou dit pourquoi elle n'a pas de place.
fn add<T, const N: usize>(tasks: &mut Tasks<T, N>, work: T) -> Result<TaskId, NoRoom> {
    tasks.vacancy().map(|vacancy| vacancy.fill(work))
}

/// Tâche du modèle. Aucune file ici : le tour revient à celle qui n'en a pas eu depuis le plus
/// longtemps, sa création comptant pour un tour.
struct Simple {
    ready: bool,
    since: usize,
    work: u64,
}

#[test]
fn tasks_match_a_simple_model() {
    const CAPACITY: usize = 5;
    let mut random = Random(7);
    let mut tasks = Tasks::<u64, CAPACITY>::new(TaskId::FIRST);
    let (mut model, mut created) = (BTreeMap::<u32, Simple>::new(), 0);
    let mut seen = BTreeMap::<&str, u32>::new();
    for step in 0..100_000 {
        let event = match random.below(10) {
            0 | 1 => {
                let work = random.below(1_000_000);
                let expected = if model.len() == CAPACITY {
                    Err(NoRoom::Full(CAPACITY))
                } else {
                    created += 1;
                    let (ready, since) = (true, step);
                    model.insert(created, Simple { ready, since, work });
                    Ok(id(created))
                };
                assert_eq!(add(&mut tasks, work), expected, "étape {step}");
                if expected.is_ok() {
                    "créée"
                } else {
                    "refusée"
                }
            }
            2 => {
                // Un numéro récent : le plus souvent en cours, parfois fini ou pas encore donné.
                let number = (created + random.below(12) as u32).saturating_sub(9).max(1);
                let id = id(number);
                let (expected, event) = match model.remove(&number) {
                    Some(Simple { work, .. }) => {
                        let end = End::<()>::Stopped;
                        (Ok(Ended { id, work, end }), "arrêtée")
                    }
                    None if number <= created => (Err(Missing::Over(id)), "déjà finie"),
                    None => (Err(Missing::Unused(id)), "inconnue"),
                };
                assert_eq!(tasks.stop(id), expected, "étape {step}");
                event
            }
            3 => {
                tasks.wake();
                model.values_mut().for_each(|task| task.ready = true);
                "réveil"
            }
            _ => {
                let (outcome, event) = match random.below(20) {
                    0 => (Break(End::Finished), "finie"),
                    1 => (Break(End::Failed(step)), "en erreur"),
                    2..=8 => (Continue(State::Waiting), "en attente"),
                    _ => (Continue(State::Ready), "tour"),
                };
                let ready = model.iter_mut().filter(|(_, task)| task.ready);
                let next = ready.min_by_key(|(_, task)| task.since);
                let (mut expected, mut served) = (None, None);
                if let Some((&number, task)) = next {
                    task.ready = outcome == Continue(State::Ready);
                    task.since = step;
                    task.work += 1;
                    served = Some((id(number), task.work));
                }
                if let (Some((id, work)), Break(end)) = (served, outcome) {
                    model.retain(|&number, _| Some(id) != TaskId::new(number));
                    expected = Some(Ended { id, work, end });
                }
                let mut called = None;
                let ended = tasks.turn(|id, work| {
                    *work += 1;
                    called = Some((id, *work));
                    outcome
                });
                assert_eq!((called, ended), (served, expected), "étape {step}");
                if served.is_some() {
                    event
                } else {
                    "rien de prêt"
                }
            }
        };
        *seen.entry(event).or_default() += 1;
        let listed: Vec<_> = tasks
            .list()
            .map(|(id, state, &work)| (id, state, work))
            .collect();
        let expected: Vec<_> = model
            .iter()
            .map(|(&number, task)| {
                let state = if task.ready {
                    State::Ready
                } else {
                    State::Waiting
                };
                (id(number), state, task.work)
            })
            .collect();
        assert_eq!(listed, expected, "étape {step}");
        let ready = model.values().filter(|task| task.ready).count();
        assert_eq!(tasks.ready(), ready, "étape {step}");
    }
    assert_eq!(seen.len(), 11, "{seen:?}");
    assert!(seen.values().all(|&count| count > 300), "{seen:?}");
}

/// Entre deux tours d'une tâche restée prête, chacune des autres en a un au plus. La création
/// incessante de nouvelles tâches n'y change rien.
#[test]
fn a_ready_task_waits_for_at_most_one_turn_of_each_other() {
    const CAPACITY: usize = 6;
    let mut random = Random(11);
    let mut tasks = Tasks::<(), CAPACITY>::new(TaskId::FIRST);
    // Pour chaque tâche prête, celles qui sont passées avant elle.
    let mut before = BTreeMap::<TaskId, Vec<TaskId>>::new();
    let mut longest = 0;
    for step in 0..100_000 {
        // Une tâche sur deux ne vit qu'un tour, aussitôt remplacée.
        if let Ok(id) = add(&mut tasks, ()) {
            before.insert(id, Vec::new());
        }
        if random.below(4) == 0 {
            tasks.wake();
            for (id, _, _) in tasks.list() {
                before.entry(id).or_default();
            }
        }
        let outcome = match random.below(10) {
            0..5 => Break(End::<()>::Finished),
            5 | 6 => Continue(State::Waiting),
            _ => Continue(State::Ready),
        };
        let mut served = None;
        tasks.turn(|id, ()| {
            served = Some(id);
            outcome
        });
        let Some(served) = served else {
            assert!(before.is_empty(), "étape {step}");
            continue;
        };
        before.remove(&served);
        for (id, others) in &mut before {
            assert!(!others.contains(&served), "étape {step}, {id} attend");
            others.push(served);
            longest = longest.max(others.len());
        }
        if outcome == Continue(State::Ready) {
            before.insert(served, Vec::new());
        }
    }
    assert_eq!(longest, CAPACITY - 1, "le pire cas s'est produit");
}

#[test]
fn a_full_table_and_the_last_number_are_refused() {
    let mut tasks = Tasks::<char, 3>::new(id(u32::MAX - 3));
    let first = add(&mut tasks, 'a').expect("une place libre");
    let second = add(&mut tasks, 'b').expect("une place libre");
    add(&mut tasks, 'c').expect("une place libre");
    let listed = |tasks: &Tasks<char, 3>| -> String { tasks.list().map(|task| task.2).collect() };
    for _ in 0..3 {
        assert_eq!(add(&mut tasks, 'd'), Err(NoRoom::Full(3)));
        assert_eq!(listed(&tasks), "abc", "un refus ne change rien");
    }
    assert!(tasks.stop::<()>(first).is_ok());
    assert_eq!(add(&mut tasks, 'd'), Ok(id(u32::MAX)), "dernier numéro");
    assert!(tasks.stop::<()>(second).is_ok());
    for _ in 0..3 {
        assert_eq!(add(&mut tasks, 'e'), Err(NoRoom::NoMoreIds));
        assert_eq!(listed(&tasks), "cd", "un numéro ne sert pas deux fois");
    }
    for old in [first, second] {
        assert_eq!(tasks.stop::<()>(old), Err(Missing::Over(old)));
    }
    let texts = [
        NoRoom::Full(8).to_string(),
        NoRoom::NoMoreIds.to_string(),
        Missing::Over(id(3)).to_string(),
        Missing::Unused(id(12)).to_string(),
    ];
    assert_eq!(
        texts,
        [
            "Déjà 8 tâches en cours.",
            "Tous les numéros de tâche ont servi.",
            "La tâche 3 a déjà fini.",
            "Aucune tâche n'a reçu le numéro 12.",
        ]
    );
}

#[test]
fn borrowed_pages_come_back_after_every_end() {
    const PAGES: u64 = 3;
    let mut random = Random(23);
    // La seconde mémoire manque avant les places.
    for (ranges, most) in [([(10, 7), (40, 90)], 8), ([(10, 7), (40, 10)], 5)] {
        let mut free = FreePages::new();
        for (first, pages) in ranges {
            free.add(first, pages).expect("pages neuves");
        }
        let whole = (free.total(), free.largest());
        let mut tasks = Tasks::<Range<u64>, 8>::new(TaskId::FIRST);
        let (mut created, mut full, mut starved) = (0, 0, 0);
        for _ in 0..5_000 {
            let ended = match random.below(3) {
                0 => {
                    match tasks.vacancy() {
                        Err(_) => full += 1,
                        Ok(vacancy) => match free.take(PAGES) {
                            None => starved += 1,
                            Some(first) => {
                                vacancy.fill(first..first + PAGES);
                                created += 1;
                            }
                        },
                    }
                    None
                }
                1 => {
                    let running = tasks.list().map(|(id, ..)| id).collect::<Vec<_>>();
                    let count = running.len() as u64;
                    let chosen = running.get(random.below(count + 1) as usize);
                    chosen.and_then(|&id| tasks.stop::<()>(id).ok())
                }
                _ => {
                    let over = random.below(4) == 0;
                    tasks.turn(|_, _| match over {
                        true => Break(End::Finished),
                        false => Continue(State::Ready),
                    })
                }
            };
            if let Some(Ended { work, .. }) = ended {
                let returned = free.add(work.start, work.end - work.start);
                assert_eq!(returned, Ok(()), "pages rendues une seule fois");
            }
            let mut lent: Vec<_> = tasks.list().map(|(.., work)| work.clone()).collect();
            lent.sort_by_key(|pages| pages.start);
            assert!(lent.windows(2).all(|pair| pair[0].end <= pair[1].start));
            assert_eq!(free.total() + PAGES * lent.len() as u64, whole.0);
        }
        assert!(created > 1_000, "{created} créations seulement");
        assert_eq!((full > 0, starved > 0), (most == 8, most < 8));
        let running: Vec<TaskId> = tasks.list().map(|(id, ..)| id).collect();
        for id in running {
            let ended = tasks.stop::<()>(id).expect("tâche en cours");
            free.add(ended.work.start, PAGES).expect("pages rendues");
        }
        assert_eq!((free.total(), free.largest()), whole);
        assert_eq!((tasks.list().count(), tasks.ready()), (0, 0));
    }
}

/// Lignes affichées par un programme. Une sortie freinée demande une pause après chacune.
struct Lines {
    lines: Vec<String>,
    slowed: bool,
    printed: bool,
}

impl Lines {
    fn new(slowed: bool) -> Self {
        Lines {
            lines: Vec::new(),
            slowed,
            printed: false,
        }
    }
}

impl Output for Lines {
    type Error = Infallible;

    fn print(&mut self, value: impl Display) -> Result<(), Infallible> {
        self.lines.push(value.to_string());
        self.printed = true;
        Ok(())
    }

    fn is_full(&self) -> bool {
        self.slowed && self.printed
    }
}

struct Job<'f> {
    name: &'static str,
    program: Program<'f>,
    machine: Box<Machine>,
    output: Lines,
}

impl Job<'_> {
    /// Le tour d'une tâche, tel que le noyau le donne.
    fn advance(&mut self, slice: u64) -> ControlFlow<End<String>, State> {
        self.output.printed = false;
        let progress = self.machine.advance(&self.program, &mut self.output, slice);
        match progress {
            Ok(Progress::Paused) if self.output.is_full() => Continue(State::Waiting),
            Ok(Progress::Paused) => Continue(State::Ready),
            Ok(Progress::Finished) => Break(End::Finished),
            Err(stop) => Break(End::Failed(stop.to_string())),
        }
    }
}

/// Tout ce qu'un programme laisse voir : ses lignes, ses étapes, sa fin.
type Seen = (Vec<String>, u64, String);

fn alone(program: &Program, budget: u64) -> Seen {
    let (mut machine, mut output) = (Machine::new(), Lines::new(false));
    let end = match machine.run(program, &mut output, budget) {
        Ok(()) => "fini".to_string(),
        Err(stop @ Stop::Failed { .. }) => stop.to_string(),
        Err(stop) => panic!("{stop}"),
    };
    (output.lines, machine.steps(), end)
}

#[test]
fn programs_take_turns_as_if_each_were_alone() {
    let sum = include_str!("../../examples/somme.nova");
    let sources = [
        ("sans-fin", "while true {}\n"),
        ("jumeau", "while true {}\n"),
        ("somme", sum),
        ("tours", include_str!("../../examples/tours.nova")),
        ("premiers", include_str!("../../examples/premiers.nova")),
        (
            "division",
            "let mut n = 2;\nwhile true {\n    print(6 / n);\n    n = n - 1;\n}\n",
        ),
        (
            "bavard",
            "let mut n = 0;\nwhile true {\n    print(n);\n    n = n + 1;\n}\n",
        ),
    ];
    let files = sources.map(|(name, source)| {
        let program = nova::analyze(source.as_bytes()).unwrap_or_else(|_| panic!("{name}"));
        (name, nova::compile(&program))
    });
    let finite = ["somme", "tours", "premiers", "division"];
    for slice in [1, 7, 999, 1_000, 1_001, 100_000] {
        for slowed in [false, true] {
            let context = format!("tranches de {slice}, sortie freinée : {slowed}");
            let mut tasks = Tasks::<Job, 8>::new(TaskId::FIRST);
            for (name, file) in &files {
                let vacancy = tasks.vacancy().expect("une place par programme");
                vacancy.fill(Job {
                    name,
                    program: Program::load(file).expect("fichier accepté"),
                    machine: Box::new(Machine::new()),
                    output: Lines::new(slowed),
                });
            }
            let mut ended = Vec::new();
            while ended.len() < finite.len() {
                tasks.wake(); // une image commence, pour mille étapes environ de chaque tâche
                for _ in 0..(1_000 / slice).max(1) {
                    for _ in 0..tasks.ready() {
                        ended.extend(tasks.turn(|_, job| job.advance(slice)));
                    }
                }
            }
            let endless: Vec<TaskId> = tasks.list().map(|(id, ..)| id).collect();
            assert_eq!(endless, [id(1), id(2), id(7)], "{context}");
            let steps: Vec<u64> = tasks.list().map(|job| job.2.machine.steps()).collect();
            assert!(
                steps[0].abs_diff(steps[1]) <= slice,
                "{context} : {steps:?}"
            );
            assert!(steps[0] > 100, "{context} : {steps:?}");
            ended.extend(endless.iter().map(|&id| tasks.stop(id).expect("en cours")));
            for Ended { work: job, end, .. } in ended {
                let end = match end {
                    End::Finished => "fini".to_string(),
                    End::Failed(message) => message,
                    End::Stopped => "arrêté".to_string(),
                };
                let budget = match end.as_str() {
                    "arrêté" => job.machine.steps(),
                    _ => u64::MAX,
                };
                let (lines, steps, mut expected) = alone(&job.program, budget);
                if end == "arrêté" {
                    assert!(expected.contains("B301"), "{context}, {}", job.name);
                    expected = end.clone();
                }
                let seen = (job.output.lines, job.machine.steps(), end);
                assert_eq!(seen, (lines, steps, expected), "{context}, {}", job.name);
                if job.name == "somme" {
                    assert_eq!(seen.0, ["50005000"]);
                    assert_eq!(seen.1, 130_010);
                }
            }
        }
    }
}
