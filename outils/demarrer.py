"""Démarre les images d'ORIGIN OS dans QEMU et juge leur trace série.

Chaque essai a un dossier neuf dans target/demarrage, avec sa copie de l'image. Le réseau
est coupé, et seul le processus créé ici est arrêté. Python 3.8+, bibliothèque standard.

  py -3 outils/demarrer.py                     éprouve le lanceur avec de faux QEMU
  py -3 outils/demarrer.py --demarrer          construit puis démarre les trois images
  py -3 outils/demarrer.py --demarrer origin   construit tout, n'en démarre qu'une
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import image

REUSSI, PANIQUE, DELAI = "RÉUSSI", "PANIQUE", "DÉLAI DÉPASSÉ"
IMPOSSIBLE, INCORRECTE = "LANCEMENT IMPOSSIBLE", "TRACE INCORRECTE"

# Ce que le noyau doit écrire depuis sa première ligne, dans cet ordre et rien d'autre.
DEBUT = (r"ORIGIN noyau \d+\.\d+\.\d+", r"ORIGIN memoire [1-9]\d* Kio")
FIN = (r"ORIGIN fin",)
SANS_PROGRAMME = (*DEBUT, r"ORIGIN programme absent", *FIN)
# Verdicts admis pour les images de outils/image.py. Sans noyau, le micrologiciel attend.
IMAGES = {"origin": (REUSSI,), "panique": (PANIQUE,), "vide": (DELAI, INCORRECTE)}

MICROLOGICIEL = ("edk2-x86_64-code.fd", "edk2-i386-vars.fd")  # livré avec QEMU
MICROLOGICIEL_DEBIAN = ("OVMF_CODE_4M.fd", "OVMF_VARS_4M.fd")  # paquet ovmf de Debian et d'Ubuntu
# La machine n'a que ce qui est écrit ici, et ne voit que les fichiers de son essai.
OPTIONS = (
    "-nodefaults", "-nic", "none", "-display", "none", "-no-reboot",
    "-machine", "q35", "-m", "256M", "-serial", "file:trace.txt",
    "-drive", "if=pflash,format=raw,unit=0,readonly=on,file=code.fd",
    "-drive", "if=pflash,format=raw,unit=1,file=variables.fd",
    "-drive", "format=raw,file=image.img",
)


def trouver_qemu(choix=None):
    """Chemins de QEMU et de son micrologiciel. Lève FileNotFoundError s'il en manque un."""
    candidats = [choix] if choix else [
        shutil.which("qemu-system-x86_64"),
        os.path.join(os.environ.get("ProgramFiles", ""), "qemu", "qemu-system-x86_64.exe")]
    binaire = next((Path(c).resolve() for c in candidats if c and Path(c).is_file()), None)
    if binaire is None:
        raise FileNotFoundError("QEMU est introuvable")
    base, partage = binaire.parent, binaire.parent.parent / "share"
    for dossier, noms in ((base / "share", MICROLOGICIEL), (base, MICROLOGICIEL),
                          (partage / "qemu", MICROLOGICIEL), (partage / "OVMF", MICROLOGICIEL_DEBIAN)):
        fichiers = [dossier / nom for nom in noms]
        if all(fichier.is_file() for fichier in fichiers):
            return binaire, fichiers
    raise FileNotFoundError("%s et %s sont introuvables près de QEMU" % MICROLOGICIEL)


def lignes_noyau(trace):
    """Lignes reçues depuis la première du noyau. Le micrologiciel se tait ensuite."""
    lignes = trace.decode("utf-8", "replace").replace("\r", "").rstrip("\n").split("\n")
    debut = next((i for i, ligne in enumerate(lignes) if ligne.startswith("ORIGIN")), len(lignes))
    return lignes[debut:]


def juger(trace, code, attendu=SANS_PROGRAMME):
    """Verdict d'un essai. Le code de sortie vaut None quand il a fallu l'interrompre."""
    lignes = lignes_noyau(trace)
    if any(ligne.startswith("ORIGIN panique") for ligne in lignes):
        return PANIQUE
    if code is None:
        return DELAI
    if code != 0:
        return IMPOSSIBLE
    conforme = len(lignes) == len(attendu) and all(map(re.fullmatch, attendu, lignes))
    return REUSSI if conforme else INCORRECTE


