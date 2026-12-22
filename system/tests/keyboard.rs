//! Clavier français. Les codes sont écrits à la main, d'après la place des touches sur un
//! PC. Toutes les touches sont comparées dans QEMU à la table de `outils/clavier.py`.

mod common;

use common::Random;
use origin_system::Key::{self, Sign};
use origin_system::{Keyboard, Queue, glyph};

const SHIFT: u8 = 0x2A;
const RIGHT_SHIFT: u8 = 0x36;
const CONTROL: u8 = 0x1D;
const CAPITALS: u8 = 0x3A;
const DIGITS: u8 = 0x45;
const ACCENT: u8 = 0x1A;
const SPACE: u8 = 0x39;
const EXTENDED: u8 = 0xE0;

/// Relève une touche.
const fn up(code: u8) -> u8 {
    code | 0x80
}

fn typed(keyboard: &mut Keyboard, codes: &[u8]) -> Vec<Key> {
    let mut codes = codes.iter().copied();
    std::iter::from_fn(|| keyboard.read(|| codes.next())).collect()
}

fn keys(codes: &[u8]) -> Vec<Key> {
    typed(&mut Keyboard::new(), codes)
}

fn text(codes: &[u8]) -> String {
    let sign = |key| match key {
        Sign(sign) => sign,
        other => panic!("{other:?} n'est pas un signe"),
    };
    keys(codes).into_iter().map(sign).collect()
}

#[test]
fn signs_follow_the_french_layout() {
    let first_letters = [0x10, up(0x10), 0x11, up(0x11), 0x1E, up(0x1E), 0x2C, 0x27];
    assert_eq!(text(&first_letters), "azqwm");
    assert_eq!(text(&[0x02, 0x03, 0x0B, 0x33, 0x34, 0x56]), "&éà;:<");
    let shifted = [SHIFT, 0x10, 0x02, 0x0D, 0x33, 0x56, up(SHIFT), 0x10];
    assert_eq!(text(&shifted), "A1+.>a");
    let alt_gr = [EXTENDED, 0x38, 0x04, 0x05, 0x06, 0x0B, 0x0C, 0x0D, 0x12];
    assert_eq!(text(&alt_gr), "#{[@]}€");
    let released = [alt_gr.as_slice(), &[EXTENDED, up(0x38), 0x05]].concat();
    assert_eq!(text(&released), "#{[@]}€'");
}

#[test]
fn both_shift_keys_count() {
    let codes = [SHIFT, RIGHT_SHIFT, up(SHIFT), 0x10, up(RIGHT_SHIFT), 0x10];
    assert_eq!(text(&codes), "Aa");
}

#[test]
fn capitals_lock_changes_once_per_press() {
    let held = [CAPITALS, CAPITALS, CAPITALS, up(CAPITALS)];
    let codes = [held.as_slice(), &[0x10, 0x02, 0x56, SHIFT, 0x10, up(SHIFT)]].concat();
    assert_eq!(text(&codes), "A1<a");
    let twice = [held, held].concat();
    assert_eq!(text(&[twice.as_slice(), &[0x10]].concat()), "a");
}

#[test]
fn an_accent_waits_for_its_letter() {
    let (e, x, i) = (0x12, 0x2D, 0x17);
    assert_eq!(text(&[ACCENT, up(ACCENT), e]), "ê");
    assert_eq!(text(&[SHIFT, ACCENT, up(SHIFT), i]), "ï");
    assert_eq!(text(&[ACCENT, SHIFT, e, up(SHIFT), e]), "Êe");
    assert_eq!(text(&[ACCENT, x, e]), "^xe");
    assert_eq!(text(&[ACCENT, SPACE, e]), "^e");
    assert_eq!(text(&[ACCENT, ACCENT, e]), "^^e");
    assert_eq!(
        keys(&[ACCENT, 0x0E, e]),
        [Sign('e')],
        "effacer annule l'accent"
    );
    assert_eq!(keys(&[ACCENT, 0x1C]), [Sign('^'), Key::Enter]);
}

#[test]
fn special_keys_are_named() {
    let codes = [0x01, 0x0E, 0x0F, 0x1C];
    let expected = [Key::Escape, Key::Backspace, Key::Tab, Key::Enter];
    assert_eq!(keys(&codes), expected);
    let arrows = [
        0x48, 0x50, 0x4B, 0x4D, 0x47, 0x4F, 0x49, 0x51, 0x53, 0x1C, 0x35,
    ];
    let codes = arrows.map(|code| [EXTENDED, code, EXTENDED, up(code)]);
    let expected = [
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Delete,
        Key::Enter,
        Sign('/'),
    ];
    assert_eq!(keys(codes.as_flattened()), expected);
}

