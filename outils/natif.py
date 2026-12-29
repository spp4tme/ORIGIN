"""Éprouve les programmes natifs que « nova build » produit pour l'édition moderne.

Chaque programme du corpus est traduit en Rust, compilé, puis exécuté. Ses réponses sont
comparées à celles du corpus, écrites à la main, et ses messages d'erreur à ceux de
l'interpréteur. Deux façons de le faire :

  py -3 outils/natif.py                                banc invité, sans exécuter de fichier neuf ici
  py -3 outils/natif.py --moteur target/release/nova   vrais exécutables de ce système

Avec --moteur, chaque exécutable est seul dans un dossier vide quand il s'exécute, et des
contrôles de construction s'ajoutent. Python 3.8+, bibliothèque standard, rustc.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import invite
import next as corpus

DOSSIER = invite.RACINE / "target" / "natif"
# Le banc a sa propre « platform », et des fichiers en mémoire à la place de « host ».
COMMUNS = ("counts", "runtime", "services", "support", "texts")
MODULES = "".join("mod %s;\n" % nom for nom in sorted(COMMUNS + ("host", "platform")))
# Une référence Rust lit et écrit par le banc, avec les mêmes tampons que chez elle.
REFERENCE = """
struct Bench;
impl std::io::Read for Bench {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> { crate::platform::read_input(buffer) }
}
impl std::io::Write for Bench {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> { crate::platform::write_output(bytes).map(|()| bytes.len()) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
pub fn main() {
    let mut input = std::io::BufReader::with_capacity(1 << 16, Bench);
    let mut output = std::io::BufWriter::with_capacity(1 << 16, Bench);
    run(&mut input, &mut output).unwrap();
    std::io::Write::flush(&mut output).unwrap();
}
"""


def premiere_ligne(message):
    """Endroit et message d'une faute, le chemin écrit avec des « / »."""
    chemin, separateur, suite = message.split("\n", 1)[0].partition(": erreur[")
    return chemin.replace("\\", "/") + separateur + suite


SIMPLE = []  # « --simple » pour garder un parcours par étape, comme l'interpréteur


def traduire(cas):
    """Rust produit pour chaque programme, par le banc invité, et réponses de l'interpréteur."""
    demandes = []
    for un in cas:
        demandes.append(invite.Demande(["build", *SIMPLE, "--rust", "rust", corpus.PRINCIPAL], un.fichiers))
        demandes.append(un.demande)
    reponses = invite.executer(demandes, delai=300)
    return reponses[::2], reponses[1::2]


def reunir(produits, references=()):
    """Écrit un seul programme invité qui contient tous les autres, puis des références Rust."""
    if DOSSIER.exists():
        shutil.rmtree(str(DOSSIER))
    DOSSIER.mkdir(parents=True)
    invite_natif = invite.RACINE / "guest" / "native"
    partages = [invite.RACINE / "guest" / "src" / nom for nom in ("live.rs", "machine.rs", "memory.rs", "request.rs")]
    for fichier in [*sorted(invite_natif.glob("*.rs")), *partages]:
        shutil.copyfile(str(fichier), str(DOSSIER / fichier.name))
    for nom in COMMUNS:
        (DOSSIER / (nom + ".rs")).write_bytes(produits[0]["rust/%s.rs" % nom])
    (DOSSIER / "cases").mkdir()
    noms = []
    for rang, produit in enumerate(produits):
        texte = produit["rust/main.rs"].decode("utf-8")
        if texte.count(MODULES) != 1:
            raise invite.Panne("le Rust produit n'a plus la forme attendue")
        noms.append("case_%d" % rang)
        (DOSSIER / "cases" / (noms[-1] + ".rs")).write_text(
            texte.replace(MODULES, ""), encoding="utf-8", newline="\n")
    for reference in references:
        noms.append("case_%d" % len(noms))
        texte = reference.read_text(encoding="utf-8")
        for voisin in re.findall(r'#\[path = "(\w+\.rs)"\]', texte):
            shutil.copyfile(str(reference.parent / voisin), str(DOSSIER / "cases" / voisin))
        (DOSSIER / "cases" / (noms[-1] + ".rs")).write_text(
            texte.replace("fn main() ", "fn real_main() ") + REFERENCE, encoding="utf-8", newline="\n")
    lignes = ["mod %s;" % nom for nom in noms]
    lignes.append("pub static CASES: [fn(); %d] = [%s];" % (
        len(noms), ", ".join(nom + "::main" for nom in noms)))
    (DOSSIER / "cases.rs").write_text("\n".join(lignes) + "\n", encoding="utf-8", newline="\n")


def compiler(niveau):
    programme = DOSSIER / "natif.efi"
    commande = ["rustc", "--edition=2024", "--target", invite.CIBLE, "-Copt-level=%s" % niveau,
                "-Cpanic=abort", "-Coverflow-checks=off", "-Awarnings", "-o", str(programme), "main.rs"]
    proc = subprocess.run(commande, cwd=str(DOSSIER), capture_output=True, check=False)
    if proc.returncode:
        raise invite.Panne("rustc refuse le Rust produit\n" + proc.stderr.decode("utf-8", "replace")[:6000])
    return programme


def lancer(programme, demandes, delai=300, compter=False):
    """Exécute des programmes réunis par « reunir » : le rang et la demande de chacun."""
    contenu = invite.nombre(len(demandes)) + b"".join(
        invite.nombre(rang) + invite.ecrire_une(demande) for rang, demande in demandes)
    recu, trace = invite.demarrer(programme, invite.nombre(len(contenu)) + contenu, delai, compter)
    reponses = invite.lire(recu, len(demandes))
    if len(reponses) < len(demandes):
        raise invite.Panne("l'invité s'est arrêté pendant le programme %d\n%s" % (
            demandes[len(reponses)][0], trace.replace("\x1b", "")[-2000:]))
    return reponses


def par_le_banc(cas, niveau):
    produits, attendues = traduire(cas)
    ecartes = [un for un, produit in zip(cas, produits) if produit.code]
    for un, produit in zip(cas, produits):
        if produit.code:
            print("%s : traduction refusée, code %d\n    %s" % (un.nom, produit.code, produit.message))
    if ecartes:
        raise invite.Panne("%d programme(s) sans traduction" % len(ecartes))
    reunir([produit.ecrits for produit in produits])
    programme = compiler(niveau)
    demandes = [(rang, un.demande._replace(arguments=un.demande.arguments[2:], fichiers=un.donnees))
                for rang, un in enumerate(cas)]
    return lancer(programme, demandes), attendues


def par_un_executable(cas, moteur):
    # Rien de ce PC n'aide l'exécutable, pas même le chemin d'un compilateur.
    presque_rien = {nom: os.environ[nom] for nom in ("SYSTEMROOT",) if nom in os.environ}

