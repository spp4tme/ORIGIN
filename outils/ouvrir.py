"""Ouvre ORIGIN OS dans une fenêtre, avec les programmes NOVA du dossier examples.

Sous Windows, un double-clic sur ORIGIN.cmd suffit. Rien n'est installé ni téléchargé : si
un outil manque, son nom et la commande qui l'installe s'affichent. Python 3.8+,
bibliothèque standard.

  py -3 outils/ouvrir.py              construit l'image, puis l'ouvre dans QEMU
  py -3 outils/ouvrir.py FICHIER...   de même, avec ces programmes .nova en plus
  py -3 outils/ouvrir.py --essai      éprouve l'outil, puis l'image dans une machine sans fenêtre
"""
import argparse
import contextlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import demarrer
import image
import session
import temoin_nova1 as nova1
import temoin_nvc2 as nvc

DOSSIER = image.RACINE / "target" / "origin"  # garde la trace de la dernière fenêtre fermée
EXEMPLES = image.RACINE / "examples"
FENETRE = ("-name", "ORIGIN OS", "-display", "gtk,show-menubar=off")
CONTRATS = ("NOVA-0.md", "NOVA-1.md")  # leurs tables expliquent chaque code d'erreur

CIBLE = "Cible UEFI de Rust", "rustup target add " + image.CIBLE_UEFI
RUST = "Rust", "winget install Rustlang.Rustup, puis dans une nouvelle fenêtre " + CIBLE[1]
QEMU = "QEMU", "winget install SoftwareFreedomConservancy.QEMU"


def manques():
    """Outils absents, chacun avec la commande qui l'installe."""
    absents = []
    if not (shutil.which("cargo") and shutil.which("rustc")):
        absents.append(RUST)
    else:
        try:
            image.exiger_cible(image.CIBLE_UEFI)
        except ValueError:
            absents.append(CIBLE)
    try:
        demarrer.trouver_qemu()
    except FileNotFoundError:
        absents.append(QEMU)
    return absents


def expliquer(code):
    """Sens d'un code d'erreur, d'après les contrats du langage."""
    for contrat in CONTRATS:
        trouve = re.search(r"^\| %s \| (.+?) \|" % code, (image.RACINE / "docs" / contrat).read_text("utf-8"), re.M)
        if trouve:
            return trouve.group(1)[:1].lower() + trouve.group(1)[1:]
    return "voir docs/NOVA-1.md"


def nommer(chemin):
    """Nom à taper dans le terminal : un seul mot, sans majuscule."""
    return re.sub(r"[^\w-]+", "-", chemin.stem.lower())[:32].strip("-") or "programme"


def traduire(chemins):
    """Programmes acceptés, dans l'ordre de leurs noms, puis une phrase par refus."""
    programmes, refus = {}, []
    for chemin in chemins:
        try:
            source = chemin.read_bytes()
        except OSError as erreur:
            refus.append("%s : illisible, %s" % (chemin, erreur.strerror))
            continue
        code, position, _ = nova1.evaluer(source, 0)
        if code in ("ok", "B301"):  # contrôlé en entier, sans l'exécuter
            programmes[nommer(chemin)] = nvc.compiler(source)
        else:
            refus.append("%s:%s: erreur[%s]: %s" % (chemin, position, code, expliquer(code)))
    return dict(sorted(programmes.items())), refus


def preparer(programmes, micrologiciel, dossier):
    """Construit le noyau, puis range dans ce dossier tout ce que QEMU doit lire."""
    print("Noyau : compilation, plus longue la première fois.", flush=True)
    noyau = image.compiler(image.CIBLE_UEFI, "ouvrir", vider=False)
    fichiers = {image.PROGRAMMES + nom + ".nvc": fichier for nom, fichier in programmes.items()}
    fichiers.update({image.CHARGEUR: noyau, image.ORDRE: b"interactif"})
    (dossier / "image.img").write_bytes(image.ecrire_volume(fichiers))
    demarrer.copier_micrologiciel(micrologiciel, dossier)


