"""Témoin NVC-1 : seconde implémentation du format .nvc, écrite depuis docs/NVC-1.md.

Elle vérifie l'exemple du contrat et le corpus sans le moteur Rust, puis peut
comparer les deux implémentations. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nvc.py
  py -3 outils/temoin_nvc.py --comparer target/release/nova.exe --essais 300
"""
import argparse
import random
import re
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import temoin_nova0 as nova0

RACINE = Path(__file__).resolve().parents[1]
CORPUS = RACINE / "corpus" / "nvc-1"
SIGNATURE = b"NVC\x1a"
HALT, PUSH, LOAD, STORE, ADD, SUB, MUL, PRINT = 0x01, 0x10, 0x11, 0x12, 0x20, 0x21, 0x22, 0x30
OPERANDES = {HALT: "", PUSH: "q", LOAD: "H", STORE: "H", ADD: "", SUB: "", MUL: "", PRINT: ""}
NOMS = {HALT: "HALT", PUSH: "PUSH", LOAD: "LOAD", STORE: "STORE", ADD: "ADD", SUB: "SUB", MUL: "MUL",
        PRINT: "PRINT"}
CALCULS = {"+": ADD, "-": SUB, "*": MUL}
CODE_MAX, POSITIONS_MAX, PILE_MAX, VARIABLES_MAX = 327680, 32768, 256, 1024


class Refus(Exception):
    def __init__(self, code, octet):
        super().__init__(code, octet)
        self.code, self.octet = code, octet


def ins(nom, operande=None):
    """Écrit une instruction, par exemple ins(PUSH, 6)."""
    return struct.pack("<B" + OPERANDES[nom], nom, *([] if operande is None else [operande]))


def assembler(code, positions=(), version=1, reserve=0):
    corps = SIGNATURE + struct.pack("<HHII", version, reserve, len(code), len(positions))
    corps += code + b"".join(struct.pack("<III", *p) for p in positions)
    return corps + struct.pack("<I", zlib.crc32(corps))


def resceller(octets):
    """Recalcule la somme de contrôle après une modification volontaire."""
    return octets[:-4] + struct.pack("<I", zlib.crc32(octets[:-4]))


def compiler(source):
    """Traduit un source valide. Lève nova0.Erreur s'il est refusé."""
    texte = nova0.sans_bom(source.decode("utf-8"))
    instructions = nova0.Analyse(nova0.decouper(texte)).programme()
    nova0.controler_noms(instructions)
    code, positions, numeros = b"", [], {}
    for mot, nom, _, calcul in instructions:
        for genre, valeur, ou in calcul:
            if genre == "valeur":
                code += ins(PUSH, valeur)
            elif genre == "nom":
                code += ins(LOAD, numeros[valeur])
            else:
                ligne, colonne = nova0.situer(texte, ou).split(":")
                positions.append((len(code), int(ligne), int(colonne)))
                code += ins(CALCULS[valeur])
        if mot == "let":
            numeros[nom] = len(numeros)
            code += ins(STORE, numeros[nom])
        else:
            code += ins(PRINT)
    return assembler(code + ins(HALT), positions)


def controler(octets):
    """Renvoie la liste (place, instruction, opérande, position), ou lève Refus."""
    if not SIGNATURE.startswith(octets[:4]):
        raise Refus("B101", 0)
    if len(octets) < 16:
        raise Refus("B104", len(octets))
    version, reserve, taille, nombre = struct.unpack_from("<HHII", octets, 4)
    fin = 16 + taille + 12 * nombre
    for faux, code, octet in ((version != 1, "B102", 4), (reserve != 0, "B103", 6),
                              (taille > CODE_MAX, "B106", 8), (nombre > POSITIONS_MAX, "B106", 12),
                              (len(octets) < fin + 4, "B104", len(octets)),
                              (len(octets) > fin + 4, "B105", fin + 4)):
        if faux:
            raise Refus(code, octet)
    if struct.unpack_from("<I", octets, fin)[0] != zlib.crc32(octets[:fin]):
        raise Refus("B107", fin)
    positions = [struct.unpack_from("<III", octets, 16 + taille + 12 * i) for i in range(nombre)]
    code, programme, i, pile, variables, vues = octets[16:16 + taille], [], 0, 0, 0, 0
    while True:
        if i == taille:
            raise Refus("B206", 16 + i)
        nom = code[i]
        if nom not in OPERANDES:
            raise Refus("B201", 16 + i)
        suite = i + 1 + struct.calcsize("<" + OPERANDES[nom])
        if suite > taille:
            raise Refus("B202", 16 + i)
        operande = (struct.unpack_from("<" + OPERANDES[nom], code, i + 1) or (None,))[0]
        if nom == HALT:
            if pile or suite != taille:
                raise Refus("B206", 16 + i)
            if vues != nombre:
                raise Refus("B207", 16 + taille + 12 * vues)
            return programme
        besoin = 2 if nom in CALCULS.values() else 1 if nom in (STORE, PRINT) else 0
        if pile < besoin:
            raise Refus("B203", 16 + i)
        if (nom == LOAD and operande >= variables) or (
                nom == STORE and (operande != variables or variables == VARIABLES_MAX)):
            raise Refus("B205", 16 + i)
        variables += nom == STORE
        pile += {2: -1, 1: -1, 0: 1}[besoin]
        if pile > PILE_MAX:
            raise Refus("B204", 16 + i)
        position = None
        if nom in CALCULS.values():
            if vues == nombre:
                raise Refus("B207", 16 + i)
            place, *position = positions[vues]
            if place != i or 0 in position:
                raise Refus("B207", 16 + taille + 12 * vues)
            vues += 1
        programme.append((i, nom, operande, position))
        i = suite


