//! Compte ce que coûtent les textes d'un programme natif, si on le demande.
//!
//! `nova build --count` joint ce fichier avec `IS_ON` à vrai. Sans cette option, chaque appel
//! disparaît à la compilation : l'exécutable ne contient rien d'ici et ne va pas moins vite.

use std::cell::Cell;
use std::fmt::Write as _;

pub const IS_ON: bool = false;

/// Ce qui est compté : combien de fois, et combien d'octets.
#[derive(Clone, Copy)]
pub enum Count {
    /// Blocs reçus d'une source lue par lignes.
    Received,
    /// Débuts de lignes ramenés au début du bloc suivant.
    Moved,
    /// Lignes données au programme.
    Line,
    /// Lignes recopiées hors du bloc.
    Copied,
    /// Copies faites à la place de la ligne précédente, que plus personne ne tenait.
    Reused,
    /// Places laissées au programme, qui tient encore une ligne ou un morceau d'elle.
    Left,
    /// Morceaux qui désignent le texte dont ils viennent, sans copie.
    Shared,
    /// Morceaux recopiés.
    Cut,
    /// Détenteurs de plus pour un texte partagé.
    Held,
    /// Textes recopiés pour en donner un second.
    Cloned,
    /// Textes recopiés pour pouvoir grandir.
    Grown,
    /// Recherches d'un texte dans un autre, et octets parcourus.
    Searched,
}

/// Une ligne du compte rendu pour chaque sorte, dans le même ordre.
const NAMES: [&str; 12] = [
    "blocs lus",
    "restes ramenés",
    "lignes données",
    "lignes recopiées",
    "places réemployées",
    "places laissées",
    "morceaux partagés",
    "morceaux recopiés",
    "détenteurs ajoutés",
    "textes doublés",
    "textes agrandis",
    "recherches",
];

thread_local! {
    static COUNTS: [Cell<(u64, u64)>; NAMES.len()] = const { [const { Cell::new((0, 0)) }; NAMES.len()] };
}

/// Une fois de plus, pour ce nombre d'octets.
#[inline(always)]
pub fn add(count: Count, bytes: usize) {
    if IS_ON {
        COUNTS.with(|counts| {
            let (times, total) = counts[count as usize].get();
            counts[count as usize].set((times + 1, total + bytes as u64));
        });
    }
}

/// Les comptes, puis les remet à zéro.
pub fn report() -> String {
    let mut text = String::from("compte des textes :            fois         octets\n");
    COUNTS.with(|counts| {
        for (name, count) in NAMES.iter().zip(counts) {
            let (times, bytes) = count.replace((0, 0));
            let _ = writeln!(text, "  {name:<19}{times:>14} {bytes:>14}");
        }
    });
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un programme ordinaire ne paie rien.
    #[test]
    fn nothing_is_counted_unless_asked() {
        add(Count::Searched, 7);
        assert_eq!(IS_ON, report().contains('7'));
        assert_eq!(Count::Searched as usize + 1, NAMES.len());
    }
}
