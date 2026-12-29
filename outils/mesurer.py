"""Compare les programmes natifs de NOVA à des références Rust qui font le même travail.

Protocole dans docs/MESURES.md. Six charges : préparation d'interventions (creneaux), résumé
d'un journal (journaux), corps qui rebondissent (rebonds), trois étapes
en chaîne sur une longue liste (parcours), dictionnaire construit et consulté (dictionnaire),
programme presque vide (demarrage). Chaque réponse est comparée à celle
d'un troisième programme, écrit ici en Python par une autre méthode. Une seule réponse fausse
annule la charge.

  py -3 outils/mesurer.py --moteur target/release/nova        durées, sur ce système
  py -3 outils/mesurer.py --moteur … --base af99183           avec une autre révision, dans les mêmes groupes
  py -3 outils/mesurer.py --moteur … --placements             effet de la place du code en mémoire
  py -3 outils/mesurer.py --banc                              instructions et allocations, dans QEMU
  py -3 outils/mesurer.py --banc --base af99183               de même, avec les outils de cette révision
  py -3 outils/mesurer.py --comptes                           ce que les programmes font de leurs textes

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import csv
import json
import math
import os
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Callable, NamedTuple

import compter
import invite
import revision
from groupes import MARGE, Divergence, conclure, intervalle

EXEMPLES = invite.RACINE / "examples" / "next"
REFERENCES = invite.RACINE / "outils" / "mesures"
# Réglages fixés avant la première mesure. Les changer impose de tout reprendre.
GRAINES = (271828, 8627, 31415)  # une série par graine
PAIRES_PAR_SERIE = 10
OPTIONS = ["--edition=2024", "-Copt-level=3", "-Ccodegen-units=1", "-Cpanic=abort", "-Cstrip=symbols"]


# Le même programme, dont seuls les blocs changent de place. Aucun de ces réglages n'est employé
# ailleurs : ils disent quelle part d'un rapport ne vient ni du langage, ni de la traduction.
PLACEMENTS = {
    "habituel": [],
    "boucles à 32 octets": ["-Cllvm-args=-align-loops=32"],
    "blocs à 32 octets": ["-Cllvm-args=-align-all-nofallthru-blocks=5"],
    "sauts dans 32 octets": ["-Cllvm-args=-x86-branches-within-32B-boundaries"],
}


# --- Charges et réponses attendues ---

def creneaux(hasard, lignes):
    entrees, reponses = [], []
    for _ in range(lignes):
        postes, simultanes, minutes, creneau = (
            hasard.randint(1, 10**6), hasard.randint(1, 1000), hasard.randint(1, 240), hasard.randint(1, 1440))
        entrees.append("%d %d %d %d\n" % (postes, simultanes, minutes, creneau))
        duree = math.ceil(postes / simultanes) * minutes
        # Le plus petit nombre qui convient, cherché par moitiés plutôt que par la formule.
        plus_petit = -1
        if minutes <= creneau:
            bas, haut = 1, postes
            while bas < haut:
                milieu = (bas + haut) // 2
                if -(-postes // milieu) * minutes <= creneau:
                    haut = milieu
                else:
                    bas = milieu + 1
            plus_petit = bas
        reponses.append("%d %d %d\n" % (duree, plus_petit, creneau - duree))
    return "".join(entrees).encode(), "".join(reponses).encode()


def ecrire_journal(hasard, lignes, suite="été"):
    """Lignes d'un journal, sans leur fin."""
    for _ in range(lignes):
        yield "%s|%d|site-%d|%s" % (hasard.choice(("INFO", "INFO", "WARN", "ERR", "BAD")),
                                    hasard.randint(0, 61000), hasard.randrange(52), suite)


def en_octets(lignes):
    return ("\n".join(lignes) + "\n").encode() if lignes else b""


def journaux(hasard, lignes, suite="été"):
    motif = re.compile(r"(INFO|WARN|ERR)\|([0-9]{1,5})\|.*", re.S)
    correctes = erreurs = total = refusees = 0
    entrees = list(ecrire_journal(hasard, lignes, suite))
    for ligne in entrees:
        trouve = motif.fullmatch(ligne)
        if trouve and int(trouve[2]) <= 60000:
            correctes += 1
            erreurs += trouve[1] == "ERR"
            total += int(trouve[2])
        else:
            refusees += 1
    return en_octets(entrees), b"%d %d %d %d\n" % (correctes, erreurs, total, refusees)


