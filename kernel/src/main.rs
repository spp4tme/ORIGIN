//! Noyau d'ORIGIN OS. Le plan de démarrage est `docs/DEMARRAGE-OS.md`.

#![no_std]
#![no_main]

mod jobs;
mod machine;
mod process;
mod program;
mod session;
mod terminal;
mod trial;
mod welcome;

use core::fmt::{self, Write};
use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

use machine::{Keyboard, Leave, Memory, Screen, Serial};
use origin_system::{Library, notice};
use process::Installed;

/// Fichier de l'image : lu, absent, ou refusé avec un code du micrologiciel.
pub type File = Result<Option<&'static [u8]>, usize>;

/// Programmes livrés avec l'image, ou le code du micrologiciel qui n'a pas pu les lire.
pub type Programs = Result<&'static Library, usize>;

/// Fichier qui dit au noyau quoi faire. Sans lui, il se vérifie puis s'éteint.
pub const ORDER_PATH: &str = "\\ORIGIN\\BOOT.TXT";

/// Ce dont le noyau dispose, une fois le micrologiciel écarté.
pub struct Boot {
    pub memory: Memory,
    pub screen: Option<Screen>,
    pub keyboard: Option<Keyboard>,
    pub order: File,
    /// Ce qui exécute les programmes, sans les droits du noyau.
    pub runner: Installed,
    /// Programme de la validation automatique.
    pub program: File,
    /// Programmes que l'utilisateur peut lancer.
    pub programs: Programs,
}

/// Première fonction du noyau, une fois le micrologiciel écarté.
fn start(boot: Boot) -> ! {
    let _ = report(&mut Serial::open(), boot);
    machine::leave(Leave::PowerOff)
}

/// Écrit la trace lue par le lanceur. Le retour à la ligne initial la sépare de ce que
/// le micrologiciel a pu écrire avant.
fn report(serial: &mut Serial, mut boot: Boot) -> fmt::Result {
    writeln!(serial, "\nORIGIN noyau {}", env!("CARGO_PKG_VERSION"))?;
    writeln!(serial, "ORIGIN memoire {} Kio", boot.memory.free_kib())?;
    match boot.order {
        Ok(None) => program::report(&mut boot, serial, program::Limit::USUAL)?,
        Ok(Some(order)) => match order.trim_ascii() {
            b"interactif" => session::run(boot, serial)?,
            order => match order.strip_prefix(b"essai ") {
                Some(name) => trial::run(name, boot, serial)?,
                None => writeln!(serial, "ORIGIN ordre inconnu")?,
            },
        },
        Err(status) => writeln!(serial, "ORIGIN ordre illisible {status:#x}")?,
    }
    writeln!(serial, "ORIGIN fin")
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    fail(format_args!("panique {info}"))
}

/// Fin du noyau : la cause de la panne sur le port série, puis l'extinction. En mode
/// interactif, elle reste aussi à l'écran jusqu'à ce qu'une touche redémarre la machine.
/// Une autre panne pendant ce récit éteint la machine sans rien ajouter.
fn fail(cause: fmt::Arguments) -> ! {
    static FAILED: AtomicBool = AtomicBool::new(false);
    if !FAILED.swap(true, Ordering::Relaxed) {
        let _ = writeln!(Serial::open(), "\nORIGIN {cause}");
        if let Some(mut screen) = Screen::after_failure() {
            let advice = "Appuyez sur une touche pour redémarrer.";
            let text = format_args!("ORIGIN OS s'est arrêté.\n{cause}\n{advice}");
            notice::show(&mut screen, text);
            machine::wait_for_any_key();
            machine::leave(Leave::Restart);
        }
    }
    machine::leave(Leave::PowerOff)
}
