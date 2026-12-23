"""Banc d'évaluation d'EVE : dit si un fragment NOVA résout un exercice.

Le contrat est docs/BANC-EVE.md. Python 3.8+, bibliothèque standard.

  py -3 eve/banc.py                                    éprouve le correcteur
  py -3 eve/banc.py --moteur target/release/nova.exe   de même, avec le vrai moteur
  py -3 eve/banc.py --enonce points-par-tour           montre ce que reçoit un candidat
  py -3 eve/banc.py --corriger points-par-tour reponse.nova
"""
import argparse
import functools
import itertools
import json
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

RACINE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RACINE / "outils"))

import temoin_nova0 as nova0  # noqa: E402
import temoin_nova4 as nova4  # noqa: E402
import temoin_nvc5 as nvc  # noqa: E402
from corriges import PIEGES, REGLES  # noqa: E402

TIRAGES = 8
GRAINES = (1, 2, 3)  # rejouées quand le banc s'éprouve lui-même
MARGE = 3  # le budget d'un exercice vaut au moins trois fois le coût de sa réponse de référence
LIBELLES = {
    "accepte": "tous les exemples et tous les cas réservés réussissent",
    "trop_long": "le fragment est trop long",
    "redeclaration": "le fragment redéclare une entrée",
    "invalide": "NOVA refuse le programme",
    "erreur_execution": "un calcul échoue pendant l'exécution",
    "budget": "le programme demande trop d'étapes",
    "sortie_manquante": "il manque des lignes",
    "sortie_superflue": "il y a des lignes en trop",
    "sortie_fausse": "le résultat est faux",
    "constante": "le résultat ne dépend pas des entrées",
}


class Panne(Exception):
    """Le moteur a échoué. Le candidat n'est pas en cause."""


class Cas(NamedTuple):
    public: bool
    entrees: dict
    attendu: list


class Bilan(NamedTuple):
    verdict: str
    cas: str  # « public », « reserve », ou « - » si aucun cas n'est en cause
    erreur: str  # code et position dans le fragment, ou « - »
    message: str  # seule partie montrée au candidat
    interne: str = ""  # cas en cause en toutes lettres, pour qui entretient le banc


def moteur_temoin(source, budget):
    """Moteur Python. Renvoie (code, position, sortie)."""
    analyse = nova4.evaluer(source, budget=0)  # sans étape, seul un source refusé donne une erreur N
    if analyse[0].startswith("N"):
        return analyse[:3]
    return nvc.executer(nvc.compiler(source), budget)[:3]


def moteur_nova(binaire):
    """Vrai moteur : `nova compile`, puis `nova exec` dans la machine virtuelle."""
    def lancer(source, budget):
        with tempfile.TemporaryDirectory() as dossier:
            entree, bytecode = Path(dossier, "essai.nova"), Path(dossier, "essai.nvc")
            entree.write_bytes(source)
            compilation = nova0.lancer(binaire, "compile", entree, bytecode)
            if compilation[0] != "ok":
                return compilation[:3]
            return nova0.lancer(binaire, "exec", "--budget", budget, bytecode)[:3]
    return lancer


def preparer(exercice, graine, regle):
    """Exemples publics, puis cas réservés, sans doublon."""
    entrees = exercice["entrees"]
    noms = [entree["nom"] for entree in entrees]
    cas = [Cas(True, exemple["entrees"], exemple["sortie"]) for exemple in exercice["exemples"]]
    alea = random.Random("%s %s" % (graine, exercice["id"]))
    zero = [(0,) * len(noms)] if all(e["min"] <= 0 <= e["max"] for e in entrees) else []
    bornes = itertools.product(*((e["min"], e["max"]) for e in entrees))
    tirages = [tuple(alea.randint(e["min"], e["max"]) for e in entrees) for _ in range(TIRAGES)]
    vus = [tuple(c.entrees[nom] for nom in noms) for c in cas]
    for valeurs in itertools.chain(zero, bornes, PIEGES.get(exercice["id"], ()), tirages):
        if valeurs not in vus:
            vus.append(valeurs)
            cas.append(Cas(False, dict(zip(noms, valeurs)), regle(*valeurs)))
    return cas


