//! Textes d'un programme natif. Joint tel quel, comme `support.rs`.

use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt::Write as _;
use std::ops::{Deref, Range};
use std::rc::Rc;

use super::counts::{self, Count};
use super::runtime::{self as rt, Key, MAX_TEXT, Shown, hash_bytes};
use super::support::{or_stop, stop};

/// Texte qui ne change jamais, sauf quand une seule variable le tient.
#[derive(Debug)]
pub enum Text<'t> {
    /// Écrit dans le source.
    Static(&'static str),
    /// Partie d'une ligne prêtée par la boucle qui la lit, jusqu'à la ligne suivante.
    Lent(&'t str),
    /// Partie d'un texte partagé, d'un octet à un autre.
    Shared(Rc<String>, u32, u32),
    Owned(String),
}

/// Ce qui se lit comme un texte : une valeur du programme, ou un texte écrit dans le source.
pub trait Written {
    fn bytes(&self) -> &[u8];
    fn text(&self) -> &str;
}

impl Written for str {
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    #[inline(always)]
    fn text(&self) -> &str {
        self
    }
}

impl Written for String {
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    #[inline(always)]
    fn text(&self) -> &str {
        self
    }
}

impl Written for Text<'_> {
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    #[inline(always)]
    fn text(&self) -> &str {
        self.as_str()
    }
}

/// Octets d'un texte, pour le comparer : leur ordre est aussi celui des caractères.
#[inline(always)]
pub fn bytes(text: &(impl Written + ?Sized)) -> &[u8] {
    text.bytes()
}

impl<'t> Text<'t> {
    pub fn new(text: &str) -> Text<'static> {
        Text::Owned(text.to_string()).into_shared()
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        match self {
            Text::Static(text) => text,
            Text::Lent(text) => text,
            Text::Shared(whole, start, end) => &whole[*start as usize..*end as usize],
            Text::Owned(text) => text,
        }
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Text::Static(text) => text.as_bytes(),
            Text::Lent(text) => text.as_bytes(),
            Text::Shared(whole, start, end) => &whole.as_bytes()[*start as usize..*end as usize],
            Text::Owned(text) => text.as_bytes(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Text::Static(text) => text.len(),
            Text::Lent(text) => text.len(),
            Text::Shared(_, start, end) => (end - start) as usize,
            Text::Owned(text) => text.len(),
        }
    }

    /// Le même texte, dont les copies ne coûtent plus rien.
    pub fn into_shared(self) -> Text<'t> {
        match self {
            Text::Owned(text) => {
                let length = text.len() as u32;
                Text::Shared(Rc::new(text), 0, length)
            }
            other => other,
        }
    }

    /// Partie de ce texte, entre deux débuts de caractères.
    #[inline]
    fn part(&self, part: Range<usize>) -> Text<'t> {
        match self {
            Text::Static(text) => Text::Static(&text[part]),
            Text::Lent(text) => Text::Lent(&text[part]),
            Text::Shared(whole, start, _) => {
                counts::add(Count::Shared, part.len());
                let (from, to) = (part.start as u32, part.end as u32);
                Text::Shared(whole.clone(), start + from, start + to)
            }
            Text::Owned(text) => {
                counts::add(Count::Cut, part.len());
                Text::Owned(text[part].to_string())
            }
        }
    }

    /// Ce texte, prêt à grandir : sur place si personne d'autre ne le tient.
    pub fn growing(&mut self) -> &mut String {
        if !matches!(self, Text::Owned(_)) {
            counts::add(Count::Grown, self.len());
            let mut text = String::with_capacity(2 * self.len() + 32);
            text.push_str(self.as_str());
            *self = Text::Owned(text);
        }
        match self {
            Text::Owned(text) => text,
            _ => unreachable!("il vient de changer"),
        }
    }
}

impl<'t> Clone for Text<'t> {
    #[inline]
    fn clone(&self) -> Text<'t> {
        match self {
            Text::Static(text) => Text::Static(text),
            Text::Lent(text) => Text::Lent(text),
            Text::Shared(whole, start, end) => {
                counts::add(Count::Held, 0);
                Text::Shared(whole.clone(), *start, *end)
            }
            Text::Owned(text) => {
                counts::add(Count::Cloned, text.len());
                Text::new(text)
            }
        }
    }
}

impl Deref for Text<'_> {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for Text<'_> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl Eq for Text<'_> {}

impl PartialOrd for Text<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.as_bytes().cmp(other.as_bytes()))
    }
}

impl Default for Text<'_> {
    fn default() -> Self {
        Text::Static("")
    }
}

impl Key for Text<'_> {
    #[inline]
    fn hash(&self) -> u64 {
        hash_bytes(self.as_bytes())
    }
}

