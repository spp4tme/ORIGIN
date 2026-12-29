//! Ce qu'un programme NOVA moderne emploie pendant son exécution : fautes, nombres, textes,
//! lecture par lignes et dictionnaires.
//!
//! Ce fichier ne dépend que de la bibliothèque standard de Rust et de `counts.rs`. L'interpréteur
//! s'en sert, et `nova build` le joint tel quel au programme qu'il produit.

use std::fmt::{self, Display, Write as _};
use std::io::{self, Read};
use std::ops::Range;

use super::counts::{self, Count};

/// Raison pour laquelle un programme s'arrête. Le code est celui de `docs/NOVA-NEXT.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub code: &'static str,
    pub message: String,
}

impl Fault {
    /// Conseil qui l'accompagne, ou rien.
    pub fn help(&self) -> &'static str {
        match self.code {
            "N501" => "les entiers ont une taille fixe : int va de -2^63 à 2^63 - 1",
            "N502" => "contrôlez le diviseur avant de diviser, par exemple avec when",
            "N503" if self.message.starts_with("clé") => {
                "cherchez-la avec has, ou lisez-la avec get, qui donne none si elle est absente"
            }
            "N503" => "la première case a le numéro 0, comparez l'indice à .length",
            "N504" => "contrôlez la valeur avant de la convertir",
            "N505" => "une règle qui s'appelle elle-même doit s'arrêter plus tôt",
            "N506" => "examinez cet échec avec inspect, ou donnez une valeur avec otherwise",
            "N509" => "ce que le programme tenait pour vrai ne l'est pas ici, cherchez pourquoi",
            "B301" => "si le calcul doit bien finir, accordez plus d'étapes avec --budget",
            _ => "",
        }
    }
}

/// Valeurs qu'une collection peut contenir, au plus.
pub const MAX_LENGTH: usize = 1 << 28;
/// Octets d'un texte, au plus.
pub const MAX_TEXT: usize = 1 << 30;
/// Règles en cours à la fois quand elles s'appellent elles-mêmes.
pub const MAX_CALLS: usize = 5000;

fn fault(code: &'static str, message: String) -> Fault {
    Fault { code, message }
}

// --- Nombres ---

/// `kind` est le nom du type, comme `int` ou `byte`.
#[cold]
pub fn overflow(left: impl Display, symbol: &str, right: impl Display, kind: &str) -> Fault {
    let limit = match kind {
        "int" => "dépasse 64 bits".to_string(),
        _ => format!("ne tient pas dans {kind}"),
    };
    fault(
        "N501",
        format!("débordement, {left} {symbol} {right} {limit}"),
    )
}

#[cold]
pub fn negation_overflow() -> Fault {
    let message = format!("débordement, l'opposé de {} dépasse 64 bits", i64::MIN);
    fault("N501", message)
}

#[cold]
pub fn division_by_zero(left: impl Display, symbol: &str) -> Fault {
    fault("N502", format!("division par zéro, {left} {symbol} 0"))
}

#[cold]
pub fn missing_cell(index: i64, length: usize) -> Fault {
    let message = match length {
        0 => format!("case {index} absente, cette liste est vide"),
        _ => format!("case {index} absente, cette liste en a {length}"),
    };
    fault("N503", message)
}

#[cold]
pub fn missing_key(key: &str) -> Fault {
    fault("N503", format!("clé {key} absente de ce dictionnaire"))
}

/// Partie demandée hors d'une liste ou d'un texte.
#[cold]
pub fn missing_part(start: i64, end: i64, length: usize) -> Fault {
    fault(
        "N503",
        format!("partie de {start} à {end} absente, longueur {length}"),
    )
}

#[cold]
pub fn out_of_type(value: impl Display, kind: &str) -> Fault {
    fault("N504", format!("{value} ne tient pas dans {kind}"))
}

#[cold]
pub fn wrong_shift(count: i64, bits: u32) -> Fault {
    let last = bits - 1;
    fault(
        "N504",
        format!("décalage de {count}, entre 0 et {last} attendu"),
    )
}

#[cold]
pub fn wrong_length(count: i64, limit: usize) -> Fault {
    fault(
        "N504",
        format!("longueur {count}, entre 0 et {limit} attendue"),
    )
}

#[cold]
pub fn too_many_calls() -> Fault {
    let message = format!("plus de {MAX_CALLS} règles en cours à la fois");
    fault("N505", message)
}

