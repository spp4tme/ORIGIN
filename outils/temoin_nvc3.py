"""Témoin NVC-3 : les fonctions dans le format .nvc, écrites depuis docs/NVC-3.md seul.

Il prolonge le témoin NVC-2, à qui il confie les fichiers des versions précédentes. Il
vérifie l'exemple du contrat, le corpus et les bornes, puis peut comparer la commande
« nova » à lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nvc3.py
  py -3 outils/temoin_nvc3.py --comparer target/release/nova.exe --essais 500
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

import temoin_nova0 as nova0
import temoin_nova1 as nova1
import temoin_nova2 as nova2
import temoin_nvc2 as nvc2
from temoin_nvc import CODE_MAX, HALT, LOAD, PRINT, PUSH, RACINE, SIGNATURE, STORE, SUB, Refus, resceller
from temoin_nvc2 import (AND, EQ, JUMP, JUMPZ, NEG, OR, PILE_MAX, POSITIONS_MAX, PRINTB, SAUTS, SITUEES, VARIABLES_MAX,
                         effet)

CORPUS = RACINE / "corpus" / "nvc-3"
CALL, RETURN = 0x50, 0x51
NOMS = {**nvc2.NOMS, CALL: "CALL", RETURN: "RETURN"}
FONCTIONS_MAX, EN_COURS_MAX = 2978, 64


def format_operande(nom):
    return "H" if nom == CALL else nvc2.format_operande(nom)


def ins(nom, operande=None):
    return struct.pack("<BH", nom, operande) if nom == CALL else nvc2.ins(nom, operande)


def assembler(code, positions=(), arrivees=(), fonctions=()):
    """Une fonction : (début, première variable, paramètres, chaîne, pile)."""
    corps = SIGNATURE + struct.pack("<HHII", 3, len(arrivees), len(code), len(positions)) + code
    corps += b"".join(struct.pack("<III", *p) for p in positions) + b"".join(struct.pack("<IH", *a) for a in arrivees)
    corps += struct.pack("<H", len(fonctions)) + b"".join(struct.pack("<IHHHH", *f) for f in fonctions)
    return corps + struct.pack("<I", zlib.crc32(corps))


class Traduction(nvc2.Traduction):
    """Le programme, puis chaque fonction, avec des variables numérotées à la suite."""

    def __init__(self, texte, fonctions, chaines, piles):
        super().__init__(texte)
        self.fonctions = sorted(fonctions, key=lambda fonction: -chaines[fonction.nom])
        self.numeros = {fonction.nom: (n, fonction.resultat) for n, fonction in enumerate(self.fonctions)}
        self.chaines, self.piles = chaines, piles

    def instruction(self, genre, debut, *reste):
        if genre != "return":
            return super().instruction(genre, debut, *reste)
        self.calculer(reste[0])
        self.code += ins(RETURN)
        return None

    def appeler(self, nom, arguments, hauteur):
        for rang, (_, argument) in enumerate(arguments):
            self.calculer(argument, hauteur + rang)
        numero, resultat = self.numeros[nom]
        self.code += ins(CALL, numero)
        return resultat

    def fichier_entier(self, instructions):
        self.bloc(instructions)
        self.code += ins(HALT)
        table = []
        for fonction in self.fonctions:
            table.append((len(self.code), self.declarations, len(fonction.parametres), self.chaines[fonction.nom],
                          self.piles[fonction.nom]))
            for nom, _, type_ in fonction.parametres:
                self.variables[nom] = (self.declarations, type_)
                self.declarations += 1
            self.bloc(fonction.corps)
            self.variables.clear()
            self.code += ins(HALT)
        arrivees = self.relier()
        return assembler(bytes(self.code), self.positions, arrivees, table)


def compiler(source):
    """Traduit un source valide. Lève nova0.Erreur s'il est refusé."""
    texte = nova0.sans_bom(source.decode("utf-8"))
    fonctions, instructions = nova2.Analyse(nova1.decouper(texte, nova2.JETON)).programme()
    nova2.Controle(fonctions).programme(instructions)
    chaines, piles = nova2.controler_appels(fonctions, instructions)
    if fonctions:
        return Traduction(texte, fonctions, chaines, piles).fichier_entier(instructions)
    sans_fonction = nvc2.Traduction(texte)
    sans_fonction.bloc(instructions)
    return sans_fonction.fichier()


