//! Référence Rust de `examples/next/journaux.nova` : même entrée, mêmes contrôles, même sortie.

use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

const LONGEST_LINE: usize = 65_536;
const LONGEST_DURATION: i64 = 60_000;

struct Entry<'l> {
    level: &'l str,
    duration: i64,
}

/// Une ligne correcte : NIVEAU|durée|message, où le message peut contenir d'autres « | ».
fn entry(line: &str) -> Option<Entry<'_>> {
    let (level, rest) = line.split_once('|')?;
    let (written, _message) = rest.split_once('|')?;
    if !matches!(level, "INFO" | "WARN" | "ERR") {
        return None;
    }
    let is_written = matches!(written.len(), 1..=5) && written.bytes().all(|b| b.is_ascii_digit());
    let duration = written.parse().ok().filter(|_| is_written)?;
    (duration <= LONGEST_DURATION).then_some(Entry { level, duration })
}

/// Prochaine ligne dans `line`, sans garder plus que la longueur permise. Rien à la fin.
fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<Option<bool>> {
    line.clear();
    let longest = LONGEST_LINE as u64 + 2;
    if input.take(longest).read_until(b'\n', line)? == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
    } else if line.len() > LONGEST_LINE {
        // La suite de cette ligne est passée sans être gardée.
        loop {
            let buffer = input.fill_buf()?;
            let (length, is_over) = match buffer.iter().position(|byte| *byte == b'\n') {
                Some(length) => (length + 1, true),
                None => (buffer.len(), buffer.is_empty()),
            };
            input.consume(length);
            if is_over {
                break;
            }
        }
    }
    Ok(Some(line.len() <= LONGEST_LINE))
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut valid, mut errors, mut total, mut refused) = (0_i64, 0_i64, 0_i64, 0_i64);
    let mut line = Vec::new();
    while let Some(is_short) = read_line(input, &mut line)? {
        let text = std::str::from_utf8(&line).ok().filter(|_| is_short);
        match text.and_then(entry) {
            Some(entry) => {
                valid += 1;
                total += entry.duration;
                errors += i64::from(entry.level == "ERR");
            }
            None => refused += 1,
        }
    }
    writeln!(output, "{valid} {errors} {total} {refused}")?;
    output.flush()
}

fn main() -> io::Result<()> {
    let mut input = BufReader::with_capacity(1 << 16, io::stdin().lock());
    run(
        &mut input,
        &mut BufWriter::with_capacity(1 << 16, io::stdout().lock()),
    )
}
