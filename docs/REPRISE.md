# ORIGIN | Point de reprise

Cible : OS-02

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : contrat NOVA-0, format NVC-1, correcteur d'EVE et constructeur d'image, par des outils Python (`outils/temoin_nova0.py`, `outils/temoin_nvc.py`, `eve/banc.py`, `outils/image.py`).
- Compilé, NON TESTÉ : langage NOVA-0, compilateur vers `.nvc`, machine virtuelle (NOVA-02 à NOVA-05) et noyau minimal (OS-01). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- En cours : `outils/demarrer.py`, lanceur du noyau, à éprouver avec de faux QEMU.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md`, en commençant par le parcours rapide.
- **Sur PC-A** : terminer OS-02, puis INT-01. La cible Rust `x86_64-unknown-uefi` et QEMU manquent, leur téléchargement demande l'accord d'Anthony.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
