//! Référence Rust de `durees.nova` : convertir la durée de chaque ligne.

use std::io::{self, BufRead, Write};

#[path = "entree.rs"]
mod entree;

/// Entier écrit avec des chiffres seulement.
fn natural(word: &str) -> Option<i64> {
    let is_written = !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    word.parse().ok().filter(|_| is_written)
}

fn duration(line: &str) -> Option<i64> {
    let (_level, rest) = line.split_once('|')?;
    let (written, _message) = rest.split_once('|')?;
    natural(written)
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut rows, mut total, mut refused) = (0_i64, 0_i64, 0_i64);
    entree::each_line(input, |line| match line.and_then(duration) {
        Some(duration) => {
            rows += 1;
            total += duration;
        }
        None => refused += 1,
    })?;
    writeln!(output, "{rows} {total} {refused}")
}

fn main() -> io::Result<()> {
    entree::between(|input, output| run(input, output))
}
