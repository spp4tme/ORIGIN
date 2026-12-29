//! Ce qu'emploie un programme NOVA traduit en code natif, en plus de `runtime.rs`.
//!
//! `nova build` joint ce fichier tel quel au programme qu'il produit. Chaque opération y a le
//! même sens que dans l'interpréteur de référence. Un `site` désigne un endroit du source : il
//! ne sert qu'au moment d'une faute, loin du chemin habituel.

use std::borrow::Borrow;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io;
use std::rc::Rc;

use super::counts::{self, Count};
use super::platform;
use super::runtime::{self as rt, Fault, Key, Lines, MAX_LENGTH, Row, Table, mix};
use super::services::{Answer, Event, Mode, Rows, Services};
use super::texts::{Text, Written, digits, push_int, push_real, push_real32};

// --- Début, fautes et fin ---

/// Rang du fichier, ligne et colonne.
pub type Site = (u16, u32, u32);

/// Endroits des fautes possibles et noms des fichiers.
type Places = (&'static [Site], &'static [&'static str]);

thread_local! {
    static PLACES: Cell<Places> = const { Cell::new((&[], &[])) };
    /// Dernier geste d'un programme qui a employé le réseau.
    static LAST: Cell<Option<fn()>> = const { Cell::new(None) };
}

/// Premier geste du programme.
pub fn begin(sites: &'static [Site], files: &'static [&'static str]) {
    PLACES.set((sites, files));
    CONSOLE.with_borrow_mut(|console| {
        console.output.clear();
        console.lines = Lines::default();
        console.line = 0;
        console.is_interactive = platform::is_interactive();
    });
    LAST.set(None);
}

/// Affiche ce qui attend et finit normalement.
pub fn finish() {
    flush();
    if let Some(last) = LAST.get() {
        last();
    }
    if counts::IS_ON {
        let _ = platform::write_error(counts::report().as_bytes());
    }
}

pub fn exit(code: i64, site: u32) -> ! {
    match u8::try_from(code) {
        Ok(code) => {
            finish();
            platform::exit(code)
        }
        Err(_) => stop(rt::out_of_type(code, "byte"), site),
    }
}

#[cold]
#[inline(never)]
pub fn stop(fault: Fault, site: u32) -> ! {
    finish();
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
    /// Dernière ligne lue. Sa place ressert si le programme n'en a rien gardé.
    text: Rc<String>,
    /// Vrai si quelqu'un lit la sortie à mesure : rien n'y attend alors.
    is_interactive: bool,
}

thread_local! {
    static CONSOLE: RefCell<Console> = RefCell::new(Console {
        output: Vec::with_capacity(OUTPUT_BYTES + 4096),
        lines: Lines::default(),
        line: 0,
        text: Rc::default(),
        is_interactive: false,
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
        if console.is_interactive || console.output.len() >= OUTPUT_BYTES {
            drain(&mut console.output);
        }
    });
}

/// Affiche une ligne.
pub fn show(text: &(impl Written + ?Sized)) {
    with_output(|output| rt::write_line(text.text(), output));
}

pub fn show_int(value: i64) {
    with_output(|output| {
        let mut buffer = [0; 20];
        output.extend_from_slice(digits(value, &mut buffer).as_bytes());
        output.push(b'\n');
    });
}

/// `console.write` : un texte tel quel, sans fin de ligne.
pub fn write(text: &(impl Written + ?Sized)) {
    with_output(|output| output.extend_from_slice(text.bytes()));
}

pub fn warn(text: &(impl Written + ?Sized)) {
    let mut line = Vec::new();
    rt::write_line(text.text(), &mut line);
    write_error_bytes(&line);
}

pub fn write_error(text: &(impl Written + ?Sized)) {
    write_error_bytes(text.bytes());
}

fn write_error_bytes(bytes: &[u8]) {
    flush();
    if let Err(error) = platform::write_error(bytes) {
        output_failed(&error);
    }
}

/// Valeurs lues une par une.
pub enum Stream {
    Lines,
    Rows(usize),
    /// Fichier, et sa dernière ligne lue, comme pour la console.
    File(Rows, Rc<String>),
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

/// Valeur d'un flux de `row`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read<'t> {
    Line(Text<'t>),
    Broken(Text<'t>),
    Unreadable(Text<'t>),
}

/// `text` est la dernière ligne lue au même endroit.
#[inline(always)]
fn received(row: Row<'_>, text: &mut Rc<String>) -> Read<'static> {
    match row {
        Row::Line(line) => Read::Line(kept(text, line)),
        Row::Broken(reason) => Read::Broken(Text::Static(reason)),
        Row::Unreadable(reason) => Read::Unreadable(Text::Owned(reason)),
    }
}

/// Prochaine ligne de l'entrée et son numéro.
#[inline(always)]
fn next(limit: usize) -> Option<(Read<'static>, u64)> {
    CONSOLE.with_borrow_mut(|console| {
        let row = console.lines.row(&mut Input(&mut console.output), limit)?;
        console.line += 1;
        Some((received(row, &mut console.text), console.line))
    })
}

/// Copie une ligne à la place de la précédente, si plus personne ne la tient.
#[inline(always)]
fn kept(place: &mut Rc<String>, line: &str) -> Text<'static> {
    counts::add(Count::Copied, line.len());
    match Rc::get_mut(place) {
        Some(text) => {
            counts::add(Count::Reused, line.len());
            text.clear();
            text.push_str(line);
        }
        None => {
            counts::add(Count::Left, place.capacity());
            *place = Rc::new(line.to_string());
        }
    }
    Text::Shared(place.clone(), 0, line.len() as u32)
}

/// Prochaine ligne de l'entrée. Une ligne incorrecte arrête le programme.
pub fn next_line(site: u32) -> Option<Text<'static>> {
    match next(MAX_LINE)? {
        (Read::Line(text), _) => Some(text),
        (Read::Broken(reason), line) => {
            let reason = format!("ligne {line}, {}", reason.text());
            stop(rt::unreadable(reason), site)
        }
        (Read::Unreadable(reason), _) => stop(rt::unreadable(reason.text()), site),
    }
}

/// De même pour un flux rendu par une règle.
pub fn next_text(_: &mut Stream, site: u32) -> Option<Text<'static>> {
    next_line(site)
}

/// Prochaine ligne de la console ou d'un fichier, ou la raison pour laquelle elle est incorrecte.
#[inline(always)]
pub fn next_row(stream: &mut Stream, _: u32) -> Option<Read<'static>> {
    let limit = match stream {
        Stream::Lines => MAX_LINE,
        Stream::Rows(limit) => *limit,
        Stream::File(rows, text) => return Some(received(rows.row()?, text)),
    };
    next(limit).map(|(row, _)| row)
}

/// Lignes qu'une boucle est seule à lire. Chacune reste dans le bloc reçu, où elle est prêtée
/// jusqu'à la suivante : rien n'est copié.
pub struct Loan {
    stream: Stream,
    /// Celles de la console, qui les reprend à la fin de la boucle.
    lines: Lines,
    /// Lignes déjà lues.
    line: u64,
}

/// Entrée du programme, pour une boucle qui en tient les lignes.
struct Entry;

impl io::Read for Entry {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        flush();
        platform::read_input(buffer)
    }
}

pub fn lend(stream: Stream) -> Loan {
    let (lines, line) = match stream {
        Stream::File(..) => (Lines::default(), 0),
        _ => CONSOLE.with_borrow_mut(|console| (std::mem::take(&mut console.lines), console.line)),
    };
    Loan {
        stream,
        lines,
        line,
    }
}

impl Loan {
    /// Prochaine ligne, ou la raison pour laquelle elle est incorrecte.
    #[inline(always)]
    pub fn row(&mut self) -> Option<Read<'_>> {
        let row = match &mut self.stream {
            Stream::Lines => self.lines.row(&mut Entry, MAX_LINE)?,
            Stream::Rows(limit) => self.lines.row(&mut Entry, *limit)?,
            Stream::File(rows, _) => rows.row()?,
        };
        self.line += 1;
        Some(match row {
            Row::Line(line) => Read::Line(Text::Lent(line)),
            Row::Broken(reason) => Read::Broken(Text::Static(reason)),
            Row::Unreadable(reason) => Read::Unreadable(Text::Owned(reason)),
        })
    }
}

impl Drop for Loan {
    fn drop(&mut self) {
        if !matches!(self.stream, Stream::File(..)) {
            CONSOLE.with_borrow_mut(|console| {
                console.lines = std::mem::take(&mut self.lines);
                console.line = self.line;
            });
        }
    }
}

pub fn arguments() -> Vec<Text<'static>> {
    platform::arguments().into_iter().map(Text::Owned).collect()
}

