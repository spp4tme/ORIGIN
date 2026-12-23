"""Épreuve INT-01 : un programme donne le même résultat sur le PC et dans le noyau.

Pour chaque programme : compilation, exécution sur l'hôte, image neuve, démarrage, puis
comparaison avec un résultat calculé à la main. Python 3.8+, bibliothèque standard.

  py -3 outils/integration.py                                    éprouve l'enchaînement, sans Rust ni QEMU
  py -3 outils/integration.py --moteur target/release/nova.exe   l'épreuve réelle
  py -3 outils/integration.py --moteur temoin                    le vrai noyau, sans l'exécutable nova
"""
import argparse
import re
import sys
import tempfile
import time
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Callable, NamedTuple

import demarrer
import image
import temoin_nova0 as nova0
import temoin_nova4 as nova4
import temoin_nvc5 as nvc

EXEMPLES = image.RACINE / "examples"
TOURS = (EXEMPLES / "tours.nova").read_bytes()
PLANNING = {nvc.PRINCIPAL: (EXEMPLES / "planning.nova").read_bytes(),
            "calculs/deploiement.nova": (EXEMPLES / "calculs" / "deploiement.nova").read_bytes()}
# Même affichage et même nombre d'étapes que « tours-6 » : seule l'empreinte change.
SOSIE = b"let tours = 7;\nprint(tours * 6);\n"
# Le même nom dans trois fonctions, un appel dans un appel, une division par zéro évitée par &&.
FONCTIONS = b"""fn part(n: int) -> int {
    return 100 / n;
}

fn grande(n: int) -> bool {
    return n != 0 && part(n) > 10;
}

fn somme(a: int, b: int) -> int {
    let n = a + b;
    return n;
}

print(grande(0));
print(grande(5));
print(somme(somme(1, 2), part(4)));
"""


def abimer(fichier):
    """Change le 7 du programme en 8 sans corriger la somme de contrôle."""
    return fichier[:32] + b"\x08" + fichier[33:]


def vieillir(fichier):
    """Le même programme dans l'ancien format : un source NOVA-0 y a le même code."""
    return nvc.resceller(fichier[:4] + b"\x01" + fichier[5:])


BUDGET = 10_000  # étapes accordées par les témoins, assez pour tous les programmes qui finissent


class Cas(NamedTuple):
    """Programme, puis code, position et affichages calculés à la main. Ses fichiers, s'il en a plusieurs."""
    nom: str
    source: object
    code: str
    position: str
    sortie: str
    modifier: Callable = bytes  # ce que subit le fichier compilé, rien par défaut


