//! `nova test`, tel qu'une personne s'en sert. Le contrat est `docs/TESTER.md`.

mod common;

use std::fmt::Write;
use std::fs;
use std::path::Path;

use common::{folder, nova, project, stderr};

const LIBRARY: &str = "\
fn faux() -> bool { return false; }
fn zero() -> int { return 0; }
fn vide() -> text { return \"\"; }
fn somme(valeurs: [int]) -> int {
    return valeurs[0] + valeurs[1];
}
";

/// Lance une suite. Renvoie sa sortie, ses erreurs et son code de retour.
fn test(path: &Path) -> (String, String, Option<i32>) {
    let output = nova(&["test".as_ref(), path.as_os_str()]);
    let report = String::from_utf8(output.stdout.clone()).expect("le rapport est en UTF-8");
    (report, stderr(&output), output.status.code())
}

/// Même chose pour ces cas, écrits à côté de la petite bibliothèque.
fn test_cases(name: &str, cases: &str) -> (String, String, Option<i32>) {
    let suite = format!("source \"a.nova\";\n{cases}");
    let folder = folder(name, &[("a.nova", LIBRARY), ("a.test", &suite)]);
    test(&folder.join("a.test"))
}

#[test]
fn the_suites_of_the_project_pass() {
    for (name, summary) in [
        ("deploiement", "23 cas réussis en 643 étapes.\n"),
        ("durees", "11 cas réussis en 587 étapes.\n"),
        ("maintenance", "15 cas réussis en 1070 étapes.\n"),
    ] {
        let suite = project(&format!("examples/calculs/{name}.test"));
        let (report, errors, code) = test(&suite);
        assert_eq!((errors.as_str(), code), ("", Some(0)), "{report}");
        assert!(report.ends_with(summary), "{report}");
        assert!(!report.contains("ÉCHEC"), "{report}");
    }
}

/// La suite donnée en exemple par le contrat est lancée telle quelle.
#[test]
fn the_example_of_the_contract_passes() {
    let read = |name: &str| fs::read_to_string(project(name)).expect("fichier du projet");
    let contract = read("docs/TESTER.md");
    let example = contract
        .split("```text\n")
        .find(|part| part.contains("source \""));
    let example = example.and_then(|part| part.split("```").next());
    let files = [
        (
            "deploiement.nova",
            &*read("examples/calculs/deploiement.nova"),
        ),
        ("deploiement.test", example.expect("exemple du contrat")),
    ];
    let (report, errors, code) = test(&folder("suite-contrat", &files).join("deploiement.test"));
    assert_eq!((errors.as_str(), code), ("", Some(0)), "{report}");
    assert!(report.contains("\n4 cas réussis en "), "{report}");
}

/// Une attente changée dans une copie : tous les cas sont joués, le premier échec est situé.
#[test]
fn a_wrong_expectation_is_shown_with_its_reply() {
    let read = |name: &str| fs::read_to_string(project(name)).expect("exemple lisible");
    let suite = read("examples/calculs/deploiement.test");
    let changed = suite.replace("(30, 4, 12) == 96", "(30, 4, 12) == 97");
    let changed = changed.replace("(30, 0) == -1", "(30, 0) == 0");
    let library = read("examples/calculs/deploiement.nova");
    let files = [("deploiement.nova", &*library), ("copie.test", &*changed)];
    let (report, errors, code) = test(&folder("suite modifiée", &files).join("copie.test"));
    assert_eq!(code, Some(6), "{report}{errors}");
    let failures: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("ÉCHEC"))
        .collect();
    assert_eq!(
        failures,
        [
            "ÉCHEC   duree(30, 4, 12) == 97, réponse obtenue : 96",
            "ÉCHEC   vagues(30, 0) == 0, réponse obtenue : -1",
        ]
    );
    assert!(report.ends_with("21 cas réussis sur 23.\n"), "{report}");
    let expected = "copie.test:10:21: erreur[N804]: 97 attendu, 96 obtenu\n   |\n\
                    10 | duree(30, 4, 12) == 97;\n   |                     ^^\n";
    assert!(errors.ends_with(expected), "{errors}");
}

#[test]
fn an_unexpected_error_is_located_in_both_files() {
    let (report, errors, code) = test_cases("suite-erreur", "somme([1]) == 1;\n");
    assert_eq!(code, Some(6), "{errors}");
    assert_eq!(
        report,
        "ÉCHEC   somme([1]) == 1, réponse obtenue : error N503\n0 cas réussi sur 1.\n"
    );
    assert!(errors.contains("a.test:2:15: erreur[N804]: "), "{errors}");
    assert!(errors.contains("a.nova:5:33: erreur[N503]: "), "{errors}");
}

