//! Fichiers, dossiers et connexions du banc : tout est en mémoire, et une demande se rejoue
//! toujours de la même façon. `outils/invite.py` donne les fichiers et lit ce qui a changé.
//!
//! Le réseau suit un scénario, dans le fichier « :reseau » de la demande. Chaque ligne est un
//! événement que le programme recevra à son tour :
//!     ouvre 1            une connexion arrive
//!     recoit 1 00ff      des octets, en hexadécimal
//!     finit 1            l'autre côté a fini normalement
//!     coupe 1            la connexion est rompue
//!     attend             un délai passe sans rien
//!     bloque 1 | lit 1   l'autre côté ne lit plus, ou lit de nouveau
//!     refuse             la prochaine connexion demandée échoue

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{Cursor, ErrorKind, Read};

use crate::live::{self, Live};
use crate::services::{self, Answer, Event, Mode, Services, reason, too_many};

const SCRIPT: &str = ":reseau";
/// Dossier temporaire du système.
const TEMPORARY: &str = "tmp";
/// Port que reçoit un programme qui en demande un libre.
const FREE_PORT: i64 = 40_000;
/// Attentes vaines avant de conclure que le programme ne finira pas.
const MAX_QUIET: u32 = 100_000;

#[derive(Default)]
pub struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    folders: BTreeSet<String>,
    /// Fichiers changés depuis le début, et s'ils existaient alors.
    changed: BTreeMap<String, bool>,
    /// Dossiers présents au début.
    known: BTreeSet<String>,
    script: VecDeque<String>,
    /// Octets envoyés à chaque connexion.
    sent: BTreeMap<i64, Vec<u8>>,
    /// Appels du programme, dans l'ordre.
    trace: String,
    /// Connexions ouvertes, et octets qui attendent celles qui ne lisent plus.
    clients: BTreeMap<i64, Option<usize>>,
    count: i64,
    is_listening: bool,
    quiet: u32,
    temporary: u32,
    /// Attente simulée, en millisecondes.
    pub waited: i64,
    /// Liaison avec ce PC : elle remplace alors le scénario.
    pub live: Option<Live>,
}

/// Chemin écrit avec des `/`, sans dossier courant.
pub fn plain(path: &str) -> String {
    let path = path.replace('\\', "/");
    let names = path.split('/').filter(|name| !matches!(*name, "" | "."));
    names.collect::<Vec<_>>().join("/")
}

/// Dossier qui contient ce chemin, vide pour celui du programme.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn refuse<T>(kind: ErrorKind) -> Answer<T> {
    Err(reason(&kind.into()))
}

impl Memory {
    pub fn new(files: Vec<(String, Vec<u8>)>) -> Self {
        let mut memory = Memory::default();
        for (path, content) in files {
            if path == SCRIPT {
                let script = String::from_utf8_lossy(&content).into_owned();
                memory.script = script.lines().map(String::from).collect();
                continue;
            }
            if path == live::REQUEST {
                memory.live = Some(Live::open());
                continue;
            }
            let path = plain(&path);
            memory.add_folders(parent(&path));
            memory.files.insert(path, content);
        }
        memory.add_folders(TEMPORARY);
        memory.known = memory.folders.clone();
        memory
    }

    fn add_folders(&mut self, path: &str) {
        let mut path = path;
        while !path.is_empty() {
            self.folders.insert(path.to_string());
            path = parent(path);
        }
    }

    fn is_folder(&self, path: &str) -> bool {
        path.is_empty() || self.folders.contains(path)
    }

    /// Note qu'un fichier va changer.
    fn change(&mut self, path: &str) {
        let was_present = self.files.contains_key(path);
        self.changed.entry(path.to_string()).or_insert(was_present);
    }

    /// Ce qui a changé : chaque fichier écrit, puis « - chemin » pour un fichier effacé,
    /// « + chemin » pour un dossier ajouté, et ce que le réseau a vu.
    pub fn changes(&self) -> Vec<(String, Vec<u8>)> {
        let mut changes = Vec::new();
        for (path, was_present) in &self.changed {
            match self.files.get(path) {
                Some(content) => changes.push((path.clone(), content.clone())),
                None if *was_present => changes.push((format!("- {path}"), Vec::new())),
                None => {}
            }
        }
        let added = self.folders.difference(&self.known);
        changes.extend(added.map(|path| (format!("+ {path}"), Vec::new())));
        for (client, content) in &self.sent {
            changes.push((format!("{SCRIPT}/{client}"), content.clone()));
        }
        if !self.trace.is_empty() {
            changes.push((SCRIPT.to_string(), self.trace.clone().into_bytes()));
        }
        changes
    }

