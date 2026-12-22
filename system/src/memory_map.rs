//! Carte de la mémoire remise par le micrologiciel.

use core::ops::Range;

use crate::PAGE_BYTES;

/// Suite de descripteurs. Leur taille est donnée par le micrologiciel, qui a le droit
/// d'ajouter des champs à la fin de chacun.
#[derive(Clone, Copy)]
pub struct MemoryMap<'a> {
    bytes: &'a [u8],
    descriptor_bytes: usize,
}

/// Pages qui se suivent et servent à la même chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub kind: Kind,
    /// Numéro de la première page.
    pub first: u64,
    pub pages: u64,
}

/// Usage d'une région une fois le micrologiciel écarté.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Free,
    /// Code que le noyau peut encore appeler, pour éteindre la machine par exemple.
    FirmwareCode,
    /// Le noyau lui-même, ou des données qu'il peut avoir à lire.
    Occupied,
    /// Appareil qui répond à des adresses. Ce n'est pas de la mémoire.
    Device,
    /// Rien qui puisse servir.
    Unusable,
}

/// Taille des champs connus d'un descripteur.
const KNOWN_BYTES: usize = 40;
const TYPE_AT: usize = 0;
const START_AT: usize = 8;
const PAGE_COUNT_AT: usize = 24;

impl<'a> MemoryMap<'a> {
    pub fn new(bytes: &'a [u8], descriptor_bytes: usize) -> Self {
        assert!(
            descriptor_bytes >= KNOWN_BYTES,
            "descripteurs de {descriptor_bytes} octets"
        );
        MemoryMap {
            bytes,
            descriptor_bytes,
        }
    }

    pub fn regions(self) -> impl Iterator<Item = Region> + 'a {
        let descriptors = self.bytes.chunks_exact(self.descriptor_bytes);
        descriptors.map(|bytes| Region {
            kind: Kind::of(u32::from_le_bytes(field(bytes, TYPE_AT))),
            first: u64::from_le_bytes(field(bytes, START_AT)) / PAGE_BYTES,
            pages: u64::from_le_bytes(field(bytes, PAGE_COUNT_AT)),
        })
    }
}

impl Region {
    pub fn addresses(&self) -> Range<u64> {
        self.first * PAGE_BYTES..(self.first + self.pages) * PAGE_BYTES
    }
}

impl Kind {
    /// Types numérotés par la spécification UEFI.
    fn of(number: u32) -> Self {
        match number {
            // Noyau chargé, micrologiciel parti ou encore utile, tables ACPI.
            1..=4 | 6 | 9 | 10 => Kind::Occupied,
            5 => Kind::FirmwareCode,
            7 => Kind::Free,
            11 => Kind::Device,
            _ => Kind::Unusable,
        }
    }
}

/// Champ de `N` octets placé en `at`, dans un descripteur de taille déjà contrôlée.
fn field<const N: usize>(descriptor: &[u8], at: usize) -> [u8; N] {
    let mut value = [0; N];
    value.copy_from_slice(&descriptor[at..at + N]);
    value
}
