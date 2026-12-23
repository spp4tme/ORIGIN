"""Témoin NVC-5 : le fichier d'origine de chaque fonction, écrit depuis docs/NVC-5.md seul.

Il prolonge le témoin NVC-4, à qui il confie les fichiers des versions précédentes. Il
vérifie l'exemple du contrat et le corpus, puis peut comparer la commande « nova » à
lui-même. Python 3.8+, bibliothèque standard.

  py -3 outils/temoin_nvc5.py
  py -3 outils/temoin_nvc5.py --comparer target/release/nova.exe --essais 500
"""
import argparse
import random
import re
import struct
import subprocess
import sys
import tempfile
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import temoin_nova1 as nova1
import temoin_nova2 as nova2
import temoin_nova3 as nova3
import temoin_nova4 as nova4
import temoin_nvc2 as nvc2
import temoin_nvc4 as nvc4
from temoin_nova4 import PRINCIPAL
from temoin_nvc import HALT, PRINT, PUSH, RACINE, Refus, resceller
from temoin_nvc2 import DIV
from temoin_nvc3 import CALL, RETURN
from temoin_nvc4 import LENGTH, ins

CORPUS = RACINE / "corpus" / "nvc-5"


def assembler(*parties, origines=()):
    """Un fichier de version 4, puis une entrée par fonction."""
    corps = bytearray(nvc4.assembler(*parties)[:-4])
    struct.pack_into("<H", corps, 4, 5)
    corps += struct.pack("<%dH" % len(origines), *origines)
    return bytes(corps) + struct.pack("<I", zlib.crc32(corps))


class Traduction(nvc4.Traduction):
    """Une fonction y porte son chemin et son nom."""

    def __init__(self, projet, fonctions, chaines, piles, textes):
        super().__init__(None, fonctions, chaines, piles, textes)
        self.projet = projet

    def lieu(self, debut):
        return self.projet.situer(debut)

    def assembler(self, arrivees, table):
        principal = self.projet.fichiers[0].chemin
        origines = [0 if fonction.nom[0] == principal else 1 + self.textes.index(fonction.nom[0])
                    for fonction in self.fonctions]
        if not any(origines):
            return super().assembler(arrivees, table)
        textes = nvc4.decrire_textes([texte.encode("utf-8") for texte in self.textes])
        return assembler(bytes(self.code), self.positions, arrivees, table, textes, nvc4.cumuler(self.tableaux),
                         origines=origines)


def compiler(octets, lire=nova4.aucun, chemin=PRINCIPAL):
    """Traduit un programme valide et ses modules. Lève nova0.Erreur s'il est refusé."""
    projet = nova4.Projet(lire)
    projet.charger(octets, chemin)
    fonctions, instructions = nova4.controler(projet.fichiers)
    chaines, piles = nova2.controler_appels(fonctions, instructions)
    textes = {jeton[1] for _, _, texte in projet.textes
              for jeton in nova1.decouper(texte, nova3.JETON, nova3.lire_texte) if jeton[0] == "texte"}
    textes |= {fonction.nom[0] for fonction in fonctions} - {chemin}
    textes = sorted(textes, key=lambda valeur: valeur.encode("utf-8"))
    return Traduction(projet, fonctions, chaines, piles, textes).fichier_entier(instructions)


def compiler_fichier(fichier):
    """Programme sur le disque. Sa racine est son dossier."""
    fichier = Path(fichier)
    return compiler(fichier.read_bytes(), nova4.lire_dans(fichier.parent), fichier.name)


def compiler_projet(fichiers):
    """Programme décrit par un dictionnaire, chemin -> octets."""
    return compiler(fichiers[PRINCIPAL], fichiers.get)


def version(octets):
    """1 à 4 pour les fichiers des versions précédentes, 5 pour tout le reste."""
    trouvee = nvc4.version(octets)
    return 5 if trouvee == 4 and (len(octets) < 16 or octets[:4] != nvc4.SIGNATURE or octets[4:6] != b"\4\0") else trouvee


def nommer(fichier, numero):
    """Nom du fichier où cette fonction est écrite, ou None pour le fichier principal."""
    origine = fichier.origines[numero]
    return fichier.textes[origine - 1].decode("utf-8") if origine else None


class Machine(nvc4.Machine):
    """Une erreur dans une fonction d'un module commence par le nom de ce module."""

    def situer(self, place, position):
        ou = super().situer(place, position)
        passees = [numero for numero, (debut, *_) in enumerate(self.fichier.fonctions) if debut <= place]
        nom = nommer(self.fichier, passees[-1]) if passees else None
        return ou if nom is None else "%s:%s" % (nom, ou)


