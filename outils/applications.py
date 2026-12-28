"""Éprouve les applications écrites en NOVA moderne, avec des données créées après leur compilation.

Chaque application est exécutée par l'interpréteur puis en natif, sur les mêmes demandes. Ses
réponses, ses codes de retour et les fichiers qu'elle laisse sont comparés à ceux d'un témoin
Python qui ne connaît pas son code. Pour la maintenance, ce témoin est le programme d'origine,
examples/maintenance/simuler.py, avec les calculs de outils/deploiement.py.

  py -3 outils/applications.py                                banc invité, voir outils/invite.py
  py -3 outils/applications.py --moteur target/release/nova   vrais exécutables de ce système
  py -3 outils/applications.py --graine 7                     autres données

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import contextlib
import io
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import invite
import maintenance
import mesurer
import natif
import next as corpus

sys.path.insert(0, str(invite.RACINE / "examples" / "maintenance"))
import simuler  # noqa: E402

EXEMPLES = invite.RACINE / "examples" / "next"


class Essai(NamedTuple):
    nom: str
    application: str
    arguments: list
    fichiers: dict
    entree: bytes
    code: int
    sortie: str
    erreur: str = ""  # après « … », la suite dépend du système
    changements: dict = {}


def juger(essai, reponse):
    """Écarts entre la réponse et celle du témoin."""
    ecarts = []
    if reponse.code != essai.code:
        ecarts.append("code %d au lieu de %d" % (reponse.code, essai.code))
    if reponse.texte != essai.sortie:
        ecarts.append("sortie\n%s\nau lieu de\n%s" % (reponse.texte, essai.sortie))
    debut, coupe, _ = essai.erreur.partition("…")
    if not (reponse.message.startswith(debut) if coupe else reponse.message == debut):
        ecarts.append("erreur %r au lieu de %r" % (reponse.message, essai.erreur))
    laisses = {nom: contenu for nom, contenu in reponse.ecrits.items() if nom != "allocations"}
    for nom in sorted(set(laisses) | set(essai.changements)):
        if laisses.get(nom) != essai.changements.get(nom):
            ecarts.append("%s : %r au lieu de %r" % (nom, laisses.get(nom), essai.changements.get(nom)))
    return ecarts


# --- Journaux ---

NIVEAUX = ("INFO", "WARN", "ERR")
LONGUEUR = 65536


def lire_entree(brute):
    """Rang du niveau, durée et message d'une ligne, ou la raison de son refus."""
    if len(brute) > LONGUEUR:
        return "ligne trop longue"
    try:
        ligne = brute.decode("utf-8")
    except UnicodeDecodeError:
        return "UTF-8 incorrect"
    champs = ligne.split("|", 2)
    if len(champs) < 3:
        return ("durée absente", "message absent")[len(champs) - 1]
    niveau, duree, message = champs
    if niveau not in NIVEAUX:
        return "niveau inconnu"
    if not duree or not set(duree) <= set("0123456789") or int(duree) >= 2 ** 63:
        return "durée illisible"
    if len(duree) > 5 or int(duree) > 60000:
        return "durée trop longue"
    return NIVEAUX.index(niveau), int(duree), message


def aligner(lignes, a_gauche):
    largeurs = [max(map(len, colonne)) for colonne in zip(*lignes)]
    return ["  ".join(case.ljust(largeur) if rang in a_gauche else case.rjust(largeur)
                      for rang, (case, largeur) in enumerate(zip(ligne, largeurs))).rstrip() for ligne in lignes]


