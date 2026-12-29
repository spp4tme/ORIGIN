"""Éprouve examples/next/sections.nova, premier outil d'ORIGIN écrit en NOVA.

Il lit des fichiers .nvc. Les réponses attendues viennent d'ici, écrites d'après docs/NVC-1.md à
docs/NVC-5.md, et chaque refus est confronté aux témoins outils/temoin_nvc*.py. Les fichiers
sont ceux des cinq corpus, puis les mêmes abîmés au hasard, leur somme de contrôle refaite ou non.

  py -3 outils/sections.py                                 banc invité, voir outils/invite.py
  py -3 outils/sections.py --moteur target/release/nova    vrais processus

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import os
import random
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import invite
import natif
import temoin_nvc5

EXEMPLE = invite.RACINE / "examples" / "next" / "sections.nova"
CORPUS = invite.RACINE / "corpus"
# Refus de l'enveloppe. Les autres viennent des instructions, que cet outil ne lit pas.
ENVELOPPE = ("B101", "B102", "B103", "B104", "B105", "B106", "B107")


def refus_du_temoin(octets):
    """Code et octet du refus, si le témoin refuse l'enveloppe ou une table. Sinon, rien."""
    code, lieu, _, _ = temoin_nvc5.executer(octets, 1)
    if code in ENVELOPPE:
        return code, int(lieu[1:])
    if code in ("B212", "B213"):
        taille = struct.unpack_from("<I", octets, 8)[0]
        if int(lieu[1:]) >= 16 + taille:  # avant, c'est une instruction
            return code, int(lieu[1:])
    return None


def inventaire(nom, octets):
    """Ce que l'outil doit écrire d'un fichier dont l'enveloppe et les tables sont justes."""
    version, arrivees, code, positions = struct.unpack_from("<HHII", octets, 4)
    sections = [("en-tête", 16, 1), ("code", code, code), ("positions", 12 * positions, positions)]
    if version > 1:
        sections.append(("arrivées", 6 * arrivees, arrivees))
    nombres = 16 + code + 12 * positions + (6 * arrivees if version > 1 else 0)
    fonctions = textes = lettres = tableaux = 0
    if version == 3:
        fonctions = struct.unpack_from("<H", octets, nombres)[0]
        sections += [("nombres", 2, 1), ("fonctions", 12 * fonctions, fonctions)]
    elif version > 3:
        fonctions, textes, lettres, tableaux = struct.unpack_from("<4H", octets, nombres)
        sections += [("nombres", 8, 4), ("fonctions", 12 * fonctions, fonctions), ("textes", 4 * textes, textes),
                     ("octets des textes", lettres, lettres), ("tableaux", 2 * tableaux, tableaux)]
        if version == 5:
            sections.append(("fichiers", 2 * fonctions, fonctions))
    sections.append(("somme", 4, 1))
    table, debut, places = [["Section", "Début", "Octets", "Éléments"]], 0, {}
    for titre, taille, nombre in sections:
        places[titre] = debut
        table.append([titre, str(debut), str(taille), str(nombre)])
        debut += taille
    larges = [max(map(len, colonne)) for colonne in zip(*table)]
    lignes = ["%s : version %d, %d octets, somme %08X" % (nom, version, len(octets), zlib.crc32(octets[:-4]))]
    lignes += ["  ".join([cases[0].ljust(larges[0])] + [un.rjust(large) for un, large in zip(cases[1:], larges[1:])])
               for cases in table]
    fins = [struct.unpack_from("<H", octets, places["textes"] + 4 * rang)[0] for rang in range(textes)]
    ecrits = [octets[places["octets des textes"]:][un:autre].decode("utf-8") for un, autre in zip([0] + fins, fins)]
    for rang in range(fonctions):
        place, _, parametres = struct.unpack_from("<IHH", octets, places["fonctions"] + 12 * rang)
        origine = struct.unpack_from("<H", octets, places["fichiers"] + 2 * rang)[0] if version == 5 else 0
        lignes.append("fonction %d : place %d, paramètres %d%s" % (
            rang, place, parametres, ", fichier " + ecrits[origine - 1] if origine else ""))
    return "\n".join(lignes + ["texte %d : %s" % couple for couple in enumerate(ecrits)]) + "\n"


def fichiers_du_corpus():
    for version in range(1, 6):
        for table in ("valides", "invalides", "fabriques"):
            chemin = CORPUS / ("nvc-%d" % version) / (table + ".tsv")
            if chemin.is_file():
                titres, *lignes = [ligne.split("\t") for ligne in chemin.read_text("utf-8").splitlines()]
                for ligne in lignes:
                    ecrits = ligne[titres.index("octets")]
                    yield b"" if ecrits == "-" else bytes.fromhex(ecrits)


