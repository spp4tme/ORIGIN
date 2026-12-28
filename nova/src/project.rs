//! Programme en plusieurs fichiers : suit les imports à partir du fichier principal, dans
//! l'ordre fixé par `docs/NOVA-4.md`, puis réunit tout ce qu'ils contiennent.
//!
//! Aucun fichier n'est lu ici. L'appelant donne chaque module d'après son chemin.

use std::collections::{BTreeSet, HashMap};
use std::mem;

use crate::ast::{File, Import, Module, Name, Program};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::edition::Edition;
use crate::lexer::{MAX_SOURCE_BYTES, decode, tokenize};
use crate::{calls, checker, next, parser};

/// Modules d'un programme, sans compter le fichier principal.
pub const MAX_MODULES: usize = 64;
/// Octets du chemin d'un module, comme `calculs/vagues.nova`.
pub const MAX_PATH_BYTES: usize = 128;

/// Fichiers d'un programme, dans l'ordre de leur lecture. Le premier est le fichier principal.
#[derive(Clone, Debug)]
pub struct Project {
    sources: Vec<Source>,
}

#[derive(Clone, Debug)]
pub struct Source {
    /// Chemin dans la racine, avec des `/` sur tous les systèmes. Seul un fichier principal
    /// rangé ailleurs n'en a pas.
    pub path: Option<String>,
    pub content: Vec<u8>,
}

/// Raison pour laquelle un module ne peut pas être lu.
#[derive(Clone, Debug)]
pub struct Unreadable {
    pub message: String,
    pub help: Option<String>,
    /// Vrai si rien ne porte ce nom : il peut alors être cherché ailleurs.
    pub is_absent: bool,
}

impl Project {
    /// `path` est le chemin du fichier principal dans la racine, s'il y est.
    pub fn new(path: Option<String>, content: Vec<u8>) -> Self {
        Project {
            sources: vec![Source { path, content }],
        }
    }

    /// Étapes 1 à 4 : renvoie un programme valide, ou sa première erreur. `read` donne le
    /// contenu d'un module d'après son chemin dans la racine. Elle peut s'arrêter un octet
    /// après [`MAX_SOURCE_BYTES`].
    pub fn analyze(
        &mut self,
        read: impl FnMut(&str) -> Result<Vec<u8>, Unreadable>,
    ) -> Result<Program, Diagnostic> {
        self.sources.truncate(1);
        let mut walk = Walk {
            sources: &mut self.sources,
            read,
            files: Vec::new(),
            open: Vec::new(),
            spellings: HashMap::new(),
            bytes: 0,
        };
        walk.start()?;
        let files = walk.files;
        let mut program = self.gather(files);
        checker::check(&mut program)?;
        calls::check(&mut program)?;
        Ok(program)
    }

    /// Édition du fichier principal. Elle dit laquelle des deux analyses lui convient.
    pub fn edition(&self) -> Edition {
        Edition::of(&self.sources[0].content)
    }

    /// De même pour l'édition moderne. Renvoie toutes les fautes trouvées. `read` peut
    /// s'arrêter un octet après [`next::MAX_SOURCE_BYTES`].
    pub fn analyze_next(
        &mut self,
        read: impl FnMut(&str) -> Result<Vec<u8>, Unreadable>,
    ) -> Result<next::Program, Vec<Diagnostic>> {
        next::analyze(&mut self.sources, read)
    }

    /// Fichier où se trouve cet emplacement.
    pub fn source(&self, position: Position) -> &Source {
        &self.sources[usize::from(position.file)]
    }

    /// Chemin de chaque module lu, dans l'ordre de lecture.
    pub fn modules(&self) -> impl Iterator<Item = &str> {
        let modules = self.sources.iter().skip(1);
        modules.filter_map(|source| source.path.as_deref())
    }

    /// Réunit les fichiers en un seul programme.
    fn gather(&self, files: Vec<File>) -> Program {
        let path = |rank: usize| match rank {
            0 => String::new(),
            _ => self.sources[rank].path.clone().unwrap_or_default(),
        };
        let mut texts: BTreeSet<String> =
            files.iter().flat_map(|file| file.texts.clone()).collect();
        for (rank, file) in files.iter().enumerate().skip(1) {
            if !file.functions.is_empty() {
                texts.insert(path(rank));
            }
        }
        let texts: Vec<String> = texts.into_iter().collect();
        let rank_of = |text: &String| texts.binary_search(text).unwrap_or_default() as u16;
        let mut program = Program {
            files: Vec::new(),
            functions: Vec::new(),
            statements: Vec::new(),
            start: None,
            variables: 0,
            texts: Vec::new(),
            arrays: Vec::new(),
            places: 0,
        };
        for (rank, file) in files.into_iter().enumerate() {
            program.files.push(Module {
                path: path(rank),
                imports: file.imports.into_iter().map(|one| one.module).collect(),
                texts: file.texts.iter().map(rank_of).collect(),
            });
            program.functions.extend(file.functions);
            if rank == 0 {
                (program.statements, program.start) = (file.statements, file.start);
            }
        }
        program.texts = texts;
        program
    }
}

