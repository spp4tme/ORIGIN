"""Épreuve INT-01 : un programme donne le même résultat sur le PC et dans le noyau.

Pour chaque programme : compilation, exécution sur l'hôte, image neuve, démarrage, puis
comparaison avec un résultat calculé à la main. Python 3.8+, bibliothèque standard.

  py -3 outils/integration.py                                    éprouve l'enchaînement, sans Rust ni QEMU
  py -3 outils/integration.py --moteur target/release/nova.exe   l'épreuve réelle
"""
import argparse
import re
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import demarrer
import image
import temoin_nova0 as nova0
import temoin_nvc as nvc

TOURS = (image.RACINE / "examples" / "tours.nova").read_bytes()
# Nom, source, puis code, position et affichages calculés à la main.
CAS = (
    ("tours-6", TOURS, "ok", "-", "42\n"),
    ("tours-9", TOURS.replace(b"= 6;", b"= 9;"), "ok", "-", "63\n"),
    ("deborde", b"print(7);\nprint(9223372036854775807 + 1);\n", "N501", "2:27", "7\n"),
    ("abime", TOURS, "B107", "+55", ""),
)
# Même affichage et même nombre d'étapes que « tours-6 » : seule l'empreinte change.
SOSIE = b"let tours = 7;\nprint(tours * 6);\n"


def abimer(fichier):
    """Change le 7 du programme en 8 sans corriger la somme de contrôle."""
    return fichier[:32] + b"\x08" + fichier[33:]


def trace_attendue(fichier, code, position, sortie):
    """Lignes que le noyau doit écrire, d'après ce que l'hôte vient d'observer."""
    erreur = r"%s: erreur\[%s\]: .+" % (re.escape(position), code)
    if code.startswith("B"):
        return (*demarrer.DEBUT, "ORIGIN programme refuse " + erreur, *demarrer.FIN)
    fin = "fini %d etapes" % nvc.executer(fichier)[3] if code == "ok" else "arrete " + erreur
    return (*demarrer.DEBUT, "ORIGIN programme %08X" % int.from_bytes(fichier[-4:], "little"),
            *sortie.splitlines(), "ORIGIN programme " + fin, *demarrer.FIN)


def moteur_temoin():
    """Compilation et exécution par le témoin Python."""
    return lambda nom, source: nvc.compiler(source), lambda nom, fichier: nvc.executer(fichier)[:3]


def moteur_nova(binaire, dossier):
    """Compilation et exécution par la commande `nova`, à travers de vrais fichiers."""
    def compiler(nom, source):
        entree, sortie = dossier / (nom + ".nova"), dossier / (nom + ".nvc")
        entree.write_bytes(source)
        code = nova0.lancer(binaire, "compile", entree, sortie)[0]
        return sortie.read_bytes() if code == "ok" else b""

    def executer(nom, fichier):
        chemin = dossier / (nom + "-execute.nvc")
        chemin.write_bytes(fichier)
        return nova0.lancer(binaire, "exec", chemin)[:3]
    return compiler, executer


def suivre(cas, moteur, noyau, machine, dossier, delai):
    """Mène un programme du source à la trace du noyau. Renvoie (écarts, dossier d'essai)."""
    nom, source, *attendu = cas
    compiler, executer = moteur
    ecarts, fichier = [], compiler(nom, source)
    if fichier != nvc.compiler(source):
        return ["%s : le fichier compilé n'est pas celui du témoin" % nom], None
    if nom == "abime":
        fichier = abimer(fichier)
    hote = executer(nom, fichier)
    if list(hote) != attendu:
        ecarts.append("%s : l'hôte donne %s au lieu de %s" % (nom, list(hote), attendu))
    volume = dossier / (nom + ".img")
    volume.write_bytes(image.ecrire_volume({image.CHARGEUR: noyau, image.PROGRAMME: fichier}))
    verdict, essai, _ = demarrer.essayer(*machine, volume, delai, dossier, trace_attendue(fichier, *hote))
    if verdict != demarrer.REUSSI:
        ecarts.append("%s : %s dans le noyau" % (nom, verdict))
    return ecarts, essai


