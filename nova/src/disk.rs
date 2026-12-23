//! Lecture des fichiers. Un module se cherche de la même façon sous Windows et sous Linux :
//! son nom doit être celui du disque, majuscules comprises, et rien n'y passe par un lien.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use nova::{MAX_SOURCE_BYTES, Unreadable};

/// Lit au plus un octet de trop, assez pour constater qu'un fichier est trop
/// grand sans le charger en entier.
pub fn read(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut content = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max_bytes as u64 + 1).read_to_end(&mut content))
        .map_err(|error| format!("lecture de « {} » impossible : {error}", path.display()))?;
    Ok(content)
}

/// Emplacement d'un module, écrit comme les autres chemins de ce système.
pub fn place(root: &Path, module: &str) -> PathBuf {
    root.join(module.split('/').collect::<PathBuf>())
}

/// Chemin du fichier principal dans la racine, écrit comme celui d'un module. Rien s'il est
/// ailleurs.
pub fn path_in_root(root: &Path, main: &Path) -> Option<String> {
    let (root, main) = (fs::canonicalize(folder(root)), fs::canonicalize(main));
    let main = main.ok()?;
    let inside = main.strip_prefix(root.ok()?).ok()?;
    let names: Option<Vec<&str>> = inside.iter().map(|name| name.to_str()).collect();
    names.map(|names| names.join("/"))
}

/// Lit un module, désigné par son chemin dans la racine.
pub fn read_module(root: &Path, module: &str) -> Result<Vec<u8>, Unreadable> {
    read(&find(root, module)?, MAX_SOURCE_BYTES).map_err(|message| Unreadable {
        message,
        help: None,
    })
}

/// Emplacement d'un fichier ordinaire, atteint sans suivre de lien.
pub fn find(root: &Path, file: &str) -> Result<PathBuf, Unreadable> {
    let mut place = folder(root).to_path_buf();
    let mut names = file.split('/').peekable();
    while let Some(name) = names.next() {
        check_spelling(&place, name, file, root)?;
        place.push(name);
        let kind = fs::symlink_metadata(&place).map_err(|error| unreadable(&place, error))?;
        let is_last = names.peek().is_none();
        let problem = if kind.is_symlink() {
            "est un lien"
        } else if is_last && !kind.is_file() {
            "n'est pas un fichier"
        } else if !is_last && !kind.is_dir() {
            "n'est pas un dossier"
        } else {
            continue;
        };
        return Err(Unreadable {
            message: format!("« {name} » {problem}"),
            help: Some("il faut un fichier ordinaire, les liens ne sont pas suivis".to_string()),
        });
    }
    Ok(self::place(root, file))
}

/// Le dossier doit contenir exactement ce nom. Windows ouvrirait aussi le fichier avec
/// d'autres majuscules.
fn check_spelling(folder: &Path, name: &str, file: &str, root: &Path) -> Result<(), Unreadable> {
    let mut other = None;
    for entry in fs::read_dir(folder).map_err(|error| unreadable(folder, error))? {
        let found = entry
            .map_err(|error| unreadable(folder, error))?
            .file_name();
        if found == name {
            return Ok(());
        }
        if found.eq_ignore_ascii_case(name) {
            other = Some(found);
        }
    }
    let help = match other {
        Some(found) => {
            let found = found.to_string_lossy();
            format!("« {found} » existe, les majuscules comptent")
        }
        None if root.as_os_str().is_empty() => "cherché dans le dossier courant".to_string(),
        None => format!("cherché dans « {} »", root.display()),
    };
    Err(Unreadable {
        message: format!("aucun fichier {file}"),
        help: Some(help),
    })
}

fn unreadable(place: &Path, error: impl std::fmt::Display) -> Unreadable {
    Unreadable {
        message: format!("lecture de « {} » impossible : {error}", place.display()),
        help: None,
    }
}

/// `nova run programme.nova` a pour racine un chemin vide : le dossier courant.
fn folder(root: &Path) -> &Path {
    if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    }
}
