//! Aides partagées par les tests d'intégration.
#![allow(dead_code)] // Chaque fichier de tests n'en utilise qu'une partie.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Chemin donné depuis la racine du projet.
pub fn project(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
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

/// Programme de `corpus/nova-0/` et ce qu'il doit produire.
pub struct Case {
    pub name: String,
    /// `ok` ou un code d'erreur.
    pub result: String,
    /// `ligne:colonne`, ou `-`.
    pub position: String,
    pub output: String,
}

impl Case {
    pub fn path(&self) -> PathBuf {
        project(&format!("corpus/nova-0/{}.nova", self.name))
    }
}

pub fn cases() -> Vec<Case> {
    let case = |[name, result, position, output, _]: [String; 5]| {
        let output = if output == "-" {
            String::new()
        } else {
            output.replace("\\n", "\n")
        };
        Case {
            name,
            result,
            position,
            output,
        }
    };
    table("corpus/nova-0/attendus.tsv")
        .into_iter()
        .map(case)
        .collect()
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
