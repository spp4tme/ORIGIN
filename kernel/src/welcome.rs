//! Écran de démarrage. Le noyau s'éprouve, et le logo montre où il en est.

use core::fmt::{Arguments, Result, Write};

use origin_system::{Ink, PAGE_BYTES, Page, splash};

use crate::Boot;
use crate::machine::{Memory, Screen, Serial, clock};

const STEPS: usize = 2;

/// Vérifie la machine. Chaque résultat reste affiché `pause` tops. Sans écran, les
/// vérifications ont lieu quand même.
pub fn show(boot: &mut Boot, serial: &mut Serial, pause: u64) -> Result {
    let mut logo = Logo::open(boot.screen.as_mut());
    let mut announce = |logo: &mut Logo, step, text: Arguments| {
        let place = splash::TURN * step / STEPS;
        logo.write(text);
        logo.reach(place);
        writeln!(serial, "ORIGIN accueil {place} {text}")?;
        clock::sleep(pause);
        Ok(())
    };

    let pages = number_every_page::<1>(&mut boot.memory);
    let mebibytes = (pages * PAGE_BYTES) >> 20;
    announce(
        &mut logo,
        1,
        format_args!("Mémoire : {mebibytes} Mio disponibles"),
    )?;

    let ticks = logo.measured_rhythm();
    announce(
        &mut logo,
        2,
        format_args!("Horloge : {ticks} tops par seconde"),
    )
}

/// Emprunte toute la mémoire libre, numérote les `WORDS` premiers mots de chaque page,
/// relit les numéros et rend tout. Une page prêtée deux fois aurait perdu son premier
/// numéro. Renvoie le nombre de pages.
pub fn number_every_page<const WORDS: usize>(memory: &mut Memory) -> u64 {
    const BLOCKS: usize = 128;
    let before = (memory.free_kib(), memory.largest());
    let mut blocks: [Option<&'static mut [Page]>; BLOCKS] = [const { None }; BLOCKS];
    let mut count = 0;
    for block in &mut blocks {
        let Some(pages) = memory.lend(memory.largest()) else {
            break;
        };
        for page in pages.iter_mut() {
            page.0[..WORDS].fill(count);
            count += 1;
        }
        *block = Some(pages);
    }
    assert_eq!(memory.free_kib(), 0, "mémoire oubliée");
    let lent = blocks.iter().flatten().flat_map(|pages| pages.iter());
    let damaged = lent
        .zip(0..)
        .filter(|(page, number)| page.0[..WORDS].iter().any(|word| word != number))
        .count();
    assert_eq!(damaged, 0, "pages perdues");
    for pages in blocks.into_iter().flatten() {
        memory.give_back(pages).expect("page déjà rendue");
    }
    let after = (memory.free_kib(), memory.largest());
    assert_eq!(after, before, "mémoire mal rendue");
    count
}

/// Logo en cours de tracé. L'horloge se vérifie pendant ce temps.
struct Logo<'a> {
    screen: Option<&'a mut Screen>,
    /// Pas déjà faits par le point lumineux.
    place: usize,
    rhythm: clock::Rhythm,
    ticks_per_second: Option<u64>,
}

impl<'a> Logo<'a> {
    fn open(mut screen: Option<&'a mut Screen>) -> Self {
        if let Some(screen) = &mut screen {
            splash::open(*screen);
            splash::draw(*screen, 0);
            let version = env!("CARGO_PKG_VERSION");
            splash::write(*screen, 0, Ink::Quiet, format_args!("Version {version}"));
        }
        Logo {
            screen,
            place: 0,
            rhythm: clock::Rhythm::new(),
            ticks_per_second: None,
        }
    }

    fn write(&mut self, text: Arguments) {
        if let Some(screen) = &mut self.screen {
            splash::write(*screen, 1, Ink::Text, text);
        }
    }

    /// Mène le point lumineux jusqu'à `goal`, à la même vitesse quelle que soit la lenteur
    /// de l'affichage.
    fn reach(&mut self, goal: usize) {
        const STEPS_PER_TICK: usize = 2;
        let mut before = clock::ticks();
        while self.place < goal {
            self.wait();
            let now = clock::ticks();
            self.place = goal.min(self.place + STEPS_PER_TICK * (now - before) as usize);
            before = now;
            if let Some(screen) = &mut self.screen {
                splash::draw(*screen, self.place);
            }
        }
    }

    /// Attend la prochaine interruption, avec un coup d'œil au calendrier.
    fn wait(&mut self) {
        clock::wait();
        if self.ticks_per_second.is_none() {
            self.ticks_per_second = self.rhythm.measure();
        }
    }

    fn measured_rhythm(&mut self) -> u64 {
        loop {
            if let Some(ticks) = self.ticks_per_second {
                return ticks;
            }
            self.wait();
        }
    }
}
