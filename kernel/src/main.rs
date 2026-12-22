//! Noyau d'ORIGIN OS. Le plan de démarrage est `docs/DEMARRAGE-OS.md`.

#![no_std]
#![no_main]

mod machine;
mod memory;

use core::fmt::Write;
use core::panic::PanicInfo;

use machine::Serial;
use memory::MemoryMap;

/// Première fonction du noyau, une fois le micrologiciel écarté.
///
/// Les lignes `ORIGIN` sont lues par le lanceur. Le retour à la ligne initial les
/// sépare de ce que le micrologiciel a pu écrire avant.
fn start(memory: MemoryMap) -> ! {
    let mut serial = Serial::open();
    let _ = writeln!(serial, "\nORIGIN noyau {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(serial, "ORIGIN memoire {} Kio", memory.free_kib());
    if cfg!(feature = "panic-test") {
        panic!("panique demandée par l'essai");
    }
    let _ = writeln!(serial, "ORIGIN fin");
    machine::shut_down()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(Serial::open(), "\nORIGIN panique {info}");
    machine::shut_down()
}
