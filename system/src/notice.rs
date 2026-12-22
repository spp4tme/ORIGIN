//! Dernier message du noyau, par-dessus l'écran, quand il ne peut plus continuer. Il ne
//! dépend de rien d'autre : la grille du terminal a pu être interrompue en plein travail.

use core::fmt::{self, Write};

use crate::font::{self, GLYPH_HEIGHT, GLYPH_WIDTH};
use crate::surface::{Color, Surface};

const PAPER: Color = Color(0x7A_1F2B);
const INK: Color = Color(0xFF_FFFF);
const MARGIN: usize = 10;

/// Écrit un texte dans un bandeau, en haut de l'écran.
pub fn show(surface: &mut impl Surface, text: fmt::Arguments) {
    let mut notice = Notice {
        surface,
        x: MARGIN,
        y: 0,
    };
    notice.extend(MARGIN);
    notice.y = MARGIN;
    notice.extend(GLYPH_HEIGHT);
    let _ = notice.write_fmt(text); // ce texte ne refuse rien
    notice.y += GLYPH_HEIGHT;
    notice.extend(MARGIN);
}

/// Bandeau en cours d'écriture.
struct Notice<'a, S> {
    surface: &'a mut S,
    /// Coin du prochain signe.
    x: usize,
    y: usize,
}

impl<S: Surface> Notice<'_, S> {
    /// Peint le fond d'une bande de cette hauteur.
    fn extend(&mut self, height: usize) {
        let (width, _) = self.surface.size();
        self.surface.fill(0, self.y, width, height, PAPER);
    }
}

impl<S: Surface> Write for Notice<'_, S> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let (width, _) = self.surface.size();
        for sign in text.chars() {
            if sign == '\n' || self.x + GLYPH_WIDTH + MARGIN > width {
                self.x = MARGIN;
                self.y += GLYPH_HEIGHT;
                self.extend(GLYPH_HEIGHT);
            }
            if sign != '\n' {
                font::paint(self.surface, (self.x, self.y), sign, PAPER, INK);
                self.x += GLYPH_WIDTH;
            }
        }
        Ok(())
    }
}