def ouvrir(chemins):
    """Construit l'image et attend la fermeture de la fenêtre."""
    absents = manques()
    for outil, commande in absents:
        print("%s manque. Pour l'installer : %s" % (outil, commande))
    if absents:
        return 1
    programmes, refus = traduire(chemins)
    print("Programmes : %s." % (", ".join(programmes) or "aucun"))
    for phrase in refus:
        print("Refusé : " + phrase)
    if refus:
        with contextlib.suppress(EOFError):
            input("Entrée pour ouvrir ORIGIN OS sans cela, ou fermez cette fenêtre. ")
    qemu, micrologiciel = demarrer.trouver_qemu()
    options = [*demarrer.options_machine(micrologiciel), *demarrer.ECRAN, *FENETRE]
    DOSSIER.mkdir(parents=True, exist_ok=True)
    # Un dossier par fenêtre : la suivante ne touche pas à l'image de celle qui est déjà ouverte.
    with tempfile.TemporaryDirectory(dir=str(DOSSIER)) as temporaire:
        dossier = Path(temporaire)
        preparer(programmes, micrologiciel, dossier)
        print("ORIGIN OS s'ouvre dans une autre fenêtre. Pour l'éteindre, tapez shutdown dans son terminal.",
              flush=True)
        code = subprocess.run([str(qemu), *options], cwd=temporaire).returncode
        if (dossier / "trace.txt").is_file():
            shutil.copyfile(str(dossier / "trace.txt"), str(DOSSIER / "trace.txt"))
    if code:
        print("QEMU s'est arrêté avec le code 0x%x." % (code & 0xFFFFFFFF))
    return 1 if code else 0  # cmd prendrait certains codes de Windows pour un succès


def eprouver():
    """Contrôle ce qui ne demande ni Rust, ni QEMU. Renvoie les écarts."""
    ecarts = []

    def exiger(nom, obtenu, attendu):
        if obtenu != attendu:
            ecarts.append("%s : %r au lieu de %r" % (nom, obtenu, attendu))

    with tempfile.TemporaryDirectory() as temporaire:
        base = Path(temporaire)
        bon = b"print(6 * 7);\n"
        sources = {**dict.fromkeys(("Mon Programme (2).nova", "().nova", "été.nova", "n" * 40 + ".nova"), bon),
                   "sans-fin.nova": b"while true {}\n", "faux.nova": b"print(1);\nprint(n);\n", "octets.nova": b"\xff"}
        for nom, source in sources.items():
            (base / nom).write_bytes(source)
        programmes, refus = traduire(base / nom for nom in (*sources, "absent.nova"))
        exiger("programmes", list(programmes), ["mon-programme-2", "n" * 32, "programme", "sans-fin", "été"])
        exiger("traduction", programmes["été"], nvc.compiler(bon))
        exiger("refus", [phrase[len(str(base)) + 1:].split(":")[0].strip() for phrase in refus],
               ["faux.nova", "octets.nova", "absent.nova"])
        exiger("explication", refus[0].endswith("faux.nova:2:7: erreur[N401]: " + expliquer("N401")), True)
        exiger("contrat", expliquer("N401") != expliquer("N999"), True)
    chercher, trouver, cible = shutil.which, demarrer.trouver_qemu, image.exiger_cible

    def echouer(erreur):
        def lever(*_):
            raise erreur
        return lever

    try:
        shutil.which, image.exiger_cible = (lambda nom: nom), (lambda cible: None)
        demarrer.trouver_qemu = lambda: (None, [])
        exiger("rien ne manque", manques(), [])
        image.exiger_cible, demarrer.trouver_qemu = echouer(ValueError()), echouer(FileNotFoundError())
        exiger("cible et QEMU absents", manques(), [CIBLE, QEMU])
        shutil.which = lambda nom: None
        exiger("tout manque", manques(), [RUST, QEMU])
    finally:
        shutil.which, demarrer.trouver_qemu, image.exiger_cible = chercher, trouver, cible
    return ecarts


def essayer():
    """Éprouve l'outil, puis démarre sans fenêtre l'image qu'il ouvrirait."""
    ecarts = eprouver()
    qemu, micrologiciel = demarrer.trouver_qemu()
    programmes, refus = traduire(sorted(EXEMPLES.glob("*.nova")))
    ecarts += refus
    DOSSIER.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=str(DOSSIER)) as temporaire:
        preparer(programmes, micrologiciel, Path(temporaire))
        essai = demarrer.essayer([qemu], micrologiciel, Path(temporaire) / "image.img", 40,
                                 image.RACINE / "target" / "demarrage", None,
                                 lambda pilote: session.verifier_ouverture(pilote, programmes))
    if essai.verdict != demarrer.REUSSI:
        ecarts.append("démarrage : %s, dossier %s" % (essai.verdict, essai.dossier))
    ecarts += essai.ecarts
    if not ecarts:
        demarrer.alleger(essai.dossier)
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Ouverture : image de %d programmes démarrée en %.1f s, %d écart(s)." % (
        len(programmes), essai.duree, len(ecarts)))
    return 1 if ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Ouvre ORIGIN OS dans une fenêtre.")
    options.add_argument("programmes", nargs="*", type=Path, metavar="FICHIER", help="programme .nova à ajouter")
    options.add_argument("--essai", action="store_true", help="éprouve l'outil, sans fenêtre")
    choix = options.parse_args()
    try:
        return essayer() if choix.essai else ouvrir([*sorted(EXEMPLES.glob("*.nova")), *choix.programmes])
    except image.ECHECS as erreur:
        print("Ouverture impossible : %s." % erreur)
        return 1


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
