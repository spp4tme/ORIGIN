# ORIGIN | Point de reprise

Cible : NOVA-02

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Dernier acquis : NOVA-01 validé. Contrat `docs/NOVA-0.md` et corpus de 79 cas, vérifiés par un témoin Python indépendant.
- Aucun moteur Rust pour l'instant.
- Non testé : rien en attente.
- Blocage : aucun pour NOVA et EVE-01. QEMU manque pour OS-02.

## Premier geste

1. Lire la fiche NOVA-02 de `docs/TACHES.md` et `docs/NOVA-0.md`.
2. Créer l'espace de travail Cargo et le paquet `crates/nova`.
3. Succès : `cargo run -p nova -- run <fichier>` affiche 42 pour `print(6 * 7);` et refuse proprement un symbole invalide et un fichier absent.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