def executer(octets, budget=10**6):
    """Renvoie (résultat, position ou octet, sortie, étapes)."""
    try:
        programme = controler(octets)
    except Refus as refus:
        return refus.code, "+%d" % refus.octet, "", 0
    pile, variables, sortie = [], [], ""
    for etapes, (place, nom, operande, position) in enumerate(programme):
        if etapes == budget:
            return "B301", "+%d" % (16 + place), sortie, etapes
        if nom == PUSH:
            pile.append(operande)
        elif nom == LOAD:
            pile.append(variables[operande])
        elif nom == STORE:
            variables.append(pile.pop())
        elif nom == PRINT:
            sortie += "%d\n" % pile.pop()
        else:
            droite, gauche = pile.pop(), pile.pop()
            pile.append({ADD: gauche + droite, SUB: gauche - droite, MUL: gauche * droite}[nom])
            if not nova0.MINIMUM <= pile[-1] <= nova0.MAXIMUM:
                return "N501", "%d:%d" % tuple(position), sortie, etapes + 1
    return "ok", "-", sortie, len(programme)


def montrer(octets):
    """Texte de `nova dump` pour un fichier accepté."""
    lignes = []
    for place, nom, operande, position in controler(octets):
        lignes.append("+%d\t%s" % (16 + place, NOMS[nom]) + ("" if operande is None else " %d" % operande)
                      + ("\t%d:%d" % tuple(position) if position else ""))
    return "\n".join(lignes + ["+%d\tHALT" % (15 + struct.unpack_from("<I", octets, 8)[0])]) + "\n"


