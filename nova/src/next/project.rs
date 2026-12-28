//! Fichiers d'un programme moderne : suit chaque ligne `bring` à partir du fichier principal.
//! Un module amené par deux chemins n'est lu qu'une fois.

use std::collections::BTreeMap;

use super::syntax::{Bring, Unit};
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
}

/// Analyse le premier fichier, puis chaque module dans l'ordre où il est amené. `read` donne
/// le contenu d'un module d'après son chemin dans la racine.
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

impl<R: FnMut(&str) -> Result<Vec<u8>, Unreadable>> Walk<'_, R> {
    fn parse(&mut self, rank: usize) -> Result<(), Vec<Diagnostic>> {
        let file = rank as u16;
        let content = &self.sources[rank].content;
        let text = decode_within(content, file, MAX_SOURCE_BYTES).map_err(|error| vec![error])?;
        let unit = parser::parse(&lexer::tokenize(text, file)?.tokens)?;
        self.files.push(Loaded {
            unit,
            modules: Vec::new(),
        });
        Ok(())
    }

    fn follow(&mut self, rank: usize) -> Result<(), Vec<Diagnostic>> {
        self.open.push(rank);
        for bring in self.files[rank].unit.brings.clone() {
            let module = self.find(&bring)?;
            self.files[rank].modules.push(module);
        }
        self.open.pop();
        Ok(())
    }

    /// Rang du module amené, qui est lu s'il ne l'a pas encore été.
    fn find(&mut self, bring: &Bring) -> Result<usize, Vec<Diagnostic>> {
        let path = bring.file();
        let written = bring.written();
        let refuse = |code, message: String, help: &str| {
            Err(vec![bring.place().error(code, message).with_help(help)])
        };
        if path.len() > MAX_PATH_BYTES {
            let length = path.len();
            let message = format!("chemin de {length} octets, au-delà de {MAX_PATH_BYTES}");
            return refuse(Code::TooManySources, message, "raccourcissez les noms");
        }
        if let Some(known) = self.other_spelling(&path) {
            let message = format!("module « {written} » : « {known} » existe déjà");
            let help = "deux noms ne peuvent pas différer seulement par leurs majuscules";
            return refuse(Code::UnreadableModule, message, help);
        }
        let is_same = |source: &Source| source.path.as_ref() == Some(&path);
        if let Some(rank) = self.sources.iter().position(is_same) {
            if self.open.contains(&rank) {
                let message = format!("« {written} » finit par s'amener lui-même");
                let help = "placez ce que les deux emploient dans un troisième module";
                return refuse(Code::CyclicImport, message, help);
            }
            return Ok(rank);
        }
        if self.sources.len() > MAX_MODULES {
            let message = format!("plus de {MAX_MODULES} modules");
            return refuse(Code::TooManySources, message, "réunissez de petits modules");
        }
        let own = library::module(&path).map(|own| match own {
            Ok(source) => Ok(source.as_bytes().to_vec()),
            Err(known) => Err(Unreadable {
                message: "le langage n'a pas ce module".to_string(),
                help: Some(known),
            }),
        });
        let content = own
            .unwrap_or_else(|| (self.read)(&path))
            .map_err(|reason| {
                let message = format!("module « {written} » : {}", reason.message);
                let mut error = bring.place().error(Code::UnreadableModule, message);
                error.help = reason.help;
                vec![error]
            })?;
        self.bytes += content.len();
        if self.bytes > MAX_PROGRAM_BYTES {
            let message =
                format!("avec ce module, le programme dépasse {MAX_PROGRAM_BYTES} octets");
            let help = "cette limite vaut pour tous les fichiers réunis";
            return refuse(Code::TooManySources, message, help);
        }
        if Edition::of(&content) != Edition::Next {
            let message = format!("« {written} » suit l'édition historique");
            let help = "un programme moderne amène des modules qui commencent par « nova next »";
            return refuse(Code::UnreadableModule, message, help);
        }
        let rank = self.sources.len();
        self.sources.push(Source {
            path: Some(path),
            content,
        });
        self.parse(rank)?;
        if let Some(first) = self.files[rank].unit.script.first() {
            let error = first
                .place
                .error(Code::StatementInModule, "instruction dans un module");
            let help = "un module contient des déclarations, le programme les emploie";
            return Err(vec![error.with_help(help)]);
        }
        self.follow(rank)?;
        Ok(rank)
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
