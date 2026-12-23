# ORIGIN | Point de reprise

Cible : AUCUNE

## Session S02, PC-B, branche `main`

La liste « Suite retenue le 2026-12-23 », dans [TACHES](TACHES.md), est terminée. Chaque lot est testé sur PC-B et sur GitHub, dernière exécution lue : n°39. Rien n'est en attente dans le dossier.

**Prochain geste.** Fiche V-09 de [VALIDATION_MAISON](VALIDATION_MAISON.md), au vrai clavier : `.\ORIGIN.cmd`, puis `.\ORIGIN.cmd --demo`. Attendu : les réponses du tableau de la fiche, puis de celui de [DEMOS](DEMOS.md). C'est le dernier contrôle que GitHub ne peut pas faire.

**Ensuite, une cible à choisir avec Anthony :**

- NOVA-07 : écrire d'abord le contrat des textes que l'on parcourt et que l'on construit, voir le bilan NOVA-06 dans [TACHES](TACHES.md). Premier fichier : [NOVA-3](NOVA-3.md).
- SYS-02, des fichiers modifiables : dépendances validées, contrat à écrire. Premier fichier : [DEMARRAGE-OS](DEMARRAGE-OS.md).
- EVE-02 : attend le choix d'un modèle local. Premier fichier : [BANC-EVE](BANC-EVE.md).

Avant de commencer : `py -3 outils/validation.py` doit répondre RÉUSSIE. N'ajouter à un commit que les chemins de son lot. Ne rien toucher sous `studio/` sans accord d'Anthony.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-06, NOVA-08 à NOVA-18, OS-01, OS-02, SYS-01, SYS-04 à SYS-14, INT-01, EVE-01, EVE-04, APP-01, DEMO-01, DEMO-02, CI-01.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Fiche V-09, ORIGIN OS au vrai clavier : NON TESTÉ.
