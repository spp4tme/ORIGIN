"""Témoin NOVA-2 : les fonctions, écrites depuis docs/NOVA-2.md seul.

Il prolonge le témoin NOVA-1. Il vérifie les attentes du corpus, les bornes, puis la
compatibilité avec NOVA-1 : un programme valide garde son résultat et ses étapes. Il peut
ensuite comparer le moteur Rust à lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nova2.py
  py -3 outils/temoin_nova2.py --executer mon-programme.nova
  py -3 outils/temoin_nova2.py --comparer target/release/nova.exe --essais 2000
"""
import argparse
import random
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import temoin_nova0 as nova0
import temoin_nova1 as nova1
from temoin_nova0 import Erreur, sans_bom, situer
from temoin_nova1 import BOOLEEN, BUDGET, ENTIER

CORPUS = nova1.CORPUS.parent / "nova-2"
JETON = re.compile(nova1.JETON.pattern.replace("(?P<symbole>", "(?P<symbole> -> | [,:] | "), re.VERBOSE)
FONCTIONS_EN_COURS, VALEURS_EN_ATTENTE = 64, 256


class Fonction(NamedTuple):
    nom: str
    debut: int
    parametres: list  # (nom, début, type)
    resultat: str
    corps: list
    fermeture: int


class Analyse(nova1.Analyse):
    """Un appel est un élément du calcul : ("appel", nom, début, [(début, calcul de l'argument)])."""

    dans_fonction = False

    def programme(self):
        fonctions = []
        while self.est("fn"):
            self.avancer()
            fonctions.append(self.fonction())
        return fonctions, self.suite("fin")

    def fonction(self):
        nom, debut = self.declarer()
        self.exiger("(")
        parametres = self.liste(self.parametre)
        self.exiger("->")
        resultat = self.type()
        self.dans_fonction = True
        corps = self.bloc()
        self.dans_fonction = False
        return Fonction(nom, debut, parametres, resultat, corps, self.jetons[self.i - 1][2])

    def liste(self, element):
        """Éléments séparés par des virgules, jusqu'à la parenthèse fermante comprise."""
        elements = []
        if not self.est(")"):
            elements.append(element())
            while self.est(","):
                self.avancer()
                elements.append(element())
        self.exiger(")")
        return elements

    def parametre(self):
        nom, debut = self.declarer()
        self.exiger(":")
        return nom, debut, self.type()

    def type(self):
        _, mot, debut, _ = self.jetons[self.i]
        if not self.est("int", "bool"):
            raise Erreur("N308", debut)
        self.avancer()
        return ENTIER if mot == "int" else BOOLEEN

    def instruction(self):
        debut, retour = self.jetons[self.i][2], self.est("return")
        if self.est("fn") or (self.est("print") if self.dans_fonction else retour):
            raise Erreur("N307", debut)
        if retour:
            self.avancer()
            return self.terminer("return", debut, self.expression())
        return super().instruction()

    def nommer(self, nom, debut):
        if not self.est("("):
            return super().nommer(nom, debut)
        self.ouvrir()
        arguments = self.liste(lambda: (self.jetons[self.i][2], self.expression()))
        self.parentheses -= 1
        return [("appel", nom, debut, arguments)]


def garantit(instructions):
    """Vrai si ce bloc finit toujours par un retour, sans rien supposer des conditions."""
    return any(genre == "return" or genre == "if" and reste[1] is not None and garantit(reste[1])
               and all(garantit(corps) for _, _, corps in reste[0]) for genre, _, *reste in instructions)


