//! Carte du micrologiciel et pages libres, comparées à un modèle naïf : l'ensemble des
//! numéros de pages libres, une par une.

mod common;

use std::collections::BTreeSet;

use common::Random;
use origin_system::{FreePages, Kind, MemoryMap, Refused, Region};

/// Plus longue suite de pages libres du modèle.
fn longest_run(free: &BTreeSet<u64>) -> u64 {
    let (mut longest, mut run, mut previous) = (0, 0, None);
    for &page in free {
        let follows = previous.is_some_and(|previous| previous + 1 == page);
        run = if follows { run + 1 } else { 1 };
        longest = longest.max(run);
        previous = Some(page);
    }
    longest
}

#[test]
fn lent_pages_are_free_and_come_back() {
    let mut random = Random(1);
    let mut pages = FreePages::new();
    let mut free: BTreeSet<u64> = (100..160).chain(200..230).collect();
    pages.add(200, 30).expect("première plage");
    pages.add(100, 60).expect("seconde plage");
    let mut lent = Vec::new();
    for step in 0..20_000 {
        if random.below(2) == 0 {
            let wanted = 1 + random.below(12);
            match pages.take(wanted) {
                Some(first) => {
                    for page in first..first + wanted {
                        assert!(free.remove(&page), "étape {step} : page {page} déjà prêtée");
                    }
                    lent.push((first, wanted));
                }
                None => assert!(
                    longest_run(&free) < wanted,
                    "étape {step} : refus injustifié"
                ),
            }
        } else if !lent.is_empty() {
            let (first, count) = lent.swap_remove(random.below(lent.len() as u64) as usize);
            // Une moitié revient avant l'autre : les plages se coupent et se recollent.
            let half = random.below(count + 1);
            pages.add(first + half, count - half).expect("fin rendue");
            pages.add(first, half).expect("début rendu");
            free.extend(first..first + count);
        }
        assert_eq!(pages.total(), free.len() as u64, "étape {step}");
        assert_eq!(pages.largest(), longest_run(&free), "étape {step}");
    }
}

#[test]
fn a_free_page_cannot_be_added_again() {
    let mut pages = FreePages::new();
    pages.add(10, 10).expect("plage neuve");
    for (first, count) in [(10, 10), (12, 3), (5, 6), (19, 1), (0, 100)] {
        assert_eq!(
            pages.add(first, count),
            Err(Refused::AlreadyFree),
            "{first}, {count}"
        );
    }
    assert_eq!((pages.total(), pages.largest()), (10, 10));
}

#[test]
fn too_many_pieces_are_refused_without_losing_the_others() {
    let mut pages = FreePages::new();
    let mut pieces = 0;
    while pages.add(pieces * 2, 1).is_ok() {
        pieces += 1;
        assert!(pieces < 10_000, "la liste devrait être limitée");
    }
    assert_eq!(pages.add(pieces * 2, 1), Err(Refused::TooScattered));
    assert_eq!(pages.total(), pieces);
    // Une page qui complète deux morceaux n'en ajoute pas un, elle en retire un.
    pages.add(1, 1).expect("trou comblé");
    assert_eq!(pages.largest(), 3);
    pages
        .add(pieces * 2, 1)
        .expect("il y a de nouveau une place");
}

#[test]
fn nothing_is_lent_from_nothing() {
    let mut pages = FreePages::new();
    assert_eq!((pages.take(1), pages.take(0)), (None, None));
    pages.add(7, 0).expect("aucune page");
    assert_eq!((pages.total(), pages.largest()), (0, 0));
}

#[test]
fn the_firmware_map_is_read_field_by_field() {
    // Des descripteurs plus longs que les champs connus, comme ceux d'OVMF.
    let descriptor = |kind: u32, start: u64, pages: u64| {
        let mut bytes = [0xEE; 48];
        bytes[0..4].copy_from_slice(&kind.to_le_bytes());
        bytes[8..16].copy_from_slice(&start.to_le_bytes());
        bytes[24..32].copy_from_slice(&pages.to_le_bytes());
        bytes
    };
    let bytes = [
        descriptor(7, 0, 160),
        descriptor(5, 0x7E00000, 16),
        descriptor(2, 0x100000, 1),
        descriptor(0, 0xB0000000, 256),
        descriptor(11, 0xFFC00000, 1024),
    ]
    .concat();
    let regions: Vec<Region> = MemoryMap::new(&bytes, 48).regions().collect();
    let expected = [
        (Kind::Free, 0, 160),
        (Kind::FirmwareCode, 0x7E00, 16),
        (Kind::Occupied, 0x100, 1),
        (Kind::Unusable, 0xB0000, 256),
        (Kind::Device, 0xFFC00, 1024),
    ];
    assert_eq!(
        regions,
        expected.map(|(kind, first, pages)| Region { kind, first, pages })
    );
    assert_eq!(regions[1].addresses(), 0x7E00000..0x7E10000);
}
