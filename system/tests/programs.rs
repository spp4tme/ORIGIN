//! Programmes sans droits : le fichier de l'exécuteur, la mémoire de chacun, leurs demandes et
//! leurs fautes. La référence est un processeur de papier, qui ne voit que les tables.

mod common;

use std::collections::BTreeMap;

use common::Random;
use common::processor::{Access, Processor, address};
use origin_system::service::{Call, MAX_TEXT_BYTES, Refusal, Request};
use origin_system::{
    AddressSpace, Candidate, Defect, Executable, Fault, MapError, PAGE_BYTES, PROGRAM_GUARD,
    PROGRAM_START, Page, Rights,
};

const PAGE: usize = PAGE_BYTES as usize;
/// Adresses où peut se trouver la mémoire d'un programme, et bien au-delà.
const PROGRAM: std::ops::Range<u64> = PROGRAM_START - 0x20_0000..PROGRAM_START + 0x60_0000;

const READ: u32 = 0x4000_0000;
const EXECUTE: u32 = 0x2000_0000;
const WRITE: u32 = 0x8000_0000;

#[derive(Clone)]
struct Part {
    start: u32,
    size: u32,
    content: Vec<u8>,
    traits: u32,
}

/// Fichier écrit à la main, d'après la description publique du format PE.
#[derive(Clone)]
struct Draft {
    machine: u16,
    kind: u16,
    base: u64,
    alignment: u32,
    entry: u32,
    parts: Vec<Part>,
}

impl Draft {
    /// Un exécuteur ordinaire : du code, des constantes, des données.
    fn plain() -> Self {
        let part = |start, size, bytes: usize, traits| Part {
            start,
            size,
            content: (0..bytes).map(|n| (n * 7 + 1) as u8).collect(),
            traits,
        };
        Draft {
            machine: 0x8664,
            kind: 0x20B,
            base: PROGRAM_START,
            alignment: 4096,
            entry: 0x1010,
            parts: vec![
                part(0x1000, 0x2345, 0x2400, READ | EXECUTE),
                part(0x4000, 0x0200, 0x0200, READ),
                part(0x5000, 0x1800, 0x0010, READ | WRITE),
            ],
        }
    }

    fn build(&self) -> Vec<u8> {
        const HEADER: usize = 0x80;
        const OPTIONS: usize = 240;
        let mut file = vec![0; HEADER + 24 + OPTIONS + 40 * self.parts.len()];
        let put = |file: &mut Vec<u8>, at: usize, bytes: &[u8]| {
            file[at..at + bytes.len()].copy_from_slice(bytes);
        };
        put(&mut file, 0, b"MZ");
        put(&mut file, 0x3C, &(HEADER as u32).to_le_bytes());
        put(&mut file, HEADER, b"PE\0\0");
        put(&mut file, HEADER + 4, &self.machine.to_le_bytes());
        put(
            &mut file,
            HEADER + 6,
            &(self.parts.len() as u16).to_le_bytes(),
        );
        put(&mut file, HEADER + 20, &(OPTIONS as u16).to_le_bytes());
        let options = HEADER + 24;
        put(&mut file, options, &self.kind.to_le_bytes());
        put(&mut file, options + 16, &self.entry.to_le_bytes());
        put(&mut file, options + 24, &self.base.to_le_bytes());
        put(&mut file, options + 32, &self.alignment.to_le_bytes());
        for (number, part) in self.parts.iter().enumerate() {
            let line = options + OPTIONS + 40 * number;
            let place = file.len() as u32;
            put(&mut file, line + 8, &part.size.to_le_bytes());
            put(&mut file, line + 12, &part.start.to_le_bytes());
            let bytes = part.content.len() as u32;
            put(&mut file, line + 16, &bytes.to_le_bytes());
            put(&mut file, line + 20, &place.to_le_bytes());
            put(&mut file, line + 36, &part.traits.to_le_bytes());
            file.extend(&part.content);
        }
        file
    }
}