/// `false`, `0`, un texte vide et une erreur ne se confondent jamais.
#[test]
fn replies_of_different_kinds_are_never_equal() {
    let cases = "faux() == false; zero() == 0; vide() == \"\"; somme([]) == error N503;\n";
    let (report, errors, code) = test_cases("suite-types", cases);
    assert_eq!((errors.as_str(), code), ("", Some(0)), "{report}");
    for case in [
        "faux() == 0",
        "zero() == false",
        "vide() == 0",
        "vide() == false",
    ] {
        let (report, errors, code) = test_cases("suite-types", &format!("{case};"));
        assert_eq!((report.as_str(), code), ("", Some(2)), "{case} : {errors}");
        assert!(errors.contains("a.test:2:11: erreur[N606]: "), "{errors}");
    }
    let (report, _, code) = test_cases("suite-types", "zero() == error N501;");
    assert_eq!(code, Some(6));
    assert!(report.contains("réponse obtenue : 0\n"), "{report}");
}

/// Le premier cas est juste. Il n'est pas joué si la suite est mal écrite plus loin.
#[test]
fn a_faulty_suite_runs_nothing() {
    for (case, position, code) in [
        ("inconnue() == 0;", "3:1", "N602"),
        ("zero(1) == 0;", "3:1", "N603"),
        ("somme(0) == 0;", "3:1", "N606"),
        ("zero() = 0;", "3:7", "N302"),
        ("zero() == ;", "3:11", "N303"),
        ("zero() == [0];", "3:11", "N303"),
        ("zero() == error N401;", "3:17", "N803"),
        ("zero();", "3:7", "N302"),
        ("zero() == 0", "3:12", "N302"),
        ("zero() == -9223372036854775809;", "3:11", "N203"),
        ("budget 0;", "3:8", "N803"),
        ("budget 10000001;", "3:8", "N803"),
        ("source \"b.nova\";", "3:1", "N801"),
        ("run \"cmd.exe\";", "3:4", "N302"),
        ("0 == zero();", "3:1", "N301"),
        ("vide() == \"\t\";", "3:12", "N201"),
    ] {
        let (report, errors, exit) = test_cases("suite-refusee", &format!("zero() == 0;\n{case}"));
        assert_eq!((report.as_str(), exit), ("", Some(2)), "{case} : {errors}");
        let expected = format!("a.test:{position}: erreur[{code}]: ");
        assert!(errors.contains(&expected), "{case} : {errors}");
    }
    for (suite, position) in [
        ("", "1:1"),
        ("zero() == 0;", "1:1"),
        ("source a.nova;", "1:8"),
        ("source \"b.nova\"; zero() == 0;", "1:8"),
        ("source \"A.nova\"; zero() == 0;", "1:8"),
        ("source \"../a.nova\"; zero() == 0;", "1:8"),
        ("source \"C:\\\\a.nova\"; zero() == 0;", "1:8"),
    ] {
        let folder = folder(
            "suite-sans-source",
            &[("a.nova", LIBRARY), ("a.test", suite)],
        );
        let (report, errors, exit) = test(&folder.join("a.test"));
        assert_eq!((report.as_str(), exit), ("", Some(2)), "{suite} : {errors}");
        let expected = format!("a.test:{position}: erreur[N801]: ");
        assert!(errors.contains(&expected), "{suite} : {errors}");
    }
}

#[test]
fn other_failures_keep_their_exit_codes() {
    let suite = "source \"a.nova\"; f() == 1;";
    for (name, library, code) in [
        ("suite-source-refuse", "fn f() -> int { return x; }", "N401"),
        (
            "suite-instruction",
            "fn f() -> int { return 1; } print(1);",
            "N601",
        ),
    ] {
        let folder = folder(name, &[("a.nova", library), ("a.test", suite)]);
        let (report, errors, exit) = test(&folder.join("a.test"));
        assert_eq!((report.as_str(), exit), ("", Some(1)), "{errors}");
        assert!(errors.contains(&format!("erreur[{code}]: ")), "{errors}");
    }
    let (report, errors, exit) = test(&project("examples/calculs/absente.test"));
    assert_eq!((report.as_str(), exit), ("", Some(3)), "{errors}");
}

#[test]
fn the_number_of_cases_is_limited() {
    let mut cases = String::new();
    for _ in 0..nova::MAX_CASES {
        writeln!(cases, "zero() == 0;").expect("écriture en mémoire");
    }
    let (report, errors, code) = test_cases("suite-longue", &cases);
    assert_eq!((errors.as_str(), code), ("", Some(0)));
    assert!(
        report.ends_with("1000 cas réussis en 3000 étapes.\n"),
        "{report}"
    );
    let (_, errors, code) = test_cases("suite-longue", &(cases + "zero() == 0;"));
    assert_eq!(code, Some(2));
    assert!(errors.contains("a.test:1002:1: erreur[N802]: "), "{errors}");
    let (_, errors, code) = test_cases("suite-vide", "budget 5;\n");
    assert_eq!(code, Some(2));
    assert!(errors.contains("a.test:2:10: erreur[N802]: "), "{errors}");
}
