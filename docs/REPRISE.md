# ORIGIN | Point de reprise

Cible : NOVA-09

## En cours, session S01, PC-A, branche `main`

- But : exécuter NOVA-1 dans l'interpréteur, le compilateur, la machine virtuelle et le noyau.
- Écrit et compilé : tout le code, ses 59 tests, les comparaisons et neuf programmes pour le noyau.
- Non exécuté : aucun de ces tests. GitHub les lance à l'envoi de ce commit.
- Prochain geste : `py -3 outils/validation.py --attendre`, corriger les écarts, puis finir les documents (guide, commandes, README, architecture, banc d'EVE).
- Test attendu : aucun écart sur les corpus NOVA-0 et NOVA-1 pour les deux moteurs, puis les neuf programmes identiques sur l'hôte et dans le noyau.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, OS-01, OS-02, INT-01, EVE-01, CI-01.
- PC-A compile sans pouvoir lancer. Après chaque envoi de code : `py -3 outils/validation.py --attendre`.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Modèle local pour EVE-02.
- Sur PC-B : essayer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