fn read(file: &[u8]) -> Result<Executable<'_>, Defect> {
    Executable::read(file, PROGRAM_START..PROGRAM_GUARD.start)
}

#[test]
fn a_file_is_described_as_it_was_written() {
    let draft = Draft::plain();
    let file = draft.build();
    let executable = read(&file).expect("fichier ordinaire");
    assert_eq!(executable.entry, PROGRAM_START + 0x1010);
    let sections: Vec<_> = executable.sections().collect();
    let expected = [
        (0x1000, 3, Rights::EXECUTE, 0x2345),
        (0x4000, 1, Rights::READ, 0x200),
        (0x5000, 2, Rights::WRITE, 0x10),
    ];
    assert_eq!(sections.len(), expected.len());
    for ((section, part), (start, pages, rights, bytes)) in
        sections.iter().zip(&draft.parts).zip(expected)
    {
        assert_eq!(
            (section.start, section.pages, section.rights),
            (PROGRAM_START + start, pages, rights)
        );
        assert_eq!(section.content, &part.content[..bytes]);
    }
}

#[test]
fn every_defect_has_its_name() {
    type Change = fn(&mut Draft);
    let cases: [(&str, Change, Defect); 17] = [
        (
            "autre processeur",
            |d| d.machine = 0x14C,
            Defect::NotAProgram,
        ),
        ("32 bits", |d| d.kind = 0x10B, Defect::NotAProgram),
        (
            "autre adresse",
            |d| d.base += 0x1_0000,
            Defect::WrongAddress,
        ),
        ("autres pages", |d| d.alignment = 512, Defect::WrongAddress),
        ("aucune section", |d| d.parts.clear(), Defect::SectionCount),
        (
            "trop de sections",
            |d| {
                d.parts = (1..10)
                    .map(|n| Part {
                        start: n * 0x1000,
                        ..d.parts[0].clone()
                    })
                    .collect();
            },
            Defect::SectionCount,
        ),
        (
            "sur l'en-tête",
            |d| d.parts[0].start = 0,
            Defect::WrongSection,
        ),
        (
            "de travers",
            |d| d.parts[1].start += 16,
            Defect::WrongSection,
        ),
        (
            "l'une sur l'autre",
            |d| d.parts[1].start = 0x3000,
            Defect::WrongSection,
        ),
        ("à l'envers", |d| d.parts.swap(0, 1), Defect::WrongSection),
        ("vide", |d| d.parts[1].size = 0, Defect::WrongSection),
        (
            "sur la pile",
            |d| d.parts[2].start = 0xF_A000,
            Defect::WrongSection,
        ),
        (
            "immense",
            |d| d.parts[2].size = u32::MAX,
            Defect::WrongSection,
        ),
        (
            "illisible",
            |d| d.parts[0].traits = EXECUTE,
            Defect::WrongSection,
        ),
        (
            "modifiable et exécutable",
            |d| d.parts[0].traits |= WRITE,
            Defect::WrongSection,
        ),
        ("début ailleurs", |d| d.entry = 0x4010, Defect::WrongEntry),
        (
            "début après la fin",
            |d| d.entry = 0x9000,
            Defect::WrongEntry,
        ),
    ];
    for (name, change, defect) in cases {
        let mut draft = Draft::plain();
        change(&mut draft);
        assert_eq!(read(&draft.build()).err(), Some(defect), "{name}");
    }
    // La dernière page avant celle qui protège la pile sert encore.
    let mut draft = Draft::plain();
    draft.parts[2].start = 0xF_8000;
    assert!(read(&draft.build()).is_ok());
}

