"""Exécute les commandes nova dans une machine virtuelle QEMU, sans disque ni réseau.

Le banc invité (paquet guest) est la vraie bibliothèque nova, construite pour démarrer seule.
Les fichiers, l'entrée et les réponses passent par la mémoire de cette machine : elle ne voit
rien du PC, et rien n'y reste. Ce banc vérifie les réponses du langage. Il ne remplace pas les
tests de l'exécutable, faits par GitHub, et ses durées ne disent rien de celles du PC.
Python 3.8+, bibliothèque standard. Demande QEMU, et rust-std pour x86_64-unknown-uefi.

  py -3 outils/invite.py run examples/next/points.nova
  py -3 outils/invite.py --entree donnees.txt run examples/next/journal.nova
"""
import argparse
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

RACINE = Path(__file__).resolve().parents[1]
CIBLE = "x86_64-unknown-uefi"
ADRESSE = 0x20000000  # voir guest/src/machine.rs
MEMOIRE = "2048M"
TICKS_PAR_SECONDE = 2.5e9  # ordre de grandeur, pour situer une durée


class Demande(NamedTuple):
    arguments: list
    fichiers: dict = {}  # chemin écrit avec des « / » : octets
    entree: bytes = b""


class Reponse(NamedTuple):
    code: int
    ticks: int
    sortie: bytes
    erreur: bytes
    ecrits: dict

    @property
    def texte(self):
        return self.sortie.decode("utf-8", "replace")

    @property
    def message(self):
        return self.erreur.decode("utf-8", "replace")


class Panne(Exception):
    """Le banc ne peut pas répondre."""


def nombre(valeur):
    return struct.pack("<Q", valeur)


def octets(valeur):
    valeur = valeur.encode("utf-8") if isinstance(valeur, str) else valeur
    return nombre(len(valeur)) + valeur


def ecrire_une(demande):
    """Une demande telle que guest/src/request.rs la lit."""
    morceaux = [nombre(len(demande.arguments))]
    morceaux.extend(octets(str(argument)) for argument in demande.arguments)
    morceaux.append(nombre(len(demande.fichiers)))
    for nom, contenu in demande.fichiers.items():
        morceaux.extend([octets(nom), octets(contenu)])
    morceaux.append(octets(demande.entree))
    return b"".join(morceaux)


def ecrire(demandes):
    """Demandes précédées de leur nombre et de leur taille."""
    contenu = nombre(len(demandes)) + b"".join(map(ecrire_une, demandes))
    return nombre(len(contenu)) + contenu


def lire(contenu, combien):
    reponses, place = [], 0

    def un_nombre():
        nonlocal place
        place += 8
        return struct.unpack_from("<Q", contenu, place - 8)[0]

    def des_octets():
        nonlocal place
        longueur = un_nombre()
        if place + longueur > len(contenu):
            raise struct.error
        place += longueur
        return contenu[place - longueur:place]

    try:
        for _ in range(combien):
            code, ticks, sortie, erreur = un_nombre(), un_nombre(), des_octets(), des_octets()
            ecrits = {}
            for _ in range(un_nombre()):
                nom = des_octets().decode("utf-8", "replace")
                ecrits[nom] = des_octets()
            reponses.append(Reponse(code, ticks, sortie, erreur, ecrits))
    except struct.error:
        pass  # l'invité s'est arrêté avant la fin
    return reponses


def trouver_qemu():
    candidats = [os.environ.get("QEMU"), shutil.which("qemu-system-x86_64"),
                 r"C:\Program Files\qemu\qemu-system-x86_64.exe"]
    for candidat in candidats:
        if candidat and Path(candidat).is_file():
            return Path(candidat)
    raise Panne("QEMU introuvable. Donner son chemin dans la variable QEMU")


def trouver_micrologiciel(qemu):
    noms = ["edk2-x86_64-code.fd", "OVMF_CODE.fd", "OVMF_CODE_4M.fd"]
    dossiers = [qemu.parent / "share", qemu.parent.parent / "share" / "qemu", Path("/usr/share/OVMF")]
    for dossier in dossiers:
        for nom in noms:
            if (dossier / nom).is_file():
                return dossier / nom
    raise Panne("micrologiciel UEFI introuvable près de %s" % qemu)


def construire():
    """Construit le banc et rend son chemin."""
    sortie = RACINE / "target" / "guest"
    commande = ["cargo", "build", "--quiet", "--release", "--target", CIBLE, "--target-dir", str(sortie)]
    resultat = subprocess.run(commande, cwd=str(RACINE / "guest"), capture_output=True, check=False)
    if resultat.returncode:
        raise Panne("construction du banc impossible\n" + resultat.stderr.decode("utf-8", "replace"))
    return sortie / CIBLE / "release" / "nova-guest.efi"


def dossier_d_essai():
    """Dossier temporaire d'une machine, à fermer après elle."""
    essais = RACINE / "target" / "invite"
    essais.mkdir(parents=True, exist_ok=True)
    return tempfile.TemporaryDirectory(dir=str(essais), ignore_cleanup_errors=True)


