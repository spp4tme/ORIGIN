"""Le parcours de l'édition moderne, sans réseau, en six étapes. S'arrête à la première attente non remplie.

  py -3 outils/demonstration.py                                 dans la machine virtuelle, voir outils/invite.py
  py -3 outils/demonstration.py --moteur target/release/nova    vrais exécutables et vraies connexions locales

Chaque commande lancée est affichée. Les étapes 2 à 5 emploient les bancs d'essai du dépôt, avec des
données tirées au hasard après la compilation. Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import invite
import natif

EXEMPLES = invite.RACINE / "examples"
OUTILS = invite.RACINE / "outils"


class Echec(Exception):
    pass


def attendre(quoi, obtenu, attendu):
    if obtenu != attendu:
        raise Echec("%s\n  attendu : %r\n  obtenu  : %r" % (quoi, attendu, obtenu))
    print("  %-46s %s" % (quoi, " ".join(str(obtenu).split())[:90]))


def executeur(moteur):
    """Lance une commande nova sur ces fichiers, par un vrai exécutable ou par la machine virtuelle."""
    if not moteur:
        return lambda arguments, fichiers: invite.executer([invite.Demande(arguments, fichiers)])[0]

    def lancer(arguments, fichiers):
        with tempfile.TemporaryDirectory(prefix="démo é ") as dossier:
            for nom, contenu in fichiers.items():
                (Path(dossier) / nom).write_bytes(contenu)
            proc = subprocess.run([str(moteur), *arguments], cwd=dossier, capture_output=True, timeout=300, check=False)
            ecrits = {un.name: un.read_bytes() for un in Path(dossier).iterdir() if un.name not in fichiers}
            return invite.Reponse(proc.returncode, 0, proc.stdout, proc.stderr, ecrits)
    return lancer


def natif_de(moteur, lancer, source):
    """Sortie de l'exécutable produit depuis ce source."""
    if not moteur:
        natif.reunir([lancer(["build", "--rust", "rust", "p.nova"], {"p.nova": source}).ecrits])
        return natif.lancer(natif.compiler("1"), [(0, invite.Demande([], {}))])[0].texte
    with tempfile.TemporaryDirectory(prefix="démo é ") as dossier:
        chemin, produit = Path(dossier) / "p.nova", Path(dossier) / ("p" + (".exe" if os.name == "nt" else ""))
        chemin.write_bytes(source)
        subprocess.run([str(moteur), "build", str(chemin), str(produit)], check=True, timeout=300)
        return subprocess.run([str(produit)], capture_output=True, timeout=60, check=True).stdout.decode("utf-8")


def langage(moteur, lancer):
    source = (EXEMPLES / "next" / "points.nova").read_bytes()
    neuf = source.replace(b"6 : points 7", b"9 : points 7")
    fautif = source.replace(b"rounds * rate", b"rounds * rat")
    if source in (neuf, fautif):
        raise Echec("examples/next/points.nova n'est plus celui de la démonstration")
    attendre("nova run points.nova, six tours", lancer(["run", "p.nova"], {"p.nova": source}).texte, "42\n")
    attendre("le même, neuf tours", lancer(["run", "p.nova"], {"p.nova": neuf}).texte, "63\n")
    comparee = lancer(["compare", "p.nova"], {"p.nova": neuf})
    attendre("nova compare, avec la machine virtuelle", comparee.texte.splitlines()[-1:], ["Même réponse."])
    attendre("nova build, puis l'exécutable", natif_de(moteur, lancer, neuf), "63\n")
    refus = lancer(["check", "p.nova"], {"p.nova": fautif})
    attendre("un nom mal écrit", (refus.code, refus.message.splitlines()[0].split(": ", 1)[1]),
             (1, "erreur[N401]: nom « rat » inconnu"))
    ancien = (EXEMPLES / "tours.nova").read_bytes()
    attendre("un source historique, examples/tours.nova", lancer(["run", "t.nova"], {"t.nova": ancien}).texte, "42\n")
    compile_ = lancer(["compile", "t.nova", "t.nvc"], {"t.nova": ancien})
    attendre("son bytecode", lancer(["exec", "t.nvc"], {"t.nvc": compile_.ecrits["t.nvc"]}).texte, "42\n")


