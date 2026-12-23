//! Vérifie le vrai exécutable : flux, codes de retour et fichiers réels.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{nova, project, stderr, temporary, write_temporary};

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
        (
            "durees",
            "Durées de réponse, en minutes\nMinimum\n12\nMaximum\n40\nMoyenne entière\n20\n\
             Sans mesure\n-1\n-1\n-1\n",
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
    call_in(&project("examples/calculs/deploiement.nova"), request)
}

fn call_in(library: &Path, request: &[&str]) -> Output {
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
fn a_call_receives_arrays() {
    let library = project("examples/calculs/durees.nova");
    let measures = "[12, 19, 17, 40, 12]";
    for (request, expected) in [
        (&["minimum", measures][..], "12\n"),
        (&["maximum", measures], "40\n"),
        (&["moyenne", measures], "20\n"),
        (&["moyenne", "[]"], "-1\n"),
        (
            &["moyenne", "[ -9223372036854775808 ]"],
            "-9223372036854775808\n",
        ),
        (&["engagement", measures, "40"], "tenu\n"),
        (&["engagement", measures, "39"], "dépassé\n"),
    ] {
        let output = call_in(&library, request);
        assert_eq!(stderr(&output), "", "{request:?}");
        assert_eq!(output.stdout, expected.as_bytes(), "{request:?}");
        assert_eq!(output.status.code(), Some(0), "{request:?}");
    }
    // Les variables et les paramètres du fichier occupent déjà 11 places.
    let long = |cells: usize| format!("[1{}]", ",1".repeat(cells - 1));
    let (full, more) = (long(1_013), long(1_014));
    assert_eq!(call_in(&library, &["moyenne", &full]).stdout, b"1\n");
    for (value, expected) in [
        (
            "12",
            "erreur[N606]: « durees » est un tableau d'entiers, pas un entier",
        ),
        (
            "[1, true]",
            "erreur[N606]: « durees » est un tableau d'entiers, une de",
        ),
        ("[1, 2", "erreur[N604]: "),
        ("[1 2]", "erreur[N604]: "),
        ("[1, 2,]", "erreur[N604]: "),
        ("[1] ", "erreur[N604]: "),
        ("[007]", "erreur[N604]: « 007 »"),
        ("[\"1]", "erreur[N604]: "),
        ("[9223372036854775808]", "erreur[N605]: "),
        (&more, "erreur[N605]: 1014 valeurs"),
    ] {
        let output = call_in(&library, &["moyenne", value]);
        let message = stderr(&output);
        assert!(message.contains(expected), "{value} : {message}");
        assert_eq!(output.stdout, b"", "{value}");
        assert_eq!(output.status.code(), Some(2), "{value}");
    }
}

/// Un texte donné devient une valeur, jamais une partie du programme.
#[test]
fn a_call_receives_texts() {
    let source = "\
fn same(a: text, b: text) -> text { return a; }
fn is_known(a: text) -> bool { return a == \"été\"; }
fn length(a: text) -> int { return a.bytes * 1000 + a.chars; }
fn pick(names: [text], i: int) -> text { return names[i]; }
";
    let library = write_temporary("textes.nova", source.as_bytes());
    let longest = "é".repeat(128);
    for (request, expected) in [
        (&["same", "a\"b\\c", ""][..], "a\"b\\c\n"),
        (&["same", "-5", "true"], "-5\n"),
        (&["same", "", "b"], "\n"),
        (&["is_known", "été"], "true\n"),
        (&["is_known", "\"été\""], "false\n"),
        (&["length", &longest], "256128\n"),
        (&["pick", r#"["a", "\"\\", "été" ]"#, "1"], "\"\\\n"),
        (&["pick", r#"["a,]","b"]"#, "0"], "a,]\n"),
    ] {
        let output = call_in(&library, request);
        assert_eq!(stderr(&output), "", "{request:?}");
        assert_eq!(output.stdout, expected.as_bytes(), "{request:?}");
        assert_eq!(output.status.code(), Some(0), "{request:?}");
    }
    let too_long = format!("{longest}a");
    for (request, code, expected) in [
        (&["same", "a\tb", ""][..], 2, "erreur[N604]: "),
        (
            &["same", "a\u{1b}[31mb", ""],
            2,
            "erreur[N604]: « a·[31mb »",
        ),
        (&["same", &too_long, ""], 2, "erreur[N605]: "),
        (&["same", "a", "b", "c"], 2, "erreur[N603]: "),
        (&["pick", "a", "0"], 2, "erreur[N604]: "),
        (&["pick", "[été]", "0"], 2, "un texte garde ses guillemets"),
        (&["pick", r#"["a", 1]"#, "0"], 2, "erreur[N606]: "),
        (
            &["pick", r#"["a"]"#, "1"],
            4,
            "textes.nova:4:55: erreur[N503]: ",
        ),
    ] {
        let output = call_in(&library, request);
        let message = stderr(&output);
        assert!(message.contains(expected), "{request:?} : {message}");
        assert_eq!(output.stdout, b"", "{request:?}");
        assert_eq!(output.status.code(), Some(code), "{request:?}");
    }
    let output = call_in(&library, &["same", "é\"", ""]);
    assert_eq!(output.stdout, "é\"\n".as_bytes());
    let arguments = [
        "call",
        "--json",
        library.to_str().expect("chemin"),
        "same",
        "é\"\\",
        "",
    ];
    assert_eq!(
        String::from_utf8_lossy(&nova(&arguments).stdout),
        "{\"version\":1,\"verdict\":\"ok\",\"type\":\"text\",\"value\":\"\\u00e9\\\"\\\\\",\
         \"steps\":3,\"error\":null}\n"
    );
}

const PLANNING: &str = "import calculs.vagues;\n\nprint(vagues.nombre(30, 4));\n";
const WAVES: &str = "\
fn nombre(postes: int, simultanes: int) -> int {
    return (postes - 1) / simultanes + 1;
}
";

/// Écrit ces fichiers dans un dossier de test et rend son chemin.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = temporary(name);
    for (path, content) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().expect("dossier")).expect("dossier de test");
        fs::write(path, content).expect("écriture d'un fichier de test");
    }
    folder
}

/// Le dossier, ses espaces et ses accents ne laissent aucune trace dans le bytecode.
#[test]
fn modules_are_found_beside_the_program() {
    let files = [("planning.nova", PLANNING), ("calculs/vagues.nova", WAVES)];
    let compiled = ["modules-a", "modules à espaces"].map(|name| {
        let folder = folder(name, &files);
        let main = folder.join("planning.nova");
        let output = nova(&["run".as_ref(), main.as_os_str()]);
        assert_eq!(
            (stderr(&output).as_str(), output.status.code()),
            ("", Some(0))
        );
        assert_eq!(output.stdout, b"8\n");
        let target = folder.join("planning.nvc");
        let output = nova(&["compile".as_ref(), main.as_os_str(), target.as_os_str()]);
        assert_eq!(
            (stderr(&output).as_str(), output.status.code()),
            ("", Some(0))
        );
        fs::read(target).expect("fichier produit")
    });
    assert_eq!(compiled[0], compiled[1]);
    let text = String::from_utf8_lossy(&compiled[0]);
    assert!(text.contains("calculs/vagues.nova") && !text.contains("planning"));

    // Le dossier courant convient aussi.
    let output = Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(["run", "planning.nova"])
        .current_dir(temporary("modules-a"))
        .output()
        .expect("l'exécutable nova doit démarrer");
    assert_eq!(
        (stderr(&output).as_str(), &output.stdout[..]),
        ("", &b"8\n"[..])
    );
}

#[test]
fn another_root_can_be_given() {
    let files = [
        ("essais/planning.nova", PLANNING),
        ("calculs/vagues.nova", WAVES),
    ];
    let root = folder("racine", &files);
    let main = root.join("essais/planning.nova");
    let alone = nova(&["run".as_ref(), main.as_os_str()]);
    let message = stderr(&alone);
    assert!(
        message.contains("planning.nova:1:8: erreur[N701]: "),
        "{message}"
    );
    assert_eq!(
        (&alone.stdout[..], alone.status.code()),
        (&b""[..], Some(1))
    );
    let options = [
        "--budget".as_ref(),
        "12".as_ref(),
        "--root".as_ref(),
        root.as_os_str(),
    ];
    let arguments = [&["run".as_ref()], &options[..], &[main.as_os_str()]].concat();
    let output = nova(&arguments);
    assert_eq!(
        (stderr(&output).as_str(), &output.stdout[..]),
        ("", &b"8\n"[..])
    );
}

/// Un lien pourrait mener hors du projet.
#[test]
fn a_link_is_not_a_module() {
    let outside = folder("ailleurs", &[("vagues.nova", WAVES)]);
    let root = folder("avec-un-lien", &[("planning.nova", PLANNING)]);
    let link = root.join("calculs");
    if !link.exists() {
        link_folder(&outside, &link);
    }
    assert!(
        link.join("vagues.nova").is_file(),
        "le lien mène au fichier"
    );
    let output = nova(&["run".as_ref(), root.join("planning.nova").as_os_str()]);
    let message = stderr(&output);
    assert!(
        message.contains("planning.nova:1:8: erreur[N701]: "),
        "{message}"
    );
    assert!(message.contains("est un lien"), "{message}");
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("lien de test");
}

/// Une jonction, qui ne demande aucun droit particulier.
#[cfg(windows)]
fn link_folder(target: &Path, link: &Path) {
    let output = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .expect("mklink");
    assert!(output.status.success(), "{output:?}");
}

/// `nova call` calcule une fonction du fichier donné, qui peut employer ses modules.
#[test]
fn a_call_reaches_the_modules_of_its_file() {
    let source = "import calculs.vagues;\n\n\
                  fn duree(postes: int, simultanes: int, minutes: int) -> int {\n    \
                  return vagues.nombre(postes, simultanes) * minutes;\n}\n";
    let files = [("duree.nova", source), ("calculs/vagues.nova", WAVES)];
    let library = folder("bibliotheque", &files).join("duree.nova");
    let output = call_in(&library, &["duree", "30", "4", "12"]);
    assert_eq!(
        (stderr(&output).as_str(), &output.stdout[..]),
        ("", &b"96\n"[..])
    );
    let output = call_in(&library, &["nombre", "30", "4"]);
    let message = stderr(&output);
    assert!(message.contains("nova: erreur[N602]: "), "{message}");
    let mut arguments = vec!["call".as_ref(), "--json".as_ref(), library.as_os_str()];
    arguments.extend(["duree", "30", "0", "12"].map(AsRef::<OsStr>::as_ref));
    let answer = String::from_utf8(nova(&arguments).stdout).expect("JSON en UTF-8");
    let expected = "\"code\":\"N502\",\"file\":\"calculs/vagues.nova\",\"line\":2,\"column\":25,\
                    \"end_line\":2,\"end_column\":26,";
    assert!(answer.contains(expected), "{answer}");
}

/// `nova check` suivi de ces options, puis du fichier.
fn check(options: &[&str], path: &Path) -> Output {
    let mut arguments = vec!["check".as_ref()];
    arguments.extend(options.iter().map(AsRef::<OsStr>::as_ref));
    arguments.push(path.as_os_str());
    nova(&arguments)
}

/// Le programme afficherait `1`, puis ne finirait jamais.
#[test]
fn a_check_never_runs_the_program() {
    let folder = folder(
        "verification",
        &[("a.nova", "print(1);\nwhile true { print(2); }\n")],
    );
    let path = folder.join("a.nova");
    let output = check(&[], &path);
    assert_eq!(stderr(&output), "");
    let expected = format!("Aucune erreur dans {}.\n", path.display());
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(0));
    let output = check(&["--json"], &path);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "{\"version\":1,\"verdict\":\"ok\",\"modules\":[],\"diagnostics\":[]}\n"
    );
    let files = fs::read_dir(&folder).expect("dossier de test").count();
    assert_eq!(files, 1, "la vérification n'écrit rien");
}

/// Dans le fichier donné ou dans un module, l'erreur est écrite comme par `nova run`.
#[test]
fn a_check_finds_the_fault_a_run_would_find() {
    let planning = PLANNING.replace("30", "true");
    let waves = WAVES.replace("postes - 1", "poste - 1");
    for (name, planning, waves, place) in [
        (
            "verification-faute",
            &*planning,
            WAVES,
            "null,\"line\":3,\"column\":21,\"end_line\":3,\"end_column\":25,",
        ),
        (
            "verification-module",
            PLANNING,
            &*waves,
            "\"calculs/vagues.nova\",\"line\":2,\"column\":13,\"end_line\":2,\"end_column\":18,",
        ),
    ] {
        let files = [("planning.nova", planning), ("calculs/vagues.nova", waves)];
        let path = folder(name, &files).join("planning.nova");
        let (run, output) = (nova(&["run".as_ref(), path.as_os_str()]), check(&[], &path));
        assert_eq!(stderr(&output), stderr(&run), "{name}");
        assert_eq!(output.stdout, b"", "{name}");
        assert_eq!(output.status.code(), Some(1), "{name}");
        let output = check(&["--json"], &path);
        let answer = String::from_utf8_lossy(&output.stdout);
        assert!(answer.contains(&format!("\"file\":{place}")), "{answer}");
        assert_eq!(stderr(&output), "", "{name}");
        assert_eq!(output.status.code(), Some(1), "{name}");
    }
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
        &["check"],
        &["check", "--budget", "5", "a.nova"],
        &["check", "a.nova", "--json"],
        &["compile", "--budget", "5", "a.nova", "a.nvc"],
        &["exec", "--root", ".", "a.nvc"],
        &["run", "a.nova", "--root", "."],
        &["run", "--root"],
    ] {
        let output = nova(arguments);
        assert!(
            stderr(&output).contains("nova run [options] <fichier.nova>"),
            "{arguments:?}"
        );
        assert_eq!(output.stdout, b"", "{arguments:?}");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }
}

#[test]
fn help_and_version_go_to_stdout() {
    for (argument, expected) in [
        ("--help", "nova run [options] <fichier.nova>"),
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
