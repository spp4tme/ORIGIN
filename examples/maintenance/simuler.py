"""Simule la mise à jour de plusieurs sites par vagues, à partir d'un tableau CSV local.

Aucune machine n'est contactée. Ce script lit le tableau, demande chaque calcul à « nova call »,
puis présente les réponses. Les règles sont en NOVA, dans examples/calculs/maintenance.nova et
examples/calculs/deploiement.nova. Contrat : docs/MAINTENANCE.md. Python 3.8+, bibliothèque
standard.

  py -3 examples/maintenance/simuler.py
  py -3 examples/maintenance/simuler.py mes-sites.csv --export plan.json
"""
import argparse
import csv
import io
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ICI = Path(__file__).resolve().parent
RACINE = ICI.parents[1]
CALCULS = ICI.parent / "calculs"
COLONNES = ["site", "postes", "simultanes", "minutes", "creneau"]
OCTETS_MAX, SITES_MAX, NOM_MAX = 65536, 200, 40
REUSSI, NE_TIENT_PAS, REFUSE, PANNE = range(4)  # codes de retour


class Refus(Exception):
    """Demande ou tableau à corriger."""


class Panne(Exception):
    """Fichier illisible, ou calcul impossible à obtenir."""


def lire_sites(fichier):
    """Sites du tableau, dans l'ordre, avec leur ligne. Les lignes mal écrites sont annoncées ensemble."""
    try:
        with open(fichier, "rb") as flux:
            octets = flux.read(OCTETS_MAX + 1)
    except OSError as erreur:
        raise Panne("lecture de %s impossible : %s" % (fichier, erreur.strerror))
    if len(octets) > OCTETS_MAX:
        raise Refus("%s dépasse %d octets" % (fichier, OCTETS_MAX))
    try:
        texte = octets.decode("utf-8-sig")
    except UnicodeDecodeError:
        raise Refus("%s n'est pas en UTF-8. Dans Excel, choisir « CSV UTF-8 »" % fichier)
    entete = "ligne 1 : l'en-tête attendu est %s" % ";".join(COLONNES)
    if not texte.strip():
        raise Refus(entete)
    separateur = ";" if ";" in texte.split("\n", 1)[0] else ","
    lecteur = csv.reader(io.StringIO(texte, newline=""), delimiter=separateur, strict=True)
    sites, fautes = [], []
    try:
        for rang, champs in enumerate(lecteur):
            champs = [champ.strip() for champ in champs]
            if rang == 0 and champs != COLONNES:
                raise Refus(entete)
            if rang == 0 or not any(champs):
                continue
            faute = trouver_faute(champs)
            if faute:
                fautes.append("ligne %d : %s" % (lecteur.line_num, faute))
            else:
                sites.append((lecteur.line_num, champs[0], [int(champ) for champ in champs[1:]]))
    except csv.Error as erreur:
        raise Refus("ligne %d : guillemets mal placés (%s)" % (lecteur.line_num, erreur))
    if fautes:
        raise Refus("\n".join(fautes[:10] + ["et %d autres" % (len(fautes) - 10)] * (len(fautes) > 10)))
    if not 1 <= len(sites) <= SITES_MAX:
        raise Refus("%d sites, il en faut de 1 à %d" % (len(sites), SITES_MAX))
    return sites


def trouver_faute(champs):
    """Ce qui empêche de lire une ligne. Le sens des nombres est l'affaire de NOVA."""
    if len(champs) != len(COLONNES):
        return "%d colonnes au lieu de %d" % (len(champs), len(COLONNES))
    if not champs[0] or len(champs[0]) > NOM_MAX or not champs[0].isprintable():
        return "le nom du site a de 1 à %d caractères affichables" % NOM_MAX
    for colonne, champ in zip(COLONNES[1:], champs[1:]):
        if not re.fullmatch(r"-?[0-9]{1,18}", champ):
            return "%s vaut « %s », un nombre entier est attendu" % (colonne, champ[:20])
    return None


def trouver_nova(choisi):
    """L'exécutable demandé, sinon celui de ce dossier ou de la dernière compilation. Jamais celui du système."""
    nom = "nova.exe" if os.name == "nt" else "nova"
    candidats = [Path(choisi)] if choisi else [RACINE / nom, RACINE / "target" / "release" / nom]
    for candidat in candidats:
        if candidat.is_file():
            return str(candidat.resolve())
    raise Panne("nova introuvable. Lancer « cargo build --release », ou donner son chemin avec --nova")


def calculer(nova, fichier, fonction, *valeurs):
    """Réponse de cette fonction NOVA."""
    demande = [nova, "call", "--json", str(CALCULS / fichier), fonction, *map(str, valeurs)]
    try:
        proc = subprocess.run(demande, capture_output=True, timeout=30, check=False)
        reponse = json.loads(proc.stdout.decode("ascii"))
    except (OSError, ValueError, subprocess.TimeoutExpired) as erreur:
        raise Panne("nova n'a pas répondu : %s" % erreur)
    if reponse["verdict"] != "ok":
        raise Panne("%s de %s : %s" % (fonction, fichier, reponse["error"]["message"]))
    return reponse["value"]


