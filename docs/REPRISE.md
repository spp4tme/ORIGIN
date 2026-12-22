# ORIGIN | Point de reprise

Cible : SYS-09

## En cours, session S01, PC-A, branche `main`

- Demande d'Anthony : un ORIGIN OS utilisable. Écran, logo, clavier, terminal, programmes NOVA, lanceur Windows. Le mode automatique reste.
- Ordre : SYS-06 (à valider), SYS-09, SYS-10, SYS-11, SYS-12, SYS-13, SYS-14. Une exécution GitHub lue après chaque lot. Fiches et pistes au [registre](TACHES.md).

**Premier geste.** `py -3 outils/validation.py --attendre --detail` pour clore SYS-06, dont 70 tests attendus. Puis SYS-09 : écran du micrologiciel lu par GOP, police du projet, témoin `outils/ecran.py`.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, SYS-04, SYS-05, INT-01, EVE-01, CI-01.
- PC-A démarre le noyau dans QEMU : `py -3 outils/demarrer.py --demarrer`, puis `py -3 outils/integration.py --moteur temoin`. `nova.exe` et les tests Rust n'y tournent toujours pas, GitHub les exécute.
- `origin_uefi.py`, à la racine, appartient à Anthony et n'est pas dans le dépôt. Le lanceur du projet fait maintenant la même chose sans téléchargement.
- Prêts aussi : EVE-04 (exercices à boucles) et NOVA-10 (proposer les fonctions).

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
