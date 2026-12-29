"""Éprouve la lecture par lignes et la durée de vie des textes lus, face à un témoin Python.

Un programme NOVA lit par blocs de 65 536 octets. Les entrées créées ici placent une fin de ligne,
un caractère de plusieurs octets ou un octet incorrect de chaque côté de ces limites. Le programme
corpus/lecture/retenir.nova rend chaque ligne, garde des morceaux de certaines, et les montre à la
fin : ils doivent être ceux du début. corpus/lecture/champs.nova sépare des champs.

  py -3 outils/lecture.py                                banc invité, voir outils/invite.py
  py -3 outils/lecture.py --moteur target/release/nova   vrais exécutables de ce système
  py -3 outils/lecture.py --graine 7                     autres entrées

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import invite
import natif
import next as corpus

PROGRAMMES = invite.RACINE / "corpus" / "lecture"
BLOC = LIMITE = 65536
GENRES = ("garde", "cle", "file", "forme", "ligne", "rien")


class Essai(NamedTuple):
    nom: str
    programme: str
    entree: bytes
    sortie: bytes


# --- Témoins ---

def lignes(entree):
    """Lignes d'une entrée. Seule une fin de ligne Windows perd son retour chariot."""
    *finies, reste = entree.split(b"\n")
    return [une[:-1] if une.endswith(b"\r") else une for une in finies] + ([reste] if reste else [])


def cite(texte):
    """Texte entre guillemets, comme « show » l'écrit dans une collection."""
    ecrit = []
    for signe in texte:
        code = ord(signe)
        if signe in '"\\{}':
            ecrit.append("\\" + signe)
        elif signe in "\n\r\t":
            ecrit.append({"\n": "\\n", "\r": "\\r", "\t": "\\t"}[signe])
        elif code < 32 or 127 <= code < 160 or 0x2028 <= code <= 0x202E or 0x2066 <= code <= 0x2069:
            ecrit.append("\\u{%x}" % code)
        else:
            ecrit.append(signe)
    return '"%s"' % "".join(ecrit)


def abrege(texte):
    return texte.replace("0123456789abcdef", "~").replace("x" * 16, "^").replace("é" * 8, "_")


def retenir(entree):
    sortie, gardes, comptes, file, formes, entieres, raisons, premier = [], [], {}, [], [], {}, [], "none"
    for rang, brute in enumerate(lignes(entree)):
        try:
            raison = "ligne trop longue" if len(brute) > LIMITE else None
            texte = "" if raison else brute.decode("utf-8")
        except UnicodeDecodeError:
            raison = "UTF-8 incorrect"
        if raison:
            sortie.append(("%d!%s\n" % (rang, raison)).encode())
            raisons.append(raison)
            continue
        sortie.append(("%d=%s\n" % (rang, abrege(texte))).encode())
        tete, barre, suite = texte.partition("|")
        tete = tete if barre else "?"
        if rang == 0:
            premier = "some " + cite(tete)
        if tete == "garde":
            gardes.append(abrege(suite))
        elif tete == "cle":
            comptes[suite] = comptes.get(suite, 0) + 1
        elif tete == "file":
            file.append(suite)
            if rang % 3 == 0:
                file.pop(0)
        elif tete == "forme":
            formes.append("(Piece at rank = %d, head = %s, tail = %s)" % (rang, cite(tete), cite(suite)))
        elif tete == "ligne":
            entieres.setdefault(abrege(texte))
            entieres.setdefault("")
    listes = [
        premier, "[%s]" % ", ".join(map(cite, gardes)),
        "map [%s]" % ", ".join("%s = %d" % (cite(cle), fois) for cle, fois in comptes.items()),
        "queue [%s]" % ", ".join(map(cite, file)), "[%s]" % ", ".join(formes), "set [%s]" % ", ".join(map(cite, entieres)),
        "[%s]" % ", ".join(map(cite, raisons)), "[%s]" % ", ".join(cite(cle) for cle, fois in comptes.items() if fois > 1)]
    return b"".join(sortie) + ("\n".join(listes) + "\n").encode()


def champs(entree):
    sortie = []
    for brute in lignes(entree):
        parties = brute.decode("utf-8").split("|", 2)
        if len(parties) < 3:
            raison = ("durée absente", "message absent")[len(parties) - 1]
        else:
            niveau, duree, message = parties
            if not duree or not set(duree) <= set("0123456789") or int(duree) >= 2 ** 63:
                raison = "durée illisible : " + duree
            elif len(duree) > 5 or int(duree) > 60000:
                raison = "durée trop longue"
            else:
                sortie.append("ok (Entry at level = %s, duration = %d, message = %s)" % (cite(niveau), int(duree), cite(message)))
                continue
        sortie.append("fail " + cite(raison))
    return "".join(une + "\n" for une in sortie).encode()


