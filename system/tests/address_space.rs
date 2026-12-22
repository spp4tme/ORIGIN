//! Tables de pages, relues par un processeur de papier et comparées à un modèle naïf : les
//! droits de chaque page, une par une.

mod common;

use std::collections::BTreeMap;
use std::ops::Range;

use common::Random;
use common::processor::{Access, Processor, address};
use origin_system::{AddressSpace, MapError, PAGE_BYTES, Page, Rights};

const RIGHTS: [Option<Rights>; 5] = [
    None,
    Some(Rights::READ),
    Some(Rights::WRITE),
    Some(Rights::EXECUTE),
    Some(Rights::ALL),
];

/// Pages décrites par une table du dernier étage : une grande page.
const LARGE: u64 = 512;
/// Première page d'une zone que le noyau n'utilise pas.
const OUTSIDE: u64 = 1 << 34;

/// Des pages qui ont déjà servi. Un reste d'ancien contenu ne doit donner aucun droit.
fn used_pages(count: usize) -> Vec<Page> {
    (0..count).map(|_| Page([u64::MAX; 512])).collect()
}

fn addresses(first: u64, pages: u64) -> Range<u64> {
    first * PAGE_BYTES..(first + pages) * PAGE_BYTES
}

/// Ce que le noyau peut faire à la page `page`, qui mène à elle-même.
fn for_kernel(page: u64, rights: Rights) -> Access {
    Access {
        memory: page * PAGE_BYTES,
        write: rights.write,
        execute: rights.execute,
        user: false,
    }
}

/// Droits de chaque page dans un modèle naïf.
type Model = BTreeMap<u64, Option<Rights>>;

/// Donne au hasard des droits à des pages de `zone`, dans les tables et dans le modèle.
fn scatter(space: &mut AddressSpace, model: &mut Model, random: &mut Random, zone: Range<u64>) {
    for _ in 0..300 {
        // Souvent des grandes pages entières, seules à prendre l'autre chemin.
        let grain = if random.below(3) == 0 { LARGE } else { 1 };
        let first = zone.start + random.below((zone.end - zone.start) / grain) * grain;
        let pages = (1 + random.below(3)) * grain;
        let rights = RIGHTS[random.below(5) as usize];
        space
            .set(addresses(first, pages), rights)
            .expect("assez de tables");
        model.extend((first..first + pages).map(|page| (page, rights)));
    }
}

#[test]
fn every_page_gets_the_last_rights_it_was_given() {
    // Trois zones : au début, à cheval sur deux tables de chaque étage, et très haut.
    for (seed, start) in [(1, 0), (2, LARGE * LARGE * LARGE - 3 * LARGE), (3, 1 << 35)] {
        let (mut random, mut model) = (Random(seed), Model::new());
        let mut tables = used_pages(600);
        let mut space = AddressSpace::new(&mut tables).expect("première table");
        let zone = start..start + 6 * LARGE;
        scatter(&mut space, &mut model, &mut random, zone.clone());
        let (tables, _) = space.finish();
        let processor = Processor::with(&*tables);
        for page in zone.start.saturating_sub(10)..zone.end + 3 * LARGE + 10 {
            let expected = model.get(&page).copied().flatten();
            assert_eq!(
                processor.follow(&tables[0], page * PAGE_BYTES),
                expected.map(|rights| for_kernel(page, rights)),
                "page {page:#x}"
            );
        }
        let inside = processor.follow(&tables[0], zone.start * PAGE_BYTES + 0x123);
        let page = model.get(&zone.start).copied().flatten();
        assert_eq!(
            inside.map(|access| access.memory),
            page.map(|_| zone.start * PAGE_BYTES + 0x123)
        );
    }
}

#[test]
fn a_program_only_reaches_the_pages_it_was_shown() {
    for seed in 1..=20 {
        let (mut random, mut model) = (Random(seed), Model::new());
        let mut kernel_tables = used_pages(400);
        let mut kernel = AddressSpace::new(&mut kernel_tables).expect("première table");
        scatter(&mut kernel, &mut model, &mut random, 0..6 * LARGE);
        let (kernel_tables, _) = kernel.finish();
        let before: Vec<_> = kernel_tables.iter().map(|table| table.0).collect();

        // Deux programmes, aux mêmes adresses, chacun avec ses pages.
        let mut programs = [0, 1].map(|_| (used_pages(40), used_pages(60)));
        let mut shown = [BTreeMap::new(), BTreeMap::new()];
        for ((tables, pages), shown) in programs.iter_mut().zip(&mut shown) {
            let mut space = AddressSpace::beside(&kernel_tables[0], tables).expect("tables");
            for _ in 0..30 {
                let first = OUTSIDE + random.below(3 * LARGE);
                let from = random.below(50) as usize;
                let pages = &pages[from..from + 1 + random.below(10) as usize];
                let rights = RIGHTS[1 + random.below(4) as usize].expect("un droit");
                space
                    .show(first * PAGE_BYTES, pages, rights)
                    .expect("assez de tables");
                for (page, target) in (first..).zip(pages) {
                    let access = Access {
                        user: true,
                        ..for_kernel(address(target) / PAGE_BYTES, rights)
                    };
                    shown.insert(page, access);
                }
            }
        }

        let after: Vec<_> = kernel_tables.iter().map(|table| table.0).collect();
        assert_eq!(
            before, after,
            "suite {seed} : les tables du noyau ont changé"
        );
        for ((tables, _), shown) in programs.iter().zip(&shown) {
            let processor = Processor::with(tables.iter().chain(&*kernel_tables));
            for page in 0..9 * LARGE {
                let expected = model.get(&page).copied().flatten();
                assert_eq!(
                    processor.follow(&tables[0], page * PAGE_BYTES),
                    expected.map(|rights| for_kernel(page, rights)),
                    "suite {seed}, page du noyau {page:#x}"
                );
            }
            for page in OUTSIDE - 10..OUTSIDE + 4 * LARGE {
                assert_eq!(
                    processor.follow(&tables[0], page * PAGE_BYTES).as_ref(),
                    shown.get(&page),
                    "suite {seed}, page du programme {page:#x}"
                );
            }
        }
    }
}

