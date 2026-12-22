//! Entrée de l'exécuteur.

#![no_std]
#![no_main]
#![allow(unsafe_code)]

use core::slice;

/// Première fonction, avec ce que le noyau donne : le fichier à exécuter et ses étapes.
// SAFETY: aucun autre symbole du programme ne porte ce nom.
#[unsafe(no_mangle)]
extern "sysv64" fn start(file: *const u8, bytes: usize, budget: u64) -> ! {
    // SAFETY: le noyau a rangé le fichier à cette adresse. Personne ne peut le modifier tant
    // que ce programme existe.
    let file = unsafe { slice::from_raw_parts(file, bytes) };
    origin_runner::run(file, budget)
}
