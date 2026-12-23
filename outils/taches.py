"""Témoin des tâches d'ORIGIN OS : plusieurs programmes NOVA à la fois.

Une tâche écrit quand elle veut, entre les lignes de l'utilisateur. Ce témoin range ces lignes
par numéro de tâche, puis les compare à ce que le témoin NVC-5 affiche en autant d'étapes :
l'ordre entre deux tâches est libre, celui de chacune ne l'est pas. Python 3.8+, bibliothèque
standard. Utilisé par outils/demarrer.py.

  py -3 outils/taches.py    éprouve le témoin avec un noyau de papier, juste puis fautif
"""
import re
import sys

import ecran
import image
import separation
import session as terminal
from session import AUCUNE_TACHE, CONSEIL, DE_TROP, INCONNU, SANS_NOM, VERSION, grouper, temoigner

CAPACITE = 8  # tâches à la fois
TOUR, TRANCHE = 10_000, 1000  # étapes d'un tour, dans runner/src/lib.rs puis dans le noyau de papier
PERTE = 0.1  # part des tours qu'une tâche peut perdre : l'horloge en coupe un quand l'hôte suspend la machine
KIO = 40  # mémoire d'une tâche, pour un programme de 4 Kio au plus
CADENCE = 25  # lignes par seconde et par tâche, au plus
PATIENCE = 1  # secondes au plus entre Entrée et l'invite suivante
DEPUIS = r"Démarré depuis (?:(\d+) min )?(\d+) s"
HORIZON = 200_000  # étapes après lesquelles le témoin ne suit plus un programme sans fin

VOIR = r" Tapez jobs pour voir les tâches\."
POUR_ARRETER = r"Pour en arrêter une : stop, puis son numéro\."
COMPLET = r"Déjà %d tâches en cours\. " % CAPACITE + POUR_ARRETER
SANS_MEMOIRE = r"Pas assez de mémoire pour une tâche de plus\."
SANS_PLACE = r"Pas assez de mémoire pour ce programme\."
DEJA_FINIE = r"La tâche %d a déjà fini\." + VOIR
REFUS = {
    "stop": r"stop attend le numéro d'une tâche\." + VOIR,
    "stop deux": r"« deux » n'est pas un numéro de tâche\." + VOIR,
    "stop -1": r"« -1 » : les numéros de tâche commencent à 1\." + VOIR,
    "stop 0": r"« 0 » : les numéros de tâche commencent à 1\." + VOIR,
    "stop 99": r"Aucune tâche n'a reçu le numéro 99\." + VOIR,
    "stop 4294967296": r"« 4294967296 » est trop grand pour un numéro de tâche\." + VOIR,
    "stop 2 3": DE_TROP % "3",
    "jobs tout": DE_TROP % "tout",
    "start": SANS_NOM % "start",
    "start absent": INCONNU % "absent",
    "start somme tours": DE_TROP % "tours",
}
# La ligne en cours s'efface, des tâches écrivent, puis l'invite revient avec le texte et le curseur.
REPRISE = re.compile(r"\x1b\[1G\x1b\[K(?:\x1b\[90m\[\d+ [^\]]+\]\x1b\[0m .*\n)+"
                     r"\x1b\[96morigin> \x1b\[0m\x1b\[9G[^\x1b\n]*\x1b\[K\x1b\[\d+G")


