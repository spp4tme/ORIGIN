# ORIGIN | Point de reprise

Cible : SYS-05

## En cours, session S01, PC-A, branche `main`

- Demande d'Anthony : un ORIGIN OS utilisable. Écran, logo, clavier, terminal, programmes NOVA, lanceur Windows. Le mode automatique reste.
- Ordre : SYS-04, SYS-05, SYS-06, SYS-09, SYS-10, SYS-11, SYS-12, SYS-13, SYS-14. Une exécution GitHub lue après chaque lot. Fiches et pistes au [registre](TACHES.md).

**Premier geste.** `py -3 outils/validation.py --attendre --detail`, puis :

1. SYS-04, écrit mais résultat non lu. Attendu : `instruction`, `division`, `page` et `pile` donnent FAUTE « comme prévu », les autres images ne changent pas. Si oui, passer SYS-04 à VALIDE et compléter les guides. Sinon, commencer par `kernel/src/machine/processor.rs`.
2. Tranches de la machine virtuelle : 60 tests attendus.
3. Continuer SYS-05 : `kernel/src/machine/clock.rs`, essais `horloge` et `temps` dans `kernel/src/trial.rs`, images dans `outils/image.py`, attentes dans `outils/demarrer.py`.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, INT-01, EVE-01, CI-01.
- PC-A compile sans pouvoir lancer. GitHub exécute.
- Prêts aussi : EVE-04 (exercices à boucles) et NOVA-10 (proposer les fonctions).

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Sur PC-B : installer QEMU pour Windows, voir [la validation](VALIDATION_MAISON.md).
