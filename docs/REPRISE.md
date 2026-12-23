# ORIGIN | Point de reprise

Cible : NOVA-17

## Session S02, PC-B, branche `main`

- Demande d'Anthony : enchaîner seul les lots de « Suite retenue le 2026-12-23 », dans [TACHES](TACHES.md). Garder les vérifications essentielles, sans campagnes supplémentaires.
- N'ajouter à un commit que les chemins de son lot. Ne rien toucher sous `studio/`.
- PC-B exécute les tests Rust, `nova.exe` et le noyau dans QEMU.

**Fait.** NOVA-15 validé. NOVA-16, `nova test`, et APP-01, simulateur de maintenance, envoyés : lire l'exécution avec `py -3 outils/validation.py`, puis passer les deux tâches à `VALIDE`.

**En cours.** NOVA-17, `nova fmt`. Contrat à écrire dans `docs/PRESENTER.md`, puis mise en forme dans `nova/src/`, à partir des jetons et des commentaires.

**Prochain geste.** Écrire le contrat. Si un commentaire peut se perdre, laisser la tâche ouverte et passer à NOVA-18.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-06, NOVA-08 à NOVA-14, OS-01, OS-02, SYS-01, SYS-04 à SYS-14, INT-01, EVE-01, CI-01.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Fiche V-09, ORIGIN OS au vrai clavier : NON TESTÉ.
