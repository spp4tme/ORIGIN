"""Témoin NVC-2 : seconde implémentation du format .nvc avec sauts, écrite depuis docs/NVC-2.md.

Elle vérifie l'exemple du contrat et le corpus sans le moteur Rust. Les fichiers de
version 1 sont confiés à l'ancien témoin, temoin_nvc.py. Le témoin NVC-3 la prolonge et se
compare à la commande « nova ». Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nvc2.py
"""
import argparse
import random
import re
import struct
import sys
import zlib

import temoin_nova0 as nova0
import temoin_nova1 as nova1
import temoin_nvc as nvc1
from temoin_nvc import ADD, CODE_MAX, HALT, LOAD, MUL, PRINT, PUSH, RACINE, SIGNATURE, STORE, SUB, Refus, resceller

CORPUS = RACINE / "corpus" / "nvc-2"
DIV, REM, NEG, EQ, NE, LT, LE, GT, GE, NOT = 0x23, 0x24, 0x25, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E
PRINTB, JUMP, JUMPZ, AND, OR = 0x31, 0x40, 0x41, 0x42, 0x43
NOMS = {HALT: "HALT", PUSH: "PUSH", LOAD: "LOAD", STORE: "STORE", ADD: "ADD", SUB: "SUB", MUL: "MUL",
        DIV: "DIV", REM: "REM", NEG: "NEG", EQ: "EQ", NE: "NE", LT: "LT", LE: "LE", GT: "GT", GE: "GE",
        NOT: "NOT", PRINT: "PRINT", PRINTB: "PRINTB", JUMP: "JUMP", JUMPZ: "JUMPZ", AND: "AND", OR: "OR"}
OPERATEURS = {"+": ADD, "-": SUB, "*": MUL, "/": DIV, "%": REM,
              "==": EQ, "!=": NE, "<": LT, "<=": LE, ">": GT, ">=": GE}
SAUTS = (JUMP, JUMPZ, AND, OR)
SITUEES = (ADD, SUB, MUL, DIV, REM, NEG)  # celles qui peuvent échouer
POSITIONS_MAX, PILE_MAX, VARIABLES_MAX = 43690, 256, 1024


def format_operande(nom):
    return "q" if nom == PUSH else "H" if nom in (LOAD, STORE, *SAUTS) else ""


def effet(nom):
    """(valeurs dépilées, valeurs empilées), sans suivre le saut."""
    if nom in (PUSH, LOAD):
        return 0, 1
    if nom in OPERATEURS.values():
        return 2, 1
    if nom in (NEG, NOT):
        return 1, 1
    return (0, 0) if nom in (HALT, JUMP) else (1, 0)


def ins(nom, operande=None):
    """Écrit une instruction, par exemple ins(JUMP, 0)."""
    return struct.pack("<B" + format_operande(nom), nom, *([] if operande is None else [operande]))


def assembler(code, positions=(), arrivees=()):
    corps = SIGNATURE + struct.pack("<HHII", 2, len(arrivees), len(code), len(positions)) + code
    corps += b"".join(struct.pack("<III", *p) for p in positions) + b"".join(struct.pack("<IH", *a) for a in arrivees)
    return corps + struct.pack("<I", zlib.crc32(corps))


