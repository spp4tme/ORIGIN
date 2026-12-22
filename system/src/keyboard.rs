//! Traduction des codes du clavier, avec la disposition française des PC.
//!
//! Le contrôleur donne un code quand une touche s'enfonce, le même plus 0x80 quand elle se
//! relève. Un code précédé de 0xE0 désigne une touche ajoutée après les premiers PC.

/// Ce que l'utilisateur a voulu taper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Sign(char),
    /// Lettre tapée avec Ctrl.
    Control(char),
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// Rangées de touches : code de la première, puis leurs signes seuls, avec Maj et avec
/// AltGr. Une espace signifie qu'il n'y en a pas.
const ROWS: [(u8, [&str; 3]); 5] = [
    (0x02, ["&é\"'(-è_çà)=", "1234567890°+", " ~#{[|`\\^@]}"]),
    (0x10, ["azertyuiop^$", "AZERTYUIOP¨£", "  €        ¤"]),
    (0x1E, ["qsdfghjklmù²", "QSDFGHJKLM% ", ""]),
    (0x2B, ["*wxcvbn,;:!", "µWXCVBN?./§", ""]),
    (EXTRA, ["<", ">", ""]),
];
/// Touche à gauche de W, la seule que le verrouillage des majuscules ignore.
const EXTRA: u8 = 0x56;
/// Touche de l'accent circonflexe et du tréma, qui attendent la lettre à coiffer.
const ACCENTS: u8 = 0x1A;

/// Pavé numérique, à partir du code 0x47 : signes, puis touches sans le verrouillage.
const PAD: u8 = 0x47;
const PAD_SIGNS: &[u8; 13] = b"789-456+1230.";
const PAD_KEYS: [Option<Key>; 13] = [
    Some(Key::Home),
    Some(Key::Up),
    Some(Key::PageUp),
    Some(Key::Sign('-')),
    Some(Key::Left),
    None,
    Some(Key::Right),
    Some(Key::Sign('+')),
    Some(Key::End),
    Some(Key::Down),
    Some(Key::PageDown),
    None,
    Some(Key::Delete),
];

