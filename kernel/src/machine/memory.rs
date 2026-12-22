//! Mémoire libre, droits de chaque page et pile du noyau.

use core::marker::PhantomData;
use core::ops::{Deref, DerefMut, Range};
use core::sync::atomic::{AtomicU64, Ordering};
use core::{ptr, slice};

use origin_system::{
    AddressSpace, FreePages, Kind, MemoryMap, OutOfTables, PAGE_BYTES, Page, Refused, Rights,
};

use super::{image, interrupts, processor};

/// Mémoire que personne n'utilise. Elle se prête par pages entières.
pub struct Memory {
    free: FreePages,
    /// Toute la mémoire de la machine, en pages, libre ou non.
    total: u64,
}

impl Memory {
    /// # Safety
    ///
    /// `map` doit venir du micrologiciel, déjà parti, et ne servir ici qu'une fois.
    pub(super) unsafe fn new(map: MemoryMap) -> Self {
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
        Memory { free, total }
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
        let first = self.free.take(pages as u64)?;
        let start = ptr::with_exposed_provenance_mut((first * PAGE_BYTES) as usize);
        // SAFETY: le micrologiciel a déclaré ces pages libres et elles viennent de quitter
        // la liste. Personne d'autre n'y accède.
        Some(unsafe { slice::from_raw_parts_mut(start, pages) })
    }

    pub fn give_back(&mut self, pages: &'static mut [Page]) -> Result<(), Refused> {
        self.free
            .add(addresses(pages).start / PAGE_BYTES, pages.len() as u64)
    }

    /// Prête des pages à une valeur, qui s'y construit. Rend `None` s'il n'en reste pas assez.
    pub fn keep<T>(&mut self, make: impl FnOnce() -> T) -> Option<Lent<T>> {
        const { assert!(align_of::<T>() <= align_of::<Page>()) };
        let pages = self.lend(size_of::<T>().div_ceil(size_of::<Page>()))?;
        // SAFETY: ces pages viennent d'être prêtées ici. Elles sont assez grandes et assez
        // alignées pour cette valeur.
        unsafe { pages.as_mut_ptr().cast::<T>().write(make()) };
        Some(Lent {
            pages,
            value: PhantomData,
        })
    }

    /// Détruit une valeur et reprend ses pages.
    pub fn take_back<T>(&mut self, mut lent: Lent<T>) -> Result<(), Refused> {
        let value: *mut T = &mut *lent;
        // SAFETY: `lent` appartient à cette fonction : personne ne reverra cette valeur.
        unsafe { value.drop_in_place() };
        self.give_back(lent.pages)
    }
}

/// Valeur rangée dans ses propres pages. `Memory::take_back` les reprend, sinon elles sont
/// perdues.
#[must_use]
pub struct Lent<T> {
    pages: &'static mut [Page],
    value: PhantomData<T>,
}

impl<T> Deref for Lent<T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: `keep` a écrit cette valeur au début des pages, que rien d'autre ne connaît.
        unsafe { &*self.pages.as_ptr().cast() }
    }
}

impl<T> DerefMut for Lent<T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: comme ci-dessus.
        unsafe { &mut *self.pages.as_mut_ptr().cast() }
    }
}

/// Adresse de la page interdite sous la pile du noyau.
static GUARD: AtomicU64 = AtomicU64::new(0);

/// Une adresse refusée dans cette page signifie que la pile est épuisée.
pub fn guard() -> Range<u64> {
    let start = GUARD.load(Ordering::Relaxed);
    start..start + PAGE_BYTES
}

/// Fixe les droits de chaque page et prépare la pile du noyau. Renvoie le haut de cette
/// pile, que le noyau n'utilise pas encore.
pub(super) fn protect(memory: &mut Memory, map: MemoryMap, screen: Option<Range<u64>>) -> u64 {
    const STACK_PAGES: usize = 32;
    const TABLE_PAGES: usize = 256;
    let stack = memory.lend(1 + STACK_PAGES);
    let stack = addresses(stack.expect("pas assez de mémoire pour la pile"));
    GUARD.store(stack.start, Ordering::Relaxed);
    let tables = memory.lend(TABLE_PAGES);
    let tables = tables.expect("pas assez de mémoire pour les tables de pages");
    let (tables, unused) = describe(tables, map, screen).expect("mémoire en trop de morceaux");
    // SAFETY: ces tables donnent accès au noyau, à la pile du micrologiciel qu'il utilise
    // encore, et à toute la mémoire prêtée. Plus rien ne les modifiera.
    unsafe { processor::use_tables(addresses(tables).start) };
    memory
        .give_back(unused)
        .expect("ces pages viennent d'être prêtées");
    stack.end
}

/// Décrit la machine page par page. Le dernier droit donné à une page l'emporte.
fn describe(
    tables: &'static mut [Page],
    map: MemoryMap,
    screen: Option<Range<u64>>,
) -> Result<(&'static mut [Page], &'static mut [Page]), OutOfTables> {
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