def executer(octets, budget=nova1.BUDGET, instants=None):
    """Renvoie (résultat, position ou octet, sortie, étapes). `instants` reçoit l'étape de chaque affichage."""
    if version(octets) < 5:
        return nvc4.executer(octets, budget, instants)
    try:
        fichier = nvc4.controler(octets, 5)
    except Refus as refus:
        return refus.code, "+%d" % refus.octet, "", 0
    return Machine(fichier, budget, instants).derouler()


def montrer(octets):
    """Texte de « nova dump » pour un fichier accepté."""
    if version(octets) < 5:
        return nvc4.montrer(octets)
    fichier = nvc4.controler(octets, 5)

    def annoncer(numero):
        nom = nommer(fichier, numero)
        return "" if nom is None else ", fichier : " + nom
    return nvc4.decrire(fichier, annoncer)


UN, ZERO, REND, FIN = ins(PUSH, 1), ins(PUSH, 0), ins(RETURN), ins(HALT)
AFFICHE = ins(CALL, 0) + ins(PRINT) + FIN  # 5 octets : la première fonction commence à la place 5
CONSTANTE = (UN + REND + FIN, 0, 0, 1, 1)  # 11 octets, rend 1
DIVISE = (UN + ZERO + ins(DIV) + REND + FIN, 0, 0, 1, 2)  # DIV est à sa place 18


def fichier(programme, *fonctions, positions=(), textes=(), fins=(), origines=()):
    """Assemble des morceaux. Une fonction : (code, première variable, paramètres, chaîne, pile)."""
    code, table = [programme], []
    for morceau, *reste in fonctions:
        table.append((sum(map(len, code)), *reste))
        code.append(morceau)
    return assembler(b"".join(code), positions, (), table, nvc4.decrire_textes(textes), fins, origines=origines)


def exemple_du_contrat():
    contrat = (RACINE / "docs" / "NVC-5.md").read_text(encoding="utf-8")
    sources = [source.encode("utf-8") for source in re.findall(r"```nova\n(.*?)```", contrat, re.S)]
    octets, vue = (re.search(motif, contrat, re.S).group(1) for motif in (
        r"avant la somme de contrôle :\s+```text\n(.*?)```", r"```text\n(\+16\t.*?)```"))
    return dict(zip((PRINCIPAL, "aire.nova"), sources)), bytes.fromhex(octets), vue


def cas_invalides():
    """(nom, octets, résultat, octet, intention). Attentes écrites à la main."""
    # Code à 16, position à 39, nombres à 51, fonction à 59, texte à 71, ses octets à 75, fichier à 84, somme à 86.
    sources, _, _ = exemple_du_contrat()
    exemple = compiler(sources[PRINCIPAL], sources.get)

    def nombre(octet, valeur):
        return exemple[:octet] + struct.pack("<H", valeur) + exemple[octet + 2:]

    deux = fichier(AFFICHE, CONSTANTE, CONSTANTE, textes=[b"a"], origines=[1, 2])
    return [
        ("version-6", nombre(4, 6), "B102", 4, "Version future"),
        ("fichier-coupe", exemple[:89], "B104", 89, "Il manque un octet à la fin"),
        ("fichier-non-annonce", resceller(exemple[:84] + exemple[86:]), "B104", 88, "Une fonction, aucune entrée"),
        ("fichier-en-trop", fichier(AFFICHE, CONSTANTE, textes=[b"a"], origines=[1, 1]), "B105", 63,
         "Une fonction, deux entrées"),
        ("fichier-sans-fonction", fichier(FIN, origines=[0]), "B105", 29, "Aucune fonction, une entrée"),
        ("table-des-fichiers-en-version-4", resceller(nombre(4, 4)), "B105", 88, "Cette table n'existe pas en version 4"),
        ("fichier-abime", exemple[:84] + b"\0" + exemple[85:], "B107", 86, "Une entrée changée sans recalculer la somme"),
        ("fichier-numero-suivant", resceller(nombre(84, 2)), "B212", 84, "Un seul texte, son numéro plus un vaut 1"),
        ("fichier-tres-loin", resceller(nombre(84, 65535)), "B212", 84, "Le plus grand nombre possible"),
        ("fichier-sans-texte", fichier(AFFICHE, CONSTANTE, origines=[1]), "B212", 52, "La table des textes est vide"),
        ("second-fichier-absent", deux, "B212", 82, "La première entrée est bonne"),
        ("fichier-au-nom-hostile", fichier(AFFICHE, CONSTANTE, textes=[b"\x1b[2J.nova"], origines=[1]), "B212", 52,
         "Un nom de fichier est un texte comme un autre"),
        ("tableau-avant-fichier", fichier(AFFICHE, CONSTANTE, fins=[1025], origines=[1]), "B213", 52,
         "Les tableaux sont contrôlés d'abord"),
        ("fichier-avant-code", fichier(b"\x17" + FIN, CONSTANTE, origines=[1]), "B212", 49,
         "Les tables sont contrôlées avant le code"),
    ]


