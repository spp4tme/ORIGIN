//! Premier port série. QEMU l'enregistre dans la trace lue par le lanceur.

use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

use super::ports;

pub struct Serial;

const COM1: u16 = 0x3F8;

/// Registres du port série, à partir de `COM1`.
#[derive(Clone, Copy)]
#[repr(u16)]
enum Register {
    Data = 0,
    Interrupts = 1,
    Queues = 2,
    Line = 3,
    Modem = 4,
    Status = 5,
}

impl Serial {
    /// Donne le port, réglé au premier appel : 115 200 bauds, 8 bits, sans parité, un bit
    /// d'arrêt. Le régler à nouveau effacerait des caractères pas encore partis.
    pub fn open() -> Self {
        static READY: AtomicBool = AtomicBool::new(false);
        const DIVISOR_ACCESS: u8 = 0x80;
        const EIGHT_BITS: u8 = 0x03;
        if !READY.swap(true, Ordering::Relaxed) {
            write(Register::Interrupts, 0);
            write(Register::Line, DIVISOR_ACCESS);
            write(Register::Data, 1); // diviseur 1, soit 115 200 bauds
            write(Register::Interrupts, 0); // octet haut du diviseur
            write(Register::Line, EIGHT_BITS);
            write(Register::Queues, 0xC7); // files d'attente actives et vidées
            write(Register::Modem, 0x03); // prêt à émettre
        }
        Serial
    }

    fn send(&mut self, byte: u8) {
        const CAN_SEND: u8 = 0x20;
        // Un port absent répond 0xFF : la boucle se termine donc aussi dans ce cas.
        while ports::read(COM1 + Register::Status as u16) & CAN_SEND == 0 {}
        write(Register::Data, byte);
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                self.send(b'\r');
            }
            self.send(byte);
        }
        Ok(())
    }
}

fn write(register: Register, value: u8) {
    ports::write(COM1 + register as u16, value);
}
