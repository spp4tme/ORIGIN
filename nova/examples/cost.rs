//! Ce que coûte un appel, phase par phase. Le lancement de `nova` n'y est pas.
//!
//! `cargo run --release -p nova --example cost`

use std::hint::black_box;
use std::time::Instant;
use std::{fs, path::Path};

use nova::Value;
use nova_vm::DEFAULT_BUDGET;

const ROUNDS: usize = 1_001;

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/calculs/deploiement.nova");
    let source = fs::read(&path).expect("bibliothèque lisible");
    let program = nova::analyze(&source).expect("bibliothèque valide");
    let values = [30, 4, 12].map(Value::Integer);
    measure("lecture", || fs::read(&path));
    measure("analyse", || nova::analyze(&source));
    measure("compilation, inutile ici", || nova::compile(&program));
    measure("calcul de duree(30, 4, 12)", || {
        let function = program.function("duree").expect("fonction connue");
        let call = function.prepare(&values).expect("valeurs acceptées");
        call.run(DEFAULT_BUDGET)
    });
}

fn measure<T>(phase: &str, work: impl Fn() -> T) {
    let mut durations: Vec<_> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            black_box(work());
            start.elapsed()
        })
        .collect();
    durations.sort();
    let micros = |index: usize| durations[index].as_secs_f64() * 1e6;
    println!(
        "{phase} : médiane {:.1} µs, de {:.1} à {:.1} pour 9 fois sur 10",
        micros(ROUNDS / 2),
        micros(ROUNDS / 20),
        micros(ROUNDS * 19 / 20)
    );
}
