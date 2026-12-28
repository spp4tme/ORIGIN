//! Référence Rust de `examples/next/rebonds.nova` : même entrée, mêmes contrôles, même sortie.

use std::io::{self, BufRead, BufReader, BufWriter, Write};

struct Body {
    x: i64,
    speed: i64,
}

impl Body {
    fn step(&mut self, width: i64) {
        self.x += self.speed;
        if self.x < 0 {
            self.x = -self.x;
            self.speed = -self.speed;
        } else if self.x > width {
            self.x = 2 * width - self.x;
            self.speed = -self.speed;
        }
        // Un corps posé sur un bord repart vers l'intérieur.
        if self.x == 0 {
            self.speed = self.speed.abs();
        } else if self.x == width {
            self.speed = -self.speed.abs();
        }
    }
}

/// Les premiers entiers d'une ligne.
fn numbers<const COUNT: usize>(line: &str) -> io::Result<[i64; COUNT]> {
    let mut words = line.trim_end_matches(['\r', '\n']).split(' ');
    let mut numbers = [0; COUNT];
    for number in &mut numbers {
        let word = words.next().and_then(|word| word.parse().ok());
        *number = word.ok_or(io::ErrorKind::InvalidData)?;
    }
    Ok(numbers)
}

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    let [width, ticks, count] = numbers(&line)?;
    let mut bodies = Vec::with_capacity(count as usize);
    line.clear();
    while input.read_line(&mut line)? > 0 {
        let [x, speed] = numbers(&line)?;
        bodies.push(Body { x, speed });
        line.clear();
    }
    for _ in 0..ticks {
        for body in &mut bodies {
            body.step(width);
        }
    }
    for body in &bodies {
        writeln!(output, "{} {}", body.x, body.speed)?;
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
