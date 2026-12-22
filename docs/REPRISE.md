# ORIGIN | Point de reprise

Cible : NOVA-05

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : contrat NOVA-0 et format NVC-1, par les témoins Python `outils/temoin_nova0.py` et `outils/temoin_nvc.py`.
- Compilé, NON TESTÉ : langage NOVA-0 et compilateur vers `.nvc` (NOVA-02 à NOVA-04). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- En cours : machine virtuelle dans `crates/nova-vm/src`, commandes `nova exec` et `nova dump`.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md` dans l'ordre, en commençant par V-01.
- **Sur PC-A** : NOVA-05. Écrire `program.rs` (contrôle du fichier) et `machine.rs` (exécution), puis les comparer au corpus. Succès : `cargo test --no-run` et Clippy passent.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