#[test]
fn a_cut_or_damaged_file_never_escapes_its_room() {
    let file = Draft::plain().build();
    for length in 0..file.len() {
        assert!(read(&file[..length]).is_err(), "{length} octets");
    }
    let mut random = Random(1);
    let mut accepted = 0;
    let headers = file.len() - 0x2400 - 0x210;
    for step in 0..50_000 {
        let mut damaged = file.clone();
        for _ in 0..=random.below(3) {
            let place = random.below(headers as u64) as usize;
            damaged[place] = random.below(256) as u8;
        }
        let Ok(executable) = read(&damaged) else {
            continue;
        };
        accepted += 1;
        let mut end = PROGRAM_START + PAGE_BYTES;
        for section in executable.sections() {
            assert!(
                section.start >= end && section.start % PAGE_BYTES == 0,
                "suite {step}"
            );
            assert!(section.pages > 0 && section.content.len() <= section.pages * PAGE);
            assert_ne!(section.rights, Rights::ALL);
            end = section.start + (section.pages * PAGE) as u64;
        }
        assert!(end <= PROGRAM_GUARD.start, "suite {step}");
        let code = executable.sections().any(|section| {
            let inside = executable.entry.checked_sub(section.start);
            section.rights.execute && inside.is_some_and(|at| at < (section.pages * PAGE) as u64)
        });
        assert!(code, "suite {step}");
    }
    assert!(accepted > 1_000, "{accepted} fichiers acceptés seulement");
}

/// Des pages qui ont déjà servi à un autre.
fn used_pages(count: usize) -> Vec<Page> {
    (0..count)
        .map(|_| Page([0xA5A5_A5A5_A5A5_A5A5; 512]))
        .collect()
}

/// Tables d'un noyau qui utilise les quatre premiers Gio.
fn kernel_tables() -> Vec<Page> {
    let mut pages = used_pages(6);
    let mut space = AddressSpace::new(&mut pages).expect("première table");
    space
        .set(0..4 << 30, Some(Rights::ALL))
        .expect("assez de tables");
    assert!(space.finish().1.is_empty());
    pages
}

/// Ce qu'un programme devrait trouver à une page de son espace.
#[derive(Debug, PartialEq, Eq)]
struct Expected {
    content: Vec<u8>,
    write: bool,
    execute: bool,
    /// La même mémoire chez tous les programmes.
    shared: bool,
}

/// Mémoire attendue d'un programme, page par page, écrite d'après `docs/SEPARATION.md`.
fn expected_pages(draft: &Draft, file: &[u8]) -> BTreeMap<u64, Expected> {
    let mut pages = BTreeMap::new();
    let mut add = |start: u64, size: usize, content: &[u8], traits: u32, shared: bool| {
        let mut content = content.to_vec();
        content.resize(size.next_multiple_of(PAGE), 0);
        for (number, content) in content.chunks(PAGE).enumerate() {
            let expected = Expected {
                content: content.to_vec(),
                write: traits & WRITE != 0,
                execute: traits & EXECUTE != 0,
                shared,
            };
            pages.insert(start + (number * PAGE) as u64, expected);
        }
    };
    for part in &draft.parts {
        let size = part.size as usize;
        let content = &part.content[..part.content.len().min(size)];
        let start = PROGRAM_START + u64::from(part.start);
        add(start, size, content, part.traits, part.traits & WRITE == 0);
    }
    add(PROGRAM_GUARD.end, 5 * PAGE, &[], WRITE, false);
    add(
        PROGRAM_GUARD.end + 6 * PAGE_BYTES,
        file.len(),
        file,
        READ,
        false,
    );
    pages
}