pub fn nanoseconds() -> i64 {
    platform::nanoseconds()
}

// --- Fichiers, connexions et attente ---

/// Résultat d'une demande au système, ou la raison de l'échec.
type Said<T> = Result<T, Text<'static>>;

fn said<T>(answer: Answer<T>) -> Said<T> {
    answer.map_err(Text::Owned)
}

/// Octets écrits ou envoyés, une fois que c'est fait.
fn counted(answer: Answer<()>, content: &[u8]) -> Said<i64> {
    said(answer).map(|()| content.len() as i64)
}

pub fn sleep(milliseconds: i64) {
    flush();
    platform::with_services(|services| services.sleep(milliseconds));
}

pub fn file_kind(path: &str) -> i64 {
    platform::with_services(|services| services.file_kind(path))
}

pub fn file_size(path: &str) -> Said<i64> {
    said(platform::with_services(|services| services.file_size(path)))
}

pub fn file_read(path: &str, limit: i64, site: u32) -> Said<Vec<u8>> {
    let limit = or_stop(rt::length_of(limit, MAX_LENGTH), site);
    said(platform::with_services(|services| {
        services.file_read(path, limit)
    }))
}

pub fn file_rows(path: &str, limit: i64, site: u32) -> Stream {
    let limit = or_stop(rt::length_of(limit, MAX_LENGTH), site);
    let source = platform::with_services(|services| services.file_open(path));
    Stream::File(Rows::new(source, limit), Rc::default())
}