/// Échec rendu par `try` alors que plus rien ne peut le traiter.
#[cold]
pub fn unhandled(reason: &str) -> Fault {
    fault("N506", format!("échec non traité : {reason}"))
}

#[cold]
pub fn unreadable(reason: impl Display) -> Fault {
    fault("N507", format!("lecture impossible : {reason}"))
}

#[cold]
pub fn cut_character(rank: i64) -> Fault {
    fault("N508", format!("le rang {rank} coupe un caractère"))
}

/// Condition écrite avec « expect » et qui n'est pas remplie.
#[cold]
pub fn unmet(reason: &str) -> Fault {
    fault("N509", format!("condition non remplie : {reason}"))
}

/// Longueur demandée, si elle est permise.
pub fn length_of(count: i64, limit: usize) -> Result<usize, Fault> {
    let length = usize::try_from(count)
        .ok()
        .filter(|length| *length <= limit);
    length.ok_or_else(|| wrong_length(count, limit))
}

/// Partie demandée d'une suite de `length` valeurs.
pub fn part_of(start: i64, end: i64, length: usize) -> Result<Range<usize>, Fault> {
    let part = usize::try_from(start).ok().zip(usize::try_from(end).ok());
    let part = part.filter(|(start, end)| start <= end && *end <= length);
    part.map(|(start, end)| start..end)
        .ok_or_else(|| missing_part(start, end, length))
}

/// Entier le plus proche dans le sens choisi, s'il tient sur 64 bits.
pub fn whole(value: f64) -> Result<i64, Fault> {
    // -2^63 a un réel exact, 2^63 aussi : le second est le premier à ne pas convenir.
    let limit = 9_223_372_036_854_775_808.0;
    if value >= -limit && value < limit {
        Ok(value as i64)
    } else {
        Err(out_of_type(Shown(value), "int"))
    }
}

/// Entier le plus proche, les demis s'éloignant de zéro.
pub fn round(value: f64) -> Result<i64, Fault> {
    whole(value.round())
}

/// Écriture d'un réel : la plus courte qui redonne exactement la même valeur, toujours avec un
/// point ou un exposant.
pub struct Shown<T>(pub T);

impl Display for Shown<f64> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            value if value.is_nan() => formatter.write_str("nan"),
            value if value.is_infinite() && value > 0.0 => formatter.write_str("infinite"),
            value if value.is_infinite() => formatter.write_str("-infinite"),
            value => write!(formatter, "{value:?}"),
        }
    }
}

impl Display for Shown<f32> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_finite() {
            write!(formatter, "{:?}", self.0)
        } else {
            Shown(f64::from(self.0)).fmt(formatter)
        }
    }
}

/// Réel écrit avec ce nombre de chiffres après le point, 0 à 100.
pub fn fixed(value: f64, digits: i64) -> Result<String, Fault> {
    let mut text = String::new();
    push_fixed(&mut text, value, digits)?;
    Ok(text)
}

/// De même, à la fin d'un texte en cours d'écriture.
pub fn push_fixed(target: &mut String, value: f64, digits: i64) -> Result<(), Fault> {
    let digits = length_of(digits, 100)?;
    if !value.is_finite() {
        let _ = write!(target, "{}", Shown(value));
    } else if !push_short(target, value, digits) {
        let _ = write!(target, "{value:.digits$}");
    }
    Ok(())
}

