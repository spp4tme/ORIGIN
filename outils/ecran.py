"""Témoin de l'écran d'ORIGIN OS.

Le noyau envoie sur le port série une copie de ce qu'il écrit à l'écran, couleurs comprises.
Ce témoin rejoue cette copie dans sa propre grille, redessine l'écran, puis le compare point
par point à une capture de QEMU. Python 3.8+, bibliothèque standard.

  py -3 outils/ecran.py                          éprouve le témoin avec des captures abîmées
  py -3 outils/ecran.py --montrer E.ppm E.png    convertit une capture et écrit son texte
"""
import argparse
import re
import struct
import sys
from pathlib import Path

import dessin

FOND = 0x0B0F16
TEXTE, DISCRET, ACCENT, ERREUR = 0xD8DEE9, 0x7D899C, 0x5FD3E6, 0xFF7D78
ENCRES = {"0": TEXTE, "90": DISCRET, "96": ACCENT, "91": ERREUR}  # codes de couleur des terminaux
MARGE, COLONNES, RANGEES = 10, 256, 72
LARGEUR, HAUTEUR = dessin.LARGEUR, dessin.HAUTEUR
VIDE = ("\0", TEXTE)


def octets(couleur):
    return couleur.to_bytes(3, "big")


class Grille:
    """Ce que doit montrer l'écran après avoir écrit un texte."""

    def __init__(self, largeur, hauteur):
        self.colonnes = min((largeur - 2 * MARGE) // LARGEUR, COLONNES)
        self.rangees = min((hauteur - 2 * MARGE) // HAUTEUR, RANGEES)
        self.taille = largeur, hauteur
        self.effacer()
        self.encre, self.curseur = TEXTE, False

    def effacer(self):
        self.cases = [[VIDE] * self.colonnes for _ in range(self.rangees)]
        self.colonne = self.rangee = 0

    def ecrire(self, texte):
        for couleur, effacer, signe in re.findall(r"\x1b\[(\d+)m|(\x1b\[2J\x1b\[H)|([^\r])", texte, re.S):
            if couleur:
                self.encre = ENCRES[couleur]
            elif effacer:
                self.effacer()
            elif signe == "\n":
                self.descendre()
            else:
                if self.colonne == self.colonnes:
                    self.descendre()
                self.cases[self.rangee][self.colonne] = signe, self.encre
                self.colonne += 1

    def descendre(self):
        self.colonne = 0
        self.rangee += 1
        if self.rangee == self.rangees:
            self.rangee -= 1
            self.cases = self.cases[1:] + [[VIDE] * self.colonnes]

    def coin(self):
        """Premier point de la grille, centrée dans l'écran."""
        return (self.taille[0] - self.colonnes * LARGEUR) // 2, (self.taille[1] - self.rangees * HAUTEUR) // 2


def lire_police():
    fichier, pas = dessin.police(), 2 + LARGEUR * HAUTEUR
    return {chr(struct.unpack_from("<H", fichier, i)[0]): fichier[i + 2:i + pas] for i in range(0, len(fichier), pas)}


def peindre_signe(police, signe, encre, inverse):
    """Les vingt lignes d'une case, en rouge, vert et bleu."""
    papier, encre = (encre, FOND) if inverse else (FOND, encre)
    points = police.get(signe, police["\ufffd"])
    melange = {part: bytes((sous * (255 - part) + sur * part + 127) // 255 for sous, sur in zip(octets(papier), octets(encre)))
               for part in set(points)}
    return [b"".join(melange[part] for part in points[y * LARGEUR:(y + 1) * LARGEUR]) for y in range(HAUTEUR)]


def dessiner(grille, police):
    """Lignes de points de l'écran entier."""
    largeur, hauteur = grille.taille
    gauche, haut = grille.coin()
    bord = octets(FOND) * gauche
    fin = octets(FOND) * (largeur - gauche - grille.colonnes * LARGEUR)
    vide, connus = octets(FOND) * largeur, {}
    curseur = (grille.rangee, min(grille.colonne, grille.colonnes - 1)) if grille.curseur else None
    lignes = [vide] * haut
    for r, rangee in enumerate(grille.cases):
        cases = []
        for c, (signe, encre) in enumerate(rangee):
            cle = signe, encre, (r, c) == curseur
            if cle not in connus:
                connus[cle] = peindre_signe(police, *cle)
            cases.append(connus[cle])
        lignes += [bord + b"".join(case[y] for case in cases) + fin for y in range(HAUTEUR)]
    return lignes + [vide] * (hauteur - len(lignes))


def lire_ppm(contenu):
    """Largeur, hauteur et lignes de points d'une capture."""
    entete = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", contenu)
    if not entete:
        raise ValueError("ce n'est pas une capture PPM")
    largeur, hauteur = int(entete.group(1)), int(entete.group(2))
    points = contenu[entete.end():]
    if len(points) != largeur * hauteur * 3:
        raise ValueError("capture incomplète")
    return largeur, hauteur, [points[y * largeur * 3:(y + 1) * largeur * 3] for y in range(hauteur)]


def ecrire_ppm(lignes):
    return b"P6\n%d %d\n255\n" % (len(lignes[0]) // 3, len(lignes)) + b"".join(lignes)


def comparer(capture, grille, police):
    """Écarts entre une capture et la grille attendue, case par case."""
    largeur, hauteur, obtenues = lire_ppm(capture)
    if (largeur, hauteur) != grille.taille:
        return ["écran de %d x %d au lieu de %d x %d" % (largeur, hauteur, *grille.taille)]
    gauche, haut = grille.coin()
    cases = {}
    for y, (obtenue, attendue) in enumerate(zip(obtenues, dessiner(grille, police))):
        if obtenue != attendue:
            for x in range(largeur):
                if obtenue[3 * x:3 * x + 3] != attendue[3 * x:3 * x + 3]:
                    case = (y - haut) // HAUTEUR, (x - gauche) // LARGEUR
                    cases[case] = cases.get(case, 0) + 1
    ecarts = []
    for (r, c), points in sorted(cases.items()):
        dedans = 0 <= r < grille.rangees and 0 <= c < grille.colonnes
        attendu = "« %s »" % grille.cases[r][c][0].replace("\0", " ") if dedans else "le bord vide"
        ecarts.append("ligne %d, colonne %d : %d points faux, attendu %s" % (r + 1, c + 1, points, attendu))
    return ecarts


def texte(capture, police):
    """Texte d'une capture, relu d'après la forme des signes. Une case illisible devient « ? »."""
    largeur, hauteur, lignes = lire_ppm(capture)
    grille = Grille(largeur, hauteur)
    gauche, haut = grille.coin()
    connus = {b"".join(peindre_signe(police, signe, encre, inverse)): signe
              for signe in police if signe != "\0" for encre in ENCRES.values() for inverse in (False, True)}
    rangees = []
    for r in range(grille.rangees):
        bande = lignes[haut + r * HAUTEUR:haut + (r + 1) * HAUTEUR]
        rangees.append("".join(connus.get(b"".join(ligne[3 * x:3 * (x + LARGEUR)] for ligne in bande), "?")
                               for x in range(gauche, gauche + grille.colonnes * LARGEUR, LARGEUR)).rstrip())
    return "\n".join(rangees).rstrip("\n")


def verifier_essai(pilote):
    """Compare l'écran de l'essai « ecran » à la copie reçue sur le port série."""
    trace = pilote.attendre("\nORIGIN ecran pret\n")
    capture = pilote.capturer("ecran.ppm")
    taille, copie = re.search(r"\nORIGIN ecran (\d+ x \d+)\n(.*)\nORIGIN ecran pret\n", trace, re.S).groups()
    grille, police = Grille(*map(int, taille.split(" x "))), lire_police()
    grille.ecrire(copie)
    grille.curseur = True
    absents = "".join(sorted(set(police) - set(copie) - {"\0", "\ufffd"}))
    return comparer(capture, grille, police) + (["signes jamais montrés : " + absents] if absents else [])


def eprouver():
    """Soumet au témoin des captures justes, puis abîmées. Renvoie les écarts."""
    ecarts, police = [], lire_police()

    def exiger(vrai, message):
        if not vrai:
            ecarts.append(message)

    grille = Grille(400, 175)
    exiger((grille.colonnes, grille.rangees) == (38, 7), "taille de la grille")
    grille.ecrire("perdue\r\n" * 3 + "\x1b[96morigin> \x1b[0mété ☃\n" + "x" * 38 + "\n" + "0123456789" * 4
                  + "\n\x1b[91merreur\x1b[0m\n")
    lignes = ["".join(signe for signe, _ in rangee).replace("\0", " ").rstrip() for rangee in grille.cases]
    exiger(lignes == ["perdue", "origin> été ☃", "x" * 38, "0123456789" * 3 + "01234567", "89", "erreur", ""],
           "retours à la ligne ou défilement : %s" % lignes)
    exiger(grille.cases[1][0] == ("o", ACCENT) and grille.cases[1][8] == ("é", TEXTE), "encres")
    juste = dessiner(grille, police)
    exiger(comparer(ecrire_ppm(juste), grille, police) == [], "une capture juste est refusée")
    exiger(texte(ecrire_ppm(juste), police).split("\n") == [ligne.replace("☃", "\ufffd") for ligne in lignes[:6]],
           "le texte relu diffère")

    def abimer(y, x, couleur):
        lignes = list(juste)
        lignes[y] = lignes[y][:3 * x] + octets(couleur) + lignes[y][3 * x + 3:]
        return lignes

    def refaire(modifier):
        autre = Grille(400, 175)
        autre.cases, autre.rangee, autre.colonne = [list(r) for r in grille.cases], grille.rangee, grille.colonne
        modifier(autre)
        return dessiner(autre, police)

    def remplacer(r, c, case):
        return refaire(lambda autre: autre.cases[r].__setitem__(c, case))

    defauts = {
        "un point du bord": (abimer(0, 0, 0), 1),
        "un point presque juste": (abimer(100, 200, FOND + 1), 1),
        "un signe": (remplacer(2, 5, ("X", TEXTE)), 1),
        "un accent perdu": (remplacer(1, 8, ("e", TEXTE)), 1),
        "une encre": (remplacer(5, 0, ("e", TEXTE)), 1),
        "le curseur": (refaire(lambda autre: setattr(autre, "curseur", True)), 1),
        "rouge et bleu échangés": ([bytes(b for i in range(0, len(l), 3) for b in l[i:i + 3][::-1]) for l in juste], 266),
        "décalage d'un point": ([juste[0], *juste[:-1]], 50),
    }
    for nom, (lignes, minimum) in defauts.items():
        trouves = comparer(ecrire_ppm(lignes), grille, police)
        exiger(len(trouves) >= minimum and (minimum > 1 or len(trouves) == 1), "%s : %d écarts signalés" % (nom, len(trouves)))
    exiger(comparer(ecrire_ppm(juste[:-1]), grille, police), "une capture trop courte est acceptée")
    return ecarts, len(defauts) + 2


def main():
    options = argparse.ArgumentParser(description="Témoin de l'écran d'ORIGIN OS.")
    options.add_argument("--montrer", nargs=2, metavar=("CAPTURE", "PNG"), help="convertit une capture et écrit son texte")
    choix = options.parse_args()
    if choix.montrer:
        capture = Path(choix.montrer[0]).read_bytes()
        largeur, hauteur, lignes = lire_ppm(capture)
        Path(choix.montrer[1]).write_bytes(dessin.png(largeur, hauteur, lignes))
        print(texte(capture, lire_police()))
        return 0
    ecarts, essais = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Témoin de l'écran : %d captures, %d écart(s)." % (essais, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