class Session(terminal.Session):
    """Session qui lance des tâches et tient leur compte depuis le dernier démarrage."""

    def __init__(self, pilote, fichiers):
        super().__init__(pilote)
        self.fichiers = fichiers

    def demarrer(self, abreger):
        self.noms, self.actives, self.lancements = {}, set(), {}
        super().demarrer(abreger)

    def lancer(self, nom):
        """Lance une tâche. Elle doit recevoir le numéro suivant, qui n'a jamais servi."""
        numero = len(self.noms) + 1
        self.noms[numero] = nom
        self.actives.add(numero)
        self.lancements[numero] = self.pilote.heure()
        self.dire("start " + nom, r"\[%d %s\] Lancé\." % (numero, nom))
        return numero

    def attendre_fin(self, numero):
        """Attend la dernière ligne d'une tâche qui finit d'elle-même ou par une erreur."""
        self.pilote.lu = self.ouverture
        self.pilote.attendre(r"\[%d %s\]\x1b\[0m (\x1b\[90mTerminé|\x1b\[91m).*\n" % (numero, self.noms[numero]))
        self.actives.remove(numero)

    def arreter(self, numero):
        self.dire("stop %d" % numero, r"\[%d %s\] Interrompu\. Étapes : [\d ]+\." % (numero, self.noms[numero]))
        self.actives.remove(numero)
        duree, lignes = self.pilote.heure() - self.lancements[numero], len(self.ranger()[numero])
        if lignes > 3 + CADENCE * 1.2 * duree:
            self.ecarts.append("tâche %d trop bavarde : %d lignes en %.1f s" % (numero, lignes, duree))

    def relever(self):
        """Étapes de chaque tâche, d'après jobs."""
        largeur = max(len(self.noms[numero]) for numero in self.actives)
        motifs = [r"%3d  %s  (?:en cours|attend l'écran), étapes : ([\d ]+)" % (numero, self.noms[numero].ljust(largeur))
                  for numero in sorted(self.actives)]
        lignes = self.dire("jobs", *motifs, POUR_ARRETER)
        etapes = (re.fullmatch(motif, ligne).group(1).replace(" ", "") for motif, ligne in zip(motifs, lignes))
        return dict(zip(sorted(self.actives), map(int, etapes)))

    def progresser(self, action, minimum=TRANCHE):
        """Les tâches qui calculent sans rien afficher avancent pendant une action, toutes d'autant ou presque."""
        avant = self.relever()
        action()
        apres = self.relever()
        gains = {numero: apres[numero] - etapes for numero, etapes in avant.items() if self.noms[numero] == "sans-fin"}
        moins, plus = min(gains.values()), max(gains.values())
        if moins < minimum or plus - moins > max(TOUR, PERTE * plus):
            self.ecarts.append("étapes gagnées par chaque tâche : %s, au moins %d attendues" % (gains, minimum))
        return moins

    def peser(self, attendue=None):
        """Vérifie la mémoire prise par les tâches, et rend celle qui reste."""
        libre, *_, taches = self.relever_memoire()
        if taches != KIO * len(self.actives) or attendue not in (None, libre):
            self.ecarts.append("mémoire : %d Kio pour %d tâches, %d dixièmes de Mio libres" % (
                taches, len(self.actives), libre))
        return libre

    def chronometrer(self):
        """Secondes entre Entrée et l'invite suivante."""
        self.taper("uptime")
        self.pilote.lu = len(self.pilote.trace())
        debut = self.pilote.heure()
        self.presser("ret")
        self.pilote.attendre(r"Démarré depuis .+ s\n\x1b\[96morigin> ")
        duree = self.pilote.heure() - debut
        self.repondre("uptime", r"Démarré depuis .+ s")
        if duree > PATIENCE:
            self.ecarts.append("invite revenue en %.1f s" % duree)
        return duree

    def dater(self):
        """Avance de l'horloge du noyau sur celle de l'hôte, en secondes. Elle ne doit pas changer."""
        minutes, secondes = re.fullmatch(DEPUIS, self.dire("uptime", DEPUIS)[0]).groups("0")
        return 60 * int(minutes) + int(secondes) - self.pilote.heure()

    def ranger(self):
        """Lignes de chaque tâche depuis le démarrage, dans l'ordre. Une ligne signée par une inconnue est un écart."""
        lignes = {numero: [] for numero in self.noms}
        trace = self.pilote.trace()[self.ouverture:]
        for numero, nom, texte in re.findall(r"\x1b\[90m\[(\d+) ([^\]]+)\]\x1b\[0m (.*)\n", trace):
            texte = re.sub(r"\x1b\[\d+m", "", texte)
            if self.noms.get(int(numero)) == nom:
                lignes[int(numero)].append(texte)
            else:
                self.ecarts.append("aucune tâche ne signe ainsi : [%s %s] %s" % (numero, nom, texte))
        return lignes

    def conclure(self):
        """Compare tout ce que les tâches ont écrit depuis le démarrage, puis chaque retour de l'invite."""
        for numero, lignes in self.ranger().items():
            fichier, montrees = self.fichiers[self.noms[numero]], len(lignes) - 1
            arret = re.fullmatch(r"Interrompu\. Étapes : ([\d ]+)\.", lignes[-1])
            if numero in self.actives:  # la machine a redémarré avant sa fin
                suite = map(re.escape, temoigner(fichier, HORIZON)[2][:montrees])
            elif arret:
                etapes = int(arret.group(1).replace(" ", ""))
                muette = montrees == 1 and self.noms[numero] == "sans-fin"  # elle n'affiche jamais rien
                suite = map(re.escape, (*(() if muette else temoigner(fichier, etapes)[2]), lignes[-1]))
            else:
                suite = self.prevoir(fichier)
            prevues = [r"Lancé\.", *suite]
            if not self.conforme(lignes, prevues):
                self.ecarts.append("tâche %d, %s\n%s" % (numero, self.noms[numero], self.expliquer(lignes, prevues)))
        return self.reprendre()

    def reprendre(self):
        """Une tâche qui écrit ne change ni la ligne en cours, ni le curseur. Rend le nombre de fois où il était au milieu."""
        trace, lu, milieu = self.pilote.trace(), self.ouverture, 0
        grille = ecran.Grille(*self.taille)
        for trouve in REPRISE.finditer(trace, self.ouverture):
            grille.ecrire(trace[lu:trouve.start()])
            avant = grille.lire(grille.rangee), grille.colonne
            grille.ecrire(trouve.group())
            apres = grille.lire(grille.rangee), grille.colonne
            if avant != apres:
                self.ecarts.append("ligne en cours : %r puis %r" % (avant, apres))
            milieu += avant[1] < len(avant[0])
            lu = trouve.end()
        effacees = trace.count("\x1b[1G\x1b[K", self.ouverture)
        reprises = len(REPRISE.findall(trace, self.ouverture))
        if effacees != reprises:
            self.ecarts.append("ligne en cours effacée %d fois, revenue %d fois" % (effacees, reprises))
        return milieu


