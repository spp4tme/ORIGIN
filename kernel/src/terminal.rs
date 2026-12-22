//! Ce que voit l'utilisateur : l'écran, et sa copie sur le port série.

use core::fmt::{Result, Write};

use origin_system::{Console, Ink};

use crate::machine::{Reserved, Screen, Serial};

static CONSOLE: Reserved<Console> = Reserved::new(Console::new());

/// Texte en couleurs. La copie les transmet avec les codes des terminaux courants, ce qui
/// permet à un témoin de redessiner l'écran.
pub struct Terminal {
    serial: Serial,
    /// Absent, le port série suffit.
    screen: Option<(&'static mut Console, Screen)>,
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
        }
    }

    /// Encre des prochains signes.
    pub fn set_ink(&mut self, ink: Ink) -> Result {
        if let Some((console, _)) = &mut self.screen {
            console.set_ink(ink);
        }
        let code = match ink {
            Ink::Text => 0,
            Ink::Quiet => 90,
            Ink::Accent => 96,
            Ink::Error => 91,
        };
        write!(self.serial, "\x1b[{code}m")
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
