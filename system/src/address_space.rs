//! Tables de pages : ce que le processeur a le droit de faire à chaque adresse.
//!
//! Quatre étages de tables décrivent la mémoire, par pages de 4 Kio ou de 2 Mio. Le noyau a
//! les siennes, où chaque adresse mène à la même adresse en mémoire. Celles d'un programme y
//! ajoutent ses propres pages, les seules qui lui soient ouvertes.

use core::ops::Range;
use core::ptr;

use crate::{PAGE_BYTES, Page};

/// Ce qu'une page présente permet, en plus d'être lue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights {
    pub write: bool,
    pub execute: bool,
}

impl Rights {
    pub const READ: Rights = Rights {
        write: false,
        execute: false,
    };
    pub const WRITE: Rights = Rights {
        write: true,
        execute: false,
    };
    pub const EXECUTE: Rights = Rights {
        write: false,
        execute: true,
    };
    pub const ALL: Rights = Rights {
        write: true,
        execute: true,
    };

    /// Bits d'une page présente qui a ces droits.
    fn bits(self) -> u64 {
        let write = if self.write { WRITE } else { 0 };
        let execute = if self.execute { 0 } else { NO_EXECUTE };
        PRESENT | write | execute
    }
}

/// Raison de ne pas fixer des droits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// Les pages prêtées pour ranger les tables ne suffisent pas.
    OutOfTables,
    /// Le noyau décrit déjà ces adresses dans ses propres tables, qui ne changent pas ici.
    KernelAddress,
}

/// Tables en construction, rangées dans des pages qu'on lui prête. La première est celle
/// que le processeur doit connaître.
pub struct AddressSpace<'a> {
    tables: &'a mut [Page],
    used: usize,
}

const ENTRIES: u64 = 512;
const LARGE_PAGE_BYTES: u64 = ENTRIES * PAGE_BYTES;
/// Mémoire décrite par une entrée de la première table.
const FIRST_COVERED: u64 = ENTRIES * ENTRIES * LARGE_PAGE_BYTES;

/// Bits d'une entrée, fixés par le processeur.
const PRESENT: u64 = 1;
const WRITE: u64 = 1 << 1;
/// Sans ce bit à chaque étage, seul le noyau accède à la page.
const USER: u64 = 1 << 2;
const LARGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;
const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;

impl<'a> AddressSpace<'a> {
    /// Commence sans aucune adresse permise.
    pub fn new(tables: &'a mut [Page]) -> Result<Self, MapError> {
        let mut space = AddressSpace { tables, used: 0 };
        space.add_table()?;
        Ok(space)
    }

    /// Commence avec les adresses du noyau, dont `kernel` est la première table. Le noyau y
    /// accède comme avant, le programme jamais.
    pub fn beside(kernel: &Page, tables: &'a mut [Page]) -> Result<Self, MapError> {
        let space = AddressSpace::new(tables)?;
        space.tables[0].0 = kernel.0;
        Ok(space)
    }

    /// Vérifie que le noyau, dont `kernel` est la première table, ne décrit rien dans les
    /// 512 Gio qui entourent `address`. Un programme peut alors s'y installer.
    pub fn check_unused(kernel: &Page, address: u64) -> Result<(), MapError> {
        match kernel.0[place(address, FIRST_COVERED)] {
            0 => Ok(()),
            _ => Err(MapError::KernelAddress),
        }
    }

    /// Fixe les droits du noyau sur toutes les pages qui touchent `addresses`. Sans droits,
    /// elles n'existent plus.
    pub fn set(&mut self, addresses: Range<u64>, rights: Option<Rights>) -> Result<(), MapError> {
        let mut address = addresses.start / PAGE_BYTES * PAGE_BYTES;
        let end = addresses.end.next_multiple_of(PAGE_BYTES);
        while address < end {
            let large = address % LARGE_PAGE_BYTES == 0 && end - address >= LARGE_PAGE_BYTES;
            let (size, bits) = if large {
                (LARGE_PAGE_BYTES, LARGE)
            } else {
                (PAGE_BYTES, 0)
            };
            *self.entry(address, size, 0)? = match rights {
                None => 0,
                Some(rights) => address | bits | rights.bits(),
            };
            address += size;
        }
        Ok(())
    }

    /// Ouvre des pages au programme, à partir de l'adresse `start`.
    pub fn show(&mut self, start: u64, pages: &[Page], rights: Rights) -> Result<(), MapError> {
        for (address, page) in (start..).step_by(PAGE_BYTES as usize).zip(pages) {
            *self.entry(address, PAGE_BYTES, USER)? = address_of(page) | USER | rights.bits();
        }
        Ok(())
    }

    /// Termine la construction. Rend les tables, puis les pages qui n'ont pas servi.
    pub fn finish(self) -> (&'a mut [Page], &'a mut [Page]) {
        self.tables.split_at_mut(self.used)
    }

    /// Entrée qui décrit les `size` octets à partir de `address`. Crée les tables qui y
    /// mènent, et leur ajoute les droits `access`.
    fn entry(&mut self, address: u64, size: u64, access: u64) -> Result<&mut u64, MapError> {
        let (mut table, mut covered) = (0, FIRST_COVERED);
        while covered != size {
            let place = place(address, covered);
            let next = self.next_table(table, place, covered)?;
            self.tables[table].0[place] |= access;
            table = next;
            covered /= ENTRIES;
        }
        Ok(&mut self.tables[table].0[place(address, covered)])
    }

    /// Table désignée par une entrée. Une grande page devient d'abord 512 petites, avec
    /// les mêmes droits.
    fn next_table(&mut self, table: usize, place: usize, covered: u64) -> Result<usize, MapError> {
        let entry = self.tables[table].0[place];
        if entry & PRESENT != 0 && entry & LARGE == 0 {
            return self.table_at(entry).ok_or(MapError::KernelAddress);
        }
        let new = self.add_table()?;
        if entry & PRESENT != 0 {
            let mut small = entry & !LARGE;
            for place in &mut self.tables[new].0 {
                *place = small;
                small += covered / ENTRIES;
            }
        }
        self.tables[table].0[place] = address_of(&self.tables[new]) | PRESENT | WRITE;
        Ok(new)
    }

    fn add_table(&mut self) -> Result<usize, MapError> {
        let new = self.used;
        let table = self.tables.get_mut(new).ok_or(MapError::OutOfTables)?;
        table.0.fill(0);
        self.used += 1;
        Ok(new)
    }

    /// Rang d'une table, si elle est d'ici.
    fn table_at(&self, entry: u64) -> Option<usize> {
        let first = address_of(self.tables.first()?);
        let place = (entry & ADDRESS).checked_sub(first)? / PAGE_BYTES;
        (place < self.used as u64).then_some(place as usize)
    }
}

/// Place d'une adresse dans une table dont chaque entrée décrit `covered` octets.
fn place(address: u64, covered: u64) -> usize {
    (address / covered % ENTRIES) as usize
}

fn address_of(page: &Page) -> u64 {
    ptr::from_ref(page) as u64
}
