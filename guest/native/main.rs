//! Banc des programmes natifs : exécute à la suite les programmes que `nova build --rust` a
//! produits, dans une machine virtuelle. `outils/natif.py` écrit `cases.rs`, qui les réunit, et
//! compile le tout. Ce PC n'exécute pas les programmes qui viennent d'être compilés.

mod allocations;
mod cases;
mod counts;
mod live;
mod machine;
mod memory;
mod platform;
mod request;
mod runtime;
mod services;
mod support;
mod texts;

/// La même que celle d'un programme natif : voir `platform.rs`.
const STACK_BYTES: usize = 256 << 20;

fn main() {
    machine::with_stack(STACK_BYTES, work);
}

extern "C" fn work() {
    // Sans cela, un défaut laisserait la machine attendre sans rien dire.
    std::panic::set_hook(Box::new(|defect| {
        eprintln!("{defect}");
        machine::stop();
    }));
    follow();
}

/// Exécute les demandes qui restent, puis arrête la machine.
pub fn follow() -> ! {
    while let Some(rank) = platform::begin() {
        cases::CASES[rank]();
        platform::answer(0);
    }
    loop {
        machine::stop();
    }
}
