//! Bornes du contrat : dernière valeur acceptée, première valeur refusée.
//!
//! Les bornes d'imbrication et de longueur des mots sont dans le corpus. Celles-ci
//! demandent de gros programmes, fabriqués ici.

mod common;

use common::engines::{Sources, compile, execute, interpret};
use common::{MAIN, nova, stderr, temporary, write_temporary};
use nova::diagnostic::{Diagnostic, Position};
use nova::{MAX_MODULES, MAX_NESTING, MAX_PATH_BYTES, MAX_SOURCE_BYTES, MAX_VARIABLES, analyze};
use nova_vm::format::{MAX_CALLS, MAX_CODE_BYTES_3, MAX_STACK};
use nova_vm::{DEFAULT_BUDGET, Machine, Program};

/// Affichage d'un programme sans erreur, le même avec les deux moteurs.
fn run(source: &str) -> String {
    let reference = interpret(source.as_bytes(), DEFAULT_BUDGET);
    let file = compile(source);
    let program = Program::load(&file).expect("fichier accepté");
    let observed = execute(&mut Machine::new(), &program, DEFAULT_BUDGET);
    assert_eq!(observed, reference);
    assert_eq!(observed.result, "ok", "{}", observed.message);
    observed.output
}

fn refusal(source: &str) -> Diagnostic {
    analyze(source.as_bytes()).expect_err("refus attendu")
}

fn at(line: u32, column: u32) -> Position {
    Position {
        line,
        column,
        ..Position::START
    }
}

/// Une variable par ligne : `let v0 = 0;`, `let v1 = 1;`, etc.
fn declarations(count: usize) -> String {
    (0..count)
        .map(|index| format!("let v{index} = {index};\n"))
        .collect()
}

#[test]
fn source_size_is_bounded() {
    let mut source = String::from("print(1);");
    source += &" ".repeat(MAX_SOURCE_BYTES - source.len());
    assert_eq!(run(&source), "1\n");
    source.push(' ');
    let error = refusal(&source);
    assert_eq!(
        (error.code.as_str(), error.position),
        ("N101", Position::START)
    );
}

#[test]
fn variable_count_is_bounded() {
    let full = declarations(MAX_VARIABLES);
    assert_eq!(run(&format!("{full}print(v0 + v1023);")), "1023\n");
    let error = refusal(&declarations(MAX_VARIABLES + 1));
    let position = at(MAX_VARIABLES as u32 + 1, 5);
    assert_eq!((error.code.as_str(), error.position), ("N403", position));
}

#[test]
fn a_redeclaration_wins_over_the_variable_limit() {
    let error = refusal(&format!("{}let v0 = 1;", declarations(MAX_VARIABLES)));
    assert_eq!(error.code.as_str(), "N402");
}

#[test]
fn declarations_count_even_when_their_block_is_closed() {
    let blocks = |count: usize| "if false {let a = 1;}\n".repeat(count);
    let full = blocks(MAX_VARIABLES);
    assert_eq!(run(&format!("{full}print(1);")), "1\n");
    let error = refusal(&blocks(MAX_VARIABLES + 1));
    let position = at(MAX_VARIABLES as u32 + 1, 15);
    assert_eq!((error.code.as_str(), error.position), ("N403", position));
}

/// Les fonctions n'en font pas partie, leurs paramètres si.
#[test]
fn parameters_count_as_declarations() {
    let function = |index| format!("fn f{index}(a: int) -> int {{return a;}}\n");
    let functions = |count| (0..count).map(function).collect::<String>();
    assert_eq!(
        run(&format!("{}print(f0(7));", functions(MAX_VARIABLES))),
        "7\n"
    );
    let error = refusal(&functions(MAX_VARIABLES + 1));
    let position = at(MAX_VARIABLES as u32 + 1, 10);
    assert_eq!((error.code.as_str(), error.position), ("N403", position));
}

/// Chaque fonction appelle la suivante, la dernière rend 1.
#[test]
fn calls_in_progress_are_bounded() {
    let chain = |count: usize| {
        let function = |index| format!("fn f{index}() -> int {{return f{}();}}\n", index + 1);
        let callers: String = (1..count).map(function).collect();
        format!("{callers}fn f{count}() -> int {{return 1;}}\nprint(f1());")
    };
    assert_eq!(run(&chain(MAX_CALLS)), "1\n");
    let error = refusal(&chain(MAX_CALLS + 1));
    let position = at(1, 24);
    assert_eq!((error.code.as_str(), error.position), ("N410", position));
}

