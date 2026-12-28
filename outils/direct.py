"""Lance un programme NOVA dans la machine du banc, avec de vraies connexions locales.

Le programme s'exécute dans QEMU, comme les autres essais. Cet outil tient l'autre bout : quand le
programme écoute un port, c'est un vrai port de 127.0.0.1, qu'un navigateur de ce PC peut ouvrir,
et ce qu'il écrit se voit aussitôt. Les fichiers nommés sur la commande lui sont donnés. Ceux qu'il
écrit reviennent dans le dossier courant à la fin.

  py -3 outils/direct.py examples/next/balises/jeu.nova
  py -3 outils/direct.py --natif examples/next/balises/jeu.nova --graine 7 --enregistrer partie.txt

Sans --natif, c'est l'interpréteur qui travaille. Ses durées sont celles d'une machine émulée, pas
celles de ce PC. Python 3.8+, bibliothèque standard, QEMU, et rustc pour --natif.
"""
import argparse
import base64
import json
import selectors
import socket
import struct
import subprocess
import sys
import time
from pathlib import Path

import invite
import natif

DIRECT = ":direct"  # voir guest/src/live.rs
ENTETE = struct.Struct("<cqQ")
# Au-delà, un client qui ne lit plus est abandonné.
ATTENTE = 1 << 20
DELAI_DE_DEPART = 60
# Ce que la machine envoie attend dans un tampon de QEMU. L'écrire octet par octet dans une
# connexion prenait vingt fois plus de temps.
TAMPON = 1 << 24
RELEVER = json.dumps({"execute": "ringbuf-read", "arguments": {
    "device": "sortie", "size": TAMPON, "format": "base64"}}).encode("ascii")


def raison(erreur):
    """Raison d'un échec, dans les mots de nova/src/next/runtime.rs."""
    if isinstance(erreur, ConnectionRefusedError):
        return "connexion refusée"
    if isinstance(erreur, ConnectionError):
        return "connexion coupée"
    if isinstance(erreur, (socket.timeout, BlockingIOError)):
        return "délai dépassé"
    return "port déjà pris" if getattr(erreur, "errno", None) in (98, 10048, 10013) else str(erreur)


class Client:
    def __init__(self, prise):
        self.prise, self.reste, self.finit = prise, bytearray(), False


