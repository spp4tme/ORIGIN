"""Vérifie le simulateur de fenêtre de maintenance, lancé comme par une personne.

Tout se passe dans une copie, dont le dossier a des espaces et des accents. Les résultats sont
comparés à la référence de outils/deploiement.py, qui compte les vagues une par une. Contrat :
docs/MAINTENANCE.md. Python 3.8+, bibliothèque standard.

  py -3 outils/maintenance.py --moteur target/release/nova.exe
"""
import argparse
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import deploiement
from temoin_nova2 import comparer

RACINE = Path(__file__).resolve().parents[1]
ENTETE = "site;postes;simultanes;minutes;creneau\n"
CLES = ["site", "postes", "simultanes", "minutes", "creneau", "etat", "vagues", "duree", "marge", "minimum", "conseil"]


def attendre(site, postes, simultanes, minutes, creneau):
    """Résultats d'un site, sans aucune formule de NOVA."""
    vagues, duree, tient, minimum = (reponse for _, _, reponse in
                                     deploiement.attendre(postes, simultanes, minutes, creneau))
    conseil = None
    if minimum > 0 and not tient:
        autre = deploiement.compter(postes, minimum) * minutes
        conseil = {"simultanes": minimum, "duree": autre, "marge": creneau - autre}
    etat = "tient" if tient else "dépasse" if minimum > 0 else "impossible"
    valeurs = [site, postes, simultanes, minutes, creneau, etat, vagues, duree, creneau - duree,
               minimum if minimum > 0 else None, conseil]
    return dict(zip(CLES, valeurs))


class Essai:
    def __init__(self, racine, moteur):
        self.racine, self.moteur = Path(racine), str(Path(moteur).resolve())
        for dossier in "calculs", "maintenance":
            shutil.copytree(str(RACINE / "examples" / dossier), str(self.racine / "examples" / dossier))

    def lancer(self, *arguments, nova=None):
        """Code de retour, sortie et erreurs. Le dossier courant n'est ni celui du script, ni celui du projet."""
        script = self.racine / "examples" / "maintenance" / "simuler.py"
        commande = [sys.executable, str(script), *map(str, arguments), "--nova", nova or self.moteur]
        proc = subprocess.run(commande, capture_output=True, timeout=60, check=False, cwd=str(self.racine),
                              env=dict(os.environ, PYTHONUTF8="1"))
        return proc.returncode, *(flux.decode("utf-8").replace("\r\n", "\n") for flux in (proc.stdout, proc.stderr))

    def ecrire(self, nom, contenu):
        fichier = self.racine / nom
        fichier.write_bytes(contenu if isinstance(contenu, bytes) else contenu.encode("utf-8"))
        return fichier


def verifier_sites_fournis(essai):
    """La sortie est celle du contrat, au caractère près. L'export dit la même chose."""
    contrat = (RACINE / "docs" / "MAINTENANCE.md").read_text("utf-8")
    tableau = re.search(r"```text\n(Site .*?)```", contrat, re.S).group(1)
    ecarts = comparer("sites fournis", (1, tableau, ""), essai.lancer())
    export = essai.racine / "plan é.json"
    code, sortie, erreur = essai.lancer("--export", export.name)
    ecarts += comparer("premier export", (1, tableau + "Export écrit dans plan é.json.\n", ""), (code, sortie, erreur))
    contenu = export.read_bytes()
    attendu = {"version": 1, "source": "sites-fictifs.csv", "unite": "minute", "sites": [
        attendre("Agence Nord", 30, 4, 12, 90), attendre("Siège", 24, 6, 15, 90), attendre("Dépôt Sud", 18, 6, 40, 30)]}
    ecarts += comparer("contenu de l'export", attendu, json.loads(contenu.decode("ascii")))
    # Un export n'en efface un autre que si on le demande, et jamais le tableau lu.
    code, sortie, erreur = essai.lancer("--export", export.name)
    ecarts += comparer("second export", (2, "", True, contenu),
                       (code, sortie, "existe déjà" in erreur, export.read_bytes()))
    essai.ecrire(export.name, "ancien")
    ecarts += comparer("export remplacé", 1, essai.lancer("--export", export.name, "--remplacer")[0])
    ecarts += comparer("export remplacé, contenu", contenu, export.read_bytes())
    propre = essai.ecrire("à moi.csv", ENTETE + "Seul;30;5;12;90\n")
    code, sortie, erreur = essai.lancer(propre, "--export", propre, "--remplacer")
    ecarts += comparer("export sur le tableau", (2, "", True, (ENTETE + "Seul;30;5;12;90\n").encode("utf-8")),
                       (code, sortie, "est le tableau lu" in erreur, propre.read_bytes()))
    code, sortie, _ = essai.lancer(propre)
    ecarts += comparer("un site qui tient", (0, True, True), (code, "72 min" in sortie, "marge de 18 min" in sortie))
    restes = [fichier.name for fichier in essai.racine.iterdir() if fichier.suffix == ".tmp"]
    ecarts += comparer("fichiers provisoires", [], restes)
    print("Sites fournis : tableau du contrat, export, refus d'effacer, %d écart(s)." % ecarts)
    return ecarts


