//! Programmes NOVA livrés avec l'image.

use crate::command::Word;

/// Programmes et signes d'un nom, au plus.
const CAPACITY: usize = 64;
const NAME_LENGTH: usize = 32;

const EXTENSION: &str = ".nvc";

#[derive(Clone, Copy)]
struct Entry {
    name: [char; NAME_LENGTH],
    length: usize,
    file: &'static [u8],
}

pub struct Library {
    entries: [Entry; CAPACITY],
    count: usize,
    left_out: usize,
}

impl Library {
    pub const fn new() -> Self {
        let empty = Entry {
            name: ['\0'; NAME_LENGTH],
            length: 0,
            file: &[],
        };
        Library {
            entries: [empty; CAPACITY],
            count: 0,
            left_out: 0,
        }
    }

    /// Range un programme sous le nom de son fichier, sans extension et coupé s'il est trop
    /// long. `read` n'est appelée ni pour un autre fichier, ni pour un programme qui n'a plus
    /// de place.
    pub fn add<E>(
        &mut self,
        file_name: impl Iterator<Item = char> + Clone,
        read: impl FnOnce() -> Result<&'static [u8], E>,
    ) -> Result<(), E> {
        let length = file_name.clone().count();
        let Some(length) = length.checked_sub(EXTENSION.len()) else {
            return Ok(());
        };
        let extension = file_name.clone().skip(length);
        let is_program = extension
            .map(|sign| sign.to_ascii_lowercase())
            .eq(EXTENSION.chars());
        if !is_program || length == 0 {
            return Ok(());
        }
        let Some(entry) = self.entries.get_mut(self.count) else {
            self.left_out += 1;
            return Ok(());
        };
        entry.file = read()?;
        for (place, sign) in entry.name.iter_mut().zip(file_name) {
            *place = sign;
        }
        entry.length = length.min(NAME_LENGTH);
        self.count += 1;
        Ok(())
    }

    /// Nombre de programmes qui n'ont pas trouvé de place.
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// Vrai nom et fichier du programme que l'utilisateur appelle ainsi.
    pub fn find(&self, name: Word) -> Option<(Word<'_>, &'static [u8])> {
        self.programs()
            .find(|(known, _)| name.is(known.0.iter().copied()))
    }

    /// Nom et fichier de chaque programme, dans l'ordre de l'image.
    pub fn programs(&self) -> impl Iterator<Item = (Word<'_>, &'static [u8])> {
        let entries = self.entries[..self.count].iter();
        entries.map(|entry| (Word(&entry.name[..entry.length]), entry.file))
    }
}

impl Default for Library {
    fn default() -> Self {
        Library::new()
    }
}
