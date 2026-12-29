use crate::runtime::{self as rt, Lines, Row};
use std::io::{self, BufRead, Read as _, Write};

struct Given<'a, R>(&'a mut R);
impl<R: BufRead> io::Read for Given<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        crate::platform::read_input(buffer)
    }
}
fn natural(word: &str) -> Option<i64> {
    if word.starts_with('-') {
        return None;
    }
    rt::decimal(word)
}
fn before<'t>(t: &'t str, p: u8) -> Option<&'t str> {
    rt::find_byte(t.as_bytes(), p).map(|at| &t[..at])
}
fn after<'t>(t: &'t str, p: u8) -> Option<&'t str> {
    rt::find_byte(t.as_bytes(), p).map(|at| &t[at + 1..])
}
fn entry(line: &str) -> Result<(&str, i64), &'static str> {
    let at = rt::find_byte(line.as_bytes(), b'|').ok_or("durée absente")?;
    let level = &line[..at];
    let rest = &line[at + 1..];
    let written = before(rest, b'|').ok_or("message absent")?;
    let duration = natural(written).ok_or("durée illisible")?;
    if level != "INFO" && level != "WARN" && level != "ERR" {
        return Err("niveau inconnu");
    }
    if written.len() > 5 || duration > 60000 {
        return Err("durée trop longue");
    }
    Ok((level, duration))
}
pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut valid, mut errors, mut total, mut refused) = (0_i64, 0_i64, 0_i64, 0_i64);
    let mut lines = Lines::default();
    let mut source = Given(input);
    while let Some(row) = lines.row(&mut source, 65536) {
        let found = match row {
            Row::Line(text) => entry(text).ok(),
            _ => None,
        };
        match found {
            Some((level, duration)) => {
                valid = valid.checked_add(1).unwrap();
                total = total.checked_add(duration).unwrap();
                if level == "ERR" {
                    errors += 1;
                }
            }
            None => refused += 1,
        }
    }
    writeln!(output, "{valid} {errors} {total} {refused}")
}
fn main() -> io::Result<()> {
    Ok(())
}