class Traduction:
    """Traduit un programme déjà contrôlé par le témoin NOVA-1."""

    def __init__(self, texte):
        self.texte, self.code, self.positions = texte, bytearray(), []
        self.sauts = []  # (place de l'opérande, étiquette)
        self.etiquettes = []  # (place, hauteur) une fois l'étiquette posée
        self.variables, self.boucles = {}, []  # nom -> (numéro, type) ; (début, fin) de chaque boucle ouverte
        self.declarations = 0

    def etiquette(self):
        self.etiquettes.append(None)
        return len(self.etiquettes) - 1

    def poser(self, etiquette, hauteur=0):
        self.etiquettes[etiquette] = (len(self.code), hauteur)

    def sauter(self, nom, etiquette):
        self.sauts.append((len(self.code) + 1, etiquette))
        self.code += ins(nom, 0)

    def situer(self, nom, debut):
        self.positions.append((len(self.code), *map(int, self.lieu(debut).split(":")[-2:])))
        self.code += ins(nom)

    def lieu(self, debut):
        return nova0.situer(self.texte, debut)

    def bloc(self, instructions):
        locales = [self.instruction(*instruction) for instruction in instructions]
        for nom in filter(None, locales):
            del self.variables[nom]

    def instruction(self, genre, debut, *reste):
        """Renvoie le nom déclaré par l'instruction, s'il y en a un."""
        if genre == "let":
            type_ = self.calculer(reste[1])
            self.variables[reste[0]] = (self.declarations, type_)
            self.declarations += 1
        elif genre in ("affecter", "print"):
            type_ = self.calculer(reste[-1])
        if genre in ("let", "affecter"):
            self.code += ins(STORE, self.variables[reste[0]][0])
            return reste[0] if genre == "let" else None
        if genre == "print":
            self.afficher(type_)
        elif genre == "if":
            self.choix(*reste)
        elif genre == "while":
            depart, fin = self.etiquette(), self.etiquette()
            self.poser(depart)
            self.calculer(reste[0])
            self.sauter(JUMPZ, fin)
            self.boucles.append({"continue": depart, "break": fin})
            self.bloc(reste[1])
            self.boucles.pop()
            self.sauter(JUMP, depart)
            self.poser(fin)
        else:
            self.sauter(JUMP, self.boucles[-1][genre])
        return None

    def afficher(self, type_):
        self.code += ins(PRINT if type_ == nova1.ENTIER else PRINTB)

    def choix(self, branches, sinon):
        fin = self.etiquette()
        for numero, (_, condition, corps) in enumerate(branches):
            suite = self.etiquette()
            self.calculer(condition)
            self.sauter(JUMPZ, suite)
            self.bloc(corps)
            if numero + 1 < len(branches) or sinon is not None:
                self.sauter(JUMP, fin)
            self.poser(suite)
        self.bloc(sinon or [])
        self.poser(fin)

    def calculer(self, calcul, hauteur=0):
        """Traduit un calcul postfixé et renvoie son type. `hauteur` compte les valeurs en attente."""
        type_ = None
        for genre, valeur, debut, *droite in calcul:
            if genre in ("tableau", "case", "mesure") or isinstance(valeur, str) and genre == "valeur":  # NVC-4
                type_, hauteur = self.composer(genre, valeur, debut, droite, type_, hauteur)
            elif genre == "valeur":
                type_ = nova1.BOOLEEN if isinstance(valeur, bool) else nova1.ENTIER
                self.code += ins(PUSH, int(valeur))
                hauteur += 1
            elif genre == "nom":
                numero, type_ = self.variables[valeur]
                self.code += ins(LOAD, numero)
                hauteur += 1
            elif genre == "appel":  # NVC-3
                type_ = self.appeler(valeur, *droite, hauteur)
                hauteur += 1
            elif genre == "logique":
                fin = self.etiquette()
                self.sauter(AND if valeur == "&&" else OR, fin)
                type_ = self.calculer(droite[0], hauteur - 1)
                self.poser(fin, hauteur)
            elif genre == "signe":
                type_ = nova1.ENTIER if valeur == "-" else nova1.BOOLEEN
                self.situer(NEG, debut) if valeur == "-" else self.code.extend(ins(NOT))
            else:
                type_ = nova1.ENTIER if valeur in "+-*/%" else nova1.BOOLEEN
                nom = OPERATEURS[valeur]
                self.situer(nom, debut) if nom in SITUEES else self.code.extend(ins(nom))
                hauteur -= 1
        return type_

    def fichier(self):
        self.code += ins(HALT)
        arrivees = self.relier()
        return assembler(bytes(self.code), self.positions, arrivees)

    def relier(self):
        """Numérote les arrivées, complète les sauts et renvoie la table des arrivées."""
        arrivees = sorted({self.etiquettes[etiquette] for _, etiquette in self.sauts})
        numeros = {arrivee: numero for numero, arrivee in enumerate(arrivees)}
        for place, etiquette in self.sauts:
            struct.pack_into("<H", self.code, place, numeros[self.etiquettes[etiquette]])
        return arrivees


def compiler(source):
    """Traduit un source valide. Lève nova0.Erreur s'il est refusé."""
    texte = nova0.sans_bom(source.decode("utf-8"))
    instructions = nova1.Analyse(nova1.decouper(texte)).suite("fin")
    nova1.Controle().bloc(instructions)
    traduction = Traduction(texte)
    traduction.bloc(instructions)
    return traduction.fichier()


def version_1(octets):
    return len(octets) >= 16 and octets[:6] == SIGNATURE + b"\1\0"