def etudier(nova, site):
    """Un site et ses résultats. Chaque nombre vient de NOVA."""
    ligne, nom, valeurs = site
    postes, simultanes, minutes, creneau = valeurs
    plan = dict(zip(COLONNES, [nom, *valeurs]), etat=calculer(nova, "maintenance.nova", "etat", *valeurs))
    if plan["etat"] == "invalide":
        limite = calculer(nova, "maintenance.nova", "limite")
        raise Refus("ligne %d : chaque nombre va de 1 à %d" % (ligne, limite))
    plan["vagues"] = calculer(nova, "deploiement.nova", "vagues", postes, simultanes)
    plan["duree"] = calculer(nova, "deploiement.nova", "duree", postes, simultanes, minutes)
    plan["marge"] = calculer(nova, "maintenance.nova", "marge", *valeurs)
    plan["minimum"] = plan["conseil"] = None
    if plan["etat"] != "impossible":
        plan["minimum"] = calculer(nova, "deploiement.nova", "minimum", postes, minutes, creneau)
    if plan["etat"] == "dépasse":
        conseil = postes, plan["minimum"], minutes
        plan["conseil"] = {"simultanes": plan["minimum"], "duree": calculer(nova, "deploiement.nova", "duree", *conseil),
                           "marge": calculer(nova, "maintenance.nova", "marge", *conseil, creneau)}
    return plan


def presenter(plans):
    """Un tableau, un conseil pour chaque site qui ne tient pas, puis le bilan."""
    lignes = [("Site", "Postes", "À la fois", "Vagues", "Durée", "Créneau", "Résultat", "Minimum")]
    conseils = []
    for plan in plans:
        resultat = {"tient": "marge de %d min" % plan["marge"], "dépasse": "dépassement de %d min" % -plan["marge"],
                    "impossible": "impossible"}[plan["etat"]]
        lignes.append((plan["site"], plan["postes"], plan["simultanes"], plan["vagues"], "%d min" % plan["duree"],
                       "%d min" % plan["creneau"], resultat, plan["minimum"] or "-"))
        if plan["conseil"]:
            conseils.append("%s : %d à la fois suffisent, %d min et %d min de marge." % (
                plan["site"], plan["conseil"]["simultanes"], plan["conseil"]["duree"], plan["conseil"]["marge"]))
        elif plan["etat"] == "impossible":
            conseils.append("%s : une seule vague dure %d min, plus que le créneau de %d min." % (
                plan["site"], plan["minutes"], plan["creneau"]))
    largeurs = [max(len(str(ligne[rang])) for ligne in lignes) for rang in range(len(lignes[0]))]
    for ligne in lignes:
        cases = [str(case).ljust(largeur) if rang in (0, 6) else str(case).rjust(largeur)
                 for rang, (case, largeur) in enumerate(zip(ligne, largeurs))]
        print("  ".join(cases).rstrip())
    print()
    if conseils:
        print("\n".join(conseils) + "\n")
    bons = sum(plan["etat"] == "tient" for plan in plans)
    bilan = "%d sites sur %d tiennent dans leur créneau." if bons > 1 else "%d site sur %d tient dans son créneau."
    print(bilan % (bons, len(plans)))
    return bons == len(plans)


def verifier_export(export, tableau, remplacer):
    """Refuse d'effacer un fichier sans accord, et le tableau lu dans tous les cas."""
    if export.exists():
        if os.path.samefile(export, tableau):
            raise Refus("%s est le tableau lu, choisir un autre nom" % export)
        if not remplacer or not export.is_file():
            raise Refus("%s existe déjà. Choisir un autre nom, ou ajouter --remplacer" % export)


def exporter(export, tableau, plans, remplacer):
    """Écrit à côté, puis donne son nom au fichier : une panne ne laisse pas d'export à moitié écrit."""
    contenu = {"version": 1, "source": tableau.name, "unite": "minute", "sites": plans}
    provisoire = None
    try:
        with tempfile.NamedTemporaryFile("w", encoding="ascii", newline="\n", dir=str(export.parent), suffix=".tmp",
                                         delete=False) as flux:
            provisoire = flux.name
            flux.write(json.dumps(contenu, indent=2) + "\n")
        verifier_export(export, tableau, remplacer)
        os.replace(provisoire, str(export))
    except OSError as erreur:
        raise Panne("écriture de %s impossible : %s" % (export, erreur.strerror))
    finally:
        if provisoire and os.path.exists(provisoire):
            os.remove(provisoire)
    print("Export écrit dans %s." % export)


def main():
    options = argparse.ArgumentParser(description="Simule des mises à jour par vagues. Aucune machine n'est contactée.")
    options.add_argument("tableau", nargs="?", type=Path, default=ICI / "sites-fictifs.csv",
                         help="CSV à lire : %s" % ";".join(COLONNES))
    options.add_argument("--export", type=Path, metavar="FICHIER", help="écrit aussi les résultats en JSON")
    options.add_argument("--remplacer", action="store_true", help="accepte d'effacer un export existant")
    options.add_argument("--nova", metavar="BINAIRE", help="exécutable nova")
    choix = options.parse_args()
    try:
        sites, nova = lire_sites(choix.tableau), trouver_nova(choix.nova)
        if choix.export:
            verifier_export(choix.export, choix.tableau, choix.remplacer)
        with ThreadPoolExecutor(8) as ensemble:
            plans = list(ensemble.map(lambda site: etudier(nova, site), sites))
        tous = presenter(plans)
        if choix.export:
            exporter(choix.export, choix.tableau, plans, choix.remplacer)
        return REUSSI if tous else NE_TIENT_PAS
    except Refus as refus:
        print(refus, file=sys.stderr)
        return REFUSE
    except Panne as panne:
        print(panne, file=sys.stderr)
        return PANNE


if __name__ == "__main__":
    for sortie in sys.stdout, sys.stderr:
        if hasattr(sortie, "reconfigure"):
            sortie.reconfigure(errors="replace")
    raise SystemExit(main())
