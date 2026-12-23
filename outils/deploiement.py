"""Vérifie le calcul de déploiement écrit en NOVA, sans reprendre sa formule.

La référence compte les vagues une par une et essaie chaque taille, de la plus petite à la plus
grande. Elle contrôle aussi les réponses attendues par la suite deploiement.test. Le témoin NOVA-2
exécute ensuite examples/calculs/deploiement.nova. Avec --moteur, les mêmes appels passent par
« nova call --json », et sa réponse par le lecteur JSON de Python. La suite et la démonstration de
docs/DEMOS.md sont alors jouées. Contrats : docs/APPEL.md et docs/TESTER.md. Python 3.8+,
bibliothèque standard.

  py -3 outils/deploiement.py
  py -3 outils/deploiement.py --moteur target/release/nova.exe
"""
import argparse
import json
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova0 as nova0
import temoin_nova2 as nova2
import temoin_nova4 as nova4

RACINE = Path(__file__).resolve().parents[1]
SOURCE = RACINE / "examples" / "calculs" / "deploiement.nova"
SUITE = SOURCE.with_suffix(".test")
ECART = RACINE / "target" / "deploiement" / "premier-ecart.txt"
MAX, MIN = 2 ** 63 - 1, -2 ** 63
ERREUR = ["code", "file", "line", "column", "end_line", "end_column", "message", "help"]  # clés d'une erreur en JSON

# Calculés à la main. Les sept premiers viennent de la demande d'Anthony.
FIXES = [
    ("duree", (30, 4, 12), 96), ("tient", (30, 4, 12, 90), False), ("minimum", (30, 12, 90), 5),
    ("duree", (30, 5, 12), 72), ("tient", (30, 5, 12, 90), True), ("tient", (30, 5, 12, 72), True),
    ("minimum", (30, 12, 11), -1),
    ("vagues", (MAX, 1), MAX), ("vagues", (MAX, MAX), 1), ("vagues", (MAX, MAX - 1), 2),
    ("duree", (MAX, 1, 1), MAX), ("duree", (MAX, 1, 2), "N501"), ("duree", (MIN, MIN, MIN), -1),
    ("tient", (MAX, 1, 2, MAX), False), ("tient", (MAX, 1, 1, MAX), True), ("tient", (30, 5, 12, MIN), False),
    ("minimum", (MAX, 1, MAX), 1), ("minimum", (MAX, 2, MAX), 3), ("minimum", (1, MIN, MAX), -1),
]
GENRES = ("quelconque", "un par un", "divisible", "un poste de plus", "créneau trop court", "valeur impossible")


def compter(postes, simultanes):
    vagues = 0
    while postes > 0:
        postes -= simultanes
        vagues += 1
    return vagues


def attendre(postes, simultanes, minutes, creneau):
    """Chaque appel possible avec ces valeurs, et sa réponse."""
    vagues = compter(postes, simultanes) if min(postes, simultanes) > 0 else -1
    duree = vagues * minutes if min(postes, simultanes, minutes) > 0 else -1
    tailles = range(1, postes + 1) if min(minutes, creneau) > 0 else ()
    return [
        ("vagues", (postes, simultanes), vagues),
        ("duree", (postes, simultanes, minutes), duree),
        ("tient", (postes, simultanes, minutes, creneau), duree > 0 and duree <= creneau),
        ("minimum", (postes, minutes, creneau),
         next((taille for taille in tailles if compter(postes, taille) * minutes <= creneau), -1)),
    ]


def repondre(nom, valeurs):
    """Réponse à un seul appel : écrite à la main, ou calculée par la référence."""
    for autre, connues, reponse in FIXES:
        if (autre, connues) == (nom, valeurs):
            return reponse
    postes, minutes, creneau = valeurs if nom == "minimum" else (valeurs[0], *(*valeurs[2:], 1, 1)[:2])
    simultanes = 1 if nom == "minimum" else valeurs[1]
    return next(reponse for autre, _, reponse in attendre(postes, simultanes, minutes, creneau) if autre == nom)


def tirer(alea, genre):
    postes, simultanes, minutes = alea.randint(1, 60), alea.randint(1, 15), alea.randint(2, 45)
    if genre == "un par un":
        simultanes = 1
    elif genre in ("divisible", "un poste de plus"):
        postes = simultanes * alea.randint(1, 6) + (genre == "un poste de plus")
    juste = compter(postes, simultanes) * minutes
    creneau = alea.choice([juste, juste - 1, alea.randint(1, 600)])
    if genre == "créneau trop court":
        creneau = alea.randint(1, minutes - 1)
    valeurs = [postes, simultanes, minutes, creneau]
    if genre == "valeur impossible":
        for rang in alea.sample(range(4), alea.randint(1, 2)):
            valeurs[rang] = alea.choice([0, -1, -alea.randint(1, 60)])
    return valeurs


