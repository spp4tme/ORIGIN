"""Témoin NOVA-3 : les textes et les tableaux, écrits depuis docs/NOVA-3.md seul.

Il prolonge le témoin NOVA-2. Il vérifie les attentes du corpus, les bornes, puis la
compatibilité avec NOVA-2 : un programme valide garde son résultat et ses étapes. Il peut
ensuite comparer le moteur Rust à lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nova3.py
  py -3 outils/temoin_nova3.py --executer mon-programme.nova
  py -3 outils/temoin_nova3.py --comparer target/release/nova.exe --essais 2000
"""
import argparse
import random
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova0 as nova0
import temoin_nova1 as nova1
import temoin_nova2 as nova2
from temoin_nova0 import Erreur, sans_bom, situer
from temoin_nova1 import BOOLEEN, BUDGET, ENTIER, RESERVES

CORPUS = nova1.CORPUS.parent / "nova-3"
JETON = re.compile(nova2.JETON.pattern.replace("(?P<symbole>", '(?P<texte> " ) | (?P<symbole> [][.] | '), re.VERBOSE)
TEXTE, SIMPLES = "texte", {"int": ENTIER, "bool": BOOLEEN, "text": "texte"}
MESURES = ("bytes", "chars", "length")
OCTETS_MAX, PLACES = 256, 1024


def tableau_de(simple):
    """Type d'un tableau. Les types simples sont des mots, celui-ci est un couple."""
    return ("tableau", simple)


def est_tableau(type_):
    return isinstance(type_, tuple)


def lire_texte(source, debut):
    """Lit un texte à partir de son guillemet ouvrant. Renvoie sa valeur et la place qui suit."""
    signes, i = [], debut + 1
    while source[i:i + 1] != '"':
        if i == len(source) or source[i] == "\n" or source[i:i + 2] == "\r\n":
            raise Erreur("N205", debut)
        if source[i] == "\t" or nova1.TROMPEUR.match(source, i):
            raise Erreur("N201", i)
        if source[i] == "\\":
            if source[i + 1:i + 2] not in ('"', "\\"):
                raise Erreur("N206", i)
            i += 1
        signes.append(source[i])
        i += 1
    valeur = "".join(signes)
    if len(valeur.encode("utf-8")) > OCTETS_MAX:
        raise Erreur("N207", debut)
    return valeur, i + 1


class Analyse(nova2.Analyse):
    """Éléments ajoutés à un calcul, après ce qu'ils emploient :

    ("tableau", None, début, [(début, calcul)], nombre de cases ou None pour une par calcul)
    ("case", None, crochet, début de l'indice, calcul de l'indice)
    ("mesure", mot, début du mot)
    """

    def parametre(self):
        nom, debut = self.declarer()
        self.exiger(":")
        if not self.est("["):
            return nom, debut, self.type()
        self.avancer()
        simple = self.type()
        self.exiger("]")
        return nom, debut, tableau_de(simple)

    def type(self):
        _, mot, debut, _ = self.jetons[self.i]
        if not self.est(*SIMPLES):
            raise Erreur("N308", debut)
        self.avancer()
        return SIMPLES[mot]

    def instruction(self):
        genre, nom, debut, _ = self.jetons[self.i]
        if genre != "mot" or nom in RESERVES or self.jetons[self.i + 1][:2] != ("symbole", "["):
            return super().instruction()
        self.avancer()
        self.ouvrir()
        indice = self.situee()
        self.fermer()
        self.exiger("=")
        return self.terminer("ranger", debut, nom, *indice, self.expression())

    def situee(self):
        """Début d'une expression, puis son calcul."""
        return self.jetons[self.i][2], self.expression()

    def fermer(self):
        self.exiger("]")
        self.parentheses -= 1

    def valeur(self):
        genre, valeur, debut, _ = self.jetons[self.i]
        if genre == "texte":
            self.avancer()
            calcul = [("valeur", valeur, debut)]
        elif self.est("["):
            calcul = self.tableau(debut)
        else:
            calcul = super().valeur()
        while self.est("[", "."):
            crochet = self.jetons[self.i][2]
            if self.est("["):
                self.ouvrir()
                calcul = calcul + [("case", None, crochet, *self.situee())]
                self.fermer()
                continue
            self.avancer()
            _, mot, debut, _ = self.jetons[self.i]
            if not self.est(*MESURES):
                raise Erreur("N309", debut)
            self.avancer()
            calcul = calcul + [("mesure", mot, debut)]
        return calcul

    def tableau(self, debut):
        self.ouvrir()
        elements, nombre = [self.situee()], None
        if self.est(";"):
            self.avancer()
            genre, chiffres, place, _ = self.jetons[self.i]
            if genre != "entier":
                raise Erreur("N310", place)
            self.avancer()
            nombre = int(chiffres)
        while nombre is None and self.est(","):
            self.avancer()
            elements.append(self.situee())
        self.fermer()
        return [("tableau", None, debut, elements, nombre)]