def abimer(alea, octets):
    """Change, retire ou ajoute quelques octets. Deux fois sur trois, la somme redevient juste."""
    contenu = bytearray(octets[:-4])
    for _ in range(alea.randint(1, 2)):
        geste, place = alea.randrange(4), alea.randrange(len(contenu) or 1)
        if geste < 2 and contenu:
            contenu[place if geste else min(alea.randrange(4, 16), len(contenu) - 1)] = alea.choice((0, 1, 2, 5, 255, alea.randrange(256)))
        elif geste == 2 and contenu:
            del contenu[place]
        else:
            contenu.insert(place, alea.randrange(256))
    somme = zlib.crc32(contenu) if alea.randrange(3) else alea.randrange(2**32)
    return bytes(contenu) + struct.pack("<I", somme)


def essais(alea):
    connus = [octets for octets in dict.fromkeys(fichiers_du_corpus())]
    return connus + [abimer(alea, alea.choice([un for un in connus if len(un) > 20])) for _ in range(len(connus))]


def juger(rang, octets, reponse):
    """Écart entre la réponse à ce fichier et celle attendue, ou rien."""
    nom, refus = "p%d.nvc" % rang, refus_du_temoin(octets)
    if refus:
        debut = "%s:+%d: refus[%s]: " % (nom, refus[1], refus[0])
        juste = reponse.code == 1 and reponse.texte == "" and reponse.message.startswith(debut)
        attendu = debut
    else:
        attendu = inventaire(nom, octets)
        juste = (reponse.code, reponse.texte, reponse.message) == (0, attendu, "")
    if juste:
        return 0
    print("fichier %d, %s\n  attendu %r\n  obtenu  %d %r %r" % (rang, octets.hex(), attendu, reponse.code, reponse.texte, reponse.message))
    return 1


def par_le_banc(tous):
    source = {"sections.nova": EXEMPLE.read_bytes()}
    seules = [invite.Demande(["p%d.nvc" % rang], {"p%d.nvc" % rang: octets}) for rang, octets in enumerate(tous)]
    demandes = [invite.Demande(["run", "sections.nova", *un.arguments], {**source, **un.fichiers}) for un in seules]
    produit, *reponses = invite.executer([invite.Demande(["build", "--rust", "rust", "sections.nova"], source)] + demandes, delai=600)
    if produit.code:
        raise invite.Panne(produit.message)
    natif.reunir([produit.ecrits])
    return {"Interpréteur": reponses, "Natif": natif.lancer(natif.compiler("1"), [(0, un) for un in seules])}


def par_un_executable(moteur, tous):
    with tempfile.TemporaryDirectory(prefix="sections é ") as dossier:
        produit = Path(dossier) / ("sections" + (".exe" if os.name == "nt" else ""))
        subprocess.run([str(moteur), "build", str(EXEMPLE), str(produit)], check=True, timeout=300)
        for rang, octets in enumerate(tous):
            (Path(dossier) / ("p%d.nvc" % rang)).write_bytes(octets)

        def lancer(commande, rang):
            proc = subprocess.run(commande + ["p%d.nvc" % rang], cwd=dossier, capture_output=True, timeout=60, check=False)
            return invite.Reponse(proc.returncode, 0, proc.stdout, proc.stderr, {})
        return {titre: [lancer(commande, rang) for rang in range(len(tous))] for titre, commande in (
            ("Interpréteur", [str(moteur), "run", str(EXEMPLE)]), ("Natif", [str(produit)]))}


def main():
    options = argparse.ArgumentParser(description="Éprouve le lecteur de sections NVC écrit en NOVA.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="fichiers abîmés au hasard, 1 par défaut")
    choix = options.parse_args()
    tous = essais(random.Random(choix.graine))
    refuses = [un[0] for un in map(refus_du_temoin, tous) if un]
    print("Graine %d. %d fichiers, dont %d à refuser : %s." % (
        choix.graine, len(tous), len(refuses), ", ".join("%s %d" % (code, refuses.count(code)) for code in sorted(set(refuses)))))
    try:
        reponses = par_un_executable(choix.moteur.resolve(), tous) if choix.moteur else par_le_banc(tous)
    except (invite.Panne, subprocess.SubprocessError, OSError) as panne:
        print("%s : %s" % (type(panne).__name__, panne), file=sys.stderr)
        return 3
    fautes = 0
    for titre, recues in reponses.items():
        ecarts = sum(juger(rang, octets, une) for rang, (octets, une) in enumerate(zip(tous, recues)))
        print("%s : %d fichiers, %d écart(s)." % (titre, len(tous), ecarts))
        fautes += ecarts
    return 1 if fautes else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
