"""Témoin de la séparation entre les programmes et le noyau d'ORIGIN OS.

La sonde, runner/src/probe.rs, tente ce qui est interdit à un programme. Ce fichier dit ce qui
doit en sortir, d'après docs/SEPARATION.md, et relit les tables de pages que QEMU montre.
Python 3.8+, bibliothèque standard. Utilisé par outils/image.py et outils/demarrer.py.

  py -3 outils/separation.py    éprouve la lecture des tables avec des programmes trop bavards
"""
import re
import sys

ICI = "0x40000000[0-9a-f]{4}"  # une instruction de la sonde
NOYAU = r"noyau\+0x[0-9a-f]+"
VOISINE = "0x[0-9a-f]{1,8}"  # une autre mémoire, là où le noyau la voit
FINI, SANS_FIN = "fini", "n'a pas fini"


def au_choix(*reponses):
    """Selon sa version, QEMU ne donne pas la même faute. La première est celle d'un vrai processeur."""
    return ["(?:%s)" % "|".join(ligne for reponse in reponses for ligne in reponse)]


def protection(code=None):
    return ["faute 13 protection générale, en " + ICI + (", code %#x" % code if code else "")]


def refus(acces, adresse, page, ici=ICI):
    return ["faute 14 accès mémoire refusé, en %s, %s en %s, page %s" % (ici, acces, adresse, page)]


def faute(texte):
    return ["faute %s, en %s" % (texte, ICI)]


# Lignes de chaque tentative, sous forme de motifs. La dernière dit comment elle finit.
TENTATIVES = {
    "niveau": ["niveau 3, interruptions true, ports false", FINI],

    "lit-zero": refus("lecture", "0x0", "absente"),
    "lit-impossible": au_choix(protection(), refus("lecture", "0x8000000000000000", "absente")),
    "lit-apres-la-pile": refus("lecture", "0x400000100000", "absente"),
    "lit-noyau": refus("lecture", NOYAU, "protégée"),
    "lit-voisine": refus("lecture", VOISINE, "protégée"),
    "ecrit-noyau": refus("écriture", NOYAU, "protégée"),
    "ecrit-voisine": refus("écriture", VOISINE, "protégée"),
    "ecrit-code": refus("écriture", ICI, "protégée"),
    "ecrit-constante": refus("écriture", ICI, "protégée"),
    "ecrit-fichier": refus("écriture", "0x400000101000", "protégée"),
    "execute-noyau": refus("exécution", NOYAU, "protégée", ici=NOYAU),
    "execute-constante": refus("exécution", ICI, "protégée"),
    "execute-pile": refus("exécution", "0x4000000ff[0-9a-f]{3}", "protégée", ici="0x4000000ff[0-9a-f]{3}"),
    "pile-epuisee": ["faute 14 accès mémoire refusé, en %s, pile épuisée" % ICI],

    **dict.fromkeys(("arrete-horloge", "arrete-processeur", "lit-port", "ecrit-port", "lit-reglages",
                     "change-memoire", "change-reglages", "permet-flottant", "lit-registre", "ecrit-registre",
                     "change-interruptions", "change-segments", "change-tache", "oublie-page", "pose-observation"),
                    protection()),

    # Le code nomme le segment refusé, ou l'entrée refusée de la table des interruptions.
    "donnees-noyau": protection(0x10),
    "pile-noyau": protection(0x10),
    "retour-noyau": protection(0x8),
    "sortie-interruption": protection(0x8),
    **{"interruption-%d" % n: protection(8 * n + 2) for n in (3, 8, 14, 32, 49, 255)},
    "appel-rapide": faute("6 instruction invalide"),
    # Selon le fabricant du processeur, cette instruction n'existe pas ou n'est pas ouverte.
    "autre-appel-rapide": faute("(6 instruction invalide|13 protection générale)"),

    "division": faute("0 division impossible"),
    "invalide": faute("6 instruction invalide"),
    "flottant": faute("7 calcul flottant interdit"),
    "vectoriel": faute("7 calcul flottant interdit"),
    "base-de-segment": faute("6 instruction invalide"),
    "observation": au_choix(faute("1 point d'observation"), faute("6 instruction invalide")),
    "pas-a-pas": faute("1 point d'observation"),

    "registres": ["demande true, interruptions true", FINI],
    "drapeaux": ["une demande avec d'étranges drapeaux", "drapeaux true", FINI],
    "pile-folle": ["une demande sans pile"] * 3 + [FINI],
    "demandes": ["20 mauvaises demandes, puis une bonne", FINI],
    "residus": ["vides : registres true, pile true, fichier true", FINI],
    "boucle": [SANS_FIN],
    "harcele": [SANS_FIN],
    "garde": [SANS_FIN],
    "fouille": ["à la même adresse : 0", FINI],
}

DEBUT, FICHIER, FIN = 0x4000_0000_0000, 0x4000_0010_1000, 0x4000_0020_0000  # mémoire vue par tout programme


def trace_attendue(resultat):
    """Lignes de l'essai `separation` : chaque tentative, puis le témoin et son résultat."""
    lignes = ["ORIGIN %s %s" % (nom, ligne) for nom in sorted(TENTATIVES) for ligne in TENTATIVES[nom]]
    return [*lignes, "ORIGIN temoin " + resultat, "ORIGIN temoin " + FINI]