    fn note(&mut self, line: &str) {
        self.trace += line;
        self.trace.push('\n');
    }
}

impl Services for Memory {
    fn file_kind(&mut self, path: &str) -> i64 {
        let path = plain(path);
        match self.files.contains_key(&path) {
            true => 1,
            false => 2 * i64::from(self.is_folder(&path)),
        }
    }

    fn file_size(&mut self, path: &str) -> Answer<i64> {
        let content = self.file_read(path, usize::MAX)?;
        Ok(content.len() as i64)
    }

    fn file_read(&mut self, path: &str, limit: usize) -> Answer<Vec<u8>> {
        let path = plain(path);
        match self.files.get(&path) {
            Some(content) if content.len() > limit => Err(too_many(limit, "octet")),
            Some(content) => Ok(content.clone()),
            None if self.is_folder(&path) => refuse(ErrorKind::IsADirectory),
            None => refuse(ErrorKind::NotFound),
        }
    }

    fn file_open(&mut self, path: &str) -> Answer<Box<dyn Read>> {
        let content = self.file_read(path, usize::MAX)?;
        Ok(Box::new(Cursor::new(content)))
    }

    fn file_same(&mut self, path: &str, other: &str) -> bool {
        self.file_kind(path) != 0 && plain(path) == plain(other)
    }

    fn file_write(&mut self, path: &str, content: &[u8], mode: Mode) -> Answer<()> {
        let path = plain(path);
        if self.is_folder(&path) {
            return refuse(ErrorKind::IsADirectory);
        }
        if !self.is_folder(parent(&path)) {
            return refuse(ErrorKind::NotFound);
        }
        if mode == Mode::Create && self.files.contains_key(&path) {
            return refuse(ErrorKind::AlreadyExists);
        }
        self.change(&path);
        let file = self.files.entry(path).or_default();
        if mode == Mode::Replace {
            file.clear();
        }
        file.extend_from_slice(content);
        Ok(())
    }

    fn file_move(&mut self, path: &str, target: &str) -> Answer<()> {
        let (path, target) = (plain(path), plain(target));
        if self.file_kind(&path) == 0 {
            return refuse(ErrorKind::NotFound);
        }
        if self.file_kind(&target) != 0 {
            return refuse(ErrorKind::AlreadyExists);
        }
        if !self.is_folder(parent(&target)) {
            return Err("dossier d'arrivée introuvable".to_string());
        }
        // Un dossier emporte ce qu'il contient.
        let moved = |known: &str| {
            let rest = known.strip_prefix(&*path)?;
            (rest.is_empty() || rest.starts_with('/')).then(|| format!("{target}{rest}"))
        };
        let files: Vec<String> = self.files.keys().cloned().collect();
        for known in files {
            if let Some(name) = moved(&known) {
                self.change(&known);
                self.change(&name);
                let content = self.files.remove(&known).unwrap_or_default();
                self.files.insert(name, content);
            }
        }
        let folders = std::mem::take(&mut self.folders).into_iter();
        let folders = folders.map(|known| moved(&known).unwrap_or(known));
        self.folders = folders.collect();
        Ok(())
    }

    fn file_remove(&mut self, path: &str) -> Answer<()> {
        let path = plain(path);
        if self.files.contains_key(&path) {
            self.change(&path);
            self.files.remove(&path);
            return Ok(());
        }
        let inside = format!("{path}/");
        let mut known = self.files.keys().chain(&self.folders);
        if known.any(|known| known.starts_with(&inside)) {
            return refuse(ErrorKind::DirectoryNotEmpty);
        }
        match self.folders.remove(&path) {
            true => Ok(()),
            false => refuse(ErrorKind::NotFound),
        }
    }

    fn folder_list(&mut self, path: &str, limit: usize) -> Answer<Vec<String>> {
        let path = plain(path);
        if !self.is_folder(&path) {
            return refuse(match self.files.contains_key(&path) {
                true => ErrorKind::NotADirectory,
                false => ErrorKind::NotFound,
            });
        }
        let known = self.files.keys().chain(&self.folders);
        let inside = known.filter(|known| parent(known) == path);
        let name = |known: &String| known[path.len()..].trim_start_matches('/').to_string();
        let mut names: Vec<String> = inside.map(name).collect();
        names.sort();
        match names.len() > limit {
            true => Err(too_many(limit, "nom")),
            false => Ok(names),
        }
    }

