//! Textes et tableaux d'un fichier. Leurs tables sont contrôlées une fois, avant l'exécution.
//! Un numéro venu du programme y est ensuite cherché sans rien supposer de sa valeur.

use core::ops::Range;
use core::str;

use crate::format::{ARRAY_BYTES, MAX_TEXT_BYTES, MAX_VARIABLES, TEXT_BYTES, read_u16};

/// Étapes que demande l'affichage d'un texte : une par tranche de 16 octets commencée, une au
/// moins.
pub const fn print_steps(bytes: usize) -> u64 {
    1 + (bytes.saturating_sub(1) / 16) as u64
}

/// Vrai si le caractère peut faire afficher autre chose que ce qui est écrit : caractère
/// de commande, tabulation exceptée, séparateur de ligne ou marque de direction.
pub fn is_misleading(c: char) -> bool {
    (c.is_control() && c != '\t') || matches!(c, '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Vrai si un texte NOVA peut contenir ce caractère. Un texte reste ainsi sur une seule ligne
/// et ne contient aucun ordre pour un terminal.
pub fn is_allowed_in_text(c: char) -> bool {
    c != '\t' && !is_misleading(c)
}

/// Textes d'un programme, dans l'ordre de leurs octets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Texts<'b> {
    /// Une entrée par texte : sa fin parmi tous les octets, puis son nombre de caractères.
    pub entries: &'b [u8],
    pub bytes: &'b [u8],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Text<'b> {
    pub bytes: &'b [u8],
    pub characters: usize,
}

impl<'b> Text<'b> {
    pub fn as_str(self) -> Option<&'b str> {
        str::from_utf8(self.bytes).ok()
    }

    /// Le texte, si tout ce qu'en dit le contrat est vrai.
    fn checked(self) -> Option<&'b str> {
        let text = self.as_str()?;
        let is_right = text.len() <= MAX_TEXT_BYTES
            && text.chars().all(is_allowed_in_text)
            && text.chars().count() == self.characters;
        is_right.then_some(text)
    }
}

impl<'b> Texts<'b> {
    pub fn count(&self) -> usize {
        self.entries.len() / TEXT_BYTES
    }

    /// Texte désigné par ce numéro.
    pub fn get(&self, number: usize) -> Option<Text<'b>> {
        let entry = |number| self.entries.chunks_exact(TEXT_BYTES).nth(number);
        let start = match number.checked_sub(1) {
            Some(previous) => usize::from(read_u16(entry(previous)?, 0)),
            None => 0,
        };
        let entry = entry(number)?;
        Some(Text {
            bytes: self.bytes.get(start..usize::from(read_u16(entry, 0)))?,
            characters: usize::from(read_u16(entry, 2)),
        })
    }

    /// Texte désigné par une valeur du programme.
    pub fn find(&self, value: i64) -> Option<Text<'b>> {
        self.get(usize::try_from(value).ok()?)
    }

    /// Numéro du premier texte mal décrit. Ils se suivent strictement : aucun n'est écrit deux
    /// fois, et deux textes sont égaux si leurs numéros le sont.
    pub fn first_fault(&self) -> Option<usize> {
        let mut previous = None;
        (0..self.count()).find(|&number| {
            let text = self.get(number).and_then(Text::checked);
            let follows = previous < text;
            previous = text;
            !follows
        })
    }

    /// Vrai si le dernier texte finit avec les octets.
    pub fn are_complete(&self) -> bool {
        let last = self.entries.chunks_exact(TEXT_BYTES).last();
        last.map_or(0, |entry| usize::from(read_u16(entry, 0))) == self.bytes.len()
    }
}

/// Tableaux d'un programme. Chaque entrée est la fin de l'un d'eux, comptée en cases depuis le
/// début du premier.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Arrays<'b> {
    pub entries: &'b [u8],
}

impl Arrays<'_> {
    pub fn count(&self) -> usize {
        self.entries.len() / ARRAY_BYTES
    }

    /// Nombre de cases de tous les tableaux.
    pub fn cells(&self) -> usize {
        self.count().checked_sub(1).map_or(0, |last| self.end(last))
    }

    fn end(&self, number: usize) -> usize {
        let entry = self.entries.chunks_exact(ARRAY_BYTES).nth(number);
        entry.map_or(0, |entry| usize::from(read_u16(entry, 0)))
    }

    /// Cases du tableau désigné par ce numéro.
    pub fn get(&self, number: usize) -> Option<Range<usize>> {
        let start = number.checked_sub(1).map_or(0, |last| self.end(last));
        (number < self.count()).then(|| start..self.end(number))
    }

    /// Cases du tableau désigné par une valeur du programme.
    pub fn find(&self, value: i64) -> Option<Range<usize>> {
        self.get(usize::try_from(value).ok()?)
    }

    /// Numéro du premier tableau mal décrit.
    pub fn first_fault(&self) -> Option<usize> {
        let is_wrong = |cells: Range<usize>| cells.start > cells.end || cells.end > MAX_VARIABLES;
        (0..self.count()).find(|&number| self.get(number).is_none_or(is_wrong))
    }
}
