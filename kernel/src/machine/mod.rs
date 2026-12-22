//! Frontière avec le micrologiciel et le matériel. Seul dossier du projet qui a le
//! droit de contenir du code `unsafe`. Il ne donne au reste du noyau que des fonctions
//! sûres.

#![allow(unsafe_code)]

pub mod clock;
mod firmware;
mod image;
mod interrupts;
mod keyboard;
mod memory;
mod ports;
mod processor;
mod reserved;
mod screen;
mod serial;
mod volume;

pub use firmware::{Leave, leave};
pub use keyboard::{Keyboard, wait_for_any_key};
pub use memory::{Lent, Memory};
pub use processor::provoke;
pub use reserved::Reserved;
pub use screen::Screen;
pub use serial::Serial;
