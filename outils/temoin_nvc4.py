"""Témoin NVC-4 : textes et tableaux dans le format .nvc, écrits depuis docs/NVC-4.md seul.

Il prolonge le témoin NVC-3, à qui il confie les fichiers des versions précédentes. Il
vérifie l'exemple du contrat, le corpus et les bornes, puis peut comparer la commande
« nova » à lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nvc4.py
  py -3 outils/temoin_nvc4.py --comparer target/release/nova.exe --essais 500
"""
import argparse
import random
import re
import struct
import sys
import tempfile
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import temoin_nova0 as nova0
import temoin_nova1 as nova1
import temoin_nova2 as nova2
import temoin_nova3 as nova3
import temoin_nvc2 as nvc2
import temoin_nvc3 as nvc3
from temoin_nvc import CODE_MAX, HALT, LOAD, PRINT, PUSH, RACINE, SIGNATURE, STORE, Refus, resceller
from temoin_nvc2 import EQ, JUMP, JUMPZ, NEG, NOT, OR, POSITIONS_MAX, PRINTB, SAUTS, SITUEES
from temoin_nvc3 import CALL, FONCTIONS_MAX, RETURN, exiger

CORPUS = RACINE / "corpus" / "nvc-4"
TEXT, ARRAY, CELL, FILL, PRINTT = 0x13, 0x14, 0x15, 0x16, 0x32
GET, SET, LENGTH, BYTES, CHARS = 0x60, 0x61, 0x62, 0x63, 0x64
AJOUTEES = {TEXT: "TEXT", ARRAY: "ARRAY", CELL: "CELL", FILL: "FILL", PRINTT: "PRINTT", GET: "GET", SET: "SET",
            LENGTH: "LENGTH", BYTES: "BYTES", CHARS: "CHARS"}
NUMEROTEES = (TEXT, ARRAY, CELL, FILL)
EFFETS = {TEXT: (0, 1), ARRAY: (0, 1), CELL: (1, 0), FILL: (1, 1), PRINTT: (1, 0), GET: (2, 1), SET: (3, 0),
          LENGTH: (1, 1), BYTES: (1, 1), CHARS: (1, 1)}
NOMS = {**nvc3.NOMS, **AJOUTEES}
PLACES, TABLES_MAX, OCTETS_MAX = 1024, 16384, 256
CODE_4_MAX = CODE_MAX + 3 * PLACES


def format_operande(nom):
    return "H" if nom in NUMEROTEES else nvc3.format_operande(nom)


def ins(nom, operande=None):
    return struct.pack("<BH", nom, operande) if nom in NUMEROTEES else nvc3.ins(nom, operande)


def decrire_textes(textes):
    """Entrées de la table des textes, puis leurs octets. Un texte est donné en octets."""
    entrees, fin = [], 0
    for texte in textes:
        fin += len(texte)
        entrees.append((fin, len(texte.decode("utf-8", "replace"))))
    return entrees, b"".join(textes)


def cumuler(longueurs):
    fins = []
    for longueur in longueurs:
        fins.append((fins[-1] if fins else 0) + longueur)
    return fins


def assembler(code, positions=(), arrivees=(), fonctions=(), textes=((), b""), fins=()):
    """`textes` : les entrées, puis les octets. `fins` : la fin de chaque tableau."""
    entrees, octets = textes
    corps = SIGNATURE + struct.pack("<HHII", 4, len(arrivees), len(code), len(positions)) + code
    corps += b"".join(struct.pack("<III", *p) for p in positions) + b"".join(struct.pack("<IH", *a) for a in arrivees)
    corps += struct.pack("<HHHH", len(fonctions), len(entrees), len(octets), len(fins))
    corps += b"".join(struct.pack("<IHHHH", *f) for f in fonctions)
    corps += b"".join(struct.pack("<HH", *e) for e in entrees) + octets + b"".join(struct.pack("<H", f) for f in fins)
    return corps + struct.pack("<I", zlib.crc32(corps))


class Traduction(nvc3.Traduction):
    """Un texte et un tableau y deviennent un numéro."""

    def __init__(self, texte, fonctions, chaines, piles, textes):
        super().__init__(texte, fonctions, chaines, piles)
        self.textes, self.tableaux, self.version_4 = textes, [], False

    def ajouter(self, nom, operande=None):
        self.version_4 = True
        self.code += ins(nom, operande)

    def instruction(self, genre, debut, *reste):
        if genre != "ranger":
            return super().instruction(genre, debut, *reste)
        nom, debut_indice, indice, valeur = reste
        self.code += ins(LOAD, self.variables[nom][0])
        self.calculer(indice, 1)
        self.calculer(valeur, 2)
        self.situer(SET, debut_indice)
        self.version_4 = True
        return None

    def afficher(self, type_):
        if type_ == nova3.TEXTE:
            self.ajouter(PRINTT)
        else:
            super().afficher(type_)

    def composer(self, genre, valeur, debut, reste, type_, hauteur):
        if genre == "valeur":
            self.ajouter(TEXT, self.textes.index(valeur))
            return nova3.TEXTE, hauteur + 1
        if genre == "mesure":
            self.ajouter({"length": LENGTH, "bytes": BYTES, "chars": CHARS}[valeur])
            return nova1.ENTIER, hauteur
        if genre == "case":
            debut_indice, indice = reste
            self.calculer(indice, hauteur)
            self.situer(GET, debut_indice)
            self.version_4 = True
            return type_[1], hauteur
        elements, nombre = reste
        numero, premiere = len(self.tableaux), sum(self.tableaux)
        self.tableaux.append(len(elements) if nombre is None else nombre)
        for rang, (_, calcul) in enumerate(elements):
            simple = self.calculer(calcul, hauteur)
            if nombre is None:
                self.ajouter(CELL, premiere + rang)
        self.ajouter(ARRAY if nombre is None else FILL, numero)
        return nova3.tableau_de(simple), hauteur + 1

    def assembler(self, arrivees, table):
        if self.version_4:
            textes = decrire_textes([texte.encode("utf-8") for texte in self.textes])
            return assembler(bytes(self.code), self.positions, arrivees, table, textes, cumuler(self.tableaux))
        if table:
            return nvc3.assembler(bytes(self.code), self.positions, arrivees, table)
        return nvc2.assembler(bytes(self.code), self.positions, arrivees)


