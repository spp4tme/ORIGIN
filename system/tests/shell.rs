//! Ligne de commande, commandes et mesures.

mod common;

use common::Random;
use origin_system::command::{Command, HELP, Word, parse};
use origin_system::{Count, Duration, Edit, Editor, Key, Library, Size};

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
    /// Commande comprise, ou message de refus.
    fn read(line: &str) -> Result<String, String> {
        let line: Vec<char> = line.chars().collect();
        match parse(&line) {
            Ok(Some(Command::Run(name))) => Ok(format!("run {name}")),
            Ok(Some(Command::Start(name))) => Ok(format!("start {name}")),
            Ok(Some(Command::Stop(id))) => Ok(format!("stop {id}")),
            Ok(Some(command)) => Ok(format!("{command:?}").to_lowercase()),
            Ok(None) => Ok(String::new()),
            Err(refusal) => Err(refusal.to_string()),
        }
    }
    for (usage, _) in HELP {
        let usage = &usage.replace("numéro", "7");
        assert_eq!(read(usage).as_ref(), Ok(usage));
        let shouted = read(&format!("  {}  ", usage.to_uppercase()));
        assert_eq!(shouted.map(|line| line.to_lowercase()).as_ref(), Ok(usage));
    }
    for blank in ["", "    "] {
        assert_eq!(read(blank).as_deref(), Ok(""));
    }
    for (line, message) in [
        ("bonjour", "Commande inconnue : « bonjour »."),
        ("Été 2", "Commande inconnue : « Été »."),
        ("hel", "Commande inconnue : « hel »."),
        ("helpp", "Commande inconnue : « helpp »."),
        ("Reboot vite svp", "« vite » est de trop."),
        ("run tours deux", "« deux » est de trop."),
        ("run ", "run attend le nom d'un programme."),
        ("start", "start attend le nom d'un programme."),
        ("start tours 2", "« 2 » est de trop."),
        ("jobs 1", "« 1 » est de trop."),
        ("stop", "stop attend le numéro d'une tâche."),
        ("stop 1 2", "« 2 » est de trop."),
        ("stop tours", "« tours » n'est pas un numéro de tâche."),
        ("stop 1x", "« 1x » n'est pas un numéro de tâche."),
        ("stop 1.5", "« 1.5 » n'est pas un numéro de tâche."),
        ("stop ٣", "« ٣ » n'est pas un numéro de tâche."),
        ("stop +1", "« +1 » n'est pas un numéro de tâche."),
        ("stop -", "« - » n'est pas un numéro de tâche."),
        ("stop --1", "« --1 » n'est pas un numéro de tâche."),
        ("stop 0", "« 0 » : les numéros de tâche commencent à 1."),
        ("stop -1", "« -1 » : les numéros de tâche commencent à 1."),
        (
            "stop -99999999999999999999",
            "« -99999999999999999999 » : les numéros de tâche commencent à 1.",
        ),
        (
            "stop 4294967296",
            "« 4294967296 » est trop grand pour un numéro de tâche.",
        ),
        (
            "stop 99999999999999999999x",
            "« 99999999999999999999x » n'est pas un numéro de tâche.",
        ),
    ] {
        assert_eq!(read(line), Err(message.to_string()));
    }
    for (line, understood) in [
        ("stop 007", "stop 7"),
        ("STOP 4294967295", "stop 4294967295"),
        ("Start Été", "start Été"),
    ] {
        assert_eq!(read(line).as_deref(), Ok(understood));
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
    for (count, text) in [
        (0, "0"),
        (999, "999"),
        (1_000, "1 000"),
        (12_045_006, "12 045 006"),
        (u64::MAX, "18 446 744 073 709 551 615"),
    ] {
        assert_eq!(Count(count).to_string(), text);
    }
}

#[test]
fn programs_are_found_by_name() {
    fn find(library: &Library, name: &str) -> Option<(String, &'static [u8])> {
        let found = library.find(Word(&name.chars().collect::<Vec<_>>()));
        found.map(|(name, file)| (name.to_string(), file))
    }
    let long = "un-nom-vraiment-beaucoup-trop-long-pour-la-liste";
    let mut library = Library::new();
    for (file_name, content) in [
        ("tours.nvc", b"1".as_slice()),
        ("PREMIERS.NVC", b"2"),
        ("lisez-moi.txt", b"3"),
        (".nvc", b"4"),
        ("nvc", b"5"),
        ("été.Nvc", b"6"),
        (&format!("{long}.nvc"), b"7"),
    ] {
        let read = || Ok::<_, ()>(content);
        assert_eq!(library.add(file_name.chars(), read), Ok(()));
    }
    let names = library.programs().map(|(name, _)| name.to_string());
    let names: Vec<String> = names.collect();
    assert_eq!(library.left_out(), 0);
    assert_eq!(names, ["tours", "PREMIERS", "été", &long[..32]]);
    for (typed, name, file) in [
        ("tours", "tours", b"1"),
        ("Premiers", "PREMIERS", b"2"),
        ("été", "été", b"6"),
        (&long[..32], &long[..32], b"7"),
    ] {
        let expected = Some((name.to_string(), file.as_slice()));
        assert_eq!(find(&library, typed), expected);
    }
    for absent in ["", "tour", "tours.nvc", "lisez-moi", long] {
        assert_eq!(find(&library, absent), None, "{absent}");
    }
    for number in 0..100 {
        let read = || {
            if number < 60 {
                Ok(b"".as_slice())
            } else {
                Err(number)
            }
        };
        let added = library.add(format!("p{number}.nvc").chars(), read);
        assert_eq!(added, Ok(()), "la place manque avant le premier refus");
    }
    assert_eq!((library.programs().count(), library.left_out()), (64, 40));
}
