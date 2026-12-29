//! Référence Rust de `examples/next/parcours.nova` : même entrée, mêmes contrôles, même sortie.

use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

fn drawn(count: usize, seed: i64) -> Vec<i64> {
    let mut current = seed;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        current = (current * 1_103_515_245 + 12_345) % 2_147_483_648;
        values.push(current / 65_536 % 2_001 - 1_000);
    }
    values
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        let given: Option<Vec<i64>> = line
            .split_whitespace()
            .map(|word| word.parse().ok())
            .collect();
        let Some([count, turns, seed]) = given.as_deref() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "taille, tours et graine",
            ));
        };
        let mut values = drawn(*count as usize, *seed);
        for turn in 1..=*turns {
            let place = turn as usize % values.len();
            values[place] = turn;
            let total: i64 = values
                .iter()
                .filter(|value| **value > 0)
                .map(|value| value * 2)
                .sum();
            writeln!(output, "{total}")?;
        }
        line.clear();
    }
    output.flush()
}

fn main() -> io::Result<()> {
    let mut input = BufReader::with_capacity(1 << 16, io::stdin().lock());
    run(
        &mut input,
        &mut BufWriter::with_capacity(1 << 16, io::stdout().lock()),
    )
}
