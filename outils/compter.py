"""Compte les instructions et les allocations de programmes NOVA et Rust, dans le banc invité.

  py -3 outils/compter.py <dossier outils d'une révision> <plan.json>

Lancé ainsi, il emploie le générateur, le soutien et le banc de cette révision, et eux seuls.
Appelé par outils/mesurer.py --banc. Les comptes sont les mêmes à chaque essai, mais ce ne sont pas
des durées : l'invité calcule les réels par logiciel et copie la mémoire octet par octet.
Python 3.8+, bibliothèque standard, rustc, QEMU.
"""
import json
import sys
from pathlib import Path


def compter(plan):
    """Réponse de chaque essai du plan : code, sortie, instructions, allocations, sortie d'erreur.

    `programmes` : source NOVA et options de nova build. `references` : sources Rust. `essais` :
    rang d'un programme, références à la suite, et fichier d'entrée.
    """
    import invite
    import natif
    demandes = []
    for source, options in plan["programmes"]:
        nom = Path(source).name
        demandes.append(invite.Demande(["build", *options, "--rust", "rust", nom], {nom: Path(source).read_bytes()}))
    produits = invite.executer(demandes)
    for (source, _), produit in zip(plan["programmes"], produits):
        if produit.code:
            raise invite.Panne("%s\n%s" % (source, produit.message))
    natif.reunir([produit.ecrits for produit in produits], [Path(un) for un in plan["references"]])
    essais = [(rang, invite.Demande([], {}, Path(entree).read_bytes())) for rang, entree in plan["essais"]]
    reponses = natif.lancer(natif.compiler("3"), essais, compter=True)
    # Allocations, octets demandés, octets présents au plus haut.
    return [(un.code, un.sortie, un.ticks, [int(mot) for mot in un.ecrits["allocations"].split()[:3]], un.message)
            for un in reponses]


def main():
    outils, plan = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    sys.path.insert(0, str(outils))
    import invite
    if Path(invite.__file__).resolve().parent != outils:
        raise SystemExit("ce ne sont pas les outils de la révision")
    try:
        reponses = compter(json.loads(plan.read_text(encoding="utf-8")))
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    print(json.dumps([[code, sortie.hex(), *suite] for code, sortie, *suite in reponses]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
