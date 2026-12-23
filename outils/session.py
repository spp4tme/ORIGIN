"""Conduit une session d'ORIGIN OS comme un utilisateur devant son écran.

QEMU tape au clavier. Ce témoin tient sa propre grille d'après la copie reçue sur le port
série, attend que le terminal ait écrit le texte prévu, puis compare une capture point par
point. Python 3.8+, bibliothèque standard. Utilisé par outils/demarrer.py.

  py -3 outils/session.py    éprouve le témoin avec un terminal de papier, juste puis fautif
"""
import functools
import re
import sys

import clavier
import ecran
import image
import pilote as machine
import temoin_nvc5 as nvc

ACCUEIL = (r"ORIGIN OS \d+\.\d+\.\d+", r"\d+,\d Mio de mémoire libre\. Tapez help pour voir les commandes\.", "")
INVITE = "origin>"
AIDE = (
    "  help         montre cette liste", "  clear        vide l'écran", "  programs     programmes NOVA de l'image",
    r"  run nom      exécute un programme, Ctrl\+C l'interrompt",
    "  start nom    lance une tâche : un programme en arrière-plan", "  jobs         tâches en cours, avec leur numéro",
    "  stop numéro  arrête une tâche", "  version      versions du système et de NOVA",
    "  memory       mémoire libre et mémoire occupée", "  uptime       temps écoulé depuis le démarrage",
    "  reboot       redémarre la machine", "  shutdown     éteint la machine",
    r"Flèches haut et bas : lignes précédentes\. Ctrl\+L : vider l'écran\.",
    r"Ctrl\+C : interrompre un programme lancé avec run, ou abandonner la ligne\. Les tâches continuent\.",
)
VERSION = r"ORIGIN OS \d+\.\d+\.\d+, noyau x86-64", "NOVA, bytecode NVC de version 1 à 5"
INCONNU = r"Programme inconnu : « %s »\. Tapez programs pour voir les programmes\."
MEMOIRE = r"Libre    (\d+),(\d) Mio sur (\d+),(\d) Mio", r"Occupée  (\d+),(\d) Mio", r"Tâches   (\d+) Kio"
AUCUNE_TACHE = r"Aucune tâche en cours\. Pour en lancer une : start, puis le nom d'un programme\."
SANS_NOM = r"%s attend le nom d'un programme\. Tapez programs pour voir les programmes\."
DE_TROP = r"« %s » est de trop\. Tapez help pour voir les commandes\."
CONSEIL = r"Pour en exécuter un : run, puis son nom\. En arrière-plan : start, puis son nom\."
# Une tâche écrit quand elle veut, sauf ce qui répond à start ou à stop : cette place-là est fixe.
# Une ligne sans texte perd l'espace qui suit le nom.
SPONTANEE = re.compile(r"\[\d+ [^\]]+\](?! Lancé\.$| Interrompu\. ).*")
CATALOGUE = 64  # programmes que le noyau garde, sans rapport avec le nombre de ceux qu'il exécute


@functools.lru_cache(maxsize=None)  # les mêmes programmes reviennent souvent
def temoigner(fichier, *budget):
    """Résultat, position, lignes et étapes d'un programme selon le témoin NVC-5, et l'étape de chaque ligne."""
    instants = []
    code, position, sortie, etapes = nvc.executer(fichier, *(budget or (nvc.nova1.BUDGET,)), instants)
    return code, position, tuple(sortie.splitlines()), etapes, tuple(instants)


