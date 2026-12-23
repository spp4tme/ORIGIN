"""Épreuve d'un fragment d'EVE : l'oracle, le PC et le noyau d'ORIGIN OS doivent s'accorder.

Un export est un petit fichier JSON, lu comme une donnée non fiable. Pour chacune de ses
entrées, un seul source et un seul bytecode sont produits, exécutés sur le PC, puis démarrés
dans une image neuve. Contrat : docs/EPREUVE-EVE.md. Python 3.8+, bibliothèque standard.

  py -3 outils/epreuve_eve.py                                     éprouve l'outil, sans Rust ni QEMU
  py -3 outils/epreuve_eve.py --moteur target/release/nova.exe    le témoin de la somme, jusqu'au noyau
  py -3 outils/epreuve_eve.py --moteur target/release/nova.exe --export reference.json variante.json

Code 0 : conforme. Code 1 : écart. Code 2 : demande ou export refusé. Code 3 : essai impossible.
"""
import argparse
import contextlib
import functools
import hashlib
import io
import json
import re
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Callable, NamedTuple, Optional
from unittest import mock

import demarrer
import image
import integration
import temoin_nova1 as nova1
import temoin_nova3 as nova3
import temoin_nova4 as nova4
import temoin_nvc5 as nvc
from temoin_nova0 import Erreur, situer

RACINE = image.RACINE
sys.path.append(str(RACINE / "eve"))
import banc  # noqa: E402

ESSAIS = RACINE / "target" / "epreuve-eve"
OCTETS_EXPORT, OCTETS_FRAGMENT, BUDGET_MAX, N_MAX = 16 * 1024, 500, 4000, 100
OCTETS_RAPPORT = 64 * 1024
# Accordés par le noyau à tout programme, voir kernel/src/program.rs. Il ignore le budget de l'exercice.
BUDGET_NOYAU, SECONDES_NOYAU = 10_000_000, 60
# Secondes et octets laissés à une commande nova. Un texte a 256 octets au plus : 4 002 étapes n'en écrivent pas tant.
DELAI_NOVA, SORTIE_MAX = 20, 1 << 20
SUIVIS = ("nova", "nova-vm", "runner", "kernel", "system", "outils", "eve", "Cargo.toml", "Cargo.lock")

COUCHES = ("fragment", "oracle", "temoins", "compilation", "interpreteur", "machine", "noyau")
CODES = {"conforme": 0, "ecart": 1, "refuse": 2, "impossible": 3}
VERDICTS = {"conforme": "CONFORME", "ecart": "ÉCART", "refuse": "EXPORT REFUSÉ", "impossible": "ESSAI IMPOSSIBLE"}
PROVENANCES = {
    "temoin": "fragment écrit à la main, d'après l'export",
    "modele-local": "fragment généré par un modèle local, d'après l'export. Rien ne le prouve ici : recouper son "
                    "empreinte avec le journal de génération",
}
MOTIFS = {
    **banc.LIBELLES,
    "attendu_faux": "la réponse attendue n'est pas celle de l'oracle",
    "bytecode_different": "nova et le témoin ne produisent pas le même bytecode",
    "cout_different": "le nombre d'étapes n'est pas celui du témoin",
    "trop_grand": "le programme ne tient pas dans l'image",
    "autre_programme": "le noyau a lu un autre programme",
    "arret_du_programme": "le programme s'est arrêté dans le noyau",
    "arret_du_noyau": "le noyau s'est arrêté",
    "trace_differente": "le noyau a écrit autre chose que prévu",
}

# Mots du rapport, écrits sans accent, tels qu'on les montre à une personne.
LISIBLE = {
    "temoin": "témoin", "reference": "référence", "temoins": "témoins Python", "interpreteur": "interpréteur",
    "machine": "machine virtuelle", "ecart": "écart", "non execute": "non exécuté", "non verifie": "non vérifié",
}

# Ce que contient le contrat, tel qu'un export l'apporterait.
TEMOIN = b"""{
  "version": 1,
  "id": "somme-de-1-a-n",
  "origine": "temoin",
  "modele": null,
  "fragment": "print(n * (n + 1) / 2);",
  "budget": 4000,
  "cas": [
    {"n": 0, "attendu": "0"},
    {"n": 1, "attendu": "1"},
    {"n": 4, "attendu": "10"},
    {"n": 100, "attendu": "5050"}
  ]
}
"""
# Calculs directs, pour ne pas s'en remettre à la seule règle du banc.
DIRECTS = {"somme-de-1-a-n": lambda n: sum(range(n + 1))}


class Refus(Exception):
    """Export que l'on n'exploite pas, ou exports que l'on ne rapproche pas."""


class Impossible(Exception):
    """L'essai n'a pas pu avoir lieu. Le fragment n'est pas en cause."""


class Cas(NamedTuple):
    n: int
    attendu: str


class Export(NamedTuple):
    id: str
    origine: str
    modele: Optional[str]
    fragment: bytes
    budget: int
    cas: tuple
    sha256: str  # du fichier reçu


class Ecart(NamedTuple):
    couche: str
    n: Optional[int]  # aucun si toutes les entrées sont en cause
    motif: str
    attendu: str
    obtenu: str


class Reponse(NamedTuple):
    """Ce que nova fait d'un source. Sans bytecode, il l'a refusé."""
    fichier: Optional[bytes]
    interprete: tuple  # code d'erreur ou « ok », puis affichages
    machine: tuple
    etapes: Optional[int]  # aucune si les deux moteurs ne finissent pas normalement, au même coût


class Systeme(NamedTuple):
    """De quoi démarrer une machine, et ce qui l'identifie."""
    qemu: list
    micrologiciel: list
    fichiers: dict
    identite: dict
    essayer: Callable = demarrer.essayer


# --- Lecture d'un export ---

def exiger(vrai, motif):
    if not vrai:
        raise Refus(motif)


def est_entier(valeur, minimum, maximum):
    """Pour Python, true est aussi un entier. Pas ici."""
    return type(valeur) is int and minimum <= valeur <= maximum


def sans_doublon(paires):
    exiger(len(dict(paires)) == len(paires), "une clé y est écrite deux fois")
    return dict(paires)


def sans_constante(nom):
    raise Refus("%s n'est pas un nombre JSON" % nom)


def verifier_champs(objet, champs, quoi):
    exiger(isinstance(objet, dict) and set(objet) == set(champs), "%s doit avoir exactement ces champs : %s" % (
        quoi, ", ".join(champs)))


