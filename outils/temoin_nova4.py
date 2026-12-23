"""Témoin NOVA-4 : les programmes en plusieurs fichiers, écrits depuis docs/NOVA-4.md seul.

Il prolonge le témoin NOVA-3. Il vérifie les attentes du corpus, les bornes, la recherche des
fichiers sur le disque, puis la compatibilité avec NOVA-3. Un programme en plusieurs fichiers
doit aussi se comporter comme un seul fichier qui contient toutes ses fonctions. Il peut
ensuite comparer le moteur Rust à lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nova4.py
  py -3 outils/temoin_nova4.py --executer mon-programme.nova
  py -3 outils/temoin_nova4.py --comparer target/release/nova.exe --essais 2000
"""
import argparse
import os
import random
import re
import stat
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import temoin_nova1 as nova1
import temoin_nova2 as nova2
import temoin_nova3 as nova3
from temoin_nova0 import Erreur, sans_bom, situer
from temoin_nova1 import BUDGET, RESERVES

CORPUS = nova1.CORPUS.parent / "nova-4"
PRINCIPAL = "principal.nova"
MODULES_MAX, OCTETS_MAX, CHEMIN_MAX = 64, 65536, 128
SUBSTITUT = 0x20000000  # Windows : ce point de renvoi en remplace un autre, lien ou jonction


class Import(NamedTuple):
    chemin: str
    debut: int
    nom: str  # celui du module dans ce fichier
    debut_du_nom: int


class Fichier(NamedTuple):
    chemin: str
    imports: list
    fonctions: list
    suite: int  # place où finissent les fonctions, et où commencent les instructions
    instructions: list


class Analyse(nova3.Analyse):
    """L'appel d'un module porte le couple (module, fonction), et une place de plus : celle du module."""

    def programme(self):
        imports = []
        while self.est("import"):
            self.avancer()
            noms = [self.declarer()]
            while self.est("."):
                self.avancer()
                noms.append(self.declarer())
            self.exiger(";")
            imports.append(Import("/".join(nom for nom, _ in noms) + ".nova", noms[0][1], *noms[-1]))
        fonctions, instructions = super().programme()
        return imports, fonctions, self.debut, instructions

    def suite(self, fin):
        if fin == "fin":
            self.debut = self.jetons[self.i][2]
        return super().suite(fin)

    def instruction(self):
        if self.est("import"):
            raise Erreur("N307", self.jetons[self.i][2])
        return super().instruction()

    def nommer(self, nom, debut):
        point, suivant, ouverture = (self.jetons[self.i:] + [("fin", "", 0, 0)] * 2)[:3]
        qualifie = point[:2] == ("symbole", ".") and suivant[0] == "mot" and suivant[1] not in RESERVES
        if not qualifie or ouverture[:2] != ("symbole", "("):
            return super().nommer(nom, debut)
        self.avancer()
        fonction, place = self.declarer()
        [(genre, _, _, arguments)] = super().nommer(fonction, place)
        return [(genre, (nom, fonction), place, arguments, debut)]


