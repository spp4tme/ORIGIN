//! Grille de texte, comparée à un modèle naïf : une liste de lignes.

mod common;

use std::fmt::Write;

use common::Random;
use origin_system::{BACKGROUND, Color, Console, GLYPH_HEIGHT, GLYPH_WIDTH, Ink, Surface, glyph};

const INKS: [Ink; 4] = [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Error];

/// Écran de papier, qui compte les points repeints.
struct Paper {
    width: usize,
    height: usize,
    points: Vec<Color>,
    painted: usize,
}

impl Paper {
    fn new(width: usize, height: usize) -> Self {
        Paper {
            width,
            height,
            points: vec![Color(0x12_3456); width * height],
            painted: 0,
        }
    }

    /// Vrai si la case dont le premier point est (x, y) montre ce signe.
    fn shows(&self, x: usize, y: usize, sign: char, ink: Ink) -> bool {
        glyph(sign).iter().enumerate().all(|(place, &part)| {
            let (column, line) = (x + place % GLYPH_WIDTH, y + place / GLYPH_WIDTH);
            let expected = BACKGROUND.covered_by(ink.color(), part);
            self.points[line * self.width + column] == expected
        })
    }
}

impl Surface for Paper {
    fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&mut self, x: usize, y: usize, colors: &[Color]) {
        assert!(
            x + colors.len() <= self.width && y < self.height,
            "hors de l'écran"
        );
        self.points[y * self.width + x..][..colors.len()].copy_from_slice(colors);
        self.painted += colors.len();
    }
}

#[test]
fn the_screen_shows_the_last_lines() {
    const LEFT: usize = 14; // (238 - 21 * 10) / 2
    const TOP: usize = 11; // (142 - 6 * 20) / 2
    let mut random = Random(4);
    let mut paper = Paper::new(238, 142);
    let mut console = Console::new();
    console.open(&mut paper);
    assert_eq!(console.size(), (21, 6));
    let mut lines = vec![Vec::new()];
    for step in 0..400 {
        let ink = INKS[random.below(4) as usize];
        console.set_ink(ink);
        for _ in 0..random.below(30) {
            let sign = match random.below(12) {
                0 => '\n',
                1 => 'é',
                other => char::from(b'a' + other as u8),
            };
            console.put(sign);
            if sign == '\n' {
                lines.push(Vec::new());
                continue;
            }
            if lines.last().is_some_and(|line| line.len() == 21) {
                lines.push(Vec::new());
            }
            lines
                .last_mut()
                .expect("une ligne au moins")
                .push((sign, ink));
        }
        console.refresh(&mut paper);
        let visible = &lines[lines.len().saturating_sub(6)..];
        for row in 0..6 {
            for column in 0..21 {
                let cell = visible.get(row).and_then(|line| line.get(column));
                let (sign, ink) = cell.copied().unwrap_or((' ', Ink::Text));
                let (x, y) = (LEFT + column * GLYPH_WIDTH, TOP + row * GLYPH_HEIGHT);
                assert!(
                    paper.shows(x, y, sign, ink),
                    "étape {step}, ligne {row}, colonne {column}, {sign}"
                );
            }
        }
    }
    assert_eq!(paper.points[0], BACKGROUND, "le bord reste vide");
}

#[test]
fn only_changed_cells_are_painted() {
    const CELL: usize = GLYPH_WIDTH * GLYPH_HEIGHT;
    let mut paper = Paper::new(400, 300);
    let mut console = Console::new();
    console.open(&mut paper);
    let painted = |console: &mut Console, paper: &mut Paper| {
        let before = paper.painted;
        console.refresh(paper);
        (paper.painted - before) / CELL
    };
    write!(console, "origin> ").expect("la grille accepte tout");
    assert_eq!(painted(&mut console, &mut paper), 8);
    assert_eq!(painted(&mut console, &mut paper), 0);
    console.show_cursor(true);
    assert_eq!(painted(&mut console, &mut paper), 1);
    console.put('x');
    assert_eq!(
        painted(&mut console, &mut paper),
        2,
        "le signe, puis le curseur déplacé"
    );
    console.clear();
    assert_eq!(
        painted(&mut console, &mut paper),
        10,
        "tout effacer, curseur revenu au début"
    );
}

#[test]
fn a_tiny_screen_is_not_a_problem() {
    for (width, height) in [(0, 0), (1, 1), (29, 39), (30, 39), (29, 40), (30, 40)] {
        let mut paper = Paper::new(width, height);
        let mut console = Console::new();
        console.open(&mut paper);
        console.show_cursor(true);
        write!(console, "trop\ngrand").expect("la grille accepte tout");
        console.refresh(&mut paper);
        let expected = (usize::from(width == 30), usize::from(height == 40));
        assert_eq!(console.size(), expected);
    }
}

#[test]
fn ink_covers_the_background_in_proportion() {
    let (black, white) = (Color(0), Color(0xFF_FFFF));
    for part in 0..=255 {
        let gray = u32::from(part);
        assert_eq!(
            black.covered_by(white, part),
            Color(gray << 16 | gray << 8 | gray)
        );
    }
    let (under, ink) = (Color(0x10_80F0), Color(0xF0_8010));
    assert_eq!(under.covered_by(ink, 0), under);
    assert_eq!(under.covered_by(ink, 255), ink);
    assert_eq!(under.covered_by(ink, 128), Color(0x80_8080));
}

#[test]
fn unknown_signs_all_share_one_frame() {
    let frame = glyph('\u{FFFD}');
    for sign in ['☃', '漢', '\u{10FFFF}', '\u{1}', '\t'] {
        assert_eq!(glyph(sign), frame, "{sign:?}");
    }
    for sign in (' '..='~').chain("éèàùçÉœŒ«»’…€".chars()) {
        assert_ne!(glyph(sign), frame, "{sign:?}");
    }
    assert_eq!(glyph(' '), glyph('\0'), "une case vide est blanche");
}
