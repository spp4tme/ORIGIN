//! Exécuteur d'ORIGIN OS. Il contrôle un fichier NOVA, puis l'exécute.
//!
//! Il tourne sans les droits du noyau. Tout ce qui doit sortir de sa mémoire est une demande :
//! le contrat est `docs/SEPARATION.md`.

#![no_std]

pub mod kernel;

use core::convert::Infallible;
use core::fmt::{self, Display, Write};
use core::panic::PanicInfo;

use kernel::ask;
use nova_vm::{Machine, Output, Program, Progress};
use origin_system::service::{MAX_TEXT_BYTES, Service};

/// Étapes entre deux moments où le programme rend la main. Quelques millisecondes sous QEMU.
const SLICE: u64 = 10_000;

/// Exécute un fichier en `budget` étapes au plus, puis finit.
pub fn run(file: &[u8], budget: u64) -> ! {
    let program = match Program::load(file) {
        Ok(program) => program,
        Err(refusal) => end(Service::Refuse, 0, refusal),
    };
    let mut machine = Machine::new();
    let mut line = Line::EMPTY;
    loop {
        let slice = SLICE.min(budget - machine.steps());
        let progress = machine.advance(&program, &mut line, slice);
        let steps = machine.steps();
        match progress {
            Ok(Progress::Blocked) => {
                demand(Service::Print, steps, &line);
                line = Line::EMPTY;
            }
            Ok(Progress::Paused) if steps == budget => end(
                Service::Fail,
                steps,
                machine.exhausted::<Infallible>(budget),
            ),
            Ok(Progress::Paused) => demand(Service::Yield, steps, &line),
            Ok(Progress::Finished) => end(Service::Finish, steps, ""),
            Err(stop) => end(Service::Fail, steps, stop),
        }
    }
}

/// Fait une demande que le noyau ne peut pas refuser. Un refus serait un défaut d'ici.
pub fn demand(service: Service, steps: u64, text: &Line) {
    let answer = text.send(service, steps);
    assert!(answer == 0, "demande refusée, motif {answer}");
}

/// Dernière demande. Le noyau n'y répond pas.
pub fn end(service: Service, steps: u64, reason: impl Display) -> ! {
    let mut line = Line::EMPTY;
    let _ = write!(line, "{reason}");
    line.send(service, steps);
    // Refusée malgré tout, elle est refaite sans texte, donc sans rien à lui reprocher.
    loop {
        Line::EMPTY.send(Service::Fail, steps);
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    end(
        Service::Fail,
        0,
        format_args!("défaut de l'exécuteur, {info}"),
    )
}

/// Une ligne à afficher. Ce qui dépasse est coupé, un signe de commande devient une espace.
pub struct Line {
    bytes: [u8; MAX_TEXT_BYTES],
    length: usize,
    /// Vrai si une valeur attend d'être affichée. Un texte vide en est une.
    is_ready: bool,
}

impl Line {
    pub const EMPTY: Line = Line {
        bytes: [0; MAX_TEXT_BYTES],
        length: 0,
        is_ready: false,
    };

    fn send(&self, service: Service, steps: u64) -> u64 {
        let address = self.bytes.as_ptr() as u64;
        ask(service as u64, steps, address, self.length as u64)
    }
}

impl Write for Line {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for sign in text.chars() {
            let sign = if sign.is_control() { ' ' } else { sign };
            let mut bytes = [0; 4];
            let bytes = sign.encode_utf8(&mut bytes).as_bytes();
            let end = self.length + bytes.len();
            let place = self.bytes.get_mut(self.length..end).ok_or(fmt::Error)?;
            place.copy_from_slice(bytes);
            self.length = end;
        }
        Ok(())
    }
}

/// La machine s'arrête après chaque valeur : à l'exécuteur de la faire afficher.
impl Output for Line {
    type Error = Infallible;

    fn print(&mut self, value: impl Display) -> Result<(), Infallible> {
        let _ = write!(self, "{value}");
        self.is_ready = true;
        Ok(())
    }

    fn is_full(&self) -> bool {
        self.is_ready
    }
}