def verifier_taches(pilote, Session=Session):
    """La démonstration : des calculs, une erreur et un bavard en présence de deux boucles sans fin."""
    fichiers = image.taches()
    session = Session(pilote, fichiers)
    session.demarrer(abreger=True)
    libre = session.peser()
    session.dire("jobs", AUCUNE_TACHE)

    # Deux boucles sans fin avancent ensemble, sans aucune frappe.
    premiere, seconde = session.lancer("sans-fin"), session.lancer("sans-fin")
    debut = pilote.heure()
    gain = session.progresser(lambda: pilote.patienter(0.5))
    pilote.mesures.append("%.1f million(s) d'étapes par seconde pour chacune des deux boucles" % (
        gain / (pilote.heure() - debut) / 1e6))

    # À côté d'elles, deux calculs finissent, un programme échoue, et un long calcul occupe le premier plan.
    session.attendre_fin(session.lancer("somme"))
    session.attendre_fin(session.lancer("jumeaux"))  # interrompu dans ses fonctions, il doit y revenir
    session.attendre_fin(session.lancer("textes"))  # accents, ligne vide, signes qui imitent un ordre
    session.executer("tours", fichiers["tours"])
    session.attendre_fin(session.lancer("division"))
    session.attendre_fin(session.lancer("abime"))
    longueur = temoigner(fichiers["patience"])[3]
    session.progresser(lambda: session.executer("patience", fichiers["patience"]), (1 - PERTE) * longueur)

    # Une ligne corrigée au milieu, pendant qu'une tâche écrit.
    bavard = session.lancer("bavard")
    session.taper("vrsion")
    session.presser("left", fois=5)
    session.taper("e")
    session.lignes[-1], session.colonne = "origin> version", len("origin> ve")
    session.voir()
    pilote.patienter(0.5)
    session.voir()
    session.colonne = None
    session.presser("ret")
    session.repondre("version", *VERSION)
    pilote.mesures.append("invite revenue en %d ms, avec trois tâches dont un bavard" % (1000 * session.chronometrer()))

    # Les autres gestes du terminal, toujours en sa présence.
    session.taper("où est-il")
    session.presser("ctrl", "c")
    session.repondre("où est-il^C")
    session.presser("up")
    session.lignes[-1] = "origin> uptime"
    session.voir()
    session.presser("esc")
    session.taper("vers")
    session.presser("ctrl", "l")
    session.remplacer("origin> vers")
    session.taper("ion\n")
    session.repondre("version", *VERSION)
    session.lister(fichiers)
    session.arreter(bavard)

    # Ctrl+C n'interrompt que le premier plan, et une demande refusée ne change rien.
    session.progresser(lambda: session.interrompre("sans-fin", fichiers["sans-fin"]))
    session.progresser(lambda: [session.dire(*refus) for refus in REFUS.items()])

    # Une place libérée sert à nouveau. Le numéro, jamais.
    session.arreter(premiere)
    session.dire("stop %d" % premiere, DEJA_FINIE % premiere)
    while len(session.actives) < CAPACITE:
        session.lancer("bavard" if len(session.actives) % 2 else "sans-fin")
    session.dire("start tours", COMPLET)
    session.peser()
    session.progresser(lambda: session.dire("stop %d" % premiere, DEJA_FINIE % premiere))
    for numero in sorted(session.actives):
        session.arreter(numero)
    session.dire("jobs", AUCUNE_TACHE)
    session.peser(libre)

    # Un redémarrage oublie les tâches en cours.
    session.lancer("bavard")
    session.taper("reboot\n")
    pilote.attendre(r"Redémarrage\.\n")
    if session.conclure() < 5:
        session.ecarts.append("aucune tâche n'a écrit pendant une correction")
    session.demarrer(abreger=True)
    session.dire("jobs", AUCUNE_TACHE)
    session.peser(libre)
    session.attendre_fin(session.lancer("somme"))
    session.lancer("sans-fin")  # l'extinction n'attend pas les tâches
    session.eteindre()
    session.conclure()
    return session.ecarts


