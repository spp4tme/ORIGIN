"""Dessine la police et le logo d'ORIGIN OS, puis les range dans system/assets.

Chaque signe est tracé à la plume, puis adouci. Seules les quatre opérations et la racine
carrée servent : le résultat est le même octet pour octet sur toutes les machines.
Python 3.8+, bibliothèque standard.

  py -3 outils/dessin.py                      vérifie que les fichiers rangés sont à jour
  py -3 outils/dessin.py --ecrire             les redessine
  py -3 outils/dessin.py --planche F.png      montre tous les signes, agrandis
"""
import argparse
import math
import struct
import sys
import zlib
from pathlib import Path

DOSSIER = Path(__file__).resolve().parents[1] / "system" / "assets"
LARGEUR, HAUTEUR = 10, 20  # points d'un signe
PLUME = 0.80  # demi-épaisseur d'un trait
POINT = 1.12  # rayon d'un point, comme celui du i

# Le point (0, 0) est le centre du premier carré de la case. Un signe va de x = 1 à x = 7.
# Hauteurs : capitales 3, minuscules 6, ligne de base 14, jambages 18.
# M va à un endroit, L y mène un trait, Q et C une courbe, P pose un point.
ROND = "M4 {h} C1.8 {h} 1 {a} 1 {m} C1 {b} 1.8 14 4 14 C6.2 14 7 {b} 7 {m} C7 {a} 6.2 {h} 4 {h}"
PANSE_DROITE = "M1 9.2 C1 7.2 2.4 6 4.1 6 C6.2 6 7 7.6 7 10 C7 12.4 6.2 14 4.1 14 C2.4 14 1 12.8 1 10.8"
PANSE_GAUCHE = "M7 9.2 C7 7.2 5.6 6 3.9 6 C1.8 6 1 7.6 1 10 C1 12.4 1.8 14 3.9 14 C5.6 14 7 12.8 7 10.8"
PONT = "M1 9.2 C1 7.2 2.4 6 4.2 6 C6 6 7 7.1 7 9.2 L7 14"
SIX = ("M6.4 4 C5.8 3.3 5.1 3 4.3 3 C2 3 1 5.2 1 8.8 C1 12.2 1.9 14 4 14 C5.9 14 7 12.7 7 10.6 "
       "C7 8.5 5.9 7.3 4.1 7.3 C2.4 7.3 1.2 8.5 1 10.2")
ESSE = ("M6.7 4.7 C6.1 3.6 5.2 3 4 3 C2.3 3 1.2 4 1.2 5.5 C1.2 7.2 2.4 7.8 4 8.3 C5.8 8.8 7 9.6 7 11.3 "
        "C7 13 5.8 14 4 14 C2.7 14 1.6 13.4 1 12.2")