def montrer(nom, valeurs, reponse):
    return "%s(%s) = %s" % (nom, ", ".join(map(ecrire, valeurs)), reponse)


def ecrire(valeur):
    return str(valeur).lower() if isinstance(valeur, bool) else str(valeur)


class Temoin:
    """Le programme NOVA exécuté par le témoin Python. Réponse : (résultat, position, valeur, étapes)."""

    nom = "témoin"

    def __init__(self, source=SOURCE):
        self.programme = nova2.Bibliotheque(source.read_bytes())

    def appeler(self, nom, valeurs):
        return self.programme.appeler(nom, valeurs)


class Nova:
    """Le vrai exécutable. Une réponse mal formée lève une erreur."""

    nom = "nova"

    def __init__(self, binaire):
        self.binaire = str(Path(binaire).resolve())  # Windows ne trouve pas un chemin relatif

    def demander(self, *arguments):
        """Code de retour et objet reçu."""
        proc = subprocess.run([self.binaire, "call", *map(str, arguments)], capture_output=True, timeout=30, check=False)
        lignes = proc.stdout.decode("ascii").splitlines()
        reponse = json.loads(lignes[0]) if len(lignes) == 1 and not proc.stderr else {}
        cles = ["version", "verdict", "type", "value", "steps", "error"]
        if list(reponse) != cles or reponse["version"] != 1 or reponse["error"] and list(reponse["error"]) != ERREUR:
            raise ValueError("réponse hors du contrat : %r, %r" % (proc.stdout, proc.stderr))
        return proc.returncode, reponse

    def appeler(self, nom, valeurs):
        code, reponse = self.demander("--json", SOURCE, nom, *map(ecrire, valeurs))
        valeur, erreur = reponse["value"], reponse["error"]
        if erreur:
            ensemble = (4, "failed", None, None)
            resultat = erreur["code"], "%d:%d" % (erreur["line"], erreur["column"]), valeur, reponse["steps"]
        else:
            ensemble = (0, "ok", "bool" if isinstance(valeur, bool) else "int", valeur)
            resultat = "ok", "-", valeur, reponse["steps"]
        if (code, reponse["verdict"], reponse["type"], valeur) != ensemble:
            raise ValueError("réponse contradictoire : code %d, %r" % (code, reponse))
        return resultat


def verifier_calculs(moteur, essais, graine):
    """Compare chaque réponse à la référence. Le premier écart est conservé dans target."""
    alea, temoin = random.Random(graine), Temoin()
    cas = [appel for numero in range(essais) for appel in attendre(*tirer(alea, GENRES[numero % len(GENRES)]))]

    def verifier(appel):
        nom, valeurs, attendu = appel
        obtenu = moteur.appeler(nom, valeurs)
        # 1 et true sont égaux pour Python : comparer aussi les types.
        juste = obtenu[0] == attendu if attendu == "N501" else (obtenu[0], type(obtenu[2]), obtenu[2]) == (
            "ok", type(attendu), attendu)
        if moteur.nom != temoin.nom and obtenu != temoin.appeler(nom, valeurs):
            return montrer(nom, valeurs, attendu), "%s, et le témoin %s" % (obtenu, temoin.appeler(nom, valeurs))
        if juste and nom == "minimum" and attendu > 1:  # avec un poste de moins, le créneau est dépassé
            postes, minutes, creneau = valeurs
            obtenu = moteur.appeler("duree", (postes, attendu - 1, minutes))
            juste = obtenu[0] == "N501" or obtenu[2] > creneau
        return None if juste else (montrer(nom, valeurs, attendu), obtenu)

    with ThreadPoolExecutor() as ensemble:
        ecarts = [ecart for ecart in ensemble.map(verifier, FIXES + cas) if ecart]
    if ecarts:
        ECART.parent.mkdir(parents=True, exist_ok=True)
        ECART.write_text("graine %d, moteur %s\nattendu %s\nobtenu  %s\n" % (graine, moteur.nom, *ecarts[0]),
                         encoding="utf-8")
        print("ÉCART attendu %s\n      obtenu  %s\n      conservé dans %s" % (*ecarts[0], ECART.relative_to(RACINE)))
    print("Déploiement : %d cas fixes et %d au hasard, %d appels, graine %d, moteur %s, %d écart(s)." % (
        len(FIXES), essais, len(FIXES) + len(cas), graine, moteur.nom, len(ecarts)))
    return len(ecarts)


