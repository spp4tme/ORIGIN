"""Éprouve Balises, le jeu écrit en NOVA : règles, enregistrements et fenêtre.

Un témoin Python refait les règles de examples/next/balises/regles.nova de son côté. Ses parties,
jouées par un petit pilote, doivent être identiques à celles de NOVA jusqu'au dernier bit de chaque
réel : chacune est enregistrée ici, puis refaite par rejouer.nova, interprété et natif. La fenêtre
est ensuite ouverte par un faux navigateur, et la partie que le jeu enregistre est refaite par le
témoin.

  py -3 outils/jeu.py                                banc invité, voir outils/invite.py
  py -3 outils/jeu.py --moteur target/release/nova   vrais processus et vraies connexions
  py -3 outils/jeu.py --vue                          joue dans un vrai navigateur sans fenêtre
  py -3 outils/jeu.py --partie partie.txt            vérifie une partie avec le témoin seul
  py -3 outils/jeu.py --ecrire partie.txt            écrit une partie jouée par le pilote

Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import hashlib
import math
import os
import random
import re
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import invite
import natif
import navigateur
import reseau
import service

JEU = invite.RACINE / "examples" / "next" / "balises"
MOTS = ("up", "down", "left", "right", "pause", "restart")
POINTS = 600
PARTIE = "partie é.txt"


# --- Témoin des règles ---

LARGEUR, HAUTEUR = 960.0, 540.0
RAYON, RAYON_BALISE = 12.0, 9.0
POUSSEE, GLISSE, PLUS_VITE = 0.0625, 0.984375, 1.0625
ABRI, PAR_NIVEAU = 180, 5
M32 = 2 ** 32 - 1


class Corps:
    def __init__(self, x, y, dx, dy, rayon):
        self.x, self.y, self.dx, self.dy, self.rayon = x, y, dx, dy, rayon

    def copie(self):
        return Corps(self.x, self.y, self.dx, self.dy, self.rayon)

    def __str__(self):
        return "(Body at x = %s, y = %s, dx = %s, dy = %s, radius = %s)" % tuple(
            map(reel, (self.x, self.y, self.dx, self.dy, self.rayon)))


def reel(valeur):
    """Un réel tel que NOVA l'écrit : 1e-7 là où Python écrit 1e-07."""
    return re.sub(r"e([+-])0?(\d+)", lambda m: "e" + m.group(1).replace("+", "") + m.group(2), repr(valeur))


def borner(valeur, bas, haut):
    return bas if valeur < bas else haut if valeur > haut else valeur