def verifier_demonstration(pilote, fichiers, commandes):
    """La démonstration, tapée comme elle est écrite pour l'utilisateur."""
    session, etapes = Session(pilote, fichiers), {}
    session.demarrer(abreger=True)
    for commande in commandes:
        verbe, _, reste = commande.partition(" ")
        if verbe == "programs":
            session.lister(fichiers)
        elif verbe == "start":
            numero = session.lancer(reste)
            if reste not in image.SANS_FIN:
                session.attendre_fin(numero)
        elif verbe == "run":
            session.executer(reste, fichiers[reste])
        elif verbe == "stop":
            session.arreter(int(reste))
        elif verbe == "memory":
            session.peser()
        elif verbe == "jobs":
            avant, etapes = etapes, session.relever()
            session.ecarts += ["tâche %d immobile" % n for n, fait in etapes.items() if fait <= avant.get(n, 0)]
        elif verbe == "shutdown":
            session.eteindre()
        else:
            raise ValueError("commande inconnue dans la démonstration : %s" % commande)
    session.conclure()
    return session.ecarts


def verifier_etroit(pilote, Session=Session):
    """De la mémoire pour deux programmes, pas pour trois. Aucune page ne se perd."""
    fichiers = image.taches()
    session = Session(pilote, fichiers)
    session.demarrer(abreger=True)
    libre = session.peser()
    premiere, seconde = session.lancer("sans-fin"), session.lancer("sans-fin")
    session.progresser(lambda: session.dire("start somme", SANS_MEMOIRE))
    session.dire("run tours", SANS_PLACE)
    session.arreter(premiere)
    session.executer("tours", fichiers["tours"])
    for nom in ("somme", "division", "tours", "tours"):
        session.attendre_fin(session.lancer(nom))
    session.peser()
    session.arreter(seconde)
    session.peser(libre)
    session.eteindre()
    session.conclure()
    return session.ecarts


