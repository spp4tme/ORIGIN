//! Banc invité : exécute les commandes `nova` dans une machine virtuelle QEMU, sans disque ni
//! réseau. Les fichiers et l'entrée sont en mémoire, les réponses reviennent par la console de
//! mise au point. `outils/invite.py` prépare les demandes et lit les réponses.

mod machine;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use nova::Unreadable;
use nova::command::{self, Host, STACK_BYTES};
use nova::next::{Produced, System};

/// Processeur virtuel : la fréquence importe peu, seul l'ordre des instants compte.
const TICKS_PER_NANOSECOND: u64 = 2;

fn main() {
    machine::with_stack(STACK_BYTES, work);
}

extern "C" fn work() {
    // Sans cela, un défaut laisserait la machine attendre sans rien dire.
    std::panic::set_hook(Box::new(|defect| {
        eprintln!("{defect}");
        machine::stop();
    }));
    let mut requests = Requests(machine::requests());
    let count = requests.number();
    for _ in 0..count {
        let arguments: Vec<OsString> = requests.list().into_iter().map(OsString::from).collect();
        let names = requests.list();
        let files = names.into_iter().map(|name| (name, requests.bytes()));
        let mut memory = Memory {
            files: files.collect(),
            input: requests.bytes(),
            ..Memory::default()
        };
        let start = machine::ticks();
        let code = command::execute(&arguments, &mut memory);
        memory.answer(code, machine::ticks() - start);
    }
    machine::stop();
}

/// Demandes encore à lire. Chaque nombre a 8 octets, chaque suite d'octets suit sa longueur.
struct Requests(&'static [u8]);

impl Requests {
    fn take(&mut self, length: usize) -> &'static [u8] {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }

    fn number(&mut self) -> usize {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8));
        u64::from_le_bytes(bytes) as usize
    }

    fn bytes(&mut self) -> Vec<u8> {
        let length = self.number();
        self.take(length).to_vec()
    }

    fn list(&mut self) -> Vec<String> {
        let count = self.number();
        let texts = (0..count).map(|_| String::from_utf8_lossy(&self.bytes()).into_owned());
        texts.collect()
    }
}

/// Un PC réduit à sa mémoire. Les chemins s'y écrivent avec des `/`.
#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    written: Vec<String>,
    input: Vec<u8>,
    /// Octets de l'entrée déjà lus.
    read: usize,
    output: Vec<u8>,
    error: Vec<u8>,
}

impl Memory {
    fn answer(self, code: u8, ticks: u64) {
        let mut answer = Vec::new();
        let number = |value: u64, answer: &mut Vec<u8>| {
            answer.extend_from_slice(&value.to_le_bytes());
        };
        number(u64::from(code), &mut answer);
        number(ticks, &mut answer);
        for part in [&self.output, &self.error] {
            number(part.len() as u64, &mut answer);
            answer.extend_from_slice(part);
        }
        number(self.written.len() as u64, &mut answer);
        for name in &self.written {
            let content = self.files.get(name).map_or(&[][..], |content| content);
            for part in [name.as_bytes(), content] {
                number(part.len() as u64, &mut answer);
                answer.extend_from_slice(part);
            }
        }
        machine::send(&answer);
    }
}

/// Chemin écrit avec des `/`, sans dossier courant.
fn name(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let names = path.split('/').filter(|name| !matches!(*name, "" | "."));
    names.collect::<Vec<_>>().join("/")
}

impl System for Memory {
    fn read_input(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let rest = &self.input[self.read..];
        let count = rest.len().min(buffer.len());
        buffer[..count].copy_from_slice(&rest[..count]);
        self.read += count;
        Ok(count)
    }

    fn write_output(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.output.extend_from_slice(bytes);
        Ok(())
    }

    fn write_error(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.error.extend_from_slice(bytes);
        Ok(())
    }

    fn nanoseconds(&mut self) -> i64 {
        (machine::ticks() / TICKS_PER_NANOSECOND) as i64
    }
}

impl Host for Memory {
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, String> {
        let content = self.files.get(&name(path)).ok_or_else(|| {
            let path = path.display();
            format!("lecture de « {path} » impossible : fichier absent de la demande")
        })?;
        Ok(content[..content.len().min(limit + 1)].to_vec())
    }

    fn read_module(
        &mut self,
        root: &Path,
        module: &str,
        limit: usize,
    ) -> Result<Vec<u8>, Unreadable> {
        let place = self.find(root, module)?;
        self.read(&place, limit).map_err(|message| Unreadable {
            message,
            help: None,
        })
    }

    fn find(&mut self, root: &Path, file: &str) -> Result<PathBuf, Unreadable> {
        let place = command::place(root, file);
        match self.files.contains_key(&name(&place)) {
            true => Ok(place),
            false => Err(Unreadable {
                message: format!("aucun fichier {file}"),
                help: Some(format!("cherché dans « {} »", root.display())),
            }),
        }
    }

    fn path_in_root(&mut self, root: &Path, main: &Path) -> Option<String> {
        let (root, main) = (name(root), name(main));
        match root.is_empty() {
            true => Some(main),
            false => main.strip_prefix(&(root + "/")).map(String::from),
        }
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        let name = name(path);
        self.written.push(name.clone());
        self.files.insert(name, content.to_vec());
        Ok(())
    }

    fn build(&mut self, _: &[Produced], _: &Path) -> Result<(), String> {
        Err("cette machine n'a pas de compilateur".to_string())
    }
}
