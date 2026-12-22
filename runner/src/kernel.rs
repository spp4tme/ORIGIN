//! Demandes au noyau.

#![allow(unsafe_code)]

use core::arch::asm;

use origin_system::service::VECTOR;

/// Fait une demande et attend la réponse : zéro si elle est acceptée, le motif du refus sinon.
/// Le texte est désigné par son adresse et son nombre d'octets, que le noyau contrôle.
pub fn ask(service: u64, steps: u64, address: u64, bytes: u64) -> u64 {
    let answer;
    // SAFETY: le noyau ne modifie rien ici et ne change que le registre de la réponse.
    unsafe {
        asm!(
            "int {vector}",
            vector = const VECTOR,
            inout("rax") service => answer,
            in("rdi") steps,
            in("rsi") address,
            in("rdx") bytes,
            options(readonly, nostack, preserves_flags),
        )
    };
    answer
}
