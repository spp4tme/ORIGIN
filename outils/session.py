"""Conduit une session d'ORIGIN OS comme un utilisateur devant son écran.

QEMU tape au clavier. Ce témoin tient sa propre grille d'après la copie reçue sur le port
série, attend que l'écran montre le texte prévu, puis compare une capture point par point.
Python 3.8+, bibliothèque standard. Utilisé par outils/demarrer.py.
"""
import re
import time

import clavier
import ecran
import image
import temoin_nvc2 as nvc

ACCUEIL = (r"ORIGIN OS \d+\.\d+\.\d+", r"\d+,\d Mio de mémoire libre\. Tapez help pour voir les commandes\.", "")
INVITE = "origin>"
AIDE = (
    "  help      montre cette liste", "  clear     vide l'écran", "  programs  programmes NOVA de l'image",
    r"  run nom   exécute un programme, Ctrl\+C l'interrompt", "  version   versions du système et de NOVA",
    "  memory    mémoire libre et mémoire occupée", "  uptime    temps écoulé depuis le démarrage",
    "  reboot    redémarre la machine", "  shutdown  éteint la machine",
    r"Flèches haut et bas : lignes précédentes\. Ctrl\+C : abandonner la ligne\. Ctrl\+L : vider l'écran\.",
)
VERSION = r"ORIGIN OS \d+\.\d+\.\d+, noyau x86-64", "NOVA, bytecode NVC de version 1 à 2"
INCONNU = r"Programme inconnu : « %s »\. Tapez programs pour voir les programmes\."
MEMOIRE = r"Libre    (\d+),(\d) Mio sur (\d+),(\d) Mio", r"Occupée  (\d+),(\d) Mio"


class Session:
    """Terminal ouvert depuis le dernier démarrage, et texte qu'il doit montrer."""

    def __init__(self, pilote, taille=(1280, 800)):
        self.pilote, self.taille, self.police = pilote, taille, ecran.lire_police()
        self.lignes, self.captures, self.ecarts = [], 0, []

    def demarrer(self, abreger):
        """Suit un démarrage jusqu'à l'invite."""
        self.pilote.attendre(r"\nORIGIN noyau \d+\.\d+\.\d+\nORIGIN memoire \d+ Kio\n")
        if abreger:
            self.pilote.attendre("ORIGIN accueil 85 .*\n")
            self.pilote.presser("spc")
        self.pilote.attendre(r"\nORIGIN accueil %s\n" % ("abrege" if abreger else r"256 Horloge : \d+ tops par seconde"))
        self.debut, self.finies = self.pilote.lu, ecran.Grille(*self.taille)
        self.lignes = [*ACCUEIL, INVITE]
        self.voir()

    def presser(self, *touches, fois=1):
        for _ in range(fois):
            self.pilote.presser(*touches)

    def taper(self, texte):
        for touches in clavier.frappes(texte):
            self.pilote.presser(*touches)

    def dire(self, commande, *reponse):
        """Valide une commande et vérifie la réponse, donnée sous forme de motifs."""
        self.taper(commande + "\n")
        self.repondre(commande, *reponse)

    def eteindre(self):
        self.taper("shutdown")
        self.pilote.conclure("ret")
        self.pilote.attendre(r"Extinction\.\n")

    def repondre(self, ligne, *reponse):
        self.lignes[-1:] = [re.escape((INVITE + " " + ligne).rstrip()), *reponse, INVITE]
        self.voir()

    def lister(self, fichiers):
        """Vérifie la liste des programmes de l'image."""
        largeur = max(map(len, fichiers))
        self.dire("programs", *("  %s%9d octets" % (nom.ljust(largeur), len(fichiers[nom])) for nom in fichiers),
                  r"Pour en exécuter un : run, puis son nom\.")

    def executer(self, nom, fichier):
        """Exécute un programme qui finit. Le témoin NVC-2 donne le résultat attendu."""
        code, position, sortie, etapes = nvc.executer(fichier)
        fin = (r"Terminé\. Étapes : %s\." % grouper(etapes) if code == "ok"
               else r"%s: erreur\[%s\]: .+" % (re.escape(position), code))
        self.dire("run " + nom, *sortie.splitlines(), fin)

    def interrompre(self, nom, fichier):
        """Lance un programme sans fin, puis l'arrête. Le témoin doit afficher la même chose en autant d'étapes."""
        self.taper("run %s\n" % nom)
        time.sleep(0.5)
        self.presser("spc")  # cette touche ne fait rien
        self.presser("ctrl", "c")
        sortie, etapes = self.pilote.attendre(
            r"run %s\n((?:\d+\n)*)\x1b\[90m\^C\nInterrompu\. Étapes : ([\d ]+)\." % nom).groups()
        etapes = int(etapes.replace(" ", ""))
        if sortie and nvc.executer(fichier, etapes)[::2] != ("B301", sortie):
            self.ecarts.append("%s : %d étapes n'affichent pas cela" % (nom, etapes))
        self.repondre("run " + nom, *sortie.splitlines(), r"\^C", r"Interrompu\. Étapes : %s\." % grouper(etapes))

    def grille(self):
        """Écran d'après toute la copie reçue. Les lignes finies n'y sont écrites qu'une fois."""
        trace = self.pilote.trace()
        fin = trace.rfind("\n") + 1
        if fin > self.debut:
            self.finies.ecrire(trace[self.debut:fin])
            self.debut = fin
        grille = self.finies.copie()
        grille.ecrire(trace[self.debut:])
        return grille

    def voir(self, curseur=None):
        """Attend le texte prévu, puis vérifie l'écran. Rend les lignes montrées."""
        grille = self.grille()
        prevues = self.lignes[-grille.rangees:]
        while not self.conforme(grille.texte(), prevues):
            try:
                self.pilote.reste()
            except TimeoutError:
                raise TimeoutError("écran attendu :\n%s\nécran obtenu :\n%s" % (
                    "\n".join(prevues), "\n".join(grille.texte()))) from None
            time.sleep(0.02)
            grille = self.grille()
        grille.curseur = curseur is not False
        self.photographier(grille)
        return grille.texte()

    @staticmethod
    def conforme(lignes, prevues):
        return len(lignes) == len(prevues) and all(map(re.fullmatch, prevues, lignes))

    def photographier(self, grille):
        """L'écran suit la copie de quelques instants : seul un écart qui dure compte."""
        self.captures += 1
        for essai in range(5):
            time.sleep(0.05 + 0.2 * essai)
            ecarts = ecran.comparer(self.pilote.capturer("ecran-%02d.ppm" % self.captures), grille, self.police)
            if not ecarts:
                return
        self.ecarts += ["capture %d, %s" % (self.captures, ecart) for ecart in ecarts]


