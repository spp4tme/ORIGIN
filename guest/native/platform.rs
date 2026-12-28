//! Contacts d'un programme natif avec le banc : sa demande et sa réponse sont en mémoire.

use std::cell::RefCell;
use std::io;

use crate::{allocations, machine};

const TICKS_PER_NANOSECOND: u64 = 2;
/// Réservés d'avance pour la sortie d'un programme.
const OUTPUT_BYTES: usize = 16 << 20;

#[derive(Default)]
struct State {
    /// Demandes encore à lire. Chaque nombre a 8 octets, chaque suite d'octets suit sa longueur.
    requests: Option<&'static [u8]>,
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
}

impl State {
    fn take(&mut self, length: usize) -> &'static [u8] {
        let (taken, rest) = self.requests.unwrap_or_default().split_at(length);
        self.requests = Some(rest);
        taken
    }

    fn number(&mut self) -> usize {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8));
        u64::from_le_bytes(bytes) as usize
    }

    fn bytes(&mut self) -> &'static [u8] {
        let length = self.number();
        self.take(length)
    }
}

/// Lit la demande suivante et rend le rang de son programme.
pub fn begin() -> Option<usize> {
    STATE.with_borrow_mut(|state| {
        if state.requests.is_none() {
            state.requests = Some(machine::requests());
            state.left = state.number();
        }
        state.left = state.left.checked_sub(1)?;
        let rank = state.number();
        let count = state.number();
        let arguments = (0..count).map(|_| String::from_utf8_lossy(state.bytes()).into_owned());
        state.arguments = arguments.collect();
        state.input = state.bytes();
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
        let counted = format!("{count} {total} {peak}");
        let mut answer = Vec::new();
        for number in [u64::from(code), ticks] {
            answer.extend_from_slice(&number.to_le_bytes());
        }
        let mut push = |part: &[u8]| {
            answer.extend_from_slice(&(part.len() as u64).to_le_bytes());
            answer.extend_from_slice(part);
        };
        push(&state.output);
        push(&state.error);
        answer.extend_from_slice(&1_u64.to_le_bytes()); // un seul « fichier », les comptes
        for part in ["allocations", &counted] {
            answer.extend_from_slice(&(part.len() as u64).to_le_bytes());
            answer.extend_from_slice(part.as_bytes());
        }
        machine::send(&answer);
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
    STATE.with_borrow_mut(|state| state.output.extend_from_slice(bytes));
    Ok(())
}

pub fn write_error(bytes: &[u8]) -> io::Result<()> {
    STATE.with_borrow_mut(|state| state.error.extend_from_slice(bytes));
    Ok(())
}

pub fn arguments() -> Vec<String> {
    STATE.with_borrow(|state| state.arguments.clone())
}

pub fn nanoseconds() -> i64 {
    let start = STATE.with_borrow(|state| state.start);
    ((machine::ticks() - start) / TICKS_PER_NANOSECOND) as i64
}

/// Rien ne peut quitter un programme sans fermer la machine : la suite des demandes part d'ici.
pub fn exit(code: u8) -> ! {
    answer(code);
    crate::follow()
}
