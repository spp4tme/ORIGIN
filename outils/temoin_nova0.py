"""Témoin NOVA-0 : seconde implémentation, écrite depuis docs/NOVA-0.md seul.

Elle vérifie les attentes du corpus sans le moteur Rust, puis peut comparer les
deux implémentations sur des programmes tirés au hasard. Elle reste figée sur
NOVA-0. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nova0.py
  py -3 outils/temoin_nova0.py --comparer target/release/nova.exe --essais 2000
"""
import argparse
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

CORPUS = Path(__file__).resolve().parents[1] / "corpus" / "nova-0"
MAXIMUM, MINIMUM = 2**63 - 1, -(2**63)
RESERVES = set("_ break continue else false fn for if import let mut print "
               "return struct true while".split())
PRIORITES = {"+": 1, "-": 1, "*": 2}
JETON = re.compile(r"""
    (?P<blanc>   [ \t]+ | \r?\n )
  | (?P<entier>  [0-9][0-9A-Za-z_]* )
  | (?P<mot>     [A-Za-z_][0-9A-Za-z_]* )
  | (?P<symbole> [-+*()=;] )
""", re.VERBOSE)


class Erreur(Exception):
    def __init__(self, code, indice, sortie=""):
        super().__init__(code)
        self.code, self.indice, self.sortie = code, indice, sortie


def situer(texte, indice):
    debut_de_ligne = texte.rfind("\n", 0, indice) + 1
    return "%d:%d" % (texte.count("\n", 0, indice) + 1, indice - debut_de_ligne + 1)


def sans_bom(texte):
    return texte[1:] if texte.startswith("\ufeff") else texte


def decouper(texte):
    """Renvoie des jetons (genre, valeur, début, fin), terminés par « fin »."""
    jetons, i = [], 0
    while i < len(texte):
        trouve = JETON.match(texte, i)
        if not trouve:
            raise Erreur("N201", i)
        genre, valeur = trouve.lastgroup, trouve.group()
        if genre == "entier":
            if not valeur.isdigit() or (valeur[0] == "0" and valeur != "0"):
                raise Erreur("N202", i)
            if len(valeur) > 19 or int(valeur) > MAXIMUM:
                raise Erreur("N203", i)
        if genre == "mot" and len(valeur) > 64:
            raise Erreur("N204", i)
        if genre != "blanc":
            jetons.append((genre, valeur, i, trouve.end()))
        i = trouve.end()
    fin = jetons[-1][3] if jetons else 0
    return jetons + [("fin", "", fin, fin)]


class Analyse:
    """Produit des instructions (genre, nom, début, calcul postfixé)."""

    def __init__(self, jetons):
        self.jetons, self.i = jetons, 0

    def est(self, symbole):
        return self.jetons[self.i][:2] == ("symbole", symbole)

    def insertion(self):
        return self.jetons[self.i - 1][3]

    def exiger(self, symbole):
        if not self.est(symbole):
            raise Erreur("N302", self.insertion())
        self.i += 1

    def programme(self):
        instructions = []
        while self.jetons[self.i][0] != "fin":
            genre, mot, debut, _ = self.jetons[self.i]
            if genre != "mot" or mot not in ("let", "print"):
                raise Erreur("N301", debut)
            self.i += 1
            nom = None
            if mot == "let":
                genre, nom, debut, _ = self.jetons[self.i]
                if genre != "mot" or nom in RESERVES:
                    raise Erreur("N304", debut)
                self.i += 1
                self.exiger("=")
                calcul = self.expression()
            else:
                self.exiger("(")
                calcul = self.expression()
                self.exiger(")")
            self.exiger(";")
            instructions.append((mot, nom, debut, calcul))
        return instructions

    def expression(self):
        """Gare de triage : opérateurs en attente dans une pile."""
        calcul, pile, ouvertes, attend_operande = [], [], 0, True
        while True:
            genre, valeur, debut, _ = self.jetons[self.i]
            if attend_operande:
                if genre == "entier":
                    calcul.append(("valeur", int(valeur), debut))
                    attend_operande = False
                elif genre == "mot" and valeur not in RESERVES:
                    calcul.append(("nom", valeur, debut))
                    attend_operande = False
                elif self.est("("):
                    ouvertes += 1
                    if ouvertes > 64:
                        raise Erreur("N305", debut)
                    pile.append(("(", debut))
                else:
                    raise Erreur("N303", debut)
            elif genre == "symbole" and valeur in PRIORITES:
                while pile and PRIORITES.get(pile[-1][0], 0) >= PRIORITES[valeur]:
                    calcul.append(("operation",) + pile.pop())
                pile.append((valeur, debut))
                attend_operande = True
            elif ouvertes and self.est(")"):
                while pile[-1][0] != "(":
                    calcul.append(("operation",) + pile.pop())
                pile.pop()
                ouvertes -= 1
            elif ouvertes:
                raise Erreur("N302", self.insertion())
            else:
                return calcul + [("operation",) + x for x in reversed(pile)]
            self.i += 1