// --- Assembler ---

thread_local! {
    static SCRATCH: Cell<String> = const { Cell::new(String::new()) };
}

/// Texte vide, dont la place a peut-être déjà servi. `recycle` la rend.
pub fn scratch() -> String {
    let mut text = SCRATCH.take();
    text.clear();
    text
}

pub fn recycle(text: String) {
    SCRATCH.set(text);
}

/// Deux chiffres pour chaque nombre de 0 à 99.
const PAIRS: [u8; 200] = {
    let mut pairs = [0; 200];
    let mut number = 0;
    while number < 100 {
        pairs[2 * number] = b'0' + (number / 10) as u8;
        pairs[2 * number + 1] = b'0' + (number % 10) as u8;
        number += 1;
    }
    pairs
};

/// Chiffres d'un entier, écrits à la fin de `buffer`.
pub fn digits(value: i64, buffer: &mut [u8; 20]) -> &str {
    let mut rest = value.unsigned_abs();
    let mut at = buffer.len();
    while rest >= 100 {
        let pair = (rest % 100) as usize * 2;
        rest /= 100;
        at -= 2;
        buffer[at..at + 2].copy_from_slice(&PAIRS[pair..pair + 2]);
    }
    if rest >= 10 {
        let pair = rest as usize * 2;
        at -= 2;
        buffer[at..at + 2].copy_from_slice(&PAIRS[pair..pair + 2]);
    } else {
        at -= 1;
        buffer[at] = b'0' + rest as u8;
    }
    if value < 0 {
        at -= 1;
        buffer[at] = b'-';
    }
    std::str::from_utf8(&buffer[at..]).unwrap_or_default()
}

/// Ajoute un entier à un texte en cours d'écriture.
pub fn push_int(target: &mut String, value: i64) {
    target.push_str(digits(value, &mut [0; 20]));
}

pub fn push_real(target: &mut String, value: f64) {
    let _ = write!(target, "{}", Shown(value));
}

pub fn push_real32(target: &mut String, value: f32) {
    let _ = write!(target, "{}", Shown(value));
}

pub fn push_text(target: &mut String, text: &(impl Written + ?Sized)) {
    target.push_str(text.text());
}

pub fn push_fixed(target: &mut String, value: f64, digits: i64, site: u32) {
    or_stop(rt::push_fixed(target, value, digits), site);
}

pub fn join(left: &(impl Written + ?Sized), right: &(impl Written + ?Sized)) -> Text<'static> {
    Text::Owned([left.text(), right.text()].concat())
}

pub fn joined(parts: &[Text<'_>], separator: &(impl Written + ?Sized), site: u32) -> Text<'static> {
    let separator = separator.text();
    let length: usize = parts.iter().map(Text::len).sum();
    let separators = separator.len().saturating_mul(parts.len());
    let total = length.saturating_add(separators);
    if total > MAX_TEXT {
        stop(rt::wrong_length(length as i64, MAX_TEXT), site);
    }
    let mut text = String::with_capacity(total);
    for (rank, part) in parts.iter().enumerate() {
        if rank > 0 {
            text.push_str(separator);
        }
        text.push_str(part);
    }
    Text::Owned(text)
}

// --- Chercher et couper ---

#[inline]
pub fn starts(whole: &(impl Written + ?Sized), part: &(impl Written + ?Sized)) -> bool {
    whole.bytes().starts_with(part.bytes())
}

#[inline]
pub fn ends(whole: &(impl Written + ?Sized), part: &(impl Written + ?Sized)) -> bool {
    whole.bytes().ends_with(part.bytes())
}

/// Rang du premier octet où se trouve `part`, à partir de `start`.
#[inline]
pub fn seek(
    whole: &(impl Written + ?Sized),
    part: &(impl Written + ?Sized),
    start: usize,
) -> Option<usize> {
    let found = match part.bytes() {
        [byte] => rt::find_byte(&whole.bytes()[start..], *byte),
        _ => whole.text()[start..].find(part.text()),
    };
    if counts::IS_ON {
        let end = found.map_or(whole.bytes().len() - start, |at| at + part.bytes().len());
        counts::add(Count::Searched, end);
    }
    found.map(|at| start + at)
}

pub fn find_text(whole: &(impl Written + ?Sized), part: &(impl Written + ?Sized)) -> Option<i64> {
    seek(whole, part, 0).map(|rank| rank as i64)
}

#[inline(always)]
pub fn before<'t>(whole: &Text<'t>, part: &(impl Written + ?Sized)) -> Option<Text<'t>> {
    seek(whole, part, 0).map(|at| whole.part(0..at))
}

#[inline(always)]
pub fn after<'t>(whole: &Text<'t>, part: &(impl Written + ?Sized)) -> Option<Text<'t>> {
    seek(whole, part, 0).map(|at| whole.part(at + part.bytes().len()..whole.len()))
}