def controler(octets):
    """Pour la version 2 : liste (place, instruction, opérande, position), puis table des arrivées."""
    if not SIGNATURE.startswith(octets[:4]):
        raise Refus("B101", 0)
    if len(octets) < 16:
        raise Refus("B104", len(octets))
    version, nombre_arrivees, taille, nombre_positions = struct.unpack_from("<HHII", octets, 4)
    table = 16 + taille + 12 * nombre_positions
    fin = table + 6 * nombre_arrivees
    for faux, code, octet in ((version != 2, "B102", 4), (taille > CODE_MAX, "B106", 8),
                              (nombre_positions > POSITIONS_MAX, "B106", 12),
                              (len(octets) < fin + 4, "B104", len(octets)),
                              (len(octets) > fin + 4, "B105", fin + 4)):
        if faux:
            raise Refus(code, octet)
    if struct.unpack_from("<I", octets, fin)[0] != zlib.crc32(octets[:fin]):
        raise Refus("B107", fin)
    positions = [struct.unpack_from("<III", octets, 16 + taille + 12 * i) for i in range(nombre_positions)]
    arrivees = [struct.unpack_from("<IH", octets, table + 6 * i) for i in range(nombre_arrivees)]
    programme, i, pile, variables, situees, passees = [], 0, 0, 0, 0, 0
    while True:
        if i == taille:
            raise Refus("B206", 16 + i)
        if passees < nombre_arrivees and arrivees[passees][0] <= i:
            if arrivees[passees] != (i, pile):
                raise Refus("B209", table + 6 * passees)
            passees += 1
        nom = octets[16 + i]
        if nom not in NOMS:
            raise Refus("B201", 16 + i)
        suite = i + 1 + struct.calcsize("<" + format_operande(nom))
        if suite > taille:
            raise Refus("B202", 16 + i)
        operande = (struct.unpack_from("<" + format_operande(nom), octets, 17 + i) or (None,))[0]
        if nom == HALT:
            if pile or suite != taille:
                raise Refus("B206", 16 + i)
            if situees != nombre_positions:
                raise Refus("B207", 16 + taille + 12 * situees)
            if passees != nombre_arrivees:
                raise Refus("B209", table + 6 * passees)
            return programme + [(i, nom, None, None)], arrivees
        depile, empile = effet(nom)
        if pile < depile:
            raise Refus("B203", 16 + i)
        if nom == STORE and operande == variables < VARIABLES_MAX:
            variables += 1
        elif nom in (LOAD, STORE) and operande >= variables:
            raise Refus("B205", 16 + i)
        avant, pile = pile, pile - depile + empile
        if pile > PILE_MAX:
            raise Refus("B204", 16 + i)
        if nom in SAUTS and (operande >= nombre_arrivees
                             or arrivees[operande][1] != (avant if nom in (AND, OR) else pile)):
            raise Refus("B208", 16 + i)
        position = None
        if nom in SITUEES:
            if situees == nombre_positions:
                raise Refus("B207", 16 + i)
            place, *position = positions[situees]
            if place != i or 0 in position:
                raise Refus("B207", 16 + taille + 12 * situees)
            situees += 1
        programme.append((i, nom, operande, position))
        i = suite


def calculer(nom, a, b):
    """Résultat exact d'une opération à deux opérandes, ou None pour une division par zéro."""
    if nom in (DIV, REM):
        if b == 0:
            return None
        quotient = abs(a) // abs(b) * (1 if (a < 0) == (b < 0) else -1)
        return quotient if nom == DIV else a - b * quotient
    return {ADD: a + b, SUB: a - b, MUL: a * b, EQ: a == b, NE: a != b, LT: a < b, LE: a <= b,
            GT: a > b, GE: a >= b}[nom] + 0


def executer(octets, budget=nova1.BUDGET, instants=None):
    """Renvoie (résultat, position ou octet, sortie, étapes). `instants` reçoit l'étape de chaque affichage."""
    if version_1(octets):
        return nvc1.executer(octets, budget)
    try:
        programme, arrivees = controler(octets)
    except Refus as refus:
        return refus.code, "+%d" % refus.octet, "", 0
    return derouler(programme, arrivees, budget, instants)


