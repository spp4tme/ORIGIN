# ORIGIN | Point de reprise

Cible : SYS-04

## En cours, session S01, PC-A, branche `main`

- Demande d'Anthony : un ORIGIN OS utilisable. Écran, logo, clavier, terminal, programmes NOVA, lanceur Windows. Le mode automatique reste.
- Ordre : SYS-04, SYS-05, SYS-06, SYS-09, SYS-10, SYS-11, SYS-12, SYS-13, SYS-14. Une exécution GitHub lue après chaque lot.
- SYS-04 maintenant. Fichiers : `kernel/src/machine/`, `kernel/src/trial.rs`, `outils/image.py`, `outils/demarrer.py`, `validation.yml`.
- Test attendu : quatre images provoquent chacune une faute, la trace donne son nom et l'endroit, la machine s'éteint. Images existantes inchangées.
- Prochain geste : table des interruptions et pile de secours dans `kernel/src/machine/processor.rs`.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, INT-01, EVE-01, CI-01.
- PC-A compile sans pouvoir lancer. Après chaque envoi de code : `py -3 outils/validation.py --attendre`.
- Prêts aussi : EVE-04 (exercices à boucles) et NOVA-10 (proposer les fonctions).

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Modèle local pour EVE-02.
- Sur PC-B : installer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