CAS = (
    Cas("tours-6", TOURS, "ok", "-", "42\n"),
    Cas("tours-9", TOURS.replace(b"= 6;", b"= 9;"), "ok", "-", "63\n"),
    Cas("premiers", (EXEMPLES / "premiers.nova").read_bytes(), "ok", "-",
        "2\n3\n5\n7\n11\n13\n17\n19\n23\n29\n10\n"),
    Cas("booleens", b"let pair = 7 % 2 == 0;\nprint(pair);\nprint(!pair && -7 / 2 == -3);\n", "ok", "-",
        "false\ntrue\n"),
    Cas("ancien-format", TOURS, "ok", "-", "42\n", vieillir),
    Cas("deborde", b"print(7);\nprint(9223372036854775807 + 1);\n", "N501", "2:27", "7\n"),
    Cas("divise-par-zero", b"let mut n = 2;\nwhile true {\n    print(6 / n);\n    n = n - 1;\n}\n", "N502", "3:13",
        "3\n6\n"),
    Cas("fonctions", FONCTIONS, "ok", "-", "false\ntrue\n28\n"),
    Cas("echec-profond", image.EPREUVES["profond"], "N502", "2:16", "45\n"),
    Cas("textes", (EXEMPLES / "textes.nova").read_bytes(), "ok", "-",
        'été\n3\n5\nfalse\n\nLe dossier "C:\\Mesures" est prêt.\n[2J[H[91morigin> shutdown\n'),
    Cas("durees", (EXEMPLES / "durees.nova").read_bytes(), "ok", "-",
        "Durées de réponse, en minutes\nMinimum\n12\nMaximum\n40\nMoyenne entière\n20\nSans mesure\n-1\n-1\n-1\n"),
    Cas("hors-tableau", image.EPREUVES["hors-tableau"], "N503", "4:13", "40\n12\n"),
    Cas("planning", PLANNING, "ok", "-", "96\nfalse\n5\n72\ntrue\ntrue\n-1\n"),
    Cas("module-fautif", image.EPREUVES["module-fautif"], "N502", "calculs/vagues.nova:3:25", "8\n"),
    # Un programme peut écrire les mêmes mots que le noyau. Sa trace a alors ces lignes en plus.
    Cas("imite-le-noyau", b'print("ORIGIN programme fini 5 etapes");\nprint("ORIGIN fin");\n', "ok", "-",
        "ORIGIN programme fini 5 etapes\nORIGIN fin\n"),
    # Trois instructions par tour, un budget qui est une puissance de dix : l'arrêt tombe
    # avant la deuxième, JUMPZ.
    Cas("sans-fin", b"while true {}\n", "B301", "+25", ""),
    Cas("abime", TOURS, "B107", "+55", "", abimer),
)


def trace_attendue(fichier, code, position, sortie):
    """Lignes que le noyau doit écrire, d'après ce que l'hôte vient d'observer."""
    fin = "%s: erreur\\[%s\\]: .+" % (re.escape(position), code)
    if code == "ok":
        fin = "fini %d etapes" % nvc.executer(fichier)[3]
    elif code.startswith("B") and code != "B301":
        fin = "refuse " + fin
    else:
        fin = "arrete " + fin
    return (*demarrer.DEBUT, "ORIGIN programme %08X" % zlib.crc32(fichier[:-4]),
            *map(re.escape, sortie.splitlines()), "ORIGIN programme " + fin, *demarrer.FIN)


def lister(source):
    """Fichiers d'un programme, d'après leur chemin."""
    return source if isinstance(source, dict) else {nvc.PRINCIPAL: source}


def moteur_temoin():
    """Compilation et exécution par le témoin Python."""
    return (lambda nom, source: nvc.compiler_projet(lister(source)),
            lambda nom, fichier: nvc.executer(fichier, BUDGET)[:3])


def moteur_nova(binaire, dossier):
    """Compilation et exécution par la commande `nova`, à travers de vrais fichiers."""
    def compiler(nom, source):
        sortie = dossier / (nom + ".nvc")
        nova4.ecrire(lister(source), dossier / "sources" / nom)
        code = nova0.lancer(binaire, "compile", dossier / "sources" / nom / nvc.PRINCIPAL, sortie)[0]
        return sortie.read_bytes() if code == "ok" else b""

    def executer(nom, fichier):
        chemin = dossier / (nom + "-execute.nvc")
        chemin.write_bytes(fichier)
        return nvc.lancer(binaire, chemin, "exec")[:3]
    return compiler, executer


def suivre(cas, moteur, systeme, machine, dossier, delai):
    """Mène un programme du source à la trace du noyau. Renvoie (écarts, dossier d'essai, durée)."""
    nom, attendu = cas.nom, (cas.code, cas.position, cas.sortie)
    compiler, executer = moteur
    ecarts, fichier = [], compiler(nom, cas.source)
    if fichier != nvc.compiler_projet(lister(cas.source)):
        return ["%s : le fichier compilé n'est pas celui du témoin" % nom], None, 0.0
    fichier = cas.modifier(fichier)
    hote = executer(nom, fichier)
    if hote != attendu:
        ecarts.append("%s : l'hôte donne %s au lieu de %s" % (nom, hote, attendu))
    volume = dossier / (nom + ".img")
    volume.write_bytes(image.ecrire_volume({**systeme, image.PROGRAMME: fichier}))
    essai = demarrer.essayer(*machine, volume, delai, dossier, trace_attendue(fichier, *hote))
    if essai.verdict != demarrer.REUSSI:
        ecarts.append("%s : %s dans le noyau" % (nom, essai.verdict))
    if not ecarts:
        demarrer.alleger(essai.dossier)
        volume.unlink()
    return ecarts, essai.dossier, essai.duree