def cas_fabriques():
    """Fichiers acceptés que le compilateur n'écrirait pas, exécutés en 1 000 étapes au plus.

    (nom, octets, résultat, position, sortie, étapes, intention). Attentes écrites à la main.
    """
    def divise(*textes, origine):
        return fichier(AFFICHE, DIVISE, positions=[(23, 3, 5)], textes=textes, origines=[origine])

    apres = fichier(ins(CALL, 0) + ins(PRINT) + UN + ZERO + ins(DIV) + ins(PRINT) + FIN, CONSTANTE,
                    positions=[(22, 3, 5)], textes=[b"a.nova"], origines=[1])
    relais = (ins(CALL, 1) + REND + FIN, 0, 0, 2, 2)
    puis = (ins(CALL, 1) + ZERO + ins(DIV) + REND + FIN, 0, 0, 2, 2)
    deux = [b"a.nova", b"b.nova"]
    return [
        ("sans-fonction", fichier(UN + ins(PRINT) + FIN), "ok", "-", "1\n", 2, "La table des fichiers peut être vide"),
        ("fonction-du-fichier-principal", divise(origine=0), "N502", "3:5", "", 4, "0 désigne le fichier principal"),
        ("fonction-d-un-module", divise(b"d/a.nova", origine=1), "N502", "d/a.nova:3:5", "", 4, "Le nom précède la ligne"),
        ("nom-de-fichier-quelconque", divise("a".encode(), "été".encode("utf-8"), origine=2), "N502", "été:3:5", "", 4,
         "Le format n'impose pas la forme du nom"),
        ("erreur-du-programme-apres-un-module", apres, "N502", "3:5", "1\n", 7, "Le programme est toujours au fichier principal"),
        ("erreur-deux-appels-plus-loin", fichier(AFFICHE, relais, DIVISE, positions=[(28, 3, 5)], textes=deux,
                                                 origines=[1, 2]), "N502", "b.nova:3:5", "", 5,
         "Le fichier de la fonction en cours, pas de celle qui l'appelle"),
        ("erreur-apres-un-retour", fichier(AFFICHE, puis, CONSTANTE, positions=[(17, 3, 5)], textes=deux,
                                           origines=[1, 2]), "N502", "a.nova:3:5", "", 6, "De retour dans a.nova"),
        ("arret-sans-position", fichier(AFFICHE, (ins(PUSH, 7) + ins(LENGTH) + REND + FIN, 0, 0, 1, 1),
                                        textes=[b"a.nova"], origines=[1]), "B302", "+30", "", 3,
         "Un octet du bytecode n'est dans aucun fichier du source"),
    ]


def programmes_valides():
    """Programmes valides du corpus NOVA-4 : (cas, dossier, attente)."""
    for cas, attendu in nova4.lire_attendus().items():
        if attendu[0] == "ok" or attendu[0].startswith("N5"):
            yield cas, nova4.CORPUS / cas / PRINCIPAL, attendu


def tables():
    """Contenu attendu des trois tables du corpus."""
    valides = ["cas\tetapes\tempreinte\toctets"]
    for cas, source, _ in programmes_valides():
        octets = compiler_fichier(source)
        valides.append("\t".join((cas, str(executer(octets)[3]), octets[-4:][::-1].hex().upper(),
                                  nvc2.hexadecimal(octets))))
    invalides = ["cas\tresultat\toctet\toctets\tintention"]
    for cas, octets, resultat, octet, intention in cas_invalides():
        invalides.append("\t".join((cas, resultat, str(octet), nvc2.hexadecimal(octets), intention)))
    fabriques = ["cas\tresultat\tposition\tsortie\tetapes\toctets\tintention"]
    for cas, octets, resultat, position, sortie, etapes, intention in cas_fabriques():
        fabriques.append("\t".join((cas, resultat, position, nvc2.ecrire_sortie(sortie), str(etapes),
                                    nvc2.hexadecimal(octets), intention)))
    return {"valides.tsv": valides, "invalides.tsv": invalides, "fabriques.tsv": fabriques}


