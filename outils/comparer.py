"""Compare deux révisions de NOVA et la référence Rust, dans une seule session de mesure.

La base et le candidat compilent le même source NOVA, chacun avec son propre générateur et son
propre soutien : c'est vérifié avant de mesurer. Chaque groupe exécute quatre programmes, la base
deux fois. Le rapport de la base à elle-même donne le bruit de la session. Protocole dans
docs/MESURES.md. Appelé par outils/mesurer.py --base. Python 3.8+, bibliothèque standard, rustc.
"""
import csv
import hashlib
import json
import os
import platform
import random
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import groupes
import invite
import mesurer
import revision

SUFFIXE = ".exe" if os.name == "nt" else ""
# Ce que chaque programme qui lit des lignes doit traiter pareil d'une révision à l'autre, fautes
# comprises. Rust n'est pas concerné : ses références ne disent pas les fautes comme NOVA.
CONTROLES = (
    b"", b"\n", b"\r\n\r\n", b"30 4 12 90\n", b"30 4 12 90\r\n1 1 1 1", b"1 2 3\n", b"7 7 7 7\n1 2 x 4\n7 7 7 7\n",
    b"9223372036854775807 1 3 4\n", b"ERR|1|m\nERR|60000|m|n\nERR|60001|m\nX|1|m\nINFO||m\nINFO|1\nWARN|00007|\n",
    b"INFO|5|a\n\xff|5|b\nINFO|7|\xc3\n", b"INFO|1|" + b"x" * 65529 + b"\nINFO|2|" + b"y" * 65530 + b"\nERR|3|z",
    b"INFO|99999999999999999999|m\n|||\n|\n")


def somme(contenu):
    return hashlib.sha256(contenu).hexdigest()[:12]


# --- Révisions ---

def identifier(moteur, nom):
    """Exécutables des deux révisions et ce qui les distingue. `nom` : révision ou exécutable de la base."""
    if Path(nom).is_file():
        base, numero = Path(nom).resolve(), "exécutable %s, révision non vérifiée" % Path(nom).name
        empreinte = revision.empreinte(revision.joints(base))
    else:
        base, numero = revision.construire(nom), revision.numero(nom)
        empreinte = revision.verifier(base, revision.de_la_revision(nom), "la base")
    candidat = revision.verifier(moteur, revision.de_la_copie, "le candidat")
    copie = revision.decrire_la_copie()
    print("Base : %s, soutien %s." % (numero, empreinte))
    print("Candidat : %s, soutien %s." % (copie, candidat))
    return base, {"base": numero, "soutien_base": empreinte, "candidat": copie, "soutien_candidat": candidat}


def est_commun(source, nom):
    """Vrai si la base a le même source NOVA, faux s'il a changé ou manque."""
    if Path(nom).is_file():
        return None
    chemin = source.resolve().relative_to(revision.RACINE).as_posix()
    try:
        return revision.de_la_revision(nom)(chemin) == source.read_bytes()
    except revision.Panne:
        return False


# --- Construction ---

def fabriquer(commande, programme):
    debut = time.perf_counter()
    proc = subprocess.run([*map(str, commande), str(programme)], capture_output=True, check=False)
    if proc.returncode:
        raise invite.Panne("construction de %s\n%s" % (programme.name, proc.stderr.decode("utf-8", "replace")[:3000]))
    return time.perf_counter() - debut


def construire(base, moteur, nom, travail):
    """Les quatre programmes d'une charge et la durée de leur construction."""
    source, reference = mesurer.sources(nom)
    commandes = {
        "base": [base, "build", source], "candidat": [moteur, "build", source],
        "Rust": ["rustc", *mesurer.OPTIONS, "-Coverflow-checks=on", reference, "-o"]}
    programmes, durees = {}, {}
    for candidat, commande in commandes.items():
        programmes[candidat] = travail / ("%s-%s%s" % (nom, candidat.lower(), SUFFIXE))
        durees[candidat] = fabriquer(commande, programmes[candidat])
    # La même base, dans un autre fichier : un témoin du bruit.
    temoin = travail / ("%s-temoin%s" % (nom, SUFFIXE))
    shutil.copy2(str(programmes["base"]), str(temoin))
    return {"base": programmes["base"], "base bis": temoin, "candidat": programmes["candidat"],
            "Rust": programmes["Rust"]}, durees


