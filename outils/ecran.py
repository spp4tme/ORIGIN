"""Témoin de l'écran d'ORIGIN OS.

Le noyau envoie sur le port série une copie de ce qu'il écrit à l'écran, couleurs comprises.
Ce témoin rejoue cette copie dans sa propre grille, redessine l'écran, puis le compare point
par point à une capture de QEMU. Il redessine de même l'écran de démarrage, d'après
l'avancement annoncé. Python 3.8+, bibliothèque standard.

  py -3 outils/ecran.py                          éprouve le témoin avec des captures abîmées
  py -3 outils/ecran.py --montrer E.ppm E.png    convertit une capture et écrit son texte
"""
import argparse
import copy
import functools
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
# Écran de démarrage : hauteurs du nom et des deux lignes de texte, à partir du haut du logo.
HAUT_NOM, HAUTS_LIGNES = 244, (318, 352)
HAUT_ACCUEIL = HAUTS_LIGNES[-1] + HAUTEUR
PERLE = 0xFFF0CF  # couleur du point lumineux
BANDEAU, BLANC = 0x7A1F2B, 0xFFFFFF  # message d'une panne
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

    def copie(self):
        """La même grille, pour continuer d'écrire sans la changer."""
        autre = copy.copy(self)
        autre.cases, autre.passees = [list(rangee) for rangee in self.cases], list(self.passees)
        return autre

    def effacer(self):
        self.cases = [[VIDE] * self.colonnes for _ in range(self.rangees)]
        self.colonne = self.rangee = 0
        self.passees = []  # lignes quittées, celles sorties de l'écran comprises : rien ne les change plus
        self.debut = ""  # ce que la ligne en cours a déjà mis dans les rangées du dessus, faute de place

    def ecrire(self, texte):
        for couleur, colonne, fin, effacer, signe in re.findall(
                r"\x1b\[(\d+)m|\x1b\[(\d+)G|(\x1b\[K)|(\x1b\[2J\x1b\[H)|([^\r])", texte, re.S):
            if couleur:
                self.encre = ENCRES[couleur]
            elif colonne:
                self.colonne = int(colonne) - 1
            elif fin:
                self.cases[self.rangee][self.colonne:] = [VIDE] * (self.colonnes - self.colonne)
            elif effacer:
                self.effacer()
            elif signe == "\n":
                self.descendre()
            else:
                if self.colonne == self.colonnes:
                    self.descendre(suite=True)
                self.cases[self.rangee][self.colonne] = signe, self.encre
                self.colonne += 1

    def descendre(self, suite=False):
        """Passe à la rangée suivante. Une ligne trop longue y continue."""
        if suite:
            self.debut += "".join(signe for signe, _ in self.cases[self.rangee]).replace("\0", " ")
        else:
            self.passees.append((self.debut + self.lire(self.rangee)).rstrip())
            self.debut = ""
        self.colonne = 0
        self.rangee += 1
        if self.rangee == self.rangees:
            self.rangee -= 1
            self.cases = self.cases[1:] + [[VIDE] * self.colonnes]

    def lire(self, rangee):
        return "".join(signe for signe, _ in self.cases[rangee]).replace("\0", " ").rstrip()

    def texte(self):
        """Lignes montrées, sans les espaces de fin ni les lignes vides du bas."""
        lignes = list(map(self.lire, range(self.rangees)))
        while lignes and not lignes[-1]:
            lignes.pop()
        return lignes

    def tout(self):
        """Lignes écrites depuis que l'écran a été vidé, y compris celles qui en sont sorties.

        Une ligne trop longue pour l'écran y occupe plusieurs rangées. Elle ne compte ici qu'une fois.
        """
        return [*self.passees, (self.debut + self.lire(self.rangee)).rstrip()]

    def coin(self):
        """Premier point de la grille, centrée dans l'écran."""
        return (self.taille[0] - self.colonnes * LARGEUR) // 2, (self.taille[1] - self.rangees * HAUTEUR) // 2


@functools.lru_cache(maxsize=None)  # la dessiner prend une seconde
def lire_police():
    fichier, pas = dessin.police(), 2 + LARGEUR * HAUTEUR
    return {chr(struct.unpack_from("<H", fichier, i)[0]): fichier[i + 2:i + pas] for i in range(0, len(fichier), pas)}


def peindre_signe(police, signe, papier, encre):
    """Les vingt lignes d'une case, en rouge, vert et bleu."""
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
            cle = (signe, encre, FOND) if (r, c) == curseur else (signe, FOND, encre)
            if cle not in connus:
                connus[cle] = peindre_signe(police, *cle)
            cases.append(connus[cle])
        lignes += [bord + b"".join(case[y] for case in cases) + fin for y in range(HAUTEUR)]
    return lignes + [vide] * (hauteur - len(lignes))


