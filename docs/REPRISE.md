# ORIGIN | Point de reprise

Cible : GEN2-08

## Session S03, PC-A, branche `genesis/nova-language-v2`

Mission d'Anthony : construire l'édition moderne de NOVA (`nova next`), du langage à l'exécutable natif, aux outils et à un jeu. Lots GEN2-00 à GEN2-10 dans [TACHES](TACHES.md). Ne pas toucher `main`.

**Fait.** Langage, types, interpréteur, présentation, bytecode, exécutables natifs par Rust (D-042), fichiers, réseau local, treize modules `nova.*`. Trois applications et un service local validés sous Windows et Linux.

**En cours.** GEN2-08 : jeu `examples/next/balises` juste au banc et dans Edge. Lire l'exécution GitHub n°9, étapes « Jeu » et « Jeu dans un navigateur », puis valider.

**À faire d'abord ensuite.** Régression de vitesse sous Windows entre les exécutions n°4 et n°8 : journaux 1,48 puis 1,89, rebonds 1,06 puis 1,42. Comparer le Rust produit aux commits `d8b8f5a` et `03b4fd0`.

**Ensuite.** Essais de `examples/next/bilan.nova` avec le service, GEN2-06 rapport de mesures, `docs/NOVA-NEXT.md`, GEN2-09, GEN2-10, rapport final de la mission.

## Commandes utiles

- `py -3 outils/direct.py --natif examples/next/balises/jeu.nova` : jouer ici, dans un navigateur.
- `py -3 outils/next.py` : corpus moderne dans la machine virtuelle. `--cas mot` pour quelques cas.
- `py -3 outils/natif.py` : les mêmes programmes, traduits en Rust, compilés et exécutés dans le banc.
- `py -3 outils/applications.py`, `service.py`, `jeu.py` : programmes NOVA face à leurs témoins Python.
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