def exiger(vrai, code, octet):
    if not vrai:
        raise Refus(code, octet)


def lire(octets):
    """Contrôle les tailles et la somme. Renvoie le code, les positions, les arrivées et les fonctions."""
    exiger(SIGNATURE.startswith(octets[:4]), "B101", 0)
    exiger(len(octets) >= 16, "B104", len(octets))
    version, nombre_arrivees, taille, nombre_positions = struct.unpack_from("<HHII", octets, 4)
    exiger(version == 3, "B102", 4)
    exiger(taille <= CODE_MAX, "B106", 8)
    exiger(nombre_positions <= POSITIONS_MAX, "B106", 12)
    apres_code = 16 + taille
    apres_positions = apres_code + 12 * nombre_positions
    apres_arrivees = apres_positions + 6 * nombre_arrivees
    exiger(len(octets) >= apres_arrivees + 2, "B104", len(octets))
    nombre_fonctions = struct.unpack_from("<H", octets, apres_arrivees)[0]
    exiger(nombre_fonctions <= FONCTIONS_MAX, "B106", apres_arrivees)
    fin = apres_arrivees + 2 + 12 * nombre_fonctions
    exiger(len(octets) >= fin + 4, "B104", len(octets))
    exiger(len(octets) == fin + 4, "B105", fin + 4)
    exiger(struct.unpack_from("<I", octets, fin)[0] == zlib.crc32(octets[:fin]), "B107", fin)
    return (octets[16:apres_code], list(struct.iter_unpack("<III", octets[apres_code:apres_positions])),
            list(struct.iter_unpack("<IH", octets[apres_positions:apres_arrivees])),
            list(struct.iter_unpack("<IHHHH", octets[apres_arrivees + 2:fin])))


def controler(octets):
    """Pour la version 3 : liste (place, instruction, opérande, position), arrivées, fonctions."""
    code, positions, arrivees, fonctions = lire(octets)
    table_positions = 16 + len(code)
    table_arrivees = table_positions + 12 * len(positions)
    table_fonctions = table_arrivees + 6 * len(arrivees) + 2
    programme, i, situees, passees = [], 0, 0, 0
    morceau = -1  # le programme, puis le numéro de la fonction
    debut = premiere = variables = pile = sommet = chaine = 0
    while True:
        exiger(i < len(code), "B206", 16 + i)
        if passees < len(arrivees) and arrivees[passees][0] <= i:
            exiger(arrivees[passees] == (i, pile), "B209", table_arrivees + 6 * passees)
            passees += 1
        nom, ici = code[i], 16 + i
        exiger(nom in NOMS, "B201", ici)
        forme = "<" + format_operande(nom)
        suite = i + 1 + struct.calcsize(forme)
        exiger(suite <= len(code), "B202", ici)
        operande = (struct.unpack_from(forme, code, i + 1) or (None,))[0]
        position = None
        if nom == HALT:
            exiger(pile == 0, "B206", ici)
            exiger(morceau < 0 or fonctions[morceau][3:] == (chaine, sommet), "B211", table_fonctions + 12 * morceau)
            morceau += 1
            if morceau == len(fonctions):
                exiger(suite == len(code), "B206", ici)
                exiger(situees == len(positions), "B207", table_positions + 12 * situees)
                exiger(passees == len(arrivees), "B209", table_arrivees + 6 * passees)
                return programme + [(i, nom, None, None)], arrivees, fonctions
            debut, premiere, parametres, _, _ = fonctions[morceau]
            exiger(debut == suite and premiere == variables and variables + parametres <= VARIABLES_MAX, "B211",
                   table_fonctions + 12 * morceau)
            variables += parametres
            sommet, chaine = 0, 1
        elif nom == CALL:
            exiger(morceau < operande < len(fonctions), "B210", ici)
            _, _, parametres, chaine_appelee, pile_appelee = fonctions[operande]
            exiger(pile >= parametres, "B203", ici)
            pile -= parametres
            sommet = max(sommet, pile + pile_appelee, pile + 1)
            chaine = max(chaine, (morceau >= 0) + chaine_appelee)
            exiger(sommet <= PILE_MAX and chaine <= EN_COURS_MAX, "B204", ici)
            pile += 1
        elif nom == RETURN:
            exiger(morceau >= 0, "B210", ici)
            exiger(pile > 0, "B203", ici)
            exiger(pile == 1, "B206", ici)
            pile = 0
        else:
            depile, empile = effet(nom)
            exiger(pile >= depile, "B203", ici)
            if nom == STORE and operande == variables < VARIABLES_MAX:
                variables += 1
            exiger(nom not in (LOAD, STORE) or premiere <= operande < variables, "B205", ici)
            avant, pile = pile, pile - depile + empile
            sommet = max(sommet, pile)
            exiger(pile <= PILE_MAX, "B204", ici)
            if nom in SAUTS:
                fin = fonctions[morceau + 1][0] if morceau + 1 < len(fonctions) else len(code)
                exiger(operande < len(arrivees) and debut <= arrivees[operande][0] < fin
                       and arrivees[operande][1] == (avant if nom in (AND, OR) else pile), "B208", ici)
            if nom in SITUEES:
                exiger(situees < len(positions), "B207", ici)
                place, *position = positions[situees]
                exiger(place == i and 0 not in position, "B207", table_positions + 12 * situees)
                situees += 1
        programme.append((i, nom, operande, position))
        i = suite


