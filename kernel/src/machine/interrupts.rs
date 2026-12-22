//! Interruptions du matériel, transmises par le contrôleur 8259 présent dans tout PC.

use core::arch::asm;
use core::ptr;

use super::{clock, ports};

/// Première entrée de la table réservée au matériel. Les précédentes sont des fautes.
pub const FIRST_VECTOR: u64 = 32;
/// Le 8259 a seize lignes, réparties sur deux puces.
pub const LINES: u64 = 16;

const CLOCK: u64 = 0;

/// Chaque puce a un port de commande, suivi de son port de données.
const FIRST_CHIP: u16 = 0x20;
const SECOND_CHIP: u16 = 0xA0;

/// Règle les contrôleurs, puis laisse les interruptions arriver.
pub fn start() {
    place_lines();
    open_local_controller();
    // SAFETY: la table des interruptions est en place, et chaque ligne ouverte a de quoi
    // répondre.
    unsafe { asm!("sti", options(nomem, nostack)) };
}

/// Associe les lignes aux entrées 32 à 47. Le réglage d'origine les confondrait avec les
/// fautes du processeur. Seules les lignes utilisées restent ouvertes.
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

/// Chaque processeur récent a son propre contrôleur, placé devant le 8259. Le noyau lui
/// demande de laisser passer les signaux du 8259 et rien d'autre.
fn open_local_controller() {
    const ADDRESS_REGISTER: u32 = 0x1B;
    const ENABLED: u64 = 1 << 11;
    const BY_REGISTERS: u64 = 1 << 10;
    const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;

    const SPURIOUS: u32 = 0xF0;
    const TIMER: u32 = 0x320;
    const FROM_8259: u32 = 0x350;
    const ACTIVE: u32 = 1 << 8;
    const MASKED: u32 = 1 << 16;
    const PASS_THROUGH: u32 = 0x700;

    let setting = read_register(ADDRESS_REGISTER);
    if setting & ENABLED == 0 {
        return; // sans contrôleur local, le 8259 est relié directement
    }
    let last_vector = (FIRST_VECTOR + LINES - 1) as u32;
    for (place, value) in [
        (SPURIOUS, ACTIVE | last_vector),
        (TIMER, MASKED), // le micrologiciel a pu le laisser en marche
        (FROM_8259, PASS_THROUGH),
    ] {
        if setting & BY_REGISTERS != 0 {
            write_register(0x800 + place / 16, u64::from(value));
        } else {
            let address = (setting & ADDRESS) + u64::from(place);
            // SAFETY: le processeur vient de donner l'adresse de ce contrôleur, que rien
            // d'autre n'utilise.
            unsafe {
                ptr::with_exposed_provenance_mut::<u32>(address as usize).write_volatile(value)
            };
        }
    }
}

/// Répond à une interruption du matériel. Une ligne imprévue ne fait rien : le 8259 en
/// signale parfois une quand un appareil change d'avis, et n'attend alors pas de réponse.
pub fn answer(vector: u64) {
    const DONE: u8 = 0x20;
    match vector - FIRST_VECTOR {
        CLOCK => clock::advance(),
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

fn read_register(number: u32) -> u64 {
    let (low, high): (u32, u32);
    // SAFETY: ce registre existe sur tout processeur de 64 bits. Le lire ne change rien.
    unsafe {
        asm!("rdmsr", in("ecx") number, out("eax") low, out("edx") high, options(nomem, nostack))
    };
    u64::from(high) << 32 | u64::from(low)
}

fn write_register(number: u32, value: u64) {
    // SAFETY: l'appelant ne donne que des registres du contrôleur local, qui n'agissent
    // pas sur la mémoire.
    unsafe {
        asm!("wrmsr", in("ecx") number, in("eax") value as u32, in("edx") (value >> 32) as u32, options(nomem, nostack))
    };
}