def essayer(qemu, micrologiciel, source, delai, parent, attendu=SANS_PROGRAMME):
    """Démarre une copie de l'image. Renvoie (verdict, dossier de l'essai, durée)."""
    parent.mkdir(parents=True, exist_ok=True)
    prefixe = time.strftime("%Y%m%d-%H%M%S-") + source.stem + "-"
    dossier = Path(tempfile.mkdtemp(prefix=prefixe, dir=str(parent)))
    debut = time.monotonic()
    with open(dossier / "qemu.txt", "wb") as messages:
        try:
            for origine, nom in zip((*micrologiciel, source), ("code.fd", "variables.fd", "image.img")):
                shutil.copyfile(str(origine), str(dossier / nom))
            processus = subprocess.Popen([*map(str, qemu), *OPTIONS], cwd=str(dossier),
                                         stdin=subprocess.DEVNULL, stdout=messages, stderr=messages)
        except OSError as erreur:
            messages.write(str(erreur).encode("utf-8"))
            return IMPOSSIBLE, dossier, 0.0
        try:
            code = processus.wait(timeout=delai)
        except subprocess.TimeoutExpired:
            code = None
        finally:
            if processus.poll() is None:
                processus.kill()
                processus.wait()
    trace = dossier / "trace.txt"
    octets = trace.read_bytes() if trace.is_file() else b""
    return juger(octets, code, attendu), dossier, time.monotonic() - debut


# Se comporte comme QEMU vu du lanceur : écrit la trace, abîme son disque, attend, s'arrête.
FAUX_QEMU = """
import json, sys, time
texte, attente, code = json.loads(sys.argv[1])
if texte is not None:
    with open(sys.argv[sys.argv.index("-serial") + 1][len("file:"):], "wb") as trace:
        trace.write(texte.encode())
with open("image.img", "ab") as disque:
    disque.write(b"abime")
time.sleep(attente)
sys.exit(code)
"""


def eprouver():
    """Soumet au lanceur des situations dont le verdict est connu. Renvoie les écarts."""
    complet = ("\r\nORIGIN noyau 0.1.0\r\nORIGIN memoire 245000 Kio\r\n"
               "ORIGIN programme absent\r\nORIGIN fin\r\n")
    panique = "\r\nORIGIN noyau 0.1.0\r\n\r\nORIGIN panique panicked at src/main.rs:1:1:\r\n"
    blocage = 60  # secondes, bien au-delà du délai de ces essais
    situations = (
        ("démarrage complet", complet, 0, 0, REUSSI),
        ("micrologiciel bavard", "\x1b[2J\x1b[01;01HBdsDxe: volume ORIGIN" + complet, 0, 0, REUSSI),
        ("trace vide", "", 0, 0, INCORRECTE),
        ("noyau arrêté en route", "\r\nORIGIN noyau 0.1.0\r\n", 0, 0, INCORRECTE),
        ("marqueur répété", complet * 2, 0, 0, INCORRECTE),
        ("marqueur cité dans une ligne", "\r\n> " + complet.replace("\r\n", " "), 0, 0, INCORRECTE),
        ("ligne presque juste", complet.replace("fin", "fin bis"), 0, 0, INCORRECTE),
        ("ligne étrangère après le noyau", complet.replace("ORIGIN fin", "42\r\nORIGIN fin"), 0, 0, INCORRECTE),
        ("aucune mémoire libre", complet.replace("245000", "0"), 0, 0, INCORRECTE),
        ("panique", panique, 0, 0, PANIQUE),
        ("panique puis blocage", panique, blocage, 0, PANIQUE),
        ("marqueur puis blocage", complet, blocage, 0, DELAI),
        ("blocage muet", "", blocage, 0, DELAI),
        ("erreur de QEMU", complet, 0, 1, IMPOSSIBLE),
    )
    apres_un_succes = ("aucune trace après un essai réussi", None, 0, 0, INCORRECTE)
    ecarts = []

    def exiger(nom, obtenu, attendu):
        if obtenu != attendu:
            ecarts.append("%s : %s au lieu de %s" % (nom, obtenu, attendu))

    with tempfile.TemporaryDirectory() as temporaire:
        base = Path(temporaire)
        essais, source = base / "essais", base / "origin.img"
        source.write_bytes(b"image")
        # Le même fichier sert de binaire partout, seul l'emplacement du micrologiciel compte.
        for binaire, partage, noms in (("usr/bin/qemu", "usr/share/OVMF", MICROLOGICIEL_DEBIAN),
                                       ("usr/bin/qemu", "usr/share/qemu", MICROLOGICIEL),
                                       ("windows/qemu/qemu.exe", "windows/qemu/share", MICROLOGICIEL)):
            faux, fichiers = base / binaire, [base / partage / nom for nom in noms]
            for fichier in (faux, *fichiers):
                fichier.parent.mkdir(parents=True, exist_ok=True)
                fichier.write_bytes(b"")
            exiger("micrologiciel dans " + partage, trouver_qemu(str(faux)),
                   (faux.resolve(), [fichier.resolve() for fichier in fichiers]))
        micrologiciel = fichiers

        def jouer(situation):
            nom, texte, attente, code, attendu = situation
            commande = [sys.executable, "-c", FAUX_QEMU, json.dumps([texte, attente, code])]
            exiger(nom, essayer(commande, micrologiciel, source, 5 if attente else 60, essais)[0], attendu)

        with ThreadPoolExecutor(4) as ensemble:
            list(ensemble.map(jouer, situations))
        jouer(apres_un_succes)
        exiger("image d'origine", source.read_bytes(), b"image")
        absent = base / "absent"
        for nom, qemu, fichiers, disque in (("QEMU absent", [absent], micrologiciel, source),
                                            ("micrologiciel absent", [faux], [absent, absent], source),
                                            ("image absente", [faux], micrologiciel, absent)):
            exiger(nom, essayer(qemu, fichiers, disque, 60, essais)[0], IMPOSSIBLE)
        micrologiciel[0].unlink()
        for nom, choix in (("recherche sans micrologiciel", faux), ("recherche sans QEMU", absent)):
            try:
                exiger(nom, trouver_qemu(str(choix)), "un refus")
            except FileNotFoundError:
                pass
    return ecarts, len(situations) + 4