struct Walk<'s, R> {
    sources: &'s mut Vec<Source>,
    read: R,
    /// Un par source, dans le même ordre.
    files: Vec<File>,
    /// Rang des fichiers dont les imports ne sont pas encore tous suivis.
    open: Vec<usize>,
    /// Chaque fichier et chaque dossier rencontrés, tels qu'ils sont écrits, rangés sans leurs
    /// majuscules.
    spellings: HashMap<String, String>,
    /// Octets de tous les fichiers lus.
    bytes: usize,
}

impl<R: FnMut(&str) -> Result<Vec<u8>, Unreadable>> Walk<'_, R> {
    fn start(&mut self) -> Result<(), Diagnostic> {
        let Source { path, content } = &self.sources[0];
        self.bytes = content.len();
        if let Some(path) = path.clone() {
            self.other_spelling(&path);
        }
        let main = self.parse(0)?;
        self.files.push(main);
        self.follow(0)
    }

    fn parse(&self, rank: usize) -> Result<File, Diagnostic> {
        let file = rank as u16;
        let text = decode(&self.sources[rank].content, file)?;
        parser::parse(&tokenize(text, file)?)
    }

    /// Suit les imports d'un fichier. Chaque nom de module reçoit le rang du sien.
    fn follow(&mut self, rank: usize) -> Result<(), Diagnostic> {
        self.open.push(rank);
        let mut imports = mem::take(&mut self.files[rank].imports);
        for import in &mut imports {
            import.module.number = self.find(import)? as u16;
        }
        self.files[rank].imports = imports;
        self.open.pop();
        Ok(())
    }

    /// Rang du fichier importé, qui est lu s'il ne l'a pas encore été.
    fn find(&mut self, import: &Import) -> Result<usize, Diagnostic> {
        let path = import.path();
        let refuse = |code, message: String, help: &str| {
            let error = Diagnostic::new(code, first(import).position, width(import), message);
            Err(error.with_help(help))
        };
        if path.len() > MAX_PATH_BYTES {
            let message = format!(
                "chemin de {} octets, au-delà de {MAX_PATH_BYTES}",
                path.len()
            );
            return refuse(Code::TooManySources, message, "raccourcissez les noms");
        }
        if let Some(known) = self.other_spelling(&path) {
            let message = format!("module « {} » : « {known} » existe déjà", import.written());
            let help = "deux noms ne peuvent pas différer seulement par leurs majuscules";
            return refuse(Code::UnreadableModule, message, help);
        }
        let is_same = |source: &Source| source.path.as_ref() == Some(&path);
        if let Some(rank) = self.sources.iter().position(is_same) {
            if self.open.contains(&rank) {
                let message = format!("« {} » finit par s'importer lui-même", import.written());
                let help = "placez les fonctions communes dans un troisième module";
                return refuse(Code::CyclicImport, message, help);
            }
            return Ok(rank);
        }
        if self.sources.len() > MAX_MODULES {
            let message = format!("plus de {MAX_MODULES} modules");
            return refuse(Code::TooManySources, message, "réunissez de petits modules");
        }
        let content = (self.read)(&path).map_err(|reason| {
            let message = format!("module « {} » : {}", import.written(), reason.message);
            let place = first(import).position;
            let mut error = Diagnostic::new(Code::UnreadableModule, place, width(import), message);
            error.help = reason.help;
            error
        })?;
        self.bytes += content.len();
        if self.bytes > MAX_SOURCE_BYTES {
            let message = format!("avec ce module, le programme dépasse {MAX_SOURCE_BYTES} octets");
            let help = "cette limite vaut pour tous les fichiers réunis";
            return refuse(Code::TooManySources, message, help);
        }
        let rank = self.sources.len();
        self.sources.push(Source {
            path: Some(path),
            content,
        });
        let file = self.parse(rank)?;
        if let Some(start) = file.start {
            let message = "instruction dans un module";
            let error = Diagnostic::new(Code::StatementInModule, start, 1, message);
            return Err(
                error.with_help("un module contient des fonctions, le programme les emploie")
            );
        }
        self.files.push(file);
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

fn first(import: &Import) -> &Name {
    import.folders.first().unwrap_or(&import.module)
}

/// Du premier au dernier nom, s'ils sont sur la même ligne.
fn width(import: &Import) -> u32 {
    let (first, last) = (first(import), &import.module);
    let end = if first.position.line == last.position.line {
        last
    } else {
        first
    };
    end.position.column + end.text.len() as u32 - first.position.column
}