def verifier_demandes(moteur):
    """Réponses fixées d'avance, hors des calculs réussis : (arguments, code de retour, verdict, erreur, place)."""
    corpus = RACINE / "corpus" / "nova-2"
    with tempfile.TemporaryDirectory(prefix="nova é ") as dossier:  # un espace et un accent dans le chemin
        simple, vide = Path(dossier, "simple.nova"), Path(dossier, "vide.nova")
        simple.write_bytes(b"fn meme(n: int) -> int { return n; }\nfn non(b: bool) -> bool { return !b; }\n"
                           b"fn boucle() -> int {\n    while true { }\n    return 0;\n}\n")
        vide.write_bytes(b"")
        cas = [
            ((simple, "meme", MIN), 0, "ok", None, MIN),
            ((simple, "meme", "-0"), 0, "ok", None, 0),
            ((simple, "non", "true"), 0, "ok", None, False),
            ((simple, "non", "1"), 2, "misused", "N606", None),
            ((simple, "meme", "false"), 2, "misused", "N606", None),
            ((simple, "meme"), 2, "misused", "N603", None),
            ((simple, "meme", 1, 2), 2, "misused", "N603", None),
            ((simple, "meme", "--json"), 2, "misused", "N604", None),
            ((simple, "Meme", 1), 2, "misused", "N602", None),
            ((vide, "meme", 1), 2, "misused", "N602", None),
            ((simple, "meme", MAX + 1), 2, "misused", "N605", None),
            ((simple, "meme", MIN - 1), 2, "misused", "N605", None),
            ((simple, "boucle"), 4, "failed", "B301", "4:5"),
            (("--budget", 2, simple, "meme", 7), 4, "failed", "B301", "1:1"),
            (("--budget", 3, simple, "meme", 7), 0, "ok", None, 7),
            ((RACINE / "examples" / "fonctions.nova", "maximum", 1, 2), 1, "refused", "N601", "12:1"),
            ((corpus / "retour-non-garanti.nova", "f"), 1, "refused", "N408", "5:1"),
            ((dossier, "meme", 1), 3, "unreadable", None, None),
            ((Path(dossier, "absent.nova"), "meme", 1), 3, "unreadable", None, None),
        ]
        cas += [((simple, "meme", texte), 2, "misused", "N604", None)
                for texte in ("", "+1", "01", "-", "--1", " 1", "1.0", "True", "１", "1);print(2", "é\"\\\x1b[31m", "😀" * 50)]
        ecarts = 0
        for arguments, *attendu in cas:
            code, reponse = moteur.demander("--json", *arguments)
            erreur = reponse["error"]
            place = reponse["value"] if not erreur else None
            if erreur and erreur["line"]:
                place = "%d:%d" % (erreur["line"], erreur["column"])
            obtenu = [code, reponse["verdict"], erreur and erreur["code"], place]
            if obtenu != attendu or erreur and not erreur["message"]:
                ecarts += 1
                print("ÉCART %s\n  attendu %r\n  obtenu  %r" % (arguments, attendu, obtenu))
        # Guillemet, barre et accent reviennent intacts, un caractère de commande devient un point.
        for texte, visible in ("é\"\\\x1b[31m", "« é\"\\·[31m »"), ("😀" * 50, "« %s… »" % ("😀" * 40)):
            message = moteur.demander("--json", simple, "meme", texte)[1]["error"]["message"]
            if visible not in message:
                ecarts += 1
                print("ÉCART message %r sans %r" % (message, visible))
    print("Demandes : %d cas lus par un lecteur JSON, %d écart(s)." % (len(cas), ecarts))
    return ecarts