def derouler(programme, arrivees, budget, instants=None, ajoutee=None):
    """`ajoutee` exécute les instructions d'une version suivante et renvoie la place où continuer."""
    index = {place: i for i, (place, *_) in enumerate(programme)}
    cibles = [index[place] for place, _ in arrivees]
    pile, variables, sortie, i, etapes = [], [0] * VARIABLES_MAX, [], 0, 0
    while True:
        place, nom, operande, position = programme[i]
        if nom == HALT:
            return "ok", "-", "".join(sortie), etapes
        if etapes == budget:
            return "B301", "+%d" % (16 + place), "".join(sortie), etapes
        etapes, i = etapes + 1, i + 1
        if nom == PUSH:
            pile.append(operande)
        elif nom == LOAD:
            pile.append(variables[operande])
        elif nom == STORE:
            variables[operande] = pile.pop()
        elif nom in (PRINT, PRINTB):
            valeur = pile.pop()
            sortie.append("%d\n" % valeur if nom == PRINT else "true\n" if valeur else "false\n")
            if instants is not None:
                instants.append(etapes)
        elif nom == NOT:
            pile.append(int(pile.pop() == 0))
        elif nom == JUMP:
            i = cibles[operande]
        elif nom == JUMPZ:
            i = i if pile.pop() else cibles[operande]
        elif nom in (AND, OR):
            if (pile[-1] != 0) == (nom == OR):
                i = cibles[operande]
            else:
                pile.pop()
        elif nom not in NOMS:
            i = index[ajoutee(nom, operande, place, pile, variables)]
        else:
            droite = pile.pop()
            resultat = -droite if nom == NEG else calculer(nom, pile.pop(), droite)
            if resultat is None or not nova0.MINIMUM <= resultat <= nova0.MAXIMUM:
                return "N502" if resultat is None else "N501", "%d:%d" % tuple(position), "".join(sortie), etapes
            pile.append(resultat)


def montrer(octets):
    """Texte de « nova dump » pour un fichier accepté."""
    if version_1(octets):
        return nvc1.montrer(octets)
    return "".join(ligne + "\n" for ligne in lignes(*controler(octets), NOMS))


def lignes(programme, arrivees, noms):
    for place, nom, operande, position in programme:
        ligne = "+%d\t%s" % (16 + place, noms[nom])
        if nom in SAUTS:
            ligne += " +%d" % (16 + arrivees[operande][0])
        elif operande is not None:
            ligne += " %d" % operande
        yield ligne + ("\t%d:%d" % tuple(position) if position else "")


