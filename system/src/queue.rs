//! File d'octets entre une interruption, qui écrit, et le noyau, qui lit.

use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

/// Un seul écrivain et un seul lecteur à la fois. Ils peuvent s'interrompre l'un l'autre.
pub struct Queue<const SIZE: usize> {
    bytes: [AtomicU8; SIZE],
    /// Octets écrits, puis lus, depuis le début. Leur écart est ce que la file contient.
    written: AtomicUsize,
    read: AtomicUsize,
}

impl<const SIZE: usize> Queue<SIZE> {
    pub const fn new() -> Self {
        Queue {
            bytes: [const { AtomicU8::new(0) }; SIZE],
            written: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
        }
    }

    /// Ajoute un octet. Pleine, la file le refuse et rend faux.
    pub fn push(&self, byte: u8) -> bool {
        let written = self.written.load(Ordering::Relaxed);
        if written.wrapping_sub(self.read.load(Ordering::Acquire)) >= SIZE {
            return false;
        }
        self.bytes[written % SIZE].store(byte, Ordering::Relaxed);
        self.written
            .store(written.wrapping_add(1), Ordering::Release);
        true
    }

    /// Retire l'octet le plus ancien.
    pub fn pop(&self) -> Option<u8> {
        let read = self.read.load(Ordering::Relaxed);
        if read == self.written.load(Ordering::Acquire) {
            return None;
        }
        let byte = self.bytes[read % SIZE].load(Ordering::Relaxed);
        self.read.store(read.wrapping_add(1), Ordering::Release);
        Some(byte)
    }
}

impl<const SIZE: usize> Default for Queue<SIZE> {
    fn default() -> Self {
        Queue::new()
    }
}
