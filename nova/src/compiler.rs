//! Traduit un programme en fichier `.nvc`, dans la plus ancienne version qui suffit :
//! `docs/NVC-5.md` pour une fonction d'un module, `docs/NVC-4.md` pour un texte ou un tableau,
//! `docs/NVC-3.md` pour une fonction, sinon `docs/NVC-2.md`.
//!
//! La traduction n'a aucun choix à faire et ne simplifie rien : le même source
//! donne toujours les mêmes octets, et une erreur d'exécution reste à sa place.

use std::cmp::Reverse;
use std::mem;

use nova_vm::Instruction;
use nova_vm::format::{SIGNATURE, checksum};

use crate::ast::{
    Access, Binary, Content, Expression, Guarded, Measure, Name, Operation, Program, Sign, Simple,
    Statement,
};
use crate::diagnostic::Position;

/// La version 1 se lit toujours, mais ne s'écrit plus.
const OLDEST_VERSION: u16 = 2;

/// Les bornes du langage garantissent que le fichier produit respecte celles du format.
pub fn compile(program: &Program) -> Vec<u8> {
    // Une fonction vient toujours avant celles qu'elle appelle.
    let mut order: Vec<_> = (0..program.functions.len()).collect();
    order.sort_by_key(|&index| Reverse(program.functions[index].need.calls));
    let mut compiler = Compiler {
        numbers: vec![0; order.len()],
        version: OLDEST_VERSION,
        ..Compiler::default()
    };
    for (number, &index) in order.iter().enumerate() {
        compiler.numbers[index] = number as u16;
        let file = usize::from(program.functions[index].name.position.file);
        compiler.origins.push(if file == 0 {
            0
        } else {
            // Le chemin d'un module qui a une fonction est parmi les textes du programme.
            compiler.version = compiler.version.max(5);
            let rank = program.texts.binary_search(&program.files[file].path);
            rank.unwrap_or_default() as u16 + 1
        });
    }
    compiler.chunk(&program.statements, program.variables);
    for index in order {
        let function = &program.functions[index];
        compiler.functions.push(Entry {
            place: compiler.code.len() as u32,
            numbers: [
                compiler.first_variable,
                function.parameters.len() as u16,
                function.need.calls as u16,
                function.need.values as u16,
            ],
        });
        compiler.chunk(&function.body, function.variables);
    }
    compiler.into_file(&program.texts)
}

/// Entrée de la table des fonctions : place de la première instruction, puis première
/// variable, paramètres, chaîne et pile.
struct Entry {
    place: u32,
    numbers: [u16; 4],
}

/// Endroit du code désigné par un saut. Il est créé avant que sa place soit connue.
#[derive(Clone, Copy, Default)]
struct Label(usize);

#[derive(Default)]
struct Compiler {
    code: Vec<u8>,
    /// Hauteur de la pile à la fin du code déjà écrit.
    depth: usize,
    /// Place de chaque calcul dans le code, et de son opérateur dans le source.
    positions: Vec<(u32, Position)>,
    /// Place et hauteur de pile de chaque étiquette déjà posée.
    labels: Vec<(u32, u16)>,
    /// Place de l'opérande de chaque saut, et son étiquette.
    jumps: Vec<(usize, Label)>,
    /// Étiquettes de la boucle la plus intérieure : sa condition, puis sa suite.
    current_loop: (Label, Label),
    /// Première variable du programme ou de la fonction en cours.
    first_variable: u16,
    /// Numéro de chaque fonction dans le fichier, dans l'ordre du source.
    numbers: Vec<u16>,
    functions: Vec<Entry>,
    /// Pour chaque fonction, dans l'ordre du fichier : 0, ou le rang du texte qui nomme son
    /// module, plus un.
    origins: Vec<u16>,
    /// Fin de chaque tableau, comptée en cases depuis le début du premier.
    arrays: Vec<u16>,
    /// Plus ancienne version qui connaît toutes les instructions écrites.
    version: u16,
}

impl Compiler {
    /// Le programme ou une fonction, avec ses propres variables.
    fn chunk(&mut self, statements: &[Statement], variables: usize) {
        self.block(statements);
        self.emit(Instruction::Halt);
        self.first_variable += variables as u16;
    }

