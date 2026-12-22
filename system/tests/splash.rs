//! Écran de démarrage. Les places attendues viennent de la trigonométrie, que le logo
//! n'emploie pas. Son image exacte est comparée dans QEMU par `outils/ecran.py`.

mod common;

use std::f64::consts::{FRAC_PI_4, TAU};

use common::paper::Paper;
use origin_system::{BACKGROUND, Color, GLYPH_HEIGHT, GLYPH_WIDTH, Ink, splash};

const DOT: Color = Color(0xFF_F0CF);
/// Centre du logo sur un écran de 1280 x 800, et rayon de l'anneau.
const CENTER: (f64, f64) = (639.5, 325.5);
const RADIUS: f64 = 78.0;
/// Pas laissés vides de chaque côté du point, une fois le tour fini.
const GAP: usize = 15;
/// Pas que cachent le point et son halo.
const HIDDEN: usize = 16;

/// Point de l'écran où l'anneau passe à ce pas : en haut à droite, puis vers la droite.
fn place(step: usize) -> (usize, usize) {
    let angle = step as f64 / splash::TURN as f64 * TAU - FRAC_PI_4;
    let (x, y) = (
        CENTER.0 + RADIUS * angle.cos(),
        CENTER.1 + RADIUS * angle.sin(),
    );
    (x.round() as usize, y.round() as usize)
}

#[test]
fn the_dot_traces_the_ring_behind_it() {
    let mut paper = Paper::new(1280, 800);
    splash::open(&mut paper);
    for step in 0..=splash::TURN {
        splash::draw(&mut paper, step);
        let (x, y) = place(step);
        assert_eq!(paper.at(x, y), DOT, "le point, au pas {step}");
        for passed in GAP + 1..splash::TURN - GAP {
            let away = passed
                .abs_diff(step)
                .min(splash::TURN - passed.abs_diff(step));
            if away > HIDDEN {
                let (x, y) = place(passed);
                let traced = paper.at(x, y) != BACKGROUND;
                assert_eq!(traced, passed < step, "pas {passed} vu du pas {step}");
            }
        }
    }
    let finished = paper.points.clone();
    splash::draw(&mut paper, 40);
    splash::draw(&mut paper, usize::MAX);
    assert!(
        paper.points == finished,
        "le logo fini ne dépend pas du chemin"
    );
    assert_eq!(paper.lost, 0);
}

#[test]
fn a_line_is_centered_and_replaces_the_previous_one() {
    const TOPS: [usize; 2] = [532, 566];
    let mut paper = Paper::new(1280, 800);
    splash::open(&mut paper);
    let empty = paper.points.clone();
    for (line, top) in TOPS.into_iter().enumerate() {
        splash::write(
            &mut paper,
            line,
            Ink::Text,
            format_args!("{}", "Longue ".repeat(9)),
        );
        splash::write(
            &mut paper,
            line,
            Ink::Accent,
            format_args!("Clavier : {}", "prêt"),
        );
        let text = "Clavier : prêt".chars();
        for (sign, x) in text.zip((570..).step_by(GLYPH_WIDTH)) {
            assert!(
                paper.shows(x, top, sign, Ink::Accent),
                "ligne {line}, {sign}"
            );
        }
        let around = (0..570).chain(710..1280);
        for (x, y) in around.flat_map(|x| (top..top + GLYPH_HEIGHT).map(move |y| (x, y))) {
            assert_eq!(paper.at(x, y), BACKGROUND, "ligne {line}, point {x}, {y}");
        }
    }
    for line in [0, 1] {
        splash::write(&mut paper, line, Ink::Text, format_args!(""));
    }
    assert!(paper.points == empty, "un texte vide efface tout");
}

#[test]
fn a_text_too_long_or_a_small_screen_is_not_a_problem() {
    for (width, height) in [(0, 0), (1, 1), (223, 223), (640, 400), (641, 401)] {
        let mut paper = Paper::new(width, height);
        splash::open(&mut paper);
        for step in [0, 128, 256] {
            splash::draw(&mut paper, step);
        }
        let long = "é".repeat(200);
        splash::write(&mut paper, 1, Ink::Text, format_args!("{long}{long}"));
    }
}