def cas_invalides():
    """(nom, octets, résultat, octet, intention). Attentes écrites à la main."""
    compte = compiler((RACINE / "examples" / "compte-a-rebours.nova").read_bytes())
    un, fin = ins(PUSH, 1), ins(HALT)
    affiche = un + ins(PRINT)

    def change(octet, valeur):
        return compte[:octet] + bytes([valeur]) + compte[octet + 1:]

    def entete(arrivees, code, positions):
        return SIGNATURE + struct.pack("<HHII", 2, arrivees, code, positions)

    return [
        ("en-tete-coupe", compte[:15], "B104", 15, "Il manque un octet à l'en-tête"),
        ("version-0", change(4, 0), "B102", 4, "Version avant la première"),
        ("version-3", change(4, 3), "B102", 4, "Version future"),
        ("version-258", change(5, 1), "B102", 4, "Octet de poids fort de la version"),
        ("version-1-avec-arrivees", resceller(change(4, 1)), "B103", 6, "En version 1, ce champ est réservé"),
        ("oppose-en-version-1", nvc1.assembler(un + ins(NEG) + ins(PRINT) + fin), "B201", 25,
         "NEG n'existe pas en version 1"),
        ("double-ecriture-en-version-1", nvc1.assembler((un + ins(STORE, 0)) * 2 + fin), "B205", 37,
         "En version 1, une variable ne change pas"),
        ("code-trop-grand", entete(0, CODE_MAX + 1, 0), "B106", 8, "Un octet de trop pour C"),
        ("positions-trop-nombreuses", entete(0, 1, POSITIONS_MAX + 1), "B106", 12, "Une position de trop pour P"),
        ("arrivees-sans-borne", entete(65535, 1, 0), "B104", 16, "A peut tout valoir, il manque la suite"),
        ("tronque-dans-les-arrivees", compte[:90], "B104", 90, "Coupé entre deux arrivées"),
        ("tronque-d-un-octet", compte[:95], "B104", 95, "Il manque le dernier octet"),
        ("octet-en-trop", compte + b"\0", "B105", 96, "Un octet après la somme"),
        ("arrivee-oubliee", resceller(change(6, 1)), "B105", 90, "A annonce une arrivée de moins"),
        ("somme-fausse", change(95, compte[95] ^ 1), "B107", 92, "Un bit de la somme changé"),
        ("arrivee-abimee", change(80, 13), "B107", 92, "Une arrivée changée sans recalculer la somme"),
        ("code-vide", assembler(b""), "B206", 16, "Pas de HALT"),
        ("halt-absent", assembler(ins(JUMP, 0), arrivees=[(0, 0)]), "B206", 19, "Une boucle sans fin ne dispense pas de HALT"),
        ("halt-au-milieu", assembler(fin + affiche + fin), "B206", 16, "Du code après HALT"),
        ("pile-non-vide", assembler(un + fin), "B206", 25, "Une valeur oubliée sur la pile"),
        ("instruction-inconnue", assembler(affiche + b"\x26" + fin), "B201", 26, "Premier code libre après NEG"),
        ("instruction-apres-or", assembler(affiche + b"\x44" + fin), "B201", 26, "Premier code libre après OR"),
        ("saut-incomplet", assembler(ins(JUMP, 0)[:2], arrivees=[(0, 0)]), "B202", 16, "JUMP coupé"),
        ("oppose-pile-vide", assembler(ins(NEG) + fin), "B203", 16, "Rien à changer de signe"),
        ("non-pile-vide", assembler(ins(NOT) + fin), "B203", 16, "Rien à inverser"),
        ("comparaison-une-valeur", assembler(un + ins(LT) + fin), "B203", 25, "Un seul opérande"),
        ("division-une-valeur", assembler(un + ins(DIV) + fin), "B203", 25, "La pile passe avant la position"),
        ("condition-absente", assembler(ins(JUMPZ, 0) + fin, arrivees=[(3, 0)]), "B203", 16, "JUMPZ sans condition"),
        ("et-pile-vide", assembler(ins(AND, 0) + fin, arrivees=[(3, 0)]), "B203", 16, "AND sans partie gauche"),
        ("printb-pile-vide", assembler(ins(PRINTB) + fin), "B203", 16, "Rien à afficher"),
        ("lecture-avant-ecriture", assembler(ins(LOAD, 0) + ins(PRINT) + fin), "B205", 16,
         "Aucun STORE rencontré"),
        ("lecture-trop-loin", assembler(un + ins(STORE, 0) + ins(LOAD, 1) + ins(PRINT) + fin), "B205", 28,
         "La variable 1 n'existe pas"),
        ("ecriture-hors-ordre", assembler(un + ins(STORE, 1) + fin), "B205", 25, "La variable 0 n'existe pas"),
        ("saut-sans-table", assembler(ins(JUMP, 0) + fin), "B208", 16, "Aucune arrivée dans le fichier"),
        ("saut-numero-suivant", assembler(ins(JUMP, 1) + fin, arrivees=[(3, 0)]), "B208", 16,
         "Une seule arrivée, elle porte le numéro 0"),
        ("saut-valeur-en-attente", assembler(un + ins(JUMP, 0) + ins(PRINT) + fin, arrivees=[(13, 0)]), "B208", 25,
         "Une valeur de trop en sautant"),
        ("condition-comptee", assembler(un + ins(JUMPZ, 0) + fin, arrivees=[(12, 1)]), "B208", 25,
         "La condition n'est plus sur la pile à l'arrivée"),
        ("et-sans-sa-valeur", assembler(un + ins(AND, 0) + un + ins(PRINT) + fin, arrivees=[(21, 0)]), "B208", 25,
         "AND garde le sommet quand il saute"),
        ("ou-sans-sa-valeur", assembler(un + ins(OR, 0) + un + ins(PRINT) + fin, arrivees=[(21, 0)]), "B208", 25,
         "OR garde le sommet quand il saute"),
        ("boucle-qui-empile", assembler(un + ins(JUMP, 0) + fin, arrivees=[(0, 0)]), "B208", 25,
         "Chaque tour laisserait une valeur de plus"),
        ("arrivee-au-milieu", assembler(affiche + ins(JUMP, 0) + fin, arrivees=[(4, 0)]), "B209", 30,
         "L'arrivée tombe dans l'entier de PUSH"),
        ("arrivee-hauteur-fausse", assembler(affiche + ins(JUMP, 0) + fin, arrivees=[(10, 1)]), "B209", 30,
         "L'annonce est contrôlée avant le saut"),
        ("arrivee-double", assembler(ins(JUMP, 0) + fin, arrivees=[(0, 0), (0, 0)]), "B209", 26,
         "Deux fois la même place"),
        ("arrivees-en-desordre", assembler(affiche + ins(JUMP, 1) + fin, arrivees=[(13, 0), (0, 0)]), "B209", 36,
         "La seconde entrée précède la première"),
        ("arrivee-apres-la-fin", assembler(affiche + fin, arrivees=[(11, 0)]), "B209", 27, "Juste après HALT"),
        ("arrivee-avant-l-instruction", assembler(b"\x26" + fin, arrivees=[(0, 1)]), "B209", 18,
         "L'arrivée passe avant le code inconnu"),
        ("chemins-de-hauteurs-differentes", assembler(un + ins(JUMPZ, 0) + un + fin, arrivees=[(21, 0)]), "B209", 38,
         "Un chemin laisse une valeur, l'autre non"),
        ("hauteur-apres-un-saut", assembler(ins(JUMP, 0) + un + fin, arrivees=[(12, 0)]), "B209", 29,
         "Le code jamais atteint suit les mêmes règles"),
        ("oppose-sans-position", assembler(un + ins(NEG) + ins(PRINT) + fin), "B207", 25, "NEG peut échouer"),
        ("comparaison-avec-position", assembler(un * 2 + ins(EQ) + ins(PRINTB) + fin, [(18, 1, 1)]), "B207", 37,
         "EQ ne peut pas échouer"),
        ("division-position-decalee", assembler(un * 2 + ins(DIV) + ins(PRINT) + fin, [(17, 1, 1)]), "B207", 37,
         "Désigne l'octet précédent"),
        ("position-avant-arrivee", assembler(fin, [(0, 1, 1)], [(5, 0)]), "B207", 17,
         "Les deux sont en trop, la position passe d'abord"),
    ]


