# ORIGIN | Point de reprise

Cible : NOVA-03

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : NOVA-01, contrat et corpus de 79 cas.
- Compilé, NON TESTÉ : NOVA-02 (`crates/nova`). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- Écrit : plan de démarrage du noyau, `docs/DEMARRAGE-OS.md`.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md` dans l'ordre, en commençant par V-01.
- **Sur PC-A** : développer NOVA-03, variables et noms, dans `crates/nova/src`. Succès : `cargo test --no-run` et Clippy passent.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