class Session:
    """Terminal ouvert depuis le dernier démarrage, et texte qu'il doit montrer."""

    def __init__(self, pilote, taille=(1280, 800)):
        self.pilote, self.taille, self.police = pilote, taille, ecran.lire_police()
        self.captures, self.ecarts = 0, []
        self.lignes = []  # celles de l'utilisateur et des réponses, sans les lignes spontanées des tâches
        self.sures = self.lues = 0  # lignes déjà vérifiées, parmi celles-ci puis parmi celles du terminal
        self.colonne = None  # place exigée du curseur sur la dernière ligne

    def demarrer(self, abreger):
        """Suit un démarrage jusqu'à l'invite."""
        self.pilote.attendre(r"\nORIGIN noyau \d+\.\d+\.\d+\nORIGIN memoire \d+ Kio\n")
        if abreger:
            self.pilote.attendre("ORIGIN accueil 85 .*\n")
            self.pilote.presser("spc")
        self.pilote.attendre(r"\nORIGIN accueil %s\n" % ("abrege" if abreger else r"256 Horloge : \d+ tops par seconde"))
        self.debut = self.ouverture = self.pilote.lu  # signe suivant à dessiner, et premier de ce terminal
        self.finies = ecran.Grille(*self.taille)
        self.remplacer(*ACCUEIL, INVITE)

    def remplacer(self, *lignes):
        """Vérifie un écran qui repart de zéro."""
        self.lignes, self.sures, self.lues = list(lignes), 0, 0
        self.voir()

    def presser(self, *touches, fois=1):
        for _ in range(fois):
            self.pilote.presser(*touches)

    def taper(self, texte):
        for touches in clavier.frappes(texte):
            self.pilote.presser(*touches)

    def dire(self, commande, *reponse):
        """Valide une commande et vérifie la réponse, donnée sous forme de motifs. Rend les lignes de la réponse."""
        self.taper(commande + "\n")
        return self.repondre(commande, *reponse)

    def eteindre(self):
        self.taper("shutdown")
        self.pilote.conclure("ret")
        self.pilote.attendre(r"Extinction\.\n")

    def repondre(self, ligne, *reponse):
        self.lignes[-1:] = [re.escape((INVITE + " " + ligne).rstrip()), *reponse, INVITE]
        return self.voir()[1:-1]

    def lister(self, fichiers):
        """Vérifie la liste des programmes de l'image, dans l'ordre de son dossier."""
        if not fichiers:
            return self.dire("programs", r"Aucun programme dans cette image\.")
        noms, reste = list(fichiers)[:CATALOGUE], len(fichiers) - CATALOGUE
        largeur = max(map(len, noms))
        lignes = [re.escape("  %s%9d octets" % (nom.ljust(largeur), len(fichiers[nom]))) for nom in noms]
        if reste > 0:
            lignes.append(r"Programmes de plus, sans place : %d\." % reste)
        self.dire("programs", *lignes, CONSEIL)

    @staticmethod
    def prevoir(fichier):
        """Lignes d'un programme qui finit, sous forme de motifs. Le témoin NVC-5 donne le résultat attendu."""
        code, position, lignes, etapes, _ = temoigner(fichier)
        fin = (r"Terminé\. Étapes : %s\." % grouper(etapes) if code == "ok"
               else r"%s: erreur\[%s\]: .+" % (re.escape(position), code))
        return [*map(re.escape, lignes), fin]

    def executer(self, nom, fichier):
        self.dire("run " + nom, *self.prevoir(fichier))

    def interrompre(self, nom, fichier):
        """Lance un programme sans fin, puis l'arrête. Le témoin doit afficher la même chose en autant d'étapes."""
        self.taper("run %s\n" % nom)
        self.pilote.patienter(0.5)
        self.presser("spc")  # cette touche ne fait rien
        self.presser("ctrl", "c")
        texte, etapes = self.pilote.attendre(
            r"run %s\n((?:.*\n)*?)\x1b\[90m\^C\x1b\[0m\n\x1b\[90mInterrompu\. Étapes : ([\d ]+)\." % nom).groups()
        sortie, etapes = "".join(re.findall(r"^\d+\n", texte, re.M)), int(etapes.replace(" ", ""))
        if sortie and nvc.executer(fichier, etapes)[::2] != ("B301", sortie):  # muet, il n'a rien à comparer
            self.ecarts.append("%s : %d étapes n'affichent pas cela" % (nom, etapes))
        self.repondre("run " + nom, *sortie.splitlines(), r"\^C", r"Interrompu\. Étapes : %s\." % grouper(etapes))

    def relever_memoire(self):
        """Mémoire libre, totale et occupée, en dixièmes de Mio, puis part des tâches, en Kio."""
        lignes = self.dire("memory", *MEMOIRE)
        libre, occupee, (taches,) = (re.fullmatch(motif, ligne).groups() for motif, ligne in zip(MEMOIRE, lignes))
        return (*(int(entiers + dixieme) for entiers, dixieme in (libre[:2], libre[2:], occupee)), int(taches))

    def grille(self, trace=None):
        """Écran d'après toute la copie reçue. Les lignes finies n'y sont écrites qu'une fois."""
        trace = trace or self.pilote.trace()
        fin = trace.rfind("\n") + 1
        if fin > self.debut:
            self.finies.ecrire(trace[self.debut:fin])
            self.debut = fin
        grille = self.finies.copie()
        grille.ecrire(trace[self.debut:])
        grille.curseur = True
        return grille

    def nouvelles(self, grille):
        """Lignes pas encore vérifiées, sauf celles que les tâches ont écrites d'elles-mêmes."""
        return [ligne for ligne in grille.tout()[self.lues:] if not SPONTANEE.fullmatch(ligne)]

    def voir(self):
        """Attend le texte prévu, puis vérifie l'écran. Rend les lignes que rien n'avait encore vérifiées.

        Les lignes sorties de l'écran comptent aussi. Celles déjà vérifiées ne changent plus.
        """
        prevues, grille = self.lignes[self.sures:], self.grille()
        while not (self.conforme(self.nouvelles(grille), prevues) and self.colonne in (None, grille.colonne)):
            try:
                self.pilote.reste()
            except TimeoutError:
                place = "" if self.colonne is None else "\ncurseur en %d au lieu de %d" % (grille.colonne, self.colonne)
                raise TimeoutError(self.expliquer(self.nouvelles(grille), prevues) + place) from None
            self.pilote.patienter(0.02)
            grille = self.grille()
        lignes = self.nouvelles(grille)
        # La dernière ligne, celle de l'invite, changera encore.
        self.sures, self.lues = len(self.lignes) - 1, len(grille.passees)
        self.photographier()
        return lignes

    @staticmethod
    def conforme(lignes, prevues):
        return len(lignes) == len(prevues) and all(map(re.fullmatch, prevues, lignes))

    @staticmethod
    def expliquer(lignes, prevues, autour=3):
        """La première ligne fausse, avec quelques-unes de ses voisines."""
        rang = next((i for i, (ligne, prevue) in enumerate(zip(lignes, prevues)) if not re.fullmatch(prevue, ligne)),
                    min(len(lignes), len(prevues)))
        debut = max(rang - autour, 0)
        return "écran attendu :\n%s\nécran obtenu :\n%s" % tuple(
            "\n".join(textes[debut:rang + autour + 1]) or "(rien de plus)" for textes in (prevues, lignes))

    def photographier(self):
        """L'écran suit la copie de quelques instants : seul un écart qui dure compte."""
        self.captures += 1
        for essai in range(5):
            self.pilote.patienter(0.05 + 0.2 * essai)
            capture = self.pilote.capturer("ecran-%02d.ppm" % self.captures)
            ecarts = self.comparer(capture, self.grille(self.pilote.figee))
            if not ecarts:
                return
        self.ecarts += ["capture %d, %s" % (self.captures, ecart) for ecart in ecarts]

    def comparer(self, capture, grille):
        return ecran.comparer(capture, grille, self.police)