def cas_invalides():
    """(nom, octets, résultat, octet, intention). Attentes écrites à la main."""
    tours = compiler((RACINE / "examples" / "tours.nova").read_bytes())
    un, fin = ins(PUSH, 1), ins(HALT)
    affiche = un + ins(PRINT)
    somme = un + un + ins(ADD) + ins(PRINT) + fin

    def change(octet, valeur):
        return tours[:octet] + bytes([valeur]) + tours[octet + 1:]

    return [
        ("vide", b"", "B104", 0, "Aucun octet"),
        ("signature-partielle", tours[:3], "B104", 3, "Coupé dans la signature"),
        ("signature-fausse", change(3, 0x1B), "B101", 0, "Dernier octet de la signature changé"),
        ("source-au-lieu-du-bytecode", b"print(1);\n", "B101", 0, "Un source donné par erreur"),
        ("signature-fausse-et-courte", b"NV!", "B101", 0, "La signature passe avant la taille"),
        ("en-tete-coupe", tours[:15], "B104", 15, "Il manque un octet à l'en-tête"),
        ("version-0", change(4, 0), "B102", 4, "Version avant la première"),
        ("version-2", change(4, 2), "B102", 4, "Version future"),
        ("version-256", change(5, 1), "B102", 4, "Octet de poids fort de la version"),
        ("reserve-non-nul", change(7, 1), "B103", 6, "Champ réservé utilisé"),
        ("code-trop-grand", SIGNATURE + struct.pack("<HHII", 1, 0, CODE_MAX + 1, 0), "B106", 8,
         "Un octet de trop pour C, avant tout contrôle de taille"),
        ("positions-trop-nombreuses", SIGNATURE + struct.pack("<HHII", 1, 0, 1, POSITIONS_MAX + 1),
         "B106", 12, "Une position de trop pour P"),
        ("tailles-maximales", SIGNATURE + b"\x01\0\0\0" + b"\xff" * 8, "B106", 8,
         "Des tailles qui déborderaient un calcul sur 32 bits"),
        ("tronque-dans-le-code", tours[:30], "B104", 30, "Coupé dans le code"),
        ("tronque-dans-les-positions", tours[:50], "B104", 50, "Coupé dans les positions"),
        ("tronque-d-un-octet", tours[:-1], "B104", 58, "Il manque le dernier octet"),
        ("octet-en-trop", tours + b"\0", "B105", 59, "Un octet après la somme"),
        ("somme-fausse", change(58, tours[58] ^ 1), "B107", 55, "Un bit de la somme changé"),
        ("operande-corrompu", change(17, 9), "B107", 55, "6 devenu 9 sans recalculer la somme"),
        ("code-vide", assembler(b""), "B206", 16, "Pas de HALT"),
        ("halt-absent", assembler(affiche), "B206", 26, "Le code s'arrête sans HALT"),
        ("halt-au-milieu", assembler(fin + affiche + fin), "B206", 16, "Du code après HALT"),
        ("pile-non-vide", assembler(un + fin), "B206", 25, "Une valeur oubliée sur la pile"),
        ("instruction-nulle", assembler(b"\0" + fin), "B201", 16, "00 n'est pas une instruction"),
        ("instruction-inconnue", assembler(affiche + b"\x7f" + fin), "B201", 26, "Code non attribué"),
        ("entier-incomplet", assembler(affiche + un[:8]), "B202", 26, "PUSH sans son dernier octet"),
        ("numero-incomplet", assembler(un + ins(STORE, 0)[:2]), "B202", 25, "STORE coupé"),
        ("print-pile-vide", assembler(ins(PRINT) + fin), "B203", 16, "Rien à afficher"),
        ("store-pile-vide", assembler(ins(STORE, 0) + fin), "B203", 16, "Rien à ranger"),
        ("addition-une-valeur", assembler(un + ins(ADD) + fin, [(9, 1, 1)]), "B203", 25,
         "Un seul opérande"),
        ("lecture-non-initialisee", assembler(ins(LOAD, 0) + ins(PRINT) + fin), "B205", 16,
         "Variable lue avant d'être écrite"),
        ("ecriture-hors-ordre", assembler(un + ins(STORE, 1) + fin), "B205", 25,
         "La variable 0 n'est pas encore écrite"),
        ("double-ecriture", assembler((un + ins(STORE, 0)) * 2 + fin), "B205", 37,
         "Une variable ne change pas de valeur"),
        ("position-absente", assembler(somme), "B207", 34, "ADD sans position"),
        ("position-decalee", assembler(somme, [(17, 1, 1)]), "B207", 37, "Désigne l'octet précédent"),
        ("position-ligne-nulle", assembler(somme, [(18, 0, 1)]), "B207", 37, "Ligne 0"),
        ("position-colonne-nulle", assembler(somme, [(18, 1, 0)]), "B207", 37, "Colonne 0"),
        ("position-en-trop", assembler(somme, [(18, 1, 1), (19, 1, 1)]), "B207", 49,
         "PRINT n'a pas de position"),
    ]