def lire_export(octets):
    """Contrôle un export en entier, sans rien lancer. Lève Refus au premier défaut."""
    exiger(len(octets) <= OCTETS_EXPORT, "il dépasse %d octets" % OCTETS_EXPORT)
    try:
        contenu = json.loads(octets.decode("utf-8"), object_pairs_hook=sans_doublon, parse_constant=sans_constante)
    except (ValueError, RecursionError):  # comprend une suite d'octets qui n'est pas de l'UTF-8
        raise Refus("ce n'est pas du JSON en UTF-8, sans marque d'ordre") from None
    champs = ("version", "id", "origine", "modele", "fragment", "budget", "cas")
    verifier_champs(contenu, champs, "l'export")
    version, identifiant, origine, modele, fragment, budget, cas = (contenu[champ] for champ in champs)
    exiger(est_entier(version, 1, 1), "seule la version 1 est connue")
    exiger(isinstance(identifiant, str) and re.fullmatch("[a-z0-9-]{1,64}", identifiant),
           "id doit avoir de 1 à 64 minuscules, chiffres ou tirets")
    exiger(isinstance(origine, str) and origine in PROVENANCES, "origine doit être %s" % " ou ".join(PROVENANCES))
    if origine == "temoin":
        exiger(modele is None, "modele doit être null pour un témoin")
    else:
        exiger(isinstance(modele, str) and len(modele) <= 160 and modele.isprintable() and modele.strip(),
               "modele doit nommer le modèle local, en 160 caractères au plus")
    exiger(isinstance(fragment, str), "fragment doit être un texte")
    try:
        fragment = fragment.encode("utf-8")
    except UnicodeEncodeError:  # JSON sait écrire une moitié de caractère, pas UTF-8
        raise Refus("fragment contient un caractère incomplet") from None
    exiger(len(fragment) <= OCTETS_FRAGMENT, "fragment dépasse %d octets" % OCTETS_FRAGMENT)
    exiger(est_entier(budget, 1, BUDGET_MAX), "budget doit être un entier de 1 à %d" % BUDGET_MAX)
    exiger(isinstance(cas, list) and 3 <= len(cas) <= 8, "il faut de 3 à 8 cas")
    for un in cas:
        verifier_champs(un, Cas._fields, "un cas")
        exiger(est_entier(un["n"], 0, N_MAX), "n doit être un entier de 0 à %d" % N_MAX)
        attendu = un["attendu"]
        exiger(isinstance(attendu, str) and re.fullmatch("0|-?[1-9][0-9]{0,18}", attendu)
               and -2**63 <= int(attendu) < 2**63, "attendu doit être un entier de 64 bits, écrit en décimal")
    exiger(len({un["n"] for un in cas}) == len(cas), "la même entrée y est deux fois")
    return Export(identifiant, origine, modele, fragment, budget, tuple(Cas(**un) for un in cas), sha256(octets))


def lire_fichier(chemin):
    """Octets d'un export, un de trop au plus : cela suffit pour le refuser."""
    if not Path(chemin).is_file():
        raise Impossible("fichier absent")
    try:
        with open(str(chemin), "rb") as fichier:
            return fichier.read(OCTETS_EXPORT + 1)
    except OSError as erreur:
        raise Impossible("fichier illisible, %s" % erreur.strerror)


def interroger_oracle(export):
    """Écarts avec les réponses calculées ici, sans NOVA. None si l'exercice est inconnu de ce dépôt."""
    exercice = banc.lire_exercices()[1].get(export.id)
    if exercice is None:
        return None
    entrees = exercice["entrees"]
    exiger([entree["nom"] for entree in entrees] == ["n"], "cet exercice n'a pas n pour seule entrée")
    exiger(all(entrees[0]["min"] <= cas.n <= entrees[0]["max"] for cas in export.cas), "n sort des bornes de l'exercice")
    exiger(export.budget <= exercice["etapes"], "budget dépasse celui de l'exercice")
    ecarts = []
    for cas in export.cas:
        justes = [banc.ecrire(valeur) for valeur in banc.REGLES[export.id](cas.n)]
        direct = str(DIRECTS[export.id](cas.n)) if export.id in DIRECTS else cas.attendu
        if [cas.attendu] != justes or direct != cas.attendu:
            ecarts.append(Ecart("oracle", cas.n, "attendu_faux", " ".join(justes), cas.attendu))
    return ecarts


def refuser_fragment(export):
    """Refus prononcé d'après le seul texte : (motif, erreur située dans le fragment), ou None.

    Un import se reconnaît à son mot, avant qu'un module soit cherché. Les autres règles sont celles du
    langage, où une entrée déclarée ne se déclare plus et ne se modifie pas.
    """
    texte = export.fragment.decode("utf-8")
    with contextlib.suppress(Erreur):  # un texte mal écrit est refusé juste après
        for genre, mot, debut, _ in nova1.decouper(texte, nova3.JETON, nova3.lire_texte):
            if (genre, mot) == ("mot", "import"):
                return "invalide", "N307 en " + situer(texte, debut)
    entrees = {"n": export.cas[0].n}
    declaration, _ = banc.declarer(entrees)
    code, position = nova4.evaluer(declaration + export.fragment, budget=0)[:2]  # rien n'est calculé
    if code[0] != "N":
        return None
    ligne, colonne = map(int, position.split(":"))
    position = "%d:%d" % (ligne - 1, colonne)  # le fragment commence à la deuxième ligne
    redeclare = code == "N402" and banc.mot_place(export.fragment, position) in entrees
    return "redeclaration" if redeclare else "invalide", "%s en %s" % (code, position)


# --- Suivi d'un export ---

class Suivi:
    """Un export pendant son épreuve. `bilan` est sa part du rapport, juste à tout moment."""

    def __init__(self, role, export, dossier):
        self.export, self.dossier, self.fichiers, self.ecarts, self.sorties = export, dossier, [], [], set()
        exercice = banc.lire_exercices()[1].get(export.id)
        self.bilan = {
            "role": role, "id": export.id, "export_sha256": export.sha256,
            "provenance": {"origine_declaree": export.origine, "modele_declare": export.modele,
                           "niveau": PROVENANCES[export.origine], "generation_prouvee": False},
            "epreuve_sha256": sha256(json.dumps(epreuve(export)).encode("ascii")),
            # Le contrat ne transmet pas la consigne. Celle d'un exercice inconnu d'ici reste à recouper.
            "consigne_sha256": sha256(exercice["consigne"].encode("utf-8")) if exercice else None,
            "budget": export.budget,
            "fragment": {"sha256": sha256(export.fragment), "octets": len(export.fragment)},
            "couches": dict.fromkeys(COUCHES, "non execute"), "cas": [], "ecarts": 0, "premier_ecart": None}

    def conclure(self, couche, ecarts, verdict="conforme"):
        """Range le résultat d'une couche. Ses écarts l'emportent sur le verdict proposé."""
        self.ecarts += ecarts
        self.bilan["couches"][couche] = "ecart" if ecarts else verdict
        self.bilan["ecarts"] = len(self.ecarts)
        if self.ecarts:
            self.bilan["premier_ecart"] = {**self.ecarts[0]._asdict(), "explication": MOTIFS[self.ecarts[0].motif]}


def epreuve(export):
    """Ce que deux fragments doivent partager pour être rapprochés."""
    return [export.id, export.budget, sorted(export.cas)]


def controler(role, export, dossier):
    """Contrôles qui ne lancent rien : les réponses attendues, puis le fragment."""
    ecarts_oracle, refus = interroger_oracle(export), refuser_fragment(export)
    suivi = Suivi(role, export, dossier)
    suivi.conclure("fragment", [Ecart("fragment", None, refus[0], "un fragment que NOVA accepte", refus[1])] if refus else [])
    suivi.conclure("oracle", ecarts_oracle or [], "non verifie" if ecarts_oracle is None else "conforme")
    return suivi


# --- Sur le PC ---

def interroger_temoins(source, budget):
    """Les deux témoins Python, arbre puis bytecode. Renvoie (code, sortie, étapes) et le fichier compilé."""
    arbre, fichier = nova4.evaluer(source, budget=budget), nvc.compiler(source)
    machine = nvc.executer(fichier, budget)
    if (arbre[0], *arbre[2:]) != (machine[0], *machine[2:]):
        raise Impossible("les deux témoins Python ne s'accordent pas")
    return (machine[0], *machine[2:]), fichier