def dessiner_panne(grille, lignes, police):
    """Lignes de points de l'écran après une panne : un bandeau par-dessus la grille."""
    largeur = grille.taille[0]
    vide, bord = octets(BANDEAU) * largeur, octets(BANDEAU) * MARGE
    bandeau = [vide] * MARGE
    for ligne in lignes:
        signes = [peindre_signe(police, signe, BANDEAU, BLANC) for signe in ligne]
        fin = octets(BANDEAU) * (largeur - MARGE - len(signes) * LARGEUR)
        bandeau += [bord + b"".join(signe[y] for signe in signes) + fin for y in range(HAUTEUR)]
    bandeau += [vide] * MARGE
    return bandeau + dessiner(grille, police)[len(bandeau):]


def dessiner_accueil(taille, pas, lignes, police):
    """Lignes de points de l'écran de démarrage : logo après tant de pas, nom, deux lignes de texte."""
    largeur, hauteur = taille
    haut = max(hauteur - HAUT_ACCUEIL, 0) // 2
    image = [bytearray(octets(FOND) * largeur) for _ in range(hauteur)]

    def encrer(x, y, encre, part):
        place = image[y]
        for i, sur in enumerate(octets(encre), 3 * x):
            place[i] = (place[i] * (255 - part) + sur * part + 127) // 255

    fichier, cote, rayon = dessin.logo(), dessin.COTE, dessin.HALO
    tailles = (cote ** 2, cote ** 2, (2 * rayon + 1) ** 2, 2 * (dessin.TOUR + 1), 3 * dessin.TOUR,
               dessin.HAUT_MOT * dessin.PAS_LETTRE * len(dessin.MOT))
    anneau, ordre, halo, trajet, couleurs, nom = (
        fichier[sum(tailles[:i]):sum(tailles[:i + 1])] for i in range(len(tailles)))
    gauche = (largeur - cote) // 2
    for place, passage in enumerate(ordre):
        if passage < pas and anneau[place]:
            teinte = int.from_bytes(couleurs[3 * passage:3 * passage + 3], "big")
            encrer(gauche + place % cote, haut + place // cote, teinte, anneau[place])
    for place, part in enumerate(halo):
        if part:
            encrer(gauche + trajet[2 * pas] - rayon + place % (2 * rayon + 1),
                   haut + trajet[2 * pas + 1] - rayon + place // (2 * rayon + 1), PERLE, part)
    large = dessin.PAS_LETTRE * len(dessin.MOT)
    for place, part in enumerate(nom):
        encrer((largeur - large) // 2 + place % large, haut + HAUT_NOM + place // large, TEXTE, part)
    for (texte, encre), sous in zip(lignes, HAUTS_LIGNES):
        for rang, signe in enumerate(texte):
            for place, part in enumerate(police.get(signe, police["\ufffd"])):
                encrer((largeur - len(texte) * LARGEUR) // 2 + rang * LARGEUR + place % LARGEUR,
                       haut + sous + place // LARGEUR, encre, part)
    return [bytes(ligne) for ligne in image]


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


def points_faux(obtenues, attendues):
    """Ligne et colonne de chaque point différent entre deux images de même taille."""
    for y, (obtenue, attendue) in enumerate(zip(obtenues, attendues)):
        if obtenue != attendue:
            for x in range(len(attendue) // 3):
                if obtenue[3 * x:3 * x + 3] != attendue[3 * x:3 * x + 3]:
                    yield y, x


def comparer(capture, grille, police):
    """Écarts entre une capture et la grille attendue, case par case."""
    largeur, hauteur, obtenues = lire_ppm(capture)
    if (largeur, hauteur) != grille.taille:
        return ["écran de %d x %d au lieu de %d x %d" % (largeur, hauteur, *grille.taille)]
    gauche, haut = grille.coin()
    cases = {}
    for y, x in points_faux(obtenues, dessiner(grille, police)):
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
    couleurs = [couple for encre in ENCRES.values() for couple in ((FOND, encre), (encre, FOND))]
    connus = {b"".join(peindre_signe(police, signe, *couple)): signe
              for signe in police if signe != "\0" for couple in couleurs}
    rangees = []
    for r in range(grille.rangees):
        bande = lignes[haut + r * HAUTEUR:haut + (r + 1) * HAUTEUR]
        rangees.append("".join(connus.get(b"".join(ligne[3 * x:3 * (x + LARGEUR)] for ligne in bande), "?")
                               for x in range(gauche, gauche + grille.colonnes * LARGEUR, LARGEUR)).rstrip())
    return "\n".join(rangees).rstrip("\n")


def comparer_accueil(capture, pas, lignes, police):
    """Écarts entre une capture et l'écran de démarrage attendu."""
    largeur, hauteur, obtenues = lire_ppm(capture)
    faux = list(points_faux(obtenues, dessiner_accueil((largeur, hauteur), pas, lignes, police)))
    return ["%d points faux au pas %d, le premier ligne %d, colonne %d" % (len(faux), pas, *faux[0])] if faux else []


def verifier_accueil(pilote):
    """Compare l'écran de démarrage à son dessin, à chaque étape annoncée."""
    version, etapes = pilote.attendre(r"\nORIGIN noyau (.+)\n").group(1), []
    while not etapes or etapes[-1][1] < dessin.TOUR:
        pas, texte = pilote.attendre(r"ORIGIN accueil (\d+) (.+)\n").groups()
        lignes = ("Version " + version, DISCRET), (texte, TEXTE)
        etapes.append((pilote.capturer("accueil-%s.ppm" % pas), int(pas), lignes))
    police = lire_police()
    return [ecart for etape in etapes for ecart in comparer_accueil(*etape, police)]


def verifier_panne(pilote):
    """La cause d'une panne reste à l'écran, puis une touche quitte la machine."""
    copie, cause = pilote.attendre(r"Kio\n((?:Ligne \d\n)+)\nORIGIN (faute .+)\n").groups()
    grille, police = Grille(1280, 800), lire_police()
    grille.ecrire(copie)
    lignes = "ORIGIN OS s'est arrêté.", cause, "Appuyez sur une touche pour redémarrer."
    for _ in range(20):  # la trace précède l'affichage de quelques instants
        largeur, hauteur, obtenues = lire_ppm(pilote.capturer("panne.ppm"))
        faux = list(points_faux(obtenues, dessiner_panne(grille, lignes, police)))
        if (largeur, hauteur) == grille.taille and not faux:
            break
    pilote.conclure("spc")
    return ["%d points faux, le premier ligne %d, colonne %d" % (len(faux), *faux[0])] if faux else []


def verifier_essai(pilote):
    """Compare l'écran de l'essai « ecran » à la copie reçue sur le port série."""
    taille, copie = pilote.attendre(r"\nORIGIN ecran (\d+ x \d+)\n((?:.*\n)*)ORIGIN ecran pret\n").groups()
    capture = pilote.capturer("ecran.ppm")
    grille, police = Grille(*map(int, taille.split(" x "))), lire_police()
    grille.ecrire(copie[:-1])  # le retour à la ligne final sépare la copie de la suite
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
    lignes = grille.texte()
    exiger(lignes == ["perdue", "origin> été ☃", "x" * 38, "0123456789" * 3 + "01234567", "89", "erreur"],
           "retours à la ligne ou défilement : %s" % lignes)
    entieres = ["perdue"] * 3 + ["origin> été ☃", "x" * 38, "0123456789" * 4, "erreur", ""]
    exiger(grille.tout() == entieres, "lignes sorties de l'écran, ou coupées : %s" % grille.tout())
    exiger(grille.cases[1][0] == ("o", ACCENT) and grille.cases[1][8] == ("é", TEXTE), "encres")
    juste = dessiner(grille, police)
    exiger(comparer(ecrire_ppm(juste), grille, police) == [], "une capture juste est refusée")
    exiger(texte(ecrire_ppm(juste), police).split("\n") == [ligne.replace("☃", "\ufffd") for ligne in lignes],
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

    ligne = Grille(400, 175)
    ligne.ecrire("origin> vrsion\x1b[9Gversion\x1b[K\x1b[11G")
    exiger((ligne.texte(), ligne.colonne) == (["origin> version"], 10), "ligne récrite : %s" % ligne.texte())
    ligne.ecrire("\x1b[9G\x1b[K")
    exiger(ligne.texte() == ["origin>"], "fin de ligne effacée : %s" % ligne.texte())

    attendu = 100, (("Version 1", DISCRET), ("Clavier : prêt", TEXTE))
    accueils = {
        "écran de démarrage juste": (*attendu, True),
        "un pas de trop": (101, attendu[1], False),
        "un accent perdu au démarrage": (100, (attendu[1][0], ("Clavier : pret", TEXTE)), False),
        "deux lignes échangées": (100, attendu[1][::-1], False),
    }
    for nom, (pas, textes, accepte) in accueils.items():
        capture = ecrire_ppm(dessiner_accueil((400, 380), pas, textes, police))
        exiger((not comparer_accueil(capture, *attendu, police)) == accepte, nom)
    return ecarts, len(defauts) + 2 + len(accueils)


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