def noyau_temoin(defaut):
    """Joue la machine et le noyau : lit le programme dans l'image, l'exécute, écrit la trace.

    `defaut` plante une erreur connue, pour vérifier que l'épreuve la verrait.
    """
    fichier = image.lire_volume(Path("image.img").read_bytes())[image.PROGRAMME]
    if defaut == "autre programme":
        fichier = nvc.compiler(SOSIE)
    if defaut == "somme non vérifiée":
        fichier = nvc.resceller(fichier)
    code, position, sortie, etapes = nvc.executer(fichier)
    etapes += defaut == "étapes fausses"
    position = "1:1" if defaut == "position fausse" else position
    valeurs = [int(ligne) + (defaut == "valeur fausse") for ligne in sortie.splitlines()]
    erreur = "%s: erreur[%s]: selon le témoin" % (position, code)
    if code.startswith("B"):
        programme = ["ORIGIN programme refuse " + erreur]
    else:
        fini = code == "ok" or defaut == "erreur tue"
        programme = ["ORIGIN programme %08X" % int.from_bytes(fichier[-4:], "little"),
                     *map(str, valeurs * (2 if defaut == "affichage répété" else 1)),
                     "ORIGIN programme " + ("fini %d etapes" % etapes if fini else "arrete " + erreur)]
    lignes = ["", "ORIGIN noyau 0.1.0", "ORIGIN memoire 245000 Kio", *programme, "ORIGIN fin", ""]
    Path("trace.txt").write_bytes("\r\n".join(lignes).encode("utf-8"))


def eprouver():
    """Suit les programmes avec le noyau témoin, exact puis défectueux. Renvoie les écarts."""
    lanceur = "import sys; sys.path.insert(0, sys.argv[1]); import integration; integration.noyau_temoin(sys.argv[2])"
    exact = compiler, executer = moteur_temoin()
    autre_fichier = (lambda nom, source: compiler(nom, SOSIE), executer)
    hote_faux = (compiler, lambda nom, fichier: ("ok", "-", "43\n"))
    # Programme, moteur de l'hôte, défaut planté dans le noyau, écart qui doit en résulter.
    essais = [(cas, exact, "", None) for cas in CAS] + [
        (CAS[0], exact, "autre programme", demarrer.INCORRECTE),
        (CAS[0], exact, "valeur fausse", demarrer.INCORRECTE),
        (CAS[0], exact, "affichage répété", demarrer.INCORRECTE),
        (CAS[0], exact, "étapes fausses", demarrer.INCORRECTE),
        (CAS[2], exact, "erreur tue", demarrer.INCORRECTE),
        (CAS[2], exact, "position fausse", demarrer.INCORRECTE),
        (CAS[3], exact, "somme non vérifiée", demarrer.INCORRECTE),
        (CAS[0], autre_fichier, "", "n'est pas celui du témoin"),
        (CAS[0], hote_faux, "valeur fausse", "l'hôte donne")]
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
            ecarts, _ = suivre(cas, moteur, b"noyau", (qemu, micrologiciel), dossier, 60)
            if attendu is None:
                return ecarts
            juste = len(ecarts) == 1 and attendu in ecarts[0]
            return [] if juste else ["essai %d, défaut mal signalé : %s" % (numero, ecarts or "aucun écart")]

        with ThreadPoolExecutor(4) as ensemble:
            return [ecart for liste in ensemble.map(jouer, range(len(essais))) for ecart in liste], len(essais)


def integrer(binaire, choix_qemu, delai):
    """L'épreuve réelle : `nova`, le vrai noyau et QEMU."""
    try:
        qemu, micrologiciel = demarrer.trouver_qemu(choix_qemu)
        if not Path(binaire).is_file():
            raise FileNotFoundError("%s est introuvable, lancer cargo build --release" % binaire)
        image.exiger_cible(image.CIBLE_UEFI)
        noyau = image.compiler(image.CIBLE_UEFI, "integration")
    except image.ECHECS as erreur:
        print("Épreuve impossible : %s. Voir docs/VALIDATION_MAISON.md, V-08." % erreur)
        return 1
    dossier = image.RACINE / "target" / "integration" / time.strftime("%Y%m%d-%H%M%S")
    dossier.mkdir(parents=True)
    ecarts = []
    for cas in CAS:
        nouveaux, essai = suivre(cas, moteur_nova(binaire, dossier), noyau, ([qemu], micrologiciel), dossier, delai)
        print("\n%s : %s" % (cas[0], "ÉCART" if nouveaux else "même résultat sur l'hôte et dans le noyau"))
        trace = essai / "trace.txt" if essai else None
        for ligne in demarrer.lignes_noyau(trace.read_bytes()) if trace and trace.is_file() else []:
            print("  | " + ligne)
        ecarts += nouveaux
    print()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Intégration : %d programmes, %d écart(s). Dossier : %s" % (
        len(CAS), len(ecarts), dossier.relative_to(image.RACINE)))
    return 1 if ecarts else 0


def main():
    options = argparse.ArgumentParser(description="Même programme sur l'hôte et dans le noyau (INT-01).")
    options.add_argument("--moteur", help="exécutable nova : lance l'épreuve réelle")
    options.add_argument("--qemu", help="chemin de qemu-system-x86_64, s'il n'est pas trouvé seul")
    options.add_argument("--delai", type=int, default=60, help="secondes laissées à chaque machine")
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