#[test]
fn the_pad_gives_digits_or_moves() {
    let (seven, five, dot) = (0x47, 0x4C, 0x53);
    assert_eq!(text(&[seven, five, dot, 0x4E, 0x37]), "75.+*");
    let moves = [Key::Home, Key::Delete, Sign('+')];
    let unlocked = [DIGITS, up(DIGITS), seven, five, dot, 0x4E];
    assert_eq!(keys(&unlocked), moves);
    assert_eq!(keys(&[SHIFT, seven, five, dot, 0x4E]), moves);
}

#[test]
fn control_gives_the_letter_of_the_key() {
    let c = 0x2E;
    let expected = [Key::Control('c'), Key::Control('a'), Sign('c')];
    assert_eq!(keys(&[CONTROL, c, 0x10, up(CONTROL), c]), expected);
    assert_eq!(keys(&[EXTENDED, CONTROL, c]), [Key::Control('c')]);
    let digit = 0x02;
    assert_eq!(keys(&[CONTROL, digit, ACCENT]), []);
    let windows_alt_gr = [CONTROL, EXTENDED, 0x38, 0x0B];
    assert_eq!(
        text(&windows_alt_gr),
        "@",
        "le Ctrl ajouté par Windows ne compte pas"
    );
}

#[test]
fn useless_codes_are_ignored() {
    let pause = [0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5];
    let print_screen = [
        EXTENDED, 0x2A, EXTENDED, 0x37, EXTENDED, 0xB7, EXTENDED, 0xAA,
    ];
    let others = [
        0x38, 0x3B, 0x46, 0x57, 0x58, EXTENDED, 0x5B, EXTENDED, 0x52, 0xFA, 0x00,
    ];
    for codes in [pause.as_slice(), &print_screen, &others] {
        let codes = [codes, &[0x10, 0x47]].concat();
        assert_eq!(text(&codes), "a7", "après {codes:x?}");
    }
}

#[test]
fn every_typed_sign_has_a_drawing() {
    let frame = glyph('\u{FFFD}');
    let mut signs = 0;
    for held in [
        vec![],
        vec![SHIFT],
        vec![EXTENDED, 0x38],
        vec![ACCENT],
        vec![SHIFT, ACCENT],
    ] {
        for code in 0..0x80 {
            for key in keys(&[held.as_slice(), &[code]].concat()) {
                if let Sign(sign) = key {
                    assert_ne!(glyph(sign), frame, "{sign}");
                    signs += 1;
                }
            }
        }
    }
    assert!(signs > 200, "{signs} signes seulement");
}

#[test]
fn any_code_is_accepted() {
    let mut random = Random(11);
    let mut keyboard = Keyboard::new();
    for _ in 0..200_000 {
        typed(&mut keyboard, &[random.below(256) as u8]);
    }
    let everything = [SHIFT, RIGHT_SHIFT, CONTROL].map(up);
    typed(&mut keyboard, &[0, 0, 0x0E]);
    typed(&mut keyboard, &everything);
    typed(&mut keyboard, &[EXTENDED, up(CONTROL), EXTENDED, up(0x38)]);
    let letter = typed(&mut keyboard, &[0x10]);
    assert!([[Sign('a')], [Sign('A')]].contains(&letter.try_into().expect("une touche")));
}

#[test]
fn a_queue_keeps_bytes_in_order() {
    let queue = Queue::<4>::new();
    assert_eq!(queue.pop(), None);
    for start in 0..10 {
        for byte in start..start + 4 {
            assert!(queue.push(byte));
        }
        assert!(!queue.push(99), "une file pleine refuse");
        for byte in start..start + 4 {
            assert_eq!(queue.pop(), Some(byte));
        }
        assert_eq!(queue.pop(), None);
    }
}

#[test]
fn a_queue_joins_two_threads() {
    const COUNT: u32 = 100_000;
    let queue = Queue::<8>::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for number in 0..COUNT {
                while !queue.push(number as u8) {
                    std::thread::yield_now();
                }
            }
        });
        for number in 0..COUNT {
            let byte = loop {
                if let Some(byte) = queue.pop() {
                    break byte;
                }
                std::thread::yield_now();
            };
            assert_eq!(byte, number as u8);
        }
    });
    assert_eq!(queue.pop(), None);
}
