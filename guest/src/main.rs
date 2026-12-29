//! Banc invité : exécute les commandes `nova` dans une machine virtuelle QEMU, sans disque ni
//! réseau. Les fichiers et l'entrée sont en mémoire, les réponses reviennent par la console de
//! mise au point. `outils/invite.py` prépare les demandes et lit les réponses.

mod live;
mod machine;
mod memory;
mod request;

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use nova::Unreadable;
use nova::command::{self, Host, STACK_BYTES};
use nova::next::services::{self, Mode, Services};
use nova::next::{Produced, System};

use memory::{Memory, plain};
use request::Requests;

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
    for _ in 0..requests.number() {
        let request = requests.request();
        let arguments: Vec<OsString> = request.arguments.into_iter().map(OsString::from).collect();
        let mut computer = Computer {
            memory: Memory::new(request.files),
            input: request.input,
            output: Vec::new(),
            error: Vec::new(),
        };
        let start = machine::ticks();
        let code = command::execute(&arguments, &mut computer);
        let ticks = machine::ticks() - start;
        let files = computer.memory.changes();
        let parts = [&computer.output[..], &computer.error];
        let answer = request::answer(code, ticks, parts, &files);
        match computer.memory.live {
            Some(_) => live::end(&answer),
            None => machine::send(&answer),
        }
    }
    machine::stop();
}

/// Un PC réduit à sa mémoire. Les chemins s'y écrivent avec des `/`.
struct Computer {
    memory: Memory,
    input: &'static [u8],
    output: Vec<u8>,
    error: Vec<u8>,
}

fn name(path: &Path) -> String {
    plain(&path.to_string_lossy())
}

impl System for Computer {
    fn read_input(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.input.len().min(buffer.len());
        let (read, rest) = self.input.split_at(count);
        buffer[..count].copy_from_slice(read);
        self.input = rest;
        Ok(count)
    }

    fn write_output(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.memory.live.is_some() {
            live::send(live::OUTPUT, 0, bytes);
            return Ok(());
        }
        self.output.extend_from_slice(bytes);
        Ok(())
    }

    fn write_error(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.memory.live.is_some() {
            live::send(live::ERROR, 0, bytes);
            return Ok(());
        }
        self.error.extend_from_slice(bytes);
        Ok(())
    }

    fn is_interactive(&mut self) -> bool {
        self.memory.live.is_some()
    }

    fn nanoseconds(&mut self) -> i64 {
        if let Some(live) = &self.memory.live {
            return live.nanoseconds();
        }
        (machine::ticks() / TICKS_PER_NANOSECOND) as i64 + self.memory.waited * 1_000_000
    }

    fn services(&mut self) -> &mut dyn Services {
        &mut self.memory
    }
}

impl Host for Computer {
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, String> {
        let content = self.memory.file_read(&name(path), usize::MAX);
        let mut content = content.map_err(|_| {
            let path = path.display();
            format!("lecture de « {path} » impossible : fichier absent de la demande")
        })?;
        content.truncate(limit + 1);
        Ok(content)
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
            is_absent: false,
        })
    }

    fn find(&mut self, root: &Path, file: &str) -> Result<PathBuf, Unreadable> {
        let place = command::place(root, file);
        match self.memory.file_kind(&name(&place)) {
            1 => Ok(place),
            _ => Err(Unreadable {
                message: format!("aucun fichier {file}"),
                help: Some(format!("cherché dans « {} »", root.display())),
                is_absent: true,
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
        let written = self.memory.file_write(&name(path), content, Mode::Replace);
        written.map_err(io::Error::other)
    }

    fn create_folder(&mut self, path: &Path) -> io::Result<()> {
        let created = self.memory.folder_create(&name(path));
        created.map(drop).map_err(io::Error::other)
    }

    fn create_new_folder(&mut self, path: &Path) -> io::Result<()> {
        match self.memory.folder_create(&name(path)) {
            Ok(true) => Ok(()),
            Ok(false) => Err(io::ErrorKind::AlreadyExists.into()),
            Err(error) => Err(io::Error::other(error)),
        }
    }

    fn build(&mut self, _: &[Produced], _: &Path) -> Result<(), String> {
        Err("cette machine n'a pas de compilateur".to_string())
    }
}
