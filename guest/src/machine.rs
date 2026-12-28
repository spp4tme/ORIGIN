//! Seuls contacts du banc avec la machine virtuelle : les demandes déjà placées en mémoire, la
//! console de mise au point, l'arrêt et une pile assez grande.
#![allow(unsafe_code)]

use std::arch::asm;

/// Adresse où `outils/invite.py` place les demandes, précédées de leur taille.
const REQUESTS: usize = 0x2000_0000;
/// Au-delà, les demandes toucheraient une autre zone de la mémoire de 2 Gio.
const MAX_REQUESTS: usize = 0x1000_0000;
/// Port de `isa-debugcon` : chaque octet écrit va dans un fichier du PC.
const CONSOLE: u16 = 0xE9;
/// Port de `isa-debug-exit` : écrire arrête QEMU.
const EXIT: u16 = 0xF4;

/// Demandes placées par l'appareil `loader` de QEMU avant le démarrage.
pub fn requests() -> &'static [u8] {
    let start = REQUESTS as *const u8;
    // SAFETY: `outils/invite.py` réserve cette zone par `-device loader` et donne 2 Gio de
    // mémoire. Le micrologiciel la laisse intacte, et rien ici ne l'écrit.
    let size = unsafe { start.cast::<u64>().read_unaligned() } as usize;
    assert!(size <= MAX_REQUESTS, "demandes absentes");
    // SAFETY: mêmes raisons, pour les `size` octets qui suivent la taille.
    unsafe { std::slice::from_raw_parts(start.add(8), size) }
}

/// Envoie des octets au PC.
pub fn send(bytes: &[u8]) {
    // SAFETY: `rep outsb` ne fait que lire `bytes`, et ce port n'a aucun autre effet.
    unsafe {
        asm!(
            "rep outsb",
            in("dx") CONSOLE,
            inout("rcx") bytes.len() => _,
            inout("rsi") bytes.as_ptr() => _,
            options(nostack, preserves_flags),
        );
    }
}

/// Troisième port série : le micrologiciel n'emploie que les deux premiers.
const LINE: u16 = 0x3E8;

fn write_port(port: u16, value: u8) {
    // SAFETY: seuls les registres de ce port série sont écrits, et rien d'autre ne l'emploie.
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack));
    }
}

fn read_port(port: u16) -> u8 {
    let value;
    // SAFETY: lire un registre de ce port série n'agit que sur lui.
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack));
    }
    value
}

/// Prépare le port série de la liaison en direct : aucune interruption, files vides.
pub fn open_line() {
    write_port(LINE + 1, 0);
    write_port(LINE + 2, 0x07);
}

/// Prochain octet que le PC a envoyé par la liaison en direct, s'il y en a un.
pub fn receive() -> Option<u8> {
    let is_ready = read_port(LINE + 5) & 1 != 0;
    is_ready.then(|| read_port(LINE))
}

/// Arrête la machine virtuelle.
pub fn stop() {
    // SAFETY: cet appareil arrête QEMU. Sans lui, l'écriture n'a pas d'effet.
    unsafe {
        asm!("out dx, eax", in("dx") EXIT, in("eax") 0_u32, options(nomem, nostack));
    }
}

/// Compteur du processeur, qui avance à vitesse constante.
pub fn ticks() -> u64 {
    // SAFETY: lire ce compteur n'a aucun effet.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// Appelle `work` avec une pile de `size` octets. Celle du micrologiciel n'en a que 128 Kio.
pub fn with_stack(size: usize, work: extern "C" fn()) {
    let mut stack: Vec<u8> = Vec::with_capacity(size);
    let top = (stack.as_mut_ptr() as usize + size) & !15;
    // SAFETY: `stack` reste en vie jusqu'au retour de `work`. `r12` est conservé par les
    // fonctions appelées, il rend donc la pile d'origine. Les 32 octets sont ceux que la
    // convention d'appel réserve.
    unsafe {
        asm!(
            "xchg rsp, r12",
            "sub rsp, 32",
            "call {work}",
            "mov rsp, r12",
            work = in(reg) work,
            inout("r12") top => _,
            clobber_abi("C"),
        );
    }
}
