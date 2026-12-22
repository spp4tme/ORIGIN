//! Les huit instructions et leur écriture en octets.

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
}
