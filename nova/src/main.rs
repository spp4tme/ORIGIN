//! Commande `nova`. Seul endroit du paquet qui touche aux fichiers et au terminal.

mod disk;
mod toolchain;

use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{fs, panic, thread};

use nova::Unreadable;
use nova::command::{self, Host};
use nova::next::services::Services;
use nova::next::{Produced, System, host};

fn main() -> ExitCode {
    let worker = thread::Builder::new().stack_size(command::STACK_BYTES);
    let worker = worker.spawn(|| {
        let arguments: Vec<OsString> = env::args_os().skip(1).collect();
        let mut computer = Computer {
            start: Instant::now(),
            services: host::Computer::default(),
        };
        command::execute(&arguments, &mut computer)
    });
    // Windows ne donne qu'un mégaoctet de pile au fil principal. Celle-ci est réservée, pas
    // occupée.
    match worker.expect("création du fil d'exécution").join() {
        Ok(code) => ExitCode::from(code),
        Err(defect) => panic::resume_unwind(defect),
    }
}

/// Ce PC, avec les droits de la personne qui lance la commande.
struct Computer {
    start: Instant,
    services: host::Computer,
}

impl System for Computer {
    fn read_input(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        io::stdin().lock().read(buffer)
    }

    fn write_output(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut output = io::stdout().lock();
        output.write_all(bytes)?;
        output.flush()
    }

    fn write_error(&mut self, bytes: &[u8]) -> io::Result<()> {
        io::stderr().write_all(bytes)
    }

    fn nanoseconds(&mut self) -> i64 {
        i64::try_from(self.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    fn services(&mut self) -> &mut dyn Services {
        &mut self.services
    }

    fn is_interactive(&mut self) -> bool {
        io::stdout().is_terminal()
    }
}

impl Host for Computer {
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, String> {
        disk::read(path, limit)
    }

    fn read_module(
        &mut self,
        root: &Path,
        module: &str,
        limit: usize,
    ) -> Result<Vec<u8>, Unreadable> {
        disk::read_module(root, module, limit)
    }

    fn find(&mut self, root: &Path, file: &str) -> Result<PathBuf, Unreadable> {
        disk::find(root, file)
    }

    fn path_in_root(&mut self, root: &Path, main: &Path) -> Option<String> {
        disk::path_in_root(root, main)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        fs::write(path, content)
    }

    fn create_folder(&mut self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }

    fn create_new_folder(&mut self, path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }

    fn build(&mut self, sources: &[Produced], target: &Path) -> Result<(), String> {
        toolchain::compile(sources, target)
    }
}
