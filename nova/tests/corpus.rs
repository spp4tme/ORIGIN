//! Rejoue les corpus du langage par la bibliothèque, puis par l'exécutable.
//!
//! Les attentes viennent des tables `attendus.tsv`, écrites avant tout moteur.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use common::engines::Sources;
use common::{CORPORA, Case, MAIN, assert_no_gap, cases, nova, project};
use nova_vm::DEFAULT_BUDGET;

fn exit_code(case: &Case) -> i32 {
    match case.result.as_str() {
        "ok" => 0,
        code if code.starts_with("N5") => 4,
        _ => 1,
    }
}

/// Position précédée du fichier, qui s'écrit à partir de celui donné à la commande.
fn shown_position(case: &Case) -> String {
    let main = case.path();
    let Some((module, position)) = case.position.split_once(".nova:") else {
        return format!("{}:{}", main.display(), case.position);
    };
    let module: PathBuf = format!("{module}.nova").split('/').collect();
    let path = main.with_file_name(module);
    format!("{}:{position}", path.display())
}

#[test]
fn every_program_is_described_and_every_description_has_a_program() {
    let described: BTreeSet<String> = cases().into_iter().map(|case| case.name).collect();
    let mut present = BTreeSet::new();
    for corpus in CORPORA {
        for entry in fs::read_dir(project(&format!("corpus/{corpus}"))).expect("dossier du corpus")
        {
            let path = entry.expect("entrée lisible").path();
            let is_program = path.extension().is_some_and(|one| one == "nova");
            if is_program || path.join(MAIN).is_file() {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                present.insert(format!("{corpus}/{stem}"));
            }
        }
    }
    assert_eq!(described, present);
}

#[test]
fn library_matches_the_reference_corpus() {
    let cases = cases();
    let mut gaps = Vec::new();
    for case in &cases {
        let observed = Sources::read(&case.path()).interpret(DEFAULT_BUDGET);
        let same = (&observed.result, &observed.position, &observed.output)
            == (&case.result, &case.position, &case.output);
        if !same {
            gaps.push(format!("{} : {observed:?}", case.name));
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
            code => format!("{}: erreur[{code}]: ", shown_position(case)),
        };
        let same = run.stdout == case.output.as_bytes()
            && run.status.code() == Some(exit_code(case))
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
