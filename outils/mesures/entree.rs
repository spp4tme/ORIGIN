//! Lecture par lignes des références Rust, comme dans `journaux.rs` : une ligne à la fois, dans une
//! place réemployée, sans garder plus que la longueur permise.

use std::io::{self, BufRead, BufWriter, Read, Write};

const LONGEST_LINE: usize = 65_536;

/// Prochaine ligne dans `line`. Rien à la fin, faux si elle est trop longue.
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

/// Donne chaque ligne à `see`, ou rien si elle est trop longue ou mal codée.
pub fn each_line(input: &mut impl BufRead, mut see: impl FnMut(Option<&str>)) -> io::Result<()> {
    let mut line = Vec::new();
    while let Some(is_short) = read_line(input, &mut line)? {
        see(std::str::from_utf8(&line).ok().filter(|_| is_short));
    }
    Ok(())
}

/// Lance `run` entre l'entrée et la sortie de ce processus, avec des tampons de 64 Kio.
#[allow(dead_code)]
pub fn between(
    run: impl FnOnce(
        &mut io::BufReader<io::StdinLock<'static>>,
        &mut BufWriter<io::StdoutLock<'static>>,
    ) -> io::Result<()>,
) -> io::Result<()> {
    let mut output = BufWriter::with_capacity(1 << 16, io::stdout().lock());
    let mut input = io::BufReader::with_capacity(1 << 16, io::stdin().lock());
    run(&mut input, &mut output)?;
    output.flush()
}