def preparer(dossier, programme, donnees, console=("-debugcon", "file:reponses.bin")):
    """Remplit le dossier d'une machine et rend la commande de QEMU, à lancer dans ce dossier."""
    qemu = trouver_qemu()
    demarrage = dossier / "disque" / "EFI" / "BOOT"
    demarrage.mkdir(parents=True)
    shutil.copyfile(str(programme), str(demarrage / "BOOTX64.EFI"))
    shutil.copyfile(str(trouver_micrologiciel(qemu)), str(dossier / "code.fd"))
    (dossier / "demandes.bin").write_bytes(donnees)
    return [
        str(qemu), "-nodefaults", "-no-reboot", "-nic", "none", "-display", "none",
        "-machine", "q35", "-cpu", "max", "-m", MEMOIRE, "-serial", "file:serie.txt",
        "-drive", "if=pflash,format=raw,unit=0,readonly=on,file=code.fd",
        "-drive", "format=raw,file=fat:rw:disque",
        "-device", "loader,file=demandes.bin,addr=%#x,force-raw=on" % ADRESSE,
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", *console]


def demarrer(programme, donnees, delai=60, compter=False):
    """Démarre un programme UEFI et rend ce qu'il a envoyé, puis ce que dit le micrologiciel.

    Avec `compter`, le compteur du processeur avance de 1 à chaque instruction : une mesure est
    alors la même à chaque fois.
    """
    with dossier_d_essai() as dossier:
        dossier = Path(dossier)
        commande = preparer(dossier, programme, donnees)
        if compter:
            commande += ["-icount", "shift=0,sleep=off"]
        with open(str(dossier / "qemu.txt"), "wb") as messages:
            machine = subprocess.Popen(commande, cwd=str(dossier), stdin=subprocess.DEVNULL,
                                       stdout=messages, stderr=messages)
            try:
                machine.wait(timeout=delai)
            except subprocess.TimeoutExpired:
                pass
            finally:
                if machine.poll() is None:
                    machine.kill()
                    machine.wait()

        def contenu(nom):
            fichier = dossier / nom
            return fichier.read_bytes() if fichier.exists() else b""
        trace = (contenu("qemu.txt") + contenu("serie.txt")).decode("utf-8", "replace")
        return contenu("reponses.bin"), trace


def executer(demandes, delai=60, programme=None):
    """Réponse à chaque demande, dans l'ordre. Une panique de l'invité interrompt tout."""
    recu, trace = demarrer(programme or construire(), ecrire(demandes), delai)
    reponses = lire(recu, len(demandes))
    if len(reponses) < len(demandes):
        suite = demandes[len(reponses)].arguments
        raise Panne("l'invité s'est arrêté pendant : nova %s\n%s" % (
            " ".join(map(str, suite)), trace.replace("\x1b", "")[-2000:]))
    return reponses


def rassembler(arguments, racine=None):
    """Fichiers que cette commande peut lire : ceux qu'elle nomme et les sources voisins."""
    fichiers = {}
    for argument in arguments:
        chemin = Path(argument)
        if not chemin.is_file():
            continue
        voisins = [chemin]
        if chemin.suffix in (".nova", ".test"):
            base = Path(racine) if racine else chemin.parent
            voisins += [un for un in base.rglob("*.nova") if "target" not in un.parts]
        for voisin in voisins:
            nom = voisin.as_posix()
            fichiers[nom[2:] if nom.startswith("./") else nom] = voisin.read_bytes()
    return fichiers


def main():
    options = argparse.ArgumentParser(description="Exécute une commande nova dans une machine virtuelle.")
    options.add_argument("--entree", type=Path, metavar="FICHIER", help="entrée du programme")
    options.add_argument("--delai", type=float, default=60, metavar="SECONDES")
    options.add_argument("arguments", nargs=argparse.REMAINDER, metavar="commande", help="comme après « nova »")
    choix = options.parse_args()
    if not choix.arguments:
        options.error("aucune commande, par exemple : run examples/next/points.nova")
    racine = None
    if "--root" in choix.arguments[:-1]:
        racine = choix.arguments[choix.arguments.index("--root") + 1]
    entree = choix.entree.read_bytes() if choix.entree else b""
    fichiers = rassembler(choix.arguments, racine)
    # Un dossier nommé qui existe sur ce PC existe aussi dans la machine, qui ne reçoit que des fichiers.
    for argument in choix.arguments[1:]:
        argument = argument.replace("\\", "/").rstrip("/")
        for dossier in (argument, argument.rpartition("/")[0]):
            if dossier and Path(dossier).is_dir():
                fichiers.setdefault(dossier + "/.present", b"")
    demande = Demande(choix.arguments, fichiers, entree)
    try:
        [reponse] = executer([demande], choix.delai)
    except Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    for nom, contenu in reponse.ecrits.items():
        # Voir guest/src/memory.rs : « + » précède un dossier créé, « - » un fichier retiré.
        if nom.startswith("- "):
            print("non retiré de ce PC : " + nom[2:], file=sys.stderr)
        elif nom.startswith("+ "):
            Path(nom[2:]).mkdir(parents=True, exist_ok=True)
        else:
            Path(nom).parent.mkdir(parents=True, exist_ok=True)
            Path(nom).write_bytes(contenu)
    sys.stdout.buffer.write(reponse.sortie)
    sys.stdout.buffer.flush()
    sys.stderr.buffer.write(reponse.erreur)
    return reponse.code


if __name__ == "__main__":
    raise SystemExit(main())
