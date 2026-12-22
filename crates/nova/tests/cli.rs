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

#[test]
fn reference_example_follows_the_number_of_laps() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/tours.nova");
    let output = nova(&["run", example]);
    assert_eq!(
        (output.stdout.as_slice(), output.status.code()),
        (&b"42\n"[..], Some(0))
    );

    let source = fs::read_to_string(example).expect("exemple lisible");
    assert_eq!(source.matches("tours = 6;").count(), 1);
    let copy = run_source(
        "tours-9.nova",
        source.replace("tours = 6;", "tours = 9;").as_bytes(),
    );
    assert_eq!(
        (copy.stdout.as_slice(), copy.status.code()),
        (&b"63\n"[..], Some(0))
    );
}

#[test]
fn unknown_variable_is_shown_with_its_line() {
    let output = run_source("inconnue.nova", b"let tours = 6;\nprint(tour * 7);\n");
    let message = stderr(&output);
    let first_line = message.lines().next().unwrap_or_default();
    assert!(
        first_line.contains("inconnue.nova:2:7: erreur[N401]: "),
        "{message}"
    );
    assert!(message.contains("2 | print(tour * 7);\n"), "{message}");
    assert_eq!(output.stdout, b"");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn printed_values_survive_a_late_error() {
    let output = run_source(
        "tardive.nova",
        b"print(1);\nprint(9223372036854775807 + 1);\nprint(2);\n",
    );
    assert!(
        stderr(&output).contains("tardive.nova:2:27: erreur[N501]: "),
        "{}",
        stderr(&output)
    );
    assert_eq!(output.stdout, b"1\n");
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn a_directory_is_not_a_program() {
    let output = nova(&["run", env!("CARGO_TARGET_TMPDIR")]);
    assert_eq!(output.stdout, b"");
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn wrong_usage_is_explained_on_stderr() {
    for arguments in [
        &[][..],
        &["run"],
        &["lancer", "a.nova"],
        &["run", "a.nova", "b.nova"],
    ] {
        let output = nova(arguments);
        assert!(
            stderr(&output).contains("nova run <fichier.nova>"),
            "{arguments:?}"
        );
        assert_eq!(output.stdout, b"", "{arguments:?}");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }
}

#[test]
fn help_and_version_go_to_stdout() {
    for (argument, expected) in [
        ("--help", "nova run <fichier.nova>"),
        ("--version", "nova 0."),
    ] {
        let output = nova(&[argument]);
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(expected),
            "{argument}"
        );
        assert_eq!(output.stderr, b"", "{argument}");
        assert_eq!(output.status.code(), Some(0), "{argument}");
    }
}
