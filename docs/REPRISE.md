# ORIGIN | Point de reprise

Cible : NOVA-11

## Session S02, PC-B, branche `main`

- Demande d'Anthony : enchaîner seul les lots suivants. Garder les vérifications essentielles, sans campagnes supplémentaires.
- Ordre retenu : NOVA-11, puis NOVA utilisable hors du système, EVE-04, consolidation, NOVA-12 et NOVA-13. SYS-07, SYS-08, SYS-01 et NOVA-10 sont faits.
- PC-B exécute les tests Rust, `nova.exe` et le noyau dans QEMU.

**Fait.** Les fonctions de [NOVA-2](NOVA-2.md) s'exécutent partout : interpréteur, compilateur, machine virtuelle, commande et noyau. 125 tests Rust, 28 images et 11 programmes INT-01 réussis sur PC-B, 0 écart face aux deux témoins.

**Prochain geste.** Lire GitHub, exécution n°25 : `py -3 outils/validation.py --attendre --detail`. Verte : NOVA-11 passe à `VALIDE`. Ensuite, `nova call` et `examples/deploiement.nova` (lot NOVA-14, à écrire au registre).

## Situation

- Validés et exécutés : NOVA-01 à NOVA-05, NOVA-08, NOVA-09, OS-01, OS-02, SYS-01, SYS-04 à SYS-14, INT-01, EVE-01, CI-01.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute : `py -3 outils/validation.py --attendre --detail`, après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006). Modèle local pour EVE-02.
- Fiche V-09, ORIGIN OS au vrai clavier : NON TESTÉ.