def cout(_, lancer):
    source = (EXEMPLES / "next" / "parcours.nova").read_bytes()
    texte = lancer(["cost", "p.nova"], {"p.nova": source}).texte
    attendre("nova cost, trois étapes", texte.split(" : ", 1)[1], "3 étapes en 1 parcours, keep + map + sum. Aucune liste intermédiaire.\n")
    effets = b"nova next\nn int : seen gives int\n    n : show\n    give n\nend\n[1, 2] : map seen : map seen : ignore\n"
    texte = lancer(["cost", "p.nova"], {"p.nova": effets}).texte
    attendre("nova cost, deux étapes qui affichent", texte.splitlines()[0].split(" : ", 1)[1],
             "2 étapes en 2 parcours, map | map. 1 liste intermédiaire.")


def outil(nom, *options):
    """Une étape faite par un banc d'essai du dépôt."""
    def etape(moteur, _):
        commande = [sys.executable, str(OUTILS / nom), *options, *(["--moteur", str(moteur)] if moteur else [])]
        proc = subprocess.run(commande, capture_output=True, timeout=1800, check=False, env={**os.environ, "PYTHONUTF8": "1"})
        lignes = proc.stdout.decode("utf-8", "replace").splitlines()
        for ligne in lignes[-9:]:
            print("  " + ligne[:170])
        if proc.returncode:
            raise Echec("%s : code %d\n%s" % (nom, proc.returncode, proc.stderr.decode("utf-8", "replace")[-2000:]))
    return etape


def etapes(moteur, graine):
    graines = ("--graine", str(graine))
    yield "1. Une phrase NOVA, une faute, un ancien source", [langage]
    yield "2. Sites et journaux, face à des témoins écrits à part", [outil("applications.py", *graines)]
    # Avec de vrais exécutables, cet outil en déplace un, seul, et lui donne trois entrées.
    yield "3. Exécutables natifs", [outil("natif.py", "--cas", "" if moteur else "chaine")]
    yield "4. Jeu, relectures et durées", [outil("jeu.py", *graines)]
    yield "5. Service local, et bilan qui réemploie jeu et service", [
        outil("service.py", *graines), outil("bilan.py", *graines)]
    # Une charge gagnée et une charge difficile. Des durées n'ont de sens qu'avec de vrais exécutables.
    charges = [outil("mesurer.py", "--charge", nom) for nom in ("parcours", "journaux")] if moteur else [
        outil("mesurer.py", "--banc", "--charge", nom) for nom in ("parcours", "journaux")]
    yield "6. Ce que coûte une chaîne, et deux charges face à Rust", [cout, *charges]


def main():
    options = argparse.ArgumentParser(description="Parcours de démonstration de l'édition moderne.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon la machine virtuelle")
    options.add_argument("--graine", type=int, default=1, help="données tirées au hasard, 1 par défaut")
    options.add_argument("--etape", type=int, choices=range(1, 7), help="une seule étape")
    choix = options.parse_args()
    moteur = choix.moteur.resolve() if choix.moteur else None
    lancer, debut = executeur(moteur), time.monotonic()
    for rang, (titre, gestes) in enumerate(etapes(moteur, choix.graine), 1):
        if choix.etape in (None, rang):
            print(titre, flush=True)
            try:
                for geste in gestes:
                    geste(moteur, lancer)
                    sys.stdout.flush()
            except (Echec, invite.Panne, subprocess.SubprocessError, OSError, KeyError) as panne:
                print("ARRÊT à l'étape %d : %s" % (rang, panne))
                return 1
    print("Parcours terminé en %d s, chaque attente est remplie." % (time.monotonic() - debut))
    return 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