def version(octets):
    """1 ou 2 pour les fichiers des versions précédentes, 3 pour tout le reste."""
    trouvee = octets[4] + 256 * octets[5] if len(octets) >= 16 and octets[:4] == SIGNATURE else 3
    return trouvee if trouvee in (1, 2) else 3


def executer(octets, budget=nova1.BUDGET, instants=None):
    """Renvoie (résultat, position ou octet, sortie, étapes). `instants` reçoit l'étape de chaque affichage."""
    if version(octets) < 3:
        return nvc2.executer(octets, budget, instants)
    try:
        programme, arrivees, fonctions = controler(octets)
    except Refus as refus:
        return refus.code, "+%d" % refus.octet, "", 0
    retours = []

    def ajoutee(nom, operande, place, pile, variables):
        if nom == RETURN:
            return retours.pop()
        debut, premiere, parametres, _, _ = fonctions[operande]
        for rang in range(parametres):
            variables[premiere + rang] = pile[len(pile) - parametres + rang]
        del pile[len(pile) - parametres:]
        retours.append(place + 3)
        return debut

    return nvc2.derouler(programme, arrivees, budget, instants, ajoutee)


def montrer(octets):
    """Texte de « nova dump » pour un fichier accepté."""
    if version(octets) < 3:
        return nvc2.montrer(octets)
    programme, arrivees, fonctions = controler(octets)
    titres = {debut: "fonction %d, paramètres : %d\n" % (numero, parametres)
              for numero, (debut, _, parametres, _, _) in enumerate(fonctions)}
    lignes = nvc2.lignes(programme, arrivees, NOMS)
    return "".join(titres.get(place, "") + ligne + "\n" for (place, *_), ligne in zip(programme, lignes))


UN, FIN, REND = ins(PUSH, 1), ins(HALT), ins(RETURN)
AFFICHE = ins(CALL, 0) + ins(PRINT) + FIN  # 5 octets : la première fonction commence à la place 5
CONSTANTE = (UN + REND + FIN, 0, 0, 1, 1)  # 11 octets, rend 1


def fichier(programme, *fonctions, positions=(), arrivees=()):
    """Assemble des morceaux. Une fonction : (code, première variable, paramètres, chaîne, pile)."""
    code, table = [programme], []
    for morceau, *reste in fonctions:
        table.append((sum(map(len, code)), *reste))
        code.append(morceau)
    return assembler(b"".join(code), positions, arrivees, table)


