# ORIGIN | Point de reprise

Cible : NOVA-09

## En cours, session S01, PC-A, branche `main`

- But : exécuter NOVA-1 dans l'interpréteur, le compilateur, la machine virtuelle et le noyau.
- Fait et testé : tout le code. [Exécution n°6](https://github.com/spp4tme/ORIGIN/actions/runs/51058797094) réussie, 59 tests, deux comparaisons sans écart, neuf programmes identiques sur l'hôte et dans le noyau.
- Reste : mettre à jour les guides (validation, commandes, README, architecture, démarrage, banc d'EVE), puis clore NOVA-09.
- Prochain geste : `py -3 outils/validation.py --attendre --detail`, relever la durée de `sans-fin` dans le noyau.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, OS-01, OS-02, INT-01, EVE-01, CI-01.
- PC-A compile sans pouvoir lancer. Après chaque envoi de code : `py -3 outils/validation.py --attendre`.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Modèle local pour EVE-02.
- Sur PC-B : essayer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
