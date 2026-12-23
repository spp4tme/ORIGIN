"""Image de démarrage d'ORIGIN OS : un volume FAT16 qui contient le noyau et ce qu'il exécute.

Le plan est docs/DEMARRAGE-OS.md. Aucun disque n'est monté ni modifié, l'image est un
simple fichier. Python 3.8+, bibliothèque standard.

  py -3 outils/image.py                           éprouve l'écriture et la lecture du volume
  py -3 outils/image.py --construire              construit tout deux fois et compare
  py -3 outils/image.py --construire --controle   de même sans la cible UEFI, non démarrable
  py -3 outils/image.py --comparer A.efi B.efi    explique ce qui sépare deux noyaux, ou deux exécuteurs
"""
import argparse
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

import separation
import temoin_nvc4 as nvc4
import temoin_nvc5 as nvc

RACINE = Path(__file__).resolve().parents[1]
CIBLE_UEFI, CIBLE_CONTROLE = "x86_64-unknown-uefi", "x86_64-pc-windows-msvc"
CHARGEUR = "EFI/BOOT/BOOTX64.EFI"  # nom imposé par la spécification UEFI
EXECUTEUR = "ORIGIN/RUNNER.BIN"  # exécute les programmes sans les droits du noyau, voir docs/SEPARATION.md
PROGRAMME = "ORIGIN/INIT.NVC"  # programme lancé par le noyau, voir kernel/src/program.rs
PROGRAMMES = "ORIGIN/PROGRAMS/"  # programmes que l'utilisateur peut lancer depuis le terminal
ORDRE = "ORIGIN/BOOT.TXT"  # ce que le noyau doit faire, voir kernel/src/main.rs
# Essais de kernel/src/trial.rs, avec le programme NOVA de ceux qui en ont un.
ESSAIS = {**dict.fromkeys(("panique", "instruction", "division", "page", "zero", "code", "constante", "donnee",
                           "pile", "recursion", "visible", "horloge", "ecran", "accueil", "clavier", "memoire",
                           "etroit")), "temps": b"while true {}\n"}

# Démonstration des tâches : deux programmes sans fin, un fautif, un long de 2,7 millions d'étapes.
DEMONSTRATION = RACINE / "examples" / "demo"
TACHES = {nom: (DEMONSTRATION / (nom + ".nova")).read_bytes() for nom in ("sans-fin", "bavard", "division", "patience")}

# Programmes des images d'essai, en plus des exemples du dépôt. Les premiers ne finissent jamais. Un programme en
# plusieurs fichiers est un dictionnaire.
SANS_FIN = {nom: TACHES[nom] for nom in ("sans-fin", "bavard")}
EPREUVES = {
    "division": TACHES["division"],
    "été": b"print(21 > 20);\n",
    "profond": b"fn part(n: int) -> int {\n    return 100 / n;\n}\n\nfn total(a: int, b: int) -> int {\n"
               b"    return part(a) + part(b);\n}\n\nprint(total(5, 4));\nprint(total(5, 0));\n",
    # Deux textes de 256 octets, le plus que contienne une demande au noyau. Le premier prend plusieurs rangées.
    "long": ('print("%s");\nprint("%s");\n' % ("0123456789ABCDEF" * 16, "é" * 128)).encode("utf-8"),
    # Une erreur dans un module, après un premier résultat. La position nomme ce fichier.
    "module-fautif": {
        nvc.PRINCIPAL: b"import calculs.vagues;\n\nprint(vagues.nombre(30, 4));\nprint(vagues.nombre(30, 0));\n",
        "calculs/vagues.nova": b"// Nombre de vagues, la derni\xc3\xa8re pouvant \xc3\xaatre incompl\xc3\xa8te.\n"
                               b"fn nombre(postes: int, simultanes: int) -> int {\n"
                               b"    return (postes - 1) / simultanes + 1;\n}\n"},
    "hors-tableau": b"let t = [12, 40];\nlet mut i = 1;\nwhile true {\n    print(t[i]);\n    i = i - 1;\n}\n",
    # Remplit presque toute la mémoire d'un programme, puis compte ses cases pleines.
    "cases-pleines": b"let t = [1234567890123456789; 1000];\nlet mut i = 0;\nlet mut pleines = 0;\n"
                     b"while i < t.length {\n    if t[i] != 0 {\n        pleines = pleines + 1;\n    }\n    i = i + 1;\n}\n"
                     b"print(pleines);\n",
}

# Tentatives de outils/separation.py jouées à côté de ces programmes, devant l'utilisateur.
HOSTILES = "garde", "fouille", "boucle", "arrete-horloge", "ecrit-noyau", "lit-zero", "pile-epuisee"