def analyser(sources, niveau="", contient="", en_json=False):
    """Code, sortie et erreurs attendus pour ces journaux : leur nom et leurs octets."""
    groupes, ecartees, refus = [[0, 0, 0] for _ in NIVEAUX], 0, []
    for nom, contenu in sources:
        # Seule une fin de ligne Windows perd son retour chariot.
        *finies, reste = contenu.split(b"\n")
        lignes = [ligne[:-1] if ligne.endswith(b"\r") else ligne for ligne in finies] + ([reste] if reste else [])
        for rang, ligne in enumerate(lignes, 1):
            lue = lire_entree(ligne)
            if isinstance(lue, str):
                refus.append((nom, rang, lue))
            elif niveau not in ("", NIVEAUX[lue[0]]) or contient not in lue[2]:
                ecartees += 1
            else:
                groupe = groupes[lue[0]]
                groupe[:] = groupe[0] + 1, groupe[1] + lue[1], max(groupe[2], lue[1])
    if en_json:
        contenu = {
            "niveaux": [dict(zip(("niveau", "lignes", "duree", "plus_longue"), [nom, *groupe]))
                        for nom, groupe in zip(NIVEAUX, groupes)],
            "ecartees": ecartees, "refusees": len(refus),
            "refus": [dict(zip(("source", "ligne", "raison"), un)) for un in refus[:5]]}
        return bool(refus), json.dumps(contenu, ensure_ascii=False, separators=(",", ":")) + "\n", ""
    lignes = [["Niveau", "Lignes", "Durée", "Moyenne", "Plus longue"]]
    for nom, (combien, total, longue) in zip(NIVEAUX, groupes):
        moyenne = "%.1f" % (total / combien) if combien else "-"
        lignes.append([nom, str(combien), str(total), moyenne, str(longue)])
    retenues = sum(groupe[0] for groupe in groupes)
    bilan = "%d retenues, %d écartées, %d refusées" % (retenues, ecartees, len(refus))
    return (bool(refus), "\n".join(aligner(lignes, {0}) + [bilan]) + "\n",
            "".join("%s ligne %d : %s\n" % un for un in refus[:5]))


def ecrire_journal(alea, combien):
    """Des lignes au hasard, dont beaucoup sont à refuser."""
    lignes = []
    for _ in range(combien):
        niveau = alea.choice(NIVEAUX if alea.random() < 0.9 else ("info", "", "ERROR", "ERR ", "ÉRR"))
        duree = str(alea.choice([0, 7, alea.randint(0, 60000), 60000, 60001, 99999]))
        duree = duree.zfill(alea.choice([1, 1, 5, 6]))
        if alea.random() < 0.08:
            duree = alea.choice(["", "-2", "+3", "1.5", "12a", " 5", "٣", "9" * 25, "0" * 25 + "1"])
        message = alea.choice(["pret", "", "été|port", "port 80 ouvert", "a|b|c", "\t|", "日本", "e\u0301", "« fin »"])
        ligne = "|".join([niveau, duree, message][:alea.choice([3, 3, 3, 3, 3, 3, 3, 3, 2, 1])]).encode("utf-8")
        if alea.random() < 0.03:
            ligne += alea.choice([b"\xff", b"\xc3", b"\xed\xa0\x80", b"\r"])
        lignes.append(ligne)
    fin = alea.choice([b"\n", b"\r\n"])
    return fin.join(lignes) + alea.choice([b"", fin])


def essais_journaux(alea):
    essais = []

    def ajouter(nom, arguments, sources, entree=b"", erreur="", code=None, **choix):
        fichiers = {un: contenu for un, contenu in sources if un != "-"}
        attendu = analyser(sources, **choix) if code is None else (code, "", erreur)
        essais.append(Essai("journal, " + nom, "analyse", arguments, fichiers, entree, int(attendu[0]), *attendu[1:]))

    temoin = "INFO|12|pret\nERR|7|été|port\nWARN|0|\nERR|-2|incorrect\nincomplet\n".encode("utf-8")
    ajouter("exemple de la mission", [], [("-", temoin)], temoin)
    ajouter("vide", [], [("-", b"")])
    limite = [b"INFO|1|" + b"x" * (LONGUEUR - 7 + rang) for rang in range(3)] + [b"y" * 200000, b"WARN|2|fin\r"]
    ajouter("lignes trop longues", ["journal long.txt"], [("journal long.txt", b"\r\n".join(limite))])
    for rang in range(12):
        sources = [("journal %d é.txt" % un, ecrire_journal(alea, alea.randint(0, 60)))
                   for un in range(alea.randint(1, 3))]
        choix, options = {}, []
        if alea.random() < 0.5:
            choix["niveau"] = alea.choice(NIVEAUX)
            options += alea.choice([["--niveau", choix["niveau"]], ["--niveau=" + choix["niveau"]]])
        if alea.random() < 0.5:
            choix["contient"] = alea.choice(["port", "é", "|", "absent"])
            options += ["--contient", choix["contient"]]
        if rang % 3 == 0:
            choix["en_json"] = True
            options.append("--json")
        entree = b""
        if alea.random() < 0.3:
            entree = ecrire_journal(alea, 20)
            sources.append(("-", entree))
        ajouter("au hasard %d" % rang, options + [un for un, _ in sources], sources, entree, **choix)
    bon = ("bon.txt", b"INFO|1|a\n")
    ajouter("fichier absent", ["bon.txt", "absent.txt"], [bon], code=3, erreur="absent.txt : introuvable\n")
    ajouter("niveau inconnu", ["--niveau", "DEBUG", "bon.txt"], [bon], code=2,
            erreur="niveau DEBUG inconnu, attendu : INFO, WARN, ERR\n")
    ajouter("option inconnue", ["--couleur", "bon.txt"], [bon], code=2, erreur="option --couleur inconnue\n")
    ajouter("option sans valeur", ["bon.txt", "--niveau"], [bon], code=2, erreur="l'option --niveau attend une valeur\n")
    return essais