pub fn file_same(path: &str, other: &str) -> bool {
    platform::with_services(|services| services.file_same(path, other))
}

pub fn file_write(path: &str, content: &[u8], mode: i64) -> Said<i64> {
    let mode = Mode::of(mode);
    let written = platform::with_services(|services| services.file_write(path, content, mode));
    counted(written, content)
}

pub fn file_move(path: &str, target: &str) -> Said<i64> {
    let moved = platform::with_services(|services| services.file_move(path, target));
    said(moved).map(|()| 0)
}

pub fn file_remove(path: &str) -> Said<i64> {
    let removed = platform::with_services(|services| services.file_remove(path));
    said(removed).map(|()| 0)
}

pub fn folder_list(path: &str, limit: i64, site: u32) -> Said<Vec<Text<'static>>> {
    let limit = or_stop(rt::length_of(limit, MAX_LENGTH), site);
    let names = platform::with_services(|services| services.folder_list(path, limit));
    said(names).map(|names| names.into_iter().map(Text::Owned).collect())
}

pub fn folder_create(path: &str) -> Said<bool> {
    said(platform::with_services(|services| {
        services.folder_create(path)
    }))
}

pub fn folder_temporary(prefix: &str) -> Said<Text<'static>> {
    let path = platform::with_services(|services| services.folder_temporary(prefix));
    said(path).map(Text::Owned)
}

thread_local! {
    /// Dernier événement du réseau.
    static EVENT: RefCell<Event> = const { RefCell::new(Event::Quiet) };
}

/// Le programme emploie le réseau : ses envois devront finir avant lui.
fn connect() {
    LAST.set(Some(|| platform::with_services(Services::finish)));
}

pub fn net_listen(port: i64) -> Said<i64> {
    connect();
    said(platform::with_services(|services| {
        services.net_listen(port)
    }))
}

pub fn net_stop() {
    platform::with_services(Services::net_stop);
}

pub fn net_connect(port: i64, milliseconds: i64) -> Said<i64> {
    connect();
    flush();
    said(platform::with_services(|services| {
        services.net_connect(port, milliseconds)
    }))
}

pub fn net_send(client: i64, content: &[u8]) -> Said<i64> {
    let sent = platform::with_services(|services| services.net_send(client, content));
    counted(sent, content)
}

pub fn net_close(client: i64) {
    platform::with_services(|services| services.net_close(client));
}

