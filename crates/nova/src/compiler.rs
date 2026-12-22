//! Traduit un programme en fichier `.nvc`, selon `docs/NVC-1.md`.
//!
//! La traduction n'a aucun choix à faire et ne simplifie rien : le même source
//! donne toujours les mêmes octets, et un débordement reste à sa place.

use std::collections::HashMap;

use nova_vm::format::{SIGNATURE, VERSION, checksum};
use nova_vm::{Instruction, Position};

use crate::ast::{Expression, Program, Statement};
use crate::diagnostic::Diagnostic;
use crate::names::unknown_name;

/// Traduit un programme issu de [`analyze`](crate::analyze), dont les bornes
/// garantissent que le fichier produit respecte celles du format.
pub fn compile(program: &Program) -> Result<Vec<u8>, Diagnostic> {
    let mut compiler = Compiler::default();
    for statement in &program.statements {
        match statement {
            Statement::Let { name, value, .. } => {
                compiler.expression(value)?;
                let number = compiler.variables.len() as u16;
                compiler.emit(Instruction::Store(number));
                compiler.variables.insert(name, number);
            }
            Statement::Print { value } => {
                compiler.expression(value)?;
                compiler.emit(Instruction::Print);
            }
        }
    }
    compiler.emit(Instruction::Halt);
    Ok(compiler.into_file())
}

#[derive(Default)]
struct Compiler<'p> {
    code: Vec<u8>,
    /// Place de chaque calcul dans le code, et de son opérateur dans le source.
    positions: Vec<(u32, Position)>,
    variables: HashMap<&'p str, u16>,
}

impl<'p> Compiler<'p> {
    fn emit(&mut self, instruction: Instruction) {
        self.code
            .extend_from_slice(&instruction.encode()[..instruction.size()]);
    }

    fn expression(&mut self, expression: &'p Expression) -> Result<(), Diagnostic> {
        match expression {
            Expression::Integer(value) => self.emit(Instruction::Push(*value)),
            Expression::Variable { name, position } => {
                let number = self.variables.get(name.as_str()).copied();
                let number = number.ok_or_else(|| unknown_name(name, *position))?;
                self.emit(Instruction::Load(number));
            }
            Expression::Chain { first, rest } => {
                self.expression(first)?;
                for operation in rest {
                    self.expression(&operation.operand)?;
                    self.positions
                        .push((self.code.len() as u32, operation.position));
                    self.emit(Instruction::Calculate(operation.operator));
                }
            }
        }
        Ok(())
    }

    fn into_file(self) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend_from_slice(&SIGNATURE);
        file.extend_from_slice(&VERSION.to_le_bytes());
        file.extend_from_slice(&[0; 2]);
        file.extend_from_slice(&(self.code.len() as u32).to_le_bytes());
        file.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        file.extend_from_slice(&self.code);
        for (place, Position { line, column }) in self.positions {
            for value in [place, line, column] {
                file.extend_from_slice(&value.to_le_bytes());
            }
        }
        let checksum = checksum(&file);
        file.extend_from_slice(&checksum.to_le_bytes());
        file
    }
}
