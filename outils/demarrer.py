"""Démarre les images d'ORIGIN OS dans QEMU et juge leur trace série.

Chaque essai a un dossier neuf dans target/demarrage, avec sa copie de l'image. Le réseau
est coupé, et seul le processus créé ici est arrêté. Python 3.8+, bibliothèque standard.

  py -3 outils/demarrer.py                     éprouve le lanceur avec de faux QEMU
  py -3 outils/demarrer.py --demarrer          construit puis démarre toutes les images
  py -3 outils/demarrer.py --demarrer origin   construit tout, n'en démarre qu'une
"""
import argparse
import contextlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from itertools import zip_longest
from pathlib import Path
from typing import Callable, NamedTuple

import clavier
import ecran
import image
import pilote
import separation
import session
import taches

class MicrologicielAbsent(FileNotFoundError):
    """QEMU est là, sans le programme qui démarre ses machines."""


REUSSI, PANIQUE, FAUTE, DELAI = "RÉUSSI", "PANIQUE", "FAUTE", "DÉLAI DÉPASSÉ"
IMPOSSIBLE, INCORRECTE = "LANCEMENT IMPOSSIBLE", "TRACE INCORRECTE"

# Ce que le noyau doit écrire depuis sa première ligne, dans cet ordre et rien d'autre.
DEBUT = (r"ORIGIN noyau \d+\.\d+\.\d+", r"ORIGIN memoire [1-9]\d* Kio")
FIN = (r"ORIGIN fin",)
SANS_PROGRAMME = (*DEBUT, r"ORIGIN programme absent", *FIN)


class Attente(NamedTuple):
    """Verdicts admis pour une image, et trace exacte quand le noyau va jusqu'à sa dernière ligne.

    Sans trace, le scénario a tout vérifié lui-même.
    """
    verdicts: tuple
    trace: tuple = SANS_PROGRAMME
    delai: float = float("inf")  # secondes au bout desquelles il ne se passera plus rien
    scenario: Callable = None  # pilote la machine, dotée d'un écran, et rend des écarts


def panne(verdict, *lignes):
    return Attente((verdict,), (*DEBUT, "", *lignes))


# Images de outils/image.py. Les pannes sont provoquées par kernel/src/trial.rs. Sans noyau,
# le micrologiciel attend.
ICI = r"en noyau\+0x[0-9a-f]+"
REFUS = "ORIGIN faute 14 accès mémoire refusé, %s, %s, page %s"
NULLE_PART = "0x700000000000"  # adresse sans mémoire, voir kernel/src/machine/processor.rs
IMAGES = {
    "origin": Attente((REUSSI,)),
    "vide": Attente((DELAI, INCORRECTE), delai=10),
    "panique": panne(PANIQUE, r"ORIGIN panique panicked at kernel[/\\]src[/\\]trial\.rs:\d+:\d+:",
                     "panique demandée par l'essai"),
    "instruction": panne(FAUTE, "ORIGIN faute 6 instruction invalide, " + ICI),
    "division": panne(FAUTE, "ORIGIN faute 0 division impossible, " + ICI),
    "page": panne(FAUTE, REFUS % (ICI, "écriture en " + NULLE_PART, "absente")),
    "zero": panne(FAUTE, REFUS % (ICI, "lecture en 0x0", "absente")),
    "code": panne(FAUTE, REFUS % (ICI, "écriture " + ICI, "protégée")),
    "constante": panne(FAUTE, REFUS % (ICI, "écriture " + ICI, "protégée")),
    "donnee": panne(FAUTE, REFUS % (ICI, "exécution " + ICI, "protégée")),
    "pile": panne(FAUTE, "ORIGIN faute 8 faute double, %s, pile en %s" % (ICI, NULLE_PART)),
    # Selon l'instruction qui touche la page interdite, une faute simple ou double.
    "recursion": panne(FAUTE, "ORIGIN faute (8 faute double|14 accès mémoire refusé), %s, pile épuisée" % ICI),
    "visible": Attente((FAUTE,), (*DEBUT, *("Ligne %d" % n for n in range(1, 9)), "",
                                  "ORIGIN faute (8 faute double|14 accès mémoire refusé), %s, pile épuisée" % ICI),
                       scenario=ecran.verifier_panne),
    # Mesuré par le noyau avec une autre horloge du PC : 100 tops, à 10 près.
    "horloge": Attente((REUSSI,), (*DEBUT, "ORIGIN interruption imprevue sans effet",
                                   r"ORIGIN horloge (9\d|10\d|110) tops par seconde", *FIN)),
    "ecran": Attente((REUSSI,), (
        *DEBUT, r"ORIGIN ecran \d+ x \d+", *("Ligne %d" % n for n in range(1, 61)), *(r"\x1b\[\d+m", ".{140,}") * 4,
        r"\x1b\[0m(Une ligne trop longue\. ){20}", "ORIGIN ecran pret", *FIN), scenario=ecran.verifier_essai),
    "accueil": Attente((REUSSI,), (
        *DEBUT, r"ORIGIN accueil 85 Mémoire : [1-9]\d* Mio disponibles", "ORIGIN accueil 170 Clavier : prêt",
        r"ORIGIN accueil 256 Horloge : \d+ tops par seconde", *FIN), scenario=ecran.verifier_accueil),
    "clavier": Attente((REUSSI,), (*DEBUT, *clavier.trace_attendue(), *FIN), scenario=clavier.verifier_essai),
    "interactif": Attente((REUSSI,), None, scenario=session.verifier_commandes),
    "programmes": Attente((REUSSI,), None, scenario=session.verifier_programmes),
    "catalogue": Attente((REUSSI,), None, scenario=session.verifier_catalogue),
    "taches": Attente((REUSSI,), None, scenario=taches.verifier_taches),
    "etroit": Attente((REUSSI,), None, scenario=taches.verifier_etroit),
    "separation": Attente((REUSSI,), (*DEBUT, *separation.trace_attendue("300000"), *FIN)),
    "voisines": Attente((REUSSI,), None, scenario=taches.verifier_voisines),
    "sans-executeur": Attente((REUSSI,), (*DEBUT, r"ORIGIN programme impossible Exécuteur absent de cette image\.", *FIN)),
    "executeur-abime": Attente((REUSSI,), None, scenario=session.verifier_sans_executeur),
    "memoire": Attente((REUSSI,), (*DEBUT, r"ORIGIN memoire [1-9]\d* pages pretees puis rendues", *FIN)),
    "temps": Attente((REUSSI,), (*DEBUT, "ORIGIN programme [0-9A-F]{8}",
                                 "ORIGIN programme interrompu apres 2 s", *FIN)),
}