class Voisines(Session):
    """Session où la sonde exécute aussi des tentatives, dont `separation` donne le résultat."""

    def prevoir(self, fichier):
        lignes = separation.TENTATIVES.get(fichier.decode("latin-1"))
        if lignes is None:
            return super().prevoir(fichier)
        return [*lignes[:-1], r"Terminé\. Étapes : 0\." if lignes[-1] == separation.FINI else lignes[-1]]


def verifier_voisines(pilote):
    """Des programmes hostiles à côté de programmes ordinaires. Chacun reste chez lui, le terminal répond.

    Cette session réunit les fondations du système : temps, mémoire, tâches, fautes et séparation.
    """
    fichiers = image.voisines()
    session = Voisines(pilote, fichiers)
    session.demarrer(abreger=True)
    depart, avance = pilote.heure(), session.dater()
    libre, repos = session.peser(), separation.figer(pilote)
    if repos[0] != "0" or repos[2]:
        session.ecarts.append("le noyau seul ouvre des pages aux programmes")
    session.lancer("sans-fin")
    seconde = session.lancer("sans-fin")
    session.ecarts += separation.surprendre(pilote)
    session.arreter(seconde)

    # Un secret et un calcul doivent traverser les fautes des autres.
    garde, calcul = session.lancer("garde"), session.lancer("patience")
    for nom in ("lit-zero", "ecrit-noyau", "division", "fouille", "pile-epuisee"):
        session.attendre_fin(session.lancer(nom))
    session.executer("arrete-horloge", fichiers["arrete-horloge"])
    session.attendre_fin(calcul)

    # Celui qui ne rend jamais la main la perd quand même.
    boucle = session.lancer("boucle")
    controles = session.relever()[garde]
    session.progresser(lambda: pilote.patienter(0.2))
    pilote.mesures.append("invite revenue en %d ms, à côté d'une boucle hostile" % (1000 * session.chronometrer()))
    if session.relever()[garde] <= controles:
        session.ecarts.append("le secret n'est plus contrôlé")
    session.arreter(boucle)
    session.peser()
    for numero in sorted(session.actives):
        session.arreter(numero)
    session.dire("jobs", AUCUNE_TACHE)
    session.peser(libre)
    if separation.figer(pilote) != repos:
        session.ecarts.append("le noyau n'a pas repris sa propre mémoire")
    session.executer("somme", fichiers["somme"])
    derive = session.dater() - avance
    pilote.mesures.append("horloge : %.1f s d'écart avec l'hôte en %.0f s" % (derive, pilote.heure() - depart))
    if abs(derive) > 2:
        session.ecarts.append("l'horloge du noyau s'écarte de %.1f s" % derive)
    session.eteindre()
    session.conclure()
    return session.ecarts


def clair(motif):
    """Texte que décrit un motif sans partie variable."""
    return re.sub(r"\\(.)", r"\1", motif)


class Tache:
    """Programme du témoin NVC-5, qui avance par tranches."""

    def __init__(self, nom, fichier):
        self.nom, self.etapes, self.montrees, self.attend = nom, 0, 0, False
        self.code, self.position, self.lignes, self.fin, self.instants = temoigner(fichier, HORIZON)

    def avancer(self):
        """Une tranche, ou moins si une ligne s'affiche. Rend cette ligne, la fin, ou None."""
        borne = self.etapes + TRANCHE
        if self.montrees < len(self.lignes) and self.instants[self.montrees] <= borne:
            self.etapes, self.attend = self.instants[self.montrees], True
            self.montrees += 1
            return self.lignes[self.montrees - 1]
        if self.code != "B301" and self.fin <= borne:
            self.etapes, self.attend = self.fin, None  # elle n'attend plus rien
            return ("\x1b[90mTerminé. Étapes : %s.\x1b[0m" % grouper(self.fin) if self.code == "ok"
                    else "\x1b[91m%s: erreur[%s]: un défaut\x1b[0m" % (self.position, self.code))
        self.etapes = borne
        return None