# --- Maintenance ---

ENTETE = maintenance.ENTETE


def simuler_avec_le_temoin(dossier, tableau, export, remplacer):
    """Le programme Python d'origine, dont chaque calcul vient de la référence indépendante."""
    sortie, ici = io.StringIO(), os.getcwd()
    os.chdir(str(dossier))
    try:
        with contextlib.redirect_stdout(sortie):
            sites = simuler.lire_sites(Path(tableau))
            if export:
                simuler.verifier_export(Path(export), Path(tableau), remplacer)
            for ligne, _, valeurs in sites:
                if not all(1 <= valeur <= 100000 for valeur in valeurs):
                    raise simuler.Refus("ligne %d : chaque nombre va de 1 à 100000" % ligne)
            plans = [maintenance.attendre(nom, *valeurs) for _, nom, valeurs in sites]
            tous = simuler.presenter(plans)
            if export:
                simuler.exporter(Path(export), Path(tableau), plans, remplacer)
        return 0 if tous else 1, sortie.getvalue(), ""
    except simuler.Refus as refus:
        message = str(refus)
        if "guillemets mal placés (" in message:
            message = message.partition("(")[0] + "(…"
        # Le témoin laisse passer ce qui commande le terminal. NOVA écrit un point à la place.
        message = re.sub("[\x00-\x09\x0b-\x1f\x7f-\x9f\u2028-\u202e\u2066-\u2069]", "·", message)
        return 2, sortie.getvalue(), message + ("" if message.endswith("…") else "\n")
    except simuler.Panne as panne:
        # Le système a ses mots pour dire pourquoi.
        message = str(panne).partition(" impossible : ")[0] + " impossible : …"
        return 3, sortie.getvalue(), message.replace("\\", "/")
    finally:
        os.chdir(ici)


def ecrire_tableau(alea):
    """Un tableau au hasard : séparateur, fins de ligne, guillemets, lignes vides et fautes."""
    fautif = alea.random() < 0.3
    lignes = [["site", "postes", "simultanes", "minutes", "creneau"]]
    for rang in range(alea.choice([1, 2, 5, 12, 200 if alea.random() < 0.2 else 3])):
        genre = alea.choice([genre for genre in maintenance.deploiement.GENRES if genre != "valeur impossible"])
        nom = alea.choice(["Site %d", "Dépôt %d", "Lyon; étage %d", "Lyon, étage %d", 'Dit "le %d"', "日本 %d",
                           " Bords %d "]) % rang
        lignes.append([nom, *(str(max(1, valeur)) for valeur in maintenance.deploiement.tirer(alea, genre))])
        if fautif and alea.random() < 0.6:
            case = alea.randrange(5)
            lignes[-1][case] = alea.choice(["", "douze", "0", "-5", "1.5", "100001", "9" * 18, "9" * 19, "N" * 41,
                                            "\x1b[31m", "a\u202eb"])
        if fautif and alea.random() < 0.1:
            lignes[-1] = lignes[-1][:alea.randrange(1, 5)] + ["7"] * alea.choice([0, 4])
        if alea.random() < 0.1:
            lignes.append(alea.choice([[""], ["", "", "", "", ""], [" ", ""]]))
    separateur, fin = alea.choice(";,"), alea.choice(["\n", "\r\n"])

    def case(champ):
        if any(signe in champ for signe in (separateur, '"', "\n")) or alea.random() < 0.1:
            return '"%s"' % champ.replace('"', '""')
        return champ
    texte = fin.join(separateur.join(map(case, ligne)) for ligne in lignes) + alea.choice(["", fin])
    return (alea.choice(["", "\ufeff"]) + texte).encode("utf-8")


