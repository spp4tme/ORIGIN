//! Les huit instructions, leur écriture en octets et leur lecture.

use core::fmt;

use crate::program::Fault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruction {
    Halt,
    Push(i64),
    Load(u16),
    Store(u16),
    Calculate(Operator),
    Print,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
}

impl Operator {
    pub const fn symbol(self) -> char {
        match self {
            Operator::Add => '+',
            Operator::Subtract => '-',
            Operator::Multiply => '*',
        }
    }
}

const HALT: u8 = 0x01;
const PUSH: u8 = 0x10;
const LOAD: u8 = 0x11;
const STORE: u8 = 0x12;
const ADD: u8 = 0x20;
const SUBTRACT: u8 = 0x21;
const MULTIPLY: u8 = 0x22;
const PRINT: u8 = 0x30;

/// Taille de `PUSH`, l'instruction la plus longue.
pub const MAX_INSTRUCTION_BYTES: usize = 9;

impl Instruction {
    /// Nombre d'octets occupés dans le code.
    pub const fn size(self) -> usize {
        match self {
            Instruction::Push(_) => MAX_INSTRUCTION_BYTES,
            Instruction::Load(_) | Instruction::Store(_) => 3,
            Instruction::Halt | Instruction::Calculate(_) | Instruction::Print => 1,
        }
    }

    /// Octets de l'instruction, dont seuls les [`size`](Self::size) premiers comptent.
    pub fn encode(self) -> [u8; MAX_INSTRUCTION_BYTES] {
        let mut bytes = [0; MAX_INSTRUCTION_BYTES];
        bytes[0] = match self {
            Instruction::Halt => HALT,
            Instruction::Push(_) => PUSH,
            Instruction::Load(_) => LOAD,
            Instruction::Store(_) => STORE,
            Instruction::Calculate(Operator::Add) => ADD,
            Instruction::Calculate(Operator::Subtract) => SUBTRACT,
            Instruction::Calculate(Operator::Multiply) => MULTIPLY,
            Instruction::Print => PRINT,
        };
        match self {
            Instruction::Push(value) => bytes[1..].copy_from_slice(&value.to_le_bytes()),
            Instruction::Load(number) | Instruction::Store(number) => {
                bytes[1..3].copy_from_slice(&number.to_le_bytes());
            }
            Instruction::Halt | Instruction::Calculate(_) | Instruction::Print => {}
        }
        bytes
    }
    /// Lit l'instruction placée au début de `code`.
    pub(crate) fn decode(code: &[u8]) -> Result<Instruction, Fault> {
        let (&opcode, operand) = code.split_first().ok_or(Fault::WrongEnd)?;
        Ok(match opcode {
            HALT => Instruction::Halt,
            PUSH => Instruction::Push(i64::from_le_bytes(take(operand)?)),
            LOAD => Instruction::Load(u16::from_le_bytes(take(operand)?)),
            STORE => Instruction::Store(u16::from_le_bytes(take(operand)?)),
            ADD => Instruction::Calculate(Operator::Add),
            SUBTRACT => Instruction::Calculate(Operator::Subtract),
            MULTIPLY => Instruction::Calculate(Operator::Multiply),
            PRINT => Instruction::Print,
            _ => return Err(Fault::UnknownInstruction),
        })
    }
}

fn take<const N: usize>(operand: &[u8]) -> Result<[u8; N], Fault> {
    operand
        .first_chunk()
        .copied()
        .ok_or(Fault::IncompleteOperand)
}

impl fmt::Display for Instruction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Instruction::Halt => formatter.write_str("HALT"),
            Instruction::Push(value) => write!(formatter, "PUSH {value}"),
            Instruction::Load(number) => write!(formatter, "LOAD {number}"),
            Instruction::Store(number) => write!(formatter, "STORE {number}"),
            Instruction::Calculate(Operator::Add) => formatter.write_str("ADD"),
            Instruction::Calculate(Operator::Subtract) => formatter.write_str("SUB"),
            Instruction::Calculate(Operator::Multiply) => formatter.write_str("MUL"),
            Instruction::Print => formatter.write_str("PRINT"),
        }
    }
}
