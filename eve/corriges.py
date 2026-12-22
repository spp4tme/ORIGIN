"""Règles de calcul des exercices. Ce fichier n'est jamais montré au candidat.

Elles sont écrites sans NOVA : le banc ne juge pas un moteur avec lui-même.
"""

REGLES = {
    "points-par-tour": lambda tours: [7 * tours],
    "perimetre": lambda largeur, hauteur: [2 * (largeur + hauteur)],
    "ecart-de-temperature": lambda matin, soir: [soir - matin],
    "carre-de-la-somme": lambda a, b: [(a + b) ** 2],
    "trois-suivants": lambda n: [n + 1, n + 2, n + 3],
    "duree-en-secondes": lambda heures, minutes, secondes: [3600 * heures + 60 * minutes + secondes],
}