def demarrer(noms, choix, delai):
    """Reconstruit les images, démarre celles demandées et compare leurs verdicts."""
    try:
        qemu, micrologiciel = trouver_qemu(choix)
    except FileNotFoundError as erreur:
        print("%s : %s. Voir docs/VALIDATION_MAISON.md, V-07." % (IMPOSSIBLE, erreur))
        return 1
    version = subprocess.run([str(qemu), "--version"], stdout=subprocess.PIPE).stdout
    print(version.decode("utf-8", "replace").split("\n")[0].strip())
    try:
        if image.construire(controle=False):
            return 1
    except image.ECHECS as erreur:
        print("Construction impossible : %s" % erreur)
        return 1
    ecarts = 0
    for nom in noms:
        source = image.RACINE / "target" / "image" / (nom + ".img")
        verdict, dossier, duree = essayer([qemu], micrologiciel, source, delai, image.RACINE / "target" / "demarrage")
        ecarts += verdict not in IMAGES[nom]
        print("\n%s : %s en %.1f s, attendu %s" % (nom, verdict, duree, " ou ".join(IMAGES[nom])))
        trace = dossier / "trace.txt"
        for ligne in lignes_noyau(trace.read_bytes() if trace.is_file() else b""):
            print("  | " + ligne)
        messages = (dossier / "qemu.txt").read_bytes().decode("utf-8", "replace").strip()
        if messages:
            print("  QEMU : " + messages)
        print("  Dossier : %s" % dossier.relative_to(image.RACINE))
    print("\nDémarrage : %d image(s), %d écart(s)." % (len(noms), ecarts))
    return 1 if ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Démarrage vérifié d'ORIGIN OS dans QEMU.")
    options.add_argument("--demarrer", nargs="*", choices=list(IMAGES), metavar="IMAGE",
                         help="démarre ces images, toutes par défaut : " + ", ".join(IMAGES))
    options.add_argument("--qemu", help="chemin de qemu-system-x86_64, s'il n'est pas trouvé seul")
    options.add_argument("--delai", type=int, default=60, help="secondes laissées à chaque machine")
    choix = options.parse_args()
    if choix.demarrer is not None:
        return demarrer(choix.demarrer or list(IMAGES), choix.qemu, choix.delai)
    ecarts, situations = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Lanceur : %d situations, %d écart(s)." % (situations, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
