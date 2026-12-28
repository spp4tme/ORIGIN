//! Allocateur du banc : simple, de coût constant, et qui compte ce que le programme demande.
//! Celui du micrologiciel est si lent qu'il cacherait tout le reste. Ces nombres sont les mêmes
//! à chaque exécution, contrairement à une durée.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;

/// Tailles servies par le banc : 16 octets, puis le double à chaque rang.
const CLASSES: usize = 20;
/// Mémoire prise en une fois au micrologiciel.
const BLOCK: usize = 32 << 20;

struct Counter(UnsafeCell<State>);

struct State {
    /// Première place libre de chaque taille. Elle contient l'adresse de la suivante.
    free: [*mut u8; CLASSES],
    /// Partie encore neuve du dernier bloc.
    next: *mut u8,
    left: usize,
    count: usize,
    total: usize,
    live: usize,
    peak: usize,
}

#[global_allocator]
static ALLOCATOR: Counter = Counter(UnsafeCell::new(State {
    free: [null_mut(); CLASSES],
    next: null_mut(),
    left: 0,
    count: 0,
    total: 0,
    live: 0,
    peak: 0,
}));

// SAFETY: cette machine a un seul processeur, un seul fil, et aucune interruption n'alloue.
unsafe impl Sync for Counter {}

/// Rang de la plus petite taille qui convient, si le banc la sert.
fn class_of(layout: Layout) -> Option<usize> {
    let size = layout
        .size()
        .max(layout.align())
        .max(16)
        .next_power_of_two();
    let rank = size.trailing_zeros() as usize - 4;
    (rank < CLASSES).then_some(rank)
}

impl State {
    fn grow(&mut self, bytes: usize) {
        self.count += 1;
        self.total += bytes;
        self.live += bytes;
        self.peak = self.peak.max(self.live);
    }

    fn take(&mut self, layout: Layout) -> *mut u8 {
        let Some(rank) = class_of(layout) else {
            // SAFETY: l'appelant promet une taille non nulle, transmise telle quelle.
            return unsafe { System.alloc(layout) };
        };
        let place = self.free[rank];
        if !place.is_null() {
            // SAFETY: une place libre a au moins 16 octets, et `give` y a écrit cette adresse.
            self.free[rank] = unsafe { place.cast::<*mut u8>().read() };
            return place;
        }
        let size = 16 << rank;
        // Chaque place commence à un multiple de sa taille : tout alignement plus petit convient.
        let mut before = self.next.align_offset(size);
        if self.next.is_null() || self.left < before + size {
            // SAFETY: taille non nulle, alignement d'une puissance de deux.
            self.next = unsafe { System.alloc(Layout::from_size_align_unchecked(BLOCK, 4096)) };
            self.left = BLOCK;
            before = self.next.align_offset(size);
        }
        self.left -= before + size;
        // SAFETY: `left` vient de montrer que ces octets appartiennent au bloc.
        unsafe {
            let place = self.next.add(before);
            self.next = place.add(size);
            place
        }
    }

    fn give(&mut self, place: *mut u8, layout: Layout) {
        match class_of(layout) {
            // SAFETY: la place vient de `take`, a au moins 16 octets et n'est plus employée.
            Some(rank) => unsafe {
                place.cast::<*mut u8>().write(self.free[rank]);
                self.free[rank] = place;
            },
            // SAFETY: elle vient alors du système, avec cette même taille.
            None => unsafe { System.dealloc(place, layout) },
        }
    }
}

impl Counter {
    #[allow(clippy::mut_from_ref)]
    fn state(&self) -> &mut State {
        // SAFETY: un seul fil, et aucune fonction de ce fichier n'en appelle une autre en
        // gardant cet accès.
        unsafe { &mut *self.0.get() }
    }
}

// SAFETY: chaque place rendue a la taille et l'alignement demandés, et n'appartient qu'à un seul
// appelant jusqu'à ce qu'il la rende.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let state = self.state();
        state.grow(layout.size());
        state.take(layout)
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        let state = self.state();
        state.live -= layout.size();
        state.give(place, layout);
    }
}

/// Compte à partir d'ici. Rend ce qui est déjà occupé.
pub fn start() -> usize {
    let state = ALLOCATOR.state();
    (state.count, state.total, state.peak) = (0, 0, state.live);
    state.live
}

/// Demandes, octets demandés et plus grand nombre d'octets occupés en même temps, depuis
/// `start`.
pub fn read(before: usize) -> [usize; 3] {
    let state = ALLOCATOR.state();
    [state.count, state.total, state.peak.saturating_sub(before)]
}
