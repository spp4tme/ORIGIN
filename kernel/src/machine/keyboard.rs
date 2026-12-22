//! Clavier, relié au contrôleur 8042 présent dans tout PC. Chaque touche provoque une
//! interruption, qui range son code. Le noyau le lit quand il en a le temps.

use origin_system::{Key, Queue};

use super::{clock, interrupts, ports};

pub struct Keyboard {
    /// Touches tenues et verrouillages.
    state: origin_system::Keyboard,
}

/// Codes reçus et pas encore lus. Pleine, la file perd les suivants.
static CODES: Queue<64> = Queue::new();

const DATA: u16 = 0x60;
/// Lu, ce port donne l'état du contrôleur. Écrit, il lui donne un ordre.
const CONTROL: u16 = 0x64;
const ANSWERED: u8 = 1 << 0;
const BUSY: u8 = 1 << 1;

impl Keyboard {
    /// Met le clavier en marche, une fois l'horloge lancée. Rend `None` s'il ne répond pas.
    pub fn start() -> Option<Self> {
        const NOTHING: u8 = 0xFF; // ce que répond un port sans contrôleur
        const STOP_MOUSE: u8 = 0xA7;
        const STOP_KEYBOARD: u8 = 0xAD;
        const START_KEYBOARD: u8 = 0xAE;
        const WRITE_SETTING: u8 = 0x60;
        // Interruption du clavier, système prêt, souris arrêtée, codes traduits comme sur
        // les premiers PC.
        const SETTING: u8 = 1 << 0 | 1 << 2 | 1 << 5 | 1 << 6;
        // Codes du jeu 2, que le contrôleur traduit, puis envoi des touches.
        const ORDERS: [u8; 3] = [0xF0, 0x02, 0xF4];

        if ports::read(CONTROL) == NOTHING {
            return None;
        }
        for order in [STOP_KEYBOARD, STOP_MOUSE] {
            send(CONTROL, order)?;
        }
        while receive().is_some() {} // touches tapées avant le noyau
        send(CONTROL, WRITE_SETTING)?;
        send(DATA, SETTING)?;
        send(CONTROL, START_KEYBOARD)?;
        for order in ORDERS {
            send(DATA, order)?;
            wait_for_agreement()?;
        }
        interrupts::open(interrupts::KEYBOARD);
        Some(Keyboard {
            state: origin_system::Keyboard::new(),
        })
    }

    /// Prochaine touche tapée, s'il y en a une. N'attend pas.
    pub fn read(&mut self) -> Option<Key> {
        self.state.read(|| CODES.pop())
    }
}

/// Attend qu'une touche s'enfonce, sans l'aide des interruptions. Sert après une panne :
/// sans clavier, le message reste affiché.
pub fn wait_for_any_key() {
    const RELEASED: u8 = 0x80;
    interrupts::stop();
    while receive().is_none_or(|code| code & RELEASED != 0) {
        core::hint::spin_loop();
    }
}

/// Appelée à chaque interruption du clavier.
pub fn collect() {
    if let Some(code) = receive() {
        CODES.push(code);
    }
}

fn receive() -> Option<u8> {
    (ports::read(CONTROL) & ANSWERED != 0).then(|| ports::read(DATA))
}

fn send(port: u16, byte: u8) -> Option<()> {
    wait_until(|| (ports::read(CONTROL) & BUSY == 0).then_some(()))?;
    ports::write(port, byte);
    Some(())
}

/// Attend l'accord du clavier après un ordre. Une touche tapée au même moment est perdue.
fn wait_for_agreement() -> Option<()> {
    const AGREED: u8 = 0xFA;
    wait_until(|| receive().filter(|&answer| answer == AGREED))?;
    Some(())
}

/// Répète une question jusqu'à sa réponse, une demi-seconde au plus.
fn wait_until<T>(mut question: impl FnMut() -> Option<T>) -> Option<T> {
    let end = clock::ticks() + clock::TICKS_PER_SECOND / 2;
    loop {
        let answer = question();
        if answer.is_some() || clock::ticks() > end {
            return answer;
        }
    }
}
