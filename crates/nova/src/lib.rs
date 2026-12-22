//! Langage NOVA-1 : analyse, interpréteur de référence et compilateur.
//!
//! Les contrats sont `docs/NOVA-0.md`, `docs/NOVA-1.md` et `docs/NVC-2.md`. La machine
//! virtuelle est dans le paquet `nova-vm`. Cette bibliothèque ne lit aucun fichier et
//! n'écrit sur aucun terminal, seule la commande `nova` le fait.

mod ast;
mod checker;
mod compiler;
pub mod diagnostic;
mod interpreter;
mod lexer;
mod parser;

pub use ast::Program;
pub use checker::MAX_VARIABLES;
pub use compiler::compile;
pub use interpreter::{RunError, interpret};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use parser::MAX_NESTING;

/// Étapes 1 à 4 : renvoie un programme valide, ou sa première erreur.
pub fn analyze(source: &[u8]) -> Result<Program, diagnostic::Diagnostic> {
    let text = lexer::decode(source)?;
    let tokens = lexer::tokenize(text)?;
    let mut statements = parser::parse(&tokens)?;
    let variables = checker::check(&mut statements)?;
    Ok(Program {
        statements,
        variables,
    })
}
