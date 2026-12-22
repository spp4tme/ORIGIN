"""Témoin NOVA-1 : seconde implémentation du langage, écrite depuis docs/NOVA-1.md seul.

Il vérifie les attentes du corpus, les bornes, puis la compatibilité avec NOVA-0 :
un programme valide doit garder exactement son résultat. Il peut ensuite comparer
le moteur Rust à lui-même. Le témoin NOVA-2 le prolonge. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nova1.py
  py -3 outils/temoin_nova1.py --executer mon-programme.nova
  py -3 outils/temoin_nova1.py --comparer target/release/nova.exe --essais 2000
"""
import argparse
import random
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova0 as nova0
from temoin_nova0 import Erreur, sans_bom, situer

CORPUS = Path(__file__).resolve().parents[1] / "corpus" / "nova-1"
MAXIMUM, MINIMUM = 2**63 - 1, -(2**63)
RESERVES = set("_ break continue else false fn for if import let mut print "
               "return struct true while".split())
JETON = re.compile(r"""
    (?P<blanc>       [ \t]+ | \r?\n )
  | (?P<commentaire> //[^\r\n]* )
  | (?P<entier>      [0-9][0-9A-Za-z_]* )
  | (?P<mot>         [A-Za-z_][0-9A-Za-z_]* )
  | (?P<symbole>     && | \|\| | [<>=!]= | [-+*/%()=;{}<>!] )
""", re.VERBOSE)
TROMPEUR = re.compile("[\x00-\x08\x0a-\x1f\x7f-\x9f\u2028-\u202e\u2066-\u2069]")
# De la priorité la plus faible à la plus forte.
NIVEAUX = [{"||"}, {"&&"}, {"==", "!=", "<", "<=", ">", ">="}, {"+", "-"}, {"*", "/", "%"}]
ENTIER, BOOLEEN = "entier", "booléen"
BUDGET = 10**7


def decouper(texte, motif=JETON):
    """Renvoie des jetons (genre, valeur, début, fin), terminés par « fin »."""
    jetons, i = [], 0
    while i < len(texte):
        trouve = motif.match(texte, i)
        if not trouve:
            raise Erreur("N201", i)
        genre, valeur = trouve.lastgroup, trouve.group()
        if genre == "commentaire":
            trompeur = TROMPEUR.search(texte, i, trouve.end())
            if trompeur:
                raise Erreur("N201", trompeur.start())
        elif genre == "entier":
            if not valeur.isdigit() or (valeur[0] == "0" and valeur != "0"):
                raise Erreur("N202", i)
            if len(valeur) > 19 or int(valeur) > MAXIMUM:
                raise Erreur("N203", i)
        elif genre == "mot" and len(valeur) > 64:
            raise Erreur("N204", i)
        if genre not in ("blanc", "commentaire"):
            jetons.append((genre, valeur, i, trouve.end()))
        i = trouve.end()
    fin = jetons[-1][3] if jetons else 0
    return jetons + [("fin", "", fin, fin)]


