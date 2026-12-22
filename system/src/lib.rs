//! Ce que le noyau d'ORIGIN OS décide sans toucher au matériel.
//!
//! Ce paquet n'a ni bibliothèque standard, ni allocation, ni code `unsafe`. Il s'éprouve
//! donc sur le PC avec `cargo test`, puis entre tel quel dans le noyau.

#![no_std]

mod address_space;
pub mod command;
mod console;
mod editor;
mod font;
mod free_pages;
mod keyboard;
mod library;
mod memory_map;
pub mod notice;
mod quantity;
mod queue;
pub mod splash;
mod surface;
mod tasks;

pub use address_space::{AddressSpace, OutOfTables, Rights};
pub use console::{CLEAR, Column, Console, ERASE_REST, Ink};
pub use editor::{Edit, Editor};
pub use font::{GLYPH_HEIGHT, GLYPH_WIDTH, Glyph, glyph};
pub use free_pages::{FreePages, Refused};
pub use keyboard::{Key, Keyboard};
pub use library::Library;
pub use memory_map::{Kind, MemoryMap, Region};
pub use quantity::{Count, Duration, Size};
pub use queue::Queue;
pub use surface::{BACKGROUND, Color, Surface};
pub use tasks::{End, Ended, Missing, NoRoom, State, TaskId, Tasks, Vacancy};

/// Plus petite quantité de mémoire que le processeur sait protéger.
pub const PAGE_BYTES: u64 = 4096;

/// Contenu d'une page, à une adresse que le processeur accepte.
#[repr(C, align(4096))]
pub struct Page(pub [u64; 512]);

impl Page {
    pub const EMPTY: Page = Page([0; 512]);
}
