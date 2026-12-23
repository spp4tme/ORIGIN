//! Machine virtuelle : fichiers du corpus, bornes, puis commandes `exec` et `dump`.

mod common;

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

use common::engines::{NO_LIMIT, Sources, compile, execute, execute_in_slices, seal};
use common::{
    MAIN, assert_no_gap, cases, nova, program, project, shown, stderr, table, temporary,
    write_temporary,
};
use nova_vm::format::{CHECKSUM_BYTES, HEADER_BYTES, MAX_STACK, MAX_VARIABLES, SIGNATURE};
use nova_vm::{Fault, Instruction, Machine, Output, Program, Progress, Refusal, Stop};

/// Fichier fabriqué instruction par instruction, sans calcul donc sans position.
fn assemble(instructions: &[Instruction]) -> Vec<u8> {
    let mut code = Vec::new();
    for instruction in instructions {
        code.extend_from_slice(&instruction.encode()[..instruction.size()]);
    }
    let mut file = SIGNATURE.to_vec();
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&[0; 2]);
    file.extend_from_slice(&(code.len() as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&code);
    file.extend_from_slice(&[0; CHECKSUM_BYTES]);
    seal(&mut file);
    file
}

fn from_hexadecimal(text: &str) -> Vec<u8> {
    let digits = if text == "-" { "" } else { text };
    let byte = |at| u8::from_str_radix(&digits[at..at + 2], 16).expect("octet en hexadécimal");
    (0..digits.len()).step_by(2).map(byte).collect()
}

const EXAMPLE: &str = "let tours = 6;\nprint(tours * 7);\n";
/// Exemple du contrat NVC-3.
const DOUBLE: &str = "\
fn double(n: int) -> int {
    return n * 2;
}

print(double(21));
";
/// Des appels dans les arguments d'un appel, puis une erreur au fond de deux fonctions.
const NESTED: &str = "\
fn part(n: int) -> int {
    return 12 / n;
}

fn total(a: int, b: int) -> int {
    return part(a) + part(b);
}

let mut n = 3;
while n >= 0 {
    print(total(total(n, 1), part(n)));
    n = n - 1;
}
";
/// Exemple du contrat NVC-4.
const MEASURES: &str = "\
let t = [12, 40];
print(\"Max\");
print(t[1]);
";
/// Des instructions de plusieurs étapes, puis une case absente au fond d'une fonction.
const LONG_STEPS: &str = "\
fn name(names: [text], i: int) -> text {
    return names[i];
}