class Controle(nova2.Controle):
    """Étape 4. Les déclarations comptées par les témoins précédents deviennent des places."""

    @staticmethod
    def type_d_une_valeur(valeur):
        return TEXTE if isinstance(valeur, str) else nova1.Controle.type_d_une_valeur(valeur)

    def instruction(self, genre, debut, *reste):
        if genre == "ranger":
            return self.ranger(debut, *reste)
        if genre == "let":
            nom = super().instruction(genre, debut, *reste)
            # Un tableau ne reçoit un nom que là où il est écrit.
            if est_tableau(self.visibles[nom][0]) and reste[1][-1][0] != "tableau":
                raise Erreur("N405", debut)
            return nom
        if genre == "print":
            if est_tableau(self.type_de(reste[0])):
                raise Erreur("N405", debut)
            return None
        super().instruction(genre, debut, *reste)
        if genre == "affecter" and est_tableau(self.visibles[reste[0]][0]):
            raise Erreur("N405", debut)
        return None

    def ranger(self, debut, nom, debut_indice, indice, valeur):
        if nom in self.fonctions:
            raise Erreur("N406", debut)
        if nom not in self.visibles:
            raise Erreur("N401", debut)
        type_, modifiable = self.visibles[nom]
        if not modifiable:
            raise Erreur("N404", debut)
        if not est_tableau(type_):
            raise Erreur("N405", debut)
        self.exiger(ENTIER, self.type_de(indice), debut_indice)
        self.exiger(type_[1], self.type_de(valeur), debut)

    def composer(self, types, genre, mot, debut, *reste):
        if genre == "tableau":
            elements, nombre = reste
            self.declarations += len(elements) if nombre is None else nombre
            if self.declarations > PLACES:
                raise Erreur("N403", debut)
            premier = None
            for place, calcul in elements:
                type_ = self.type_de(calcul)
                if est_tableau(type_) or type_ != (premier or type_):
                    raise Erreur("N405", place)
                premier = type_
            types.append(tableau_de(premier))
        elif genre == "case":
            debut_indice, indice = reste
            obtenu, conteneur = self.type_de(indice), types.pop()
            if not est_tableau(conteneur):
                raise Erreur("N405", debut)
            self.exiger(ENTIER, obtenu, debut_indice)
            types.append(conteneur[1])
        else:
            convient = est_tableau(types[-1]) if mot == "length" else types[-1] == TEXTE
            if not convient:
                raise Erreur("N405", debut)
            types[-1] = ENTIER


