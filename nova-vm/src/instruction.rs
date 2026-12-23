//! Les instructions, leur écriture en octets et leur lecture.

use crate::Failure;
use crate::program::Fault;

/// Un numéro désigne une variable pour `Load` et `Store`, une arrivée pour les sauts, une
/// fonction pour `Call`. Un texte et un tableau sont représentés dans la pile par leur numéro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruction {
    Halt,
    Push(i64),
    Load(u16),
    Store(u16),
    Calculate(Operator),
    Negate,
    Not,
    Print,
    PrintBoolean,
    Jump(u16),
    /// Retire le sommet de la pile, saute s'il vaut 0.
    JumpIfZero(u16),
    /// Saute en gardant le sommet s'il vaut 0, le retire sinon.
    And(u16),
    /// Saute en gardant le sommet s'il ne vaut pas 0, le retire sinon.
    Or(u16),
    /// Range les arguments dans les paramètres de la fonction, puis continue à son début.
    Call(u16),
    /// Continue après l'appel. Le résultat reste au sommet de la pile.
    Return,
    Text(u16),
    Array(u16),
    /// Range le sommet de la pile dans une case, comptée tous tableaux confondus.
    Cell(u16),
    /// Range le sommet de la pile dans toutes les cases d'un tableau, puis empile son numéro.
    Fill(u16),
    PrintText,
    /// Lit une case : l'indice est au sommet, le tableau en dessous.
    Get,
    /// Change une case : la valeur est au sommet, puis l'indice, puis le tableau.
    Set,
    /// Nombre de cases d'un tableau.
    Length,
    /// Nombre d'octets, puis de caractères, d'un texte.
    Bytes,
    Characters,
}

/// Calcul à deux opérandes. Une comparaison donne 1 si elle est vraie, sinon 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Operator {
    /// Écriture dans un source NOVA.
    pub const fn symbol(self) -> &'static str {
        match self {
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Divide => "/",
            Operator::Remainder => "%",
            Operator::Equal => "==",
            Operator::NotEqual => "!=",
            Operator::Less => "<",
            Operator::LessOrEqual => "<=",
            Operator::Greater => ">",
            Operator::GreaterOrEqual => ">=",
        }
    }

    /// Le calcul lui-même, commun à l'interpréteur et à la machine virtuelle.
    pub fn apply(self, left: i64, right: i64) -> Result<i64, Failure> {
        let result = match self {
            Operator::Divide | Operator::Remainder if right == 0 => {
                return Err(Failure::DivisionByZero {
                    left,
                    operator: self,
                });
            }
            Operator::Add => left.checked_add(right),
            Operator::Subtract => left.checked_sub(right),
            Operator::Multiply => left.checked_mul(right),
            Operator::Divide => left.checked_div(right),
            // Le plus petit entier divisé par -1 déborde, mais son reste vaut bien 0.
            Operator::Remainder => Some(left.wrapping_rem(right)),
            Operator::Equal => Some(i64::from(left == right)),
            Operator::NotEqual => Some(i64::from(left != right)),
            Operator::Less => Some(i64::from(left < right)),
            Operator::LessOrEqual => Some(i64::from(left <= right)),
            Operator::Greater => Some(i64::from(left > right)),
            Operator::GreaterOrEqual => Some(i64::from(left >= right)),
        };
        result.ok_or(Failure::Overflow {
            left,
            operator: self,
            right,
        })
    }

    /// Vrai si certains opérandes n'ont pas de résultat.
    pub const fn can_fail(self) -> bool {
        matches!(
            self,
            Operator::Add
                | Operator::Subtract
                | Operator::Multiply
                | Operator::Divide
                | Operator::Remainder
        )
    }
}

/// Opposé d'un entier.
pub fn negate(value: i64) -> Result<i64, Failure> {
    value.checked_neg().ok_or(Failure::NegationOverflow)
}

