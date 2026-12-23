//! Contrôle complet d'un fichier `.nvc`, avant toute exécution.

use core::fmt::{self, Write};
use core::iter;

use crate::format::{
    ARRAY_BYTES, CHECKSUM_BYTES, COUNT_BYTES, FUNCTION_BYTES, HEADER_BYTES, MAX_ARRAYS,
    MAX_CODE_BYTES, MAX_CODE_BYTES_3, MAX_FUNCTIONS, MAX_POSITIONS, MAX_POSITIONS_1, MAX_TEXTS,
    MAX_TEXTS_BYTES, ORIGIN_BYTES, POSITION_BYTES, SIGNATURE, TARGET_BYTES, TEXT_BYTES, VERSION,
    checksum, read_u16, read_u32,
};
use crate::tables::{Arrays, Texts};
use crate::verifier::verify;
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
    ForbiddenJump,
    WrongTarget,
    ForbiddenCall,
    WrongFunction,
    WrongText,
    WrongArray,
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
            Fault::StackOverflow => ("B204", "trop de valeurs ou de fonctions à la fois"),
            Fault::ForbiddenVariable => (
                "B205",
                "variable d'ailleurs, lue trop tôt ou écrite hors de son tour",
            ),
            Fault::WrongEnd => ("B206", "fin de programme ou de fonction incorrecte"),
            Fault::WrongPosition => ("B207", "position absente, fausse ou en trop"),
            Fault::ForbiddenJump => (
                "B208",
                "saut vers une arrivée absente, d'ailleurs ou d'une autre hauteur",
            ),
            Fault::WrongTarget => ("B209", "arrivée fausse ou en trop"),
            Fault::ForbiddenCall => ("B210", "appel ou retour impossible ici"),
            Fault::WrongFunction => ("B211", "fonction mal décrite"),
            Fault::WrongText => ("B212", "texte absent ou mal décrit"),
            Fault::WrongArray => ("B213", "tableau ou case absents, ou mal décrits"),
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
    targets: &'b [u8],
    functions: &'b [u8],
    /// Octet du fichier où commence cette dernière table.
    functions_start: usize,
    pub(crate) texts: Texts<'b>,
    pub(crate) arrays: Arrays<'b>,
    /// Pour chaque fonction, 0 si elle est dans le fichier principal, sinon le numéro du texte
    /// qui nomme son fichier, plus un. Vide avant la version 5.
    origins: &'b [u8],
    fingerprint: u32,
}

/// Endroit du code où un saut peut mener.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub place: usize,
    /// Hauteur de la pile à cet endroit.
    pub depth: usize,
}

