//! Tables de pages, comparées à un modèle naïf : les droits de chaque page, une par une.

mod common;

use std::collections::BTreeMap;

use common::Random;
use origin_system::{AddressSpace, OutOfTables, PAGE_BYTES, Page, Rights};

const RIGHTS: [Option<Rights>; 5] = [
    None,
    Some(Rights::READ),
    Some(Rights::WRITE),
    Some(Rights::EXECUTE),
    Some(Rights::ALL),
];

/// Pages décrites par une table du dernier étage : une grande page.
const LARGE: u64 = 512;

fn tables(count: usize) -> Vec<Page> {
    // Un reste d'ancien contenu ne doit donner aucun droit.
    (0..count).map(|_| Page([u64::MAX; 512])).collect()
}

fn addresses(first: u64, pages: u64) -> std::ops::Range<u64> {
    first * PAGE_BYTES..(first + pages) * PAGE_BYTES
}

#[test]
fn every_page_gets_the_last_rights_it_was_given() {
    // Trois zones : au début, à cheval sur deux tables de chaque étage, et très haut.
    for (seed, zone) in [(1, 0), (2, LARGE * LARGE * LARGE - 3 * LARGE), (3, 1 << 35)] {
        let mut random = Random(seed);
        let mut tables = tables(600);
        let mut space = AddressSpace::new(&mut tables).expect("première table");
        let mut model = BTreeMap::new();
        let width = 6 * LARGE;
        for step in 0..300 {
            // Souvent des grandes pages entières, seules à prendre l'autre chemin.
            let grain = if random.below(3) == 0 { LARGE } else { 1 };
            let first = zone + random.below(width / grain) * grain;
            let pages = (1 + random.below(3)) * grain;
            let rights = RIGHTS[random.below(5) as usize];
            space
                .set(addresses(first, pages), rights)
                .expect("assez de tables");
            model.extend((first..first + pages).map(|page| (page, rights)));
            for page in [first, first + pages - 1, zone + random.below(width)] {
                let inside = page * PAGE_BYTES + random.below(PAGE_BYTES);
                let expected = model.get(&page).copied().flatten();
                assert_eq!(
                    space.translate(inside),
                    expected.map(|r| (inside, r)),
                    "étape {step}, {inside:#x}"
                );
            }
        }
        for page in zone.saturating_sub(10)..zone + width + 3 * LARGE + 10 {
            let address = page * PAGE_BYTES;
            let expected = model.get(&page).copied().flatten();
            assert_eq!(
                space.translate(address),
                expected.map(|r| (address, r)),
                "{address:#x}"
            );
        }
    }
}

#[test]
fn a_partial_page_is_covered_entirely() {
    let mut tables = tables(8);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    space
        .set(0x1FFF..0x3001, Some(Rights::READ))
        .expect("assez de tables");
    let covered = |address| space.translate(address).is_some();
    assert_eq!(
        [0xFFF, 0x1000, 0x3FFF, 0x4000].map(covered),
        [false, true, true, false]
    );
}

#[test]
fn large_pages_save_tables_and_split_when_needed() {
    let mut tables = tables(8);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    let gibibyte = addresses(0, LARGE * LARGE);
    space
        .set(gibibyte.clone(), Some(Rights::WRITE))
        .expect("trois tables suffisent");
    space
        .set(addresses(700, 1), None)
        .expect("une de plus pour la grande page coupée");
    for page in [699, 701, 1023, 1024] {
        let address = page * PAGE_BYTES;
        assert_eq!(space.translate(address), Some((address, Rights::WRITE)));
    }
    assert_eq!(space.translate(700 * PAGE_BYTES), None);
    let (used, unused) = space.finish();
    assert_eq!((used.len(), unused.len()), (4, 4));
}

#[test]
fn running_out_of_tables_is_an_error() {
    assert!(AddressSpace::new(&mut []).is_err());
    let mut tables = tables(3);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    assert_eq!(
        space.set(addresses(0, 1), Some(Rights::READ)),
        Err(OutOfTables)
    );
}

/// Les bits que lit le processeur, d'après son manuel : présent, écriture, grande page,
/// exécution interdite.
#[test]
fn entries_have_the_bits_the_processor_expects() {
    let mut tables = tables(8);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    space
        .set(addresses(512, 512), Some(Rights::WRITE))
        .expect("grande page");
    space
        .set(addresses(3, 1), Some(Rights::READ))
        .expect("page de constantes");
    space
        .set(addresses(4, 1), Some(Rights::EXECUTE))
        .expect("page de code");
    let (used, _) = space.finish();
    let address = |table: usize| std::ptr::from_ref(&used[table]) as u64;
    assert_eq!(address(0) % PAGE_BYTES, 0);
    assert_eq!(used[0].0[0], address(1) | 0b11);
    assert_eq!(used[1].0[0], address(2) | 0b11);
    assert_eq!(used[2].0[1], 0x8000_0000_0020_0083);
    assert_eq!(used[2].0[0], address(3) | 0b11);
    assert_eq!(used[3].0[2..6], [0, 0x8000_0000_0000_3001, 0x4001, 0]);
}
