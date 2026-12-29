"""Rejoue le corpus de l'édition moderne de NOVA, corpus/next.

Chaque cas donne un source, ce qu'il lit et ce qu'il doit répondre. Les réponses sont écrites à
la main, sans l'aide du moteur. Chaque source accepté est ensuite présenté par « nova fmt » : il
doit alors rester stable et donner les mêmes réponses. Sans exécutable, les cas passent par le
banc invité : voir outils/invite.py. Python 3.8+, bibliothèque standard.

Sections d'un cas, après le source : « module chemin » et « fichier chemin » pour ce qu'il peut
lire, « copie chemin » pour un module pris dans le dépôt, « arguments », « entree », « reseau » pour
un scénario de connexions (voir reseau.py), puis
ce qui est attendu : « sortie », « avertissements », « code », « erreurs » avant l'exécution,
« arret » pendant, « produit chemin » pour un fichier écrit, « changements » pour les fichiers
effacés et les dossiers ajoutés, « envoye 1 » pour les octets reçus par une connexion.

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
import reseau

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
            genre, _, chemin = titre.partition(" ")
            if genre in ("module", "fichier"):
                fichiers[chemin] = texte.encode("utf-8")
            elif genre == "copie":
                fichiers[Path(chemin).name] = (invite.RACINE / chemin).read_bytes()
        return fichiers

    @property
    def donnees(self):
        """Ce que le programme lit pendant son exécution, sans ses sources."""
        sources = [PRINCIPAL] + [titre[7:] for titre in self.sections if titre.startswith("module ")]
        sources += [Path(titre[6:]).name for titre in self.sections if titre.startswith("copie ")]
        return {nom: octets for nom, octets in self.demande.fichiers.items() if nom not in sources}

    @property
    def scenario(self):
        return reseau.lire(self.sections.get("reseau", ""))

    @property
    def changements(self):
        """Ce que le programme doit laisser derrière lui, comme invite.Reponse.ecrits."""
        attendus = {ligne: b"" for ligne in self.sections.get("changements", "").splitlines()}
        for titre, texte in self.sections.items():
            genre, _, nom = titre.partition(" ")
            if genre == "produit":
                attendus[nom] = texte.encode("utf-8")
            elif genre == "envoye":
                attendus[reseau.NOM + "/" + nom] = b"".join(map(reseau.octets, texte.splitlines()))
        return attendus

    @property
    def commande(self):
        return "fmt" if "presente" in self.sections else "run"

    @property
    def demande(self):
        arguments = [self.commande, PRINCIPAL] + self.sections.get("arguments", "").splitlines()
        fichiers = dict(self.fichiers)
        if self.scenario:
            fichiers[reseau.NOM] = reseau.ecrire(self.scenario)
        return invite.Demande(arguments, fichiers, self.sections.get("entree", "").encode("utf-8"))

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


def juger(cas, reponse):
    """Écarts entre la réponse et l'attente."""
    ecarts = []
    code, sortie, erreur = reponse.code, reponse.texte, reponse.message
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
    # Le banc raconte aussi les appels au réseau et ses allocations.
    laisses = {nom: contenu for nom, contenu in reponse.ecrits.items() if nom not in (reseau.NOM, "allocations")}
    attendus = cas.changements
    for nom in sorted(set(laisses) | set(attendus)):
        if laisses.get(nom) != attendus.get(nom):
            ecarts.append("%s : %r au lieu de %r" % (nom, laisses.get(nom), attendus.get(nom)))
    return ecarts


def par_le_banc(demandes):
    return invite.executer(demandes, delai=300)


def contenu(dossier):
    """Fichiers et dossiers présents : un dossier n'a pas de contenu."""
    return {un.relative_to(dossier).as_posix(): un.read_bytes() if un.is_file() else None
            for un in Path(dossier).rglob("*")}


def changes(avant, apres):
    """Différences, écrites comme celles du banc."""
    ecrits = {nom: octets for nom, octets in apres.items() if octets is not None and avant.get(nom) != octets}
    ecrits.update({"- " + nom: b"" for nom, octets in avant.items() if octets is not None and nom not in apres})
    ecrits.update({"+ " + nom: b"" for nom, octets in apres.items() if octets is None and nom not in avant})
    return ecrits