# --- Entrées ---

def placer(piece, blocs, ecart, avant=b"garde|debut\n", apres="|suite é\ncle|a\ncle|a\nfile|z\n".encode()):
    """Entrée où ce morceau commence à cette distance d'une limite de bloc."""
    avant += b"".join(b"forme|%d\nligne|%d\n" % (rang, rang) for rang in range(20))
    vide = blocs * BLOC + ecart - len(avant)
    # Des lignes moyennes remplissent les blocs, la dernière a la longueur qui manque.
    moyenne = b"rien|" + b"0123456789abcdef" * 60 + b"\n"
    combien = vide // len(moyenne)
    return avant + moyenne * combien + b"x" * (vide - combien * len(moyenne)) + piece + apres


def aux_limites():
    """Chaque morceau, à chaque place autour de la fin d'un bloc."""
    morceaux = {
        "fin Windows": b"\r\n", "fin": b"\n", "retour seul": b"\rx", "deux octets": "é".encode(), "trois octets": "€".encode(),
        "quatre octets": "😀".encode(), "barre": b"|x\n", "incorrect": b"\xFF\n", "tronqué": b"\xE2\x82\n",
        "trop long": b"\xC0\xAF\n", "demi-caractère": b"\xED\xA0\x80\n"}
    for nom, morceau in morceaux.items():
        for blocs in (1, 2):
            for ecart in range(-len(morceau) - 1, 2):
                yield "%s, bloc %d, écart %d" % (nom, blocs, ecart), placer(morceau, blocs, ecart)


