"""Éprouve examples/next/bilan.nova, qui réemploie les modules du jeu et du service de scores.

Le témoin calcule chaque ligne du bilan de son côté. Une règle de score est ensuite changée dans
le seul fichier regles.nova : les parties d'avant doivent être refusées, celles d'après acceptées,
avec le même outil nova.

  py -3 outils/bilan.py                                banc invité, voir outils/invite.py
  py -3 outils/bilan.py --moteur target/release/nova   vrais processus, vrai service

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import invite
import jeu
import natif
import reseau
import service

EXEMPLES = invite.RACINE / "examples" / "next"
REGLE = (b"game.score + 10 * level", b"game.score + 15 * level")


def sources(est_changee=False):
    """Le programme et ses modules, avec l'autre règle de score si on le demande."""
    fichiers = {"bilan.nova": (EXEMPLES / "bilan.nova").read_bytes()}
    for dossier in ("balises", "scores"):
        for un in (EXEMPLES / dossier).glob("*.nova"):
            fichiers["%s/%s" % (dossier, un.name)] = un.read_bytes()
    if est_changee:
        regles = fichiers["balises/regles.nova"]
        if regles.count(REGLE[0]) != 1:
            raise invite.Panne("la règle de score n'est plus écrite comme prévu")
        fichiers["balises/regles.nova"] = regles.replace(*REGLE)
    return fichiers


