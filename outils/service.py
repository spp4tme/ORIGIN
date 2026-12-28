"""Éprouve le service de scores écrit en NOVA, examples/next/scores : serveur et client.

Un témoin Python connaît le contrat du service, pas son code. Il décide de chaque réponse, octet
pour octet, puis elle est comparée à celle du programme, interprété et natif.

  py -3 outils/service.py                                banc invité : événements donnés un par un
  py -3 outils/service.py --moteur target/release/nova   vrais processus et vraies connexions
  py -3 outils/service.py --graine 7                     autres échanges

Avec --moteur s'ajoutent des clients simultanés, un client lent, un client qui ne lit plus, le port
rendu à l'arrêt, le client écrit en NOVA face au serveur écrit en NOVA, et la durée des échanges.
Rien ne quitte 127.0.0.1. Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import contextlib
import json
import os
import random
import re
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

import invite
import natif
import next as corpus
import reseau

SCORES = invite.RACINE / "examples" / "next" / "scores"
PROGRAMMES = ("serveur", "client")
LONGUEUR = 4096
DELAI = 20.0


# --- Témoin ---

def en_json(valeur):
    return json.dumps(valeur, ensure_ascii=False, separators=(",", ":")).encode("utf-8")


def affichable(texte):
    return not re.search("[\x00-\x1f\x7f-\x9f\u2028-\u202e\u2066-\u2069]", texte)


class Temoin:
    """Le service tel que son contrat le décrit."""

    def __init__(self, arret=False, scores=()):
        self.scores, self.arret, self.fini = list(scores), arret, False
        self.attente = {}

    def refuser(self, raison):
        return {"refus": raison}

    def decider(self, contenu):
        try:
            demande = json.loads(contenu.decode("utf-8"), object_pairs_hook=dict)
        except UnicodeDecodeError:
            return self.refuser("UTF-8 incorrect")
        except ValueError:
            return self.refuser("JSON incorrect…")
        lire = demande.get if isinstance(demande, dict) else lambda _: None
        if lire("depot") is not None:
            depot = lire("depot")
            depot = depot if isinstance(depot, dict) else {}
            joueur, points = depot.get("joueur"), depot.get("points")
            if not isinstance(joueur, str):
                return self.refuser("joueur absent")
            if not isinstance(points, int) or isinstance(points, bool):
                return self.refuser("points absents")
            if not 1 <= len(joueur) <= 24 or not affichable(joueur):
                return self.refuser("un joueur a de 1 à 24 caractères affichables")
            if not 0 <= points <= 10 ** 9:
                return self.refuser("les points vont de 0 à 1000000000")
            self.scores.append((joueur, points))
            return {"rang": sum(autre >= points for _, autre in self.scores[:-1]) + 1, "total": len(self.scores)}
        if lire("classement") is not None:
            limite = lire("classement")
            if not isinstance(limite, int) or isinstance(limite, bool):
                return self.refuser("classement attend un nombre")
            if not 1 <= limite <= 30:
                return self.refuser("un classement a de 1 à 30 lignes")
            # Le tri de Python garde l'ordre d'arrivée entre deux résultats égaux.
            meilleurs = sorted(self.scores, key=lambda score: -score[1])[:limite]
            return {"classement": [{"joueur": nom, "points": points} for nom, points in meilleurs],
                    "total": len(self.scores)}
        if lire("arret") is True:
            if not self.arret:
                return self.refuser("ce service ne s'arrête pas à la demande")
            self.fini = True
            return {"arret": True}
        return self.refuser("demande inconnue")

    def recevoir(self, client, octets):
        """Réponses à ces octets, et vrai si la connexion doit alors être fermée."""
        flux = self.attente.get(client, b"") + octets
        reponses = []
        while len(flux) >= 4 and not self.fini:
            longueur = int.from_bytes(flux[:4], "big")
            if longueur > LONGUEUR:
                return reponses, True
            if len(flux) - 4 < longueur:
                break
            reponses.append(self.decider(flux[4:4 + longueur]))
            flux = flux[4 + longueur:]
        self.attente[client] = flux
        return reponses, False

    def fichier(self):
        """Une ligne par résultat, dans l'ordre d'arrivée."""
        return b"".join(en_json({"joueur": nom, "points": points}) + b"\n" for nom, points in self.scores)


def est_conforme(recu, attendues):
    """Compare un flux de réponses à celles du témoin. Une raison finie par « … » n'est fixée qu'au début."""
    for attendue in attendues:
        longueur = int.from_bytes(recu[:4], "big")
        contenu, recu = recu[4:4 + longueur], recu[4 + longueur:]
        raison = attendue.get("refus", "")
        if raison.endswith("…"):
            if not contenu.startswith(en_json({"refus": raison[:-1]})[:-2]):
                return False
        elif contenu != en_json(attendue):
            return False
    return not recu


# --- Échanges au hasard ---

class Echange(NamedTuple):
    nom: str
    options: list
    evenements: list  # comme reseau.lire, avec des octets
    attendues: dict  # client : réponses du témoin
    fichiers: dict
    resultats: bytes  # contenu final de scores.txt, si le service le garde


def demander(alea):
    """Une demande, correcte neuf fois sur dix."""
    if alea.random() < 0.08:
        return alea.choice([
            b"", b"{", b"[]", b"7", b"null", b'{"depot":{}}', b'{"depot":{"joueur":"A"}}', b'{"depot":7}',
            b'{"depot":{"joueur":"","points":1}}', b'{"depot":{"joueur":"A","points":-1}}',
            b'{"depot":{"joueur":"A","points":1.5}}', b'{"depot":{"joueur":"A","points":1000000001}}',
            b'{"depot":{"joueur":"a\\u001b[31m","points":1}}', b'{"classement":0}', b'{"classement":31}',
            b'{"classement":"tout"}', b'{"arret":true}', b'{"arret":false}', b'\xff', b'{"depot":{"joueur":"A",}}',
            en_json({"depot": {"joueur": "N" * 25, "points": 3}})])
    if alea.random() < 0.3:
        return en_json({"classement": alea.randint(1, 30)})
    joueur = alea.choice(["Ada", "Été", "日本", "e\u0301", "Zoé \"Z\"", "a\\b", "N" * 24, "Linus 😀"])
    return en_json({"depot": {"joueur": joueur, "points": alea.choice([0, 7, 7, 7, alea.randint(0, 99), 10 ** 9])}})


def couper(alea, flux):
    """Le même flux en morceaux, parfois au milieu d'une longueur ou d'un caractère."""
    morceaux = []
    while flux:
        taille = alea.choice([1, 2, 3, 5, 40, len(flux)])
        morceaux.append(flux[:taille])
        flux = flux[taille:]
    return morceaux


def echange_au_hasard(alea, nom, clients):
    """Des clients mêlés. Chacun finit, coupe au milieu d'un message, ou annonce une longueur interdite."""
    gardes = [("Déjà là", 7), ("Aussi", 50)] if alea.random() < 0.5 else []
    temoin = Temoin(scores=gardes)
    avant = temoin.fichier()
    files = {}
    for client in range(1, clients + 1):
        flux = b"".join(reseau.trame(demander(alea)) for _ in range(alea.randint(1, 12)))
        fin = alea.choice(["finit", "finit", "coupe", "interdit"])
        if fin == "interdit":
            flux += alea.choice([4097, 2 ** 32 - 1]).to_bytes(4, "big")
        elif alea.random() < 0.5:
            flux += reseau.trame(b'{"classement":3}')[:alea.randint(1, 10)]
        files[client] = [("ouvre", client)] + [("recoit", client, un) for un in couper(alea, flux)]
        if fin != "interdit":
            files[client].append((fin, client))
    evenements, attendues = [], {client: [] for client in files}
    # Le numéro d'une connexion est son rang d'arrivée.
    ouverts = 0
    while any(files.values()):
        client = alea.choice([un for un, reste in files.items() if reste and un <= ouverts + 1])
        evenement = files[client].pop(0)
        evenements.append(evenement)
        ouverts = max(ouverts, client)
        if evenement[0] == "recoit":
            reponses, est_ferme = temoin.recevoir(client, evenement[2])
            attendues[client] += reponses
            if est_ferme:
                files[client].clear()
    options = ["--fichier", "scores é.txt", "--connexions", str(clients)]
    return Echange(nom, options, evenements, attendues, {"scores é.txt": avant} if gardes else {}, temoin.fichier())