#[inline(always)]
pub fn before_at<'t>(whole: &Text<'t>, at: Option<usize>) -> Option<Text<'t>> {
    at.map(|at| whole.part(0..at))
}

#[inline(always)]
pub fn after_at<'t>(whole: &Text<'t>, at: Option<usize>, length: usize) -> Option<Text<'t>> {
    at.map(|at| whole.part(at + length..whole.len()))
}

pub fn split<'t>(whole: &Text<'t>, part: &(impl Written + ?Sized)) -> Vec<Text<'t>> {
    let whole = whole.clone();
    let mut parts = Vec::new();
    let mut start = 0;
    while !part.bytes().is_empty() {
        let Some(at) = seek(&whole, part, start) else {
            break;
        };
        parts.push(whole.part(start..at));
        start = at + part.bytes().len();
    }
    parts.push(whole.part(start..whole.len()));
    parts
}

pub fn trim<'t>(whole: &Text<'t>) -> Text<'t> {
    let text = whole.as_str();
    let trimmed = rt::trim(text);
    if trimmed.is_empty() {
        return Text::Static("");
    }
    let start = text.len() - text.trim_start_matches([' ', '\t', '\r', '\n']).len();
    whole.part(start..start + trimmed.len())
}

pub fn slice_text<'t>(whole: &Text<'t>, start: i64, end: i64, site: u32) -> Text<'t> {
    let length = or_stop(rt::slice(whole, start, end), site).len();
    whole.part(start as usize..start as usize + length)
}

pub fn characters<'t>(whole: &Text<'t>) -> Vec<Text<'t>> {
    let whole = whole.clone();
    let indices = whole.char_indices();
    indices
        .map(|(at, c)| whole.part(at..at + c.len_utf8()))
        .collect()
}

pub fn codes(whole: &(impl Written + ?Sized)) -> Vec<i64> {
    let codes = whole.text().chars();
    codes.map(|c| i64::from(u32::from(c))).collect()
}

pub fn decode_codes(content: &[i64]) -> Option<Text<'static>> {
    rt::from_codes(content.iter().copied()).map(Text::Owned)
}

pub fn decode_utf8(content: &[u8]) -> Option<Text<'static>> {
    let text = std::str::from_utf8(content).ok()?;
    Some(Text::Owned(text.to_string()))
}

pub fn pad_start(text: &(impl Written + ?Sized), width: i64, site: u32) -> Text<'static> {
    let text = text.text();
    Text::Owned(or_stop(rt::padding(text, width), site) + text)
}

pub fn pad_end(text: &(impl Written + ?Sized), width: i64, site: u32) -> Text<'static> {
    let text = text.text();
    Text::Owned([text, &or_stop(rt::padding(text, width), site)].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un texte tient en trois mots : les listes de textes en dépendent.
    #[test]
    fn a_text_is_small() {
        assert_eq!(size_of::<Text>(), 24);
        assert_eq!(size_of::<Option<Text>>(), 24);
    }

    #[test]
    fn integers_are_written_at_their_limits() {
        for value in [0, 7, -7, 10, 99, 100, 101, -1234, 65535, i64::MAX, i64::MIN] {
            assert_eq!(digits(value, &mut [0; 20]), value.to_string());
        }
    }

    #[test]
    fn parts_of_a_text_share_it() {
        let line = Text::new("ERR|7|été|port");
        let parts = split(&line, "|");
        let written: Vec<&str> = parts.iter().map(Text::as_str).collect();
        assert_eq!(written, ["ERR", "7", "été", "port"]);
        assert!(matches!(&parts[2], Text::Shared(whole, 6, 11) if whole.len() == line.len()));
        assert_eq!(split(&Text::Static(""), ",").len(), 1);
        assert_eq!(split(&Text::Static("a"), "").len(), 1);
        assert_eq!(before(&parts[2], "t").as_deref(), Some("é"));
        assert_eq!(after(&line, "|").as_deref(), Some("7|été|port"));
        assert_eq!(after(&line, "té|").as_deref(), Some("port"));
        assert_eq!(trim(&Text::new(" \t a b \r\n")).as_str(), "a b");
        assert_eq!(trim(&Text::new("  ")).as_str(), "");
        assert_eq!(characters(&parts[2]).len(), 3);
    }

    #[test]
    fn a_text_grows_in_place() {
        let mut text = Text::Static("a");
        let copy = text.clone();
        text.growing().push('b');
        text.growing().push_str(&copy);
        assert_eq!((text.as_str(), copy.as_str()), ("aba", "a"));
        assert!(matches!(text, Text::Owned(_)));
    }
}
