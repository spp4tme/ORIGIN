"""Écrit des programmes modernes au hasard et compare les moteurs entre eux.

Chaque programme respecte docs/NOVA-NEXT.md : il doit être accepté. Il peut finir par une faute,
qui doit alors être la même partout, au même endroit, après les mêmes affichages. Sont comparés
l'interpréteur, l'exécutable, l'exécutable « --simple », et le source remis en forme par nova fmt.
Aucun programme ne lit un fichier ni n'ouvre une connexion.

  py -3 outils/hasard.py --graine 7 --nombre 60            banc invité, voir outils/invite.py
  py -3 outils/hasard.py --moteur target/release/nova      vrais processus
  py -3 outils/hasard.py --graine 7 --montrer 12           écrit ce programme

Un écart est réduit tout seul : les lignes inutiles sont retirées tant qu'il demeure.
Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

import invite
import natif

SOURCE = "principal.nova"
ENTIER, VRAI, TEXTE, LISTE, FORME, PEUT = "int", "bool", "text", "list of int", "Part", "maybe of int"
TYPES = (ENTIER, VRAI, TEXTE, LISTE, FORME)
FORMES = """shape Part
    count int
    name text
    items list of int
end

choice Move
    still
    step size int
    jump from int, label text
end

n int : noted gives int
    "vu {n}" : show
    give n
end

move Move : length gives int
    inspect move
        case still
            give 0
        case step size
            give size
        case jump from, label
            give from + label.chars
    end
end

state items list of int : grow n int gives nothing
    when items.length < 12
        items : add n
    end