def controler_noms(instructions):
    connus = set()
    for mot, nom, debut, calcul in instructions:
        if mot == "let":
            if nom in connus:
                raise Erreur("N402", debut)
            if len(connus) == 1024:
                raise Erreur("N403", debut)
        for genre, valeur, ou in calcul:
            if genre == "nom" and valeur not in connus:
                raise Erreur("N401", ou)
        if mot == "let":
            connus.add(nom)


def executer(instructions):
    sortie, variables = "", {}
    for mot, nom, _, calcul in instructions:
        pile = []
        for genre, valeur, ou in calcul:
            if genre == "valeur":
                pile.append(valeur)
            elif genre == "nom":
                pile.append(variables[valeur])
            else:
                droite, gauche = pile.pop(), pile.pop()
                resultat = {"+": gauche + droite, "-": gauche - droite,
                            "*": gauche * droite}[valeur]
                if not MINIMUM <= resultat <= MAXIMUM:
                    raise Erreur("N501", ou, sortie)
                pile.append(resultat)
        if mot == "let":
            variables[nom] = pile.pop()
        else:
            sortie += "%d\n" % pile.pop()
    return sortie


def evaluer(octets):
    """Renvoie (résultat, position, sortie) comme dans attendus.tsv."""
    if len(octets) > 65536:
        return "N101", "1:1", ""
    try:
        texte = sans_bom(octets.decode("utf-8"))
    except UnicodeDecodeError as faute:
        valide = sans_bom(octets[:faute.start].decode("utf-8"))
        return "N102", situer(valide, len(valide)), ""
    try:
        instructions = Analyse(decouper(texte)).programme()
        controler_noms(instructions)
        return "ok", "-", executer(instructions)
    except Erreur as erreur:
        return erreur.code, situer(texte, erreur.indice), erreur.sortie


def verifier_corpus():
    lignes = (CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]
    ecarts, vus = 0, set()
    for ligne in lignes:
        cas, resultat, position, sortie, _ = ligne.split("\t")
        vus.add(cas)
        sortie = "" if sortie == "-" else sortie.replace("\\n", "\n")
        obtenu = evaluer((CORPUS / (cas + ".nova")).read_bytes())
        if obtenu != (resultat, position, sortie):
            ecarts += 1
            print("ÉCART %s\n  attendu %r\n  obtenu  %r"
                  % (cas, (resultat, position, sortie), obtenu))
    for oublie in {f.stem for f in CORPUS.glob("*.nova")} ^ vus:
        ecarts += 1
        print("ÉCART", oublie, ": présent dans la table ou le dossier seulement")
    print("Corpus NOVA-0 :", len(lignes), "cas,", ecarts, "écart(s).")
    return ecarts


