//! Essais demandés par l'image, avec la ligne `essai <nom>` dans `ORIGIN\BOOT.TXT`.

use core::fmt::{Result, Write};

use crate::File;
use crate::machine::{Serial, clock, provoke};
use crate::program;

/// Fait l'essai `name`. Une panne volontaire ne revient pas ici.
pub fn run(name: &[u8], program: File, serial: &mut Serial) -> Result {
    match name {
        b"panique" => panic!("panique demandée par l'essai"),
        b"instruction" => provoke::invalid_instruction(),
        b"division" => provoke::division_by_zero(),
        b"page" => provoke::absent_page(),
        b"pile" => provoke::lost_stack(),
        b"horloge" => return measure_clock(serial),
        b"temps" => return program::report(program, serial, program::Limit::Seconds(2)),
        _ => return writeln!(serial, "ORIGIN essai inconnu"),
    }
    writeln!(serial, "ORIGIN essai sans effet")
}

fn measure_clock(serial: &mut Serial) -> Result {
    let kept = provoke::unexpected_interrupt();
    let effect = if kept { "sans effet" } else { "NUISIBLE" };
    writeln!(serial, "ORIGIN interruption imprevue {effect}")?;
    let ticks = clock::ticks_in_a_calendar_second();
    writeln!(serial, "ORIGIN horloge {ticks} tops par seconde")
}
