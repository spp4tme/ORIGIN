//! Police du projet. `outils/dessin.py` la trace et vérifie que le fichier est à jour.

use crate::surface::{Color, Surface};

pub const GLYPH_WIDTH: usize = 10;
pub const GLYPH_HEIGHT: usize = 20;

/// Part de chaque point couverte par l'encre, sur 255, ligne par ligne.
pub type Glyph = [u8; GLYPH_WIDTH * GLYPH_HEIGHT];

/// Suite de signes, dans l'ordre de leur numéro : deux octets de numéro, puis le dessin.
static FILE: &[u8] = include_bytes!("../assets/font.bin");
const RECORD_BYTES: usize = 2 + size_of::<Glyph>();

const UNKNOWN: u32 = 0xFFFD;

/// Dessin d'un signe. Ceux que la police ignore deviennent tous le même cadre vide.
pub fn glyph(sign: char) -> &'static Glyph {
    find(u32::from(sign))
        .or_else(|| find(UNKNOWN))
        .expect("la police contient le cadre vide")
}

/// Peint un signe et son fond. `corner` est son premier point, en haut à gauche.
pub(crate) fn paint(
    surface: &mut impl Surface,
    corner: (usize, usize),
    sign: char,
    paper: Color,
    ink: Color,
) {
    let (x, y) = corner;
    for (y, parts) in (y..).zip(glyph(sign).chunks_exact(GLYPH_WIDTH)) {
        let mut colors = [paper; GLYPH_WIDTH];
        for (color, &part) in colors.iter_mut().zip(parts) {
            *color = paper.covered_by(ink, part);
        }
        surface.paint(x, y, &colors);
    }
}

fn find(number: u32) -> Option<&'static Glyph> {
    let (mut start, mut end) = (0, FILE.len() / RECORD_BYTES);
    while start < end {
        let middle = (start + end) / 2;
        let (candidate, glyph) = FILE[middle * RECORD_BYTES..][..RECORD_BYTES].split_at(2);
        let candidate = u32::from(candidate[0]) | u32::from(candidate[1]) << 8;
        if candidate == number {
            return glyph.try_into().ok();
        }
        if candidate < number {
            start = middle + 1;
        } else {
            end = middle;
        }
    }
    None
}
