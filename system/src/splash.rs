//! Écran de démarrage : le logo, le nom du système et deux lignes de texte.
//!
//! Un point lumineux fait le tour du logo et trace l'anneau derrière lui.

use core::fmt::{self, Write};

use crate::console::Ink;
use crate::font::{GLYPH_HEIGHT, GLYPH_WIDTH, glyph};
use crate::surface::{BACKGROUND, Color, Surface};

/// Pas dans un tour complet du point lumineux.
pub const TURN: usize = 256;

const DOT: Color = Color(0xFF_F0CF);

const SIDE: usize = 224;
const GLOW_RADIUS: usize = 30;
const GLOW_SIDE: usize = 2 * GLOW_RADIUS + 1;
const NAME_WIDTH: usize = 300;
const NAME_HEIGHT: usize = 44;

// Champs du fichier, dans l'ordre où `outils/dessin.py` les écrit.

/// Part de chaque point du logo couverte par l'anneau, sur 255.
const RING: usize = 0;
/// Pas auquel le point lumineux passe devant chaque point du logo.
const ORDER: usize = RING + SIDE * SIDE;
/// Point lumineux et son halo.
const GLOW: usize = ORDER + SIDE * SIDE;
/// Colonne et ligne du point lumineux à chaque pas.
const PATH: usize = GLOW + GLOW_SIDE * GLOW_SIDE;
/// Rouge, vert et bleu de l'anneau à chaque pas.
const COLORS: usize = PATH + 2 * (TURN + 1);
const NAME: usize = COLORS + 3 * TURN;
const END: usize = NAME + NAME_WIDTH * NAME_HEIGHT;

static FILE: &[u8; END] = include_bytes!("../assets/logo.bin");

/// Hauteurs, à partir du haut du logo.
const NAME_TOP: usize = SIDE + 20;
const LINES_TOP: usize = NAME_TOP + NAME_HEIGHT + 30;
const LINE_STEP: usize = GLYPH_HEIGHT + 14;
const HEIGHT: usize = LINES_TOP + LINE_STEP + GLYPH_HEIGHT;

const COLUMNS: usize = 64;
const LINE_WIDTH: usize = COLUMNS * GLYPH_WIDTH;

/// Vide l'écran et y écrit le nom du système.
pub fn open(surface: &mut impl Surface) {
    let (width, height) = surface.size();
    surface.fill(0, 0, width, height, BACKGROUND);
    let (left, top) = corner(surface, NAME_WIDTH);
    for y in 0..NAME_HEIGHT {
        let colors: [Color; NAME_WIDTH] = core::array::from_fn(|x| {
            BACKGROUND.covered_by(Ink::Text.color(), FILE[NAME + y * NAME_WIDTH + x])
        });
        surface.paint(left, top + NAME_TOP + y, &colors);
    }
}

/// Peint le logo quand le point lumineux a fait `step` pas sur `TURN`.
pub fn draw(surface: &mut impl Surface, step: usize) {
    let step = step.min(TURN);
    let dot = PATH + 2 * step;
    let (dot_x, dot_y) = (usize::from(FILE[dot]), usize::from(FILE[dot + 1]));
    let (left, top) = corner(surface, SIDE);
    for y in 0..SIDE {
        let mut colors = [BACKGROUND; SIDE];
        for (x, color) in colors.iter_mut().enumerate() {
            let place = y * SIDE + x;
            let order = usize::from(FILE[ORDER + place]);
            if order < step {
                let hue = &FILE[COLORS + 3 * order..][..3];
                let hue = Color(u32::from_be_bytes([0, hue[0], hue[1], hue[2]]));
                *color = color.covered_by(hue, FILE[RING + place]);
            }
            let glow_x = (x + GLOW_RADIUS).wrapping_sub(dot_x);
            let glow_y = (y + GLOW_RADIUS).wrapping_sub(dot_y);
            if glow_x < GLOW_SIDE && glow_y < GLOW_SIDE {
                *color = color.covered_by(DOT, FILE[GLOW + glow_y * GLOW_SIDE + glow_x]);
            }
        }
        surface.paint(left, top + y, &colors);
    }
}

/// Écrit au centre d'une des deux lignes sous le nom, à la place de son ancien texte.
pub fn write(surface: &mut impl Surface, line: usize, ink: Ink, text: fmt::Arguments) {
    let mut signs = Signs {
        signs: [' '; COLUMNS],
        count: 0,
    };
    let _ = signs.write_fmt(text); // ce texte ne refuse rien
    let signs = &signs.signs[..signs.count];
    let margin = (LINE_WIDTH - signs.len() * GLYPH_WIDTH) / 2;
    let (left, top) = corner(surface, LINE_WIDTH);
    for y in 0..GLYPH_HEIGHT {
        let mut colors = [BACKGROUND; LINE_WIDTH];
        for (cell, &sign) in colors[margin..].chunks_exact_mut(GLYPH_WIDTH).zip(signs) {
            for (color, &part) in cell.iter_mut().zip(&glyph(sign)[y * GLYPH_WIDTH..]) {
                *color = color.covered_by(ink.color(), part);
            }
        }
        surface.paint(left, top + LINES_TOP + line * LINE_STEP + y, &colors);
    }
}

/// Coin d'un bloc de cette largeur, l'ensemble étant au milieu de l'écran.
fn corner(surface: &impl Surface, width: usize) -> (usize, usize) {
    let (screen_width, screen_height) = surface.size();
    (
        screen_width.saturating_sub(width) / 2,
        screen_height.saturating_sub(HEIGHT) / 2,
    )
}

/// Texte d'une ligne. Ce qui dépasse est perdu.
struct Signs {
    signs: [char; COLUMNS],
    count: usize,
}

impl Write for Signs {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for (place, sign) in self.signs[self.count..].iter_mut().zip(text.chars()) {
            *place = sign;
            self.count += 1;
        }
        Ok(())
    }
}