MICROLOGICIEL = ("edk2-x86_64-code.fd",)  # livré avec QEMU, garde ses réglages en mémoire
MICROLOGICIEL_DEBIAN = ("OVMF_CODE_4M.fd", "OVMF_VARS_4M.fd")  # paquet ovmf de Debian et d'Ubuntu
# La machine n'a que ce qui est écrit ici, et ne voit que les fichiers de son dossier.
OPTIONS = (
    "-nodefaults", "-nic", "none", "-machine", "q35", "-m", "256M", "-serial", "file:trace.txt",
    "-drive", "if=pflash,format=raw,unit=0,readonly=on,file=code.fd",
    "-drive", "format=raw,file=image.img",
)
SANS_FENETRE = ("-display", "none")
UNE_FOIS = ("-no-reboot",)  # QEMU s'arrête au lieu de redémarrer
ECRAN = ("-device", "VGA")
REGLAGES = ("-drive", "if=pflash,format=raw,unit=1,file=variables.fd")  # si le micrologiciel en a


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
    raise MicrologicielAbsent("%s est introuvable près de QEMU" % MICROLOGICIEL)


def options_machine(micrologiciel):
    return [*OPTIONS, *(REGLAGES if len(micrologiciel) > 1 else ())]


def copier_micrologiciel(micrologiciel, dossier):
    for origine, nom in zip(micrologiciel, ("code.fd", "variables.fd")):
        shutil.copyfile(str(origine), str(dossier / nom))


def lignes_noyau(trace):
    """Lignes reçues depuis la première du noyau. Le micrologiciel se tait ensuite."""
    lignes = trace.decode("utf-8", "replace").replace("\r", "").rstrip("\n").split("\n")
    debut = next((i for i, ligne in enumerate(lignes) if ligne.startswith("ORIGIN")), len(lignes))
    return lignes[debut:]


def conforme(lignes, attendu):
    return attendu is None or len(lignes) == len(attendu) and all(map(re.fullmatch, attendu, lignes))


def differences(lignes, attendu):
    """Lignes qui ne répondent pas à leur motif. Si leur nombre diffère, seule la première compte."""
    paires = zip_longest(lignes, attendu, fillvalue="rien") if attendu else ()
    return ["%s, au lieu de %s" % (ligne, motif) for ligne, motif in paires if not re.fullmatch(motif, ligne)]


def juger(trace, code, attendu=SANS_PROGRAMME):
    """Verdict d'un essai. Le code de sortie vaut None quand il a fallu l'interrompre."""
    lignes = lignes_noyau(trace)
    for debut, verdict in (("ORIGIN panique", PANIQUE), ("ORIGIN faute", FAUTE)):
        if any(ligne.startswith(debut) for ligne in lignes):
            return verdict
    if code is None:
        return DELAI
    if code != 0:
        return IMPOSSIBLE
    return REUSSI if conforme(lignes, attendu) else INCORRECTE


