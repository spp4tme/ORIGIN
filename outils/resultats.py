"""Publie les résultats de target/resultats comme annotations de GitHub, lisibles sans compte.

GitHub garde dix annotations par étape et 4096 octets chacune : les textes courts en partagent
une. Python 3.8+, bibliothèque standard.
"""
import re
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
MAX_OCTETS, MAX_NOTES = 3900, 10


def decouper(titre, texte):
    """Une mesure se lit en entier : ses lignes passent à la note suivante quand la place manque."""
    morceaux = [""]
    for ligne in texte.splitlines(keepends=True):
        if len((morceaux[-1] + ligne).encode()) > MAX_OCTETS - 60:
            morceaux.append("")
        morceaux[-1] += ligne
    return [("%s, partie %d" % (titre, rang + 1) if rang else titre, un) for rang, un in enumerate(morceaux)]


def reunir(textes):
    """(titre, texte) de chaque annotation."""
    notes = []
    for titre, texte in textes:
        texte = re.sub(r"\x1b\[[0-9;?=]*[A-Za-z]", "", texte)
        texte = re.sub(r"(?m)^(test .* ok|running \d+ tests?|)\n", "", texte).strip()
        texte = texte.encode()[-MAX_OCTETS:].decode("utf-8", "ignore")
        suite = "%s\n\n[%s]\n%s" % (notes[-1][1], titre, texte) if notes else ""
        if notes and len(suite.encode()) <= MAX_OCTETS:
            notes[-1] = ("%s, %s" % (notes[-1][0], titre), suite)
        else:
            notes.append((titre, texte))
    return notes


def main():
    traces = sorted((RACINE / "target" / "resultats").glob("*.txt"))
    textes = []
    for trace in traces:
        texte = trace.read_text(encoding="utf-8", errors="replace")
        textes += decouper(trace.stem, texte) if trace.stem.endswith("-mesures") else [(trace.stem, texte)]
    notes = reunir(textes)
    for titre, texte in notes:
        for signe, code in ("%", "%25"), ("\r", "%0D"), ("\n", "%0A"):
            texte = texte.replace(signe, code)
        print("::notice title=%s::%s" % (titre, texte))
    if len(notes) > MAX_NOTES:
        raise SystemExit("%d annotations, GitHub en couperait" % len(notes))


if __name__ == "__main__":
    main()