/// Ce qu'écrirait la bibliothèque de Rust, par un calcul entier exact et bien plus court. Faux,
/// sans rien écrire, si le nombre n'y tient pas.
fn push_short(target: &mut String, value: f64, digits: usize) -> bool {
    let bits = value.to_bits();
    // La valeur est `mantissa / 2^shift`.
    let mantissa = u128::from(bits & ((1 << 52) - 1) | 1 << 52);
    let shift = 1075 - (bits >> 52 & 0x7ff) as i64;
    let is_zero = bits << 1 == 0;
    if digits > 19 || !(is_zero || (1..=120).contains(&shift)) {
        return false;
    }
    let mut rounded = 0;
    if !is_zero {
        let scaled = mantissa * 10_u128.pow(digits as u32);
        let half = 1_u128 << (shift - 1);
        let rest = scaled & (2 * half - 1);
        rounded = scaled >> shift;
        // Au milieu exact, le dernier chiffre devient pair.
        rounded += u128::from(rest > half || (rest == half && rounded % 2 == 1));
    }
    let Ok(mut rest) = u64::try_from(rounded) else {
        return false;
    };
    let mut buffer = [0; 24];
    let mut at = buffer.len();
    let mut written = 0;
    while rest > 0 || written <= digits {
        if written == digits && digits > 0 {
            at -= 1;
            buffer[at] = b'.';
        }
        at -= 1;
        buffer[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        written += 1;
    }
    if value.is_sign_negative() {
        target.push('-');
    }
    target.push_str(std::str::from_utf8(&buffer[at..]).unwrap_or_default());
    true
}

// --- Textes ---

/// Entier écrit en décimal, avec un signe `-` s'il est négatif. Rien d'autre n'est accepté.
pub fn decimal(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let digits = bytes.strip_prefix(b"-").unwrap_or(bytes);
    // Dix-huit chiffres tiennent toujours. Au-delà, la bibliothèque de Rust juge.
    if digits.is_empty() || digits.len() > 18 {
        let is_written = !digits.is_empty() && digits.iter().all(u8::is_ascii_digit);
        return text.parse().ok().filter(|_| is_written);
    }
    let mut value = 0;
    for byte in digits {
        let digit = byte.wrapping_sub(b'0');
        if digit > 9 {
            return None;
        }
        value = value * 10 + i64::from(digit);
    }
    Some(if digits.len() < bytes.len() {
        -value
    } else {
        value
    })
}

/// Réel écrit avec des chiffres, un point et un exposant facultatifs, s'il est fini.
pub fn decimal_real(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_written = digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.ends_with(|c: char| c.is_ascii_digit())
        && !digits.contains("e.")
        && !digits.contains(".e")
        && digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'-' | b'+'));
    let value = text.parse::<f64>().ok().filter(|_| is_written)?;
    value.is_finite().then_some(value)
}

/// Partie d'un texte, d'après des rangs d'octets.
pub fn slice(text: &str, start: i64, end: i64) -> Result<&str, Fault> {
    let part = part_of(start, end, text.len())?;
    for (rank, at) in [(start, part.start), (end, part.end)] {
        if !text.is_char_boundary(at) {
            return Err(cut_character(rank));
        }
    }
    Ok(&text[part])
}

/// Rang du premier octet où se trouve `part`.
pub fn find(text: &str, part: &str) -> Option<usize> {
    match part.as_bytes() {
        [byte] => find_byte(text.as_bytes(), *byte),
        _ => text.find(part),
    }
}

/// Rang de cet octet. Huit octets sont comparés à la fois.
#[inline]
pub fn find_byte(bytes: &[u8], wanted: u8) -> Option<usize> {
    const LOW: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let pattern = u64::from(wanted) * LOW;
    let mut rest = bytes;
    while let Some((block, after)) = rest.split_first_chunk::<8>() {
        let difference = u64::from_le_bytes(*block) ^ pattern;
        // Un octet nul de la différence donne le premier bit à 1.
        let zeros = difference.wrapping_sub(LOW) & !difference & HIGH;
        if zeros != 0 {
            return Some(bytes.len() - rest.len() + zeros.trailing_zeros() as usize / 8);
        }
        rest = after;
    }
    let found = rest.iter().position(|byte| *byte == wanted);
    found.map(|rank| bytes.len() - rest.len() + rank)
}

/// Ce qui précède et ce qui suit la première apparition de `part`.
pub fn cut<'t>(text: &'t str, part: &str) -> Option<(&'t str, &'t str)> {
    let at = find(text, part)?;
    Some((&text[..at], &text[at + part.len()..]))
}

/// Parties d'un texte entre deux apparitions de `part`. Un séparateur vide ne coupe rien.
pub fn split<'t>(text: &'t str, part: &str) -> Vec<&'t str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !part.is_empty() {
        let Some((before, after)) = cut(rest, part) else {
            break;
        };
        parts.push(before);
        rest = after;
    }
    parts.push(rest);
    parts
}

/// Texte où chaque apparition de `part` devient `other`. Un texte vide n'apparaît nulle part.
pub fn replace(text: &str, part: &str, other: &str) -> String {
    match part.is_empty() {
        true => text.to_string(),
        false => text.replace(part, other),
    }
}

/// Texte fait de ces points de code, s'ils désignent tous un caractère.
pub fn from_codes(codes: impl Iterator<Item = i64>) -> Option<String> {
    let characters = codes.map(|code| u32::try_from(code).ok().and_then(char::from_u32));
    characters.collect()
}

/// Texte sans les espaces, tabulations et fins de ligne qui l'entourent.
pub fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\r', '\n'])
}

