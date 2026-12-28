//! Compare l'interpréteur de l'édition moderne et la machine virtuelle sur un même programme.
//!
//! Les deux moteurs ne comptent pas les mêmes étapes : seuls comptent les affichages, le code
//! d'une erreur et son endroit.

use std::fmt;
use std::io;

use nova_vm::{Machine, Stop};

use super::interpreter::{Ending, Settings, System, interpret};
use super::runtime::mix;
use super::services::Services;
use super::typed::Program;

/// Octets de chaque sortie gardés pour montrer une différence.
const MAX_KEPT_BYTES: usize = 1 << 20;

#[derive(Clone, Debug)]
pub struct Comparison {
    interpreter: Reply,
    machine: Reply,
}

/// Ce qu'une personne observe d'un moteur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reply {
    /// Début de la sortie.
    kept: Vec<u8>,
    bytes: u64,
    lines: u64,
    /// Empreinte de toute la sortie, y compris ce qui n'est pas gardé.
    digest: u64,
    /// Code et endroit de l'erreur qui l'arrête, s'il y en a une.
    stop: Option<(&'static str, String)>,
}

impl Reply {
    fn write(&mut self, bytes: &[u8]) {
        let free = MAX_KEPT_BYTES - self.kept.len();
        self.kept.extend_from_slice(&bytes[..bytes.len().min(free)]);
        self.bytes += bytes.len() as u64;
        self.lines += bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
        // Octet par octet : l'empreinte ne dépend pas de la façon de les grouper.
        for byte in bytes {
            self.digest = mix(self.digest, u64::from(*byte) + 1);
        }
    }
}

impl System for Reply {
    fn read_input(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }

    fn write_output(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write(bytes);
        Ok(())
    }

    fn write_error(&mut self, _: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn nanoseconds(&mut self) -> i64 {
        0
    }

    fn services(&mut self) -> &mut dyn Services {
        unreachable!("un programme de la machine virtuelle n'a aucun service")
    }
}

impl nova_vm::Output for Reply {
    type Error = ();

    fn print(&mut self, value: impl fmt::Display) -> Result<(), ()> {
        self.write(format!("{value}\n").as_bytes());
        Ok(())
    }
}

/// Exécute `program` avec l'interpréteur et `bytecode` avec la machine virtuelle, `budget`
/// étapes au plus chacun.
pub fn compare(program: &Program, bytecode: &nova_vm::Program, budget: u64) -> Comparison {
    let mut interpreter = Reply::default();
    let settings = Settings {
        budget: Some(budget),
        ..Settings::default()
    };
    if let Ending::Stopped(error) = interpret(program, &mut interpreter, &settings) {
        let position = error.position;
        let place = format!("{}:{}", position.line, position.column);
        let file = program.files.get(usize::from(position.file));
        interpreter.stop = Some((
            error.code.as_str(),
            match file.filter(|_| position.file > 0) {
                Some(module) => format!("{module}:{place}"),
                None => place,
            },
        ));
    }
    let mut machine = Reply::default();
    match Machine::new().run(bytecode, &mut machine, budget) {
        Ok(()) | Err(Stop::Output(())) => {}
        Err(Stop::Failed { place, failure }) => {
            machine.stop = Some((failure.code(), place.to_string()));
        }
        Err(Stop::Broken) => unreachable!("défaut de la machine virtuelle sur un fichier accepté"),
    }
    Comparison {
        interpreter,
        machine,
    }
}

impl Comparison {
    pub fn agrees(&self) -> bool {
        self.interpreter == self.machine
    }

    /// Première ligne affichée différemment, si le début des sorties la contient.
    fn difference(&self) -> Option<(usize, String, String)> {
        let lines = |reply: &Reply| {
            let text = String::from_utf8_lossy(&reply.kept).into_owned();
            text.lines().map(String::from).collect::<Vec<_>>()
        };
        let (own, other) = (lines(&self.interpreter), lines(&self.machine));
        let line = |lines: &[String], rank: usize| match lines.get(rank) {
            Some(line) => format!("affiche {line}"),
            None => "n'affiche plus rien".to_string(),
        };
        let rank =
            (0..own.len().max(other.len())).find(|&rank| own.get(rank) != other.get(rank))?;
        Some((rank + 1, line(&own, rank), line(&other, rank)))
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let plural = if self.lines > 1 { "s" } else { "" };
        write!(formatter, "{} ligne{plural}, ", self.lines)?;
        match &self.stop {
            None => write!(formatter, "fin normale"),
            Some((code, place)) => write!(formatter, "erreur[{code}] en {place}"),
        }
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "Interpréteur : {}.", self.interpreter)?;
        writeln!(formatter, "Machine virtuelle : {}.", self.machine)?;
        if self.agrees() {
            return writeln!(formatter, "Même réponse.");
        }
        if let Some((line, own, other)) = self.difference() {
            writeln!(
                formatter,
                "Ligne {line} : l'interpréteur {own}, la machine {other}."
            )?;
        }
        writeln!(formatter, "Réponses différentes.")
    }
}