class Projet:
    """Suit les imports depuis le fichier principal. `lire` donne les octets d'un module, ou None.

    Les places de tous les fichiers se suivent, dans l'ordre de lecture : un nombre suffit à
    désigner un caractère.
    """

    def __init__(self, lire):
        self.lire, self.fichiers, self.textes = lire, [], []
        self.connus, self.en_cours, self.octets = {}, [], 0

    def charger(self, octets, chemin=PRINCIPAL):
        if len(octets) > OCTETS_MAX:
            self.textes.append((chemin, 0, ""))
            raise Erreur("N101", 0)
        self.reconnaitre(chemin, 0)
        self.ajouter(chemin, octets)

    def ajouter(self, chemin, octets, debut=None):
        """Analyse un fichier, puis suit ses imports. `debut` est la place de l'import."""
        self.octets += len(octets)
        if self.octets > OCTETS_MAX:
            raise Erreur("N704", debut)
        base = self.textes[-1][1] + len(self.textes[-1][2]) + 1 if self.textes else 0
        try:
            texte = sans_bom(octets.decode("utf-8"))
        except UnicodeDecodeError as faute:
            texte = sans_bom(octets[:faute.start].decode("utf-8"))
            self.textes.append((chemin, base, texte))
            raise Erreur("N102", base + len(texte))
        self.textes.append((chemin, base, texte))
        try:
            jetons = nova1.decouper(texte, nova3.JETON, nova3.lire_texte)
        except Erreur as erreur:
            raise Erreur(erreur.code, base + erreur.indice)
        fichier = Fichier(chemin, *Analyse([(genre, valeur, base + un, base + deux)
                                            for genre, valeur, un, deux in jetons]).programme())
        if fichier.instructions and debut is not None:
            raise Erreur("N703", fichier.suite)
        self.fichiers.append(fichier)
        self.en_cours.append(chemin)
        for demande in fichier.imports:
            self.importer(demande.chemin, demande.debut)
        self.en_cours.remove(chemin)

    def importer(self, chemin, debut):
        if len(chemin) > CHEMIN_MAX:
            raise Erreur("N704", debut)
        self.reconnaitre(chemin, debut)
        if chemin in self.en_cours:
            raise Erreur("N702", debut)
        if chemin in {fichier.chemin for fichier in self.fichiers}:
            return
        if len(self.fichiers) > MODULES_MAX:  # le fichier principal n'est pas un module
            raise Erreur("N704", debut)
        octets = self.lire(chemin)
        if octets is None:
            raise Erreur("N701", debut)
        self.ajouter(chemin, octets, debut)

    def reconnaitre(self, chemin, debut):
        """Refuse un fichier ou un dossier qui n'est connu qu'avec d'autres majuscules."""
        noms = chemin.split("/")
        for nombre in range(1, len(noms) + 1):
            partie = "/".join(noms[:nombre])
            if self.connus.setdefault(partie.lower(), partie) != partie:
                raise Erreur("N701", debut)

    def situer(self, indice):
        """Ligne et colonne, précédées du fichier si c'est un module."""
        rang = max(rang for rang, (_, base, _) in enumerate(self.textes) if base <= indice)
        chemin, base, texte = self.textes[rang]
        return (chemin + ":" if rang else "") + situer(texte, indice - base)


class Controle(nova3.Controle):
    """Étape 4, un fichier après l'autre. Les places se comptent ensemble."""

    def __init__(self, fichiers):
        super().__init__([])
        self.fichiers = {fichier.chemin: fichier for fichier in fichiers}
        self.cibles = {}  # place d'un appel -> (chemin, fonction)
        for fichier in fichiers:
            pris = set()
            for nom, debut in ([(demande.nom, demande.debut_du_nom) for demande in fichier.imports]
                               + [(fonction.nom, fonction.debut) for fonction in fichier.fonctions]):
                if nom in pris:
                    raise Erreur("N402", debut)
                pris.add(nom)

    def tout(self):
        for fichier in self.fichiers.values():
            self.entrer(fichier)
            for fonction in fichier.fonctions:
                self.corps(fonction)
        principal = next(iter(self.fichiers.values()))
        self.entrer(principal)
        self.bloc(principal.instructions)

    def entrer(self, fichier):
        self.fichier = fichier
        self.modules = {demande.nom: self.fichiers[demande.chemin] for demande in fichier.imports}
        # Un module prend son nom comme une fonction : ni déclaré, ni lu, ni modifié.
        self.fonctions = {**{fonction.nom: fonction for fonction in fichier.fonctions}, **self.modules}

    def trouver(self, nom, debut, debut_du_module=None):
        fichier = self.fichier
        if debut_du_module is None:
            if nom in self.modules:
                raise Erreur("N406", debut)
            fonction = super().trouver(nom, debut)
        else:
            module, nom = nom
            if module not in self.modules:
                raise Erreur("N406" if module in self.visibles or module in self.fonctions else "N401",
                             debut_du_module)
            fichier = self.modules[module]
            fonction = next((une for une in fichier.fonctions if une.nom == nom), None)
            if fonction is None:
                raise Erreur("N401", debut)
        self.cibles[debut] = (fichier.chemin, nom)
        return fonction


def relier(noeud, cibles):
    """Le même arbre, où chaque appel porte le chemin et le nom de sa fonction."""
    if isinstance(noeud, list):
        return [relier(element, cibles) for element in noeud]
    if not isinstance(noeud, tuple):
        return noeud
    if noeud[:1] == ("appel",):
        _, _, debut, arguments = noeud[:4]
        return "appel", cibles[debut], debut, relier(arguments, cibles)
    return tuple(relier(element, cibles) for element in noeud)


