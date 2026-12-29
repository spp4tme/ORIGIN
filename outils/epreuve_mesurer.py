"""Éprouve le pilote des mesures : il doit refuser une réponse fausse, et ne rien inventer.

De faux programmes, écrits en Python, répondent juste, puis se trompent d'un octet, d'un message,
d'un code ou laissent un fichier. Avec --moteur, un vrai programme NOVA est faussé dans une copie
temporaire de son Rust, puis recompilé.

  py -3 outils/epreuve_mesurer.py
  py -3 outils/epreuve_mesurer.py --moteur target/release/nova

Python 3.8+, bibliothèque standard, rustc avec --moteur.
"""
import argparse
import collections
import subprocess
import sys
import tempfile
from pathlib import Path

import groupes
import invite
import mesurer

# Un programme qui double chaque entier lu, et ses versions fausses.
JUSTE = "import sys, time\nfor ligne in sys.stdin:\n    print(2 * int(ligne))\n"
FAUX = {
    "sortie": (JUSTE.replace("2 * int(ligne)", "2 * int(ligne) + (ligne == '7\\n')"), "sortie : octet 6, b'5"),
    "sortie plus courte": (JUSTE.replace("for ligne in sys.stdin", "for ligne in list(sys.stdin)[:-1]"), "sortie : octet"),
    "sortie d'erreur": (JUSTE + "print('attention', file=sys.stderr)\n", "erreur : octet 0, b'attention"),
    "code": (JUSTE + "sys.stdout.flush()\nsys.exit(3)\n", "code : 3 au lieu de 0"),
    "effet": (JUSTE + "open('reste.txt', 'w').close()\n", "effets : {'reste.txt': b''} au lieu de {}"),
}
ENTREE, REPONSE = b"1\n20\n7\n", b"2\n40\n14\n"


def verifier_ordres():
    """Chaque programme a chaque place, et suit chaque autre, aussi souvent. L'ordre se refait."""
    fautes = 0
    for nombre in range(2, 7):
        tirages = groupes.tirer(nombre, 8627)
        places = collections.Counter((place, rang) for ordre in tirages for place, rang in enumerate(ordre))
        suites = collections.Counter(couple for ordre in tirages for couple in zip(ordre, ordre[1:]))
        juste = (len(places) == nombre ** 2 and len(set(places.values())) == 1
                 and len(suites) == nombre * (nombre - 1) and len(set(suites.values())) == 1
                 and len(tirages) >= groupes.GROUPES_AU_MOINS and tirages == groupes.tirer(nombre, 8627)
                 and tirages != groupes.tirer(nombre, 31415))
        if not juste:
            fautes += 1
            print("ordre de %d programmes déséquilibré : %s" % (nombre, tirages))
    print("Ordres : de 2 à 6 programmes, %d écart(s)." % fautes)
    return fautes


def verifier_divergences(travail):
    """Une seule réponse fausse arrête tout, et le message dit laquelle."""
    entree = travail / "entree.bin"
    entree.write_bytes(ENTREE)
    commandes = {}
    for nom, source in [("juste", JUSTE)] + [(nom, source) for nom, (source, _) in FAUX.items()]:
        fichier = travail / (nom.replace(" ", "-").replace("'", "") + ".py")
        fichier.write_text(source, encoding="utf-8")
        commandes[nom] = [sys.executable, "-I", "-S", str(fichier)]
    prevue = [(8627, entree, groupes.Reponse(0, REPONSE.replace(b"\n", b"\r\n") if sys.platform == "win32" else REPONSE))]
    notes = []
    passages = groupes.mesurer({"base": commandes["juste"], "candidat": commandes["juste"]}, prevue, travail,
                               lambda *note: notes.append(note))
    fautes = 0
    if len(passages["base"]) != 10 or len(notes) != 20 or not all(un.ns > 0 for un in passages["base"]):
        fautes += 1
        print("deux programmes justes : %d passages, %d notes" % (len(passages["base"]), len(notes)))
    for nom, (_, attendu) in FAUX.items():
        try:
            groupes.mesurer({"base": commandes["juste"], "candidat": commandes[nom]}, prevue, travail)
            message = "aucune divergence vue"
        except groupes.Divergence as divergence:
            message = str(divergence)
        attendu = attendu.replace("octet 6", "octet 8") if sys.platform == "win32" else attendu
        if not message.startswith("candidat répond autrement") or attendu not in message:
            fautes += 1
            print("%s : « %s » au lieu de « %s »" % (nom, message, attendu))
    print("Faux programmes : %d divergences, %d écart(s)." % (len(FAUX), fautes))
    return fautes


