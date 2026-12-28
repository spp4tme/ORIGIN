"""Rejoue le corpus de l'édition moderne de NOVA, corpus/next.

Chaque cas donne un source, ce qu'il lit et ce qu'il doit répondre. Les réponses sont écrites à
la main, sans l'aide du moteur. Sans exécutable, les cas passent par le banc invité : voir
outils/invite.py. Python 3.8+, bibliothèque standard.

  py -3 outils/next.py                                banc invité
  py -3 outils/next.py --moteur target/release/nova   exécutable de ce PC
  py -3 outils/next.py --cas chaine                   seulement les cas dont le nom contient ce mot
"""
import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

import invite

CORPUS = invite.RACINE / "corpus" / "next"
PRINCIPAL = "principal.nova"


class Cas(NamedTuple):
    nom: str
    intention: str
    sections: dict  # titre : texte

    @property
    def fichiers(self):
        """Le source et ses modules. Le premier passage à la ligne après un titre n'en fait pas partie."""
        fichiers = {PRINCIPAL: self.sections["source"].encode("utf-8")}
        for titre, texte in self.sections.items():
            if titre.startswith("module "):
                fichiers[titre[7:]] = texte.encode("utf-8")
        return fichiers

    @property
    def code(self):
        if "erreurs" in self.sections:
            return 1
        return 4 if "arret" in self.sections else int(self.sections.get("code", "0"))


def lire_corpus(mot=""):
    cas = []
    for fichier in sorted(CORPUS.glob("*.txt")):
        for bloc in re.split(r"^=== ", fichier.read_text(encoding="utf-8"), flags=re.M)[1:]:
            titre, corps = bloc.split("\n", 1)
            nom, _, intention = titre.partition(" | ")
            morceaux = re.split(r"^--- (.*)\n", corps, flags=re.M)
            sections = {"source": morceaux[0], **dict(zip(morceaux[1::2], morceaux[2::2]))}
            if mot in nom:
                cas.append(Cas(nom, intention, sections))
    noms = [un.nom for un in cas]
    doubles = {nom for nom in noms if noms.count(nom) > 1}
    if doubles:
        raise SystemExit("cas écrits deux fois : " + ", ".join(sorted(doubles)))
    return cas


def situer(message):
    """« principal.nova:3:5: erreur[N405]: … » donne « N405 3:5 ». Un module garde son nom."""
    trouves = re.findall(r"^(.+?):(\d+):(\d+): erreur\[(\w+)\]", message, flags=re.M)
    lieux = []
    for chemin, ligne, colonne, code in trouves:
        module = "" if chemin == PRINCIPAL else chemin.replace("\\", "/") + " "
        lieux.append("%s%s %s:%s" % (module, code, ligne, colonne))
    return lieux


def juger(cas, code, sortie, erreur):
    """Écarts entre la réponse et l'attente."""
    ecarts = []
    if code != cas.code:
        ecarts.append("code %d au lieu de %d" % (code, cas.code))
    attendue = cas.sections.get("sortie", "")
    if sortie != attendue:
        ecarts.append("sortie %r au lieu de %r" % (sortie, attendue))
    lieux = (cas.sections.get("erreurs", "") + cas.sections.get("arret", "")).splitlines()
    if situer(erreur) != lieux:
        ecarts.append("erreurs %s au lieu de %s" % (situer(erreur), lieux))
    if not lieux and erreur != cas.sections.get("avertissements", ""):
        ecarts.append("sortie d'erreur %r" % erreur[:300])
    return ecarts


def par_le_banc(cas):
    demandes = [invite.Demande(["run", PRINCIPAL] + un.sections.get("arguments", "").splitlines(),
                               un.fichiers, un.sections.get("entree", "").encode("utf-8")) for un in cas]
    for reponse in invite.executer(demandes, delai=300):
        yield reponse.code, reponse.texte, reponse.message


def par_un_executable(cas, moteur):
    for un in cas:
        with tempfile.TemporaryDirectory() as dossier:
            for nom, contenu in un.fichiers.items():
                fichier = Path(dossier) / nom
                fichier.parent.mkdir(parents=True, exist_ok=True)
                fichier.write_bytes(contenu)
            arguments = un.sections.get("arguments", "").splitlines()
            proc = subprocess.run([str(moteur), "run", PRINCIPAL] + arguments, cwd=dossier, timeout=60,
                                  input=un.sections.get("entree", "").encode("utf-8"), capture_output=True, check=False)
            yield proc.returncode, proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8")


def main():
    options = argparse.ArgumentParser(description="Rejoue le corpus de l'édition moderne.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable à éprouver, sinon le banc invité")
    options.add_argument("--cas", default="", metavar="MOT", help="seulement les cas dont le nom contient ce mot")
    choix = options.parse_args()
    cas = lire_corpus(choix.cas)
    if not cas:
        raise SystemExit("aucun cas")
    moteur = choix.moteur.resolve() if choix.moteur else None
    reponses = par_un_executable(cas, moteur) if moteur else par_le_banc(cas)
    fautes = 0
    try:
        for un, reponse in zip(cas, reponses):
            ecarts = juger(un, *reponse)
            if ecarts:
                fautes += 1
                print("%s (%s) : %s" % (un.nom, un.intention, " ; ".join(ecarts)))
                if reponse[2]:
                    print("    " + reponse[2].rstrip().replace("\n", "\n    "))
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    print("Corpus de l'édition moderne : %d cas, %d écart(s)." % (len(cas), fautes))
    return 1 if fautes else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
