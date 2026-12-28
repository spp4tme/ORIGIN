//! Fichiers, dossiers et connexions du PC. La commande `nova` et les programmes natifs s'en
//! servent : `nova build` joint ce fichier au programme qu'il produit.
//!
//! Les connexions restent sur la boucle locale. Chacune a un fil qui la lit et, dès qu'elle
//! envoie, un fil qui y écrit : une connexion lente ne retient jamais le programme ni les autres.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, process};

use super::services::{self, Answer, Event, Mode, Services, reason, too_many};

/// Ce PC, avec les droits de la personne qui lance le programme.
#[derive(Default)]
pub struct Computer {
    net: Net,
}

fn say(error: io::Error) -> String {
    reason(&error)
}

fn wait_of(milliseconds: i64) -> Duration {
    Duration::from_millis(u64::try_from(milliseconds).unwrap_or(0))
}

impl Services for Computer {
    fn file_kind(&mut self, path: &str) -> i64 {
        match fs::metadata(path) {
            Err(_) => 0,
            Ok(found) if found.is_file() => 1,
            Ok(found) if found.is_dir() => 2,
            Ok(_) => 3,
        }
    }

    fn file_size(&mut self, path: &str) -> Answer<i64> {
        let found = fs::metadata(path).map_err(say)?;
        match found.is_dir() {
            true => Err(say(io::ErrorKind::IsADirectory.into())),
            false => Ok(i64::try_from(found.len()).unwrap_or(i64::MAX)),
        }
    }

    fn file_read(&mut self, path: &str, limit: usize) -> Answer<Vec<u8>> {
        let mut content = Vec::new();
        let source = open(path)?;
        let read = source.take(limit as u64 + 1).read_to_end(&mut content);
        read.map_err(say)?;
        match content.len() > limit {
            true => Err(too_many(limit, "octet")),
            false => Ok(content),
        }
    }

    fn file_open(&mut self, path: &str) -> Answer<Box<dyn Read>> {
        Ok(Box::new(open(path)?))
    }

    fn file_same(&mut self, path: &str, other: &str) -> bool {
        matches!((fs::canonicalize(path), fs::canonicalize(other)), (Ok(one), Ok(two)) if one == two)
    }

    fn file_write(&mut self, path: &str, content: &[u8], mode: Mode) -> Answer<()> {
        let place = Path::new(path);
        let written = match (mode, fs::symlink_metadata(place)) {
            (Mode::Append, _) => {
                let file = OpenOptions::new().append(true).create(true).open(place);
                file.and_then(|mut file| file.write_all(content))
            }
            (Mode::Create, Ok(_)) => Err(io::ErrorKind::AlreadyExists.into()),
            (Mode::Create, Err(_)) => write_beside(place, content, None, |other| {
                move_without_replacing(other, place)
            }),
            (Mode::Replace, Ok(present)) if present.is_file() => {
                write_beside(place, content, Some(present), |other| {
                    fs::rename(other, place)
                })
            }
            (Mode::Replace, Err(error)) if error.kind() == io::ErrorKind::NotFound => {
                write_beside(place, content, None, |other| fs::rename(other, place))
            }
            // Un lien, un tube ou un appareil s'écrit là où il mène.
            (Mode::Replace, _) => fs::write(place, content),
        };
        written.map_err(say)
    }

