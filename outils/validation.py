"""Lit le résultat de la validation automatique sur GitHub. Lecture seule, sans compte.

  py -3 outils/validation.py                   le commit présent, sinon la dernière exécution
  py -3 outils/validation.py --attendre        de même, après avoir attendu la fin
  py -3 outils/validation.py --commit 88a66d4  un autre commit
  py -3 outils/validation.py --detail          ajoute les résultats affichés par chaque étape
  py -3 outils/validation.py --serie genesis   la validation d'une branche genesis/…

Code 0 : réussite. Code 1 : échec. Code 2 : résultat inconnu. Python 3.8+, bibliothèque
standard. GitHub accorde 60 lectures par heure sans compte. Un appel en demande six au plus,
et une attente une de plus par minute.
"""
import argparse
import http.client
import json
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
PATIENCE, ANNONCE, PAUSE = 15 * 60, 5 * 60, 60  # secondes
ESSAIS = 3  # lectures d'une même page, quand le réseau la coupe
SANS_EFFET = re.compile(r"docs/.*|[^/]*\.md")  # comme « paths-ignore » dans validation.yml
INTERNES = re.compile(r"Set up job|Complete job|Post .*")  # étapes ajoutées par GitHub
ETATS = {"success": "réussi", "failure": "ÉCHEC", "skipped": "non fait", "cancelled": "annulé"}


class Inconnu(Exception):
    """Le résultat n'est pas disponible."""


def git(*arguments):
    resultat = subprocess.run(["git", *arguments], cwd=str(RACINE), stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, encoding="utf-8", errors="replace")
    if resultat.returncode:
        raise Inconnu("git %s a échoué" % arguments[0])
    return resultat.stdout.strip()


def depot():
    trouve = re.search(r"github\.com[:/]([^/]+/[^/]+?)(\.git)?$", git("remote", "get-url", "origin"))
    if not trouve:
        raise Inconnu("le dépôt distant n'est pas sur GitHub")
    return trouve.group(1)


def limite(entetes):
    """Heure à laquelle GitHub accorde de nouvelles lectures, s'il n'en reste aucune."""
    if entetes.get("X-RateLimit-Remaining") != "0":
        return ""
    heure = time.localtime(int(entetes.get("X-RateLimit-Reset", "0")))
    return ", limite de lecture atteinte jusqu'à %s" % time.strftime("%H:%M", heure)


def lire(nom, chemin):
    for essai in range(ESSAIS):
        try:
            with urllib.request.urlopen("https://api.github.com/repos/%s/%s" % (nom, chemin), timeout=30) as reponse:
                return json.load(reponse)
        except urllib.error.HTTPError as erreur:
            raise Inconnu("GitHub répond %d%s" % (erreur.code, limite(erreur.headers)))
        except (OSError, http.client.HTTPException) as erreur:
            motif = erreur
        time.sleep(2 * essai)
    raise Inconnu("GitHub est injoignable : %s" % motif)


def trouver(nom, serie, commit, attendre):
    """Exécution du commit si elle existe, sinon la plus récente."""
    debut = time.monotonic()
    while True:
        executions = lire(nom, "actions/workflows/%s.yml/runs?per_page=50" % serie)["workflow_runs"]
        if not executions:
            raise Inconnu("aucune exécution")
        voulue = next((e for e in executions if e["head_sha"] == commit), None)
        execution, attente = voulue or executions[0], time.monotonic() - debut
        # Après un envoi, GitHub met parfois quelques minutes à annoncer la nouvelle exécution.
        annoncee = voulue or attente > ANNONCE or not code_change(execution["head_sha"], commit)
        if not attendre or (annoncee and execution["status"] == "completed"):
            return execution
        if attente > PATIENCE:
            raise Inconnu("toujours en cours après %d minutes" % (PATIENCE // 60))
        time.sleep(PAUSE)


def code_change(ancien, commit):
    """Fichiers changés depuis l'exécution et qui pourraient en modifier le résultat."""
    return [nom for nom in git("diff", "--name-only", ancien, commit).splitlines() if not SANS_EFFET.fullmatch(nom)]


def afficher(serie, commit, attendre, detail):
    nom, commit = depot(), git("rev-parse", commit + "^{commit}")
    execution = trouver(nom, serie, commit, attendre)
    fini, reussi = execution["status"] == "completed", execution["conclusion"] == "success"
    print("Exécution n°%d, commit %s : %s" % (execution["run_number"], execution["head_sha"][:7],
          "en cours" if not fini else "RÉUSSIE" if reussi else "ÉCHEC"))
    print(execution["html_url"])
    for travail in lire(nom, "actions/runs/%d/jobs" % execution["id"])["jobs"]:
        print("\n%s" % travail["name"])
        for etape in travail["steps"]:
            if not INTERNES.fullmatch(etape["name"]):
                print("  %-9s %s" % (ETATS.get(etape["conclusion"], "en cours"), etape["name"]))
        if detail or travail["conclusion"] == "failure":
            for note in lire(nom, "check-runs/%d/annotations" % travail["id"]):
                print("\n  [%s]\n    %s" % (note["title"] or "GitHub", note["message"].replace("\n", "\n    ")))
    if execution["head_sha"] != commit:
        changes = code_change(execution["head_sha"], commit)
        print("\nAucune exécution pour le commit %s. Depuis celle-ci, %s." % (commit[:7],
              "du code a changé : " + ", ".join(changes[:5]) if changes else "seule la documentation a changé"))
        if changes:
            return 2
    return 2 if not fini else 0 if reussi else 1


def main():
    options = argparse.ArgumentParser(description="Résultat de la validation automatique.")
    options.add_argument("--commit", default="HEAD", help="commit à examiner, le présent par défaut")
    options.add_argument("--serie", default="validation", metavar="NOM", help="fichier de .github/workflows, sans .yml")
    options.add_argument("--attendre", action="store_true", help="attend la fin de l'exécution")
    options.add_argument("--detail", action="store_true", help="affiche aussi les résultats de chaque étape")
    choix = options.parse_args()
    try:
        return afficher(choix.serie, choix.commit, choix.attendre, choix.detail)
    except Inconnu as erreur:
        print("Résultat inconnu : %s." % erreur)
        return 2


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