#[test]
fn a_program_cannot_be_given_a_kernel_address() {
    let mut kernel_tables = used_pages(8);
    let mut kernel = AddressSpace::new(&mut kernel_tables).expect("première table");
    kernel
        .set(addresses(3, 1), Some(Rights::WRITE))
        .expect("assez de tables");
    let (kernel_tables, _) = kernel.finish();
    let (mut tables, pages) = (used_pages(8), used_pages(1));
    let mut space = AddressSpace::beside(&kernel_tables[0], &mut tables).expect("tables");
    // Même une page que le noyau n'utilise pas, si elle passe par une de ses tables.
    for page in [3, 4, LARGE, LARGE * LARGE - 1] {
        assert_eq!(
            space.show(page * PAGE_BYTES, &pages, Rights::READ),
            Err(MapError::KernelAddress)
        );
        assert_eq!(
            space.set(addresses(page, 1), None),
            Err(MapError::KernelAddress)
        );
    }
    let (used, _) = space.finish();
    assert_eq!(used.len(), 1);
    let processor = Processor::with(used.iter().chain(&*kernel_tables));
    assert_eq!(
        processor.follow(&used[0], 3 * PAGE_BYTES),
        Some(for_kernel(3, Rights::WRITE))
    );
    assert_eq!(processor.follow(&used[0], 4 * PAGE_BYTES), None);
}

#[test]
fn a_partial_page_is_covered_entirely() {
    let mut tables = used_pages(8);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    space
        .set(0x1FFF..0x3001, Some(Rights::READ))
        .expect("assez de tables");
    let (tables, _) = space.finish();
    let processor = Processor::with(&*tables);
    let covered = |address| processor.follow(&tables[0], address).is_some();
    assert_eq!(
        [0xFFF, 0x1000, 0x3FFF, 0x4000].map(covered),
        [false, true, true, false]
    );
}

#[test]
fn large_pages_save_tables_and_split_when_needed() {
    let mut tables = used_pages(8);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    space
        .set(addresses(0, LARGE * LARGE), Some(Rights::WRITE))
        .expect("trois tables suffisent");
    space
        .set(addresses(700, 1), None)
        .expect("une de plus pour la grande page coupée");
    let (used, unused) = space.finish();
    assert_eq!((used.len(), unused.len()), (4, 4));
    let processor = Processor::with(&*used);
    for page in [699, 701, 1023, 1024] {
        assert_eq!(
            processor.follow(&used[0], page * PAGE_BYTES),
            Some(for_kernel(page, Rights::WRITE))
        );
    }
    assert_eq!(processor.follow(&used[0], 700 * PAGE_BYTES), None);
}

#[test]
fn running_out_of_tables_is_an_error() {
    assert!(AddressSpace::new(&mut []).is_err());
    let mut tables = used_pages(3);
    let mut space = AddressSpace::new(&mut tables).expect("première table");
    assert_eq!(
        space.set(addresses(0, 1), Some(Rights::READ)),
        Err(MapError::OutOfTables)
    );
    let (mut tables, kernel) = (used_pages(3), Page::EMPTY);
    let mut space = AddressSpace::beside(&kernel, &mut tables).expect("première table");
    assert_eq!(
        space.show(OUTSIDE * PAGE_BYTES, &used_pages(1), Rights::READ),
        Err(MapError::OutOfTables)
    );
}

/// Les bits que lit le processeur, d'après son manuel : présent, écriture, niveau 3, grande
/// page, exécution interdite.
#[test]
fn entries_have_the_bits_the_processor_expects() {
    let mut tables = used_pages(8);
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
    assert_eq!(address(&used[0]) % PAGE_BYTES, 0);
    assert_eq!(used[0].0[0], address(&used[1]) | 0b11);
    assert_eq!(used[1].0[0], address(&used[2]) | 0b11);
    assert_eq!(used[2].0[1], 0x8000_0000_0020_0083);
    assert_eq!(used[2].0[0], address(&used[3]) | 0b11);
    assert_eq!(used[3].0[2..6], [0, 0x8000_0000_0000_3001, 0x4001, 0]);

    let (mut tables, page) = (used_pages(4), Page::EMPTY);
    let mut space = AddressSpace::beside(&used[0], &mut tables).expect("première table");
    space
        .show(1 << 46, std::slice::from_ref(&page), Rights::READ)
        .expect("page de programme");
    let (own, _) = space.finish();
    assert_eq!(own[0].0[0], used[0].0[0]);
    assert_eq!(own[0].0[128], address(&own[1]) | 0b111);
    assert_eq!(own[1].0[0], address(&own[2]) | 0b111);
    assert_eq!(own[2].0[0], address(&own[3]) | 0b111);
    assert_eq!(own[3].0[0], 0x8000_0000_0000_0005 | address(&page));
}
