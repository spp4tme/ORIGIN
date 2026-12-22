//! Ce que voit l'utilisateur : l'écran, et sa copie sur le port série.

use core::fmt::{Arguments, Result, Write};
use core::mem::replace;

use origin_system::{Column, Console, ERASE_REST};

use crate::machine::{Reserved, Screen, Serial};

static CONSOLE: Reserved<Console> = Reserved::new(Console::new());

/// Texte en couleurs. L'écran et le port série reçoivent les mêmes signes, ordres compris :
/// un témoin peut donc redessiner l'écran d'après la copie.
pub struct Terminal {
    serial: Serial,
    /// Absent, le port série suffit.
    screen: Option<(&'static mut Console, Screen)>,
    /// L'utilisateur tape sur la dernière ligne.
    pub typing: bool,
}

impl Terminal {
    /// Prend l'écran et le vide. Un seul terminal par démarrage.
    pub fn open(screen: Option<Screen>) -> Self {
        let screen = screen.map(|mut screen| {
            let console = CONSOLE.take().expect("terminal déjà ouvert");
            console.open(&mut screen);
            (console, screen)
        });
        Terminal {
            serial: Serial::open(),
            screen,
            typing: false,
        }
    }

    /// Signes d'une ligne de l'écran, s'il y en a un.
    pub fn columns(&self) -> Option<usize> {
        self.screen.as_ref().map(|(console, _)| console.size().0)
    }

    /// Écrit une ligne entière. Celle que tape l'utilisateur lui laisse la place, et `typing`
    /// devient faux : il faudra la récrire.
    pub fn insert(&mut self, line: Arguments) -> Result {
        if replace(&mut self.typing, false) {
            write!(self, "{}{ERASE_REST}", Column(0))?;
        }
        writeln!(self, "{line}")
    }

    /// Montre à l'écran ce qui a été écrit, avec le curseur s'il est demandé.
    pub fn refresh(&mut self, cursor: bool) {
        if let Some((console, screen)) = &mut self.screen {
            console.show_cursor(cursor);
            console.refresh(screen);
        }
    }
}

impl Write for Terminal {
    fn write_str(&mut self, text: &str) -> Result {
        if let Some((console, _)) = &mut self.screen {
            console.write_str(text)?;
        }
        self.serial.write_str(text)
    }
}