class Liaison:
    """Relie un programme invité au vrai réseau local."""

    def __init__(self, dire):
        self.dire = dire  # reçoit le genre « > » ou « ! », puis les octets
        self.choix = selectors.DefaultSelector()
        self.clients, self.nombre, self.ecoute = {}, 0, None
        self.recu, self.a_donner, self.reponse = bytearray(), bytearray(), None
        self.controle = self.ligne = None
        self.dit = bytearray()

    def attendre_qemu(self, prises, machine):
        """QEMU ouvre deux connexions : son contrôle, et la ligne que la machine lit."""
        fin = time.monotonic() + DELAI_DE_DEPART
        ouvertes = []
        for prise in prises:
            prise.settimeout(0.2)
            while True:
                try:
                    ouvertes.append(prise.accept()[0])
                    break
                except socket.timeout:
                    if machine.poll() is not None or time.monotonic() > fin:
                        raise invite.Panne("la machine du banc ne démarre pas") from None
            prise.close()
        self.controle, self.ligne = ouvertes
        for prise in ouvertes:
            prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            prise.setblocking(False)
        self.choix.register(self.controle, selectors.EVENT_READ, self.lire_le_controle)
        self.controle.sendall(b'{"execute": "qmp_capabilities"}')

    def donner(self, genre, numero, contenu=b""):
        """Envoie un message à la machine."""
        self.a_donner += ENTETE.pack(genre, numero, len(contenu)) + contenu
        self.pousser_la_ligne()

    def pousser_la_ligne(self):
        try:
            del self.a_donner[:self.ligne.send(self.a_donner)]
        except BlockingIOError:
            pass
        suivie = self.ligne in self.choix.get_map()
        if self.a_donner and not suivie:
            self.choix.register(self.ligne, selectors.EVENT_WRITE, self.pousser_la_ligne)
        elif suivie and not self.a_donner:
            self.choix.unregister(self.ligne)

    def lire_le_controle(self):
        """Chaque réponse de QEMU tient sur une ligne. La demande suivante ne part qu'après elle."""
        morceau = self.controle.recv(1 << 20)
        if not morceau:
            raise invite.Panne("la machine du banc s'est arrêtée")
        self.dit += morceau
        while b"\n" in self.dit:
            ligne, _, self.dit = self.dit.partition(b"\n")
            reponse = json.loads(ligne)
            if "error" in reponse:
                raise invite.Panne("QEMU refuse une demande : %s" % reponse["error"])
            if "return" in reponse:
                nouveaux = base64.b64decode(reponse["return"]) if isinstance(reponse["return"], str) else b""
                if nouveaux:
                    self.lire_la_machine(nouveaux)
                else:
                    time.sleep(0.0005)
                if self.reponse is None:
                    self.controle.sendall(RELEVER)

    def lire_la_machine(self, nouveaux):
        self.recu += nouveaux
        place = 0
        while len(self.recu) - place >= ENTETE.size:
            genre, numero, longueur = ENTETE.unpack_from(self.recu, place)
            fin = place + ENTETE.size + longueur
            if len(self.recu) < fin:
                break
            contenu = bytes(self.recu[place + ENTETE.size:fin])
            place = fin
            self.obeir(genre, numero, contenu)
        del self.recu[:place]

    def obeir(self, genre, numero, contenu):
        if genre in b">!":
            self.dire(genre, contenu)
        elif genre == b"H":
            self.donner(b"h", 0)
            debut = time.perf_counter()
            time.sleep(0.25)
            self.donner(b"h", round((time.perf_counter() - debut) * 1e6))
        elif genre == b"L":
            self.repondre(self.ecouter, numero)
        elif genre == b"C":
            self.repondre(self.connecter, numero, int(contenu))
        elif genre == b"S":
            self.arreter()
        elif genre == b"D" and numero in self.clients:
            client = self.clients[numero]
            client.reste += contenu
            self.ecrire(numero)
            if len(client.reste) > ATTENTE:
                self.perdre(numero, "l'autre côté ne lit plus")
        elif genre == b"X" and numero in self.clients:
            self.clients[numero].finit = True
            self.ecrire(numero)
        elif genre == b"F":
            [self.reponse] = invite.lire(contenu, 1)
            self.donner(b"f", 0)  # la machine s'arrête alors d'elle-même

    def repondre(self, action, *valeurs):
        try:
            self.donner(b"P", action(*valeurs))
        except OSError as erreur:
            self.donner(b"P", 0, raison(erreur).encode("utf-8"))

    def ecouter(self, port):
        if self.ecoute:
            raise OSError("déjà à l'écoute sur le port %d" % self.ecoute.getsockname()[1])
        prise = socket.socket()
        try:
            prise.bind(("127.0.0.1", port))
            prise.listen()
        except OSError:
            prise.close()
            raise
        prise.setblocking(False)
        self.ecoute = prise
        self.choix.register(prise, selectors.EVENT_READ, self.accueillir)
        return prise.getsockname()[1]

    def arreter(self):
        if self.ecoute:
            self.choix.unregister(self.ecoute)
            self.ecoute.close()
        self.ecoute = None

    def accueillir(self):
        try:
            prise = self.ecoute.accept()[0]
        except OSError:
            return
        self.donner(b"o", self.suivre(prise))

    def connecter(self, port, delai):
        return self.suivre(socket.create_connection(("127.0.0.1", port), max(delai, 1) / 1000))

    def suivre(self, prise):
        prise.setblocking(False)
        prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.nombre += 1
        self.clients[self.nombre] = Client(prise)
        self.choix.register(prise, selectors.EVENT_READ, self.nombre)
        return self.nombre

    def ecrire(self, numero):
        client = self.clients[numero]
        try:
            while client.reste:
                del client.reste[:client.prise.send(client.reste)]
        except BlockingIOError:
            pass
        except OSError as erreur:
            return self.perdre(numero, raison(erreur))
        if client.finit and not client.reste:
            return self.oublier(numero)
        voulu = selectors.EVENT_READ | (selectors.EVENT_WRITE if client.reste else 0)
        self.choix.modify(client.prise, voulu, numero)

    def lire_un_client(self, numero):
        client = self.clients[numero]
        try:
            morceau = client.prise.recv(1 << 14)
        except BlockingIOError:
            return
        except OSError as erreur:
            return self.perdre(numero, raison(erreur))
        if not morceau:
            self.perdre(numero, "")
        elif not client.finit:
            self.donner(b"r", numero, morceau)

    def perdre(self, numero, motif):
        """Oublie un client et le dit au programme, s'il ne l'a pas déjà quitté."""
        if not self.clients[numero].finit:
            self.donner(b"c", numero, motif.encode("utf-8"))
        self.oublier(numero)

    def oublier(self, numero):
        client = self.clients.pop(numero)
        self.choix.unregister(client.prise)
        client.prise.close()

    def tenir(self, machine):
        """Fait vivre la liaison jusqu'à la réponse du programme."""
        while self.reponse is None or self.a_donner:
            for cle, evenements in self.choix.select(1):
                if callable(cle.data):
                    cle.data()
                elif cle.data in self.clients:
                    if evenements & selectors.EVENT_WRITE:
                        self.ecrire(cle.data)
                    if evenements & selectors.EVENT_READ and cle.data in self.clients:
                        self.lire_un_client(cle.data)
            if machine.poll() is not None and self.reponse is None:
                raise invite.Panne("la machine du banc s'est arrêtée")
        return self.reponse

    def fermer(self):
        self.arreter()
        for numero in list(self.clients):
            self.oublier(numero)
        for prise in (self.controle, self.ligne):
            if prise:
                prise.close()
        self.choix.close()


