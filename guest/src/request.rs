//! Demandes de `outils/invite.py` et réponses du banc. Chaque nombre a 8 octets, chaque suite
//! d'octets suit sa longueur.

/// Demandes encore à lire.
pub struct Requests(pub &'static [u8]);

/// Ce qu'une demande donne au programme.
pub struct Request {
    pub arguments: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
    pub input: &'static [u8],
}

impl Requests {
    fn take(&mut self, length: usize) -> &'static [u8] {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }

    pub fn number(&mut self) -> usize {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8));
        u64::from_le_bytes(bytes) as usize
    }

    fn bytes(&mut self) -> &'static [u8] {
        let length = self.number();
        self.take(length)
    }

    fn text(&mut self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }

    pub fn request(&mut self) -> Request {
        let arguments = (0..self.number()).map(|_| self.text()).collect();
        let files = (0..self.number()).map(|_| (self.text(), self.bytes().to_vec()));
        Request {
            arguments,
            files: files.collect(),
            input: self.bytes(),
        }
    }
}

/// Réponse telle que `outils/invite.py` la lit.
pub fn answer(code: u8, ticks: u64, parts: [&[u8]; 2], files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut answer = Vec::new();
    let mut push = |value: u64, bytes: &[u8]| {
        answer.extend_from_slice(&value.to_le_bytes());
        answer.extend_from_slice(bytes);
    };
    push(u64::from(code), &[]);
    push(ticks, &[]);
    for part in parts {
        push(part.len() as u64, part);
    }
    push(files.len() as u64, &[]);
    for (name, content) in files {
        push(name.len() as u64, name.as_bytes());
        push(content.len() as u64, content);
    }
    answer
}
