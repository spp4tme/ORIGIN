"""Construit un dossier de démonstration pour Windows, à utiliser sans connexion ni installation.

target/demonstration reçoit nova.exe, des exemples, des données fictives et un guide de cinq
minutes. nova.exe y est construit pour ne demander aucune bibliothèque à installer. Rien n'est
publié ni versionné. Un dossier que l'on a modifié n'est jamais remplacé.

Avec --essai, une copie placée ailleurs joue chaque commande du guide et les changements qu'il
propose. Contrat : docs/DEMOS.md. Python 3.8+, bibliothèque standard, Rust et Windows.

  py -3 outils/dossier.py
  py -3 outils/dossier.py --essai
"""
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
DOSSIER = RACINE / "target" / "demonstration"
CONSTRUCTION = RACINE / "target" / "demonstration-construction"
GUIDE, CONTENU = "GUIDE.txt", "CONTENU.txt"
# Nommés un par un : un fichier personnel posé dans examples n'entre pas dans le dossier.
FICHIERS = ["examples/" + nom for nom in (
    "tours.nova", "compte-a-rebours.nova", "planning.nova",
    "calculs/deploiement.nova", "calculs/deploiement.test", "calculs/durees.nova", "calculs/durees.test",
    "calculs/maintenance.nova", "calculs/maintenance.test",
    "maintenance/simuler.py", "maintenance/sites-fictifs.csv")]
# Bibliothèque C incluse, contenu identique d'une construction à l'autre, aucun chemin de ce PC.
OPTIONS = "-C target-feature=+crt-static -C link-arg=/Brepro -C link-arg=/PDBALTPATH:%_PDB%"
DE_WINDOWS = r"(kernel32|ntdll|bcryptprimitives|dbghelp|api-ms-win-core-[a-z0-9-]+)\.dll"


class Refus(Exception):
    """Dossier que l'on ne construit pas."""


def git(*arguments):
    return subprocess.run(["git", *arguments], cwd=str(RACINE), capture_output=True, check=True).stdout.decode("utf-8")


def construire():
    """nova.exe, qui ne demande que Windows."""
    env = dict(os.environ, RUSTFLAGS=OPTIONS)
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)  # passerait avant RUSTFLAGS
    commande = ["cargo", "build", "--release", "--offline", "--locked", "-p", "nova", "--target-dir", str(CONSTRUCTION)]
    if subprocess.run(commande, cwd=str(RACINE), env=env).returncode:
        raise Refus("nova.exe n'a pas été construit")
    octets = (CONSTRUCTION / "release" / "nova.exe").read_bytes()
    noms = {nom.decode("ascii").lower() for nom in re.findall(rb"[A-Za-z0-9_-]+\.(?:dll|DLL)", octets)}
    absents = sorted(nom for nom in noms if not re.fullmatch(DE_WINDOWS, nom))
    if absents:
        raise Refus("nova.exe demanderait %s, absent d'un Windows neuf" % ", ".join(absents))
    return octets


def assembler():
    """Contenu du dossier : chemin -> octets."""
    contenu = {"nova.exe": construire()}
    contenu.update({nom: (RACINE / nom).read_bytes() for nom in FICHIERS})
    # Le Bloc-notes de tous les Windows lit cette forme, accents compris.
    guide = (RACINE / "examples" / "demonstration" / GUIDE).read_text("utf-8")
    contenu[GUIDE] = b"\xef\xbb\xbf" + guide.replace("\n", "\r\n").encode("utf-8")
    prives = [texte.encode(code) for texte in (str(RACINE), str(Path.home())) for code in ("utf-8", "utf-16-le")]
    for nom, octets in contenu.items():
        if any(prive.lower() in octets.lower() for prive in prives):
            raise Refus("%s contient un chemin de ce PC" % nom)
    commit = git("rev-parse", "--short", "HEAD").strip()
    if git("status", "--porcelain", "--", "nova", "nova-vm", "examples"):
        commit += " et des changements locaux"
    lignes = ["%s  %8d  %s" % (hashlib.sha256(octets).hexdigest(), len(octets), nom) for nom, octets in contenu.items()]
    titre = "Contenu de ce dossier, construit depuis le commit %s.\nEmpreinte SHA-256, taille en octets, fichier.\n\n"
    contenu[CONTENU] = (titre % commit + "\n".join(lignes) + "\n").replace("\n", "\r\n").encode("utf-8-sig")
    return contenu


