//! Mémoire libre, droits de chaque page et pile du noyau.

use core::ops::Range;
use core::sync::atomic::{AtomicU64, Ordering};
use core::{ptr, slice};

use origin_system::{
    AddressSpace, FreePages, Kind, MapError, MemoryMap, PAGE_BYTES, Page, Refused, Rights,
};

use super::{image, interrupts, processor};

/// Mémoire que personne n'utilise. Elle se prête par pages entières.
pub struct Memory {
    free: FreePages,
    /// Toute la mémoire de la machine, en pages, libre ou non.
    total: u64,
    /// Première des tables de pages du noyau.
    kernel: &'static Page,
}

impl Memory {
    /// Prend la mémoire libre, fixe les droits de chaque page et prépare la pile du noyau.
    /// Rend aussi le haut de cette pile, que le noyau n'utilise pas encore.
    ///
    /// # Safety
    ///
    /// `map` doit venir du micrologiciel, déjà parti, et ne servir ici qu'une fois.
    pub(super) unsafe fn open(map: MemoryMap, screen: Option<Range<u64>>) -> (Self, u64) {
        let mut free = FreePages::new();
        for region in map.regions().filter(|region| region.kind == Kind::Free) {
            // La page zéro ne se prête pas : une adresse nulle est toujours une erreur.
            let first = region.first.max(1);
            let pages = (region.first + region.pages).saturating_sub(first);
            // Refusée, une région est perdue, sans autre conséquence.
            let _ = free.add(first, pages);
        }
        let memory = map
            .regions()
            .filter(|region| !matches!(region.kind, Kind::Device | Kind::Unusable));
        let total = memory.map(|region| region.pages).sum();
        let (kernel, stack) = protect(&mut free, map, screen);
        let memory = Memory {
            free,
            total,
            kernel,
        };
        (memory, stack)
    }

    /// Première des tables de pages du noyau. Plus rien ne les modifie.
    pub fn kernel(&self) -> &'static Page {
        self.kernel
    }

    pub fn total_kib(&self) -> u64 {
        self.total * PAGE_BYTES / 1024
    }

    pub fn free_kib(&self) -> u64 {
        self.free.total() * PAGE_BYTES / 1024
    }

    /// Plus grand prêt possible, en pages.
    pub fn largest(&self) -> usize {
        self.free.largest() as usize
    }

    /// Prête des pages qui se suivent. Leur contenu est quelconque.
    pub fn lend(&mut self, pages: usize) -> Option<&'static mut [Page]> {
        lend(&mut self.free, pages)
    }

    pub fn give_back(&mut self, pages: &'static mut [Page]) -> Result<(), Refused> {
        self.free
            .add(addresses(pages).start / PAGE_BYTES, pages.len() as u64)
    }
}

/// Retire des pages de la liste des pages libres.
fn lend(free: &mut FreePages, pages: usize) -> Option<&'static mut [Page]> {
    let first = free.take(pages as u64)?;
    let start = ptr::with_exposed_provenance_mut((first * PAGE_BYTES) as usize);
    // SAFETY: le micrologiciel a déclaré ces pages libres et elles viennent de quitter la
    // liste. Personne d'autre n'y accède.
    Some(unsafe { slice::from_raw_parts_mut(start, pages) })
}

/// Adresse de la page interdite sous la pile du noyau.
static GUARD: AtomicU64 = AtomicU64::new(0);

/// Une adresse refusée dans cette page signifie que la pile est épuisée.
pub fn guard() -> Range<u64> {
    let start = GUARD.load(Ordering::Relaxed);
    start..start + PAGE_BYTES
}

/// Fixe les droits de chaque page et prépare la pile du noyau. Rend la première des tables,
/// puis le haut de la pile.
fn protect(
    free: &mut FreePages,
    map: MemoryMap,
    screen: Option<Range<u64>>,
) -> (&'static Page, u64) {
    const STACK_PAGES: usize = 32;
    const TABLE_PAGES: usize = 256;
    let stack = lend(free, 1 + STACK_PAGES);
    let stack = addresses(stack.expect("pas assez de mémoire pour la pile"));
    GUARD.store(stack.start, Ordering::Relaxed);
    let tables = lend(free, TABLE_PAGES);
    let tables = tables.expect("pas assez de mémoire pour les tables de pages");
    let (tables, unused) = describe(tables, map, screen).expect("mémoire en trop de morceaux");
    // SAFETY: ces tables donnent accès au noyau, à la pile du micrologiciel qu'il utilise
    // encore, et à toute la mémoire prêtée. Plus rien ne les modifiera.
    unsafe { processor::use_tables(addresses(tables).start) };
    let unused = addresses(unused);
    free.add(
        unused.start / PAGE_BYTES,
        (unused.end - unused.start) / PAGE_BYTES,
    )
    .expect("ces pages viennent d'être prêtées");
    (&tables[0], stack.end)
}

/// Décrit la machine page par page. Le dernier droit donné à une page l'emporte.
fn describe(
    tables: &'static mut [Page],
    map: MemoryMap,
    screen: Option<Range<u64>>,
) -> Result<(&'static mut [Page], &'static mut [Page]), MapError> {
    let mut space = AddressSpace::new(tables)?;
    for region in map.regions() {
        let rights = match region.kind {
            Kind::Unusable => None,
            // Le micrologiciel range les variables de ses services à côté de leur code.
            Kind::FirmwareCode => Some(Rights::ALL),
            Kind::Free | Kind::Occupied | Kind::Device => Some(Rights::WRITE),
        };
        space.set(region.addresses(), rights)?;
    }
    space.set(image::addresses(), Some(Rights::READ))?;
    for (addresses, rights) in image::sections() {
        space.set(addresses, Some(rights))?;
    }
    for device in [interrupts::local_controller(), screen]
        .into_iter()
        .flatten()
    {
        space.set(device, Some(Rights::WRITE))?;
    }
    space.set(guard(), None)?;
    space.set(0..PAGE_BYTES, None)?;
    Ok(space.finish())
}

fn addresses(pages: &[Page]) -> Range<u64> {
    let Range { start, end } = pages.as_ptr_range();
    start as u64..end as u64
}
