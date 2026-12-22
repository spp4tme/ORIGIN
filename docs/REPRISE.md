# ORIGIN | Point de reprise

Cible : SYS-07

## Session S01, PC-A, branche `main`

- La demande d'Anthony est livrée : un ORIGIN OS utilisable, de SYS-04 à SYS-14. Écran, logo, clavier, terminal, programmes NOVA, lanceur Windows. Le mode automatique reste.
- Pour le voir : double-clic sur `ORIGIN.cmd`. Mode d'emploi : [ORIGIN-OS](ORIGIN-OS.md).

**Premier geste.** Demander à Anthony le résultat de V-09 et la suite voulue, puis passer le lot choisi en `EN_COURS`. Rien n'est commencé.

- SYS-07, proposé : plusieurs programmes à la fois, première marche vers l'isolation. Fiche prête.
- NOVA-10 : proposer les fonctions du langage.
- EVE-04 : exercices à boucles pour EVE.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, SYS-04 à SYS-06, SYS-09 à SYS-14, INT-01, EVE-01, CI-01.
- Contrôles du noyau sur PC-A : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur temoin`, `py -3 outils/ouvrir.py --essai`.
- `nova.exe` et les tests Rust ne tournent pas sur PC-A, GitHub les exécute. Résultat : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine, appartient à Anthony et n'est pas dans le dépôt. `ORIGIN.cmd` et `outils/demarrer.py` le remplacent, sans téléchargement.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
