"""Règles de calcul des exercices, et pièges. Ce fichier n'est jamais montré au candidat.

Les règles sont écrites sans NOVA : le banc ne juge pas un moteur avec lui-même.
"""
import math

REGLES = {
    "points-par-tour": lambda tours: [7 * tours],
    "perimetre": lambda largeur, hauteur: [2 * (largeur + hauteur)],
    "ecart-de-temperature": lambda matin, soir: [soir - matin],
    "carre-de-la-somme": lambda a, b: [(a + b) ** 2],
    "trois-suivants": lambda n: [n + 1, n + 2, n + 3],
    "duree-en-secondes": lambda heures, minutes, secondes: [3600 * heures + 60 * minutes + secondes],
    "plus-grand-de-deux": lambda a, b: [max(a, b)],
    "valeur-absolue": lambda n: [abs(n)],
    "somme-de-1-a-n": lambda n: [sum(range(1, n + 1))],
    "factorielle": lambda n: [math.factorial(n)],
    "nombre-de-multiples": lambda n, d: [len(range(d, n + 1, d))],
    "plus-grand-diviseur-commun": lambda a, b: [math.gcd(a, b)],
    "nombre-premier": lambda n: [sum(n % d == 0 for d in range(1, n + 1)) == 2],
}

# Entrées réservées où se trompe une réponse presque juste. Zéro et les bornes y sont déjà.
PIEGES = {
    "plus-grand-de-deux": [(5, 5), (-3, -8), (-8, -3), (0, -1), (-1, 0), (999, 1000)],
    "valeur-absolue": [(-1,), (1,)],
    "somme-de-1-a-n": [(2,), (99,)],
    "factorielle": [(1,), (2,), (19,)],
    "nombre-de-multiples": [(7, 8), (8, 8), (9, 8), (15, 5)],
    "plus-grand-diviseur-commun": [(1, 200), (17, 17), (6, 18), (18, 6), (8, 9), (199, 197)],
    "nombre-premier": [(1,), (2,), (3,), (4,), (9,), (25,), (49,), (121,), (169,), (199,)],
}