def essais_maintenance(alea):
    essais = []

    def ajouter(nom, contenu, export="", remplacer=False, present=None, tableau="mes sites é.csv"):
        """Lance le témoin dans un dossier à lui, puis note ce qu'il répond et ce qu'il écrit."""
        fichiers = {} if contenu is None else {tableau: contenu}
        if present is not None:
            fichiers[export] = present
        with tempfile.TemporaryDirectory() as dossier:
            corpus.deposer(fichiers, dossier)
            avant = corpus.contenu(dossier)
            code, sortie, erreur = simuler_avec_le_temoin(dossier, tableau, export, remplacer)
            changements = corpus.changes(avant, corpus.contenu(dossier))
        arguments = [tableau] + (["--export", export] if export else []) + (["--remplacer"] if remplacer else [])
        essais.append(Essai("maintenance, " + nom, "maintenance", arguments, fichiers, b"", code, sortie, erreur,
                            changements))

    fournis = (invite.RACINE / "examples" / "maintenance" / "sites-fictifs.csv").read_bytes()
    ajouter("sites fournis", fournis, "plan.json")
    ajouter("export présent", fournis, "plan.json", present=b"ancien")
    ajouter("export remplacé", fournis, "plan é.json", remplacer=True, present=b"ancien")
    ajouter("export sur le tableau", fournis, "mes sites é.csv", remplacer=True)
    ajouter("export dans un dossier absent", fournis, "absent/plan.json")
    ajouter("fichier absent", None)
    exacts = ["Seuil;30;5;12;72", "Seuil raté;30;5;12;71", "Un poste;1;1;1;1", "Incomplète;31;5;12;90",
              "Trop court;30;4;12;10", "Plus que tous;3;9;7;7", "Limites;100000;1;100000;100000"]
    ajouter("seuils", (ENTETE + "\n".join(exacts)).encode("utf-8"), "seuils.json")
    for rang, contenu in enumerate([
            "", " \n", "\ufeff", "nom;postes\nA;1\n", ENTETE, "\n" + ENTETE, ENTETE + "A;30;4;12\n",
            ENTETE + "A;30;4;12;90\n\nB;trente;4;12;90\n", ENTETE + "A;30;4;12,5;90\n",
            ENTETE + "A;30;4;;90\n;30;4;12;90\n", ENTETE + "A;30;4;12;90\nB;30;0;12;90\n",
            ENTETE + "A\x1b[31m;30;4;12;90\n", ENTETE + '"A;30;4;12;90\n', ENTETE + '"A"x;30;4;12;90\n',
            ENTETE + '"A\nB";30;4;12;90\nC;1;1;1;x\n', ENTETE + "A;1;1;1;x\n" * 14,
            (ENTETE + "Siège;30;4;12;90\n").encode("cp1252"), ENTETE + "A;30;4;12;90\n" * 201,
            ENTETE + "A" * 65536, ENTETE + "x\n" * 40000]):
        ajouter("refus %d" % rang, contenu if isinstance(contenu, bytes) else contenu.encode("utf-8"))
    for rang in range(24):
        ajouter("au hasard %d" % rang, ecrire_tableau(alea), "plan.json" if rang % 4 == 0 else "")
    return essais


# --- Classement ---

HABITUELLES = {
    "images": "jpg jpeg png gif webp svg", "documents": "pdf txt md doc docx odt", "tableaux": "csv xls xlsx ods",
    "archives": "zip 7z tar gz rar"}
DOSSIER = "à ranger"


