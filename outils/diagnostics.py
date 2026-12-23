"""Vérifie les réponses de « nova check », relues par le lecteur JSON de Python.

Les codes et les positions attendus viennent des tables écrites à la main dans corpus/. Le texte
désigné par une position est aussi cherché par la fonction JavaScript du contrat, celle qu'un
éditeur peut reprendre. Contrat : docs/VERIFIER.md. Python 3.8+, bibliothèque standard. Node sert
à cette fonction, s'il est installé.

  py -3 outils/diagnostics.py
  py -3 outils/diagnostics.py --moteur target/release/nova.exe
"""
import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova2 as nova2
import temoin_nova3 as nova3
import temoin_nova4 as nova4
from temoin_nova0 import Erreur

RACINE = Path(__file__).resolve().parents[1]
CONTRAT = RACINE / "docs" / "VERIFIER.md"
REPONSE = ["version", "verdict", "modules", "diagnostics"]
DIAGNOSTIC = ["code", "file", "line", "column", "end_line", "end_column", "message", "help"]
FAUTE = "let tours = 6;\nprint(tour * 7);\n"  # programme de l'exemple du contrat

MOT = r"[A-Za-z_][A-Za-z0-9_]*"
# Ce que désigne chaque code, d'après les tables d'erreurs des contrats du langage.
FORMES = {"N203": r"\d+", "N205": '"', "N206": r"\\", "N302": "", "N307": MOT, "N408": "}",
          "N701": MOT + r"(\." + MOT + ")*", "N702": MOT + r"(\." + MOT + ")*",
          "N401": MOT, "N402": MOT, "N404": MOT, "N406": MOT, "N407": MOT, "N409": MOT}


def lire_contrat():
    """Exemple de réponse et fonction de conversion, tels qu'ils y sont écrits."""
    contrat = CONTRAT.read_text(encoding="utf-8")
    exemple, = re.findall(r"```json\n(.*?)\n```", contrat, re.S)
    conversion, = re.findall(r"```js\n(.*?)```", contrat, re.S)
    return exemple, conversion


def designer(texte, diagnostic):
    """Texte entre les deux positions, et ses voisins. En Python, un indice compte des caractères."""
    ligne = texte.split("\n")[diagnostic["line"] - 1]
    debut, fin = diagnostic["column"] - 1, diagnostic["end_column"] - 1
    if diagnostic["end_line"] != diagnostic["line"] or not 0 <= debut <= fin <= len(ligne):
        return None
    return ligne[debut:fin], ligne[max(debut - 1, 0):debut] + ligne[fin:fin + 1]


def convertir(conversion, demandes):
    """Les mêmes textes, cherchés par la fonction du contrat dans Node. None s'il est absent."""
    node = shutil.which("node")
    if not node:
        return None
    programme = conversion + """
const requests = JSON.parse(require("fs").readFileSync(0, "utf8"));
const read = ([text, one]) =>
  text.slice(offsetOf(text, one.line, one.column), offsetOf(text, one.end_line, one.end_column));
process.stdout.write(JSON.stringify(requests.map(read)));
"""
    proc = subprocess.run([node, "-e", programme], input=json.dumps(demandes).encode("ascii"), capture_output=True,
                          timeout=60, check=True)
    return json.loads(proc.stdout.decode("utf-8"))


def verifier_conversion(conversion, demandes):
    """Compare les deux recherches sur ces couples (source, diagnostic)."""
    obtenus = convertir(conversion, demandes)
    if obtenus is None:
        print("Conversion pour un éditeur : NON TESTÉE, Node est absent.")
        return 0
    ecarts = sum(nova2.comparer("conversion %r" % (demande,), designer(*demande)[0], obtenu)
                 for demande, obtenu in zip(demandes, obtenus))
    print("Conversion pour un éditeur, essayée sur %d erreur(s) : %d écart(s)." % (len(demandes), ecarts))
    return ecarts


def lancer(moteur, *arguments):
    proc = subprocess.run([str(Path(moteur).resolve()), "check", *map(str, arguments)], capture_output=True, timeout=20,
                          check=False)
    return proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8"), proc.returncode


