"""Chiffre une idée avant de l'écrire dans le compilateur : instructions et allocations, au banc invité.

  py -3 outils/essais/essayer.py journaux outils/essais/journaux_borne.rs outils/essais/journaux_pretees.rs

La charge est l'une de celles d'outils/mesurer.py. Chaque fichier Rust est soit une traduction de
« nova build --rust » retouchée à la main, soit un programme qui a une fonction « run », comme les
références d'outils/mesures. Il se sert du soutien présent sur le disque. Aucune durée n'est mesurée.
Python 3.8+, bibliothèque standard, rustc, QEMU.
"""
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import invite  # noqa: E402
import mesurer  # noqa: E402
import natif  # noqa: E402


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in mesurer.CHARGES:
        raise SystemExit(__doc__)
    nom, fichiers = sys.argv[1], [Path(un) for un in sys.argv[2:]]
    charge = mesurer.CHARGES[nom]
    source, reference = mesurer.sources(nom)
    contenu, attendue = charge.generer(random.Random(mesurer.GRAINES[0]), charge.banc)
    produit = invite.executer([invite.Demande(["build", "--rust", "rust", source.name],
                                              {source.name: source.read_bytes()})])[0]
    if produit.code:
        raise invite.Panne(produit.message)
    traductions = [un for un in fichiers if "fn script()" in un.read_text(encoding="utf-8")]
    ecritures = [un for un in fichiers if un not in traductions]
    natif.reunir([produit.ecrits] + [{**produit.ecrits, "rust/main.rs": un.read_bytes()} for un in traductions],
                 [reference] + ecritures)
    titres = ["NOVA"] + [un.name for un in traductions] + ["référence Rust"] + [un.name for un in ecritures]
    essais = [(rang, invite.Demande([], {}, contenu)) for rang in range(len(titres))]
    fautes = 0
    for titre, reponse in zip(titres, natif.lancer(natif.compiler("3"), essais, compter=True)):
        est_exacte = (reponse.code, reponse.sortie) == (0, attendue)
        fautes += not est_exacte
        allocations, _, pic = map(int, reponse.ecrits["allocations"].split()[:3])
        print("%-36s %9.1f instructions pour une des %d %s ; %d allocations, %d octets au plus haut%s" % (
            titre, reponse.ticks / max(1, charge.banc), charge.banc, charge.unite, allocations, pic,
            "" if est_exacte else " ; RÉPONSE FAUSSE"))
    return 1 if fautes else 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        raise SystemExit(3)
