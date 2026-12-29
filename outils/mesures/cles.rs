//! Référence Rust de `cles.nova` : une clé courte gardée de chaque longue ligne.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[path = "entree.rs"]
mod entree;

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut sizes: HashMap<String, i64> = HashMap::new();
    entree::each_line(input, |line| {
        let line = line.expect("ligne correcte");
        let key = line.split_once('|').map_or(line, |(key, _)| key);
        match sizes.get_mut(key) {
            Some(size) => *size += line.len() as i64,
            None => {
                sizes.insert(key.to_string(), line.len() as i64);
            }
        }
    })?;
    let total: i64 = sizes.values().sum();
    let keys: usize = sizes.keys().map(String::len).sum();
    writeln!(output, "{} {total} {keys}", sizes.len())
}

fn main() -> io::Result<()> {
    entree::between(|input, output| run(input, output))
}
