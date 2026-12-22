# ORIGIN | Journal des résultats

Aucune session de développement enregistrée dans le kit. Ajouter les entrées en bas. Le point de reprise doit permettre de retrouver la dernière preuve utile par date et identifiant.

## Format d’une entrée

- Date UTC et identifiant de session, puis ID de tâche.
- Changement observé et chemins relatifs.
- Terminal, répertoire et commande exacte. Utiliser une ligne par vérification décisive.
- Verdict parmi `RÉUSSI`, `ÉCHEC`, `NON TESTÉ`, `INTERROMPU`. Donner le résultat observé, son code de retour si pertinent et les critères restant à vérifier.
- Prochain geste et cause du blocage éventuel.

Une inspection documentaire peut être décrite sans commande artificielle. Marquer une commande prévue comme non exécutée. Ne jamais coller les secrets, les journaux complets ou un exemple fictif dans l’historique réel.

## Entrées

### 2026-12-22 09:27 UTC | S01 | ORG-01

- **Changement.** Dépôt Git créé sur `main`, relié à GitHub. Kit d'origine committé tel quel (`5fc35e8`) avant toute modification. Ajout de `docs/ARCHITECTURE.md`, `docs/COMMANDES.md`, `.gitignore`, `.gitattributes`. Décisions D-001 à D-007.
- **Environnement.** PC-A, poste de travail, Windows 11, PowerShell 5.1 et Git Bash. Rust 1.100.0 MSVC, Clippy, rustfmt, Python 3.12. Ce n'est pas le PC à RTX 5070 Ti décrit par le prompt. Détail dans `docs/COMMANDES.md`.
- `py -3 outils/relais.py` : RÉUSSI, code 0.
- Compilation, liaison et exécution d'un programme Rust hors projet : RÉUSSI, `42`, code 0. L'éditeur de liens des Build Tools est donc utilisable.
- `git push -u origin main` : RÉUSSI. Dépôt distant vide avant l'envoi, invisible sans authentification.
- **Manquants.** QEMU, distribution WSL, cible Rust sans OS. Sans effet sur NOVA et EVE-01. OS-02 en dépend.
- **Prochain geste.** NOVA-01, écrire `docs/NOVA-0.md` puis le corpus.

### 2026-12-22 09:30 UTC | S01 | ORG-01, correction

- **Changement.** À la demande d'Anthony, retrait de la ligne de co-auteur des deux premiers commits. Seule réécriture d'historique du projet, faite avec son accord sur deux commits que personne d'autre n'avait récupérés.
- `git push --force-with-lease` : RÉUSSI. Arbre final identique avant et après. Aucune mention restante dans `git log`.
- **Repères.** Le commit du kit cité plus haut (`5fc35e8`) est désormais `8419a1d`. ORG-01 est `a5bed1f`.
- **Règle durable.** Inscrite dans `CLAUDE.md` et appliquée par `.claude/settings.json`.

### 2026-12-22 09:34 UTC | S01 | NOVA-01

- **Changement.** `docs/NOVA-0.md`, `examples/tours.nova`, `corpus/nova-0/` (79 programmes et `attendus.tsv`), `outils/temoin_nova0.py`. Décisions D-008 et D-009.
- **Méthode.** Attentes calculées à la main depuis le contrat, puis confrontées au témoin Python. Aucun moteur Rust n'existait.
- `py -3 outils/temoin_nova0.py` (PowerShell, racine) : RÉUSSI, `79 cas, 0 écart(s)`, code 0.
- Contrôle négatif sur une copie faussée, deux attentes modifiées et un fichier orphelin : RÉUSSI, 3 écarts plantés, 3 détectés.
- **Limite.** Cette preuve porte sur le contrat et le corpus, pas sur l'interpréteur.
- **Prochain geste.** NOVA-02, premier calcul par un exécutable Rust.