def repond(attente, verdict, trace):
    """Vrai si une image a fait ce qu'on attendait d'elle, dernière ligne comprise."""
    fini = verdict in (REUSSI, PANIQUE, FAUTE)
    return verdict in attente.verdicts and (not fini or conforme(lignes_noyau(trace), attente.trace))


class Essai(NamedTuple):
    verdict: str
    dossier: Path
    duree: float
    ecarts: list = ()  # relevés par le scénario
    mesures: list = ()  # de même, à titre d'information


def essayer(qemu, micrologiciel, source, delai, parent, attendu=SANS_PROGRAMME, scenario=None):
    """Démarre une copie de l'image, que le scénario pilote s'il y en a un."""
    parent.mkdir(parents=True, exist_ok=True)
    prefixe = time.strftime("%Y%m%d-%H%M%S-") + source.stem + "-"
    dossier = Path(tempfile.mkdtemp(prefix=prefixe, dir=str(parent)))
    debut, ecarts = time.monotonic(), []
    conduite = pilote.Pilote(dossier, delai) if scenario else contextlib.nullcontext()
    with open(dossier / "qemu.txt", "wb") as messages, conduite:
        try:
            shutil.copyfile(str(source), str(dossier / "image.img"))
            copier_micrologiciel(micrologiciel, dossier)
            options = [*options_machine(micrologiciel), *SANS_FENETRE, *(UNE_FOIS if attendu else ())]
            if scenario:
                options += [*ECRAN, *conduite.options]
            processus = subprocess.Popen([*map(str, qemu), *options], cwd=str(dossier),
                                         stdin=subprocess.DEVNULL, stdout=messages, stderr=messages)
        except OSError as erreur:
            messages.write(str(erreur).encode("utf-8"))
            return Essai(IMPOSSIBLE, dossier, 0.0)
        try:
            if scenario:
                try:
                    ecarts = scenario(conduite)
                except OSError as erreur:  # délai dépassé, ou QEMU arrêté trop tôt
                    ecarts = [str(erreur)]
            code = processus.wait(timeout=max(debut + delai - time.monotonic(), 0))
        except subprocess.TimeoutExpired:
            code = None
        finally:
            if processus.poll() is None:
                processus.kill()
                processus.wait()
    trace = dossier / "trace.txt"
    octets = trace.read_bytes() if trace.is_file() else b""
    return Essai(juger(octets, code, attendu), dossier, time.monotonic() - debut, ecarts,
                 conduite.mesures if scenario else ())


def alleger(dossier):
    """Efface les copies laissées par un essai réussi. Sa trace et les messages de QEMU restent."""
    for motif in ("*.img", "*.fd", "*.ppm"):
        for copie in dossier.glob(motif):
            copie.unlink()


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
    faute = ("\r\nORIGIN noyau 0.1.0\r\nORIGIN memoire 245000 Kio\r\n\r\n"
             "ORIGIN faute 6 instruction invalide, en noyau+0x1a2b\r\n")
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
        ("faute", faute, 0, 0, FAUTE),
        ("faute puis blocage", faute, blocage, 0, FAUTE),
        ("faute citée dans une ligne", complet.replace("ORIGIN fin", "> ORIGIN faute 6\r\nORIGIN fin"), 0, 0, INCORRECTE),
        ("marqueur puis blocage", complet, blocage, 0, DELAI),
        ("blocage muet", "", blocage, 0, DELAI),
        ("erreur de QEMU", complet, 0, 1, IMPOSSIBLE),
    )
    apres_un_succes = ("aucune trace après un essai réussi", None, 0, 0, INCORRECTE)
    # Une panne provoquée doit être la bonne, au bon endroit, et rien d'autre.
    lecture = (faute.replace("6 instruction invalide", "14 accès mémoire refusé")
               .replace("2b", "2b, lecture en 0x700000000000, page absente"))
    rythme = complet.replace("programme absent", "interruption imprevue sans effet\r\n"
                             "ORIGIN horloge %d tops par seconde")
    pannes = (
        ("instruction", FAUTE, faute, True),
        ("division", FAUTE, faute, False),
        ("instruction", FAUTE, faute.replace("noyau+", ""), False),
        ("instruction", FAUTE, faute + "ORIGIN fin\r\n", False),
        ("instruction", REUSSI, faute, False),
        ("page", FAUTE, lecture, False),
        ("page", FAUTE, lecture.replace("lecture", "écriture"), True),
        ("origin", REUSSI, complet, True),
        ("vide", DELAI, "", True),
        ("vide", REUSSI, complet, False),
        ("horloge", REUSSI, rythme % 99, True),
        ("horloge", REUSSI, rythme % 89, False),
        ("horloge", REUSSI, rythme % 111, False),
        ("horloge", REUSSI, rythme.replace("sans effet", "NUISIBLE") % 99, False),
    )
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
            exiger(nom, essayer(commande, micrologiciel, source, 5 if attente else 60, essais).verdict, attendu)

        with ThreadPoolExecutor(4) as ensemble:
            list(ensemble.map(jouer, situations))
        jouer(apres_un_succes)
        exiger("image d'origine", source.read_bytes(), b"image")
        for nom, verdict, trace, attendu in pannes:
            exiger("%s jugée sur %r" % (nom, trace[-60:]), repond(IMAGES[nom], verdict, trace.encode()), attendu)
        absent = base / "absent"
        for nom, qemu, fichiers, disque in (("QEMU absent", [absent], micrologiciel, source),
                                            ("micrologiciel absent", [faux], [absent], source),
                                            ("image absente", [faux], micrologiciel, absent)):
            exiger(nom, essayer(qemu, fichiers, disque, 60, essais).verdict, IMPOSSIBLE)
        micrologiciel[0].unlink()
        for nom, choix, refus in (("recherche sans micrologiciel", faux, MicrologicielAbsent),
                                  ("recherche sans QEMU", absent, FileNotFoundError)):
            try:
                exiger(nom, trouver_qemu(str(choix)), "un refus")
            except FileNotFoundError as erreur:
                exiger(nom, type(erreur), refus)
    return ecarts, len(situations) + len(pannes) + 4