VIRGULE = "M4.3 13.4 L4.3 14.2 L3.2 16.4"
SIGNES = {
    "!": "M4 3 L4 10 P4 13.6",
    '"': "M2.6 3 L2.6 6 M5.4 3 L5.4 6",
    "#": "M3 3.6 L2 13.4 M6 3.6 L5 13.4 M1 6.6 L7.4 6.6 M0.6 10.4 L7 10.4",
    "$": ESSE + " M4 1.4 L4 15.6",
    "%": "M6.8 3.4 L1.2 13.6 M2 3.2 C0.8 3.2 0.4 4 0.4 5 C0.4 6 0.8 6.8 2 6.8 C3.2 6.8 3.6 6 3.6 5 C3.6 4 3.2 3.2 2 3.2 "
         "M6 10.2 C4.8 10.2 4.4 11 4.4 12 C4.4 13 4.8 13.8 6 13.8 C7.2 13.8 7.6 13 7.6 12 C7.6 11 7.2 10.2 6 10.2",
    "&": "M7.3 14 L2.6 7.5 C1.9 6.5 1.6 5.8 1.6 5 C1.6 3.8 2.4 3 3.6 3 C4.8 3 5.5 3.8 5.5 4.9 C5.5 6.3 4.3 7.1 3 8 "
         "C1.7 8.9 0.9 9.8 0.9 11.2 C0.9 12.9 2 14 3.6 14 C5.6 14 6.8 12.2 7 9.4",
    "'": "M4 3 L4 6",
    "(": "M5.8 2 C3.8 4 2.8 6.2 2.8 9 C2.8 11.8 3.8 14 5.8 16",
    ")": "M2.2 2 C4.2 4 5.2 6.2 5.2 9 C5.2 11.8 4.2 14 2.2 16",
    "*": "M4 4 L4 10 M1.4 5.5 L6.6 8.5 M6.6 5.5 L1.4 8.5",
    "+": "M4 5.8 L4 12.2 M0.8 9 L7.2 9",
    ",": VIRGULE,
    "-": "M1.6 9 L6.4 9",
    ".": "P4 13.6",
    "/": "M6.8 2 L1.2 15.6",
    "0": ROND.format(h=3, a=5, m=8.5, b=12) + " M4 7.4 L4 9.6",
    "1": "M1.6 5.2 L4.2 3 L4.2 14 M1.4 14 L7 14",
    "2": "M1.2 5.6 C1.5 3.9 2.6 3 4.1 3 C5.8 3 6.8 4 6.8 5.7 C6.8 7.4 5.6 8.8 1.2 14 L7 14",
    "3": "M1.3 4.5 C2 3.5 2.9 3 4 3 C5.7 3 6.6 4 6.6 5.5 C6.6 7.1 5.6 8.1 3.4 8.1 "
         "C5.8 8.1 7 9.2 7 11 C7 12.9 5.8 14 3.9 14 C2.6 14 1.6 13.5 1 12.5",
    "4": "M5.4 14 L5.4 3 L1 10.6 L7.3 10.6",
    "5": "M6.6 3 L1.9 3 L1.5 8 C2.2 7.3 3.1 7 4 7 C6 7 7 8.4 7 10.4 C7 12.6 5.8 14 3.8 14 C2.5 14 1.6 13.5 1 12.6",
    "6": SIX,
    "7": "M1 3 L7 3 L3 14",
    "8": "M4 8.1 C2.4 8.1 1.4 7.1 1.4 5.6 C1.4 4 2.4 3 4 3 C5.6 3 6.6 4 6.6 5.6 C6.6 7.1 5.6 8.1 4 8.1 "
         "C2.1 8.1 1 9.3 1 11 C1 12.9 2.1 14 4 14 C5.9 14 7 12.9 7 11 C7 9.3 5.9 8.1 4 8.1",
    ":": "P4 7.2 P4 13.6",
    ";": "P4 7.2 " + VIRGULE,
    "<": "M6.8 5 L1.4 9 L6.8 13",
    "=": "M1.2 7 L6.8 7 M1.2 11 L6.8 11",
    ">": "M1.2 5 L6.6 9 L1.2 13",
    "?": "M1.4 4.7 C2 3.6 2.9 3 4 3 C5.7 3 6.7 4 6.7 5.6 C6.7 7.8 4 7.8 4 10.2 P4 13.6",
    "@": "M5.6 10.6 C5.2 11.4 4.7 11.7 4.1 11.7 C3.1 11.7 2.6 10.8 2.6 9.3 C2.6 7.8 3.2 6.8 4.2 6.8 C5 6.8 5.6 7.2 5.6 8 "
         "L5.6 10.4 C5.6 11.6 7.5 11.7 7.5 8.6 C7.5 5.6 6.2 4 4.2 4 C1.8 4 0.5 6.2 0.5 9.6 C0.5 12.9 1.9 15 4.4 15 "
         "C5.2 15 5.9 14.8 6.5 14.4",
    "A": "M0.8 14 L4 3 L7.2 14 M2 10.4 L6 10.4",
    "B": "M1 3 L1 14 L4 14 C6 14 7 12.9 7 11.1 C7 9.3 6 8.2 4 8.2 L1 8.2 M4 8.2 C5.7 8.2 6.5 7.2 6.5 5.6 "
         "C6.5 4 5.7 3 4 3 L1 3",
    "C": "M7 5 C6.4 3.7 5.5 3 4.3 3 C2 3 1 5.1 1 8.5 C1 11.9 2 14 4.3 14 C5.5 14 6.4 13.3 7 12",
    "D": "M1 3 L1 14 L3 14 C5.8 14 7 12 7 8.5 C7 5 5.8 3 3 3 L1 3",
    "E": "M6.8 3 L1.2 3 L1.2 14 L6.8 14 M1.2 8.4 L6 8.4",
    "F": "M7 3 L1.4 3 L1.4 14 M1.4 8.6 L6.3 8.6",
    "G": "M6.9 4.9 C6.3 3.7 5.5 3 4.3 3 C2 3 1 5.1 1 8.5 C1 11.9 2 14 4.2 14 C5.3 14 6.4 13.5 7 12.7 L7 9 L4.6 9",
    "H": "M1 3 L1 14 M7 3 L7 14 M1 8.4 L7 8.4",
    "I": "M1.5 3 L6.5 3 M4 3 L4 14 M1.5 14 L6.5 14",
    "J": "M2.6 3 L6.4 3 L6.4 10.8 C6.4 13 5.4 14 3.7 14 C2.4 14 1.5 13.4 1 12.4",
    "K": "M1 3 L1 14 M7 3 L1 9.6 M3 7.4 L7.2 14",
    "L": "M1.4 3 L1.4 14 L7 14",
    "M": "M0.8 14 L0.8 3 L4 9 L7.2 3 L7.2 14",
    "N": "M1 14 L1 3 L7 14 L7 3",
    "O": "M4 3 C1.7 3 0.8 5 0.8 8.5 C0.8 12 1.7 14 4 14 C6.3 14 7.2 12 7.2 8.5 C7.2 5 6.3 3 4 3",
    "P": "M1 14 L1 3 L4 3 C6 3 7 4.2 7 6.1 C7 8 6 9.2 4 9.2 L1 9.2",
    "Q": "M4 3 C1.7 3 0.8 5 0.8 8.5 C0.8 12 1.7 14 4 14 C6.3 14 7.2 12 7.2 8.5 C7.2 5 6.3 3 4 3 M4.6 11.6 L7.2 15.6",
    "R": "M1 14 L1 3 L4 3 C6 3 7 4.1 7 5.9 C7 7.7 6 8.8 4 8.8 L1 8.8 M4 8.8 L7.2 14",
    "S": ESSE,
    "T": "M0.8 3 L7.2 3 M4 3 L4 14",
    "U": "M1 3 L1 10.4 C1 12.8 2 14 4 14 C6 14 7 12.8 7 10.4 L7 3",
    "V": "M0.8 3 L4 14 L7.2 3",
    "W": "M0.4 3 L2 14 L4 6.6 L6 14 L7.6 3",
    "X": "M1 3 L7 14 M7 3 L1 14",
    "Y": "M0.8 3 L4 8.6 L7.2 3 M4 8.6 L4 14",
    "Z": "M1.2 3 L6.8 3 L1.2 14 L7 14",
    "[": "M5.8 2 L3 2 L3 16 L5.8 16",
    "\\": "M1.2 2 L6.8 15.6",
    "]": "M2.2 2 L5 2 L5 16 L2.2 16",
    "^": "M1.4 7 L4 3 L6.6 7",
    "_": "M0.4 16.4 L7.6 16.4",
    "`": "M3 2.6 L4.8 4.8",
    "a": "M1.5 7.4 C2.2 6.4 3.1 6 4.2 6 C6 6 7 7 7 8.9 L7 14 M7 9.8 L4.2 9.8 C2.2 9.8 1 10.5 1 12 C1 13.3 1.9 14 3.3 14 "
         "C5.2 14 7 13 7 11.2",
    "b": "M1 3 L1 14 " + PANSE_DROITE,
    "c": "M7 7.6 C6.4 6.5 5.5 6 4.3 6 C2 6 1 7.6 1 10 C1 12.4 2 14 4.3 14 C5.5 14 6.4 13.5 7 12.4",
    "d": "M7 3 L7 14 " + PANSE_GAUCHE,
    "e": "M1 10 L7 10 C7 7.5 6 6 4 6 C2 6 1 7.6 1 10 C1 12.5 2.1 14 4.3 14 C5.4 14 6.3 13.6 6.9 12.8",
    "f": "M7.2 3.2 C6.8 3.05 6.4 3 6 3 C4.3 3 3.6 3.8 3.6 5.5 L3.6 14 M1.2 6.6 L6.7 6.6",
    "g": "M7 6 L7 15 C7 17 5.9 18 4 18 C2.9 18 2 17.7 1.4 17.1 M7 9.2 C7 7.2 5.6 6 3.9 6 C1.8 6 1 7.6 1 9.9 "
         "C1 12.2 1.8 13.8 3.9 13.8 C5.6 13.8 7 12.7 7 10.8",
    "h": "M1 3 L1 14 " + PONT,
    "i": "M1.8 6 L4.2 6 L4.2 14 M1.4 14 L7 14 P4 2.9",
    "j": "M2 6 L5 6 L5 15.4 C5 17.2 4.2 18 2.8 18 C2.2 18 1.6 17.9 1.1 17.6 P4.9 2.9",
    "k": "M1.2 3 L1.2 14 M6.7 6 L1.2 11 M3.4 9.2 L7.1 14",
    "l": "M1.6 3 L4 3 L4 11.8 C4 13.4 4.7 14 5.9 14 L7 14",
    "m": "M0.8 6 L0.8 14 M0.8 8.4 C0.8 6.9 1.5 6 2.5 6 C3.6 6 4 6.8 4 8.2 L4 14 M4 8.4 C4 6.9 4.7 6 5.6 6 C6.8 6 7.2 6.8 7.2 8.2 "
         "L7.2 14",
    "n": "M1 6 L1 14 " + PONT,
    "o": ROND.format(h=6, a=7.6, m=10, b=12.4),
    "p": "M1 6 L1 18 " + PANSE_DROITE,
    "q": "M7 6 L7 18 " + PANSE_GAUCHE,
    "r": "M1.6 6 L1.6 14 M1.6 9.8 C1.8 7.3 3.2 6 5 6 C5.8 6 6.5 6.2 7 6.6",
    "s": "M6.6 7.3 C6 6.4 5.1 6 4 6 C2.3 6 1.3 6.8 1.3 7.9 C1.3 9.3 2.4 9.6 4 9.9 C5.7 10.2 6.9 10.7 6.9 12.1 "
         "C6.9 13.3 5.8 14 4 14 C2.7 14 1.7 13.6 1 12.7",
    "t": "M3.4 3.4 L3.4 11.6 C3.4 13.2 4.2 14 5.6 14 C6.1 14 6.6 13.9 7 13.7 M1 6.2 L6.8 6.2",
    "u": "M1 6 L1 10.8 C1 12.9 2 14 3.8 14 C5.6 14 7 12.8 7 10.8 M7 6 L7 14",
    "v": "M1 6 L4 14 L7 6",
    "w": "M0.5 6 L2.1 14 L4 8.2 L5.9 14 L7.5 6",
    "x": "M1.2 6 L6.8 14 M6.8 6 L1.2 14",
    "y": "M1 6 L4.1 13.8 M7 6 L3.7 15.4 C3.1 17.2 2.4 18 1 18",
    "z": "M1.3 6 L6.7 6 L1.3 14 L6.9 14",
    "{": "M6 2 C4.4 2 3.8 2.7 3.8 4.2 L3.8 6.8 C3.8 8.2 3.2 9 1.8 9 C3.2 9 3.8 9.8 3.8 11.2 L3.8 13.8 C3.8 15.3 4.4 16 6 16",
    "|": "M4 1.6 L4 16.4",
    "}": "M2 2 C3.6 2 4.2 2.7 4.2 4.2 L4.2 6.8 C4.2 8.2 4.8 9 6.2 9 C4.8 9 4.2 9.8 4.2 11.2 L4.2 13.8 C4.2 15.3 3.6 16 2 16",
    "~": "M0.9 10 C1.3 8.5 2 7.9 2.8 7.9 C4.3 7.9 3.9 10.1 5.3 10.1 C6.1 10.1 6.8 9.5 7.1 8",
    "£": "M6.8 4.6 C6.3 3.5 5.6 3 4.7 3 C3.3 3 2.7 4 2.7 5.6 L2.7 14 M1 14 L7 14 M1 8.8 L5.8 8.8",
    "¤": "M4 5.8 C2.6 5.8 1.9 7 1.9 8.5 C1.9 10 2.6 11.2 4 11.2 C5.4 11.2 6.1 10 6.1 8.5 C6.1 7 5.4 5.8 4 5.8 "
         "M0.8 5 L2.4 6.8 M7.2 5 L5.6 6.8 M0.8 12 L2.4 10.2 M7.2 12 L5.6 10.2",
    "§": "M6.2 4 C5.7 3.3 5 3 4.1 3 C2.9 3 2.1 3.6 2.1 4.7 C2.1 6.6 6.4 7.2 6.4 9.6 C6.4 10.6 5.7 11.2 4.6 11.5 "
         "M1.7 14 C2.3 14.7 3 15 3.9 15 C5.1 15 5.9 14.4 5.9 13.3 C5.9 11.4 1.6 10.8 1.6 8.4 C1.6 7.4 2.3 6.8 3.4 6.5",
    "¨": "P2.5 3.2 P5.5 3.2",
    "«": "M3.8 6.6 L1 9.8 L3.8 13 M7.2 6.6 L4.4 9.8 L7.2 13",
    "°": "M4 3 C2.7 3 2.2 3.9 2.2 4.8 C2.2 5.7 2.7 6.6 4 6.6 C5.3 6.6 5.8 5.7 5.8 4.8 C5.8 3.9 5.3 3 4 3",
    "²": "M2.4 4.3 C2.6 3.4 3.2 3 4 3 C5 3 5.6 3.5 5.6 4.4 C5.6 5.4 4.8 6.2 2.4 8.4 L5.8 8.4",
    "µ": "M1.2 6 L1.2 18 M1.2 10.8 C1.2 12.9 2.1 14 3.8 14 C5.6 14 7 12.8 7 10.8 M7 6 L7 14",
    "·": "P4 9",
    "»": "M0.8 6.6 L3.6 9.8 L0.8 13 M4.2 6.6 L7 9.8 L4.2 13",
    "×": "M1.4 6.4 L6.6 11.6 M6.6 6.4 L1.4 11.6",
    "÷": "M1 9 L7 9 P4 5.6 P4 12.4",
    "æ": "M0.8 7.2 C1.2 6.4 1.7 6 2.4 6 C3.6 6 4 6.8 4 8.2 L4 11.6 C4 13.2 3.4 14 2.2 14 C1 14 0.3 13.3 0.3 12 "
         "C0.3 10.5 1.4 9.9 4 9.9 L7.7 9.9 C7.7 7.4 7.2 6 5.9 6 C4.7 6 4 7.2 4 9.9 C4 12.6 4.8 14 6.2 14 C6.9 14 7.4 13.7 7.7 13.1",
    "Æ": "M7.6 3 L4 3 L0.4 14 M4 3 L4 14 L7.7 14 M4 8.4 L7.1 8.4 M1.7 10.4 L4 10.4",
    "œ": "M2.3 6 C0.8 6 0.3 7.6 0.3 10 C0.3 12.4 0.8 14 2.3 14 C3.6 14 4 12.4 4 10 C4 7.6 3.6 6 2.3 6 "
         "M4 10 L7.7 10 C7.7 7.4 7.2 6 5.9 6 C4.6 6 4 7.6 4 10 C4 12.6 4.8 14 6.2 14 C6.9 14 7.4 13.7 7.7 13.1",
    "Œ": "M7.7 3 L3.6 3 C1.2 3 0.4 5 0.4 8.5 C0.4 12 1.2 14 3.6 14 L7.7 14 M4 3 L4 14 M4 8.4 L7.2 8.4",
    "–": "M1 9 L7 9",
    "—": "M-0.4 9 L9.4 9",
    "’": "M4.4 3 L4.4 3.8 L3.4 6",
    "…": "P1 13.6 P4 13.6 P7 13.6",
    "€": "M7 4.8 C6.3 3.6 5.5 3 4.6 3 C2.7 3 1.9 5 1.9 8.5 C1.9 12 2.7 14 4.6 14 C5.5 14 6.3 13.4 7 12.2 "
         "M0.5 7.2 L5.4 7.2 M0.5 9.8 L5 9.8",
    "\ufffd": "M1 3 L7 3 L7 14 L1 14 L1 3",  # signe absent de la police
}
AIGU, GRAVE = "M3.5 3.9 L5.5 1.5", "M4.5 3.9 L2.5 1.5"
CIRCONFLEXE, TREMA = "M1.9 3.9 L4 1.6 L6.1 3.9", "P2.4 2.9 P5.6 2.9"
CEDILLE = "M4.2 14 L3.9 15.5 C5.1 15.4 5.7 16 5.7 16.8 C5.7 17.8 4.7 18.1 3 17.9"
ACCENTS = {AIGU: "éÉ", GRAVE: "àèùÀÈÙ", CIRCONFLEXE: "âêîôûÂÊÎÔÛ", TREMA: "äëïöüÿÄËÏÖÜŸ"}
SANS_ACCENT = dict(zip("éÉàèùÀÈÙâêîôûÂÊÎÔÛäëïöüÿÄËÏÖÜŸ", "eEaeuAEUaeiouAEIOUaeiouyAEIOUY"))


