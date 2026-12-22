//! Ce que le noyau peint, sans savoir où.

/// Rouge, vert et bleu, un octet chacun : 0xRRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

pub const BACKGROUND: Color = Color(0x0B_0F16);

impl Color {
    /// Recouvre cette couleur d'encre, pour `part` sur 255.
    pub fn covered_by(self, ink: Color, part: u8) -> Color {
        // La plupart des points d'un texte sont entièrement vides ou pleins.
        let part = match part {
            0 => return self,
            u8::MAX => return ink,
            _ => u32::from(part),
        };
        let channel = |shift: u32| {
            let (under, over) = (self.0 >> shift & 0xFF, ink.0 >> shift & 0xFF);
            ((under * (255 - part) + over * part + 127) / 255) << shift
        };
        Color(channel(16) | channel(8) | channel(0))
    }
}

/// Rectangle de points de couleur.
pub trait Surface {
    /// Largeur puis hauteur, en points.
    fn size(&self) -> (usize, usize);

    /// Peint des points de gauche à droite à partir de la colonne `x` de la ligne `y`.
    /// Ceux qui dépassent sont ignorés.
    fn paint(&mut self, x: usize, y: usize, colors: &[Color]);

    /// Remplit un rectangle.
    fn fill(&mut self, x: usize, y: usize, width: usize, height: usize, color: Color) {
        let colors = [color; 64];
        for y in y..y + height {
            for start in (0..width).step_by(colors.len()) {
                self.paint(x + start, y, &colors[..colors.len().min(width - start)]);
            }
        }
    }
}