/// Espaces à ajouter pour atteindre cette largeur, comptée en caractères.
pub fn padding(text: &str, width: i64) -> Result<String, Fault> {
    let width = length_of(width, MAX_TEXT)?;
    Ok(" ".repeat(width.saturating_sub(text.chars().count())))
}

pub fn repeat(text: &str, count: i64) -> Result<String, Fault> {
    let limit = MAX_TEXT / text.len().max(1);
    Ok(text.repeat(length_of(count, limit)?))
}

/// Ajoute un texte tel qu'il s'écrit dans un source, entre guillemets.
pub fn write_quoted(text: &str, target: &mut String) {
    target.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' | '{' | '}' => target.extend(['\\', c]),
            '\n' => target.push_str("\\n"),
            '\r' => target.push_str("\\r"),
            '\t' => target.push_str("\\t"),
            c if is_hidden(c) => {
                let _ = write!(target, "\\u{{{:x}}}", c as u32);
            }
            c => target.push(c),
        }
    }
    target.push('"');
}

/// Vrai si le caractère peut faire afficher autre chose que ce qui est écrit : commande de
/// terminal, séparateur de ligne ou marque de direction.
pub fn is_hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Vrai si ce texte s'affiche tel quel, sur une seule ligne et sans rien commander au terminal.
pub fn is_printable(text: &str) -> bool {
    is_plain(text.as_bytes()) || !text.chars().any(is_hidden)
}

/// Vrai si chaque octet est un signe ASCII visible ou un espace. Huit à la fois.
fn is_plain(bytes: &[u8]) -> bool {
    const LOW: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    // Avec les bits hauts nuls, ces sommes ne débordent pas d'un octet sur le suivant.
    let is_plain = |word: u64| {
        let above = word | word.wrapping_add(LOW);
        let below = !(word | HIGH).wrapping_sub(0x20 * LOW);
        (word | above | below) & HIGH == 0
    };
    let mut chunks = bytes.chunks_exact(8);
    let blocks = chunks.by_ref().all(|chunk| {
        let mut word = [0; 8];
        word.copy_from_slice(chunk);
        is_plain(u64::from_le_bytes(word))
    });
    let mut rest = chunks.remainder().iter();
    blocks && rest.all(|byte| (0x20..0x7F).contains(byte))
}

/// Ajoute une ligne qui ne peut rien commander au terminal : chaque caractère caché devient
/// un point.
pub fn write_line(text: &str, target: &mut Vec<u8>) {
    // Les octets de texte ordinaire sont copiés d'un bloc.
    if is_printable(text) {
        target.extend_from_slice(text.as_bytes());
    } else {
        let mut buffer = [0; 4];
        for c in text.chars() {
            let c = if is_hidden(c) { '·' } else { c };
            target.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
        }
    }
    target.push(b'\n');
}

// --- Lecture par lignes ---

/// Raison d'un échec du système, en peu de mots.
pub fn reason(error: &io::Error) -> String {
    use io::ErrorKind::*;
    let known = match error.kind() {
        NotFound => "introuvable",
        PermissionDenied => "accès refusé",
        AlreadyExists => "existe déjà",
        NotADirectory => "n'est pas un dossier",
        IsADirectory => "est un dossier",
        DirectoryNotEmpty => "n'est pas vide",
        StorageFull => "plus de place",
        ReadOnlyFilesystem => "en lecture seule",
        InvalidInput => "nom incorrect",
        ConnectionRefused => "connexion refusée",
        ConnectionReset | ConnectionAborted | BrokenPipe | NotConnected => "connexion coupée",
        AddrInUse => "port déjà pris",
        TimedOut | WouldBlock => "délai dépassé",
        _ => return error.to_string(),
    };
    known.to_string()
}

