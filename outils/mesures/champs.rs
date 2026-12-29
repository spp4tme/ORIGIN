//! Référence Rust de `champs.nova` : séparer le niveau et la durée écrite.

use std::io::{self, BufRead, Write};

#[path = "entree.rs"]
mod entree;

fn parts(line: &str) -> Option<(&str, &str)> {
    let (level, rest) = line.split_once('|')?;
    let (written, _message) = rest.split_once('|')?;
    Some((level, written))
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut rows, mut size, mut refused) = (0_i64, 0_i64, 0_i64);
    entree::each_line(input, |line| match line.and_then(parts) {
        Some((level, written)) => {
            rows += 1;
            size += level.len() as i64 + written.len() as i64;
        }
        None => refused += 1,
    })?;
    writeln!(output, "{rows} {size} {refused}")
}

fn main() -> io::Result<()> {
    entree::between(|input, output| run(input, output))
}