class Controle(nova1.Controle):
    """Étape 4, jusqu'au retour garanti."""

    def __init__(self, fonctions):
        super().__init__()
        self.fonctions, self.resultat = {}, None
        for fonction in fonctions:  # elles ne comptent pas dans les 1 024 déclarations
            if fonction.nom in self.fonctions:
                raise Erreur("N402", fonction.debut)
            self.fonctions[fonction.nom] = fonction

    def programme(self, instructions):
        for fonction in self.fonctions.values():
            for nom, debut, type_ in fonction.parametres:
                self.declarer(nom, debut)
                self.visibles[nom] = (type_, False)
            self.resultat = fonction.resultat
            self.bloc(fonction.corps)
            self.visibles.clear()
            if not garantit(fonction.corps):
                raise Erreur("N408", fonction.fermeture)
        self.bloc(instructions)

    def declarer(self, nom, debut):
        if nom in self.fonctions:
            raise Erreur("N402", debut)
        super().declarer(nom, debut)

    def instruction(self, genre, debut, *reste):
        if genre == "return":
            self.exiger(self.resultat, self.type_de(reste[0]), debut)
            return None
        if genre == "affecter" and reste[0] in self.fonctions:
            raise Erreur("N406", debut)
        return super().instruction(genre, debut, *reste)

    def lire(self, nom, debut):
        if nom in self.fonctions:
            raise Erreur("N406", debut)
        return super().lire(nom, debut)

    def appeler(self, nom, debut, arguments):
        if nom not in self.fonctions:
            raise Erreur("N406" if nom in self.visibles else "N401", debut)
        types = [(place, self.type_de(calcul)) for place, calcul in arguments]
        parametres = self.fonctions[nom].parametres
        if len(types) != len(parametres):
            raise Erreur("N407", debut)
        for (place, obtenu), (_, _, attendu) in zip(types, parametres):
            self.exiger(attendu, obtenu, place)
        return self.fonctions[nom].resultat


def calculs(instructions):
    """Tous les calculs d'un bloc, dans l'ordre des contrôles."""
    for genre, _, *reste in instructions:
        if genre in ("let", "affecter"):
            yield reste[1]
        elif genre in ("print", "return"):
            yield reste[0]
        elif genre == "while":
            yield reste[0]
            yield from calculs(reste[1])
        elif genre == "if":
            for _, condition, corps in reste[0]:
                yield condition
                yield from calculs(corps)
            yield from calculs(reste[1] or [])


def besoins(calcul, attente=0):
    """Valeurs et appels d'un calcul, dans l'ordre : (fonction ou None, début, valeurs déjà en attente)."""
    for genre, valeur, debut, *droite in calcul:
        if genre == "appel":
            for rang, (_, argument) in enumerate(droite[0]):
                yield from besoins(argument, attente + rang)
        if genre in ("valeur", "nom", "appel"):
            yield valeur if genre == "appel" else None, debut, attente
            attente += 1
        elif genre == "logique":
            yield from besoins(droite[0], attente - 1)
        elif genre == "binaire":
            attente -= 1


def controler_appels(fonctions, instructions):
    """Fin de l'étape 4 : les cycles, puis les limites.

    Renvoie, pour chaque fonction, les fonctions en cours et les valeurs en attente au plus.
    """
    contenu = {fonction.nom: [besoin for calcul in calculs(fonction.corps) for besoin in besoins(calcul)]
               for fonction in fonctions}
    appelees = {nom: {appelee for appelee, _, _ in elements if appelee} for nom, elements in contenu.items()}
    atteintes = {}  # fonction -> toutes celles qu'un appel peut mettre en cours, elle comprise

    def atteindre(depart):
        if depart not in atteintes:
            vues, reste = {depart}, [depart]
            while reste:
                nouvelles = appelees[reste.pop()] - vues
                vues |= nouvelles
                reste += nouvelles
            atteintes[depart] = vues
        return atteintes[depart]

    for nom, elements in contenu.items():
        for appelee, debut, _ in elements:
            if appelee and nom in atteindre(appelee):
                raise Erreur("N409", debut)

    chaines, demandes = {}, {}
    while len(chaines) < len(contenu):
        for nom in [nom for nom in contenu if nom not in chaines and appelees[nom] <= chaines.keys()]:
            chaines[nom] = 1 + max((chaines[appelee] for appelee in appelees[nom]), default=0)
            demandes[nom] = max(attente + demandes.get(appelee, 1) for appelee, _, attente in contenu[nom])
    contenu[None] = [besoin for calcul in calculs(instructions) for besoin in besoins(calcul)]
    for nom, elements in contenu.items():
        for appelee, debut, attente in elements:
            en_cours = (nom is not None) + chaines.get(appelee, 0)
            if en_cours > FONCTIONS_EN_COURS or attente + demandes.get(appelee, 1) > VALEURS_EN_ATTENTE:
                raise Erreur("N410", debut)
    return chaines, demandes


class Retour(Exception):
    def __init__(self, valeur):
        super().__init__(valeur)
        self.valeur = valeur


