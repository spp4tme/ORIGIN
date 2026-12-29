# ORIGIN | Point de reprise

Cible : GEN3-01

## Session S04, PC-A, branche `genesis/nova-performance-v3`

Mission d'Anthony : rapprocher de Rust la vitesse du code NOVA écrit naturellement, sans changer ses réponses. Base figée : `af99183`, pointe de `genesis/nova-language-v2`. Ne pas toucher `main` ni cette base. Chaque commit est poussé.

**En cours.** GEN3-01 : `outils/mesurer.py` compare base, candidat et Rust par groupes, bruit de la base contre elle-même compris. Fichiers : `outils/mesurer.py`, `outils/revision.py`, `outils/epreuve_mesurer.py`, `.github/workflows/genesis.yml`. Test attendu : une copie faussée exprès est refusée, la base contre elle-même donne le bruit.

**Ensuite.** GEN3-02 à GEN3-06 dans [TACHES](TACHES.md) : compter, puis réduire le coût des textes, scripts, service local, construction.

**Acquis.** Édition moderne complète, lots GEN2-00 à GEN2-10 `VALIDE`. Contrat dans [NOVA-NEXT](NOVA-NEXT.md), mesures dans [MESURES](MESURES.md).

## Commandes utiles

- `py -3 outils/direct.py --natif examples/next/balises/jeu.nova` : jouer ici, dans un navigateur.
- `py -3 outils/demonstration.py` : le parcours complet, environ treize minutes. `--etape 1` : moins d'une minute.
- `py -3 outils/next.py` : corpus moderne dans la machine virtuelle. `--cas mot` pour quelques cas.
- `py -3 outils/natif.py` : les mêmes programmes, traduits en Rust, compilés et exécutés dans le banc.
- `py -3 outils/applications.py`, `service.py`, `jeu.py` : programmes NOVA face à leurs témoins Python.
- `py -3 outils/hasard.py --graine 7 --nombre 40` : programmes au hasard, quatre chemins comparés, environ deux minutes.
- `py -3 outils/historique.py` : les 622 programmes historiques, interprétés puis traduits.
- `py -3 outils/validation.py --serie genesis --detail` : exécution GitHub de la branche.
- PC-A ne lance ni `nova.exe` ni les tests Rust (D-041). Compiler, contrôler avec Clippy, puis employer le banc.

## Situation

- Édition historique inchangée : NOVA-01 à NOVA-18, OS, INT-01, INT-03, EVE-01, EVE-04, APP-01, DEMO-01, DEMO-02 et CI-01 validés sur `main`.
- Ne rien écrire dans `eve/`, `evolution/` ni `studio/`.
- `origin_uefi.py` et `genesis/`, à la racine de PC-A, appartiennent à Anthony et ne sont pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Fiche V-09, ORIGIN OS au vrai clavier, et dossier de démonstration sur un second PC : NON TESTÉ.
