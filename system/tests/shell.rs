//! Ligne de commande, commandes et mesures.

mod common;

use common::Random;
use origin_system::command::{COMMANDS, Command, parse};
use origin_system::{Duration, Edit, Editor, Key, Size};

fn press(editor: &mut Editor, keys: &[Key]) -> Vec<Edit> {
    keys.iter().map(|&key| editor.press(key)).collect()
}

fn type_line(editor: &mut Editor, text: &str) {
    for sign in text.chars() {
        assert_eq!(editor.press(Key::Sign(sign)), Edit::Added(sign));
    }
    assert_eq!(editor.press(Key::Enter), Edit::Entered);
    assert!(editor.entered().iter().copied().eq(text.chars()));
    assert_eq!((editor.text(), editor.cursor()), (&[][..], 0));
}

fn shown(editor: &Editor) -> String {
    editor.text().iter().collect()
}

#[test]
fn editing_matches_a_simple_model() {
    const LIMIT: usize = 12;
    let mut random = Random(12);
    let mut editor = Editor::new(LIMIT);
    let (mut text, mut cursor) = (Vec::new(), 0);
    for step in 0..50_000 {
        let (before, place) = (text.clone(), cursor);
        let key = match random.below(12) {
            0 => Key::Backspace,
            1 => Key::Delete,
            2 | 3 => Key::Left,
            4 => Key::Right,
            5 => Key::Home,
            6 => Key::End,
            _ => Key::Sign(char::from(b'a' + random.below(26) as u8)),
        };
        match key {
            Key::Sign(sign) if text.len() < LIMIT => {
                text.insert(cursor, sign);
                cursor += 1;
            }
            Key::Backspace if cursor > 0 => {
                cursor -= 1;
                text.remove(cursor);
            }
            Key::Delete if cursor < text.len() => drop(text.remove(cursor)),
            Key::Left => cursor = cursor.saturating_sub(1),
            Key::Right => cursor = text.len().min(cursor + 1),
            Key::Home => cursor = 0,
            Key::End => cursor = text.len(),
            _ => {}
        }
        let expected = match key {
            _ if (&before, place) == (&text, cursor) => Edit::Nothing,
            Key::Sign(sign) if cursor == text.len() => Edit::Added(sign),
            _ => Edit::Changed,
        };
        assert_eq!(editor.press(key), expected, "étape {step}, {key:?}");
        assert_eq!(
            (editor.text(), editor.cursor()),
            (&text[..], cursor),
            "étape {step}"
        );
    }
}

#[test]
fn arrows_find_previous_lines() {
    let mut editor = Editor::new(80);
    for line in ["help", "memory", "memory", "", "uptime"] {
        type_line(&mut editor, line);
    }
    press(&mut editor, &[Key::Sign('v')]);
    for expected in ["uptime", "memory", "help"] {
        assert_eq!(editor.press(Key::Up), Edit::Changed);
        assert_eq!(shown(&editor), expected);
        assert_eq!(editor.cursor(), expected.len());
    }
    assert_eq!(
        editor.press(Key::Up),
        Edit::Nothing,
        "rien avant la première"
    );
    for expected in ["memory", "uptime", "v"] {
        assert_eq!(editor.press(Key::Down), Edit::Changed);
        assert_eq!(
            shown(&editor),
            expected,
            "la ligne en cours revient en dernier"
        );
    }
    assert_eq!(editor.press(Key::Down), Edit::Nothing);
    press(&mut editor, &[Key::Up, Key::Backspace, Key::Enter, Key::Up]);
    assert_eq!(
        shown(&editor),
        "uptim",
        "une ligne reprise puis corrigée est retenue"
    );
    press(&mut editor, &[Key::Up]);
    assert_eq!(shown(&editor), "uptime", "l'ancienne n'a pas changé");
}

#[test]
fn only_recent_lines_are_kept() {
    let mut editor = Editor::new(80);
    for number in 0..40 {
        type_line(&mut editor, &format!("ligne {number}"));
    }
    for number in (24..40).rev() {
        press(&mut editor, &[Key::Up]);
        assert_eq!(shown(&editor), format!("ligne {number}"));
    }
    assert_eq!(editor.press(Key::Up), Edit::Nothing);
}

#[test]
fn a_line_can_be_dropped() {
    let mut editor = Editor::new(80);
    type_line(&mut editor, "help");
    press(&mut editor, &[Key::Sign('x'), Key::Up, Key::Sign('y')]);
    assert_eq!(editor.press(Key::Escape), Edit::Changed);
    assert_eq!(shown(&editor), "");
    assert_eq!(editor.press(Key::Escape), Edit::Nothing);
    press(&mut editor, &[Key::Sign('x')]);
    assert_eq!(editor.press(Key::Control('l')), Edit::ScreenCleared);
    assert_eq!(shown(&editor), "x", "vider l'écran garde la ligne");
    assert_eq!(editor.press(Key::Control('c')), Edit::Abandoned);
    assert_eq!(shown(&editor), "");
    press(&mut editor, &[Key::Up]);
    assert_eq!(
        shown(&editor),
        "help",
        "une ligne abandonnée n'est pas retenue"
    );
    for key in [Key::Tab, Key::PageUp, Key::Control('z')] {
        assert_eq!(editor.press(key), Edit::Nothing);
    }
}

#[test]
fn a_long_line_stops_at_its_limit() {
    for (limit, expected) in [(0, 0), (1, 1), (7, 7), (1_000, 100)] {
        let mut editor = Editor::new(limit);
        press(&mut editor, &[Key::Sign('é'); 300]);
        assert_eq!(editor.text().len(), expected);
        press(
            &mut editor,
            &[Key::Home, Key::Sign('x'), Key::Delete, Key::End],
        );
        press(
            &mut editor,
            &[Key::Backspace, Key::Enter, Key::Up, Key::Down],
        );
    }
}

#[test]
fn commands_are_understood() {
    let read = |line: &str| {
        let line: Vec<char> = line.chars().collect();
        parse(&line).map_err(|refusal| refusal.to_string())
    };
    for (command, name, _) in COMMANDS {
        assert_eq!(read(name), Ok(Some(command)));
        assert_eq!(
            read(&format!("  {}  ", name.to_uppercase())),
            Ok(Some(command))
        );
    }
    assert_eq!(COMMANDS[3].0, Command::Memory);
    assert_eq!(read(""), Ok(None));
    assert_eq!(read("    "), Ok(None));
    for (line, message) in [
        ("bonjour", "Commande inconnue : « bonjour »."),
        ("Été 2", "Commande inconnue : « Été »."),
        ("hel", "Commande inconnue : « hel »."),
        ("helpp", "Commande inconnue : « helpp »."),
        (
            "Reboot vite svp",
            "« vite » est de trop : reboot se tape seul.",
        ),
    ] {
        assert_eq!(read(line), Err(message.to_string()));
    }
}

#[test]
fn quantities_are_written_for_people() {
    for (kib, text) in [
        (0, "0,0 Mio"),
        (103, "0,1 Mio"),
        (1024, "1,0 Mio"),
        (205_860, "201,0 Mio"),
        (4_194_303, "4095,9 Mio"),
    ] {
        assert_eq!(Size(kib).to_string(), text);
    }
    for (seconds, text) in [
        (0, "0 s"),
        (59, "59 s"),
        (60, "1 min 0 s"),
        (3_599, "59 min 59 s"),
        (3_600, "1 h 0 min 0 s"),
        (86_400, "1 j 0 h 0 min 0 s"),
        (200_000, "2 j 7 h 33 min 20 s"),
    ] {
        assert_eq!(Duration(seconds).to_string(), text);
    }
}
