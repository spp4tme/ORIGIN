//! Référence Rust de `examples/next/demarrage.nova` : même sortie.

use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

pub fn run(_input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    writeln!(output, "prêt")?;
    output.flush()
}

fn main() -> io::Result<()> {
    let mut input = BufReader::with_capacity(1 << 16, io::stdin().lock());
    run(
        &mut input,
        &mut BufWriter::with_capacity(1 << 16, io::stdout().lock()),
    )
}
