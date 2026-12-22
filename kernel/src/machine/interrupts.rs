//! Interruptions du matériel, transmises par le contrôleur 8259 présent dans tout PC.

use core::arch::asm;
use core::ops::Range;
use core::ptr;

use origin_system::PAGE_BYTES;

use super::processor::{read_register, write_register};
use super::{clock, keyboard, ports};

/// Première entrée de la table réservée au matériel. Les précédentes sont des fautes.
pub const FIRST_VECTOR: u64 = 32;
/// Le 8259 a seize lignes, réparties sur deux puces.
pub const LINES: u64 = 16;

const CLOCK: u64 = 0;
pub const KEYBOARD: u64 = 1;

/// Chaque puce a un port de commande, suivi de son port de données.
const FIRST_CHIP: u16 = 0x20;
const SECOND_CHIP: u16 = 0xA0;

/// Règle les contrôleurs, puis laisse les interruptions arriver.
pub fn start() {
    place_lines();
    open_local_controller();
    allow();
}

/// Les laisse arriver, une fois les contrôleurs réglés par `start`.
pub fn allow() {
    // SAFETY: la table des interruptions est en place, et chaque ligne ouverte a de quoi
    // répondre.
    unsafe { asm!("sti", options(nomem, nostack)) };
}

/// N'en laisse plus arriver aucune.
pub fn stop() {
    // SAFETY: les interruptions attendent, rien d'autre ne change.
    unsafe { asm!("cli", options(nomem, nostack)) };
}

/// Associe les lignes aux entrées 32 à 47. Le réglage d'origine les confondrait avec les
/// fautes du processeur. Seule la ligne de l'horloge reste ouverte.
fn place_lines() {
    const RESTART: u8 = 0x11;
    const PC_MODE: u8 = 0x01;
    const LINK: u8 = 2; // ligne de la première puce qui reçoit la seconde
    let first_vector = FIRST_VECTOR as u8;
    for (chip, vector, link) in [
        (FIRST_CHIP, first_vector, 1 << LINK),
        (SECOND_CHIP, first_vector + 8, LINK),
    ] {
        ports::write(chip, RESTART);
        ports::write(chip + 1, vector);
        ports::write(chip + 1, link);
        ports::write(chip + 1, PC_MODE);
    }
    ports::write(FIRST_CHIP + 1, !(1 << CLOCK));
    ports::write(SECOND_CHIP + 1, !0);
}

/// Laisse passer les interruptions d'une ligne de la première puce.
pub fn open(line: u64) {
    let closed = ports::read(FIRST_CHIP + 1);
    ports::write(FIRST_CHIP + 1, closed & !(1 << line));
}

/// Contrôleur propre à chaque processeur récent, placé devant le 8259.
enum LocalController {
    Absent,
    /// Il se règle par des registres du processeur.
    Registers,
    /// Il se règle par une page de mémoire, à cette adresse.
    Memory(u64),
}

impl LocalController {
    fn find() -> Self {
        const SETTING: u32 = 0x1B;
        const ENABLED: u64 = 1 << 11;
        const BY_REGISTERS: u64 = 1 << 10;
        const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;
        match read_register(SETTING) {
            setting if setting & ENABLED == 0 => LocalController::Absent,
            setting if setting & BY_REGISTERS != 0 => LocalController::Registers,
            setting => LocalController::Memory(setting & ADDRESS),
        }
    }
}

/// Adresses à rendre accessibles avant `start`.
pub fn local_controller() -> Option<Range<u64>> {
    match LocalController::find() {
        LocalController::Memory(address) => Some(address..address + PAGE_BYTES),
        LocalController::Absent | LocalController::Registers => None,
    }
}

/// Demande au contrôleur du processeur de laisser passer les signaux du 8259, et rien
/// d'autre.
fn open_local_controller() {
    const SPURIOUS: u32 = 0xF0;
    const TIMER: u32 = 0x320;
    const FROM_8259: u32 = 0x350;
    const ACTIVE: u32 = 1 << 8;
    const MASKED: u32 = 1 << 16;
    const PASS_THROUGH: u32 = 0x700;

    let controller = LocalController::find();
    let last_vector = (FIRST_VECTOR + LINES - 1) as u32;
    for (place, value) in [
        (SPURIOUS, ACTIVE | last_vector),
        (TIMER, MASKED), // le micrologiciel a pu le laisser en marche
        (FROM_8259, PASS_THROUGH),
    ] {
        match controller {
            LocalController::Absent => {} // le 8259 est relié directement
            // SAFETY: ces trois registres n'agissent que sur les interruptions.
            LocalController::Registers => unsafe {
                write_register(0x800 + place / 16, u64::from(value))
            },
            LocalController::Memory(address) => {
                let address = (address + u64::from(place)) as usize;
                // SAFETY: le processeur vient de donner l'adresse de son contrôleur, que
                // rien d'autre n'utilise.
                unsafe { ptr::with_exposed_provenance_mut::<u32>(address).write_volatile(value) };
            }
        }
    }
}

/// Répond à une interruption du matériel. Une ligne imprévue ne fait rien : le 8259 en
/// signale parfois une quand un appareil change d'avis, et n'attend alors pas de réponse.
pub fn answer(vector: u64) {
    const DONE: u8 = 0x20;
    match vector - FIRST_VECTOR {
        CLOCK => clock::advance(),
        KEYBOARD => keyboard::collect(),
        _ => return,
    }
    ports::write(FIRST_CHIP, DONE);
}

/// Attend la prochaine interruption, processeur au repos. L'horloge en garantit une.
pub fn wait() {
    // SAFETY: le processeur s'arrête jusqu'à la prochaine interruption, à laquelle le
    // noyau sait répondre.
    unsafe { asm!("hlt", options(nomem, nostack)) };
}