def programme_au_hasard(alea):
    valeurs = [0, 1, 2, 7, 42, 2**31, 2**32, MAXIMUM // 2, MAXIMUM - 1, MAXIMUM]
    noms = ["a", "b", "tours", "x1", "_y"]
    declares = []

    def expression(profondeur):
        if profondeur == 0 or alea.random() < 0.35:
            if declares and alea.random() < 0.5:
                return alea.choice(declares)
            if alea.random() < 0.04:
                return alea.choice(noms)
            return str(alea.choice(valeurs[:5] if alea.random() < 0.8 else valeurs))
        if alea.random() < 0.3:
            return "(" + expression(profondeur - 1) + ")"
        espace = alea.choice(["", " ", " ", "\t", "\n", "\r\n"])
        return (expression(profondeur - 1) + espace + alea.choice("+-*") + espace
                + expression(profondeur - 1))

    texte = ""
    for _ in range(alea.randint(0, 6)):
        if alea.random() < 0.5:
            nouveaux = [n for n in noms if n not in declares]
            nom = alea.choice(nouveaux if nouveaux and alea.random() < 0.9 else noms)
            texte += "let %s = %s;" % (nom, expression(alea.randint(0, 4)))
            declares.append(nom)
        else:
            texte += "print(%s);" % expression(alea.randint(0, 4))
        texte += alea.choice(["\n", "\n", "\r\n", " ", ""])
    if alea.random() < 0.6:
        for _ in range(alea.randint(1, 3)):
            i = alea.randint(0, len(texte))
            morceau = alea.choice(list(" \t\n\r();=+-*/$09aZ_é") + ["let ", "print", "if"])
            texte = texte[:i] + morceau + texte[i + alea.randint(0, 2):]
    octets = texte.encode("utf-8")
    if alea.random() < 0.05:
        octets = b"\xef\xbb\xbf" + octets
    if octets and alea.random() < 0.03:
        i = alea.randrange(len(octets))
        octets = octets[:i] + b"\xff" + octets[i:]
    return octets


def lancer(binaire, *arguments):
    """Lance nova. Renvoie (code d'erreur, position, sortie, code de retour)."""
    # Windows ne trouve pas « target/release/nova.exe » sans le chemin complet.
    proc = subprocess.run([str(Path(binaire).resolve()), *map(str, arguments)], capture_output=True,
                          timeout=20, check=False)
    code, position = ("illisible", "-") if proc.stderr else ("ok", "-")
    trouve = re.match(rb".*:(\+\d+|\d+:\d+): erreur\[([NB]\d+)\]: ", proc.stderr)
    if trouve:
        position, code = (groupe.decode() for groupe in trouve.groups())
    return code, position, proc.stdout.decode("utf-8", "replace"), proc.returncode


def comparer(binaire, essais, graine):
    alea, ecarts, comptes = random.Random(graine), 0, {}
    with tempfile.TemporaryDirectory() as dossier:
        fichier = Path(dossier) / "essai.nova"
        for numero in range(essais):
            octets = programme_au_hasard(alea)
            fichier.write_bytes(octets)
            attendu = evaluer(octets)
            attendu += (0 if attendu[0] == "ok" else 4 if attendu[0][1] == "5" else 1,)
            obtenu = lancer(binaire, "run", fichier)
            comptes[attendu[0]] = comptes.get(attendu[0], 0) + 1
            if obtenu != attendu:
                ecarts += 1
                print("ÉCART essai %d, graine %d\n  source  %r\n  témoin  %r\n  moteur  %r"
                      % (numero, graine, octets, attendu, obtenu))
                if ecarts == 5:
                    break
    print("Comparaison : %d programmes, graine %d, %d écart(s)." % (essais, graine, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant de NOVA-0.")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--essais", type=int, default=500)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    ecarts = verifier_corpus()
    if choix.comparer:
        ecarts += comparer(choix.comparer, choix.essais, choix.graine)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
