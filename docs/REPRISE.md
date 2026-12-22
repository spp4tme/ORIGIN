# ORIGIN | Point de reprise

Cible : SYS-07

## Session S02, PC-B, branche `main`

- Demande d'Anthony : enchaîner seul les lots suivants, en commençant par « Plusieurs programmes ».
- Ordre retenu : SYS-07, SYS-08, SYS-01, NOVA-10, NOVA-11, puis NOVA utilisable hors du système, EVE-04, consolidation, NOVA-12 et NOVA-13.
- PC-B exécute les tests Rust, `nova.exe` et le noyau dans QEMU.

**Fait.** SYS-07 est écrit et réussit sur PC-B : 111 tests, vingt-quatre images, démonstration `taches`, `ORIGIN.cmd --demo`. Preuves au [journal](JOURNAL.md).

**Prochain geste.** Lire l'exécution de GitHub pour cet envoi, `py -3 outils/validation.py --attendre --detail`. Si elle réussit, passer SYS-07 à `VALIDE` et ouvrir SYS-08 : sa fiche, puis les droits « utilisateur » dans `system/src/address_space.rs`.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, SYS-04 à SYS-06, SYS-09 à SYS-14, INT-01, EVE-01, CI-01.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Fiche V-09, ORIGIN OS au vrai clavier : NON TESTÉ.
