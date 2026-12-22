//! Langage NOVA-0 : analyse, interpréteur de référence et compilateur.
//!
//! Les contrats sont `docs/NOVA-0.md` et `docs/NVC-1.md`. La machine virtuelle est
//! dans le paquet `nova-vm`. Cette bibliothèque ne lit aucun fichier et n'écrit sur
//! aucun terminal, seule la commande `nova` le fait.

pub mod ast;
mod compiler;
pub mod diagnostic;
mod interpreter;
mod lexer;
mod names;
mod parser;

pub use compiler::compile;
pub use interpreter::{RunError, interpret};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use names::MAX_VARIABLES;
pub use parser::MAX_NESTING;

/// Étapes 1 à 4 : renvoie l'arbre d'un programme valide, ou sa première erreur.
pub fn analyze(source: &[u8]) -> Result<ast::Program, diagnostic::Diagnostic> {
    let text = lexer::decode(source)?;
    let tokens = lexer::tokenize(text)?;
    let program = parser::parse(&tokens)?;
    names::check(&program)?;
    Ok(program)
}