class Analyse:
    """Produit des instructions imbriquées. Un calcul est une liste postfixée."""

    def __init__(self, jetons):
        self.jetons, self.i = jetons, 0
        self.blocs = self.boucles = self.parentheses = 0

    def est(self, *valeurs):
        genre, valeur, _, _ = self.jetons[self.i]
        return genre in ("mot", "symbole") and valeur in valeurs

    def avancer(self):
        self.i += 1
        return self.jetons[self.i - 1][2]

    def exiger(self, symbole):
        if not self.est(symbole):
            raise Erreur("N302", self.jetons[self.i - 1][3])
        return self.avancer()

    def declarer(self):
        """Nom que l'on donne à quelque chose, et sa place."""
        genre, nom, debut, _ = self.jetons[self.i]
        if genre != "mot" or nom in RESERVES:
            raise Erreur("N304", debut)
        self.avancer()
        return nom, debut

    def suite(self, fin):
        """Instructions jusqu'à la fin du fichier ou jusqu'à l'accolade fermante."""
        instructions = []
        while not (self.est("}") if fin == "}" else self.jetons[self.i][0] == "fin"):
            if self.jetons[self.i][0] == "fin":
                raise Erreur("N302", self.jetons[self.i - 1][3])
            instructions.append(self.instruction())
        return instructions

    def bloc(self):
        ouverture = self.exiger("{")
        self.blocs += 1
        if self.blocs > 64:
            raise Erreur("N306", ouverture)
        instructions = self.suite("}")
        self.avancer()
        self.blocs -= 1
        return instructions

    def instruction(self):
        genre, mot, debut, _ = self.jetons[self.i]
        if genre == "mot" and mot not in RESERVES:
            self.avancer()
            self.exiger("=")
            return self.terminer("affecter", debut, mot, self.expression())
        if not self.est("let", "print", "if", "while", "break", "continue"):
            raise Erreur("N301", debut)
        if mot in ("break", "continue") and not self.boucles:
            raise Erreur("N307", debut)
        self.avancer()
        if mot == "let":
            modifiable = self.est("mut")
            if modifiable:
                self.avancer()
            nom, debut = self.declarer()
            self.exiger("=")
            return self.terminer("let", debut, nom, self.expression(), modifiable)
        if mot == "print":
            self.exiger("(")
            calcul = self.expression()
            self.exiger(")")
            return self.terminer("print", debut, calcul)
        if mot == "if":
            return self.choix(debut)
        if mot == "while":
            condition = self.expression()
            self.boucles += 1
            corps = self.bloc()
            self.boucles -= 1
            return ("while", debut, condition, corps)
        return self.terminer(mot, debut)

    def terminer(self, *instruction):
        self.exiger(";")
        return instruction

    def choix(self, debut):
        """Une suite de « else if » donne une seule liste de branches."""
        branches, sinon = [(debut, self.expression(), self.bloc())], None
        while self.est("else"):
            self.avancer()
            if not self.est("if"):
                sinon = self.bloc()
                break
            debut = self.avancer()
            branches.append((debut, self.expression(), self.bloc()))
        return ("if", branches[0][0], branches, sinon)

    def expression(self, niveau=0):
        if niveau == len(NIVEAUX):
            return self.facteur()
        calcul = self.expression(niveau + 1)
        while self.est(*NIVEAUX[niveau]):
            operateur = self.jetons[self.i][1]
            debut = self.avancer()
            droite = self.expression(niveau + 1)
            if niveau < 2:  # la partie droite de && et || n'est pas toujours calculée
                calcul.append(("logique", operateur, debut, droite))
            else:
                calcul += droite
                calcul.append(("binaire", operateur, debut))
            if niveau == 2:  # une comparaison ne s'enchaîne pas
                break
        return calcul

    def facteur(self):
        signe = None
        if self.est("-", "!"):
            signe = ("signe", self.jetons[self.i][1], self.avancer())
        genre, valeur, debut, _ = self.jetons[self.i]
        if genre == "entier":
            calcul = [("valeur", int(valeur), debut)]
            self.avancer()
        elif self.est("true", "false"):
            calcul = [("valeur", valeur == "true", debut)]
            self.avancer()
        elif genre == "mot" and valeur not in RESERVES:
            self.avancer()
            calcul = self.nommer(valeur, debut)
        elif self.est("("):
            self.ouvrir()
            calcul = self.expression()
            self.exiger(")")
            self.parentheses -= 1
        else:
            raise Erreur("N303", debut)
        return calcul + [signe] if signe else calcul

    def nommer(self, nom, debut):
        return [("nom", nom, debut)]

    def ouvrir(self):
        self.parentheses += 1
        if self.parentheses > 64:
            raise Erreur("N305", self.jetons[self.i][2])
        self.avancer()


