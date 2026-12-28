//! Contacts d'un programme natif avec le banc : sa demande et sa réponse sont en mémoire.

use std::cell::RefCell;
use std::io;

use crate::memory::Memory;
use crate::request::{self, Requests};
use crate::{allocations, live, machine};

const TICKS_PER_NANOSECOND: u64 = 2;
/// Réservés d'avance pour la sortie d'un programme.
const OUTPUT_BYTES: usize = 16 << 20;

#[derive(Default)]
struct State {
    /// Demandes encore à lire.
    requests: Option<Requests>,
    left: usize,
    arguments: Vec<String>,
    input: &'static [u8],
    output: Vec<u8>,
    error: Vec<u8>,
    start: u64,
    /// Octets déjà occupés avant ce programme.
    occupied: usize,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    static MEMORY: RefCell<Memory> = RefCell::default();
}

/// Donne accès aux fichiers, aux dossiers et aux connexions.
pub fn with_services<T>(work: impl FnOnce(&mut Memory) -> T) -> T {
    MEMORY.with_borrow_mut(work)
}

/// Lit la demande suivante et rend le rang de son programme.
pub fn begin() -> Option<usize> {
    STATE.with_borrow_mut(|state| {
        if state.requests.is_none() {
            let mut requests = Requests(machine::requests());
            state.left = requests.number();
            state.requests = Some(requests);
        }
        state.left = state.left.checked_sub(1)?;
        let requests = state.requests.as_mut()?;
        let (rank, request) = (requests.number(), requests.request());
        state.arguments = request.arguments;
        state.input = request.input;
        MEMORY.set(Memory::new(request.files));
        // Ce que le banc garde pour lui ne doit pas compter parmi les demandes du programme.
        state.output = Vec::with_capacity(OUTPUT_BYTES);
        state.error = Vec::with_capacity(1 << 16);
        state.occupied = allocations::start();
        state.start = machine::ticks();
        Some(rank)
    })
}

pub fn answer(code: u8) {
    STATE.with_borrow_mut(|state| {
        let ticks = machine::ticks() - state.start;
        let [count, total, peak] = allocations::read(state.occupied);
        let mut files = with_services(|memory| memory.changes());
        let counted = format!("{count} {total} {peak}").into_bytes();
        files.push(("allocations".to_string(), counted));
        let parts = [&state.output[..], &state.error];
        let answer = request::answer(code, ticks, parts, &files);
        match is_interactive() {
            true => live::end(&answer),
            false => machine::send(&answer),
        }
    });
}

pub fn run(work: fn()) {
    work();
}

pub fn read_input(buffer: &mut [u8]) -> io::Result<usize> {
    STATE.with_borrow_mut(|state| {
        let count = state.input.len().min(buffer.len());
        let (read, rest) = state.input.split_at(count);
        buffer[..count].copy_from_slice(read);
        state.input = rest;
        Ok(count)
    })
}

pub fn write_output(bytes: &[u8]) -> io::Result<()> {
    if is_interactive() {
        live::send(live::OUTPUT, 0, bytes);
        return Ok(());
    }
    STATE.with_borrow_mut(|state| state.output.extend_from_slice(bytes));
    Ok(())
}

pub fn write_error(bytes: &[u8]) -> io::Result<()> {
    if is_interactive() {
        live::send(live::ERROR, 0, bytes);
        return Ok(());
    }
    STATE.with_borrow_mut(|state| state.error.extend_from_slice(bytes));
    Ok(())
}

/// Vrai si le programme est relié à ce PC : ce qu'il écrit se montre alors sans attendre.
pub fn is_interactive() -> bool {
    with_services(|memory| memory.live.is_some())
}

pub fn arguments() -> Vec<String> {
    STATE.with_borrow(|state| state.arguments.clone())
}

pub fn nanoseconds() -> i64 {
    if let Some(now) = with_services(|memory| memory.live.as_ref().map(live::Live::nanoseconds)) {
        return now;
    }
    let start = STATE.with_borrow(|state| state.start);
    let waited = with_services(|memory| memory.waited) * 1_000_000;
    ((machine::ticks() - start) / TICKS_PER_NANOSECOND) as i64 + waited
}

/// Rien ne peut quitter un programme sans fermer la machine : la suite des demandes part d'ici.
pub fn exit(code: u8) -> ! {
    answer(code);
    crate::follow()
}