def lancer(commande, dossier, demande, environnement=None):
    """Lance un vrai processus dans ce dossier. Un scénario y joue l'autre côté du réseau."""
    avant = contenu(dossier)
    script = demande.fichiers.get(reseau.NOM)
    if script is None:
        proc = subprocess.run(commande, cwd=str(dossier), timeout=60, env=environnement,
                              input=demande.entree, capture_output=True, check=False)
        code, sortie, erreur, envoyes = proc.returncode, proc.stdout, proc.stderr, {}
    else:
        code, sortie, erreur, envoyes = reseau.jouer(commande, dossier, script, environnement)
    return invite.Reponse(code, 0, sortie, erreur, {**changes(avant, contenu(dossier)), **envoyes})


def deposer(fichiers, dossier):
    for nom, octets in fichiers.items():
        if nom != reseau.NOM:
            fichier = Path(dossier) / nom
            fichier.parent.mkdir(parents=True, exist_ok=True)
            fichier.write_bytes(octets)


def par_un_executable(moteur):
    def executer(demande):
        with tempfile.TemporaryDirectory() as dossier:
            deposer(demande.fichiers, dossier)
            return lancer([str(moteur)] + demande.arguments, dossier, demande)
    return lambda demandes: [executer(demande) for demande in demandes]


def verifier_presentation(cas, executer):
    """Écarts après « nova fmt » : un source présenté ne change plus, et répond comme avant."""
    acceptes = [un for un in cas if un.code != 1]
    presentes = executer([invite.Demande(["fmt", PRINCIPAL], un.fichiers) for un in acceptes])
    demandes = []
    for un, presente in zip(acceptes, presentes):
        fichiers = {**un.demande.fichiers, PRINCIPAL: presente.sortie}
        demandes += [invite.Demande(["fmt", "--check", PRINCIPAL], {PRINCIPAL: presente.sortie}),
                     un.demande._replace(fichiers=fichiers)]
    reponses = executer(demandes)
    fautes = 0
    for un, presente, stable, rejoue in zip(acceptes, presentes, reponses[::2], reponses[1::2]):
        # Les positions changent avec la présentation, pas les codes.
        codes = [lieu.split()[-2] for lieu in situer(rejoue.message)]
        attendus = [lieu.split()[-2] for lieu in un.sections.get("arret", "").splitlines()]
        attendue = un.sections.get("presente", un.sections.get("sortie", ""))
        if presente.code or stable.code or (rejoue.code, rejoue.texte, codes) != (un.code, attendue, attendus):
            fautes += 1
            print("présentation de %s : codes %s, %s, %s" % (un.nom, presente.code, stable.code, rejoue.code))
            print("    " + (presente.message + stable.message + rejoue.message).rstrip().replace("\n", "\n    "))
    print("Présentation : %d sources, %d écart(s)." % (len(acceptes), fautes))
    return fautes


def verifier_les_sources(executer):
    """Écarts des sources modernes du dépôt : ils sont tous déjà bien présentés."""
    dossiers = [invite.RACINE / nom for nom in ("examples/next", "nova/src/next", "corpus/lecture", "outils/mesures")]
    sources = [un for dossier in dossiers for un in sorted(dossier.rglob("*.nova"))]
    reponses = executer([invite.Demande(["fmt", "--check", PRINCIPAL], {PRINCIPAL: un.read_bytes()}) for un in sources])
    changes = [un.relative_to(invite.RACINE).as_posix() for un, reponse in zip(sources, reponses) if reponse.code]
    for nom in changes:
        print("à présenter avec nova fmt : " + nom)
    print("Sources modernes du dépôt : %d, dont %d à présenter." % (len(sources), len(changes)))
    return len(changes)


def verifier_machine(cas, executer):
    """Écarts de la machine virtuelle, pour les programmes qu'elle accepte.

    La section « machine » d'un cas dit ce qu'on y attend : « oui », ou les refus.
    """
    acceptes = [un for un in cas if un.code != 1 and "presente" not in un.sections]
    comparaisons = executer([invite.Demande(["compare", PRINCIPAL], un.fichiers) for un in acceptes])
    passes = fautes = 0
    for un, reponse in zip(acceptes, comparaisons):
        code, texte, message = reponse.code, reponse.texte, reponse.message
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