/// Un argument attend que les suivants soient calculés.
#[test]
fn waiting_values_are_bounded() {
    let call = |count: usize| {
        let parameters: Vec<_> = (0..count).map(|index| format!("v{index}: int")).collect();
        let (parameters, arguments) = (parameters.join(", "), vec!["7"; count].join(","));
        let last = count - 1;
        format!("fn f({parameters}) -> int {{return v{last};}}\nprint(f({arguments}));")
    };
    assert_eq!(run(&call(MAX_STACK)), "7\n");
    let error = refusal(&call(MAX_STACK + 1));
    let position = at(2, 9 + 2 * MAX_STACK as u32);
    assert_eq!((error.code.as_str(), error.position), ("N410", position));
}

/// Répète `text` autant que la taille d'un source le permet.
fn filled(before: &str, text: &str, after: &str) -> (String, usize) {
    let count = (MAX_SOURCE_BYTES - before.len() - after.len()) / text.len();
    (format!("{before}{}{after}", text.repeat(count)), count)
}

#[test]
fn long_lists_do_not_exhaust_the_stack() {
    let (source, count) = filled("if false {}", "else if false {}", "else {print(1);}");
    assert!(count > 4_000);
    assert_eq!(run(&source), "1\n");
    let (source, _) = filled("print(true", "&&true", ");");
    assert_eq!(run(&source), "true\n");
    let (source, _) = filled("print(false", "||false", ");");
    assert_eq!(run(&source), "false\n");
}

/// Blocs, parenthèses et fonctions en cours au maximum, avec la pile dont dispose le vrai
/// exécutable. Chaque parenthèse inverse la valeur qu'elle contient, et rien n'est évité.
#[test]
fn the_deepest_program_runs_in_both_engines() {
    let blocks =
        |body: String, count| format!("{}{body}{}", "if a{".repeat(count), "}".repeat(count));
    let inversions =
        |inner: String, count| format!("{}{inner}{}", "b||a&&!(".repeat(count), ")".repeat(count));
    let function = |index| {
        // L'appel occupe une parenthèse, et le corps de la fonction un bloc.
        let inner = if index == MAX_CALLS {
            "a".to_string()
        } else {
            format!("f{}(a,b)", index + 1)
        };
        let value = inversions(inner, MAX_NESTING - 1);
        let body = blocks(format!("return {value};"), MAX_NESTING - 1);
        format!("fn f{index}(a:bool,b:bool)->bool{{{body}return a;}}")
    };
    let functions: String = (1..=MAX_CALLS).map(function).collect();
    let program = blocks("print(f1(a,b));".to_string(), MAX_NESTING);
    let content = format!("{functions}let a=true;let b=false;{program}");
    let source = write_temporary("profond.nova", content.as_bytes());
    let target = temporary("profond.nvc");
    let run = nova(&["run".as_ref(), source.as_os_str()]);
    let compile = nova(&["compile".as_ref(), source.as_os_str(), target.as_os_str()]);
    let exec = nova(&["exec".as_ref(), target.as_os_str()]);
    for (output, expected) in [(run, "true\n"), (compile, ""), (exec, "true\n")] {
        assert_eq!(stderr(&output), "");
        assert_eq!(output.stdout, expected.as_bytes());
        assert_eq!(output.status.code(), Some(0));
    }
}

/// De même avec des tableaux écrits l'un dans l'autre. Vides, ils n'occupent aucune place.
#[test]
fn the_deepest_arrays_run_in_both_engines() {
    let function = |index| {
        let inner = if index == MAX_CALLS {
            "7".to_string()
        } else {
            format!("f{}()", index + 1)
        };
        let count = MAX_NESTING - 1;
        let value = format!("{}{inner}{}", "[".repeat(count), ";0].length".repeat(count));
        format!("fn f{index}()->int{{return {value};}}")
    };
    let functions: String = (1..=MAX_CALLS).map(function).collect();
    let content = format!("{functions}print(f1());");
    let source = write_temporary("tableaux.nova", content.as_bytes());
    let target = temporary("tableaux.nvc");
    let run = nova(&["run".as_ref(), source.as_os_str()]);
    let compile = nova(&["compile".as_ref(), source.as_os_str(), target.as_os_str()]);
    let exec = nova(&["exec".as_ref(), target.as_os_str()]);
    for (output, expected) in [(run, "0\n"), (compile, ""), (exec, "0\n")] {
        assert_eq!(stderr(&output), "");
        assert_eq!(output.stdout, expected.as_bytes());
        assert_eq!(output.status.code(), Some(0));
    }
}

