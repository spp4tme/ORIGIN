//! Fichiers d'un programme moderne : suit chaque ligne `bring` à partir du fichier principal.
//! Un module amené par deux chemins n'est lu qu'une fois.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::syntax::{Bring, Embed, Place, Unit};
use super::{MAX_PROGRAM_BYTES, MAX_SOURCE_BYTES, lexer, library, parser};
use crate::diagnostic::{Code, Diagnostic};
use crate::edition::Edition;
use crate::lexer::decode_within;
use crate::project::{MAX_MODULES, MAX_PATH_BYTES, Source, Unreadable};

/// Un fichier analysé seul.
pub(super) struct Loaded {
    pub unit: Unit,
    /// Rang du fichier que désigne chacune de ses lignes `bring`.
    pub modules: Vec<usize>,
    /// Contenu de chaque fichier embarqué.
    pub texts: Vec<Rc<str>>,
}

/// Analyse le premier fichier, puis chaque module dans l'ordre où il est amené. `read` donne
/// le contenu d'un fichier d'après son chemin dans la racine.
pub(super) fn load(
    sources: &mut Vec<Source>,
    read: impl FnMut(&str) -> Result<Vec<u8>, Unreadable>,
) -> Result<Vec<Loaded>, Vec<Diagnostic>> {
    sources.truncate(1);
    let bytes = sources[0].content.len();
    let mut walk = Walk {
        sources,
        read,
        files: Vec::new(),
        open: Vec::new(),
        spellings: BTreeMap::new(),
        bytes,
    };
    if let Some(path) = walk.sources[0].path.clone() {
        walk.other_spelling(&path);
    }
    walk.parse(0)?;
    walk.follow(0)?;
    Ok(walk.files)
}

struct Walk<'s, R> {
    sources: &'s mut Vec<Source>,
    read: R,
    /// Un par source, dans le même ordre.
    files: Vec<Loaded>,
    /// Fichiers dont les modules ne sont pas encore tous lus.
    open: Vec<usize>,
    /// Chaque fichier et chaque dossier rencontrés, rangés sans leurs majuscules.
    spellings: BTreeMap<String, String>,
    bytes: usize,
}

type Checked<T> = Result<T, Vec<Diagnostic>>;