def lancer(programme, donnees, dire):
    """Exécute une demande en direct dans l'image `programme` et rend sa réponse."""
    prises = [socket.create_server(("127.0.0.1", 0)) for _ in range(2)]
    ports = [prise.getsockname()[1] for prise in prises]
    with invite.dossier_d_essai() as dossier:
        dossier = Path(dossier)
        # Le troisième port série porte la ligne.
        console = ["-chardev", "ringbuf,id=sortie,size=%d" % TAMPON, "-device", "isa-debugcon,iobase=0xe9,chardev=sortie",
                   "-qmp", "tcp:127.0.0.1:%d,nodelay=on" % ports[0],
                   "-serial", "null", "-serial", "tcp:127.0.0.1:%d,nodelay=on" % ports[1]]
        commande = invite.preparer(dossier, programme, donnees, console)
        with open(str(dossier / "qemu.txt"), "wb") as messages:
            machine = subprocess.Popen(commande, cwd=str(dossier), stdin=subprocess.DEVNULL, stdout=messages, stderr=messages)
        liaison = Liaison(dire)
        try:
            liaison.attendre_qemu(prises, machine)
            return liaison.tenir(machine)
        except (invite.Panne, ConnectionError) as panne:
            trace = b"".join((dossier / nom).read_bytes() for nom in ("qemu.txt", "serie.txt") if (dossier / nom).exists())
            raise invite.Panne("%s\n%s" % (panne, trace.decode("utf-8", "replace").replace("\x1b", "")[-2000:])) from None
        finally:
            try:
                machine.wait(5 if liaison.reponse else 0)
            except subprocess.TimeoutExpired:
                machine.kill()
                machine.wait()
            liaison.fermer()


def preparer(source, arguments, est_natif):
    """Image à démarrer et demande à lui faire."""
    fichiers = invite.rassembler([source, *arguments])
    if not est_natif:
        demande = invite.Demande(["run", source, *arguments], {**fichiers, DIRECT: b""})
        return invite.construire(), invite.ecrire([demande])
    [produit] = invite.executer([invite.Demande(["build", "--rust", "rust", source], fichiers)])
    if produit.code:
        raise invite.Panne(produit.message)
    natif.reunir([produit.ecrits])
    donnees = {nom: contenu for nom, contenu in fichiers.items() if not nom.endswith(".nova")}
    contenu = invite.nombre(1) + invite.nombre(0) + invite.ecrire_une(invite.Demande(arguments, {**donnees, DIRECT: b""}))
    return natif.compiler("3"), invite.nombre(len(contenu)) + contenu


def rapporter(ecrits):
    """Copie dans le dossier courant les fichiers que le programme a écrits, et seulement là."""
    ici = Path.cwd().resolve()
    for nom, contenu in ecrits.items():
        chemin = (ici / nom).resolve()
        if nom == "allocations" or nom.startswith((":", "tmp/", "+ ", "- ")):
            continue
        if ici not in chemin.parents or not chemin.parent.is_dir():
            print("%s : hors du dossier courant, non copié" % nom, file=sys.stderr)
            continue
        chemin.write_bytes(contenu)


def main():
    options = argparse.ArgumentParser(description="Lance un programme NOVA avec de vraies connexions locales.")
    options.add_argument("--natif", action="store_true", help="traduit le programme et le compile d'abord")
    options.add_argument("source", help="programme de l'édition moderne")
    options.add_argument("arguments", nargs=argparse.REMAINDER, help="arguments du programme")
    choix = options.parse_args()

    def dire(genre, octets):
        flux = sys.stdout.buffer if genre == b">" else sys.stderr.buffer
        flux.write(octets)
        flux.flush()
    try:
        image, donnees = preparer(Path(choix.source).as_posix(), choix.arguments, choix.natif)
        reponse = lancer(image, donnees, dire)
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    except KeyboardInterrupt:
        return 130
    rapporter(reponse.ecrits)
    return reponse.code


if __name__ == "__main__":
    raise SystemExit(main())
