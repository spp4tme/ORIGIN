//! `nova fmt`. Le contrat est `docs/PRESENTER.md`. `outils/presentation.py` va plus loin, avec
//! un second lecteur de jetons.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{CORPORA, nova, project, stderr, temporary, write_temporary};
use nova::{MAX_SOURCE_BYTES, check_format, format};

fn sources(folder: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(project(folder)).expect("dossier du projet");
    let paths = entries.map(|entry| entry.expect("fichier du projet").path());
    let is_source = |path: &PathBuf| path.extension().is_some_and(|name| name == "nova");
    paths.filter(is_source).collect()
}

#[test]
fn the_example_of_the_contract_is_exact() {
    let contract = fs::read_to_string(project("docs/PRESENTER.md")).expect("contrat");
    let between = |start: &str| {
        let (_, after) = contract.split_once(start).expect("exemple du contrat");
        after.split("```").next().unwrap_or_default().to_string()
    };
    let before = "fn double".to_string() + &between("```text\nfn double");
    let after = between("```nova\n");
    assert_eq!(format(before.as_bytes()).as_ref(), Ok(&after));
    assert_eq!(check_format(after.as_bytes()), Ok(()));
}

#[test]
fn the_examples_are_already_laid_out() {
    for folder in ["examples", "examples/calculs", "examples/demo"] {
        let paths = sources(folder);
        assert!(!paths.is_empty(), "{folder}");
        for path in paths {
            let source = fs::read(&path).expect("exemple lisible");
            assert_eq!(check_format(&source), Ok(()), "{}", path.display());
        }
    }
}

/// Un source du corpus est refusé comme par l'analyse, ou présenté une fois pour toutes.
#[test]
fn a_second_pass_changes_nothing() {
    for corpus in &CORPORA[..4] {
        for path in sources(&format!("corpus/{corpus}")) {
            let source = fs::read(&path).expect("cas lisible");
            match format(&source) {
                Ok(formatted) => {
                    let again = check_format(formatted.as_bytes());
                    assert_eq!(again, Ok(()), "{}", path.display());
                }
                Err(refusal) => {
                    let expected = nova::analyze(&source).expect_err("refus attendu");
                    assert_eq!(refusal, expected, "{}", path.display());
                }
            }
        }
    }
}

#[test]
fn the_first_line_to_change_is_explained() {
    for (source, line, help) in [
        ("print(1);\nprint( 2 );\n", 2, "attendu : print(2);"),
        (
            "print(1);\r\nprint(2);\r\n",
            1,
            "cette ligne finit par CR LF, LF suffit",
        ),
        (
            "\u{FEFF}print(1);\n",
            1,
            "le fichier commence par une marque d'ordre inutile",
        ),
        ("print(1);", 2, "il manque une fin de ligne"),
        ("print(1);\n\n\nprint(2);\n", 3, "attendu : print(2);"),
        (
            "print(1);\n\n",
            3,
            "cette ligne vide ou ces espaces sont en trop",
        ),
        ("if true {\nprint(1);\n}\n", 2, "attendu : print(1);"),
    ] {
        let error = check_format(source.as_bytes()).expect_err("présentation à revoir");
        let found = (error.position.line, error.help.as_deref());
        assert_eq!(found, (line, Some(help)), "{source:?}");
        assert_eq!(error.code.as_str(), "N901");
    }
}

/// Le fichier donné n'est jamais modifié, qu'il soit valide ou non.
#[test]
fn the_command_only_shows_its_result() {
    let untidy = "// été\nlet  x=1 ; print(x);";
    let path = write_temporary("a-presenter.nova", untidy.as_bytes());
    let output = nova(&["fmt".as_ref(), path.as_os_str()]);
    assert_eq!(output.stdout, "// été\nlet x = 1;\nprint(x);\n".as_bytes());
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );
    let output = nova(&["fmt".as_ref(), "--check".as_ref(), path.as_os_str()]);
    assert_eq!((&*output.stdout, output.status.code()), (&b""[..], Some(6)));
    assert!(stderr(&output).contains("a-presenter.nova:2:1: erreur[N901]: "));
    assert_eq!(fs::read(&path).expect("source"), untidy.as_bytes());

    let faulty = "let x = 1\nprint(x);";
    let path = write_temporary("faute-a-presenter.nova", faulty.as_bytes());
    for options in [&["fmt"][..], &["fmt", "--check"]] {
        let mut arguments: Vec<_> = options.iter().map(AsRef::as_ref).collect();
        arguments.push(path.as_os_str());
        let output = nova(&arguments);
        assert_eq!((&*output.stdout, output.status.code()), (&b""[..], Some(1)));
        assert!(stderr(&output).contains("faute-a-presenter.nova:1:10: erreur[N302]: "));
    }
    assert_eq!(fs::read(&path).expect("source"), faulty.as_bytes());
    let output = nova(&["fmt".as_ref(), temporary("absent.nova").as_os_str()]);
    assert_eq!(output.status.code(), Some(3));
}

/// Une fois présenté, un source doit rester acceptable par NOVA.
#[test]
fn a_result_that_would_be_too_long_is_refused() {
    let count = MAX_SOURCE_BYTES / "print(1+1);".len();
    let source = "print(1+1);".repeat(count);
    let error = format(source.as_bytes()).expect_err("résultat trop long");
    assert_eq!(error.code.as_str(), "N101");
}