# Absences normales du noyau de contrôle. La cible UEFI fournit les premières et n'a pas
# besoin des deux dernières. Toute autre absence serait un défaut du noyau.
ABSENTES_ADMISES = {"memcpy", "memmove", "memset", "memcmp", "__chkstk", "__CxxFrameHandler3", "_fltused"}

# Volume de 8 Mio, un secteur par groupe.
SECTEUR, SECTEURS = 512, 16384
RESERVES, TABLES, SECTEURS_PAR_TABLE, ENTREES_RACINE = 1, 2, 64, 512
DEBUT_DONNEES = RESERVES + TABLES * SECTEURS_PAR_TABLE + ENTREES_RACINE * 32 // SECTEUR
DATE = 0x21  # 1er janvier 1980, pour que l'image ne dépende pas du jour
FIN = 0xFFFF

# Volume d'essai de référence. Ne change que si le format de l'image change volontairement.
EMPREINTE_ESSAI = "ba32ea5b20ae456506d58494e2c3448e416ffdd55da670513e9b4b58811cdd9a"

# Ce que peut lever une construction qui ne va pas au bout.
ECHECS = (FileNotFoundError, ValueError, subprocess.CalledProcessError)


def nommer(nom, rang):
    """Nom court d'un fichier, puis les fiches de son vrai nom si le court ne suffit pas.

    Le nom court fabriqué contient le rang du fichier dans son dossier : il est donc unique.
    """
    if re.fullmatch(r"[A-Z0-9_-]{1,8}(\.[A-Z0-9_-]{1,3})?", nom):
        base, _, extension = nom.partition(".")
        return (base.ljust(8) + extension.ljust(3)).encode(), b""
    unites = nom.encode("utf-16-le")
    if not re.fullmatch(r'[^\0-\x1f"*/:<>?\\|]*[^\0-\x1f"*/:<>?\\|. ]', nom) or len(unites) > 2 * 255:
        raise ValueError("nom impossible sur ce volume : %r" % nom)
    base, extension = (re.sub("[^A-Z0-9_-]", "", partie) for partie in os.path.splitext(nom.upper()))
    numero = "~%d" % rang
    court = ((base[:8 - len(numero)] + numero).ljust(8) + extension[:3].ljust(3)).encode()
    somme = 0
    for octet in court:
        somme = (somme << 7 | somme >> 1) + octet & 0xFF
    if len(unites) % 26:
        unites += b"\0\0"
        unites += b"\xff" * (-len(unites) % 26)
    fiches = []
    for debut in range(0, len(unites), 26):
        numero, morceau = debut // 26 + 1, unites[debut:debut + 26]
        numero |= 0x40 * (debut + 26 == len(unites))  # la dernière, écrite en premier
        fiches.insert(0, bytes([numero]) + morceau[:10] + bytes([0x0F, 0, somme]) + morceau[10:22]
                      + bytes(2) + morceau[22:])
    return court, b"".join(fiches)


def fiche(nom, attribut, groupe=0, taille=0):
    """Entrée de 32 octets dans un dossier."""
    return nom + struct.pack("<3B7HI", attribut, 0, 0, 0, DATE, DATE, 0, 0, DATE, groupe, taille)


