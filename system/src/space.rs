//! Mémoire d'un programme sans droits : ce qu'il voit, à quelle adresse, et ce qu'il peut y
//! faire.
//!
//! Tous les programmes voient les mêmes adresses. Derrière, chacun a ses propres pages, sauf
//! le code et les constantes de l'exécuteur, que personne ne peut modifier.

use core::ops::Range;

use crate::executable::{Defect, Executable, MAX_SECTIONS, Section};
use crate::{AddressSpace, MapError, PAGE_BYTES, Page, Rights};

/// Première adresse d'un programme, bien au-delà de toute mémoire.
pub const PROGRAM_START: u64 = 0x4000_0000_0000;
/// Sa pile. La page suivante reste absente.
pub const PROGRAM_STACK: Range<u64> =
    PROGRAM_START + 0x10_0000 - STACK_PAGES as u64 * PAGE_BYTES..PROGRAM_START + 0x10_0000;
const STACK_PAGES: usize = 5;
/// Page absente sous sa pile. Y toucher, c'est l'avoir épuisée.
pub const PROGRAM_GUARD: Range<u64> = PROGRAM_STACK.start - PAGE_BYTES..PROGRAM_STACK.start;
/// Copie du fichier NOVA à exécuter.
const FILE_START: u64 = PROGRAM_STACK.end + PAGE_BYTES;

/// Fichier d'exécuteur accepté. Il attend des pages pour s'installer.
pub struct Candidate<'a>(Executable<'a>);

impl<'a> Candidate<'a> {
    pub fn read(file: &'a [u8]) -> Result<Self, Defect> {
        Executable::read(file, PROGRAM_START..PROGRAM_GUARD.start).map(Candidate)
    }

    /// Pages dont `settle` a besoin.
    pub fn pages(&self) -> usize {
        let parts = self.0.sections().filter(|part| !part.rights.write);
        parts.map(|part| part.pages).sum()
    }

    /// Range dans ces pages ce que tous les programmes partageront. `kernel` est la première
    /// table du noyau, qui ne changera plus. Refuse si le noyau utilise leurs adresses.
    pub fn settle(self, pages: &'a mut [Page], kernel: &'a Page) -> Result<Runner<'a>, MapError> {
        AddressSpace::check_unused(kernel, PROGRAM_START)?;
        let mut rest = &mut *pages;
        for part in self.0.sections().filter(|part| !part.rights.write) {
            let (own, others) = rest.split_at_mut(part.pages);
            fill(own, part.content);
            rest = others;
        }
        Ok(Runner {
            executable: self.0,
            shared: pages,
            kernel,
        })
    }
}

/// Exécuteur prêt à servir.
pub struct Runner<'a> {
    executable: Executable<'a>,
    /// Ses sections que personne ne modifie, dans l'ordre du fichier.
    shared: &'a [Page],
    kernel: &'a Page,
}

impl<'a> Runner<'a> {
    /// Pages dont `prepare` a besoin pour un fichier NOVA de cette taille.
    pub fn pages_for(&self, file_bytes: usize) -> usize {
        let parts = self.executable.sections().filter(|part| part.rights.write);
        let written: usize = parts.map(|part| part.pages).sum();
        tables_for(file_bytes) + written + STACK_PAGES + pages_of(file_bytes)
    }

