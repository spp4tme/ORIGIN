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

## Édition moderne face à Rust

### Protocole

- **Ce qui est comparé.** Un exécutable de `nova build` et un programme Rust stable qui fait le même travail, dans `outils/mesures`. NOVA passe lui-même par `rustc` (D-042) : l'écart mesure ce que la traduction ajoute, pas un générateur de code indépendant.
- **Mêmes réglages.** `--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=abort -Cstrip=symbols`, processeur générique, allocateur du système, un seul fil. NOVA contrôle les débordements dans son propre code. La référence reçoit `-Coverflow-checks=on`, et une seconde référence sans contrôle existe pour `rebonds`.
- **Mêmes réponses.** Un troisième programme, en Python et par une autre méthode, donne la réponse attendue. Une seule réponse fausse annule la charge.
- **Durée.** Un processus neuf, du lancement à la fin, entrée et sortie dans des fichiers. Trois graines, dix paires chacune, ordre alterné tiré d'avance, un essai d'échauffement non compté. Aucune valeur retirée.
- **Rapport.** Temps de NOVA sur temps de Rust, paire par paire. Médiane, puis intervalle à 95 % par 5 000 rééchantillonnages des paires. Marge fixée d'avance à 5 % : avantage si tout l'intervalle est sous 0,95, retard s'il est au-dessus de 1,05, parité s'il tient entre les deux, indécis sinon. Les essais d'une même machine ne sont pas indépendants : l'intervalle ne dit rien d'un autre processeur.
- **Placement.** `--placements` recompile le même code avec quatre alignements. L'étendue des rapports obtenus dit ce qui ne vient pas du langage.
- **Banc.** `--banc` compte les instructions et les allocations dans QEMU, les mêmes à chaque essai. Les réels y sont calculés par logiciel, et la référence n'y contrôle pas les débordements : à ne pas comparer aux durées.

```
py -3 outils/mesurer.py --moteur target/release/nova
py -3 outils/mesurer.py --moteur target/release/nova --placements
py -3 outils/latence.py --moteur target/release/nova
py -3 outils/mesurer.py --banc
```

### Résultats, plus grande taille

[Exécution n°11](https://github.com/spp4tme/ORIGIN/actions/runs/52484677475), commit `0055d46`, AMD EPYC 9V74, 4 cœurs, rustc 1.100.1, Windows Server 2025 et Ubuntu 24.04.

| Charge | Système | NOVA | Rust | Rapport, 95 % | Conclusion |
| --- | --- | --- | --- | --- | --- |
| `creneaux`, 400 000 lignes | Windows | 76,9 ms | 59,8 ms | 1,28 [1,28 ; 1,29] | Retard |
| | Linux | 60,3 | 50,6 | 1,19 [1,19 ; 1,20] | Retard |
| `journaux`, 2 900 000 lignes | Windows | 231,3 | 146,3 | 1,58 [1,58 ; 1,59] | Retard |
| | Linux | 221,9 | 129,6 | 1,71 [1,71 ; 1,72] | Retard |
| `rebonds`, 65 536 corps, 600 pas | Windows | 60,3 | 57,3 | 1,05 [1,05 ; 1,06] | Retard, dans l'effet du placement |
| | Linux | 52,4 | 72,4 | 0,72 [0,72 ; 0,73] | Avantage, dans l'effet du placement |

**Ce que vaut `rebonds`.** Le même code, aligné autrement, donne des rapports de 0,88 à 1,42 sous Windows et de 0,73 à 1,04 sous Linux. Sous Linux, la référence passe de 72,5 à 51,2 ms par le seul alignement de ses boucles. Ni l'avantage ni le retard mesurés ne viennent donc du langage : les deux boucles se valent. `creneaux` va de 1,13 à 1,35 et `journaux` de 1,51 à 1,72 : leur retard est réel.
