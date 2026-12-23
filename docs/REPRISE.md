# ORIGIN | Point de reprise

Cible : AUCUNE

## Session S02, PC-B, branche `main`

Priorité fixée par Anthony : prouver qu'un programme NOVA proposé par EVE donne le résultat attendu sur le PC et dans ORIGIN OS, pour plusieurs entrées. INT-03, dans [TACHES](TACHES.md), a construit ce passage et l'a essayé avec un fragment écrit à la main.

**Fait.** `outils/epreuve_eve.py`, contrat [EPREUVE-EVE](EPREUVE-EVE.md), décision D-039. Le témoin de la somme donne 0, 1, 10 et 5050 sur le PC et dans le noyau : `py -3 outils/epreuve_eve.py --moteur target/release/nova.exe`.

**En attente.** La génération locale, EVE-02, dans l'autre copie. Le 23 décembre à 18:26 UTC, elle n'avait déposé que son témoin, `temoin.json`, rejoué sans écart. INT-02 vient ensuite : rejouer ses exports avec la commande donnée dans TACHES, sous INT-03, puis recouper l'empreinte du fragment avec le journal de génération.

**Pendant cette étape.** Une seconde session travaille dans une autre copie, pour la génération (EVE-02). Ne rien écrire dans `eve/`, `evolution/` ni `studio/`. Studio est gelé.

## Situation

- Validés et exécutés : NOVA-01 à NOVA-06, NOVA-08 à NOVA-18, OS-01, OS-02, SYS-01, SYS-04 à SYS-14, INT-01, INT-03, EVE-01, EVE-04, APP-01, DEMO-01, DEMO-02, CI-01.
- Dernière exécution lue de GitHub : n°40, sur `fe9999c`.
- Contrôles du noyau : `py -3 outils/demarrer.py --demarrer`, `py -3 outils/integration.py --moteur target/release/nova.exe`, `py -3 outils/ouvrir.py --essai`.
- PC-A ne lance ni `nova.exe` ni les tests Rust, GitHub les exécute après chaque envoi de code.
- `origin_uefi.py`, à la racine de PC-A, appartient à Anthony et n'est pas dans le dépôt.

## À décider par Anthony

- Licence du dépôt, devenu public (D-006).
- Fiche V-09, ORIGIN OS au vrai clavier, et dossier de démonstration sur un second PC : NON TESTÉ.
