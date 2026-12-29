//! Référence Rust de `examples/next/dictionnaire.nova` : même entrée, même sortie.
//!
//! Le dictionnaire de NOVA garde l'ordre des ajouts. Celui de Rust ne le garde pas : la référence
//! range donc les couples dans un `Vec`, et leur rang dans un `HashMap` ordinaire.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

fn advance(current: &mut i64) -> i64 {
    *current = (*current * 1_103_515_245 + 12_345) % 2_147_483_648;
    *current / 8
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        let given: Option<Vec<i64>> = line
            .split_whitespace()
            .map(|word| word.parse().ok())
            .collect();
        let Some(&[count, mut current]) = given.as_deref() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "nombre d'ajouts et graine",
            ));
        };
        let mut ranks: HashMap<i64, usize> = HashMap::new();
        let mut pairs: Vec<(i64, i64)> = Vec::new();
        for _ in 0..count {
            let key = advance(&mut current) % count;
            let rank = *ranks.entry(key).or_insert_with(|| {
                pairs.push((key, 0));
                pairs.len() - 1
            });
            pairs[rank].1 += 1;
        }
        let mut found = 0;
        for _ in 0..count {
            if let Some(rank) = ranks.get(&(advance(&mut current) % (2 * count))) {
                found += pairs[*rank].1;
            }
        }
        let total = pairs.iter().fold(0, |total, (key, times)| {
            (total * 31 + key * times) % 1_000_000_007
        });
        writeln!(output, "{} {found} {total}", pairs.len())?;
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
