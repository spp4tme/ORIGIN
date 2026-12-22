"""Commande une machine QEMU pendant qu'elle tourne, par son protocole QMP.

QEMU appelle une prise ouverte ici, sur 127.0.0.1 seulement. Python 3.8+, bibliothèque
standard. Utilisé par outils/demarrer.py.
"""
import contextlib
import json
import re
import socket
import time
from pathlib import Path


class Pilote:
    """Machine en cours d'essai, vue de son dossier. À ouvrir avant de lancer QEMU avec `options`."""

    def __init__(self, dossier, delai):
        self.dossier, self.fin = Path(dossier), time.monotonic() + delai
        self.accueil = socket.create_server(("127.0.0.1", 0))
        self.options = ("-qmp", "tcp:127.0.0.1:%d" % self.accueil.getsockname()[1])
        self.lignes = None
        self.lu = 0  # signes de la trace déjà parcourus par attendre
        self.figee = ""  # trace au moment de la dernière capture
        self.mesures = []  # phrases que le lanceur affichera

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.accueil.close()
        if self.lignes:
            self.lignes.close()
            self.prise.close()

    def reste(self):
        """Secondes avant la fin du délai. Lève TimeoutError s'il est passé."""
        secondes = self.fin - time.monotonic()
        if secondes <= 0:
            raise TimeoutError("délai dépassé")
        return secondes

    @staticmethod
    def heure():
        """Secondes, pour mesurer une durée."""
        return time.monotonic()

    @staticmethod
    def patienter(secondes):
        time.sleep(secondes)

    def ordonner(self, commande, **arguments):
        """Envoie une commande QMP et rend sa réponse. Lève OSError si QEMU la refuse ou s'arrête."""
        if self.lignes is None:
            self.accueil.settimeout(self.reste())
            try:
                self.prise = self.accueil.accept()[0]
            except socket.timeout:
                raise TimeoutError("QEMU n'a pas appelé") from None
            self.lignes = self.prise.makefile("rwb")
            self.lire()  # présentation de QEMU
            self.ordonner("qmp_capabilities")
        self.lignes.write(json.dumps({"execute": commande, "arguments": arguments}).encode() + b"\n")
        self.lignes.flush()
        while True:
            reponse = self.lire()
            if "error" in reponse:
                raise OSError("QEMU refuse %s : %s" % (commande, reponse["error"].get("desc")))
            if "return" in reponse:
                return reponse["return"]

    def lire(self):
        self.prise.settimeout(self.reste())
        ligne = self.lignes.readline()
        if not ligne:
            raise OSError("QEMU s'est arrêté")
        return json.loads(ligne)

    def trace(self):
        """Ce que la machine a écrit jusqu'ici sur son port série."""
        fichier = self.dossier / "trace.txt"
        return fichier.read_bytes().decode("utf-8", "replace").replace("\r", "") if fichier.is_file() else ""

    def attendre(self, motif):
        """Attend ce motif dans la suite de la trace. Rend la correspondance, au sens de re."""
        while True:
            trouve = re.compile(motif).search(self.trace(), self.lu)
            if trouve:
                self.lu = trouve.end()
                return trouve
            try:
                self.reste()
            except TimeoutError:
                raise TimeoutError("« %s » n'est jamais apparu" % motif.strip()) from None
            self.patienter(0.02)

    def presser(self, *touches):
        """Presse ces touches l'une après l'autre, puis les relâche. Noms de QEMU."""
        self.ordonner("send-key", keys=[{"type": "qcode", "data": touche} for touche in touches], **{"hold-time": 2})

    def conclure(self, *touches):
        """Presse des touches qui arrêtent la machine. QEMU peut partir sans répondre."""
        with contextlib.suppress(OSError):
            self.presser(*touches)

    def capturer(self, nom):
        """Fige la machine le temps de photographier son écran. Rend l'image PPM.

        `figee` garde la trace de cet instant : la machine a pu écrire autre chose depuis.
        """
        self.ordonner("stop")
        self.ordonner("screendump", filename=nom)
        self.figee = self.trace()
        self.ordonner("cont")
        return (self.dossier / nom).read_bytes()
