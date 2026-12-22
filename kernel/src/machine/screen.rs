//! Écran préparé par le micrologiciel. Chaque point est un mot de 32 bits en mémoire.

use core::ops::Range;
use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering};

use origin_system::{Color, Surface};

pub struct Screen {
    /// Adresse du premier point, en haut à gauche.
    start: u64,
    width: usize,
    height: usize,
    /// Points d'un début de ligne au suivant.
    stride: usize,
    /// Le rouge vient avant le bleu en mémoire.
    red_first: bool,
}

const POINT_BYTES: usize = 4;

/// Champs de l'écran confié au récit des pannes, tous nuls s'il n'y en a pas.
static SPARE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

impl Screen {
    /// Rend `None` si ces dimensions ne tiennent pas dans les `bytes` octets annoncés.
    ///
    /// # Safety
    ///
    /// Ces octets, à partir de `start`, doivent être ceux d'un écran que rien d'autre
    /// n'utilise.
    pub(super) unsafe fn new(
        start: u64,
        bytes: usize,
        (width, height, stride): (usize, usize, usize),
        red_first: bool,
    ) -> Option<Self> {
        let needed = stride.checked_mul(height)?.checked_mul(POINT_BYTES)?;
        let fits = start != 0 && width <= stride && needed <= bytes;
        fits.then_some(Screen {
            start,
            width,
            height,
            stride,
            red_first,
        })
    }

    /// Autorise une panne à écrire sur cet écran, dont le propriétaire ne reprendra pas la
    /// main.
    pub fn keep_for_failures(&self) {
        let sizes = [self.width, self.height, self.stride].map(|size| size as u64);
        let [width, height, stride] = sizes;
        let fields = [width, height, stride, u64::from(self.red_first), self.start];
        for (place, field) in SPARE.iter().zip(fields) {
            place.store(field, Ordering::Relaxed);
        }
    }

    /// Écran confié par `keep_for_failures`, une fois le noyau arrêté.
    pub fn after_failure() -> Option<Self> {
        let [width, height, stride, red_first, start] =
            SPARE.each_ref().map(|place| place.load(Ordering::Relaxed));
        (start != 0).then_some(Screen {
            start,
            width: width as usize,
            height: height as usize,
            stride: stride as usize,
            red_first: red_first != 0,
        })
    }

    pub(super) fn addresses(&self) -> Range<u64> {
        self.start..self.start + (self.stride * self.height * POINT_BYTES) as u64
    }

    fn encode(&self, Color(color): Color) -> u32 {
        if self.red_first {
            color.swap_bytes() >> 8
        } else {
            color
        }
    }
}

impl Surface for Screen {
    fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn paint(&mut self, x: usize, y: usize, colors: &[Color]) {
        if y >= self.height {
            return;
        }
        for (x, &color) in (x..self.width).zip(colors) {
            let address = self.start as usize + (y * self.stride + x) * POINT_BYTES;
            // SAFETY: la ligne et la colonne sont dans l'écran, dont `new` a vérifié la
            // taille.
            unsafe {
                ptr::with_exposed_provenance_mut::<u32>(address).write_volatile(self.encode(color))
            };
        }
    }
}