class Controle:
    """Étape 4, noms et types, dans l'ordre du source."""

    def __init__(self):
        self.visibles, self.declarations = {}, 0

    def bloc(self, instructions):
        ouverts = [self.instruction(*instruction) for instruction in instructions]
        for nom in filter(None, ouverts):
            del self.visibles[nom]

    def instruction(self, genre, debut, *reste):
        """Renvoie le nom déclaré par l'instruction, s'il y en a un."""
        if genre == "let":
            nom, calcul, modifiable = reste
            self.declarer(nom, debut)
            self.visibles[nom] = (self.type_de(calcul), modifiable)
            return nom
        if genre == "affecter":
            nom, calcul = reste
            if nom not in self.visibles:
                raise Erreur("N401", debut)
            attendu, modifiable = self.visibles[nom]
            if not modifiable:
                raise Erreur("N404", debut)
            self.exiger(attendu, self.type_de(calcul), debut)
        elif genre == "print":
            self.type_de(reste[0])
        elif genre == "while":
            self.exiger(BOOLEEN, self.type_de(reste[0]), debut)
            self.bloc(reste[1])
        elif genre == "if":
            branches, sinon = reste
            for position, condition, corps in branches:
                self.exiger(BOOLEEN, self.type_de(condition), position)
                self.bloc(corps)
            self.bloc(sinon or [])
        return None

    def declarer(self, nom, debut):
        if nom in self.visibles:
            raise Erreur("N402", debut)
        if self.declarations == 1024:
            raise Erreur("N403", debut)
        self.declarations += 1

    @staticmethod
    def exiger(attendu, obtenu, debut):
        if attendu != obtenu:
            raise Erreur("N405", debut)

    def type_de(self, calcul):
        types = []
        for genre, valeur, debut, *droite in calcul:
            if genre == "valeur":
                types.append(BOOLEEN if isinstance(valeur, bool) else ENTIER)
            elif genre == "nom":
                types.append(self.lire(valeur, debut))
            elif genre == "appel":  # NOVA-2
                types.append(self.appeler(valeur, debut, *droite))
            elif genre == "signe":
                self.exiger(ENTIER if valeur == "-" else BOOLEEN, types[-1], debut)
            elif genre == "logique":
                self.exiger((BOOLEEN, BOOLEEN), (types[-1], self.type_de(droite[0])), debut)
            else:
                second, premier = types.pop(), types.pop()
                attendu = premier if valeur in ("==", "!=") else ENTIER
                self.exiger((attendu, attendu), (premier, second), debut)
                types.append(ENTIER if valeur in "+-*/%" else BOOLEEN)
        return types[0]

    def lire(self, nom, debut):
        if nom not in self.visibles:
            raise Erreur("N401", debut)
        return self.visibles[nom][0]


