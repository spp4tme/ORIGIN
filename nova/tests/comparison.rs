//! `nova compare`. Le contrat est `docs/COMPARER.md`.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::process::Output;

use common::{CORPORA, folder, nova, program, project, stderr, table};
use nova::{Agreement, Event, analyze, compare, compile};
use nova_vm::Program;

/// Lance la commande dans un dossier de test, avec ces arguments.
fn compared(arguments: &[&OsStr]) -> (String, Output) {
    let mut all = vec![OsStr::new("compare")];
    all.extend(arguments);
    let output = nova(&all);
    let report = String::from_utf8(output.stdout.clone()).expect("rapport en UTF-8");
    (report, output)
}

/// Les rapports donnés en exemple par le contrat, commande par commande.
#[test]
fn the_reports_of_the_contract_are_exact() {
    let contract = fs::read_to_string(project("docs/COMPARER.md")).expect("contrat");
    let reports: Vec<_> = contract
        .split("```text\n")
        .filter_map(|part| part.split_once("```").map(|(report, _)| report))
        .filter(|report| report.contains("étapes au plus."))
        .collect();
    let countdown = project("examples/compte-a-rebours.nova");
    let (forty_two, output) = compared(&[project("examples/tours.nova").as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );
    let (exhausted, output) =
        compared(&["--budget".as_ref(), "38".as_ref(), countdown.as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );

    // Un bytecode qui n'est plus celui du source : la différence est montrée.
    let laps = fs::read_to_string(project("examples/tours.nova")).expect("exemple");
    let nine = laps.replace("= 6;", "= 9;");
    let folder = folder("comparaison", &[("neuf-tours.nova", &*nine)]);
    let bytecode = folder.join("tours.nvc");
    fs::write(
        &bytecode,
        compile(&analyze(laps.as_bytes()).expect("exemple valide")),
    )
    .expect("bytecode de test");
    let source = folder.join("neuf-tours.nova");
    let (different, output) = compared(&[source.as_os_str(), bytecode.as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(6))
    );
    assert_eq!(reports, [forty_two, exhausted, different]);
}

/// Un moteur affiche plus, s'arrête ailleurs, ou fait autrement le même affichage.
#[test]
fn every_kind_of_difference_is_found() {
    let ending = |steps| format!("fin normale après {steps} étapes");
    for (source, other, prints, interpreter, machine) in [
        (
            "print(1);print(2);",
            "print(1);",
            1,
            "affiche 2".into(),
            ending(2),
        ),
        (
            "print(1);",
            "print(1);print(2);",
            1,
            ending(2),
            "affiche 2".into(),
        ),
        ("print(3);", "print(1+2);", 1, ending(2), ending(4)),
        (
            "print(1/1);",
            "print(1/0);",
            0,
            "affiche 1".into(),
            "erreur[N502] en 1:8 après 3 étapes, division par zéro, 1 / 0".into(),
        ),
        (
            "print(1/0);",
            "print( 1/0);",
            0,
            "erreur[N502] en 1:8 après 3 étapes, division par zéro, 1 / 0".into(),
            "erreur[N502] en 1:9 après 3 étapes, division par zéro, 1 / 0".into(),
        ),
        (
            "print(\"1\");",
            "print(true);",
            0,
            "affiche 1".into(),
            "affiche true".into(),
        ),
    ] {
        let program = analyze(source.as_bytes()).expect("source valide");
        let bytecode = compile(&analyze(other.as_bytes()).expect("source valide"));
        let bytecode = Program::load(&bytecode).expect("bytecode valide");
        let comparison = compare(&program, &bytecode, 1000);
        let Agreement::Different {
            interpreter: own,
            machine: vm,
        } = comparison.agreement
        else {
            panic!("{source} et {other} : aucune différence");
        };
        let found = (comparison.prints, own.to_string(), vm.to_string());
        assert_eq!(found, (prints, interpreter, machine), "{source} et {other}");
    }
}

/// Sur le corpus, avec un petit budget : mêmes affichages, même fin, mêmes étapes.
#[test]
fn the_engines_agree_on_the_corpus() {
    let mut compared = 0;
    for corpus in &CORPORA[..4] {
        for name in fs::read_dir(project(&format!("corpus/{corpus}"))).expect("corpus") {
            let source = fs::read(name.expect("cas").path()).expect("cas lisible");
            let Ok(program) = analyze(&source) else {
                continue;
            };
            let bytecode = compile(&program);
            let bytecode = Program::load(&bytecode).expect("bytecode valide");
            for budget in [0, 1, 7, 50, 2000] {
                let comparison = compare(&program, &bytecode, budget);
                let is_same = matches!(comparison.agreement, Agreement::Same(_));
                assert!(is_same, "budget {budget}\n{comparison}");
                compared += 1;
            }
        }
    }
    assert!(compared > 1000, "{compared} comparaisons");
}

/// Un programme bavard s'arrête dès la première différence, sans tout garder.
#[test]
fn a_talkative_program_is_compared_as_it_goes() {
    let source = "let mut n = 0; while true { print(n); n = n + 1; }";
    let program = analyze(source.as_bytes()).expect("source valide");
    let load = |source: &str| compile(&analyze(source.as_bytes()).expect("source valide"));
    let same = load(source);
    let comparison = compare(
        &program,
        &Program::load(&same).expect("bytecode"),
        1_000_000,
    );
    assert!(matches!(comparison.agreement, Agreement::Same(_)));
    assert_eq!((comparison.kept.len(), comparison.prints), (10, 111_111));
    let late = load("let mut n = 0; while true { if n == 9 { n = 10; } print(n); n = n + 1; }");
    let comparison = compare(
        &program,
        &Program::load(&late).expect("bytecode"),
        1_000_000,
    );
    let expected = Agreement::Different {
        interpreter: Event::Print("9".into()),
        machine: Event::Print("10".into()),
    };
    assert_eq!((comparison.prints, comparison.agreement), (9, expected));
}

#[test]
fn a_module_is_named_without_its_folder() {
    let faulty = program("nova-4/division-dans-un-module");
    let [_, _, position, ..] = table::<6>("corpus/nova-4/attendus.tsv")
        .into_iter()
        .find(|[name, ..]| name == "division-dans-un-module")
        .expect("cas du corpus");
    let (report, output) = compared(&[faulty.as_os_str()]);
    assert_eq!(output.status.code(), Some(0), "{report}");
    assert!(
        report.contains(&format!("erreur[N502] en {position} ")),
        "{report}"
    );
    assert!(report.starts_with("principal.nova, "), "{report}");
    assert!(!report.contains("corpus"), "{report}");
}
