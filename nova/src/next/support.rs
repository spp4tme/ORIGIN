//! Ce qu'emploie un programme NOVA traduit en code natif, en plus de `runtime.rs`.
//!
//! `nova build` joint ce fichier tel quel au programme qu'il produit. Chaque opération y a le
//! même sens que dans l'interpréteur de référence. Un `site` désigne un endroit du source : il
//! ne sert qu'au moment d'une faute, loin du chemin habituel.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io;
use std::ops::{Deref, Range};
use std::rc::Rc;

use super::platform;
use super::runtime::{
    self as rt, Fault, Key, Lines, MAX_LENGTH, MAX_TEXT, Row, Shown, Table, hash_bytes, mix,
};

// --- Début, fautes et fin ---

/// Rang du fichier, ligne et colonne.
pub type Site = (u16, u32, u32);

/// Endroits des fautes possibles et noms des fichiers.
type Places = (&'static [Site], &'static [&'static str]);

thread_local! {
    static PLACES: Cell<Places> = const { Cell::new((&[], &[])) };
}

/// Premier geste du programme.
pub fn begin(sites: &'static [Site], files: &'static [&'static str]) {
    PLACES.set((sites, files));
    CONSOLE.with_borrow_mut(|console| {
        console.output.clear();
        console.lines = Lines::default();
        console.line = 0;
    });
}

/// Affiche ce qui attend et finit normalement.
pub fn finish() {
    flush();
}

pub fn exit(code: i64, site: u32) -> ! {
    match u8::try_from(code) {
        Ok(code) => {
            flush();
            platform::exit(code)
        }
        Err(_) => stop(rt::out_of_type(code, "byte"), site),
    }
}

#[cold]
#[inline(never)]
pub fn stop(fault: Fault, site: u32) -> ! {
    flush();
    let (sites, files) = PLACES.get();
    let (file, line, column) = sites[site as usize];
    let (file, Fault { code, message }) = (files[usize::from(file)], &fault);
    let mut message = format!("{file}:{line}:{column}: erreur[{code}]: {message}\n");
    if !fault.help().is_empty() {
        let _ = writeln!(message, "  = conseil : {}", fault.help());
    }
    let _ = platform::write_error(message.as_bytes());
    platform::exit(4)
}

#[inline(always)]
pub fn or_stop<T>(result: Result<T, Fault>, site: u32) -> T {
    match result {
        Ok(value) => value,
        Err(fault) => stop(fault, site),
    }
}

#[cold]
pub fn unhandled(reason: String, site: u32) -> ! {
    stop(rt::unhandled(&reason), site)
}

/// Endroit que le contrôle du programme a montré inaccessible.
#[cold]
pub fn never() -> ! {
    unreachable!("chaque chemin d'une règle donne son résultat")
}

/// Une règle récursive de plus.
#[inline(always)]
pub fn deeper(depth: u32, site: u32) -> u32 {
    if depth as usize >= rt::MAX_CALLS {
        stop(rt::too_many_calls(), site);
    }
    depth + 1
}

// --- Entrée et sortie ---

const OUTPUT_BYTES: usize = 1 << 16;
/// Octets d'une ligne lue par `console.lines`.
const MAX_LINE: usize = 1 << 20;

struct Console {
    output: Vec<u8>,
    lines: Lines,
    /// Lignes déjà lues.
    line: u64,
}

thread_local! {
    static CONSOLE: RefCell<Console> = RefCell::new(Console {
        output: Vec::with_capacity(OUTPUT_BYTES + 4096),
        lines: Lines::default(),
        line: 0,
    });
}

/// La sortie est fermée : il n'y a plus personne à qui répondre.
fn output_failed(error: &io::Error) -> ! {
    let message = format!("nova: écriture de la sortie impossible : {error}\n");
    let _ = platform::write_error(message.as_bytes());
    platform::exit(3)
}

fn drain(output: &mut Vec<u8>) {
    if output.is_empty() {
        return;
    }
    if let Err(error) = platform::write_output(output) {
        output.clear();
        output_failed(&error);
    }
    output.clear();
}

pub fn flush() {
    CONSOLE.with_borrow_mut(|console| drain(&mut console.output));
}

fn with_output(write: impl FnOnce(&mut Vec<u8>)) {
    CONSOLE.with_borrow_mut(|console| {
        write(&mut console.output);
        if console.output.len() >= OUTPUT_BYTES {
            drain(&mut console.output);
        }
    });
}

/// Affiche une ligne.
pub fn show(text: &str) {
    with_output(|output| rt::write_line(text, output));
}

pub fn show_int(value: i64) {
    with_output(|output| {
        let mut buffer = [0; 20];
        output.extend_from_slice(digits(value, &mut buffer).as_bytes());
        output.push(b'\n');
    });
}

/// `console.write` : un texte tel quel, sans fin de ligne.
pub fn write(text: &str) {
    with_output(|output| output.extend_from_slice(text.as_bytes()));
}

pub fn warn(text: &str) {
    let mut line = Vec::new();
    rt::write_line(text, &mut line);
    write_error_bytes(&line);
}

pub fn write_error(text: &str) {
    write_error_bytes(text.as_bytes());
}

fn write_error_bytes(bytes: &[u8]) {
    flush();
    if let Err(error) = platform::write_error(bytes) {
        output_failed(&error);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Lines,
    Rows(usize),
}

pub fn rows(limit: i64, site: u32) -> Stream {
    Stream::Rows(or_stop(rt::length_of(limit, MAX_LENGTH), site))
}

/// Entrée du programme. Ce qui attend d'être affiché l'est avant.
struct Input<'a>(&'a mut Vec<u8>);

impl io::Read for Input<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        drain(self.0);
        platform::read_input(buffer)
    }
}

fn next(limit: usize, site: u32) -> Option<(Result<Text, &'static str>, u64)> {
    let row = CONSOLE.with_borrow_mut(|console| {
        let row = console.lines.next(&mut Input(&mut console.output), limit);
        console.line += 1;
        let row = row.map(|row| {
            row.map(|row| match row {
                Row::Line(line) => Ok(Text::new(console.lines.text(line))),
                refused => Err(refused.reason()),
            })
        });
        (row, console.line)
    });
    match row {
        (Ok(row), line) => row.map(|row| (row, line)),
        (Err(error), _) => stop(rt::unreadable(error), site),
    }
}

/// Prochaine ligne de l'entrée. Une ligne incorrecte arrête le programme.
pub fn next_line(site: u32) -> Option<Text> {
    match next(MAX_LINE, site)? {
        (Ok(text), _) => Some(text),
        (Err(reason), line) => stop(rt::unreadable(format!("ligne {line}, {reason}")), site),
    }
}

/// Prochaine ligne de `console.rows`, ou la raison pour laquelle elle est incorrecte.
pub fn next_row(stream: Stream, site: u32) -> Option<Result<Text, Text>> {
    let limit = match stream {
        Stream::Lines => MAX_LINE,
        Stream::Rows(limit) => limit,
    };
    next(limit, site).map(|(row, _)| row.map_err(Text::Static))
}

pub fn arguments() -> Vec<Text> {
    platform::arguments().into_iter().map(Text::Owned).collect()
}

pub fn nanoseconds() -> i64 {
    platform::nanoseconds()
}

// --- Entiers ---

/// Entier d'une taille fixe. Dépasser cette taille arrête le programme.
pub trait Whole: Copy + PartialEq + std::fmt::Display {
    const NAME: &'static str;
    fn plus(self, other: Self, site: u32) -> Self;
    fn minus(self, other: Self, site: u32) -> Self;
    fn times(self, other: Self, site: u32) -> Self;
    fn over(self, other: Self, site: u32) -> Self;
    fn remainder(self, other: Self, site: u32) -> Self;
    fn magnitude(self, site: u32) -> Self;
    fn left(self, count: i64, site: u32) -> Self;
    fn right(self, count: i64, site: u32) -> Self;
}

#[cold]
#[inline(never)]
fn overflow<T: Whole>(left: T, symbol: &str, right: T, site: u32) -> ! {
    stop(rt::overflow(left, symbol, right, T::NAME), site)
}

#[cold]
#[inline(never)]
fn undivided<T: Whole>(left: T, symbol: &str, site: u32) -> ! {
    stop(rt::division_by_zero(left, symbol), site)
}

macro_rules! whole {
    ($($kind:ident $name:literal $magnitude:expr;)*) => {$(
        impl Whole for $kind {
            const NAME: &'static str = $name;

            #[inline(always)]
            fn plus(self, other: Self, site: u32) -> Self {
                match self.checked_add(other) {
                    Some(result) => result,
                    None => overflow(self, "+", other, site),
                }
            }

            #[inline(always)]
            fn minus(self, other: Self, site: u32) -> Self {
                match self.checked_sub(other) {
                    Some(result) => result,
                    None => overflow(self, "-", other, site),
                }
            }

            #[inline(always)]
            fn times(self, other: Self, site: u32) -> Self {
                match self.checked_mul(other) {
                    Some(result) => result,
                    None => overflow(self, "*", other, site),
                }
            }

            #[inline(always)]
            fn over(self, other: Self, site: u32) -> Self {
                match self.checked_div(other) {
                    Some(result) => result,
                    None if other == 0 => undivided(self, "/", site),
                    None => overflow(self, "/", other, site),
                }
            }

            #[inline(always)]
            fn remainder(self, other: Self, site: u32) -> Self {
                match self.checked_rem(other) {
                    Some(result) => result,
                    None if other == 0 => undivided(self, "%", site),
                    None => overflow(self, "%", other, site),
                }
            }

            #[inline(always)]
            fn magnitude(self, site: u32) -> Self {
                let magnitude: fn($kind) -> Option<$kind> = $magnitude;
                match magnitude(self) {
                    Some(result) => result,
                    None => stop(rt::negation_overflow(), site),
                }
            }

            #[inline(always)]
            fn left(self, count: i64, site: u32) -> Self {
                match count {
                    0.. if count < i64::from($kind::BITS) => self << count,
                    _ => stop(rt::wrong_shift(count, $kind::BITS), site),
                }
            }

            #[inline(always)]
            fn right(self, count: i64, site: u32) -> Self {
                match count {
                    0.. if count < i64::from($kind::BITS) => self >> count,
                    _ => stop(rt::wrong_shift(count, $kind::BITS), site),
                }
            }
        }
    )*};
}

whole! {
    i64 "int" i64::checked_abs;
    u8 "byte" Some;
    u16 "nat16" Some;
    u32 "nat32" Some;
}

#[inline(always)]
pub fn negate(value: i64, site: u32) -> i64 {
    match value.checked_neg() {
        Some(result) => result,
        None => stop(rt::negation_overflow(), site),
    }
}

/// Entier gardé dans un type plus étroit, s'il y tient.
#[inline(always)]
pub fn narrow<T: Whole + TryFrom<i64>>(value: i64, site: u32) -> T {
    match T::try_from(value) {
        Ok(result) => result,
        Err(_) => stop(rt::out_of_type(value, T::NAME), site),
    }
}

/// La seconde valeur si elle est plus petite, sinon la première.
#[inline(always)]
pub fn smaller<T: PartialOrd>(first: T, other: T) -> T {
    if other < first { other } else { first }
}

#[inline(always)]
pub fn larger<T: PartialOrd>(first: T, other: T) -> T {
    if other > first { other } else { first }
}

/// Chiffres d'un entier, écrits à la fin de `buffer`.
fn digits(value: i64, buffer: &mut [u8; 20]) -> &str {
    let mut rest = value.unsigned_abs();
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if value < 0 {
        at -= 1;
        buffer[at] = b'-';
    }
    std::str::from_utf8(&buffer[at..]).unwrap_or_default()
}

// --- Textes ---

/// Texte qui ne change jamais, sauf quand une seule variable le tient.
#[derive(Debug)]
pub enum Text {
    /// Écrit dans le source.
    Static(&'static str),
    /// Partie d'un texte partagé, d'un octet à un autre.
    Shared(Rc<str>, u32, u32),
    Owned(String),
}

impl Text {
    pub fn new(text: &str) -> Text {
        Text::Shared(Rc::from(text), 0, text.len() as u32)
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        match self {
            Text::Static(text) => text,
            Text::Shared(whole, start, end) => &whole[*start as usize..*end as usize],
            Text::Owned(text) => text,
        }
    }

    /// Le même texte, dont les parties ne seront pas recopiées.
    fn shared(&self) -> Text {
        self.clone()
    }

    /// Partie de ce texte, entre deux débuts de caractères.
    fn part(&self, part: Range<usize>) -> Text {
        match self {
            Text::Static(text) => Text::Static(&text[part]),
            Text::Shared(whole, start, _) => {
                let (from, to) = (part.start as u32, part.end as u32);
                Text::Shared(whole.clone(), start + from, start + to)
            }
            Text::Owned(text) => Text::new(&text[part]),
        }
    }

    /// Partie désignée par une tranche de ce même texte.
    fn part_at(&self, part: &str, start: usize) -> Text {
        self.part(start..start + part.len())
    }

    /// Ajoute à la fin, sur place si personne d'autre ne tient ce texte.
    pub fn append(&mut self, other: &str) {
        match self {
            Text::Owned(text) => text.push_str(other),
            _ => *self = Text::Owned([self.as_str(), other].concat()),
        }
    }
}

impl Clone for Text {
    fn clone(&self) -> Text {
        match self {
            Text::Static(text) => Text::Static(text),
            Text::Shared(whole, start, end) => Text::Shared(whole.clone(), *start, *end),
            Text::Owned(text) => Text::new(text),
        }
    }
}

impl Deref for Text {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl From<String> for Text {
    fn from(text: String) -> Text {
        Text::Owned(text)
    }
}

impl PartialEq for Text {
    #[inline]
    fn eq(&self, other: &Text) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Text) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl Default for Text {
    fn default() -> Text {
        Text::Static("")
    }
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

pub fn join(left: &str, right: &str) -> Text {
    Text::Owned([left, right].concat())
}

fn rank(found: Option<usize>) -> Option<i64> {
    found.map(|rank| rank as i64)
}

pub fn find_text(whole: &str, part: &str) -> Option<i64> {
    rank(rt::find(whole, part))
}

pub fn before(whole: &Text, part: &str) -> Option<Text> {
    rt::find(whole, part).map(|at| whole.part(0..at))
}

pub fn after(whole: &Text, part: &str) -> Option<Text> {
    rt::find(whole, part).map(|at| whole.part(at + part.len()..whole.len()))
}

pub fn split(whole: &Text, part: &str) -> Vec<Text> {
    let whole = whole.shared();
    let mut parts = Vec::new();
    let mut start = 0;
    while !part.is_empty() {
        let Some(at) = rt::find(&whole[start..], part) else {
            break;
        };
        parts.push(whole.part(start..start + at));
        start += at + part.len();
    }
    parts.push(whole.part(start..whole.len()));
    parts
}

pub fn trim(whole: &Text) -> Text {
    let trimmed = rt::trim(whole);
    let spaces = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let start = whole.len() - whole.trim_start_matches(spaces).len();
    match trimmed.is_empty() {
        true => Text::Static(""),
        false => whole.part_at(trimmed, start),
    }
}

pub fn slice_text(whole: &Text, start: i64, end: i64, site: u32) -> Text {
    let part = or_stop(rt::slice(whole, start, end), site);
    whole.part_at(part, start as usize)
}

pub fn characters(whole: &Text) -> Vec<Text> {
    let whole = whole.shared();
    let indices = whole.char_indices();
    indices
        .map(|(at, c)| whole.part(at..at + c.len_utf8()))
        .collect()
}

pub fn codes(whole: &str) -> Vec<i64> {
    whole.chars().map(|c| i64::from(u32::from(c))).collect()
}

pub fn decode_utf8(content: &[u8]) -> Option<Text> {
    std::str::from_utf8(content).ok().map(Text::new)
}

pub fn pad_start(text: &str, width: i64, site: u32) -> Text {
    Text::Owned(or_stop(rt::padding(text, width), site) + text)
}

pub fn pad_end(text: &str, width: i64, site: u32) -> Text {
    Text::Owned([text, &or_stop(rt::padding(text, width), site)].concat())
}

pub fn joined(parts: &[Text], separator: &str, site: u32) -> Text {
    let length: usize = parts.iter().map(|part| part.len()).sum();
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

// --- Listes ---

/// Suite d'entiers, bornes comprises ou non.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub first: i64,
    pub last: i64,
    pub is_inclusive: bool,
}

impl Span {
    pub fn list(self, site: u32) -> Vec<i64> {
        let end = i128::from(self.last) + i128::from(self.is_inclusive);
        let count = (end - i128::from(self.first)).max(0);
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let count = or_stop(rt::length_of(count, MAX_LENGTH), site) as i64;
        (0..count).map(|rank| self.first + rank).collect()
    }

    pub fn iter(self) -> impl Iterator<Item = i64> {
        let end = i128::from(self.last) + i128::from(self.is_inclusive);
        let count = (end - i128::from(self.first)).max(0) as u64;
        (0..count).map(move |rank| self.first.wrapping_add_unsigned(rank))
    }

    pub fn write(self, target: &mut String) {
        push_int(target, self.first);
        target.push_str(if self.is_inclusive { " to " } else { " until " });
        push_int(target, self.last);
    }
}

#[cold]
#[inline(never)]
fn missing_cell(index: i64, length: usize, site: u32) -> ! {
    stop(rt::missing_cell(index, length), site)
}

/// Case d'une liste. Un indice négatif devient plus grand que toute longueur.
#[inline(always)]
pub fn cell<T>(list: &[T], index: i64, site: u32) -> &T {
    match list.get(index as usize) {
        Some(value) => value,
        None => missing_cell(index, list.len(), site),
    }
}

#[inline(always)]
pub fn cell_mut<T>(list: &mut [T], index: i64, site: u32) -> &mut T {
    let length = list.len();
    match list.get_mut(index as usize) {
        Some(value) => value,
        None => missing_cell(index, length, site),
    }
}

pub fn copies<T: Clone>(value: T, count: i64, site: u32) -> Vec<T> {
    vec![value; or_stop(rt::length_of(count, MAX_LENGTH), site)]
}

/// La première liste suivie de la seconde.
pub fn chained<T: Clone>(mut first: Vec<T>, second: &[T]) -> Vec<T> {
    first.extend_from_slice(second);
    first
}

pub fn insert<T>(list: &mut Vec<T>, index: i64, value: T, site: u32) {
    match usize::try_from(index) {
        Ok(rank) if rank <= list.len() => list.insert(rank, value),
        _ => missing_cell(index, list.len(), site),
    }
}

pub fn remove<T>(list: &mut Vec<T>, index: i64, site: u32) -> T {
    match usize::try_from(index) {
        Ok(rank) if rank < list.len() => list.remove(rank),
        _ => missing_cell(index, list.len(), site),
    }
}

pub fn reserve<T>(list: &mut Vec<T>, count: i64, site: u32) {
    let count = or_stop(rt::length_of(count, MAX_LENGTH), site);
    list.reserve(count.saturating_sub(list.len()));
}

#[inline(always)]
pub fn swap<T>(list: &mut [T], first: i64, second: i64, site: u32) {
    for index in [first, second] {
        if index as usize >= list.len() {
            missing_cell(index, list.len(), site);
        }
    }
    list.swap(first as usize, second as usize);
}

pub fn slice_list<T: Clone>(list: &[T], start: i64, end: i64, site: u32) -> Vec<T> {
    list[or_stop(rt::part_of(start, end, list.len()), site)].to_vec()
}

pub fn reversed<T: Clone>(list: &[T]) -> Vec<T> {
    list.iter().rev().cloned().collect()
}

pub fn find<T: PartialEq>(list: &[T], wanted: &T) -> Option<i64> {
    rank(list.iter().position(|value| value == wanted))
}

/// Ordre d'un tri : comme `<`, avec `nan` après tous les autres.
pub trait Order {
    fn order(&self, other: &Self) -> Ordering;
}

macro_rules! order {
    ($($kind:ident)*) => {$(
        impl Order for $kind {
            #[inline]
            fn order(&self, other: &Self) -> Ordering {
                self.cmp(other)
            }
        }
    )*};
}

order! { i64 u8 u16 u32 }

impl Order for Text {
    fn order(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Order for f64 {
    #[inline]
    fn order(&self, other: &Self) -> Ordering {
        let absent = || self.is_nan().cmp(&other.is_nan());
        self.partial_cmp(other).unwrap_or_else(absent)
    }
}

impl Order for f32 {
    #[inline]
    fn order(&self, other: &Self) -> Ordering {
        f64::from(*self).order(&f64::from(*other))
    }
}

pub fn sorted<T: Order>(mut list: Vec<T>) -> Vec<T> {
    list.sort_by(T::order);
    list
}

pub fn sorted_by<T, K: Order>(list: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    // Les clés d'abord, dans l'ordre de la liste : une faute de l'une d'elles y a sa place.
    let mut keyed: Vec<(K, T)> = list.into_iter().map(|value| (key(&value), value)).collect();
    keyed.sort_by(|(left, _), (right, _)| left.order(right));
    keyed.into_iter().map(|(_, value)| value).collect()
}

pub fn keep<T: Clone>(list: &[T], test: impl Fn(&T) -> bool) -> Vec<T> {
    list.iter().filter(|value| test(value)).cloned().collect()
}

pub fn keep_own<T>(mut list: Vec<T>, test: impl Fn(&T) -> bool) -> Vec<T> {
    list.retain(|value| test(value));
    list
}

pub fn map<T, U>(list: &[T], change: impl Fn(&T) -> U) -> Vec<U> {
    list.iter().map(change).collect()
}

pub fn map_own<T, U>(list: Vec<T>, change: impl Fn(&T) -> U) -> Vec<U> {
    list.into_iter().map(|value| change(&value)).collect()
}

pub fn reduce<T, U>(list: &[T], start: U, step: impl Fn(U, &T) -> U) -> U {
    list.iter().fold(start, step)
}

pub fn count<T>(list: &[T], test: impl Fn(&T) -> bool) -> i64 {
    list.iter().filter(|value| test(value)).count() as i64
}

pub fn sum<T: Whole + Default>(list: &[T], site: u32) -> T {
    let add = |total: T, value: &T| total.plus(*value, site);
    list.iter().fold(T::default(), add)
}

pub fn sum_real(list: &[f64]) -> f64 {
    list.iter().fold(0.0, |total, value| total + value)
}

pub fn sum_real32(list: &[f32]) -> f32 {
    list.iter().fold(0.0, |total, value| total + value)
}

// --- Dictionnaires et files ---

#[cold]
#[inline(never)]
fn missing_key<K>(key: &K, write: fn(&K, u8, &mut String), site: u32) -> ! {
    let mut text = String::new();
    write(key, 1, &mut text);
    stop(rt::missing_key(&text), site)
}

#[inline]
pub fn entry<'t, K: Key, V>(
    table: &'t Table<K, V>,
    key: &K,
    write: fn(&K, u8, &mut String),
    site: u32,
) -> &'t V {
    match table.get(key) {
        Some(value) => value,
        None => missing_key(key, write, site),
    }
}

#[inline]
pub fn entry_mut<'t, K: Key, V>(
    table: &'t mut Table<K, V>,
    key: &K,
    write: fn(&K, u8, &mut String),
    site: u32,
) -> &'t mut V {
    match table.get_mut(key) {
        Some(value) => value,
        None => missing_key(key, write, site),
    }
}

pub fn keys<K: Key + Clone, V>(table: &Table<K, V>) -> Vec<K> {
    table.iter().map(|(key, _)| key.clone()).collect()
}

pub fn values<K: Key, V: Clone>(table: &Table<K, V>) -> Vec<V> {
    table.iter().map(|(_, value)| value.clone()).collect()
}

/// Ajoute une valeur à un ensemble, sans changer la place de celle qui y est déjà.
pub fn add_member<K: Key>(set: &mut Table<K, ()>, value: K) {
    if set.get(&value).is_none() {
        set.insert(value, ());
    }
}

impl Key for Text {
    #[inline]
    fn hash(&self) -> u64 {
        hash_bytes(self.as_bytes())
    }
}

macro_rules! key {
    ($($kind:ident)*) => {$(
        impl Key for $kind {
            #[inline]
            fn hash(&self) -> u64 {
                i64::from(*self).hash()
            }
        }
    )*};
}

key! { bool u8 u16 u32 }

impl<T: Key> Key for Vec<T> {
    fn hash(&self) -> u64 {
        let start = mix(1, self.len() as u64);
        self.iter().fold(start, |hash, one| mix(hash, one.hash()))
    }
}

impl<T: Key> Key for VecDeque<T> {
    fn hash(&self) -> u64 {
        let start = mix(2, self.len() as u64);
        self.iter().fold(start, |hash, one| mix(hash, one.hash()))
    }
}

impl<T: Key> Key for Option<T> {
    fn hash(&self) -> u64 {
        self.as_ref().map_or(3, |value| mix(4, value.hash()))
    }
}

impl<T: Key, E: Key> Key for Result<T, E> {
    fn hash(&self) -> u64 {
        match self {
            Ok(value) => mix(5, value.hash()),
            Err(reason) => mix(6, reason.hash()),
        }
    }
}

impl Eq for Span {}

impl Key for Span {
    fn hash(&self) -> u64 {
        let hash = mix(u64::from(self.is_inclusive), self.first as u64);
        mix(hash, self.last as u64)
    }
}

// --- Écriture des valeurs composées ---

/// Ce qui entoure une valeur écrite : 0 rien, 1 des crochets, 2 un cas ou une forme.
pub fn write_text(value: &Text, _within: u8, target: &mut String) {
    rt::write_quoted(value, target);
}

pub fn write_int(value: &i64, _within: u8, target: &mut String) {
    push_int(target, *value);
}

pub fn write_real(value: &f64, _within: u8, target: &mut String) {
    push_real(target, *value);
}

pub fn write_real32(value: &f32, _within: u8, target: &mut String) {
    push_real32(target, *value);
}

pub fn write_bool(value: &bool, _within: u8, target: &mut String) {
    target.push_str(if *value { "true" } else { "false" });
}

pub fn write_byte(value: &u8, _within: u8, target: &mut String) {
    push_int(target, i64::from(*value));
}

pub fn write_nat16(value: &u16, _within: u8, target: &mut String) {
    push_int(target, i64::from(*value));
}

pub fn write_nat32(value: &u32, _within: u8, target: &mut String) {
    push_int(target, i64::from(*value));
}

pub fn write_span(value: &Span, _within: u8, target: &mut String) {
    value.write(target);
}

/// Valeurs séparées par des virgules, entre crochets.
pub fn write_series<'v, T: 'v>(
    opening: &str,
    values: impl Iterator<Item = &'v T>,
    write: fn(&T, u8, &mut String),
    target: &mut String,
) {
    target.push_str(opening);
    for (rank, value) in values.enumerate() {
        if rank > 0 {
            target.push_str(", ");
        }
        write(value, 1, target);
    }
    target.push(']');
}

pub fn write_pairs<K: Key, V>(
    table: &Table<K, V>,
    write_key: fn(&K, u8, &mut String),
    write_value: fn(&V, u8, &mut String),
    target: &mut String,
) {
    target.push_str("map [");
    for (rank, (key, value)) in table.iter().enumerate() {
        if rank > 0 {
            target.push_str(", ");
        }
        write_key(key, 1, target);
        target.push_str(" = ");
        write_value(value, 1, target);
    }
    target.push(']');
}

/// Un cas à une seule valeur, comme `some 5`.
pub fn write_case<T>(
    name: &str,
    value: &T,
    write: fn(&T, u8, &mut String),
    within: u8,
    target: &mut String,
) {
    target.push_str(if within == 2 { "(" } else { "" });
    target.push_str(name);
    target.push(' ');
    write(value, 2, target);
    target.push_str(if within == 2 { ")" } else { "" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_are_written_at_their_limits() {
        for value in [0, 7, -7, 10, i64::MAX, i64::MIN] {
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
        assert_eq!(trim(&Text::new(" \t a b \r\n")).as_str(), "a b");
        assert_eq!(trim(&Text::new("  ")).as_str(), "");
        assert_eq!(characters(&parts[2]).len(), 3);
    }

    #[test]
    fn a_text_grows_in_place() {
        let mut text = Text::Static("a");
        let copy = text.clone();
        text.append("b");
        text.append("c");
        assert_eq!((text.as_str(), copy.as_str()), ("abc", "a"));
        assert!(matches!(text, Text::Owned(_)));
    }

    #[test]
    fn spans_hold_every_integer() {
        let span = |first, last, is_inclusive| Span {
            first,
            last,
            is_inclusive,
        };
        assert_eq!(span(1, 3, true).iter().collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(span(1, 3, false).iter().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(span(3, 1, true).iter().count(), 0);
        let last: Vec<i64> = span(i64::MAX - 1, i64::MAX, true).iter().collect();
        assert_eq!(last, [i64::MAX - 1, i64::MAX]);
    }

    #[test]
    fn sorting_keeps_equal_values_in_order() {
        let sorted = sorted_by(vec![31_i64, 12, 33, 14], |value| value / 10);
        assert_eq!(sorted, [12, 14, 31, 33]);
        let reals = super::sorted(vec![f64::NAN, 1.0, -0.0, 0.0]);
        assert_eq!(format!("{reals:?}"), "[-0.0, 0.0, 1.0, NaN]");
    }
}
