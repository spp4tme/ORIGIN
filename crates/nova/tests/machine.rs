//! Machine virtuelle : fichiers du corpus, fichiers abîmés, puis comparaison avec
//! l'interpréteur de référence.

mod common;

use std::convert::Infallible;
use std::fs;
use std::path::PathBuf;

use common::{assert_no_gap, cases, nova, project, stderr, table, temporary, write_temporary};
use nova::RunError;
use nova_vm::format::{CHECKSUM_BYTES, HEADER_BYTES, MAX_STACK, MAX_VARIABLES};
use nova_vm::format::{SIGNATURE, VERSION, checksum};
use nova_vm::{Fault, Instruction, Machine, Output, Program, Refusal, Stop};

/// Ce qu'un moteur laisse voir d'une exécution.
#[derive(Debug, PartialEq, Eq)]
struct Observed {
    /// `ok` ou un code d'erreur.
    result: String,
    position: String,
    message: String,
    output: String,
}

/// Sortie qui garde les affichages en mémoire.
#[derive(Default)]
struct Screen(String);

impl Output for Screen {
    type Error = Infallible;

    fn print(&mut self, value: i64) -> Result<(), Infallible> {
        self.0 += &format!("{value}\n");
        Ok(())
    }
}

fn execute(machine: &mut Machine, program: &Program, budget: u64) -> Observed {
    let mut screen = Screen::default();
    let (result, position, message) = match machine.run(program, &mut screen, budget) {
        Ok(()) => ("ok", "-".to_string(), String::new()),
        Err(Stop::Overflow(overflow)) => {
            ("N501", overflow.position.to_string(), overflow.to_string())
        }
        Err(Stop::BudgetExhausted { offset }) => ("B301", format!("+{offset}"), String::new()),
        Err(Stop::Output(never)) => match never {},
        Err(Stop::Broken) => ("défaut interne", "-".to_string(), String::new()),
    };
    Observed {
        result: result.to_string(),
        position,
        message,
        output: screen.0,
    }
}

/// Même observation, par l'interpréteur de référence.
fn interpret(source: &str) -> Observed {
    let program = nova::analyze(source.as_bytes()).expect("programme valide");
    let mut output = Vec::new();
    let (result, position, message) = match nova::interpret(&program, &mut output) {
        Ok(()) => ("ok", "-".to_string(), String::new()),
        Err(RunError::Language(error)) => (
            error.code.as_str(),
            error.position.to_string(),
            error.message,
        ),
        Err(RunError::Output(error)) => panic!("écriture en mémoire refusée : {error}"),
    };
    let output = String::from_utf8(output).expect("sortie en UTF-8");
    Observed {
        result: result.to_string(),
        position,
        message,
        output,
    }
}

fn compile(source: &str) -> Vec<u8> {
    let program = nova::analyze(source.as_bytes()).expect("programme valide");
    nova::compile(&program).expect("compilation")
}

/// Fichier fabriqué instruction par instruction, sans calcul donc sans position.
fn assemble(instructions: &[Instruction]) -> Vec<u8> {
    let mut code = Vec::new();
    for instruction in instructions {
        code.extend_from_slice(&instruction.encode()[..instruction.size()]);
    }
    let mut file = SIGNATURE.to_vec();
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&[0; 2]);
    file.extend_from_slice(&(code.len() as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&code);
    file.extend_from_slice(&[0; CHECKSUM_BYTES]);
    seal(&mut file);
    file
}

/// Recalcule la somme de contrôle.
fn seal(file: &mut [u8]) {
    let end = file.len() - CHECKSUM_BYTES;
    let sum = checksum(&file[..end]);
    file[end..].copy_from_slice(&sum.to_le_bytes());
}

fn from_hexadecimal(text: &str) -> Vec<u8> {
    let digits = if text == "-" { "" } else { text };
    let byte = |at| u8::from_str_radix(&digits[at..at + 2], 16).expect("octet en hexadécimal");
    (0..digits.len()).step_by(2).map(byte).collect()
}

const EXAMPLE: &str = "let tours = 6;\nprint(tours * 7);\n";
const NO_LIMIT: u64 = u64::MAX;