def echanges(alea):
    """Échanges au hasard, puis ceux qui visent une règle précise."""
    tous = [echange_au_hasard(alea, "au hasard %d" % rang, alea.randint(1, 5)) for rang in range(12)]
    # Un message coupé à chaque octet, puis trois messages réunis.
    trame = reseau.trame(en_json({"depot": {"joueur": "日本", "points": 5}}))
    for coupe in range(1, len(trame)):
        temoin = Temoin()
        evenements = [("ouvre", 1), ("recoit", 1, trame[:coupe]), ("recoit", 1, trame[coupe:] + trame * 2), ("finit", 1)]
        reponses = temoin.recevoir(1, trame * 3)[0]
        tous.append(Echange("coupe à %d" % coupe, ["--connexions", "1"], evenements, {1: reponses}, {}, None))
    # L'arrêt demandé : les autres connexions sont fermées, et ce qui suit n'a plus de réponse.
    temoin = Temoin(arret=True)
    depot, arret = trame, reseau.trame(b'{"arret":true}')
    premier = temoin.recevoir(1, depot)[0]
    second = temoin.recevoir(2, arret + depot)[0]
    tous.append(Echange("arrêt demandé", ["--arret"], [
        ("ouvre", 1), ("ouvre", 2), ("recoit", 1, depot), ("recoit", 2, arret + depot)], {1: premier, 2: second}, {}, None))
    return tous


