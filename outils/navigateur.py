"""Ouvre une page de ce PC dans un vrai navigateur sans fenêtre, et y agit comme une personne.

Le navigateur est Edge, Chrome ou Chromium, déjà installé. Il est piloté par son protocole de mise
au point, avec un profil temporaire, et ne peut joindre que 127.0.0.1. NAVIGATEUR peut donner le
chemin d'un autre. Python 3.8+, bibliothèque standard.
"""
import base64
import hashlib
import json
import os
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

DELAI = 20
CLE = base64.b64encode(b"cle de seize oct").decode("ascii")
TOUCHES = {"ArrowLeft": 37, "ArrowUp": 38, "ArrowRight": 39, "ArrowDown": 40, "Escape": 27, "Space": 32}


class Absent(Exception):
    """Aucun navigateur, ou un navigateur qui ne répond pas."""


# --- WebSocket, côté page ---

def demande_de_lien(port, chemin, origine=None):
    lignes = ["GET %s HTTP/1.1" % chemin, "Host: 127.0.0.1:%d" % port, "Connection: keep-alive, Upgrade", "Upgrade: websocket",
              "Sec-WebSocket-Version: 13", "Sec-WebSocket-Key: " + CLE]
    lignes += ["Origin: " + origine] if origine else []
    return ("\r\n".join(lignes) + "\r\n\r\n").encode("ascii")


def message(contenu, genre=1, masque=b"\x12\x34\x56\x78"):
    """Un message tel qu'une page l'envoie, masqué."""
    contenu = contenu.encode("utf-8") if isinstance(contenu, str) else contenu
    if len(contenu) < 126:
        taille = bytes([128 | len(contenu)])
    elif len(contenu) < 1 << 16:
        taille = b"\xfe" + struct.pack(">H", len(contenu))
    else:
        taille = b"\xff" + struct.pack(">Q", len(contenu))
    return bytes([128 | genre]) + taille + masque + bytes(octet ^ masque[rang % 4] for rang, octet in enumerate(contenu))


def premier_message(flux):
    """Genre, contenu et taille du premier message d'un serveur. Rien s'il n'est pas complet."""
    if len(flux) < 2:
        return None
    taille, debut = flux[1], 2
    if taille > 125:
        forme = ">H" if taille == 126 else ">Q"
        debut += struct.calcsize(forme)
        if len(flux) < debut:
            return None
        taille = struct.unpack_from(forme, flux, 2)[0]
    return (flux[0] & 15, bytes(flux[debut:debut + taille]), debut + taille) if len(flux) >= debut + taille else None


