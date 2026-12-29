//! Référence Rust de `examples/next/echo.nova` : même protocole, mêmes limites. Un fil par
//! connexion, comme l'écrit d'ordinaire un petit serveur sans dépendance.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;

const LARGEST: usize = 4096;

fn answer(mut client: TcpStream) -> io::Result<()> {
    client.set_nodelay(true)?;
    let mut message = [0; 4 + LARGEST];
    loop {
        client.read_exact(&mut message[..4])?;
        let length = u32::from_be_bytes([message[0], message[1], message[2], message[3]]) as usize;
        if length > LARGEST {
            return Ok(());
        }
        client.read_exact(&mut message[4..4 + length])?;
        client.write_all(&message[..4 + length])?;
    }
}

fn main() -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    println!("READY {}", listener.local_addr()?.port());
    for client in listener.incoming() {
        let client = client?;
        thread::spawn(move || answer(client));
    }
    Ok(())
}