# --- Banc invité ---

def programme_au_banc(nom, fichiers):
    sources = {un.name: un.read_bytes() for un in SCORES.glob("*.nova")}
    return invite.Demande(["build", "--rust", "rust", nom + ".nova"], {**sources, **fichiers}), sources


def scenario(evenements):
    """Le même échange, tel que le banc le lit."""
    lignes = [" ".join([un[0], str(un[1])] + [morceau.hex() for morceau in un[2:]]) for un in evenements]
    return "\n".join(lignes).encode("ascii")


class Essai(NamedTuple):
    nom: str
    programme: str
    arguments: list
    fichiers: dict
    controler: object  # reponse -> écarts


def essais_du_serveur(alea):
    essais = []
    for un in echanges(alea):
        def controler(reponse, un=un):
            ecarts = []
            if (reponse.code, reponse.texte, reponse.message) != (0, "READY 40000\n", ""):
                ecarts.append("code %d, sortie %r, erreur %r" % (reponse.code, reponse.texte, reponse.message))
            for client, attendues in un.attendues.items():
                recu = reponse.ecrits.get("%s/%d" % (reseau.NOM, client), b"")
                if not est_conforme(recu, attendues):
                    ecarts.append("client %d : %r au lieu de %s" % (client, recu, attendues))
            if un.resultats is not None:
                garde = reponse.ecrits.get("scores é.txt", un.fichiers.get("scores é.txt", b""))
                if garde != un.resultats:
                    ecarts.append("résultats gardés : %r au lieu de %r" % (garde, un.resultats))
            return ecarts
        essais.append(Essai("échange " + un.nom, "serveur", un.options,
                            {**un.fichiers, reseau.NOM: scenario(un.evenements)}, controler))
    return essais + essais_des_limites()