def grouper(nombre):
    """Nombre dont les chiffres sont groupés par trois."""
    return format(nombre, ",").replace(",", " ")


def verifier_programmes(pilote):
    """La liste des programmes, puis leur exécution, comparée à celle du témoin NVC-2."""
    session, fichiers = Session(pilote), image.programmes()
    session.demarrer(abreger=True)
    session.lister(fichiers)
    for nom, fichier in fichiers.items():
        (session.interrompre if nom in image.SANS_FIN else session.executer)(nom, fichier)
    for nom in ("absent", "tours.nvc", "lisez-moi", "vieux"):
        session.dire("run " + nom, INCONNU % re.escape(nom))
    session.dire("run", r"run attend le nom d'un programme\. Tapez programs pour voir les programmes\.")
    session.dire("run tours tours", r"« tours » est de trop\. Tapez help pour voir les commandes\.")
    session.dire("Run Tours", "42", r"Terminé\. Étapes : 6\.")
    session.eteindre()
    return session.ecarts


def verifier_ouverture(pilote, fichiers):
    """L'image du lanceur : ses programmes, un redémarrage, puis l'extinction."""
    session = Session(pilote)
    session.demarrer(abreger=False)
    session.lister(fichiers)
    for nom, fichier in fichiers.items():
        session.executer(nom, fichier)
    session.taper("reboot\n")
    pilote.attendre(r"Redémarrage\.\n")
    session.demarrer(abreger=True)
    session.eteindre()
    return session.ecarts


def verifier_commandes(pilote):
    """Chaque commande, la modification d'une ligne, un redémarrage, puis l'extinction."""
    session = Session(pilote)
    session.demarrer(abreger=False)
    session.dire("help", *AIDE)
    session.dire("version", *VERSION)
    session.dire("memory", *MEMOIRE)
    libre, occupee = (re.fullmatch(motif, ligne).groups() for motif, ligne in zip(MEMOIRE, session.voir()[-3:-1]))
    dixiemes = [int(a + b) for a, b in (libre[:2], libre[2:], occupee)]
    if abs(dixiemes[1] - dixiemes[0] - dixiemes[2]) > 1 or not 2400 < dixiemes[1] <= 2560:
        session.ecarts.append("mémoire incohérente : %s" % dixiemes)
    session.dire("uptime", r"Démarré depuis \d+ s")
    session.dire("  UPTIME ", r"Démarré depuis \d+ s")
    session.dire("bonjour", r"Commande inconnue : « bonjour »\. Tapez help pour voir les commandes\.")
    session.dire("clear tout", r"« tout » est de trop\. Tapez help pour voir les commandes\.")
    session.dire("programs", r"Aucun programme dans cette image\.")
    session.dire("run tours", INCONNU % "tours")
    session.dire("")

    # Une ligne corrigée au milieu, une autre retrouvée puis abandonnée.
    session.taper("vrsiion")
    session.presser("left", fois=2)
    session.presser("backspace")
    session.presser("home")
    session.presser("right")
    session.taper("e")
    session.lignes[-1] = "origin> version"
    session.voir()
    session.presser("ret")
    session.repondre("version", *VERSION)
    session.presser("up", fois=5)
    session.lignes[-1] = "origin> bonjour"
    session.voir()
    session.presser("home")
    session.presser("ctrl", "c")
    session.repondre("bonjour^C")

    session.taper("Où ça ? À l'œuvre, naïf".replace("ç", "c").replace("À", "a").replace("œ", "o"))
    session.presser("ctrl", "l")
    session.lignes = [r"origin> Où ca \? a l'ouvre, naïf"]
    session.voir()
    session.presser("esc")
    session.dire("help", *AIDE)
    session.taper("clear\n")
    session.lignes = [INVITE]
    session.voir()

    session.taper("reboot\n")
    pilote.attendre(r"Redémarrage\.\n")
    session.demarrer(abreger=True)
    session.eteindre()
    return session.ecarts