def tables():
    """Contenu attendu des deux tables du corpus."""
    valides = ["cas\tetapes\tempreinte\toctets"]
    for ligne in (nova0.CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat = ligne.split("\t")[:2]
        if resultat in ("ok", "N501"):
            octets = compiler((nova0.CORPUS / (cas + ".nova")).read_bytes())
            valides.append("\t".join((cas, str(executer(octets)[3]), octets[-4:][::-1].hex().upper(),
                                      octets.hex().upper())))
    invalides = ["cas\tresultat\toctet\toctets\tintention"]
    for cas, octets, resultat, octet, intention in cas_invalides():
        invalides.append("\t".join((cas, resultat, str(octet), octets.hex().upper() or "-", intention)))
    return {"valides.tsv": valides, "invalides.tsv": invalides}


def verifier():
    ecarts = []

    def exiger(vrai, message):
        if not vrai:
            ecarts.append(message)

    exiger(zlib.crc32(b"123456789") == 0xCBF43926, "somme de contrôle de référence")
    contrat = (RACINE / "docs" / "NVC-1.md").read_text(encoding="utf-8")
    exemple = bytes.fromhex(re.search(r"avant la somme de contrôle :\s+```text\n(.*?)```", contrat,
                                      re.S).group(1))
    tours = compiler((RACINE / "examples" / "tours.nova").read_bytes())
    exiger(tours[:-4] == exemple, "exemple du contrat")
    exiger(len(tours) == 59 and executer(tours) == ("ok", "-", "42\n", 6), "exécution de l'exemple")
    vue = re.search(r"```text\n(\+16\t.*?)```", contrat, re.S)
    exiger(vue and montrer(tours) == vue.group(1), "vue de l'exemple par nova dump")
    exiger(executer(tours, 6)[0] == "ok" and executer(tours, 5) == ("B301", "+41", "", 5), "budget")

    pire = b"print(" + b"1+1*(" * 64 + b"1+1*1" + b")" * 64 + b");"
    hauteur = sommet = 0
    for _, nom, _, _ in controler(compiler(pire)):
        hauteur += 1 if nom in (PUSH, LOAD) else -1
        sommet = max(sommet, hauteur)
    exiger(sommet == 131, "hauteur de pile du pire programme : %d" % sommet)
    dense = b"print(" + b"1+" * 32763 + b"1);"
    exiger(len(dense) <= 65536 and len(controler(compiler(dense))) == 65528, "plus long calcul")
    exiger(executer(assembler(ins(PUSH, 1) * 256 + ins(PRINT) * 256 + ins(HALT)))[0] == "ok", "pile de 256")
    exiger(executer(assembler(ins(PUSH, 1) * 257 + ins(PRINT) * 257 + ins(HALT)))[:2]
           == ("B204", "+%d" % (16 + 256 * 9)), "pile de 257")
    ecritures = [ins(PUSH, 1) + ins(STORE, n) for n in range(1025)]
    exiger(executer(assembler(b"".join(ecritures[:1024]) + ins(HALT)))[0] == "ok", "1024 variables")
    exiger(executer(assembler(b"".join(ecritures) + ins(HALT)))[:2]
           == ("B205", "+%d" % (16 + 1024 * 12 + 9)), "1025 variables")

    attendus = {}
    for ligne in (nova0.CORPUS / "attendus.tsv").read_text(encoding="utf-8").splitlines()[1:]:
        cas, resultat, position, sortie, _ = ligne.split("\t")
        attendus[cas] = (resultat, position, "" if sortie == "-" else sortie.replace("\\n", "\n"))
    voulues = tables()
    for nom, lignes in voulues.items():
        presentes = (CORPUS / nom).read_text(encoding="utf-8").splitlines()
        exiger(presentes == lignes, "table %s différente de ce que le contrat impose" % nom)
    for ligne in voulues["valides.tsv"][1:]:
        cas, _, _, octets = ligne.split("\t")
        exiger(executer(bytes.fromhex(octets))[:3] == attendus[cas], "exécution de " + cas)
    for cas, octets, resultat, octet, _ in cas_invalides():
        obtenu = executer(octets)
        exiger(obtenu == (resultat, "+%d" % octet, "", 0), "%s : %r" % (cas, obtenu))
    for taille in range(len(tours)):
        exiger(executer(tours[:taille])[0][:1] == "B", "préfixe de %d octets accepté" % taille)
    for bit in range(8 * len(tours)):
        abime = bytearray(tours)
        abime[bit // 8] ^= 1 << bit % 8
        exiger(executer(bytes(abime))[0][:1] == "B", "bit %d inversé accepté" % bit)

    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Format NVC-1 : %d programmes valides, %d fichiers invalides, %d écart(s)."
          % (len(voulues["valides.tsv"]) - 1, len(voulues["invalides.tsv"]) - 1, len(ecarts)))
    return len(ecarts)


def muter(alea, octets):
    """Abîme un fichier valide. Le plus souvent, la somme est recalculée pour
    que le défaut arrive jusqu'au contrôle du code."""
    instructions = controler(octets)
    if instructions and alea.random() < 0.5:
        # Défaut ciblé : autre variable, ou autre instruction de même taille.
        place, nom, operande, _ = alea.choice(instructions)
        if nom in (LOAD, STORE):
            neuve = ins(alea.choice([LOAD, STORE]), max(0, operande + alea.choice([-1, 0, 1])))
        else:
            neuve = ins(PUSH, alea.randint(-9, 9)) if nom == PUSH else ins(
                alea.choice([ADD, SUB, MUL, PRINT, HALT]))
        return resceller(octets[:16 + place] + neuve + octets[16 + place + len(neuve):])
    octets = bytearray(octets)
    for _ in range(alea.randint(1, 3)):
        i = alea.randrange(len(octets))
        action = alea.random()
        if action < 0.6:
            octets[i] = alea.choice([0, 1, 2, 0x10, 0x11, 0x12, 0x20, 0x21, 0x22, 0x30, 0xFF,
                                     alea.randrange(256)])
        elif action < 0.8:
            del octets[i]
        else:
            octets.insert(i, alea.randrange(256))
    if alea.random() < 0.85 and len(octets) >= 20:
        # Remet aussi une taille de code cohérente, une fois sur deux.
        if alea.random() < 0.5:
            nombre = struct.unpack_from("<I", octets, 12)[0]
            struct.pack_into("<I", octets, 8, max(0, len(octets) - 20 - 12 * nombre) & 0xFFFFFFFF)
        octets = resceller(bytes(octets))
    return bytes(octets)


def comparer(binaire, essais, graine):
    alea, ecarts, comptes = random.Random(graine), 0, {}

    def lancer(*arguments):
        proc = subprocess.run([binaire, *map(str, arguments)], capture_output=True, timeout=20, check=False)
        trouve = re.match(rb".*:(\+\d+|\d+:\d+): erreur\[([NB]\d+)\]: ", proc.stderr)
        code, position = (trouve.group(2).decode(), trouve.group(1).decode()) if trouve else (
            ("illisible", "-") if proc.stderr else ("ok", "-"))
        return code, position, proc.stdout.decode("utf-8", "replace"), proc.returncode

    def retour(code):
        return 0 if code == "ok" else 4 if code in ("N501", "B301") else 5 if code[0] == "B" else 1

    with tempfile.TemporaryDirectory() as dossier:
        source, fichier = Path(dossier) / "essai.nova", Path(dossier) / "essai.nvc"
        for numero in range(essais):
            octets = nova0.programme_au_hasard(alea)
            source.write_bytes(octets)
            if fichier.exists():
                fichier.unlink()
            juge = nova0.evaluer(octets)
            if juge[0] in ("ok", "N501"):
                bytecode = compiler(octets)
                essais_du_tour = [("compile", (source, fichier), ("ok", "-", ""), bytecode)]
                for candidat in (bytecode, muter(alea, bytecode)):
                    verdict = executer(candidat)
                    vue = verdict[:2] + ("",) if verdict[0][0] == "B" else ("ok", "-", montrer(candidat))
                    essais_du_tour.append(("exec", (fichier,), verdict[:3], candidat))
                    essais_du_tour.append(("dump", (fichier,), vue, candidat))
            else:
                essais_du_tour = [("compile", (source, fichier), (juge[0], juge[1], ""), None)]
            for action, arguments, attendu, contenu in essais_du_tour:
                if action != "compile":
                    fichier.write_bytes(contenu)
                obtenu = lancer(action, *arguments)
                present = fichier.read_bytes() if fichier.exists() else None
                comptes[attendu[0]] = comptes.get(attendu[0], 0) + 1
                if obtenu != attendu + (retour(attendu[0]),) or present != contenu:
                    ecarts += 1
                    print("ÉCART essai %d, graine %d, nova %s\n  source  %r\n  fichier %s\n  témoin  %r\n"
                          "  moteur  %r, mêmes octets : %s" % (
                              numero, graine, action, octets, (contenu or b"").hex(), attendu, obtenu,
                              present == contenu))
            if ecarts >= 5:
                break
    print("Comparaison : %d programmes, graine %d, %d écart(s)." % (essais, graine, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant du format NVC-1.")
    options.add_argument("--ecrire-corpus", action="store_true", help="recrée les tables du corpus")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--essais", type=int, default=300)
    options.add_argument("--graine", type=int, default=1)
    choix = options.parse_args()
    if choix.ecrire_corpus:
        CORPUS.mkdir(parents=True, exist_ok=True)
        for nom, lignes in tables().items():
            with open(CORPUS / nom, "w", encoding="utf-8", newline="\n") as table:
                table.write("\n".join(lignes) + "\n")
    ecarts = verifier()
    if choix.comparer:
        ecarts += comparer(choix.comparer, choix.essais, choix.graine)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