def memes_etapes(fichiers, budget=nova1.BUDGET):
    """Vrai si le bytecode et l'arbre donnent le même résultat et s'arrêtent à la même étape."""
    def arbre(budget):
        return nova4.evaluer(fichiers[PRINCIPAL], fichiers.get, budget)

    octets = compiler(fichiers[PRINCIPAL], fichiers.get)
    attendu, obtenu = arbre(budget), executer(octets, budget)
    if obtenu[0] == "B301":  # chacun montre l'endroit à sa façon
        return attendu[::2] == obtenu[::2] and attendu[3] == obtenu[3]
    if attendu != obtenu:
        return False
    etapes = obtenu[3]
    return etapes == 0 or arbre(etapes - 1)[::2] == executer(octets, etapes - 1)[::2]


def verifier():
    ecarts = []

    def attendre(vrai, message):
        if not vrai:
            ecarts.append(message)

    sources, octets, vue = exemple_du_contrat()
    exemple = compiler(sources[PRINCIPAL], sources.get)
    attendre(exemple[:-4] == octets and len(exemple) == 90, "octets de l'exemple du contrat")
    attendre(executer(exemple) == ("ok", "-", "144\n", 7), "exécution de l'exemple")
    attendre(montrer(exemple) == vue, "vue de l'exemple par nova dump")
    for taille in range(len(exemple)):
        attendre(executer(exemple[:taille])[0][:1] == "B", "préfixe de %d octets accepté" % taille)
    for bit in range(8 * len(exemple)):
        abime = bytearray(exemple)
        abime[bit // 8] ^= 1 << bit % 8
        attendre(executer(bytes(abime))[0][:1] == "B", "bit %d inversé accepté" % bit)

    # Corpus, puis accord avec l'arbre, étape par étape.
    voulues = tables()
    for nom, lignes in voulues.items():
        presentes = (CORPUS / nom).read_text(encoding="utf-8").splitlines()
        attendre(presentes == lignes, "table %s différente de ce que le contrat impose" % nom)
    for cas, source, attendu in programmes_valides():
        attendre(executer(compiler_fichier(source)) == attendu, "exécution de " + cas)
    for cas, octets, resultat, octet, _ in cas_invalides():
        obtenu = executer(octets)
        attendre(obtenu == (resultat, "+%d" % octet, "", 0), "%s : %r" % (cas, obtenu))
    for cas, octets, *attendu, _ in cas_fabriques():
        obtenu = list(executer(octets, 1000))
        attendre(obtenu == attendu, "%s : %r" % (cas, obtenu))
    alea, accord = random.Random(1), 0
    for _ in range(1500):
        fichiers = nova4.projet_au_hasard(alea)
        if nova4.evaluer(fichiers[PRINCIPAL], fichiers.get, 1000)[0][:2] in ("ok", "N5", "B3"):
            accord += 1
            attendre(memes_etapes(fichiers, 1000), "l'arbre et le bytecode diffèrent : %r" % fichiers)

    # Un ancien source garde ses octets, un ancien fichier garde son sort.
    for cas, source, _ in nvc4.programmes_valides():
        attendre(compiler(source) == nvc4.compiler(source), cas + " : autres octets qu'en version 4")
    for _ in range(500):
        source = nova3.programme_au_hasard(alea)
        if nova3.evaluer(source, 100)[0][:2] in ("ok", "N5", "B3"):
            attendre(compiler(source) == nvc4.compiler(source), "autres octets qu'en version 4 : %r" % source)
    for cas, octets, resultat, octet, _ in nvc4.cas_invalides():
        attendu = ("B107", "+94") if cas == "version-5" else (resultat, "+%d" % octet)
        attendre(executer(octets)[:2] == attendu, "version 4, %s : %r" % (cas, executer(octets)[:2]))

    for ecart in ecarts[:20]:
        print("ÉCART", ecart)
    print("Format NVC-5 : %d programmes valides, %d fichiers invalides, %d fabriqués, %d programmes au hasard, "
          "%d écart(s)." % (*(len(voulues[nom]) - 1 for nom in ("valides.tsv", "invalides.tsv", "fabriques.tsv")),
                            accord, len(ecarts)))
    return len(ecarts)


def muter(alea, octets):
    """Abîme un fichier valide, table des fichiers comprise."""
    return nvc4.muter(alea, octets, nvc4.controler(octets, 5) if version(octets) == 5 else None)


def lancer(binaire, fichier, *arguments):
    """Lance nova sur un bytecode. Renvoie (code d'erreur, position, sortie, code de retour)."""
    proc = subprocess.run([str(Path(binaire).resolve()), *map(str, arguments), str(fichier)], capture_output=True,
                          timeout=20, check=False)
    erreur = proc.stderr.decode("utf-8", "replace")
    code, position = ("illisible", "-") if erreur else ("ok", "-")
    trouve = re.match(re.escape(str(fichier)) + r":((?:[^\n]*?:)?(?:\+\d+|\d+:\d+)): erreur\[([NB]\d+)\]: ", erreur)
    if trouve:
        position, code = trouve.groups()
    return code, position, proc.stdout.decode("utf-8", "replace"), proc.returncode


def comparer(binaire, essais, graine, budget):
    """Compare « nova compile », « exec » et « dump » au témoin, fichiers abîmés compris."""
    alea, plans = random.Random(graine), []
    anciens = (nova1.programme_au_hasard, nova2.programme_au_hasard, nova3.programme_au_hasard)
    for _ in range(essais):
        fichiers = nova4.projet_au_hasard(alea) if alea.random() < 0.67 else {PRINCIPAL: alea.choice(anciens)(alea)}
        juge = nova4.evaluer(fichiers[PRINCIPAL], fichiers.get, budget)
        candidats, octets = [], None
        if juge[0][:2] in ("ok", "N5", "B3"):
            octets = compiler(fichiers[PRINCIPAL], fichiers.get)
            candidats = [octets, muter(alea, octets), muter(alea, octets)]
        plans.append((fichiers, juge, octets, candidats))

    def essayer(numero):
        fichiers, juge, octets, candidats = plans[numero]
        dossier = Path(racine, "essai-%d" % numero)
        nova4.ecrire(fichiers, dossier)
        bytecode = dossier / "essai.nvc"
        attendu = ("ok", "-", "", 0) if octets else (*juge[:2], "", 1)
        # Le bytecode est écrit après le nom du source : la commande le reçoit en dernier.
        proc = subprocess.run([str(Path(binaire).resolve()), "compile", str(dossier / PRINCIPAL), str(bytecode)],
                              capture_output=True, timeout=20, check=False)
        obtenu = nova4.interpreter(proc, dossier)
        produit = bytecode.read_bytes() if bytecode.exists() else None
        observes = [("compile", fichiers, (attendu, octets), (obtenu, produit))]
        for candidat in candidats:
            bytecode.write_bytes(candidat)
            verdict = executer(candidat, budget)
            refuse = verdict[0][0] == "B" and verdict[0][1] != "3"
            retour = 5 if refuse else 0 if verdict[0] == "ok" else 4
            observes.append(("exec", candidat.hex(), (*verdict[:3], retour),
                             lancer(binaire, bytecode, "exec", "--budget", budget)))
            vue = (*verdict[:3], 5) if refuse else ("ok", "-", montrer(candidat), 0)
            observes.append(("dump", candidat.hex(), vue, lancer(binaire, bytecode, "dump")))
        return observes

    ecarts, comptes = 0, {}
    with tempfile.TemporaryDirectory() as racine, ThreadPoolExecutor(4) as ensemble:
        for numero, observes in enumerate(ensemble.map(essayer, range(essais))):
            for action, donne, attendu, obtenu in observes:
                code = attendu[0][0] if action == "compile" else attendu[0]
                comptes[code] = comptes.get(code, 0) + 1
                if obtenu != attendu:
                    ecarts += 1
                    if ecarts <= 5:
                        print("ÉCART essai %d, graine %d, nova %s\n  donné   %s\n  témoin  %r\n  moteur  %r"
                              % (numero, graine, action, donne, attendu, obtenu))
    print("Comparaison : %d programmes, graine %d, budget %d, %d écart(s)." % (essais, graine, budget, ecarts))
    print("Répartition :", ", ".join("%s %d" % c for c in sorted(comptes.items())))
    return ecarts


def main():
    options = argparse.ArgumentParser(description="Témoin indépendant du format NVC-5.")
    options.add_argument("--ecrire-corpus", action="store_true", help="recrée les tables du corpus")
    options.add_argument("--comparer", metavar="BINAIRE", help="exécutable nova à éprouver")
    options.add_argument("--essais", type=int, default=500)
    options.add_argument("--graine", type=int, default=1)
    options.add_argument("--budget", type=int, default=2000)
    choix = options.parse_args()
    if choix.ecrire_corpus:
        nvc2.ecrire_tables(CORPUS, tables())
    ecarts = verifier()
    if choix.comparer:
        ecarts += comparer(choix.comparer, choix.essais, choix.graine, choix.budget)
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