def essais_des_limites():
    """Ce qui protège le service : clients muets, client qui ne lit plus, fichier et options incorrects."""
    essais = []

    def attendre(nom, arguments, fichiers, evenements, controler):
        essais.append(Essai(nom, "serveur", arguments, {**fichiers, reseau.NOM: scenario(evenements)}, controler))

    # Chaque « attend » laisse passer une seconde. Le premier client se tait, le second parle.
    depot = reseau.trame(en_json({"depot": {"joueur": "A", "points": 1}}))
    bavard = [("ouvre", 1), ("ouvre", 2), ("recoit", 1, depot[:9])]
    for _ in range(6):
        bavard += [("attend", 0), ("recoit", 2, depot)]
    bavard += [("recoit", 1, depot[9:]), ("finit", 2)]

    def muet(reponse):
        reste = reponse.ecrits.get(reseau.NOM + "/1", b"")
        rangs = reponse.ecrits.get(reseau.NOM + "/2", b"").count(b'"rang"')
        return [] if (reponse.code, reste, rangs) == (0, b"", 6) else ["code %d, %r, %d réponses" % (reponse.code, reste, rangs)]
    attendre("un client muet perd sa place", ["--connexions", "2", "--inactivite", "4000"], {}, bavard, muet)

    # Des classements demandés sans jamais être lus : au-delà de 1 Mio en attente, la connexion est fermée.
    gros = [("日本" * 12, 10 ** 9 - rang) for rang in range(30)]
    demande = reseau.trame(b'{"classement":30}')
    sourd = [("ouvre", 1), ("bloque", 1), ("ouvre", 2)] + [("recoit", 1, demande * 10)] * 60 + [
        ("recoit", 2, demande), ("finit", 2)]

    def bloque(reponse):
        envoye, autre = (reponse.ecrits.get("%s/%d" % (reseau.NOM, client), b"") for client in (1, 2))
        une = len(en_json(Temoin(scores=gros).decider(b'{"classement":30}'))) + 4
        juste = reponse.code == 0 and len(autre) == une and 2 ** 20 - une <= len(envoye) <= 2 ** 20 + une
        return [] if juste else ["code %d, %d octets confiés, %d à l'autre client, %r" % (
            reponse.code, len(envoye), len(autre), reponse.message)]
    # Interprété dans une machine émulée, ce travail dure plus que l'inactivité permise d'habitude.
    attendre("un client qui ne lit plus est fermé",
             ["--connexions", "2", "--fichier", "scores.txt", "--inactivite", "3600000"],
             {"scores.txt": Temoin(scores=gros).fichier()}, sourd, bloque)

    def refus(code, message):
        def controler(reponse):
            juste = reponse.code == code and not reponse.sortie and reponse.message.startswith(message)
            return [] if juste else ["code %d, sortie %r, erreur %r" % (reponse.code, reponse.texte, reponse.message)]
        return controler
    bon = Temoin(scores=[("A", 1)]).fichier()
    for nom, contenu, message in [
            ("JSON", bon + b"{", "scores.txt ligne 2 : JSON incorrect, colonne 2"),
            ("points", bon * 2 + b'{"joueur":"A","points":-1}\n', "scores.txt ligne 3 : les points vont de 0 à"),
            ("UTF-8", b"\xff\n", "scores.txt ligne 1 : UTF-8 incorrect"),
            ("longueur", b"x" * 5000, "scores.txt ligne 1 : ligne trop longue")]:
        attendre("résultats illisibles, " + nom, ["--fichier", "scores.txt"], {"scores.txt": contenu}, [], refus(2, message))
    for arguments, code, message in [
            (["--port", "http"], 2, "--port attend un nombre, pas « http »"),
            (["--port", "70000"], 3, "port 70000 : "), (["--couleur"], 2, "option --couleur inconnue"),
            (["40000"], 2, "« 40000 » n'est pas une option")]:
        attendre("options " + " ".join(arguments), arguments, {}, [], refus(code, message))
    return essais


