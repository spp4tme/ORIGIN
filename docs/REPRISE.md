# ORIGIN | Point de reprise

Cible : NOVA-14

## Session S02, PC-B, branche `main`

- Demande d'Anthony : enchaîner seul les lots suivants. Garder les vérifications essentielles, sans campagnes supplémentaires.
- Ordre retenu : EVE-04, consolidation, NOVA-12 et NOVA-13. SYS-07, SYS-08, SYS-01, NOVA-10, NOVA-11 et NOVA-14 sont écrits.
- PC-B exécute les tests Rust, `nova.exe` et le noyau dans QEMU.

**Fait.** `nova call` et le calcul de déploiement ([APPEL](APPEL.md)) : 127 tests Rust, 2 419 appels comparés à une énumération, 0 écart sur PC-B.

**Prochain geste.** Lire GitHub, exécution n°26 : `py -3 outils/validation.py --attendre --detail`. Verte : NOVA-14 passe à `VALIDE`. Ensuite EVE-04 : nouveaux exercices dans `eve/exercices.json`, règles dans `eve/corriges.py`, candidats dans `eve/candidats.tsv`, puis `py -3 eve/banc.py`.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08 à NOVA-11, OS-01, OS-02, SYS-01, SYS-04 à SYS-14, INT-01, EVE-01, CI-01.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Fiche V-09, ORIGIN OS au vrai clavier : NON TESTÉ.
