//! Le noyau en mémoire, décrit par l'en-tête que le micrologiciel a chargé avec lui.
//! `outils/image.py` en vérifie la forme à la construction.

use core::ops::Range;
use core::slice;

use origin_system::{PAGE_BYTES, Rights};

unsafe extern "C" {
    /// Premier octet du noyau en mémoire, fourni par l'éditeur de liens.
    static __ImageBase: u8;
}

pub fn addresses() -> Range<u64> {
    const IMAGE_BYTES: usize = 0x50;
    let start = start();
    start..start + u64::from(u32_at(description() + IMAGE_BYTES))
}

/// Code, constantes et données, avec ce que le noyau a le droit d'y faire.
pub fn sections() -> impl Iterator<Item = (Range<u64>, Rights)> {
    const COUNT: usize = 6;
    const OPTIONS_BYTES: usize = 20;
    const OPTIONS: usize = 24;
    const SECTION_BYTES: usize = 40;
    let description = description();
    let first = description + OPTIONS + usize::from(u16_at(description + OPTIONS_BYTES));
    (0..usize::from(u16_at(description + COUNT))).map(move |number| {
        const SIZE: usize = 8;
        const START: usize = 12;
        const TRAITS: usize = 36;
        const EXECUTE: u32 = 0x2000_0000;
        const WRITE: u32 = 0x8000_0000;
        let section = first + number * SECTION_BYTES;
        let start = start() + u64::from(u32_at(section + START));
        let traits = u32_at(section + TRAITS);
        let rights = Rights {
            write: traits & WRITE != 0,
            execute: traits & EXECUTE != 0,
        };
        (start..start + u64::from(u32_at(section + SIZE)), rights)
    })
}

fn start() -> u64 {
    &raw const __ImageBase as u64
}

/// Place de la partie utile de l'en-tête.
fn description() -> usize {
    const PLACE: usize = 0x3C;
    u32_at(PLACE) as usize
}

fn u32_at(place: usize) -> u32 {
    u32::from(u16_at(place)) | u32::from(u16_at(place + 2)) << 16
}

fn u16_at(place: usize) -> u16 {
    // SAFETY: l'en-tête occupe la première page du noyau, et rien ne la modifie.
    let header = unsafe { slice::from_raw_parts(&raw const __ImageBase, PAGE_BYTES as usize) };
    u16::from_le_bytes([header[place], header[place + 1]])
}
