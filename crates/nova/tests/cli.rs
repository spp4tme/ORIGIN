//! Vérifie le vrai exécutable : flux, codes de retour et fichiers réels.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn nova(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(arguments)
        .output()
        .expect("l'exécutable nova doit démarrer")
}

/// Écrit un source dans le dossier temporaire de Cargo et l'exécute.
fn run_source(name: &str, source: &[u8]) -> Output {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, source).expect("écriture du source de test");
    nova(&["run", path.to_str().expect("chemin lisible")])
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("les messages sont en UTF-8")
}

#[test]
fn computes_from_a_real_file() {
    let output = run_source("six.nova", b"print(6 * 7);\n");
    assert_eq!(output.stdout, b"42\n");
    assert_eq!(output.stderr, b"");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn another_value_gives_another_result() {
    let output = run_source("neuf.nova", b"print(9 * 7);\n");
    assert_eq!(output.stdout, b"63\n");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn unexpected_symbol_is_located_and_refused() {
    let output = run_source("symbole.nova", b"print(6 $ 7);\n");
    let message = stderr(&output);
    let first_line = message.lines().next().unwrap_or_default();
    assert!(
        first_line.contains("symbole.nova:1:9: erreur[N201]: "),
        "{message}"
    );
    assert_eq!(output.stdout, b"");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn missing_file_is_a_reading_error() {
    let output = nova(&["run", "dossier-absent/programme.nova"]);
    assert!(
        stderr(&output).contains("programme.nova"),
        "{}",
        stderr(&output)
    );
    assert_eq!(output.stdout, b"");
    assert_eq!(output.status.code(), Some(3));
}