def trouver_changements(dossier):
    """Fichiers ajoutés, retirés ou modifiés depuis la construction de ce dossier."""
    liste = dossier / CONTENU
    connus = re.findall(r"^([0-9a-f]{64}) +\d+  (.+)$", liste.read_text("utf-8-sig"), re.M) if liste.is_file() else []
    connus = {nom: empreinte for empreinte, nom in connus}
    presents = {fichier.relative_to(dossier).as_posix() for fichier in dossier.rglob("*") if fichier.is_file()}
    changes = (presents - {CONTENU}) ^ set(connus)
    return sorted(changes | {nom for nom in presents & set(connus)
                             if hashlib.sha256((dossier / nom).read_bytes()).hexdigest() != connus[nom]})


def ecrire(contenu, dossier):
    """Remplace un dossier déjà construit, seulement s'il est resté tel quel."""
    anciens = []
    if dossier.exists():
        changes = trouver_changements(dossier)
        if changes:
            raise Refus("%s a changé depuis sa construction (%s). Le renommer pour le garder, puis relancer" % (
                dossier.name, ", ".join(changes[:5])))
        anciens = [fichier for fichier in dossier.rglob("*") if fichier.is_file()]
    for nom, octets in contenu.items():
        cible = dossier / nom
        cible.parent.mkdir(parents=True, exist_ok=True)
        cible.write_bytes(octets)
    for ancien in anciens:
        if ancien.relative_to(dossier).as_posix() not in contenu:
            ancien.unlink()


class Essai:
    """Une copie du dossier, comme sur un autre PC : le projet et ses outils n'y sont pas."""

    def __init__(self, racine):
        self.dossier, self.ecarts = Path(racine, "Démonstration de NOVA"), 0
        shutil.copytree(str(DOSSIER), str(self.dossier))
        systeme = Path(os.environ["SystemRoot"], "System32")
        chemins = [systeme, systeme / "WindowsPowerShell" / "v1.0"]
        chemins += [Path(shutil.which("py")).parent] if shutil.which("py") else []
        self.env = {nom: valeur for nom, valeur in os.environ.items()
                    if nom.upper() not in ("PATH", "RUSTFLAGS", "PYTHONUTF8") and not nom.upper().startswith("CARGO")}
        self.env.update(PATH=os.pathsep.join(map(str, chemins)), PYTHONIOENCODING="utf-8")

    def lancer(self, commande, ailleurs=False):
        """Commande tapée dans PowerShell, depuis le dossier ou non. Renvoie code, sortie et erreurs."""
        texte = "[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false; %s; exit $LASTEXITCODE" % commande
        proc = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", texte], capture_output=True,
                              cwd=str(self.dossier.parent if ailleurs else self.dossier), env=self.env, timeout=60)
        return proc.returncode, proc.stdout.decode("utf-8").strip(), proc.stderr.decode("utf-8", "replace")

    def comparer(self, nom, attendu, obtenu):
        if attendu != obtenu:
            self.ecarts += 1
            print("ÉCART %s\n  attendu %r\n  obtenu  %r" % (nom, attendu, obtenu))

    def changer(self, nom, avant, apres):
        """Ce que la personne fait dans le Bloc-notes."""
        fichier = self.dossier / nom
        texte = fichier.read_bytes().decode("utf-8")
        assert texte.count(avant) == 1, (nom, avant)
        fichier.write_bytes(texte.replace(avant, apres).encode("utf-8"))