/// Premier octet de chaque instruction.
mod opcode {
    pub const HALT: u8 = 0x01;
    pub const PUSH: u8 = 0x10;
    pub const LOAD: u8 = 0x11;
    pub const STORE: u8 = 0x12;
    pub const ADD: u8 = 0x20;
    pub const SUBTRACT: u8 = 0x21;
    pub const MULTIPLY: u8 = 0x22;
    pub const DIVIDE: u8 = 0x23;
    pub const REMAINDER: u8 = 0x24;
    pub const NEGATE: u8 = 0x25;
    pub const EQUAL: u8 = 0x28;
    pub const NOT_EQUAL: u8 = 0x29;
    pub const LESS: u8 = 0x2A;
    pub const LESS_OR_EQUAL: u8 = 0x2B;
    pub const GREATER: u8 = 0x2C;
    pub const GREATER_OR_EQUAL: u8 = 0x2D;
    pub const NOT: u8 = 0x2E;
    pub const PRINT: u8 = 0x30;
    pub const PRINT_BOOLEAN: u8 = 0x31;
    pub const JUMP: u8 = 0x40;
    pub const JUMP_IF_ZERO: u8 = 0x41;
    pub const AND: u8 = 0x42;
    pub const OR: u8 = 0x43;
    pub const CALL: u8 = 0x50;
    pub const RETURN: u8 = 0x51;
    pub const TEXT: u8 = 0x13;
    pub const ARRAY: u8 = 0x14;
    pub const CELL: u8 = 0x15;
    pub const FILL: u8 = 0x16;
    pub const PRINT_TEXT: u8 = 0x32;
    pub const GET: u8 = 0x60;
    pub const SET: u8 = 0x61;
    pub const LENGTH: u8 = 0x62;
    pub const BYTES: u8 = 0x63;
    pub const CHARACTERS: u8 = 0x64;
}

/// Taille de `PUSH`, l'instruction la plus longue.
pub const MAX_INSTRUCTION_BYTES: usize = 9;

impl Instruction {
    /// Nombre d'octets occupés dans le code.
    pub const fn size(self) -> usize {
        match self {
            Instruction::Push(_) => MAX_INSTRUCTION_BYTES,
            _ if self.number().is_some() => 3,
            _ => 1,
        }
    }

    /// Nombre de valeurs retirées de la pile, puis ajoutées, quand elle ne saute pas. Un appel
    /// retire aussi ses arguments, dont le nombre est dans la table des fonctions. Un retour
    /// retire une valeur de la fonction et la laisse à l'appelant.
    pub const fn effect(self) -> (usize, usize) {
        match self {
            Instruction::Halt | Instruction::Jump(_) => (0, 0),
            Instruction::Push(_)
            | Instruction::Load(_)
            | Instruction::Call(_)
            | Instruction::Text(_)
            | Instruction::Array(_) => (0, 1),
            Instruction::Calculate(_) | Instruction::Get => (2, 1),
            Instruction::Set => (3, 0),
            Instruction::Negate
            | Instruction::Not
            | Instruction::Fill(_)
            | Instruction::Length
            | Instruction::Bytes
            | Instruction::Characters => (1, 1),
            Instruction::Store(_)
            | Instruction::Cell(_)
            | Instruction::Print
            | Instruction::PrintBoolean
            | Instruction::PrintText
            | Instruction::JumpIfZero(_)
            | Instruction::And(_)
            | Instruction::Or(_)
            | Instruction::Return => (1, 0),
        }
    }

    /// Octets de l'instruction, dont seuls les [`size`](Self::size) premiers comptent.
    pub fn encode(self) -> [u8; MAX_INSTRUCTION_BYTES] {
        let mut bytes = [0; MAX_INSTRUCTION_BYTES];
        bytes[0] = self.describe().0;
        if let Instruction::Push(value) = self {
            bytes[1..].copy_from_slice(&value.to_le_bytes());
        } else if let Some(number) = self.number() {
            bytes[1..3].copy_from_slice(&number.to_le_bytes());
        }
        bytes
    }