    /// Prépare la mémoire d'un programme qui exécutera `file`. Rien de ce que ces pages
    /// contenaient n'y reste.
    pub fn prepare(&self, pages: &'a mut [Page], file: &[u8]) -> Space<'a> {
        const ENOUGH: &str = "compte exact des pages, adresses inutilisées par le noyau";
        let (tables, own) = pages.split_at_mut(tables_for(file.len()));
        let mut space = AddressSpace::beside(self.kernel, tables).expect(ENOUGH);
        let stack = Section {
            start: PROGRAM_STACK.start,
            pages: STACK_PAGES,
            rights: Rights::WRITE,
            content: &[],
        };
        let copy = Section {
            start: FILE_START,
            pages: pages_of(file.len()),
            rights: Rights::READ,
            content: file,
        };
        let sections = self.executable.sections();
        let parts = sections.map(|part| (*part, !part.rights.write));
        let parts = parts.chain([(stack, false), (copy, false)]);
        let mut areas = [Area::EMPTY; MAX_SECTIONS + 2];
        let (mut next_own, mut next_shared) = (0, 0);
        for (area, (part, shared)) in areas.iter_mut().zip(parts) {
            let next = if shared {
                &mut next_shared
            } else {
                &mut next_own
            };
            let place = *next..*next + part.pages;
            *next = place.end;
            *area = Area {
                addresses: part.addresses(),
                first: place.start,
                shared,
            };
            let pages = if shared {
                &self.shared[place]
            } else {
                fill(&mut own[place.clone()], part.content);
                &own[place]
            };
            space.show(part.start, pages, part.rights).expect(ENOUGH);
        }
        let (tables, _) = space.finish();
        Space {
            tables,
            own,
            shared: self.shared,
            areas,
            start: Start {
                instruction: self.executable.entry,
                // Comme après un appel : le processeur veut cet alignement, et l'adresse de
                // retour est nulle.
                stack: PROGRAM_STACK.end - size_of::<u64>() as u64,
                file: FILE_START,
                file_bytes: file.len() as u64,
            },
        }
    }
}

/// Mémoire d'un programme.
pub struct Space<'a> {
    tables: &'a mut [Page],
    /// Pages de ce programme et de lui seul.
    own: &'a mut [Page],
    shared: &'a [Page],
    areas: [Area; MAX_SECTIONS + 2],
    /// Où il commence.
    pub start: Start,
}

/// Registres d'un programme à sa première instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub instruction: u64,
    pub stack: u64,
    /// Adresse du fichier à exécuter, puis son nombre d'octets.
    pub file: u64,
    pub file_bytes: u64,
}

/// Pages qui se suivent chez le programme et en mémoire.
#[derive(Clone)]
struct Area {
    addresses: Range<u64>,
    /// Rang de la première, parmi celles de l'exécuteur ou celles du programme.
    first: usize,
    shared: bool,
}

impl Area {
    const EMPTY: Self = Area {
        addresses: 0..0,
        first: 0,
        shared: false,
    };
}

impl<'a> Space<'a> {
    /// Première de ses tables de pages.
    pub fn first_table(&self) -> &Page {
        &self.tables[0]
    }

    /// Octet qu'il a le droit de lire à cette adresse.
    pub fn read(&self, address: u64) -> Option<u8> {
        const WORD: usize = size_of::<u64>();
        let mut areas = self.areas.iter();
        let area = areas.find(|area| area.addresses.contains(&address))?;
        let offset = (address - area.addresses.start) as usize;
        let pages = if area.shared { self.shared } else { &*self.own };
        let page = pages.get(area.first + offset / size_of::<Page>())?;
        let word = page.0[offset % size_of::<Page>() / WORD];
        Some(word.to_ne_bytes()[offset % WORD])
    }

    /// Rend toutes ses pages.
    pub fn into_pages(self) -> [&'a mut [Page]; 2] {
        [self.tables, self.own]
    }
}

fn pages_of(bytes: usize) -> usize {
    bytes.div_ceil(size_of::<Page>())
}

/// Tables d'un programme : une par étage, et une de plus par tranche entamée de 2 Mio.
fn tables_for(file_bytes: usize) -> usize {
    const UPPER_STAGES: usize = 3;
    const COVERED: usize = 512 * size_of::<Page>();
    let before_file = (FILE_START - PROGRAM_START) as usize;
    UPPER_STAGES + (before_file + file_bytes).div_ceil(COVERED)
}

/// Copie ces octets au début des pages, et des zéros dans tout le reste.
fn fill(pages: &mut [Page], content: &[u8]) {
    const WORD: usize = size_of::<u64>();
    let mut chunks = content.chunks(WORD);
    for word in pages.iter_mut().flat_map(|page| &mut page.0) {
        let mut bytes = [0; WORD];
        if let Some(chunk) = chunks.next() {
            bytes[..chunk.len()].copy_from_slice(chunk);
        }
        *word = u64::from_ne_bytes(bytes);
    }
}
