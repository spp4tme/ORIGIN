//! Fichier d'un programme sans droits, tel que le construit la cible UEFI (format PE), mais
//! pour une adresse fixe.
//!
//! Le noyau n'exécute jamais ce fichier lui-même. Il en copie les sections là où elles
//! doivent être, avec leurs droits, puis laisse le processeur les faire respecter.

use core::fmt;
use core::ops::Range;

use crate::{PAGE_BYTES, Rights};

/// Sections d'un fichier, au plus. L'exécuteur en a trois.
pub(crate) const MAX_SECTIONS: usize = 8;

/// Raison de refuser un fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defect {
    /// L'en-tête n'est pas celui d'un programme pour ce processeur.
    NotAProgram,
    /// Il est construit pour une autre adresse, ou pour d'autres pages.
    WrongAddress,
    /// Aucune section, ou trop.
    SectionCount,
    /// Section mal placée, incomplète, ou à la fois modifiable et exécutable.
    WrongSection,
    /// Sa première instruction n'est pas dans son code.
    WrongEntry,
}

impl fmt::Display for Defect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Defect::NotAProgram => "ce n'est pas un programme",
            Defect::WrongAddress => "construit pour une autre adresse",
            Defect::SectionCount => "nombre de sections imprévu",
            Defect::WrongSection => "section mal placée ou aux droits interdits",
            Defect::WrongEntry => "début hors du code",
        })
    }
}

/// Suite de pages qui ont les mêmes droits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section<'a> {
    /// Adresse de sa première page.
    pub start: u64,
    pub pages: usize,
    pub rights: Rights,
    /// Début de son contenu. La suite est faite de zéros.
    pub content: &'a [u8],
}

impl Section<'_> {
    const EMPTY: Self = Section {
        start: 0,
        pages: 0,
        rights: Rights::READ,
        content: &[],
    };

    pub(crate) fn addresses(&self) -> Range<u64> {
        self.start..self.start + self.pages as u64 * PAGE_BYTES
    }
}

/// Fichier accepté : chaque section est à sa place, sans en toucher une autre.
#[derive(Clone, Copy)]
pub struct Executable<'a> {
    /// Adresse de sa première instruction.
    pub entry: u64,
    sections: [Section<'a>; MAX_SECTIONS],
    count: usize,
}

impl<'a> Executable<'a> {
    /// Contrôle un fichier construit pour l'adresse `room.start`, dont les sections doivent
    /// tenir dans `room`.
    pub fn read(file: &'a [u8], room: Range<u64>) -> Result<Self, Defect> {
        const X86_64: u16 = 0x8664;
        const WIDE: u16 = 0x20B;
        const SECTION_BYTES: usize = 40;
        let header = Fields(file);
        let program = header.u32(0x3C).ok_or(Defect::NotAProgram)? as usize;
        let fields = Fields(file.get(program..).ok_or(Defect::NotAProgram)?);
        let signed = file.starts_with(b"MZ") && fields.0.starts_with(b"PE\0\0");
        if !signed || fields.u16(4) != Some(X86_64) || fields.u16(24) != Some(WIDE) {
            return Err(Defect::NotAProgram);
        }
        if fields.u64(48) != Some(room.start) || fields.u32(56) != Some(PAGE_BYTES as u32) {
            return Err(Defect::WrongAddress);
        }
        let count = usize::from(fields.u16(6).ok_or(Defect::NotAProgram)?);
        if !(1..=MAX_SECTIONS).contains(&count) {
            return Err(Defect::SectionCount);
        }
        let first = 24 + usize::from(fields.u16(20).ok_or(Defect::NotAProgram)?);
        let mut executable = Executable {
            entry: 0,
            sections: [Section::EMPTY; MAX_SECTIONS],
            count,
        };
        // La première page reste absente : elle répondrait à une adresse presque nulle.
        let mut free = room.start + PAGE_BYTES..room.end;
        for (number, place) in executable.sections[..count].iter_mut().enumerate() {
            let table = fields.0.get(first + number * SECTION_BYTES..);
            let section = table.and_then(|table| read_section(file, Fields(table), room.start));
            let section = section.ok_or(Defect::WrongSection)?;
            let addresses = section.addresses();
            if addresses.start < free.start || addresses.end > free.end {
                return Err(Defect::WrongSection);
            }
            free.start = addresses.end;
            *place = section;
        }
        let entry = fields.u32(40).ok_or(Defect::WrongEntry)?;
        executable.entry = room.start + u64::from(entry);
        let mut code = executable.sections().filter(|part| part.rights.execute);
        if !code.any(|part| part.addresses().contains(&executable.entry)) {
            return Err(Defect::WrongEntry);
        }
        Ok(executable)
    }

    pub fn sections(&self) -> impl Iterator<Item = &Section<'a>> {
        self.sections[..self.count].iter()
    }
}

/// Section décrite par une ligne de la table, si elle a un sens.
fn read_section<'a>(file: &'a [u8], line: Fields, base: u64) -> Option<Section<'a>> {
    const EXECUTE: u32 = 0x2000_0000;
    const READ: u32 = 0x4000_0000;
    const WRITE: u32 = 0x8000_0000;
    let (size, start) = (line.u32(8)?, u64::from(line.u32(12)?));
    let (bytes, from) = (line.u32(16)?, line.u32(20)? as usize);
    let traits = line.u32(36)?;
    let rights = Rights {
        write: traits & WRITE != 0,
        execute: traits & EXECUTE != 0,
    };
    let sound = traits & READ != 0 && rights != Rights::ALL;
    if !sound || size == 0 || start % PAGE_BYTES != 0 {
        return None;
    }
    let content = file.get(from..from + bytes as usize)?;
    Some(Section {
        start: base + start,
        pages: u64::from(size).div_ceil(PAGE_BYTES) as usize,
        rights,
        content: &content[..content.len().min(size as usize)],
    })
}

/// Nombres rangés dans des octets, le plus petit d'abord. Absents au-delà de la fin.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.0.get(at..)?.first_chunk().copied()
    }

    fn u16(&self, at: usize) -> Option<u16> {
        self.bytes(at).map(u16::from_le_bytes)
    }

    fn u32(&self, at: usize) -> Option<u32> {
        self.bytes(at).map(u32::from_le_bytes)
    }

    fn u64(&self, at: usize) -> Option<u64> {
        self.bytes(at).map(u64::from_le_bytes)
    }
}