end
"""


class Auteur:
    """Écrit un programme. Les tailles restent petites et chaque boucle finit."""

    def __init__(self, alea):
        self.alea, self.noms, self.regles = alea, 0, []
        self.variables, self.boucles, self.lignes, self.retrait = [], 0, [], 0

    def nom(self, debut):
        self.noms += 1
        return "%s%d" % (debut, self.noms)

    def une_sur(self, combien):
        return self.alea.randrange(combien) == 0

    def variable(self, sorte, est_libre=False):
        connues = [nom for nom, une, libre in self.variables if une == sorte and (libre or not est_libre)]
        return self.alea.choice(connues) if connues else None

    # --- Calculs ---

    def calcul(self, sorte, fond):
        connue = self.variable(sorte)
        if connue and self.une_sur(3):
            return connue
        return {ENTIER: self.entier, VRAI: self.vrai, TEXTE: self.texte, LISTE: self.liste,
                FORME: self.forme, PEUT: self.peut}[sorte](fond)

    def action(self, sorte, fond, recu=ENTIER):
        """Action écrite sur place, qui reçoit un entier."""
        nom = self.nom("n")
        self.variables.append((nom, recu, False))
        corps = self.calcul(sorte, fond)
        self.variables.pop()
        return "(%s gives %s)" % (nom, corps)

    def entier(self, fond):
        if fond <= 0:
            return self.alea.choice(("0", "1", "2", "3", "-1", "7", "12", str(self.alea.randrange(-50, 50))))
        un = lambda sorte=ENTIER: self.calcul(sorte, fond - 1)
        genre = self.alea.randrange(17)
        if genre < 4:
            return "(%s %s %s)" % (un(), self.alea.choice("++-*"), un())
        if genre == 4:
            return "(%s %s %s)" % (un(), self.alea.choice("/%"), un() if self.une_sur(2) else self.alea.choice(("2", "3", "-7")))
        if genre == 5:
            return "(%s when %s else %s)" % (un(), un(VRAI), un())
        if genre == 6:
            return "(%s : %s)" % (un(LISTE), self.alea.choice(("sum", "count " + self.action(VRAI, fond - 1))))
        if genre == 7:
            total, nom = self.nom("t"), self.nom("n")
            self.variables += [(total, ENTIER, False), (nom, ENTIER, False)]
            corps = un()
            del self.variables[-2:]
            return "(%s : reduce %s, (%s, %s gives %s))" % (un(LISTE), un(), total, nom, corps)
        if genre == 8:
            return "(%s : otherwise %s)" % (un(PEUT), un())
        if genre == 9:
            return "(%s : %s %s)" % (un(), self.alea.choice(("min", "max", "wrapMultiply", "bitXor")), un())
        if genre == 10:
            return "(%s : noted)" % un()
        if genre == 11:
            return "%s.count" % (self.variable(FORME) or "(%s)" % self.forme(fond - 1))
        if genre == 12:
            liste = self.variable(LISTE)
            return "%s.length" % liste if liste else "0"
        if genre == 13:
            liste = self.variable(LISTE)
            return "%s[%s]" % (liste, un() if self.une_sur(2) else "0") if liste else "4"
        if genre == 14:
            cas = self.alea.choice(("still", "(step (0 + %s))" % un(), "(jump (0 + %s), %s)" % (un(), un(TEXTE))))
            return "(%s : length)" % cas
        if genre == 15 and self.une_sur(2):
            return "9223372036854775807"
        return self.appel(ENTIER, fond) or un()

    def appel(self, sorte, fond):
        choix = [une for une in self.regles if une[2] == sorte]
        if not choix or self.boucles > 1:
            return None
        nom, recues, _ = self.alea.choice(choix)
        premiere, *autres = [self.calcul(une, fond - 1) for une in recues]
        return "(%s : %s%s)" % (premiere, nom, " " + ", ".join(autres) if autres else "")

    def vrai(self, fond):
        if fond <= 0:
            return self.alea.choice(("true", "false"))
        un = lambda sorte=ENTIER: self.calcul(sorte, fond - 1)
        genre = self.alea.randrange(9)
        if genre < 4:
            return "(%s %s %s)" % (un(), self.alea.choice(("<", "<=", ">", ">=", "=", "!=")), un())
        if genre == 4:
            return "(%s %s %s)" % (un(VRAI), self.alea.choice(("and", "or")), un(VRAI))
        if genre == 5:
            return "(not %s)" % un(VRAI)
        if genre == 6:
            return "(%s : %s %s)" % (un(LISTE), self.alea.choice(("any", "all")), self.action(VRAI, fond - 1))
        if genre == 7:
            return "(%s : contains %s)" % (un(LISTE), un())
        sorte = self.alea.choice((TEXTE, LISTE, FORME))
        return "(%s = %s)" % (un(sorte), un(sorte))

    def texte(self, fond):
        if fond <= 0:
            return self.alea.choice(('""', '"a"', '"été"', '"b c"', '"\\{\\}"'))
        un = lambda sorte=ENTIER: self.calcul(sorte, fond - 1)
        genre = self.alea.randrange(7)
        if genre < 2:
            # Dans un texte, une accolade ouvre un calcul, qui a ses propres guillemets.
            return '"<{%s}>"' % un(self.alea.choice(TYPES))
        if genre == 2:
            return "(%s + %s)" % (un(TEXTE), un(TEXTE))
        if genre == 3:
            return "(%s : map %s : joined %s)" % (un(LISTE), self.action(TEXTE, fond - 1), self.alea.choice(('","', '""')))
        if genre == 4:
            return "(%s : %s)" % (un(TEXTE), self.alea.choice(("upper", "trim", 'replace "a", "xy"', "padStart 4")))
        if genre == 5:
            forme = self.variable(FORME)
            return "%s.name" % forme if forme else '"z"'
        return "(%s when %s else %s)" % (un(TEXTE), un(VRAI), un(TEXTE))

    def liste(self, fond):
        if fond <= 0:
            return "[%s]" % ", ".join(self.entier(0) for _ in range(self.alea.randint(1, 4)))
        un = lambda sorte=ENTIER: self.calcul(sorte, fond - 1)
        genre = self.alea.randrange(8)
        if genre < 4:
            etapes = [self.alea.choice(("keep " + self.action(VRAI, fond - 1), "map " + self.action(ENTIER, fond - 1), "map noted"))
                      for _ in range(self.alea.randint(1, 3))]
            depart = "%s to %s" % (self.entier(0), self.alea.randrange(6)) if self.une_sur(3) else un(LISTE)
            return "(%s : %s)" % (depart, " : ".join(etapes))
        if genre == 4:
            return "(%s : %s)" % (un(LISTE), self.alea.choice(("sorted", "reversed")))
        if genre == 5:
            return "(%s + %s)" % (un(LISTE), self.liste(0))
        if genre == 6:
            forme = self.variable(FORME)
            return "%s.items" % forme if forme else self.liste(0)
        return "[%s, %s]" % (un(), un())

    def forme(self, fond):
        forme = self.variable(FORME)
        if forme and fond > 0 and self.une_sur(2):
            return "(%s with count = %s)" % (forme, self.calcul(ENTIER, fond - 1))
        parts = [self.calcul(sorte, fond - 1) for sorte in (ENTIER, TEXTE, LISTE)]
        return "(Part at count = %s, name = %s, items = %s)" % tuple(parts)

    def peut(self, fond):
        genre = self.alea.randrange(3)
        if genre == 0:
            return "(%s : %s)" % (self.calcul(LISTE, fond - 1), self.alea.choice(("first", "last")))
        if genre == 1:
            return "(%s : find %s)" % (self.calcul(LISTE, fond - 1), self.calcul(ENTIER, fond - 1))
        return "(%s : get %s)" % (self.calcul(LISTE, fond - 1), self.calcul(ENTIER, 0))

    # --- Instructions ---

    def ecrire(self, ligne):
        self.lignes.append("    " * self.retrait + ligne)

    def bloc(self, combien, fond):
        connues = len(self.variables)
        self.retrait += 1
        for _ in range(combien):
            self.instruction(fond)
        self.retrait -= 1
        del self.variables[connues:]

    def instruction(self, fond):
        alea = self.alea
        genre = alea.randrange(14)
        if genre < 3:
            sorte, libre, nom = alea.choice(TYPES), self.une_sur(2), self.nom("v")
            valeur = self.calcul(sorte, 2)
            self.ecrire("%s%s %s is %s" % ("state " if libre else "", nom, sorte, valeur))
            self.variables.append((nom, sorte, libre))
        elif genre < 6:
            self.ecrire("%s : show" % self.calcul(alea.choice(TYPES), 2))
        elif genre < 9:
            self.changer()
        elif genre < 11 and fond:
            self.ecrire("when %s" % self.calcul(VRAI, 2))
            self.bloc(alea.randint(1, 3), fond - 1)
            if self.une_sur(2):
                self.ecrire("else")
                self.bloc(alea.randint(1, 2), fond - 1)
            self.ecrire("end")
        elif genre < 13 and fond and self.boucles < 2:
            nom = self.nom("x")
            depart = "0 until %d" % alea.randrange(5) if self.une_sur(2) else self.calcul(LISTE, 1)
            self.ecrire("each %s in %s" % (nom, depart))
            self.variables.append((nom, ENTIER, False))
            self.boucles += 1
            self.bloc(alea.randint(1, 3), fond - 1)
            self.boucles -= 1
            self.variables.pop()
            self.ecrire("end")
        elif fond:
            nom = self.nom("s")
            self.ecrire("inspect %s" % self.peut(1))
            self.retrait += 1
            self.ecrire("case some %s" % nom)
            self.variables.append((nom, ENTIER, False))
            self.bloc(alea.randint(1, 2), fond - 1)
            self.variables.pop()
            self.ecrire("case none")
            self.bloc(1, fond - 1)
            self.retrait -= 1
            self.ecrire("end")

    def changer(self):
        """Change une variable. Un texte ou une liste ne s'ajoute jamais à lui-même : il doublerait."""
        sorte = self.alea.choice((ENTIER, ENTIER, TEXTE, LISTE, LISTE, FORME))
        nom = self.variable(sorte, est_libre=True)
        if not nom:
            return
        simple = self.calcul(ENTIER, 2 if self.boucles == 0 else 1)
        if sorte == ENTIER:
            self.ecrire("%s becomes %s" % (nom, simple))
        elif sorte == TEXTE:
            self.ecrire('%s becomes "{%s};" + %s' % (nom, simple, self.texte(0)))
        elif sorte == LISTE:
            self.ecrire(self.alea.choice((
                "%s : grow %s" % (nom, simple), "%s becomes %s" % (nom, self.liste(0)),
                "when %s.length > 0\n%send" % (nom, "    " * self.retrait) if self.une_sur(9) else "%s[0] becomes %s" % (nom, simple))))
        else:
            self.ecrire(self.alea.choice(("%s.count becomes %s" % (nom, simple), "%s.items : grow %s" % (nom, simple))))

    def programme(self):
        for _ in range(self.alea.randint(1, 3)):
            nom, rendu = self.nom("rule"), self.alea.choice(TYPES)
            recues = [self.alea.choice(TYPES) for _ in range(self.alea.randint(1, 3))]
            noms = [self.nom("p") for _ in recues]
            premiere, *autres = ["%s %s" % couple for couple in zip(noms, recues)]
            self.ecrire("%s : %s%s gives %s" % (premiere, nom, " " + ", ".join(autres) if autres else "", rendu))
            self.variables = [(un, sorte, False) for un, sorte in zip(noms, recues)]
            # Une règle peut être appelée dans une boucle : les siennes comptent pour une de plus.
            self.boucles = 1
            connues = len(self.variables)
            self.retrait = 1
            for _ in range(self.alea.randint(0, 3)):
                self.instruction(1)
            self.ecrire("give %s" % self.calcul(rendu, 2))
            self.retrait, self.boucles = 0, 0
            del self.variables[connues:]
            self.ecrire("end")
            self.ecrire("")
            self.regles.append((nom, recues, rendu))
        self.variables = []
        for _ in range(self.alea.randint(4, 12)):
            self.instruction(2)
        for nom, _, _ in self.variables:
            self.ecrire("%s : show" % nom)
        return "nova next\n\n" + FORMES + "\n" + "\n".join(self.lignes) + "\n"