def grouper(nombre):
    """Nombre dont les chiffres sont groupés par trois."""
    return format(nombre, ",").replace(",", " ")


def verifier_programmes(pilote):
    """La liste des programmes, puis leur exécution, comparée à celle du témoin NVC-5."""
    session, fichiers = Session(pilote), image.programmes()
    session.demarrer(abreger=True)
    session.lister(fichiers)
    for nom, fichier in fichiers.items():
        (session.interrompre if nom in image.SANS_FIN else session.executer)(nom, fichier)
    for nom in ("absent", "tours.nvc", "lisez-moi", "vieux"):
        session.dire("run " + nom, INCONNU % re.escape(nom))
    session.dire("run", SANS_NOM % "run")
    session.dire("run tours tours", DE_TROP % "tours")
    session.dire("Run Tours", "42", r"Terminé\. Étapes : 6\.")
    session.eteindre()
    return session.ecarts


def verifier_sans_executeur(pilote):
    """Un autre fichier à la place de l'exécuteur : aucun programme ne se lance, tout le reste répond."""
    session, refus = Session(pilote), r"Exécuteur refusé : .+\."
    session.demarrer(abreger=True)
    session.lister(image.programmes())
    for commande in ("run tours", "start tours", "start tours"):
        session.dire(commande, refus)
    session.dire("run absent", INCONNU % "absent")
    session.dire("jobs", AUCUNE_TACHE)
    session.dire("version", *VERSION)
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
    libre, total, occupee, taches = session.relever_memoire()
    if abs(total - libre - occupee) > 1 or not 2400 < total <= 2560 or taches:
        session.ecarts.append("mémoire incohérente : %s" % [libre, total, occupee, taches])
    session.dire("uptime", r"Démarré depuis \d+ s")
    session.dire("  UPTIME ", r"Démarré depuis \d+ s")
    session.dire("bonjour", r"Commande inconnue : « bonjour »\. Tapez help pour voir les commandes\.")
    session.dire("clear tout", DE_TROP % "tout")
    session.lister({})
    session.dire("run tours", INCONNU % "tours")
    session.dire("start tours", INCONNU % "tours")
    session.dire("jobs", AUCUNE_TACHE)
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
    session.presser("up", fois=7)
    session.lignes[-1] = "origin> bonjour"
    session.voir()
    session.presser("home")
    session.presser("ctrl", "c")
    session.repondre("bonjour^C")

    session.taper("Où ça ? À l'œuvre, naïf".replace("ç", "c").replace("À", "a").replace("œ", "o"))
    session.presser("ctrl", "l")
    session.remplacer(r"origin> Où ca \? a l'ouvre, naïf")
    session.presser("esc")
    session.dire("help", *AIDE)
    session.taper("clear\n")
    session.remplacer(INVITE)

    session.taper("reboot\n")
    pilote.attendre(r"Redémarrage\.\n")
    session.demarrer(abreger=True)
    session.eteindre()
    return session.ecarts


