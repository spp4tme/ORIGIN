//! Grille de texte, comparée à un modèle naïf : une liste de lignes.

mod common;

use std::fmt::Write;

use common::Random;
use common::paper::Paper;
use origin_system::{
    BACKGROUND, CLEAR, Color, Column, Console, ERASE_REST, GLYPH_HEIGHT, GLYPH_WIDTH, Ink, glyph,
};

const INKS: [Ink; 4] = [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Error];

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
        write!(console, "{ink}").expect("la grille accepte tout");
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
    assert_eq!(paper.at(0, 0), BACKGROUND, "le bord reste vide");
    assert_eq!(paper.lost, 0);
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
    write!(console, "{CLEAR}").expect("la grille accepte tout");
    assert_eq!(
        painted(&mut console, &mut paper),
        10,
        "tout effacer, curseur revenu au début"
    );
}

/// Texte de la première ligne, relu sur le papier.
fn first_line(paper: &Paper, columns: usize) -> String {
    let signs = "abcdefghijklmnopqrstuvwxyz ";
    let read = |column| {
        let (x, y) = (10 + column * GLYPH_WIDTH, 10);
        let shown = |&sign: &char| INKS.into_iter().any(|ink| paper.shows(x, y, sign, ink));
        signs.chars().find(shown).unwrap_or('?')
    };
    (0..columns).map(read).collect()
}

#[test]
fn orders_written_in_the_text_are_obeyed() {
    let mut paper = Paper::new(120, 60); // 10 colonnes, 2 lignes
    let mut console = Console::new();
    console.open(&mut paper);
    for (text, expected) in [
        ("abcdefghij".to_string(), "abcdefghij"),
        (format!("{}xy", Column(2)), "abxyefghij"),
        (format!("{}{ERASE_REST}", Column(5)), "abxye     "),
        (format!("{}z{ERASE_REST}", Column(99)), "abxye    z"),
        (format!("{}q", Column(0)), "qbxye    z"),
        ("\x1b[31m\x1b[7A\x1b[2;5Q\x1bcr".to_string(), "qrxye    z"),
        (format!("{CLEAR}fin"), "fin       "),
    ] {
        write!(console, "{text}").expect("la grille accepte tout");
        console.refresh(&mut paper);
        assert_eq!(first_line(&paper, 10), expected, "après {text:?}");
    }
    for ink in INKS {
        write!(console, "{CLEAR}{ink}a").expect("la grille accepte tout");
        console.refresh(&mut paper);
        assert!(paper.shows(10, 10, 'a', ink), "{ink:?}");
    }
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
        assert_eq!(paper.lost, 0);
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