    def construire(un):
        """Construit, déplace l'exécutable dans un dossier vide, l'exécute là."""
        with tempfile.TemporaryDirectory(prefix="départ é ") as sources, \
                tempfile.TemporaryDirectory(prefix="arrivée à ") as ailleurs:
            corpus.deposer(un.fichiers, sources)
            produit = Path(sources) / ("produit" + (".exe" if os.name == "nt" else ""))
            proc = subprocess.run([str(moteur), "build", *SIMPLE, corpus.PRINCIPAL, produit.name], cwd=sources,
                                  capture_output=True, check=False, timeout=300)
            if proc.returncode or not produit.is_file():
                raise invite.Panne("%s : nova build, code %d\n%s" % (
                    un.nom, proc.returncode, proc.stderr.decode("utf-8", "replace")[:3000]))
            attendue = corpus.lancer([str(moteur)] + un.demande.arguments, sources, un.demande)
            deplace = Path(ailleurs) / produit.name
            shutil.move(str(produit), str(deplace))
            shutil.rmtree(sources, ignore_errors=True)
            # Ses données le suivent, jamais ses sources.
            corpus.deposer(un.donnees, ailleurs)
            environnement = {**presque_rien, **{nom: ailleurs for nom in ("TEMP", "TMP", "TMPDIR")}}
            reponse = corpus.lancer([str(deplace)] + un.demande.arguments[2:], ailleurs, un.demande, environnement)
            return reponse, attendue
    with ThreadPoolExecutor(os.cpu_count()) as ouvriers:
        paires = list(ouvriers.map(construire, cas))
    return [paire[0] for paire in paires], [paire[1] for paire in paires]


def verifier_construction(moteur):
    """« nova build » n'écrit rien s'il échoue, et ne laisse pas passer un ancien exécutable."""
    bon = "nova next\n\n42 : show\n"
    mauvais = "nova next\n\nmissing : show\n"
    essais = [  # source, réglage de rustc, code attendu, l'exécutable présent doit changer
        ("bon", bon, None, 0, True),
        ("source refusé", mauvais, None, 1, False),
        ("sans compilateur", bon, "rustc-absent", 3, False),
        ("source historique", "nova 4\n\nshow(42)\n", None, 2, False),
    ]
    fautes = 0
    for nom, source, rustc, code, change in essais:
        with tempfile.TemporaryDirectory() as dossier:
            dossier = Path(dossier)
            (dossier / "source.nova").write_text(source, encoding="utf-8", newline="\n")
            (dossier / "programme").write_bytes(b"ancien")
            environnement = dict(os.environ)
            if rustc:
                environnement["NOVA_RUSTC"] = str(dossier / rustc)
            proc = subprocess.run([str(moteur), "build", "source.nova", "programme"], cwd=str(dossier),
                                  env=environnement, capture_output=True, check=False, timeout=300)
            est_change = (dossier / "programme").read_bytes() != b"ancien"
            restes = sorted(un.name for un in dossier.iterdir())
            if (proc.returncode, est_change, restes) != (code, change, ["programme", "source.nova"]):
                fautes += 1
                print("construction, %s : code %d, exécutable changé : %s, fichiers %s\n%s" % (
                    nom, proc.returncode, est_change, restes, proc.stderr.decode("utf-8", "replace")))
    print("Construction : %d essais, %d écart(s)." % (len(essais), fautes))
    return fautes


def verifier_deplacement(moteur):
    """Un seul exécutable, seul dans un dossier neuf : deux entrées, puis une faute, sans le refaire."""
    source = invite.RACINE / "examples" / "next" / "creneaux.nova"
    essais = [  # entrée, code, sortie, erreur
        (b"30 4 12 90\n", 0, "96 5 -6\n", ""),
        (b"30 5 12 90\r\n30 4 12 10\r\n1 1 1 1", 0, "72 5 18\n96 -1 -86\n1 1 0\n", ""),
        (b"7 2 3 100\n30 0 12 90\n", 1, "12 1 88\n", "ligne 2 : quatre entiers positifs attendus\n"),
    ]
    fautes = 0
    with tempfile.TemporaryDirectory(prefix="arrivée à ") as dossier:
        produit = Path(dossier) / ("créneaux" + (".exe" if os.name == "nt" else ""))
        subprocess.run([str(moteur), "build", str(source), str(produit)], check=True, timeout=300)
        environnement = {nom: os.environ[nom] for nom in ("SYSTEMROOT",) if nom in os.environ}
        for entree, code, sortie, erreur in essais:
            proc = subprocess.run([str(produit)], cwd=dossier, env=environnement, input=entree,
                                  capture_output=True, check=False, timeout=60)
            recu = (proc.returncode, proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8"))
            if recu != (code, sortie, erreur):
                fautes += 1
                print("déplacement, entrée %r : %r au lieu de %r" % (entree, recu, (code, sortie, erreur)))
    print("Exécutable déplacé : %d entrées sans le refaire, %d écart(s)." % (len(essais), fautes))
    return fautes


def main():
    options = argparse.ArgumentParser(description="Éprouve les programmes natifs de l'édition moderne.")
    options.add_argument("--moteur", type=Path, metavar="NOVA", help="exécutable de nova, sinon le banc invité")
    options.add_argument("--cas", default="", metavar="MOT", help="seulement les cas dont le nom contient ce mot")
    options.add_argument("--niveau", default="1", help="optimisation du banc invité, 1 par défaut")
    options.add_argument("--simple", action="store_true", help="sans réunir les étapes des chaînes")
    choix = options.parse_args()
    if choix.simple:
        SIMPLE.append("--simple")
    cas = [un for un in corpus.lire_corpus(choix.cas) if un.code != 1 and "presente" not in un.sections]
    if not cas:
        raise SystemExit("aucun cas")
    fautes = 0
    try:
        if choix.moteur:
            moteur = choix.moteur.resolve()
            reponses, attendues = par_un_executable(cas, moteur)
            fautes += verifier_construction(moteur) + verifier_deplacement(moteur)
        else:
            reponses, attendues = par_le_banc(cas, choix.niveau)
    except invite.Panne as panne:
        print(panne, file=sys.stderr)
        return 3
    for un, reponse, attendue in zip(cas, reponses, attendues):
        ecarts = corpus.juger(un, reponse)
        if "arret" in un.sections and premiere_ligne(reponse.message) != premiere_ligne(attendue.message):
            ecarts.append("message %r au lieu de %r" % (
                premiere_ligne(reponse.message), premiere_ligne(attendue.message)))
        if ecarts:
            fautes += 1
            print("%s (%s) : %s" % (un.nom, un.intention, " ; ".join(ecarts)))
    print("Programmes natifs : %d cas, %d écart(s)." % (len(cas), fautes))
    return 1 if fautes else 0


if __name__ == "__main__":
    for flux in sys.stdout, sys.stderr:
        if hasattr(flux, "reconfigure"):
            flux.reconfigure(errors="replace")
    raise SystemExit(main())