    fn variable(&self, name: &Name) -> u16 {
        self.first_variable + name.number
    }

    fn emit(&mut self, instruction: Instruction) {
        let (popped, pushed) = instruction.effect();
        self.depth = self.depth - popped + pushed;
        self.version = self.version.max(instruction.version());
        self.code
            .extend_from_slice(&instruction.encode()[..instruction.size()]);
    }

    /// Écrit une instruction qui peut échouer, avec l'emplacement à signaler.
    fn emit_at(&mut self, position: Position, instruction: Instruction) {
        self.positions.push((self.code.len() as u32, position));
        self.emit(instruction);
    }

    /// Écrit un saut. Le numéro de son arrivée sera connu à la fin.
    fn jump(&mut self, instruction: fn(u16) -> Instruction, label: Label) {
        self.jumps.push((self.code.len() + 1, label));
        self.emit(instruction(0));
    }

    fn label(&mut self) -> Label {
        self.labels.push((0, 0));
        Label(self.labels.len() - 1)
    }

    /// Pose l'étiquette à la fin du code déjà écrit.
    fn place(&mut self, label: Label) {
        self.labels[label.0] = (self.code.len() as u32, self.depth as u16);
    }

    fn block(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Let { name, value, .. } | Statement::Assign { name, value } => {
                self.expression(value);
                self.emit(Instruction::Store(self.variable(name)));
            }
            Statement::Store { name, index, value } => {
                self.emit(Instruction::Load(self.variable(name)));
                self.expression(&index.value);
                self.expression(value);
                self.emit_at(index.position, Instruction::Set);
            }
            Statement::Print { value, kind, .. } => {
                self.expression(value);
                self.emit(match kind {
                    Simple::Integer => Instruction::Print,
                    Simple::Boolean => Instruction::PrintBoolean,
                    Simple::Text => Instruction::PrintText,
                });
            }
            Statement::If {
                branches,
                otherwise,
            } => {
                let end = self.label();
                for (index, branch) in branches.iter().enumerate() {
                    let next = self.label();
                    self.expression(&branch.condition);
                    self.jump(Instruction::JumpIfZero, next);
                    self.block(&branch.body);
                    if index + 1 < branches.len() || otherwise.is_some() {
                        self.jump(Instruction::Jump, end);
                    }
                    self.place(next);
                }
                self.block(otherwise.as_deref().unwrap_or_default());
                self.place(end);
            }
            Statement::While(Guarded {
                condition, body, ..
            }) => {
                let (start, end) = (self.label(), self.label());
                self.place(start);
                self.expression(condition);
                self.jump(Instruction::JumpIfZero, end);
                let outer = mem::replace(&mut self.current_loop, (start, end));
                self.block(body);
                self.current_loop = outer;
                self.jump(Instruction::Jump, start);
                self.place(end);
            }
            Statement::Break => self.jump(Instruction::Jump, self.current_loop.1),
            Statement::Continue => self.jump(Instruction::Jump, self.current_loop.0),
            Statement::Return { value, .. } => {
                self.expression(value);
                self.emit(Instruction::Return);
            }
        }
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Constant { value, kind, .. } => self.emit(match kind {
                Simple::Integer | Simple::Boolean => Instruction::Push(*value),
                Simple::Text => Instruction::Text(*value as u16),
            }),
            Expression::Variable(name) => self.emit(Instruction::Load(self.variable(name))),
            Expression::Call {
                function,
                arguments,
                ..
            } => {
                for argument in arguments {
                    self.expression(&argument.value);
                }
                self.depth -= arguments.len();
                let number = self.numbers[usize::from(function.number)];
                self.emit(Instruction::Call(number));
            }
            Expression::Signed {
                sign,
                position,
                operand,
            } => {
                self.expression(operand);
                match sign {
                    Sign::Minus => self.emit_at(*position, Instruction::Negate),
                    Sign::Not => self.emit(Instruction::Not),
                }
            }
            Expression::Chain { first, rest } => {
                self.expression(first);
                for operation in rest {
                    self.operation(operation);
                }
            }
            Expression::Array { content, .. } => self.array(content),
            Expression::Access { base, accesses } => {
                self.expression(base);
                for access in accesses {
                    match access {
                        Access::Cell { index, .. } => {
                            self.expression(&index.value);
                            self.emit_at(index.position, Instruction::Get);
                        }
                        Access::Measure { measure, .. } => self.emit(match measure {
                            Measure::Length => Instruction::Length,
                            Measure::Bytes => Instruction::Bytes,
                            Measure::Characters => Instruction::Characters,
                        }),
                    }
                }
            }
        }
    }

    /// Un tableau prend son numéro et ses cases avant ceux que contiennent ses valeurs.
    fn array(&mut self, content: &Content) {
        let number = self.arrays.len() as u16;
        let first = self.arrays.last().copied().unwrap_or_default();
        self.arrays.push(first + content.length() as u16);
        match content {
            Content::Each(values) => {
                for (cell, value) in (first..).zip(values) {
                    self.expression(&value.value);
                    self.emit(Instruction::Cell(cell));
                }
                self.emit(Instruction::Array(number));
            }
            Content::Same { value, .. } => {
                self.expression(&value.value);
                self.emit(Instruction::Fill(number));
            }
        }
    }

    /// La partie gauche est déjà sur la pile.
    fn operation(&mut self, operation: &Operation) {
        let Operation {
            operator,
            position,
            operand,
        } = operation;
        let jump = match operator {
            Binary::Calculate(operator) => {
                self.expression(operand);
                let instruction = Instruction::Calculate(*operator);
                if operator.can_fail() {
                    self.emit_at(*position, instruction);
                } else {
                    self.emit(instruction);
                }
                return;
            }
            Binary::And => Instruction::And,
            Binary::Or => Instruction::Or,
        };
        let end = self.label();
        self.jump(jump, end);
        self.expression(operand);
        self.place(end);
    }

    /// `texts` contient tous ceux du programme, dans l'ordre de leurs octets.
    fn into_file(mut self, texts: &[String]) -> Vec<u8> {
        let destination = |label: Label| self.labels[label.0];
        let mut targets: Vec<_> = self.jumps.iter().map(|jump| destination(jump.1)).collect();
        targets.sort_unstable();
        targets.dedup();
        for &(operand, label) in &self.jumps {
            let number = targets.partition_point(|target| *target < destination(label)) as u16;
            self.code[operand..operand + 2].copy_from_slice(&number.to_le_bytes());
        }

        let text_bytes: usize = texts.iter().map(String::len).sum();
        let counts = [
            self.functions.len(),
            texts.len(),
            text_bytes,
            self.arrays.len(),
        ];
        let counts = match self.version {
            ..3 => &[],
            3 => &counts[..1],
            _ => &counts[..],
        };
        let mut file = Vec::new();
        file.extend_from_slice(&SIGNATURE);
        file.extend_from_slice(&self.version.to_le_bytes());
        file.extend_from_slice(&(targets.len() as u16).to_le_bytes());
        file.extend_from_slice(&(self.code.len() as u32).to_le_bytes());
        file.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        file.extend_from_slice(&self.code);
        for (place, Position { line, column, .. }) in self.positions {
            for value in [place, line, column] {
                file.extend_from_slice(&value.to_le_bytes());
            }
        }
        for (place, depth) in targets {
            file.extend_from_slice(&place.to_le_bytes());
            file.extend_from_slice(&depth.to_le_bytes());
        }
        for &count in counts {
            file.extend_from_slice(&(count as u16).to_le_bytes());
        }
        for Entry { place, numbers } in self.functions {
            file.extend_from_slice(&place.to_le_bytes());
            for number in numbers {
                file.extend_from_slice(&number.to_le_bytes());
            }
        }
        // Sans texte ni tableau, rien ne s'ajoute.
        let mut end = 0;
        for text in texts {
            end += text.len();
            for number in [end, text.chars().count()] {
                file.extend_from_slice(&(number as u16).to_le_bytes());
            }
        }
        for text in texts {
            file.extend_from_slice(text.as_bytes());
        }
        for end in self.arrays {
            file.extend_from_slice(&end.to_le_bytes());
        }
        if self.version == 5 {
            for origin in self.origins {
                file.extend_from_slice(&origin.to_le_bytes());
            }
        }
        let checksum = checksum(&file);
        file.extend_from_slice(&checksum.to_le_bytes());
        file
    }
}
