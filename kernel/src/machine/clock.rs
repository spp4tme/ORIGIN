//! Temps écoulé depuis le démarrage, compté par le minuteur 8254 du PC.

use core::sync::atomic::{AtomicU64, Ordering};

pub use super::interrupts::wait;
use super::ports;

pub const TICKS_PER_SECOND: u64 = 100;

static TICKS: AtomicU64 = AtomicU64::new(0);

/// Demande au minuteur une interruption tous les centièmes de seconde.
pub fn start() {
    const TIMER_HERTZ: u64 = 1_193_182;
    const DIVISOR: u16 = ((TIMER_HERTZ + TICKS_PER_SECOND / 2) / TICKS_PER_SECOND) as u16;
    const COMMAND: u16 = 0x43;
    const CHANNEL_0: u16 = 0x40;
    const REPEAT: u8 = 0x34; // canal 0, deux octets, répétition
    let [low, high] = DIVISOR.to_le_bytes();
    ports::write(COMMAND, REPEAT);
    ports::write(CHANNEL_0, low);
    ports::write(CHANNEL_0, high);
}

/// Appelée à chaque interruption du minuteur.
pub fn advance() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

/// Centièmes de seconde depuis le démarrage du noyau.
pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

/// Mesure les tops entre deux secondes de l'horloge du calendrier. Elle a sa propre
/// source de temps : l'accord des deux prouve que le minuteur bat au bon rythme.
pub fn ticks_in_a_calendar_second() -> u64 {
    fn wait_for_next_second() -> u64 {
        let second = calendar_second();
        while calendar_second() == second {
            wait();
        }
        ticks()
    }
    let start = wait_for_next_second();
    wait_for_next_second() - start
}

fn calendar_second() -> u8 {
    const SECOND: u8 = 0;
    const STATUS: u8 = 0x0A;
    const ABOUT_TO_CHANGE: u8 = 1 << 7;
    fn read(register: u8) -> u8 {
        const CHOICE: u16 = 0x70;
        const VALUE: u16 = 0x71;
        ports::write(CHOICE, register);
        ports::read(VALUE)
    }
    while read(STATUS) & ABOUT_TO_CHANGE != 0 {}
    read(SECOND)
}