def verifier(moteur, fichier, *options):
    """Demande les deux réponses à la fois. Renvoie celle en JSON, et ce qui ne va pas."""
    texte, erreur, retour = lancer(moteur, "--json", *options, fichier)
    assert texte.isascii() and texte.count("\n") == 1 and texte.endswith("\n"), texte
    reponse, fautes = json.loads(texte), []
    diagnostics = reponse["diagnostics"]
    if list(reponse) != REPONSE or reponse["version"] != 1 or any(list(un) != DIAGNOSTIC for un in diagnostics):
        fautes.append("clés inattendues")
    if erreur or retour != {"ok": 0, "refused": 1, "unreadable": 3}[reponse["verdict"]]:
        fautes.append("code de retour %d, erreur %r" % (retour, erreur))
    if bool(diagnostics) != (reponse["verdict"] != "ok"):
        fautes.append("verdict sans rapport avec les diagnostics")
    phrase, erreur, autre = lancer(moteur, *options, fichier)
    if autre != retour or bool(phrase) != (retour == 0) or bool(erreur) != (retour != 0):
        fautes.append("sans --json : code %d, %r, %r" % (autre, phrase, erreur))
    for un in diagnostics:
        if un["message"] not in erreur or (un["code"] or "nova: ") not in erreur:
            fautes.append("message différent sans --json : %r" % erreur)
    return reponse, fautes


def lister_corpus():
    """Chaque programme du corpus : nom -> (fichier, résultat, position)."""
    attendus = nova3.anciens_cas()
    attendus.update({"nova-3/" + cas: attendu for cas, attendu in nova3.lire_attendus().items()})
    cas = {nom: (nova4.CORPUS.parent / (nom + ".nova"), *attendu[:2]) for nom, attendu in attendus.items()}
    cas.update({"nova-4/" + nom: (nova4.CORPUS / nom / nova4.PRINCIPAL, *attendu[:2])
                for nom, attendu in nova4.lire_attendus().items()})
    return cas


def lire_modules(fichier):
    """Modules lus par le témoin, dans l'ordre."""
    projet = nova4.Projet(nova4.lire_dans(fichier.parent))
    try:
        projet.charger(fichier.read_bytes(), fichier.name)
    except Erreur:
        pass
    return [chemin for chemin, _, _ in projet.textes[1:]]


def verifier_corpus(moteur):
    """Mêmes codes et mêmes positions que les tables. Renvoie aussi les textes en faute."""
    cas, demandes, ecarts = lister_corpus(), [], 0

    def essayer(nom):
        fichier, resultat, position = cas[nom]
        reponse, fautes = verifier(moteur, fichier)
        refuse = re.fullmatch("N[1-47].*", resultat)
        attendu = [(resultat, position)] if refuse else []
        obtenu = [(un["code"], "%s%s:%s" % (un["file"] + ":" if un["file"] else "", un["line"], un["column"]))
                  for un in reponse["diagnostics"]]
        if obtenu != attendu:
            fautes.append("%r au lieu de %r" % (obtenu, attendu))
        if reponse["modules"] != lire_modules(fichier):
            fautes.append("modules %r" % reponse["modules"])
        return nom, reponse, fautes

    with ThreadPoolExecutor(8) as ensemble:
        for nom, reponse, fautes in ensemble.map(essayer, cas):
            for un in reponse["diagnostics"]:
                source = cas[nom][0].parent / un["file"] if un["file"] else cas[nom][0]
                texte = source.read_bytes().decode("utf-8", "replace")
                texte = texte[1:] if texte.startswith("\ufeff") else texte
                trouve = designer(texte, un)
                forme = FORMES.get(un["code"], "(?s:.*)")
                if trouve is None or not re.fullmatch(forme, trouve[0]) or forme == MOT and re.search(r"\w", trouve[1]):
                    fautes.append("%s désigne %r" % (un["code"], trouve))
                else:
                    demandes.append((texte, un))
            for faute in fautes:
                ecarts += 1
                print("ÉCART %s : %s" % (nom, faute))
    print("Corpus : %d programmes, dont %d refusés, %d écart(s)." % (len(cas), len(demandes), ecarts))
    return ecarts, demandes


