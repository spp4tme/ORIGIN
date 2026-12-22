//! Contrôle complet d'un fichier `.nvc`, avant toute exécution.

use core::fmt;

use crate::format::{
    CHECKSUM_BYTES, HEADER_BYTES, MAX_CODE_BYTES, MAX_POSITIONS, MAX_STACK, MAX_VARIABLES,
    POSITION_BYTES, SIGNATURE, VERSION, checksum,
};
use crate::{Instruction, Position};

/// Défaut qui fait refuser un fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    MissingSignature,
    UnknownVersion,
    ReservedField,
    Truncated,
    TrailingBytes,
    TooLarge,
    WrongChecksum,
    UnknownInstruction,
    IncompleteOperand,
    StackUnderflow,
    StackOverflow,
    ForbiddenVariable,
    WrongEnd,
    WrongPosition,
}

impl Fault {
    pub const fn code(self) -> &'static str {
        self.describe().0
    }

    pub const fn message(self) -> &'static str {
        self.describe().1
    }

    const fn describe(self) -> (&'static str, &'static str) {
        match self {
            Fault::MissingSignature => ("B101", "ce n'est pas un fichier .nvc"),
            Fault::UnknownVersion => ("B102", "version de format inconnue, recompilez le source"),
            Fault::ReservedField => ("B103", "champ réservé non nul"),
            Fault::Truncated => ("B104", "fichier tronqué"),
            Fault::TrailingBytes => ("B105", "octets en trop après la fin"),
            Fault::TooLarge => ("B106", "taille annoncée au-delà de la borne du format"),
            Fault::WrongChecksum => ("B107", "somme de contrôle fausse, fichier abîmé"),
            Fault::UnknownInstruction => ("B201", "instruction inconnue"),
            Fault::IncompleteOperand => ("B202", "opérande incomplet"),
            Fault::StackUnderflow => ("B203", "pile insuffisante pour cette instruction"),
            Fault::StackOverflow => ("B204", "pile trop haute"),
            Fault::ForbiddenVariable => {
                ("B205", "variable lue trop tôt ou écrite hors de son tour")
            }
            Fault::WrongEnd => ("B206", "fin de programme incorrecte"),
            Fault::WrongPosition => ("B207", "position absente, fausse ou en trop"),
        }
    }
}

/// Fichier refusé. `offset` est compté depuis le début du fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub fault: Fault,
    pub offset: usize,
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Refusal { fault, offset } = self;
        write!(
            formatter,
            "+{offset}: erreur[{}]: {}",
            fault.code(),
            fault.message()
        )
    }
}

/// Fichier accepté. [`load`](Self::load) est la seule façon d'en obtenir un : son
/// code est donc toujours cohérent.
#[derive(Clone, Copy, Debug)]
pub struct Program<'b> {
    code: &'b [u8],
    positions: &'b [u8],
    fingerprint: u32,
}

impl<'b> Program<'b> {
    /// Contrôle un fichier entier, dans l'ordre fixé par le contrat.
    pub fn load(file: &'b [u8]) -> Result<Self, Refusal> {
        let refuse = |fault, offset| Err(Refusal { fault, offset });
        let present = file.len().min(SIGNATURE.len());
        if file[..present] != SIGNATURE[..present] {
            return refuse(Fault::MissingSignature, 0);
        }
        if file.len() < HEADER_BYTES {
            return refuse(Fault::Truncated, file.len());
        }
        if [file[4], file[5]] != VERSION.to_le_bytes() {
            return refuse(Fault::UnknownVersion, 4);
        }
        if [file[6], file[7]] != [0, 0] {
            return refuse(Fault::ReservedField, 6);
        }
        let code_bytes = read_u32(file, 8) as usize;
        if code_bytes > MAX_CODE_BYTES {
            return refuse(Fault::TooLarge, 8);
        }
        let position_count = read_u32(file, 12) as usize;
        if position_count > MAX_POSITIONS {
            return refuse(Fault::TooLarge, 12);
        }
        // Les bornes viennent d'être contrôlées, ces sommes ne débordent pas.
        let code_end = HEADER_BYTES + code_bytes;
        let positions_end = code_end + position_count * POSITION_BYTES;
        let file_end = positions_end + CHECKSUM_BYTES;
        if file.len() < file_end {
            return refuse(Fault::Truncated, file.len());
        }
        if file.len() > file_end {
            return refuse(Fault::TrailingBytes, file_end);
        }
        let fingerprint = checksum(&file[..positions_end]);
        if read_u32(file, positions_end) != fingerprint {
            return refuse(Fault::WrongChecksum, positions_end);
        }
        let program = Program {
            code: &file[HEADER_BYTES..code_end],
            positions: &file[code_end..positions_end],
            fingerprint,
        };
        program.verify()?;
        Ok(program)
    }