def exemple_du_contrat():
    contrat = (RACINE / "docs" / "NVC-3.md").read_text(encoding="utf-8")
    source, octets, vue = (re.search(motif, contrat, re.S).group(1) for motif in (
        r"```nova\n(.*?)```", r"avant la somme de contrôle :\s+```text\n(.*?)```", r"```text\n(\+16\t.*?)```"))
    return source.encode("utf-8"), bytes.fromhex(octets), vue


def cas_invalides():
    """(nom, octets, résultat, octet, intention). Attentes écrites à la main."""
    exemple = compiler(exemple_du_contrat()[0])  # code à 16, position à 45, F à 57, fonction à 59, somme à 71
    lit = ins(LOAD, 0) + REND + FIN
    ecrit = UN + ins(STORE, 0)

    def change(octet, valeur):
        return exemple[:octet] + bytes([valeur]) + exemple[octet + 1:]

    return [
        ("version-4", change(4, 4), "B102", 4, "Version future"),
        ("nombre-de-fonctions-coupe", exemple[:58], "B104", 58, "Il manque un octet à F"),
        ("fonctions-trop-nombreuses", exemple[:57] + struct.pack("<H", 2979) + exemple[59:], "B106", 57,
         "Une fonction de trop pour F"),
        ("fonction-annoncee-absente", change(57, 2), "B104", 75, "F annonce une entrée de plus"),
        ("fonction-non-annoncee", change(57, 0), "B105", 63, "F annonce une entrée de moins"),
        ("fonction-abimee", change(69, 3), "B107", 71, "Une entrée changée sans recalculer la somme"),
        ("appel-en-version-2", nvc2.assembler(ins(CALL, 0) + FIN), "B201", 16, "CALL n'existe pas en version 2"),
        ("retour-en-version-2", nvc2.assembler(UN + REND + FIN), "B201", 25, "RETURN non plus"),
        ("instruction-apres-return", assembler(b"\x52" + FIN), "B201", 16, "Premier code libre après RETURN"),
        ("appel-coupe", assembler(ins(CALL, 0)[:2]), "B202", 16, "Il manque un octet au numéro"),
        ("appel-sans-fonction", assembler(ins(CALL, 0) + FIN), "B210", 16, "La table est vide"),
        ("appel-numero-suivant", fichier(ins(CALL, 1) + ins(PRINT) + FIN, CONSTANTE), "B210", 16,
         "Une seule fonction, elle porte le numéro 0"),
        ("fonction-qui-s-appelle", fichier(AFFICHE, (ins(CALL, 0) + REND + FIN, 0, 0, 1, 1)), "B210", 21,
         "Une fonction n'appelle que celles qui la suivent"),
        ("appel-vers-l-arriere", fichier(AFFICHE, CONSTANTE, (ins(CALL, 0) + REND + FIN, 0, 0, 2, 1)), "B210", 32,
         "Accepté, il permettrait un cycle"),
        ("retour-dans-le-programme", assembler(UN + REND + FIN), "B210", 25, "Aucune fonction à quitter"),
        ("retour-interdit-pile-vide", assembler(REND + FIN), "B210", 16, "La pile est contrôlée après"),
        ("argument-absent", fichier(AFFICHE, (lit, 0, 1, 1, 1)), "B203", 16, "Un paramètre, aucune valeur"),
        ("argument-manquant", fichier(UN + AFFICHE, (lit, 0, 2, 1, 1)), "B203", 25, "Deux paramètres, une valeur"),
        ("retour-pile-vide", fichier(AFFICHE, (REND + FIN, 0, 0, 1, 0)), "B203", 21, "Aucun résultat à rendre"),
        ("code-apres-un-retour", fichier(AFFICHE, (UN + REND + ins(PRINT) + FIN, 0, 0, 1, 1)), "B203", 31,
         "Le code jamais atteint suit les mêmes règles"),
        ("chaine-au-dela-de-64", fichier(AFFICHE, (UN + REND + FIN, 0, 0, 65, 1)), "B204", 16,
         "L'annonce est refusée dès l'appel"),
        ("pile-au-dela-de-256", fichier(UN + ins(CALL, 0) + ins(EQ) + ins(PRINT) + FIN,
                                        (UN + REND + FIN, 0, 0, 1, 256)), "B204", 25,
         "Une valeur attend déjà pendant l'appel"),
        ("parametre-lu-par-le-programme", fichier(ins(LOAD, 0) + ins(PRINT) + FIN, (lit, 0, 1, 1, 1)), "B205", 16,
         "Cette variable n'existe pas encore"),
        ("variable-du-programme-lue", fichier(ecrit + AFFICHE, (lit, 1, 0, 1, 1)), "B205", 33,
         "Une fonction ne voit pas les variables du programme"),
        ("variable-du-programme-ecrite", fichier(ecrit + AFFICHE, (ecrit + UN + REND + FIN, 1, 0, 1, 1)), "B205", 42,
         "Elle ne les change pas non plus"),
        ("variable-d-une-autre-fonction", fichier(FIN, (lit, 0, 1, 1, 1), (lit, 1, 0, 1, 1)), "B205", 22,
         "La variable 0 est un paramètre de la fonction 0"),
        ("retour-avec-une-valeur-de-trop", fichier(AFFICHE, (UN * 2 + REND + FIN, 0, 0, 1, 2)), "B206", 39,
         "Le résultat doit être seul"),
        ("resultat-oublie", fichier(ins(CALL, 0) + FIN, CONSTANTE), "B206", 19, "Un appel laisse une valeur"),
        ("fonction-pile-non-vide", fichier(AFFICHE, (UN + FIN, 0, 0, 1, 1)), "B206", 30, "Une valeur sans RETURN"),
        ("fonction-sans-halt", fichier(AFFICHE, (UN + REND, 0, 0, 1, 1)), "B206", 31, "Chaque morceau finit par HALT"),
        ("fonction-vide", fichier(AFFICHE, (b"", 0, 0, 1, 0)), "B206", 21, "Son entrée désigne la fin du code"),
        ("code-apres-la-derniere-fonction", fichier(AFFICHE, (UN + REND + FIN + UN + REND + FIN, 0, 0, 1, 1)), "B206",
         31, "Aucune entrée ne décrit cette suite"),
        ("position-en-trop", fichier(AFFICHE, CONSTANTE, positions=[(15, 1, 1)]), "B207", 32,
         "Aucune instruction ne peut échouer"),
        ("saut-vers-une-fonction", fichier(ins(JUMP, 0) + FIN, CONSTANTE, arrivees=[(4, 0)]), "B208", 16,
         "Seul CALL entre dans une fonction"),
        ("saut-hors-d-une-fonction", fichier(FIN, (ins(JUMP, 0) + FIN, 0, 0, 1, 0), arrivees=[(0, 0)]), "B208", 17,
         "Seul RETURN en sort"),
        ("saut-vers-la-fonction-suivante", fichier(FIN, (ins(JUMP, 0) + FIN, 0, 0, 1, 0), CONSTANTE,
                                                   arrivees=[(5, 0)]), "B208", 17,
         "L'arrivée est dans un autre morceau"),
        ("arrivee-en-trop", fichier(AFFICHE, CONSTANTE, arrivees=[(16, 0)]), "B209", 32, "Après le dernier HALT"),
        ("debut-decale", assembler(AFFICHE + CONSTANTE[0], fonctions=[(6, 0, 0, 1, 1)]), "B211", 34,
         "La fonction commence un octet plus tôt"),
        ("fonctions-en-desordre", assembler(AFFICHE + CONSTANTE[0] * 2,
                                            fonctions=[(16, 0, 0, 1, 1), (5, 0, 0, 1, 1)]), "B211", 45,
         "Les entrées suivent l'ordre du code"),
        ("premiere-variable-fausse", assembler(AFFICHE + CONSTANTE[0], fonctions=[(5, 1, 0, 1, 1)]), "B211", 34,
         "La variable 0 est encore libre"),
        ("parametres-trop-nombreux", fichier(FIN, (UN + REND + FIN, 0, 1025, 1, 1)), "B211", 30,
         "1 024 variables au plus, paramètres compris"),
        ("chaine-trop-longue", fichier(AFFICHE, (UN + REND + FIN, 0, 0, 2, 1)), "B211", 34,
         "Elle n'appelle rien, sa chaîne vaut 1"),
        ("chaine-trop-courte", fichier(AFFICHE, (ins(CALL, 1) + REND + FIN, 0, 0, 1, 1), CONSTANTE), "B211", 39,
         "Elle appelle une fonction, sa chaîne vaut 2"),
        ("pile-trop-basse", fichier(AFFICHE, (UN * 2 + ins(EQ) + REND + FIN, 0, 0, 1, 1)), "B211", 44,
         "Deux valeurs attendent à la fois"),
        ("pile-trop-haute", fichier(AFFICHE, (UN + REND + FIN, 0, 0, 1, 2)), "B211", 34, "Une annonce est exacte"),
    ]


