//! Référence Rust de `examples/next/creneaux.nova` : même entrée, mêmes contrôles, même sortie.

use std::io::{self, BufRead, BufReader, BufWriter, Write};

fn waves(posts: i64, batch: i64) -> i64 {
    (posts - 1) / batch + 1
}

fn smallest_batch(posts: i64, minutes: i64, window: i64) -> i64 {
    if window < minutes {
        return -1;
    }
    waves(posts, window / minutes)
}

/// Entier écrit avec des chiffres seulement.
fn natural(word: &str) -> Option<i64> {
    let is_written = !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    word.parse().ok().filter(|_| is_written)
}

/// Exactement quatre entiers positifs.
fn numbers(line: &str) -> Option<[i64; 4]> {
    let mut words = line
        .split(' ')
        .map(|word| natural(word).filter(|number| *number > 0));
    let numbers = [
        words.next()??,
        words.next()??,
        words.next()??,
        words.next()??,
    ];
    words.next().is_none().then_some(numbers)
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut line = String::new();
    let mut rank = 0;
    while input.read_line(&mut line)? > 0 {
        rank += 1;
        let text = line.strip_suffix('\n').unwrap_or(&line);
        let text = text.strip_suffix('\r').unwrap_or(text);
        let Some([posts, batch, minutes, window]) = numbers(text) else {
            let message = format!("ligne {rank} : quatre entiers positifs attendus");
            return Err(io::Error::new(io::ErrorKind::InvalidData, message));
        };
        let duration = waves(posts, batch) * minutes;
        let smallest = smallest_batch(posts, minutes, window);
        writeln!(output, "{duration} {smallest} {}", window - duration)?;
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