def verifier_conclusions():
    """Un vrai ralentissement se voit, un bruit ne se transforme pas en progrès."""
    passage = lambda ns: groupes.Passage(ns, 0)
    base = [passage(1000 + 7 * (rang % 5)) for rang in range(36)]
    bis = [passage(1000 + 7 * ((rang + 2) % 5)) for rang in range(36)]
    lent = [passage(un.ns * 11 // 10) for un in base]
    voulues = {"bis": "aucune différence montrée", "lent": "plus lent", "vif": "plus rapide"}
    passages = {"base": base, "bis": bis, "lent": lent, "vif": [passage(un.ns * 9 // 10) for un in base]}
    bruit = groupes.rapporter(passages, "bis", "base", 3)
    fautes = 0
    for nom, voulue in voulues.items():
        rapport = groupes.rapporter(passages, nom, "base", 3)
        conclusion = groupes.conclure_revision(rapport.bas, rapport.haut, (bruit.bas, bruit.haut))
        if conclusion != voulue or not rapport.bas <= rapport.mediane <= rapport.haut:
            fautes += 1
            print("%s : %s, %s au lieu de %s" % (nom, rapport, conclusion, voulue))
    if groupes.rapporter(passages, "lent", "base", 3, "travail") is not None:
        fautes += 1
        print("un temps processeur absent donne un rapport")
    print("Conclusions : %d comparaisons, %d écart(s)." % (len(voulues), fautes))
    return fautes


def verifier_un_programme_fausse(moteur, travail):
    """Un vrai programme, faussé dans une copie de son Rust : le compilateur l'accepte, pas le pilote."""
    produit, suffixe = travail / "produit", ".exe" if sys.platform == "win32" else ""
    source = mesurer.sources("journaux")[0]
    subprocess.run([str(moteur), "build", "--rust", str(produit), str(source)], check=True, timeout=300)
    principal = (produit / "main.rs").read_text(encoding="utf-8")
    mutations = {
        "juste": ("", ""), "une durée de trop": ("60000_i64", "60001_i64"), "un niveau confondu": ('"ERR"', '"WARN"'),
        "un message": ("finish();\n}", 'finish(); warn("fini");\n}'), "un code": ("finish();\n}", "exit(1, 0);\n}")}
    contenu, attendue = b"ERR|1|a\nWARN|60000|b\nWARN|2|c\nINFO|60001|d\n", b"3 1 60003 1\n"
    entree = travail / "journal.bin"
    entree.write_bytes(contenu)
    programmes, fautes = {}, 0
    for nom, (avant, apres) in mutations.items():
        if avant and avant not in principal:
            raise invite.Panne("le Rust produit n'a plus « %s »" % avant)
        fausse = travail / ("copie-" + nom.replace(" ", "-"))
        fausse.mkdir()
        for fichier in produit.iterdir():
            (fausse / fichier.name).write_bytes(fichier.read_bytes())
        (fausse / "main.rs").write_text(principal.replace(avant, apres) if avant else principal, encoding="utf-8", newline="\n")
        programmes[nom] = travail / ("programme-%d%s" % (len(programmes), suffixe))
        subprocess.run(["rustc", *mesurer.OPTIONS, "-Awarnings", str(fausse / "main.rs"), "-o", str(programmes[nom])], check=True)
    for nom, programme in programmes.items():
        try:
            groupes.mesurer({"juste": [str(programmes["juste"])], nom + " ": [str(programme)]},
                            [(8627, entree, groupes.Reponse(0, attendue))], travail)
            vu = None
        except groupes.Divergence as divergence:
            vu = str(divergence)
        if (vu is None) != (nom == "juste"):
            fautes += 1
            print("%s : %s" % (nom, vu or "aucune divergence vue"))
        elif vu:
            print("  refusé : " + vu)
    print("Programme NOVA faussé : %d copies, %d écart(s)." % (len(mutations) - 1, fautes))
    return fautes


def main():
    options = argparse.ArgumentParser(description="Éprouve le pilote des mesures.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="ajoute un vrai programme faussé")
    choix = options.parse_args()
    fautes = verifier_ordres() + verifier_conclusions()
    with tempfile.TemporaryDirectory(prefix="épreuve ") as travail:
        fautes += verifier_divergences(Path(travail))
        if choix.moteur:
            fautes += verifier_un_programme_fausse(choix.moteur.resolve(), Path(travail))
    return 1 if fautes else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
