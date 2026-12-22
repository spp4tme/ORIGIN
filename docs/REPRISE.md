# ORIGIN | Point de reprise

Cible : NOVA-02

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Écrits, compilés, jamais lancés : langage NOVA-0, compilateur, machine virtuelle, noyau qui exécute un `.nvc` (NOVA-02 à NOVA-05, OS-01, OS-02, INT-01). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- Testés sur PC-A, car écrits en Python : contrats et corpus, correcteur d'EVE, constructeur d'image, lanceur, épreuve d'intégration, proposition NOVA-1.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md`, en commençant par le parcours rapide. NOVA-02 est le premier lot à valider, les autres reposent dessus.
- **Sur PC-A** : ne pas empiler d'autre code Rust avant cette validation. Travail possible : découper SYS-01 (interruptions, minuteur, mémoire) sur le papier.

## Réponses attendues d'Anthony

- Proposition NOVA-1 : relire les six points de D-017. Son accord ouvre NOVA-09, une fois NOVA-02 à NOVA-05 validés.
- Cible Rust `x86_64-unknown-uefi` (25,1 Mo) et QEMU (190,0 Mo), sur la machine qui validera le noyau.
- Modèle local pour EVE-02 : choix, source et taille à lui proposer, une fois EVE-01 validé.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