def lire(chemin):
    """Découpe un tracé en commandes et en nombres."""
    for commande in chemin.replace("M", "\nM").replace("L", "\nL").replace("C", "\nC").replace("P", "\nP").split("\n"):
        if commande.strip():
            yield commande[0], [float(nombre) for nombre in commande[1:].split()]


def abaisser(chemin, haut=3.0, bas=14.0, nouveau=5.2):
    """Tasse une capitale vers la ligne de base, pour loger son accent."""
    morceaux = []
    for commande, nombres in lire(chemin):
        ys = [bas - (bas - y) * (bas - nouveau) / (bas - haut) for y in nombres[1::2]]
        morceaux.append(commande + " ".join("%r %r" % (x, y) for x, y in zip(nombres[::2], ys)))
    return " ".join(morceaux)


def monter(chemin, de_combien):
    return " ".join(commande + " ".join(repr(n - de_combien * (i % 2)) for i, n in enumerate(nombres))
                    for commande, nombres in lire(chemin))


def traces():
    """Tracé de chaque signe, accents compris."""
    tous = dict(SIGNES)
    tous.update({"ç": SIGNES["c"] + " " + CEDILLE, "Ç": SIGNES["C"] + " " + CEDILLE})
    tous["9"] = " ".join(commande + " ".join(repr((8.0, 17.0)[i % 2] - n) for i, n in enumerate(nombres))
                         for commande, nombres in lire(SIX))
    for accent, lettres in ACCENTS.items():
        for lettre in lettres:
            base = SIGNES[SANS_ACCENT[lettre]]
            if lettre.isupper():
                tous[lettre] = abaisser(base) + " " + monter(accent, 1.4)
            else:
                tous[lettre] = base.replace(" P4 2.9", "") + " " + accent
    return tous