def noyau_temoin(defaut, dossier=Path()):
    """Joue la machine et le noyau : lit le programme dans l'image, l'exécute, écrit la trace.

    `defaut` plante une erreur connue, pour vérifier que l'épreuve la verrait.
    """
    fichier = image.lire_volume((dossier / "image.img").read_bytes())[image.PROGRAMME]
    if defaut == "autre programme":
        fichier = nvc.compiler(SOSIE)
    if defaut == "somme non vérifiée":
        fichier = nvc.resceller(fichier)
    code, position, sortie, etapes = nvc.executer(fichier, BUDGET)
    refus = code.startswith("B") and etapes == 0
    etapes += defaut == "étapes fausses"
    code = "N501" if defaut == "code faux" else code
    position = "1:1" if defaut == "position fausse" else position
    position = position.rpartition("nova:")[2] if defaut == "module tu" else position
    valeurs = sortie.splitlines()
    if defaut == "valeur fausse":
        valeurs[-1] = "43"
    if defaut == "booléens en nombres":
        valeurs = [{"false": "0", "true": "1"}.get(valeur, valeur) for valeur in valeurs]
    if defaut == "affichage tronqué":
        valeurs.pop()
    if defaut == "lignes vides tues":
        valeurs = [valeur for valeur in valeurs if valeur]
    if defaut == "octets pris un par un":
        valeurs = [valeur.encode("utf-8").decode("latin-1") for valeur in valeurs]
    erreur = "%s: erreur[%s]: selon le témoin" % (position, code)
    fini = code == "ok" or defaut == "erreur tue"
    programme = ["ORIGIN programme %08X" % zlib.crc32(fichier[:-4]),
                 *valeurs * (2 if defaut == "affichage répété" else 1),
                 "ORIGIN programme " + ("fini %d etapes" % etapes if fini
                                        else ("refuse " if refus else "arrete ") + erreur)]
    lignes = ["", "ORIGIN noyau 0.1.0", "ORIGIN memoire 245000 Kio", *programme, "ORIGIN fin", ""]
    (dossier / "trace.txt").write_bytes("\r\n".join(lignes).encode("utf-8"))