def prevoir(fichiers, regles):
    """Déplacements attendus, et noms laissés."""
    places = {extension: dossier for dossier, extensions in regles.items() for extension in extensions}
    premiers = {nom.split("/")[1] for nom in fichiers if nom.startswith(DOSSIER + "/")}
    occupes = {nom.lower() for nom in fichiers}
    deplacements, laisses = [], []
    for nom in sorted(premiers):
        racine, point, extension = nom.rpartition(".")
        place = places.get(extension.lower()) if racine and point else None
        if "%s/%s" % (DOSSIER, nom) not in fichiers or nom.startswith(".") or place is None:
            laisses.append(nom)
            continue
        rang, cible = 1, "%s/%s" % (place, nom)
        while ("%s/%s" % (DOSSIER, cible)).lower() in occupes:
            rang += 1
            cible = "%s/%s (%d).%s" % (place, racine, rang, extension)
        occupes.add(("%s/%s" % (DOSSIER, cible)).lower())
        deplacements.append((nom, cible))
    return deplacements, laisses


def raconter(deplacements, laisses, applique, en_json):
    if en_json:
        return json.dumps({
            "applique": applique,
            "deplacements": [{"de": de, "vers": vers, "echec": None} for de, vers in deplacements],
            "laisses": laisses}, ensure_ascii=False, indent=2) + "\n"
    lignes = aligner([("Fichier", "Destination"), *deplacements], {0, 1}) + [""]
    if applique:
        lignes.append("%d déplacés, 0 échecs, %d laissés." % (len(deplacements), len(laisses)))
    else:
        lignes.append("%d à déplacer, %d laissés. Rien n'a changé, --appliquer le fait." % (
            len(deplacements), len(laisses)))
    return "\n".join(lignes) + "\n"


def melanger(alea):
    """Un dossier désordonné, avec des noms déjà pris dans les sous-dossiers."""
    noms = set()
    for _ in range(alea.randint(3, 40)):
        racine = alea.choice(["photo", "Été 2026", "plan (2)", "a.b", "notes", ".caché", "日本", "x" * 60])
        noms.add(racine + alea.choice(["", ".jpg", ".JPG", ".png", ".txt", ".tar.gz", ".csv", ".inconnu", ".", ".Pdf"]))
    # Deux noms qui ne diffèrent que par leurs majuscules sont le même fichier pour Windows.
    uniques = {nom.lower().rstrip("."): nom for nom in sorted(noms)}.values()
    fichiers = {"%s/%s" % (DOSSIER, nom): ("contenu de " + nom).encode("utf-8") for nom in uniques if nom[-1] != "."}
    for nom in list(fichiers):
        if alea.random() < 0.3:
            court = nom.split("/")[1]
            for dossier in ("images", "documents"):
                fichiers["%s/%s/%s" % (DOSSIER, dossier, court)] = b"ancien"
    fichiers[DOSSIER + "/sous-dossier/reste.txt"] = b"reste"
    return fichiers