class Execution:
    """Étape 5. Aucun nom n'en masque un autre : une seule table suffit."""

    def __init__(self, budget):
        self.variables, self.sortie, self.reste = {}, [], budget
        self.boucle = 0  # place du « while » en cours, là où un budget épuisé est signalé

    def echouer(self, code, debut):
        raise Erreur(code, debut, "".join(self.sortie))

    def compter(self):
        """Une étape de plus, avant de faire ce qu'elle compte."""
        if self.reste == 0:
            self.echouer("B301", self.boucle)
        self.reste -= 1

    def bloc(self, instructions):
        """Renvoie « break » ou « continue » si un saut interrompt le bloc."""
        for genre, debut, *reste in instructions:
            saut = None
            if genre in ("let", "affecter"):
                valeur = self.calculer(reste[1])
                self.compter()
                self.variables[reste[0]] = valeur
            elif genre == "print":
                valeur = self.calculer(reste[0])
                self.compter()
                self.sortie.append("%s\n" % (str(valeur).lower() if isinstance(valeur, bool) else valeur))
            elif genre == "if":
                saut = self.choix(*reste)
            elif genre == "while":
                self.boucler(debut, *reste)
            else:
                saut = self.sauter(genre, *reste)
            if saut:
                return saut
        return None

    def sauter(self, genre):
        self.compter()
        return genre

    def choix(self, branches, sinon):
        for numero, (_, condition, corps) in enumerate(branches):
            valeur = self.calculer(condition)
            self.compter()
            if valeur:
                saut = self.bloc(corps)
                if not saut and (numero + 1 < len(branches) or sinon is not None):
                    self.compter()  # passe par-dessus la suite du choix
                return saut
        return self.bloc(sinon or [])

    def boucler(self, debut, condition, corps):
        exterieure, self.boucle = self.boucle, debut
        while True:
            valeur = self.calculer(condition)
            self.compter()
            saut = self.bloc(corps) if valeur else "break"
            if saut == "break":
                break
            if not saut:
                self.compter()  # revient à la condition
        self.boucle = exterieure

    def calculer(self, calcul):
        pile = []
        for genre, valeur, debut, *droite in calcul:
            if genre == "appel":  # NOVA-2
                pile.append(self.appeler(valeur, *droite))
                continue
            self.compter()
            if genre == "valeur":
                pile.append(valeur)
            elif genre == "nom":
                pile.append(self.variables[valeur])
            elif genre == "logique":
                if pile[-1] == (valeur == "&&"):  # la gauche ne suffit pas
                    pile[-1] = self.calculer(droite[0])
            elif genre == "signe":
                pile[-1] = not pile[-1] if valeur == "!" else self.borner(-pile[-1], debut)
            else:
                b, a = pile.pop(), pile.pop()
                pile.append(self.operer(valeur, a, b, debut))
        return pile[0]

    def operer(self, operateur, a, b, debut):
        if operateur in ("/", "%"):
            if b == 0:
                self.echouer("N502", debut)
            quotient = abs(a) // abs(b) * (1 if (a < 0) == (b < 0) else -1)
            return self.borner(quotient, debut) if operateur == "/" else a - b * quotient
        if operateur in ("+", "-", "*"):
            return self.borner({"+": a + b, "-": a - b, "*": a * b}[operateur], debut)
        return {"==": a == b, "!=": a != b, "<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b}[operateur]

    def borner(self, resultat, debut):
        if not MINIMUM <= resultat <= MAXIMUM:
            self.echouer("N501", debut)
        return resultat


def evaluer(octets, budget=BUDGET):
    """Renvoie (résultat, position, sortie) comme dans attendus.tsv."""
    if len(octets) > 65536:
        return "N101", "1:1", ""
    try:
        texte = sans_bom(octets.decode("utf-8"))
    except UnicodeDecodeError as faute:
        valide = sans_bom(octets[:faute.start].decode("utf-8"))
        return "N102", situer(valide, len(valide)), ""
    try:
        instructions = Analyse(decouper(texte)).suite("fin")
        Controle().bloc(instructions)
        execution = Execution(budget)
        execution.bloc(instructions)
        return "ok", "-", "".join(execution.sortie)
    except Erreur as erreur:
        return erreur.code, situer(texte, erreur.indice), erreur.sortie


def lire_attendus(corpus):
    """Table du corpus : cas -> (résultat, position, sortie)."""
    table = {}
    for ligne in (corpus / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat, position, sortie, _ = ligne.split("\t")
        table[cas] = (resultat, position, "" if sortie == "-" else sortie.replace("\\n", "\n"))
    return table


def comparer(nom, attendu, octets):
    obtenu = evaluer(octets)
    if obtenu == attendu:
        return 0
    print("ÉCART %s\n  attendu %r\n  obtenu  %r" % (nom, attendu, obtenu))
    return 1


def verifier_corpus():
    attendus, anciens = lire_attendus(CORPUS), CORPUS.parent
    ecarts = sum(comparer(cas, attendu, ((anciens if "/" in cas else CORPUS) / (cas + ".nova")).read_bytes())
                 for cas, attendu in attendus.items())
    for oublie in {f.stem for f in CORPUS.glob("*.nova")} ^ {cas for cas in attendus if "/" not in cas}:
        ecarts += 1
        print("ÉCART", oublie, ": présent dans la table ou le dossier seulement")
    print("Corpus NOVA-1 : %d cas, %d écart(s)." % (len(attendus), ecarts))
    return ecarts


def verifier_bornes():
    """Cas fabriqués, trop gros ou trop répétitifs pour être stockés."""
    bloc = b"if true { let a = 1; }\n"
    tours = b"let mut i = 0;\nwhile i < 2000 { let x = i; i = x + 1; }\nprint(i);\n"
    longue = b"print(0" + b"+1" * 30000 + b");\n"
    logique = b"print(true" + b"&&true" * 10000 + b");\n"
    profond = b"if true { " * 64 + b"print(" + b"(" * 64 + b"7" + b")" * 64 + b");" + b"}" * 64
    cas = [("64 blocs et 64 parenthèses à la fois", profond, ("ok", "-", "7\n")),
           ("1 024 déclarations", bloc * 1024 + b"print(1);\n", ("ok", "-", "1\n")),
           ("1 025 déclarations", bloc * 1025, ("N403", "1025:15", "")),
           ("déclaration répétée 2 000 fois", tours, ("ok", "-", "2000\n")),
           ("somme de 30 001 termes", longue, ("ok", "-", "30000\n")),
           ("suite de 10 001 booléens", logique, ("ok", "-", "true\n")),
           ("65 536 octets", b"//" + b"a" * 65534, ("ok", "-", "")),
           ("65 537 octets", b"//" + b"a" * 65535, ("N101", "1:1", ""))]
    ecarts = sum(comparer(nom, attendu, octets) for nom, octets, attendu in cas)
    print("Bornes NOVA-1 : %d cas, %d écart(s)." % (len(cas), ecarts))
    return ecarts


def verifier_compatibilite(essais, graine):
    """Un programme accepté par NOVA-0, même s'il échoue ensuite, garde son résultat."""
    changes = {cas.split("/")[1] for cas in lire_attendus(CORPUS) if "/" in cas}
    anciens = lire_attendus(nova0.CORPUS)
    ecarts = sum(comparer("nova-0/" + cas, attendu, (nova0.CORPUS / (cas + ".nova")).read_bytes())
                 for cas, attendu in anciens.items() if cas not in changes)
    for cas in changes:
        if anciens[cas][0] == "ok" or anciens[cas][0].startswith("N5"):
            ecarts += 1
            print("ÉCART nova-0/%s : un programme valide ne doit pas changer" % cas)
    alea, acceptes = random.Random(graine), 0
    for numero in range(essais):
        octets = nova0.programme_au_hasard(alea)
        attendu = nova0.evaluer(octets)
        if attendu[0] == "ok" or attendu[0].startswith("N5"):
            acceptes += 1
            ecarts += comparer("essai %d, graine %d, %r" % (numero, graine, octets), attendu, octets)
    print("Compatibilité NOVA-0 : %d cas inchangés, %d refus modifiés, %d programmes au hasard dont %d valides, "
          "%d écart(s)." % (len(anciens) - len(changes), len(changes), essais, acceptes, ecarts))
    return ecarts


class Hasard:
    """Programme NOVA-1 tiré au hasard, le plus souvent valide. Certaines boucles ne finissent jamais."""

    BRUIT = [*" \n();{}=+-*/%<>!&|0a_é", "let ", "mut ", "if ", "else ", "while ", "break;", "continue;", "true",
             "==", "&&", "//", "v1 = 1;"]

    def __init__(self, alea):
        self.alea, self.noms = alea, 0
        self.visibles = []  # (nom, type, modifiable)

    def nommer(self):
        self.noms += 1
        return "v%d" % self.noms

    def valeur(self, genre, profondeur):
        alea, noms = self.alea, [nom for nom, type_, _ in self.visibles if type_ == genre]
        if profondeur > 0 and alea.random() < 0.3:
            return "(" + self.calcul(genre, profondeur - 1) + ")"
        if noms and alea.random() < 0.7:
            return alea.choice(noms)
        if genre == BOOLEEN:
            return alea.choice(["true", "false"])
        return str(alea.choice([0, 1, 1, 2, 3, 5, 7, 10]) if alea.random() < 0.95 else alea.choice([MAXIMUM, 2**32]))

    def calcul(self, genre, profondeur):
        alea = self.alea
        if profondeur <= 0 or alea.random() < 0.3:
            return ("" if alea.random() < 0.85 else "-" if genre == ENTIER else "!") + self.valeur(genre, profondeur)
        if genre == ENTIER:
            operateur, cote = alea.choice("++--**/%"), lambda: self.calcul(ENTIER, profondeur - 1)
        elif alea.random() < 0.5:
            operateur, cote = alea.choice(sorted(NIVEAUX[2])), lambda: self.calcul(ENTIER, profondeur - 2)
        elif alea.random() < 0.3:
            operateur, cote = alea.choice(["==", "!="]), lambda: self.valeur(BOOLEEN, profondeur - 1)
        else:
            operateur, cote = alea.choice(["&&", "||"]), lambda: self.calcul(BOOLEEN, profondeur - 1)
        espace = alea.choice([" ", " ", "", "\n"])
        return cote() + espace + operateur + espace + cote()

    def bloc(self, niveau, boucle):
        debut = len(self.visibles)
        lignes = [self.instruction(niveau, boucle) for _ in range(self.alea.randint(0, 4 - niveau))]
        del self.visibles[debut:]
        return "{\n" + "".join(lignes) + "}"

    def instruction(self, niveau, boucle):
        alea = self.alea
        choix, genre = alea.random(), alea.choice([ENTIER, ENTIER, BOOLEEN])
        modifiables = [(nom, type_) for nom, type_, modifiable in self.visibles if modifiable]
        if boucle and choix < 0.12:
            return alea.choice(["break;", "continue;"]) + "\n"
        if modifiables and choix < 0.35:
            nom, genre = alea.choice(modifiables)
            return "%s = %s;\n" % (nom, self.calcul(genre, 3))
        if niveau < 3 and choix < 0.5:
            texte = "if %s %s" % (self.calcul(BOOLEEN, 2), self.bloc(niveau + 1, boucle))
            while alea.random() < 0.3:
                texte += " else if %s %s" % (self.calcul(BOOLEEN, 2), self.bloc(niveau + 1, boucle))
            return texte + (" else " + self.bloc(niveau + 1, boucle) if alea.random() < 0.5 else "") + "\n"
        if niveau < 3 and choix < 0.6:
            if alea.random() < 0.2:
                return "while %s %s\n" % (self.calcul(BOOLEEN, 2), self.bloc(niveau + 1, True))
            nom = self.nommer()
            self.visibles.append((nom, ENTIER, True))
            tours, corps = alea.randint(0, 6), self.bloc(niveau + 1, True)[2:]
            return "let mut {0} = 0;\nwhile {0} < {1} {{\n{0} = {0} + 1;\n{2}\n".format(nom, tours, corps)
        if choix < 0.8:
            texte, nom, modifiable = self.calcul(genre, 3), self.nommer(), alea.random() < 0.6
            self.visibles.append((nom, genre, modifiable))
            return "let %s%s = %s;\n" % ("mut " if modifiable else "", nom, texte)
        return self.conclure(genre, niveau)

    def conclure(self, genre, niveau):
        return "print(%s);%s\n" % (self.calcul(genre, 3), self.alea.choice(["", "", " // note"]))

    def texte(self):
        return "".join(self.instruction(0, False) for _ in range(self.alea.randint(1, 7)))

    def programme(self):
        alea, texte = self.alea, self.texte()
        if alea.random() < 0.3:
            for _ in range(alea.randint(1, 2)):
                i = alea.randint(0, len(texte))
                morceau = alea.choice(self.BRUIT)
                texte = texte[:i] + morceau + texte[i + alea.randint(0, 2):]
        return (texte.replace("\n", "\r\n") if alea.random() < 0.1 else texte).encode("utf-8")


def programme_au_hasard(alea):
    return Hasard(alea).programme()


def comparer_moteur(binaire, essais, graine, budget, tirages=(nova0.programme_au_hasard, programme_au_hasard),
                    temoin=evaluer):
    """Compare « nova run » au témoin, sur autant d'anciens programmes que de nouveaux."""
    alea = random.Random(graine)
    programmes = [alea.choice(tirages)(alea) for _ in range(essais)]

    def essayer(numero):
        octets, fichier = programmes[numero], Path(dossier, "essai-%d.nova" % numero)
        fichier.write_bytes(octets)
        attendu = temoin(octets, budget)[:3]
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
    options = argparse.ArgumentParser(description="Témoin indépendant de NOVA-1.")
    options.add_argument("--executer", metavar="FICHIER", help="programme NOVA-1 à essayer")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--budget", type=int, help="nombre d'étapes accordées")
    options.add_argument("--essais", type=int, default=2000)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    if choix.executer:
        budget = BUDGET if choix.budget is None else choix.budget
        code, position, sortie = evaluer(Path(choix.executer).read_bytes(), budget)
        print(sortie, end="")
        if code != "ok":
            print("%s:%s: erreur[%s]" % (choix.executer, position, code), file=sys.stderr)
        return 0 if code == "ok" else 4 if code[:2] in ("N5", "B3") else 1
    ecarts = verifier_corpus() + verifier_bornes() + verifier_compatibilite(choix.essais, choix.graine)
    if choix.comparer:
        ecarts += comparer_moteur(choix.comparer, choix.essais, choix.graine, choix.budget or 2000)
    return 1 if ecarts else 0


if __name__ == "__main__":
    for flux in (sys.stdout, sys.stderr):
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