def controler(programmes, travail):
    """La base et le candidat répondent pareil à des entrées incorrectes ou extrêmes."""
    entree = travail / "controle.bin"
    for contenu in CONTROLES:
        entree.write_bytes(contenu)
        _, voulue = groupes.executer([str(programmes["base"])], entree, travail)
        _, obtenue = groupes.executer([str(programmes["candidat"])], entree, travail)
        groupes.comparer(voulue, obtenue, "le candidat, face à la base, entrée %r," % contenu[:40])


# --- Mesures ---

def series(nom, taille, travail):
    """Une entrée par graine, et sa réponse, calculée par un troisième programme."""
    toutes = []
    for graine in mesurer.GRAINES:
        contenu, attendue = mesurer.CHARGES[nom].generer(random.Random(graine), taille)
        entree = travail / ("entree-%d.bin" % graine)
        entree.write_bytes(contenu)
        toutes.append((graine, entree, groupes.Reponse(0, attendue)))
    return toutes


def mesurer_charge(base, moteur, nom, tailles, travail, lignes, notes):
    programmes, constructions = construire(base, moteur, nom, travail)
    sommes = {candidat: somme(programme.read_bytes()) for candidat, programme in programmes.items()}
    notes["charges"][nom] = {"executables": sommes, "source": somme(mesurer.sources(nom)[0].read_bytes()), "entrees": {}}
    controler(programmes, travail)
    if sommes["base"] == sommes["candidat"]:
        print("%-12s exécutables de la base et du candidat identiques : tout écart est du bruit" % nom)
    commandes = {candidat: [str(programme)] for candidat, programme in programmes.items()}
    for taille in tailles:
        prevues = series(nom, taille, travail)
        notes["charges"][nom]["entrees"][taille] = [somme(entree.read_bytes()) for _, entree, _ in prevues]

        def noter(serie, groupe, place, candidat, passage):
            lignes.writerow(["%s/%d/%d/%d" % (nom, taille, serie, groupe), nom, taille, mesurer.GRAINES[serie], place,
                             candidat, passage.ns, passage.travail])
        passages = groupes.mesurer(commandes, prevues, travail, noter)
        combien = len(prevues)
        bruit = groupes.rapporter(passages, "base bis", "base", combien)
        gain = groupes.rapporter(passages, "candidat", "base", combien)
        genre = ", exploratoire" if mesurer.CHARGES[nom].est_isolee else ""
        ecrire = lambda titre, rapport, suite="": print("%-12s %8d  %-26s %s  %s%s" % (
            nom, taille, titre, rapport, suite, genre if suite else ""))
        ecrire("base / base, le bruit", bruit)
        ecrire("candidat / base", gain, groupes.conclure_revision(gain.bas, gain.haut, (bruit.bas, bruit.haut)))
        travail_du_processeur = groupes.rapporter(passages, "candidat", "base", combien, "travail")
        if travail_du_processeur:
            ecrire("  de même, processeur seul", travail_du_processeur)
        for candidat in ("base", "candidat"):
            rapport = groupes.rapporter(passages, candidat, "Rust", combien)
            ecrire(candidat + " / Rust", rapport, groupes.conclure(rapport.bas, rapport.haut))
        medianes = ["%s %.2f" % (candidat, statistics.median(un.ns for un in passages[candidat]) / 1e6)
                    for candidat in ("base", "candidat", "Rust")]
        pics = [(candidat, mesurer.pic(programmes[candidat], prevues[0][1])) for candidat in ("base", "candidat", "Rust")]
        print("%-12s %8d  médianes, ms : %s ; mémoire au plus haut, Mio : %s" % (nom, taille, ", ".join(medianes), ", ".join(
            "%s %s" % (candidat, "non mesuré" if octets is None else "%.1f" % (octets / 2**20)) for candidat, octets in pics)))
    print("%-12s construction, s : %s ; exécutables, Kio : %s" % (
        nom, ", ".join("%s %.2f" % couple for couple in constructions.items()),
        ", ".join("%s %.0f" % (candidat, programmes[candidat].stat().st_size / 1024) for candidat in ("base", "candidat", "Rust"))))


def decrire_machine():
    versions = subprocess.run(["rustc", "--version", "--verbose"], capture_output=True, text=True, check=False).stdout
    return {
        "systeme": platform.platform(), "processeur": mesurer.processeur(), "coeurs": os.cpu_count(),
        "python": platform.python_version(), "rustc": versions.split("\n", 1)[0],
        "cible": next((ligne[6:] for ligne in versions.splitlines() if ligne.startswith("host: ")), "inconnue"),
        "options": mesurer.OPTIONS, "graines": mesurer.GRAINES, "marge": groupes.MARGE,
        "marge_de_revision": groupes.MARGE_DE_REVISION}