def segments(chemin, plume=PLUME):
    """Suite de segments, avec leur demi-épaisseur. Un point est un segment sans longueur."""
    ici = None
    for commande, nombres in lire(chemin):
        points = list(zip(nombres[::2], nombres[1::2]))
        if commande == "P":
            yield points[0], points[0], POINT
        elif commande == "L":
            yield ici, points[0], plume
        elif commande == "C":
            depart, precedent = ici, ici
            for pas in range(1, 13):
                t = pas / 12
                u = 1 - t
                suivant = tuple(u * u * u * depart[i] + 3 * u * u * t * points[0][i] + 3 * u * t * t * points[1][i]
                                + t * t * t * points[2][i] for i in (0, 1))
                yield precedent, suivant, plume
                precedent = suivant
        ici = points[-1]


def distance(x, y, debut, fin):
    dx, dy = fin[0] - debut[0], fin[1] - debut[1]
    longueur = dx * dx + dy * dy
    t = max(0.0, min(1.0, ((x - debut[0]) * dx + (y - debut[1]) * dy) / longueur)) if longueur else 0.0
    ex, ey = x - debut[0] - t * dx, y - debut[1] - t * dy
    return math.sqrt(ex * ex + ey * ey)


def part(valeur):
    """Part d'un carré couverte par l'encre : de 0 à 1, ramenée de 0 à 255."""
    return int(255 * max(0.0, min(1.0, valeur)) + 0.5)


