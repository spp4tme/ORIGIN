//! Rejoue les deux corpus du langage par la bibliothèque, puis par l'exécutable.
//!
//! Les attentes viennent des tables `attendus.tsv`, écrites avant tout moteur.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::engines::interpret;
use common::{Case, assert_no_gap, cases, nova, project};
use nova_vm::DEFAULT_BUDGET;

fn exit_code(case: &Case) -> i32 {
    match case.result.as_str() {
        "ok" => 0,
        code if code.starts_with("N5") => 4,
        _ => 1,
    }
}

#[test]
fn every_program_is_described_and_every_description_has_a_program() {
    let described: BTreeSet<String> = cases().into_iter().map(|case| case.name).collect();
    let mut present = BTreeSet::new();
    for (folder, prefix) in [("corpus/nova-0", "nova-0/"), ("corpus/nova-1", "")] {
        for entry in fs::read_dir(project(folder)).expect("dossier du corpus") {
            let path = entry.expect("entrée lisible").path();
            if path
                .extension()
                .is_some_and(|extension| extension == "nova")
            {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                present.insert(format!("{prefix}{stem}"));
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
        let source = fs::read(case.path()).expect("programme du corpus");
        let observed = interpret(&source, DEFAULT_BUDGET);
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
            code => format!("{}:{}: erreur[{code}]: ", path.display(), case.position),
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
