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
pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let (mut rows, mut size, mut refused) = (0_i64, 0_i64, 0_i64);
    let mut lines = Lines::default();
    let mut source = Given(input);
    while let Some(row) = lines.row(&mut source, 65536) {
        match row {
            Row::Line(text) => {
                rows += 1;
                size += text.len() as i64
            }
            _ => refused += 1,
        }
    }
    writeln!(output, "{rows} {size} {refused}")
}
fn main() -> io::Result<()> {
    Ok(())
}
