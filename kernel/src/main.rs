//! Noyau d'ORIGIN OS. Le plan de démarrage est `docs/DEMARRAGE-OS.md`.

#![no_std]
#![no_main]

mod machine;
mod memory;
mod program;

use core::fmt::{self, Write};
use core::panic::PanicInfo;

use machine::Serial;
use memory::MemoryMap;

/// Première fonction du noyau, une fois le micrologiciel écarté. `program` est le
/// programme livré avec l'image, ou le code d'erreur de sa lecture.
fn start(memory: MemoryMap, program: Result<Option<&[u8]>, usize>) -> ! {
    let _ = report(&mut Serial::open(), memory, program);
    machine::shut_down()
}

/// Écrit la trace lue par le lanceur. Le retour à la ligne initial la sépare de ce que
/// le micrologiciel a pu écrire avant.
fn report(
    serial: &mut Serial,
    memory: MemoryMap,
    program: Result<Option<&[u8]>, usize>,
) -> fmt::Result {
    writeln!(serial, "\nORIGIN noyau {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(serial, "ORIGIN memoire {} Kio", memory.free_kib())?;
    if cfg!(feature = "panic-test") {
        panic!("panique demandée par l'essai");
    }
    match program {
        Ok(Some(file)) => program::run(file, serial)?,
        Ok(None) => writeln!(serial, "ORIGIN programme absent")?,
        Err(status) => writeln!(serial, "ORIGIN programme illisible {status:#x}")?,
    }
    writeln!(serial, "ORIGIN fin")
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(Serial::open(), "\nORIGIN panique {info}");
    machine::shut_down()
}