def encrer(chemin, largeur=LARGEUR, hauteur=HAUTEUR, plume=PLUME):
    """Part de chaque carré couverte par la plume, de 0 à 255, ligne par ligne."""
    traits = list(segments(chemin, plume))
    return bytes(part(max((rayon + 0.5 - distance(x, y, debut, fin) for debut, fin, rayon in traits), default=0.0))
                 for y in range(hauteur) for x in range(largeur))


def police():
    """Fichier de la police : pour chaque signe, dans l'ordre, son numéro puis ses points.

    Le numéro zéro est la case vide du terminal. Deux autres signes ne se ressemblent jamais.
    """
    points = {signe: encrer(chemin) for signe, chemin in {"\0": "", " ": "", **traces()}.items()}
    if len(set(points.values())) != len(points) - 1:
        raise ValueError("deux signes ont le même dessin")
    return b"".join(struct.pack("<H", ord(signe)) + points[signe] for signe in sorted(points))


# Logo : un anneau ouvert en haut à droite, et un point lumineux dans l'ouverture. Au
# démarrage, le point fait le tour et trace l'anneau derrière lui.
COTE, RAYON, EPAISSEUR = 224, 78, 6.0  # carré du logo, rayon et demi-épaisseur de l'anneau
TOUR = 256  # pas dans un tour complet
OUVERTURE = 15  # pas laissés vides de chaque côté du point
HALO, PERLE = 30, 8.5  # rayons du halo et du point
COULEURS = (0x7B61FF, 0x3D8BFF, 0x5FD3E6)  # le long de l'anneau, du début à la fin
MOT, HAUT_MOT, PAS_LETTRE, ZOOM_LETTRE = "ORIGIN", 44, 50, 3.0


