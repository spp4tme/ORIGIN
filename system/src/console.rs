//! Texte à l'écran : une grille de signes, repeinte seulement là où elle change.
//!
//! La grille obéit à quelques ordres des terminaux courants, écrits dans le texte. Le même
//! texte, envoyé ailleurs, y montre donc la même chose.

use core::fmt;
use core::mem::swap;

use crate::font::{self, GLYPH_HEIGHT, GLYPH_WIDTH};
use crate::surface::{BACKGROUND, Color, Surface};

/// Assez pour un écran de 2560 x 1440. Sur un plus grand, la grille reste au centre.
const MAX_COLUMNS: usize = 256;
const MAX_ROWS: usize = 72;
/// Bord laissé vide autour de la grille, en points.
const MARGIN: usize = 10;

/// Vide l'écran et revient à son début.
pub const CLEAR: &str = "\x1b[2J\x1b[H";

/// Efface la fin de la ligne, à partir du prochain signe.
pub const ERASE_REST: &str = "\x1b[K";

/// Place le prochain signe dans cette colonne de la ligne. La première est la colonne zéro.
pub struct Column(pub usize);

impl fmt::Display for Column {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "\x1b[{}G", self.0 + 1)
    }
}

/// Couleur d'un texte, d'après son rôle. Écrite dans un texte, elle en teinte la suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Text,
    Quiet,
    Accent,
    Error,
}

impl Ink {
    const ALL: [Ink; 4] = [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Error];

    /// Numéro de cette couleur pour un terminal.
    fn code(self) -> usize {
        match self {
            Ink::Text => 0,
            Ink::Quiet => 90,
            Ink::Accent => 96,
            Ink::Error => 91,
        }
    }

    pub fn color(self) -> Color {
        Color(match self {
            Ink::Text => 0xD8_DEE9,
            Ink::Quiet => 0x7D_899C,
            Ink::Accent => 0x5F_D3E6,
            Ink::Error => 0xFF_7D78,
        })
    }
}

impl fmt::Display for Ink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "\x1b[{}m", self.code())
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

/// Avancement dans la lecture d'un ordre : le signe d'échappement, un crochet, un nombre,
/// puis une lettre.
#[derive(Clone, Copy)]
enum Order {
    None,
    Started,
    Number(usize),
}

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
    order: Order,
    cursor: bool,
    /// Rien n'a été écrit depuis la dernière mise à jour de l'écran.
    settled: bool,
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
            order: Order::None,
            cursor: false,
            settled: false,
        }
    }

    /// Prend tout l'écran, qu'elle vide.
    pub fn open(&mut self, surface: &mut impl Surface) {
        let (width, height) = surface.size();
        self.columns = (width.saturating_sub(2 * MARGIN) / GLYPH_WIDTH).min(MAX_COLUMNS);
        self.rows = (height.saturating_sub(2 * MARGIN) / GLYPH_HEIGHT).min(MAX_ROWS);
        surface.fill(0, 0, width, height, BACKGROUND);
        self.shown.fill(Cell::EMPTY);
        self.wanted.fill(Cell::EMPTY);
        (self.column, self.row) = (0, 0);
        self.settled = false;
    }

    /// Nombre de colonnes, puis de lignes.
    pub fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// Montre ou cache le curseur, à la place du prochain signe.
    pub fn show_cursor(&mut self, visible: bool) {
        self.settled &= self.cursor == visible;
        self.cursor = visible;
    }

    pub fn put(&mut self, sign: char) {
        if self.columns == 0 || self.rows == 0 {
            return;
        }
        self.settled = false;
        self.order = match (self.order, sign) {
            (Order::None, '\x1b') => Order::Started,
            (Order::None, '\n') => return self.next_line(),
            (Order::None, _) => return self.print(sign),
            (Order::Started, '[') => Order::Number(0),
            (Order::Started, _) => Order::None,
            (Order::Number(number), '0'..='9') => {
                let digit = sign as usize - '0' as usize;
                Order::Number(number.saturating_mul(10).saturating_add(digit))
            }
            (Order::Number(_), ';') => Order::Number(0), // seul le dernier nombre compte
            (Order::Number(number), _) => {
                self.obey(sign, number);
                Order::None
            }
        };
    }

    /// Suit un ordre. Les autres terminaux en ont bien plus, ignorés ici.
    fn obey(&mut self, order: char, number: usize) {
        let start = self.row * self.columns;
        match order {
            'm' => {
                let inks = Ink::ALL.into_iter();
                self.ink = inks
                    .rev()
                    .find(|ink| ink.code() == number)
                    .unwrap_or(self.ink);
            }
            'G' => self.column = number.clamp(1, self.columns) - 1,
            'K' => self.wanted[start + self.column..start + self.columns].fill(Cell::EMPTY),
            'J' => self.wanted.fill(Cell::EMPTY),
            'H' => (self.column, self.row) = (0, 0),
            _ => {}
        }
    }

    fn print(&mut self, sign: char) {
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
        if core::mem::replace(&mut self.settled, true) {
            return;
        }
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
                let corner = (left + column * GLYPH_WIDTH, top + row * GLYPH_HEIGHT);
                let (mut paper, mut ink) = (BACKGROUND, cell.ink.color());
                if cell.reversed {
                    swap(&mut paper, &mut ink);
                }
                font::paint(surface, corner, cell.sign, paper, ink);
            }
        }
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
