"""Mesure plusieurs programmes qui font le même travail, par groupes équilibrés.

Un groupe exécute chaque programme une fois, sur la même entrée. L'ordre suit un carré de
Williams : chaque programme occupe chaque place aussi souvent, et suit chaque autre aussi souvent.
Avant de retenir une durée, la réponse entière est contrôlée : sortie, sortie d'erreur, code de
retour et fichiers laissés. Un seul écart annule la charge. Protocole dans docs/MESURES.md.

Employé par outils/mesurer.py, éprouvé par outils/epreuve_mesurer.py. Python 3.8+, bibliothèque
standard.
"""
import os
import random
import shutil
import statistics
import subprocess
import time
from pathlib import Path
from typing import NamedTuple

# Réglages fixés avant la première mesure. Les changer impose de tout reprendre.
MARGE = 0.05  # face à une référence Rust
MARGE_DE_REVISION = 0.02  # entre deux révisions de NOVA
TIRAGES = 5000
GROUPES_AU_MOINS = 10  # par série


class Reponse(NamedTuple):
    """Tout ce qu'un programme laisse voir."""
    code: int
    sortie: bytes
    erreur: bytes = b""
    effets: dict = {}  # fichiers laissés dans son dossier


class Passage(NamedTuple):
    ns: int  # du lancement à la fin
    travail: int  # temps processeur du programme et du système : nanosecondes, ou cycles sous Windows


class Divergence(Exception):
    """Deux programmes ne répondent pas pareil : aucune durée n'a de sens."""


# --- Ordre ---

def ordres(nombre):
    """Suites de rangs où chaque programme a chaque place, et suit chaque autre, aussi souvent."""
    pas = [0]
    for rang in range(1, nombre):
        pas.append(nombre - rang // 2 if rang % 2 == 0 else rang // 2 + 1)
    suites = [[(un + depart) % nombre for un in pas] for depart in range(nombre)]
    # Avec un nombre impair, il faut aussi chaque suite à l'envers.
    return suites + [suite[::-1] for suite in suites] if nombre % 2 else suites


def tirer(nombre, graine):
    """Ordre de chaque groupe d'une série : des carrés entiers, mélangés de façon reproductible."""
    suites = ordres(nombre)
    voulues = suites * -(-GROUPES_AU_MOINS // len(suites))
    random.Random(graine).shuffle(voulues)
    return voulues


# --- Exécution ---

def attendre(proc):
    """Attend la fin et rend le temps processeur, ou rien si ce système ne le donne pas."""
    if os.name != "nt":
        _, statut, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.WEXITSTATUS(statut) if os.WIFEXITED(statut) else -os.WTERMSIG(statut)
        return round((usage.ru_utime + usage.ru_stime) * 1e9)
    import ctypes
    proc.wait()
    cycles = ctypes.c_ulonglong()
    lire = ctypes.windll.kernel32.QueryProcessCycleTime
    lire.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulonglong)]
    return cycles.value if lire(int(proc._handle), ctypes.byref(cycles)) else 0


def executer(commande, entree, travail):
    """Un processus neuf, dans un dossier vide. Rend sa durée et sa réponse."""
    ici, sortie = Path(travail) / "ici", Path(travail) / "sortie.bin"
    ici.mkdir(exist_ok=True)
    with open(str(entree), "rb") as lue, open(str(sortie), "wb") as ecrite:
        debut = time.perf_counter_ns()
        proc = subprocess.Popen(commande, stdin=lue, stdout=ecrite, stderr=subprocess.PIPE, cwd=str(ici))
        erreur = proc.stderr.read()
        cout = attendre(proc)
        duree = time.perf_counter_ns() - debut
        proc.stderr.close()
    effets = {un.relative_to(ici).as_posix(): un.read_bytes() if un.is_file() else None for un in ici.rglob("*")}
    if effets:
        shutil.rmtree(str(ici))
    return Passage(duree, cout), Reponse(proc.returncode, sortie.read_bytes(), erreur, effets)