def directions():
    """Cosinus et sinus de chaque pas, à partir du haut à droite, dans le sens des aiguilles.

    Un tour coupé en deux huit fois, avec la seule racine carrée.
    """
    c, s = 0.0, 1.0  # un quart de tour
    for _ in range(6):
        c, s = math.sqrt((1 + c) / 2), math.sqrt((1 - c) / 2)
    diagonale = math.sqrt(0.5)
    liste = [(diagonale, -diagonale)]
    while len(liste) < TOUR:
        x, y = liste[-1]
        liste.append((x * c - y * s, x * s + y * c))
    return liste


def logo():
    """Fichier du logo : anneau, ordre du tracé, halo, trajet du point, couleurs et mot."""
    tour, centre = directions(), (COTE - 1) / 2
    bouts = [(centre + RAYON * tour[pas][0], centre + RAYON * tour[pas][1]) for pas in (OUVERTURE, TOUR - OUVERTURE)]
    anneau, ordre = bytearray(), bytearray()
    for y in range(COTE):
        for x in range(COTE):
            dx, dy = x - centre, y - centre
            # Pas dont la direction précède celle de ce carré, trouvé en huit comparaisons.
            pas = 0
            for bond in (128, 64, 32, 16, 8, 4, 2, 1):
                cx, cy = tour[pas + bond]
                devant = tour[pas][0] * dy - tour[pas][1] * dx >= 0
                apres = cx * dy - cy * dx >= 0
                # Au premier essai l'angle atteint un demi-tour : un seul côté suffit.
                if (not devant) if bond == 128 else apres:
                    pas += bond
            ordre.append(pas)
            if OUVERTURE <= pas < TOUR - OUVERTURE:
                ecart = abs(math.sqrt(dx * dx + dy * dy) - RAYON)
            else:
                ecart = min(distance(x, y, bout, bout) for bout in bouts)
            anneau.append(part(EPAISSEUR + 0.5 - ecart))
    halo = bytearray()
    for y in range(-HALO, HALO + 1):
        for x in range(-HALO, HALO + 1):
            d = math.sqrt(x * x + y * y)
            lueur = max(0.0, 1 - d / HALO)
            halo.append(part(max(PERLE + 0.5 - d, 0.55 * lueur * lueur)))
    trajet = bytes(int(centre + RAYON * axe + 0.5) for pas in range(TOUR + 1) for axe in tour[pas % TOUR])
    couleurs = bytearray()
    for pas in range(TOUR):
        rang, reste = divmod(pas * 2, TOUR)
        for decalage in (16, 8, 0):
            debut, fin = (COULEURS[rang + i] >> decalage & 255 for i in (0, 1))
            couleurs.append((debut * (TOUR - reste) + fin * reste) // TOUR)
    mot = [encrer(agrandir(SIGNES[lettre]), PAS_LETTRE, HAUT_MOT, 1.7) for lettre in MOT]
    lettres = b"".join(dessin[y * PAS_LETTRE:(y + 1) * PAS_LETTRE] for y in range(HAUT_MOT) for dessin in mot)
    return bytes(anneau + ordre + halo + trajet + couleurs) + lettres


def agrandir(chemin):
    """Grande lettre, centrée dans sa case."""
    gauche, haut = PAS_LETTRE / 2 - 4 * ZOOM_LETTRE, HAUT_MOT / 2 - 8.5 * ZOOM_LETTRE
    return " ".join(commande + " ".join(repr((gauche, haut)[i % 2] + n * ZOOM_LETTRE) for i, n in enumerate(nombres))
                    for commande, nombres in lire(chemin))


def png(largeur, hauteur, rangees):
    """Image PNG en couleurs, pour l'œil humain. `rangees` donne trois octets par point."""
    def bloc(nom, contenu):
        return struct.pack(">I", len(contenu)) + nom + contenu + struct.pack(">I", zlib.crc32(nom + contenu))
    pixels = b"".join(b"\0" + rangee for rangee in rangees)
    return (b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", largeur, hauteur, 8, 2, 0, 0, 0))
            + bloc(b"IDAT", zlib.compress(pixels, 9)) + bloc(b"IEND", b""))


def planche(chemin, zoom=3, colonnes=16):
    """Montre tous les signes, agrandis puis à leur taille réelle dans une phrase."""
    fichier = police()
    taille = 2 + LARGEUR * HAUTEUR
    signes = {struct.unpack_from("<H", fichier, i)[0]: fichier[i + 2:i + taille] for i in range(0, len(fichier), taille)}
    textes = ["".join(map(chr, sorted(signes)))[i:i + colonnes] for i in range(1, len(signes), colonnes)]
    phrases = ["origin> run premiers        Voix ambiguë d'un cœur qui au zéphyr préfère les jattes de kiwis.",
               "erreur[N401]: variable « tour » inconnue ici    let mut somme = 0; while n < 10 && n != 7 { }",
               "0123456789 O0 Il1| {}[]() <= >= == != -> ABCDEFGHIJKLMNOPQRSTUVWXYZ ÉÈÀÇ Œuvre, œil, façade"]
    largeur = max(colonnes * LARGEUR * zoom, max(map(len, phrases)) * LARGEUR) + 20
    rangees = []
    for textes_, facteur in ((textes, zoom), (phrases, 1)):
        for texte in textes_:
            for y in range(HAUTEUR * facteur):
                ligne = bytearray(b"\x0e\x11\x18" * largeur)
                for rang, signe in enumerate(texte):
                    points = signes.get(ord(signe), signes[0xFFFD])
                    for x in range(LARGEUR * facteur):
                        part = points[y // facteur * LARGEUR + x // facteur]
                        place = 3 * (10 + rang * LARGEUR * facteur + x)
                        ligne[place:place + 3] = bytes(
                            (fond * (255 - part) + encre * part + 127) // 255
                            for fond, encre in zip(b"\x0e\x11\x18", b"\xd8\xde\xe9"))
                rangees.append(bytes(ligne))
        rangees += [b"\x0e\x11\x18" * largeur] * 12
    Path(chemin).write_bytes(png(largeur, len(rangees), rangees))


def main():
    options = argparse.ArgumentParser(description="Police d'ORIGIN OS.")
    options.add_argument("--ecrire", action="store_true", help="redessine les fichiers rangés")
    options.add_argument("--planche", metavar="FICHIER", help="montre tous les signes dans une image PNG")
    choix = options.parse_args()
    if choix.planche:
        planche(choix.planche)
        return 0
    ecarts = 0
    for nom, contenu in (("font.bin", police()), ("logo.bin", logo())):
        chemin = DOSSIER / nom
        if choix.ecrire:
            chemin.write_bytes(contenu)
        a_jour = chemin.is_file() and chemin.read_bytes() == contenu
        ecarts += not a_jour
        print("%s : %d octets, %s" % (nom, len(contenu), "à jour" if a_jour else "ÉCART, relancer avec --ecrire"))
    print("Dessins : %d écart(s)." % ecarts)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
