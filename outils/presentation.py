"""Vérifie « nova fmt » avec le témoin NOVA-4, qui a ses propres jetons.

Tous les programmes du corpus sont présentés, puis des programmes au hasard dont les espaces, les
fins de ligne et les commentaires ont été bousculés. Chaque fois, les éléments, les commentaires,
les affichages et les étapes doivent rester les mêmes. Contrat : docs/PRESENTER.md. Python 3.8+,
bibliothèque standard.

  py -3 outils/presentation.py --moteur target/release/nova.exe
"""
import argparse
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova1 as nova1
import temoin_nova2 as nova2
import temoin_nova3 as nova3
import temoin_nova4 as nova4
from temoin_nova0 import Erreur, sans_bom

RACINE = Path(__file__).resolve().parents[1]
BUDGET = 3000  # assez pour comparer deux exécutions, sans attendre les boucles sans fin
COMMENTAIRES = ("// été 😀", "//", "//// ; } {", "// \"texte\" // encore  ")


def refuser(octets):
    """Code et place si ce fichier seul ne respecte pas la grammaire, sinon None."""
    projet = nova4.Projet(nova4.aucun)
    try:
        projet.charger(octets)
    except Erreur as erreur:
        # Le témoin suit ensuite les imports : ce n'est plus l'affaire de ce fichier.
        return None if erreur.code[:2] == "N7" else (erreur.code, projet.situer(erreur.indice))
    return None


def separer(texte):
    """Jetons (genre, valeur, début, fin) et commentaires (« // », texte, début, fin), dans l'ordre."""
    jetons, suite, passe = nova1.decouper(texte, nova3.JETON, nova3.lire_texte), [], 0
    for jeton in jetons:
        fin = len(texte) if jeton[0] == "fin" else jeton[2]
        suite += [("//", trouve.group(), passe + trouve.start(), passe + trouve.end())
                  for trouve in re.finditer(r"//[^\r\n]*", texte[passe:fin])]
        suite.append(jeton)
        passe = jeton[3]
    return suite[:-1]


def executer(octets, lire):
    """Résultat, sortie et étapes. Une erreur est désignée par le rang de l'élément où elle tombe."""
    resultat, position, sortie, etapes = nova4.evaluer(octets, lire, BUDGET)
    if re.fullmatch(r"\d+:\d+", position):  # 1:1, budget épuisé hors d'une boucle, reste au rang 0
        texte = sans_bom(octets.decode("utf-8"))
        ligne, colonne = map(int, position.split(":"))
        place = sum(len(une) + 1 for une in texte.split("\n")[:ligne - 1]) + colonne - 1
        position = sum(fin <= place for _, _, _, fin in separer(texte))
    return resultat, position, sortie, etapes


def critiquer(texte):
    """Ce que la présentation ne doit jamais laisser."""
    fautes, precedente, dedans = [], "", {fin for genre, _, _, fin in separer(texte) if genre == "//"}
    place = 0
    for ligne in texte.split("\n")[:-1]:
        place += len(ligne) + 1
        retrait = len(ligne) - len(ligne.lstrip(" "))
        if ligne != ligne.rstrip() and place - 1 not in dedans:
            fautes.append("espaces en fin de ligne : %r" % ligne)
        if retrait % 4 or ligne[retrait:retrait + 1] in ("\t", "\r"):
            fautes.append("retrait : %r" % ligne)
        if not ligne and (not precedente or precedente.endswith("{")) or not precedente and ligne.strip() == "}":
            fautes.append("ligne vide en trop avant %r" % ligne)
        precedente = ligne
    if texte and (not texte.endswith("\n") or texte.endswith("\n\n")):
        fautes.append("fin de fichier")
    return fautes + ["CR ou marque d'ordre"] * ("\r" in texte or "\ufeff" in texte)


class Essai:
    def __init__(self, moteur, racine):
        self.moteur, self.racine = str(Path(moteur).resolve()), Path(racine)

    def presenter(self, octets, nom, *options):
        """Code de retour, sortie et erreurs. Le fichier donné ne doit pas changer."""
        fichier = self.racine / (nom + ".nova")
        fichier.write_bytes(octets)
        proc = subprocess.run([self.moteur, "fmt", *options, str(fichier)], capture_output=True, timeout=20, check=False)
        assert fichier.read_bytes() == octets, "le fichier donné a changé"
        return proc.returncode, proc.stdout, proc.stderr.decode("utf-8")

    def verifier(self, nom, octets, lire=nova4.aucun):
        """Fautes de la présentation de ce fichier, et le texte obtenu."""
        code, sortie, erreur = self.presenter(octets, nom)
        refus = refuser(octets)
        if refus:
            attendu = ".nova:%s: erreur[%s]: " % (refus[1], refus[0])
            juste = code == 1 and not sortie and attendu in erreur
            return [] if juste else ["%s attendu, code %d, %r" % (attendu, code, erreur)], None
        if code or erreur:
            return ["code %d, %r" % (code, erreur)], None
        texte = sortie.decode("utf-8")
        avant, apres = ([un[:2] for un in separer(contenu)] for contenu in (sans_bom(octets.decode("utf-8")), texte))
        fautes = critiquer(texte) + ["éléments ou commentaires différents"] * (avant != apres)
        if not fautes and executer(octets, lire) != executer(sortie, lire):
            fautes.append("%r devient %r" % (executer(octets, lire), executer(sortie, lire)))
        # Le résultat est déjà bien présenté, et le source ne l'est que s'il est identique.
        if self.presenter(sortie, nom, "--check")[0] != 0:
            fautes.append("un second passage changerait le résultat")
        if (self.presenter(octets, nom, "--check")[0] == 0) != (octets == sortie):
            fautes.append("--check se trompe")
        return fautes, texte