def essais_du_client():
    """Le client face à un service joué par le banc : la demande qu'il envoie, puis ce qu'il montre."""
    essais = []

    def ajouter(nom, arguments, reponses, code, sortie="", erreur="", demande=None, script=None):
        evenements = [("recoit", 1, morceau) for morceau in reponses] if script is None else script

        def controler(reponse):
            attendu = {} if demande is None else {reseau.NOM + "/1": reseau.trame(en_json(demande))}
            recu = {un: octets for un, octets in reponse.ecrits.items() if un.startswith(reseau.NOM + "/")}
            debut, coupe, _ = erreur.partition("…")
            juste = reponse.message.startswith(debut) if coupe else reponse.message == debut
            if (reponse.code, reponse.texte, recu) == (code, sortie, attendu) and juste:
                return []
            return ["code %d, sortie %r, erreur %r, demande %r" % (reponse.code, reponse.texte, reponse.message, recu)]
        script_ecrit = evenements if isinstance(evenements, bytes) else scenario(evenements)
        essais.append(Essai("client, " + nom, "client", arguments, {reseau.NOM: script_ecrit}, controler))

    depot = {"depot": {"joueur": "Zoé Z", "points": 120}}
    rang = reseau.trame(en_json({"rang": 3, "total": 12}))
    ajouter("dépôt", ["40000", "depot", "Zoé Z", "120"], [rang], 0, "rang 3 sur 12\n", "", depot)
    ajouter("réponse coupée", ["40000", "depot", "Zoé Z", "120"], [rang[:2], rang[2:7], rang[7:]], 0,
            "rang 3 sur 12\n", "", depot)
    scores = {"classement": [{"joueur": "日本", "points": 9000}, {"joueur": "Ada", "points": 7}], "total": 5}
    ajouter("classement", ["40000", "classement", "2"], [reseau.trame(en_json(scores))], 0,
            "Rang  Joueur  Points\n   1  日本        9000\n   2  Ada          7\n2 sur 5\n", "", {"classement": 2})
    ajouter("classement vide", ["40000", "classement"], [reseau.trame(en_json({"classement": [], "total": 0}))], 0,
            "Rang  Joueur  Points\n0 sur 0\n", "", {"classement": 10})
    ajouter("arrêt", ["40000", "arret"], [reseau.trame(b'{"arret":true}')], 0, "le service s'arrête\n", "", {"arret": True})
    ajouter("refus", ["40000", "classement", "99"], [reseau.trame(en_json({"refus": "trop\u001b[2J"}))], 1, "",
            "refusé : trop·[2J\n", {"classement": 99})
    ajouter("réponse trop longue", ["40000", "arret"], [(4097).to_bytes(4, "big")], 3, "", "réponse trop longue\n",
            {"arret": True})
    ajouter("réponse inconnue", ["40000", "arret"], [reseau.trame(b"{}")], 3, "", "réponse inconnue\n", {"arret": True})
    ajouter("réponse incorrecte", ["40000", "arret"], [reseau.trame(b"{")], 3, "", "JSON incorrect, colonne 2…", {"arret": True})
    ajouter("connexion fermée", ["40000", "arret"], [], 3, "", "connexion fermée\n", {"arret": True}, [("finit", 1)])
    ajouter("connexion coupée", ["40000", "arret"], [], 3, "", "connexion coupée\n", {"arret": True}, [("coupe", 1)])
    ajouter("pas de réponse", ["40000", "arret"], [], 3, "", "pas de réponse après 5000 ms\n", {"arret": True})
    ajouter("service absent", ["40000", "arret"], [], 3, "", "port 40000 : connexion refusée\n", None, b"refuse")
    aide = "après le port : depot joueur points, classement [lignes] ou arret\n"
    for arguments, erreur in [
            ([], "donner le port du service, puis une demande\n"), (["http", "arret"], "« http » n'est pas un port\n"),
            (["40000", "depot", "Ada"], aide), (["40000", "effacer"], aide),
            (["40000", "depot", "Ada", "-1"], "les points sont un nombre, pas « -1 »\n"),
            (["40000", "classement", "tout"], "« tout » n'est pas un nombre de lignes\n")]:
        ajouter("demande " + " ".join(arguments), arguments, [], 2, "", erreur)
    ajouter("port interdit", ["70000", "arret"], [], 3, "", "port 70000 : …")
    return essais


def conclure(moteur, essais, reponses):
    fautes = 0
    for essai, reponse in zip(essais, reponses):
        ecarts = essai.controler(reponse)
        fautes += bool(ecarts)
        if ecarts:
            print("%s, %s : %s" % (essai.nom, moteur, " ; ".join(ecarts)[:3000]))
    print("%s : %d essais, %d écart(s)." % (moteur, len(essais), fautes))
    return fautes


def par_le_banc(alea):
    essais = essais_du_serveur(alea) + essais_du_client()
    demandes = [programme_au_banc(nom, {})[0] for nom in PROGRAMMES]
    for un in essais:
        _, sources = programme_au_banc(un.programme, {})
        demandes.append(invite.Demande(["run", un.programme + ".nova", *un.arguments], {**sources, **un.fichiers}))
    reponses = invite.executer(demandes, delai=300)
    for nom, produit in zip(PROGRAMMES, reponses):
        if produit.code:
            raise invite.Panne("%s : traduction refusée\n%s" % (nom, produit.message))
    fautes = conclure("Interpréteur", essais, reponses[len(PROGRAMMES):])
    natif.reunir([produit.ecrits for produit in reponses[:len(PROGRAMMES)]])
    demandes = [(PROGRAMMES.index(un.programme), invite.Demande(un.arguments, un.fichiers)) for un in essais]
    return fautes + conclure("Natif", essais, natif.lancer(natif.compiler("1"), demandes))


# --- Vrais processus ---

class Prise:
    """Un client Python qui attend chaque réponse avant de continuer."""

    def __init__(self, port):
        self.prise = socket.create_connection(("127.0.0.1", port), DELAI)
        self.prise.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)

    def lire(self, combien):
        recu = b""
        while len(recu) < combien:
            morceau = self.prise.recv(combien - len(recu))
            if not morceau:
                raise EOFError("connexion fermée après %r" % recu)
            recu += morceau
        return recu

    def lire_trame(self):
        entete = self.lire(4)
        return entete + self.lire(int.from_bytes(entete, "big"))

    def demander(self, valeur):
        self.prise.sendall(reseau.trame(en_json(valeur)))
        return json.loads(self.lire_trame()[4:].decode("utf-8"))

    def est_fermee(self):
        """Vrai si le service ferme cette connexion sans rien envoyer de plus."""
        try:
            return self.prise.recv(1) == b""
        except ConnectionError:
            return True


