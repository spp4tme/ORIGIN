# ORIGIN | Mesures

Relevées le 2026-12-23, avec le code de NOVA-13 pour les tailles et les exemples, de DEMO-01 pour le reste. PC-B : Windows 11, Core Ultra 7 255HX, Rust 1.100.0, QEMU 11.2.0 sans accélération. Une valeur sans étendue est une seule observation. « Non mesuré » veut dire que rien ne permet de répondre.

## Système

| Mesure | Valeur | D'où elle vient |
| --- | --- | --- |
| Noyau | 281 088 octets | `py -3 outils/image.py --construire` |
| Exécuteur, commun à toutes les tâches | 30 720 octets | De même. 21 504 avant les textes et les tableaux, 30 208 avant les modules |
| Machine NOVA | 10 536 octets | Somme de ses champs, dans `nova-vm/src/machine.rs` : 1 024 places, 256 valeurs en attente, 64 appels |
| Mémoire d'une tâche | 40 Kio, dix pages | Commande `memory`, pour un programme de 4 Kio au plus |
| Mémoire des tâches au repos, puis avec huit tâches | 0 Kio, puis 320 Kio | Image `taches` |
| Mémoire libre après l'arrêt de toutes les tâches | La même qu'au départ | Image `taches` |
| Vitesse de deux boucles sans fin | 5,3 millions d'étapes par seconde chacune | Image `taches`, GitHub Linux, exécution n°29 |
| Invite revenue, trois tâches dont un bavard | 40 ms | De même |
| Invite revenue, à côté d'une boucle hostile | 32 ms | Image `voisines`, de même |
| Réponse avec huit bavards, dérive après des heures | Non mesuré | |

`py -3 outils/demarrer.py --demarrer taches voisines` rejoue ces images et affiche les trois dernières durées.

## Langage

| Exemple | Source | Bytecode | Étapes | Résultat |
| --- | --- | --- | --- | --- |
| `tours` | 33 octets | 59 octets | 6 | `42` |
| `compte-a-rebours` | 60 | 96 | 39 | `3`, `2`, `1` |
| `somme` | 106 | 130 | 130 010 | `50005000` |
| `fonctions` | 245 | 125 | 20 | `42`, `true` |
| `premiers` | 433 | 298 | 1 292 | Dix nombres premiers, puis `10` |
| `jumeaux` | 517 | 329 | 20 726 | De `3` à `197` |
| `textes` | 347 | 156 | 23 | `été`, ses deux longueurs, une ligne vide, des signes sans effet |
| `durees` | 1 338 | 886 | 339 | `12`, `40`, `20`, puis `-1` sans mesure |
| `vagues` | 1 504 | 802 | 275 | `96`, `false`, `5`, `72`, `true`, `true`, `-1` |
| `planning` | 533, et 1 394 pour son module | 844 | 275 | De même |

La durée d'un appel est dans [APPEL](APPEL.md).

## Compilation

Trois essais chacune, médiane puis étendue.

| | À froid | Relance sans changement |
| --- | --- | --- |
| Commande `nova`, optimisée | 2,1 s, de 1,8 à 2,5 | 0,1 s |
| Noyau et exécuteur | 2,6 s, de 2,4 à 2,7 | 0,2 s, de 0,2 à 0,3 |