def cas_fabriques():
    """Fichiers acceptés que le compilateur n'écrirait pas, exécutés en 1 000 étapes au plus.

    (nom, octets, résultat, position, sortie, étapes, intention). Attentes écrites à la main.
    """
    fin, minimum = ins(HALT), ins(PUSH, nova0.MINIMUM)

    def pousser(*valeurs):
        return b"".join(ins(PUSH, valeur) for valeur in valeurs)

    def court_circuit(nom, gauche):
        code = pousser(gauche) + ins(nom, 0) + pousser(9) + ins(PRINT) + fin
        return assembler(code, arrivees=[(21, 1)])

    return [
        ("halt-seul", assembler(fin), "ok", "-", "", 0, "Le plus petit fichier"),
        ("nombres-pris-pour-vrais", assembler(b"".join(pousser(v) + ins(PRINTB) for v in (5, -1, 0)) + fin),
         "ok", "-", "true\ntrue\nfalse\n", 6, "Seul 0 est faux"),
        ("non-d-un-nombre", assembler(b"".join(pousser(v) + ins(NOT) + ins(PRINT) for v in (7, 0)) + fin),
         "ok", "-", "0\n1\n", 6, "NOT rend toujours 0 ou 1"),
        ("comparaison-comme-nombre", assembler(pousser(2, 3) + ins(LT) + ins(PRINT) + fin), "ok", "-", "1\n", 4,
         "Une comparaison vraie vaut 1"),
        ("et-garde-zero", court_circuit(AND, 0), "ok", "-", "0\n", 3, "La partie droite n'est pas lue"),
        ("et-retire-un-nombre", court_circuit(AND, 2), "ok", "-", "9\n", 4, "2 est vrai"),
        ("ou-garde-un-nombre", court_circuit(OR, 2), "ok", "-", "2\n", 3, "2 reste 2"),
        ("ou-retire-zero", court_circuit(OR, 0), "ok", "-", "9\n", 4, "0 est faux"),
        ("condition-negative", assembler(pousser(-1) + ins(JUMPZ, 0) + pousser(1) + ins(PRINT) + fin,
                                         arrivees=[(22, 0)]), "ok", "-", "1\n", 4, "-1 est vrai"),
        ("variable-jamais-ecrite", assembler(ins(JUMP, 0) + pousser(1) + ins(STORE, 0) + ins(LOAD, 0) + ins(PRINT)
                                             + fin, arrivees=[(15, 0)]), "ok", "-", "0\n", 3,
         "Le saut évite l'écriture"),
        ("variable-reecrite", assembler((pousser(1) + ins(STORE, 0) + pousser(2) + ins(STORE, 0) + ins(LOAD, 0)
                                         + ins(PRINT) + fin)), "ok", "-", "2\n", 6, "Refusé en version 1"),
        ("saut-avec-valeur-en-attente", assembler(pousser(7, 0) + ins(JUMPZ, 0) + ins(NEG) + ins(PRINT) + fin,
                                                  [(21, 1, 1)], [(22, 1)]), "ok", "-", "7\n", 4,
         "7 attend pendant le saut"),
        ("arrivees-jamais-visees", assembler(pousser(1) + ins(PRINT) + fin, arrivees=[(0, 0), (10, 0)]), "ok", "-",
         "1\n", 2, "Inutiles mais exactes"),
        ("sauts-dans-les-deux-sens", assembler(ins(JUMP, 1) + pousser(1) + ins(PRINT) + ins(JUMP, 2) + ins(JUMP, 0)
                                               + fin, arrivees=[(3, 0), (16, 0), (19, 0)]), "ok", "-", "1\n", 5,
         "Vers l'avant, l'arrière, puis l'avant"),
        ("boucle-sans-fin", assembler(ins(JUMP, 0) + fin, arrivees=[(0, 0)]), "B301", "+16", "", 1000,
         "Seul le budget l'arrête"),
        ("oppose-du-minimum", assembler(minimum + ins(NEG) + ins(PRINT) + fin, [(9, 3, 5)]), "N501", "3:5", "", 2,
         "Position donnée par la table"),
        ("quotient-du-minimum", assembler(minimum + pousser(-1) + ins(DIV) + ins(PRINT) + fin, [(18, 2, 4)]), "N501",
         "2:4", "", 3, "Le seul quotient qui déborde"),
        ("reste-du-minimum", assembler(minimum + pousser(-1) + ins(REM) + ins(PRINT) + fin, [(18, 2, 4)]), "ok", "-",
         "0\n", 4, "Le processeur, lui, échouerait"),
        ("reste-par-zero", assembler(pousser(1, 0) + ins(REM) + ins(PRINT) + fin, [(18, 2, 7)]), "N502", "2:7", "", 3,
         "Pas de reste sans quotient"),
    ]