def comparer(voulue, obtenue, qui):
    """Arrête tout si cette réponse n'est pas celle attendue."""
    for quoi in Reponse._fields:
        une, autre = getattr(voulue, quoi), getattr(obtenue, quoi)
        if une == autre:
            continue
        if isinstance(une, bytes):
            place = next((rang for rang, (a, b) in enumerate(zip(une, autre)) if a != b), min(len(une), len(autre)))
            detail = "octet %d, %r au lieu de %r" % (place, autre[place:place + 40], une[place:place + 40])
        else:
            detail = "%r au lieu de %r" % (autre, une)
        raise Divergence("%s répond autrement, %s : %s" % (qui, quoi, detail))


def mesurer(candidats, series, travail, noter=lambda *_: None):
    """Passages de chaque candidat. Ceux de même rang forment un groupe.

    `candidats` donne la commande de chacun. Une série est (graine, entrée, réponse attendue).
    `noter` reçoit chaque passage : série, groupe, place, candidat, passage.
    """
    noms = list(candidats)
    passages = {nom: [] for nom in noms}
    for serie, (graine, entree, voulue) in enumerate(series):
        def passer(nom):
            passage, obtenue = executer(candidats[nom], entree, travail)
            comparer(voulue, obtenue, nom)
            return passage
        for nom in noms:  # échauffement, non mesuré
            passer(nom)
        for groupe, ordre in enumerate(tirer(len(noms), graine)):
            for place, rang in enumerate(ordre):
                passage = passer(noms[rang])
                passages[noms[rang]].append(passage)
                noter(serie, groupe, place, noms[rang], passage)
    return passages


# --- Conclusions ---

def intervalle(rapports, graine):
    """Médiane des rapports et son intervalle à 95 %, par rééchantillonnage des groupes."""
    hasard = random.Random(graine)
    medianes = sorted(statistics.median(hasard.choices(rapports, k=len(rapports))) for _ in range(TIRAGES))
    return statistics.median(rapports), medianes[TIRAGES * 25 // 1000], medianes[TIRAGES * 975 // 1000 - 1]


def conclure(bas, haut):
    """Face à Rust."""
    if haut < 1 - MARGE:
        return "avantage NOVA"
    if bas > 1 + MARGE:
        return "retard NOVA"
    if bas >= 1 - MARGE and haut <= 1 + MARGE:
        return "parité pratique"
    return "indécis"


def conclure_revision(bas, haut, bruit):
    """Entre deux révisions. `bruit` est l'intervalle obtenu en comparant la base à elle-même."""
    if haut < min(1 - MARGE_DE_REVISION, bruit[0]):
        return "plus rapide"
    if bas > max(1 + MARGE_DE_REVISION, bruit[1]):
        return "plus lent"
    return "aucune différence montrée"


class Rapport(NamedTuple):
    """Rapport de deux programmes, groupe par groupe."""
    mediane: float
    bas: float
    haut: float
    quartiles: tuple
    series: tuple  # médiane de chaque série

    def __str__(self):
        return "%5.2f  [%.2f ; %.2f]  %.2f à %.2f  %s" % (
            self.mediane, self.bas, self.haut, *self.quartiles, " ".join("%.2f" % une for une in self.series))


def rapporter(passages, un, autre, series, champ="ns"):
    """Rapport de `un` à `autre`, ou rien si ce système ne mesure pas ce champ."""
    couples = [(getattr(a, champ), getattr(b, champ)) for a, b in zip(passages[un], passages[autre])]
    if not all(a and b for a, b in couples):
        return None
    rapports = [a / b for a, b in couples]
    par_serie = len(rapports) // series
    quarts = statistics.quantiles(rapports, n=4)
    return Rapport(*intervalle(rapports, 271828), (quarts[0], quarts[2]), tuple(
        statistics.median(rapports[debut:debut + par_serie]) for debut in range(0, len(rapports), par_serie)))
