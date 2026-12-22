//! Noyau d'ORIGIN OS. Le plan de démarrage est `docs/DEMARRAGE-OS.md`.

#![no_std]
#![no_main]

mod fault;
mod machine;
mod program;
mod terminal;
mod trial;
mod welcome;

use core::fmt::{self, Write};
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

use machine::{Keyboard, Memory, Screen, Serial};

/// Fichier de l'image : lu, absent, ou refusé avec un code du micrologiciel.
pub type File = Result<Option<&'static [u8]>, usize>;

/// Fichier qui dit au noyau quoi faire. Sans lui, il se vérifie puis s'éteint.
pub const ORDER_PATH: &str = "\\ORIGIN\\BOOT.TXT";

/// Ce dont le noyau dispose, une fois le micrologiciel écarté.
pub struct Boot {
    pub memory: Memory,
    pub screen: Option<Screen>,
    pub keyboard: Option<Keyboard>,
    pub order: File,
    /// Programme NOVA livré avec l'image.
    pub program: File,
}

/// Première fonction du noyau, une fois le micrologiciel écarté.
fn start(boot: Boot) -> ! {
    let _ = report(&mut Serial::open(), boot);
    machine::shut_down()
}

/// Écrit la trace lue par le lanceur. Le retour à la ligne initial la sépare de ce que
/// le micrologiciel a pu écrire avant.
fn report(serial: &mut Serial, boot: Boot) -> fmt::Result {
    writeln!(serial, "\nORIGIN noyau {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(serial, "ORIGIN memoire {} Kio", boot.memory.free_kib())?;
    match boot.order {
        Ok(None) => program::report(boot.program, serial, program::Limit::Steps)?,
        Ok(Some(order)) => match order.trim_ascii().strip_prefix(b"essai ") {
            Some(name) => trial::run(name, boot, serial)?,
            None => writeln!(serial, "ORIGIN ordre inconnu")?,
        },
        Err(status) => writeln!(serial, "ORIGIN ordre illisible {status:#x}")?,
    }
    writeln!(serial, "ORIGIN fin")
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    fail(format_args!("panique {info}"))
}

/// Dernière ligne du noyau : la cause de la panne, puis l'extinction. Une autre panne
/// pendant ce récit éteint la machine sans rien ajouter.
fn fail(cause: fmt::Arguments) -> ! {
    static FAILED: AtomicBool = AtomicBool::new(false);
    if !FAILED.swap(true, Ordering::Relaxed) {
        let _ = writeln!(Serial::open(), "\nORIGIN {cause}");
    }
    machine::shut_down()
}