class Execution(nova2.Execution):
    """Étape 5. Un tableau est une liste, partagée quand elle est donnée à une fonction."""

    def afficher(self, valeur):
        if isinstance(valeur, str):
            for _ in range((len(valeur.encode("utf-8")) - 1) // 16):
                self.compter()
        super().afficher(valeur)

    def sauter(self, genre, *reste):
        if genre != "ranger":
            return super().sauter(genre, *reste)
        nom, debut_indice, indice, valeur = reste
        self.compter()
        tableau, indice, valeur = self.variables[nom], self.calculer(indice), self.calculer(valeur)
        self.compter()
        self.chercher(tableau, indice, debut_indice)
        tableau[indice] = valeur
        return None

    def composer(self, pile, genre, mot, _, *reste):
        if genre == "tableau":
            elements, nombre = reste
            tableau = []
            for _, calcul in elements:
                valeur = self.calculer(calcul)
                for _ in range(1 if nombre is None else nombre):
                    self.compter()
                    tableau.append(valeur)
            self.compter()
            pile.append(tableau)
        elif genre == "case":
            debut_indice, indice = reste
            indice = self.calculer(indice)
            self.compter()
            pile.append(self.chercher(pile.pop(), indice, debut_indice))
        else:
            self.compter()
            pile.append(len(pile[-1].encode("utf-8")) if mot == "bytes" else len(pile[-1]))
            del pile[-2]

    def chercher(self, tableau, indice, debut):
        if not 0 <= indice < len(tableau):
            self.echouer("N503", debut)
        return tableau[indice]


def controler(texte):
    """Étapes 2 à 4 : fonctions et instructions d'un source valide."""
    fonctions, instructions = Analyse(nova1.decouper(texte, JETON, lire_texte)).programme()
    Controle(fonctions).programme(instructions)
    nova2.controler_appels(fonctions, instructions)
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


class Bibliotheque(nova2.Bibliotheque):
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


def lire_sortie(texte):
    """Colonne « sortie » : \\n est une fin de ligne, \\\\ une barre."""
    return "" if texte == "-" else re.sub(r"\\(.)", lambda lu: "\n" if lu.group(1) == "n" else lu.group(1), texte)


def lire_attendus():
    """Table du corpus : cas -> (résultat, position, sortie, étapes)."""
    table = {}
    for ligne in (CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat, position, sortie, etapes, _ = ligne.split("\t")
        table[cas] = (resultat, position, lire_sortie(sortie), 0 if etapes == "-" else int(etapes))
    return table


def verifier_corpus():
    attendus = lire_attendus()
    ecarts = sum(nova2.comparer(cas, attendu, evaluer((CORPUS / (cas + ".nova")).read_bytes()))
                 for cas, attendu in attendus.items())
    contrat = (CORPUS.parents[1] / "docs" / "NOVA-3.md").read_text(encoding="utf-8")
    exemple = re.search(r"```nova\n(.*?)```", contrat, re.S).group(1)
    ecarts += nova2.comparer("exemple du contrat", exemple,
                             (CORPUS / "exemple-du-contrat.nova").read_text(encoding="utf-8"))
    for oublie in {f.stem for f in CORPUS.glob("*.nova")} ^ set(attendus):
        ecarts += 1
        print("ÉCART", oublie, ": présent dans la table ou le dossier seulement")
    print("Corpus NOVA-3 : %d cas, %d écart(s)." % (len(attendus), ecarts))
    return ecarts


def cas_aux_bornes():
    """(nom, source, budget, résultat attendu). Attentes calculées à la main."""
    plein = BUDGET
    identite = "let t = [0];\nprint(%s0%s);\n"
    taille = "fn f(t: [int], u: [int]) -> int { return t.length + u.length; }\n"
    valeurs = "fn f(%s) -> int { return p0; }\n" % ", ".join("p%d: int" % n for n in range(254))
    phrase = '"%s"' % ("a" * 33)  # trois tranches
    return [
        ("64 crochets l'un dans l'autre", identite % ("t[" * 64, "]" * 64), plein, ("ok", "-", "0\n", 134)),
        ("65 crochets l'un dans l'autre", identite % ("t[" * 65, "]" * 65), plein, ("N305", "2:136", "", 0)),
        ("33 crochets et 32 parenthèses", identite % ("t[(" * 32 + "t[", "]" + ")]" * 32), plein,
         ("N305", "2:104", "", 0)),
        ("64 tableaux l'un dans l'autre", "fn f(t: [int]) -> int { return t[0]; }\nprint(%s7%s);\n"
         % ("f([" * 32, "])" * 32), plein, ("ok", "-", "7\n", 1 + 32 * 7 + 1)),
        ("1 024 places en deux tableaux sans nom", taille + "print(f([1; 1000], [2; 22]));\n", plein,
         ("ok", "-", "1022\n", 1 + 1000 + 1 + 1 + 22 + 1 + 1 + 6 + 1)),
        ("1 025 places en deux tableaux sans nom", taille + "print(f([1; 1000], [2; 23]));\n", plein,
         ("N403", "2:20", "", 0)),
        ("500 tableaux vides", taille + "print(%s);\n" % "+".join(["f([0;0],[0;0])"] * 250), plein,
         ("ok", "-", "0\n", 250 * 11 + 249 + 1)),
        # Le tableau, l'indice, puis les valeurs de l'appel attendent ensemble.
        ("256 valeurs en attente pendant une écriture", valeurs + "let mut t = [0];\nt[0] = f(%s);\nprint(t[0]);\n"
         % ",".join("1" * 254), plein, ("ok", "-", "1\n", 4 + 2 + 254 + 3 + 1 + 4)),
        ("257 valeurs en attente pendant une écriture", valeurs + "let mut t = [0];\nt[0] = 1 + f(%s);\n"
         % ",".join("1" * 254), plein, ("N410", "3:%d" % (12 + 2 * 254), "", 0)),
        ("budget juste suffisant pour un texte", "print(%s);\n" % phrase, 4, ("ok", "-", "a" * 33 + "\n", 4)),
        ("budget épuisé dans un affichage", "print(%s);\n" % phrase, 3, ("B301", "1:1", "", 3)),
        ("budget épuisé dans un remplissage", 'print("a");\nlet t = [1; 100];\n', 50, ("B301", "1:1", "a\n", 50)),
    ]


def verifier_bornes():
    """Cas fabriqués, trop répétitifs pour être stockés, et budgets épuisés."""
    cas = cas_aux_bornes()
    ecarts = sum(nova2.comparer(nom, attendu, evaluer(source.encode("utf-8"), budget))
                 for nom, source, budget, attendu in cas)
    print("Bornes NOVA-3 : %d cas, %d écart(s)." % (len(cas), ecarts))
    return ecarts


def anciens_cas():
    """Cas des corpus précédents avec leur dernière attente : nom -> (résultat, position, sortie, étapes ou None)."""
    anciens = {"nova-0/" + cas: attendu + (None,) for cas, attendu in nova1.lire_attendus(nova0.CORPUS).items()}
    for cas, attendu in nova1.lire_attendus(nova1.CORPUS).items():
        anciens[cas if "/" in cas else "nova-1/" + cas] = attendu + (None,)
    for cas, attendu in nova2.lire_attendus().items():
        anciens[cas if "/" in cas else "nova-2/" + cas] = attendu
    return anciens


def verifier_compatibilite(essais, graine):
    """Un programme accepté par NOVA-2 garde son résultat et ses étapes, même s'il échoue ensuite."""
    ecarts, anciens = 0, anciens_cas()
    for cas, attendu in anciens.items():
        octets = (CORPUS.parent / (cas + ".nova")).read_bytes()
        if attendu[3] is None:
            attendu = attendu[:3] + (nova2.evaluer(octets)[3],)
        ecarts += nova2.comparer(cas, attendu, evaluer(octets))
    alea, acceptes = random.Random(graine), 0
    for numero in range(essais):
        octets = nova2.programme_au_hasard(alea)
        attendu = nova2.evaluer(octets, 500)
        if attendu[0] == "ok" or attendu[0][:2] in ("N5", "B3"):
            acceptes += 1
            ecarts += nova2.comparer("essai %d, graine %d, %r" % (numero, graine, octets), attendu,
                                     evaluer(octets, 500))
    print("Compatibilité NOVA-2 : %d cas inchangés, %d programmes au hasard dont %d valides, %d écart(s)."
          % (len(anciens), essais, acceptes, ecarts))
    return ecarts


class Hasard(nova2.Hasard):
    """Programme NOVA-3 tiré au hasard, avec des textes et des tableaux."""

    BRUIT = nova2.Hasard.BRUIT + ['"', '"a"', '"\\', "\\", "[", "]", "[0]", "[1, 2]", "[0; 3]", ".", ".length", ".bytes",
                                  "text", "[int]", '"é";', "v1[0] = 1;"]
    TEXTES = ["", "a", "b", "été", "oui", "non", "\\\"", "\\\\", "une phrase un peu plus longue", "€"]

    def __init__(self, alea):
        super().__init__(alea)
        self.longueurs = {}  # tableau déclaré -> nombre de cases

    def type_simple(self):
        return self.alea.choice([ENTIER, ENTIER, BOOLEEN, TEXTE])

    def type_de_parametre(self):
        simple = self.type_simple()
        return tableau_de(simple) if self.alea.random() < 0.4 else simple

    @staticmethod
    def ecrire_type(type_):
        mots = {simple: mot for mot, simple in SIMPLES.items()}
        return "[%s]" % mots[type_[1]] if est_tableau(type_) else mots[type_]

    def modifiables(self):
        """Affecter un tableau entier est toujours refusé : c'est rarement utile."""
        return [(nom, type_) for nom, type_ in super().modifiables()
                if not est_tableau(type_) or self.alea.random() < 0.02]

    def ecrire_tableau(self, simple, profondeur):
        """Un tableau entre crochets, et son nombre de cases."""
        alea, nombre = self.alea, self.alea.randint(0, 4)
        if nombre == 0 or alea.random() < 0.3:
            return "[%s; %d]" % (self.calcul(simple, profondeur), nombre), nombre
        return "[%s]" % ", ".join(self.calcul(simple, profondeur) for _ in range(nombre)), nombre

    def indice(self, nom):
        """Le plus souvent dans le tableau."""
        longueur = self.longueurs.get(nom, 1)
        if self.alea.random() < 0.85 and longueur:
            return str(self.alea.randrange(longueur))
        return self.calcul(ENTIER, 1)

    def tableau_visible(self, simple, modifiable=False):
        noms = [nom for nom, type_, mut in self.visibles if type_ == tableau_de(simple) and (mut or not modifiable)]
        return self.alea.choice(noms) if noms else None

    def valeur(self, genre, profondeur):
        alea, tableau = self.alea, None
        if est_tableau(genre):
            nom = self.tableau_visible(genre[1])
            return nom if nom and alea.random() < 0.7 else self.ecrire_tableau(genre[1], profondeur - 1)[0]
        if alea.random() < 0.4:
            tableau = self.tableau_visible(genre)
        if tableau:
            return "%s[%s]" % (tableau, self.indice(tableau))
        if genre == ENTIER and profondeur > 0 and alea.random() < 0.15:
            nom = self.tableau_visible(self.type_simple())
            if nom and alea.random() < 0.6:
                return nom + ".length"
            return self.valeur(TEXTE, profondeur - 1) + alea.choice([".bytes", ".chars"])
        if genre == BOOLEEN and profondeur > 0 and alea.random() < 0.2:
            return "(%s %s %s)" % (self.valeur(TEXTE, profondeur - 1), alea.choice(["==", "!="]),
                                   self.valeur(TEXTE, profondeur - 1))
        if genre != TEXTE:
            return super().valeur(genre, profondeur)
        noms = [nom for nom, type_, _ in self.visibles if type_ == TEXTE]
        possibles = [fonction for fonction in self.appelables if fonction[2] == TEXTE and profondeur > 0]
        if noms and alea.random() < 0.5 or possibles and alea.random() < 0.5:
            if noms and alea.random() < 0.6 or not possibles:
                return alea.choice(noms or ['""'])
            nom, types, _ = alea.choice(possibles)
            return "%s(%s)" % (nom, ", ".join(self.calcul(type_, profondeur - 1) for type_ in types))
        return '"%s"' % alea.choice(self.TEXTES)

    def calcul(self, genre, profondeur):
        if genre in (ENTIER, BOOLEEN):
            return super().calcul(genre, profondeur)
        return self.valeur(genre, profondeur)

    def instruction(self, niveau, boucle):
        alea, choix, simple = self.alea, self.alea.random(), self.type_simple()
        if choix < 0.12:
            (texte, nombre), nom, modifiable = self.ecrire_tableau(simple, 1), self.nommer(), alea.random() < 0.7
            self.visibles.append((nom, tableau_de(simple), modifiable))
            self.longueurs[nom] = nombre
            return "let %s%s = %s;\n" % ("mut " if modifiable else "", nom, texte)
        if choix < 0.24:
            nom = self.tableau_visible(simple, modifiable=True)
            if nom:
                return "%s[%s] = %s;\n" % (nom, self.indice(nom), self.calcul(simple, 2))
        if choix < 0.34:
            texte, nom, modifiable = self.calcul(TEXTE, 2), self.nommer(), alea.random() < 0.5
            self.visibles.append((nom, TEXTE, modifiable))
            return "let %s%s = %s;\n" % ("mut " if modifiable else "", nom, texte)
        if choix < 0.42:
            return self.conclure(TEXTE, niveau)
        return super().instruction(niveau, boucle)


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
            ecarts += nova2.comparer("budget exact, %r" % octets, (code, position, sortie, etapes),
                                     evaluer(octets, etapes))
            court = evaluer(octets, etapes - 1)
            ecarts += nova2.comparer("budget court, %r" % octets, ("B301", etapes - 1, True),
                                     (court[0], court[3], sortie.startswith(court[2])))
    print("Programmes au hasard : %d, graine %d, %d écart(s)." % (essais, graine, ecarts))
    print("Répartition :", ", ".join("%s %d" % compte for compte in sorted(comptes.items())))
    return ecarts


def comparer_moteur(binaire, essais, graine, budget):
    """Compare « nova run » au témoin, avec deux nouveaux programmes pour un ancien."""
    alea = random.Random(graine)
    tirages = (nova1.programme_au_hasard, nova2.programme_au_hasard, *[programme_au_hasard] * 4)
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
    options = argparse.ArgumentParser(description="Témoin indépendant de NOVA-3.")
    options.add_argument("--executer", metavar="FICHIER", help="programme NOVA-3 à essayer")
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