def par_les_revisions(moteur, nom_de_base, noms, dossier, taille=None):
    dossier.mkdir(parents=True, exist_ok=True)
    notes = {**decrire_machine(), "charges": {}}
    print("Machine : %(systeme)s, %(processeur)s, %(coeurs)s cœurs, %(rustc)s, %(cible)s" % notes)
    base, identites = identifier(moteur, nom_de_base)
    notes.update(identites)
    print("Rapports de durées, groupe par groupe : médiane, intervalle à 95 %, quartiles, médiane de chaque série.")
    print("L'intervalle ne vaut que pour cette machine. « Exploratoire » : charge isolée, qui explique sans rien prouver.")
    pannes = 0
    with open(str(dossier / "groupes.csv"), "w", encoding="utf-8", newline="") as brut:
        lignes = csv.writer(brut)
        lignes.writerow(["groupe", "charge", "taille", "graine", "place", "candidat", "ns", "travail"])
        for nom in noms:
            with tempfile.TemporaryDirectory() as travail:
                try:
                    source = mesurer.sources(nom)[0]
                    commun = est_commun(source, nom_de_base)
                    if commun is False:
                        print("%-12s source absent de la base ou changé depuis : les deux révisions compilent celui d'ici" % nom)
                    tailles = [taille] if taille else mesurer.CHARGES[nom].tailles
                    mesurer_charge(base, moteur, nom, tailles, Path(travail), lignes, notes)
                except (invite.Panne, groupes.Divergence) as panne:
                    pannes += 1
                    print("%s : %s. Aucun rapport pour cette charge." % (nom, panne))
            sys.stdout.flush()
    (dossier / "revisions.json").write_text(json.dumps(notes, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Passages dans groupes.csv, réglages et empreintes dans revisions.json.")
    return pannes


# --- Placement du code ---

def par_les_placements(moteur, nom_de_base, noms):
    """Le gain tient-il quand le même code change de place en mémoire ?"""
    print("Processeur : %s. Plus grande taille, une graine." % mesurer.processeur())
    base, _ = identifier(moteur, nom_de_base)
    print("%-12s %-22s %-18s %s" % ("charge", "placement", "comparaison", "médiane, 95 %, quartiles, par série"))
    pannes = 0
    for nom in noms:
        with tempfile.TemporaryDirectory() as travail:
            travail = Path(travail)
            try:
                pannes += not placer(base, moteur, nom, travail)
            except (invite.Panne, groupes.Divergence) as panne:
                pannes += 1
                print("%s : %s" % (nom, panne))
        sys.stdout.flush()
    return pannes


def placer(base, moteur, nom, travail):
    source, reference = mesurer.sources(nom)
    produits = {}
    for candidat, generateur in ("base", base), ("candidat", moteur):
        produits[candidat] = travail / candidat
        subprocess.run([str(generateur), "build", "--rust", str(produits[candidat]), str(source)], check=True)
    prevues = series(nom, mesurer.CHARGES[nom].tailles[-1], travail)[:1]
    medianes = []
    for rang, (placement, options) in enumerate(mesurer.PLACEMENTS.items()):
        commandes = {}
        for candidat in ("base", "candidat", "Rust"):
            programme = travail / ("%s-%d%s" % (candidat.lower(), rang, SUFFIXE))
            fichier = reference if candidat == "Rust" else produits[candidat] / "main.rs"
            fabriquer(["rustc", *mesurer.OPTIONS, *options, "-Awarnings",
                       "-Coverflow-checks=" + ("on" if candidat == "Rust" else "off"), fichier, "-o"], programme)
            commandes[candidat] = [str(programme)]
        passages = groupes.mesurer(commandes, prevues, travail)
        for autre in "base", "Rust":
            rapport = groupes.rapporter(passages, "candidat", autre, 1)
            print("%-12s %-22s candidat / %-8s %s" % (nom, placement, autre, rapport))
            if autre == "base":
                medianes.append(rapport.mediane)
    cotes = {(une > 1 + groupes.MARGE_DE_REVISION) - (une < 1 - groupes.MARGE_DE_REVISION) for une in medianes}
    verdict = {frozenset({1}): "plus lent avec chaque placement", frozenset({-1}): "plus rapide avec chaque placement",
               frozenset({0}): "aucune différence montrée, quel que soit le placement"}.get(frozenset(cotes), "sensible au placement")
    print("%-12s candidat / base de %.2f à %.2f : %s" % (nom, min(medianes), max(medianes), verdict))
    return True
