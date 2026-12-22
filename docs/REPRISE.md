# ORIGIN | Point de reprise

Cible : NOVA-04

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : NOVA-01, contrat, corpus de 79 cas et témoin Python.
- Compilé, NON TESTÉ : NOVA-02 et NOVA-03, tout le langage NOVA-0. PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- Écrit : plan de démarrage du noyau, `docs/DEMARRAGE-OS.md`.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md` dans l'ordre, en commençant par V-01.
- **Sur PC-A** : NOVA-04. Écrire le contrat `docs/NVC-1.md`, puis le témoin Python du format, puis le compilateur. Voir la fiche dans `docs/TACHES.md`.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