def controler(fichiers):
    """Fin de l'étape 4 : fonctions, nommées par leur chemin et leur nom, puis instructions."""
    controle = Controle(fichiers)
    controle.tout()
    fonctions = [fonction._replace(nom=(fichier.chemin, fonction.nom), corps=relier(fonction.corps, controle.cibles))
                 for fichier in fichiers for fonction in fichier.fonctions]
    instructions = relier(fichiers[0].instructions, controle.cibles)
    nova2.controler_appels(fonctions, instructions)
    return fonctions, instructions


def aucun(_):
    """Lecture d'un programme sans module."""


def evaluer(octets, lire=aucun, budget=BUDGET, chemin=PRINCIPAL):
    """Renvoie (résultat, position, sortie, étapes) comme dans attendus.tsv."""
    projet, execution = Projet(lire), nova3.Execution(budget)
    try:
        projet.charger(octets, chemin)
        fonctions, instructions = controler(projet.fichiers)
        execution = nova3.Execution(budget, fonctions)
        execution.bloc(instructions)
        return "ok", "-", "".join(execution.sortie), budget - execution.reste
    except Erreur as erreur:
        return erreur.code, projet.situer(erreur.indice), erreur.sortie, budget - execution.reste


def lire_dans(racine):
    """Recherche d'un module sur le disque : mêmes majuscules, aucun lien."""
    def convient(dossier, nom, est_du_genre):
        if nom not in os.listdir(dossier):
            return False
        etat = os.lstat(os.path.join(dossier, nom))
        renvoi = getattr(etat, "st_reparse_tag", 0) & SUBSTITUT
        return est_du_genre(etat.st_mode) and not renvoi

    def lire(chemin):
        *dossiers, fichier = chemin.split("/")
        dossier = str(racine)
        try:
            for nom in dossiers:
                if not convient(dossier, nom, stat.S_ISDIR):
                    return None
                dossier = os.path.join(dossier, nom)
            return Path(dossier, fichier).read_bytes() if convient(dossier, fichier, stat.S_ISREG) else None
        except OSError:
            return None
    return lire


def evaluer_fichier(fichier, budget=BUDGET):
    """Programme sur le disque. Sa racine est son dossier."""
    fichier = Path(fichier)
    return evaluer(fichier.read_bytes(), lire_dans(fichier.parent), budget, fichier.name)


def evaluer_textes(fichiers, budget=BUDGET):
    """Programme décrit par un dictionnaire, chemin -> source."""
    octets = {chemin: source.encode("utf-8") for chemin, source in fichiers.items()}
    return evaluer(octets[PRINCIPAL], octets.get, budget)


