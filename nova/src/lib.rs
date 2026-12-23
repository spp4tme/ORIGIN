//! Langage NOVA-4 : analyse, interpréteur de référence et compilateur.
//!
//! Les contrats du langage sont `docs/NOVA-0.md` à `docs/NOVA-4.md`, ceux du bytecode
//! `docs/NVC-2.md` à `docs/NVC-5.md`. La machine virtuelle est dans le paquet `nova-vm`.
//! `docs/APPEL.md` décrit l'appel d'une fonction depuis le PC. Cette bibliothèque ne lit aucun
//! fichier et n'écrit sur aucun terminal, seule la commande `nova` le fait.

mod ast;
mod call;
mod calls;
mod checker;
mod compiler;
pub mod diagnostic;
mod interpreter;
mod lexer;
mod parser;
mod project;

pub use ast::Program;
pub use call::{Callable, Outcome, Refusal, Value};
pub use checker::MAX_VARIABLES;
pub use compiler::compile;
pub use interpreter::{RunError, interpret};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use parser::MAX_NESTING;
pub use project::{MAX_MODULES, MAX_PATH_BYTES, Project, Source, Unreadable};

/// Analyse un programme d'un seul fichier. [`Project`] fait de même avec des modules.
pub fn analyze(source: &[u8]) -> Result<Program, diagnostic::Diagnostic> {
    let no_module = |_: &str| {
        Err(Unreadable {
            message: "aucun autre fichier n'est lu ici".to_string(),
            help: None,
        })
    };
    Project::new(None, source.to_vec()).analyze(no_module)
}
