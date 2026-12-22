//! Langage NOVA-0 : analyse et interpréteur de référence.
//!
//! Le contrat est `docs/NOVA-0.md`. Cette bibliothèque ne lit aucun fichier et
//! n'écrit sur aucun terminal, seule la commande `nova` le fait.

pub mod ast;
pub mod diagnostic;
mod interpreter;
mod lexer;
mod parser;

pub use interpreter::{RunError, interpret};
pub use lexer::{MAX_SOURCE_BYTES, MAX_WORD_CHARS};
pub use parser::MAX_NESTING;

/// Étapes 1 à 3 : renvoie l'arbre du programme, ou sa première erreur.
pub fn analyze(source: &[u8]) -> Result<ast::Program, diagnostic::Diagnostic> {
    let text = lexer::decode(source)?;
    let tokens = lexer::tokenize(text)?;
    parser::parse(&tokens)
}
