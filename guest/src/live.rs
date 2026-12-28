//! Liaison en direct avec ce PC : les connexions du programme sont alors de vraies connexions, et
//! ce qu'il écrit se voit aussitôt. `outils/direct.py` tient l'autre bout.
//!
//! Dans les deux sens, un message a un genre, un numéro sur huit octets, puis ses octets précédés
//! de leur longueur.

use std::collections::VecDeque;

use crate::machine;
use crate::services::{Answer, Event, port_of};

/// Fichier de la demande qui réclame cette liaison.
pub const REQUEST: &str = ":direct";

/// Genres des messages que reçoit le PC.
pub const OUTPUT: u8 = b'>';
pub const ERROR: u8 = b'!';

pub struct Live {
    /// Battements du compteur du processeur en une microseconde.
    pace: u64,
    waiting: VecDeque<Message>,
}

struct Message {
    kind: u8,
    number: i64,
    content: Vec<u8>,
}

/// Envoie un message au PC.
pub fn send(kind: u8, number: i64, content: &[u8]) {
    let mut message = Vec::with_capacity(content.len() + 17);
    message.push(kind);
    message.extend_from_slice(&number.to_le_bytes());
    message.extend_from_slice(&(content.len() as u64).to_le_bytes());
    message.extend_from_slice(content);
    machine::send(&message);
}

/// Envoie la réponse du programme, et attend que le PC l'ait lue avant l'arrêt de la machine.
pub fn end(answer: &[u8]) {
    send(b'F', 0, answer);
    rest_of(read(1)[0]);
}

/// Prochains octets du PC, attendus tant qu'il le faut.
fn read(length: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(length);
    while bytes.len() < length {
        match machine::receive() {
            Some(byte) => bytes.push(byte),
            None => std::hint::spin_loop(),
        }
    }
    bytes
}

fn read_number() -> u64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&read(8));
    u64::from_le_bytes(bytes)
}

fn rest_of(kind: u8) -> Message {
    let number = read_number() as i64;
    let length = read_number() as usize;
    Message {
        kind,
        number,
        content: read(length),
    }
}

impl Live {
    /// Le PC envoie deux signes. Le second porte les microsecondes qui les séparent : elles
    /// donnent la vitesse du compteur.
    pub fn open() -> Self {
        machine::open_line();
        send(b'H', 0, &[]);
        let sign = || {
            let first = read(1)[0];
            (rest_of(first).number, machine::ticks())
        };
        let ((_, start), (microseconds, end)) = (sign(), sign());
        Live {
            pace: ((end - start) / microseconds.max(1) as u64).max(1),
            waiting: VecDeque::new(),
        }
    }

    pub fn nanoseconds(&self) -> i64 {
        (u128::from(machine::ticks()) * 1000 / u128::from(self.pace)) as i64
    }

    pub fn sleep(&self, milliseconds: i64) {
        self.sleep_until(self.nanoseconds() + milliseconds.max(0) * 1_000_000);
    }

    fn sleep_until(&self, end: i64) {
        while self.nanoseconds() < end {
            std::hint::spin_loop();
        }
    }

    /// Pose une question au PC et attend sa réponse : un numéro, ou une raison.
    fn ask(&mut self, kind: u8, number: i64, content: &[u8]) -> Answer<i64> {
        send(kind, number, content);
        loop {
            let first = read(1)[0];
            let message = rest_of(first);
            if message.kind != b'P' {
                self.waiting.push_back(message);
            } else if message.content.is_empty() {
                return Ok(message.number);
            } else {
                return Err(String::from_utf8_lossy(&message.content).into_owned());
            }
        }
    }

    pub fn listen(&mut self, port: i64) -> Answer<i64> {
        self.ask(b'L', i64::from(port_of(port)?), &[])
    }

    pub fn connect(&mut self, port: i64, milliseconds: i64) -> Answer<i64> {
        let port = i64::from(port_of(port)?);
        self.ask(b'C', port, milliseconds.to_string().as_bytes())
    }

    pub fn next(&mut self, milliseconds: i64) -> Event {
        let end = self.nanoseconds() + milliseconds.max(0) * 1_000_000;
        loop {
            let message = self
                .waiting
                .pop_front()
                .or_else(|| machine::receive().map(rest_of));
            match message {
                Some(message) => match message.kind {
                    b'o' => return Event::Opened(message.number),
                    b'r' => return Event::Received(message.number, message.content),
                    b'c' => {
                        let reason = String::from_utf8_lossy(&message.content).into_owned();
                        return Event::Closed(message.number, reason);
                    }
                    _ => {}
                },
                None if self.nanoseconds() >= end => return Event::Quiet,
                // Interroger le port sans cesse retarderait QEMU lui-même.
                None => self.sleep_until(self.nanoseconds() + 20_000),
            }
        }
    }
}
