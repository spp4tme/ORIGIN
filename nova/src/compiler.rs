//! Traduit un programme en fichier `.nvc`, selon `docs/NVC-3.md` s'il contient une fonction,
//! sinon selon `docs/NVC-2.md`.
//!
//! La traduction n'a aucun choix à faire et ne simplifie rien : le même source
//! donne toujours les mêmes octets, et une erreur d'exécution reste à sa place.

use std::cmp::Reverse;
use std::mem;

use nova_vm::format::{SIGNATURE, VERSION, VERSION_WITHOUT_FUNCTIONS, checksum};
use nova_vm::{Instruction, Position};

use crate::ast::{Binary, Expression, Guarded, Name, Operation, Program, Sign, Statement};

/// Les bornes du langage garantissent que le fichier produit respecte celles du format.
pub fn compile(program: &Program) -> Vec<u8> {
    // Une fonction vient toujours avant celles qu'elle appelle.
    let mut order: Vec<_> = (0..program.functions.len()).collect();
    order.sort_by_key(|&index| Reverse(program.functions[index].need.calls));
    let mut compiler = Compiler {
        numbers: vec![0; order.len()],
        ..Compiler::default()
    };
    for (number, &index) in order.iter().enumerate() {
        compiler.numbers[index] = number as u16;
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
    compiler.into_file()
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
            Statement::Return { value, .. } => {
                self.expression(value);
                self.emit(Instruction::Return);
            }
        }
    }

    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Constant { value, .. } => self.emit(Instruction::Push(*value)),
            Expression::Variable(name) => self.emit(Instruction::Load(self.variable(name))),
            Expression::Call {
                function,
                arguments,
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

        let version = if self.functions.is_empty() {
            VERSION_WITHOUT_FUNCTIONS
        } else {
            VERSION
        };
        let mut file = Vec::new();
        file.extend_from_slice(&SIGNATURE);
        file.extend_from_slice(&version.to_le_bytes());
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
        if version == VERSION {
            file.extend_from_slice(&(self.functions.len() as u16).to_le_bytes());
        }
        for Entry { place, numbers } in self.functions {
            file.extend_from_slice(&place.to_le_bytes());
            for number in numbers {
                file.extend_from_slice(&number.to_le_bytes());
            }
        }
        let checksum = checksum(&file);
        file.extend_from_slice(&checksum.to_le_bytes());
        file
    }
}
