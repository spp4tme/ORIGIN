//! Traduit un programme en fichier `.nvc`, selon `docs/NVC-2.md`.
//!
//! La traduction n'a aucun choix à faire et ne simplifie rien : le même source
//! donne toujours les mêmes octets, et une erreur d'exécution reste à sa place.

use std::mem;

use nova_vm::format::{SIGNATURE, VERSION, checksum};
use nova_vm::{Instruction, Position};

use crate::ast::{Binary, Expression, Guarded, Operation, Program, Sign, Statement};

/// Les bornes du langage garantissent que le fichier produit respecte celles du format.
pub fn compile(program: &Program) -> Vec<u8> {
    let mut compiler = Compiler::default();
    compiler.block(&program.statements);
    compiler.emit(Instruction::Halt);
    compiler.into_file()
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
}

impl Compiler {
    fn emit(&mut self, instruction: Instruction) {
        let (popped, pushed) = instruction.effect();
        self.depth = self.depth - popped + pushed;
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
                self.emit(Instruction::Store(name.number));
            }
            Statement::Print { value, is_boolean } => {
                self.expression(value);
                self.emit(if *is_boolean {
                    Instruction::PrintBoolean
                } else {
                    Instruction::Print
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
        }
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Integer(value) => self.emit(Instruction::Push(*value)),
            Expression::Boolean(value) => self.emit(Instruction::Push(i64::from(*value))),
            Expression::Variable(name) => self.emit(Instruction::Load(name.number)),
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

    fn into_file(mut self) -> Vec<u8> {
        let destination = |label: Label| self.labels[label.0];
        let mut targets: Vec<_> = self.jumps.iter().map(|jump| destination(jump.1)).collect();
        targets.sort_unstable();
        targets.dedup();
        for &(operand, label) in &self.jumps {
            let number = targets.partition_point(|target| *target < destination(label)) as u16;
            self.code[operand..operand + 2].copy_from_slice(&number.to_le_bytes());
        }

        let mut file = Vec::new();
        file.extend_from_slice(&SIGNATURE);
        file.extend_from_slice(&VERSION.to_le_bytes());
        file.extend_from_slice(&(targets.len() as u16).to_le_bytes());
        file.extend_from_slice(&(self.code.len() as u32).to_le_bytes());
        file.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        file.extend_from_slice(&self.code);
        for (place, Position { line, column }) in self.positions {
            for value in [place, line, column] {
                file.extend_from_slice(&value.to_le_bytes());
            }
        }
        for (place, depth) in targets {
            file.extend_from_slice(&place.to_le_bytes());
            file.extend_from_slice(&depth.to_le_bytes());
        }
        let checksum = checksum(&file);
        file.extend_from_slice(&checksum.to_le_bytes());
        file
    }
}