@contextlib.contextmanager
def service(commande, options, dossier):
    """Un serveur prêt à répondre, arrêté dans tous les cas."""
    proc = subprocess.Popen(commande + options, cwd=str(dossier), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE)
    minuteur = threading.Timer(120, proc.kill)
    minuteur.start()
    try:
        annonce = re.fullmatch(rb"READY ([0-9]+)\r?\n", proc.stdout.readline())
        if not annonce:
            proc.kill()
            raise invite.Panne("le service n'annonce pas son port : %r" % proc.communicate()[1])
        yield proc, int(annonce.group(1))
    finally:
        minuteur.cancel()
        if proc.poll() is None:
            proc.kill()
        proc.communicate()


def terminer(proc):
    """Code et erreurs du serveur, qui doit s'arrêter de lui-même."""
    try:
        return proc.wait(DELAI), proc.stderr.read()
    except subprocess.TimeoutExpired:
        return None, b"toujours en route"


def jouer(commande, un):
    """Un échange avec de vraies connexions : chaque réponse attendue est lue avant l'événement suivant."""
    ecarts = []
    with tempfile.TemporaryDirectory(prefix="scores à ") as dossier:
        corpus.deposer(un.fichiers, dossier)
        with service(commande, un.options, dossier) as (proc, port):
            temoin = Temoin(arret="--arret" in un.options, scores=[
                (ligne["joueur"], ligne["points"]) for ligne in map(
                    json.loads, un.fichiers.get("scores é.txt", b"").decode("utf-8").splitlines())])
            prises = {}
            for verbe, client, *reste in un.evenements:
                if verbe == "ouvre":
                    prises[client] = Prise(port)
                elif verbe == "recoit":
                    prises[client].prise.sendall(reste[0])
                    reponses, est_ferme = temoin.recevoir(client, reste[0])
                    recu = b"".join(prises[client].lire_trame() for _ in reponses)
                    if not est_conforme(recu, reponses):
                        ecarts.append("client %d : %r au lieu de %s" % (client, recu, reponses))
                    if est_ferme and not prises[client].est_fermee():
                        ecarts.append("client %d : connexion laissée ouverte" % client)
                elif verbe == "finit":
                    prises[client].prise.shutdown(socket.SHUT_WR)
                    if not prises[client].est_fermee():
                        ecarts.append("client %d : réponse en trop" % client)
                elif verbe == "coupe":
                    prises[client].prise.close()
            fin = terminer(proc)
            if fin != (0, b""):
                ecarts.append("fin du service : %s, %r" % fin)
            for prise in prises.values():
                prise.prise.close()
        if un.resultats is not None:
            garde = (Path(dossier) / "scores é.txt").read_bytes() if (Path(dossier) / "scores é.txt").exists() else b""
            if garde != un.resultats:
                ecarts.append("résultats gardés : %r au lieu de %r" % (garde, un.resultats))
    return ecarts


def verifier_simultanes(commande):
    """Un client lent et un client qui ne lit plus n'empêchent pas les autres d'avancer."""
    ecarts = []
    with tempfile.TemporaryDirectory() as dossier, service(commande, ["--arret"], dossier) as (proc, port):
        lent, sourd, actif = Prise(port), Prise(port), Prise(port)
        for rang in range(30):
            actif.demander({"depot": {"joueur": "日本" * 12, "points": 10 ** 9 - rang}})
        trame = reseau.trame(en_json({"depot": {"joueur": "lent", "points": 1}}))
        lent.prise.sendall(trame[:9])
        # Des demandes sans fin, dont aucune réponse n'est lue, jusqu'à ce que le service ferme.
        sourd.prise.settimeout(0.2)
        ferme, demandes = threading.Event(), reseau.trame(b'{"classement":30}') * 200

        def insister():
            fin = time.monotonic() + DELAI
            while time.monotonic() < fin:
                try:
                    sourd.prise.sendall(demandes)
                except socket.timeout:
                    continue
                except OSError:
                    ferme.set()
                    return
        fil = threading.Thread(target=insister, daemon=True)
        fil.start()
        durees = []
        for rang in range(300):
            debut = time.perf_counter()
            reponse = actif.demander({"classement": 1})
            durees.append(time.perf_counter() - debut)
            if reponse["total"] != 30:
                ecarts.append("client actif : %s" % reponse)
                break
        fil.join(DELAI)
        if not ferme.is_set():
            ecarts.append("le client qui ne lit plus garde sa connexion")
        lent.prise.sendall(trame[9:])
        reponse = json.loads(lent.lire_trame()[4:].decode("utf-8"))
        if reponse != {"rang": 31, "total": 31}:
            ecarts.append("client lent : %s" % reponse)
        if actif.demander({"arret": True}) != {"arret": True} or terminer(proc) != (0, b""):
            ecarts.append("le service ne s'arrête pas normalement")
        for prise in (lent, sourd, actif):
            prise.prise.close()
        print("Clients simultanés : 300 demandes à côté d'un client lent et d'un client qui ne lit plus, "
              "la plus longue en %.1f ms." % (max(durees) * 1000))
    return ecarts


