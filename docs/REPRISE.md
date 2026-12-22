# ORIGIN | Point de reprise

Cible : NOVA-01

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Dernier acquis : ORG-01 validé. Environnement relevé, architecture et décisions écrites, dépôt GitHub opérationnel.
- Aucun code NOVA pour l'instant.
- Non testé : rien en attente.
- Blocage : aucun pour NOVA et EVE-01. QEMU manque pour OS-02.

## Premier geste

1. Lire la fiche NOVA-01 de `docs/TACHES.md` et la section 4 de `PROMPT_01_ORIGIN.md`.
2. Écrire `docs/NOVA-0.md`, `examples/tours.nova` et le corpus `corpus/nova-0/` avec ses résultats attendus.
3. Succès : les attentes du corpus concordent avec le contrat, vérification consignée au journal.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