# Les trois premières parts du travail de « journaux », sur les mêmes entrées.

def lignes(hasard, combien):
    entrees = list(ecrire_journal(hasard, combien))
    return en_octets(entrees), b"%d %d 0\n" % (combien, sum(len(ligne.encode()) for ligne in entrees))


def champs(hasard, combien):
    entrees = list(ecrire_journal(hasard, combien))
    taille = sum(len(niveau) + len(duree) for niveau, duree, _ in (ligne.split("|", 2) for ligne in entrees))
    return en_octets(entrees), b"%d %d 0\n" % (combien, taille)


def durees(hasard, combien):
    entrees = list(ecrire_journal(hasard, combien))
    return en_octets(entrees), b"%d %d 0\n" % (combien, sum(int(ligne.split("|", 2)[1]) for ligne in entrees))


def messages(hasard, lignes):
    """Des messages de 2 000 octets : copier une ligne coûte alors plus que la découper."""
    return journaux(hasard, lignes, "x" * 1990)


def gardees(hasard, combien):
    entrees = list(ecrire_journal(hasard, combien))
    parties = [ligne.split("|", 2) for ligne in entrees]
    gardes = [message for niveau, _, message in parties if niveau == "ERR"]
    sites = {message.split("|")[0] for _, _, message in parties}
    return en_octets(entrees), b"%d %d %d %d\n" % (len(sites), combien, len(gardes), sum(len(un.encode()) for un in gardes))


def cles(hasard, combien):
    """Une clé de trois octets par ligne de 2 000 octets."""
    entrees = ["%03x|%s" % (hasard.randrange(4096), "x" * 1996) for _ in range(combien)]
    distinctes = len({ligne[:3] for ligne in entrees})
    return en_octets(entrees), b"%d %d %d\n" % (distinctes, 2000 * combien, 3 * distinctes)


def rebonds(hasard, corps, pas=600, largeur=8192):
    entrees, reponses = ["%d %d %d\n" % (largeur, pas, corps)], []
    for _ in range(corps):
        x, vitesse = hasard.randint(0, largeur), hasard.randint(-83, 83)
        entrees.append("%d %d\n" % (x, vitesse))
        # Une onde triangulaire donne l'état final sans suivre chaque pas.
        phase = (x + pas * vitesse) % (2 * largeur)
        if pas == 0:
            pass
        elif phase in (0, largeur):
            x, vitesse = phase, abs(vitesse) if phase == 0 else -abs(vitesse)
        elif phase > largeur:
            x, vitesse = 2 * largeur - phase, -vitesse
        else:
            x = phase
        reponses.append("%d %d\n" % (x, vitesse))
    return "".join(entrees).encode(), "".join(reponses).encode()