def lire_attendus():
    """Table du corpus : cas -> (résultat, position, sortie, étapes)."""
    table = {}
    for ligne in (CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat, position, sortie, etapes, _ = ligne.split("\t")
        table[cas] = (resultat, position, nova3.lire_sortie(sortie), 0 if etapes == "-" else int(etapes))
    return table


def verifier_corpus():
    attendus = lire_attendus()
    ecarts = sum(nova2.comparer(cas, attendu, evaluer_fichier(CORPUS / cas / PRINCIPAL)) for cas, attendu in attendus.items())
    contrat = (CORPUS.parents[1] / "docs" / "NOVA-4.md").read_text(encoding="utf-8")
    exemples = re.findall(r"```nova\n(.*?)```", contrat, re.S)
    fichiers = [(CORPUS / "exemple-du-contrat" / nom).read_text(encoding="utf-8")
                for nom in (PRINCIPAL, "calculs/vagues.nova")]
    ecarts += nova2.comparer("exemple du contrat", exemples, fichiers)
    for oublie in {f.name for f in CORPUS.iterdir() if f.is_dir()} ^ set(attendus):
        ecarts += 1
        print("ÉCART", oublie, ": présent dans la table ou le dossier seulement")
    print("Corpus NOVA-4 : %d cas, %d écart(s)." % (len(attendus), ecarts))
    return ecarts


def suite_de_modules(nombre):
    """m1 importe m2, qui importe m3. Chaque fonction ajoute 1 à la suivante."""
    fichiers = {PRINCIPAL: "import m1;\nprint(m1.f(0));\n"}
    for n in range(1, nombre):
        fichiers["m%d.nova" % n] = ("import m%d;\nfn f(n: int) -> int { return m%d.f(n) + 1; }\n" % (n + 1, n + 1))
    fichiers["m%d.nova" % nombre] = "fn f(n: int) -> int { return n + 1; }\n"
    return fichiers


def cas_aux_bornes():
    """(nom, fichiers, budget, résultat attendu). Attentes calculées à la main."""
    plein, un = BUDGET, "fn f(n: int) -> int { return n; }\n"
    importe = "import a;\nprint(a.f(1));\n"
    reste = OCTETS_MAX - len(importe) - len(un)
    long = "import %s;\nprint(1);\n"
    # Un chemin de 128 octets : 61 noms d'une lettre, chacun suivi d'une barre, puis « b.nova ».
    juste = ".".join("a" * 61) + ".b"
    large = "fn f(%s) -> int { return p0; }\n" % ", ".join("p%d: int" % n for n in range(255))
    paires = "".join("fn f%d(a: int, b: int) -> int { return a; }\n" % n for n in range(256))
    sans_fin = {PRINCIPAL: "import a;\nprint(1);\nprint(a.f());\n",
                "a.nova": "fn f() -> int {\n    while true { }\n    return 1;\n}\n"}
    appele = {PRINCIPAL: "import a;\nlet mut n = 0;\nwhile true { n = a.f(n); }\n",
              "a.nova": "fn f(n: int) -> int { return n + 1; }\n"}
    return [
        ("64 modules à la suite", suite_de_modules(64), plein, ("ok", "-", "64\n", 322)),
        ("65 modules à la suite", suite_de_modules(65), plein, ("N704", "m64.nova:1:8", "", 0)),
        ("64 modules côte à côte", {PRINCIPAL: "".join("import m%d;\n" % n for n in range(64)) + "print(m63.f(5));\n",
                                    **{"m%d.nova" % n: un for n in range(64)}}, plein, ("ok", "-", "5\n", 5)),
        ("65 modules côte à côte", {PRINCIPAL: "".join("import m%d;\n" % n for n in range(65)),
                                    **{"m%d.nova" % n: un for n in range(65)}}, plein, ("N704", "65:8", "", 0)),
        ("65 536 octets en tout", {PRINCIPAL: importe, "a.nova": un + "/" * reste}, plein, ("ok", "-", "1\n", 5)),
        ("65 537 octets en tout", {PRINCIPAL: importe, "a.nova": un + "/" * (reste + 1)}, plein,
         ("N704", "1:8", "", 0)),
        ("chemin de 128 octets", {PRINCIPAL: long % juste, juste.replace(".", "/") + ".nova": ""}, plein,
         ("ok", "-", "1\n", 2)),
        ("chemin de 129 octets", {PRINCIPAL: long % (juste + "b"), juste.replace(".", "/") + "b.nova": ""}, plein,
         ("N704", "1:8", "", 0)),
        ("deux fichiers aux majuscules près", {PRINCIPAL: "import d.a;\nimport d.A;\n", "d/a.nova": "", "d/A.nova": ""},
         plein, ("N701", "2:8", "", 0)),
        ("deux dossiers aux majuscules près", {PRINCIPAL: "import d.a;\nimport D.b;\n", "d/a.nova": "", "D/b.nova": ""},
         plein, ("N701", "2:8", "", 0)),
        ("les majuscules du fichier principal", {PRINCIPAL: "import Principal;\n", "Principal.nova": ""}, plein,
         ("N701", "1:8", "", 0)),
        ("1 024 places dans deux fichiers", {PRINCIPAL: "import a;\nlet t = [7; 511];\nprint(a.f0(1, 2) + t[510]);\n",
                                             "a.nova": paires}, plein, ("ok", "-", "8\n", 1 + 511 + 1 + 1 + 5 + 3 + 1 + 1)),
        ("1 025 places dans deux fichiers", {PRINCIPAL: "import a;\nlet t = [7; 512];\n", "a.nova": paires}, plein,
         ("N403", "2:9", "", 0)),
        ("256 valeurs en attente dans deux fichiers",
         {PRINCIPAL: "import a;\nprint(1 + a.f(%s));\n" % ",".join("1" * 255), "a.nova": large}, plein,
         ("ok", "-", "2\n", 1 + 255 + 1 + 2 + 1 + 1)),
        ("257 valeurs en attente dans deux fichiers",
         {PRINCIPAL: "import a;\nprint(1 + (1 + a.f(%s)));\n" % ",".join("1" * 255), "a.nova": large}, plein,
         ("N410", "2:%d" % (20 + 2 * 254), "", 0)),
        ("budget épuisé dans la boucle d'un module", sans_fin, 100, ("B301", "a.nova:2:5", "1\n", 100)),
        # Une étape pour 0, une pour let, puis par tour : true, while, n, appel, n, 1, +, return, affectation, fin.
        ("budget épuisé dans un module sans boucle", appele, 1007, ("B301", "3:1", "", 1007)),
    ]


def verifier_bornes():
    """Cas fabriqués, trop répétitifs pour être stockés ou impossibles à ranger sous Windows."""
    cas = cas_aux_bornes()
    ecarts = sum(nova2.comparer(nom, attendu, evaluer_textes(fichiers, budget))
                 for nom, fichiers, budget, attendu in cas)
    print("Bornes NOVA-4 : %d cas, %d écart(s)." % (len(cas), ecarts))
    return ecarts


def lier(lien, dossier):
    """Lien vers un dossier. Sous Windows, une jonction, qui ne demande aucun droit."""
    if os.name == "nt":
        subprocess.run(["cmd", "/c", "mklink", "/J", str(lien), str(dossier)], check=True, capture_output=True)
    else:
        os.symlink(dossier, lien, target_is_directory=True)


def verifier_disque():
    """Ce qu'un corpus ne peut pas contenir : un lien. La racine elle-même peut en être un."""
    ecarts = 0
    with tempfile.TemporaryDirectory() as racine:
        projet, ailleurs = Path(racine, "projet é"), Path(racine, "ailleurs")
        projet.mkdir()
        ailleurs.mkdir()
        (ailleurs / "a.nova").write_text("fn f() -> int { return 1; }\n", encoding="utf-8")
        (projet / PRINCIPAL).write_text("import d.a;\nprint(a.f());\n", encoding="utf-8")
        lier(projet / "d", ailleurs)
        ecarts += nova2.comparer("dossier atteint par un lien", ("N701", "1:8", "", 0), evaluer_fichier(projet / PRINCIPAL))
        (projet / "d").rmdir() if os.name == "nt" else (projet / "d").unlink()
        (projet / "d").mkdir()
        (projet / "d" / "a.nova").write_bytes((ailleurs / "a.nova").read_bytes())
        lier(Path(racine, "raccourci"), projet)
        ecarts += nova2.comparer("racine atteinte par un lien", ("ok", "-", "1\n", 4),
                                 evaluer_fichier(Path(racine, "raccourci", PRINCIPAL)))
        # Le lien part avant le dossier, sinon Python 3.8 viderait la cible.
        Path(racine, "raccourci").rmdir() if os.name == "nt" else Path(racine, "raccourci").unlink()
    print("Recherche sur le disque : 2 cas, %d écart(s)." % ecarts)
    return ecarts


def verifier_compatibilite(essais, graine):
    """Un programme NOVA-3 garde son résultat et ses étapes. Aucun refus des corpus ne change."""
    ecarts, anciens = 0, nova3.anciens_cas()
    anciens.update({"nova-3/" + cas: attendu for cas, attendu in nova3.lire_attendus().items()})
    for cas, attendu in anciens.items():
        octets = (CORPUS.parent / (cas + ".nova")).read_bytes()
        if attendu[3] is None:
            attendu = attendu[:3] + (nova2.evaluer(octets)[3],)
        ecarts += nova2.comparer(cas, attendu, evaluer(octets))
    alea, acceptes = random.Random(graine), 0
    for numero in range(essais):
        octets = nova3.programme_au_hasard(alea)
        attendu = nova3.evaluer(octets, 500)
        if attendu[0] == "ok" or attendu[0][:2] in ("N5", "B3"):
            acceptes += 1
            ecarts += nova2.comparer("essai %d, graine %d, %r" % (numero, graine, octets), attendu,
                                     evaluer(octets, {}.get, 500))
    print("Compatibilité NOVA-3 : %d cas inchangés, %d programmes au hasard dont %d valides, %d écart(s)."
          % (len(anciens), essais, acceptes, ecarts))
    return ecarts


class Hasard(nova3.Hasard):
    """Programme tiré au hasard, le plus souvent en plusieurs fichiers."""

    BRUIT = nova3.Hasard.BRUIT + ["import ", "import m0;", "import d.m1;", "m0.", ".f0(", "m1.f0()", "."]

    def fichier(self, demandes, venues, principal):
        """Texte d'un fichier et signatures de ses fonctions. `venues` : celles des modules importés."""
        alea, fonctions, textes = self.alea, [], []
        for numero in range(alea.randint(0, 3)):
            types = [self.type_de_parametre() for _ in range(alea.randint(0, 3))]
            fonctions.append(("f%d" % numero, types, self.type_simple()))
        for numero, fonction in enumerate(fonctions):
            self.appelables = venues + (fonctions if alea.random() < 0.02 else fonctions[:numero])
            textes.append(self.fonction(*fonction))
        alea.shuffle(textes)
        self.visibles, self.resultat, self.appelables = [], None, venues + fonctions
        suite = nova1.Hasard.texte(self) if principal or alea.random() < 0.01 else ""
        entete = "".join("import %s;%s" % (demande, alea.choice(["\n", "\n", " // module\n"])) for demande in demandes)
        return entete + "".join(textes) + suite, fonctions

    def projet(self):
        """Chemin -> octets. Un module n'importe que les précédents, sauf exception."""
        alea, modules, fichiers = self.alea, [], {}
        nombre = alea.randint(0, 4)
        for numero in range(nombre + 1):
            principal = numero == nombre
            choisis = [module for module in modules if alea.random() < (0.8 if principal else 0.4)]
            demandes = [demande for demande, _ in choisis]
            venues = [("%s.%s" % (demande.split(".")[-1], nom), types, resultat)
                      for demande, fonctions in choisis for nom, types, resultat in fonctions]
            if alea.random() < 0.03:
                demandes.append(alea.choice(["absent", "m0", "m1", "d.m2", "M0", "D.m1", "principal"]))
            texte, fonctions = self.fichier(demandes, venues, principal)
            nom = "principal" if principal else alea.choice(["", "", "d.", "d.e."]) + "m%d" % numero
            abime = self.abimer(texte) if alea.random() < 0.3 else texte.encode("utf-8")
            fichiers[nom.replace(".", "/") + ".nova"] = abime
            modules.append((nom, fonctions))
        return fichiers


def projet_au_hasard(alea):
    return Hasard(alea).projet()


def reunir(fichiers):
    """Les mêmes fonctions dans un seul fichier, chacune précédée du nom de son module."""
    projet = Projet(fichiers.get)
    projet.charger(fichiers[PRINCIPAL])
    fonctions, instructions = [], []
    for fichier, (_, base, texte) in zip(projet.fichiers, projet.textes):
        propres = {fonction.nom for fonction in fichier.fonctions}
        modules = {demande.nom: demande.chemin for demande in fichier.imports}
        jetons, rang = nova1.decouper(texte, nova3.JETON, nova3.lire_texte), 0
        while jetons[rang][1] == "import":
            rang = 1 + next(n for n in range(rang, len(jetons)) if jetons[n][1] == ";")
        while jetons[rang][0] != "fin":
            genre, valeur, debut, fin = jetons[rang]
            voisins = [jeton[1] for jeton in jetons[rang + 1:rang + 4]]
            mot = texte[debut:fin]
            if genre == "mot" and valeur in modules:
                mot, rang = unir(modules[valeur], voisins[1]), rang + 2
            elif genre == "mot" and valeur in propres and voisins[0] == "(":
                mot = unir(fichier.chemin, valeur)
            (instructions if base + debut >= fichier.suite else fonctions).append(mot)
            rang += 1
    return " ".join(fonctions + instructions).encode("utf-8")


def unir(chemin, fonction):
    return "%s_%s" % (chemin[:-len(".nova")].replace("/", "_"), fonction)


def verifier_reunion(essais, graine):
    """Un programme en plusieurs fichiers se comporte comme un seul fichier qui a toutes ses fonctions."""
    alea, ecarts, valides, comptes = random.Random(graine), 0, 0, {}
    for _ in range(essais):
        fichiers = projet_au_hasard(alea)
        obtenu = evaluer(fichiers[PRINCIPAL], fichiers.get, 2000)
        comptes[obtenu[0]] = comptes.get(obtenu[0], 0) + 1
        if len(fichiers) > 1 and (obtenu[0] == "ok" or obtenu[0][:2] in ("N5", "B3")):
            valides += 1
            code, _, sortie, etapes = nova3.evaluer(reunir(fichiers), 2000)
            ecarts += nova2.comparer("réunion, %r" % fichiers, (code, sortie, etapes), (obtenu[0], *obtenu[2:]))
    print("Fichiers réunis : %d projets, graine %d, dont %d valides en plusieurs fichiers, %d écart(s)."
          % (essais, graine, valides, ecarts))
    print("Répartition :", ", ".join("%s %d" % compte for compte in sorted(comptes.items())))
    return ecarts


def interpreter(proc, dossier):
    """Renvoie (code d'erreur, position, sortie, code de retour) d'une commande nova sur un projet."""
    erreur = proc.stderr.decode("utf-8", "replace")
    code, position = ("illisible", "-") if erreur else ("ok", "-")
    trouve = re.match(r"(.*?):(\d+:\d+): erreur\[([NB]\d+)\]: ", erreur)
    if trouve:
        chemin, position, code = trouve.groups()
        chemin = os.path.relpath(chemin, dossier).replace(os.sep, "/")
        position = position if chemin == PRINCIPAL else chemin + ":" + position
    return code, position, proc.stdout.decode("utf-8", "replace"), proc.returncode


def ecrire(fichiers, dossier):
    for chemin, octets in fichiers.items():
        cible = Path(dossier, chemin)
        cible.parent.mkdir(parents=True, exist_ok=True)
        cible.write_bytes(octets)


def comparer_moteur(binaire, essais, graine, budget):
    """Compare « nova run » au témoin, avec deux projets pour un programme d'un seul fichier."""
    alea = random.Random(graine)
    anciens = (nova1.programme_au_hasard, nova2.programme_au_hasard, nova3.programme_au_hasard)
    projets = [projet_au_hasard(alea) if alea.random() < 0.67 else {PRINCIPAL: alea.choice(anciens)(alea)}
               for _ in range(essais)]

    def essayer(numero):
        dossier = Path(racine, "essai-%d" % numero)
        ecrire(projets[numero], dossier)
        proc = subprocess.run([str(Path(binaire).resolve()), "run", "--budget", str(budget), str(dossier / PRINCIPAL)],
                              capture_output=True, timeout=20, check=False)
        attendu = evaluer_fichier(dossier / PRINCIPAL, budget)[:3]
        attendu += (0 if attendu[0] == "ok" else 4 if attendu[0][:2] in ("N5", "B3") else 1,)
        return attendu, interpreter(proc, dossier)

    ecarts, comptes = 0, {}
    with tempfile.TemporaryDirectory() as racine, ThreadPoolExecutor(4) as ensemble:
        for numero, (attendu, obtenu) in enumerate(ensemble.map(essayer, range(essais))):
            comptes[attendu[0]] = comptes.get(attendu[0], 0) + 1
            if obtenu != attendu:
                ecarts += 1
                if ecarts <= 5:
                    print("ÉCART essai %d, graine %d\n  sources %r\n  témoin  %r\n  moteur  %r"
                          % (numero, graine, projets[numero], attendu, obtenu))
    print("Comparaison : %d programmes, graine %d, budget %d, %d écart(s)." % (essais, graine, budget, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant de NOVA-4.")
    options.add_argument("--executer", metavar="FICHIER", help="programme NOVA-4 à essayer")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--budget", type=int, help="nombre d'étapes accordées")
    options.add_argument("--essais", type=int, default=2000)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    if choix.executer:
        budget = BUDGET if choix.budget is None else choix.budget
        code, position, sortie, _ = evaluer_fichier(choix.executer, budget)
        print(sortie, end="")
        if code != "ok":
            print("%s:%s: erreur[%s]" % (choix.executer, position, code), file=sys.stderr)
        return 0 if code == "ok" else 4 if code[:2] in ("N5", "B3") else 1
    ecarts = verifier_corpus() + verifier_bornes() + verifier_disque()
    ecarts += verifier_compatibilite(choix.essais, choix.graine) + verifier_reunion(choix.essais, choix.graine)
    if choix.comparer:
        ecarts += comparer_moteur(choix.comparer, choix.essais, choix.graine,
                                  2000 if choix.budget is None else choix.budget)
    return 1 if ecarts else 0


if __name__ == "__main__":
    for flux in (sys.stdout, sys.stderr):
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