def compiler(source):
    """Traduit un source valide. Lève nova0.Erreur s'il est refusé."""
    texte = nova0.sans_bom(source.decode("utf-8"))
    jetons = nova1.decouper(texte, nova3.JETON, nova3.lire_texte)
    fonctions, instructions = nova3.Analyse(jetons).programme()
    nova3.Controle(fonctions).programme(instructions)
    chaines, piles = nova2.controler_appels(fonctions, instructions)
    textes = sorted({jeton[1] for jeton in jetons if jeton[0] == "texte"}, key=lambda valeur: valeur.encode("utf-8"))
    return Traduction(texte, fonctions, chaines, piles, textes).fichier_entier(instructions)


class Fichier(NamedTuple):
    programme: list  # (place, instruction, opérande, position)
    arrivees: list
    fonctions: list
    textes: list  # en octets
    tableaux: list  # (première case, nombre de cases)


class Controle(nvc3.Controle):
    noms, situees, nombres = NOMS, (*SITUEES, GET, SET), 8

    def __init__(self, code, positions, arrivees, fonctions, textes, tableaux):
        super().__init__(code, positions, arrivees, fonctions)
        self.cases = sum(longueur for _, longueur in tableaux)
        self.places = PLACES - self.cases
        self.bornes = {TEXT: (len(textes), "B212"), ARRAY: (len(tableaux), "B213"), FILL: (len(tableaux), "B213"),
                       CELL: (self.cases, "B213")}

    @staticmethod
    def forme(nom):
        return "<" + format_operande(nom)

    @staticmethod
    def effet(nom):
        return EFFETS[nom] if nom in EFFETS else nvc2.effet(nom)

    def numero(self, nom, operande, ici):
        if nom in self.bornes:
            borne, code = self.bornes[nom]
            exiger(operande < borne, code, ici)


def controler(octets):
    """Pour la version 4 : tailles et somme, textes, tableaux, puis code."""
    exiger(SIGNATURE.startswith(octets[:4]), "B101", 0)
    exiger(len(octets) >= 16, "B104", len(octets))
    version_lue, nombre_arrivees, taille, nombre_positions = struct.unpack_from("<HHII", octets, 4)
    exiger(version_lue == 4, "B102", 4)
    exiger(taille <= CODE_4_MAX, "B106", 8)
    exiger(nombre_positions <= POSITIONS_MAX, "B106", 12)
    apres_code = 16 + taille
    apres_positions = apres_code + 12 * nombre_positions
    nombres = apres_positions + 6 * nombre_arrivees
    exiger(len(octets) >= nombres + 8, "B104", len(octets))
    nombre_fonctions, nombre_textes, octets_textes, nombre_tableaux = struct.unpack_from("<HHHH", octets, nombres)
    exiger(nombre_fonctions <= FONCTIONS_MAX, "B106", nombres)
    exiger(nombre_textes <= TABLES_MAX, "B106", nombres + 2)
    exiger(nombre_tableaux <= TABLES_MAX, "B106", nombres + 6)
    table_textes = nombres + 8 + 12 * nombre_fonctions
    debut_octets = table_textes + 4 * nombre_textes
    table_tableaux = debut_octets + octets_textes
    fin = table_tableaux + 2 * nombre_tableaux
    exiger(len(octets) >= fin + 4, "B104", len(octets))
    exiger(len(octets) == fin + 4, "B105", fin + 4)
    exiger(struct.unpack_from("<I", octets, fin)[0] == zlib.crc32(octets[:fin]), "B107", fin)

    textes, precedente = [], 0
    for numero in range(nombre_textes):
        entree = table_textes + 4 * numero
        fin_texte, signes = struct.unpack_from("<HH", octets, entree)
        exiger(precedente <= fin_texte <= octets_textes and fin_texte - precedente <= OCTETS_MAX, "B212", entree)
        texte = octets[debut_octets + precedente:debut_octets + fin_texte]
        exiger(est_un_texte(texte, signes) and (not textes or textes[-1] < texte), "B212", entree)
        textes.append(texte)
        precedente = fin_texte
    exiger(precedente == octets_textes, "B212", nombres + 4)
    tableaux, precedente = [], 0
    for numero in range(nombre_tableaux):
        fin_tableau = struct.unpack_from("<H", octets, table_tableaux + 2 * numero)[0]
        exiger(precedente <= fin_tableau <= PLACES, "B213", table_tableaux + 2 * numero)
        tableaux.append((precedente, fin_tableau - precedente))
        precedente = fin_tableau

    arrivees = list(struct.iter_unpack("<IH", octets[apres_positions:nombres]))
    fonctions = list(struct.iter_unpack("<IHHHH", octets[nombres + 8:table_textes]))
    positions = list(struct.iter_unpack("<III", octets[apres_code:apres_positions]))
    programme = Controle(octets[16:apres_code], positions, arrivees, fonctions, textes, tableaux).parcourir()
    return Fichier(programme, arrivees, fonctions, textes, tableaux)