def ecrire_volume(fichiers):
    """Volume complet, pour un dictionnaire chemin -> contenu. Toujours les mêmes octets."""
    dossiers = sorted({chemin[:i] for chemin in fichiers for i, c in enumerate(chemin) if c == "/"})
    contenus = {dossier: b"" for dossier in dossiers}
    contenus.update(sorted(fichiers.items()))
    if len({chemin.upper() for chemin in contenus}) < len(contenus):
        raise ValueError("deux noms ne diffèrent que par leurs majuscules")
    enfants = {dossier: [c for c in contenus if c.rpartition("/")[0] == dossier] for dossier in ["", *dossiers]}
    noms = {chemin: nommer(chemin.rpartition("/")[2], rang)
            for dossier in enfants for rang, chemin in enumerate(enfants[dossier], 1)}
    table, premiers = [0xFFF8, FIN], {"": 0}
    for chemin, contenu in contenus.items():
        taille = len(contenu)
        if chemin in enfants:
            taille = sum((32 + len(noms[enfant][1]) for enfant in enfants[chemin]), 2 * 32)
        groupes, debut = -(-taille // SECTEUR), len(table)
        premiers[chemin] = debut if groupes else 0
        if groupes:
            table += [*range(debut + 1, debut + groupes), FIN]
    if len(table) - 2 > SECTEURS - DEBUT_DONNEES:
        raise ValueError("les fichiers ne tiennent pas dans le volume")

    def lister(dossier):
        for chemin in enfants[dossier]:
            attribut, taille = (0x10, 0) if chemin in enfants else (0x20, len(contenus[chemin]))
            court, longues = noms[chemin]
            yield longues + fiche(court, attribut, premiers[chemin], taille)

    racine = b"".join([fiche(b"ORIGIN     ", 0x08), *lister("")])
    if len(racine) > ENTREES_RACINE * 32:
        raise ValueError("trop de fichiers à la racine")
    donnees = b""
    for chemin, contenu in contenus.items():
        if chemin in enfants:
            parent = premiers[chemin.rpartition("/")[0]]
            contenu = b"".join([fiche(b".          ", 0x10, premiers[chemin]),
                                fiche(b"..         ", 0x10, parent), *lister(chemin)])
        donnees += contenu + bytes(-len(contenu) % SECTEUR)
    amorce = b"\xEB\x3C\x90" + b"ORIGIN  " + struct.pack(
        "<HBHBHHBHHHII", SECTEUR, 1, RESERVES, TABLES, ENTREES_RACINE, SECTEURS, 0xF8,
        SECTEURS_PAR_TABLE, 63, 255, 0, 0) + struct.pack("<3BI", 0x80, 0, 0x29, 0x4F524947)
    amorce = (amorce + b"ORIGIN     FAT16   ").ljust(510, b"\0") + b"\x55\xAA"
    octets_table = struct.pack("<%dH" % len(table), *table).ljust(SECTEURS_PAR_TABLE * SECTEUR, b"\0")
    image = amorce + octets_table * TABLES + racine.ljust(ENTREES_RACINE * 32, b"\0") + donnees
    return image.ljust(SECTEURS * SECTEUR, b"\0")


def lire_volume(image):
    """Relit un volume FAT16 d'après ses seuls octets, sans rien reprendre de l'écriture.

    Renvoie un dictionnaire chemin -> contenu. Lève ValueError à la première incohérence.
    """
    def exiger(vrai, message):
        if not vrai:
            raise ValueError(message)

    exiger(len(image) >= 512 and image[510:512] == b"\x55\xAA", "signature d'amorce absente")
    exiger(image[0] == 0xEB and image[2] == 0x90, "saut initial absent")
    secteur, par_groupe, reserves, tables, racine, total, support, par_table = struct.unpack_from(
        "<HBHBHHBH", image, 11)
    exiger(secteur == 512 and par_groupe in (1, 2, 4, 8, 16, 32, 64) and reserves and tables, "géométrie")
    exiger(total * secteur == len(image), "taille annoncée différente de celle du fichier")
    debut_racine = (reserves + tables * par_table) * secteur
    debut_donnees = debut_racine + racine * 32
    groupe_octets = par_groupe * secteur
    groupes = (len(image) - debut_donnees) // groupe_octets
    exiger(4085 <= groupes < 65525 and debut_donnees % secteur == 0, "ce n'est pas un volume FAT16")
    exiger(par_table * secteur >= 2 * (groupes + 2), "table trop petite")
    copies = [image[(reserves + i * par_table) * secteur:][:par_table * secteur] for i in range(tables)]
    exiger(len(set(copies)) == 1, "les copies de la table diffèrent")
    table = struct.unpack("<%dH" % (len(copies[0]) // 2), copies[0])
    exiger(table[0] == 0xFF00 | support and table[1] == 0xFFFF, "début de table")
    utilises, fichiers = set(), {}

    def suivre(groupe):
        morceaux = []
        while groupe < 0xFFF8:
            exiger(2 <= groupe < groupes + 2 and groupe not in utilises, "chaîne de groupes invalide")
            utilises.add(groupe)
            debut = debut_donnees + (groupe - 2) * groupe_octets
            morceaux.append(image[debut:debut + groupe_octets])
            groupe = table[groupe]
        return b"".join(morceaux)

    def parcourir(octets, chemin, numero, parent):
        fiches = [octets[i:i + 32] for i in range(0, len(octets), 32)]
        fin = next((i for i, f in enumerate(fiches) if f[0] == 0), len(fiches))
        exiger(not any(any(f) for f in fiches[fin:]), "restes après la fin d'un dossier")
        fiches = fiches[:fin]
        if chemin:
            attendu = [(b".          ", numero), (b"..         ", parent)]
            exiger([(f[:11], struct.unpack_from("<H", f, 26)[0]) for f in fiches[:2]] == attendu,
                   "liens « . » et « .. » de %s" % chemin)
            fiches = fiches[2:]
        longues = []
        for f in fiches:
            attribut, (premier, taille) = f[11], struct.unpack_from("<HI", f, 26)
            if attribut == 0x0F:
                longues.insert(0, f)
                continue
            if attribut == 0x08:
                continue
            nom = f[:8].decode("ascii").rstrip() + ("." + f[8:11].decode("ascii")).rstrip(". ")
            if longues:
                nom, longues = lire_nom_long(longues, f[:11]), []
            complet = chemin + nom
            exiger(attribut in (0x10, 0x20) and complet not in fichiers, "fiche de %s" % complet)
            contenu = suivre(premier) if premier else b""
            if attribut == 0x10:
                exiger(taille == 0 and contenu, "dossier %s" % complet)
                parcourir(contenu, complet + "/", premier, numero)
            else:
                exiger(len(contenu) == -(-taille // groupe_octets) * groupe_octets
                       and not any(contenu[taille:]), "taille de %s" % complet)
                fichiers[complet] = contenu[:taille]

        exiger(not longues, "nom long sans fichier dans %s" % chemin)

    def lire_nom_long(longues, court):
        """`longues` commence par la fiche du début du nom."""
        exiger([f[0] for f in longues] == [*range(1, len(longues)), 0x40 | len(longues)], "ordre d'un nom long")
        somme = 0
        for octet in court:
            somme = (somme // 2 + 128 * (somme % 2) + octet) % 256
        exiger(all(f[12:14] == bytes([0, somme]) and f[26:28] == bytes(2) for f in longues), "somme d'un nom long")
        texte = b"".join(f[1:11] + f[14:26] + f[28:32] for f in longues).decode("utf-16-le")
        nom, zero, bourrage = texte.partition("\0")
        exiger(nom and len(bourrage) < 13 and not bourrage.strip("\uffff"), "fin d'un nom long")
        return nom

    parcourir(image[debut_racine:debut_donnees], "", 0, 0)
    exiger({g for g, suite in enumerate(table) if g > 1 and suite} == utilises, "groupes perdus")
    return fichiers


def defauts_efi(octets):
    """Écarts entre un fichier et une application UEFI pour x86-64."""
    if octets[:2] != b"MZ" or len(octets) < 0x40:
        return ["ce n'est pas un exécutable PE"]
    pe = struct.unpack_from("<I", octets, 0x3C)[0]
    if octets[pe:pe + 4] != b"PE\0\0" or len(octets) < pe + 24 + 240:
        return ["en-tête PE absent ou incomplet"]
    machine, sections, _, _, _, taille, traits = struct.unpack_from("<HHIIIHH", octets, pe + 4)
    options = pe + 24
    magie, entree = struct.unpack_from("<H14xI", octets, options)
    sous_systeme = struct.unpack_from("<H", octets, options + 68)[0]
    importations, relocalisations = (struct.unpack_from("<II", octets, options + 112 + 8 * i) for i in (1, 5))
    fiches = [struct.unpack_from("<8sIIII12xI", octets, options + taille + 40 * i) for i in range(sections)]
    code = [f for f in fiches if f[5] & 0x20000000 and f[2] <= entree < f[2] + f[1]]
    return [message for faux, message in (
        (machine != 0x8664 or magie != 0x20B, "pas prévu pour x86-64"),
        (sous_systeme != 10, "pas une application EFI"),
        (importations != (0, 0), "dépend d'une bibliothèque extérieure"),
        (traits & 1 or not relocalisations[1], "impossible à déplacer en mémoire"),
        (not code, "point d'entrée hors du code"),
        (any(f[3] and f[4] + f[3] > len(octets) for f in fiches), "fichier tronqué"),
    ) if faux]


def defauts_executeur(octets):
    """Écarts entre un fichier et ce que le noyau accepte de donner à exécuter à un programme.

    Écrit d'après docs/SEPARATION.md, sans rien reprendre de system/src/executable.rs.
    """
    if octets[:2] != b"MZ" or len(octets) < 0x40:
        return ["ce n'est pas un exécutable PE"]
    pe = struct.unpack_from("<I", octets, 0x3C)[0]
    if octets[pe:pe + 4] != b"PE\0\0" or len(octets) < pe + 24 + 240:
        return ["en-tête PE absent ou incomplet"]
    machine, sections, taille = struct.unpack_from("<HH12xH", octets, pe + 4)
    magie, entree, base, alignement = struct.unpack_from("<H14xI4xQI", octets, pe + 24)
    repertoires = [struct.unpack_from("<II", octets, pe + 24 + 112 + 8 * i) for i in (1, 5)]
    fiches = [struct.unpack_from("<8sIIII12xI", octets, pe + 24 + taille + 40 * i) for i in range(sections)]
    modifiables = [f for f in fiches if f[5] & 0x80000000]
    executables = [f for f in fiches if f[5] & 0x20000000]
    return [message for faux, message in (
        (machine != 0x8664 or magie != 0x20B, "pas prévu pour x86-64"),
        (base != 0x4000_0000_0000 or alignement != 4096, "construit pour une autre adresse"),
        (repertoires != [(0, 0)] * 2, "dépend d'une bibliothèque ou d'un déplacement"),
        (modifiables, "contient des données modifiables, que rien ne justifie"),
        (len(executables) != 1, "code en plusieurs morceaux"),
        (not any(f[2] <= entree < f[2] + f[1] for f in executables), "point d'entrée hors du code"),
        (any(f[4] + f[3] > len(octets) for f in fiches), "fichier tronqué"),
    ) if faux]


def empreinte(octets):
    return hashlib.sha256(octets).hexdigest()


def sans_marque(noyau):
    """Le noyau ou l'exécuteur, moins ce que le système de construction y inscrit.

    Le séparateur des chemins de sources, cités par les messages de panique. L'empreinte
    du contenu, que /brepro range à la place de la date, dans l'en-tête puis dans une fiche
    de type 16 (IMAGE_DEBUG_TYPE_REPRO).
    """
    marque = struct.unpack_from("<I", noyau, 0x3C)[0] + 8
    fiche_repro = bytes(4) + noyau[marque:marque + 4] + bytes(4) + b"\x10\0\0\0"
    noyau = noyau[:marque] + bytes(4) + noyau[marque + 4:].replace(fiche_repro, bytes(16))
    return re.sub(rb"[\w./\\-]+\.rs", lambda chemin: chemin.group().replace(b"\\", b"/"), noyau)


def plages(premier, second):
    """Suites d'octets différents, sous la forme (début, fin)."""
    trouvees = []
    for i in range(max(len(premier), len(second))):
        if premier[i:i + 1] != second[i:i + 1]:
            if trouvees and trouvees[-1][1] == i:
                trouvees[-1] = (trouvees[-1][0], i + 1)
            else:
                trouvees.append((i, i + 1))
    return trouvees


def comparer(premier, second):
    """Affiche ce qui sépare deux programmes. Renvoie les différences inexpliquées."""
    for programme in (premier, second):
        print("Programme : %d octets, %s" % (len(programme), empreinte(programme)))
    toutes, restes = plages(premier, second), plages(sans_marque(premier), sans_marque(second))
    for titre, liste in (("Différences", toutes), ("Inexpliquées", restes)):
        print("%s : %d octets en %d endroits" % (titre, sum(fin - debut for debut, fin in liste), len(liste)))
        for debut, fin in liste[:12]:
            print("  0x%05x  %r | %r" % (debut, premier[max(debut - 12, 0):fin + 12][:60], second[max(debut - 12, 0):fin + 12][:60]))
    return restes


def eprouver():
    """Contrôle le constructeur et le lecteur sans Rust. Renvoie les écarts."""
    ecarts = []

    def exiger(vrai, message):
        if not vrai:
            ecarts.append(message)

    noyau = bytes(range(256)) * 90
    essais = {
        "vide": {},
        "noyau seul": {CHARGEUR: noyau},
        "tailles limites": {"T%d.BIN" % n: bytes([n % 251 + 1]) * n for n in (0, 1, 511, 512, 513, 1024, 70000)},
        "dossier de plusieurs groupes": {"A/B/F%02d" % n: b"%d" % n for n in range(40)},
        "noyau et programme": {CHARGEUR: noyau, PROGRAMME: b"NVC\x1a"},
        "noyau et ordre": {CHARGEUR: noyau, ORDRE: b"essai page"},
        "noms longs": {PROGRAMMES + nom: nom.encode("utf-8") for nom in (
            "compte-a-rebours.nvc", "tours.nvc", "été 🐢.nvc", ".nvc", "a b.c.d", "A.b", "FAUX~1.NVC",
            *("n" * n for n in (1, 12, 13, 14, 25, 26, 27, 255)))},
        "volume plein": {"GROS.BIN": b"x" * (SECTEURS - DEBUT_DONNEES) * SECTEUR},
    }
    for nom, fichiers in essais.items():
        image = ecrire_volume(fichiers)
        exiger(lire_volume(image) == fichiers, "%s : contenu relu différent" % nom)
        exiger(image == ecrire_volume(dict(reversed(list(fichiers.items())))), "%s : dépend de l'ordre" % nom)
    for nom, fichiers in {"signe interdit": {"A:B": b""}, "point final": {"fin.": b""}, "sans nom": {"A//B": b""},
                          "nom trop long": {"n" * 256: b""}, "même nom": {"a.nvc": b"1", "A.NVC": b"2"},
                          "trop gros": {"GROS.BIN": b"x" * ((SECTEURS - DEBUT_DONNEES) * SECTEUR + 1)},
                          "racine pleine": {"F%03d" % n: b"" for n in range(512)}}.items():
        try:
            ecrire_volume(fichiers)
            exiger(False, "%s : aurait dû être refusé" % nom)
        except ValueError:
            pass

    # Le lecteur doit remarquer toute retouche d'une zone de gestion utile du volume.
    reference, image = {"nom long.nvc": b"NVC"}, ecrire_volume({"nom long.nvc": b"NVC"})
    racine = (RESERVES + TABLES * SECTEURS_PAR_TABLE) * SECTEUR
    for place in range(racine + 32, racine + 64):
        abimee = image[:place] + bytes([image[place] ^ 0x11]) + image[place + 1:]
        try:
            exiger(lire_volume(abimee) != reference, "nom long : octet %d retouché sans être remarqué" % place)
        except (ValueError, UnicodeDecodeError):
            pass
    reference = essais["noyau et programme"]
    image = ecrire_volume(reference)
    exiger(empreinte(image) == EMPREINTE_ESSAI, "l'image de référence a changé : %s" % empreinte(image))
    tables = [(RESERVES + i * SECTEURS_PAR_TABLE) * SECTEUR for i in range(TABLES)]
    racine = tables[-1] + SECTEURS_PAR_TABLE * SECTEUR
    zones = {"amorce": [[i] for i in (0, 2, *range(11, 24), 510, 511)],
             "toutes les tables": [[debut + i for debut in tables] for i in range(110)],
             "une seule table": [[tables[-1] + i] for i in range(110)],
             "fiche du dossier EFI": [[racine + 32 + i] for i in (0, 11, 26, 28)]}
    for zone, retouches in zones.items():
        for places in retouches:
            abimee = bytearray(image)
            for place in places:
                abimee[place] ^= 0x11
            try:
                exiger(lire_volume(bytes(abimee)) != reference,
                       "%s : octet %d retouché sans être remarqué" % (zone, places[0]))
            except (ValueError, UnicodeDecodeError):
                pass
    exiger(defauts_efi(b"MZ") and defauts_efi(noyau), "un fichier quelconque passe pour un noyau")
    exiger(defauts_executeur(b"MZ") and defauts_executeur(noyau), "un fichier quelconque passe pour un exécuteur")

    # Le même noyau construit par deux systèmes, puis avec un vrai changement.
    def construit(date, separateur, code=b"\x90"):
        fiche_repro = bytes(4) + date + bytes(4) + b"\x10\0\0\0"
        chemin = separateur.join((b"kernel", b"src", b"main.rs"))
        return b"MZ" + bytes(58) + b"@\0\0\0PE\0\0\x64\x86\1\0" + date + code + fiche_repro + chemin

    def inexpliquees(a, b):
        return plages(sans_marque(a), sans_marque(b))

    windows, linux = construit(b"1234", b"\\"), construit(b"main", b"/")
    exiger(plages(windows, linux) == [(72, 76), (81, 85), (99, 100), (103, 104)], "différences mal repérées")
    exiger(inexpliquees(windows, linux) == [], "deux systèmes : différence inexpliquée")
    for autre in (construit(b"main", b"/", b"\xCC"), linux + b"\0", linux.replace(b"src", b"lib")):
        exiger(inexpliquees(windows, autre), "un vrai changement passe pour une marque")
    exiger(inexpliquees(construit(b"1234", b"\\", b"\\"), construit(b"main", b"/", b"/")),
           "un octet de code passe pour un séparateur")
    return ecarts, len(essais)


def assembler(autres):
    """Exemples du dépôt et autres programmes, compilés, dans l'ordre du dossier de l'image."""
    fichiers = {chemin.stem: nvc.compiler_fichier(chemin) for chemin in (RACINE / "examples").glob("*.nova")}
    for nom, source in autres.items():
        fichiers[nom] = nvc.compiler_projet(source) if isinstance(source, dict) else nvc.compiler(source)
    return dict(sorted(fichiers.items()))


def abimer(fichier):
    """Le même, au dernier octet faux."""
    return fichier[:-1] + bytes([fichier[-1] ^ 1])


def sans_remplir(fichier):
    """« cases-pleines », qui compte ses cases sans les avoir remplies. Le compilateur ne l'écrirait pas."""
    ins = nvc4.ins
    remplit = ins(nvc4.PUSH, 1234567890123456789) + ins(nvc4.FILL, 0)
    passe = ins(nvc4.LOAD, 0) + 3 * ins(nvc4.NOT) + ins(nvc4.STORE, 0) + ins(nvc4.ARRAY, 0)
    if len(passe) != len(remplit) or fichier.count(remplit) != 1:
        raise ValueError("le remplissage n'est pas là où il devrait")
    return nvc.resceller(fichier.replace(remplit, passe))


def programmes():
    """Programmes de l'image du même nom. « abime » et « vide » sont refusés.

    « cases-vides » suit « cases-pleines », dans la même mémoire. Il ne doit rien y trouver.
    """
    fichiers = assembler({**SANS_FIN, **EPREUVES})
    fichiers.update({"abime": abimer(fichiers["tours"]), "vide": b"",
                     "cases-vides": sans_remplir(fichiers["cases-pleines"])})
    return dict(sorted(fichiers.items()))


def taches():
    """Programmes de la démonstration des tâches."""
    fichiers = assembler(TACHES)
    return {"abime": abimer(fichiers["tours"]), **fichiers}


def voisines():
    """Programmes de l'image du même nom : de vrais calculs, et la sonde qui cherche à leur nuire."""
    return dict(sorted({**assembler(TACHES), **{nom: nom.encode("ascii") for nom in HOSTILES}}.items()))


def catalogue():
    """Programmes de l'image du même nom : deux de plus que le noyau n'en garde."""
    return {"p%02d" % n: nvc.compiler(b"print(%d);\n" % n) for n in range(66)}


def copier_sources(dossier):
    """Copie de quoi tout construire, pour compiler depuis un autre chemin."""
    shutil.rmtree(dossier, ignore_errors=True)
    for nom in ("nova", "nova-vm", "system", "kernel", "runner"):
        shutil.copytree(str(RACINE / nom), str(dossier / nom))
    for nom in ("Cargo.toml", "Cargo.lock"):
        shutil.copyfile(str(RACINE / nom), str(dossier / nom))
    return dossier


class Systeme(NamedTuple):
    """Ce que Rust construit pour l'image."""
    noyau: bytes
    executeur: bytes
    sonde: bytes  # remplace l'exécuteur dans les essais de séparation

    def fichiers(self):
        """Le nécessaire de toute image, à sa place."""
        return {CHARGEUR: self.noyau, EXECUTEUR: self.executeur}


def compiler(cible, essai, sources=RACINE, vider=True):
    """Compile le noyau et ce qu'il exécute, dans des dossiers vidés avant usage sauf demande contraire."""
    suffixe = ".efi" if cible == CIBLE_UEFI else ".exe"
    produits = []
    for paquet, noms in ("kernel", ("origin-kernel",)), ("runner", ("origin-runner", "origin-probe")):
        dossier = RACINE / "target" / paquet / essai
        if vider:
            shutil.rmtree(dossier, ignore_errors=True)
        resultat = subprocess.run(["cargo", "build", "--quiet", "--profile", "kernel", "--target", cible,
                                   "--target-dir", str(dossier)],
                                  cwd=str(sources / paquet), stderr=subprocess.PIPE)
        messages = resultat.stderr.decode("utf-8", "replace")
        if resultat.returncode or cible == CIBLE_UEFI:  # le contrôle signale toujours des fonctions absentes
            print(messages, end="")
        resultat.check_returncode()
        absentes = set(re.findall(r"undefined symbol: (\w+)", messages)) - ABSENTES_ADMISES
        if absentes:
            raise ValueError("fonctions absentes de %s : %s" % (paquet, ", ".join(sorted(absentes))))
        produits += [(dossier / cible / "kernel" / (nom + suffixe)).read_bytes() for nom in noms]
    return Systeme(*produits)


def exiger_cible(cible):
    """Lève ValueError si Rust ne sait pas encore construire pour cette cible."""
    bibliotheque = subprocess.run(["rustc", "--print", "target-libdir", "--target", cible],
                                  capture_output=True, text=True, check=True).stdout.strip()
    if not Path(bibliotheque).is_dir():
        raise ValueError("la cible Rust %s n'est pas installée, voir docs/VALIDATION_MAISON.md, V-06" % cible)


def construire(controle):
    """Construit les images d'essai dans target/image et contrôle leur reproductibilité."""
    cible = CIBLE_CONTROLE if controle else CIBLE_UEFI
    exiger_cible(cible)
    ailleurs = copier_sources(RACINE / "target" / "kernel" / "sources copiées, pour l'essai 2")
    premier, second = compiler(cible, "essai-1"), compiler(cible, "essai-2", sources=ailleurs)
    defauts = ["noyau : " + defaut for defaut in defauts_efi(premier.noyau)]
    defauts += ["exécuteur : " + defaut for defaut in defauts_executeur(premier.executeur)]
    for nom, un, autre in zip(Systeme._fields, premier, second):
        if un != autre:
            defauts.append("%s : deux constructions donnent deux fichiers différents" % nom)
        if any(str(chemin).encode("utf-8") in un for chemin in (RACINE, Path.home())):
            defauts.append("%s : contient un chemin de cette machine" % nom)
    systeme = premier.fichiers()
    contenus = {"origin": systeme, "vide": {}, "interactif": {**systeme, ORDRE: b"interactif"}}
    for nom, fichiers in (("programmes", programmes()), ("catalogue", catalogue()), ("taches", taches()),
                          ("voisines", voisines())):
        contenus[nom] = {**contenus["interactif"], **{
            PROGRAMMES + programme + ".nvc": fichier for programme, fichier in fichiers.items()}}
    # Ni ce texte, ni ce dossier ne sont des programmes.
    contenus["programmes"].update({PROGRAMMES + "lisez-moi.txt": b"rien", PROGRAMMES + "vieux.nvc/tours.nvc": b"rien"})
    for essai, programme in ESSAIS.items():
        contenus[essai] = {**systeme, ORDRE: b"essai " + essai.encode()}
        if essai == "etroit":  # une session ordinaire, presque sans mémoire libre
            contenus[essai] = {**contenus["taches"], **contenus[essai]}
        if programme:
            contenus[essai][PROGRAMME] = nvc.compiler(programme)
    # La sonde, puis un fichier par tentative. Le témoin est le long calcul de la démonstration.
    contenus["voisines"][EXECUTEUR] = premier.sonde
    contenus["separation"] = {
        **systeme, EXECUTEUR: premier.sonde, ORDRE: b"essai separation",
        PROGRAMME: nvc.compiler(TACHES["patience"]),
        **{PROGRAMMES + nom + ".nvc": nom.encode("ascii") for nom in separation.TENTATIVES}}
    # Sans exécuteur, ou avec un autre fichier à sa place, rien ne s'exécute mais tout répond.
    contenus["sans-executeur"] = {CHARGEUR: premier.noyau, PROGRAMME: programmes()["tours"]}
    contenus["executeur-abime"] = {**contenus["programmes"], EXECUTEUR: premier.noyau}
    sortie = RACINE / "target" / "image"
    sortie.mkdir(parents=True, exist_ok=True)
    for nom, fichiers in contenus.items():
        image = ecrire_volume(fichiers)
        chemin = sortie / ("%s%s.img" % ("controle-" if controle else "", nom))
        chemin.write_bytes(image)
        if lire_volume(chemin.read_bytes()) != fichiers:
            defauts.append("%s : contenu relu différent" % chemin.name)
        print("%-20s %s" % (chemin.name, empreinte(image)))
    print("Noyau : %d octets, %s" % (len(premier.noyau), empreinte(premier.noyau)))
    print("Exécuteur : %d octets, %s" % (len(premier.executeur), empreinte(premier.executeur)))
    for defaut in defauts:
        print("ÉCART", defaut)
    print("Images%s : deux constructions comparées, %d écart(s)." % (
        " de contrôle, à ne pas démarrer" if controle else "", len(defauts)))
    return 1 if defauts else 0


def main():
    options = argparse.ArgumentParser(description="Image de démarrage d'ORIGIN OS.")
    options.add_argument("--construire", action="store_true", help="construit le noyau et les images")
    options.add_argument("--controle", action="store_true", help="sans la cible UEFI, images non démarrables")
    options.add_argument("--comparer", nargs=2, type=Path, metavar="PROGRAMME", help="explique ce qui sépare deux noyaux")
    choix = options.parse_args()
    if choix.comparer:
        return 1 if comparer(*(chemin.read_bytes() for chemin in choix.comparer)) else 0
    if choix.construire:
        try:
            return construire(choix.controle)
        except ECHECS as erreur:
            print("Construction impossible : %s" % erreur)
            return 1
    ecarts, essais = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Constructeur d'image : %d volumes relus, %d écart(s)." % (essais, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
