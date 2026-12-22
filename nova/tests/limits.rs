//! Bornes du contrat : dernière valeur acceptée, première valeur refusée.
//!
//! Les bornes d'imbrication et de longueur des mots sont dans le corpus. Celles-ci
//! demandent de gros programmes, fabriqués ici.

mod common;

use common::{nova, stderr, temporary, write_temporary};
use nova::diagnostic::{Diagnostic, Position};
use nova::{MAX_NESTING, MAX_SOURCE_BYTES, MAX_VARIABLES, analyze, interpret};
use nova_vm::DEFAULT_BUDGET;

fn run(source: &str) -> String {
    let program = analyze(source.as_bytes()).expect("programme valide");
    let mut output = Vec::new();
    interpret(&program, &mut output, DEFAULT_BUDGET).expect("exécution sans erreur");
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
    let mut source = String::from("print(1);");
    source += &" ".repeat(MAX_SOURCE_BYTES - source.len());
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
fn declarations_count_even_when_their_block_is_closed() {
    let blocks = |count: usize| "if false {let a = 1;}\n".repeat(count);
    let full = blocks(MAX_VARIABLES);
    assert_eq!(run(&format!("{full}print(1);")), "1\n");
    let error = refusal(&blocks(MAX_VARIABLES + 1));
    let position = Position {
        line: MAX_VARIABLES as u32 + 1,
        column: 15,
    };
    assert_eq!((error.code.as_str(), error.position), ("N403", position));
}

/// Répète `text` autant que la taille d'un source le permet.
fn filled(before: &str, text: &str, after: &str) -> (String, usize) {
    let count = (MAX_SOURCE_BYTES - before.len() - after.len()) / text.len();
    (format!("{before}{}{after}", text.repeat(count)), count)
}

#[test]
fn long_lists_do_not_exhaust_the_stack() {
    let (source, count) = filled("if false {}", "else if false {}", "else {print(1);}");
    assert!(count > 4_000);
    assert_eq!(run(&source), "1\n");
    let (source, _) = filled("print(true", "&&true", ");");
    assert_eq!(run(&source), "true\n");
    let (source, _) = filled("print(false", "||false", ");");
    assert_eq!(run(&source), "false\n");
}

/// Les deux imbrications au maximum, avec la pile dont dispose le vrai exécutable.
/// Chaque parenthèse inverse la valeur qu'elle contient.
#[test]
fn the_deepest_program_runs_in_both_engines() {
    let mut value = String::from("true");
    for _ in 0..MAX_NESTING {
        value = format!("false || true && true == !({value})");
    }
    let (opened, closed) = ("if true {\n".repeat(MAX_NESTING), "}\n".repeat(MAX_NESTING));
    let content = format!("{opened}print({value});\n{closed}");
    let source = write_temporary("profond.nova", content.as_bytes());
    let target = temporary("profond.nvc");
    let run = nova(&["run".as_ref(), source.as_os_str()]);
    let compile = nova(&["compile".as_ref(), source.as_os_str(), target.as_os_str()]);
    let exec = nova(&["exec".as_ref(), target.as_os_str()]);
    for (output, expected) in [(run, "true\n"), (compile, ""), (exec, "true\n")] {
        assert_eq!(stderr(&output), "");
        assert_eq!(output.stdout, expected.as_bytes());
        assert_eq!(output.status.code(), Some(0));
    }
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
