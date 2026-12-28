# ORIGIN | Point de reprise

Cible : GEN2-07

## Session S03, PC-A, branche `genesis/nova-language-v2`

Mission d'Anthony : construire l'édition moderne de NOVA (`nova next`), du langage à l'exécutable natif, aux outils et à un jeu. Lots GEN2-00 à GEN2-10 dans [TACHES](TACHES.md). Ne pas toucher `main`.

**Fait.** Langage, types, interpréteur, présentation, bytecode, exécutables natifs par Rust (D-042), fichiers, réseau local et huit modules `nova.*`. Trois applications éprouvées avec de vrais fichiers sous Windows et Linux.

**En cours.** GEN2-07 : service de scores (`examples/next/scores`) juste au banc. Lire l'étape « Service local » de l'exécution GitHub, puis valider.

**Ensuite.** GEN2-08 jeu, GEN2-06 rapport de mesures, documentation `docs/NOVA-NEXT.md`, GEN2-09 optimisations.

## Commandes utiles

- `py -3 outils/next.py` : corpus moderne dans la machine virtuelle. `--cas mot` pour quelques cas.
- `py -3 outils/natif.py` : les mêmes programmes, traduits en Rust, compilés et exécutés dans le banc.
- `py -3 outils/applications.py` : les applications en NOVA, comparées à des témoins Python.
- `py -3 outils/service.py` : le service de scores, comparé à un témoin Python.
- `py -3 outils/historique.py` : les 622 programmes historiques, interprétés puis traduits.
- `py -3 outils/validation.py --serie genesis --detail` : exécution GitHub de la branche.
- `py -3 outils/invite.py run fichier.nova` : une commande `nova` quelconque.
- PC-A ne lance ni `nova.exe` ni les tests Rust (D-041). Compiler, contrôler avec Clippy, puis employer le banc.

## Situation

- Édition historique inchangée : NOVA-01 à NOVA-18, OS, INT-01, INT-03, EVE-01, EVE-04, APP-01, DEMO-01, DEMO-02 et CI-01 validés sur `main`.
- Ne rien écrire dans `eve/`, `evolution/` ni `studio/`.
- `origin_uefi.py` et `genesis/`, à la racine de PC-A, appartiennent à Anthony et ne sont pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Fiche V-09, ORIGIN OS au vrai clavier, et dossier de démonstration sur un second PC : NON TESTÉ.
