//! Bandeau de panne.

mod common;

use common::paper::Paper;
use origin_system::{Color, notice};

const PAPER: Color = Color(0x7A_1F2B);
const INK: Color = Color(0xFF_FFFF);

#[test]
fn a_notice_covers_the_top_and_nothing_else() {
    let mut paper = Paper::new(130, 200); // onze signes par ligne
    let before = paper.points.clone();
    notice::show(&mut paper, format_args!("Arrêt.\nabcdefghijklm\n{}", 42));
    for (line, text) in ["Arrêt.", "abcdefghijk", "lm", "42"]
        .into_iter()
        .enumerate()
    {
        let mut x = 10;
        for sign in text.chars() {
            assert!(
                paper.shows_on(x, 10 + 20 * line, sign, PAPER, INK),
                "{sign}"
            );
            x += 10;
        }
        assert_eq!(paper.at(x, 10 + 20 * line), PAPER, "rien après « {text} »");
    }
    let end = (10 + 4 * 20 + 10) * 130;
    assert!(
        !paper.points[..end].contains(&before[0]),
        "le bandeau est plein"
    );
    assert!(
        paper.points[end..] == before[end..],
        "le reste ne change pas"
    );
    assert_eq!(paper.lost, 0);
}

#[test]
fn a_notice_fits_any_screen() {
    for (width, height) in [(0, 0), (1, 1), (25, 25), (40, 60)] {
        notice::show(
            &mut Paper::new(width, height),
            format_args!("Panne\nlongue"),
        );
    }
}
