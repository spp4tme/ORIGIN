"""Rejoue le corpus de l'édition moderne de NOVA, corpus/next.

Chaque cas donne un source, ce qu'il lit et ce qu'il doit répondre. Les réponses sont écrites à
la main, sans l'aide du moteur. Chaque source accepté est ensuite présenté par « nova fmt » : il
doit alors rester stable et donner les mêmes réponses. Sans exécutable, les cas passent par le
banc invité : voir outils/invite.py. Python 3.8+, bibliothèque standard.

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
    def commande(self):
        return "fmt" if "presente" in self.sections else "run"

    @property
    def demande(self):
        arguments = [self.commande, PRINCIPAL] + self.sections.get("arguments", "").splitlines()
        return invite.Demande(arguments, self.fichiers, self.sections.get("entree", "").encode("utf-8"))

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
    attendue = cas.sections.get("presente", cas.sections.get("sortie", ""))
    if sortie != attendue:
        ecarts.append("sortie %r au lieu de %r" % (sortie, attendue))
    lieux = (cas.sections.get("erreurs", "") + cas.sections.get("arret", "")).splitlines()
    if situer(erreur) != lieux:
        ecarts.append("erreurs %s au lieu de %s" % (situer(erreur), lieux))
    if not lieux and erreur != cas.sections.get("avertissements", ""):
        ecarts.append("sortie d'erreur %r" % erreur[:300])
    return ecarts


def par_le_banc(demandes):
    return [(reponse.code, reponse.texte, reponse.message) for reponse in invite.executer(demandes, delai=300)]


def par_un_executable(moteur):
    def executer(demande):
        with tempfile.TemporaryDirectory() as dossier:
            for nom, contenu in demande.fichiers.items():
                fichier = Path(dossier) / nom
                fichier.parent.mkdir(parents=True, exist_ok=True)
                fichier.write_bytes(contenu)
            proc = subprocess.run([str(moteur)] + demande.arguments, cwd=dossier, timeout=60,
                                  input=demande.entree, capture_output=True, check=False)
            return proc.returncode, proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8")
    return lambda demandes: [executer(demande) for demande in demandes]


def verifier_presentation(cas, executer):
    """Écarts après « nova fmt » : un source présenté ne change plus, et répond comme avant."""
    acceptes = [un for un in cas if un.code != 1]
    presentes = executer([invite.Demande(["fmt", PRINCIPAL], un.fichiers) for un in acceptes])
    demandes = []
    for un, (_, texte, _) in zip(acceptes, presentes):
        fichiers = {**un.fichiers, PRINCIPAL: texte.encode("utf-8")}
        demandes += [invite.Demande(["fmt", "--check", PRINCIPAL], fichiers), un.demande._replace(fichiers=fichiers)]
    reponses = executer(demandes)
    fautes = 0
    for un, presente, stable, rejoue in zip(acceptes, presentes, reponses[::2], reponses[1::2]):
        # Les positions changent avec la présentation, pas les codes.
        codes = [lieu.split()[-2] for lieu in situer(rejoue[2])]
        attendus = [lieu.split()[-2] for lieu in un.sections.get("arret", "").splitlines()]
        attendue = un.sections.get("presente", un.sections.get("sortie", ""))
        if presente[0] or stable[0] or (rejoue[0], rejoue[1], codes) != (un.code, attendue, attendus):
            fautes += 1
            print("présentation de %s : codes %s, %s, %s" % (un.nom, presente[0], stable[0], rejoue[0]))
            print("    " + (presente[2] + stable[2] + rejoue[2]).rstrip().replace("\n", "\n    "))
    print("Présentation : %d sources, %d écart(s)." % (len(acceptes), fautes))
    return fautes


def verifier_machine(cas, executer):
    """Écarts de la machine virtuelle, pour les programmes qu'elle accepte.

    La section « machine » d'un cas dit ce qu'on y attend : « oui », ou les refus.
    """
    acceptes = [un for un in cas if un.code != 1 and "presente" not in un.sections]
    comparaisons = executer([invite.Demande(["compare", PRINCIPAL], un.fichiers) for un in acceptes])
    passes = fautes = 0
    for un, (code, texte, message) in zip(acceptes, comparaisons):
        est_refuse = code == 1 and all(lieu.split()[-2] == "N420" for lieu in situer(message))
        attendu = un.sections.get("machine")
        lignes = un.sections.get("sortie", "").count("\n")
        rapport = "%d ligne%s, " % (lignes, "s" if lignes > 1 else "")
        juste = code == 0 and texte.count(rapport) == 2 and texte.endswith("Même réponse.\n")
        passes += juste
        if attendu == "oui\n" and not juste or attendu not in (None, "oui\n") and situer(message) != attendu.splitlines() \
                or not (juste or est_refuse):
            fautes += 1
            print("machine virtuelle, %s : code %d\n%s" % (un.nom, code, (texte + message)[:600]))
    print("Machine virtuelle : %d programmes sur %d y passent, %d écart(s)." % (passes, len(acceptes), fautes))
    return fautes


def main():
    options = argparse.ArgumentParser(description="Rejoue le corpus de l'édition moderne.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable à éprouver, sinon le banc invité")
    options.add_argument("--cas", default="", metavar="MOT", help="seulement les cas dont le nom contient ce mot")
    choix = options.parse_args()
    cas = lire_corpus(choix.cas)
    if not cas:
        raise SystemExit("aucun cas")
    executer = par_un_executable(choix.moteur.resolve()) if choix.moteur else par_le_banc
    fautes = 0
    try:
        for un, reponse in zip(cas, executer([un.demande for un in cas])):
            ecarts = juger(un, *reponse)
            if ecarts:
                fautes += 1
                print("%s (%s) : %s" % (un.nom, un.intention, " ; ".join(ecarts)))
                if reponse[2]:
                    print("    " + reponse[2].rstrip().replace("\n", "\n    "))
        print("Corpus de l'édition moderne : %d cas, %d écart(s)." % (len(cas), fautes))
        fautes += verifier_presentation(cas, executer)
        fautes += verifier_machine(cas, executer)
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
