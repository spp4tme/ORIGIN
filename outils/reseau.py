"""Joue l'autre côté du réseau pour un service écrit en NOVA, sur la boucle locale de ce PC.

Un scénario a un événement par ligne, dans l'ordre où le programme les reçoit. Le banc invité les
donne un par un, voir guest/src/memory.rs. Avec un vrai processus, ce module ouvre de vraies
connexions vers le port que le programme affiche sur sa première ligne, « READY 12345 ».

  ouvre 1             une connexion arrive
  recoit 1 "texte"    des octets, en texte entre guillemets ou en hexadécimal
  message 1 "texte"   de même, précédés de leur longueur sur quatre octets
  finit 1             l'autre côté a fini d'envoyer, puis lit tout ce qui reste
  coupe 1             la connexion est rompue
  attend              un délai passe sans rien
  bloque 1 | lit 1    l'autre côté ne lit plus, ou lit de nouveau

Python 3.8+, bibliothèque standard. Ne parle jamais qu'à 127.0.0.1.
"""
import re
import socket
import struct
import subprocess
import threading
import time

NOM = ":reseau"
DELAI = 20.0
PORT_SIMULE = b"READY 40000"


def octets(ecrit):
    """Octets écrits en texte entre guillemets, ou en hexadécimal."""
    if ecrit.startswith('"'):
        return ecrit[1:-1].encode("utf-8").decode("unicode_escape").encode("latin-1") \
            if "\\x" in ecrit else ecrit[1:-1].replace("\\n", "\n").encode("utf-8")
    return bytes.fromhex(ecrit)


def trame(contenu):
    return struct.pack(">I", len(contenu)) + contenu


def lire(texte):
    """Événements d'un scénario : verbe, numéro de la connexion, octets."""
    evenements = []
    for ligne in texte.splitlines():
        verbe, _, suite = ligne.partition(" ")
        numero, _, contenu = suite.partition(" ")
        contenu = octets(contenu) if contenu else b""
        if verbe == "message":
            verbe, contenu = "recoit", trame(contenu)
        evenements.append((verbe, int(numero or 0), contenu))
    return evenements


def ecrire(evenements):
    """Scénario tel que le banc le lit."""
    lignes = []
    for verbe, numero, contenu in evenements:
        morceaux = [verbe] + ([str(numero)] if numero else []) + ([contenu.hex()] if verbe == "recoit" else [])
        lignes.append(" ".join(morceaux))
    return "".join(ligne + "\n" for ligne in lignes).encode("ascii")


class Connexion:
    """Une connexion vers le programme. Un fil garde tout ce qu'elle reçoit."""

    def __init__(self, port):
        self.prise = socket.create_connection(("127.0.0.1", port), timeout=DELAI)
        self.prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.recu = bytearray()
        self.lecture = threading.Event()
        self.lecture.set()
        self.fil = threading.Thread(target=self.suivre, daemon=True)
        self.fil.start()

    def suivre(self):
        while True:
            self.lecture.wait()
            try:
                morceau = self.prise.recv(65536)
            except OSError:
                return
            if not morceau:
                return
            self.recu += morceau

    def envoyer(self, contenu):
        try:
            self.prise.sendall(contenu)
        except OSError:
            pass  # le programme peut fermer au milieu d'un envoi, c'est même parfois ce qui est attendu

    def finir(self):
        """Dit que plus rien ne viendra, puis attend la fermeture de l'autre côté."""
        self.lecture.set()
        try:
            self.prise.shutdown(socket.SHUT_WR)
        except OSError:
            pass
        self.fil.join(DELAI)
        if self.fil.is_alive():
            raise TimeoutError("le programme n'a pas fermé la connexion")
        self.prise.close()

    def couper(self):
        # Une fermeture sans délai envoie une rupture au lieu d'une fin normale.
        self.prise.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii" if hasattr(socket, "AF_UNIX") else "hh", 1, 0))
        self.prise.close()


def jouer(commande, dossier, script, environnement=None):
    """Lance le programme, joue le scénario, et rend code, sortie, erreur et octets reçus."""
    evenements = [tuple(ligne.split(" ")) for ligne in script.decode("ascii").splitlines()]
    proc = subprocess.Popen(commande, cwd=str(dossier), env=environnement, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    minuteur = threading.Timer(60, proc.kill)
    minuteur.start()
    connexions = {}
    premiere = suite = erreur = b""
    try:
        premiere = proc.stdout.readline()
        annonce = re.fullmatch(rb"READY ([0-9]+)\r?\n", premiere)
        if annonce:
            port = int(annonce.group(1))
            for verbe, *reste in evenements:
                numero = int(reste[0]) if reste else 0
                if verbe == "ouvre":
                    connexions[numero] = Connexion(port)
                elif verbe == "attend":
                    time.sleep(0.05)
                elif verbe == "recoit":
                    connexions[numero].envoyer(bytes.fromhex(reste[1] if len(reste) > 1 else ""))
                elif verbe == "finit":
                    connexions[numero].finir()
                elif verbe == "coupe":
                    connexions[numero].couper()
                elif verbe == "bloque":
                    connexions[numero].lecture.clear()
                elif verbe == "lit":
                    connexions[numero].lecture.set()
        suite, erreur = proc.communicate(timeout=DELAI)
    except (OSError, subprocess.TimeoutExpired, TimeoutError) as panne:
        proc.kill()
        suite, erreur = proc.communicate()
        erreur += ("\nscénario interrompu : %s\n" % panne).encode("utf-8")
    finally:
        minuteur.cancel()
        for une in connexions.values():
            une.prise.close()
    sortie = re.sub(rb"\AREADY [0-9]+", PORT_SIMULE, premiere + suite)
    recus = {"%s/%d" % (NOM, numero): bytes(une.recu) for numero, une in connexions.items() if une.recu}
    return proc.returncode, sortie, erreur, recus
