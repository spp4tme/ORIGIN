//! Rejoue `corpus/nova-0/` par la bibliothèque, puis par l'exécutable.
//!
//! Les attentes viennent de `attendus.tsv`, écrit avant tout moteur. Chaque test
//! relève tous les écarts avant d'échouer, pour qu'un seul lancement suffise.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use nova::RunError;

struct Case {
    name: String,
    /// `ok` ou un code d'erreur.
    result: String,
    /// `ligne:colonne`, ou `-`.
    position: String,
    output: String,
}

impl Case {
    fn path(&self) -> PathBuf {
        corpus().join(format!("{}.nova", self.name))
    }

    fn exit_code(&self) -> i32 {
        match self.result.as_str() {
            "ok" => 0,
            code if code.starts_with("N5") => 4,
            _ => 1,
        }
    }
}

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/nova-0")
}

fn cases() -> Vec<Case> {
    let table = fs::read_to_string(corpus().join("attendus.tsv")).expect("table des attentes");
    let parse = |line: &str| {
        let columns: Vec<&str> = line.split('\t').collect();
        assert_eq!(columns.len(), 5, "cinq colonnes attendues dans : {line}");
        Case {
            name: columns[0].into(),
            result: columns[1].into(),
            position: columns[2].into(),
            output: match columns[3] {
                "-" => String::new(),
                text => text.replace("\\n", "\n"),
            },
        }
    };
    table.lines().skip(1).map(parse).collect()
}

/// Résultat, position et sortie, dans la forme de la table.
fn observe(source: &[u8]) -> (String, String, String) {
    let mut output = Vec::new();
    let result = nova::analyze(source).map_err(RunError::Language);
    let result = result.and_then(|program| nova::interpret(&program, &mut output));
    let (code, position) = match result {
        Ok(()) => ("ok".to_string(), "-".to_string()),
        Err(RunError::Language(error)) => {
            let position = format!("{}:{}", error.position.line, error.position.column);
            (error.code.as_str().to_string(), position)
        }
        Err(RunError::Output(error)) => panic!("écriture en mémoire refusée : {error}"),
    };
    (
        code,
        position,
        String::from_utf8(output).expect("sortie en UTF-8"),
    )
}

fn assert_no_gap(gaps: &[String], total: usize) {
    assert!(
        gaps.is_empty(),
        "{} écart(s) sur {total} cas :\n{}",
        gaps.len(),
        gaps.join("\n")
    );
}

#[test]
fn every_program_is_described_and_every_description_has_a_program() {
    let described: BTreeSet<String> = cases().into_iter().map(|case| case.name).collect();
    let present: BTreeSet<String> = fs::read_dir(corpus())
        .expect("dossier du corpus")
        .map(|entry| entry.expect("entrée lisible").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "nova")
        })
        .map(|path| {
            path.file_stem()
                .expect("nom de fichier")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(described, present);
    assert!(!described.is_empty());
}

#[test]
fn library_matches_the_reference_corpus() {
    let cases = cases();
    let mut gaps = Vec::new();
    for case in &cases {
        let source = fs::read(case.path()).expect("programme du corpus");
        let expected = (
            case.result.clone(),
            case.position.clone(),
            case.output.clone(),
        );
        let observed = observe(&source);
        if observed != expected {
            gaps.push(format!(
                "{} : attendu {expected:?}, obtenu {observed:?}",
                case.name
            ));
        }
    }
    assert_no_gap(&gaps, cases.len());
}

#[test]
fn executable_matches_the_reference_corpus() {
    let cases = cases();
    let mut gaps = Vec::new();
    for case in &cases {
        let path = case.path();
        let run = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(&path)
            .output();
        let run = run.expect("l'exécutable nova doit démarrer");
        let message = String::from_utf8_lossy(&run.stderr);
        let first_line = match case.result.as_str() {
            "ok" => String::new(),
            code => format!("{}:{}: erreur[{code}]: ", path.display(), case.position),
        };
        let same = run.stdout == case.output.as_bytes()
            && run.status.code() == Some(case.exit_code())
            && message.starts_with(&first_line)
            && message.is_empty() == first_line.is_empty();
        if !same {
            let stdout = String::from_utf8_lossy(&run.stdout);
            let (name, status) = (&case.name, run.status.code());
            gaps.push(format!(
                "{name} : code {status:?}, sortie {stdout:?}, erreur {message:?}"
            ));
        }
    }
    assert_no_gap(&gaps, cases.len());
}
