# ORIGIN | Point de reprise

Cible : OS-01

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : contrat NOVA-0, format NVC-1 et correcteur d'EVE, par des outils Python (`outils/temoin_nova0.py`, `outils/temoin_nvc.py`, `eve/banc.py`).
- Compilé, NON TESTÉ : langage NOVA-0, compilateur vers `.nvc` et machine virtuelle (NOVA-02 à NOVA-05). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- En cours : noyau minimal, constructeur d'image et lanceur, selon `docs/DEMARRAGE-OS.md`.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md`, en commençant par le parcours rapide.
- **Sur PC-A** : OS-01. Constructeur d'image et son vérificateur en Python, testables ici, puis le noyau. La cible Rust `x86_64-unknown-uefi` manque : son téléchargement demande l'accord d'Anthony.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