def ecrire(graine, rang):
    return Auteur(random.Random("%d/%d" % (graine, rang))).programme()


# --- Comparaison ---

def resume(reponse):
    """Ce que le programme montre : code, affichages, première ligne de la faute."""
    return reponse.code, reponse.sortie, reponse.message.split("\n", 1)[0]


def par_le_banc(sources):
    """Pour chaque source : la réponse de référence, puis celle de chaque autre chemin."""
    fichiers = [{SOURCE: source.encode("utf-8")} for source in sources]
    executions = invite.executer([invite.Demande(["run", SOURCE], un) for un in fichiers], delai=600)
    presentes = invite.executer([invite.Demande(["fmt", SOURCE], un) for un in fichiers], delai=600)
    rejoues = invite.executer([invite.Demande(["run", SOURCE], {SOURCE: un.sortie}) for un in presentes], delai=600)
    natives = []
    for options in ([], ["--simple"]):
        produits = invite.executer([invite.Demande(["build", *options, "--rust", "rust", SOURCE], un) for un in fichiers], delai=600)
        acceptes = [rang for rang, produit in enumerate(produits) if not produit.code]
        reponses = [None] * len(sources)
        if acceptes:
            natif.reunir([produits[rang].ecrits for rang in acceptes])
            recues = natif.lancer(natif.compiler("1"), [(place, invite.Demande([], {})) for place in range(len(acceptes))], delai=600)
            for rang, recue in zip(acceptes, recues):
                reponses[rang] = recue
        natives.append(reponses)
    return [(execution, {"natif": un, "natif --simple": autre}, rejoue) for execution, un, autre, rejoue in zip(
        executions, *natives, rejoues)]