def declarer(entrees):
    """Ligne placée devant le fragment, et nombre d'étapes qu'elle consomme."""
    ligne = "".join("let %s = %s;" % (nom, valeur if valeur >= 0 else "0 - %d" % -valeur)
                    for nom, valeur in entrees.items())
    return ligne.encode() + b"\n", sum(2 if valeur >= 0 else 4 for valeur in entrees.values())


def mot_place(fragment, position):
    ligne, colonne = map(int, position.split(":"))
    return re.match(r"\w*", fragment.decode("utf-8").split("\n")[ligne - 1][colonne - 1:]).group()


def ecrire(valeur):
    """Comme print dans NOVA."""
    return str(valeur).lower() if isinstance(valeur, bool) else str(valeur)


def juger(code, lignes, attendu):
    """Verdict d'un seul cas, pour un programme que NOVA a accepté."""
    if code != "ok":
        return "budget" if code == "B301" else "erreur_execution"
    if len(lignes) != len(attendu):
        return "sortie_manquante" if len(lignes) < len(attendu) else "sortie_superflue"
    return "accepte" if lignes == [ecrire(valeur) for valeur in attendu] else "sortie_fausse"


def corriger(exercice, fragment, moteur=moteur_temoin, graine=1, regle=None):
    """Corrige un fragment donné en octets."""
    def bilan(verdict, cas="-", erreur="-", detail="", interne=""):
        accord = "Accepté" if verdict == "accepte" else "Refusé"
        return Bilan(verdict, cas, erreur, "%s : %s.%s" % (accord, LIBELLES[verdict], detail), interne)

    if len(fragment) > exercice["octets"]:
        return bilan("trop_long", detail=" Limite : %d octets." % exercice["octets"])
    echec, sorties = None, set()
    for cas in preparer(exercice, graine, regle or REGLES[exercice["id"]]):
        declarations, etapes = declarer(cas.entrees)
        code, position, sortie = moteur(declarations + fragment, exercice["etapes"] + etapes)
        if code != "ok" and code != "B301" and code[0] != "N":
            raise Panne("réponse inattendue, code %s, position %s" % (code, position))
        erreur = "-"
        if code[0] == "N":
            # Le fragment commence à la deuxième ligne du programme complet.
            ligne, colonne = map(int, position.split(":"))
            erreur = "%s %d:%d" % (code, ligne - 1, colonne)
            if code not in ("N501", "N502"):
                redeclare = code == "N402" and mot_place(fragment, erreur.split()[1]) in cas.entrees
                return bilan("redeclaration" if redeclare else "invalide", erreur=erreur,
                             detail=" Erreur %s." % erreur.replace(" ", " en "))
        lignes = sortie.split("\n")[:-1]
        sorties.add(sortie)
        verdict = juger(code, lignes, cas.attendu)
        if verdict != "accepte" and echec is None:
            echec = (verdict, cas, erreur, lignes)
    if echec is None:
        return bilan("accepte")
    verdict, cas, erreur, lignes = echec
    if verdict == "sortie_fausse" and len(sorties) == 1:
        verdict = "constante"
    detail = " Avec %s, il faut afficher %s. Obtenu : %s." % (
        montrer_entrees(cas.entrees), enumerer(map(ecrire, cas.attendu)), enumerer(lignes) or "rien")
    if cas.public:
        return bilan(verdict, "public", erreur, detail, detail)
    return bilan(verdict, "reserve", erreur, " Les exemples réussissent, un cas réservé échoue.", detail)


def montrer_entrees(entrees):
    return ", ".join("%s = %d" % entree for entree in entrees.items())


def enumerer(lignes):
    lignes = list(lignes)
    return " puis ".join(lignes[:10]) + (" puis..." if len(lignes) > 10 else "")


