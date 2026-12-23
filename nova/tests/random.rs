//! Compare les deux moteurs sur des programmes fabriqués au hasard, puis éprouve le
//! contrôle des fichiers avec du bytecode abîmé.

mod common;

use std::collections::BTreeMap;
use std::mem;

use common::assert_no_gap;
use common::engines::{compile, execute, execute_in_slices, interpret, seal};
use nova_vm::format::{CHECKSUM_BYTES, HEADER_BYTES};
use nova_vm::{Machine, Program};

/// Assez pour finir la plupart des programmes, peu pour ceux qui ne finissent pas.
const BUDGET: u64 = 2_000;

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

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'c>(&mut self, choices: &[&'c str]) -> &'c str {
        choices[self.below(choices.len())]
    }

    fn program(&mut self) -> String {
        let mut writer = Writer {
            random: self,
            source: String::new(),
            visible: Vec::new(),
            names: 0,
            cells: 0,
            functions: Vec::new(),
            result: None,
        };
        let mut functions = String::new();
        for _ in 0..writer.random.below(4) {
            let function = writer.function();
            // Une fonction s'emploie aussi bien avant sa définition qu'après.
            let place = if writer.random.chance(50) {
                0
            } else {
                functions.len()
            };
            functions.insert_str(place, &function);
        }
        for _ in 0..1 + writer.random.below(7) {
            writer.statement(0, false);
        }
        functions + &writer.source
    }

    /// Change un à trois octets après l'en-tête, puis recalcule la somme pour que le
    /// défaut arrive jusqu'au contrôle du code.
    fn damage(&mut self, file: &mut [u8]) {
        const BYTES: [u8; 36] = [
            0, 1, 2, 3, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x20, 0x21, 0x22, 0x23, 0x24,
            0x25, 0x28, 0x2A, 0x2E, 0x30, 0x31, 0x32, 0x40, 0x41, 0x42, 0x43, 0x50, 0x51, 0x60,
            0x61, 0x62, 0x63, 0x64, 0x7F, 0xFF,
        ];
        let length = file.len() - HEADER_BYTES - CHECKSUM_BYTES;
        for _ in 0..1 + self.below(3) {
            file[HEADER_BYTES + self.below(length)] = BYTES[self.below(BYTES.len())];
        }
        seal(file);
    }
}

/// Type d'une valeur qui n'est pas un tableau.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Integer,
    Boolean,
    Text,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Integer => "int",
            Kind::Boolean => "bool",
            Kind::Text => "text",
        }
    }
}

#[derive(Clone)]
struct Variable {
    name: String,
    kind: Kind,
    /// Pour un tableau, des cases qu'il a sûrement.
    cells: Option<usize>,
    mutable: bool,
}

#[derive(Clone)]
struct Function {
    name: String,
    /// Type de chaque paramètre, et vrai pour un tableau.
    parameters: Vec<(Kind, bool)>,
    result: Kind,
}

/// Écrit un programme NOVA-3 toujours valide. Certaines boucles ne finissent pas.
struct Writer<'r> {
    random: &'r mut Random,
    source: String,
    visible: Vec<Variable>,
    names: usize,
    /// Cases de tous les tableaux déjà écrits.
    cells: usize,
    functions: Vec<Function>,
    /// Dans une fonction, type qu'elle rend.
    result: Option<Kind>,
}

