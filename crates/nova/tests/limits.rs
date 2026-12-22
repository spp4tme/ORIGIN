//! Bornes du contrat : dernière valeur acceptée, première valeur refusée.
//!
//! Les bornes d'imbrication et de longueur des mots sont dans le corpus. Celles-ci
//! demandent de gros programmes, fabriqués ici.

use nova::diagnostic::{Diagnostic, Position};
use nova::{MAX_SOURCE_BYTES, MAX_VARIABLES, analyze, interpret};

fn run(source: &str) -> String {
    let program = analyze(source.as_bytes()).expect("programme valide");
    let mut output = Vec::new();
    interpret(&program, &mut output).expect("exécution sans erreur");
    String::from_utf8(output).expect("sortie en UTF-8")
}

fn refusal(source: &str) -> Diagnostic {
    analyze(source.as_bytes()).expect_err("refus attendu")
}

/// Une variable par ligne : `let v0 = 0;`, `let v1 = 1;`, etc.
fn declarations(count: usize) -> String {
    (0..count)
        .map(|index| format!("let v{index} = {index};\n"))
        .collect()
}

#[test]
fn source_size_is_bounded() {
    let mut source = format!("{:<MAX_SOURCE_BYTES$}", "print(1);");
    assert_eq!(source.len(), MAX_SOURCE_BYTES);
    assert_eq!(run(&source), "1\n");
    source.push(' ');
    let error = refusal(&source);
    assert_eq!(
        (error.code.as_str(), error.position),
        ("N101", Position::START)
    );
}

#[test]
fn variable_count_is_bounded() {
    let full = declarations(MAX_VARIABLES);
    assert_eq!(run(&format!("{full}print(v0 + v1023);")), "1023\n");
    let error = refusal(&declarations(MAX_VARIABLES + 1));
    let position = Position {
        line: MAX_VARIABLES as u32 + 1,
        column: 5,
    };
    assert_eq!((error.code.as_str(), error.position), ("N403", position));
}

#[test]
fn a_redeclaration_wins_over_the_variable_limit() {
    let error = refusal(&format!("{}let v0 = 1;", declarations(MAX_VARIABLES)));
    assert_eq!(error.code.as_str(), "N402");
}

#[test]
fn the_longest_sum_does_not_exhaust_the_stack() {
    let terms = (MAX_SOURCE_BYTES - "print(0);".len()) / "+1".len();
    let source = format!("print(0{});", "+1".repeat(terms));
    assert_eq!(run(&source), format!("{terms}\n"));
}

#[test]
fn the_longest_list_of_statements_runs_in_order() {
    let count = MAX_SOURCE_BYTES / "print(7);".len();
    assert_eq!(run(&"print(7);".repeat(count)), "7\n".repeat(count));
}
