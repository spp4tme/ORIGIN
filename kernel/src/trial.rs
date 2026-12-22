//! Essais demandés par l'image, avec la ligne `essai <nom>` dans `ORIGIN\BOOT.TXT`.

use core::fmt::{Result, Write};
use core::hint::black_box;

use origin_system::{Ink, Page, Surface};

use crate::machine::{Memory, Screen, Serial, clock, provoke};
use crate::terminal::Terminal;
use crate::{Boot, program};

/// Fait l'essai `name`. Une panne volontaire ne revient pas ici.
pub fn run(name: &[u8], mut boot: Boot, serial: &mut Serial) -> Result {
    match name {
        b"panique" => panic!("panique demandée par l'essai"),
        b"instruction" => provoke::invalid_instruction(),
        b"division" => provoke::division_by_zero(),
        b"page" => provoke::absent_page(),
        b"zero" => provoke::read_zero(),
        b"code" => provoke::write_code(),
        b"constante" => provoke::write_constant(),
        b"donnee" => provoke::run_data(),
        b"pile" => provoke::lost_stack(),
        b"recursion" => _ = endless_recursion(0),
        b"horloge" => return measure_clock(serial),
        b"ecran" => return fill_screen(boot.screen, serial),
        b"memoire" => return use_all_memory(&mut boot.memory, serial),
        b"temps" => return program::report(boot.program, serial, program::Limit::Seconds(2)),
        _ => return writeln!(serial, "ORIGIN essai inconnu"),
    }
    writeln!(serial, "ORIGIN essai sans effet")
}

fn measure_clock(serial: &mut Serial) -> Result {
    let kept = provoke::unexpected_interrupt();
    let effect = if kept { "sans effet" } else { "NUISIBLE" };
    writeln!(serial, "ORIGIN interruption imprevue {effect}")?;
    let ticks = clock::ticks_in_a_calendar_second();
    writeln!(serial, "ORIGIN horloge {ticks} tops par seconde")
}

/// Fait défiler l'écran, y montre chaque signe dans chaque encre, puis laisse le temps de
/// le photographier.
fn fill_screen(screen: Option<Screen>, serial: &mut Serial) -> Result {
    const SECONDS: u64 = 2;
    let Some(screen) = screen else {
        return writeln!(serial, "ORIGIN ecran absent");
    };
    let (width, height) = screen.size();
    writeln!(serial, "ORIGIN ecran {width} x {height}")?;
    let mut terminal = Terminal::open(Some(screen));
    for line in 1..=60 {
        writeln!(terminal, "Ligne {line}")?;
    }
    for ink in [Ink::Text, Ink::Quiet, Ink::Accent, Ink::Error] {
        terminal.set_ink(ink)?;
        terminal.write_str("\n")?;
        for sign in ('!'..='~')
            .chain("£¤§¨«°²µ·»×÷".chars())
            .chain("ÀÂÄÆÇÈÉÊËÎÏÔÖŒÙÛÜŸ".chars())
        {
            terminal.write_char(sign)?;
        }
        writeln!(terminal, "àâäæçèéêëîïôöœùûüÿ–—’…€\u{2603}")?;
    }
    terminal.set_ink(Ink::Text)?;
    for _ in 0..20 {
        write!(terminal, "Une ligne trop longue. ")?;
    }
    terminal.refresh(true);
    writeln!(serial, "\nORIGIN ecran pret")?;
    let end = clock::ticks() + SECONDS * clock::TICKS_PER_SECOND;
    while clock::ticks() < end {
        clock::wait();
    }
    Ok(())
}

/// Emprunte toute la mémoire libre, numérote chaque page, relit les numéros et rend tout.
/// Une page prêtée deux fois aurait perdu son premier numéro.
fn use_all_memory(memory: &mut Memory, serial: &mut Serial) -> Result {
    const BLOCKS: usize = 128;
    let before = (memory.free_kib(), memory.largest());
    let mut blocks: [Option<&'static mut [Page]>; BLOCKS] = [const { None }; BLOCKS];
    let mut number = 0;
    for block in &mut blocks {
        let Some(pages) = memory.lend(memory.largest()) else {
            break;
        };
        for page in pages.iter_mut() {
            page.0.fill(number);
            number += 1;
        }
        *block = Some(pages);
    }
    let left = memory.free_kib();
    let lent = blocks.iter().flatten().flat_map(|pages| pages.iter());
    let wrong = lent
        .zip(0..)
        .filter(|(page, number)| page.0.iter().any(|word| word != number))
        .count();
    let mut refused = 0;
    for pages in blocks.into_iter().flatten() {
        refused += u32::from(memory.give_back(pages).is_err());
    }
    let after = (memory.free_kib(), memory.largest());
    if left == 0 && wrong == 0 && refused == 0 && after == before {
        writeln!(serial, "ORIGIN memoire {number} pages pretees puis rendues")
    } else {
        writeln!(
            serial,
            "ORIGIN memoire FAUSSE : {left} Kio oublies, {wrong} pages perdues, {refused} blocs refuses, {before:?} puis {after:?}"
        )
    }
}

/// S'appelle jusqu'à épuiser la pile.
#[expect(unconditional_recursion, reason = "c'est la panne voulue")]
fn endless_recursion(depth: u64) -> u64 {
    // Garder une valeur pour la suite empêche le compilateur d'en faire une boucle.
    black_box(depth) + endless_recursion(depth + 1)
}