def verifier_la_doc(executer):
    """Écarts des programmes de docs/NOVA-NEXT.md : chacun est suivi de ce qu'il affiche."""
    texte = (invite.RACINE / "docs" / "NOVA-NEXT.md").read_text(encoding="utf-8")
    exemples = re.findall(r"```nova\n(.*?)```\n\n```text\n(.*?)```", texte, flags=re.S)
    sources = [source.encode("utf-8") for source, _ in exemples]
    reponses = executer([invite.Demande(["run", PRINCIPAL], {PRINCIPAL: source}) for source in sources])
    presentes = executer([invite.Demande(["fmt", "--check", PRINCIPAL], {PRINCIPAL: source}) for source in sources])
    fautes = texte.count("```nova\n") - len(exemples)
    for (source, attendu), reponse, presente in zip(exemples, reponses, presentes):
        if reponse.texte + reponse.message != attendu or presente.code:
            fautes += 1
            print("docs/NOVA-NEXT.md, présentation %d :\n%s%s%s" % (presente.code, source, reponse.texte, reponse.message))
    print("Programmes de docs/NOVA-NEXT.md : %d, %d écart(s)." % (len(exemples), fautes))
    return fautes


def verifier_nouveau_projet(executer):
    """Écarts de « nova new » : le projet créé marche tel quel, et rien de présent n'est remplacé."""
    [cree, present] = executer([invite.Demande(["new", "mon projet"], {}),
                                invite.Demande(["new", "mon projet"], {"mon projet/notes.txt": b"garder"})])
    fichiers = {nom: contenu for nom, contenu in cree.ecrits.items() if contenu}
    principal = "mon projet/principal.nova"
    [juste, faux, *presentes] = executer(
        [invite.Demande(["run", principal, "6", "7"], fichiers), invite.Demande(["run", principal, "six", "7"], fichiers)]
        + [invite.Demande(["fmt", "--check", nom], fichiers) for nom in fichiers])
    obtenu = (cree.code, sorted(fichiers), juste.code, juste.texte, faux.code, faux.message, present.code, present.ecrits,
              [un.code for un in presentes])
    attendu = (0, ["mon projet/calculs.nova", principal], 0, "42 points\n", 2, "« six » n'est pas un nombre\n", 3, {}, [0, 0])
    if obtenu != attendu:
        print("nova new : %r au lieu de %r\n%s%s" % (obtenu, attendu, cree.message, juste.message))
    print("Nouveau projet : créé, lancé, jamais remplacé, %d écart(s)." % (obtenu != attendu))
    return int(obtenu != attendu)


def verifier_couts(cas, executer):
    """Écarts de « nova cost », pour les cas qui ont une section « cout »."""
    voulus = [un for un in cas if "cout" in un.sections]
    fautes = 0
    for un, reponse in zip(voulus, executer([invite.Demande(["cost", PRINCIPAL], un.fichiers) for un in voulus])):
        if (reponse.code, reponse.texte) != (0, un.sections["cout"]):
            fautes += 1
            print("coût de %s : code %d\n%s%s" % (un.nom, reponse.code, reponse.texte, reponse.message))
    print("Parcours expliqués : %d cas, %d écart(s)." % (len(voulus), fautes))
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
            ecarts = juger(un, reponse)
            if ecarts:
                fautes += 1
                print("%s (%s) : %s" % (un.nom, un.intention, " ; ".join(ecarts)))
                if reponse.message:
                    print("    " + reponse.message.rstrip().replace("\n", "\n    "))
        print("Corpus de l'édition moderne : %d cas, %d écart(s)." % (len(cas), fautes))
        fautes += verifier_presentation(cas, executer)
        fautes += verifier_machine(cas, executer)
        fautes += verifier_couts(cas, executer)
        fautes += 0 if choix.cas else sum(
            verifier(executer) for verifier in (verifier_les_sources, verifier_la_doc, verifier_nouveau_projet))
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
