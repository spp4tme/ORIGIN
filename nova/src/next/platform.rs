//! Contacts d'un programme natif avec le système. `nova build` joint ce fichier au programme
//! produit. Le banc invité en a un autre, pour une machine sans système.

use std::io::{self, Read, Write};
use std::process;
use std::sync::OnceLock;
use std::thread;
use std::time::Instant;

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
