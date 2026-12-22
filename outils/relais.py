"""Contrôle local en lecture seule du suivi ORIGIN. Python 3.8+, bibliothèque standard."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ID = r"[A-Z][A-Z0-9]*-[0-9]+"
STATES = {"ATTENTE", "PRET", "EN_COURS", "BLOQUE", "A_VALIDER", "VALIDE"}
# A_VALIDER : écrit, compilé et relu, mais ses tests n’ont pas encore été exécutés.
WORKABLE = {"PRET", "EN_COURS", "A_VALIDER"}


def inspect_git():
    """Affiche les chemins modifiés sans lire leur contenu ni agir sur l’index."""
    if not shutil.which("git"):
        return "Git indisponible. Examiner les fichiers manuellement."
    if not (ROOT / ".git").exists():
        return "Pas de .git à cette racine. Aucun dépôt parent inspecté."
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env["GIT_OPTIONAL_LOCKS"] = "0"
    try:
        proc = subprocess.run(
            ["git", "--no-pager", "-c", "core.fsmonitor=false", "-c",
             "core.untrackedCache=false", "status", "--short", "--branch",
             "--untracked-files=normal", "--ignore-submodules=all"],
            cwd=ROOT, env=env, capture_output=True, timeout=10,
            encoding="utf-8", errors="replace", check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return "État Git inaccessible. Contrôler manuellement la copie de travail."
    if proc.returncode:
        return "État Git indisponible. Contrôler le dépôt et les permissions."
    lines = proc.stdout.splitlines()
    if len(lines) > 40:
        lines = lines[:40] + ["… liste abrégée, voir git status --short --branch"]
    return "\n".join(lines) or "Aucune ligne renvoyée par Git."


def read_doc(name):
    p = ROOT / "docs" / (name + ".md")
    if p.resolve().parent != ROOT / "docs":
        raise ValueError("chemin hors du dossier docs")
    return p.read_text(encoding="utf-8-sig")


def check(reprise, tasks):
    errors, table = [], {}
    matches = re.findall(r"^Cible[ \t]*:[ \t]*(\S+)[ \t]*$", reprise, re.M)
    target = matches[0] if len(matches) == 1 else ""
    if not target:
        errors.append("Une seule ligne « Cible : ID » est attendue dans REPRISE.md.")
    for row in tasks.splitlines():
        if not row.strip().startswith("|"):
            continue
        cols = [c.strip() for c in row.strip().strip("|").split("|")]
        if not cols or cols[0] == "ID" or re.fullmatch(r"[: -]+", cols[0]):
            continue
        if len(cols) < 3 or not re.fullmatch(ID, cols[0]):
            errors.append("Ligne de tâche mal formée dans TACHES.md.")
            continue
        name, state, deps = cols[:3]
        if name in table:
            errors.append("ID en double : " + name)
        if state not in STATES:
            errors.append("Statut inconnu pour " + name)
        table[name] = (state, [] if deps in ("", "-", "—") else
                       [d.strip() for d in deps.split(",")])
    if not table:
        errors.append("Le registre ne contient aucune tâche reconnue.")
    active = [k for k, (s, _) in table.items() if s == "EN_COURS"]
    ready = [k for k, (s, _) in table.items() if s == "PRET"]
    if len(active) > 1:
        errors.append("Plusieurs tâches EN_COURS : " + ", ".join(active))
    if active and target not in active:
        errors.append("La cible ne correspond pas à la tâche EN_COURS.")
    if target == "AUCUNE" and ready:
        errors.append("Il reste une tâche PRET à sélectionner.")
    if target and target != "AUCUNE":
        if target not in table:
            errors.append("Cible inconnue du registre.")
        elif table[target][0] not in WORKABLE:
            errors.append("La cible doit être PRET, EN_COURS ou A_VALIDER.")
    for name, (state, deps) in table.items():
        for dep in deps:
            if dep not in table or dep == name:
                errors.append("Dépendance inconnue ou réflexive pour " + name)
            elif state == "VALIDE" and table[dep][0] != "VALIDE":
                errors.append(name + " est VALIDE alors que " + dep + " ne l’est pas.")
            elif state in WORKABLE and table[dep][0] not in {"A_VALIDER", "VALIDE"}:
                errors.append(name + " dépend de " + dep + " qui reste à développer.")
    return table, target, errors


def main():
    try:
        table, target, errors = check(read_doc("REPRISE"), read_doc("TACHES"))
    except (OSError, ValueError) as exc:
        print("Lecture impossible de REPRISE.md ou TACHES.md.", type(exc).__name__)
        return 2
    print("ORIGIN | Contrôle du suivi")
    print("Cible :", target or "indéterminée", "| Tâches :", len(table))
    for state in ("EN_COURS", "PRET", "A_VALIDER", "BLOQUE"):
        ids = [name for name, (s, _) in table.items() if s == state]
        print(state, ", ".join(ids) or "—")
    print("\nCopie de travail au moment du contrôle")
    print(inspect_git())
    if errors:
        print("\nÉcarts à examiner")
        for err in errors:
            print("-", err)
        return 1
    print("\nRegistre et cible cohérents. Aucun test du produit exécuté.")
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