impl Writer<'_> {
    fn kind(&mut self) -> Kind {
        match self.random.below(20) {
            0..11 => Kind::Integer,
            11..16 => Kind::Boolean,
            _ => Kind::Text,
        }
    }

    /// Une fonction n'appelle que celles qui existent déjà, donc jamais elle-même. Toutes
    /// emploient les mêmes noms de variables, comme le programme.
    fn function(&mut self) -> String {
        let result = self.kind();
        let (mut parameters, mut signature) = (Vec::new(), Vec::new());
        for _ in 0..self.random.below(4) {
            let (kind, is_array) = (self.kind(), self.random.chance(25));
            let name = self.declare(kind, is_array.then_some(1), false);
            let word = kind.word();
            signature.push(if is_array {
                format!("{name}: [{word}]")
            } else {
                format!("{name}: {word}")
            });
            parameters.push((kind, is_array));
        }
        self.result = Some(result);
        for _ in 0..self.random.below(4) {
            self.statement(0, false);
        }
        let value = self.expression(result, 3);
        let body = mem::take(&mut self.source);
        (self.result, self.names) = (None, 0);
        self.visible.clear();
        let (name, signature) = (format!("f{}", self.functions.len()), signature.join(", "));
        let word = result.word();
        let text = format!("fn {name}({signature}) -> {word} {{\n{body}return {value};\n}}\n");
        self.functions.push(Function {
            name,
            parameters,
            result,
        });
        text
    }

    fn statement(&mut self, depth: usize, in_loop: bool) {
        match self.random.below(20) {
            0..2 if in_loop => self.source += self.random.pick(&["break;\n", "continue;\n"]),
            2..6 if depth < 3 => self.choice(depth, in_loop),
            6..8 if depth < 3 => self.repetition(depth),
            8..13 if self.visible.iter().any(|variable| variable.mutable) => self.assignment(),
            13..17 => self.declaration(),
            _ => {
                // Une fonction n'affiche rien : elle rend une valeur, parfois avant sa fin.
                let kind = self.kind();
                let value = self.expression(self.result.unwrap_or(kind), 3);
                self.source += &match self.result {
                    Some(_) => format!("return {value};\n"),
                    None => format!("print({value});\n"),
                };
            }
        }
    }

    /// Bloc dont les variables disparaissent à la fin.
    fn block(&mut self, first_line: &str, depth: usize, in_loop: bool) {
        let outside = self.visible.len();
        self.source += &format!("{{\n{first_line}");
        for _ in 0..self.random.below(4) {
            self.statement(depth + 1, in_loop);
        }
        self.source += "}\n";
        self.visible.truncate(outside);
    }

    fn choice(&mut self, depth: usize, in_loop: bool) {
        let condition = self.expression(Kind::Boolean, 2);
        self.source += &format!("if {condition} ");
        self.block("", depth, in_loop);
        while self.random.chance(30) {
            let condition = self.expression(Kind::Boolean, 2);
            self.source += &format!("else if {condition} ");
            self.block("", depth, in_loop);
        }
        if self.random.chance(50) {
            self.source += "else ";
            self.block("", depth, in_loop);
        }
    }

    /// Le plus souvent, un compteur arrête la boucle, sauf si le bloc le modifie.
    fn repetition(&mut self, depth: usize) {
        if self.random.chance(20) {
            let condition = self.expression(Kind::Boolean, 2);
            self.source += &format!("while {condition} ");
            self.block("", depth, true);
            return;
        }
        let name = self.declare(Kind::Integer, None, true);
        let laps = self.random.below(7);
        self.source += &format!("let mut {name} = 0;\nwhile {name} < {laps} ");
        self.block(&format!("{name} = {name} + 1;\n"), depth, true);
    }

    fn declaration(&mut self) {
        let (kind, mutable) = (self.kind(), self.random.chance(60));
        let (value, cells) = if self.random.chance(25) {
            let (array, cells) = self.new_array(kind, 2);
            (array, Some(cells))
        } else {
            (self.expression(kind, 3), None)
        };
        let name = self.declare(kind, cells, mutable);
        let keyword = if mutable { "let mut" } else { "let" };
        self.source += &format!("{keyword} {name} = {value};\n");
    }

    fn declare(&mut self, kind: Kind, cells: Option<usize>, mutable: bool) -> String {
        let name = format!("v{}", self.names);
        self.names += 1;
        self.visible.push(Variable {
            name: name.clone(),
            kind,
            cells,
            mutable,
        });
        name
    }

    /// Change une variable, ou une case si c'est un tableau.
    fn assignment(&mut self) {
        let mutable: Vec<_> = self.visible.iter().filter(|known| known.mutable).collect();
        let chosen = mutable[self.random.below(mutable.len())].clone();
        let index = chosen.cells.map(|cells| self.index(cells, 2));
        let index = index.map_or_else(String::new, |index| format!("[{index}]"));
        let value = self.expression(chosen.kind, 3);
        self.source += &format!("{}{index} = {value};\n", chosen.name);
    }

    fn expression(&mut self, kind: Kind, depth: usize) -> String {
        if depth == 0 || kind == Kind::Text || self.random.chance(30) {
            return self.factor(kind, depth);
        }
        let depth = depth - 1;
        let (left, operator, right) = if kind == Kind::Integer {
            let operators = ["+", "+", "-", "-", "*", "*", "/", "%"];
            (
                self.expression(kind, depth),
                self.random.pick(&operators),
                self.expression(kind, depth),
            )
        } else if self.random.chance(50) {
            let operators = ["==", "!=", "<", "<=", ">", ">="];
            (
                self.expression(Kind::Integer, depth),
                self.random.pick(&operators),
                self.expression(Kind::Integer, depth),
            )
        } else if self.random.chance(40) {
            // Une comparaison ne s'enchaîne pas : ses deux côtés sont des facteurs.
            let compared = if self.random.chance(50) {
                Kind::Text
            } else {
                Kind::Boolean
            };
            (
                self.factor(compared, depth),
                self.random.pick(&["==", "!="]),
                self.factor(compared, depth),
            )
        } else {
            (
                self.expression(kind, depth),
                self.random.pick(&["&&", "||"]),
                self.expression(kind, depth),
            )
        };
        format!("{left} {operator} {right}")
    }

    fn factor(&mut self, kind: Kind, depth: usize) -> String {
        let sign = match (self.random.chance(15), kind) {
            (true, Kind::Integer) => "-",
            (true, Kind::Boolean) => "!",
            _ => "",
        };
        format!("{sign}{}", self.value(kind, depth))
    }

    fn value(&mut self, kind: Kind, depth: usize) -> String {
        if depth > 0 && self.random.chance(30) {
            return format!("({})", self.expression(kind, depth - 1));
        }
        if depth > 0 && self.random.chance(20) {
            let (array, cells) = self.array(kind, depth - 1);
            return format!("{array}[{}]", self.index(cells, depth - 1));
        }
        if depth > 0 && kind == Kind::Integer && self.random.chance(15) {
            let measured = self.kind();
            return match self.random.below(3) {
                0 => format!("{}.length", self.array(measured, depth - 1).0),
                1 => format!("{}.bytes", self.value(Kind::Text, depth - 1)),
                _ => format!("{}.chars", self.value(Kind::Text, depth - 1)),
            };
        }
        let same_type = |function: &&Function| function.result == kind;
        let callable: Vec<_> = self.functions.iter().filter(same_type).collect();
        if depth > 0 && !callable.is_empty() && self.random.chance(40) {
            let function = callable[self.random.below(callable.len())].clone();
            let arguments: Vec<_> = function
                .parameters
                .into_iter()
                .map(|(kind, is_array)| {
                    if is_array {
                        self.array(kind, depth - 1).0
                    } else {
                        self.expression(kind, depth - 1)
                    }
                })
                .collect();
            return format!("{}({})", function.name, arguments.join(", "));
        }
        let same_type = |variable: &&Variable| variable.kind == kind && variable.cells.is_none();
        let known: Vec<_> = self.visible.iter().filter(same_type).collect();
        let known: Vec<_> = known.iter().map(|variable| &*variable.name).collect();
        let choices: &[&str] = match kind {
            _ if !known.is_empty() && self.random.chance(70) => &known,
            Kind::Boolean => &["true", "false"],
            Kind::Text => &[
                r#""""#,
                r#""a""#,
                r#""b""#,
                r#""été""#,
                r#""\"\\""#,
                r#""une phrase d'au moins trois tranches""#,
            ],
            Kind::Integer if self.random.chance(5) => {
                &["9223372036854775807", "4611686018427387904", "3037000500"]
            }
            Kind::Integer => &["0", "1", "1", "2", "3", "5", "7", "10"],
        };
        self.random.pick(choices).to_string()
    }

    /// Tableau déjà déclaré ou écrit sur place, et des cases qu'il a sûrement.
    fn array(&mut self, kind: Kind, depth: usize) -> (String, usize) {
        let same_type = |variable: &&Variable| variable.kind == kind && variable.cells.is_some();
        let known: Vec<_> = self.visible.iter().filter(same_type).collect();
        if known.is_empty() || self.random.chance(30) {
            return self.new_array(kind, depth);
        }
        let chosen = known[self.random.below(known.len())];
        (chosen.name.clone(), chosen.cells.unwrap_or_default())
    }

    fn new_array(&mut self, kind: Kind, depth: usize) -> (String, usize) {
        // La mémoire ne doit jamais manquer, le programme serait refusé.
        let is_filled = self.cells > 700 || self.random.chance(30);
        let cells = match self.cells {
            0..=600 if is_filled => self.random.below(30),
            0..=700 => 1 + self.random.below(3),
            _ => 0,
        };
        self.cells += cells;
        let array = if is_filled {
            format!("[{}; {cells}]", self.expression(kind, depth))
        } else {
            let values: Vec<_> = (0..cells).map(|_| self.expression(kind, depth)).collect();
            format!("[{}]", values.join(", "))
        };
        (array, cells)
    }

    /// Indice d'une case, qui n'existe pas toujours.
    fn index(&mut self, cells: usize, depth: usize) -> String {
        if cells > 0 && self.random.chance(90) {
            self.random.below(cells).to_string()
        } else {
            self.expression(Kind::Integer, depth)
        }
    }
}