def essais_classement(alea):
    essais = []
    regles = {dossier: extensions.split() for dossier, extensions in HABITUELLES.items()}

    def ajouter(nom, fichiers, options=(), regles=regles):
        """Aperçu, application, puis aperçu du résultat : il n'y a plus rien à ranger."""
        deplacements, laisses = prevoir(fichiers, regles)
        en_json = "--json" in options
        essais.append(Essai("classement, aperçu, " + nom, "classer", [DOSSIER, *options], fichiers, b"", 0,
                            raconter(deplacements, laisses, False, en_json)))
        ranges, changements, dossiers = dict(fichiers), {}, set()
        for de, vers in deplacements:
            de, vers = "%s/%s" % (DOSSIER, de), "%s/%s" % (DOSSIER, vers)
            changements["- " + de], changements[vers] = b"", ranges.pop(de)
            ranges[vers] = changements[vers]
            dossiers.add(vers.rpartition("/")[0])
        for dossier in dossiers:
            if not any(un.startswith(dossier + "/") for un in fichiers):
                changements["+ " + dossier] = b""
        essais.append(Essai("classement, application, " + nom, "classer", [*options, "--appliquer", DOSSIER], fichiers,
                            b"", 0, raconter(deplacements, laisses, True, en_json), "", changements))
        encore, laisses = prevoir(ranges, regles)
        if encore:
            raise invite.Panne("le témoin ne range pas en une fois : %s" % encore)
        essais.append(Essai("classement, déjà rangé, " + nom, "classer", [DOSSIER, *options], ranges, b"", 0,
                            raconter([], laisses, False, en_json)))

    def refuser(nom, code, erreur, fichiers, arguments):
        essais.append(Essai("classement, " + nom, "classer", arguments, fichiers, b"", code, "", erreur))

    for rang in range(10):
        ajouter("au hasard %d" % rang, melanger(alea), ["--json"] if rang % 2 else [])
    fichiers = melanger(alea)
    fichiers["mes règles.json"] = '{"À lire": ["TXT", "pdf"],\n "vues": ["jpg", "png", "gz"]}'.encode("utf-8")
    ajouter("avec des règles", fichiers, ["--regles", "mes règles.json"], {"À lire": ["txt", "pdf"],
                                                                         "vues": ["jpg", "png", "gz"]})
    un = {DOSSIER + "/a.txt": b"a"}
    for nom, contenu, erreur in [
            ("règles incomplètes", '{"a": ["x"]', "ligne 1, colonne 12 : …"),
            ("règles sans objet", "[]", "un objet est attendu\n"),
            ("dossier ailleurs", '{"../a": ["txt"]}', "« ../a » n'est pas un nom de dossier simple\n"),
            ("dossier parent", '{"..": ["txt"]}', "« .. » n'est pas un nom de dossier simple\n"),
            ("autre disque", '{"C:": ["txt"]}', "« C: » n'est pas un nom de dossier simple\n"),
            ("extension double", '{"a": ["txt"], "b": ["TXT"]}', "l'extension txt est donnée deux fois\n"),
            ("extension incorrecte", '{"a": [1]}', "a a une extension qui n'est pas un texte\n"),
            ("liste absente", '{"a": "txt"}', "a attend une liste d'extensions\n")]:
        refuser(nom, 2, "r.json : " + erreur, {**un, "r.json": contenu.encode("utf-8")},
                [DOSSIER, "--regles", "r.json", "--appliquer"])
    refuser("règles absentes", 3, "lecture de r.json impossible : introuvable\n", un, [DOSSIER, "--regles", "r.json"])
    refuser("dossier absent", 3, "lecture de ailleurs impossible : introuvable\n", un, ["ailleurs", "--appliquer"])
    refuser("dossier oublié", 2, "donner un seul dossier à ranger\n", un, ["--appliquer"])
    refuser("place prise par un fichier", 2, "documents existe déjà et n'est pas un dossier\n",
            {**un, DOSSIER + "/documents": b"pas un dossier"}, [DOSSIER, "--appliquer"])
    return essais


# --- Exécution ---

APPLICATIONS = {"analyse": essais_journaux, "classer": essais_classement, "maintenance": essais_maintenance}


def journal_long(lignes):
    """Un journal correct, que sa taille ne doit pas faire garder en mémoire."""
    return b"".join(b"%s|%d|message %d\n" % (NIVEAUX[rang % 3].encode(), rang % 60001, rang) for rang in range(lignes))


def conclure(moteur, essais, reponses):
    fautes = 0
    for essai, reponse in zip(essais, reponses):
        ecarts = juger(essai, reponse)
        fautes += bool(ecarts)
        if ecarts:
            print("%s, %s : %s" % (essai.nom, moteur, " ; ".join(ecarts)[:3000]))
    detail = ", ".join("%s %d" % (nom, sum(un.application == nom for un in essais)) for nom in APPLICATIONS)
    print("%s : %d essais (%s), %d écart(s)." % (moteur, len(essais), detail, fautes))
    return fautes


def conclure_memoire(pics, unite):
    """Dix fois plus de lignes ne doivent presque rien changer à la mémoire."""
    (petit, avant), (grand, apres) = pics
    print("Mémoire de l'analyse native : %d lignes, %d %s ; %d lignes, %d %s." % (
        petit, avant, unite, grand, apres, unite))
    if apres > avant * 1.25:
        print("la mémoire grandit avec le journal")
        return 1
    return 0


