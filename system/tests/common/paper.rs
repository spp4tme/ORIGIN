//! Écran de papier, où chaque point peint peut être relu.

use origin_system::{BACKGROUND, Color, GLYPH_WIDTH, Ink, Surface, glyph};

pub struct Paper {
    width: usize,
    height: usize,
    pub points: Vec<Color>,
    /// Points repeints, et points tombés hors de l'écran.
    pub painted: usize,
    pub lost: usize,
}

impl Paper {
    pub fn new(width: usize, height: usize) -> Self {
        Paper {
            width,
            height,
            points: vec![Color(0x12_3456); width * height],
            painted: 0,
            lost: 0,
        }
    }

    pub fn at(&self, x: usize, y: usize) -> Color {
        self.points[y * self.width + x]
    }

    /// Vrai si la case dont le premier point est (x, y) montre ce signe.
    pub fn shows(&self, x: usize, y: usize, sign: char, ink: Ink) -> bool {
        self.shows_on(x, y, sign, BACKGROUND, ink.color())
    }

    pub fn shows_on(&self, x: usize, y: usize, sign: char, paper: Color, ink: Color) -> bool {
        glyph(sign).iter().enumerate().all(|(place, &part)| {
            let (column, line) = (x + place % GLYPH_WIDTH, y + place / GLYPH_WIDTH);
            self.at(column, line) == paper.covered_by(ink, part)
        })
    }
}

impl Surface for Paper {
    fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&mut self, x: usize, y: usize, colors: &[Color]) {
        let room = if y < self.height {
            self.width.saturating_sub(x)
        } else {
            0
        };
        let (colors, outside) = colors.split_at(colors.len().min(room));
        if !colors.is_empty() {
            self.points[y * self.width + x..][..colors.len()].copy_from_slice(colors);
        }
        self.painted += colors.len();
        self.lost += outside.len();
    }
}