    fn folder_create(&mut self, path: &str) -> Answer<bool> {
        let path = plain(path);
        if self.files.contains_key(&path) {
            return refuse(ErrorKind::AlreadyExists);
        }
        let is_new = !self.is_folder(&path);
        self.add_folders(&path);
        Ok(is_new)
    }

    fn folder_temporary(&mut self, prefix: &str) -> Answer<String> {
        if !services::is_plain_name(prefix) {
            return refuse(ErrorKind::InvalidInput);
        }
        self.temporary += 1;
        let path = format!("{TEMPORARY}/{prefix}-{}", self.temporary);
        self.add_folders(&path);
        Ok(path)
    }

    fn net_listen(&mut self, port: i64) -> Answer<i64> {
        if let Some(live) = &mut self.live {
            return live.listen(port);
        }
        let port = i64::from(services::port_of(port)?);
        let port = if port == 0 { FREE_PORT } else { port };
        if self.is_listening {
            return Err(format!("déjà à l'écoute sur le port {port}"));
        }
        self.is_listening = true;
        self.note(&format!("ecoute {port}"));
        Ok(port)
    }

    fn net_stop(&mut self) {
        if self.live.is_some() {
            return live::send(b'S', 0, &[]);
        }
        if self.is_listening {
            self.note("arrete");
        }
        self.is_listening = false;
    }

    fn net_connect(&mut self, port: i64, milliseconds: i64) -> Answer<i64> {
        if let Some(live) = &mut self.live {
            return live.connect(port, milliseconds);
        }
        services::port_of(port)?;
        if self.script.front().is_some_and(|line| line == "refuse") {
            self.script.pop_front();
            return refuse(ErrorKind::ConnectionRefused);
        }
        self.count += 1;
        self.clients.insert(self.count, None);
        self.note(&format!("connecte {}", self.count));
        Ok(self.count)
    }

    fn net_send(&mut self, client: i64, content: &[u8]) -> Answer<()> {
        if self.live.is_some() {
            services::check_sent(content.len(), 0)?;
            live::send(b'D', client, content);
            return Ok(());
        }
        let Some(pending) = self.clients.get_mut(&client) else {
            return Err("connexion fermée".to_string());
        };
        services::check_sent(content.len(), pending.unwrap_or(0))?;
        if let Some(pending) = pending {
            *pending += content.len();
        }
        self.sent.entry(client).or_default().extend(content);
        Ok(())
    }

    fn net_close(&mut self, client: i64) {
        if self.live.is_some() {
            return live::send(b'X', client, &[]);
        }
        if self.clients.remove(&client).is_some() {
            self.note(&format!("ferme {client}"));
        }
    }

    fn net_next(&mut self, milliseconds: i64) -> Event {
        if let Some(live) = &mut self.live {
            return live.next(milliseconds);
        }
        while let Some(line) = self.script.pop_front() {
            let mut words = line.split(' ');
            let verb = words.next().unwrap_or_default();
            let client = words.next().and_then(|word| word.parse().ok()).unwrap_or(0);
            let content = words.next().unwrap_or_default().as_bytes();
            let is_known = self.clients.contains_key(&client);
            match verb {
                "ouvre" if self.is_listening => {
                    self.count = client;
                    self.clients.insert(client, None);
                    return Event::Opened(client);
                }
                "recoit" if is_known => {
                    let digit = |byte: u8| char::from(byte).to_digit(16).unwrap_or(0) as u8;
                    let pairs = content.chunks_exact(2);
                    let bytes = pairs.map(|pair| (digit(pair[0]) << 4) | digit(pair[1]));
                    return Event::Received(client, bytes.collect());
                }
                "finit" | "coupe" if is_known => {
                    self.clients.remove(&client);
                    let cut = if verb == "coupe" {
                        "connexion coupée"
                    } else {
                        ""
                    };
                    return Event::Closed(client, cut.to_string());
                }
                "bloque" | "lit" if is_known => {
                    let pending = (verb == "bloque").then_some(0);
                    self.clients.insert(client, pending);
                }
                "attend" => break,
                // La connexion est déjà fermée, ou n'est jamais arrivée.
                _ => {}
            }
        }
        if self.script.is_empty() {
            self.quiet += 1;
            assert!(self.quiet < MAX_QUIET, "le programme attend toujours");
        }
        self.sleep(milliseconds);
        Event::Quiet
    }

    fn sleep(&mut self, milliseconds: i64) {
        if let Some(live) = &self.live {
            return live.sleep(milliseconds);
        }
        self.waited += milliseconds.max(0);
    }

    fn finish(&mut self) {
        let clients: Vec<i64> = self.clients.keys().copied().collect();
        for client in clients {
            self.net_close(client);
        }
    }
}