/// Octets de la mémoire à cette adresse, page entière.
fn bytes_at(pages: &BTreeMap<u64, &Page>, address: u64) -> Vec<u8> {
    let page = pages.get(&address).expect("page hors de la mémoire");
    page.0.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn random_draft(random: &mut Random) -> Draft {
    let mut draft = Draft::plain();
    let mut start = 0x1000;
    draft.parts = (0..=random.below(7))
        .map(|number| {
            let size = 1 + random.below(3 * PAGE_BYTES) as u32;
            let bytes = random.below(u64::from(size) + 600) as usize;
            let traits = match number {
                0 => READ | EXECUTE,
                _ => READ | [0, WRITE, EXECUTE][random.below(3) as usize],
            };
            let part = Part {
                start,
                size,
                content: (0..bytes).map(|_| random.below(256) as u8).collect(),
                traits,
            };
            start += (size.div_ceil(4096) + random.below(2) as u32) * 4096;
            part
        })
        .collect();
    draft
}

#[test]
fn each_program_sees_its_own_memory_and_nothing_else() {
    let kernel = kernel_tables();
    let mut random = Random(2);
    // Des tailles qui commencent une page, une table, et la plus grande que NOVA accepte.
    let limit = 1_245_190;
    let sizes = [
        0,
        1,
        PAGE - 1,
        PAGE,
        PAGE + 1,
        0xF_F000 - 1,
        0xF_F000,
        0xF_F001,
        limit,
    ];
    for (turn, &size) in sizes.iter().chain(&[130, 59, 300, 7]).enumerate() {
        let draft = if turn == 0 {
            Draft::plain()
        } else {
            random_draft(&mut random)
        };
        let built = draft.build();
        // Deux programmes différents, lancés l'un après l'autre.
        let files =
            [1, 2].map(|_| -> Vec<u8> { (0..size).map(|_| random.below(256) as u8).collect() });
        let candidate = Candidate::read(&built).expect("fichier ordinaire");
        let mut shared = used_pages(candidate.pages());
        let mut blocks = [Vec::new(), Vec::new()];
        let mut starts = Vec::new();
        {
            let runner = candidate.settle(&mut shared, &kernel[0]).expect("adresses");
            for (block, file) in blocks.iter_mut().zip(&files) {
                *block = used_pages(runner.pages_for(file.len()));
                let first = address(&block[0]);
                let space = runner.prepare(block, file);
                assert_eq!(address(space.first_table()), first);
                assert_eq!(space.start.file_bytes, size as u64);
                starts.push(space.start);
                let [tables, own] = space.into_pages();
                let whole = address(&tables[0])..address(&tables[0]) + tables.len() as u64;
                assert_eq!(whole.start, first, "tables d'abord");
                assert!(own.len() + tables.len() == runner.pages_for(file.len()));
            }
        }
        let all = || kernel.iter().chain(&shared).chain(blocks.iter().flatten());
        let memory: BTreeMap<u64, &Page> = all().map(|page| (address(page), page)).collect();
        let processor = Processor::with(all());
        let mut seen = Vec::new();
        for (block, file) in blocks.iter().zip(&files) {
            let expected = expected_pages(&draft, file);
            let mut found = BTreeMap::new();
            for page in PROGRAM.step_by(PAGE) {
                let access = processor.follow(&block[0], page);
                let Some(expected) = expected.get(&page) else {
                    assert_eq!(
                        access, None,
                        "taille {size}, {page:#x} devrait être absente"
                    );
                    continue;
                };
                let access = access.unwrap_or_else(|| panic!("{page:#x} absente"));
                assert!(access.user && access.memory % PAGE_BYTES == 0, "{page:#x}");
                let actual = Expected {
                    content: bytes_at(&memory, access.memory),
                    write: access.write,
                    execute: access.execute,
                    shared: shared.iter().any(|page| address(page) == access.memory),
                };
                assert!(actual == *expected, "taille {size}, page {page:#x}");
                found.insert(page, access);
            }
            // Le noyau garde ses adresses, que le programme n'atteint pas.
            for page in (0..4 << 30).step_by(0x1234_5000) {
                let access = Access {
                    memory: page,
                    write: true,
                    execute: true,
                    user: false,
                };
                assert_eq!(processor.follow(&block[0], page), Some(access));
            }
            seen.push(found);
        }
        // D'un programme à l'autre : la même page si elle est commune, jamais sinon.
        let (first, second) = (&seen[0], &seen[1]);
        let mine: Vec<u64> = first.values().map(|access| access.memory).collect();
        assert_eq!(first.len(), second.len());
        for (page, access) in second {
            let common = shared.iter().any(|page| address(page) == access.memory);
            assert_eq!(first[page].memory == access.memory, common, "{page:#x}");
            assert_eq!(mine.contains(&access.memory), common, "{page:#x}");
            assert!(!(common && access.write), "{page:#x} commune et modifiable");
        }
        // Aucune page de tables n'est à portée des programmes.
        for block in &blocks {
            for access in seen.iter().flat_map(BTreeMap::values) {
                assert_ne!(access.memory, address(&block[0]));
            }
        }
        for start in starts {
            assert_eq!(start.instruction, PROGRAM_START + 0x1010);
            assert_eq!(start.stack, PROGRAM_GUARD.end + 5 * PAGE_BYTES - 8);
            assert_eq!(start.file, PROGRAM_GUARD.end + 6 * PAGE_BYTES);
        }
    }
}

#[test]
fn a_kernel_that_uses_the_same_addresses_is_noticed() {
    let mut pages = used_pages(8);
    let mut kernel = AddressSpace::new(&mut pages).expect("première table");
    let far = PROGRAM_START + (300 << 30);
    kernel
        .set(far..far + 1, Some(Rights::WRITE))
        .expect("assez de tables");
    kernel.finish();
    let file = Draft::plain().build();
    let candidate = Candidate::read(&file).expect("fichier ordinaire");
    let mut shared = used_pages(candidate.pages());
    let settled = candidate.settle(&mut shared, &pages[0]);
    assert_eq!(settled.err(), Some(MapError::KernelAddress));
}

/// Ce que le processeur laisserait lire au programme, puis ce que le contrat en dit.
fn naive_answer(call: Call, read: impl Fn(u64) -> Option<u8>) -> Result<String, u64> {
    let text = || {
        if call.bytes > 256 {
            return Err(2);
        }
        let end = u128::from(call.address) + u128::from(call.bytes);
        let mut bytes = Vec::new();
        for address in u128::from(call.address)..end {
            let address = u64::try_from(address).map_err(|_| 3_u64)?;
            bytes.push(read(address).ok_or(3_u64)?);
        }
        let text = String::from_utf8(bytes).map_err(|_| 4_u64)?;
        if text
            .chars()
            .any(|sign| sign < ' ' || ('\x7F'..'\u{A0}').contains(&sign))
        {
            return Err(4);
        }
        Ok(text)
    };
    match call.service {
        1 => Ok("rendre la main".into()),
        2 => text().map(|text| format!("afficher {text}")),
        3 => Ok("finir".into()),
        4 => text().map(|text| format!("échouer {text}")),
        5 => text().map(|text| format!("refuser {text}")),
        _ => Err(1),
    }
}

#[test]
fn requests_are_answered_as_the_contract_says() {
    let kernel = kernel_tables();
    let mut random = Random(3);
    let mut draft = Draft::plain();
    // Des constantes et un fichier faits de texte, avec des accents et quelques pièges.
    let text = "Étapes : 42, 63. Ça va… 🐢 déjà vu ? ".repeat(40);
    draft.parts[1].content = text.as_bytes()[..0x200].to_vec();
    let mut file = text.clone().into_bytes();
    for (place, trap) in [(700, b'\n'), (900, 0x1B), (1100, 0xFF), (1300, 0x7F)] {
        file[place] = trap;
    }
    let built = draft.build();
    let candidate = Candidate::read(&built).expect("fichier ordinaire");
    let mut shared = used_pages(candidate.pages());
    let mut block;
    let mut answers = Vec::new();
    {
        let runner = candidate.settle(&mut shared, &kernel[0]).expect("adresses");
        block = used_pages(runner.pages_for(file.len()));
        let space = runner.prepare(&mut block, &file);
        let interesting = [
            0,
            u64::MAX,
            0x10_0000,
            0xFFFF_8000_0000_0000,
            PROGRAM_START,
            PROGRAM_START + 0x4000,
            PROGRAM_START + 0x4200,
            PROGRAM_START + 0x5000,
            PROGRAM_GUARD.start,
            PROGRAM_GUARD.end,
            PROGRAM_GUARD.end + 5 * PAGE_BYTES,
            space.start.file,
            space.start.file + file.len() as u64,
            space.start.file + PAGE_BYTES,
        ];
        for _ in 0..60_000 {
            let near = interesting[random.below(14) as usize];
            let bytes = match random.below(8) {
                0 => random.below(u64::MAX),
                1 => 255 + random.below(3),
                _ => random.below(80),
            };
            let call = Call {
                service: random.below(8),
                steps: random.below(1000),
                address: near
                    .wrapping_add(random.below(1500))
                    .wrapping_sub(random.below(300)),
                bytes,
            };
            let answer = match call.understand(|address| space.read(address)) {
                Ok(Request::Yield) => Ok("rendre la main".into()),
                Ok(Request::Print(text)) => Ok(format!("afficher {text}")),
                Ok(Request::Finish) => Ok("finir".into()),
                Ok(Request::Fail(text)) => Ok(format!("échouer {text}")),
                Ok(Request::Refuse(text)) => Ok(format!("refuser {text}")),
                Err(refusal) => Err(refusal as u64),
            };
            answers.push((call, answer));
        }
    }
    let all = || kernel.iter().chain(&shared).chain(&block);
    let memory: BTreeMap<u64, &Page> = all().map(|page| (address(page), page)).collect();
    let processor = Processor::with(all());
    let read = |at: u64| {
        let canonical = at < 1 << 47;
        let access = processor
            .follow(&block[0], at)
            .filter(|access| canonical && access.user)?;
        let page = memory[&(access.memory / PAGE_BYTES * PAGE_BYTES)];
        let word = page.0[(access.memory % PAGE_BYTES / 8) as usize];
        Some(word.to_le_bytes()[(access.memory % 8) as usize])
    };
    let mut kinds = BTreeMap::new();
    for (call, answer) in answers {
        let kind = answer
            .as_ref()
            .map(|text| text.split(' ').next().map(str::to_owned));
        *kinds.entry(format!("{kind:?}")).or_insert(0) += 1;
        assert_eq!(answer, naive_answer(call, read), "{call:x?}");
    }
    // Chaque réponse possible est revenue souvent.
    assert!(
        kinds.len() == 9 && kinds.values().all(|&count| count > 300),
        "{kinds:?}"
    );
    assert_eq!(MAX_TEXT_BYTES, 256);
    assert_eq!(Refusal::NotReadable as u64, 3);
    // Un texte ne fait pas le tour des adresses, même si tout était lisible.
    let around = Call {
        service: 2,
        steps: 0,
        address: u64::MAX,
        bytes: 2,
    };
    assert!(matches!(
        around.understand(|_| Some(b'a')),
        Err(Refusal::NotReadable)
    ));
}

/// D'après le manuel du processeur : ce qu'un programme peut provoquer lui-même.
#[test]
fn a_fault_is_blamed_on_the_right_side() {
    let fault = |vector, code| Fault {
        vector,
        code,
        instruction: PROGRAM_START + 0x1234,
        stack: PROGRAM_GUARD.end + 0x100,
        address: PROGRAM_GUARD.start + 8,
        kernel: 0x10_0000..0x20_0000,
        guard: PROGRAM_GUARD,
    };
    let own = [0, 1, 3, 4, 5, 6, 7, 11, 12, 13, 16, 17, 19];
    for vector in (0..256).filter(|&vector| vector != 14) {
        assert_eq!(
            fault(vector, 0).is_the_program_s(),
            own.contains(&vector),
            "faute {vector}"
        );
    }
    // Accès refusé. Bit 2 : au niveau 3. Bit 3 : table abîmée, donc faute du noyau.
    for code in 0..32 {
        let expected = code >> 2 & 0b11 == 0b01;
        assert_eq!(
            fault(14, code).is_the_program_s(),
            expected,
            "code {code:#x}"
        );
    }
    assert_eq!(
        fault(14, 6).to_string(),
        "14 accès mémoire refusé, en 0x400000001234, pile épuisée"
    );
    let kernel_read = Fault {
        address: 0x10_0040,
        ..fault(14, 5)
    };
    assert_eq!(
        kernel_read.to_string(),
        "14 accès mémoire refusé, en 0x400000001234, lecture en noyau+0x40, page protégée"
    );
}