    fn file_move(&mut self, path: &str, target: &str) -> Answer<()> {
        fs::symlink_metadata(path).map_err(say)?;
        let moved = match is_respelled(path, target) {
            true => fs::rename(path, target),
            false => move_without_replacing(Path::new(path), Path::new(target)),
        };
        moved.map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "dossier d'arrivée introuvable".to_string(),
            _ => say(error),
        })
    }

    fn file_remove(&mut self, path: &str) -> Answer<()> {
        let found = fs::symlink_metadata(path).map_err(say)?;
        let removed = match found.is_dir() {
            true => fs::remove_dir(path),
            false => fs::remove_file(path),
        };
        removed.map_err(say)
    }

    fn folder_list(&mut self, path: &str, limit: usize) -> Answer<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(path).map_err(|error| not_a_folder(path, error))? {
            if names.len() == limit {
                return Err(too_many(limit, "nom"));
            }
            let name = entry.map_err(say)?.file_name();
            names.push(name.to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    fn folder_create(&mut self, path: &str) -> Answer<bool> {
        if fs::metadata(path).is_ok_and(|found| found.is_dir()) {
            return Ok(false);
        }
        fs::create_dir_all(path).map_err(say)?;
        Ok(true)
    }

    fn folder_temporary(&mut self, prefix: &str) -> Answer<String> {
        if !services::is_plain_name(prefix) {
            return Err(say(io::ErrorKind::InvalidInput.into()));
        }
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
        let instant = elapsed.map_or(0, |elapsed| elapsed.as_nanos());
        for rank in 0..100 {
            let name = format!("{prefix}-{}-{instant:x}-{rank}", process::id());
            let place = env::temp_dir().join(name);
            match fs::create_dir(&place) {
                Ok(()) => return Ok(place.to_string_lossy().into_owned()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(say(error)),
            }
        }
        Err(say(io::ErrorKind::AlreadyExists.into()))
    }

    fn net_listen(&mut self, port: i64) -> Answer<i64> {
        self.net.listen(services::port_of(port)?)
    }

    fn net_stop(&mut self) {
        self.net.stop();
    }

    fn net_connect(&mut self, port: i64, milliseconds: i64) -> Answer<i64> {
        self.net
            .connect(services::port_of(port)?, wait_of(milliseconds))
    }

    fn net_send(&mut self, client: i64, content: &[u8]) -> Answer<()> {
        self.net.send(client, content)
    }

    fn net_close(&mut self, client: i64) {
        self.net.close(client);
    }

    fn net_next(&mut self, milliseconds: i64) -> Event {
        self.net.next(wait_of(milliseconds))
    }

    fn sleep(&mut self, milliseconds: i64) {
        thread::sleep(wait_of(milliseconds));
    }

    fn finish(&mut self) {
        self.net.finish();
    }
}

// --- Fichiers ---

/// Ouvre un fichier. Windows et Linux ne disent pas la même chose d'un dossier.
fn open(path: &str) -> Answer<File> {
    let is_folder = || fs::metadata(path).is_ok_and(|found| found.is_dir());
    match File::open(path) {
        _ if is_folder() => Err(say(io::ErrorKind::IsADirectory.into())),
        file => file.map_err(say),
    }
}

/// Windows confond un fichier et un dossier absent.
fn not_a_folder(path: &str, error: io::Error) -> String {
    match fs::metadata(path) {
        Ok(found) if !found.is_dir() => say(io::ErrorKind::NotADirectory.into()),
        _ => say(error),
    }
}

/// Vrai si ces deux noms, qui ne diffèrent que par leurs majuscules, sont ceux d'un même fichier.
fn is_respelled(path: &str, target: &str) -> bool {
    path != target
        && path.to_lowercase() == target.to_lowercase()
        && fs::symlink_metadata(target).is_ok_and(|found| !found.is_symlink())
        && matches!((fs::canonicalize(path), fs::canonicalize(target)), (Ok(one), Ok(other)) if one == other)
}

/// Écrit un fichier voisin, puis lui donne son nom : personne ne voit un contenu incomplet.
fn write_beside(
    place: &Path,
    content: &[u8],
    present: Option<fs::Metadata>,
    name: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let own_name = place.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let own_name = own_name.to_string_lossy();
    let mut rank = 0;
    let (other, mut file) = loop {
        let other = place.with_file_name(format!("{own_name}.{}-{rank}.tmp", process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&other) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && rank < 100 => rank += 1,
            file => break (other, file?),
        }
    };
    let written = file.write_all(content);
    let written = written.and_then(|()| match present {
        Some(present) => file.set_permissions(present.permissions()),
        None => Ok(()),
    });
    drop(file);
    let written = written.and_then(|()| name(&other));
    if written.is_err() {
        let _ = fs::remove_file(&other);
    }
    written
}

/// Un second nom ne peut pas remplacer un fichier : aucun autre programme ne peut se glisser entre
/// un contrôle et le déplacement. Un dossier, ou un disque qui n'accepte qu'un nom par fichier,
/// n'a que ce contrôle.
fn move_without_replacing(path: &Path, target: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_file() {
        match fs::hard_link(path, target) {
            Ok(()) => {
                return fs::remove_file(path).inspect_err(|_| {
                    let _ = fs::remove_file(target);
                });
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error),
            Err(_) => {}
        }
    }
    match fs::symlink_metadata(target) {
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(_) => fs::rename(path, target),
    }
}

// --- Connexions ---

/// Connexions ouvertes à la fois. Les suivantes sont refusées.
const MAX_CLIENTS: usize = 256;
/// Événements qui attendent le programme. Au-delà, les lectures s'arrêtent, puis les envois de
/// l'autre côté.
const MAX_EVENTS: usize = 64;
/// Octets lus en une fois.
const READ_BYTES: usize = 1 << 14;
/// Délai laissé à l'autre côté pour lire la fin de ce qui lui est envoyé.
const LINGER: Duration = Duration::from_secs(2);

/// Ce que les fils envoient au programme.
enum Message {
    Opened(TcpStream),
    Received(i64, Vec<u8>),
    Closed(i64, String),
}

#[derive(Default)]
struct Net {
    listener: Option<Listener>,
    channel: Option<(SyncSender<Message>, Receiver<Message>)>,
    /// Messages sortis du canal pour lui faire de la place.
    waiting: VecDeque<Message>,
    clients: BTreeMap<i64, Client>,
    /// Connexions fermées par le programme dont l'autre côté n'a pas encore fini.
    leaving: Vec<(Instant, Client)>,
    /// Connexions numérotées jusqu'ici.
    count: i64,
}

struct Listener {
    port: u16,
    is_stopped: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}

struct Client {
    stream: TcpStream,
    outbox: Arc<Outbox>,
    /// Vrai dès que le programme ne veut plus rien recevoir d'elle.
    is_closed: Arc<AtomicBool>,
    reader: JoinHandle<()>,
    writer: Option<JoinHandle<()>>,
}

/// Octets qui attendent que la connexion les accepte.
#[derive(Default)]
struct Outbox {
    state: Mutex<Pending>,
    change: Condvar,
}

#[derive(Default)]
struct Pending {
    content: Vec<u8>,
    /// Octets en cours d'envoi, sortis de `content`.
    leaving: usize,
    is_over: bool,
    /// Raison pour laquelle la connexion n'accepte plus rien.
    failure: Option<String>,
}

impl Outbox {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self) {
        self.lock().is_over = true;
        self.change.notify_all();
    }
}

impl Net {
    fn sender(&mut self) -> SyncSender<Message> {
        let channel = self.channel.get_or_insert_with(|| sync_channel(MAX_EVENTS));
        channel.0.clone()
    }

    fn listen(&mut self, port: u16) -> Answer<i64> {
        if let Some(listener) = &self.listener {
            return Err(format!("déjà à l'écoute sur le port {}", listener.port));
        }
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(say)?;
        let port = socket.local_addr().map_err(say)?.port();
        let (is_stopped, sender) = (Arc::new(AtomicBool::new(false)), self.sender());
        let stopped = is_stopped.clone();
        let worker = thread::spawn(move || {
            loop {
                let received = socket.accept();
                if stopped.load(Ordering::Acquire) {
                    return;
                }
                match received {
                    Ok((stream, _)) => {
                        if sender.send(Message::Opened(stream)).is_err() {
                            return;
                        }
                    }
                    // Une connexion abandonnée avant d'être acceptée n'arrête pas l'écoute.
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        self.listener = Some(Listener {
            port,
            is_stopped,
            worker,
        });
        Ok(i64::from(port))
    }

    fn stop(&mut self) {
        let Some(listener) = self.listener.take() else {
            return;
        };
        listener.is_stopped.store(true, Ordering::Release);
        // Une dernière connexion réveille le fil qui attend. Il peut aussi attendre de la place.
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, listener.port));
        let _ = TcpStream::connect_timeout(&address, LINGER);
        let end = Instant::now() + LINGER;
        while !listener.worker.is_finished() && Instant::now() < end {
            self.make_room();
            thread::sleep(Duration::from_millis(1));
        }
        self.make_room();
        // Une connexion que le programme n'a pas encore vue ne le sera pas.
        self.waiting
            .retain(|message| !matches!(message, Message::Opened(_)));
    }

    fn make_room(&mut self) {
        if let Some((_, receiver)) = &self.channel {
            self.waiting.extend(receiver.try_iter());
        }
    }

    fn connect(&mut self, port: u16, wait: Duration) -> Answer<i64> {
        if self.clients.len() >= MAX_CLIENTS {
            return Err(too_many(MAX_CLIENTS, "connexion"));
        }
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let wait = wait.max(Duration::from_millis(1));
        let stream = TcpStream::connect_timeout(&address, wait).map_err(say)?;
        self.follow(stream).map_err(say)
    }

    /// Numérote une connexion et commence à la lire.
    fn follow(&mut self, stream: TcpStream) -> io::Result<i64> {
        // Un message part dès qu'il est écrit, sans en attendre d'autres.
        stream.set_nodelay(true)?;
        self.count += 1;
        let number = self.count;
        let (mut source, sender) = (stream.try_clone()?, self.sender());
        let is_closed = Arc::new(AtomicBool::new(false));
        let closed = is_closed.clone();
        let reader = thread::spawn(move || {
            let mut buffer = vec![0; READ_BYTES];
            let reason = loop {
                match source.read(&mut buffer) {
                    Ok(0) => break String::new(),
                    Ok(_) if closed.load(Ordering::Acquire) => {}
                    Ok(count) => {
                        let content = buffer[..count].to_vec();
                        if sender.send(Message::Received(number, content)).is_err() {
                            return;
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => break say(error),
                }
            };
            if !closed.load(Ordering::Acquire) {
                let _ = sender.send(Message::Closed(number, reason));
            }
        });
        let client = Client {
            stream,
            outbox: Arc::default(),
            is_closed,
            reader,
            writer: None,
        };
        self.clients.insert(number, client);
        Ok(number)
    }

    fn send(&mut self, number: i64, content: &[u8]) -> Answer<()> {
        let Some(client) = self.clients.get_mut(&number) else {
            return Err("connexion fermée".to_string());
        };
        if client.writer.is_none() {
            let (outbox, stream) = (client.outbox.clone(), client.stream.try_clone());
            let stream = stream.map_err(say)?;
            client.writer = Some(thread::spawn(move || write_all(&outbox, stream)));
        }
        let mut pending = client.outbox.lock();
        if let Some(failure) = &pending.failure {
            return Err(failure.clone());
        }
        services::check_sent(content.len(), pending.content.len() + pending.leaving)?;
        pending.content.extend_from_slice(content);
        drop(pending);
        client.outbox.change.notify_one();
        Ok(())
    }

    fn close(&mut self, number: i64) {
        let Some(client) = self.clients.remove(&number) else {
            return;
        };
        client.is_closed.store(true, Ordering::Release);
        client.outbox.end();
        if client.writer.is_none() {
            let _ = client.stream.shutdown(Shutdown::Write);
        }
        self.leaving.push((Instant::now() + LINGER, client));
        self.let_go();
    }

    /// Oublie les connexions finies, et coupe celles qui tardent.
    fn let_go(&mut self) {
        let now = Instant::now();
        self.leaving.retain(|(end, client)| {
            let is_late = now >= *end;
            if is_late {
                let _ = client.stream.shutdown(Shutdown::Both);
            }
            !is_late && !(client.reader.is_finished() && client.has_sent())
        });
    }

    fn next(&mut self, wait: Duration) -> Event {
        self.let_go();
        let end = Instant::now() + wait;
        loop {
            let message = match self.waiting.pop_front() {
                Some(message) => message,
                None => {
                    let rest = end.saturating_duration_since(Instant::now());
                    let Some((_, receiver)) = &self.channel else {
                        thread::sleep(rest);
                        return Event::Quiet;
                    };
                    match receiver.recv_timeout(rest) {
                        Ok(message) => message,
                        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                            return Event::Quiet;
                        }
                    }
                }
            };
            match message {
                Message::Opened(stream) => {
                    // Au-delà de cette limite, la connexion se ferme sans que le programme la voie.
                    if self.listener.is_some()
                        && self.clients.len() < MAX_CLIENTS
                        && let Ok(number) = self.follow(stream)
                    {
                        return Event::Opened(number);
                    }
                }
                Message::Received(number, content) if self.clients.contains_key(&number) => {
                    return Event::Received(number, content);
                }
                Message::Closed(number, reason) if self.clients.contains_key(&number) => {
                    self.close(number);
                    return Event::Closed(number, reason);
                }
                // Le programme a déjà fermé cette connexion.
                Message::Received(..) | Message::Closed(..) => {}
            }
        }
    }

    fn finish(&mut self) {
        let numbers: Vec<i64> = self.clients.keys().copied().collect();
        for number in numbers {
            self.close(number);
        }
        while !self.leaving.is_empty() {
            self.make_room();
            self.let_go();
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Client {
    /// Vrai si plus rien n'attend d'être envoyé.
    fn has_sent(&self) -> bool {
        self.writer.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

/// Fil d'une connexion qui envoie : écrit ce qui attend, dans l'ordre, puis dit la fin.
fn write_all(outbox: &Outbox, mut stream: TcpStream) {
    let mut content = Vec::new();
    loop {
        let mut pending = outbox.lock();
        pending.leaving = 0;
        while pending.content.is_empty() && !pending.is_over {
            let woken = outbox.change.wait(pending);
            pending = woken.unwrap_or_else(PoisonError::into_inner);
        }
        if pending.content.is_empty() {
            let _ = stream.shutdown(Shutdown::Write);
            return;
        }
        content.clear();
        std::mem::swap(&mut content, &mut pending.content);
        pending.leaving = content.len();
        drop(pending);
        if let Err(error) = stream.write_all(&content) {
            let mut pending = outbox.lock();
            pending.failure = Some(say(error));
            pending.leaving = 0;
            pending.content.clear();
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier neuf, effacé à la fin du test.
    struct Folder(String);

    impl Folder {
        fn new(computer: &mut Computer) -> Self {
            Folder(computer.folder_temporary("nova-essai").expect("dossier"))
        }

        fn path(&self, name: &str) -> String {
            format!("{}/{name}", self.0)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_failed_write_keeps_the_previous_content() {
        let mut computer = Computer::default();
        let folder = Folder::new(&mut computer);
        let path = folder.path("a.txt");
        assert_eq!(computer.file_write(&path, b"ancien", Mode::Replace), Ok(()));
        assert_eq!(computer.file_write(&path, b"neuf", Mode::Replace), Ok(()));
        assert_eq!(computer.file_write(&path, b"+", Mode::Append), Ok(()));
        assert_eq!(computer.file_read(&path, 5), Ok(b"neuf+".to_vec()));
        let mut rights = fs::metadata(&path).expect("droits").permissions();
        rights.set_readonly(true);
        fs::set_permissions(&path, rights.clone()).expect("droits");
        // Windows refuse de remplacer un fichier en lecture seule, Linux non : l'un des deux
        // contenus est là, entier, et aucun fichier provisoire ne reste.
        let written = computer.file_write(&path, b"autre", Mode::Replace);
        let content = computer.file_read(&path, 100);
        assert_eq!(content == Ok(b"autre".to_vec()), written.is_ok());
        assert!(written.is_ok() || content == Ok(b"neuf+".to_vec()));
        assert_eq!(computer.folder_list(&folder.0, 9), Ok(vec!["a.txt".into()]));
        let taken = computer.file_write(&path, b"x", Mode::Create);
        assert_eq!(taken, Err("existe déjà".to_string()));
        assert!(computer.file_same(&path, &folder.path("./a.txt")));
        assert!(!computer.file_same(&path, &folder.path("b.txt")));
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        fs::set_permissions(&path, rights).expect("droits");
        let refused = computer.file_write(&folder.path("absent/a.txt"), b"x", Mode::Replace);
        assert_eq!(refused, Err("introuvable".to_string()));
    }

    #[test]
    fn a_move_never_replaces() {
        let mut computer = Computer::default();
        let folder = Folder::new(&mut computer);
        let (one, other) = (folder.path("un.txt"), folder.path("deux.txt"));
        let present = Err("existe déjà".to_string());
        assert_eq!(computer.file_write(&one, b"1", Mode::Create), Ok(()));
        assert_eq!(computer.file_write(&other, b"2", Mode::Create), Ok(()));
        assert_eq!(computer.file_move(&one, &other), present);
        assert_eq!(computer.file_move(&one, &one), present);
        assert_eq!(computer.file_read(&other, 1), Ok(b"2".to_vec()));
        // Changer les majuscules est permis, sur un disque qui les distingue ou non.
        let respelled = folder.path("UN.txt");
        assert_eq!(computer.file_move(&one, &respelled), Ok(()));
        let names = computer.folder_list(&folder.0, 9);
        assert_eq!(names, Ok(vec!["UN.txt".into(), "deux.txt".into()]));
        let inside = folder.path("sous");
        assert_eq!(computer.folder_create(&inside), Ok(true));
        assert_eq!(computer.folder_create(&inside), Ok(false));
        assert_eq!(computer.file_move(&inside, &other), present);
        assert_eq!(computer.file_move(&inside, &folder.path("neuf")), Ok(()));
        let missing = computer.file_move(&other, &folder.path("absent/x"));
        assert_eq!(missing, Err("dossier d'arrivée introuvable".to_string()));
        assert_eq!(computer.file_read(&other, 1), Ok(b"2".to_vec()));
    }

    /// Service dont l'autre côté est une connexion ordinaire.
    fn serve(computer: &mut Computer) -> SocketAddr {
        let port = computer.net_listen(0).expect("port");
        SocketAddr::from(([127, 0, 0, 1], u16::try_from(port).expect("port")))
    }

    fn opened(computer: &mut Computer) -> i64 {
        match computer.net_next(5000) {
            Event::Opened(client) => client,
            other => panic!("connexion attendue, {other:?} trouvé"),
        }
    }

    /// Octets reçus jusqu'à ce que le total soit atteint.
    fn received(computer: &mut Computer, client: i64, count: usize) -> Vec<u8> {
        let mut content = Vec::new();
        while content.len() < count {
            match computer.net_next(5000) {
                Event::Received(from, part) if from == client => content.extend(part),
                other => panic!("octets attendus, {other:?} trouvé"),
            }
        }
        content
    }

    #[test]
    fn everything_sent_arrives_before_the_end() {
        let mut computer = Computer::default();
        let address = serve(&mut computer);
        let mut peer = TcpStream::connect(address).expect("connexion");
        let client = opened(&mut computer);
        assert_eq!(computer.net_next(0), Event::Quiet);
        peer.write_all(b"question").expect("envoi");
        assert_eq!(received(&mut computer, client, 8), b"question");
        let large = vec![7; 700_000];
        assert_eq!(computer.net_send(client, &large), Ok(()));
        assert_eq!(computer.net_send(client, b"fin"), Ok(()));
        // La fermeture attend que tout soit parti.
        computer.net_close(client);
        let refused = Err("connexion fermée".to_string());
        assert_eq!(computer.net_send(client, b"x"), refused);
        let mut content = Vec::new();
        peer.read_to_end(&mut content).expect("lecture");
        assert_eq!(content.len(), large.len() + 3);
        assert!(content.ends_with(b"\x07fin"));
        drop(peer);
        computer.finish();
        assert!(computer.net.clients.is_empty() && computer.net.leaving.is_empty());
    }

    #[test]
    fn a_slow_client_does_not_hold_the_others() {
        let mut computer = Computer::default();
        let address = serve(&mut computer);
        let _slow = TcpStream::connect(address).expect("connexion");
        let slow = opened(&mut computer);
        let mut quick = TcpStream::connect(address).expect("connexion");
        let client = opened(&mut computer);
        // La file de celui qui ne lit pas se remplit, puis refuse.
        let block = vec![1; 1 << 16];
        let sent = (0..1000).position(|_| computer.net_send(slow, &block).is_err());
        assert!(sent.is_some_and(|count| count >= MAX_BLOCKS), "{sent:?}");
        for _ in 0..50 {
            quick.write_all(b"a").expect("envoi");
            assert_eq!(received(&mut computer, client, 1), b"a");
            assert_eq!(computer.net_send(client, b"b"), Ok(()));
            let mut answer = [0];
            quick.read_exact(&mut answer).expect("réponse");
            assert_eq!(&answer, b"b");
        }
        // La fin du programme ne l'attend pas indéfiniment.
        let start = Instant::now();
        computer.finish();
        assert!(start.elapsed() < 3 * LINGER);
    }

    /// Blocs que la file accepte au moins, sans compter ceux que le système garde.
    const MAX_BLOCKS: usize = services::MAX_PENDING >> 16;

    #[test]
    fn the_port_is_free_once_the_service_stops() {
        let mut computer = Computer::default();
        let address = serve(&mut computer);
        let port = i64::from(address.port());
        assert!(computer.net_listen(0).is_err());
        let taken = Computer::default().net_listen(port);
        assert_eq!(taken, Err("port déjà pris".to_string()));
        computer.net_stop();
        assert_eq!(computer.net_next(0), Event::Quiet);
        let mut other = Computer::default();
        assert_eq!(other.net_listen(port), Ok(port));
        // Deux programmes se parlent, puis l'un part.
        let to_other = computer.net_connect(port, 1000).expect("connexion");
        let client = opened(&mut other);
        assert_eq!(computer.net_send(to_other, b"bonjour"), Ok(()));
        assert_eq!(received(&mut other, client, 7), b"bonjour");
        computer.net_close(to_other);
        assert_eq!(other.net_next(5000), Event::Closed(client, String::new()));
        other.net_stop();
        let refused = computer.net_connect(port, 1000);
        assert!(refused.is_err());
    }
}
