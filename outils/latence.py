"""Compare le service examples/next/echo.nova, natif, au même service écrit en Rust.

Protocole dans docs/MESURES.md. Les deux services tournent ensemble. Un seul client, celui-ci, leur
parle tour à tour, par blocs dont l'ordre alterne. Chaque réponse est comparée à la demande.

  py -3 outils/latence.py --moteur target/release/nova

Python 3.8+, bibliothèque standard, rustc. Ne parle qu'à 127.0.0.1.
"""
import argparse
import os
import random
import statistics
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import invite
import mesurer
import reseau
import service

TAILLES = (0, 64, 1024, 4096)
BLOCS, PAR_BLOC, ECHAUFFEMENT = 100, 50, 500
CLIENTS = 8


def echanger(prise, demande):
    prise.prise.sendall(demande)
    recu = prise.lire_trame()
    if recu != demande:
        raise invite.Panne("réponse différente de la demande, %d octets" % len(demande))


def comparer(ports, taille, hasard):
    """Durée de chaque échange, en microsecondes, pour chaque service."""
    demande = reseau.trame(hasard.randbytes(taille) if hasattr(hasard, "randbytes") else bytes(taille))
    prises = {nom: service.Prise(port) for nom, port in ports.items()}
    durees = {nom: [] for nom in ports}
    for prise in prises.values():
        for _ in range(ECHAUFFEMENT):
            echanger(prise, demande)
    for bloc in range(BLOCS):
        for nom in list(ports)[::-1 if bloc % 2 else 1]:
            for _ in range(PAR_BLOC):
                debut = time.perf_counter_ns()
                echanger(prises[nom], demande)
                durees[nom].append((time.perf_counter_ns() - debut) / 1000)
    for prise in prises.values():
        prise.prise.close()
    return durees


def debit(port, taille, combien=2000):
    """Échanges par seconde avec plusieurs clients, une demande à la fois chacun."""
    demande = reseau.trame(bytes(taille))

    def parler(_):
        prise = service.Prise(port)
        for _ in range(combien):
            echanger(prise, demande)
        prise.prise.close()
    debut = time.perf_counter()
    with ThreadPoolExecutor(CLIENTS) as ensemble:
        list(ensemble.map(parler, range(CLIENTS)))
    return CLIENTS * combien / (time.perf_counter() - debut)


def main():
    options = argparse.ArgumentParser(description="Latence d'un service local, NOVA et Rust.")
    options.add_argument("--moteur", type=Path, required=True, metavar="NOVA", help="exécutable de nova")
    choix = options.parse_args()
    suffixe = ".exe" if os.name == "nt" else ""
    hasard = random.Random(mesurer.GRAINES[0])
    with tempfile.TemporaryDirectory() as dossier:
        nova, rust = Path(dossier) / ("nova" + suffixe), Path(dossier) / ("rust" + suffixe)
        source = mesurer.EXEMPLES / "echo.nova"
        subprocess.run([str(choix.moteur.resolve()), "build", str(source), str(nova)], check=True)
        subprocess.run(["rustc", *mesurer.OPTIONS, "-Coverflow-checks=on", str(mesurer.REFERENCES / "echo.rs"),
                        "-o", str(rust)], check=True)
        print("Processeur : %s. %d échanges par taille et par service, une demande à la fois, µs." % (
            mesurer.processeur(), BLOCS * PAR_BLOC))
        print("%6s  %-8s %8s %8s %8s %8s   %s" % ("octets", "service", "médiane", "p95", "p99", "pire", "8 clients, échanges/s"))
        try:
            with service.service([str(nova)], [], dossier) as (_, port_nova), \
                    service.service([str(rust)], [], dossier) as (_, port_rust):
                ports = {"NOVA": port_nova, "Rust": port_rust}
                for taille in TAILLES:
                    durees = comparer(ports, taille, hasard)
                    for nom, port in ports.items():
                        rangees = sorted(durees[nom])
                        rangs = [rangees[int(len(rangees) * part)] for part in (0.95, 0.99)]
                        print("%6d  %-8s %8.1f %8.1f %8.1f %8.1f   %.0f" % (
                            taille, nom, statistics.median(rangees), *rangs, rangees[-1], debit(port, taille)))
                    # Un rapport par bloc : les échanges d'un même bloc dépendent les uns des autres.
                    blocs = [[statistics.median(durees[nom][rang:rang + PAR_BLOC])
                              for rang in range(0, BLOCS * PAR_BLOC, PAR_BLOC)] for nom in ports]
                    rapports = [un / autre for un, autre in zip(*blocs)]
                    mediane, bas, haut = mesurer.intervalle(rapports, mesurer.GRAINES[0])
                    print("%6d  rapport NOVA / Rust %.2f  [%.2f ; %.2f] %s" % (
                        taille, mediane, bas, haut, mesurer.conclure(bas, haut)))
        except (invite.Panne, OSError, EOFError) as panne:
            print("%s : %s" % (type(panne).__name__, panne))
            return 1
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    raise SystemExit(main())
