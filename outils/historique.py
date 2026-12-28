"""Rejoue les programmes de l'édition historique dans le banc invité.

Chaque programme de corpus/nova-0 à nova-4 passe par « nova run », puis par « nova compile » et
« nova exec ». La réponse attendue est celle du témoin Python, écrit sans le moteur : voir outils/temoin_nova4.py. Ce
contrôle remplace, sur un PC qui bloque les exécutables construits sur place, une partie des
tests que GitHub exécute. Python 3.8+, bibliothèque standard.

  py -3 outils/historique.py
"""
import re
import sys

import invite
import temoin_nova4 as temoin


def projets():
    """(nom, fichiers, réponse attendue) de chaque programme."""
    for dossier in sorted(invite.RACINE.glob("corpus/nova-[0-3]")):
        for fichier in sorted(dossier.glob("*.nova")):
            contenu = fichier.read_bytes()
            yield "%s/%s" % (dossier.name, fichier.stem), {temoin.PRINCIPAL: contenu}, temoin.evaluer(contenu)
    for dossier in sorted(un for un in (invite.RACINE / "corpus" / "nova-4").iterdir() if un.is_dir()):
        fichiers = {un.relative_to(dossier).as_posix(): un.read_bytes() for un in dossier.rglob("*") if un.is_file()}
        yield "nova-4/" + dossier.name, fichiers, temoin.evaluer_fichier(dossier / temoin.PRINCIPAL)


ERREURS_D_EXECUTION = ("N501", "N502", "N503", "B301")


def lire_erreur(message):
    """(code, position) de la première erreur, ou (« ok », « - »)."""
    trouve = re.search(r"^(.*):(\d+:\d+): erreur\[(\w+)\]", message, flags=re.M)
    if not trouve:
        return "ok", "-"
    fichier, position, code = trouve.groups()
    fichier = fichier.replace("\\", "/")
    return code, position if fichier == temoin.PRINCIPAL else "%s:%s" % (fichier, position)


def main():
    cas = list(projets())
    demandes = [invite.Demande(arguments, fichiers) for _, fichiers, _ in cas
                for arguments in (["run", temoin.PRINCIPAL], ["compile", temoin.PRINCIPAL, "sortie.nvc"])]
    reponses = invite.executer(demandes, delai=300)
    traductions = [reponse.ecrits.get("sortie.nvc", b"") for reponse in reponses[1::2]]
    executions = invite.executer([invite.Demande(["exec", "sortie.nvc"], {"sortie.nvc": contenu})
                                  for contenu in traductions], delai=300)
    fautes = 0
    for (nom, _, attendu), run, compilation, machine in zip(cas, reponses[::2], reponses[1::2], executions):
        resultat, position, sortie = attendu[:3]
        code = 0 if resultat == "ok" else 4 if resultat in ERREURS_D_EXECUTION else 1
        ecarts = []
        if (run.code, run.texte, lire_erreur(run.message)) != (code, sortie, (resultat, position)):
            ecarts.append("run donne %d %s %r" % (run.code, lire_erreur(run.message), run.texte[:80]))
        if compilation.code != (1 if code == 1 else 0):
            ecarts.append("compile donne %d" % compilation.code)
        # La machine virtuelle cite le bytecode, sans le reste du message.
        elif code != 1 and (machine.code, machine.texte) != (code, sortie):
            ecarts.append("exec donne %d %r %s" % (machine.code, machine.texte[:80], machine.message))
        if ecarts:
            fautes += 1
            print("%s : %s, %s attendu" % (nom, " ; ".join(ecarts), (code, resultat, position, sortie[:80])))
    print("Édition historique : %d programmes, interprétés puis traduits et exécutés, %d écart(s)." % (len(cas), fautes))
    return 1 if fautes else 0


if __name__ == "__main__":
    raise SystemExit(main())
