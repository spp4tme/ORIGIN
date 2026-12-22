//! Rejoue `corpus/nova-0/` par la bibliothèque, puis par l'exécutable.
//!
//! Les attentes viennent de `attendus.tsv`, écrit avant tout moteur.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::{assert_no_gap, nova, project, table};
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
        project(&format!("corpus/nova-0/{}.nova", self.name))
    }

    fn exit_code(&self) -> i32 {
        match self.result.as_str() {
            "ok" => 0,
            code if code.starts_with("N5") => 4,
            _ => 1,
        }
    }
}

fn cases() -> Vec<Case> {
    let case = |[name, result, position, output, _]: [String; 5]| {
        let output = if output == "-" {
            String::new()
        } else {
            output.replace("\\n", "\n")
        };
        Case {
            name,
            result,
            position,
            output,
        }
    };
    table("corpus/nova-0/attendus.tsv")
        .into_iter()
        .map(case)
        .collect()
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

#[test]
fn every_program_is_described_and_every_description_has_a_program() {
    let described: BTreeSet<String> = cases().into_iter().map(|case| case.name).collect();
    let stem = |path: &Path| {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    };
    let present: BTreeSet<String> = fs::read_dir(project("corpus/nova-0"))
        .expect("dossier du corpus")
        .map(|entry| entry.expect("entrée lisible").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "nova")
        })
        .filter_map(|path| stem(&path))
        .collect();
    assert_eq!(described, present);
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
        let run = nova(&["run".as_ref(), path.as_os_str()]);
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