def programmes_valides():
    """Programmes des deux corpus acceptés par NOVA-1 : (cas, source, attente)."""
    nouveaux = nova1.lire_attendus(nova1.CORPUS)
    anciens = {"nova-0/" + cas: attendu for cas, attendu in nova1.lire_attendus(nova0.CORPUS).items()}
    for cas, attendu in {**anciens, **nouveaux}.items():
        if attendu[0] == "ok" or attendu[0].startswith("N5"):
            dossier = nova1.CORPUS.parent if "/" in cas else nova1.CORPUS
            yield cas, (dossier / (cas + ".nova")).read_bytes(), attendu


def ecrire_sortie(texte):
    return texte.replace("\n", "\\n") or "-"


def hexadecimal(octets):
    return octets.hex().upper() or "-"


def tables():
    """Contenu attendu des trois tables du corpus."""
    valides = ["cas\tetapes\tempreinte\toctets"]
    for cas, source, _ in programmes_valides():
        octets = compiler(source)
        valides.append("\t".join((cas, str(executer(octets)[3]), octets[-4:][::-1].hex().upper(), hexadecimal(octets))))
    invalides = ["cas\tresultat\toctet\toctets\tintention"]
    for cas, octets, resultat, octet, intention in cas_invalides():
        invalides.append("\t".join((cas, resultat, str(octet), hexadecimal(octets), intention)))
    fabriques = ["cas\tresultat\tposition\tsortie\tetapes\toctets\tintention"]
    for cas, octets, resultat, position, sortie, etapes, intention in cas_fabriques():
        fabriques.append("\t".join((cas, resultat, position, ecrire_sortie(sortie), str(etapes), hexadecimal(octets),
                                    intention)))
    return {"valides.tsv": valides, "invalides.tsv": invalides, "fabriques.tsv": fabriques}


def ecrire_tables(dossier, tables):
    dossier.mkdir(parents=True, exist_ok=True)
    for nom, lignes in tables.items():
        with open(dossier / nom, "w", encoding="utf-8", newline="\n") as table:
            table.write("\n".join(lignes) + "\n")


def memes_etapes(source, budget=nova1.BUDGET):
    """Vrai si le bytecode et l'arbre donnent le même résultat et s'arrêtent à la même étape."""
    code, position, sortie, etapes = executer(compiler(source), budget)
    if code == "B301":
        return nova1.evaluer(source, budget)[::2] == (code, sortie)
    if nova1.evaluer(source, etapes) != (code, position, sortie):
        return False
    return etapes == 0 or nova1.evaluer(source, etapes - 1)[::2] == executer(compiler(source), etapes - 1)[0:3:2]


