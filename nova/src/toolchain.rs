//! Du Rust produit à l'exécutable : lance `rustc` dans un dossier temporaire, puis met le
//! résultat à sa place. Rien n'y arrive si une étape échoue.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use nova::next::Produced;

/// Réglages de `rustc`, les mêmes que ceux des références Rust des mesures.
const OPTIONS: [&str; 6] = [
    "--edition=2024",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cpanic=abort",
    "-Cstrip=symbols",
    "-Coverflow-checks=off",
];

/// Dossier supprimé quand il n'est plus utile.
struct Workshop(PathBuf);

impl Workshop {
    fn new() -> io::Result<Workshop> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default().as_nanos();
        let folder = env::temp_dir().join(format!("nova-build-{}-{now}", process::id()));
        fs::create_dir(&folder)?;
        Ok(Workshop(folder))
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        // Ce dossier vient d'être créé ici, et personne d'autre n'en connaît le nom.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Compile ces fichiers en un exécutable placé en `target`.
pub fn compile(sources: &[Produced], target: &Path) -> Result<(), String> {
    let workshop = Workshop::new().map_err(|error| format!("dossier temporaire : {error}"))?;
    let folder = &workshop.0;
    for source in sources {
        let place = folder.join(source.name);
        fs::write(&place, &source.text).map_err(|error| format!("dossier temporaire : {error}"))?;
    }
    let program = folder.join(format!("programme{}", env::consts::EXE_SUFFIX));
    let rustc = env::var_os("NOVA_RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let output = Command::new(&rustc)
        .args(OPTIONS)
        .arg("--crate-name=programme")
        .arg("-o")
        .arg(&program)
        .arg(folder.join("main.rs"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            format!(
                "compilateur Rust introuvable ({error}). « nova build » emploie rustc : \
                 installez Rust, ou donnez son chemin dans NOVA_RUSTC"
            )
        })?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr);
        let details: String = details.chars().take(4000).collect();
        return Err(format!(
            "rustc refuse le Rust produit, c'est un défaut de NOVA\n{details}"
        ));
    }
    place(&program, target).map_err(|error| format!("« {} » : {error}", target.display()))
}

/// Met l'exécutable à sa place, d'un seul geste si le disque est le même.
fn place(program: &Path, target: &Path) -> io::Result<()> {
    if fs::rename(program, target).is_ok() {
        return Ok(());
    }
    fs::copy(program, target).map(drop)
}
