//! Référence Rust de `gardees.nova` : compter par site et garder les messages d'erreur. Seul ce
//! qui est gardé est copié.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[path = "entree.rs"]
mod entree;

pub fn run(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut kept: Vec<String> = Vec::new();
    entree::each_line(input, |line| {
        let line = line.expect("ligne correcte");
        let (level, rest) = line.split_once('|').unwrap_or(("", ""));
        let message = rest.split_once('|').map_or("", |(_, message)| message);
        let site = message.split_once('|').map_or(message, |(site, _)| site);
        match counts.get_mut(site) {
            Some(count) => *count += 1,
            None => {
                counts.insert(site.to_string(), 1);
            }
        }
        if level == "ERR" {
            kept.push(message.to_string());
        }
    })?;
    let size: usize = kept.iter().map(String::len).sum();
    let rows: i64 = counts.values().sum();
    writeln!(output, "{} {rows} {} {size}", counts.len(), kept.len())
}

fn main() -> io::Result<()> {
    entree::between(|input, output| run(input, output))
}