def verifier_port_rendu(commande):
    """Un port choisi est rendu à l'arrêt, et refusé pendant qu'un autre l'emploie."""
    ecarts = []
    with tempfile.TemporaryDirectory() as dossier:
        with service(commande, ["--arret"], dossier) as (proc, port):
            double = subprocess.run(commande + ["--port", str(port)], cwd=dossier, capture_output=True, timeout=DELAI, check=False)
            if double.returncode != 3 or not double.stderr.decode("utf-8").startswith("port %d : " % port):
                ecarts.append("port occupé : code %d, %r" % (double.returncode, double.stderr))
            prise = Prise(port)
            prise.demander({"arret": True})
            if terminer(proc) != (0, b""):
                ecarts.append("arrêt refusé")
            prise.prise.close()
        with service(commande, ["--arret", "--port", str(port)], dossier) as (proc, encore):
            prise = Prise(encore)
            if encore != port or prise.demander({"classement": 1}) != {"classement": [], "total": 0}:
                ecarts.append("le port %d n'est pas rendu" % port)
            prise.demander({"arret": True})
            if terminer(proc) != (0, b""):
                ecarts.append("second arrêt refusé")
            prise.prise.close()
    return ecarts


def verifier_client(serveur, client):
    """Le client écrit en NOVA face au serveur écrit en NOVA, seul puis à plusieurs."""
    ecarts = []

    def lancer(port, *arguments):
        proc = subprocess.run(client + [str(port), *arguments], capture_output=True, timeout=DELAI, check=False)
        return proc.returncode, proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8")

    def comparer(nom, attendu, obtenu):
        if attendu != obtenu:
            ecarts.append("%s : %r au lieu de %r" % (nom, obtenu, attendu))
    with tempfile.TemporaryDirectory() as dossier:
        with service(serveur, ["--arret", "--fichier", "scores.txt"], dossier) as (proc, port):
            comparer("premier dépôt", (0, "rang 1 sur 1\n", ""), lancer(port, "depot", "Zoé Z", "120"))
            comparer("égalité", (0, "rang 2 sur 2\n", ""), lancer(port, "depot", "Ada", "120"))
            comparer("dépôt refusé", (1, "", "refusé : un joueur a de 1 à 24 caractères affichables\n"),
                     lancer(port, "depot", "N" * 25, "1"))
            comparer("classement", (0, "Rang  Joueur  Points\n   1  Zoé Z      120\n   2  Ada        120\n2 sur 2\n", ""),
                     lancer(port, "classement"))
            with ThreadPoolExecutor(8) as ensemble:
                reponses = list(ensemble.map(lambda rang: lancer(port, "depot", "Joueur %d" % rang, str(rang)), range(40)))
            totaux = sorted(int(sortie.split()[-1]) for code, sortie, _ in reponses if code == 0)
            comparer("dépôts simultanés", list(range(3, 43)), totaux)
            comparer("arrêt", (0, "le service s'arrête\n", ""), lancer(port, "arret"))
            comparer("fin du service", (0, b""), terminer(proc))
        comparer("service arrêté", (3, "", "port %d : connexion refusée\n" % port), lancer(port, "arret"))
        lignes = (Path(dossier) / "scores.txt").read_text("utf-8").splitlines()
        gardes = sorted((un["points"], un["joueur"]) for un in map(json.loads, lignes))
        comparer("résultats gardés", sorted([(rang, "Joueur %d" % rang) for rang in range(40)] + [(120, "Ada"), (120, "Zoé Z")]),
                 gardes)
        with service(serveur, ["--arret", "--fichier", "scores.txt"], dossier) as (proc, port):
            comparer("après un redémarrage", (0, "Rang  Joueur  Points\n   1  Zoé Z      120\n1 sur 42\n", ""),
                     lancer(port, "classement", "1"))
            lancer(port, "arret")
            comparer("seconde fin", (0, b""), terminer(proc))
    return ecarts