def est_un_texte(octets, signes):
    """Vrai pour de l'UTF-8 sans caractère interdit, de `signes` caractères."""
    try:
        texte = octets.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return "\t" not in texte and not nova1.TROMPEUR.search(texte) and len(texte) == signes


def version(octets):
    """1, 2 ou 3 pour les fichiers des versions précédentes, 4 pour tout le reste."""
    trouvee = octets[4] + 256 * octets[5] if len(octets) >= 16 and octets[:4] == SIGNATURE else 4
    return trouvee if trouvee in (1, 2, 3) else 4


class Arret(Exception):
    def __init__(self, code):
        super().__init__(code)
        self.code = code


class Machine:
    """Exécute un fichier accepté. Les cases occupent la fin des places, les variables leur début."""

    def __init__(self, fichier, budget, instants=None):
        self.fichier, self.budget, self.instants = fichier, budget, instants
        self.index = {place: i for i, (place, *_) in enumerate(fichier.programme)}
        self.cases = PLACES - sum(longueur for _, longueur in fichier.tableaux)
        self.places, self.pile, self.retours = [0] * PLACES, [], []
        self.sortie, self.etapes = [], 0

    def derouler(self):
        i = 0
        while True:
            place, nom, operande, position = self.fichier.programme[i]
            if nom == HALT:
                return "ok", "-", "".join(self.sortie), self.etapes
            try:
                self.compter()
                suite = self.suivre(nom, operande, place)
            except Arret as arret:
                ou = "%d:%d" % tuple(position) if arret.code[0] == "N" else "+%d" % (16 + place)
                return arret.code, ou, "".join(self.sortie), self.etapes
            i = i + 1 if suite is None else self.index[suite]

    def compter(self, etapes=1):
        """Compte les étapes d'une instruction. Sans assez de budget, elle n'a aucun effet visible."""
        if self.etapes + etapes > self.budget:
            self.etapes = self.budget
            raise Arret("B301")
        self.etapes += etapes

    def designer(self, table, numero):
        if not 0 <= numero < len(table):
            raise Arret("B302")
        return table[numero]

    def chercher(self, tableau, indice):
        premiere, longueur = self.designer(self.fichier.tableaux, tableau)
        if not 0 <= indice < longueur:
            raise Arret("N503")
        return self.cases + premiere + indice

    def montrer(self, texte):
        self.sortie.append(texte + "\n")
        if self.instants is not None:
            self.instants.append(self.etapes)

    def suivre(self, nom, operande, place):
        """Fait une instruction. Renvoie la place où continuer, ou None pour la suivante."""
        pile, places = self.pile, self.places
        if nom in (PUSH, TEXT, ARRAY):
            pile.append(operande)
        elif nom == LOAD:
            pile.append(places[operande])
        elif nom == STORE:
            places[operande] = pile.pop()
        elif nom == CELL:
            places[self.cases + operande] = pile.pop()
        elif nom == FILL:
            premiere, longueur = self.fichier.tableaux[operande]
            self.compter(longueur)
            debut = self.cases + premiere
            places[debut:debut + longueur] = [pile.pop()] * longueur
            pile.append(operande)
        elif nom == GET:
            indice, tableau = pile.pop(), pile.pop()
            pile.append(places[self.chercher(tableau, indice)])
        elif nom == SET:
            valeur, indice, tableau = pile.pop(), pile.pop(), pile.pop()
            places[self.chercher(tableau, indice)] = valeur
        elif nom == LENGTH:
            pile.append(self.designer(self.fichier.tableaux, pile.pop())[1])
        elif nom in (BYTES, CHARS):
            texte = self.designer(self.fichier.textes, pile.pop())
            pile.append(len(texte) if nom == BYTES else len(texte.decode("utf-8")))
        elif nom == PRINTT:
            texte = self.designer(self.fichier.textes, pile.pop())
            self.compter(max(0, (len(texte) - 1) // 16))
            self.montrer(texte.decode("utf-8"))
        elif nom in (PRINT, PRINTB):
            valeur = pile.pop()
            self.montrer(str(valeur) if nom == PRINT else "true" if valeur else "false")
        elif nom == NOT:
            pile.append(int(pile.pop() == 0))
        elif nom in SAUTS:
            return self.sauter(nom, self.fichier.arrivees[operande][0])
        elif nom == CALL:
            debut, premiere, parametres, _, _ = self.fichier.fonctions[operande]
            for rang in reversed(range(parametres)):
                places[premiere + rang] = pile.pop()
            self.retours.append(place + 3)
            return debut
        elif nom == RETURN:
            return self.retours.pop()
        else:
            droite = pile.pop()
            resultat = -droite if nom == NEG else nvc2.calculer(nom, pile.pop(), droite)
            if resultat is None or not nova0.MINIMUM <= resultat <= nova0.MAXIMUM:
                raise Arret("N502" if resultat is None else "N501")
            pile.append(resultat)
        return None

    def sauter(self, nom, arrivee):
        if nom == JUMP:
            return arrivee
        if nom == JUMPZ:
            return None if self.pile.pop() else arrivee
        if (self.pile[-1] != 0) == (nom == OR):
            return arrivee
        self.pile.pop()
        return None


def executer(octets, budget=nova1.BUDGET, instants=None):
    """Renvoie (résultat, position ou octet, sortie, étapes). `instants` reçoit l'étape de chaque affichage."""
    if version(octets) < 4:
        return nvc3.executer(octets, budget, instants)
    try:
        fichier = controler(octets)
    except Refus as refus:
        return refus.code, "+%d" % refus.octet, "", 0
    return Machine(fichier, budget, instants).derouler()


def montrer(octets):
    """Texte de « nova dump » pour un fichier accepté."""
    if version(octets) < 4:
        return nvc3.montrer(octets)
    fichier, lignes = controler(octets), []
    titres = {debut: "fonction %d, paramètres : %d" % (numero, parametres)
              for numero, (debut, _, parametres, _, _) in enumerate(fichier.fonctions)}
    for (place, nom, operande, _), ligne in zip(fichier.programme,
                                                nvc2.lignes(fichier.programme, fichier.arrivees, NOMS)):
        if place in titres:
            lignes.append(titres[place])
        if nom == TEXT:
            ligne += '\t"%s"' % re.sub(r'(["\\])', r"\\\1", fichier.textes[operande].decode("utf-8"))
        elif nom in (ARRAY, FILL):
            ligne += "\tcases : %d" % fichier.tableaux[operande][1]
        lignes.append(ligne)
    return "".join(ligne + "\n" for ligne in lignes)


UN, ZERO, FIN = ins(PUSH, 1), ins(PUSH, 0), ins(HALT)


def fichier(programme, *fonctions, positions=(), arrivees=(), textes=(), tableaux=(), entrees=None, fins=None):
    """Assemble des morceaux. Une fonction : (code, première variable, paramètres, chaîne, pile).

    `entrees` et `fins` remplacent ce que l'on écrirait d'après `textes` et `tableaux`.
    """
    code, table = [programme], []
    for morceau, *reste in fonctions:
        table.append((sum(map(len, code)), *reste))
        code.append(morceau)
    justes, octets = decrire_textes(textes)
    return assembler(b"".join(code), positions, arrivees, table, (justes if entrees is None else entrees, octets),
                     cumuler(tableaux) if fins is None else fins)


def exemple_du_contrat():
    contrat = (RACINE / "docs" / "NVC-4.md").read_text(encoding="utf-8")
    source, octets, vue = (re.search(motif, contrat, re.S).group(1) for motif in (
        r"```nova\n(.*?)```", r"avant la somme de contrôle :\s+```text\n(.*?)```", r"```text\n(\+16\t.*?)```"))
    return source.encode("utf-8"), bytes.fromhex(octets), vue


def cas_invalides():
    """(nom, octets, résultat, octet, intention). Attentes écrites à la main."""
    # Code à 16, position à 65, nombres à 77, texte à 85, ses octets à 89, tableau à 92, somme à 94.
    exemple = compiler(exemple_du_contrat()[0])

    def nombre(octet, valeur):
        return exemple[:octet] + struct.pack("<H", valeur) + exemple[octet + 2:]

    def deux(*textes, **reste):
        """Deux textes ou plus : le code tient en un octet, la table commence à la place 25."""
        return fichier(FIN, textes=textes, **reste)

    rend = (UN + ins(RETURN) + FIN, 0, 1, 1, 1)
    return [
        ("version-5", nombre(4, 5), "B102", 4, "Version future"),
        ("nombres-coupes", exemple[:84], "B104", 84, "Il manque un octet au dernier nombre"),
        ("fonctions-trop-nombreuses", nombre(77, 2979), "B106", 77, "Une fonction de trop pour F"),
        ("textes-trop-nombreux", nombre(79, 16385), "B106", 79, "Un texte de trop pour T"),
        ("tableaux-trop-nombreux", nombre(83, 16385), "B106", 83, "Un tableau de trop pour N"),
        ("texte-annonce-absent", nombre(79, 2), "B104", 98, "T annonce une entrée de plus"),
        ("texte-non-annonce", nombre(79, 0), "B105", 94, "T annonce une entrée de moins"),
        ("octets-des-textes-en-moins", nombre(81, 4), "B104", 98, "B annonce un octet de plus"),
        ("octets-des-textes-en-trop", nombre(81, 2), "B105", 97, "B annonce un octet de moins"),
        ("tableau-non-annonce", nombre(83, 0), "B105", 96, "N annonce une entrée de moins"),
        ("texte-abime", exemple[:89] + b"N" + exemple[90:], "B107", 94, "Une lettre changée sans recalculer la somme"),
        ("texte-au-dela-des-octets", deux(b"abc", entrees=[(4, 4)]), "B212", 25, "Sa fin dépasse B"),
        ("texte-qui-recule", deux(b"a", b"b", entrees=[(2, 2), (1, 0)]), "B212", 29, "Sa fin précède celle du premier"),
        ("texte-de-257-octets", deux(b"a" * 257), "B212", 25, "Un octet de trop"),
        ("texte-qui-n-est-pas-de-l-utf-8", deux(b"\xff"), "B212", 25, "Octet impossible"),
        ("texte-coupe-dans-un-caractere", deux(b"\xc3", b"\xa9"), "B212", 25, "Un caractère partagé entre deux textes"),
        ("texte-avec-echappement-de-terminal", deux(b"\x1b[31m"), "B212", 25, "Aucun ordre pour le terminal"),
        ("texte-avec-fin-de-ligne", deux(b"a\nb"), "B212", 25, "Un texte est une seule ligne"),
        ("texte-avec-tabulation", deux(b"a\tb"), "B212", 25, "Interdite aussi dans le langage"),
        ("texte-avec-commande-c1", deux("\u009b2J".encode("utf-8")), "B212", 25, "Ordre de terminal sur un seul signe"),
        ("texte-avec-marque-de-direction", deux("a\u202eb".encode("utf-8")), "B212", 25, "Elle retournerait la suite"),
        ("texte-caracteres-faux", deux("été".encode("utf-8"), entrees=[(5, 5)]), "B212", 25,
         "Cinq octets, mais trois caractères"),
        ("textes-en-desordre", deux(b"b", b"a"), "B212", 29, "Les textes suivent l'ordre de leurs octets"),
        ("textes-du-plus-long-au-plus-court", deux(b"ab", b"a"), "B212", 29, "Le début d'un texte vient avant lui"),
        ("texte-en-double", deux(b"a", b"a"), "B212", 29, "L'égalité se lit sur les numéros"),
        ("octets-sans-texte", deux(b"abc", entrees=[]), "B212", 21, "B vaut 3, mais il n'y a aucun texte"),
        ("octets-apres-le-dernier-texte", deux(b"abc", entrees=[(2, 2)]), "B212", 21, "Un octet n'est à personne"),
        ("tableau-qui-recule", fichier(FIN, fins=[3, 2]), "B213", 27, "Sa fin précède celle du premier"),
        ("tableau-au-dela-de-la-memoire", fichier(FIN, fins=[1025]), "B213", 25, "Une case de trop"),
        ("texte-avant-tableau", deux(b"\xff", fins=[1025]), "B212", 25, "Les textes sont contrôlés d'abord"),
        ("tableau-avant-code", fichier(b"\x17" + FIN, fins=[1025]), "B213", 26, "Les tables sont contrôlées avant le code"),
        ("texte-en-version-3", nvc3.assembler(ins(TEXT, 0) + FIN), "B201", 16, "TEXT n'existe pas en version 3"),
        ("longueur-en-version-2", nvc2.assembler(UN + ins(LENGTH) + FIN), "B201", 25, "LENGTH non plus"),
        ("instruction-apres-fill", fichier(b"\x17" + FIN), "B201", 16, "Premier code libre après FILL"),
        ("instruction-apres-printt", fichier(b"\x33" + FIN), "B201", 16, "Premier code libre après PRINTT"),
        ("instruction-apres-chars", fichier(b"\x65" + FIN), "B201", 16, "Premier code libre après CHARS"),
        ("texte-coupe", fichier(ins(TEXT, 0)[:2]), "B202", 16, "Il manque un octet au numéro"),
        ("texte-absent", fichier(ins(TEXT, 0) + FIN), "B212", 16, "La table est vide"),
        ("texte-numero-suivant", fichier(ins(TEXT, 1) + FIN, textes=[b"a"]), "B212", 16,
         "Un seul texte, il porte le numéro 0"),
        ("tableau-absent", fichier(ins(ARRAY, 0) + FIN), "B213", 16, "La table est vide"),
        ("remplissage-absent", fichier(ins(FILL, 0) + FIN), "B213", 16, "Le numéro est contrôlé avant la pile"),
        ("case-absente", fichier(UN + ins(CELL, 2) + FIN, tableaux=[2]), "B213", 25, "Deux cases, numérotées 0 et 1"),
        ("case-pile-vide", fichier(ins(CELL, 0) + FIN, tableaux=[1]), "B203", 16, "Rien à ranger"),
        ("remplissage-pile-vide", fichier(ins(FILL, 0) + FIN, tableaux=[1]), "B203", 16, "Aucune valeur à répéter"),
        ("affichage-pile-vide", fichier(ins(PRINTT) + FIN), "B203", 16, "Aucun texte à afficher"),
        ("lecture-sans-tableau", fichier(UN + ins(GET) + FIN), "B203", 25, "Un indice seul"),
        ("ecriture-sans-tableau", fichier(UN * 2 + ins(SET) + FIN), "B203", 34, "Un indice et une valeur seulement"),
        ("longueur-pile-vide", fichier(ins(LENGTH) + FIN), "B203", 16, "Rien à mesurer"),
        ("lecture-sans-position", fichier(UN * 2 + ins(GET) + ins(PRINT) + FIN), "B207", 34, "GET peut échouer"),
        ("ecriture-position-decalee", fichier(UN * 3 + ins(SET) + FIN, positions=[(26, 1, 1)]), "B207", 45,
         "SET est à la place 27"),
        ("longueur-avec-position", fichier(ins(ARRAY, 0) + ins(LENGTH) + ins(PRINT) + FIN, positions=[(3, 1, 1)],
                                           tableaux=[1]), "B207", 22, "LENGTH ne peut pas échouer"),
        ("variable-sans-place", fichier(UN + ins(STORE, 0) + FIN, tableaux=[1024]), "B205", 25,
         "Les cases occupent toute la mémoire"),
        ("variable-dans-les-cases", fichier((UN + ins(STORE, 0)) + UN + ins(STORE, 1) + FIN, tableaux=[1023]), "B205", 37,
         "Une seule place reste aux variables"),
        ("case-lue-comme-une-variable", fichier(ins(LOAD, 1023) + ins(PRINT) + FIN, tableaux=[1]), "B205", 16,
         "LOAD ne lit pas les cases"),
        ("parametre-dans-les-cases", fichier(FIN, rend, tableaux=[1024]), "B211", 36, "Un paramètre occupe aussi une place"),
        ("pile-au-dela-de-256", fichier(UN * 256 + ins(TEXT, 0) + FIN, textes=[b"a"]), "B204", 2320,
         "Un texte occupe une valeur"),
    ]


def cas_fabriques():
    """Fichiers acceptés que le compilateur n'écrirait pas, exécutés en 1 000 étapes au plus.

    (nom, octets, résultat, position, sortie, étapes, intention). Attentes écrites à la main.
    """
    def montre(valeur):
        return ins(PUSH, valeur) + ins(PRINTT) + FIN

    def lit(tableau, indice, **reste):
        """GET est à la place 18."""
        code = ins(PUSH, tableau) + ins(PUSH, indice) + ins(GET) + ins(PRINT) + FIN
        return fichier(code, positions=[(18, 3, 5)], **reste)

    # 1 000 cases demandent 1 001 étapes, après celle de PUSH.
    trop_long = UN + ins(FILL, 0) + ins(JUMPZ, 0) + FIN
    copie = (ins(PUSH, 7) + ins(CELL, 1) + ins(ARRAY, 0) + ins(PUSH, 0) + ins(ARRAY, 1) + ins(PUSH, 0) + ins(GET)
             + ins(SET) + ins(ARRAY, 0) + ins(PUSH, 0) + ins(GET) + ins(PRINT) + FIN)
    return [
        ("rien-de-nouveau", fichier(UN + ins(PRINT) + FIN), "ok", "-", "1\n", 2, "T, B et N peuvent valoir 0"),
        ("texte-designe-par-un-nombre", fichier(montre(1), textes=[b"a", b"b"]), "ok", "-", "b\n", 2,
         "Un numéro reste un entier"),
        ("texte-pris-pour-un-nombre", fichier(ins(TEXT, 1) + ins(PRINT) + FIN, textes=[b"a", b"b"]), "ok", "-", "1\n", 2,
         "De même dans l'autre sens"),
        ("nombre-qui-n-est-pas-un-texte", fichier(UN + ins(PRINT) + montre(2), textes=[b"a", b"b"]), "B302", "+35", "1\n", 4,
         "Seulement les numéros 0 et 1"),
        ("nombre-negatif-pris-pour-un-texte", fichier(ins(PUSH, -1) + ins(BYTES) + ins(PRINT) + FIN, textes=[b"a"]),
         "B302", "+25", "", 2, "Aucun numéro n'est négatif"),
        ("grand-nombre-pris-pour-un-texte", fichier(ins(PUSH, 2**32) + ins(CHARS) + ins(PRINT) + FIN, textes=[b"a"]),
         "B302", "+25", "", 2, "Ses 32 bits de poids faible sont nuls"),
        ("nombre-qui-n-est-pas-un-tableau", fichier(UN + ins(LENGTH) + ins(PRINT) + FIN, tableaux=[4]), "B302", "+25", "", 2,
         "Un seul tableau, il porte le numéro 0"),
        ("grand-nombre-pris-pour-un-tableau", lit(2**32, 0, tableaux=[1]), "B302", "+34", "", 3,
         "Le tableau est contrôlé avant l'indice"),
        ("tableau-designe-par-un-nombre", lit(1, 0, tableaux=[1, 1]), "ok", "-", "0\n", 4,
         "Une case jamais remplie vaut 0"),
        ("grand-indice", lit(0, 2**32, tableaux=[1]), "N503", "3:5", "", 3, "Ses 32 bits de poids faible sont nuls"),
        ("plus-petit-indice", lit(0, nova0.MINIMUM, tableaux=[1]), "N503", "3:5", "", 3, "Aucun débordement en cherchant"),
        ("case-d-un-tableau-voisin", lit(0, 1, tableaux=[1, 5]), "N503", "3:5", "", 3,
         "La case existe, mais dans l'autre tableau"),
        ("tableau-vide-lu", lit(1, 0, tableaux=[1, 0, 1]), "N503", "3:5", "", 3, "Un tableau vide entre deux autres"),
        ("copie-d-une-case", fichier(copie, positions=[(36, 1, 1), (37, 1, 1), (50, 1, 2)], tableaux=[1, 1]), "ok", "-", "7\n", 12,
         "Lue dans un tableau, écrite dans l'autre"),
        ("remplissage-vide", fichier(UN + ins(FILL, 0) + ins(PRINT) + FIN, tableaux=[0]), "ok", "-", "0\n", 3,
         "Une étape quand même, et le numéro reste"),
        ("remplissage-sans-debordement",
         fichier(ins(PUSH, 5) + ins(STORE, 0) + ins(PUSH, 9) + ins(FILL, 0) + ins(PRINT) + ins(LOAD, 0) + ins(PRINT) + FIN,
                 tableaux=[900]), "ok", "-", "0\n5\n", 907, "La variable voisine ne change pas"),
        ("budget-epuise-en-remplissant", fichier(trop_long, arrivees=[(15, 0)], tableaux=[1000]), "B301", "+25", "", 1000,
         "L'arrêt désigne FILL"),
        ("textes-egaux-selon-leur-numero", fichier(ins(TEXT, 0) + ins(TEXT, 0) + ins(EQ) + ins(PRINTB) + FIN, textes=[b"a"]),
         "ok", "-", "true\n", 4, "Une seule étape pour comparer"),
        ("tableau-dans-une-fonction",
         fichier(ins(ARRAY, 0) + ins(CALL, 0) + ins(PRINT) + FIN,
                 (ins(LOAD, 0) + ins(LENGTH) + ins(RETURN) + FIN, 0, 1, 1, 1), tableaux=[3]), "ok", "-", "3\n", 6,
         "CALL transmet le numéro"),
    ]


def programmes_valides():
    """Programmes valides du corpus NOVA-3 : (cas, source, attente)."""
    for cas, attendu in nova3.lire_attendus().items():
        if attendu[0] == "ok" or attendu[0].startswith("N5"):
            yield cas, (nova3.CORPUS / (cas + ".nova")).read_bytes(), attendu


def tables():
    """Contenu attendu des trois tables du corpus."""
    valides = ["cas\tetapes\tempreinte\toctets"]
    for cas, source, _ in programmes_valides():
        octets = compiler(source)
        valides.append("\t".join((cas, str(executer(octets)[3]), octets[-4:][::-1].hex().upper(),
                                  nvc2.hexadecimal(octets))))
    invalides = ["cas\tresultat\toctet\toctets\tintention"]
    for cas, octets, resultat, octet, intention in cas_invalides():
        invalides.append("\t".join((cas, resultat, str(octet), nvc2.hexadecimal(octets), intention)))
    fabriques = ["cas\tresultat\tposition\tsortie\tetapes\toctets\tintention"]
    for cas, octets, resultat, position, sortie, etapes, intention in cas_fabriques():
        fabriques.append("\t".join((cas, resultat, position, nvc2.ecrire_sortie(sortie), str(etapes),
                                    nvc2.hexadecimal(octets), intention)))
    return {"valides.tsv": valides, "invalides.tsv": invalides, "fabriques.tsv": fabriques}


def memes_etapes(source, budget=nova1.BUDGET):
    """Vrai si le bytecode et l'arbre donnent le même résultat et s'arrêtent à la même étape."""
    octets = compiler(source)
    arbre, code = nova3.evaluer(source, budget), executer(octets, budget)
    if code[0] == "B301":  # chacun montre l'endroit à sa façon
        return arbre[::2] == code[::2] and arbre[3] == code[3]
    if arbre != code:
        return False
    etapes = code[3]
    return etapes == 0 or nova3.evaluer(source, etapes - 1)[::2] == executer(octets, etapes - 1)[::2]


def cas_aux_bornes():
    """(nom, octets, résultat, position). Dernier cas accepté, premier cas refusé."""
    def distincts(nombre):
        return [b"%05d" % n for n in range(nombre)]

    vide = assembler(FIN)
    grand = SIGNATURE + struct.pack("<HHII", 4, 0, CODE_4_MAX + 1, 0)
    return [
        ("texte de 256 octets", fichier(FIN, textes=[b"a" * 256]), "ok", "-"),
        ("1 024 cases", fichier(FIN, tableaux=[1024]), "ok", "-"),
        ("1 023 cases et une variable", fichier(UN + ins(STORE, 0) + FIN, tableaux=[1023]), "ok", "-"),
        ("13 107 textes, 65 535 octets", fichier(FIN, textes=distincts(13107)), "ok", "-"),
        ("16 384 tableaux vides", fichier(FIN, tableaux=[0] * 16384), "ok", "-"),
        ("16 385 tableaux vides", fichier(FIN, tableaux=[0] * 16385), "B106", "+23"),
        ("code trop grand", grand, "B106", "+8"),
        ("fichier vide", vide, "ok", "-"),
    ]


def verifier():
    ecarts = []

    def attendre(vrai, message):
        if not vrai:
            ecarts.append(message)

    source, octets, vue = exemple_du_contrat()
    exemple = compiler(source)
    attendre(exemple[:-4] == octets and len(exemple) == 98, "octets de l'exemple du contrat")
    attendre(executer(exemple) == ("ok", "-", "Max\n40\n", 12), "exécution de l'exemple")
    attendre(montrer(exemple) == vue, "vue de l'exemple par nova dump")
    for taille in range(len(exemple)):
        attendre(executer(exemple[:taille])[0][:1] == "B", "préfixe de %d octets accepté" % taille)
    for bit in range(8 * len(exemple)):
        abime = bytearray(exemple)
        abime[bit // 8] ^= 1 << bit % 8
        attendre(executer(bytes(abime))[0][:1] == "B", "bit %d inversé accepté" % bit)
    for nom, octets, *attendu in cas_aux_bornes():
        attendre(list(executer(octets)[:2]) == attendu, "%s : %r" % (nom, executer(octets)[:2]))

    # La plus grande suite de cases écrites une à une, avec le plus de code pour chacune.
    dense = b"let t=[" + b"1," * 1022 + b"1];print(t[0]" + b"+1" * ((65536 - 2065) // 2) + b");"
    taille = struct.unpack_from("<I", compiler(dense), 8)[0]
    attendre(len(dense) > 65500 and CODE_MAX < taille <= CODE_4_MAX, "source le plus dense : %d octets de code" % taille)

    # Corpus, puis accord avec l'arbre, étape par étape.
    voulues = tables()
    for nom, lignes in voulues.items():
        presentes = (CORPUS / nom).read_text(encoding="utf-8").splitlines()
        attendre(presentes == lignes, "table %s différente de ce que le contrat impose" % nom)
    for cas, source, attendu in programmes_valides():
        attendre(executer(compiler(source)) == attendu and memes_etapes(source), "exécution de " + cas)
    for cas, octets, resultat, octet, _ in cas_invalides():
        obtenu = executer(octets)
        attendre(obtenu == (resultat, "+%d" % octet, "", 0), "%s : %r" % (cas, obtenu))
    for cas, octets, *attendu, _ in cas_fabriques():
        obtenu = list(executer(octets, 1000))
        attendre(obtenu == attendu, "%s : %r" % (cas, obtenu))
    alea, accord = random.Random(1), 0
    for _ in range(1500):
        source = nova3.programme_au_hasard(alea)
        if nova3.evaluer(source, 1000)[0][:2] in ("ok", "N5", "B3"):
            accord += 1
            attendre(memes_etapes(source, 1000), "l'arbre et le bytecode diffèrent : %r" % source)

    # Un ancien source garde ses octets, un ancien fichier garde son sort.
    for cas, source, _ in nvc2.programmes_valides():
        attendre(compiler(source) == nvc2.compiler(source), cas + " : autres octets qu'en version 2")
    for cas, source, _ in nvc3.programmes_valides():
        attendre(compiler(source) == nvc3.compiler(source), cas + " : autres octets qu'en version 3")
    sans_ajout = b"fn f(t: [int], x: text) -> text { return x; }\n"
    attendre(version(compiler(sans_ajout)) == 3, "un type ajouté ne demande pas la version 4")
    for cas, octets, resultat, octet, _ in nvc3.cas_invalides():
        attendu = ("B104", "+75") if cas == "version-4" else (resultat, "+%d" % octet)
        attendre(executer(octets)[:2] == attendu, "version 3, %s : %r" % (cas, executer(octets)[:2]))

    for ecart in ecarts[:20]:
        print("ÉCART", ecart)
    print("Format NVC-4 : %d programmes valides, %d fichiers invalides, %d fabriqués, %d programmes au hasard, "
          "%d écart(s)." % (*(len(voulues[nom]) - 1 for nom in ("valides.tsv", "invalides.tsv", "fabriques.tsv")),
                            accord, len(ecarts)))
    return len(ecarts)


def muter(alea, octets):
    """Abîme un fichier valide. Le plus souvent, la somme est recalculée pour que le
    défaut arrive jusqu'au contrôle des tables et du code."""
    lue, abime, choix = version(octets), bytearray(octets), alea.random()
    if lue == 4:
        contenu = controler(octets)
        programme, tables_finales = contenu.programme, range(len(octets) - 4 - 2 * len(contenu.tableaux)
                                                             - sum(map(len, contenu.textes))
                                                             - 4 * len(contenu.textes), len(octets) - 4)
    else:
        programme, tables_finales = (nvc3.controler(octets) if lue == 3 else nvc2.controler(octets))[0], range(0)
    if tables_finales and choix < 0.35:
        # Un octet des textes, des tableaux ou de leurs entrées.
        for _ in range(alea.randint(1, 2)):
            place = alea.choice(tables_finales)
            abime[place] = alea.choice([0, 1, 9, 10, 27, 255, abime[place] ^ 1, max(0, abime[place] - 1),
                                        min(255, abime[place] + 1)])
        return resceller(bytes(abime))
    if choix < 0.7:
        # Un autre numéro, ou une autre instruction de même taille.
        place, nom, operande, _ = alea.choice(programme)
        semblables = [autre for autre in NOMS if format_operande(autre) == format_operande(nom)]
        if operande is not None:
            operande = alea.randint(-2, 9) if nom == PUSH else max(0, operande + alea.choice([-1, 0, 1]))
        neuve = ins(alea.choice(semblables), operande)
        abime[16 + place:16 + place + len(neuve)] = neuve
        return resceller(bytes(abime))
    for _ in range(alea.randint(1, 3)):
        i, action = alea.randrange(len(abime)), alea.random()
        if action < 0.6:
            abime[i] = alea.choice([0, 1, 2, 3, 4, 0xFF, alea.randrange(256), *NOMS])
        elif action < 0.8:
            del abime[i]
        else:
            abime.insert(i, alea.randrange(256))
    return resceller(bytes(abime)) if alea.random() < 0.7 else bytes(abime)


def comparer(binaire, essais, graine, budget):
    """Compare « nova compile », « exec » et « dump » au témoin, fichiers abîmés compris."""
    alea, plans = random.Random(graine), []
    for _ in range(essais):
        source = alea.choice((nova1, nova2, *[nova3] * 4)).programme_au_hasard(alea)
        juge = nova3.evaluer(source, budget)
        plan = [("compile", source, juge[:2] + ("",), None)]
        if juge[0][:2] in ("ok", "N5", "B3"):
            octets = compiler(source)
            plan = [("compile", source, ("ok", "-", ""), octets)]
            for candidat in (octets, muter(alea, octets), muter(alea, octets)):
                verdict = executer(candidat, budget)
                refuse = verdict[0][0] == "B" and verdict[0][1] != "3"
                plan.append(("exec", candidat, verdict[:3], None))
                plan.append(("dump", candidat, verdict[:3] if refuse else ("ok", "-", montrer(candidat)), None))
        plans.append(plan)

    def essayer(numero):
        source, bytecode = (Path(dossier, "essai-%d.%s" % (numero, fin)) for fin in ("nova", "nvc"))
        observes = []
        for action, contenu, attendu, produit in plans[numero]:
            if action == "compile":
                source.write_bytes(contenu)
                obtenu = nova0.lancer(binaire, action, source, bytecode)
                memes_octets = (bytecode.read_bytes() if bytecode.exists() else None) == produit
            else:
                bytecode.write_bytes(contenu)
                options = ("--budget", budget) if action == "exec" else ()
                obtenu, memes_octets = nova0.lancer(binaire, action, *options, bytecode), True
            retour = {"o": 0, "B": 5}.get(attendu[0][0], 1)
            retour = 4 if attendu[0][:2] in ("N5", "B3") else retour
            observes.append((action, contenu, attendu + (retour,), obtenu, memes_octets))
        return observes

    ecarts, comptes = 0, {}
    with tempfile.TemporaryDirectory() as dossier, ThreadPoolExecutor(4) as ensemble:
        for numero, observes in enumerate(ensemble.map(essayer, range(essais))):
            for action, contenu, attendu, obtenu, memes_octets in observes:
                comptes[attendu[0]] = comptes.get(attendu[0], 0) + 1
                if obtenu != attendu or not memes_octets:
                    ecarts += 1
                    if ecarts <= 5:
                        print("ÉCART essai %d, graine %d, nova %s" % (numero, graine, action))
                        print("  donné   %s" % (contenu if action == "compile" else contenu.hex()))
                        print("  témoin  %r\n  moteur  %r, mêmes octets : %s" % (attendu, obtenu, memes_octets))
    print("Comparaison : %d programmes, graine %d, budget %d, %d écart(s)." % (essais, graine, budget, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant du format NVC-4.")
    options.add_argument("--ecrire-corpus", action="store_true", help="recrée les tables du corpus")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--essais", type=int, default=500)
    options.add_argument("--graine", type=int, default=1)
    options.add_argument("--budget", type=int, default=2000)
    choix = options.parse_args()
    if choix.ecrire_corpus:
        nvc2.ecrire_tables(CORPUS, tables())
    ecarts = verifier()
    if choix.comparer:
        ecarts += comparer(choix.comparer, choix.essais, choix.graine, choix.budget)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