    /// Lit l'instruction placée au début de `code`.
    pub(crate) fn decode(code: &[u8]) -> Result<Instruction, Fault> {
        let (&opcode, operand) = code.split_first().ok_or(Fault::WrongEnd)?;
        let number = || take(operand).map(u16::from_le_bytes);
        Ok(match opcode {
            opcode::HALT => Instruction::Halt,
            opcode::PUSH => Instruction::Push(i64::from_le_bytes(take(operand)?)),
            opcode::LOAD => Instruction::Load(number()?),
            opcode::STORE => Instruction::Store(number()?),
            opcode::ADD => Instruction::Calculate(Operator::Add),
            opcode::SUBTRACT => Instruction::Calculate(Operator::Subtract),
            opcode::MULTIPLY => Instruction::Calculate(Operator::Multiply),
            opcode::DIVIDE => Instruction::Calculate(Operator::Divide),
            opcode::REMAINDER => Instruction::Calculate(Operator::Remainder),
            opcode::NEGATE => Instruction::Negate,
            opcode::EQUAL => Instruction::Calculate(Operator::Equal),
            opcode::NOT_EQUAL => Instruction::Calculate(Operator::NotEqual),
            opcode::LESS => Instruction::Calculate(Operator::Less),
            opcode::LESS_OR_EQUAL => Instruction::Calculate(Operator::LessOrEqual),
            opcode::GREATER => Instruction::Calculate(Operator::Greater),
            opcode::GREATER_OR_EQUAL => Instruction::Calculate(Operator::GreaterOrEqual),
            opcode::NOT => Instruction::Not,
            opcode::PRINT => Instruction::Print,
            opcode::PRINT_BOOLEAN => Instruction::PrintBoolean,
            opcode::JUMP => Instruction::Jump(number()?),
            opcode::JUMP_IF_ZERO => Instruction::JumpIfZero(number()?),
            opcode::AND => Instruction::And(number()?),
            opcode::OR => Instruction::Or(number()?),
            opcode::CALL => Instruction::Call(number()?),
            opcode::RETURN => Instruction::Return,
            opcode::TEXT => Instruction::Text(number()?),
            opcode::ARRAY => Instruction::Array(number()?),
            opcode::CELL => Instruction::Cell(number()?),
            opcode::FILL => Instruction::Fill(number()?),
            opcode::PRINT_TEXT => Instruction::PrintText,
            opcode::GET => Instruction::Get,
            opcode::SET => Instruction::Set,
            opcode::LENGTH => Instruction::Length,
            opcode::BYTES => Instruction::Bytes,
            opcode::CHARACTERS => Instruction::Characters,
            _ => return Err(Fault::UnknownInstruction),
        })
    }