#[test]
fn corpus_files_run_as_described() {
    let cases = cases();
    let rows = table::<4>("corpus/nvc-1/valides.tsv");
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
        let case = cases
            .iter()
            .find(|case| case.name == *name)
            .expect("cas de nova-0");
        let mut machine = Machine::new();
        let observed = execute(&mut machine, &program, NO_LIMIT);
        let same = (&observed.result, &observed.position, &observed.output)
            == (&case.result, &case.position, &case.output)
            && machine.steps().to_string() == *steps
            && format!("{:08X}", program.fingerprint()) == *fingerprint;
        if !same {
            gaps.push(format!(
                "{name} : {observed:?} en {} étapes",
                machine.steps()
            ));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn damaged_files_are_refused_as_described() {
    let rows = table::<5>("corpus/nvc-1/invalides.tsv");
    let mut gaps = Vec::new();
    for [name, code, offset, bytes, _] in &rows {
        let file = from_hexadecimal(bytes);
        let observed = Program::load(&file).map(|_| ()).map_err(|refusal| {
            let Refusal { fault, offset } = refusal;
            (fault.code().to_string(), offset.to_string())
        });
        if observed != Err((code.clone(), offset.clone())) {
            gaps.push(format!(
                "{name} : attendu {code} +{offset}, obtenu {observed:?}"
            ));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn every_prefix_and_every_flipped_bit_is_refused() {
    let file = compile(EXAMPLE);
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

#[test]
fn budget_stops_before_the_next_instruction() {
    let file = compile("print(1);\nprint(2);\n");
    let program = Program::load(&file).expect("fichier accepté");
    let mut machine = Machine::new();
    for (budget, result, position, output) in [
        (0, "B301", "+16", ""),
        (1, "B301", "+25", ""),
        (2, "B301", "+26", "1\n"),
        (3, "B301", "+35", "1\n"),
        (4, "ok", "-", "1\n2\n"),
    ] {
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
    struct Narrow(Vec<i64>);

    impl Output for Narrow {
        type Error = &'static str;

        fn print(&mut self, value: i64) -> Result<(), &'static str> {
            if self.0.is_empty() {
                self.0.push(value);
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
        (Err(Stop::Output("sortie pleine")), vec![1])
    );
}

#[test]
fn a_machine_forgets_the_previous_program() {
    let interrupted = compile("let a = 5;\nprint(a + (9223372036854775807 + a));\n");
    let example = compile(EXAMPLE);
    let mut machine = Machine::new();
    let first = Program::load(&interrupted).expect("fichier accepté");
    assert_eq!(execute(&mut machine, &first, NO_LIMIT).position, "2:32");
    let second = Program::load(&example).expect("fichier accepté");
    let observed = execute(&mut machine, &second, NO_LIMIT);
    assert_eq!(
        (observed.result.as_str(), observed.output.as_str()),
        ("ok", "42\n")
    );
    assert_eq!(machine.steps(), 6);
}

/// Suite fixe de nombres (SplitMix64) : un échec se reproduit à l'identique.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % bound as u64) as usize
    }

    fn program(&mut self) -> String {
        let mut source = String::new();
        let mut names = 0;
        for _ in 0..1 + self.below(8) {
            let value = self.expression(names, 0);
            if self.below(2) == 0 {
                source += &format!("let v{names} = {value};\n");
                names += 1;
            } else {
                source += &format!("print({value});\n");
            }
        }
        source
    }

    fn expression(&mut self, names: usize, depth: usize) -> String {
        let mut text = self.operand(names, depth);
        for _ in 0..self.below(4) {
            let operator = ["+", "-", "*"][self.below(3)];
            text += &format!(" {operator} {}", self.operand(names, depth));
        }
        text
    }

    fn operand(&mut self, names: usize, depth: usize) -> String {
        match self.below(24) {
            0..6 if depth < 4 => format!("({})", self.expression(names, depth + 1)),
            6..14 if names > 0 => format!("v{}", self.below(names)),
            14 => {
                ["9223372036854775807", "4611686018427387904", "3037000500"][self.below(3)].into()
            }
            _ => self.below(10).to_string(),
        }
    }

    /// Change un à trois octets du code ou des positions, puis recalcule la somme
    /// pour que le défaut arrive jusqu'au contrôle du code.
    fn damage(&mut self, file: &mut [u8]) {
        let bytes = [
            0, 1, 2, 0x10, 0x11, 0x12, 0x20, 0x21, 0x22, 0x30, 0x7F, 0xFF,
        ];
        let length = file.len() - HEADER_BYTES - CHECKSUM_BYTES;
        for _ in 0..1 + self.below(3) {
            file[HEADER_BYTES + self.below(length)] = bytes[self.below(bytes.len())];
        }
        seal(file);
    }
}

#[test]
fn both_engines_agree_on_random_programs() {
    const PROGRAMS: usize = 5_000;
    let (mut random, mut machine) = (Random(1), Machine::new());
    let (mut gaps, mut overflows) = (Vec::new(), 0);
    for _ in 0..PROGRAMS {
        let source = random.program();
        let reference = interpret(&source);
        let file = compile(&source);
        let program = Program::load(&file).expect("fichier accepté");
        let observed = execute(&mut machine, &program, NO_LIMIT);
        overflows += usize::from(reference.result == "N501");
        if observed != reference {
            gaps.push(format!(
                "{source}  référence {reference:?}\n  machine   {observed:?}"
            ));
        }
    }
    assert_no_gap(&gaps, PROGRAMS);
    // Sans les deux issues en nombre, l'accord ne prouverait pas grand-chose.
    assert!(
        (PROGRAMS / 10..PROGRAMS / 2).contains(&overflows),
        "{overflows} débordements"
    );
}

#[test]
fn damaged_code_never_breaks_the_machine() {
    const FILES: usize = 20_000;
    let (mut random, mut machine, mut accepted) = (Random(2), Machine::new(), 0);
    for _ in 0..FILES {
        let mut file = compile(&random.program());
        random.damage(&mut file);
        if let Ok(program) = Program::load(&file) {
            accepted += 1;
            let observed = execute(&mut machine, &program, NO_LIMIT);
            assert!(
                ["ok", "N501"].contains(&observed.result.as_str()),
                "{observed:?} {file:02X?}"
            );
        }
    }
    assert!(
        (FILES / 10..FILES * 9 / 10).contains(&accepted),
        "{accepted} fichiers acceptés"
    );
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

#[test]
fn dump_shows_the_example_of_the_contract() {
    let contract = fs::read_to_string(project("docs/NVC-1.md")).expect("contrat lisible");
    let start = contract
        .find("+16\tPUSH 6")
        .expect("exemple présent dans le contrat");
    let expected = contract[start..].split("```").next().unwrap_or_default();
    let file = compiled_by_command("vm-dump", EXAMPLE);
    let output = nova(&["dump".as_ref(), file.as_os_str()]);
    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("", Some(0))
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        expected.replace("\r\n", "\n")
    );
}