def verifier_tableaux(essai):
    """Un tableau mal écrit donne sa ligne et le code 2, sans aucun calcul."""
    refuses = [
        ("", "ligne 1 : l'en-tête attendu est"), ("nom;postes\nA;1\n", "ligne 1 : l'en-tête attendu est"),
        (ENTETE, "0 sites"), (ENTETE + "A;30;4;12\n", "ligne 2 : 4 colonnes au lieu de 5"),
        (ENTETE + "A;30;4;12;90\n\nB;trente;4;12;90\n", "ligne 4 : postes vaut « trente »"),
        (ENTETE + "A;30;4;12,5;90\n", "ligne 2 : minutes vaut « 12,5 »"),
        (ENTETE + "A;30;4;;90\n;30;4;12;90\n", "ligne 3 : le nom du site"),
        (ENTETE + "A;30;4;12;90\nB;30;0;12;90\n", "ligne 3 : chaque nombre va de 1 à 100000"),
        (ENTETE + "A;30;4;12;100001\n", "ligne 2 : chaque nombre va de 1 à 100000"),
        (ENTETE + "A;99999999999999999999;4;12;90\n", "ligne 2 : postes vaut"),
        (ENTETE + "A\x1b[31m;30;4;12;90\n", "ligne 2 : le nom du site"),
        (ENTETE + '"A;30;4;12;90\n', "guillemets mal placés"),
        (ENTETE.encode("utf-8") + "Siège;30;4;12;90\n".encode("cp1252"), "n'est pas en UTF-8"),
        (ENTETE + "A;30;4;12;90\n" * 201, "201 sites"), (ENTETE + "A" * 65536, "dépasse 65536 octets"),
    ]

    def refuser(rang):
        contenu, attendu = refuses[rang]
        code, sortie, erreur = essai.lancer(essai.ecrire("refus %d.csv" % rang, contenu))
        juste = (code, sortie) == (2, "") and attendu in erreur and "Traceback" not in erreur
        return 0 if juste else comparer("tableau %d" % rang, (2, "", attendu), (code, sortie, erreur))

    with ThreadPoolExecutor(8) as ensemble:
        ecarts = sum(ensemble.map(refuser, range(len(refuses))))
    # Ce qu'Excel et un tableur anglais enregistrent, avec un séparateur dans un nom.
    for contenu in ("\ufeff" + ENTETE + '"Lyon; étage 2";30;4;12;90\n;;;;\n').replace("\n", "\r\n"), (
            ENTETE + '"Lyon; étage 2";30;4;12;90\n').replace(";", ",").replace("Lyon,", "Lyon;"):
        code, sortie, erreur = essai.lancer(essai.ecrire("accepté.csv", contenu))
        ecarts += comparer("tableur", (1, True, ""), (code, "\nLyon; étage 2      30 " in sortie, erreur))
    for arguments, nova, attendu in ((["absent.csv"], None, "lecture de"), ([], "absent.exe", "nova introuvable"),
                                     ([], str(essai.racine / "refus 0.csv"), "nova n'a pas répondu")):
        code, sortie, erreur = essai.lancer(*arguments, nova=nova)
        ecarts += comparer("panne %s" % attendu, (3, "", True), (code, sortie, attendu in erreur))
    print("Tableaux : %d refusés, 2 acceptés, 3 pannes, %d écart(s)." % (len(refuses), ecarts))
    return ecarts


def verifier_calculs(essai, nombre, graine):
    """Des sites au hasard, comparés à la référence."""
    alea, sites = random.Random(graine), []
    for rang in range(nombre):
        genre = alea.choice([genre for genre in deploiement.GENRES if genre != "valeur impossible"])
        sites.append(["Site %d" % rang, *(max(1, valeur) for valeur in deploiement.tirer(alea, genre))])
    tableau = essai.ecrire("au hasard.csv", ENTETE + "".join(";".join(map(str, site)) + "\n" for site in sites))
    code, _, erreur = essai.lancer(tableau, "--export", "au hasard.json")
    attendus = [attendre(*site) for site in sites]
    ecarts = comparer("sites au hasard", (0 if all(un["etat"] == "tient" for un in attendus) else 1, ""), (code, erreur))
    if not ecarts:
        obtenus = json.loads((essai.racine / "au hasard.json").read_text("ascii"))["sites"]
        ecarts += comparer("nombre de sites", nombre, len(obtenus))
        ecarts += sum(comparer(un["site"], un, autre) for un, autre in zip(attendus, obtenus))
    etats = ", ".join("%s %d" % (etat, sum(un["etat"] == etat for un in attendus))
                      for etat in ("tient", "dépasse", "impossible"))
    print("Calculs : %d sites au hasard, graine %d, %s, %d écart(s)." % (nombre, graine, etats, ecarts))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Vérifie le simulateur de fenêtre de maintenance.")
    options.add_argument("--moteur", metavar="BINAIRE", required=True, help="exécutable nova")
    options.add_argument("--essais", type=int, default=60)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    with tempfile.TemporaryDirectory(prefix="maintenance à essayer ") as racine:
        essai = Essai(racine, choix.moteur)
        ecarts = verifier_sites_fournis(essai) + verifier_tableaux(essai)
        ecarts += verifier_calculs(essai, choix.essais, choix.graine)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