def verifier_situations(moteur, exemple):
    """Ce qu'un éditeur rencontre, depuis un dossier dont le nom a un espace et un accent."""
    fonction = "fn nombre(postes: int) -> int { return %s; }\n"
    projet = {
        "sans fin.nova": "print(1);\nwhile true { print(2); }\n",
        "faute.nova": FAUTE,
        "type.nova": 'let nom = "😀 été";\r\n\tprint("😀 été" + 1);\r\n',
        "bibliothèque.nova": fonction % "postes",
        "principal.nova": "import calculs.vagues;\nprint(vagues.nombre(30));\n",
        "calculs/vagues.nova": fonction % "poste",
        "tampon/en cours.nova": "import calculs.vagues;\nprint(vagues.nombre(30));\n",
    }
    ailleurs = ("calculs/vagues.nova", "poste")
    attendus = [  # fichier, options, verdict, modules, code, module en faute, texte désigné
        ("sans fin.nova", (), "ok", [], None, None),
        ("bibliothèque.nova", (), "ok", [], None, None),
        ("faute.nova", (), "refused", [], "N401", (None, "tour")),
        ("type.nova", (), "refused", [], "N405", (None, "+")),
        ("principal.nova", (), "refused", ["calculs/vagues.nova"], "N401", ailleurs),
        ("tampon/en cours.nova", ("--root", ""), "refused", ["calculs/vagues.nova"], "N401", ailleurs),
        ("tampon/en cours.nova", (), "refused", [], "N701", (None, "calculs.vagues")),
        ("absent.nova", (), "unreadable", [], None, None),
    ]
    ecarts, demandes = 0, []
    with tempfile.TemporaryDirectory(prefix="vérifier ici ") as racine:
        nova4.ecrire({nom: source.encode("utf-8") for nom, source in projet.items()}, racine)
        avant = sorted(Path(racine).rglob("*"))
        for nom, options, *attendu in attendus:
            options = [Path(racine, option) if option != "--root" else option for option in options]
            reponse, fautes = verifier(moteur, Path(racine, nom), *options)
            un = (reponse["diagnostics"] or [dict.fromkeys(DIAGNOSTIC)])[0]
            texte = projet[un["file"] or nom] if un["line"] else None
            obtenu = [reponse["verdict"], reponse["modules"], un["code"],
                      (un["file"], designer(texte, un)[0]) if texte else None]
            ecarts += nova2.comparer(nom, attendu, obtenu) + nova2.comparer(nom, [], fautes)
            demandes += [(texte, un)] if texte else []
        phrase = lancer(moteur, Path(racine, "sans fin.nova"))[0]
        ecarts += nova2.comparer("phrase", "Aucune erreur dans %s.\n" % Path(racine, "sans fin.nova"), phrase)
        reponse = lancer(moteur, "--json", Path(racine, "faute.nova"))[0]
        ecarts += nova2.comparer("exemple du contrat", exemple + "\n", reponse)
        faute = Path(racine, "faute.nova")
        for arguments in (), ("--json",), ("--budget", 5, faute), (faute, "--json"), (faute, faute):
            texte, erreur, retour = lancer(moteur, *arguments)
            ecarts += nova2.comparer("mauvais usage %r" % (arguments,), ("", True, 2),
                                     (texte, "nova check [options]" in erreur, retour))
        ecarts += nova2.comparer("fichiers du dossier", avant, sorted(Path(racine).rglob("*")))
    print("Situations : %d vérifications, 5 demandes mal écrites, aucun fichier ajouté, %d écart(s)."
          % (len(attendus), ecarts))
    return ecarts, demandes


def main():
    options = argparse.ArgumentParser(description="Vérifie les réponses de nova check.")
    options.add_argument("--moteur", metavar="BINAIRE", help="exécutable nova. Sans lui, seul le contrat est contrôlé")
    moteur = options.parse_args().moteur
    exemple, conversion = lire_contrat()
    reponse = json.loads(exemple)
    demandes = [(FAUTE, un) for un in reponse["diagnostics"]]
    ecarts = nova2.comparer("exemple du contrat", (REPONSE, DIAGNOSTIC, ("tour", "( ")),
                            (list(reponse), list(reponse["diagnostics"][0]), designer(*demandes[0])))
    print("Exemple du contrat : %d écart(s)." % ecarts)
    if moteur:
        for ajout, textes in verifier_corpus(moteur), verifier_situations(moteur, exemple):
            ecarts += ajout
            demandes += textes
    ecarts += verifier_conversion(conversion, demandes)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
