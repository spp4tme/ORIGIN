//! Édition d'un source, reconnue avant de le découper en jetons. Le contrat est
//! `docs/NOVA-NEXT.md`.
//!
//! La première ligne qui n'est ni vide ni un commentaire décide seule. Aucun programme
//! historique valide ne commence par `nova next` : un nom y est toujours suivi d'un symbole.

/// Grammaire que suit un source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// NOVA-0 à NOVA-4, sans marque particulière.
    Historical,
    /// Édition moderne, annoncée par `nova next`.
    Next,
}

impl Edition {
    /// Édition de ces octets, même s'ils ne forment pas de l'UTF-8.
    pub fn of(source: &[u8]) -> Edition {
        let source = source.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(source);
        let mut lines = source.split(|&byte| byte == b'\n').map(words);
        match lines.find(|words| !words.is_empty()) {
            Some(words) if words == [&b"nova"[..], b"next"] => Edition::Next,
            _ => Edition::Historical,
        }
    }
}

/// Mots d'une ligne, sans son commentaire ni son retour chariot.
fn words(line: &[u8]) -> Vec<&[u8]> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let comment = line.windows(2).position(|pair| pair == b"//");
    let words = line[..comment.unwrap_or(line.len())].split(|byte| matches!(byte, b' ' | b'\t'));
    words.filter(|word| !word.is_empty()).take(3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_mark_selects_the_next_edition() {
        for source in [
            "nova next",
            "nova next\n",
            "\u{FEFF}nova next\r\n6 : show\r\n",
            "\n\t\n// présentation\n  nova\tnext   // édition\nx is 1\n",
        ] {
            assert_eq!(Edition::of(source.as_bytes()), Edition::Next, "{source:?}");
        }
        for source in [
            "",
            "// nova next",
            "nova",
            "next nova",
            "nova next;",
            "nova next next",
            "novanext",
            "Nova next",
            "let nova = 1;\nnova next",
            "print(1);",
        ] {
            let edition = Edition::of(source.as_bytes());
            assert_eq!(edition, Edition::Historical, "{source:?}");
        }
        assert_eq!(Edition::of(b"nova next\n\xFF"), Edition::Next);
    }
}