/// Autant de cases que possible, écrites une à une, puis la plus longue somme. Aucun source ne
/// donne beaucoup plus de code.
#[test]
fn the_densest_program_fits_in_the_format() {
    let (source, count) = filled(
        &format!("let t=[{}1];print(t[0]", "1,".repeat(MAX_VARIABLES - 2)),
        "+1",
        ");",
    );
    assert!(compile(&source).len() > 16 + MAX_CODE_BYTES_3);
    assert_eq!(run(&source), format!("{}\n", count + 1));
}

/// Une suite de crochets ou de points reste une liste, même refusée.
#[test]
fn long_accesses_do_not_exhaust_the_stack() {
    let (source, _) = filled("let t=[0];print(t", "[0]", ");");
    assert_eq!(refusal(&source).code.as_str(), "N405");
    let (source, _) = filled("print(\"\"", ".bytes", ");");
    assert_eq!(refusal(&source).code.as_str(), "N405");
}

#[test]
fn a_source_holds_thousands_of_texts() {
    let count = 4_500;
    let source: String = (0..count).map(|n| format!("print(\"{n}\");")).collect();
    let expected: String = (0..count).map(|n| format!("{n}\n")).collect();
    assert_eq!(run(&source), expected);
}

#[test]
fn the_longest_sum_does_not_exhaust_the_stack() {
    let terms = (MAX_SOURCE_BYTES - "print(0);".len()) / "+1".len();
    let source = format!("print(0{});", "+1".repeat(terms));
    assert_eq!(run(&source), format!("{terms}\n"));
}

#[test]
fn the_longest_list_of_statements_runs_in_order() {
    let count = MAX_SOURCE_BYTES / "print(7);".len();
    assert_eq!(run(&"print(7);".repeat(count)), "7\n".repeat(count));
}

/// Chaque module importe le suivant, le plus long chemin possible. Le dernier rend 7.
#[test]
fn a_chain_of_modules_is_bounded() {
    let chain = |count: usize| {
        let module = |index: usize| {
            let content = if index == count {
                "fn f() -> int {return 7;}".to_string()
            } else {
                let next = index + 1;
                format!("import m{next};fn f() -> int {{return m{next}.f();}}")
            };
            (format!("m{index}.nova"), content.into_bytes())
        };
        let mut sources = Sources::alone(b"import m1;print(1);");
        sources.0.extend((1..=count).map(module));
        sources
    };
    // Une chaîne d'appels ne peut pas être aussi longue : les fonctions sont contrôlées après.
    let full = chain(MAX_MODULES).interpret(DEFAULT_BUDGET);
    assert_eq!((full.result.as_str(), full.position.as_str()), ("ok", "-"));
    let more = chain(MAX_MODULES + 1).interpret(DEFAULT_BUDGET);
    assert_eq!(
        (more.result.as_str(), more.position.as_str()),
        ("N704", "m64.nova:1:8")
    );
}

#[test]
fn the_path_of_a_module_is_bounded() {
    let observe = |length: usize| {
        let folder = "d".repeat(60);
        let name = "a".repeat(length - 2 * folder.len() - "//.nova".len());
        let main = format!("import {folder}.{folder}.{name};print({name}.f());");
        let module = b"fn f() -> int {return 7;}";
        let path = format!("{folder}/{folder}/{name}.nova");
        let sources = Sources::new(&[(MAIN, main.as_bytes()), (&path, module)]);
        sources.interpret(DEFAULT_BUDGET)
    };
    assert_eq!(observe(MAX_PATH_BYTES).output, "7\n");
    let refused = observe(MAX_PATH_BYTES + 1);
    assert_eq!(
        (refused.result.as_str(), refused.position.as_str()),
        ("N704", "1:8")
    );
}

/// La limite d'un seul fichier vaut pour tous les fichiers réunis.
#[test]
fn the_size_of_all_the_files_is_bounded() {
    let main = "import a;\nimport b;\nprint(a.f() + b.f());";
    let function = "fn f() -> int {return 7;}";
    let observe = |total: usize| {
        let rest = total - main.len() - 2 * function.len();
        let padded = function.to_string() + &" ".repeat(rest);
        Sources::new(&[
            (MAIN, main.as_bytes()),
            ("a.nova", padded.as_bytes()),
            ("b.nova", function.as_bytes()),
        ])
        .interpret(DEFAULT_BUDGET)
    };
    assert_eq!(observe(MAX_SOURCE_BYTES).output, "14\n");
    let refused = observe(MAX_SOURCE_BYTES + 1);
    assert_eq!(
        (refused.result.as_str(), refused.position.as_str()),
        ("N704", "2:8")
    );
}