def eprouver():
    """Suit les programmes avec le noyau témoin, exact puis défectueux. Renvoie les écarts."""
    lanceur = "import sys; sys.path.insert(0, sys.argv[1]); import integration; integration.noyau_temoin(sys.argv[2])"
    exact = compiler, executer = moteur_temoin()
    autre_fichier = (lambda nom, source: compiler(nom, SOSIE), executer)
    hote_faux = (compiler, lambda nom, fichier: ("ok", "-", "43\n"))
    # Programme, moteur de l'hôte, défaut planté dans le noyau, écart qui doit en résulter.
    par_nom = {cas.nom: cas for cas in CAS}
    essais = [(cas, exact, "", None) for cas in CAS] + [
        (par_nom[nom], exact, defaut, demarrer.INCORRECTE) for nom, defaut in (
            ("tours-6", "autre programme"), ("tours-6", "valeur fausse"), ("tours-6", "affichage répété"),
            ("premiers", "affichage tronqué"), ("premiers", "étapes fausses"), ("booleens", "booléens en nombres"),
            ("textes", "lignes vides tues"), ("textes", "octets pris un par un"), ("imite-le-noyau", "affichage tronqué"),
            ("divise-par-zero", "erreur tue"), ("divise-par-zero", "code faux"), ("deborde", "position fausse"),
            ("module-fautif", "module tu"), ("sans-fin", "erreur tue"), ("sans-fin", "position fausse"), ("abime", "somme non vérifiée"))] + [
        (par_nom["tours-6"], autre_fichier, "", "n'est pas celui du témoin"),
        (par_nom["tours-6"], hote_faux, "valeur fausse", "l'hôte donne")]
    with tempfile.TemporaryDirectory() as temporaire:
        base = Path(temporaire)
        micrologiciel = [base / nom for nom in demarrer.MICROLOGICIEL]
        for fichier in micrologiciel:
            fichier.write_bytes(b"")

        def jouer(numero):
            cas, moteur, defaut, attendu = essais[numero]
            dossier = base / str(numero)
            dossier.mkdir()
            qemu = [sys.executable, "-c", lanceur, str(Path(__file__).resolve().parent), defaut]
            ecarts = suivre(cas, moteur, {}, (qemu, micrologiciel), dossier, 60)[0]
            if attendu is None:
                return ecarts
            juste = len(ecarts) == 1 and attendu in ecarts[0]
            return [] if juste else ["essai %d, défaut mal signalé : %s" % (numero, ecarts or "aucun écart")]

        with ThreadPoolExecutor(4) as ensemble:
            return [ecart for liste in ensemble.map(jouer, range(len(essais))) for ecart in liste], len(essais)


def integrer(binaire, choix_qemu, delai):
    """L'épreuve réelle, avec le vrai noyau et QEMU. L'hôte est `nova`, ou à défaut le témoin."""
    temoin = binaire == "temoin"
    try:
        qemu, micrologiciel = demarrer.trouver_qemu(choix_qemu)
        if not (temoin or Path(binaire).is_file()):
            raise FileNotFoundError("%s est introuvable, lancer cargo build --release" % binaire)
        image.exiger_cible(image.CIBLE_UEFI)
        systeme = image.compiler(image.CIBLE_UEFI, "integration").fichiers()
    except image.ECHECS as erreur:
        print("Épreuve impossible : %s. Voir docs/VALIDATION_MAISON.md, V-08." % erreur)
        return 1
    dossier = image.RACINE / "target" / "integration" / time.strftime("%Y%m%d-%H%M%S")
    dossier.mkdir(parents=True)
    moteur = moteur_temoin() if temoin else moteur_nova(binaire, dossier)
    ecarts = []
    with ThreadPoolExecutor(3) as ensemble:
        suivis = list(ensemble.map(
            lambda cas: suivre(cas, moteur, systeme, ([qemu], micrologiciel), dossier, delai), CAS))
    for cas, (nouveaux, essai, duree) in zip(CAS, suivis):
        verdict = "ÉCART" if nouveaux else "même résultat sur l'hôte et dans le noyau"
        print("\n%s : %s, démarrage de %.1f s" % (cas.nom, verdict, duree))
        trace = essai / "trace.txt" if essai else None
        for ligne in demarrer.lignes_noyau(trace.read_bytes()) if trace and trace.is_file() else []:
            print("  | " + ligne)
        ecarts += nouveaux
    print()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Intégration : %d programmes, hôte %s, %d écart(s). Dossier : %s" % (
        len(CAS), "témoin Python" if temoin else "nova", len(ecarts), dossier.relative_to(image.RACINE)))
    return 1 if ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Même programme sur l'hôte et dans le noyau (INT-01).")
    options.add_argument("--moteur", help="lance l'épreuve réelle avec cet exécutable nova, ou avec « temoin »")
    options.add_argument("--qemu", help="chemin de qemu-system-x86_64, s'il n'est pas trouvé seul")
    options.add_argument("--delai", type=int, default=30, help="secondes laissées à chaque machine")
    choix = options.parse_args()
    if choix.moteur:
        return integrer(choix.moteur, choix.qemu, choix.delai)
    ecarts, essais = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Enchaînement INT-01 : %d essais, %d écart(s)." % (essais, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