def demarrer(noms, choix, delai, garder):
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
    def jouer(nom):
        source, attente = image.RACINE / "target" / "image" / (nom + ".img"), IMAGES[nom]
        return essayer([qemu], micrologiciel, source, min(delai, attente.delai),
                       image.RACINE / "target" / "demarrage", attente.trace, attente.scenario)

    ecarts = 0
    # Des machines trop serrées fausseraient les mesures d'horloge.
    with ThreadPoolExecutor(max(3, min(6, (os.cpu_count() or 1) // 2))) as ensemble:
        essais = list(ensemble.map(jouer, noms))
    for nom, (verdict, dossier, duree, releves, mesures) in zip(noms, essais):
        trace = dossier / "trace.txt"
        octets = trace.read_bytes() if trace.is_file() else b""
        attendu = repond(IMAGES[nom], verdict, octets) and not releves
        ecarts += not attendu
        print("\n%s : %s en %.1f s, %s" % (nom, verdict, duree, "comme prévu" if attendu else
                                           "ÉCART, attendu " + " ou ".join(IMAGES[nom].verdicts)))
        for ligne in releves[:10]:
            print("  ! " + ligne)
        for ligne in mesures:
            print("  = " + ligne)
        lignes = lignes_noyau(octets)
        if attendu:  # l'essentiel suffit : ce que cette image a de particulier
            lignes = [ligne for ligne in lignes[len(DEBUT):] if ligne and ligne not in FIN][-2:]
        for ligne in lignes:
            print("  | " + (ligne if len(ligne) < 160 else ligne[:160] + "…").replace("\x1b", "^"))
        messages = (dossier / "qemu.txt").read_bytes().decode("utf-8", "replace").strip()
        if messages:
            print("  QEMU : " + messages)
        if not attendu:
            for ligne in differences(lignes, IMAGES[nom].trace)[:10]:
                print("  ? " + ligne)
            print("  Dossier : %s" % dossier.relative_to(image.RACINE))
        elif not garder:
            alleger(dossier)
    print("\nDémarrage : %d image(s), %d écart(s). Traces complètes dans target/demarrage." % (len(noms), ecarts))
    return 1 if ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Démarrage vérifié d'ORIGIN OS dans QEMU.")
    options.add_argument("--demarrer", nargs="*", choices=list(IMAGES), metavar="IMAGE",
                         help="démarre ces images, toutes par défaut : " + ", ".join(IMAGES))
    options.add_argument("--qemu", help="chemin de qemu-system-x86_64, s'il n'est pas trouvé seul")
    options.add_argument("--delai", type=int, default=90, help="secondes laissées à chaque machine")
    options.add_argument("--garder", action="store_true", help="garde aussi les captures des essais réussis")
    choix = options.parse_args()
    if choix.demarrer is not None:
        return demarrer(choix.demarrer or list(IMAGES), choix.qemu, choix.delai, choix.garder)
    ecarts, situations = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Lanceur : %d situations, %d écart(s)." % (situations, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
