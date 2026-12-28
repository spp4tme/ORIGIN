//! Langage NOVA-4 : analyse, interpréteur de référence et compilateur.
//!
//! Les contrats du langage sont `docs/NOVA-0.md` à `docs/NOVA-4.md`, ceux du bytecode
//! `docs/NVC-2.md` à `docs/NVC-5.md`. La machine virtuelle est dans le paquet `nova-vm`.
//! `docs/APPEL.md` décrit l'appel d'une fonction depuis le PC, `docs/TESTER.md` les suites de
//! cas, `docs/PRESENTER.md` la présentation des sources et `docs/COMPARER.md` la comparaison des
//! moteurs. Cette bibliothèque ne lit aucun fichier et n'écrit sur aucun terminal, seule la
//! commande `nova` le fait.

mod answer;
mod ast;
mod call;
mod calls;
mod checker;
pub mod command;
mod compare;
mod compiler;
pub mod diagnostic;
mod edition;
mod interpreter;
mod layout;
mod lexer;
pub mod next;
mod parser;
mod project;
mod suite;

pub use ast::Program;
pub use call::{Call, Callable, Outcome, Refusal, Value};
pub use checker::MAX_VARIABLES;
pub use compare::{Agreement, Comparison, Ending, Event, Stopped, compare};
pub use compiler::compile;
pub use edition::Edition;
pub use interpreter::{RunError, interpret};
pub use layout::{check_format, format};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use parser::MAX_NESTING;
pub use project::{MAX_MODULES, MAX_PATH_BYTES, Project, Source, Unreadable};
pub use suite::{Check, MAX_CASES, Reply, Suite, Verdict};

/// Analyse un programme d'un seul fichier. [`Project`] fait de même avec des modules.
pub fn analyze(source: &[u8]) -> Result<Program, diagnostic::Diagnostic> {
    let no_module = |_: &str| {
        Err(Unreadable {
            message: "aucun autre fichier n'est lu ici".to_string(),
            help: None,
            is_absent: true,
        })
    };
    Project::new(None, source.to_vec()).analyze(no_module)
}
