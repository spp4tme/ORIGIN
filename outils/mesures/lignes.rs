//! Référence Rust de `lignes.nova` : lire chaque ligne et mesurer sa taille.

use std::io::{self, BufRead, Write};

#[path = "entree.rs"]
mod entree;

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut rows, mut size, mut refused) = (0_i64, 0_i64, 0_i64);
    entree::each_line(input, |line| match line {
        Some(line) => {
            rows += 1;
            size += line.len() as i64;
        }
        None => refused += 1,
    })?;
    writeln!(output, "{rows} {size} {refused}")
}

fn main() -> io::Result<()> {
    entree::between(|input, output| run(input, output))
}