let mut t = [7; 40];
let mut i = 0;
while i < 3 {
    t[i] = t.length + i;
    print(name([\"une phrase d'au moins trois tranches\", \"été\"], i));
    print(t[i]);
    i = i + 1;
}
";
/// Exemple du contrat NVC-5.
fn area() -> Sources {
    Sources::new(&[
        (MAIN, b"import aire;\n\nprint(aire.carre(12));\n"),
        (
            "aire.nova",
            b"fn carre(n: int) -> int {\n    return n * n;\n}\n",
        ),
    ])
}
const COUNTDOWN: &str = "examples/compte-a-rebours.nova";
/// Une seule valeur, affichée à la dernière de ses 130 010 étapes.
const SUM: &str = "examples/somme.nova";

fn example(path: &str) -> String {
    fs::read_to_string(project(path)).expect("exemple lisible")
}

fn countdown() -> String {
    example(COUNTDOWN)
}

/// Fichiers valides de toutes les versions.
fn valid_files() -> Vec<[String; 4]> {
    (1..=5).flat_map(common::valid_files).collect()
}

#[test]
fn corpus_files_run_as_described() {
    let (cases, rows) = (cases(), valid_files());
    let mut machine = Machine::new();
    let mut gaps = Vec::new();
    for [name, steps, fingerprint, bytes] in &rows {
        let file = from_hexadecimal(bytes);
        let program = match Program::load(&file) {
            Ok(program) => program,
            Err(refusal) => {
                gaps.push(format!("{name} refusé : {refusal}"));
                continue;
            }
        };
        let case = cases.iter().find(|case| case.name == *name);
        let case = case.expect("cas du langage");
        let observed = execute(&mut machine, &program, NO_LIMIT);
        let same = (&observed.result, &observed.position, &observed.output)
            == (&case.result, &case.position, &case.output)
            && machine.steps().to_string() == *steps
            && format!("{:08X}", program.fingerprint()) == *fingerprint;
        if !same {
            let steps = machine.steps();
            gaps.push(format!("{name} : {observed:?} en {steps} étapes"));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

/// Les étapes du corpus viennent d'un autre outil. L'interpréteur doit finir avec ce
/// budget exact, et s'arrêter avec une étape de moins.
#[test]
fn the_interpreter_counts_the_same_steps() {
    let rows = valid_files();
    let mut gaps = Vec::new();
    for [name, steps, ..] in &rows {
        let sources = Sources::read(&program(name));
        let steps: u64 = steps.parse().expect("nombre d'étapes");
        let enough = sources.interpret(steps);
        let is_short = steps == 0 || sources.interpret(steps - 1).result == "B301";
        if enough != sources.interpret(NO_LIMIT) || !is_short {
            gaps.push(format!("{name} : {steps} étapes attendues, {enough:?}"));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

/// Fichiers corrects qu'aucun source ne produit. La même machine les exécute deux fois :
/// rien ne doit rester du passage précédent.
#[test]
fn handmade_files_run_as_described() {
    let mut rows = table::<7>("corpus/nvc-2/fabriques.tsv");
    rows.extend(table("corpus/nvc-3/fabriques.tsv"));
    rows.extend(table("corpus/nvc-4/fabriques.tsv"));
    rows.extend(table("corpus/nvc-5/fabriques.tsv"));
    let mut machine = Machine::new();
    let mut gaps = Vec::new();
    for [name, result, position, output, steps, bytes, _] in rows.iter().chain(&rows) {
        let file = from_hexadecimal(bytes);
        let program = Program::load(&file).expect("fichier accepté");
        let observed = execute(&mut machine, &program, 1_000);
        let same = (&observed.result, &observed.position, &observed.output)
            == (result, position, &shown(output))
            && machine.steps().to_string() == *steps;
        if !same {
            let steps = machine.steps();
            gaps.push(format!("{name} : {observed:?} en {steps} étapes"));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn damaged_files_are_refused_as_described() {
    let mut rows = table::<5>("corpus/nvc-1/invalides.tsv");
    rows.extend(table("corpus/nvc-2/invalides.tsv"));
    rows.extend(table("corpus/nvc-3/invalides.tsv"));
    rows.extend(table("corpus/nvc-4/invalides.tsv"));
    // Ces versions existent maintenant. Le premier et le dernier fichier ont une somme de
    // contrôle fausse, le deuxième un nombre de fonctions impossible, le troisième est trop
    // court.
    for (version, other_code, other_offset) in [
        ("version-2", "B107", "55"),
        ("version-3", "B106", "92"),
        ("version-4", "B104", "75"),
        ("version-5", "B107", "94"),
    ] {
        let row = rows.iter_mut().find(|[name, ..]| name == version);
        let [_, code, offset, ..] = row.expect("cas d'une version future");
        (*code, *offset) = (other_code.into(), other_offset.into());
    }
    rows.extend(table("corpus/nvc-5/invalides.tsv"));
    let mut gaps = Vec::new();
    for [name, code, offset, bytes, _] in &rows {
        let observed = match Program::load(&from_hexadecimal(bytes)) {
            Ok(_) => "accepté".to_string(),
            Err(Refusal { fault, offset }) => format!("{} +{offset}", fault.code()),
        };
        if observed != format!("{code} +{offset}") {
            gaps.push(format!(
                "{name} : attendu {code} +{offset}, obtenu {observed}"
            ));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn every_prefix_and_every_flipped_bit_is_refused() {
    let sources = [&countdown(), NESTED, LONG_STEPS].map(compile);
    for file in sources.into_iter().chain([area().compile()]) {
        assert!(Program::load(&file).is_ok());
        for length in 0..file.len() {
            assert!(
                Program::load(&file[..length]).is_err(),
                "{length} octets acceptés"
            );
        }
        for bit in 0..file.len() * 8 {
            let mut damaged = file.clone();
            damaged[bit / 8] ^= 1 << (bit % 8);
            assert!(
                Program::load(&damaged).is_err(),
                "bit {bit} inversé accepté"
            );
        }
    }
}

#[test]
fn budget_stops_before_the_next_instruction() {
    let (straight, loops) = (compile("print(1);\nprint(2);\n"), compile(&countdown()));
    let (long, call) = (compile(&example(SUM)), compile(DOUBLE));
    let text = compile(&format!("print(\"{}\");\n", "a".repeat(33)));
    let mut machine = Machine::new();
    for (file, budget, result, position, output) in [
        (&straight, 0, "B301", "+16", ""),
        (&straight, 1, "B301", "+25", ""),
        (&straight, 2, "B301", "+26", "1\n"),
        (&straight, 3, "B301", "+35", "1\n"),
        (&straight, 4, "ok", "-", "1\n2\n"),
        (&loops, 12, "B301", "+64", "3\n"),
        (&loops, 13, "B301", "+28", "3\n"),
        (&loops, 38, "B301", "+41", "3\n2\n1\n"),
        (&loops, 39, "ok", "-", "3\n2\n1\n"),
        (&long, 130_009, "B301", "+88", ""),
        (&long, 130_010, "ok", "-", "50005000\n"),
        // Avant l'appel, au début de la fonction, avant le retour, puis juste après.
        (&call, 1, "B301", "+25", ""),
        (&call, 2, "B301", "+30", ""),
        (&call, 5, "B301", "+43", ""),
        (&call, 6, "B301", "+28", ""),
        (&call, 7, "ok", "-", "42\n"),
        // Trois tranches de 16 octets, ou rien.
        (&text, 1, "B301", "+19", ""),
        (&text, 3, "B301", "+19", ""),
        (&text, 4, "ok", "-", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n"),
    ] {
        let program = Program::load(file).expect("fichier accepté");
        let observed = execute(&mut machine, &program, budget);
        let seen = (
            observed.result.as_str(),
            observed.position.as_str(),
            observed.output.as_str(),
        );
        assert_eq!(seen, (result, position, output), "budget {budget}");
        assert_eq!(machine.steps(), budget);
    }
}

#[test]
fn stack_height_is_bounded() {
    let stacked = |height: usize| {
        let mut instructions = vec![Instruction::Push(1); height];
        instructions.extend(vec![Instruction::Print; height]);
        instructions.push(Instruction::Halt);
        assemble(&instructions)
    };
    let full = stacked(MAX_STACK);
    let program = Program::load(&full).expect("pile pleine acceptée");
    let observed = execute(&mut Machine::new(), &program, NO_LIMIT);
    assert_eq!(
        (observed.result.as_str(), observed.output),
        ("ok", "1\n".repeat(MAX_STACK))
    );
    let refusal = Program::load(&stacked(MAX_STACK + 1)).expect_err("pile trop haute");
    let offset = HEADER_BYTES + MAX_STACK * Instruction::Push(1).size();
    assert_eq!(
        refusal,
        Refusal {
            fault: Fault::StackOverflow,
            offset
        }
    );
}

#[test]
fn variable_count_is_bounded() {
    let declared = |count: usize| {
        let declaration = |number| [Instruction::Push(7), Instruction::Store(number as u16)];
        let mut instructions: Vec<_> = (0..count).flat_map(declaration).collect();
        instructions.push(Instruction::Halt);
        assemble(&instructions)
    };
    assert!(Program::load(&declared(MAX_VARIABLES)).is_ok());
    let refusal = Program::load(&declared(MAX_VARIABLES + 1)).expect_err("variable en trop");
    let (push, store) = (Instruction::Push(7).size(), Instruction::Store(0).size());
    let offset = HEADER_BYTES + MAX_VARIABLES * (push + store) + push;
    assert_eq!(
        refusal,
        Refusal {
            fault: Fault::ForbiddenVariable,
            offset
        }
    );
}

#[test]
fn a_refusing_output_stops_the_program() {
    /// Accepte une seule valeur.
    struct Narrow(Vec<String>);

    impl Output for Narrow {
        type Error = &'static str;

        fn print(&mut self, value: impl Display) -> Result<(), &'static str> {
            if self.0.is_empty() {
                self.0.push(value.to_string());
                Ok(())
            } else {
                Err("sortie pleine")
            }
        }
    }

    let file = compile("print(1);\nprint(2);\nprint(3);\n");
    let program = Program::load(&file).expect("fichier accepté");
    let mut output = Narrow(Vec::new());
    let result = Machine::new().run(&program, &mut output, NO_LIMIT);
    assert_eq!(
        (result, output.0),
        (Err(Stop::Output("sortie pleine")), vec!["1".to_string()])
    );
}

/// Sortie qui demande une pause après chaque valeur, si elle est lente.
struct Values {
    shown: Vec<String>,
    slow: bool,
}

impl Values {
    fn new(slow: bool) -> Self {
        let shown = Vec::new();
        Values { shown, slow }
    }
}

impl Output for Values {
    type Error = &'static str;

    fn print(&mut self, value: impl Display) -> Result<(), &'static str> {
        self.shown.push(value.to_string());
        Ok(())
    }

    fn is_full(&self) -> bool {
        self.slow
    }
}

#[test]
fn a_full_output_pauses_the_program_without_losing_a_value() {
    let mut machine = Machine::new();
    let mut pauses = 0;
    for [name, steps, _, bytes] in &valid_files() {
        let file = from_hexadecimal(bytes);
        let program = Program::load(&file).expect("fichier accepté");
        let whole = execute(&mut machine, &program, NO_LIMIT);
        let mut slow = Values::new(true);
        machine.restart();
        let result = loop {
            let before = slow.shown.len();
            match machine.advance(&program, &mut slow, NO_LIMIT) {
                Ok(Progress::Paused) => panic!("{name} : aucune limite d'étapes"),
                Ok(Progress::Blocked) => {
                    assert_eq!(
                        slow.shown.len(),
                        before + 1,
                        "{name} : une valeur par pause"
                    );
                    pauses += 1;
                }
                Ok(Progress::Finished) => break "ok",
                Err(Stop::Failed { failure, .. }) => break failure.code(),
                Err(stop) => panic!("{name} : {stop}"),
            }
        };
        let output: String = slow
            .shown
            .iter()
            .map(|value| format!("{value}\n"))
            .collect();
        assert_eq!((result, output), (whole.result.as_str(), whole.output));
        assert_eq!(machine.steps().to_string(), *steps, "{name}");
    }
    assert!(pauses > 100, "{pauses} pauses seulement");
}

/// Une pause n'est pas la fin du budget, et une dernière valeur affichée à la dernière étape
/// permise n'en accorde pas une de plus.
#[test]
fn a_full_output_does_not_change_the_budget() {
    let file = compile(&countdown());
    let program = Program::load(&file).expect("fichier accepté");
    for (budget, expected) in [(39, None), (38, Some("+41")), (12, Some("+64"))] {
        let result = Machine::new().run(&program, &mut Values::new(true), budget);
        let place = result.map_err(|stop| match stop {
            Stop::Failed { place, .. } => place.to_string(),
            stop => stop.to_string(),
        });
        assert_eq!(place.err().as_deref(), expected, "budget {budget}");
    }
    // La dernière étape permise affiche la dernière valeur. La fin ne coûte rien.
    let file = compile("print(1);\n");
    let program = Program::load(&file).expect("fichier accepté");
    for slow in [false, true] {
        let run = |budget| {
            let mut output = Values::new(slow);
            let result = Machine::new().run(&program, &mut output, budget);
            (result.is_ok(), output.shown.len())
        };
        assert_eq!([1, 2, 3].map(run), [(false, 0), (true, 1), (true, 1)]);
    }
}

#[test]
fn every_stop_is_explained_in_its_own_words() {
    let file = compile("print(1);\nprint(2 / 0);\n");
    let program = Program::load(&file).expect("fichier accepté");
    let stop = Machine::new().run(&program, &mut Values::new(true), NO_LIMIT);
    let failed = stop.expect_err("division par zéro");
    let texts = [failed, Stop::Output("disque plein"), Stop::Broken].map(|stop| stop.to_string());
    assert_eq!(
        texts,
        [
            "2:9: erreur[N502]: division par zéro, 2 / 0",
            "affichage refusé par la sortie",
            "défaut interne de la machine virtuelle",
        ]
    );
}

/// Une machine qui change de programme en route n'a plus rien de cohérent : elle le dit, sans
/// paniquer ni sortir de sa mémoire.
#[test]
fn a_machine_moved_to_another_program_is_broken() {
    let (long, short) = (compile(&countdown()), compile("print(1);\n"));
    let long = Program::load(&long).expect("fichier accepté");
    let short = Program::load(&short).expect("fichier accepté");
    let mut machine = Machine::new();
    let mut slow = Values::new(true);
    assert_eq!(
        machine.advance(&long, &mut slow, NO_LIMIT),
        Ok(Progress::Blocked)
    );
    assert_eq!(
        machine.advance(&short, &mut slow, NO_LIMIT),
        Err(Stop::Broken)
    );
}

/// Ni ses valeurs en attente, ni ses variables, ni les fonctions en cours.
#[test]
fn a_machine_forgets_the_previous_program() {
    let interrupted = "let a = 5;\nprint(a + (9223372036854775807 + a));\n";
    let mut machine = Machine::new();
    for (first, position, second, steps) in [
        (interrupted, "2:32", EXAMPLE, 6),
        (NESTED, "2:15", DOUBLE, 7),
    ] {
        let file = compile(first);
        let program = Program::load(&file).expect("fichier accepté");
        let failed = execute(&mut machine, &program, NO_LIMIT);
        assert_eq!(failed.position, position);
        let file = compile(second);
        let program = Program::load(&file).expect("fichier accepté");
        let observed = execute(&mut machine, &program, NO_LIMIT);
        assert_eq!(
            (observed.result.as_str(), observed.output.as_str()),
            ("ok", "42\n")
        );
        assert_eq!(machine.steps(), steps);
    }
}

#[test]
fn a_paused_machine_resumes_where_it_stopped() {
    resumes_where_it_stopped(&countdown(), "ok", "3\n2\n1\n");
}

/// Y compris entre deux arguments, juste avant et juste après un appel ou un retour, et
/// quand la suite est une erreur.
#[test]
fn a_machine_paused_in_a_function_resumes_where_it_stopped() {
    resumes_where_it_stopped(NESTED, "N502", "3\n2\n1\n");
}

/// Y compris au milieu d'un remplissage et d'un affichage, qui durent plusieurs étapes.
#[test]
fn a_machine_paused_in_a_long_instruction_resumes_where_it_stopped() {
    let output = "une phrase d'au moins trois tranches\n40\nété\n41\n";
    resumes_where_it_stopped(LONG_STEPS, "N503", output);
}

fn resumes_where_it_stopped(source: &str, result: &str, output: &str) {
    let file = compile(source);
    let program = Program::load(&file).expect("fichier accepté");
    let mut machine = Machine::new();
    let whole = execute(&mut machine, &program, NO_LIMIT);
    assert_eq!(
        (whole.result.as_str(), whole.output.as_str()),
        (result, output)
    );
    let steps = machine.steps();
    for slice in 1..=steps + 1 {
        let resumed = execute_in_slices(&mut machine, &program, NO_LIMIT, slice);
        assert_eq!(resumed, whole, "tranches de {slice}");
        assert_eq!(machine.steps(), steps, "tranches de {slice}");
    }
    // La dernière étape faite, il ne reste que la fin du programme.
    let short = execute(&mut machine, &program, steps - 1);
    assert_eq!(short.result, "B301");
    let resumed = execute_in_slices(&mut machine, &program, steps - 1, 5);
    assert_eq!((resumed, machine.steps()), (short, steps - 1));
    let resumed = execute_in_slices(&mut machine, &program, steps, 5);
    assert_eq!(resumed, whole);
}

/// Une tranche s'arrête à l'étape dite. Une tranche vide ne fait rien, sauf constater la fin.
#[test]
fn a_slice_stops_at_its_exact_step() {
    const STEPS: u64 = 130_010;
    let file = compile(&example(SUM));
    let program = Program::load(&file).expect("fichier accepté");
    let mut machine = Machine::new();
    for slice in [1, 999, 1_000, 1_001, STEPS - 1, STEPS] {
        let mut output = Values::new(false);
        machine.restart();
        let mut expected = 0;
        loop {
            let empty = machine.advance(&program, &mut output, 0);
            assert_eq!(machine.steps(), expected, "tranches de {slice}");
            if empty == Ok(Progress::Finished) {
                break;
            }
            let progress = machine.advance(&program, &mut output, slice);
            expected = STEPS.min(expected + slice);
            let finished = expected == STEPS;
            assert_eq!(progress == Ok(Progress::Finished), finished, "{expected}");
            assert_eq!(output.shown.len(), usize::from(finished), "{expected}");
        }
        assert_eq!(
            (expected, output.shown),
            (STEPS, vec!["50005000".to_string()])
        );
    }
}

/// Compile un source avec la commande, puis efface le source.
fn compiled_by_command(name: &str, source: &str) -> PathBuf {
    let path = write_temporary(&format!("{name}.nova"), source.as_bytes());
    let target = temporary(&format!("{name}.nvc"));
    let output = nova(&["compile".as_ref(), path.as_os_str(), target.as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );
    fs::remove_file(path).expect("source effacé");
    target
}

#[test]
fn bytecode_runs_without_its_source_and_follows_its_value() {
    let source = fs::read_to_string(project("examples/tours.nova")).expect("exemple lisible");
    assert_eq!(source.matches("tours = 6;").count(), 1);
    for (name, laps, expected) in [
        ("vm-6", "tours = 6;", "42\n"),
        ("vm-9", "tours = 9;", "63\n"),
    ] {
        let file = compiled_by_command(name, &source.replace("tours = 6;", laps));
        let output = nova(&["exec".as_ref(), file.as_os_str()]);
        assert_eq!(
            (stderr(&output).as_str(), output.status.code()),
            ("", Some(0))
        );
        assert_eq!(output.stdout, expected.as_bytes());
    }
}

#[test]
fn exec_reports_an_overflow_at_its_place_in_the_source() {
    let source = "print(1);\nprint(9223372036854775807 + 1);\nprint(2);\n";
    let file = compiled_by_command("vm-tardive", source);
    let output = nova(&["exec".as_ref(), file.as_os_str()]);
    let expected = "vm-tardive.nvc:2:27: erreur[N501]: ";
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    assert_eq!(
        (output.stdout.as_slice(), output.status.code()),
        (&b"1\n"[..], Some(4))
    );
}

/// Le fichier du source est nommé, sans le dossier où il se trouvait.
#[test]
fn exec_names_the_module_of_a_mistake() {
    let sources = Sources::read(&program("nova-4/division-dans-un-module"));
    let file = write_temporary("vm-module.nvc", &sources.compile());
    let output = nova(&["exec".as_ref(), file.as_os_str()]);
    let expected = "vm-module.nvc:calculs/vagues.nova:3:25: erreur[N502]: ";
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    assert_eq!(
        (output.stdout.as_slice(), output.status.code()),
        (&b"8\n"[..], Some(4))
    );
}

#[test]
fn exec_respects_the_requested_budget() {
    let file = compiled_by_command("vm-budget", EXAMPLE);
    let exec = |budget: &str| {
        nova(&[
            "exec".as_ref(),
            "--budget".as_ref(),
            budget.as_ref(),
            file.as_os_str(),
        ])
    };
    let enough = exec("6");
    assert_eq!(
        (enough.stdout.as_slice(), enough.status.code()),
        (&b"42\n"[..], Some(0))
    );
    let short = exec("5");
    let expected = "vm-budget.nvc:+41: erreur[B301]: ";
    assert!(stderr(&short).contains(expected), "{}", stderr(&short));
    assert_eq!(
        (short.stdout.as_slice(), short.status.code()),
        (&b""[..], Some(4))
    );
    assert_eq!(exec("beaucoup").status.code(), Some(2));
}

#[test]
fn refused_files_print_nothing() {
    let mut damaged = compile(EXAMPLE);
    damaged[17] = 9;
    for (name, content, expected) in [
        (
            "vm-abime.nvc",
            damaged.as_slice(),
            "vm-abime.nvc:+55: erreur[B107]: ",
        ),
        (
            "vm-source.nvc",
            EXAMPLE.as_bytes(),
            "vm-source.nvc:+0: erreur[B101]: ",
        ),
        ("vm-vide.nvc", b"", "vm-vide.nvc:+0: erreur[B104]: "),
    ] {
        let file = write_temporary(name, content);
        for command in ["exec", "dump"] {
            let output = nova(&[command.as_ref(), file.as_os_str()]);
            assert!(
                stderr(&output).contains(expected),
                "{command} {}",
                stderr(&output)
            );
            assert_eq!(
                (output.stdout.as_slice(), output.status.code()),
                (&b""[..], Some(5))
            );
        }
    }
    let absent = nova(&["exec", "dossier-absent/programme.nvc"]);
    assert!(
        stderr(&absent).contains("programme.nvc"),
        "{}",
        stderr(&absent)
    );
    assert_eq!(
        (absent.stdout.as_slice(), absent.status.code()),
        (&b""[..], Some(3))
    );
}

/// Un fichier de version 1, exécuté puis montré par la vraie commande.
#[test]
fn version_1_files_still_work() {
    let rows = table::<4>("corpus/nvc-1/valides.tsv");
    let example = rows.iter().find(|[name, ..]| name == "tours-6");
    let [.., bytes] = example.expect("cas tours-6");
    let file = write_temporary("vm-version-1.nvc", &from_hexadecimal(bytes));
    let exec = nova(&["exec".as_ref(), file.as_os_str()]);
    assert_eq!(
        (exec.stdout.as_slice(), exec.status.code()),
        (&b"42\n"[..], Some(0))
    );
    assert_eq!(dump(&file), shown_by("docs/NVC-1.md", "+16\tPUSH 6"));
}

#[test]
fn dump_shows_the_example_of_each_contract() {
    let file = compiled_by_command("vm-dump", &countdown());
    assert_eq!(dump(&file), shown_by("docs/NVC-2.md", "+16\tPUSH 3"));
    let file = compiled_by_command("vm-dump-3", DOUBLE);
    assert_eq!(dump(&file), shown_by("docs/NVC-3.md", "+16\tPUSH 21"));
    let file = compiled_by_command("vm-dump-4", MEASURES);
    assert_eq!(dump(&file), shown_by("docs/NVC-4.md", "+16\tPUSH 12"));
    let file = write_temporary("vm-dump-5.nvc", &area().compile());
    assert_eq!(dump(&file), shown_by("docs/NVC-5.md", "+16\tPUSH 12"));
}

/// Un texte ne peut pas faire croire, dans cette vue, qu'il est fini.
#[test]
fn dump_shows_a_text_as_it_is_written() {
    let file = compiled_by_command("vm-dump-texte", "print(\"a\\\"\\\\ \u{e9}\");\n");
    let expected = "+16\tTEXT 0\t\"a\\\"\\\\ é\"\n+19\tPRINTT\n+20\tHALT\n";
    assert_eq!(dump(&file), expected);
}

fn dump(file: &Path) -> String {
    let output = nova(&["dump".as_ref(), file.as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );
    String::from_utf8(output.stdout).expect("sortie en UTF-8")
}

/// Exemple d'un contrat, repéré par le début de sa première ligne.
fn shown_by(contract: &str, first_line: &str) -> String {
    let text = fs::read_to_string(project(contract)).expect("contrat lisible");
    let start = text.find(first_line).expect("exemple du contrat");
    let example = text[start..].split("```").next().unwrap_or_default();
    example.replace("\r\n", "\n")
}
