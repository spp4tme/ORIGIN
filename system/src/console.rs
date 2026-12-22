//! Texte à l'écran : une grille de signes, repeinte seulement là où elle change.

use core::fmt;
use core::mem::swap;

use crate::font::{GLYPH_HEIGHT, GLYPH_WIDTH, glyph};
use crate::surface::{BACKGROUND, Color, Surface};

/// Assez pour un écran de 2560 x 1440. Sur un plus grand, la grille reste au centre.
const MAX_COLUMNS: usize = 256;
const MAX_ROWS: usize = 72;
/// Bord laissé vide autour de la grille, en points.
const MARGIN: usize = 10;

/// Couleur d'un texte, d'après son rôle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Text,
    Quiet,
    Accent,
    Error,
}

impl Ink {
    pub fn color(self) -> Color {
        Color(match self {
            Ink::Text => 0xD8_DEE9,
            Ink::Quiet => 0x7D_899C,
            Ink::Accent => 0x5F_D3E6,
            Ink::Error => 0xFF_7D78,
        })
    }
}

/// Case de la grille.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    sign: char,
    ink: Ink,
    /// Case du curseur : l'encre sert de fond.
    reversed: bool,
}

impl Cell {
    const EMPTY: Cell = Cell {
        sign: '\0',
        ink: Ink::Text,
        reversed: false,
    };
}

type Cells = [Cell; MAX_COLUMNS * MAX_ROWS];

/// Grille de texte. Écrire ne peint rien : `refresh` met l'écran à jour.
pub struct Console {
    columns: usize,
    rows: usize,
    wanted: Cells,
    shown: Cells,
    /// Place du prochain signe. La colonne peut valoir `columns` : le passage à la ligne
    /// attend le signe suivant.
    column: usize,
    row: usize,
    ink: Ink,
    cursor: bool,
}

impl Console {
    /// Grille sans aucune case. `open` lui donne sa taille.
    pub const fn new() -> Self {
        Console {
            columns: 0,
            rows: 0,
            wanted: [Cell::EMPTY; MAX_COLUMNS * MAX_ROWS],
            shown: [Cell::EMPTY; MAX_COLUMNS * MAX_ROWS],
            column: 0,
            row: 0,
            ink: Ink::Text,
            cursor: false,
        }
    }

    /// Prend tout l'écran, qu'elle vide.
    pub fn open(&mut self, surface: &mut impl Surface) {
        let (width, height) = surface.size();
        self.columns = (width.saturating_sub(2 * MARGIN) / GLYPH_WIDTH).min(MAX_COLUMNS);
        self.rows = (height.saturating_sub(2 * MARGIN) / GLYPH_HEIGHT).min(MAX_ROWS);
        surface.fill(0, 0, width, height, BACKGROUND);
        self.shown.fill(Cell::EMPTY);
        self.clear();
    }

    /// Nombre de colonnes, puis de lignes.
    pub fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    pub fn clear(&mut self) {
        self.wanted.fill(Cell::EMPTY);
        (self.column, self.row) = (0, 0);
    }

    /// Encre des prochains signes.
    pub fn set_ink(&mut self, ink: Ink) {
        self.ink = ink;
    }

    /// Montre ou cache le curseur, à la place du prochain signe.
    pub fn show_cursor(&mut self, visible: bool) {
        self.cursor = visible;
    }

    pub fn put(&mut self, sign: char) {
        if self.columns == 0 || self.rows == 0 {
            return;
        }
        if sign == '\n' {
            return self.next_line();
        }
        if self.column == self.columns {
            self.next_line();
        }
        self.wanted[self.row * self.columns + self.column] = Cell {
            sign,
            ink: self.ink,
            reversed: false,
        };
        self.column += 1;
    }

    fn next_line(&mut self) {
        self.column = 0;
        if self.row + 1 < self.rows {
            self.row += 1;
            return;
        }
        let end = self.columns * self.rows;
        self.wanted.copy_within(self.columns..end, 0);
        self.wanted[end - self.columns..end].fill(Cell::EMPTY);
    }

    /// Repeint les cases qui ont changé depuis la dernière fois.
    pub fn refresh(&mut self, surface: &mut impl Surface) {
        let (width, height) = surface.size();
        let left = width.saturating_sub(self.columns * GLYPH_WIDTH) / 2;
        let top = height.saturating_sub(self.rows * GLYPH_HEIGHT) / 2;
        let cursor = self.row * self.columns + self.column.min(self.columns.saturating_sub(1));
        for place in 0..self.columns * self.rows {
            let cell = Cell {
                reversed: self.cursor && place == cursor,
                ..self.wanted[place]
            };
            if self.shown[place] != cell {
                self.shown[place] = cell;
                let (column, row) = (place % self.columns, place / self.columns);
                paint(
                    surface,
                    left + column * GLYPH_WIDTH,
                    top + row * GLYPH_HEIGHT,
                    cell,
                );
            }
        }
    }
}

fn paint(surface: &mut impl Surface, x: usize, y: usize, cell: Cell) {
    let (mut paper, mut ink) = (BACKGROUND, cell.ink.color());
    if cell.reversed {
        swap(&mut paper, &mut ink);
    }
    for (y, parts) in (y..).zip(glyph(cell.sign).chunks_exact(GLYPH_WIDTH)) {
        let mut colors = [paper; GLYPH_WIDTH];
        for (color, &part) in colors.iter_mut().zip(parts) {
            *color = paper.covered_by(ink, part);
        }
        surface.paint(x, y, &colors);
    }
}

impl fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        text.chars().for_each(|sign| self.put(sign));
        Ok(())
    }
}

impl Default for Console {
    fn default() -> Self {
        Console::new()
    }
}
