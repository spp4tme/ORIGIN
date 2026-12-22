---
name: origin-reprise
description: "Reprendre ORIGIN sur le même dossier après une interruption ou un changement de session et poursuivre le développement."
disable-model-invocation: true
---

# Continuer depuis le disque

Lis `CLAUDE.md` puis exécute les consignes de `PROMPT_02_REPRISE.md` à la racine. Ne relis le grand prompt que pour un lancement incomplet ou une information indispensable absente du dépôt.

Si le prompt de reprise manque, applique ce parcours de secours.

1. Lis la cible de `docs/REPRISE.md`, sa fiche dans `docs/TACHES.md` et la dernière preuve utile dans `docs/JOURNAL.md`.
2. Compare la copie de travail, la branche, les différences préparées, les modifications non préparées et les nouveaux fichiers au dernier état annoncé. Respecte les fichiers de l’utilisateur. Vérifie le contrôle pertinent avant toute conclusion.
3. Répare les seuls écarts de suivi établis par des faits. Si le projet vient juste d’être extrait et qu’il reste à l’étape ORG-01, applique les étapes manquantes de `PROMPT_01_ORIGIN.md`.
4. Continue le lot actif, teste le résultat et laisse la prochaine action exacte. Si un autre processus modifie les mêmes fichiers, évite l’édition concurrente et remonte les chemins en conflit.
