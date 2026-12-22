//! Ports d'entrée et de sortie du processeur. Ils mènent aux contrôleurs du PC, jamais à
//! la mémoire.

use core::arch::asm;

pub fn write(port: u16, value: u8) {
    // SAFETY: un port n'atteint pas la mémoire. L'appelant est dans `machine` et connaît
    // le contrôleur à qui il parle.
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags))
    };
}

pub fn read(port: u16) -> u8 {
    let value;
    // SAFETY: comme pour `write`.
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags))
    };
    value
}