/// Fonction, telle que le fichier l'annonce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Function {
    pub start: usize,
    pub first_variable: usize,
    pub parameters: usize,
    /// Fonctions en cours au plus, elle comprise.
    pub calls: usize,
    /// Valeurs en attente au plus, celles des fonctions qu'elle appelle comprises.
    pub values: usize,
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
        let version = read_u16(file, 4);
        if !(1..=VERSION).contains(&version) {
            return refuse(Fault::UnknownVersion, 4);
        }
        let target_count = usize::from(read_u16(file, 6));
        if version == 1 && target_count != 0 {
            return refuse(Fault::ReservedField, 6);
        }
        let code_bytes = read_u32(file, 8) as usize;
        let max_code_bytes = if version < 4 {
            MAX_CODE_BYTES_3
        } else {
            MAX_CODE_BYTES
        };
        if code_bytes > max_code_bytes {
            return refuse(Fault::TooLarge, 8);
        }
        let position_count = read_u32(file, 12) as usize;
        let max_positions = if version == 1 {
            MAX_POSITIONS_1
        } else {
            MAX_POSITIONS
        };
        if position_count > max_positions {
            return refuse(Fault::TooLarge, 12);
        }
        // Les bornes viennent d'être contrôlées, ces sommes ne débordent pas.
        let code_end = HEADER_BYTES + code_bytes;
        let positions_end = code_end + position_count * POSITION_BYTES;
        let targets_end = positions_end + target_count * TARGET_BYTES;
        // Fonctions, textes, octets des textes, puis tableaux. Les versions 1 et 2 n'annoncent
        // rien de tout cela, la version 3 seulement les fonctions.
        const LIMITS: [usize; 4] = [MAX_FUNCTIONS, MAX_TEXTS, MAX_TEXTS_BYTES, MAX_ARRAYS];
        let announced = match version {
            1 | 2 => 0,
            3 => 1,
            _ => LIMITS.len(),
        };
        let functions_start = targets_end + announced * COUNT_BYTES;
        if file.len() < functions_start {
            return refuse(Fault::Truncated, file.len());
        }
        let mut counts = [0; LIMITS.len()];
        for rank in 0..announced {
            let offset = targets_end + rank * COUNT_BYTES;
            counts[rank] = usize::from(read_u16(file, offset));
            if counts[rank] > LIMITS[rank] {
                return refuse(Fault::TooLarge, offset);
            }
        }
        let functions_end = functions_start + counts[0] * FUNCTION_BYTES;
        let texts_end = functions_end + counts[1] * TEXT_BYTES;
        let text_bytes_end = texts_end + counts[2];
        let arrays_end = text_bytes_end + counts[3] * ARRAY_BYTES;
        let origin_count = if version < 5 { 0 } else { counts[0] };
        let origins_end = arrays_end + origin_count * ORIGIN_BYTES;
        let file_end = origins_end + CHECKSUM_BYTES;
        if file.len() < file_end {
            return refuse(Fault::Truncated, file.len());
        }
        if file.len() > file_end {
            return refuse(Fault::TrailingBytes, file_end);
        }
        let fingerprint = checksum(&file[..origins_end]);
        if read_u32(file, origins_end) != fingerprint {
            return refuse(Fault::WrongChecksum, origins_end);
        }
        let texts = Texts {
            entries: &file[functions_end..texts_end],
            bytes: &file[texts_end..text_bytes_end],
        };
        if let Some(number) = texts.first_fault() {
            return refuse(Fault::WrongText, functions_end + number * TEXT_BYTES);
        }
        if !texts.are_complete() {
            return refuse(Fault::WrongText, targets_end + 2 * COUNT_BYTES);
        }
        let arrays = Arrays {
            entries: &file[text_bytes_end..arrays_end],
        };
        if let Some(number) = arrays.first_fault() {
            return refuse(Fault::WrongArray, text_bytes_end + number * ARRAY_BYTES);
        }
        for origin in (arrays_end..origins_end).step_by(ORIGIN_BYTES) {
            if usize::from(read_u16(file, origin)) > texts.count() {
                return refuse(Fault::WrongText, origin);
            }
        }
        let program = Program {
            code: &file[HEADER_BYTES..code_end],
            positions: &file[code_end..positions_end],
            targets: &file[positions_end..targets_end],
            functions: &file[functions_start..functions_end],
            functions_start,
            texts,
            arrays,
            origins: &file[arrays_end..origins_end],
            fingerprint,
        };
        verify(&program, version)?;
        Ok(program)
    }

    /// Somme de contrôle du fichier, qui permet de reconnaître un programme.
    pub fn fingerprint(&self) -> u32 {
        self.fingerprint
    }

    /// Instructions dans l'ordre du fichier, `HALT` compris.
    pub fn instructions(self) -> impl Iterator<Item = Placed<'b>> {
        let (mut place, mut positions, mut functions) = (0, 0, 0);
        iter::from_fn(move || {
            let instruction = self.instruction(place)?;
            let mut placed = Placed {
                offset: HEADER_BYTES + place,
                instruction,
                position: None,
                target: None,
                function: None,
                file: None,
                text: None,
                cells: None,
            };
            if let Some(function) = self.function(functions).filter(|one| one.start == place) {
                placed.function = Some((functions, function.parameters));
                placed.file = self.file_of(functions);
                functions += 1;
            }
            if instruction.can_fail() {
                placed.position = self.entry(positions).map(|(_, position)| position);
                positions += 1;
            }
            if let Some(number) = instruction.target() {
                placed.target = self
                    .target(number)
                    .map(|target| HEADER_BYTES + target.place);
            }
            match instruction {
                Instruction::Text(number) => {
                    let text = self.texts.get(usize::from(number));
                    placed.text = text.and_then(|text| text.as_str());
                }
                Instruction::Array(number) | Instruction::Fill(number) => {
                    let cells = self.arrays.get(usize::from(number));
                    placed.cells = cells.map(|cells| cells.len());
                }
                _ => {}
            }
            place += instruction.size();
            Some(placed)
        })
    }

    /// Code à partir de cette place. Vide après la fin.
    pub(crate) fn code_from(&self, place: usize) -> &'b [u8] {
        self.code.get(place..).unwrap_or_default()
    }

    /// Instruction placée à cet endroit du code.
    pub(crate) fn instruction(&self, place: usize) -> Option<Instruction> {
        Instruction::decode(self.code_from(place)).ok()
    }

    /// Fonction qui porte ce numéro.
    pub(crate) fn function(&self, number: u16) -> Option<Function> {
        let start = usize::from(number) * FUNCTION_BYTES;
        let entry = self.functions.get(start..start + FUNCTION_BYTES)?;
        let field = |at| usize::from(read_u16(entry, at));
        Some(Function {
            start: read_u32(entry, 0) as usize,
            first_variable: field(4),
            parameters: field(6),
            calls: field(8),
            values: field(10),
        })
    }

    /// Fichier où est écrite cette fonction, si ce n'est pas le fichier principal.
    fn file_of(&self, number: u16) -> Option<&'b str> {
        let start = usize::from(number) * ORIGIN_BYTES;
        let origin = self.origins.get(start..start + ORIGIN_BYTES)?;
        let text = usize::from(read_u16(origin, 0)).checked_sub(1)?;
        self.texts.get(text)?.as_str()
    }

    /// Fichier où est écrit le code de cet endroit, si ce n'est pas le fichier principal. Les
    /// fonctions sont parcourues une seule fois : le programme vient d'échouer.
    pub(crate) fn file_at(&self, place: usize) -> Option<&'b str> {
        let is_before = |number: &u16| self.function(*number).is_some_and(|one| one.start <= place);
        let number = (0..).take_while(is_before).last()?;
        self.file_of(number)
    }

    /// Arrivée qui porte ce numéro.
    pub(crate) fn target(&self, number: u16) -> Option<Target> {
        let start = usize::from(number) * TARGET_BYTES;
        let entry = self.targets.get(start..start + TARGET_BYTES)?;
        Some(Target {
            place: read_u32(entry, 0) as usize,
            depth: usize::from(read_u16(entry, 4)),
        })
    }

    /// Emplacement, dans le source, du calcul placé à cet endroit du code. La table est
    /// parcourue en entier, ce qui n'arrive qu'une fois : le programme vient d'échouer.
    pub(crate) fn position(&self, place: usize) -> Option<Position> {
        (0..)
            .map_while(|index| self.entry(index))
            .find_map(|(at, position)| (at == place).then_some(position))
    }

    /// Entrée de la table des positions : place du calcul dans le code, puis
    /// emplacement de son opérateur dans le source.
    pub(crate) fn entry(&self, index: usize) -> Option<(usize, Position)> {
        let start = index * POSITION_BYTES;
        let entry = self.positions.get(start..start + POSITION_BYTES)?;
        let position = Position {
            line: read_u32(entry, 4),
            column: read_u32(entry, 8),
        };
        Some((read_u32(entry, 0) as usize, position))
    }

    pub(crate) fn wrong_position(&self, index: usize) -> Refusal {
        Refusal {
            fault: Fault::WrongPosition,
            offset: HEADER_BYTES + self.code.len() + index * POSITION_BYTES,
        }
    }

    pub(crate) fn wrong_target(&self, number: u16) -> Refusal {
        let start = HEADER_BYTES + self.code.len() + self.positions.len();
        Refusal {
            fault: Fault::WrongTarget,
            offset: start + usize::from(number) * TARGET_BYTES,
        }
    }

    pub(crate) fn wrong_function(&self, number: u16) -> Refusal {
        Refusal {
            fault: Fault::WrongFunction,
            offset: self.functions_start + usize::from(number) * FUNCTION_BYTES,
        }
    }
}

