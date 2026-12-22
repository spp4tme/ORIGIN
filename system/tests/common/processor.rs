//! Processeur de papier. Il suit les tables de pages comme le décrit son manuel, sans rien
//! reprendre du code qui les écrit.

use std::collections::HashMap;

use origin_system::Page;

/// Mémoire que ce processeur sait lire : des pages, chacune à sa vraie adresse.
pub struct Processor<'a>(HashMap<u64, &'a Page>);

/// Où mène une adresse, et ce qui y est permis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    pub memory: u64,
    pub write: bool,
    pub execute: bool,
    /// Ouvert au niveau 3, et pas seulement au noyau.
    pub user: bool,
}

pub fn address(page: &Page) -> u64 {
    std::ptr::from_ref(page) as u64
}

impl<'a> Processor<'a> {
    pub fn with(memory: impl IntoIterator<Item = &'a Page>) -> Self {
        Processor(
            memory
                .into_iter()
                .map(|page| (address(page), page))
                .collect(),
        )
    }

    /// Suit `virtual_address` depuis la table `first`. Un droit n'existe que si chaque étage
    /// l'accorde.
    pub fn follow(&self, first: &Page, virtual_address: u64) -> Option<Access> {
        let bit = |entry: u64, number: u32| entry >> number & 1 == 1;
        let mut access = Access {
            memory: address(first),
            write: true,
            execute: true,
            user: true,
        };
        for shift in [39, 30, 21, 12] {
            let table = self
                .0
                .get(&access.memory)
                .expect("table hors de la mémoire");
            let entry = table.0[(virtual_address >> shift) as usize % 512];
            if !bit(entry, 0) {
                return None;
            }
            access.write &= bit(entry, 1);
            access.user &= bit(entry, 2);
            access.execute &= !bit(entry, 63);
            access.memory = entry & 0x000F_FFFF_FFFF_F000;
            if shift == 12 || bit(entry, 7) {
                assert!(shift <= 21, "page d'un Gio, jamais demandée");
                access.memory += virtual_address % (1 << shift);
                return Some(access);
            }
        }
        unreachable!()
    }
}