impl<R: FnMut(&str) -> Result<Vec<u8>, Unreadable>> Walk<'_, R> {
    fn parse(&mut self, rank: usize) -> Checked<()> {
        let file = rank as u16;
        let content = &self.sources[rank].content;
        let text = decode_within(content, file, MAX_SOURCE_BYTES).map_err(|error| vec![error])?;
        let unit = parser::parse(&lexer::tokenize(text, file)?.tokens)?;
        self.files.push(Loaded {
            unit,
            modules: Vec::new(),
            texts: Vec::new(),
        });
        Ok(())
    }

    fn follow(&mut self, rank: usize) -> Checked<()> {
        for embed in self.files[rank].unit.embeds.clone() {
            let text = self.embedded(rank, &embed)?;
            self.files[rank].texts.push(text);
        }
        self.open.push(rank);
        for bring in self.files[rank].unit.brings.clone() {
            let module = self.find(rank, &bring)?;
            self.files[rank].modules.push(module);
        }
        self.open.pop();
        Ok(())
    }

    /// Chemin d'un fichier voisin de celui-ci. Un source hors de la racine n'en connaît pas.
    fn beside(&self, rank: usize, name: &str) -> Option<String> {
        let path = self.sources[rank].path.as_ref()?;
        let folder = path.rfind('/').map_or(0, |at| at + 1);
        Some(format!("{}{name}", &path[..folder]))
    }

    /// Rang du module amené, qui est lu s'il ne l'a pas encore été. Il est à côté du fichier
    /// qui l'emploie, sinon dans la racine.
    fn find(&mut self, from: usize, bring: &Bring) -> Checked<usize> {
        let (name, place) = (bring.file(), bring.place());
        let written = format!("module « {} »", bring.written());
        let is_own = name.starts_with(library::FOLDER);
        let beside = self.beside(from, &name).filter(|_| !is_own);
        let mut paths: Vec<String> = beside.into_iter().chain([name]).collect();
        paths.dedup();
        let last = paths.len() - 1;
        for (rank, path) in paths.into_iter().enumerate() {
            check_length(&path, place)?;
            let is_same = |source: &Source| source.path.as_ref() == Some(&path);
            if let Some(known) = self.sources.iter().position(is_same) {
                if self.open.contains(&known) {
                    let message = format!("« {} » finit par s'amener lui-même", bring.written());
                    let help = "placez ce que les deux emploient dans un troisième module";
                    return refuse(place, Code::CyclicImport, message, help);
                }
                return Ok(known);
            }
            if self.sources.len() > MAX_MODULES {
                let message = format!("plus de {MAX_MODULES} modules");
                let help = "réunissez de petits modules";
                return refuse(place, Code::TooManySources, message, help);
            }
            let content = self.content(&path);
            if rank < last && content.as_ref().is_err_and(|reason| reason.is_absent) {
                continue;
            }
            if let Some(known) = self.other_spelling(&path) {
                let message = format!("{written} : « {known} » existe déjà");
                let help = "deux noms ne peuvent pas différer seulement par leurs majuscules";
                return refuse(place, Code::UnreadableModule, message, help);
            }
            let content = content.map_err(|reason| unreadable(&written, place, reason))?;
            return self.add(path, content, bring);
        }
        unreachable!("un module a au moins un chemin")
    }

    /// Contenu d'un fichier du langage ou du programme.
    fn content(&mut self, path: &str) -> Result<Vec<u8>, Unreadable> {
        match library::file(path) {
            None => (self.read)(path),
            Some(Ok(source)) => Ok(source.as_bytes().to_vec()),
            Some(Err(known)) => Err(Unreadable {
                message: "le langage n'a pas ce module".to_string(),
                help: Some(known),
                is_absent: true,
            }),
        }
    }

    /// Lit un module, puis ceux qu'il amène.
    fn add(&mut self, path: String, content: Vec<u8>, bring: &Bring) -> Checked<usize> {
        self.count(content.len(), bring.place())?;
        if Edition::of(&content) != Edition::Next {
            let message = format!("« {} » suit l'édition historique", bring.written());
            let help = "un programme moderne amène des modules qui commencent par « nova next »";
            return refuse(bring.place(), Code::UnreadableModule, message, help);
        }
        let rank = self.sources.len();
        self.sources.push(Source {
            path: Some(path),
            content,
        });
        self.parse(rank)?;
        if let Some(first) = self.files[rank].unit.script.first() {
            let message = "instruction dans un module".to_string();
            let help = "un module contient des déclarations, le programme les emploie";
            return refuse(first.place, Code::StatementInModule, message, help);
        }
        self.follow(rank)?;
        Ok(rank)
    }

    /// Contenu d'un fichier embarqué. Il voyage avec le source qui l'emploie : il est à côté de
    /// lui, ou dans un de ses sous-dossiers.
    fn embedded(&mut self, from: usize, embed: &Embed) -> Checked<Rc<str>> {
        let place = embed.place;
        let written = format!("fichier « {} »", embed.path);
        let is_plain =
            |name: &str| !matches!(name, "" | "." | "..") && !name.contains(['\\', ':', '\0']);
        if !embed.path.split('/').all(is_plain) {
            let message = format!("{written} : ce n'est pas un voisin de ce source");
            let help = "écrivez son chemin à partir d'ici, comme \"vue/page.html\"";
            return refuse(place, Code::UnreadableModule, message, help);
        }
        let beside = self.beside(from, &embed.path);
        let path = beside.unwrap_or_else(|| embed.path.to_string());
        check_length(&path, place)?;
        let content = self.content(&path);
        let content = content.map_err(|reason| unreadable(&written, place, reason))?;
        self.count(content.len(), place)?;
        let text = String::from_utf8(content).or_else(|_| {
            let message = format!("{written} : il n'est pas en UTF-8");
            let help = "seul un texte peut être embarqué";
            refuse(place, Code::UnreadableModule, message, help)
        })?;
        Ok(Rc::from(text))
    }

    /// Compte les octets d'un fichier de plus.
    fn count(&mut self, bytes: usize, place: Place) -> Checked<()> {
        self.bytes += bytes;
        if self.bytes <= MAX_PROGRAM_BYTES {
            return Ok(());
        }
        let message = format!("avec ce fichier, le programme dépasse {MAX_PROGRAM_BYTES} octets");
        let help = "cette limite vaut pour tous les fichiers réunis";
        refuse(place, Code::TooManySources, message, help)
    }

    /// Autre écriture déjà connue de ce fichier ou d'un de ses dossiers.
    fn other_spelling(&mut self, path: &str) -> Option<String> {
        let separators = path.match_indices('/').map(|(at, _)| at);
        separators.chain([path.len()]).find_map(|end| {
            let part = &path[..end];
            let known = self.spellings.entry(part.to_ascii_lowercase());
            let known = known.or_insert_with(|| part.to_string());
            (known != part).then(|| known.clone())
        })
    }
}

fn refuse<T>(place: Place, code: Code, message: String, help: &str) -> Checked<T> {
    Err(vec![place.error(code, message).with_help(help)])
}

fn check_length(path: &str, place: Place) -> Checked<()> {
    let length = path.len();
    if length <= MAX_PATH_BYTES {
        return Ok(());
    }
    let message = format!("chemin de {length} octets, au-delà de {MAX_PATH_BYTES}");
    refuse(
        place,
        Code::TooManySources,
        message,
        "raccourcissez les noms",
    )
}

fn unreadable(written: &str, place: Place, reason: Unreadable) -> Vec<Diagnostic> {
    let message = format!("{written} : {}", reason.message);
    let mut error = place.error(Code::UnreadableModule, message);
    error.help = reason.help;
    vec![error]
}