def par_le_banc(essais, tailles):
    noms = list(APPLICATIONS)
    sources = {nom: (EXEMPLES / (nom + ".nova")).read_bytes() for nom in noms}
    demandes = [invite.Demande(["build", "--rust", "rust", nom + ".nova"], {nom + ".nova": sources[nom]})
                for nom in noms]
    for un in essais:
        source = un.application + ".nova"
        demandes.append(invite.Demande(["run", source, *un.arguments],
                                       {**un.fichiers, source: sources[un.application]}, un.entree))
    reponses = invite.executer(demandes, delai=300)
    for nom, produit in zip(noms, reponses):
        if produit.code:
            raise invite.Panne("%s : traduction refusée\n%s" % (nom, produit.message))
    fautes = conclure("Interpréteur", essais, reponses[len(noms):])
    natif.reunir([produit.ecrits for produit in reponses[:len(noms)]])
    programme = natif.compiler("1")
    demandes = [(noms.index(un.application), invite.Demande(un.arguments, un.fichiers, un.entree)) for un in essais]
    # La première lecture prépare des tampons qui resservent ensuite : elle ne compte pas.
    demandes += [(noms.index("analyse"), invite.Demande([], {}, journal_long(taille)))
                 for taille in (tailles[0], *tailles)]
    reponses = natif.lancer(programme, demandes)
    fautes += conclure("Natif", essais, reponses)
    pics = [(taille, int(reponse.ecrits["allocations"].split()[2]))
            for taille, reponse in zip(tailles, reponses[len(essais) + 1:])]
    return fautes + conclure_memoire(pics, "octets demandés")


def par_un_executable(moteur, essais, tailles):
    suffixe = ".exe" if os.name == "nt" else ""
    presque_rien = {nom: os.environ[nom] for nom in ("SYSTEMROOT",) if nom in os.environ}
    fautes = 0
    with tempfile.TemporaryDirectory(prefix="applications é ") as produits:
        def construire(nom):
            programme = Path(produits) / (nom + suffixe)
            subprocess.run([str(moteur), "build", str(EXEMPLES / (nom + ".nova")), str(programme)], check=True, timeout=300)
            return str(programme)
        with ThreadPoolExecutor(os.cpu_count()) as ouvriers:
            programmes = dict(zip(APPLICATIONS, ouvriers.map(construire, APPLICATIONS)))

            def lancer(commande, un, environnement=None):
                with tempfile.TemporaryDirectory(prefix="données à ") as dossier:
                    corpus.deposer(un.fichiers, dossier)
                    demande = invite.Demande(un.arguments, un.fichiers, un.entree)
                    return corpus.lancer(commande + un.arguments, dossier, demande, environnement)
            interpretes = list(ouvriers.map(
                lambda un: lancer([str(moteur), "run", str(EXEMPLES / (un.application + ".nova"))], un), essais))
            natifs = list(ouvriers.map(lambda un: lancer([programmes[un.application]], un, presque_rien), essais))
        fautes += conclure("Interpréteur", essais, interpretes) + conclure("Natif", essais, natifs)
        pics = []
        for taille in tailles:
            journal = Path(produits) / "journal.txt"
            journal.write_bytes(journal_long(taille))
            pics.append((taille, mesurer.pic(programmes["analyse"], journal)))
    return fautes + (conclure_memoire(pics, "octets au plus haut") if all(pic for _, pic in pics) else 0)


def main():
    options = argparse.ArgumentParser(description="Éprouve les applications de l'édition moderne.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="données au hasard, 1 par défaut")
    options.add_argument("--cas", default="", metavar="MOT", help="seulement les essais dont le nom contient ce mot")
    choix = options.parse_args()
    alea = random.Random(choix.graine)
    try:
        essais = [un for creer in APPLICATIONS.values() for un in creer(alea) if choix.cas in un.nom]
        print("Graine %d." % choix.graine)
        if choix.moteur:
            fautes = par_un_executable(choix.moteur.resolve(), essais, (50000, 500000))
        else:
            fautes = par_le_banc(essais, (5000, 50000))
    except (invite.Panne, subprocess.SubprocessError) as panne:
        print(panne, file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