def ligne(nom, texte):
    """Cases d'une ligne du bilan, et son score."""
    graine, masques = jeu.lire(texte)
    partie, en_pause, gestes, tenue = jeu.Partie(graine), 0, 0, 0
    for masque in masques:
        partie.avancer(masque)
        en_pause += partie.phase == "paused"
        gestes += masque % 16 != tenue
        tenue = masque % 16
    minutes = (partie.pas - en_pause) / 7200

    def par_minute(combien):
        return "%.1f" % (combien / minutes) if minutes else "-"
    return [nom, str(partie.score), str(partie.niveau), str(partie.pas // 120),
            par_minute(partie.ramassees), par_minute(gestes)], partie.score


def bilan(parties):
    """Sortie attendue, et meilleur score."""
    lignes = [ligne(nom, texte) for nom, texte in parties]
    table = [["Partie", "Score", "Niveau", "Secondes", "Balises/min", "Gestes/min"]] + [cases for cases, _ in lignes]
    larges = [max(map(len, colonne)) for colonne in zip(*table)]
    ecrites = ["  ".join([cases[0].ljust(larges[0])] + [un.rjust(large) for un, large in zip(cases[1:], larges[1:])])
               for cases in table]
    return "\n".join(ecrites) + "\n", max(score for _, score in lignes)


def essais(alea):
    """Nom, règle changée, arguments, fichiers, réponse du service, code, sortie, erreur, dépôt attendu."""
    parties = {}
    for prime in (10, 15):
        jeu.Partie.PRIME = prime
        for rang, combien in enumerate((400, 5000, 9000)):
            graine = alea.randrange(1000)
            parties[prime, rang] = jeu.enregistrer(graine, jeu.piloter(alea, graine, combien))[0]
    trouves = []
    for prime in (10, 15):
        jeu.Partie.PRIME = prime
        nommees = [("partie %d é.txt" % rang, parties[prime, rang]) for rang in range(3)]
        table, meilleur = bilan(nommees)
        fichiers, noms = dict(nommees), [nom for nom, _ in nommees]
        depot = ["--service", "40000", "--joueur", "Zoé Z"]
        est_changee = prime == 15
        trouves += [
            ("trois parties", est_changee, noms, fichiers, None, 0, table, "", None),
            ("dépôt", est_changee, depot + noms, fichiers, {"rang": 2, "total": 5}, 0,
             table + "Zoé Z, %d points : rang 2 sur 5\n" % meilleur, "", meilleur),
        ]
    jeu.Partie.PRIME = 10
    # Une partie jouée avec l'ancienne règle ne peut pas se refaire avec la nouvelle.
    ancienne = parties[10, 2]
    pas = next(rang for rang, (un, autre) in enumerate(zip(*[points(prime, ancienne) for prime in (10, 15)])) if un != autre)
    trouves.append(("ancienne règle", True, ["p"], {"p": ancienne}, None, 1, "",
                    "p, la partie se sépare entre les pas %d et %d\n" % (pas * 600, pas * 600 + 600), None))
    table, meilleur = bilan([("p", ancienne)])
    trouves += [
        ("une bonne, une tronquée", False, ["p", "q"], {"p": ancienne, "q": ancienne[:-40]}, None, 1, table, None, None),
        ("dépôt refusé", False, ["--service=40000", "--joueur=x", "p"], {"p": ancienne}, {"refus": "non"}, 3, table, "refusé : non\n", meilleur),
        ("sans partie", False, [], {}, None, 2, "", "donner au moins une partie enregistrée\n", None),
        ("service sans joueur", False, ["--service", "1", "p"], {"p": ancienne}, None, 2, "",
         "--service attend un port, et va avec --joueur\n", None)]
    return trouves


def points(prime, texte):
    """Empreintes d'une partie, tous les 600 pas, avec cette règle."""
    jeu.Partie.PRIME = prime
    lignes = jeu.enregistrer(*jeu.lire(texte))[0].splitlines()
    jeu.Partie.PRIME = 10
    return [un for un in lignes if un.startswith("point")]


def juger(un, reponse):
    nom, _, _, _, _, code, sortie, erreur, _ = un
    if reponse.code == code and reponse.texte == sortie and (erreur is None or reponse.message == erreur):
        return 0
    print("%s : code %d, %r, %r au lieu de %d, %r, %r" % (nom, reponse.code, reponse.texte, reponse.message, code, sortie, erreur))
    return 1


def par_le_banc(tous):
    demandes = [invite.Demande(["build", "--rust", "rust", "bilan.nova"], sources(changee)) for changee in (False, True)]
    seules = []
    for nom, changee, arguments, fichiers, reponse, *_ in tous:
        donnees = {nom: texte.encode("utf-8") for nom, texte in fichiers.items()}
        if reponse:
            donnees[reseau.NOM] = service.scenario([("recoit", 1, reseau.trame(json.dumps(reponse).encode("utf-8")))])
        seules.append((int(changee), invite.Demande(arguments, donnees)))
        demandes.append(invite.Demande(["run", "bilan.nova", *arguments], {**sources(changee), **donnees}))
    reponses = invite.executer(demandes, delai=300)
    if any(produit.code for produit in reponses[:2]):
        raise invite.Panne(reponses[0].message + reponses[1].message)
    natif.reunir([produit.ecrits for produit in reponses[:2]])
    natives = natif.lancer(natif.compiler("1"), seules)
    fautes = 0
    for titre, recues in (("Interpréteur", reponses[2:]), ("Natif", natives)):
        ecarts = 0
        for un, recue in zip(tous, recues):
            ecarts += juger(un, recue)
            envoye = recue.ecrits.get(reseau.NOM + "/1", b"")
            attendu = {"depot": {"joueur": un[2][1].split("=")[-1] if "=" in un[2][1] else un[2][3], "points": un[8]}} if un[8] is not None else None
            if (json.loads(envoye[4:]) if envoye else None) != attendu:
                ecarts += 1
                print("%s : %r envoyé au lieu de %r" % (un[0], envoye, attendu))
        print("%s : %d bilans, %d écart(s)." % (titre, len(tous), ecarts))
        fautes += ecarts
    return fautes


def par_un_executable(moteur, tous):
    """Chaque dépôt va au vrai service écrit en NOVA."""
    fautes = 0
    with tempfile.TemporaryDirectory(prefix="bilan é ") as travail:
        travail = Path(travail)
        suffixe = ".exe" if os.name == "nt" else ""
        commandes = {"Interpréteur": {}, "Natif": {}}
        for changee in (False, True):
            dossier = travail / str(changee)
            for nom, contenu in sources(changee).items():
                (dossier / nom).parent.mkdir(parents=True, exist_ok=True)
                (dossier / nom).write_bytes(contenu)
            produit = travail / ("bilan-%s%s" % (changee, suffixe))
            subprocess.run([str(moteur), "build", str(dossier / "bilan.nova"), str(produit)], check=True, timeout=300)
            commandes["Interpréteur"][changee] = [str(moteur), "run", str(dossier / "bilan.nova")]
            commandes["Natif"][changee] = [str(produit)]
        for titre, lancements in commandes.items():
            ecarts = 0
            for un in tous:
                nom, changee, arguments, fichiers, reponse, code, sortie, erreur, points_deposes = un
                if reponse and "refus" in reponse:
                    continue  # le vrai service ne refuse pas ce dépôt
                donnees = travail / "donnees"
                donnees.mkdir()
                for fichier, texte in fichiers.items():
                    (donnees / fichier).write_bytes(texte.encode("utf-8"))

                def lancer(port="40000"):
                    voulus = [port if argument == "40000" else argument for argument in arguments]
                    proc = subprocess.run(lancements[changee] + voulus, cwd=str(donnees), capture_output=True, timeout=120, check=False)
                    return invite.Reponse(proc.returncode, 0, proc.stdout, proc.stderr, {})
                if reponse:
                    serveur = [str(moteur), "run", str(EXEMPLES / "scores" / "serveur.nova")]
                    with service.service(serveur, ["--fichier", "scores.txt"], donnees) as (_, port):
                        recue = lancer(str(port))
                        garde = json.loads((donnees / "scores.txt").read_text("utf-8"))
                        if garde != {"joueur": "Zoé Z", "points": points_deposes}:
                            ecarts += 1
                            print("%s : %r gardé" % (nom, garde))
                    un = (*un[:6], sortie.replace("rang 2 sur 5", "rang 1 sur 1"), *un[7:])
                else:
                    recue = lancer()
                ecarts += juger(un, recue)
                shutil.rmtree(str(donnees))
            print("%s : bilans et dépôts au vrai service, %d écart(s)." % (titre, ecarts))
            fautes += ecarts
    return fautes


def main():
    options = argparse.ArgumentParser(description="Éprouve le bilan de parties écrit en NOVA.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="parties au hasard, 1 par défaut")
    choix = options.parse_args()
    print("Graine %d." % choix.graine)
    tous = essais(random.Random(choix.graine))
    try:
        fautes = par_un_executable(choix.moteur.resolve(), tous) if choix.moteur else par_le_banc(tous)
    except (invite.Panne, subprocess.SubprocessError, OSError, ValueError) as panne:
        print("%s : %s" % (type(panne).__name__, panne), file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