def lire_pages(texte):
    """Pages ouvertes à un programme, d'après `info tlb` : adresse -> (mémoire, modifiable, exécutable)."""
    lignes = re.findall(r"^([0-9a-f]{16}): ([0-9a-f]{16}) ([-A-Z]{9})\s*$", texte, re.M)
    return {int(adresse, 16): (int(memoire, 16), "W" in droits, "X" not in droits)  # X : exécution interdite
            for adresse, memoire, droits in lignes if "U" in droits}


def comparer_memoires(une, autre):
    """Écarts entre la mémoire de deux programmes et ce que promet docs/SEPARATION.md."""
    ecarts = []
    for pages in (une, autre):
        for adresse, (_, modifiable, executable) in pages.items():
            if not DEBUT <= adresse < FIN:
                ecarts.append("page %#x ouverte à un programme" % adresse)
            if modifiable and executable:
                ecarts.append("page %#x modifiable et exécutable" % adresse)
        if not any(modifiable for _, modifiable, _ in pages.values()) or FICHIER not in pages:
            ecarts.append("un programme sans pile ou sans fichier")
    memoires = [{memoire for memoire, _, _ in pages.values()} for pages in (une, autre)]
    communes = memoires[0] & memoires[1]
    if not communes:
        ecarts.append("le code n'est pas partagé")
    for pages in (une, autre):
        for adresse, (memoire, modifiable, _) in pages.items():
            if memoire in communes and (modifiable or adresse >= FICHIER):
                ecarts.append("page %#x commune à deux programmes" % adresse)
    return ecarts


def figer(pilote):
    """Fige la machine un instant : niveau de privilège, première table de pages, pages ouvertes aux programmes."""
    pilote.ordonner("stop")
    registres, tables = (pilote.ordonner("human-monitor-command", **{"command-line": question})
                         for question in ("info registers", "info tlb"))
    pilote.ordonner("cont")
    return (*(re.search(motif, registres).group(1) for motif in (r"CPL=(\d)", r"CR3=(\w+)")), lire_pages(tables))


def surprendre(pilote):
    """Attend de trouver deux programmes en plein calcul, puis compare leurs mémoires."""
    memoires = {}
    while len(memoires) < 2:
        pilote.reste()
        pilote.patienter(0.007)
        niveau, tables, pages = figer(pilote)
        if niveau == "3":
            memoires[tables] = pages
    pilote.mesures.append("deux programmes surpris au niveau 3, dans %s pages chacun" % " et ".join(
        str(len(pages)) for pages in memoires.values()))
    return comparer_memoires(*memoires.values())


def eprouver():
    """Des mémoires justes, puis fautives, telles que QEMU les montrerait. Renvoie les écarts."""
    def montrer(*lignes):
        return "\r\n".join("%016x: %016x %s" % ligne for ligne in lignes) + "\r\n"

    noyau = (0x90000, 0x90000, "X--DA---W"), (0xDA00000, 0xDA00000, "----A----")
    code, constantes = (DEBUT + 0x1000, 0x88000, "----A--U-"), (DEBUT + 0x2000, 0x89000, "X------U-")

    def programme(memoire, *autres):
        pile, fichier = (DEBUT + 0xFF000, memoire, "X--DA--UW"), (FICHIER, memoire + 0x1000, "X---A--U-")
        return [*noyau, code, constantes, pile, fichier, *autres]

    ordinaire, autre = programme(0x94000), programme(0x9E000)
    situations = (
        ("deux programmes ordinaires", ordinaire, autre, True),
        ("aucune page", noyau, autre, False),
        ("le noyau ouvert", programme(0x94000, (0xDA01000, 0xDA01000, "X--DA--U-")), autre, False),
        ("une page de plus loin", programme(0x94000, (FIN, 0xA8000, "X------U-")), autre, False),
        ("la pile exécutable", [*ordinaire, (DEBUT + 0xFF000, 0x94000, "---DA--UW")], autre, False),
        ("le code modifiable", [*ordinaire, (DEBUT + 0x1000, 0x88000, "----A--UW")], autre, False),
        ("deux fois la même pile", ordinaire, [*autre, (DEBUT + 0xFF000, 0x94000, "X--DA--UW")], False),
        ("la pile de l'autre, en lecture", ordinaire, [*autre, (DEBUT + 0x3000, 0x94000, "X------U-")], False),
        ("deux fois le même fichier", ordinaire, [*autre, (FICHIER, 0x95000, "X---A--U-")], False),
        ("un code pour chacun", ordinaire, [*autre, (DEBUT + 0x1000, 0xB0000, "----A--U-"),
                                            (DEBUT + 0x2000, 0xB1000, "X------U-")], False),
    )
    ecarts = []
    for nom, une, seconde, juste in situations:
        releves = comparer_memoires(lire_pages(montrer(*une)), lire_pages(montrer(*seconde)))
        if bool(releves) == juste:
            ecarts.append("%s : %s" % (nom, releves or "accepté à tort"))
    return ecarts, len(situations)


def main():
    ecarts, situations = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Témoin de séparation : %d mémoires de papier, %d écart(s)." % (situations, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