class Execution(nova1.Execution):
    """Étape 5. Chaque appel ouvre une table de variables neuve."""

    def __init__(self, budget, fonctions=()):
        super().__init__(budget)
        self.fonctions = {fonction.nom: fonction for fonction in fonctions}

    def sauter(self, genre, *reste):
        if genre != "return":
            return super().sauter(genre)
        valeur = self.calculer(reste[0])
        self.compter()
        raise Retour(valeur)

    def appeler(self, nom, arguments):
        return self.entrer(nom, [self.calculer(calcul) for _, calcul in arguments])

    def entrer(self, nom, valeurs):
        self.compter()
        appelant = self.variables, self.boucle
        fonction = self.fonctions[nom]
        self.variables = {parametre: valeur for (parametre, _, _), valeur in zip(fonction.parametres, valeurs)}
        try:
            self.bloc(fonction.corps)
        except Retour as retour:
            self.variables, self.boucle = appelant
            return retour.valeur
        raise AssertionError("fonction finie sans retour")


def controler(texte):
    """Étapes 2 à 4 : fonctions et instructions d'un source valide."""
    fonctions, instructions = Analyse(nova1.decouper(texte, JETON)).programme()
    Controle(fonctions).programme(instructions)
    controler_appels(fonctions, instructions)
    return fonctions, instructions


def evaluer(octets, budget=BUDGET):
    """Renvoie (résultat, position, sortie, étapes) comme dans attendus.tsv."""
    try:
        if len(octets) > 65536:
            raise UnicodeError
        texte = sans_bom(octets.decode("utf-8"))
    except UnicodeError:  # rien n'a changé pour la taille et l'encodage
        return nova1.evaluer(octets) + (0,)
    execution = Execution(budget)
    try:
        fonctions, instructions = controler(texte)
        execution = Execution(budget, fonctions)
        execution.bloc(instructions)
        return "ok", "-", "".join(execution.sortie), budget - execution.reste
    except Erreur as erreur:
        return erreur.code, situer(texte, erreur.indice), erreur.sortie, budget - execution.reste


class Bibliotheque:
    """Fonctions d'un source valide, appelées avec des valeurs comme le veut docs/APPEL.md."""

    def __init__(self, octets):
        self.texte = sans_bom(octets.decode("utf-8"))
        self.fonctions, _ = controler(self.texte)

    def appeler(self, nom, valeurs, budget=BUDGET):
        """Renvoie (résultat, position, valeur, étapes). Recevoir les valeurs n'en coûte aucune."""
        execution = Execution(budget, self.fonctions)
        try:
            return "ok", "-", execution.entrer(nom, valeurs), budget - execution.reste
        except Erreur as erreur:
            return erreur.code, situer(self.texte, erreur.indice), None, budget - execution.reste