def verifier_demonstration(moteur):
    """Joue les commandes du document, une par une, et compare leur réponse et leur code."""
    texte = (RACINE / "docs" / "DEMOS.md").read_text("utf-8")
    commandes = re.findall(r"^target\\release\\nova\.exe (.+)\n```\n\nRéponse : `([^`]+)`, code (\d)\.", texte, re.M)
    ecarts = texte.count("target\\release\\nova.exe ") - len(commandes)  # une commande sans réponse annoncée
    for commande, attendu, code in commandes:
        proc = subprocess.run([moteur.binaire, *commande.split()], capture_output=True, cwd=str(RACINE), timeout=30)
        sortie, erreur = proc.stdout.decode("utf-8").rstrip("\r\n"), proc.stderr.decode("utf-8")
        juste = (sortie, erreur) == (attendu, "") if code == "0" else not sortie and attendu in erreur
        if not juste or proc.returncode != int(code):
            ecarts += 1
            print("ÉCART %s\n  attendu %s, code %s\n  obtenu  %s%s, code %d" % (
                commande, attendu, code, sortie, erreur, proc.returncode))
    print("Démonstration : %d commandes du document rejouées, %d écart(s)." % (len(commandes), ecarts))
    return ecarts


def verifier_suite(binaire):
    """Chaque attente de la suite est juste, et nova la voit passer."""
    source, *cas = [ligne for ligne in SUITE.read_text("utf-8").splitlines() if ligne and not ligne.startswith("//")]
    ecarts, nombre = [] if source == 'source "%s";' % SOURCE.name else ["source inattendu : " + source], 0
    for ligne in cas:
        trouve = re.fullmatch(r"(\w+)\((-?\d+(?:, -?\d+)*)\) == (?:error )?(.+);", ligne)
        if not trouve:
            ecarts += [] if re.fullmatch(r"budget \d+;", ligne) else ["ligne non comprise : " + ligne]
            continue
        nom, valeurs, attendu = trouve.groups()
        juste = ecrire(repondre(nom, tuple(map(int, valeurs.split(", ")))))
        ecarts += [] if attendu == juste else ["%s, la référence donne %s" % (ligne, juste)]
        nombre += 1
    if binaire:
        proc = subprocess.run([binaire, "test", str(SUITE)], capture_output=True, timeout=30, check=False)
        rapport = proc.stdout.decode("utf-8").splitlines() or [""]
        if proc.returncode or not rapport[-1].startswith("%d cas réussis" % nombre) or len(rapport) != nombre + 1:
            ecarts.append("nova test, code %d : %s" % (proc.returncode, proc.stderr.decode("utf-8")))
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Suite : %d attentes recalculées%s, %d écart(s)." % (nombre, ", puis jouées par nova" if binaire else "",
                                                                 len(ecarts)))
    return len(ecarts)


def verifier_exemples(binaire):
    """Le programme d'un seul fichier et celui qui importe la bibliothèque font la même chose, en autant d'étapes."""
    seul, reparti = (RACINE / "examples" / nom for nom in ("vagues.nova", "planning.nova"))
    fonctions = SOURCE.read_bytes().split(b"\n\n", 1)[1]
    attendu = "ok", "-", "".join(ecrire(reponse) + "\n" for _, _, reponse in FIXES[:7])
    ecarts = [] if fonctions in seul.read_bytes() else ["vagues.nova : fonctions différentes"]
    etapes = nova4.evaluer_fichier(seul)[3]
    for programme in (seul, reparti):
        obtenu = nova4.evaluer_fichier(programme)
        if obtenu != (*attendu, etapes):
            ecarts.append("%s : %r au lieu de %r" % (programme.name, obtenu, (*attendu, etapes)))
        # La dernière étape affiche la dernière valeur : avec une de moins, cette ligne manque.
        for budget, code, sortie in ((etapes, "ok", attendu[2]), (etapes - 1, "B301", attendu[2][:-len("-1\n")])) if binaire else ():
            obtenu = nova0.lancer(binaire, "run", "--budget", budget, programme)
            if (obtenu[0], obtenu[2]) != (code, sortie):
                ecarts.append("%s, %d étapes : %r" % (programme.name, budget, obtenu))
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Exemples : un fichier ou plusieurs, mêmes affichages en %d étapes, %d écart(s)." % (etapes, len(ecarts)))
    return len(ecarts)


def main():
    options = argparse.ArgumentParser(description="Vérifie le calcul de déploiement.")
    options.add_argument("--moteur", metavar="BINAIRE", help="exécutable nova. Par défaut, le témoin Python")
    options.add_argument("--essais", type=int, default=600)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    moteur = Nova(choix.moteur) if choix.moteur else Temoin()
    ecarts = verifier_exemples(choix.moteur) + verifier_suite(choix.moteur and moteur.binaire)
    ecarts += verifier_calculs(moteur, choix.essais, choix.graine)
    if choix.moteur:
        ecarts += verifier_demandes(moteur) + verifier_demonstration(moteur)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