/// Une ligne lue, ou la raison pour laquelle elle ne convient pas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row<'l> {
    /// Son texte, fin de ligne exclue.
    Line(&'l str),
    /// La ligne est là, mais elle est incorrecte. La lecture continue après elle.
    Broken(&'static str),
    /// La lecture elle-même a échoué. Rien ne la suit.
    Unreadable(String),
}

const TOO_LONG: Row<'static> = Row::Broken("ligne trop longue");
const NOT_UTF8: Row<'static> = Row::Broken("UTF-8 incorrect");

/// Lit une source ligne par ligne, sans en garder plus qu'une à la fois.
#[derive(Debug, Default)]
pub struct Lines {
    chunk: Chunk,
    /// Début de la partie qui n'a pas encore été rendue.
    start: usize,
    /// Début d'un caractère dont la suite n'est pas encore lue.
    tail: Vec<u8>,
    is_over: bool,
}

/// Octets lus en une fois. Ils sont contrôlés ensemble, bien plus vite que ligne par ligne.
#[derive(Debug)]
enum Chunk {
    Text(String),
    /// Un octet au moins est incorrect : chaque ligne est alors contrôlée à part.
    Bytes(Vec<u8>),
}

impl Default for Chunk {
    fn default() -> Self {
        Chunk::Bytes(Vec::new())
    }
}

/// Octets demandés à la fois.
const CHUNK: usize = 1 << 16;

impl Lines {
    /// Prochaine ligne, ou rien à la fin. `limit` borne ses octets, fin de ligne exclue : une
    /// ligne plus longue est passée en entier sans être gardée.
    pub fn row(&mut self, source: &mut impl Read, limit: usize) -> Option<Row<'_>> {
        let line = match self.line(source, limit) {
            Ok(line) => line?,
            Err(error) => {
                *self = Lines {
                    is_over: true,
                    ..Lines::default()
                };
                return Some(Row::Unreadable(reason(&error)));
            }
        };
        counts::add(Count::Line, line.as_ref().map_or(0, Range::len));
        Some(match (line, &self.chunk) {
            (Some(line), _) if line.len() > limit => TOO_LONG,
            (Some(line), Chunk::Text(text)) => Row::Line(&text[line]),
            (Some(line), Chunk::Bytes(bytes)) => {
                std::str::from_utf8(&bytes[line]).map_or(NOT_UTF8, Row::Line)
            }
            (None, _) => TOO_LONG,
        })
    }

    /// Place de la prochaine ligne parmi les octets lus, ou `Some(None)` si elle est trop
    /// longue.
    fn line(
        &mut self,
        source: &mut impl Read,
        limit: usize,
    ) -> io::Result<Option<Option<Range<usize>>>> {
        let mut searched = 0;
        let mut is_too_long = false;
        loop {
            let bytes = match &self.chunk {
                Chunk::Text(text) => text.as_bytes(),
                Chunk::Bytes(bytes) => bytes,
            };
            let (start, end) = (self.start, bytes.len());
            if let Some(length) = find_byte(&bytes[start + searched..], b'\n') {
                let end = start + searched + length;
                let is_windows = bytes[start..end].last() == Some(&b'\r');
                self.start = end + 1;
                let line = start..end - usize::from(is_windows);
                return Ok(Some((!is_too_long).then_some(line)));
            }
            searched = end - start;
            if self.is_over {
                self.start = end;
                let is_empty = searched == 0 && !is_too_long;
                return Ok((!is_empty).then(|| (!is_too_long).then_some(start..end)));
            }
            // Un retour chariot peut encore suivre le dernier octet permis. Le dernier octet lu
            // est gardé : il décide si la fin de ligne est celle de Windows.
            if searched > limit.saturating_add(1) {
                is_too_long = true;
                self.start = end;
                searched = 0;
            }
            self.fill(source)?;
        }
    }

    /// Lit la suite, après avoir ramené ce qui reste au début.
    fn fill(&mut self, source: &mut impl Read) -> io::Result<()> {
        let mut bytes = match std::mem::take(&mut self.chunk) {
            Chunk::Text(text) => text.into_bytes(),
            Chunk::Bytes(bytes) => bytes,
        };
        bytes.drain(..self.start);
        self.start = 0;
        bytes.append(&mut self.tail);
        let end = bytes.len();
        counts::add(Count::Moved, end);
        bytes.resize(end + CHUNK, 0);
        let count = loop {
            match source.read(&mut bytes[end..]) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                count => break count,
            }
        };
        bytes.truncate(end + *count.as_ref().unwrap_or(&0));
        counts::add(Count::Received, bytes.len() - end);
        self.is_over = matches!(count, Ok(0));
        self.chunk = String::from_utf8(bytes).map_or_else(
            |error| {
                let place = error.utf8_error();
                let mut bytes = error.into_bytes();
                if self.is_over || place.error_len().is_some() {
                    return Chunk::Bytes(bytes);
                }
                // La lecture s'est arrêtée au milieu d'un caractère.
                self.tail = bytes.split_off(place.valid_up_to());
                String::from_utf8(bytes)
                    .map_or_else(|error| Chunk::Bytes(error.into_bytes()), Chunk::Text)
            },
            Chunk::Text,
        );
        count.map(drop)
    }
}

