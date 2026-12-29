//! Édition moderne de NOVA, annoncée par `nova next`. Son contrat est `docs/NOVA-NEXT.md`.
//!
//! Un source passe par les jetons, l'arbre, puis le programme contrôlé. Chaque moteur part de
//! ce dernier.

mod check;
mod compare;
mod fusion;
mod interpreter;
mod layout;
mod lexer;
mod library;
mod native;
mod parser;
mod portable;
mod primitives;
mod project;
mod runtime;
mod serve;
mod syntax;
mod typed;
mod types;
mod value;

// Joint tel quel aux programmes natifs, comme `runtime`, qui l'emploie aussi ici.
#[allow(dead_code)]
mod counts;

// De même. Le second réalise le premier sur un PC.
pub mod host;
pub mod services;

// De même. Ici, seuls leurs tests les emploient.
#[cfg(test)]
#[allow(dead_code)]
mod platform;
#[cfg(test)]
#[allow(dead_code)]
mod support;
#[cfg(test)]
#[allow(dead_code)]
mod texts;

use crate::diagnostic::Diagnostic;
use crate::project::{Source, Unreadable};
pub use compare::{Comparison, compare};
pub use fusion::describe;
pub use interpreter::{Ending, Settings, System, interpret};
pub use layout::format;
use library::{PRIMITIVES, Primitive};
pub use native::{Manner, Produced, translate};
pub use portable::port;
pub use typed::Program;

/// Fichiers d'un nouveau projet, le programme en premier.
pub const TEMPLATE: [(&str, &str); 2] = [
    ("principal.nova", include_str!("template/principal.nova")),
    ("calculs.nova", include_str!("template/calculs.nova")),
];

/// Octets d'un fichier.
pub const MAX_SOURCE_BYTES: usize = 1 << 20;
/// Octets de tous les fichiers d'un programme.
pub const MAX_PROGRAM_BYTES: usize = 4 << 20;

/// Analyse un programme moderne et ses modules. Renvoie toutes les fautes trouvées, dans
/// l'ordre des fichiers et des lignes.
pub(crate) fn analyze(
    sources: &mut Vec<Source>,
    read: impl FnMut(&str) -> Result<Vec<u8>, Unreadable>,
) -> Result<Program, Vec<Diagnostic>> {
    let loaded = project::load(sources, read)?;
    let library = own_unit(library::SOURCE, loaded.len() as u16);
    let primitives: Vec<(&str, syntax::Unit, Primitive)> = PRIMITIVES
        .iter()
        .map(|(module, signature, primitive)| {
            let source = format!("nova next\n{signature}\nend\n");
            (*module, own_unit(&source, 0), *primitive)
        })
        .collect();
    let files = loaded
        .iter()
        .zip(sources)
        .map(|(file, source)| check::File {
            unit: &file.unit,
            path: source.path.clone().unwrap_or_default(),
            modules: file.modules.clone(),
            texts: file.texts.clone(),
        });
    check::check(files.collect(), &library, &primitives)
}

/// Arbre d'un source qui fait partie du langage.
fn own_unit(source: &str, file: u16) -> syntax::Unit {
    let tokens = lexer::tokenize(source, file).expect("jetons de la bibliothèque");
    parser::parse(&tokens.tokens).expect("grammaire de la bibliothèque")
}
