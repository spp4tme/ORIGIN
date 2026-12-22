"""Ouvre ORIGIN OS dans une fenêtre, avec les programmes NOVA du dossier examples.

Sous Windows, un double-clic sur ORIGIN.cmd suffit. Rien n'est installé ni téléchargé : si
un outil manque, son nom et la commande qui l'installe s'affichent. Python 3.8+,
bibliothèque standard.

  py -3 outils/ouvrir.py              construit l'image, puis l'ouvre dans QEMU
  py -3 outils/ouvrir.py FICHIER...   de même, avec ces programmes .nova en plus
  py -3 outils/ouvrir.py --demo       de même, avec les programmes de la démonstration des tâches
  py -3 outils/ouvrir.py --essai      éprouve l'outil, puis l'image dans une machine sans fenêtre
  py -3 outils/ouvrir.py --outil      éprouve l'outil seul, sans Rust ni QEMU
"""
import argparse
import contextlib
import io
import itertools
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest import mock

import demarrer
import image
import session
import temoin_nova2 as nova2
import temoin_nvc3 as nvc

DOSSIER = image.RACINE / "target" / "origin"  # garde la trace de la dernière fenêtre fermée
EXEMPLES = image.RACINE / "examples"
FENETRE = ("-name", "ORIGIN OS", "-display", "gtk,show-menubar=off")
CONTRATS = ("NOVA-2.md", "NOVA-1.md", "NOVA-0.md")  # leurs tables expliquent chaque code d'erreur
REGLE_DES_NOMS = "Majuscules, signes spéciaux et suite du 32e signe ne comptent pas."
GUIDE = """Démonstration des tâches. À taper dans le terminal, une ligne après l'autre :
  start sans-fin    une boucle infinie part en arrière-plan, l'invite revient aussitôt
  start bavard      une autre écrit pendant que vous tapez
  jobs              leurs étapes augmentent d'une fois à l'autre
  run patience      un long calcul au premier plan, les tâches continuent
  start division    une erreur n'arrête que son programme
  stop 2            le bavard se tait, la première boucle continue
Sources de ces programmes : %s"""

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
    """Sens d'un code d'erreur, d'après le contrat le plus récent qui en parle."""
    for contrat in CONTRATS:
        trouve = re.search(r"^\| %s \| (.+?) \|" % code, (image.RACINE / "docs" / contrat).read_text("utf-8"), re.M)
        if trouve:
            return trouve.group(1)[:1].lower() + trouve.group(1)[1:]
    return "voir docs/NOVA-2.md"


def nommer(chemin):
    """Nom à taper dans le terminal : un seul mot, sans majuscule."""
    return re.sub(r"[^\w-]+", "-", chemin.stem.lower())[:32].strip("-") or "programme"


def traduire(chemins):
    """Programmes acceptés, dans l'ordre de leurs noms, puis une phrase par refus.

    L'ordre des chemins ne compte pas. Des fichiers différents qui demandent le même nom sont
    tous refusés : en garder un ferait passer son résultat pour celui d'un autre.
    """
    sources = {}
    for chemin in sorted(chemins, key=str):  # le même fichier, désigné de deux façons, ne compte qu'une fois
        sources.setdefault((nommer(chemin), os.path.realpath(str(chemin))), chemin)
    programmes, demandes, refus = {}, {}, []
    for (nom, _), chemin in sorted(sources.items()):
        try:
            source = chemin.read_bytes()
        except OSError as erreur:
            refus.append("%s : illisible, %s" % (chemin, erreur.strerror))
            continue
        demandes.setdefault(nom.upper(), []).append((nom, str(chemin)))  # le volume ignore les majuscules
        code, position, *_ = nova2.evaluer(source, 0)
        if code in ("ok", "B301"):  # contrôlé en entier, sans l'exécuter
            programmes[nom] = nvc.compiler(source)
        else:
            refus.append("%s:%s: erreur[%s]: %s" % (chemin, position, code, expliquer(code)))
    for demande in demandes.values():
        if len(demande) > 1:
            for nom, _ in demande:
                programmes.pop(nom, None)
            refus.append("nom « %s » demandé par plusieurs fichiers, à renommer : %s. %s" % (
                demande[0][0], ", ".join(chemin for _, chemin in demande), REGLE_DES_NOMS))
    return programmes, refus


