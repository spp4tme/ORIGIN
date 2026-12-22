//! Essais demandés par l'image, avec la ligne `essai <nom>` dans `ORIGIN\BOOT.TXT`.

use core::fmt::{Result, Write};
use core::hint::black_box;

use origin_system::{Ink, Key, Page, Surface};

use crate::machine::{Memory, Screen, Serial, clock, provoke};
use crate::terminal::Terminal;
use crate::{Boot, program, session, welcome};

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
        b"visible" => return fail_on_screen(boot.screen),
        b"horloge" => return measure_clock(serial),
        b"ecran" => return fill_screen(boot.screen, serial),
        b"clavier" => return name_keys(boot, serial),
        b"accueil" => return welcome::show(&mut boot, serial, clock::TICKS_PER_SECOND),
        b"memoire" => {
            let pages = welcome::number_every_page::<{ Page::EMPTY.0.len() }>(&mut boot.memory);
            return writeln!(serial, "ORIGIN memoire {pages} pages pretees puis rendues");
        }
        b"temps" => return program::report(boot.program, serial, program::Limit::Seconds(2)),
        b"etroit" => {
            // De quoi lancer deux tâches de trois pages, pas une troisième.
            leave_only(&mut boot.memory, 7);
            return session::run(boot, serial);
        }
        _ => return writeln!(serial, "ORIGIN essai inconnu"),
    }
    writeln!(serial, "ORIGIN essai sans effet")
}

/// Prend toute la mémoire libre, sauf ces pages.
fn leave_only(memory: &mut Memory, pages: usize) {
    let block = memory.lend(memory.largest()).expect("mémoire vide");
    let (left, _) = block.split_at_mut(pages);
    while memory.lend(memory.largest()).is_some() {}
    memory.give_back(left).expect("ces pages étaient prêtées");
}

fn measure_clock(serial: &mut Serial) -> Result {
    let kept = provoke::unexpected_interrupt();
    let effect = if kept { "sans effet" } else { "NUISIBLE" };
    writeln!(serial, "ORIGIN interruption imprevue {effect}")?;
    let mut rhythm = clock::Rhythm::new();
    let ticks = loop {
        clock::wait();
        if let Some(ticks) = rhythm.measure() {
            break ticks;
        }
    };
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
        writeln!(terminal, "{ink}")?;
        for sign in ('!'..='~')
            .chain("£¤§¨«°²µ·»×÷".chars())
            .chain("ÀÂÄÆÇÈÉÊËÎÏÔÖŒÙÛÜŸ".chars())
        {
            terminal.write_char(sign)?;
        }
        writeln!(terminal, "àâäæçèéêëîïôöœùûüÿ–—’…€\u{2603}")?;
    }
    write!(terminal, "{}", Ink::Text)?;
    for _ in 0..20 {
        write!(terminal, "Une ligne trop longue. ")?;
    }
    terminal.refresh(true);
    writeln!(serial, "\nORIGIN ecran pret")?;
    clock::sleep(SECONDS * clock::TICKS_PER_SECOND);
    Ok(())
}

/// Épuise la pile alors qu'un terminal est ouvert. La cause doit rester à l'écran.
fn fail_on_screen(screen: Option<Screen>) -> Result {
    if let Some(screen) = &screen {
        screen.keep_for_failures();
    }
    let mut terminal = Terminal::open(screen);
    for line in 1..=8 {
        writeln!(terminal, "Ligne {line}")?;
    }
    terminal.refresh(false);
    writeln!(terminal, "{}", endless_recursion(0))
}

/// Montre l'écran de démarrage, qu'une touche doit abréger. Nomme ensuite chaque touche,
/// jusqu'à Échap.
fn name_keys(mut boot: Boot, serial: &mut Serial) -> Result {
    welcome::show(&mut boot, serial, 0)?;
    let Some(mut keyboard) = boot.keyboard else {
        return writeln!(serial, "ORIGIN clavier absent");
    };
    writeln!(serial, "ORIGIN clavier pret")?;
    loop {
        match keyboard.read() {
            None => clock::wait(),
            Some(Key::Escape) => return Ok(()),
            Some(Key::Sign(sign)) => writeln!(serial, "ORIGIN touche «{sign}»")?,
            Some(key) => writeln!(serial, "ORIGIN touche {key:?}")?,
        }
    }
}

/// S'appelle jusqu'à épuiser la pile.
#[expect(unconditional_recursion, reason = "c'est la panne voulue")]
fn endless_recursion(depth: u64) -> u64 {
    // Garder une valeur pour la suite empêche le compilateur d'en faire une boucle.
    black_box(depth) + endless_recursion(depth + 1)
}