def cas_fabriques():
    """Fichiers acceptés que le compilateur n'écrirait pas, exécutés en 1 000 étapes au plus.

    (nom, octets, résultat, position, sortie, étapes, intention). Attentes écrites à la main.
    """
    def montre(valeur):
        return ins(PUSH, valeur) + ins(CALL, 0) + ins(PRINT)

    # Avec n = 0, la variable 1 est lue sans avoir été écrite pendant cet appel.
    gardee = (ins(LOAD, 0) + ins(JUMPZ, 0) + ins(PUSH, 5) + ins(STORE, 1) + ins(LOAD, 1) + REND + FIN, 0, 1, 1, 1)
    oppose = (ins(PUSH, nova0.MINIMUM) + ins(NEG) + REND + FIN, 0, 0, 1, 1)
    return [
        ("aucune-fonction", assembler(UN + ins(PRINT) + FIN), "ok", "-", "1\n", 2, "F peut valoir 0"),
        ("fonction-jamais-appelee", fichier(UN + ins(PRINT) + FIN, CONSTANTE), "ok", "-", "1\n", 2,
         "Contrôlée, jamais exécutée"),
        ("halt-dans-une-fonction", fichier(AFFICHE, (FIN, 0, 0, 1, 0)), "ok", "-", "", 1,
         "Il termine tout le programme"),
        ("arguments-dans-l-ordre", fichier(ins(PUSH, 10) + ins(PUSH, 3) + AFFICHE,
                                           (ins(LOAD, 0) + ins(LOAD, 1) + ins(SUB) + REND + FIN, 0, 2, 1, 2),
                                           positions=[(29, 1, 1)]), "ok", "-", "7\n", 8, "10 - 3, pas l'inverse"),
        ("affichage-dans-une-fonction", fichier(AFFICHE, (ins(PUSH, 5) + ins(PRINT) + UN + REND + FIN, 0, 0, 1, 1)),
         "ok", "-", "5\n1\n", 6, "Interdit par le langage, pas par le format"),
        ("variable-gardee-entre-deux-appels", fichier(montre(0) + montre(1) + montre(0) + FIN, gardee,
                                                      arrivees=[(58, 0)]), "ok", "-", "0\n5\n5\n", 23,
         "Elle vaut 0, puis ce que le deuxième appel y laisse"),
        ("valeur-en-attente-pendant-un-appel", fichier(ins(PUSH, 7) + ins(CALL, 0) + ins(EQ) + ins(PRINTB) + FIN,
                                                       CONSTANTE), "ok", "-", "false\n", 6, "7 reste sous le résultat"),
        ("boucle-au-debut-d-une-fonction", fichier(AFFICHE, (ins(JUMP, 0) + FIN, 0, 0, 1, 0), arrivees=[(5, 0)]),
         "B301", "+21", "", 1000, "Un saut peut revenir au début de sa fonction"),
        ("echec-en-profondeur", fichier(AFFICHE, (ins(CALL, 1) + REND + FIN, 0, 0, 2, 1), oppose,
                                        positions=[(19, 3, 5)]), "N501", "3:5", "", 4, "Position donnée par la table"),
    ]