def enoncer(exercice, langage):
    """Texte complet remis au candidat. Rien de réservé n'y figure."""
    return "\n".join(
        ["Exercice %s, langage %s." % (exercice["id"], langage), "", exercice["consigne"], "",
         "Entrées déjà déclarées, à ne pas redéclarer :"]
        + ["- %s : %s, entier de %d à %d" % (e["nom"], e["sens"], e["min"], e["max"])
           for e in exercice["entrees"]]
        + ["", "Exemples :"]
        + ["- %s : affiche %s" % (montrer_entrees(e["entrees"]), enumerer(map(ecrire, e["sortie"])))
           for e in exercice["exemples"]]
        + ["", "Réponds seulement par les instructions à ajouter, sans rien afficher d'autre.",
           "Limites : %d octets et %d étapes." % (exercice["octets"], exercice["etapes"])])


def lire_exercices():
    contenu = json.loads((RACINE / "eve" / "exercices.json").read_text(encoding="utf-8"))
    return contenu["langage"], {exercice["id"]: exercice for exercice in contenu["exercices"]}


def candidats_ecrits():
    """Candidats de eve/candidats.tsv : (exercice, nom, attendu, fragment)."""
    for ligne in (RACINE / "eve" / "candidats.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        exercice, nom, verdict, cas, erreur, fragment, _ = ligne.split("\t")
        texte = "" if fragment == "-" else fragment.replace("\\r", "\r").replace("\\n", "\n")
        yield exercice, nom, (verdict, cas, erreur), texte.encode()


def candidats_aux_limites(exercice):
    """Dernier fragment accepté et premier refusé, en taille puis en étapes."""
    juste = b"print(tours * 7);"  # 4 étapes, puis 2 de plus par « +0 »
    ajouts = (exercice["etapes"] - 4) // 2
    for nom, fragment, attendu in (
            ("taille-maximale", juste.ljust(exercice["octets"]), ("accepte", "-", "-")),
            ("taille-depassee", juste.ljust(exercice["octets"] + 1), ("trop_long", "-", "-")),
            ("budget-exact", b"print(tours * 7" + b"+0" * ajouts + b");", ("accepte", "-", "-")),
            ("budget-depasse", b"print(tours * 7" + b"+0" * (ajouts + 1) + b");", ("budget", "public", "-"))):
        yield exercice["id"], nom, attendu, fragment


def controler_exercices(exercices):
    """Énoncés, règles et budgets, avant de juger qui que ce soit."""
    ecarts = []
    if set(exercices) != set(REGLES) or not set(PIEGES) <= set(REGLES):
        ecarts.append("exercices et règles ne se correspondent pas")
    references = {exercice: fragment for exercice, nom, _, fragment in candidats_ecrits() if nom == "exact"}
    for nom, exercice in exercices.items():
        for exemple in exercice["exemples"]:
            # Comparés une fois écrits : pour Python, 1 et true sont égaux.
            if list(map(ecrire, REGLES[nom](**exemple["entrees"]))) != list(map(ecrire, exemple["sortie"])):
                ecarts.append("%s : exemple %s contraire à la règle" % (nom, exemple["entrees"]))
        if len({tuple(exemple["sortie"]) for exemple in exercice["exemples"]}) < 2:
            ecarts.append("%s : une réponse constante réussirait les exemples" % nom)
        for piege in PIEGES.get(nom, ()):
            if not all(e["min"] <= valeur <= e["max"] for e, valeur in zip(exercice["entrees"], piege)):
                ecarts.append("%s : le piège %s sort des bornes" % (nom, piege))
        cout = max(coute(exercice, references[nom], cas) for cas in preparer(exercice, 1, REGLES[nom]))
        if MARGE * cout > exercice["etapes"]:
            ecarts.append("%s : la réponse de référence coûte %d étapes, le budget est trop court" % (nom, cout))
    return ecarts


def coute(exercice, fragment, cas):
    """Étapes du seul fragment, sans les déclarations ajoutées devant lui."""
    declarations, etapes = declarer(cas.entrees)
    return nova4.evaluer(declarations + fragment)[3] - etapes


def fausser(regle, exemples):
    """La même règle, juste sur les exemples publics et fausse partout ailleurs."""
    connus = [tuple(exemple["entrees"].values()) for exemple in exemples]

    def faussee(*valeurs):
        *debut, fin = regle(*valeurs)
        return debut + [fin if valeurs in connus else not fin if isinstance(fin, bool) else fin + 1]
    return faussee


def eprouver(moteur, graines):
    """Contrôle les exercices puis rejoue les candidats. Renvoie la liste des écarts."""
    _, exercices = lire_exercices()
    ecarts = controler_exercices(exercices)
    candidats = list(candidats_ecrits()) + list(candidats_aux_limites(exercices["points-par-tour"]))
    moteur = functools.lru_cache(maxsize=None)(moteur)  # d'une graine à l'autre, peu de cas changent

    def juger_candidat(tour):
        graine, (exercice, _, _, fragment) = tour
        return corriger(exercices[exercice], fragment, moteur, graine)

    tours = [(graine, candidat) for graine in graines for candidat in candidats]
    with ThreadPoolExecutor() as ensemble:
        bilans = list(ensemble.map(juger_candidat, tours))
    for (graine, (exercice, nom, attendu, _)), bilan in zip(tours, bilans):
        if tuple(bilan[:3]) != attendu:
            ecarts.append("%s / %s, graine %d : attendu %s, obtenu %s.%s" % (
                exercice, nom, graine, attendu, tuple(bilan[:3]), bilan.interne))
        if bilan.cas == "reserve" and re.search(r"\d|true|false", bilan.message):
            ecarts.append("%s / %s : le message peut révéler un cas réservé" % (exercice, nom))
    absents = set(LIBELLES) - {bilan.verdict for bilan in bilans}
    if absents:
        ecarts.append("verdicts jamais observés : %s" % ", ".join(sorted(absents)))

    # Contrôle du banc lui-même : une règle faussée doit rendre au moins un verdict inattendu.
    for nom, exercice in exercices.items():
        regle = fausser(REGLES[nom], exercice["exemples"])
        if all(tuple(corriger(exercice, fragment, moteur, graines[0], regle)[:3]) == attendu
               for autre, _, attendu, fragment in candidats if autre == nom):
            ecarts.append("%s : une règle faussée passe inaperçue" % nom)
    return ecarts, len(exercices), len(candidats)


def main():
    langage, exercices = lire_exercices()
    options = argparse.ArgumentParser(description="Banc d'évaluation d'EVE.")
    options.add_argument("--moteur", metavar="BINAIRE", help="exécutable nova. Par défaut, les témoins Python")
    options.add_argument("--graine", type=int, help="choix des cas réservés tirés au hasard. "
                         "Par défaut 1 pour corriger, et %s pour éprouver le banc" % ", ".join(map(str, GRAINES)))
    options.add_argument("--enonce", metavar="EXERCICE", choices=exercices, help="affiche un énoncé")
    options.add_argument("--corriger", nargs=2, metavar=("EXERCICE", "FICHIER"), help="corrige un fragment")
    choix = options.parse_args()
    if choix.moteur and not Path(choix.moteur).is_file():
        options.error("moteur introuvable : %s" % choix.moteur)
    moteur = moteur_nova(choix.moteur) if choix.moteur else moteur_temoin
    if choix.enonce:
        print(enoncer(exercices[choix.enonce], langage))
        return 0
    if choix.corriger:
        nom, fichier = choix.corriger
        if nom not in exercices:
            options.error("exercice inconnu : %s. Choix : %s" % (nom, ", ".join(exercices)))
        try:
            fragment = Path(fichier).read_bytes()
        except OSError as erreur:
            options.error("lecture de %s impossible : %s" % (fichier, erreur.strerror))
        bilan = corriger(exercices[nom], fragment, moteur, 1 if choix.graine is None else choix.graine)
        print(bilan.message)
        return 0 if bilan.verdict == "accepte" else 1
    graines = GRAINES if choix.graine is None else (choix.graine,)
    ecarts, nombre, candidats = eprouver(moteur, graines)
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Banc EVE : %d exercices, %d candidats, graines %s, moteur %s, %d écart(s)." % (
        nombre, candidats, " ".join(map(str, graines)), "nova" if choix.moteur else "témoin", len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    try:
        code = main()
    except (Panne, OSError, subprocess.SubprocessError) as panne:
        print("Panne du moteur, aucun verdict : %s" % panne, file=sys.stderr)
        code = 3
    raise SystemExit(code)