def verifier_catalogue(pilote):
    """Plus de programmes que le noyau n'en garde : les premiers s'exécutent, les autres sont comptés."""
    session, fichiers = Session(pilote), image.catalogue()
    session.demarrer(abreger=True)
    session.lister(fichiers)
    noms = list(fichiers)
    for nom in (noms[0], noms[CATALOGUE - 1]):
        session.executer(nom, fichiers[nom])
    session.dire("run " + noms[CATALOGUE], INCONNU % noms[CATALOGUE])
    session.eteindre()
    return session.ecarts


class Papier(machine.Pilote):
    """Terminal de papier : à chaque ligne tapée, il donne la réponse suivante. Le témoin dessine son écran."""

    OUVERTURE = ("\nORIGIN noyau 0.1.0\nORIGIN memoire 207008 Kio\nORIGIN accueil 85 Mémoire\n"
                 "ORIGIN accueil 170 Clavier\nORIGIN accueil abrege\n")
    SALUT = "\x1b[96mORIGIN OS 0.1.0\x1b[90m\n200,8 Mio de mémoire libre. Tapez help pour voir les commandes.\x1b[0m\n\n"
    PROMPT = "\x1b[96morigin> \x1b[0m"
    SIGNES = {touches: signe for signe, touches in clavier.FRAPPES.items()}

    def __init__(self, *reponses, taille=(900, 420)):
        self.texte, self.reponses, self.taille, self.lu = self.OUVERTURE, [self.SALUT, *reponses], taille, 0

    def trace(self):
        return self.texte

    def reste(self):
        raise TimeoutError("plus rien ne viendra")

    def presser(self, *touches):
        signe = self.SIGNES[touches]
        if self.texte == self.OUVERTURE or signe == "\n":  # la première touche ouvre le terminal
            self.texte += signe.strip(" ") + self.reponses.pop(0) + self.PROMPT
        else:
            self.texte += signe

    def capturer(self, nom):
        self.figee, grille = self.texte, ecran.Grille(*self.taille)
        grille.ecrire(self.texte[len(self.OUVERTURE):])
        grille.curseur = True
        return ecran.ecrire_ppm(ecran.dessiner(grille, ecran.lire_police()))