    /// Premier octet et nom dans `nova dump`.
    const fn describe(self) -> (u8, &'static str) {
        match self {
            Instruction::Halt => (opcode::HALT, "HALT"),
            Instruction::Push(_) => (opcode::PUSH, "PUSH"),
            Instruction::Load(_) => (opcode::LOAD, "LOAD"),
            Instruction::Store(_) => (opcode::STORE, "STORE"),
            Instruction::Calculate(Operator::Add) => (opcode::ADD, "ADD"),
            Instruction::Calculate(Operator::Subtract) => (opcode::SUBTRACT, "SUB"),
            Instruction::Calculate(Operator::Multiply) => (opcode::MULTIPLY, "MUL"),
            Instruction::Calculate(Operator::Divide) => (opcode::DIVIDE, "DIV"),
            Instruction::Calculate(Operator::Remainder) => (opcode::REMAINDER, "REM"),
            Instruction::Negate => (opcode::NEGATE, "NEG"),
            Instruction::Calculate(Operator::Equal) => (opcode::EQUAL, "EQ"),
            Instruction::Calculate(Operator::NotEqual) => (opcode::NOT_EQUAL, "NE"),
            Instruction::Calculate(Operator::Less) => (opcode::LESS, "LT"),
            Instruction::Calculate(Operator::LessOrEqual) => (opcode::LESS_OR_EQUAL, "LE"),
            Instruction::Calculate(Operator::Greater) => (opcode::GREATER, "GT"),
            Instruction::Calculate(Operator::GreaterOrEqual) => (opcode::GREATER_OR_EQUAL, "GE"),
            Instruction::Not => (opcode::NOT, "NOT"),
            Instruction::Print => (opcode::PRINT, "PRINT"),
            Instruction::PrintBoolean => (opcode::PRINT_BOOLEAN, "PRINTB"),
            Instruction::Jump(_) => (opcode::JUMP, "JUMP"),
            Instruction::JumpIfZero(_) => (opcode::JUMP_IF_ZERO, "JUMPZ"),
            Instruction::And(_) => (opcode::AND, "AND"),
            Instruction::Or(_) => (opcode::OR, "OR"),
            Instruction::Call(_) => (opcode::CALL, "CALL"),
            Instruction::Return => (opcode::RETURN, "RETURN"),
            Instruction::Text(_) => (opcode::TEXT, "TEXT"),
            Instruction::Array(_) => (opcode::ARRAY, "ARRAY"),
            Instruction::Cell(_) => (opcode::CELL, "CELL"),
            Instruction::Fill(_) => (opcode::FILL, "FILL"),
            Instruction::PrintText => (opcode::PRINT_TEXT, "PRINTT"),
            Instruction::Get => (opcode::GET, "GET"),
            Instruction::Set => (opcode::SET, "SET"),
            Instruction::Length => (opcode::LENGTH, "LENGTH"),
            Instruction::Bytes => (opcode::BYTES, "BYTES"),
            Instruction::Characters => (opcode::CHARACTERS, "CHARS"),
        }
    }

    /// Version du format où elle apparaît.
    pub const fn version(self) -> u16 {
        first_version(self.describe().0)
    }

    pub(crate) const fn name(self) -> &'static str {
        self.describe().1
    }

    /// Le numéro qui la suit dans le code.
    pub(crate) const fn number(self) -> Option<u16> {
        match self {
            Instruction::Load(number)
            | Instruction::Store(number)
            | Instruction::Call(number)
            | Instruction::Text(number)
            | Instruction::Array(number)
            | Instruction::Cell(number)
            | Instruction::Fill(number) => Some(number),
            _ => self.target(),
        }
    }

    /// Numéro d'arrivée d'un saut.
    pub(crate) const fn target(self) -> Option<u16> {
        match self {
            Instruction::Jump(number)
            | Instruction::JumpIfZero(number)
            | Instruction::And(number)
            | Instruction::Or(number) => Some(number),
            _ => None,
        }
    }

    /// Vrai si l'instruction peut échouer. Le fichier donne alors sa position.
    pub(crate) const fn can_fail(self) -> bool {
        match self {
            Instruction::Calculate(operator) => operator.can_fail(),
            Instruction::Negate | Instruction::Get | Instruction::Set => true,
            _ => false,
        }
    }
}

/// Version du format où apparaît ce premier octet. Celui qui n'existe dans aucune est refusé
/// par [`Instruction::decode`].
pub(crate) const fn first_version(opcode: u8) -> u16 {
    match opcode {
        opcode::HALT
        | opcode::PUSH
        | opcode::LOAD
        | opcode::STORE
        | opcode::ADD
        | opcode::SUBTRACT
        | opcode::MULTIPLY
        | opcode::PRINT => 1,
        opcode::CALL | opcode::RETURN => 3,
        opcode::TEXT
        | opcode::ARRAY
        | opcode::CELL
        | opcode::FILL
        | opcode::PRINT_TEXT
        | opcode::GET
        | opcode::SET
        | opcode::LENGTH
        | opcode::BYTES
        | opcode::CHARACTERS => 4,
        _ => 2,
    }
}

fn take<const N: usize>(operand: &[u8]) -> Result<[u8; N], Fault> {
    operand
        .first_chunk()
        .copied()
        .ok_or(Fault::IncompleteOperand)
}
