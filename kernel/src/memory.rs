//! Carte de la mémoire remise par le micrologiciel.

/// Suite de descripteurs. Leur taille est donnée par le micrologiciel, qui a le droit
/// d'en ajouter à la fin de chacun.
pub struct MemoryMap {
    bytes: &'static [u8],
    descriptor_bytes: usize,
}

/// Taille des champs connus d'un descripteur.
const KNOWN_BYTES: usize = 40;
const TYPE_AT: usize = 0;
const PAGE_COUNT_AT: usize = 24;

const CONVENTIONAL: u32 = 7;
const KIB_PER_PAGE: u64 = 4;

impl MemoryMap {
    pub fn new(bytes: &'static [u8], descriptor_bytes: usize) -> Self {
        assert!(
            descriptor_bytes >= KNOWN_BYTES,
            "descripteurs de {descriptor_bytes} octets"
        );
        MemoryMap {
            bytes,
            descriptor_bytes,
        }
    }

    /// Mémoire que le micrologiciel déclare libre, en Kio.
    pub fn free_kib(&self) -> u64 {
        let descriptors = self.bytes.chunks_exact(self.descriptor_bytes);
        let free =
            descriptors.filter(|bytes| u32::from_le_bytes(field(bytes, TYPE_AT)) == CONVENTIONAL);
        free.map(|bytes| u64::from_le_bytes(field(bytes, PAGE_COUNT_AT)) * KIB_PER_PAGE)
            .sum()
    }
}

/// Champ de `N` octets placé en `at`, dans un descripteur de taille déjà contrôlée.
fn field<const N: usize>(descriptor: &[u8], at: usize) -> [u8; N] {
    let mut value = [0; N];
    value.copy_from_slice(&descriptor[at..at + N]);
    value
}
