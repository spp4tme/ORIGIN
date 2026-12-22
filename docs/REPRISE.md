# ORIGIN | Point de reprise

Cible : SYS-04

## Prochain lot, session S01, PC-A, branche `main`

- But : quand le processeur signale une faute dans le noyau, la nommer dans la trace puis s'arrêter proprement.
- Rien n'est commencé. La fiche SYS-04 du [registre](TACHES.md) donne les étapes et la preuve.
- Premier geste : fixer la ligne de trace et le verdict, puis les jouer avec le faux QEMU de `outils/demarrer.py`.
- Prêts aussi, sans dépendance entre eux : EVE-04 (exercices à boucles) et NOVA-10 (proposer les fonctions).

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, INT-01, EVE-01, CI-01.
- Dernière preuve : [exécution n°7](https://github.com/spp4tme/ORIGIN/actions/runs/51059857398), 59 tests, neuf programmes identiques sur l'hôte et dans le noyau.
- PC-A compile sans pouvoir lancer. Après chaque envoi de code : `py -3 outils/validation.py --attendre`.

## À décider par Anthony

- Le prochain lot, si ce n'est pas SYS-04.
- Licence du dépôt, devenu public (D-006).
- Modèle local pour EVE-02.
- Sur PC-B : essayer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
