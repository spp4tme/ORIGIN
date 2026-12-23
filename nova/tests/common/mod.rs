//! Aides partagées par les tests d'intégration.
#![allow(dead_code)] // Chaque fichier de tests n'en utilise qu'une partie.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub mod engines;

/// Chemin donné depuis la racine du projet.
pub fn project(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative)
}

/// Chemin dans le dossier temporaire réservé par Cargo à ces tests.
pub fn temporary(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

pub fn write_temporary(name: &str, content: &[u8]) -> PathBuf {
    let path = temporary(name);
    fs::write(&path, content).expect("écriture d'un fichier de test");
    path
}

/// Écrit ces fichiers dans un dossier de test et rend son chemin.
pub fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = temporary(name);
    for (path, content) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().expect("dossier")).expect("dossier de test");
        fs::write(path, content).expect("écriture d'un fichier de test");
    }
    folder
}

/// Lance le vrai exécutable.
pub fn nova<A: AsRef<OsStr>>(arguments: &[A]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nova"))
        .args(arguments)
        .output()
        .expect("l'exécutable nova doit démarrer")
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("les messages sont en UTF-8")
}

/// Lignes d'une table du corpus, sans l'en-tête, découpées en `N` colonnes.
pub fn table<const N: usize>(relative: &str) -> Vec<[String; N]> {
    let text = fs::read_to_string(project(relative)).expect("table du corpus");
    let columns = |line: &str| {
        let columns: Vec<String> = line.split('\t').map(String::from).collect();
        columns
            .try_into()
            .unwrap_or_else(|_| panic!("{N} colonnes attendues dans : {line}"))
    };
    let rows: Vec<[String; N]> = text.lines().skip(1).map(columns).collect();
    assert!(!rows.is_empty(), "table vide : {relative}");
    rows
}

/// Corpus du langage, dans l'ordre des versions.
pub const CORPORA: [&str; 5] = ["nova-0", "nova-1", "nova-2", "nova-3", "nova-4"];

/// Nom du fichier principal dans un cas qui est un dossier.
pub const MAIN: &str = "principal.nova";

/// Programme du corpus et ce qu'il doit produire.
pub struct Case {
    /// Dossier et nom, comme `nova-1/commentaires`.
    pub name: String,
    /// `ok` ou un code d'erreur.
    pub result: String,
    /// `ligne:colonne`, après le chemin et `:` dans un module, ou `-`.
    pub position: String,
    pub output: String,
}

impl Case {
    pub fn path(&self) -> PathBuf {
        program(&self.name)
    }
}

/// Fichier principal d'un cas. Celui du corpus des modules a son propre dossier.
pub fn program(name: &str) -> PathBuf {
    if name.starts_with("nova-4/") {
        project(&format!("corpus/{name}/{MAIN}"))
    } else {
        project(&format!("corpus/{name}.nova"))
    }
}

/// Nom complet d'un cas. Une table désigne un cas d'un autre corpus par son dossier.
fn qualified(corpus: &str, name: &str) -> String {
    if name.contains('/') {
        name.to_string()
    } else {
        format!("{corpus}/{name}")
    }
}

/// Tous les corpus. Une table remplace quelques attentes des précédentes.
pub fn cases() -> Vec<Case> {
    let mut cases = BTreeMap::new();
    let mut add = |corpus, [name, result, position, output]: [String; 4]| {
        let case = Case {
            name: qualified(corpus, &name),
            result,
            position,
            output: shown(&output),
        };
        cases.insert(case.name.clone(), case);
    };
    for corpus in CORPORA {
        let path = format!("corpus/{corpus}/attendus.tsv");
        if ["nova-0", "nova-1"].contains(&corpus) {
            for [name, result, position, output, _] in table(&path) {
                add(corpus, [name, result, position, output]);
            }
        } else {
            for [name, result, position, output, _steps, _] in table(&path) {
                add(corpus, [name, result, position, output]);
            }
        }
    }
    cases.into_values().collect()
}

/// Fichiers valides de chaque version du format : cas du langage, étapes, empreinte, octets.
pub fn valid_files(version: usize) -> Vec<[String; 4]> {
    let mut rows = table::<4>(&format!("corpus/nvc-{version}/valides.tsv"));
    for [name, ..] in &mut rows {
        *name = qualified(CORPORA[version - 1], name);
    }
    rows
}

/// Affichage décrit par une table du corpus : `\n` y est une fin de ligne, `\\` une barre.
pub fn shown(cell: &str) -> String {
    let (mut shown, mut characters) = (String::new(), cell.chars());
    while let Some(c) = characters.next() {
        shown.extend(match c {
            '\\' if characters.next() == Some('n') => Some('\n'),
            '-' if cell == "-" => None,
            _ => Some(c),
        });
    }
    shown
}

/// Échoue en montrant tous les écarts d'un coup, pour qu'un lancement suffise.
pub fn assert_no_gap(gaps: &[String], total: usize) {
    assert!(
        gaps.is_empty(),
        "{} écart(s) sur {total} cas :\n{}",
        gaps.len(),
        gaps.join("\n")
    );
}