def lancer(binaire, *arguments):
    """Lance nova, borné en durée et en sortie. Renvoie (code de retour, sortie, erreurs) en octets."""
    try:
        processus = subprocess.Popen([str(binaire), *map(str, arguments)], stdin=subprocess.DEVNULL,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    except OSError as erreur:
        raise Impossible("nova ne se lance pas : %s" % erreur.strerror)
    trop_long = threading.Event()

    def interrompre():
        trop_long.set()
        processus.kill()

    def lire(flux):
        octets = flux.read(SORTIE_MAX + 1)
        if len(octets) > SORTIE_MAX:
            processus.kill()
        return octets

    minuteur = threading.Timer(DELAI_NOVA, interrompre)
    minuteur.start()
    with processus:
        try:
            with ThreadPoolExecutor(2) as lecteurs:
                sortie, erreurs = lecteurs.map(lire, (processus.stdout, processus.stderr))
            retour = processus.wait()
        finally:
            minuteur.cancel()
    if max(len(sortie), len(erreurs)) > SORTIE_MAX:
        raise Impossible("nova écrit plus de %d octets" % SORTIE_MAX)
    if trop_long.is_set():
        raise Impossible("nova n'a pas fini en %d secondes" % DELAI_NOVA)
    return retour, sortie, erreurs


def comprendre(retour, sortie, erreurs):
    """Code d'erreur et affichages. Une réponse hors contrat est une panne, pas un verdict."""
    code = re.search(rb"erreur\[([NB]\d+)\]: ", erreurs)
    if retour == 0 and not erreurs:
        return "ok", sortie.decode("utf-8", "replace")
    if retour in (1, 4, 5) and code:
        return code.group(1).decode("ascii"), sortie.decode("utf-8", "replace")
    raise Impossible("nova répond hors de son contrat, code de retour %d" % retour)


def moteur_nova(binaire):
    """Vrai moteur. Le source est seul dans sa racine : aucun module n'y est à portée."""
    def repondre(dossier, source, budget):
        racine, bytecode = dossier / "racine", dossier / "programme.nvc"
        racine.mkdir(parents=True)
        principal = racine / nvc.PRINCIPAL
        principal.write_bytes(source)
        racine, budget = ("--root", racine), ("--budget", budget)
        code, _ = comprendre(*lancer(binaire, "compile", *racine, principal, bytecode))
        if code != "ok":
            return Reponse(None, (code, ""), (code, ""), None)
        interprete = comprendre(*lancer(binaire, "run", *budget, *racine, principal))
        machine = comprendre(*lancer(binaire, "exec", *budget, bytecode))
        retour, compte_rendu, _ = lancer(binaire, "compare", *budget, *racine, principal, bytecode)
        if retour not in (0, 6):
            raise Impossible("nova compare répond hors de son contrat, code de retour %d" % retour)
        fin = re.search(r"^Arrêt : fin normale après (\d+) étapes?\.$", compte_rendu.decode("utf-8", "replace"), re.M)
        return Reponse(bytecode.read_bytes(), interprete, machine, int(fin.group(1)) if fin and retour == 0 else None)
    return repondre


def comparer(couche, cas, code, sortie):
    """Écart d'un moteur avec la réponse attendue. Une seule sortie convient, au caractère près."""
    if (code, sortie) == ("ok", cas.attendu + "\n"):
        return []
    motif = banc.juger(code, sortie.split("\n")[:-1], [int(cas.attendu)])
    return [Ecart(couche, cas.n, "sortie_fausse" if motif == "accepte" else motif, cas.attendu, montrer(code, sortie))]


def eprouver_cas(export, cas, moteur, dossier):
    """Joue une entrée sur le PC. Renvoie sa fiche, la réponse de nova et les écarts."""
    declaration, preparation = banc.declarer({"n": cas.n})
    source, budget = declaration + export.fragment, export.budget + preparation
    (code, sortie, etapes), fichier = interroger_temoins(source, budget)
    reponse = moteur(dossier, source, budget)
    ecarts = comparer("temoins", cas, code, sortie)
    if reponse.fichier is None:
        ecarts.append(Ecart("compilation", cas.n, "invalide", "accepté par le témoin", reponse.machine[0]))
    else:
        if reponse.fichier != fichier:
            ecarts.append(Ecart("compilation", cas.n, "bytecode_different", sha256(fichier), sha256(reponse.fichier)))
        ecarts += comparer("interpreteur", cas, *reponse.interprete) + comparer("machine", cas, *reponse.machine)
        if code == "ok" and reponse.etapes != etapes:
            ecarts.append(Ecart("machine", cas.n, "cout_different", str(etapes),
                                str(reponse.etapes or "les deux moteurs ne s'accordent pas")))
    return {
        "n": cas.n, "attendu": cas.attendu, "obtenu_sur_pc": montrer(*reponse.machine), "source_sha256": sha256(source),
        "bytecode": reponse.fichier and {
            "sha256": sha256(reponse.fichier), "crc32": "%08X" % zlib.crc32(reponse.fichier[:-4]), "octets": len(reponse.fichier)},
        "etapes": {"total": etapes, "preparation": preparation, "fragment": etapes - preparation},
        "noyau": {"verdict": "non lancé"}}, reponse, ecarts


def eprouver_sur_pc(suivi, moteur):
    """Joue toutes les entrées, même après un écart."""
    suivi.dossier.mkdir()
    ecarts = []
    for rang, cas in enumerate(suivi.export.cas, 1):
        fiche, reponse, nouveaux = eprouver_cas(suivi.export, cas, moteur, suivi.dossier / ("cas-%d" % rang))
        suivi.bilan["cas"].append(fiche)
        suivi.fichiers.append(reponse.fichier)
        suivi.sorties.add(reponse.machine)
        ecarts += nouveaux
    if len(suivi.sorties) == 1:  # comme le banc : faux, et partout pareil
        ecarts = [ecart._replace(motif="constante") if ecart.motif == "sortie_fausse" else ecart for ecart in ecarts]
    for couche in "temoins", "compilation", "interpreteur", "machine":
        suivi.conclure(couche, [ecart for ecart in ecarts if ecart.couche == couche])


# --- Dans le noyau ---

def installer(choix_qemu):
    """Construit le noyau et trouve QEMU. Lève Impossible s'il manque quelque chose."""
    try:
        qemu, micrologiciel = demarrer.trouver_qemu(choix_qemu)
        image.exiger_cible(image.CIBLE_UEFI)
        systeme = image.compiler(image.CIBLE_UEFI, "epreuve-eve")
        version = subprocess.run([str(qemu), "--version"], stdout=subprocess.PIPE, timeout=20).stdout
        programme = micrologiciel[0].read_bytes()
    except subprocess.SubprocessError:  # la commande citée contient des chemins de ce PC
        raise Impossible("la construction du noyau a échoué, voir docs/VALIDATION_MAISON.md, V-06") from None
    except (OSError, ValueError) as erreur:
        raise Impossible(getattr(erreur, "strerror", None) or str(erreur)) from None
    return Systeme([qemu], micrologiciel, systeme.fichiers(), {
        "noyau_sha256": sha256(systeme.noyau), "executeur_sha256": sha256(systeme.executeur),
        "qemu": version.decode("utf-8", "replace").split("\n")[0].strip(), "micrologiciel_sha256": sha256(programme)})


def depouiller(lignes):
    """Sépare la sortie du programme des messages du noyau, d'après leur place : un programme peut écrire
    les mêmes mots. La dernière ligne « ORIGIN programme » est celle du noyau."""
    corps = lignes[len(demarrer.DEBUT):]
    annonces = [rang for rang, ligne in enumerate(corps) if ligne.startswith("ORIGIN programme ")]
    if len(annonces) < 2 or annonces[0] != 0:
        return {"crc32": None, "sortie": None, "fin": None, "etapes": None}
    fin = corps[annonces[-1]][len("ORIGIN programme "):]
    etapes = re.fullmatch(r"fini (\d+) etapes", fin)
    return {"crc32": corps[0].split(" ")[2], "sortie": corps[1:annonces[-1]], "fin": fin,
            "etapes": int(etapes.group(1)) if etapes else None}


def expliquer(vu, fiche, lignes, attendues):
    """Motif d'une trace qui n'est pas celle prévue, puis ce qui était attendu et ce qui a été lu."""
    if vu["fin"] is None:
        return "trace_differente", "la trace prévue", (demarrer.differences(lignes, attendues) or ["rien"])[0]
    if vu["crc32"] != fiche["bytecode"]["crc32"]:
        return "autre_programme", fiche["bytecode"]["crc32"], vu["crc32"]
    if vu["etapes"] is None:
        return "arret_du_programme", "une fin normale", vu["fin"]
    motif = banc.juger("ok", vu["sortie"], [int(fiche["attendu"])])
    if motif != "accepte":
        return motif, fiche["attendu"], " puis ".join(vu["sortie"]) or "rien"
    return "cout_different", str(fiche["etapes"]["total"]), str(vu["etapes"])


def demarrer_cas(suivi, rang, systeme, delai):
    """Démarre une image neuve avec le bytecode déjà exécuté sur le PC. Renvoie un écart, une panne et une durée."""
    fiche, fichier = suivi.bilan["cas"][rang], suivi.fichiers[rang]
    volume = suivi.dossier / ("cas-%d.img" % (rang + 1))

    def constater(motif, attendu, obtenu):
        return Ecart("noyau", fiche["n"], motif, attendu, couper(obtenu))

    try:
        volume.write_bytes(image.ecrire_volume({**systeme.fichiers, image.PROGRAMME: fichier}))
    except ValueError as erreur:
        return constater("trop_grand", "une place dans l'image", "%d octets, %s" % (len(fichier), erreur)), None, None
    if image.lire_volume(volume.read_bytes())[image.PROGRAMME] != fichier:
        return None, "n = %d, l'image ne contient pas le bytecode exécuté sur le PC" % fiche["n"], None
    attendues = integration.trace_attendue(fichier, "ok", "-", fiche["attendu"] + "\n")
    essai = systeme.essayer(systeme.qemu, systeme.micrologiciel, volume, delai, suivi.dossier, attendues)
    trace = essai.dossier / "trace.txt"
    lignes = demarrer.lignes_noyau(trace.read_bytes()) if trace.is_file() else []
    vu = depouiller(lignes)
    montrees = None if vu["sortie"] is None else [couper(ligne) for ligne in vu["sortie"][:10]]
    fiche["noyau"] = {"verdict": essai.verdict, **vu, "sortie": montrees, "fin": vu["fin"] and couper(vu["fin"])}
    duree = round(essai.duree, 1)
    if essai.verdict == demarrer.REUSSI:
        volume.unlink()
        demarrer.alleger(essai.dossier)
        return None, None, duree
    if essai.verdict in (demarrer.PANIQUE, demarrer.FAUTE):
        return constater("arret_du_noyau", "une fin normale", lignes[-1]), None, duree
    if essai.verdict == demarrer.INCORRECTE and any(ligne.startswith("ORIGIN noyau") for ligne in lignes):
        return constater(*expliquer(vu, fiche, lignes, attendues)), None, duree
    panne = "le noyau n'a pas démarré" if essai.verdict == demarrer.INCORRECTE else essai.verdict.lower()
    return None, "n = %d, %s, trace gardée dans %s" % (fiche["n"], panne, essai.dossier.name), duree


def eprouver_dans_le_noyau(suivis, preparer_systeme, delai, rapport):
    """Une image neuve par entrée. Une panne de QEMU n'est jamais comptée contre le fragment."""
    debut = time.monotonic()
    systeme = preparer_systeme()
    rapport["systeme"] = systeme.identite
    rapport["temps_reel"]["construction_s"] = round(time.monotonic() - debut, 1)
    tours = [(suivi, rang) for suivi in suivis for rang in range(len(suivi.fichiers))]
    with ThreadPoolExecutor(3) as ensemble:
        faits = list(ensemble.map(lambda tour: demarrer_cas(*tour, systeme, delai), tours))
    for suivi in suivis:
        siens = [fait for (autre, _), fait in zip(tours, faits) if autre is suivi]
        pannes = [panne for _, panne, _ in siens if panne]
        rapport["erreurs"] += pannes
        suivi.conclure("noyau", [ecart for ecart, _, _ in siens if ecart], "impossible" if pannes else "conforme")
    rapport["temps_reel"]["demarrages_s"] = [duree for _, _, duree in faits if duree is not None]


# --- Rapport ---

def sha256(octets):
    return hashlib.sha256(octets).hexdigest()


def couper(texte):
    """Texte montré à une personne : une ligne courte, sans signe de commande."""
    texte = "".join(signe if signe.isprintable() else "?" for signe in texte)
    return texte if len(texte) <= 200 else texte[:200] + "…"


def montrer(code, sortie):
    lignes = sortie.split("\n")[:-1]
    texte = " puis ".join(lignes[:3]) + (" puis…" if len(lignes) > 3 else "") or "rien"
    return couper(texte if code == "ok" else "%s, puis erreur %s" % (texte, code))


def exiger_meme_epreuve(reference, variante):
    for quoi, une, autre in zip(("l'exercice diffère", "le budget diffère", "les entrées ou leurs réponses diffèrent"),
                                epreuve(reference), epreuve(variante)):
        exiger(une == autre, "les deux exports ne se comparent pas, " + quoi)


def rapprocher(reference, variante):
    """Coûts et tailles de deux fragments justes. Des étapes ne disent rien d'une durée."""
    def paire(lire):
        une, autre = lire(reference), lire(variante)
        return {"reference": une, "variante": autre, "difference": autre - une}

    def etapes(bilan):
        return {fiche["n"]: fiche["etapes"]["fragment"] for fiche in bilan["cas"]}

    par_entree = [{"n": n, **paire(lambda bilan, n=n: etapes(bilan)[n])} for n in sorted(etapes(reference))]
    tailles = {"octets_du_fragment": paire(lambda bilan: bilan["fragment"]["octets"]),
               "octets_du_bytecode": paire(lambda bilan: max(fiche["bytecode"]["octets"] for fiche in bilan["cas"]))}
    exces = ["%d étapes de plus pour n = %d" % (une["difference"], une["n"]) for une in par_entree if une["difference"] > 0]
    exces += ["%d %s de plus" % (taille["difference"], nom.replace("_", " ")) for nom, taille in tailles.items()
              if taille["difference"] > 0]
    return {"meme_fragment": reference["fragment"]["sha256"] == variante["fragment"]["sha256"],
            "etapes_du_fragment": par_entree, "total_des_etapes": paire(lambda bilan: sum(etapes(bilan).values())),
            **tailles, "exces_de_la_variante": exces,
            "non_verifie": ["la durée du calcul, sur le PC comme dans le noyau", "les entrées qui ne sont pas dans l'export"]
            + ([] if reference["consigne_sha256"] else ["la consigne, que les exports ne transmettent pas"])}


@functools.lru_cache(maxsize=None)
def identifier_base():
    """Commit présent, et si le code a changé depuis. Inconnus sans Git."""
    def git(*arguments):
        return subprocess.run(["git", *arguments], cwd=str(RACINE), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                              check=True, timeout=20).stdout.decode("utf-8", "replace").strip()
    try:
        return {"commit": git("rev-parse", "HEAD"), "modifie": bool(git("status", "--porcelain", "--", *SUIVIS))}
    except (OSError, subprocess.SubprocessError):
        return {"commit": None, "modifie": None}


def recevoir_exports(chemins, inclus, dossier):
    """Copie les exports, puis les contrôle. Rien n'est encore lancé."""
    roles = ("temoin",) if not chemins else ("candidat",) if len(chemins) == 1 else ("reference", "variante")
    suivis = []
    for numero, role in enumerate(roles, 1):
        copie = dossier / ("export-%d.json" % numero)
        try:
            copie.write_bytes(lire_fichier(chemins[numero - 1]) if chemins else inclus)
            suivis.append(controler(role, lire_export(copie.read_bytes()), dossier / str(numero)))
        except (Refus, Impossible) as arret:
            raise type(arret)("%s : %s" % (LISIBLE.get(role, role), arret)) from None
    if len(suivis) == 2:
        exiger_meme_epreuve(*(suivi.export for suivi in suivis))
    return suivis


def jouer(chemins, moteur, preparer_systeme, delai, identite=None, inclus=TEMOIN):
    """L'épreuve entière. Renvoie le rapport et le dossier où il est écrit."""
    ESSAIS.mkdir(parents=True, exist_ok=True)
    dossier = Path(tempfile.mkdtemp(prefix=time.strftime("%Y%m%d-%H%M%S-"), dir=str(ESSAIS)))
    rapport = {
        "version": 1, "experience": dossier.name, "verdict": "conforme", "base": None, "moteur": identite, "systeme": None,
        "limites": {"octets_de_l_export": OCTETS_EXPORT, "octets_du_fragment": OCTETS_FRAGMENT,
                    "etapes_du_noyau": BUDGET_NOYAU, "secondes_du_noyau": SECONDES_NOYAU, "secondes_par_machine": delai},
        "exports": [], "rapprochement": None, "erreurs": [],
        "temps_reel": {"construction_s": None, "demarrages_s": [],
                       "remarque": "De l'allumage à l'arrêt de QEMU. Ce n'est pas la durée du calcul."}}
    try:
        suivis = recevoir_exports(chemins, inclus, dossier)
        rapport["exports"] = [suivi.bilan for suivi in suivis]
        rapport["base"] = identifier_base()
        for suivi in suivis:
            if suivi.bilan["couches"]["fragment"] == "conforme":
                eprouver_sur_pc(suivi, moteur)
        # Un fragment déjà refusé sur le PC ne vaut pas un démarrage.
        justes = [suivi for suivi in suivis if not suivi.ecarts]
        if justes:
            eprouver_dans_le_noyau(justes, preparer_systeme, delai, rapport)
        if any(suivi.ecarts for suivi in suivis):
            rapport["verdict"] = "ecart"
        elif rapport["erreurs"]:
            rapport["verdict"] = "impossible"
        elif len(suivis) == 2:
            rapport["rapprochement"] = rapprocher(*rapport["exports"])
    except (Refus, Impossible) as arret:
        rapport["verdict"] = "refuse" if isinstance(arret, Refus) else "impossible"
        rapport["erreurs"].append(couper(str(arret)))
    texte = json.dumps(rapport, indent=2)
    assert len(texte) <= OCTETS_RAPPORT, "rapport trop long"
    (dossier / "rapport.json").write_text(texte + "\n", encoding="ascii")
    return rapport, dossier


def aligner(lignes):
    """Tableau dont chaque colonne a la largeur de son plus long texte."""
    lignes = [[str(case) for case in ligne] for ligne in lignes]
    largeurs = [max(map(len, colonne)) for colonne in zip(*lignes)]
    return ["  " + "  ".join(case.rjust(largeur) for case, largeur in zip(ligne, largeurs)) for ligne in lignes]


def afficher_export(bilan):
    def lisible(mot):
        return LISIBLE.get(mot, mot)

    fragment, ecart, modele = bilan["fragment"], bilan["premier_ecart"], bilan["provenance"]["modele_declare"]
    print("%s, %s. Fragment de %d octets, SHA-256 %s" % (
        lisible(bilan["role"]).capitalize(), bilan["id"], fragment["octets"], fragment["sha256"]))
    print("Provenance : %s.%s" % (bilan["provenance"]["niveau"], " Modèle annoncé : %s." % modele if modele else ""))
    if bilan["cas"]:
        lignes = [("n", "attendu", "PC", "ORIGIN OS", "étapes", "sans préparation", "bytecode")]
        for fiche in bilan["cas"]:
            etapes = fiche["etapes"]
            lignes.append((fiche["n"], fiche["attendu"], fiche["obtenu_sur_pc"], " puis ".join(fiche["noyau"].get("sortie") or "-"),
                           etapes["total"], etapes["fragment"], fiche["bytecode"]["crc32"] if fiche["bytecode"] else "-"))
        print("\n".join(["", *aligner(lignes), ""]))
    print("Contrôles. %s." % ", ".join("%s : %s" % (lisible(couche), lisible(verdict))
                                       for couche, verdict in bilan["couches"].items()))
    if bilan["couches"]["oracle"] == "non verifie":
        print("Ce dépôt ne connaît pas l'exercice : les réponses attendues sont celles de l'export.")
    if ecart:
        print("ÉCART, %s%s : %s. Attendu : %s. Obtenu : %s." % (
            lisible(ecart["couche"]), "" if ecart["n"] is None else ", n = %d" % ecart["n"], ecart["explication"],
            ecart["attendu"], ecart["obtenu"]))
    print()


def afficher_rapprochement(rapprochement):
    def ligne(nom, paire):
        return nom, paire["reference"], paire["variante"], paire["difference"]

    print("\n".join(aligner([
        ("étapes du fragment", "référence", "variante", "différence"),
        *(ligne("n = %d" % une["n"], une) for une in rapprochement["etapes_du_fragment"]),
        ligne("total", rapprochement["total_des_etapes"]),
        *(ligne(nom.replace("_", " "), rapprochement[nom]) for nom in ("octets_du_fragment", "octets_du_bytecode"))])))
    if rapprochement["meme_fragment"]:
        print("Les deux fragments sont identiques : il n'y a pas de variante.")
    print("Excès de la variante : %s." % (", ".join(rapprochement["exces_de_la_variante"]) or "aucun"))
    print("Non vérifié : %s.\n" % " ; ".join(rapprochement["non_verifie"]))


def afficher(rapport, dossier):
    """Montre le rapport, et rien d'autre que ce qu'il contient."""
    for bilan in rapport["exports"]:
        afficher_export(bilan)
    if rapport["rapprochement"]:
        afficher_rapprochement(rapport["rapprochement"])
    if any(bilan["couches"]["noyau"] != "non execute" for bilan in rapport["exports"]):
        print("Budget de l'exercice : %d étapes sans la préparation, vérifié sur le PC. Le noyau en accorde %d à tout "
              "programme." % (rapport["exports"][0]["budget"], BUDGET_NOYAU))
    for erreur in rapport["erreurs"]:
        print("%s : %s." % ("REFUS" if rapport["verdict"] == "refuse" else "PANNE", erreur))
    print("Épreuve d'EVE : %s, %d fragment(s), %d démarrage(s), %d écart(s). Rapport : %s" % (
        VERDICTS[rapport["verdict"]], len(rapport["exports"]), len(rapport["temps_reel"]["demarrages_s"]),
        sum(bilan["ecarts"] for bilan in rapport["exports"]),
        (dossier / "rapport.json").relative_to(RACINE) if RACINE in dossier.parents else "rapport.json"))


# --- Épreuve de l'outil ---

def exporter(**changements):
    """Le témoin du contrat, avec d'autres valeurs. `...` retire un champ."""
    contenu = {**json.loads(TEMOIN.decode("ascii")), **changements}
    return json.dumps({nom: valeur for nom, valeur in contenu.items() if valeur is not ...}).encode("utf-8")


def cas_de(*valeurs, calcul=DIRECTS["somme-de-1-a-n"]):
    return [{"n": n, "attendu": str(calcul(n))} for n in valeurs]


# Le plus long bytecode qu'un fragment admis puisse demander, à notre connaissance : deux pages de mémoire.
PLUS_LONG = "print(n" + "+-0" * 163 + "+0);"
BORNES = exporter(id="plus-long-fragment", fragment=PLUS_LONG, cas=cas_de(0, 1, 100, calcul=int))


def exports_refuses():
    """(nom, octets). Aucun ne doit lancer quoi que ce soit."""
    texte = TEMOIN.decode("ascii")
    premier = '{"n": 0, "attendu": "0"}'

    def avec(**changements):
        return exporter(cas=[{"n": 0, "attendu": "0", **changements}, *cas_de(1, 4)])

    return [
        ("vide", b""),
        ("trop gros", TEMOIN + b" " * (OCTETS_EXPORT + 1 - len(TEMOIN))),
        ("pas de l'UTF-8", TEMOIN.replace(b"print", b"\xff")),
        ("marque d'ordre", b"\xef\xbb\xbf" + TEMOIN),
        ("JSON coupé", TEMOIN[:-3]),
        ("deux documents", TEMOIN + TEMOIN),
        ("imbrication sans fin", b"[" * OCTETS_EXPORT),
        ("un tableau", b"[]"),
        ("clé en double", texte.replace('"budget": 4000', '"budget": 1, "budget": 4000').encode()),
        ("clé en double dans un cas", texte.replace(premier, '{"n": 0, "n": 0, "attendu": "0"}').encode()),
        ("champ en trop", exporter(commande="nova.exe")),
        ("champ absent", exporter(budget=...)),
        ("version future", exporter(version=2)),
        ("version booléenne", exporter(version=True)),
        ("id en majuscules", exporter(id="Somme")),
        ("id qui remonte un dossier", exporter(id="../eve")),
        ("id vide", exporter(id="")),
        ("id trop long", exporter(id="a" * 65)),
        ("origine inconnue", exporter(origine="modele")),
        ("modèle sans nom", exporter(origine="modele-local")),
        ("modèle au nom vide", exporter(origine="modele-local", modele=" ")),
        ("modèle au nom trop long", exporter(origine="modele-local", modele="m" * 161)),
        ("modèle qui efface l'écran", exporter(origine="modele-local", modele="m\x1b[2J")),
        ("témoin qui nomme un modèle", exporter(modele="m")),
        ("fragment absent", exporter(fragment=None)),
        ("fragment de 501 octets", exporter(fragment=PLUS_LONG + " ")),
        ("fragment de 251 accents", exporter(fragment="é" * 251)),
        ("demi-caractère", texte.replace("print", r"\ud83d").encode()),
        ("budget faux", exporter(budget="4000")),
        ("budget nul", exporter(budget=0)),
        ("budget trop grand", exporter(budget=4001)),
        ("budget booléen", exporter(budget=True)),
        ("budget à virgule", exporter(budget=4000.0)),
        ("budget infini", texte.replace("4000", "Infinity").encode()),
        ("aucun cas", exporter(cas=[])),
        ("deux cas", exporter(cas=cas_de(1, 4))),
        ("neuf cas", exporter(cas=cas_de(*range(9)))),
        ("n booléen", avec(n=True)),
        ("n négatif", avec(n=-1)),
        ("n trop grand", avec(n=101)),
        ("n en texte", avec(n="0")),
        ("deux fois la même entrée", exporter(cas=cas_de(1, 4, 4))),
        ("cas avec un champ en trop", avec(budget=1)),
        ("réponse en nombre", avec(attendu=0)),
        ("réponse vide", avec(attendu="")),
        ("réponse avec un zéro devant", avec(attendu="00")),
        ("réponse avec un signe plus", avec(attendu="+1")),
        ("zéro négatif", avec(attendu="-0")),
        ("réponse de deux lignes", avec(attendu="0\n0")),
        ("réponse finie par un retour", avec(attendu="0\n")),
        ("chiffres d'un autre alphabet", avec(attendu="٣")),
        ("réponse hors de 64 bits", avec(attendu=str(2**63))),
        ("exercice à deux entrées", exporter(id="perimetre")),
        ("entrée hors de l'exercice", exporter(id="factorielle", budget=1000, cas=cas_de(0, 1, 21))),
        ("budget au-delà de l'exercice", exporter(id="factorielle", cas=cas_de(0, 1, 2))),
    ]


# Fragment, puis refus attendu. Aucun de ceux-ci n'est exécuté.
FRAGMENTS_REFUSES = (
    ("import calculs.deploiement;\nprint(n);", "invalide", "N307 en 1:1"),
    ("print(n);\nif true { import a; }", "invalide", "N307 en 2:11"),
    ("let n = 5;\nprint(10);", "redeclaration", "N402 en 1:5"),
    ("if true { let mut n = 5; }", "redeclaration", "N402 en 1:19"),
    ("let a = 1;\nlet a = 2;", "invalide", "N402 en 2:5"),
    ("n = 5;\nprint(n);", "invalide", "N404 en 1:1"),
    ("fn f(n: int) -> int { return n; }\nprint(f(n));", "invalide", "N307 en 1:1"),
    ("print(m);", "invalide", "N401 en 1:7"),
    ("print(n", "invalide", "N302 en 1:8"),
    ("exit()", "invalide", "N302 en 1:5"),
    ('print("import a;);', "invalide", "N205 en 1:7"),
)
# Le mot « import » dans un texte ou un commentaire n'importe rien.
FRAGMENTS_LUS = ('print("import a;");', "// import a;\nprint(n);", "", "while true {}")

# Candidats du banc, joués sur les quatre entrées du témoin. Motifs prévus à la main.
SUR_LE_PC = {
    "exact": None, "exact-formule": None, "exact-a-rebours": None, "branche-morte": None,
    "constante": (0, "constante"), "exemples-seulement": (0, "sortie_fausse"), "un-de-moins": (1, "sortie_fausse"),
    "zero-oublie": (0, "sortie_fausse"), "mauvais-signe": (1, "sortie_fausse"),
    "affiche-chaque-total": (0, "sortie_manquante"), "boucle-sans-fin": (1, "budget"), "affiche-sans-fin": (0, "budget"),
    "trop-lent": (100, "budget"),
}
# Défaut du noyau de papier (outils/integration.py), puis motif qui doit en résulter.
NOYAUX_FAUTIFS = {
    "autre programme": "autre_programme", "valeur fausse": "sortie_fausse", "étapes fausses": "cout_different",
    "affichage répété": "sortie_superflue", "affichage tronqué": "sortie_manquante",
}
# Trace, secondes d'attente et code d'un faux QEMU. Aucune ne dit rien du fragment.
PANNES = {
    "QEMU en erreur": ("", 0, 1, "lancement impossible"), "machine muette": ("", 60, 0, "délai dépassé"),
    "noyau qui ne démarre pas": ("", 0, 0, "le noyau n'a pas démarré"),
}


def moteur_de_papier(defaut=""):
    """Répond comme nova, d'après les témoins, avec un défaut au choix."""
    def repondre(_, source, budget):
        (code, sortie, etapes), fichier = interroger_temoins(source, budget)
        juste, faux = (code, sortie), {"interpreteur": "43\n", "machine": "43\n", "ligne": sortie[:-1], "retour": sortie + "\r"}
        if defaut == "refus":
            return Reponse(None, ("N301", ""), ("N301", ""), None)
        return Reponse(integration.vieillir(fichier) if defaut == "bytecode" else fichier,
                       ("ok", faux[defaut]) if defaut in ("interpreteur", "ligne") else juste,
                       ("ok", faux[defaut]) if defaut in ("machine", "retour") else juste, etapes + (defaut == "cout"))
    return repondre


def eprouver():
    """Contrôle l'outil sans Rust ni QEMU. Renvoie les écarts et le nombre de situations."""
    ecarts, situations = [], 0

    def exiger_egal(nom, obtenu, attendu):
        nonlocal situations
        situations += 1
        if obtenu != attendu:
            ecarts.append("%s : %s au lieu de %s" % (nom, obtenu, attendu))

    # Les textes et les nombres repris ailleurs sont bien les mêmes.
    contrat = (RACINE / "docs" / "EPREUVE-EVE.md").read_text(encoding="utf-8")
    exiger_egal("exemple du contrat", re.search(r"```json\n(.*?)```", contrat, re.S).group(1).encode("utf-8"), TEMOIN)
    exiger_egal("première ligne", banc.declarer({"n": 4}), (b"let n = 4;\n", 2))
    limites = [re.search(motif, (RACINE / nom).read_text(encoding="utf-8")).group(1).replace("_", "") for nom, motif in (
        ("nova-vm/src/lib.rs", r"DEFAULT_BUDGET: u64 = ([\d_]+);"), ("kernel/src/program.rs", r"seconds: (\d+),"))]
    exiger_egal("limites du noyau", limites, [str(BUDGET_NOYAU), str(SECONDES_NOYAU)])
    fragments = {nom: fragment.decode("utf-8") for exercice, nom, _, fragment in banc.candidats_ecrits()
                 if exercice == "somme-de-1-a-n"}
    for nom, attendu in ("exact", 66660), ("exact-formule", 808):
        total = 0
        for n in range(N_MAX + 1):
            declaration, preparation = banc.declarer({"n": n})
            (code, sortie, etapes), _ = interroger_temoins(declaration + fragments[nom].encode("utf-8"), BUDGET_MAX + 2)
            total += etapes - preparation if (code, sortie) == ("ok", "%d\n" % sum(range(n + 1))) else 0
        exiger_egal("étapes de « %s » de 0 à 100" % nom, total, attendu)

    with tempfile.TemporaryDirectory() as temporaire, mock.patch.object(sys.modules[__name__], "ESSAIS", Path(temporaire)):
        base = Path(temporaire)

        def essayer(export, moteur=moteur_de_papier(), systeme=None, delai=60):
            """Une épreuve complète. Sans système, un démarrage serait une erreur de l'outil."""
            chemins = []
            for octets in export if isinstance(export, tuple) else (export,):
                chemins.append(Path(tempfile.mkdtemp(dir=temporaire), "export.json"))
                chemins[-1].write_bytes(octets)
            rapport, dossier = jouer(chemins, moteur, systeme or mock.Mock(side_effect=AssertionError("démarrage inutile")),
                                     delai)
            with contextlib.redirect_stdout(io.StringIO()) as montre:
                afficher(rapport, dossier)
            return rapport, montre.getvalue()

        def premier(rapport):
            ecart = rapport["exports"][0]["premier_ecart"]
            return rapport["verdict"], ecart and (ecart["couche"], ecart["n"], ecart["motif"])

        # Rien ne se lance avant que l'export soit accepté, puis que son fragment le soit.
        with mock.patch("subprocess.Popen", side_effect=AssertionError("processus lancé trop tôt")):
            for nom, octets in exports_refuses():
                rapport, _ = essayer(octets)
                exiger_egal("export refusé, " + nom, (rapport["verdict"], rapport["exports"]), ("refuse", []))
            for fragment, motif, erreur in FRAGMENTS_REFUSES:
                exiger_egal("fragment %r" % fragment, refuser_fragment(lire_export(exporter(fragment=fragment))), (motif, erreur))
            for fragment in FRAGMENTS_LUS:
                exiger_egal("fragment %r" % fragment, refuser_fragment(lire_export(exporter(fragment=fragment))), None)
            absent, _ = jouer([base / "absent.json"], None, None, 60)
            exiger_egal("export absent", absent["verdict"], "impossible")
        extremes = 2**63 - 1, -2**63, 0, -1, 1, 10, -10, 100
        lu = lire_export(exporter(id="a" * 64, origine="modele-local", modele="é" * 160, budget=1, fragment="é" * 250,
                                  cas=[{"n": n, "attendu": str(valeur)} for n, valeur in enumerate(extremes)]))
        exiger_egal("bornes du contrat", ([int(cas.attendu) for cas in lu.cas], len(lu.fragment)), (list(extremes), 500))

        # Sur le PC : les candidats du banc, puis un attendu faux, puis des moteurs fautifs.
        systemes = fabriquer_systemes(base)
        for nom, fragment in fragments.items():
            rapport, _ = essayer(exporter(fragment=fragment), systeme=None if SUR_LE_PC[nom] else systemes[""])
            prevu = SUR_LE_PC[nom]
            exiger_egal("candidat " + nom, premier(rapport), ("ecart", ("temoins", *prevu)) if prevu else ("conforme", None))
        faussee = [*cas_de(0, 1, 4), {"n": 100, "attendu": "5051"}]
        exiger_egal("attendu faux", premier(essayer(exporter(cas=faussee))[0]), ("ecart", ("oracle", 100, "attendu_faux")))
        rapport, _ = essayer(exporter(id="consigne-inconnue", cas=faussee))
        exiger_egal("attendu faux, oracle inconnu", (premier(rapport), rapport["exports"][0]["couches"]["oracle"]),
                    (("ecart", ("temoins", 100, "sortie_fausse")), "non verifie"))
        for defaut, couche, motif in (("refus", "compilation", "invalide"), ("bytecode", "compilation", "bytecode_different"),
                                      ("interpreteur", "interpreteur", "sortie_fausse"),
                                      ("machine", "machine", "constante"), ("cout", "machine", "cout_different"),
                                      ("ligne", "interpreteur", "sortie_manquante"), ("retour", "machine", "sortie_fausse")):
            exiger_egal("moteur fautif, " + defaut, premier(essayer(TEMOIN, moteur_de_papier(defaut))[0]),
                        ("ecart", (couche, 0, motif)))

        # Dans le noyau : juste, fautif, trop petit, ou jamais démarré. De vrais processus pour le premier et les pannes.
        rapport, montre = essayer(TEMOIN, systeme=systemes["processus"])
        faits = [(fiche["obtenu_sur_pc"], *fiche["noyau"]["sortie"], fiche["noyau"]["etapes"], fiche["etapes"]["fragment"],
                  fiche["noyau"]["crc32"] == fiche["bytecode"]["crc32"]) for fiche in rapport["exports"][0]["cas"]]
        exiger_egal("témoin", faits, [(r, r, 10, 8, True) for r in ("0", "1", "10", "5050")])
        exiger_egal("témoin, résumé", "CONFORME, 1 fragment(s), 4 démarrage(s), 0 écart(s)" in montre, True)
        exiger_egal("plus long fragment", essayer(BORNES, systeme=systemes[""])[0]["verdict"], "conforme")
        for defaut, motif in NOYAUX_FAUTIFS.items():
            exiger_egal("noyau fautif, " + defaut, premier(essayer(TEMOIN, systeme=systemes[defaut])[0]),
                        ("ecart", ("noyau", 0, motif)))
        exiger_egal("image pleine", premier(essayer(TEMOIN, systeme=systemes["image pleine"])[0]),
                    ("ecart", ("noyau", 0, "trop_grand")))
        trois = exporter(cas=cas_de(0, 1, 100))
        for nom, (_, _, _, panne) in PANNES.items():
            rapport, _ = essayer(trois, systeme=systemes[nom], delai=1 if nom == "machine muette" else 60)
            exiger_egal(nom, (premier(rapport), [panne in erreur for erreur in rapport["erreurs"]]),
                        (("impossible", None), [True] * 3))
        rapport, _ = essayer(TEMOIN, systeme=mock.Mock(side_effect=Impossible("QEMU est introuvable")))
        exiger_egal("QEMU absent", (rapport["verdict"], rapport["erreurs"]), ("impossible", ["QEMU est introuvable"]))

        # Deux exports : rapprochés seulement s'ils passent la même épreuve, et si les deux sont justes.
        # La boucle fait 13 étapes par tour, plus 10 : 10, 23, 62 et 1310. La formule en fait toujours 8.
        reference = exporter(fragment=fragments["exact"])
        declare = exporter(origine="modele-local", modele="modèle fictif")
        for exports, difference, exces in (((reference, declare), -1373, 0), ((declare, reference), 1373, 6)):
            rapport, montre = essayer(exports, systeme=systemes[""])
            rapprochement = rapport["rapprochement"]
            exiger_egal("rapprochement", (rapport["verdict"], rapprochement["total_des_etapes"]["difference"],
                                          len(rapprochement["exces_de_la_variante"])), ("conforme", difference, exces))
        exiger_egal("provenance jamais prouvée", ("Rien ne le prouve ici" in montre and "modèle fictif" in montre,
                                                  [bilan["provenance"]["generation_prouvee"] for bilan in rapport["exports"]]),
                    (True, [False, False]))
        for nom, autre in (("exercice", exporter(id="autre")), ("budget", exporter(budget=3999)),
                           ("entrées", exporter(cas=cas_de(0, 1, 4, 99))), ("nombre de cas", exporter(cas=cas_de(0, 1, 4)))):
            exiger_egal("exports incomparables, " + nom, essayer((reference, autre))[0]["verdict"], "refuse")
        exiger_egal("export fautif nommé", essayer((reference, b"{}"))[0]["erreurs"][0].split(" : ")[0], "variante")
        fautive = exporter(fragment="print(10);")
        rapport, _ = essayer((reference, fautive), systeme=systemes[""])
        exiger_egal("variante fausse", (rapport["verdict"], rapport["rapprochement"],
                                        [bilan["couches"]["noyau"] for bilan in rapport["exports"]]),
                    ("ecart", None, ["conforme", "non execute"]))

        # Le rapport reste court, lisible par une machine et sans chemin de ce PC.
        huit = exporter(cas=cas_de(*range(93, 101)), fragment=fragments["exact"])
        rapport, _ = essayer((huit, huit), systeme=systemes[""])
        textes = [(chemin.parent.name, chemin.read_text(encoding="ascii")) for chemin in base.glob("*/rapport.json")]
        exiger_egal("rapports relus", all(json.loads(texte)["experience"] == nom for nom, texte in textes), True)
        exiger_egal("rapports bornés", max(len(texte) for _, texte in textes) < OCTETS_RAPPORT, True)
        prives = [json.dumps(str(chemin))[1:-1].lower() for chemin in (RACINE, Path.home(), base)]
        exiger_egal("chemins de ce PC", [nom for nom, texte in textes if any(prive in texte.lower() for prive in prives)], [])
        exiger_egal("même fragment", rapport["rapprochement"]["meme_fragment"], True)

        # nova lui-même : absent, muet, bavard, ou qui répond de travers.
        for nom, programme, panne in (
                ("nova absent", None, "ne se lance pas"), ("nova muet", "import time; time.sleep(60)", "pas fini"),
                ("nova bavard", "while True: print('x' * 4096)", "plus de"), ("nova hors contrat", "import sys; sys.exit(9)", "contrat")):
            with mock.patch.object(sys.modules[__name__], "DELAI_NOVA", 2 if nom == "nova muet" else 20):
                try:
                    comprendre(*lancer(*((sys.executable, "-c", programme) if programme else (base / "absent.exe",))))
                    exiger_egal(nom, "accepté", panne)
                except Impossible as arret:
                    exiger_egal(nom, panne in str(arret), True)
    return ecarts, situations


def fabriquer_systemes(base):
    """Machines de papier : le noyau témoin d'INT-01, exact puis fautif, et des QEMU en panne."""
    noyau = "import sys; sys.path.insert(0, sys.argv[1]); import integration; integration.noyau_temoin(sys.argv[2])"
    micrologiciel = [base / nom for nom in demarrer.MICROLOGICIEL]
    for fichier in micrologiciel:
        fichier.write_bytes(b"")

    def systeme(*commande, fichiers=(), **options):
        return lambda: Systeme([sys.executable, "-c", *commande], micrologiciel, dict(fichiers), {}, **options)

    def sur_place(defaut):
        """Le même noyau témoin, sans ouvrir de processus."""
        def essayer(_, __, volume, ___, parent, attendues):
            dossier = Path(tempfile.mkdtemp(dir=str(parent)))
            (dossier / "image.img").write_bytes(volume.read_bytes())
            integration.noyau_temoin(defaut, dossier)
            return demarrer.Essai(demarrer.juger((dossier / "trace.txt").read_bytes(), 0, attendues), dossier, 0.0)
        return systeme(essayer=essayer)

    plein = (image.SECTEURS - image.DEBUT_DONNEES - 3) * image.SECTEUR  # il manque un secteur pour le programme
    return {"processus": systeme(noyau, str(RACINE / "outils"), ""), "image pleine": systeme(fichiers={image.CHARGEUR: b"x" * plein}),
            **{defaut: sur_place(defaut) for defaut in ("", *NOYAUX_FAUTIFS)},
            **{nom: systeme(demarrer.FAUX_QEMU, json.dumps(panne[:3])) for nom, panne in PANNES.items()}}


def main(arguments=None):
    options = argparse.ArgumentParser(description="Un fragment d'EVE, de l'oracle au noyau (INT-02).")
    options.add_argument("--moteur", metavar="BINAIRE", help="lance l'épreuve réelle avec cet exécutable nova")
    options.add_argument("--export", nargs="+", default=[], metavar="FICHIER",
                         help="un export d'EVE, ou deux : la référence puis la variante. Par défaut, le témoin inclus")
    options.add_argument("--bornes", action="store_true", help="joue le plus long fragment admis, à la place du témoin")
    options.add_argument("--qemu", help="chemin de qemu-system-x86_64, s'il n'est pas trouvé seul")
    options.add_argument("--delai", type=int, default=30, help="secondes laissées à chaque machine")
    choix = options.parse_args(arguments)
    if not choix.moteur:
        if choix.export or choix.bornes:
            options.error("ajouter --moteur target/release/nova.exe")
        ecarts, situations = eprouver()
        for ecart in ecarts:
            print("ÉCART", ecart)
        print("Épreuve d'EVE, outil : %d situations, %d écart(s)." % (situations, len(ecarts)))
        return 1 if ecarts else 0
    if len(choix.export) > 2 or choix.export and choix.bornes:
        options.error("un export, ou deux, ou --bornes")
    binaire = Path(choix.moteur).resolve()
    if not binaire.is_file():
        print("ESSAI IMPOSSIBLE : nova est introuvable, lancer cargo build --locked --release -p nova.")
        return CODES["impossible"]
    identite = {"sha256": sha256(binaire.read_bytes())}
    rapport, dossier = jouer(choix.export, moteur_nova(binaire), lambda: installer(choix.qemu), choix.delai, identite,
                             BORNES if choix.bornes else TEMOIN)
    afficher(rapport, dossier)
    return CODES[rapport["verdict"]]


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    try:
        code = main()
    except Exception:  # un défaut de l'outil n'est pas un écart du fragment
        traceback.print_exc()
        code = CODES["impossible"]
    raise SystemExit(code)