def essayer(contenu):
    with tempfile.TemporaryDirectory(prefix="essai à part ") as racine:
        essai = Essai(racine)
        guide = (essai.dossier / GUIDE).read_text("utf-8-sig")
        commandes = re.findall(r"^  ((?:\.\\nova|py) .+)\n\n  (Réponse|Dernière ligne) : (.+)$", guide, re.M)
        essai.comparer("commandes du guide", len(re.findall(r"^  (?:\.\\nova|py) ", guide, re.M)), len(commandes))
        with ThreadPoolExecutor(4) as ensemble:  # elles ne font que lire
            reponses = list(ensemble.map(essai.lancer, [commande for commande, _, _ in commandes]))
        for (commande, forme, attendu), (code, sortie, erreur) in zip(commandes, reponses):
            if attendu.startswith("erreur["):
                essai.comparer(commande, (2, "", True), (code, sortie, attendu in erreur))
            else:  # le simulateur répond 1 : un de ses sites ne tient pas
                obtenu = sortie if forme == "Réponse" else sortie.splitlines()[-1:]
                essai.comparer(commande, (attendu if forme == "Réponse" else [attendu], commande.startswith("py ")),
                               (obtenu, code == 1))
        # Les trois changements proposés, puis les chemins complets depuis un autre dossier.
        essai.changer("examples/tours.nova", "= 6;", "= 9;")
        essai.comparer("neuf tours", (0, "63"), essai.lancer(r".\nova run examples/tours.nova")[:2])
        essai.changer("examples/calculs/deploiement.nova", "/ simultanes + 1;", "/ simultanes + 2;")
        code, sortie, _ = essai.lancer(r".\nova test examples/calculs/deploiement.test")
        essai.comparer("règle faussée", (6, True), (code, "ÉCHEC" in sortie))
        essai.changer("examples/calculs/deploiement.nova", "/ simultanes + 2;", "/ simultanes + 1;")
        essai.changer("examples/maintenance/sites-fictifs.csv", ";30;4;", ";30;5;")
        chemin = "& '%s\\nova.exe' run '%s\\examples\\planning.nova'" % (essai.dossier, essai.dossier)
        essai.comparer("autre dossier", (0, "96 false 5 72 true true -1"),
                       (lambda code, sortie, _: (code, " ".join(sortie.split())))(*essai.lancer(chemin, ailleurs=True)))
        code, sortie, _ = essai.lancer("py -3 '%s\\examples\\maintenance\\simuler.py'" % essai.dossier, ailleurs=True)
        essai.comparer("site corrigé", (1, True, ["2 sites sur 3 tiennent dans leur créneau."]),
                       (code, "marge de 18 min" in sortie, sortie.splitlines()[-1:]))
        # Relancer la construction ne doit pas effacer ce que la personne a changé.
        try:
            ecrire(contenu, essai.dossier)
            essai.comparer("dossier modifié", "refusé", "remplacé")
        except Refus:
            essai.comparer("programme gardé", True, "= 9;" in (essai.dossier / "examples/tours.nova").read_text("utf-8"))
    essai.comparer("dossier d'origine", [], trouver_changements(DOSSIER))
    print("Essai du dossier : %d commandes du guide, 3 changements, %d écart(s)." % (len(commandes), essai.ecarts))
    return 1 if essai.ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Construit le dossier de démonstration Windows.")
    options.add_argument("--essai", action="store_true", help="joue ensuite le guide dans une copie")
    choix = options.parse_args()
    if os.name != "nt":
        raise SystemExit("Ce dossier se construit sous Windows.")
    try:
        contenu = assembler()
        ecrire(contenu, DOSSIER)
    except Refus as refus:
        print(refus)
        return 2
    except OSError as erreur:
        print("%s. Fermer ce qui utilise ce dossier, puis relancer." % erreur)
        return 2
    print("Dossier prêt : %s, %d fichiers, %d Kio. Commencer par %s." % (
        DOSSIER.relative_to(RACINE), len(contenu), sum(map(len, contenu.values())) // 1024, GUIDE))
    return essayer(contenu) if choix.essai else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