def eprouver():
    """Listes de programmes justes, puis fausses : le témoin doit les distinguer. Renvoie les écarts."""
    vide = "Aucun programme dans cette image.\n"
    conseil = "Pour en exécuter un : run, puis son nom. En arrière-plan : start, puis son nom.\n"
    un, deux = {"tours": bytes(59)}, {"a.b": bytes(7), "compte-a-rebours": bytes(1234)}
    nombreux = {"p%02d" % n: bytes(n) for n in range(CATALOGUE + 2)}
    plein = dict(list(nombreux.items())[:CATALOGUE])
    ligne, lignes = "  tours       59 octets\n", "  a.b                     7 octets\n  compte-a-rebours     1234 octets\n"
    longue = "".join("  p%02d%9d octets\n" % (n, n) for n in range(CATALOGUE))
    plus = "Programmes de plus, sans place : %d.\n"
    essais = (
        ("aucun programme", {}, vide, True),
        ("aucun programme, réponse vide", {}, "", False),
        ("aucun programme, conseil inutile", {}, vide + conseil, False),
        ("aucun programme, un montré", {}, ligne + conseil, False),
        ("un programme", un, ligne + conseil, True),
        ("un programme, annoncé absent", un, vide, False),
        ("un programme, taille fausse", un, ligne.replace("59", "58") + conseil, False),
        ("un programme, nom faux", un, ligne.replace("tours", "tour ") + conseil, False),
        ("un programme, conseil oublié", un, ligne, False),
        ("deux programmes", deux, lignes + conseil, True),
        ("deux programmes, échangés", deux, "".join(lignes.splitlines(True)[::-1]) + conseil, False),
        ("deux programmes, un point pris pour un autre signe", deux, lignes.replace("a.b", "axb") + conseil, False),
        ("catalogue plein", plein, longue + conseil, True),
        ("catalogue plein, reste annoncé", plein, longue + plus % 0 + conseil, False),
        ("catalogue plein, première ligne fausse, sortie de l'écran", plein, longue.replace("p00", "p99") + conseil, False),
        ("deux programmes de trop", nombreux, longue + plus % 2 + conseil, True),
        ("deux programmes de trop, un seul compté", nombreux, longue + plus % 1 + conseil, False),
        ("deux programmes de trop, passés sous silence", nombreux, longue + conseil, False),
    )
    ecarts = []
    for nom, fichiers, reponse, juste in essais:
        papier = Papier(reponse, "Démarré depuis 1 s\n")
        session = Session(papier, papier.taille)
        try:
            session.demarrer(abreger=True)
            session.lister(fichiers)
            session.dire("uptime", r"Démarré depuis \d+ s")  # l'invite est bien revenue
            accepte = not session.ecarts
        except TimeoutError:
            accepte = False
        if accepte != juste:
            ecarts.append("%s : %s" % (nom, "refusée à tort" if juste else "acceptée à tort"))
    return ecarts, len(essais)


def main():
    ecarts, essais = eprouver()
    for ecart in ecarts:
        print("ÉCART", ecart)
    print("Témoin de session : %d listes, %d écart(s)." % (essais, len(ecarts)))
    return 1 if ecarts else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