def parcours(hasard, taille, tours=200):
    graine = hasard.randrange(2**31)
    courant, valeurs = graine, []
    for _ in range(taille):
        courant = (courant * 1103515245 + 12345) % 2**31
        valeurs.append(courant // 65536 % 2001 - 1000)
    # Seule la case changée modifie le total : il n'est jamais recalculé en entier.
    total, reponses = sum(2 * un for un in valeurs if un > 0), []
    for tour in range(1, tours + 1):
        total += 2 * tour - 2 * max(valeurs[tour % taille], 0)
        valeurs[tour % taille] = tour
        reponses.append("%d\n" % total)
    return b"%d %d %d\n" % (taille, tours, graine), "".join(reponses).encode()


def dictionnaire(hasard, ajouts):
    graine = hasard.randrange(2**31)
    courant, tires = graine, []
    for _ in range(2 * ajouts):
        courant = (courant * 1103515245 + 12345) % 2**31
        tires.append(courant // 8)
    fois = {}
    for tire in tires[:ajouts]:
        fois[tire % ajouts] = fois.get(tire % ajouts, 0) + 1
    trouvees, total = sum(fois.get(tire % (2 * ajouts), 0) for tire in tires[ajouts:]), 0
    for cle, nombre in fois.items():
        total = (total * 31 + cle * nombre) % 1000000007
    return b"%d %d\n" % (ajouts, graine), b"%d %d %d\n" % (len(fois), trouvees, total)


def demarrage(hasard, taille):
    return b"", "prêt\n".encode()


class Charge(NamedTuple):
    generer: Callable
    tailles: tuple
    unite: str
    banc: int  # taille pour le banc
    programme: str = ""  # s'il n'a pas le nom de la charge
    est_isolee: bool = False  # une part d'un autre travail, qui explique sans rien prouver


CHARGES = {
    "creneaux": Charge(creneaux, (1000, 50000, 400000), "lignes", 20000),
    "journaux": Charge(journaux, (45000, 720000, 2900000), "lignes", 40000),
    "rebonds": Charge(rebonds, (1024, 16384, 65536), "corps, 600 pas", 2048),
    "parcours": Charge(parcours, (1000, 100000, 1000000), "valeurs, 200 tours", 20000),
    "dictionnaire": Charge(dictionnaire, (1000, 100000, 1000000), "ajouts, autant de recherches", 20000),
    "demarrage": Charge(demarrage, (0,), "un affichage", 0),
    "gardees": Charge(gardees, (45000, 2900000), "lignes, une sur cinq gardée", 20000),
    "messages": Charge(messages, (2000, 45000), "lignes de 2 000 octets", 1000, "journaux"),
    "cles": Charge(cles, (2000, 45000), "lignes de 2 000 octets, une clé gardée", 1000),
    "lignes": Charge(lignes, (720000,), "lignes lues", 40000, est_isolee=True),
    "champs": Charge(champs, (720000,), "lignes séparées", 40000, est_isolee=True),
    "durees": Charge(durees, (720000,), "durées converties", 40000, est_isolee=True),
}
DE_TEXTES = [nom for nom, une in CHARGES.items() if une.unite.startswith(("lignes", "durées"))]
# Autres écritures NOVA du même travail : ce que coûte la chaîne, avec et sans réunion des étapes.
VARIANTES = {"parcours": {"NOVA en une boucle": ("parcours_boucle", []), "NOVA sans réunion": ("parcours", ["--simple"])}}


def sources(nom):
    """Programme NOVA d'une charge, et sa référence Rust."""
    programme = CHARGES[nom].programme or nom
    dossier = next(dossier for dossier in (EXEMPLES, REFERENCES) if (dossier / (programme + ".nova")).is_file())
    return dossier / (programme + ".nova"), REFERENCES / (programme + ".rs")


# --- Durées ---

def executer(programme, entree, sortie):
    """Durée d'un processus neuf, en nanosecondes."""
    with open(str(entree), "rb") as lue, open(str(sortie), "wb") as ecrite:
        debut = time.perf_counter_ns()
        proc = subprocess.Popen([str(programme)], stdin=lue, stdout=ecrite, stderr=subprocess.PIPE)
        erreur = proc.stderr.read()
        code = proc.wait()
        duree = time.perf_counter_ns() - debut
        proc.stderr.close()
    if code or erreur:
        raise invite.Panne("%s : code %s, %r" % (programme, code, erreur[:300]))
    return duree


def pic(programme, entree):
    """Plus grand espace en mémoire d'un processus, en octets, ou rien si ce système ne le dit pas."""
    with open(str(entree), "rb") as lue:
        if os.name == "nt":
            proc = subprocess.Popen([str(programme)], stdin=lue, stdout=subprocess.DEVNULL)
            proc.wait()
            return pic_windows(proc)
        # Sous Linux, un processus garde le pic de celui qui l'a lancé. L'outil « time » est petit.
        chrono = Path("/usr/bin/time")
        if not chrono.is_file():
            return None
        proc = subprocess.run([str(chrono), "-f", "%M", str(programme)], stdin=lue, stdout=subprocess.DEVNULL,
                              stderr=subprocess.PIPE, check=False)
        return int(proc.stderr.split()[-1]) * 1024


def pic_windows(proc):
    """Plus grand espace de travail d'un processus terminé."""
    import ctypes
    from ctypes import wintypes

    class Compteurs(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
            (nom, ctypes.c_size_t) for nom in (
                "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]
    compteurs = Compteurs()
    compteurs.cb = ctypes.sizeof(compteurs)
    lire = ctypes.windll.kernel32.K32GetProcessMemoryInfo
    lire.argtypes = [wintypes.HANDLE, ctypes.POINTER(Compteurs), wintypes.DWORD]
    reussi = lire(int(proc._handle), ctypes.byref(compteurs), compteurs.cb)
    return compteurs.PeakWorkingSetSize if reussi else 0


def processeur():
    """Nom du processeur : GitHub n'en donne pas toujours le même."""
    if os.name == "nt":
        import winreg
        cle = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, cle) as ouverte:
            return winreg.QueryValueEx(ouverte, "ProcessorNameString")[0].strip()
    infos = Path("/proc/cpuinfo")
    trouve = re.search(r"^model name\s*: (.*)$", infos.read_text("utf-8"), re.M) if infos.is_file() else None
    return trouve[1] if trouve else platform.processor() or platform.machine()


def construire(moteur, dossier, nom):
    """Exécutables NOVA et Rust d'une charge, avec la durée de chaque construction."""
    suffixe = ".exe" if os.name == "nt" else ""
    source, reference = sources(nom)
    programmes, durees = {}, {}
    commandes = {
        "NOVA": [str(moteur), "build", str(source)],
        # Les mêmes réglages, et le même contrôle des débordements que NOVA.
        "Rust": ["rustc", *OPTIONS, "-Coverflow-checks=on", str(reference), "-o"],
    }
    if nom == "rebonds":
        commandes["Rust sans contrôle"] = [
            "rustc", *OPTIONS, "-Coverflow-checks=off", str(reference), "-o"]
    for candidat, (source, options) in VARIANTES.get(nom, {}).items():
        commandes[candidat] = [str(moteur), "build", *options, str(EXEMPLES / (source + ".nova"))]
    for candidat, commande in commandes.items():
        programme = dossier / (nom + "-" + candidat.lower().replace(" ", "-").replace("ô", "o").replace("é", "e") + suffixe)
        debut = time.perf_counter()
        proc = subprocess.run(commande + [str(programme)], capture_output=True, check=False)
        durees[candidat] = time.perf_counter() - debut
        if proc.returncode:
            raise invite.Panne("construction de %s, %s\n%s" % (nom, candidat, proc.stderr.decode("utf-8", "replace")))
        programmes[candidat] = programme
    return programmes, durees


def mesurer(programmes, nom, taille, dossier, ecrire_ligne):
    """Paires NOVA et référence, en ordre alterné. Rend les durées et le pic de chaque candidat."""
    generer = CHARGES[nom].generer
    durees = {candidat: [] for candidat in programmes}
    entree, sortie = dossier / "entree.bin", dossier / "sortie.bin"
    for serie, graine in enumerate(GRAINES):
        contenu, attendue = generer(random.Random(graine), taille)
        entree.write_bytes(contenu)

        def lancer(candidat):
            duree = executer(programmes[candidat], entree, sortie)
            if sortie.read_bytes().replace(b"\r\n", b"\n") != attendue:
                raise invite.Panne("%s, %s, taille %d : réponse fausse, aucune mesure" % (nom, candidat, taille))
            return duree
        for candidat in programmes:  # échauffement, non mesuré
            lancer(candidat)
        ordres = [rang % 2 for rang in range(PAIRES_PAR_SERIE)]
        random.Random(graine + taille).shuffle(ordres)
        for paire, est_inverse in enumerate(ordres):
            candidats = list(programmes)
            for candidat in reversed(candidats) if est_inverse else candidats:
                duree = lancer(candidat)
                durees[candidat].append(duree)
                ecrire_ligne([nom, taille, graine, serie, paire, est_inverse, candidat, duree, len(contenu)])
    return durees, {candidat: pic(programme, entree) for candidat, programme in programmes.items()}


def par_les_durees(moteur, noms, dossier):
    dossier.mkdir(parents=True, exist_ok=True)
    machine = {
        "systeme": platform.platform(), "processeur": processeur(),
        "coeurs": os.cpu_count(), "python": platform.python_version(),
        "rustc": subprocess.run(["rustc", "--version"], capture_output=True, text=True, check=False).stdout.strip(),
        "graines": GRAINES, "paires_par_serie": PAIRES_PAR_SERIE, "marge": MARGE, "options": OPTIONS,
    }
    (dossier / "protocole.json").write_text(json.dumps(machine, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Machine : %(systeme)s, %(processeur)s, %(coeurs)s cœurs, %(rustc)s" % machine)
    print("Processus neuf, entrée et sortie comprises. Rapport = temps NOVA / temps de la référence.")
    print("%-9s %8s  %-18s %9s %9s %6s  %-13s %s" % (
        "charge", "taille", "référence", "NOVA ms", "Rust ms", "ratio", "95 %", "conclusion"))
    pannes = 0
    with open(str(dossier / "paires.csv"), "w", encoding="utf-8", newline="") as brut, \
            tempfile.TemporaryDirectory() as travail:
        lignes = csv.writer(brut)
        lignes.writerow(["charge", "taille", "graine", "serie", "paire", "inverse", "candidat", "ns", "entree"])
        for nom in noms:
            try:
                programmes, constructions = construire(moteur, Path(travail), nom)
                for taille in CHARGES[nom].tailles:
                    durees, pics = mesurer(programmes, nom, taille, Path(travail), lignes.writerow)
                    for reference in list(programmes)[1:]:
                        rapports = [nova / rust for nova, rust in zip(durees["NOVA"], durees[reference])]
                        mediane, bas, haut = intervalle(rapports, GRAINES[0])
                        print("%-9s %8d  %-18s %9.2f %9.2f %6.2f  [%.2f ; %.2f] %s" % (
                            nom, taille, reference, statistics.median(durees["NOVA"]) / 1e6,
                            statistics.median(durees[reference]) / 1e6, mediane, bas, haut, conclure(bas, haut)))
                    print("%-9s %8d  mémoire au plus haut, Mio : %s" % (nom, taille, ", ".join(
                        "%s %s" % (candidat, "non mesuré" if octets is None else "%.1f" % (octets / 2**20))
                        for candidat, octets in pics.items())))
                print("%-9s construction, s : %s ; taille, Kio : %s" % (
                    nom, ", ".join("%s %.2f" % couple for couple in constructions.items()),
                    ", ".join("%s %.0f" % (candidat, programme.stat().st_size / 1024)
                              for candidat, programme in programmes.items())))
            except invite.Panne as panne:
                pannes += 1
                print("%s : %s" % (nom, panne))
    print("Observations dans %s." % (dossier / "paires.csv").name)
    return pannes


def par_les_placements(moteur, noms):
    """Durée médiane de chaque programme, compilé avec quatre placements du même code."""
    print("Processeur : %s. Plus grande taille, médiane de %d essais, en ms." % (processeur(), PAIRES_PAR_SERIE))
    print("%-9s %-22s %9s %9s %6s" % ("charge", "placement", "NOVA", "Rust", "ratio"))
    with tempfile.TemporaryDirectory() as travail:
        travail = Path(travail)
        entree, sortie = travail / "entree.bin", travail / "sortie.bin"
        for nom in noms:
            contenu, attendue = CHARGES[nom].generer(random.Random(GRAINES[0]), CHARGES[nom].tailles[-1])
            entree.write_bytes(contenu)
            produit = travail / nom
            source, reference = sources(nom)
            subprocess.run([str(moteur), "build", "--rust", str(produit), str(source)], check=True)
            compiles = {"NOVA": (produit / "main.rs", "off"), "Rust": (reference, "on")}
            programmes = {}
            for rang, (placement, plus) in enumerate(PLACEMENTS.items()):
                for candidat, (source, controles) in compiles.items():
                    programme = travail / ("%s-%s-%d%s" % (nom, candidat, rang, ".exe" if os.name == "nt" else ""))
                    subprocess.run(["rustc", *OPTIONS, *plus, "-Awarnings", "-Coverflow-checks=" + controles, str(source),
                                    "-o", str(programme)], check=True)
                    programmes[placement, candidat] = programme
            durees = {cle: [] for cle in programmes}
            for tour in range(PAIRES_PAR_SERIE + 1):
                ordre = list(programmes)
                random.Random(tour).shuffle(ordre)
                for cle in ordre:
                    duree = executer(programmes[cle], entree, sortie)
                    if sortie.read_bytes().replace(b"\r\n", b"\n") != attendue:
                        raise invite.Panne("%s, %s : réponse fausse" % (nom, cle))
                    if tour:  # le premier tour échauffe
                        durees[cle].append(duree / 1e6)
            for placement in PLACEMENTS:
                nova, rust = (statistics.median(durees[placement, candidat]) for candidat in compiles)
                print("%-9s %-22s %9.2f %9.2f %6.2f" % (nom, placement, nova, rust, nova / rust))
    return 0


# --- Instructions et allocations ---

def par_le_banc(noms, nom_de_base=None):
    """Instructions exécutées et mémoire demandée, les mêmes à chaque essai."""
    ecritures = [(nom, "", sources(nom)[0], []) for nom in noms]
    ecritures += [(nom, titre, EXEMPLES / (source + ".nova"), options)
                  for nom in noms for titre, (source, options) in VARIANTES.get(nom, {}).items()]
    pannes = 0
    with tempfile.TemporaryDirectory() as travail:
        entrees, attendues = {}, {}
        for nom in noms:
            contenu, attendues[nom] = CHARGES[nom].generer(random.Random(GRAINES[0]), CHARGES[nom].banc)
            entrees[nom] = str(Path(travail) / (nom + ".bin"))
            Path(entrees[nom]).write_bytes(contenu)
        plan = {
            "programmes": [(str(source), options) for _, _, source, options in ecritures],
            "references": [str(sources(nom)[1]) for nom in noms],
            "essais": [(rang, entrees[nom]) for rang, (nom, *_) in enumerate(ecritures)]
            + [(len(ecritures) + rang, entrees[nom]) for rang, nom in enumerate(noms)]}
        reponses = compter.compter(plan)
        rust = dict(zip(noms, reponses[len(ecritures):]))
        avant = dict(zip(noms, compter_la_base(nom_de_base, plan, Path(travail)))) if nom_de_base else {}
    print("%-12s %7s  %14s %14s %6s   %s" % (
        "charge", "taille", "instr. NOVA", "instr. Rust", "ratio", "allocations NOVA / Rust"))
    for (nom, titre, *_), (code, sortie, instructions, allocations, _) in zip(ecritures, reponses):
        justes = [(code, sortie), rust[nom][:2]] + ([tuple(avant[nom][:2])] if nom in avant else [])
        if any(juste != (0, attendues[nom]) for juste in justes):
            pannes += 1
            print("%s%s : réponse fausse" % (nom, titre and ", " + titre))
        elif titre:
            print("%-12s %-22s %14d instructions, %.2f fois Rust, %d allocations, %d octets demandés" % (
                nom, titre, instructions, instructions / rust[nom][2], *allocations[:2]))
        else:
            print("%-12s %7d  %14d %14d %6.2f   %d / %d" % (
                nom, CHARGES[nom].banc, instructions, rust[nom][2], instructions / rust[nom][2], allocations[0], rust[nom][3][0]))
            if nom in avant:
                _, _, anciennes, demandees, _ = avant[nom]
                print("%-12s %7s  %14d instructions pour la base, candidat / base %.2f ; allocations %d puis %d, "
                      "octets demandés %d puis %d, au plus haut %d puis %d" % (
                          nom, "", anciennes, instructions / anciennes, demandees[0], allocations[0],
                          demandees[1], allocations[1], demandees[2], allocations[2]))
    return pannes


def compter_la_base(nom_de_base, plan, travail):
    """Les mêmes comptes, par le générateur, le soutien et le banc de cette révision."""
    outils = revision.extraire(nom_de_base) / "outils"
    # Les références Rust sont les mêmes pour les deux : le banc du candidat les a déjà comptées.
    programmes = len(plan["programmes"])
    plan = {**plan, "references": [], "essais": [un for un in plan["essais"] if un[0] < programmes]}
    (travail / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    proc = subprocess.run([sys.executable, str(invite.RACINE / "outils" / "compter.py"), str(outils), str(travail / "plan.json")],
                          capture_output=True, check=False)
    if proc.returncode:
        raise invite.Panne("banc de la base\n" + proc.stderr.decode("utf-8", "replace")[-3000:])
    return [(code, bytes.fromhex(sortie), *suite) for code, sortie, *suite in json.loads(proc.stdout)]


def par_les_comptes(noms):
    """Ce que chaque programme fait de ses textes, compté par lui-même. Voir nova build --count."""
    with tempfile.TemporaryDirectory() as travail:
        essais, attendues = [], []
        for rang, nom in enumerate(noms):
            contenu, attendue = CHARGES[nom].generer(random.Random(GRAINES[0]), CHARGES[nom].banc)
            entree = Path(travail) / (nom + ".bin")
            entree.write_bytes(contenu)
            essais.append((rang, str(entree)))
            attendues.append((0, attendue))
        reponses = compter.compter({
            "programmes": [(str(sources(nom)[0]), ["--count"]) for nom in noms], "references": [], "essais": essais})
    pannes = 0
    print("Pour une ligne lue : nombre de fois, puis octets. Un programme compté n'est jamais chronométré.")
    for nom, attendue, (code, sortie, _, allocations, erreur) in zip(noms, attendues, reponses):
        if (code, sortie) != attendue:
            pannes += 1
            print("%s : réponse fausse" % nom)
            continue
        comptes = [(ligne[:21].strip(), *map(int, ligne[21:].split())) for ligne in erreur.splitlines()[1:]]
        combien = max(1, dict((sorte, fois) for sorte, fois, _ in comptes)["lignes données"])
        print("%-12s %d lignes ; %d allocations, %d octets au plus haut" % (nom, combien, allocations[0], allocations[2]))
        for sorte, fois, octets in comptes:
            if fois and sorte != "lignes données":
                print("%-12s   %-20s %10d fois, %7.3f par ligne, %9.1f octets par ligne" % (
                    "", sorte, fois, fois / combien, octets / combien))
    return pannes


def main():
    options = argparse.ArgumentParser(description="Compare les programmes natifs de NOVA à des références Rust.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, pour mesurer des durées")
    options.add_argument("--banc", action="store_true", help="instructions et allocations, dans la machine virtuelle")
    options.add_argument("--comptes", action="store_true", help="copies, partages et recherches de textes, dans la machine virtuelle")
    options.add_argument("--placements", action="store_true", help="avec --moteur, compare quatre placements du code")
    options.add_argument("--base", nargs="?", const="", metavar="REVISION",
                         help="compare aussi avec cette révision, ou cet exécutable de nova ; celle de mesures/base.txt sinon")
    options.add_argument("--charge", choices=list(CHARGES), action="append", help="une seule charge, répétable")
    options.add_argument("--taille", type=int, help="avec --base, une seule taille")
    options.add_argument("--dossier", type=Path, default=invite.RACINE / "target" / "mesures", help="observations")
    choix = options.parse_args()
    if choix.banc + choix.comptes + bool(choix.moteur) != 1:
        options.error("--moteur, --banc ou --comptes")
    noms = choix.charge or list(CHARGES)
    base = choix.base if choix.base is None else choix.base or revision.base()
    try:
        if choix.banc:
            return 1 if par_le_banc(noms, base) else 0
        if choix.comptes:
            return 1 if par_les_comptes(choix.charge or DE_TEXTES) else 0
        if base:
            import comparer
            moteur = choix.moteur.resolve()
            return 1 if (comparer.par_les_placements(moteur, base, noms) if choix.placements else
                         comparer.par_les_revisions(moteur, base, noms, choix.dossier, choix.taille)) else 0
        if choix.placements:
            return par_les_placements(choix.moteur.resolve(), noms)
        return 1 if par_les_durees(choix.moteur.resolve(), noms, choix.dossier) else 0
    except (invite.Panne, revision.Panne, Divergence) as panne:
        print(panne, file=sys.stderr)
        return 3


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