#[test]
fn both_engines_agree_on_random_programs() {
    const PROGRAMS: usize = 5_000;
    let (mut random, mut machine) = (Random(1), Machine::new());
    let (mut gaps, mut outcomes) = (Vec::new(), BTreeMap::new());
    for _ in 0..PROGRAMS {
        let source = random.program();
        let reference = interpret(source.as_bytes(), BUDGET);
        let file = compile(&source);
        let program = Program::load(&file).expect("fichier accepté");
        let mut observed = execute(&mut machine, &program, BUDGET);
        let steps = machine.steps();
        // Des tranches de toutes les tailles ne doivent rien changer.
        let slice = 1 + random.below(40) as u64;
        let resumed = execute_in_slices(&mut machine, &program, BUDGET, slice);
        let same_slices = machine.steps() == steps && resumed == observed;
        if observed.result == "B301" {
            // L'interpréteur désigne la boucle, la machine l'instruction suivante.
            observed.position.clone_from(&reference.position);
        }
        // Une étape de moins et l'interpréteur doit s'arrêter avant la fin.
        let same_steps = observed.result == "B301"
            || interpret(source.as_bytes(), steps) == reference
                && (steps == 0 || interpret(source.as_bytes(), steps - 1).result == "B301");
        if observed != reference || !same_steps || !same_slices {
            gaps.push(format!(
                "{source}  référence {reference:?}\n  machine   {observed:?}, {steps} étapes\n  \
                 par {slice}    {resumed:?}, {} étapes",
                machine.steps()
            ));
        }
        *outcomes.entry(reference.result).or_insert(0) += 1;
    }
    assert_no_gap(&gaps, PROGRAMS);
    // Sans les cinq issues en nombre, l'accord ne prouverait pas grand-chose.
    let frequent = outcomes.values().filter(|count| **count >= PROGRAMS / 100);
    assert_eq!(frequent.count(), 5, "{outcomes:?}");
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
            let observed = execute(&mut machine, &program, BUDGET);
            assert!(
                ["ok", "N501", "N502", "N503", "B301", "B302"].contains(&observed.result.as_str()),
                "{observed:?} {file:02X?}"
            );
        }
    }
    assert!(
        (FILES / 10..FILES * 9 / 10).contains(&accepted),
        "{accepted} fichiers acceptés"
    );
}
