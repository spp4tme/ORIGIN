# ORIGIN | Point de reprise

Cible : GEN2-00

## Session S03, PC-A, branche `genesis/nova-language-v2`

Mission d'Anthony : construire l'édition moderne de NOVA (`nova next`), du langage à l'exécutable natif, aux outils et à un jeu. Lots GEN2-00 à GEN2-10 dans [TACHES](TACHES.md). Ne pas toucher `main`.

**Fait.** Langage, contrôle des types et interpréteur de l'édition moderne. 113 cas et les huit exemples de la mission justes dans la machine virtuelle d'essai. 622 programmes historiques sans écart.

**En cours.** `nova fmt` et la machine virtuelle NVC pour l'édition moderne (GEN2-01), puis la validation GitHub de la branche.

**Ensuite.** Exécutable natif : traduction en Rust depuis `nova/src/next/typed.rs`, compilée par `rustc` (GEN2-03).

## Commandes utiles

- `py -3 outils/next.py` : corpus moderne dans la machine virtuelle. `--cas mot` pour quelques cas.
- `py -3 outils/historique.py` : les 622 programmes historiques, interprétés puis traduits.
- `py -3 outils/invite.py run fichier.nova` : une commande `nova` quelconque.
- PC-A ne lance ni `nova.exe` ni les tests Rust (D-041). Compiler, contrôler avec Clippy, puis employer le banc.

## Situation

- Édition historique inchangée : NOVA-01 à NOVA-18, OS, INT-01, INT-03, EVE-01, EVE-04, APP-01, DEMO-01, DEMO-02 et CI-01 validés sur `main`.
- Ne rien écrire dans `eve/`, `evolution/` ni `studio/`.
- `origin_uefi.py` et `genesis/`, à la racine de PC-A, appartiennent à Anthony et ne sont pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Fiche V-09, ORIGIN OS au vrai clavier, et dossier de démonstration sur un second PC : NON TESTÉ.
