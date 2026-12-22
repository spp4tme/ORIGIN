# ORIGIN | Point de reprise

Cible : NOVA-09

## En cours, session S01, PC-A, branche `main`

- But : exécuter NOVA-1 dans l'interpréteur, le compilateur, la machine virtuelle et le noyau.
- Ordre : contrat `docs/NVC-2.md`, témoin et corpus Python, analyse et interpréteur, compilateur et machine virtuelle, comparaisons, noyau, documents.
- Test attendu : aucun écart sur les corpus NOVA-0 et NOVA-1 pour les deux moteurs, puis un programme à boucle identique sur l'hôte et dans le noyau.
- Fait : format NVC-2, témoins `outils/temoin_nova1.py` et `outils/temoin_nvc2.py`, corpus.
- Prochain geste : étendre `crates/nova/src` (jetons, analyse, noms et types, interpréteur). Contrôle : `cargo clippy --all-targets`, puis les tests sur GitHub.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, OS-01, OS-02, INT-01, EVE-01, CI-01.
- PC-A compile sans pouvoir lancer. Après chaque envoi de code : `py -3 outils/validation.py --attendre`.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Modèle local pour EVE-02.
- Sur PC-B : essayer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
