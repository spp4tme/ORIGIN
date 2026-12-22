//! Vérifie le vrai exécutable : flux, codes de retour et fichiers réels.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::process::Output;

use common::{nova, project, stderr, write_temporary};

fn run_source(name: &str, source: &[u8]) -> Output {
    let path = write_temporary(name, source);
    nova(&["run".as_ref(), path.as_os_str()])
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
    let example = project("examples/tours.nova");
    let output = nova(&["run".as_ref(), example.as_os_str()]);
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
fn functions_run_from_a_real_file() {
    for (name, expected) in [
        ("fonctions", "42\ntrue\n"),
        (
            "jumeaux",
            "3\n5\n11\n17\n29\n41\n59\n71\n101\n107\n137\n149\n179\n191\n197\n",
        ),
    ] {
        let example = project(&format!("examples/{name}.nova"));
        let output = nova(&["run".as_ref(), example.as_os_str()]);
        assert_eq!(stderr(&output), "");
        assert_eq!(
            (output.stdout.as_slice(), output.status.code()),
            (expected.as_bytes(), Some(0))
        );
    }
}

fn call(request: &[&str]) -> Output {
    let library = project("examples/calculs/deploiement.nova");
    let mut arguments = vec!["call".as_ref(), library.as_os_str()];
    arguments.extend(request.iter().map(AsRef::<OsStr>::as_ref));
    nova(&arguments)
}

#[test]
fn a_call_gives_only_the_result() {
    for (request, expected) in [
        (&["duree", "30", "4", "12"][..], "96\n"),
        (&["tient", "30", "4", "12", "90"], "false\n"),
        (&["minimum", "30", "12", "-90"], "-1\n"),
    ] {
        let output = call(request);
        assert_eq!(stderr(&output), "", "{request:?}");
        assert_eq!(output.stdout, expected.as_bytes(), "{request:?}");
        assert_eq!(output.status.code(), Some(0), "{request:?}");
    }
}

#[test]
fn a_failed_call_tells_whose_fault_it_is() {
    let largest = i64::MAX.to_string();
    for (request, code, expected) in [
        (
            &["duree", &largest, "1", "2"][..],
            4,
            "deploiement.nova:21:39: erreur[N501]: ",
        ),
        (&["duree", "30", "4"], 2, "nova: erreur[N603]: "),
        (
            &["duree", "30", "4", "douze"],
            2,
            "nova: erreur[N604]: « douze »",
        ),
        (&["Duree", "30", "4", "12"], 2, "nova: erreur[N602]: "),
    ] {
        let output = call(request);
        let message = stderr(&output);
        assert!(message.contains(expected), "{message}");
        assert_eq!(output.stdout, b"", "{request:?}");
        assert_eq!(output.status.code(), Some(code), "{request:?}");
    }
    let program = project("examples/tours.nova");
    let output = nova(&["call".as_ref(), program.as_os_str(), "tours".as_ref()]);
    let message = stderr(&output);
    assert!(
        message.contains("tours.nova:1:1: erreur[N601]: "),
        "{message}"
    );
    assert_eq!(output.status.code(), Some(1));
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
fn run_respects_the_requested_budget() {
    let example = project("examples/compte-a-rebours.nova");
    let run = |budget: &str| {
        nova(&[
            "run".as_ref(),
            "--budget".as_ref(),
            budget.as_ref(),
            example.as_os_str(),
        ])
    };
    let enough = run("39");
    assert_eq!(
        (enough.stdout.as_slice(), enough.status.code()),
        (&b"3\n2\n1\n"[..], Some(0))
    );
    let short = run("38");
    let message = stderr(&short);
    assert!(
        message.contains("compte-a-rebours.nova:2:1: erreur[B301]: "),
        "{message}"
    );
    assert_eq!(
        (short.stdout.as_slice(), short.status.code()),
        (&b"3\n2\n1\n"[..], Some(4))
    );
    assert_eq!(run("beaucoup").status.code(), Some(2));
}

#[test]
fn an_endless_loop_stops_by_itself() {
    let output = run_source("sans-fin.nova", b"print(true);\nwhile true {}\n");
    assert!(
        stderr(&output).contains("sans-fin.nova:2:1: erreur[B301]: "),
        "{}",
        stderr(&output)
    );
    assert_eq!(output.stdout, b"true\n");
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
        &["call", "a.nova"],
        &["call", "--budget", "5", "a.nova"],
        &["call", "--rapide", "a.nova", "f"],
    ] {
        let output = nova(arguments);
        assert!(
            stderr(&output).contains("nova run [--budget <étapes>] <fichier.nova>"),
            "{arguments:?}"
        );
        assert_eq!(output.stdout, b"", "{arguments:?}");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }
}

#[test]
fn help_and_version_go_to_stdout() {
    for (argument, expected) in [
        ("--help", "nova run [--budget <étapes>] <fichier.nova>"),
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