def lire_attendus():
    """Table du corpus : cas -> (résultat, position, sortie, étapes)."""
    table = {}
    for ligne in (CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat, position, sortie, etapes, _ = ligne.split("\t")
        table[cas] = (resultat, position, "" if sortie == "-" else sortie.replace("\\n", "\n"),
                      0 if etapes == "-" else int(etapes))
    return table


def comparer(nom, attendu, obtenu):
    if obtenu == attendu:
        return 0
    print("ÉCART %s\n  attendu %r\n  obtenu  %r" % (nom, attendu, obtenu))
    return 1


def verifier_corpus():
    attendus, ecarts = lire_attendus(), 0
    for cas, attendu in attendus.items():
        dossier = CORPUS.parent if "/" in cas else CORPUS
        ecarts += comparer(cas, attendu, evaluer((dossier / (cas + ".nova")).read_bytes()))
    contrat = (CORPUS.parents[1] / "docs" / "NOVA-2.md").read_text(encoding="utf-8")
    exemple = re.search(r"```nova\n(.*?)```", contrat, re.S).group(1)
    ecarts += comparer("exemple du contrat", exemple, (CORPUS / "exemple-du-contrat.nova").read_text(encoding="utf-8"))
    for oublie in {f.stem for f in CORPUS.glob("*.nova")} ^ {cas for cas in attendus if "/" not in cas}:
        ecarts += 1
        print("ÉCART", oublie, ": présent dans la table ou le dossier seulement")
    print("Corpus NOVA-2 : %d cas, %d écart(s)." % (len(attendus), ecarts))
    return ecarts


def chaine(longueur, ordre=1):
    """Des fonctions f1 à fN, chacune appelle la précédente et ajoute 1."""
    lignes = ["fn f1(n: int) -> int { return n + 1; }"]
    lignes += ["fn f%d(n: int) -> int { return f%d(n) + 1; }" % (n, n - 1) for n in range(2, longueur + 1)]
    return "\n".join(lignes[::ordre]) + "\n"


def cas_aux_bornes():
    """(nom, source, budget, résultat attendu). Attentes calculées à la main."""
    def parametres(nombre):
        return ", ".join("p%d: int" % n for n in range(nombre))

    def large(nom, nombre):
        return "fn %s(%s) -> int { return p0; }\n" % (nom, parametres(nombre))

    profonde = "fn h(a: int) -> int { return g(%s); }\n" % ", ".join("a" * 200)
    un, plein = "fn f(n: int) -> int { return n; }\n", BUDGET
    paires = "".join("fn f%d(a: int, b: int) -> int { return a; }\n" % n for n in range(512))
    blocs = "fn f() -> int { " + "if true { " * 63
    exemple = (CORPUS / "exemple-du-contrat.nova").read_text(encoding="utf-8")
    sans_fin = "fn f() -> int { while true { } return 1; }\nprint(f());\n"
    appelee = "fn f(n: int) -> int { return n + 1; }\nlet mut n = 0;\nwhile true { n = f(n); }\n"
    breve = "fn f() -> int { while true { return 1; } return 0; }\nwhile f() == 1 { }\n"
    return [
        ("64 fonctions en cours", chaine(64) + "print(f64(0));\n", plein, ("ok", "-", "64\n", 322)),
        ("64 fonctions en cours, écrites à l'envers", chaine(64, -1) + "print(f64(0));\n", plein,
         ("ok", "-", "64\n", 322)),
        ("65 fonctions en cours", chaine(65) + "print(1);\n", plein, ("N410", "65:32", "", 0)),
        ("65 fonctions en cours, écrites à l'envers", chaine(65, -1), plein, ("N410", "1:32", "", 0)),
        ("un cycle avant les limites", chaine(65) + "fn g() -> int { return g(); }\n", plein, ("N409", "66:24", "", 0)),
        ("256 arguments", large("f", 256) + "print(f(%s));\n" % ",".join("1" * 256), plein, ("ok", "-", "1\n", 260)),
        ("257 arguments", large("f", 257) + "print(f(%s));\n" % ",".join("1" * 257), plein, ("N410", "2:521", "", 0)),
        ("256 valeurs en attente sur deux appels", large("g", 200) + profonde + large("m", 57)
         + "print(m(%s,h(1)));\n" % ",".join("1" * 56), plein, ("ok", "-", "1\n", 266)),
        ("257 valeurs en attente sur deux appels", large("g", 200) + profonde + large("m", 58)
         + "print(m(%s,h(1)));\n" % ",".join("1" * 57), plein, ("N410", "4:123", "", 0)),
        ("1 100 fonctions", "".join("fn f%d() -> int { return %d; }\n" % (n, n) for n in range(1100))
         + "print(f1099());\n", plein, ("ok", "-", "1099\n", 4)),
        ("1 024 paramètres", paires + "print(f511(1, 2));\n", plein, ("ok", "-", "1\n", 6)),
        ("1 024 paramètres et une variable", paires + "let x = 1;\n", plein, ("N403", "513:5", "", 0)),
        ("64 appels l'un dans l'autre", un + "print(%s7%s);\n" % ("f(" * 64, ")" * 64), plein, ("ok", "-", "7\n", 194)),
        ("65 appels l'un dans l'autre", un + "print(%s7%s);\n" % ("f(" * 65, ")" * 65), plein,
         ("N305", "2:136", "", 0)),
        ("63 blocs dans une fonction", blocs + "return 1; " + "} " * 63 + "return 2; }\nprint(f());\n", plein,
         ("ok", "-", "1\n", 130)),
        ("64 blocs dans une fonction", blocs + "if true { ", plein, ("N306", "1:655", "", 0)),
        ("budget juste suffisant", exemple, 20, ("ok", "-", "42\ntrue\n", 20)),
        ("budget trop court d'une étape", exemple, 19, ("B301", "1:1", "42\n", 19)),
        ("budget épuisé dans la boucle d'une fonction", sans_fin, 100, ("B301", "1:17", "", 100)),
        # Une étape pour 0, une pour let, puis par tour : true, while, n, appel, n, 1, +, return, affectation, fin.
        ("budget épuisé dans une fonction sans boucle", appelee, 1007, ("B301", "3:1", "", 1007)),
        # Par tour : appel, true, while, 1, return, 1, ==, while, fin.
        ("budget épuisé avant le retour", breve, 3, ("B301", "1:17", "", 3)),
        ("budget épuisé après le retour", breve, 5, ("B301", "2:1", "", 5)),
    ]


def verifier_bornes():
    """Cas fabriqués, trop répétitifs pour être stockés, et budgets épuisés."""
    cas = cas_aux_bornes()
    ecarts = sum(comparer(nom, attendu, evaluer(source.encode("utf-8"), budget))
                 for nom, source, budget, attendu in cas)
    print("Bornes NOVA-2 : %d cas, %d écart(s)." % (len(cas), ecarts))
    return ecarts


def verifier_compatibilite(essais, graine):
    """Un programme accepté par NOVA-1 garde son résultat et ses étapes, même s'il échoue ensuite."""
    changes = {cas for cas in lire_attendus() if "/" in cas}
    anciens = {"nova-0/" + cas: attendu for cas, attendu in nova1.lire_attendus(nova0.CORPUS).items()}
    for cas, attendu in nova1.lire_attendus(nova1.CORPUS).items():
        anciens[cas if "/" in cas else "nova-1/" + cas] = attendu
    etapes = {}
    for ligne in (CORPUS.parent / "nvc-2" / "valides.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, nombre = ligne.split("\t")[:2]
        etapes[cas if "/" in cas else "nova-1/" + cas] = int(nombre)
    ecarts = 0
    for cas, attendu in anciens.items():
        valide = attendu[0] == "ok" or attendu[0].startswith("N5")
        if cas not in changes:
            obtenu = evaluer((CORPUS.parent / (cas + ".nova")).read_bytes())
            ecarts += comparer(cas, attendu + (etapes[cas] if valide else 0,), obtenu)
        elif valide:
            ecarts += 1
            print("ÉCART %s : un programme valide ne doit pas changer" % cas)
    alea, acceptes = random.Random(graine), 0
    for numero in range(essais):
        octets = nova1.programme_au_hasard(alea)
        attendu = nova1.evaluer(octets, 500)
        if attendu[0] == "ok" or attendu[0][:2] in ("N5", "B3"):
            acceptes += 1
            ecarts += comparer("essai %d, graine %d, %r" % (numero, graine, octets), attendu, evaluer(octets, 500)[:3])
    print("Compatibilité NOVA-1 : %d cas inchangés, %d refus modifiés, %d programmes au hasard dont %d valides, "
          "%d écart(s)." % (len(anciens) - len(changes), len(changes), essais, acceptes, ecarts))
    return ecarts


class Hasard(nova1.Hasard):
    """Quelques fonctions dans un ordre quelconque, puis un programme qui s'en sert."""

    BRUIT = nova1.Hasard.BRUIT + ["fn ", "return ", "return 1;", "->", ",", ":", "int", "bool", "f1(", "f2()", "}\n"]

    def __init__(self, alea):
        super().__init__(alea)
        self.appelables = []  # (nom, types des paramètres, type du résultat)
        self.resultat = None  # dans une fonction, type de ce qu'elle rend

    def valeur(self, genre, profondeur):
        possibles = [fonction for fonction in self.appelables if fonction[2] == genre and profondeur > 0]
        if possibles and self.alea.random() < 0.35:
            nom, types, _ = self.alea.choice(possibles)
            if self.alea.random() < 0.01:
                types = types + [ENTIER]
            return "%s(%s)" % (nom, ", ".join(self.calcul(type_, profondeur - 1) for type_ in types))
        return super().valeur(genre, profondeur)

    def conclure(self, genre, niveau):
        if self.resultat is None:
            return super().conclure(genre, niveau)
        return "return %s;\n" % self.calcul(self.resultat, 2) if niveau else ""

    def fonction(self, nom, types, resultat):
        self.visibles, self.resultat = [], resultat
        for type_ in types:
            self.visibles.append((self.nommer(), type_, False))
        signature = ", ".join("%s: %s" % (parametre, "int" if type_ == ENTIER else "bool")
                              for parametre, type_, _ in self.visibles)
        corps = "".join(self.instruction(0, False) for _ in range(self.alea.randint(0, 4)))
        if self.alea.random() < 0.98:
            corps += "return %s;\n" % self.calcul(resultat, 3)
        return "fn %s(%s) -> %s {\n%s}\n" % (nom, signature, "int" if resultat == ENTIER else "bool", corps)

    def texte(self):
        alea, fonctions = self.alea, []
        for numero in range(alea.randint(0, 4)):
            types = [alea.choice([ENTIER, ENTIER, BOOLEEN]) for _ in range(alea.randint(0, 3))]
            fonctions.append(("f%d" % numero, types, alea.choice([ENTIER, ENTIER, BOOLEEN])))
        textes = []
        for numero, fonction in enumerate(fonctions):  # chacune n'appelle que les précédentes, sauf exception
            self.appelables = fonctions if alea.random() < 0.02 else fonctions[:numero]
            textes.append(self.fonction(*fonction))
        alea.shuffle(textes)
        self.visibles, self.resultat, self.appelables = [], None, fonctions
        return "".join(textes) + super().texte()


def programme_au_hasard(alea):
    return Hasard(alea).programme()


def verifier_reprises(essais, graine):
    """Un budget égal au nombre d'étapes suffit. Avec une étape de moins, le programme s'arrête avant sa fin."""
    alea, ecarts, comptes = random.Random(graine), 0, {}
    for _ in range(essais):
        octets = programme_au_hasard(alea)
        code, position, sortie, etapes = evaluer(octets, 2000)
        comptes[code] = comptes.get(code, 0) + 1
        if etapes and code != "B301":
            ecarts += comparer("budget exact, %r" % octets, (code, position, sortie, etapes), evaluer(octets, etapes))
            court = evaluer(octets, etapes - 1)
            ecarts += comparer("budget court, %r" % octets, ("B301", etapes - 1, True),
                               (court[0], court[3], sortie.startswith(court[2])))
    print("Programmes au hasard : %d, graine %d, %d écart(s)." % (essais, graine, ecarts))
    print("Répartition :", ", ".join("%s %d" % compte for compte in sorted(comptes.items())))
    return ecarts


def comparer_moteur(binaire, essais, graine, budget):
    """Compare « nova run » au témoin, avec deux nouveaux programmes pour un ancien."""
    alea = random.Random(graine)
    tirages = (nova1.programme_au_hasard, programme_au_hasard, programme_au_hasard)
    programmes = [alea.choice(tirages)(alea) for _ in range(essais)]

    def essayer(numero):
        octets, fichier = programmes[numero], Path(dossier, "essai-%d.nova" % numero)
        fichier.write_bytes(octets)
        attendu = evaluer(octets, budget)[:3]
        attendu += (0 if attendu[0] == "ok" else 4 if attendu[0][:2] in ("N5", "B3") else 1,)
        return attendu, nova0.lancer(binaire, "run", "--budget", budget, fichier)

    ecarts, comptes = 0, {}
    with tempfile.TemporaryDirectory() as dossier, ThreadPoolExecutor(4) as ensemble:
        for numero, (attendu, obtenu) in enumerate(ensemble.map(essayer, range(essais))):
            comptes[attendu[0]] = comptes.get(attendu[0], 0) + 1
            if obtenu != attendu:
                ecarts += 1
                if ecarts <= 5:
                    print("ÉCART essai %d, graine %d\n  source  %r\n  témoin  %r\n  moteur  %r"
                          % (numero, graine, programmes[numero], attendu, obtenu))
    print("Comparaison : %d programmes, graine %d, budget %d, %d écart(s)." % (essais, graine, budget, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant de NOVA-2.")
    options.add_argument("--executer", metavar="FICHIER", help="programme NOVA-2 à essayer")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--budget", type=int, help="nombre d'étapes accordées")
    options.add_argument("--essais", type=int, default=2000)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    if choix.executer:
        budget = BUDGET if choix.budget is None else choix.budget
        code, position, sortie, _ = evaluer(Path(choix.executer).read_bytes(), budget)
        print(sortie, end="")
        if code != "ok":
            print("%s:%s: erreur[%s]" % (choix.executer, position, code), file=sys.stderr)
        return 0 if code == "ok" else 4 if code[:2] in ("N5", "B3") else 1
    ecarts = (verifier_corpus() + verifier_bornes() + verifier_compatibilite(choix.essais, choix.graine)
              + verifier_reprises(choix.essais, choix.graine))
    if choix.comparer:
        ecarts += comparer_moteur(choix.comparer, choix.essais, choix.graine, choix.budget or 2000)
    return 1 if ecarts else 0


if __name__ == "__main__":
    for flux in (sys.stdout, sys.stderr):
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
