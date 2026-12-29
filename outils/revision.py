"""Construit la commande nova d'une autre révision du dépôt, sans toucher aux fichiers de travail.

  py -3 outils/revision.py af99183        sources puis exécutable, dans target/revisions

La révision est extraite de Git dans un dossier à elle, avec ses propres produits de compilation :
rien n'est partagé avec la copie de travail. Python 3.8+, bibliothèque standard, git et cargo.
"""
import argparse
import hashlib
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
REVISIONS = RACINE / "target" / "revisions"
# Révision à laquelle les suivantes se comparent, si aucune autre n'est nommée.
BASE = RACINE / "outils" / "mesures" / "base.txt"


class Panne(Exception):
    """La révision ne peut pas être préparée, ou un exécutable n'est pas celui qu'on croit."""


def git(*arguments):
    proc = subprocess.run(["git", *arguments], cwd=str(RACINE), capture_output=True, check=False)
    if proc.returncode:
        raise Panne("git %s : %s" % (arguments[0], proc.stderr.decode("utf-8", "replace").strip()))
    return proc.stdout


def numero(nom):
    """Numéro complet d'une révision."""
    return git("rev-parse", "--verify", "--end-of-options", nom + "^{commit}").decode().strip()


def base():
    return BASE.read_text(encoding="utf-8").split()[0]


def extraire(nom):
    """Dossier qui contient les sources de cette révision, et rien d'autre."""
    entier = numero(nom)
    dossier = REVISIONS / entier[:12] / "source"
    if not dossier.is_dir():
        REVISIONS.mkdir(parents=True, exist_ok=True)
        # Un dossier à moitié rempli ne doit jamais passer pour la révision.
        neuf = Path(tempfile.mkdtemp(dir=str(REVISIONS)))
        try:
            with tarfile.open(fileobj=io.BytesIO(git("archive", "--format=tar", entier))) as archive:
                archive.extractall(str(neuf / "source"))
            dossier.parent.mkdir(exist_ok=True)
            os.replace(str(neuf / "source"), str(dossier))
        finally:
            shutil.rmtree(str(neuf), ignore_errors=True)
    return dossier


def construire(nom):
    """Exécutable de cette révision."""
    dossier = extraire(nom)
    produits = dossier.parent / "cargo"
    commande = ["cargo", "build", "--quiet", "--locked", "--release", "-p", "nova", "--target-dir", str(produits)]
    proc = subprocess.run(commande, cwd=str(dossier), capture_output=True, check=False)
    if proc.returncode:
        raise Panne("construction de %s\n%s" % (nom, proc.stderr.decode("utf-8", "replace")))
    return produits / "release" / ("nova.exe" if os.name == "nt" else "nova")


# --- Quel soutien un exécutable joint-il à ses programmes ? ---

def joints(moteur):
    """Fichiers que ce nova ajoute au Rust d'un programme : nom et contenu."""
    with tempfile.TemporaryDirectory() as dossier:
        (Path(dossier) / "p.nova").write_text("nova next\n\n1 : show\n", encoding="utf-8", newline="\n")
        subprocess.run([str(moteur), "build", "--rust", "rust", "p.nova"], cwd=dossier, check=True, timeout=300)
        produits = sorted((Path(dossier) / "rust").iterdir())
        return {un.name: un.read_bytes() for un in produits if un.name != "main.rs"}


def empreinte(fichiers):
    somme = hashlib.sha256()
    for nom, contenu in sorted(fichiers.items()):
        somme.update(b"%s %d\n" % (nom.encode(), len(contenu)) + contenu)
    return somme.hexdigest()[:12]


def verifier(moteur, lire, qui):
    """Empreinte du soutien joint par ce nova. Une panne si ce n'est pas celui que `lire` donne."""
    obtenus = joints(moteur)
    for nom, contenu in obtenus.items():
        if contenu != lire("nova/src/next/" + nom):
            raise Panne("%s joint un autre %s que celui de sa révision" % (qui, nom))
    return empreinte(obtenus)


def de_la_revision(nom):
    entier = numero(nom)
    return lambda chemin: git("show", "%s:%s" % (entier, chemin))


def de_la_copie(chemin):
    return (RACINE / chemin).read_bytes()


def decrire_la_copie():
    """Révision de la copie de travail, et si nova y a changé depuis."""
    est_changee = bool(git("status", "--porcelain", "--", "nova", "nova-vm").strip())
    return numero("HEAD") + (" et des changements non commis" if est_changee else "")


def main():
    options = argparse.ArgumentParser(description="Construit la commande nova d'une autre révision.")
    options.add_argument("revision", nargs="?", help="numéro ou nom, la base de référence sinon")
    options.add_argument("--sources", action="store_true", help="les sources seulement")
    choix = options.parse_args()
    nom = choix.revision or base()
    try:
        print(extraire(nom) if choix.sources else construire(nom))
    except Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
