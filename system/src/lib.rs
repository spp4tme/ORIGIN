//! Ce que le noyau d'ORIGIN OS décide sans toucher au matériel.
//!
//! Ce paquet n'a ni bibliothèque standard, ni allocation, ni code `unsafe`. Il s'éprouve
//! donc sur le PC avec `cargo test`, puis entre tel quel dans le noyau.

#![no_std]

mod address_space;
mod console;
mod font;
mod free_pages;
mod keyboard;
mod memory_map;
mod queue;
pub mod splash;
mod surface;

pub use address_space::{AddressSpace, OutOfTables, Rights};
pub use console::{Console, Ink};
pub use font::{GLYPH_HEIGHT, GLYPH_WIDTH, Glyph, glyph};
pub use free_pages::{FreePages, Refused};
pub use keyboard::{Key, Keyboard};
pub use memory_map::{Kind, MemoryMap, Region};
pub use queue::Queue;
pub use surface::{BACKGROUND, Color, Surface};

/// Plus petite quantité de mémoire que le processeur sait protéger.
pub const PAGE_BYTES: u64 = 4096;

/// Contenu d'une page, à une adresse que le processeur accepte.
#[repr(C, align(4096))]
pub struct Page(pub [u64; 512]);

impl Page {
    pub const EMPTY: Page = Page([0; 512]);
}