def verifier():
    ecarts = []

    def exiger(vrai, message):
        if not vrai:
            ecarts.append(message)

    contrat = (RACINE / "docs" / "NVC-2.md").read_text(encoding="utf-8")
    exemple = re.search(r"avant la somme de contrôle :\s+```text\n(.*?)```", contrat, re.S).group(1)
    compte = compiler((RACINE / "examples" / "compte-a-rebours.nova").read_bytes())
    exiger(compte[:-4] == bytes.fromhex(exemple), "exemple du contrat")
    exiger(len(compte) == 96 and executer(compte) == ("ok", "-", "3\n2\n1\n", 39), "exécution de l'exemple")
    vue = re.search(r"```text\n(\+16\t.*?)```", contrat, re.S)
    exiger(vue and montrer(compte) == vue.group(1), "vue de l'exemple par nova dump")

    # Bornes. Le pire programme pour chacune doit rester accepté.
    pire = b"print(1<1+1*(" + b"1+1*(" * 63 + b"1+1*1" + b")" * 64 + b");"
    hauteur = sommet = 0
    for _, nom, _, _ in controler(compiler(pire))[0]:
        depile, empile = effet(nom)
        hauteur += empile - depile
        sommet = max(sommet, hauteur)
    exiger(sommet == 132, "hauteur de pile du pire programme : %d" % sommet)
    for nom, motif, champ, borne in (("code", b"1+", 8, CODE_MAX), ("positions", b"1--", 12, POSITIONS_MAX)):
        source = b"print(" + motif * ((65536 - 9) // len(motif)) + b"1);"
        taille = struct.unpack_from("<I", compiler(source), champ)[0]
        exiger(len(source) <= 65536 and borne * 0.99 < taille <= borne, "borne %s : %d" % (nom, taille))
    logique = compiler(b"print(true" + b"&&1<1" * 13000 + b");")
    exiger(executer(logique)[:3] == ("ok", "-", "false\n"), "13 000 arrivées")
    un, fin = ins(PUSH, 1), ins(HALT)
    ecritures = [un + ins(STORE, n) for n in range(1025)]
    for nom, code, attendu in (
            ("pile de 256", un * 256 + ins(PRINT) * 256, ("ok", "-")),
            ("pile de 257", un * 257 + ins(PRINT) * 257, ("B204", "+%d" % (16 + 256 * 9))),
            ("1024 variables", b"".join(ecritures[:1024]), ("ok", "-")),
            ("1025 variables", b"".join(ecritures), ("B205", "+%d" % (16 + 1024 * 12 + 9)))):
        exiger(executer(assembler(code + fin))[:2] == attendu, nom)

    # Corpus, puis accord avec l'arbre, étape par étape.
    voulues = tables()
    for nom, lignes in voulues.items():
        presentes = (CORPUS / nom).read_text(encoding="utf-8").splitlines()
        exiger(presentes == lignes, "table %s différente de ce que le contrat impose" % nom)
    for cas, source, attendu in programmes_valides():
        exiger(executer(compiler(source))[:3] == attendu and memes_etapes(source), "exécution de " + cas)
    for cas, octets, resultat, octet, _ in cas_invalides():
        obtenu = executer(octets)
        exiger(obtenu == (resultat, "+%d" % octet, "", 0), "%s : %r" % (cas, obtenu))
    for cas, octets, *attendu, _ in cas_fabriques():
        obtenu = list(executer(octets, 1000))
        exiger(obtenu == attendu, "%s : %r" % (cas, obtenu))
    alea, accord = random.Random(1), 0
    for _ in range(1500):
        source = nova1.programme_au_hasard(alea)
        if nova1.evaluer(source, 1000)[0][:2] in ("ok", "N5", "B3"):
            accord += 1
            exiger(memes_etapes(source, 1000), "l'arbre et le bytecode diffèrent : %r" % source)

    # Version 1 : les anciens fichiers gardent leur sort, les anciens programmes gardent leur code.
    for ligne in (nvc1.CORPUS / "valides.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, _, _, octets = ligne.split("\t")
        ancien = bytes.fromhex(octets)
        neuf = resceller(ancien[:4] + b"\2\0" + ancien[6:])
        exiger(compiler((nova0.CORPUS / (cas + ".nova")).read_bytes()) == neuf, cas + " : autre code qu'en version 1")
        exiger(executer(neuf) == executer(ancien), cas + " : autre résultat qu'en version 1")
    for cas, octets, resultat, octet, _ in nvc1.cas_invalides():
        attendu = ("B107", "+55") if cas == "version-2" else (resultat, "+%d" % octet)
        exiger(executer(octets)[:2] == attendu, "version 1, " + cas)

    for taille in range(len(compte)):
        exiger(executer(compte[:taille])[0][:1] == "B", "préfixe de %d octets accepté" % taille)
    for bit in range(8 * len(compte)):
        abime = bytearray(compte)
        abime[bit // 8] ^= 1 << bit % 8
        exiger(executer(bytes(abime))[0][:1] == "B", "bit %d inversé accepté" % bit)

    for ecart in ecarts[:20]:
        print("ÉCART", ecart)
    print("Format NVC-2 : %d programmes valides, %d fichiers invalides, %d fabriqués, %d programmes au hasard, "
          "%d écart(s)." % (*(len(voulues[nom]) - 1 for nom in ("valides.tsv", "invalides.tsv", "fabriques.tsv")),
                            accord, len(ecarts)))
    return len(ecarts)


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant du format NVC-2.")
    options.add_argument("--ecrire-corpus", action="store_true", help="recrée les tables du corpus")
    if options.parse_args().ecrire_corpus:
        ecrire_tables(CORPUS, tables())
    return 1 if verifier() else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
