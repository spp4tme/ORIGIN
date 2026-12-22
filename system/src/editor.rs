//! Ligne de commande : ce que l'utilisateur tape, corrige et retrouve.

use crate::keyboard::Key;

/// Signes d'une ligne, au plus.
const CAPACITY: usize = 100;
/// Lignes retrouvées avec les flèches.
const REMEMBERED: usize = 16;

#[derive(Clone, Copy)]
struct Line {
    signs: [char; CAPACITY],
    length: usize,
}

impl Line {
    const EMPTY: Line = Line {
        signs: ['\0'; CAPACITY],
        length: 0,
    };

    fn text(&self) -> &[char] {
        &self.signs[..self.length]
    }

    fn insert(&mut self, place: usize, sign: char) {
        self.signs.copy_within(place..self.length, place + 1);
        self.signs[place] = sign;
        self.length += 1;
    }

    fn remove(&mut self, place: usize) {
        self.signs.copy_within(place + 1..self.length, place);
        self.length -= 1;
    }
}

/// Ce qu'une touche a changé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Nothing,
    /// Un signe de plus à la fin de la ligne.
    Added(char),
    /// La ligne ou la place du curseur.
    Changed,
    /// Ligne validée, à lire avec `entered`. La suivante est vide.
    Entered,
    /// Ligne abandonnée, sans être retenue.
    Abandoned,
    /// Demande de vider l'écran. La ligne ne change pas.
    ScreenCleared,
}

pub struct Editor {
    /// Longueur admise ici.
    limit: usize,
    line: Line,
    cursor: usize,
    entered: Line,
    /// Lignes validées, de la plus ancienne à la plus récente.
    past: [Line; REMEMBERED],
    count: usize,
    /// Ligne du passé affichée : 1 pour la plus récente, 0 pour celle en cours.
    back: usize,
    /// Ligne en cours, mise de côté pendant qu'une ancienne s'affiche.
    draft: Line,
}

impl Editor {
    /// Ligne vide, qui n'aura jamais plus de `limit` signes.
    pub fn new(limit: usize) -> Self {
        Editor {
            limit: limit.min(CAPACITY),
            line: Line::EMPTY,
            cursor: 0,
            entered: Line::EMPTY,
            past: [Line::EMPTY; REMEMBERED],
            count: 0,
            back: 0,
            draft: Line::EMPTY,
        }
    }

    /// Ligne en cours.
    pub fn text(&self) -> &[char] {
        self.line.text()
    }

    /// Signes placés avant le curseur.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Dernière ligne validée.
    pub fn entered(&self) -> &[char] {
        self.entered.text()
    }

    pub fn press(&mut self, key: Key) -> Edit {
        let length = self.line.length;
        match key {
            Key::Sign(sign) if length < self.limit => {
                self.line.insert(self.cursor, sign);
                self.cursor += 1;
                if self.cursor > length {
                    return Edit::Added(sign);
                }
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.line.remove(self.cursor);
            }
            Key::Delete if self.cursor < length => self.line.remove(self.cursor),
            Key::Left if self.cursor > 0 => self.cursor -= 1,
            Key::Right if self.cursor < length => self.cursor += 1,
            Key::Home if self.cursor > 0 => self.cursor = 0,
            Key::End if self.cursor < length => self.cursor = length,
            Key::Up if self.back < self.count => self.recall(self.back + 1),
            Key::Down if self.back > 0 => self.recall(self.back - 1),
            Key::Escape if length > 0 => self.start(),
            Key::Enter => {
                self.entered = self.line;
                self.remember();
                self.start();
                return Edit::Entered;
            }
            Key::Control('c') => {
                self.start();
                return Edit::Abandoned;
            }
            Key::Control('l') => return Edit::ScreenCleared,
            _ => return Edit::Nothing,
        }
        Edit::Changed
    }

    fn start(&mut self) {
        self.line = Line::EMPTY;
        self.cursor = 0;
        self.back = 0;
    }

    /// Montre une ligne du passé, ou celle en cours si `back` vaut zéro.
    fn recall(&mut self, back: usize) {
        if self.back == 0 {
            self.draft = self.line;
        }
        self.back = back;
        self.line = match back {
            0 => self.draft,
            _ => self.past[self.count - back],
        };
        self.cursor = self.line.length;
    }

    /// Retient la ligne en cours, sauf si elle est vide ou répète la précédente.
    fn remember(&mut self) {
        let text = self.line.text();
        let repeated = self.past[..self.count]
            .last()
            .is_some_and(|line| line.text() == text);
        if text.is_empty() || repeated {
            return;
        }
        if self.count == REMEMBERED {
            self.past.copy_within(1.., 0);
            self.count -= 1;
        }
        self.past[self.count] = self.line;
        self.count += 1;
    }
}
