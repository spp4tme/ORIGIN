//! Tables de pages : ce que le processeur a le droit de faire à chaque adresse.
//!
//! Chaque adresse permise mène à la même adresse en mémoire. Quatre étages de tables la
//! décrivent, par pages de 4 Kio ou de 2 Mio.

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
}

/// Les pages prêtées pour ranger les tables ne suffisent pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfTables;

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
const LARGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;
const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;

impl<'a> AddressSpace<'a> {
    /// Commence sans aucune adresse permise.
    pub fn new(tables: &'a mut [Page]) -> Result<Self, OutOfTables> {
        let mut space = AddressSpace { tables, used: 0 };
        space.add_table()?;
        Ok(space)
    }

    /// Fixe les droits de toutes les pages qui touchent `addresses`. Sans droits, elles
    /// n'existent plus.
    pub fn set(
        &mut self,
        addresses: Range<u64>,
        rights: Option<Rights>,
    ) -> Result<(), OutOfTables> {
        let mut address = addresses.start / PAGE_BYTES * PAGE_BYTES;
        let end = addresses.end.next_multiple_of(PAGE_BYTES);
        while address < end {
            let large = address % LARGE_PAGE_BYTES == 0 && end - address >= LARGE_PAGE_BYTES;
            let size = if large { LARGE_PAGE_BYTES } else { PAGE_BYTES };
            *self.entry(address, size)? = match rights {
                None => 0,
                Some(rights) => {
                    let size = if large { LARGE } else { 0 };
                    let write = if rights.write { WRITE } else { 0 };
                    let execute = if rights.execute { 0 } else { NO_EXECUTE };
                    address | PRESENT | size | write | execute
                }
            };
            address += size;
        }
        Ok(())
    }

    /// Suit les tables comme le processeur : l'adresse en mémoire, et les droits.
    pub fn translate(&self, address: u64) -> Option<(u64, Rights)> {
        let (mut table, mut covered) = (0, FIRST_COVERED);
        loop {
            let entry = self.tables[table].0[place(address, covered)];
            if entry & PRESENT == 0 {
                return None;
            }
            if covered == PAGE_BYTES || entry & LARGE != 0 {
                let rights = Rights {
                    write: entry & WRITE != 0,
                    execute: entry & NO_EXECUTE == 0,
                };
                return Some(((entry & ADDRESS) + address % covered, rights));
            }
            table = self.table_at(entry);
            covered /= ENTRIES;
        }
    }

    /// Termine la construction. Rend les tables, puis les pages qui n'ont pas servi.
    pub fn finish(self) -> (&'a mut [Page], &'a mut [Page]) {
        self.tables.split_at_mut(self.used)
    }

    /// Entrée qui décrit les `size` octets à partir de `address`. Crée les tables qui y
    /// mènent.
    fn entry(&mut self, address: u64, size: u64) -> Result<&mut u64, OutOfTables> {
        let (mut table, mut covered) = (0, FIRST_COVERED);
        while covered != size {
            table = self.next_table(table, place(address, covered), covered)?;
            covered /= ENTRIES;
        }
        Ok(&mut self.tables[table].0[place(address, covered)])
    }

    /// Table désignée par une entrée. Une grande page devient d'abord 512 petites, avec
    /// les mêmes droits.
    fn next_table(
        &mut self,
        table: usize,
        place: usize,
        covered: u64,
    ) -> Result<usize, OutOfTables> {
        let entry = self.tables[table].0[place];
        if entry & PRESENT != 0 && entry & LARGE == 0 {
            return Ok(self.table_at(entry));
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

    fn add_table(&mut self) -> Result<usize, OutOfTables> {
        let new = self.used;
        self.tables.get_mut(new).ok_or(OutOfTables)?.0.fill(0);
        self.used += 1;
        Ok(new)
    }

    fn table_at(&self, entry: u64) -> usize {
        ((entry & ADDRESS) - address_of(&self.tables[0])) as usize / size_of::<Page>()
    }
}

/// Place d'une adresse dans une table dont chaque entrée décrit `covered` octets.
fn place(address: u64, covered: u64) -> usize {
    (address / covered % ENTRIES) as usize
}

fn address_of(page: &Page) -> u64 {
    ptr::from_ref(page) as u64
}