def suite_de_l_accueil(flux):
    """Vérifie la réponse à une demande de lien, et rend ce qui la suit."""
    entete, _, suite = bytes(flux).partition(b"\r\n\r\n")
    preuve = base64.b64encode(hashlib.sha1((CLE + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode("ascii")).digest())
    if not entete.startswith(b"HTTP/1.1 101 ") or b"\r\nsec-websocket-accept: " + preuve.lower() not in entete.lower():
        raise OSError("accueil incorrect : %r" % entete[:300])
    return suite


class Lien:
    """Connexion WebSocket ouverte vers un programme de ce PC."""

    def __init__(self, port, chemin, origine=None):
        self.prise = socket.create_connection(("127.0.0.1", port), DELAI)
        self.prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.prise.sendall(demande_de_lien(port, chemin, origine))
        self.recu = bytearray()
        while b"\r\n\r\n" not in self.recu:
            self.lire()
        self.recu = bytearray(suite_de_l_accueil(self.recu))

    def lire(self):
        morceau = self.prise.recv(1 << 16)
        if not morceau:
            raise EOFError("l'autre côté a fermé")
        self.recu += morceau

    def recevoir(self):
        """Prochain message : son genre et son contenu."""
        while True:
            trouve = premier_message(self.recu)
            if trouve:
                del self.recu[:trouve[2]]
                return trouve[:2]
            self.lire()

    def envoyer(self, contenu):
        self.prise.sendall(message(contenu))

    def fermer(self):
        self.prise.close()


# --- Navigateur ---

def trouver():
    candidats = [os.environ.get("NAVIGATEUR")]
    candidats += [shutil.which(nom) for nom in ("google-chrome", "chromium", "chromium-browser", "microsoft-edge")]
    for dossier in ("PROGRAMFILES", "PROGRAMFILES(X86)"):
        base = Path(os.environ.get(dossier, "/introuvable"))
        candidats += [base / "Microsoft/Edge/Application/msedge.exe", base / "Google/Chrome/Application/chrome.exe"]
    for candidat in candidats:
        if candidat and Path(candidat).is_file():
            return str(candidat)
    raise Absent("aucun navigateur trouvé. Donner son chemin dans la variable NAVIGATEUR")


class Navigateur:
    """Une page ouverte, avec son clavier et ses pixels."""

    def __init__(self, adresse, largeur, hauteur):
        self.dossier = tempfile.TemporaryDirectory(prefix="navigateur ", ignore_cleanup_errors=True)
        profil = Path(self.dossier.name)
        self.proc = subprocess.Popen([
            trouver(), "--headless=new", "--remote-debugging-port=0", "--user-data-dir=%s" % profil, "--no-first-run",
            "--no-default-browser-check", "--disable-background-networking", "--disable-component-update", "--disable-sync",
            "--disable-extensions", "--disable-gpu", "--mute-audio", "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1",
            "about:blank"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.rang, self.lien = 0, None
        try:
            port = self.attendre_le_port(profil / "DevToolsActivePort")
            self.lien = Lien(port, self.chemin_de_la_page(port))
            self.nom = self.demander("Browser.getVersion")["product"]
            self.demander("Emulation.setDeviceMetricsOverride", width=largeur, height=hauteur, deviceScaleFactor=1, mobile=False)
            self.demander("Emulation.setFocusEmulationEnabled", enabled=True)
            self.demander("Page.navigate", url=adresse)
        except BaseException:
            self.fermer()
            raise

    def attendre_le_port(self, fichier):
        fin = time.monotonic() + 3 * DELAI
        while time.monotonic() < fin:
            lignes = fichier.read_text("utf-8").splitlines() if fichier.exists() else []
            if len(lignes) >= 2:
                return int(lignes[0])
            time.sleep(0.05)
        raise Absent("le navigateur ne démarre pas")

    def chemin_de_la_page(self, port):
        fin = time.monotonic() + DELAI
        while time.monotonic() < fin:
            # Sans mandataire : cette adresse est sur ce PC.
            ouvrir = urllib.request.build_opener(urllib.request.ProxyHandler({})).open
            with ouvrir("http://127.0.0.1:%d/json/list" % port, timeout=DELAI) as reponse:
                pages = [une for une in json.load(reponse) if une["type"] == "page"]
            if pages:
                return "/" + pages[0]["webSocketDebuggerUrl"].split("/", 3)[3]
            time.sleep(0.05)
        raise Absent("le navigateur n'ouvre aucune page")

    def demander(self, methode, **valeurs):
        self.rang += 1
        self.lien.envoyer(json.dumps({"id": self.rang, "method": methode, "params": valeurs}))
        while True:
            reponse = json.loads(self.lien.recevoir()[1])
            if reponse.get("id") == self.rang:
                if "error" in reponse:
                    raise OSError("%s : %s" % (methode, reponse["error"]))
                return reponse["result"]

    def evaluer(self, code):
        """Valeur d'une expression JavaScript dans la page."""
        try:
            reponse = self.demander("Runtime.evaluate", expression=code, returnByValue=True, awaitPromise=True)
        except socket.timeout:
            raise Absent("la page ne répond plus à : %s" % code) from None
        if "exceptionDetails" in reponse:
            raise OSError("%s : %s" % (code[:80], reponse["exceptionDetails"]))
        return reponse["result"].get("value")

    def attendre(self, condition, delai=DELAI):
        """Attend qu'une expression devienne vraie. Faux si elle ne l'est jamais devenue."""
        fin = time.monotonic() + delai
        while time.monotonic() < fin:
            if self.evaluer(condition):
                return True
            time.sleep(0.01)
        return False

    def touche(self, nom, est_enfoncee):
        code = TOUCHES.get(nom) or ord(nom[-1])
        self.demander("Input.dispatchKeyEvent", type="rawKeyDown" if est_enfoncee else "keyUp", code=nom, key=nom,
                      windowsVirtualKeyCode=code, nativeVirtualKeyCode=code)

    def capturer(self, chemin):
        chemin.parent.mkdir(parents=True, exist_ok=True)
        chemin.write_bytes(base64.b64decode(self.demander("Page.captureScreenshot", format="png")["data"]))

    def fermer(self):
        try:
            if self.lien:
                self.demander("Browser.close")
        except (OSError, EOFError):
            pass
        try:
            self.proc.wait(5 if self.lien else 0)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
        if self.lien:
            self.lien.fermer()
        self.dossier.cleanup()
