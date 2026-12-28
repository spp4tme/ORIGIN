//! Contacts d'un programme natif avec le système. `nova build` joint ce fichier au programme
//! produit. Le banc invité en a un autre, pour une machine sans système.

use std::cell::RefCell;
use std::io::{self, IsTerminal, Read, Write};
use std::process;
use std::sync::OnceLock;
use std::thread;
use std::time::Instant;

use super::host::Computer;

thread_local! {
    static COMPUTER: RefCell<Computer> = RefCell::default();
}

/// Donne accès aux fichiers, aux dossiers et aux connexions.
pub fn with_services<T>(work: impl FnOnce(&mut Computer) -> T) -> T {
    COMPUTER.with_borrow_mut(work)
}

/// Assez pour les règles récursives les plus profondes. Cette mémoire est réservée, pas
/// occupée.
const STACK_BYTES: usize = 256 << 20;

static START: OnceLock<Instant> = OnceLock::new();

/// Exécute le programme avec une grande pile.
pub fn run(work: fn()) {
    let _ = START.set(Instant::now());
    let worker = thread::Builder::new().stack_size(STACK_BYTES).spawn(work);
    match worker {
        Ok(worker) => {
            if worker.join().is_err() {
                process::exit(70);
            }
        }
        Err(_) => work(),
    }
}

pub fn read_input(buffer: &mut [u8]) -> io::Result<usize> {
    io::stdin().lock().read(buffer)
}

pub fn write_output(bytes: &[u8]) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(bytes)?;
    output.flush()
}

pub fn write_error(bytes: &[u8]) -> io::Result<()> {
    io::stderr().write_all(bytes)
}

/// Vrai si quelqu'un lit la sortie à mesure.
pub fn is_interactive() -> bool {
    io::stdout().is_terminal()
}

pub fn arguments() -> Vec<String> {
    let arguments = std::env::args_os().skip(1);
    arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

pub fn nanoseconds() -> i64 {
    let elapsed = START.get().map(|start| start.elapsed().as_nanos());
    i64::try_from(elapsed.unwrap_or_default()).unwrap_or(i64::MAX)
}

pub fn exit(code: u8) -> ! {
    process::exit(i32::from(code))
}