// --- Dictionnaires ---

/// Valeur qui peut servir de clé.
pub trait Key: Eq {
    fn hash(&self) -> u64;
}

/// Mélange une valeur de plus. Le résultat est le même à chaque exécution.
#[inline]
pub fn mix(hash: u64, value: u64) -> u64 {
    let product = u128::from(hash ^ value) * 0x9E37_79B9_7F4A_7C15;
    (product as u64) ^ ((product >> 64) as u64)
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = mix(0x51_7CC1_B727_220A, bytes.len() as u64);
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        let mut word = [0; 8];
        word.copy_from_slice(chunk);
        hash = mix(hash, u64::from_le_bytes(word));
    }
    let mut word = [0; 8];
    let rest = chunks.remainder();
    word[..rest.len()].copy_from_slice(rest);
    mix(hash, u64::from_le_bytes(word))
}

impl Key for i64 {
    #[inline]
    fn hash(&self) -> u64 {
        mix(0x2127_599B_F432_5C37, *self as u64)
    }
}

/// Dictionnaire qui garde l'ordre des ajouts : son parcours est toujours le même.
///
/// Les couples sont rangés à la suite. Une table à part donne leur rang d'après leur clé.
#[derive(Clone, Debug)]
pub struct Table<K, V> {
    entries: Vec<Entry<K, V>>,
    /// Rang d'un couple, plus un, ou 0 pour une place libre. Sa taille est une puissance de 2.
    slots: Vec<u32>,
    /// Couples encore présents.
    length: usize,
}

#[derive(Clone, Debug)]
struct Entry<K, V> {
    hash: u64,
    /// Absent une fois le couple retiré.
    pair: Option<(K, V)>,
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Table {
            entries: Vec::new(),
            slots: Vec::new(),
            length: 0,
        }
    }
}

impl<K: Key, V> Table<K, V> {
    pub fn len(&self) -> usize {
        self.length
    }

    /// Place de cette clé parmi `slots`, et le rang de son couple si elle est présente.
    fn seek(&self, hash: u64, key: &K) -> (usize, Option<usize>) {
        let mask = self.slots.len() - 1;
        let mut slot = hash as usize & mask;
        loop {
            let Some(rank) = (self.slots[slot] as usize).checked_sub(1) else {
                return (slot, None);
            };
            let entry = &self.entries[rank];
            if entry.hash == hash && matches!(&entry.pair, Some((known, _)) if known == key) {
                return (slot, Some(rank));
            }
            slot = (slot + 1) & mask;
        }
    }

    fn rank(&self, key: &K) -> Option<usize> {
        if self.length == 0 {
            return None;
        }
        self.seek(key.hash(), key).1
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        let rank = self.rank(key)?;
        self.entries[rank].pair.as_ref().map(|(_, value)| value)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let rank = self.rank(key)?;
        self.entries[rank].pair.as_mut().map(|(_, value)| value)
    }

    /// Ajoute ce couple, ou remplace la valeur de cette clé. Renvoie l'ancienne.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        // Au plus trois places sur quatre sont prises.
        if (self.entries.len() + 1) * 4 > self.slots.len() * 3 {
            self.rebuild();
        }
        let hash = key.hash();
        let (slot, rank) = self.seek(hash, &key);
        if let Some(rank) = rank {
            let known = self.entries[rank].pair.as_mut();
            return known.map(|(_, known)| std::mem::replace(known, value));
        }
        self.entries.push(Entry {
            hash,
            pair: Some((key, value)),
        });
        self.slots[slot] = self.entries.len() as u32;
        self.length += 1;
        None
    }

    /// Oublie les couples retirés et refait la table des rangs, assez grande pour la suite.
    fn rebuild(&mut self) {
        self.entries.retain(|entry| entry.pair.is_some());
        let size = ((self.length + 1) * 2).next_power_of_two().max(8);
        self.slots.clear();
        self.slots.resize(size, 0);
        for (rank, entry) in self.entries.iter().enumerate() {
            let mut slot = entry.hash as usize & (size - 1);
            while self.slots[slot] != 0 {
                slot = (slot + 1) & (size - 1);
            }
            self.slots[slot] = rank as u32 + 1;
        }
    }

    /// Retire cette clé et rend sa valeur. L'ordre des autres ne change pas.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let rank = self.rank(key)?;
        self.length -= 1;
        let (_, value) = self.entries[rank].pair.take()?;
        if self.length == 0 {
            self.clear();
        }
        Some(value)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.slots.clear();
        self.length = 0;
    }

    /// Couples dans l'ordre des ajouts.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        let pairs = self.entries.iter().filter_map(|entry| entry.pair.as_ref());
        pairs.map(|(key, value)| (key, value))
    }
}