def programmes_valides():
    """Programmes valides du corpus NOVA-2 : (cas, source, attente)."""
    for cas, attendu in nova2.lire_attendus().items():
        if attendu[0] == "ok" or attendu[0].startswith("N5"):
            yield cas, (nova2.CORPUS / (cas + ".nova")).read_bytes(), attendu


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
    arbre, code = nova2.evaluer(source, budget), executer(octets, budget)
    if code[0] == "B301":  # chacun montre l'endroit à sa façon
        return arbre[::2] == code[::2] and arbre[3] == code[3]
    if arbre != code:
        return False
    etapes = code[3]
    return etapes == 0 or nova2.evaluer(source, etapes - 1)[::2] == executer(octets, etapes - 1)[::2]


def cas_aux_bornes():
    """(nom, octets, résultat, position). Dernier cas accepté, premier cas refusé."""
    def chaine(longueur):
        """Chaque fonction appelle la suivante, la dernière rend 1. Un maillon occupe 5 octets."""
        maillons = [(ins(CALL, n + 1) + REND + FIN, 0, 0, longueur - n, 1) for n in range(longueur - 1)]
        return fichier(FIN, *maillons, CONSTANTE)

    def pendant(valeurs):
        return fichier(UN * valeurs + ins(CALL, 0) + ins(PRINT) * (valeurs + 1) + FIN, CONSTANTE)

    pleine = (UN + REND + FIN, 0, 1024, 1, 1)
    vides = [(FIN, 0, 0, 1, 0)] * 2978
    return [
        ("64 fonctions en cours", chaine(64), "ok", "-"),
        ("65 fonctions en cours", chaine(65), "B204", "+17"),
        ("256 valeurs pendant un appel", pendant(255), "ok", "-"),
        ("257 valeurs pendant un appel", pendant(256), "B204", "+%d" % (16 + 256 * 9)),
        ("1 024 paramètres", fichier(FIN, pleine), "ok", "-"),
        ("1 025 paramètres en deux fonctions", fichier(FIN, pleine, (UN + REND + FIN, 1024, 1, 1, 1)), "B211",
         "+%d" % (16 + 1 + 2 * 11 + 2 + 12)),
        ("2 978 fonctions", fichier(FIN, *vides), "ok", "-"),
        ("2 979 fonctions", fichier(FIN, *vides, vides[0]), "B106", "+%d" % (16 + 1 + 2979)),
    ]