class Papier(terminal.Papier):
    """Noyau de papier : un terminal, une horloge, des tâches, et au besoin un défaut."""

    DELAI = 30_000  # millisecondes simulées
    MEMOIRE = "Libre    202,0 Mio sur 255,1 Mio\nOccupée  53,1 Mio\nTâches   %d Kio\n"

    def __init__(self, defaut=None, places=CAPACITE + 1, passe=""):
        self.fichiers, self.defaut, self.places = image.taches(), defaut, places
        self.texte, self.figee, self.mesures, self.lu, self.temps, self.taches = passe, "", [], 0, 0, {}
        self.demarrer()

    def demarrer(self):
        if self.defaut != "une tâche survit au redémarrage":
            self.taches = {}
        self.dernier, self.perdus, self.devant, self.ligne = 0, 0, None, None  # ligne : pas encore de terminal
        self.precedente = ""
        self.muet = self.defaut == "la trace d'une autre fois"
        self.texte += "" if self.muet else self.OUVERTURE

    # L'horloge

    def heure(self):
        return self.temps / 1000

    def reste(self):
        if self.temps > self.DELAI or not (self.taches or self.devant):
            raise TimeoutError("plus rien ne viendra")

    def patienter(self, secondes):
        for _ in range(round(1000 * secondes)):
            self.temps += 1
            if self.temps % (1000 // CADENCE) == 0:
                for tache in self.taches.values():
                    tache.attend = False
            if self.devant:
                self.devant.avancer()
            if not (self.devant and self.defaut == "run arrête les tâches"):
                self.tourner()

    def tourner(self):
        """Un tour de chaque tâche. La ligne en cours leur laisse la place, puis revient."""
        lignes = "".join(self.signer(numero, texte) for numero in list(self.taches) for texte in self.avancer(numero))
        if lignes and self.ligne is not None and not self.devant:
            lignes = "\x1b[1G\x1b[K" + lignes + self.PROMPT + self.montrer(reprise=True)
        self.texte += lignes

    def avancer(self, numero):
        tache = self.taches.get(numero)
        if not tache or tache.attend or self.defaut == "une boucle délaissée" and numero == 2 and self.temps % 3:
            return []
        texte = tache.avancer()
        if tache.attend is None:
            del self.taches[numero]
            if self.defaut == "une erreur contagieuse" and tache.code != "ok":
                self.taches.pop(2, None)
            if self.defaut == "un compte d'étapes faux":
                texte = texte.replace("130 010", "130 011")
            if self.defaut == "une fin annoncée deux fois":
                return [texte, texte]
        elif texte and tache.nom == "bavard" and tache.montrees == 4:
            if self.defaut == "une valeur perdue":
                return []
            if self.defaut == "une valeur répétée":
                return [texte, texte]
        if self.defaut == "un bavard sans frein":
            tache.attend = False
        if self.defaut == "une valeur fausse" and texte == "50005000":
            return ["50005001"]
        return [] if texte is None else [texte]

    # Le terminal

    def signer(self, numero, texte):
        nom = self.taches[numero].nom if numero in self.taches else self.fini(numero)
        if self.defaut == "une valeur signée par une autre" and texte == "50005000":
            numero, nom = 1, "sans-fin"
        return "\x1b[90m[%d %s]\x1b[0m %s\n" % (numero, nom, texte)

    def fini(self, numero):
        return self.noms[numero]

    def montrer(self, reprise=False):
        """La ligne en cours et son curseur."""
        ligne, place = self.ligne, self.place
        if reprise and self.defaut == "un curseur déplacé":
            place = len(ligne)
        if reprise and self.defaut == "une ligne perdue":
            ligne = ""
        return "\x1b[9G%s\x1b[K\x1b[%dG" % (ligne, 9 + place)

    def presser(self, *touches):
        self.patienter(0.002)
        if self.muet:
            return
        if self.ligne is None:
            self.ligne, self.place, self.noms = "", 0, {}
            self.texte += self.SALUT + self.PROMPT
        elif self.devant:
            if touches == ("ctrl", "c"):
                self.texte += "\x1b[90m^C\x1b[0m\n\x1b[90mInterrompu. Étapes : %s.\x1b[0m\n%s" % (
                    grouper(self.devant.etapes), self.PROMPT)
                self.devant = None
                if self.defaut == "Ctrl+C arrête aussi une tâche":
                    self.taches.pop(2, None)
        elif touches == ("ctrl", "c"):
            self.texte += "\x1b[%dG\x1b[90m^C\x1b[0m\n%s" % (9 + len(self.ligne), self.PROMPT)
            self.ligne, self.place = "", 0
        elif touches == ("ctrl", "l"):
            self.texte += "\x1b[2J\x1b[H" + self.PROMPT + self.montrer()
        elif touches in (("up",), ("esc",)):
            self.ligne = self.precedente if touches == ("up",) else ""
            self.place = len(self.ligne)
            self.texte += self.montrer()
        elif touches == ("ret",):
            commande, self.ligne, self.place = self.ligne, "", 0
            self.precedente = commande
            self.texte += "\n"
            self.repondre(*commande.split(" "))
            if self.ligne is not None and not self.devant:
                self.texte += self.PROMPT
        elif touches == ("left",):
            self.place -= 1
            self.texte += self.montrer()
        else:
            signe = self.SIGNES[touches]
            self.ligne = self.ligne[:self.place] + signe + self.ligne[self.place:]
            self.place += 1
            self.texte += signe if self.place == len(self.ligne) else self.montrer()

    def capturer(self, nom):
        self.figee = self.texte
        return b""

    def repondre(self, commande, *mots):
        """Écrit la réponse à une ligne validée."""
        entiere = " ".join((commande, *mots))
        if entiere in REFUS:
            self.texte += clair(REFUS[entiere]) + "\n"
        elif commande == "uptime":
            self.temps += 1500 * (self.defaut == "une invite lente")
            self.texte += "Démarré depuis %d s\n" % self.heure()
        elif commande == "version":
            self.texte += "ORIGIN OS 0.1.0, noyau x86-64\nNOVA, bytecode NVC de version 1 à 5\n"
        elif commande == "programs":
            largeur = max(map(len, self.fichiers))
            self.texte += "".join("  %s\x1b[%dG%9d octets\n" % (nom, 3 + largeur, len(fichier))
                                  for nom, fichier in self.fichiers.items()) + clair(CONSEIL) + "\n"
        elif commande == "memory":
            self.texte += self.MEMOIRE % (KIO * (len(self.taches) + self.perdus))
        elif commande in ("reboot", "shutdown"):
            self.texte += "Redémarrage.\n" if commande == "reboot" else "Extinction.\n"
            self.ligne = None
            if commande == "reboot":
                self.demarrer()
        else:
            getattr(self, "commande_" + commande)(*mots)

    def commande_jobs(self):
        if not self.taches:
            self.texte += clair(AUCUNE_TACHE) + "\n"
            return
        largeur = max(len(tache.nom) for tache in self.taches.values())
        for numero, tache in self.taches.items():
            etapes = 5000 if self.defaut == "un compteur figé" and numero == 2 else tache.etapes
            self.texte += "%3d  \x1b[96m%s\x1b[0m\x1b[%dG%s, étapes : %s\n" % (
                numero, tache.nom, 8 + largeur, "attend l'écran" if tache.attend else "en cours", grouper(etapes))
        self.texte += "\x1b[90m%s\x1b[0m\n" % clair(POUR_ARRETER)

    def commande_start(self, nom):
        if len(self.taches) == CAPACITE and self.defaut != "une tâche de trop":
            self.texte += clair(COMPLET) + "\n"
            return
        if len(self.taches) >= self.places and self.defaut != "une tâche sans mémoire":
            self.texte += clair(SANS_MEMOIRE) + "\n"
            self.dernier += self.defaut == "un refus use un numéro"
            return
        self.dernier += 1
        numero = self.dernier
        if self.defaut == "un numéro repris":
            numero = next(n for n in range(1, numero + 1) if n not in self.taches)
        self.taches[numero], self.noms[numero] = Tache(nom, self.fichiers[nom]), nom
        self.texte += self.signer(numero, "\x1b[90mLancé.\x1b[0m")
        if self.defaut == "un succès annoncé d'avance" and nom == "somme":
            self.texte += self.signer(numero, "\x1b[90mTerminé. Étapes : 130 010.\x1b[0m")
            del self.taches[numero]

    def commande_stop(self, mot):
        tache = self.taches.pop(int(mot), None)
        if not tache:
            self.texte += clair(DEJA_FINIE % int(mot)) + "\n"
            if self.defaut == "un arrêt de trop":
                self.taches.pop(2, None)
            return
        self.perdus += self.defaut == "de la mémoire perdue"
        self.texte += self.signer(int(mot), "\x1b[90mInterrompu. Étapes : %s.\x1b[0m" % grouper(tache.etapes))

    def commande_run(self, nom):
        if len(self.taches) >= self.places:
            self.texte += clair(SANS_PLACE) + "\n"
            return
        self.devant = Tache(nom, self.fichiers[nom])
        if nom == "sans-fin":
            return
        code, _, lignes, etapes, _ = temoigner(self.fichiers[nom])
        self.patienter(etapes // TRANCHE / 1000)
        self.devant = None
        self.texte += "".join(ligne + "\n" for ligne in lignes) + "\x1b[90mTerminé. Étapes : %s.\x1b[0m\n" % grouper(etapes)


DEFAUTS = (
    "la trace d'une autre fois", "un succès annoncé d'avance", "un compteur figé", "une boucle délaissée",
    "run arrête les tâches", "une valeur fausse", "une valeur perdue", "une valeur répétée",
    "une valeur signée par une autre", "un compte d'étapes faux", "une fin annoncée deux fois", "une erreur contagieuse",
    "Ctrl+C arrête aussi une tâche", "un arrêt de trop", "un numéro repris", "une tâche de trop", "de la mémoire perdue",
    "un curseur déplacé", "une ligne perdue", "une invite lente", "un bavard sans frein",
    "une tâche survit au redémarrage",
)
DEFAUTS_ETROITS = "une tâche sans mémoire", "un refus use un numéro", "de la mémoire perdue"


class SansEcran(Session):
    """Le noyau de papier n'a pas d'écran, seulement la copie."""

    def comparer(self, capture, grille):
        return []


def eprouver():
    """Le témoin accepte un noyau de papier juste et refuse chacun de ses défauts. Renvoie les écarts."""
    ecarts, passe = [], ""

    def exiger(scenario, papier, juste):
        try:
            releves = scenario(papier, SansEcran)
        except TimeoutError as erreur:
            releves = [str(erreur)]
        if bool(releves) == juste:
            ecarts.append("%s : %s" % (papier.defaut or scenario.__name__,
                                       "refusé à tort\n" + releves[0] if juste else "accepté à tort"))
        return papier.texte

    passe = exiger(verifier_taches, Papier(), True)
    exiger(verifier_etroit, Papier(places=2), True)
    for defaut in DEFAUTS:
        exiger(verifier_taches, Papier(defaut, passe=passe if defaut == DEFAUTS[0] else ""), False)
    for defaut in DEFAUTS_ETROITS:
        exiger(verifier_etroit, Papier(defaut, places=2), False)
    return ecarts, 2 + len(DEFAUTS) + len(DEFAUTS_ETROITS)


def main():
    ecarts, essais = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Témoin des tâches : %d noyaux de papier, %d écart(s)." % (essais, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