def mesurer_les_echanges(commande, combien=3000):
    """Durée d'une demande et de sa réponse, une à la fois, puis débit avec huit clients."""
    with tempfile.TemporaryDirectory() as dossier, service(commande, ["--arret"], dossier) as (proc, port):
        prise = Prise(port)
        demande = reseau.trame(b'{"classement":1}')
        durees = []
        for _ in range(combien):
            debut = time.perf_counter_ns()
            prise.prise.sendall(demande)
            prise.lire_trame()
            durees.append((time.perf_counter_ns() - debut) / 1000)
        durees = sorted(durees[combien // 10:])
        rangs = [durees[int(len(durees) * part)] for part in (0.95, 0.99)]
        print("Un échange, un client : médiane %.0f µs, p95 %.0f µs, p99 %.0f µs, pire %.0f µs, %d échanges." % (
            statistics.median(durees), *rangs, durees[-1], len(durees)))

        def inonder(_):
            autre = Prise(port)
            for _ in range(combien // 8):
                autre.prise.sendall(demande * 8)
                for _ in range(8):
                    autre.lire_trame()
            autre.prise.close()
        debut = time.perf_counter()
        with ThreadPoolExecutor(8) as ensemble:
            list(ensemble.map(inonder, range(8)))
        duree = time.perf_counter() - debut
        print("Huit clients, huit demandes à la fois : %d échanges en %.2f s, soit %.0f par seconde, 0 perdu." % (
            combien // 8 * 64, duree, combien // 8 * 64 / duree))
        prise.demander({"arret": True})
        terminer(proc)
        prise.prise.close()


def par_un_executable(moteur, alea):
    suffixe = ".exe" if os.name == "nt" else ""
    fautes = 0
    essais = echanges(alea)
    with tempfile.TemporaryDirectory(prefix="service é ") as produits:
        natifs = {}
        for nom in PROGRAMMES:
            produit = Path(produits) / (nom + suffixe)
            subprocess.run([str(moteur), "build", str(SCORES / (nom + ".nova")), str(produit)], check=True, timeout=300)
            natifs[nom] = [str(produit)]
        interpretes = {nom: [str(moteur), "run", str(SCORES / (nom + ".nova"))] for nom in PROGRAMMES}
        for titre, commandes in (("Interpréteur", interpretes), ("Natif", natifs)):
            serveur, client = commandes["serveur"], commandes["client"]
            controles = [("échange " + un.nom, lambda un=un: jouer(serveur, un)) for un in essais] + [
                ("clients simultanés", lambda: verifier_simultanes(serveur)),
                ("port rendu", lambda: verifier_port_rendu(serveur)),
                ("client NOVA", lambda: verifier_client(serveur, client))]
            ecarts = 0
            for nom, controle in controles:
                try:
                    trouves = controle()
                except (OSError, EOFError, ValueError, invite.Panne, subprocess.SubprocessError) as panne:
                    trouves = ["%s : %s" % (type(panne).__name__, panne)]
                ecarts += bool(trouves)
                if trouves:
                    print("%s, %s : %s" % (nom, titre, " ; ".join(trouves)[:3000]))
            print("%s : %d contrôles avec de vraies connexions, %d écart(s)." % (titre, len(controles), ecarts))
            fautes += ecarts
        # Les deux langages l'un face à l'autre : interprété d'un côté, natif de l'autre.
        croises = verifier_client(interpretes["serveur"], natifs["client"])
        if croises:
            print("client natif, serveur interprété : %s" % " ; ".join(croises))
        fautes += bool(croises)
        mesurer_les_echanges(natifs["serveur"])
    return fautes


def main():
    options = argparse.ArgumentParser(description="Éprouve le service de scores écrit en NOVA.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--graine", type=int, default=1, help="échanges au hasard, 1 par défaut")
    choix = options.parse_args()
    alea = random.Random(choix.graine)
    print("Graine %d." % choix.graine)
    try:
        fautes = par_un_executable(choix.moteur.resolve(), alea) if choix.moteur else par_le_banc(alea)
    except (invite.Panne, subprocess.SubprocessError) as panne:
        print(panne, file=sys.stderr)
        return 3
    return 1 if fautes else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