def par_un_executable(moteur, sources):
    resultats = []
    for source in sources:
        with tempfile.TemporaryDirectory() as dossier:
            def lancer(*commande):
                proc = subprocess.run(list(commande), cwd=dossier, capture_output=True, timeout=120, check=False)
                return invite.Reponse(proc.returncode, 0, proc.stdout.replace(b"\r\n", b"\n"), proc.stderr, {})
            chemin = Path(dossier) / SOURCE
            chemin.write_text(source, encoding="utf-8", newline="\n")
            execution = lancer(str(moteur), "run", SOURCE)
            natives = {}
            for titre, options in ("natif", []), ("natif --simple", ["--simple"]):
                produit = str(Path(dossier) / ("p" + (".exe" if os.name == "nt" else "")))
                construit = lancer(str(moteur), "build", *options, SOURCE, produit)
                natives[titre] = lancer(produit) if construit.code == 0 else construit
            chemin.write_bytes(lancer(str(moteur), "fmt", SOURCE).sortie)
            resultats.append((execution, natives, lancer(str(moteur), "run", SOURCE)))
    return resultats


FAUTES = []  # vrai pour chaque programme comparé qui finit par une faute


def ecarts(resultat):
    """Chemins qui ne répondent pas comme l'interpréteur."""
    execution, natives, rejoue = resultat
    if execution.code not in (0, 4):
        return ["source refusé : " + execution.message]
    FAUTES.append(execution.code == 4)
    trouves = [titre for titre, une in natives.items() if une is None or resume(une) != resume(execution)]
    # Remis en forme, le source garde son sens. Seule la place d'une faute peut changer.
    if (rejoue.code, rejoue.sortie) != (execution.code, execution.sortie):
        trouves.append("nova fmt")
    return trouves


