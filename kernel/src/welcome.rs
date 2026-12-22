//! Écran de démarrage. Le noyau s'éprouve, et le logo montre où il en est.

use core::fmt::{Arguments, Result, Write};

use origin_system::{Ink, PAGE_BYTES, Page, splash};

use crate::Boot;
use crate::machine::{Keyboard, Memory, Screen, Serial, clock};

const STEPS: usize = 3;

/// Vérifie la machine. Chaque résultat reste affiché `pause` tops, et une touche abrège le
/// tout. Sans écran, les vérifications ont lieu quand même.
pub fn show(boot: &mut Boot, serial: &mut Serial, pause: u64) -> Result {
    let keyboard = match boot.keyboard {
        Some(_) => "prêt",
        None => "absent",
    };
    let mut welcome = Welcome {
        screen: boot.screen.as_mut(),
        keyboard: boot.keyboard.as_mut(),
        serial,
        pause,
        place: 0,
        rhythm: clock::Rhythm::new(),
        ticks_per_second: None,
        hurried: false,
    };
    welcome.open();

    let pages = number_every_page::<1>(&mut boot.memory);
    let mebibytes = (pages * PAGE_BYTES) >> 20;
    welcome.announce(1, format_args!("Mémoire : {mebibytes} Mio disponibles"))?;
    welcome.announce(2, format_args!("Clavier : {keyboard}"))?;
    match welcome.measured_rhythm() {
        Some(ticks) => welcome.announce(3, format_args!("Horloge : {ticks} tops par seconde")),
        None => writeln!(welcome.serial, "ORIGIN accueil abrege"),
    }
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

/// Écran de démarrage en cours. Pendant ses attentes, il mesure l'horloge et guette le
/// clavier.
struct Welcome<'a> {
    screen: Option<&'a mut Screen>,
    keyboard: Option<&'a mut Keyboard>,
    serial: &'a mut Serial,
    pause: u64,
    /// Pas déjà faits par le point lumineux.
    place: usize,
    rhythm: clock::Rhythm,
    ticks_per_second: Option<u64>,
    /// Une touche a été tapée : plus rien n'attend.
    hurried: bool,
}

impl Welcome<'_> {
    fn open(&mut self) {
        if let Some(screen) = &mut self.screen {
            splash::open(*screen);
            splash::draw(*screen, 0);
            let version = env!("CARGO_PKG_VERSION");
            splash::write(*screen, 0, Ink::Quiet, format_args!("Version {version}"));
        }
    }

    /// Écrit le résultat d'une étape et mène le point lumineux jusqu'à elle.
    fn announce(&mut self, step: usize, text: Arguments) -> Result {
        let place = splash::TURN * step / STEPS;
        if let Some(screen) = &mut self.screen {
            splash::write(*screen, 1, Ink::Text, text);
        }
        self.reach(place);
        writeln!(self.serial, "ORIGIN accueil {place} {text}")?;
        let end = clock::ticks() + self.pause;
        while clock::ticks() < end && !self.hurried {
            self.wait();
        }
        Ok(())
    }

    /// Avance à la même vitesse quelle que soit la lenteur de l'affichage.
    fn reach(&mut self, goal: usize) {
        const STEPS_PER_TICK: usize = 2;
        let mut before = clock::ticks();
        while self.place < goal {
            self.wait();
            let now = clock::ticks();
            let bound = STEPS_PER_TICK * (now - before) as usize;
            before = now;
            self.place = if self.hurried {
                goal
            } else {
                goal.min(self.place + bound)
            };
            if let Some(screen) = &mut self.screen {
                splash::draw(*screen, self.place);
            }
        }
    }

    /// Attend la prochaine interruption, puis regarde le calendrier et le clavier.
    fn wait(&mut self) {
        clock::wait();
        if self.ticks_per_second.is_none() {
            self.ticks_per_second = self.rhythm.measure();
        }
        if let Some(keyboard) = &mut self.keyboard {
            self.hurried |= keyboard.read().is_some();
        }
    }

    /// Rend `None` si l'utilisateur n'a pas voulu attendre la fin de la mesure.
    fn measured_rhythm(&mut self) -> Option<u64> {
        while self.ticks_per_second.is_none() && !self.hurried {
            self.wait();
        }
        self.ticks_per_second.filter(|_| !self.hurried)
    }
}
