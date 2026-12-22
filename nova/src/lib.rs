//! Langage NOVA-2 : analyse, interpréteur de référence et compilateur.
//!
//! Les contrats du langage sont `docs/NOVA-0.md`, `docs/NOVA-1.md` et `docs/NOVA-2.md`, ceux
//! du bytecode `docs/NVC-2.md` et `docs/NVC-3.md`. La machine virtuelle est dans le paquet
//! `nova-vm`. `docs/APPEL.md` décrit l'appel d'une fonction depuis le PC. Cette bibliothèque ne lit aucun fichier et n'écrit sur aucun terminal, seule la
//! commande `nova` le fait.

mod ast;
mod call;
mod calls;
mod checker;
mod compiler;
pub mod diagnostic;
mod interpreter;
mod lexer;
mod parser;

pub use ast::Program;
pub use call::{Callable, Outcome, Refusal, Value};
pub use checker::MAX_VARIABLES;
pub use compiler::compile;
pub use interpreter::{RunError, interpret};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use parser::MAX_NESTING;

/// Étapes 1 à 4 : renvoie un programme valide, ou sa première erreur.
pub fn analyze(source: &[u8]) -> Result<Program, diagnostic::Diagnostic> {
    let text = lexer::decode(source)?;
    let tokens = lexer::tokenize(text)?;
    let mut program = parser::parse(&tokens)?;
    checker::check(&mut program)?;
    calls::check(&mut program)?;
    Ok(program)
}