/// Attend un événement et rend son genre. Les trois suivantes en donnent le contenu.
pub fn net_next(milliseconds: i64) -> i64 {
    flush();
    let event = platform::with_services(|services| services.net_next(milliseconds));
    let kind = match &event {
        Event::Quiet => 0,
        Event::Opened(_) => 1,
        Event::Received(..) => 2,
        Event::Closed(..) => 3,
    };
    EVENT.set(event);
    kind
}

pub fn net_client() -> i64 {
    EVENT.with_borrow(|event| match event {
        Event::Quiet => 0,
        Event::Opened(client) | Event::Received(client, _) | Event::Closed(client, _) => *client,
    })
}

/// Donne les octets reçus, sans les copier.
pub fn net_content() -> Vec<u8> {
    EVENT.with_borrow_mut(|event| match event {
        Event::Received(_, content) => std::mem::take(content),
        _ => Vec::new(),
    })
}

pub fn net_reason() -> Text<'static> {
    EVENT.with_borrow_mut(|event| match event {
        Event::Closed(_, reason) => Text::Owned(std::mem::take(reason)),
        _ => Text::Static(""),
    })
}

// --- Entiers ---

/// Entier d'une taille fixe. Dépasser cette taille arrête le programme.
pub trait Whole: Copy + PartialEq + std::fmt::Display {
    const NAME: &'static str;
    fn added(self, other: Self) -> Option<Self>;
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
            fn added(self, other: Self) -> Option<Self> {
                self.checked_add(other)
            }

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

    /// Comme `list`, avec la même limite, sans ranger les entiers.
    pub fn counted(self, site: u32) -> impl Iterator<Item = i64> {
        let end = i128::from(self.last) + i128::from(self.is_inclusive);
        let count = (end - i128::from(self.first)).max(0);
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let count = or_stop(rt::length_of(count, MAX_LENGTH), site) as i64;
        (0..count).map(move |rank| self.first + rank)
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
    let found = list.iter().position(|value| value == wanted);
    found.map(|rank| rank as i64)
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

impl Order for Text<'_> {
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

// Étapes réunies en un parcours. Chaque valeur y est prêtée ou donnée par la précédente.

#[inline(always)]
pub fn keep_each<T, I: Iterator<Item: Borrow<T>>>(
    items: I,
    test: impl Fn(&T) -> bool,
) -> impl Iterator<Item = I::Item> {
    items.filter(move |value| test(value.borrow()))
}

#[inline(always)]
pub fn map_each<T, U>(
    items: impl Iterator<Item: Borrow<T>>,
    change: impl Fn(&T) -> U,
) -> impl Iterator<Item = U> {
    items.map(move |value| change(value.borrow()))
}

#[inline(always)]
pub fn reduce_each<T, U>(
    items: impl Iterator<Item: Borrow<T>>,
    start: U,
    step: impl Fn(U, &T) -> U,
) -> U {
    items.fold(start, |total, value| step(total, value.borrow()))
}

/// Total des valeurs. S'il déborde, les étapes d'avant finissent leur parcours : une faute y
/// serait arrivée la première.
#[inline(always)]
pub fn sum_each<T: Whole + Default>(mut items: impl Iterator<Item = T>, site: u32) -> T {
    let mut total = T::default();
    while let Some(value) = items.next() {
        total = match total.added(value) {
            Some(total) => total,
            None => {
                items.for_each(drop);
                overflow(total, "+", value, site)
            }
        };
    }
    total
}

/// Vrai si une valeur passe le test, ou si toutes le passent quand `is_any` est faux. La réponse
/// connue, `is_finished` dit si les étapes d'avant doivent tout de même finir.
#[inline(always)]
pub fn is_met<T>(
    mut items: impl Iterator<Item: Borrow<T>>,
    test: impl Fn(&T) -> bool,
    is_any: bool,
    is_finished: bool,
) -> bool {
    let is_found = items.any(|value| test(value.borrow()) == is_any);
    if is_found && is_finished {
        items.for_each(drop);
    }
    is_found == is_any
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

impl Key for Read<'_> {
    fn hash(&self) -> u64 {
        match self {
            Read::Line(content) => mix(7, content.hash()),
            Read::Broken(reason) => mix(8, reason.hash()),
            Read::Unreadable(reason) => mix(9, reason.hash()),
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
pub fn write_text(value: &Text<'_>, _within: u8, target: &mut String) {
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