def longues():
    """Lignes autour de la plus grande longueur permise, puis une ligne correcte."""
    for longueur in (LIMITE - 1, LIMITE, LIMITE + 1, LIMITE + 2, 3 * LIMITE):
        for fin in (b"\n", b"\r\n", b""):
            debut = b"garde|" if longueur <= LIMITE else b""
            ligne = debut + b"x" * (longueur - len(debut))
            suite = b"cle|suite\r\nforme|fin" if fin else b""
            yield "longueur %d, fin %r" % (longueur, fin), b"cle|premier\n" + ligne + fin + suite
    double = "é".encode() * (LIMITE // 2)
    yield "longueur exacte en deux octets", b"ligne|" + b"y\n" + double + b"\nligne|z\n"
    yield "un octet de trop, en deux octets", double + b"x\nligne|z\n"


def melange(alea):
    """Lignes de longueurs très différentes, dont beaucoup sont gardées."""
    signes = ["|", "a", "é", "€", "😀", " ", "\r", "\t", "\0", '"', "{", "}", "\\", "0", "9"]
    contenu = []
    taille, voulue = 0, alea.choice((0, 1, 300, 20000, 70000, 140000))
    while taille < voulue:
        longueur = alea.choice((0, 0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 40, 100, 1000, 3000)) if alea.random() < 0.99 else 30000
        texte = "".join(alea.choice(signes) for _ in range(min(longueur, 40))) + "x" * longueur
        ligne = alea.choice(GENRES).encode() + b"|" * alea.randint(0, 2) + texte.encode()
        if alea.random() < 0.02:
            place = alea.randrange(len(ligne) + 1)
            ligne = ligne[:place] + alea.choice((b"\xFF", b"\x80", b"\xC3", b"\xF0\x9F", b"\xF5\x80\x80\x80")) + ligne[place:]
        contenu.append(ligne + alea.choice((b"\n", b"\n", b"\r\n")))
        taille += len(contenu[-1])
    if contenu and alea.random() < 0.5:
        contenu.append(contenu.pop().rstrip(b"\r\n") + b"fin")
    return b"".join(contenu)


def separations(alea):
    """Champs vides, absents ou en trop, et durées aux limites."""
    durees = ["", "0", "00", "00000", "000000", "7", "60000", "60001", "59999", "99999", "100000", "-1", "+1", " 1", "1 ", "1x", "é",
              "9223372036854775807", "9223372036854775808", "18446744073709551617", "٣"]
    ecrites = ["", "|", "||", "|||", "a", "a|", "a|1", "a|1|", "|1|", "||m", "|5|m|n|", "é|7|été", "a|1|\t", "a||", "a|b|c|d"]
    ecrites += ["%s|%s|%s" % (alea.choice(("INFO", "ERR", "", "é")), duree, suite) for duree in durees for suite in ("m", "m|n", "")]
    for _ in range(300):
        ecrites.append("".join(alea.choice("|||0123456789ab€\\\"{}") for _ in range(alea.randint(0, 24))))
    alea.shuffle(ecrites)
    return "\n".join(ecrites + ["fin|1|"]).encode()


def preparer(alea):
    entrees = [*aux_limites(), *longues()] + [("mélange %d" % rang, melange(alea)) for rang in range(30)]
    essais = [Essai(nom, "retenir", entree, retenir(entree)) for nom, entree in entrees]
    for rang in range(4):
        entree = separations(alea)
        essais.append(Essai("champs %d" % rang, "champs", entree, champs(entree)))
    return essais


# --- Exécution ---

def conclure(moteur, essais, reponses):
    fautes = 0
    for un, reponse in zip(essais, reponses):
        if reponse.code or reponse.message or reponse.sortie != un.sortie:
            fautes += 1
            if fautes > 5:
                continue
            place = next((rang for rang, (a, b) in enumerate(zip(reponse.sortie, un.sortie)) if a != b),
                         min(len(reponse.sortie), len(un.sortie)))
            print("%s, %s : code %d, %s\n    octet %d : %r au lieu de %r" % (
                moteur, un.nom, reponse.code, reponse.message[:300], place,
                reponse.sortie[max(0, place - 30):place + 60], un.sortie[max(0, place - 30):place + 60]))
    print("%s : %d entrées, %d écart(s)." % (moteur, len(essais), fautes))
    return fautes


def par_le_banc(essais, simple):
    noms = sorted({un.programme for un in essais})
    sources = {nom: (PROGRAMMES / (nom + ".nova")).read_bytes() for nom in noms}
    produits = invite.executer([
        invite.Demande(["build", *simple, "--rust", "rust", nom + ".nova"], {nom + ".nova": sources[nom]}) for nom in noms])
    for nom, produit in zip(noms, produits):
        if produit.code:
            raise invite.Panne("%s : traduction refusée\n%s" % (nom, produit.message))
    interpretes = invite.executer([
        invite.Demande(["run", un.programme + ".nova"], {un.programme + ".nova": sources[un.programme]}, un.entree)
        for un in essais], delai=600)
    natif.reunir([produit.ecrits for produit in produits])
    natifs = natif.lancer(natif.compiler("1"), [
        (noms.index(un.programme), invite.Demande([], {}, un.entree)) for un in essais], delai=600)
    return interpretes, natifs


def par_un_executable(moteur, essais, simple):
    suffixe = ".exe" if os.name == "nt" else ""
    with tempfile.TemporaryDirectory(prefix="lecture é ") as dossier, ThreadPoolExecutor(os.cpu_count()) as ouvriers:
        def construire(nom):
            programme = Path(dossier) / (nom + suffixe)
            subprocess.run([str(moteur), "build", *simple, str(PROGRAMMES / (nom + ".nova")), str(programme)],
                           check=True, timeout=300)
            return str(programme)
        noms = sorted({un.programme for un in essais})
        programmes = dict(zip(noms, ouvriers.map(construire, noms)))

        def lancer(commande, un):
            with tempfile.TemporaryDirectory() as vide:
                return corpus.lancer(commande, vide, invite.Demande([], {}, un.entree))
        interpretes = list(ouvriers.map(
            lambda un: lancer([str(moteur), "run", str(PROGRAMMES / (un.programme + ".nova"))], un), essais))
        natifs = list(ouvriers.map(lambda un: lancer([programmes[un.programme]], un), essais))
    return interpretes, natifs


def main():
    options = argparse.ArgumentParser(description="Éprouve la lecture par lignes et la durée de vie des textes lus.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="entrées au hasard, 1 par défaut")
    options.add_argument("--cas", default="", metavar="MOT", help="seulement les entrées dont le nom contient ce mot")
    options.add_argument("--simple", action="store_true", help="sans réunir les étapes des chaînes")
    choix = options.parse_args()
    essais = [un for un in preparer(random.Random(choix.graine)) if choix.cas in un.nom]
    simple = ["--simple"] if choix.simple else []
    print("Graine %d." % choix.graine)
    try:
        if choix.moteur:
            interpretes, natifs = par_un_executable(choix.moteur.resolve(), essais, simple)
        else:
            interpretes, natifs = par_le_banc(essais, simple)
    except (invite.Panne, subprocess.SubprocessError) as panne:
        print(panne, file=sys.stderr)
        return 3
    return 1 if conclure("Interpréteur", essais, interpretes) + conclure("Natif", essais, natifs) else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