/// Instruction située dans le fichier. Son affichage est une ligne de `nova dump`, précédée
/// d'une autre là où commence une fonction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed<'b> {
    /// Octet du fichier où commence l'instruction.
    pub offset: usize,
    pub instruction: Instruction,
    /// Emplacement de l'opérateur dans le source, s'il peut échouer.
    pub position: Option<Position>,
    /// Octet du fichier où mène un saut.
    pub target: Option<usize>,
    /// Numéro et paramètres de la fonction qui commence ici.
    pub function: Option<(u16, usize)>,
    /// Fichier où elle est écrite, si c'est un module.
    pub file: Option<&'b str>,
    /// Texte désigné par l'instruction, ou nombre de cases du tableau qu'elle désigne.
    pub text: Option<&'b str>,
    pub cells: Option<usize>,
}

impl fmt::Display for Placed<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((number, parameters)) = self.function {
            write!(formatter, "fonction {number}, paramètres : {parameters}")?;
            if let Some(file) = self.file {
                write!(formatter, ", fichier : {file}")?;
            }
            formatter.write_char('\n')?;
        }
        write!(formatter, "+{}\t{}", self.offset, self.instruction.name())?;
        match (self.instruction, self.target, self.instruction.number()) {
            (Instruction::Push(value), ..) => write!(formatter, " {value}")?,
            (_, Some(offset), _) => write!(formatter, " +{offset}")?,
            (_, None, Some(number)) => write!(formatter, " {number}")?,
            _ => {}
        }
        if let Some(position) = self.position {
            write!(formatter, "\t{position}")?;
        }
        if let Some(cells) = self.cells {
            write!(formatter, "\tcases : {cells}")?;
        }
        if let Some(text) = self.text {
            // Comme dans un source : ce qui suit ne peut pas passer pour la fin du texte.
            formatter.write_str("\t\"")?;
            for c in text.chars() {
                if matches!(c, '"' | '\\') {
                    formatter.write_char('\\')?;
                }
                formatter.write_char(c)?;
            }
            formatter.write_char('"')?;
        }
        Ok(())
    }
}