class Partie:
    """Une partie selon les règles écrites en tête de regles.nova."""

    PRIME = 10  # points d'une balise au niveau 1

    def __init__(self, graine):
        self.commencer(graine)
        self.pas, self.abri, self.derniere = 0, ABRI, 0

    def commencer(self, graine):
        self.graine = graine
        self.hasard = ((graine ^ 0x5bd1e995) & M32) * 2654435761 & M32 or 1
        self.phase = "playing"
        self.planeur = Corps(LARGEUR / 2, HAUTEUR / 2, 0.0, 0.0, RAYON)
        self.balises = [self.apparaitre(self.planeur, RAYON_BALISE, 0.5) for _ in range(3)]
        self.obstacles = [self.obstacle(1) for _ in range(2)]
        self.score = self.ramassees = 0
        self.boucliers = 3

    @property
    def niveau(self):
        return 1 + self.ramassees // PAR_NIVEAU

    def entre(self, bas, haut):
        x = self.hasard
        x ^= x << 13 & M32
        x ^= x >> 17
        x ^= x << 5 & M32
        self.hasard = x
        return bas + x / 4294967296.0 * (haut - bas)

    def apparaitre(self, planeur, rayon, vitesse):
        while True:
            x = self.entre(rayon, LARGEUR - rayon)
            y = self.entre(rayon, HAUTEUR - rayon)
            if math.sqrt((x - planeur.x) * (x - planeur.x) + (y - planeur.y) * (y - planeur.y)) >= 160.0:
                break
        dx = self.entre(-vitesse, vitesse)
        return Corps(x, y, dx, self.entre(-vitesse, vitesse), rayon)

    def obstacle(self, niveau):
        rayon = self.entre(14.0, 26.0)
        vitesse = 1.0
        for _ in range(niveau - 1):
            vitesse *= PLUS_VITE
        return self.apparaitre(self.planeur, rayon, vitesse)

    def avancer(self, masque):
        self.pas += 1
        nouveaux = masque & ~self.derniere
        self.derniere = masque
        if nouveaux & 32:
            self.commencer(self.graine + 1)
            self.abri = self.pas + ABRI
            return
        if nouveaux & 16 and self.phase != "lost":
            self.phase = "playing" if self.phase == "paused" else "paused"
        if self.phase != "playing":
            return
        avant = self.planeur.copie()
        self.piloter(masque)
        self.ramasser(avant)
        self.heurter(avant)

    def piloter(self, masque):
        un = self.planeur
        x = float(bool(masque & 8)) - float(bool(masque & 4))
        y = float(bool(masque & 2)) - float(bool(masque & 1))
        force = POUSSEE * 0.70710678118654752 if x and y else POUSSEE
        un.dx = un.dx * GLISSE + x * force
        un.dy = un.dy * GLISSE + y * force
        un.x += un.dx
        un.y += un.dy
        if not un.rayon <= un.x <= LARGEUR - un.rayon:
            un.x, un.dx = borner(un.x, un.rayon, LARGEUR - un.rayon), 0.0
        if not un.rayon <= un.y <= HAUTEUR - un.rayon:
            un.y, un.dy = borner(un.y, un.rayon, HAUTEUR - un.rayon), 0.0

    def ramasser(self, avant):
        for rang, balise in enumerate(self.balises):
            depart = balise.copie()
            deriver(balise)
            if se_touchent(self.planeur, avant, balise, depart):
                niveau = self.niveau
                self.score += self.PRIME * niveau
                self.ramassees += 1
                self.balises[rang] = self.apparaitre(self.planeur, RAYON_BALISE, 0.5)
                if self.niveau > niveau:
                    for un in self.obstacles:
                        un.dx *= PLUS_VITE
                        un.dy *= PLUS_VITE
                    self.obstacles.append(self.obstacle(self.niveau))

    def heurter(self, avant):
        touche = False
        for un in self.obstacles:
            depart = un.copie()
            deriver(un)
            touche |= self.pas > self.abri and se_touchent(self.planeur, avant, un, depart)
        if touche:
            self.boucliers -= 1
            self.abri = self.pas + ABRI
            if not self.boucliers:
                self.phase = "lost"

    def __str__(self):
        """Tout l'état, comme NOVA écrit une valeur."""
        derniere = ", ".join("%s = %s" % (mot, "true" if self.derniere >> rang & 1 else "false")
                             for rang, mot in enumerate(MOTS))
        return ("Game at seed = %d, random = %d, tick = %d, phase = %s, ship = %s, beacons = [%s], obstacles = [%s], "
                "score = %d, collected = %d, shields = %d, safe_until = %d, last = (Command at %s)" % (
                    self.graine, self.hasard, self.pas, self.phase, self.planeur, ", ".join(map(str, self.balises)),
                    ", ".join(map(str, self.obstacles)), self.score, self.ramassees, self.boucliers, self.abri, derniere))

    def empreinte(self):
        return hashlib.sha256(str(self).encode("utf-8")).hexdigest()[:16]

    def bilan(self, nom):
        return "%s : score %d, niveau %d, %d boucliers, %d pas, %d s, identique\n" % (
            nom, self.score, self.niveau, self.boucliers, self.pas, self.pas // 120)


def deriver(un):
    un.x += un.dx
    un.y += un.dy
    if un.x < un.rayon and un.dx < 0.0 or un.x > LARGEUR - un.rayon and un.dx > 0.0:
        un.dx = -un.dx
    if un.y < un.rayon and un.dy < 0.0 or un.y > HAUTEUR - un.rayon and un.dy > 0.0:
        un.dy = -un.dy


def se_touchent(un, un_avant, autre, autre_avant):
    x, y = un_avant.x - autre_avant.x, un_avant.y - autre_avant.y
    dx, dy = un.x - autre.x - x, un.y - autre.y - y
    carre = dx * dx + dy * dy
    moment = borner(-(x * dx + y * dy) / carre, 0.0, 1.0) if carre > 0.0 else 0.0
    x, y, portee = x + dx * moment, y + dy * moment, un.rayon + autre.rayon
    return x * x + y * y <= portee * portee


# --- Enregistrements ---

def enregistrer(graine, masques):
    """Texte d'une partie, et la partie finie."""
    partie, series, points = Partie(graine), [], []
    for masque in masques:
        partie.avancer(masque)
        if series and series[-1][0] == masque:
            series[-1][1] += 1
        else:
            series.append([masque, 1])
        if partie.pas % POINTS == 0:
            points.append("point %d %s" % (partie.pas, partie.empreinte()))
    lignes = ["balises 1", "graine %d" % graine] + ["%d %d" % tuple(serie) for serie in series] + points
    return "\n".join(lignes + ["fin %d %s\n" % (partie.pas, partie.empreinte())]), partie


def lire(texte):
    """Graine et commande de chaque pas d'une partie enregistrée."""
    lignes = [ligne.split(" ") for ligne in texte.splitlines()]
    masques = []
    for mots in lignes[2:]:
        if mots[0] not in ("point", "fin"):
            masques += [int(mots[0])] * int(mots[1])
    return int(lignes[1][1]), masques


def piloter(alea, graine, combien):
    """Commandes d'un pilote : aller vers la balise la plus proche, s'écarter des obstacles, parfois se tromper."""
    partie, masques = Partie(graine), []
    while len(masques) < combien:
        masque = 0
        if partie.phase == "lost" or alea.random() < 0.002:
            masque = 32 if alea.random() < 0.7 else 0
        elif partie.phase == "paused" or alea.random() < 0.005:
            masque = 16 & ~partie.derniere  # une touche tenue ne bascule rien
        else:
            un = partie.planeur
            but = min(partie.balises, key=lambda autre: math.hypot(autre.x - un.x, autre.y - un.y))
            x, y = but.x - un.x - un.dx * 40, but.y - un.y - un.dy * 40
            for autre in partie.obstacles:
                loin = math.hypot(un.x - autre.x, un.y - autre.y)
                if loin < 110:
                    x += (un.x - autre.x) / loin * (120 - loin) * 6
                    y += (un.y - autre.y) / loin * (120 - loin) * 6
            masque = (8 if x > 6 else 4 if x < -6 else 0) | (2 if y > 6 else 1 if y < -6 else 0)
            if alea.random() < 0.03:
                masque = alea.randrange(16)
        for _ in range(alea.choice([1, 2, 6, 12])):
            partie.avancer(masque)
            masques.append(masque)
    return masques[:combien]


# --- Essais de la relecture ---

def essais_de_relecture(alea):
    """Nom, arguments, fichiers, code, sortie et erreur attendus de rejouer.nova."""
    essais, parties = [], {}
    for rang, combien in enumerate([1, 599, 600, 1200, 5000, 14400]):
        graine = alea.choice([0, 1, 42, 2 ** 32, alea.randrange(10 ** 9)])
        parties["partie %d é.txt" % rang], fin = enregistrer(graine, piloter(alea, graine, combien))
        nom = "partie %d é.txt" % rang
        essais.append(("%d pas, niveau %d" % (combien, fin.niveau), [nom], {nom: parties[nom]}, 0, fin.bilan(nom), ""))
    texte = parties["partie 4 é.txt"]
    lignes = texte.splitlines()
    points = [rang for rang, ligne in enumerate(lignes) if ligne.startswith("point")]

    def changer(rang, ligne):
        return "\n".join(lignes[:rang] + [ligne] + lignes[rang + 1:]) + "\n"
    faux = "0123456789abcdef"
    essais.append(("point de contrôle changé", ["p"], {"p": changer(points[2], "point 1800 " + faux)}, 1, "",
                   "p, la partie se sépare entre les pas 1200 et 1800\n"))
    essais.append(("fin changée", ["p"], {"p": changer(len(lignes) - 1, "fin 5000 " + faux)}, 1, "",
                   "p, la fin ne correspond pas, après 5000 pas\n"))
    # Une autre commande : le premier point de contrôle qui la voit est celui du témoin. Certaines
    # ne changent rien, pendant une pause par exemple.
    separes, essayee = [], 2
    while not separes:
        masque, combien = lignes[essayee].split()
        autre = changer(essayee, "%d %s" % (int(masque) ^ 1, combien))
        vus = [ligne for ligne in enregistrer(*lire(autre))[0].splitlines() if ligne.startswith("point")]
        separes = [rang for rang, ligne in enumerate(vus) if ligne != lignes[points[rang]]]
        essayee += 1
    essais.append(("commande changée", ["p"], {"p": autre}, 1, "", "p, la partie se sépare entre les pas %d et %d\n" % (
        separes[0] * POINTS, (separes[0] + 1) * POINTS)))
    essais.append(("tronquée", ["p"], {"p": "\n".join(lignes[:-1]) + "\n"}, 2, "",
                   "p, partie tronquée : la ligne « fin » manque après 5000 pas\n"))
    essais.append(("série perdue", ["p"], {"p": "\n".join(lignes[:2] + lignes[3:]) + "\n"}, 2, "",
                   "p, partie tronquée : %d pas au lieu de 5000\n" % (5000 - int(lignes[2].split()[1]))))
    for nom, contenu, erreur in [
            ("vide", "", "ligne 1 : ce n'est pas une partie de Balises"),
            ("graine absente", "balises 1\n0 5\nfin 5 x\n", "ligne 2 : la graine est attendue"),
            ("commande inconnue", "balises 1\ngraine 1\n64 5\n", "ligne 3 : « 64 5 » est incorrect"),
            ("série vide", "balises 1\ngraine 1\n1 0\n", "ligne 3 : « 1 0 » est incorrect"),
            ("trop longue", "balises 1\ngraine 1\n0 432001\n", "ligne 3 : « 0 432001 » est incorrect"),
            ("mots en trop", "balises 1\ngraine 1\n0 5 7\n", "ligne 3 : « 0 5 7 » est incorrect"),
            ("suite après la fin", "balises 1\ngraine 1\nfin 0 x\n0 5\n", "ligne 4 : rien ne suit la fin")]:
        essais.append((nom, ["p"], {"p": contenu}, 2, "", "p, %s\n" % erreur))
    essais.append(("absente", ["p"], {}, 3, "", "p : introuvable\n"))
    essais.append(("oubliée", [], {}, 2, "", "donner une partie enregistrée, comme : partie.txt\n"))
    essais.append(("deux parties, une mauvaise", ["partie 1 é.txt", "p"], {"partie 1 é.txt": parties["partie 1 é.txt"], "p": ""}, 2,
                   enregistrer(*lire(parties["partie 1 é.txt"]))[1].bilan("partie 1 é.txt"),
                   "p, ligne 1 : ce n'est pas une partie de Balises\n"))
    return essais


CADENCES = (30, 144)


def essais_de_cadence(alea):
    """La même partie d'une minute, dessinée à deux cadences d'écran simulées."""
    texte, partie = enregistrer(7, piloter(alea, 7, 7200))
    fin = "empreinte %s, identique\n" % partie.empreinte()
    essais = [(["p", str(images)], {"p": texte}, 0, 7200 * images // 120, fin) for images in CADENCES]
    abimee = texte.replace("fin 7200 ", "fin 7200 0")
    return essais + [(["p", "60"], {"p": abimee}, 1, 0, ""), (["p", "0"], {"p": texte}, 2, 0, ""), (["p"], {"p": texte}, 2, 0, "")]


def conclure_la_cadence(moteur, essais, reponses, est_mesure):
    """Vérifie les parties dessinées, et rapporte les durées si elles ont un sens."""
    fautes = 0
    for (arguments, _, code, images, fin), reponse in zip(essais, reponses):
        lignes = reponse.texte.split("\n")
        juste = reponse.code == code and reponse.texte.endswith(fin) and bool(reponse.message) == bool(code)
        if juste and not code:
            juste = lignes[0].startswith("simulation : 7200 pas, ") and lignes[1].startswith(
                "dessin : %d images à %s par seconde, " % (images, arguments[1]))
        if not juste:
            fautes += 1
            print("cadence %s, %s : code %d, %r, %r" % (arguments, moteur, reponse.code, reponse.texte, reponse.message))
        elif not code and est_mesure:
            print("  %s, %s\n  %s" % (moteur, lignes[0], lignes[1]))
    print("%s : même partie à %s images par seconde, %d écart(s)." % (moteur, " et ".join(map(str, CADENCES)), fautes))
    return fautes


def conclure(moteur, essais, reponses):
    fautes = 0
    for (nom, _, _, code, sortie, erreur), reponse in zip(essais, reponses):
        if (reponse.code, reponse.texte, reponse.message) != (code, sortie, erreur):
            fautes += 1
            print("%s, %s : code %d, %r, %r au lieu de %d, %r, %r" % (
                nom, moteur, reponse.code, reponse.texte, reponse.message, code, sortie, erreur))
    print("%s : %d relectures, %d écart(s)." % (moteur, len(essais), fautes))
    return fautes


# --- Faux navigateur ---

def demande_http(port, chemin="/", hote=None, plus=""):
    return ("GET %s HTTP/1.1\r\nHost: %s\r\nUser-Agent: essai\r\n%s\r\n" % (
        chemin, hote or "127.0.0.1:%d" % port, plus)).encode("ascii")


def demande_de_lien(port):
    return navigateur.demande_de_lien(port, "/link", "http://127.0.0.1:%d" % port)


def lire_messages(flux):
    """Messages envoyés par le programme : genre et contenu."""
    messages = []
    while flux:
        trouve = navigateur.premier_message(flux)
        if not trouve:
            raise invite.Panne("message incomplet : %r" % flux[:40])
        messages.append(trouve[:2])
        flux = flux[trouve[2]:]
    return messages


def verifier_refus(port, envoyer):
    """Ce que le programme répond à une page étrangère ou à une demande incorrecte."""
    page = (invite.RACINE / "nova" / "src" / "next" / "modules" / "window.html").read_bytes()
    ecarts = []
    for nom, demande, statut in [
            ("page", demande_http(port), "200 OK"), ("page par son nom", demande_http(port, "/?a=1", "localhost:%d" % port), "200 OK"),
            ("autre hôte", demande_http(port, "/", "exemple.test:%d" % port), "403 Forbidden"),
            ("autre chemin", demande_http(port, "/secret"), "404 Not Found"),
            ("autre méthode", demande_http(port).replace(b"GET", b"POST"), "405 Method Not Allowed"),
            ("autre origine", navigateur.demande_de_lien(port, "/link", "http://exemple.test"), "403 Forbidden"),
            ("lien sans WebSocket", demande_http(port, "/link", None, "Origin: http://127.0.0.1:%d\r\n" % port), "400 Bad Request"),
            ("première ligne", b"GET /\r\n\r\n", "400 Bad Request"),
            ("en-tête sans fin", b"GET / HTTP/1.1\r\nX: " + b"x" * 9000, "400 Bad Request")]:
        recu = envoyer(demande)
        entete, _, corps = recu.partition(b"\r\n\r\n")
        juste = entete.startswith(b"HTTP/1.1 %s\r\n" % statut.encode("ascii"))
        juste = juste and b"Content-Length: %d\r\n" % len(corps) in entete + b"\r\n" and (statut != "200 OK" or corps == page)
        if not juste:
            ecarts.append("%s : %r" % (nom, recu[:200]))
    return ecarts


def montrer(partie):
    """Ce qu'une image de cet état contient forcément : balises, centre des obstacles, score et niveau."""
    lignes = ["c %.1f %.1f 13.0 #ffd16640" % (un.x, un.y) for un in partie.balises]
    lignes += ["c %.1f %.1f %.1f #8d1f3c" % (un.x, un.y, un.rayon * 0.62) for un in partie.obstacles]
    lignes += ["t 16.0 30.0 20 left #e6edf3 Score %d" % partie.score, "t 16.0 54.0 15 left #9fb1c1 Niveau %d" % partie.niveau]
    return lignes + ["c %.1f 24.0 9.0 #4cc9f0" % (LARGEUR - 24 - rang * 26) for rang in range(partie.boucliers)]


def verifier_images(messages, graine, masques):
    """Chaque image est bien formée et montre un état de la partie enregistrée, dans l'ordre du temps."""
    ecarts = []
    forme = re.compile(r"b #\w+|c( -?[\d.]+){3} #\w+|r( -?[\d.]+){4} #\w+|l( -?[\d.]+){5} #\w+|p #\w+( -?[\d.]+ -?[\d.]+)+|"
                       r"t( -?[\d.]+){2} \d+ (left|center) #\w+ .+")
    if messages[0] != (1, b"size\n960 540\nBalises"):
        ecarts.append("taille annoncée : %r" % (messages[0],))
    images = [contenu.decode("utf-8").split("\n") for genre, contenu in messages[1:] if genre == 1]
    for image in images:
        mauvaises = [ligne for ligne in image[1:] if not forme.fullmatch(ligne)]
        if image[0] != "picture" or mauvaises:
            ecarts.append("image mal formée : %r" % mauvaises[:3])
            break
    partie, reste = Partie(graine), iter(masques)
    for rang, image in enumerate(images):
        vues = [ligne for ligne in image if re.search(r"#ffd16640$|#8d1f3c$|Score \d+$|Niveau \d+$| 24\.0 9\.0 #4cc9f0$", ligne)
                and "finie" not in ligne]
        texte = "\n".join(image)
        phase = "paused" if " Pause\n" in texte else "lost" if " Partie finie, " in texte else "playing"
        while (vues, phase) != (montrer(partie), partie.phase):
            masque = next(reste, None)
            if masque is None:
                ecarts.append("l'image %d ne montre aucun état de la partie : %r" % (rang, vues))
                return ecarts, images
            partie.avancer(masque)
    return ecarts, images


def verifier_session(texte, sortie):
    """La partie que le jeu a enregistrée est celle du témoin, et son bilan aussi."""
    graine, masques = lire(texte)
    encore, partie = enregistrer(graine, masques)
    ecarts = [] if encore == texte else ["la partie enregistrée n'est pas celle du témoin"]
    if "score %d, niveau %d, %d pas, " % (partie.score, partie.niveau, partie.pas) not in sortie:
        ecarts.append("bilan : %r" % sortie)
    return ecarts, masques


# --- Banc invité ---

def sources():
    return {un.name: un.read_bytes() for un in JEU.glob("*.nova")}


QUITTES = 4  # essais où la fenêtre est quittée juste après une reprise


def session_simulee():
    """Une partie jouée dans le banc : chaque « attend » y dure ce que le jeu demande d'attendre."""
    evenements = [("ouvre", 1), ("recoit", 1, demande_http(40000)[:30]), ("recoit", 1, demande_http(40000)[30:]),
                  ("ouvre", 2), ("recoit", 2, demande_de_lien(40000) + navigateur.message("?"))]

    def tenir(touche, combien):
        for signe in "+-":
            evenements.append(("recoit", 2, navigateur.message(signe + touche)))
            evenements.extend([("attend", 0)] * combien + [("recoit", 2, navigateur.message("?"))])
            combien = 3
    for touche, combien in [("ArrowRight", 40), ("KeyW", 60), ("ArrowLeft", 80), ("KeyP", 4), ("ArrowDown", 20), ("KeyP", 2)]:
        tenir(touche, combien)
    # Une touche si brève qu'aucun pas ne passe pendant qu'elle est tenue.
    evenements.append(("recoit", 2, navigateur.message("+KeyR") + navigateur.message("-KeyR")))
    evenements += [("attend", 0)] * 10
    evenements += [("recoit", 2, navigateur.message("signe de vie", 9)), ("recoit", 2, navigateur.message("?")), ("recoit", 2, navigateur.message("!"))]
    evenements += [("attend", 0)] * 5
    # La fenêtre est quittée aussitôt après une reprise, à chaque écart possible avec le pas suivant.
    for ecart in range(QUITTES):
        evenements.append(("recoit", 2, navigateur.message("+KeyP") + navigateur.message("-KeyP")))
        evenements += [("attend", 0)] * ecart + [("recoit", 2, navigateur.message("!"))]
        evenements += [("attend", 0)] * 8 + [("recoit", 2, navigateur.message("?"))]
    evenements.append(("recoit", 2, navigateur.message("+Escape")))
    return service.scenario(evenements)


def verifier_au_banc(moteur, reponse):
    """La session simulée, vue de l'extérieur."""
    ecarts = []
    if reponse.code or reponse.message or not reponse.texte.startswith("Balises : ouvrez http://127.0.0.1:40000/ dans"):
        return ["code %d, %r, %r" % (reponse.code, reponse.texte, reponse.message)]
    page = reponse.ecrits[reseau.NOM + "/1"]
    if not page.startswith(b"HTTP/1.1 200 OK\r\n") or b"<canvas" not in page:
        ecarts.append("page : %r" % page[:100])
    messages = lire_messages(navigateur.suite_de_l_accueil(reponse.ecrits[reseau.NOM + "/2"]))
    trouves, masques = verifier_session(reponse.ecrits[PARTIE].decode("utf-8"), reponse.texte)
    ecarts += trouves
    trouves, images = verifier_images(messages, 42, masques)
    ecarts += trouves
    if len(images) != 14 + QUITTES or (10, b"signe de vie") not in messages or messages[-1] != (8, b"\x03\xe8"):
        ecarts.append("%d images, puis %r" % (len(images), [un for un in messages if un[0] != 1]))
    # Une touche tenue pendant quatre attentes, une touche brève, et la pause quand la fenêtre est quittée.
    for nom, masque in [("droite", 8), ("haut", 1), ("gauche", 4), ("pause", 16), ("bas", 2), ("redémarrage", 32)]:
        if masque not in masques:
            ecarts.append("commande perdue : " + nom)
    if masques.count(32) != 1 or not any("Pause" in ligne for ligne in images[7]):
        ecarts.append("redémarrage ou pause")
    for rang, image in enumerate(images[-QUITTES:]):
        if not any("Pause" in ligne for ligne in image):
            ecarts.append("fenêtre quittée %d attentes après une reprise : pas de pause" % rang)
    print("%s : session simulée de %d pas, %d images, %d écart(s)." % (moteur, len(masques), len(images), len(ecarts)))
    return ecarts


def par_le_banc(alea):
    tous = sources()
    noms = ("rejouer", "jeu", "cadence")
    demandes = [invite.Demande(["build", "--rust", "rust", nom + ".nova"], tous) for nom in noms]
    essais, cadences = essais_de_relecture(alea), essais_de_cadence(alea)
    relectures = [invite.Demande(arguments, {nom: texte.encode("utf-8") for nom, texte in fichiers.items()})
                  for _, arguments, fichiers, *_ in essais]
    dessinees = [invite.Demande(un[0], {nom: texte.encode("utf-8") for nom, texte in un[1].items()}) for un in cadences]
    session = invite.Demande(["--graine", "42", "--enregistrer", PARTIE], {reseau.NOM: session_simulee()})
    voulues = [("rejouer", un) for un in relectures] + [("cadence", un) for un in dessinees] + [("jeu", session)]
    demandes += [invite.Demande(["run", nom + ".nova", *un.arguments], {**tous, **un.fichiers}) for nom, un in voulues]
    reponses = invite.executer(demandes, delai=300)
    for nom, produit in zip(noms, reponses):
        if produit.code:
            raise invite.Panne("%s : traduction refusée\n%s" % (nom, produit.message))
    natif.reunir([produit.ecrits for produit in reponses[:len(noms)]])
    natives = natif.lancer(natif.compiler("1"), [(noms.index(nom), un) for nom, un in voulues])
    fautes = 0
    for moteur, recues in (("Interpréteur", reponses[len(noms):]), ("Natif", natives)):
        fautes += conclure(moteur, essais, recues)
        # Les durées du banc sont celles d'une machine émulée, qui calcule les réels par logiciel.
        fautes += conclure_la_cadence(moteur, cadences, recues[len(essais):], False)
        ecarts = verifier_au_banc(moteur, recues[-1])
        fautes += len(ecarts)
        for ecart in ecarts:
            print("  " + ecart[:1500])
    return fautes


# --- Vrais processus ---

class Page(navigateur.Lien):
    """Une page ouverte par de vraies connexions."""

    def __init__(self, port):
        super().__init__(port, "/link", "http://127.0.0.1:%d" % port)

    def image(self):
        self.envoyer("?")
        return self.recevoir()


def envoyer_une_demande(port):
    def envoyer(demande):
        with socket.create_connection(("127.0.0.1", port), service.DELAI) as prise:
            prise.sendall(demande)
            recu = b""
            while True:
                try:
                    morceau = prise.recv(65536)
                except ConnectionError:
                    return recu
                if not morceau:
                    return recu
                recu += morceau
    return envoyer


def ouvrir_le_jeu(commande, dossier):
    """Lance le jeu et rend son processus et le port de sa page."""
    proc = subprocess.Popen(commande + ["--graine", "42", "--enregistrer", PARTIE], cwd=str(dossier),
                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    annonce = re.search(rb"http://127\.0\.0\.1:(\d+)/", proc.stdout.readline())
    if not annonce:
        proc.kill()
        raise invite.Panne("le jeu n'annonce aucune adresse\n%s" % proc.communicate()[1].decode("utf-8", "replace"))
    return proc, int(annonce.group(1))


def session_reelle(commande, cadence, dossier):
    """Joue quelques secondes avec une page qui demande des images à cette cadence."""
    ecarts = []
    proc, port = ouvrir_le_jeu(commande, dossier)
    try:
        ecarts += verifier_refus(port, envoyer_une_demande(port))
        page = Page(port)
        messages = [page.recevoir()]
        debut = time.monotonic()
        gestes = [(0.3, "+ArrowRight"), (0.9, "-ArrowRight"), (1.0, "+KeyW"), (1.4, "-KeyW"), (1.5, "+KeyP"), (1.6, "-KeyP"),
                  (1.9, "+KeyP"), (2.0, "-KeyP"), (2.1, "+ArrowLeft"), (2.6, "-ArrowLeft")]
        images = 0
        while time.monotonic() - debut < 3.0:
            while gestes and time.monotonic() - debut >= gestes[0][0]:
                page.envoyer(gestes.pop(0)[1])
            messages.append(page.image())
            images += 1
            time.sleep(1 / cadence)
        page.envoyer("+Escape")
        while messages[-1][0] != 8:
            messages.append(page.recevoir())
        duree = time.monotonic() - debut
        sortie, erreur = proc.communicate(timeout=service.DELAI)
        page.fermer()
        if proc.returncode or erreur:
            ecarts.append("code %d, %r" % (proc.returncode, erreur))
        texte = (Path(dossier) / PARTIE).read_text("utf-8")
        trouves, masques = verifier_session(texte, sortie.decode("utf-8"))
        ecarts += trouves + verifier_images(messages, 42, masques)[0]
        # 120 pas par seconde, à la durée du lancement près, quelle que soit la cadence des images.
        if not 0.85 * 120 * duree <= len(masques) <= 1.05 * 120 * duree + 24:
            ecarts.append("%d pas en %.2f s" % (len(masques), duree))
        for masque in (8, 1, 16, 4):
            if masque not in masques:
                ecarts.append("commande perdue : %d" % masque)
        return ecarts, "%d images demandées à %d par seconde, %d pas en %.2f s, soit %.1f par seconde" % (
            images, cadence, len(masques), duree, len(masques) / duree)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.communicate()


# --- Vrai navigateur ---

# Couleur attendue et couleur vue au centre de chaque balise, de chaque obstacle et du planeur.
CENTRES = """(() => {
  const vue = (x, y) => "#" + Array.from(brush.getImageData(Math.round(x), Math.round(y), 1, 1).data.slice(0, 3),
    (un) => un.toString(16).padStart(2, "0")).join("");
  const trouves = [];
  for (const ligne of last) {
    const [genre, ...v] = ligne.split(" ");
    if (genre === "c" && v[3] === "#ffd16640") trouves.push(["#ffd166", vue(v[0], v[1])]);
    if (genre === "c" && v[3] === "#8d1f3c") trouves.push([v[3], vue(v[0], v[1])]);
    if (genre === "p" && v[0] === "#4cc9f0") trouves.push([v[0], vue((+v[1] + +v[3] + +v[5]) / 3, (+v[2] + +v[4] + +v[6]) / 3)]);
  }
  return trouves;
})()"""
PLANEUR = """(() => {
  const v = (last.find((ligne) => ligne.startsWith("p #4cc9f0 ")) || "").split(" ").slice(2).map(Number);
  return v.length ? (v[0] + v[2] + v[4]) / 3 : null;
})()"""
EN_PAUSE = 'last.some((ligne) => ligne.endsWith(" Pause"))'
# Durée entre une touche et la première image qui montre son effet, dans la page.
REACTION = """new Promise((fini) => {
  const debut = performance.now(), avant = draw, etait = %s;
  draw = (lignes) => {
    avant(lignes);
    if (%s !== etait) { draw = avant; fini(performance.now() - debut); }
  };
  for (const genre of ["keydown", "keyup"]) dispatchEvent(new KeyboardEvent(genre, {code: "KeyP"}));
})""" % (EN_PAUSE, EN_PAUSE)
CADENCE = """new Promise((fini) => {
  const instants = [], avant = draw;
  draw = (lignes) => { avant(lignes); instants.push(performance.now()); };
  setTimeout(() => { draw = avant; fini(instants); }, 3000);
})"""


def resumer(durees):
    """Médiane, 95e centile et pire de ces durées, en millisecondes."""
    durees = sorted(durees)
    return "médiane %.1f ms, p95 %.1f, pire %.1f" % (durees[len(durees) // 2], durees[len(durees) * 95 // 100], durees[-1])


def voir(commande, dossier, capture=None):
    """Joue dans un vrai navigateur, au clavier, et regarde les pixels."""
    ecarts = []

    def verifier(est_vrai, quoi):
        if not est_vrai:
            ecarts.append(quoi)
    proc, port = ouvrir_le_jeu(commande, dossier)
    page = None
    try:
        page = navigateur.Navigateur("http://127.0.0.1:%d/" % port, 960, 540)
        verifier(page.attendre('typeof last !== "undefined" && last.length > 0'), "aucune image")
        apparence = page.evaluer("[document.title, canvas.width, canvas.height, state.textContent]")
        verifier(apparence == ["Balises", 960, 540, ""], "page : %r" % apparence)
        time.sleep(1.8)  # le planeur clignote pendant 180 pas
        # Une forme peut en couvrir une autre un instant : une de ces images doit être entièrement juste.
        vues = []
        for _ in range(10):
            vues.append(page.evaluer(CENTRES))
            time.sleep(0.1)
        verifier(any(len(une) == 6 and all(voulue == vue for voulue, vue in une) for une in vues), "pixels : %r" % vues)
        if capture:
            page.capturer(capture)
        depart = page.evaluer(PLANEUR)
        page.touche("ArrowRight", True)
        time.sleep(0.4)
        page.touche("ArrowRight", False)
        arrivee = page.evaluer(PLANEUR)
        verifier(depart and arrivee and arrivee > depart + 20, "planeur : %r puis %r" % (depart, arrivee))
        for nom, code in [("touche P", None), ("fenêtre quittée", 'dispatchEvent(new Event("blur"))')]:
            if code:
                page.evaluer(code)
            else:
                page.touche("KeyP", True)
                page.touche("KeyP", False)
            verifier(page.attendre(EN_PAUSE, 5), "%s : pas de pause" % nom)
            image = page.evaluer("last")
            time.sleep(0.2)
            verifier(page.evaluer("last") == image, "%s : quelque chose bouge en pause" % nom)
            page.touche("KeyP", True)
            page.touche("KeyP", False)
            verifier(page.attendre("!" + EN_PAUSE, 5), "%s : pas de reprise" % nom)
        instants = page.evaluer(CADENCE)
        ecoules = [apres - avant for avant, apres in zip(instants, instants[1:])]
        reactions = []
        for _ in range(20):
            time.sleep(0.05)  # deux appuis dans un même pas n'en feraient qu'un
            reactions.append(page.evaluer(REACTION))
        page.touche("Escape", True)
        verifier(page.attendre("state.textContent === 'Le programme est terminé.'", 5), "fin non annoncée")
        sortie, erreur = proc.communicate(timeout=service.DELAI)
        verifier(proc.returncode == 0 and not erreur, "code %d, %r" % (proc.returncode, erreur))
        ecarts += verifier_session((Path(dossier) / PARTIE).read_text("utf-8"), sortie.decode("utf-8"))[0]
        return ecarts, "%s, %.0f images par seconde, entre deux images %s, de la touche à l'image %s" % (
            page.nom, len(ecoules) * 1000 / (instants[-1] - instants[0]), resumer(ecoules), resumer(reactions))
    finally:
        if page:
            page.fermer()
        if proc.poll() is None:
            proc.kill()
            proc.communicate()


def voir_partout(moteur, capture):
    """La vue, par de vrais exécutables ou par la machine du banc reliée à ce PC."""
    fautes = 0
    with tempfile.TemporaryDirectory(prefix="vue é ") as produits:
        if moteur:
            natif_ici = str(Path(produits) / ("jeu" + (".exe" if os.name == "nt" else "")))
            subprocess.run([str(moteur), "build", str(JEU / "jeu.nova"), natif_ici], check=True, timeout=300)
            commandes = {"Interpréteur": [str(moteur), "run", str(JEU / "jeu.nova")], "Natif": [natif_ici]}
        else:
            direct = [sys.executable, str(invite.RACINE / "outils" / "direct.py")]
            commandes = {"Interpréteur": direct + [str(JEU / "jeu.nova")], "Natif": direct + ["--natif", str(JEU / "jeu.nova")]}
        for titre, commande in commandes.items():
            with tempfile.TemporaryDirectory() as dossier:
                ecarts, bilan = voir(commande, dossier, capture)
            print("%s : %s, %d écart(s)." % (titre, bilan, len(ecarts)))
            for ecart in ecarts:
                print("  " + ecart[:1500])
            fautes += len(ecarts)
    return fautes


def par_un_executable(moteur, alea):
    suffixe = ".exe" if os.name == "nt" else ""
    fautes = 0
    essais, cadences = essais_de_relecture(alea), essais_de_cadence(alea)

    def executer(commande, arguments, fichiers):
        with tempfile.TemporaryDirectory() as dossier:
            for nom, texte in fichiers.items():
                (Path(dossier) / nom).write_bytes(texte.encode("utf-8"))
            proc = subprocess.run(commande + arguments, cwd=dossier, capture_output=True, timeout=120, check=False)
            return invite.Reponse(proc.returncode, 0, proc.stdout, proc.stderr, {})
    with tempfile.TemporaryDirectory(prefix="jeu é ") as produits:
        natifs = {}
        for nom in ("rejouer", "jeu", "cadence"):
            natifs[nom] = [str(Path(produits) / (nom + suffixe))]
            subprocess.run([str(moteur), "build", str(JEU / (nom + ".nova")), natifs[nom][0]], check=True, timeout=300)
        interpretes = {nom: [str(moteur), "run", str(JEU / (nom + ".nova"))] for nom in natifs}
        for titre, commandes in (("Interpréteur", interpretes), ("Natif", natifs)):
            fautes += conclure(titre, essais, [executer(commandes["rejouer"], *un[1:3]) for un in essais])
            fautes += conclure_la_cadence(titre, cadences, [executer(commandes["cadence"], *un[:2]) for un in cadences], True)
            for cadence in (30, 144):
                with tempfile.TemporaryDirectory() as dossier:
                    ecarts, bilan = session_reelle(commandes["jeu"], cadence, dossier)
                    print("%s : %s, %d écart(s)." % (titre, bilan, len(ecarts)))
                    for ecart in ecarts:
                        print("  " + ecart[:1500])
                    fautes += len(ecarts)
    return fautes


def main():
    options = argparse.ArgumentParser(description="Éprouve Balises, le jeu écrit en NOVA.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--vue", action="store_true", help="joue dans un vrai navigateur sans fenêtre, rien d'autre")
    options.add_argument("--capture", type=Path, metavar="PNG", help="avec --vue, garde une image de la page")
    options.add_argument("--graine", type=int, default=1, help="parties du pilote, 1 par défaut")
    options.add_argument("--partie", type=Path, metavar="FICHIER", help="vérifie cette partie avec le témoin, rien d'autre")
    options.add_argument("--ecrire", type=Path, metavar="FICHIER", help="écrit une partie du pilote, rien d'autre")
    options.add_argument("--pas", type=int, default=7200, help="longueur de cette partie, 7200 pas par défaut")
    choix = options.parse_args()
    alea = random.Random(choix.graine)
    if choix.partie:
        texte = choix.partie.read_text("utf-8")
        encore, partie = enregistrer(*lire(texte))
        print(partie.bilan(choix.partie.name) if encore == texte else "cette partie n'est pas celle du témoin", end="\n")
        return 0 if encore == texte else 1
    if choix.ecrire:
        texte, partie = enregistrer(choix.graine, piloter(alea, choix.graine, choix.pas))
        choix.ecrire.write_text(texte, encoding="utf-8", newline="\n")
        print("score %d, niveau %d, %d pas" % (partie.score, partie.niveau, partie.pas))
        return 0
    moteur = choix.moteur.resolve() if choix.moteur else None
    try:
        if choix.vue:
            return 1 if voir_partout(moteur, choix.capture) else 0
        print("Graine %d." % choix.graine)
        fautes = par_un_executable(moteur, alea) if moteur else par_le_banc(alea)
    except (invite.Panne, navigateur.Absent, subprocess.SubprocessError, OSError, EOFError) as panne:
        print("%s : %s" % (type(panne).__name__, panne), file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