def beaucoup_de_fonctions():
    """Autant de fonctions qu'un source peut en contenir, avec les noms les plus courts."""
    lettres = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
    noms = [debut + fin for debut in ("", *lettres) for fin in lettres + "0123456789_" * bool(debut)]
    source = "".join("fn %s()->int{return 1;}" % nom for nom in noms if nom not in ("if", "fn"))
    return source[:source.rindex("fn ", 0, 65536 + 3)].encode("ascii")


def verifier():
    ecarts = []

    def attendre(vrai, message):
        if not vrai:
            ecarts.append(message)

    source, octets, vue = exemple_du_contrat()
    exemple = compiler(source)
    attendre(exemple[:-4] == octets and len(exemple) == 75, "octets de l'exemple du contrat")
    attendre(executer(exemple) == ("ok", "-", "42\n", 7), "exécution de l'exemple")
    attendre(montrer(exemple) == vue, "vue de l'exemple par nova dump")
    for taille in range(len(exemple)):
        attendre(executer(exemple[:taille])[0][:1] == "B", "préfixe de %d octets accepté" % taille)
    for bit in range(8 * len(exemple)):
        abime = bytearray(exemple)
        abime[bit // 8] ^= 1 << bit % 8
        attendre(executer(bytes(abime))[0][:1] == "B", "bit %d inversé accepté" % bit)

    for nom, octets, *attendu in cas_aux_bornes():
        attendre(list(executer(octets)[:2]) == attendu, "%s : %r" % (nom, executer(octets)[:2]))
    source = beaucoup_de_fonctions()
    nombre = len(controler(compiler(source))[2])
    attendre(len(source) > 65500 and 0.95 * FONCTIONS_MAX < nombre <= FONCTIONS_MAX, "%d fonctions" % nombre)
    longue = (nova2.chaine(64) + "print(f64(0));\n").encode("ascii")
    attendre(executer(compiler(longue)) == ("ok", "-", "64\n", 322), "64 fonctions en cours, traduites")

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
        source = nova2.programme_au_hasard(alea)
        if nova2.evaluer(source, 1000)[0][:2] in ("ok", "N5", "B3"):
            accord += 1
            attendre(memes_etapes(source, 1000), "l'arbre et le bytecode diffèrent : %r" % source)

    # Un source sans fonction garde ses octets, un ancien fichier garde son sort.
    for cas, source, _ in nvc2.programmes_valides():
        attendre(compiler(source) == nvc2.compiler(source), cas + " : autres octets qu'en version 2")
    for cas, octets, resultat, octet, _ in nvc2.cas_invalides():
        attendu = ("B106", "+92") if cas == "version-3" else (resultat, "+%d" % octet)
        attendre(executer(octets)[:2] == attendu, "version 2, " + cas)

    for ecart in ecarts[:20]:
        print("ÉCART", ecart)
    print("Format NVC-3 : %d programmes valides, %d fichiers invalides, %d fabriqués, %d programmes au hasard, "
          "%d écart(s)." % (*(len(voulues[nom]) - 1 for nom in ("valides.tsv", "invalides.tsv", "fabriques.tsv")),
                            accord, len(ecarts)))
    return len(ecarts)


def muter(alea, octets):
    """Abîme un fichier valide. Le plus souvent, la somme est recalculée pour que le
    défaut arrive jusqu'au contrôle du code."""
    if version(octets) == 3:
        programme, arrivees, fonctions = controler(octets)
    else:
        programme, arrivees, fonctions = (*nvc2.controler(octets), [])
    abime, choix = bytearray(octets), alea.random()
    if fonctions and choix < 0.25:
        # Un champ d'une entrée de la table des fonctions.
        champ = len(octets) - 4 - 12 * alea.randint(1, len(fonctions)) + alea.choice([0, 4, 6, 8, 10])
        valeur = struct.unpack_from("<H", octets, champ)[0] + alea.choice([-9, -1, 1, 300])
        struct.pack_into("<H", abime, champ, max(0, valeur))
        return resceller(bytes(abime))
    if arrivees and choix < 0.4:
        # Une arrivée déplacée, ou qui annonce une autre hauteur.
        fin = len(octets) - 4 - (2 + 12 * len(fonctions) if version(octets) == 3 else 0)
        champ = fin - 6 * alea.randint(1, len(arrivees)) + alea.choice([0, 4])
        valeur = struct.unpack_from("<H", octets, champ)[0] + alea.choice([-9, -1, 1, 3])
        struct.pack_into("<H", abime, champ, max(0, valeur))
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
            abime[i] = alea.choice([0, 1, 2, 3, 0xFF, alea.randrange(256), *NOMS])
        elif action < 0.8:
            del abime[i]
        else:
            abime.insert(i, alea.randrange(256))
    return resceller(bytes(abime)) if alea.random() < 0.7 else bytes(abime)


def comparer(binaire, essais, graine, budget):
    """Compare « nova compile », « exec » et « dump » au témoin, fichiers abîmés compris."""
    alea, plans = random.Random(graine), []
    for _ in range(essais):
        source = alea.choice((nova1, nova2, nova2)).programme_au_hasard(alea)
        juge = nova2.evaluer(source, budget)
        plan = [("compile", source, juge[:2] + ("",), None)]
        if juge[0][:2] in ("ok", "N5", "B3"):
            octets = compiler(source)
            plan = [("compile", source, ("ok", "-", ""), octets)]
            for candidat in (octets, muter(alea, octets), muter(alea, octets)):
                verdict = executer(candidat, budget)
                refuse = verdict[0][0] == "B" and verdict[0] != "B301"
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
            retour = 4 if attendu[0] in ("N501", "N502", "B301") else retour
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
    options = argparse.ArgumentParser(description="Témoin indépendant du format NVC-3.")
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