    /// Somme de contrôle du fichier, qui permet de reconnaître un programme.
    pub fn fingerprint(&self) -> u32 {
        self.fingerprint
    }

    /// Instructions dans l'ordre d'exécution, `HALT` compris.
    pub fn instructions(&self) -> Instructions<'b> {
        Instructions {
            program: *self,
            place: 0,
            calculations: 0,
        }
    }

    /// Suit la hauteur de la pile et les variables sans rien calculer. Le code n'a
    /// pas de saut : le parcourir une fois suffit à connaître toute l'exécution.
    fn verify(&self) -> Result<(), Refusal> {
        let (mut place, mut depth, mut variables, mut calculations) = (0, 0, 0, 0);
        loop {
            let refuse = |fault| Refusal {
                fault,
                offset: HEADER_BYTES + place,
            };
            let instruction = Instruction::decode(&self.code[place..]).map_err(refuse)?;
            let next = place + instruction.size();
            let (popped, pushed) = match instruction {
                Instruction::Halt => {
                    if depth != 0 || next != self.code.len() {
                        return Err(refuse(Fault::WrongEnd));
                    }
                    return match self.entry(calculations) {
                        Some(_) => Err(self.wrong_entry(calculations)),
                        None => Ok(()),
                    };
                }
                Instruction::Push(_) | Instruction::Load(_) => (0, 1),
                Instruction::Store(_) | Instruction::Print => (1, 0),
                Instruction::Calculate(_) => (2, 1),
            };
            if depth < popped {
                return Err(refuse(Fault::StackUnderflow));
            }
            match instruction {
                Instruction::Load(number) if usize::from(number) >= variables => {
                    return Err(refuse(Fault::ForbiddenVariable));
                }
                Instruction::Store(number) => {
                    if usize::from(number) != variables || variables == MAX_VARIABLES {
                        return Err(refuse(Fault::ForbiddenVariable));
                    }
                    variables += 1;
                }
                _ => {}
            }
            depth = depth - popped + pushed;
            if depth > MAX_STACK {
                return Err(refuse(Fault::StackOverflow));
            }
            if let Instruction::Calculate(_) = instruction {
                match self.entry(calculations) {
                    None => return Err(refuse(Fault::WrongPosition)),
                    Some((target, Position { line, column })) => {
                        if target != place || line == 0 || column == 0 {
                            return Err(self.wrong_entry(calculations));
                        }
                    }
                }
                calculations += 1;
            }
            place = next;
        }
    }

    /// Entrée de la table des positions : place du calcul dans le code, puis
    /// emplacement de son opérateur dans le source.
    fn entry(&self, index: usize) -> Option<(usize, Position)> {
        let start = index * POSITION_BYTES;
        let entry = self.positions.get(start..start + POSITION_BYTES)?;
        let position = Position {
            line: read_u32(entry, 4),
            column: read_u32(entry, 8),
        };
        Some((read_u32(entry, 0) as usize, position))
    }

    fn wrong_entry(&self, index: usize) -> Refusal {
        let offset = HEADER_BYTES + self.code.len() + index * POSITION_BYTES;
        Refusal {
            fault: Fault::WrongPosition,
            offset,
        }
    }
}

/// Nombre de 4 octets placé en `at`. L'appelant a déjà contrôlé la taille.
fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Instruction située dans le fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Octet du fichier où commence l'instruction.
    pub offset: usize,
    pub instruction: Instruction,
    /// Emplacement de l'opérateur dans le source, pour un calcul.
    pub position: Option<Position>,
}

/// Parcours des instructions d'un programme, voir [`Program::instructions`].
#[derive(Clone, Debug)]
pub struct Instructions<'b> {
    program: Program<'b>,
    place: usize,
    calculations: usize,
}

impl Iterator for Instructions<'_> {
    type Item = Placed;

    fn next(&mut self) -> Option<Placed> {
        let offset = HEADER_BYTES + self.place;
        let instruction = Instruction::decode(self.program.code.get(self.place..)?).ok()?;
        self.place += instruction.size();
        let mut position = None;
        if let Instruction::Calculate(_) = instruction {
            position = self
                .program
                .entry(self.calculations)
                .map(|(_, position)| position);
            self.calculations += 1;
        }
        Some(Placed {
            offset,
            instruction,
            position,
        })
    }
}