def comparer(executer, sources):
    try:
        return [ecarts(un) for un in executer(sources)]
    except invite.Panne as panne:
        if len(sources) == 1:
            return [["panne : " + str(panne)]]
        # Un seul programme refusé par rustc empêche les autres : la moitié fautive est cherchée.
        milieu = len(sources) // 2
        return comparer(executer, sources[:milieu]) + comparer(executer, sources[milieu:])


def reduire(executer, source, tours=6):
    """Retire des lignes entières, seules ou par blocs, tant qu'un écart du même genre demeure."""
    lignes, genre = source.split("\n"), comparer(executer, [source])[0][0].split(":")[0]
    for _ in range(tours):
        essais = []
        for debut in range(2, len(lignes)):
            retrait = len(lignes[debut]) - len(lignes[debut].lstrip())
            fin = debut + 1
            while fin < len(lignes) and lignes[debut].strip() and lignes[debut].split(" ")[0] != "" and \
                    lignes[fin].startswith(" " * (retrait + 1)):
                fin += 1
            essais.append(lignes[:debut] + lignes[fin + (fin > debut + 1):])
        gardes = [essai for essai, trouves in zip(essais, comparer(executer, ["\n".join(un) for un in essais]))
                  if trouves and trouves[0].split(":")[0] == genre]
        if not gardes:
            break
        lignes = min(gardes, key=len)
    return "\n".join(lignes)


def main():
    options = argparse.ArgumentParser(description="Compare les moteurs sur des programmes modernes au hasard.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="programmes à écrire, 1 par défaut")
    options.add_argument("--nombre", type=int, default=100, help="combien, 100 par défaut")
    options.add_argument("--montrer", type=int, metavar="RANG", help="écrit seulement ce programme")
    options.add_argument("--reduire", action="store_true", help="cherche le plus petit programme du premier écart")
    choix = options.parse_args()
    if choix.montrer is not None:
        print(ecrire(choix.graine, choix.montrer), end="")
        return 0
    executer = (lambda sources: par_un_executable(choix.moteur.resolve(), sources)) if choix.moteur else par_le_banc
    sources = [ecrire(choix.graine, rang) for rang in range(choix.nombre)]
    try:
        resultats = comparer(executer, sources)
    except (OSError, subprocess.SubprocessError) as panne:
        print("%s : %s" % (type(panne).__name__, panne), file=sys.stderr)
        return 3
    fautifs = [rang for rang, trouves in enumerate(resultats) if trouves]
    for rang in fautifs[:5]:
        print("programme %d : %s" % (rang, " ; ".join(resultats[rang])[:1500]))
    if fautifs and choix.reduire:
        print("--- réduit\n" + reduire(executer, sources[fautifs[0]]))
    print("Graine %d. Programmes au hasard : %d, dont %d finissent par une faute, %d écart(s)." % (
        choix.graine, len(sources), sum(FAUTES), len(fautifs)))
    return 1 if fautifs else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