def ecrire_demonstration(dossier):
    """Sources des programmes de la démonstration, dans un dossier où les lire et les modifier."""
    dossier.mkdir(parents=True, exist_ok=True)
    for nom, source in image.TACHES.items():
        (dossier / (nom + ".nova")).write_bytes(source)
    return [dossier / (nom + ".nova") for nom in image.TACHES]


def preparer(programmes, micrologiciel, dossier):
    """Construit le système, puis range dans ce dossier tout ce que QEMU doit lire."""
    print("Système : compilation, plus longue la première fois.", flush=True)
    systeme = image.compiler(image.CIBLE_UEFI, "ouvrir", vider=False)
    fichiers = {image.PROGRAMMES + nom + ".nvc": fichier for nom, fichier in programmes.items()}
    fichiers.update({**systeme.fichiers(), image.ORDRE: b"interactif"})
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


def eprouver_noms(base, exiger):
    """Deux fichiers pour un nom : aucun n'entre dans l'image, et l'ordre n'y change rien."""
    conflits = {
        "mon-jeu": {"Mon jeu.nova": b"print(11);\n", "mon-jeu.nova": b"print(22);\n"},
        "a" * 32: {"a" * 32 + "x.nova": b"print(1);\n", "a" * 32 + "y.nova": b"print(2);\n"},
        "programme": {"().nova": b"print(3);\n", "[].nova": b"print(4);\n"},
        "tours": {"examples/tours.nova": b"print(42);\n", "depot/Tours.nova": b"print(43);\n"},
        "jumeau": {"un/jumeau.nova": b"print(5);\n", "deux/jumeau.nova": b"print(5);\n"},
        "strasse": {"strasse.nova": b"print(6);\n", "straße.nova": b"print(7);\n"},
        "trois": {"trois.nova": b"print(8);\n", "Trois!.nova": b"print(9);\n", "TROIS).nova": b"print(n);\n"},
    }
    seul = b"print(10);\n"

    def resultat(chemins):
        """Ce qu'affiche chaque programme gardé, puis les refus."""
        programmes, refus = traduire(chemins)
        return {nom: nvc.executer(fichier)[2] for nom, fichier in programmes.items()}, refus

    for nom, sources in conflits.items():
        dossier = base / nom
        for relatif, source in {**sources, "seul.nova": seul}.items():
            (dossier / relatif).parent.mkdir(parents=True, exist_ok=True)
            (dossier / relatif).write_bytes(source)
        avant = {fichier: fichier.read_bytes() for fichier in dossier.rglob("*.nova")}
        chemins = [dossier / relatif for relatif in (*sources, "seul.nova")]
        programmes, refus = resultat(chemins)
        for ordre in itertools.permutations(chemins):
            exiger("%s, autre ordre" % nom, resultat(ordre), (programmes, refus))
        exiger("%s, programmes gardés" % nom, programmes, {"seul": "10\n"})
        doublon = [phrase for phrase in refus if phrase.startswith("nom « %s » " % nom)]
        exiger("%s, refus du nom" % nom, len(doublon), 1)
        exiger("%s, fichiers cités" % nom, [str(c) for c in chemins[:-1] if str(c) not in "".join(doublon)], [])
        exiger("%s, originaux" % nom, {fichier: fichier.read_bytes() for fichier in dossier.rglob("*.nova")}, avant)
    exiger("faute dans un doublon", sum("erreur[N401]" in phrase for phrase in refus), 1)

    # Le même fichier donné de plusieurs façons ne compte qu'une fois.
    unique = base / "tours" / "examples" / "tours.nova"
    ecritures = [unique, unique, base / "tours" / "depot" / ".." / "examples" / "tours.nova"]
    if os.name == "nt":
        ecritures.append(Path(str(unique).upper()))
    with contextlib.suppress(ValueError):  # impossible d'un disque de Windows à un autre
        ecritures.append(Path(os.path.relpath(str(unique))))
    with contextlib.suppress(OSError):  # Windows réserve les liens à certains comptes
        (base / "lien").mkdir()
        (base / "lien" / "tours.nova").symlink_to(unique)
        ecritures.append(base / "lien" / "tours.nova")
    for ordre in (ecritures, ecritures[::-1]):
        exiger("même fichier", resultat(ordre), ({"tours": "42\n"}, []))

    # Les deux chemins du lanceur : la fenêtre prévient avant d'écrire l'image, l'essai échoue.
    exemples, ecrits = base / "tours" / "examples", []

    def noter(programmes, *_):
        ecrits.append((list(programmes), sortie.getvalue()))

    faux = mock.Mock(returncode=0, verdict=demarrer.REUSSI, duree=0.0, ecarts=[], dossier=base)
    with mock.patch.multiple(__name__, manques=lambda: [], preparer=noter, eprouver=lambda: [], DOSSIER=base / "origin",
                             EXEMPLES=exemples), \
            mock.patch.multiple(demarrer, trouver_qemu=lambda: (Path("qemu"), []), essayer=lambda *_: faux), \
            mock.patch.object(subprocess, "run", lambda *_, **__: faux), mock.patch("builtins.input", lambda _: ""), \
            contextlib.redirect_stdout(io.StringIO()) as sortie:
        deposes = [base / "tours" / "depot" / "Tours.nova", base / "tours" / "seul.nova"]
        exiger("fenêtre, code", ouvrir([*exemples.glob("*.nova"), *deposes]), 0)
        exiger("essai sans conflit, code", essayer(), 0)
        (exemples / "TOURS!.nova").write_bytes(seul)
        exiger("essai avec conflit, code", essayer(), 1)
    exiger("fenêtre, image", ecrits[0][0], ["seul"])
    exiger("fenêtre, avertissement avant l'image", "Refusé : nom « tours » " in ecrits[0][1], True)
    exiger("essai, image", [noms for noms, _ in ecrits[1:]], [["tours"], []])
    exiger("essai, écart affiché", "ÉCART nom « tours » " in sortie.getvalue(), True)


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
               ["absent.nova", "faux.nova", "octets.nova"])
        exiger("explication", refus[1].endswith("faux.nova:2:7: erreur[N401]: " + expliquer("N401")), True)
        exiger("contrat", expliquer("N401") != expliquer("N999"), True)
        demonstration = traduire([*EXEMPLES.glob("*.nova"), *ecrire_demonstration(base / "demo")])
        exiger("démonstration", demonstration, (dict(sorted(image.assembler(image.TACHES).items())), []))
        eprouver_noms(base / "noms", exiger)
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
    options.add_argument("--demo", action="store_true", help="ajoute les programmes de la démonstration des tâches")
    options.add_argument("--essai", action="store_true", help="éprouve l'outil, puis l'image, sans fenêtre")
    options.add_argument("--outil", action="store_true", help="éprouve l'outil seul, sans Rust ni QEMU")
    choix = options.parse_args()
    if choix.outil:
        ecarts = eprouver()
        for ecart in ecarts:
            print("ÉCART", ecart)
        print("Lanceur de fenêtre : %d écart(s)." % len(ecarts))
        return 1 if ecarts else 0
    try:
        if choix.essai:
            return essayer()
        chemins = [*sorted(EXEMPLES.glob("*.nova")), *choix.programmes]
        if choix.demo:
            chemins += ecrire_demonstration(DOSSIER / "demo")
            print(GUIDE % (DOSSIER / "demo").relative_to(image.RACINE))
        return ouvrir(chemins)
    except image.ECHECS as erreur:
        print("Ouverture impossible : %s." % erreur)
        return 1


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