const ACCENTED: [(char, &str, &str); 2] = [
    ('^', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
    ('¨', "aeiouyAEIOUY", "äëïöüÿÄËÏÖÜŸ"),
];

/// État du clavier : touches tenues, verrouillages, accent en attente.
pub struct Keyboard {
    left_shift: bool,
    right_shift: bool,
    left_control: bool,
    right_control: bool,
    alt_gr: bool,
    capitals: Lock,
    digits: Lock,
    accent: Option<char>,
    /// Touche comprise en même temps que la précédente.
    waiting: Option<Key>,
    /// Le code 0xE0 vient d'arriver.
    extended: bool,
    /// Codes à ignorer : la touche Pause en envoie une suite que rien d'autre n'emploie.
    skipped: u8,
}

/// Touche de verrouillage. Tenue enfoncée, elle ne bascule qu'une fois.
struct Lock {
    active: bool,
    held: bool,
}

impl Lock {
    fn change(&mut self, down: bool) {
        self.active ^= down && !self.held;
        self.held = down;
    }
}

impl Keyboard {
    /// Aucune touche tenue. Le pavé numérique donne des chiffres.
    pub const fn new() -> Self {
        const fn lock(active: bool) -> Lock {
            Lock {
                active,
                held: false,
            }
        }
        Keyboard {
            left_shift: false,
            right_shift: false,
            left_control: false,
            right_control: false,
            alt_gr: false,
            capitals: lock(false),
            digits: lock(true),
            accent: None,
            waiting: None,
            extended: false,
            skipped: 0,
        }
    }

    /// Prochaine touche tapée, en lisant autant de codes que nécessaire.
    pub fn read(&mut self, mut code: impl FnMut() -> Option<u8>) -> Option<Key> {
        loop {
            if let Some(key) = self.waiting.take() {
                return Some(key);
            }
            if let Some(key) = self.understand(code()?) {
                return Some(key);
            }
        }
    }

    fn understand(&mut self, code: u8) -> Option<Key> {
        const EXTENDED: u8 = 0xE0;
        const PAUSE: u8 = 0xE1;
        const RELEASED: u8 = 0x80;
        if self.skipped > 0 {
            self.skipped -= 1;
            return None;
        }
        match code {
            EXTENDED => self.extended = true,
            PAUSE => self.skipped = 2,
            _ => {
                let extended = core::mem::take(&mut self.extended);
                let (place, down) = (code & !RELEASED, code & RELEASED == 0);
                if !self.hold(place, extended, down) && down {
                    let key = if extended {
                        extended_key(place)
                    } else {
                        self.key(place)
                    };
                    return self.finish(key?, place == ACCENTS && !extended);
                }
            }
        }
        None
    }

    /// Note l'état d'une touche qui en modifie d'autres. Rend faux pour les autres touches.
    fn hold(&mut self, place: u8, extended: bool, down: bool) -> bool {
        match (extended, place) {
            (false, 0x2A) => self.left_shift = down,
            (false, 0x36) => self.right_shift = down,
            (false, 0x1D) => self.left_control = down,
            (true, 0x1D) => self.right_control = down,
            (true, 0x38) => self.alt_gr = down,
            (false, 0x3A) => self.capitals.change(down),
            (false, 0x45) => self.digits.change(down),
            _ => return false,
        }
        true
    }

    /// Touche simple, d'après celles qui sont tenues.
    fn key(&self, place: u8) -> Option<Key> {
        let shift = self.left_shift || self.right_shift;
        match place {
            0x01 => return Some(Key::Escape),
            0x0E => return Some(Key::Backspace),
            0x0F => return Some(Key::Tab),
            0x1C => return Some(Key::Enter),
            0x37 => return Some(Key::Sign('*')),
            0x39 => return Some(Key::Sign(' ')),
            _ => {}
        }
        if let Some(&sign) = PAD_SIGNS.get(usize::from(place.wrapping_sub(PAD))) {
            return if self.digits.active != shift {
                Some(Key::Sign(char::from(sign)))
            } else {
                PAD_KEYS[usize::from(place - PAD)]
            };
        }
        // Windows ajoute un Ctrl imaginaire à AltGr : AltGr passe donc en premier.
        let control = !self.alt_gr && (self.left_control || self.right_control);
        let upper = shift != (self.capitals.active && place != EXTRA);
        let column = match (control, self.alt_gr) {
            (true, _) => 0,
            (_, true) => 2,
            _ => usize::from(upper),
        };
        let sign = ROWS.iter().find_map(|&(first, signs)| {
            let rank = place.checked_sub(first)?;
            signs[column].chars().nth(usize::from(rank))
        })?;
        match (sign, control) {
            (' ', _) => None,
            (_, true) => sign.is_ascii_lowercase().then_some(Key::Control(sign)),
            _ => Some(Key::Sign(sign)),
        }
    }

    /// Coiffe une lettre de l'accent qui l'attendait. Un accent qui ne va pas avec la
    /// touche suivante est tapé seul, et l'espace le tape seul aussi.
    fn finish(&mut self, key: Key, is_accent: bool) -> Option<Key> {
        let Some(accent) = self.accent.take() else {
            match key {
                Key::Sign(sign @ ('^' | '¨')) if is_accent => self.accent = Some(sign),
                _ => return Some(key),
            }
            return None;
        };
        match key {
            Key::Backspace => None,
            Key::Sign(' ') => Some(Key::Sign(accent)),
            Key::Sign(letter) if !is_accent => {
                let combined = combine(accent, letter);
                if combined.is_none() {
                    self.waiting = Some(key);
                }
                Some(Key::Sign(combined.unwrap_or(accent)))
            }
            _ => {
                self.waiting = Some(key);
                Some(Key::Sign(accent))
            }
        }
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Keyboard::new()
    }
}

/// Touches précédées de 0xE0. Les autres, comme les touches Windows, sont ignorées.
fn extended_key(place: u8) -> Option<Key> {
    Some(match place {
        0x1C => Key::Enter,
        0x35 => Key::Sign('/'),
        0x47 => Key::Home,
        0x48 => Key::Up,
        0x49 => Key::PageUp,
        0x4B => Key::Left,
        0x4D => Key::Right,
        0x4F => Key::End,
        0x50 => Key::Down,
        0x51 => Key::PageDown,
        0x53 => Key::Delete,
        _ => return None,
    })
}

fn combine(accent: char, letter: char) -> Option<char> {
    let &(_, letters, combined) = ACCENTED.iter().find(|(sign, ..)| *sign == accent)?;
    let rank = letters.chars().position(|candidate| candidate == letter)?;
    combined.chars().nth(rank)
}
