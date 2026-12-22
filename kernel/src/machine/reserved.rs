//! Mémoire réservée dans l'image du noyau.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

/// Valeur prêtée une seule fois. Elle évite de placer de gros tableaux sur la pile.
pub struct Reserved<T> {
    lent: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `take` ne donne qu'un seul accès à la valeur pendant toute la vie du noyau.
unsafe impl<T: Send> Sync for Reserved<T> {}

impl<T> Reserved<T> {
    pub const fn new(value: T) -> Self {
        Reserved {
            lent: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Rend l'unique accès, puis `None` à chaque nouvel appel.
    #[expect(clippy::mut_from_ref, reason = "le drapeau garantit un prêt unique")]
    pub fn take(&'static self) -> Option<&'static mut T> {
        if self.lent.swap(true, Ordering::AcqRel) {
            return None;
        }
        // SAFETY: le drapeau vient de passer à vrai, aucun autre appel n'arrivera ici.
        Some(unsafe { &mut *self.value.get() })
    }
}