/// Deux dictionnaires sont égaux s'ils ont les mêmes couples, dans n'importe quel ordre.
impl<K: Key, V: PartialEq> PartialEq for Table<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.length == other.length
            && self
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une source qui ne donne que `size` octets à la fois.
    struct Slow<'d> {
        data: &'d [u8],
        size: usize,
    }

    impl Read for Slow<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.size.min(self.data.len()).min(buffer.len());
            buffer[..count].copy_from_slice(&self.data[..count]);
            self.data = &self.data[count..];
            Ok(count)
        }
    }

    fn rows(data: &[u8], size: usize, limit: usize) -> Vec<Result<String, &'static str>> {
        let (mut lines, mut source) = (Lines::default(), Slow { data, size });
        let mut rows = Vec::new();
        while let Some(row) = lines.row(&mut source, limit) {
            rows.push(match row {
                Row::Line(line) => Ok(line.to_string()),
                Row::Broken(reason) => Err(reason),
                Row::Unreadable(reason) => panic!("{reason}"),
            });
        }
        rows
    }

    #[test]
    fn lines_do_not_depend_on_how_the_source_is_cut() {
        let long = "ligne trop longue";
        let data = "été\r\n\nabcdef\r\nabcdefg\r\n\u{0}fin".as_bytes();
        let expected = [
            Ok("été".to_string()),
            Ok(String::new()),
            Ok("abcdef".to_string()),
            Err(long),
            Ok("\u{0}fin".to_string()),
        ];
        for size in 1..=data.len() {
            assert_eq!(rows(data, size, 6), expected, "tranches de {size}");
        }
        for size in [1, 2, 7, 100_000] {
            assert_eq!(rows(b"", size, 6), []);
            assert_eq!(rows(b"\n", size, 6), [Ok(String::new())]);
            assert_eq!(rows(b"a\xFF\nb", size, 6)[0], Err("UTF-8 incorrect"));
            assert_eq!(rows(b"a\r", size, 6), [Ok("a\r".to_string())]);
            let endless = vec![b'x'; 200_000];
            assert_eq!(rows(&endless, size.max(7), 6), [Err(long)]);
        }
        // La limite ne compte pas la fin de ligne.
        let exact = [vec![b'a'; 70_000], b"\r\nb\n".to_vec()].concat();
        for size in [1000, 70_001, 1 << 20] {
            assert!(rows(&exact, size, 70_000)[0].is_ok(), "{size}");
            assert_eq!(rows(&exact, size, 69_999)[0], Err(long), "{size}");
            assert_eq!(rows(&exact, size, 69_999)[1], Ok("b".to_string()), "{size}");
        }
    }

    #[test]
    fn a_source_that_fails_says_it_once() {
        struct Broken(usize);
        impl Read for Broken {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                self.0 = self
                    .0
                    .checked_sub(1)
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                buffer[..3].copy_from_slice(b"a\nb");
                Ok(3)
            }
        }
        let (mut lines, mut source) = (Lines::default(), Broken(1));
        assert_eq!(lines.row(&mut source, 9), Some(Row::Line("a")));
        // Le début de ligne déjà lu n'est pas donné pour une ligne entière.
        let failure = Row::Unreadable("accès refusé".to_string());
        assert_eq!(lines.row(&mut source, 9), Some(failure));
        assert_eq!(lines.row(&mut source, 9), None);
    }

    #[test]
    fn a_byte_is_found_wherever_it_is() {
        let mut bytes = [0xFF_u8; 40];
        assert_eq!(find_byte(&bytes, b'|'), None);
        for at in (0..bytes.len()).rev() {
            bytes[at] = b'|';
            for start in 0..=at {
                assert_eq!(find_byte(&bytes[start..], b'|'), Some(at - start));
            }
        }
        // La retenue d'un octet ne doit pas en désigner un autre.
        assert_eq!(find_byte(b"\x01\x00\x01\x00\x01\x01\x01\x01", 0), Some(1));
        assert_eq!(find_byte(b"}|", b'|'), Some(1));
        assert_eq!(find_byte(b"}}}}}}}}", b'|'), None);
    }

    #[test]
    fn decimals_have_a_single_writing() {
        for (text, value) in [("0", 0), ("-0", 0), ("007", 7), ("-12", -12)] {
            assert_eq!(decimal(text), Some(value), "{text}");
        }
        assert_eq!(decimal(&i64::MIN.to_string()), Some(i64::MIN));
        for text in [
            "",
            "-",
            "+3",
            " 1",
            "1 ",
            "9223372036854775808",
            "٣",
            "1_0",
            "--1",
        ] {
            assert_eq!(decimal(text), None, "{text}");
        }
        for (text, value) in [
            ("12.5", 12.5),
            ("-3", -3.0),
            ("1e3", 1000.0),
            ("2.5e-1", 0.25),
        ] {
            assert_eq!(decimal_real(text), Some(value), "{text}");
        }
        for text in [
            "", ".", "1.", ".5", "inf", "NaN", "1e999", "1.e3", "0x1", "+1", "1e",
        ] {
            assert_eq!(decimal_real(text), None, "{text}");
        }
    }

    #[test]
    fn reals_show_a_point_or_an_exponent() {
        for (value, text) in [
            (12.0, "12.0"),
            (0.1, "0.1"),
            (-0.0, "-0.0"),
            (1e16, "1e16"),
            (f64::NAN, "nan"),
            (f64::NEG_INFINITY, "-infinite"),
        ] {
            assert_eq!(Shown(value).to_string(), text);
        }
        assert_eq!(Shown(0.1_f32).to_string(), "0.1");
        assert_eq!(fixed(2.5, 2).as_deref(), Ok("2.50"));
        // Le calcul court et celui de Rust, sur des milieux exacts et des valeurs quelconques.
        let mut bits: u64 = 0x9e37_79b9_7f4a_7c15;
        for turn in 0..20_000_i64 {
            bits ^= bits << 13;
            bits ^= bits >> 7;
            bits ^= bits << 17;
            let small = f64::from_bits(bits & !(0x7ff << 52) | (1003 + bits % 60) << 52);
            let half = (turn - 10_000) as f64 / 16.0;
            for value in [f64::from_bits(bits), small, half, -0.0] {
                let digits = (bits >> 40) as usize % 24;
                let expected = match value.is_finite() {
                    true => format!("{value:.digits$}"),
                    false => Shown(value).to_string(),
                };
                assert_eq!(fixed(value, digits as i64), Ok(expected), "{value:?}");
            }
        }
        assert_eq!(whole(-9.3e18), Err(out_of_type("-9.3e18", "int")));
        assert_eq!(whole(-9_223_372_036_854_775_808.0), Ok(i64::MIN));
        assert_eq!((round(2.5), round(-2.5)), (Ok(3), Ok(-3)));
        assert!(whole(f64::NAN).is_err());
    }

    #[test]
    fn a_table_keeps_the_order_of_insertion() {
        let mut table = Table::default();
        for key in 0..1000_i64 {
            assert_eq!(table.insert(key * 64, key), None);
        }
        for key in (0..1000).step_by(3) {
            assert_eq!(table.remove(&(key * 64)), Some(key));
            assert_eq!(table.get(&(key * 64)), None);
        }
        assert_eq!(table.insert(64, -1), Some(1));
        assert_eq!(table.insert(0, 7), None);
        let keys: Vec<i64> = table.iter().map(|(key, _)| key / 64).collect();
        let mut expected: Vec<i64> = (0..1000).filter(|key| key % 3 != 0).collect();
        expected.push(0);
        assert_eq!(keys, expected);
        assert_eq!(table.len(), expected.len());
        *table.get_mut(&64).expect("clé présente") = 1;
        assert_eq!(table.get(&64), Some(&1));

        let mut other = Table::default();
        for key in expected.iter().rev() {
            other.insert(key * 64, if *key == 0 { 7 } else { *key });
        }
        assert_eq!(table, other);
        other.insert(-1, 0);
        assert_ne!(table, other);
    }

    #[test]
    fn a_line_never_commands_the_terminal() {
        let mut target = Vec::new();
        write_line("a\u{1b}[31m\u{202e}b\té", &mut target);
        assert_eq!(String::from_utf8(target).as_deref(), Ok("a·[31m·b·é\n"));
        let mut quoted = String::new();
        write_quoted("\"é\" \\ {\n\u{1b}", &mut quoted);
        assert_eq!(quoted, r#""\"é\" \\ \{\n\u{1b}""#);
    }
}