def annoncer(titre, resultats):
    """Bilan de ces couples (nom, fautes)."""
    ecarts = 0
    for nom, fautes in resultats:
        ecarts += bool(fautes)
        if fautes:
            print("ÉCART %s : %s" % (nom, " ; ".join(fautes)[:600]))
    print("%s, %d écart(s)." % (titre, ecarts))
    return ecarts


def verifier_corpus(essai, ensemble):
    fichiers = sorted(chemin for chemin in nova4.CORPUS.parent.rglob("*.nova") if chemin.is_file())
    lectures = {fichier: nova4.lire_dans(fichier.parent) for fichier in fichiers}
    resultats = list(ensemble.map(lambda rang: essai.verifier("corpus %d" % rang, fichiers[rang].read_bytes(),
                                                              lectures[fichiers[rang]]), range(len(fichiers))))
    refuses = sum(texte is None for _, texte in resultats)
    return annoncer("Corpus : %d fichiers, dont %d refusés" % (len(fichiers), refuses),
                    [(fichier.relative_to(RACINE), fautes) for fichier, (fautes, _) in zip(fichiers, resultats)])


def verifier_exemples(essai):
    """Écrits à la main, ils sont déjà bien présentés. Remis sur une seule ligne, ils retrouvent leur forme."""
    resultats, exemples = [], sorted((RACINE / "examples").rglob("*.nova"))
    for fichier in exemples:
        octets = fichier.read_bytes()
        texte = octets.decode("utf-8")
        elements = separer(texte)
        fautes = [] if essai.presenter(octets, "exemple", "--check")[0] == 0 else ["présentation à revoir"]
        sans = list(texte)
        for genre, _, debut, fin in elements:
            if genre == "//":
                sans[debut:fin] = " " * (fin - debut)
        attendu = "".join(ligne.rstrip() + "\n" for ligne in "".join(sans).split("\n") if ligne.strip())
        serre = " ".join(texte[debut:fin] for genre, _, debut, fin in elements if genre != "//")
        if essai.presenter(serre.encode("utf-8"), "exemple")[1].decode("utf-8") != attendu:
            fautes.append("forme différente une fois remis sur une ligne")
        resultats.append((fichier.name, fautes))
    return annoncer("Exemples : %d fichiers écrits à la main" % len(exemples), resultats)


def bousculer(alea, texte):
    """Mêmes éléments, avec d'autres espaces, d'autres lignes et des commentaires de plus."""
    morceaux, precedent = [alea.choice(["", "\ufeff", "\n\n  ", "// tête\n"])], ""
    for genre, _, debut, fin in separer(texte):
        ecrit = texte[debut:fin]
        entre = alea.choice(["", " ", " ", "   ", "\t", "\n", "\r\n", "\n\n\n", " " + alea.choice(COMMENTAIRES) + "\n",
                             "\n\t" + alea.choice(COMMENTAIRES) + "\r\n"])
        if precedent.startswith("//") and "\n" not in entre:
            entre = "\n"
        if not entre and [un[1] for un in separer_sans_erreur(precedent + ecrit)] != [
                un[1] for un in separer_sans_erreur(precedent + " " + ecrit)]:
            entre = " "
        morceaux += [entre, ecrit]
        precedent = ecrit
    return "".join(morceaux + [alea.choice(["", "\n", "\r\n\r\n", " // fin", "\n// fin"])])


def separer_sans_erreur(texte):
    try:
        return separer(texte)
    except Erreur as erreur:
        return [("erreur", erreur.code)]


def verifier_hasard(essai, ensemble, nombre, graine):
    alea, programmes = random.Random(graine), []
    while len(programmes) < nombre:
        octets = alea.choice((nova1, nova2, nova3)).programme_au_hasard(alea)
        if not refuser(octets):
            programmes.append(bousculer(alea, sans_bom(octets.decode("utf-8"))).encode("utf-8"))
    assert not any(map(refuser, programmes)), "un programme bousculé doit rester correct"
    resultats = ensemble.map(lambda rang: essai.verifier("hasard %d" % rang, programmes[rang]), range(nombre))
    return annoncer("Programmes bousculés : %d, graine %d" % (nombre, graine),
                    [("essai %d %r" % (rang, programmes[rang][:200]), fautes)
                     for rang, (fautes, _) in enumerate(resultats)])


def main():
    options = argparse.ArgumentParser(description="Vérifie la présentation des sources.")
    options.add_argument("--moteur", metavar="BINAIRE", required=True, help="exécutable nova")
    options.add_argument("--essais", type=int, default=300)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    with tempfile.TemporaryDirectory() as racine, ThreadPoolExecutor(8) as ensemble:
        essai = Essai(choix.moteur, racine)
        ecarts = verifier_corpus(essai, ensemble) + verifier_exemples(essai)
        ecarts += verifier_hasard(essai, ensemble, choix.essais, choix.graine)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
