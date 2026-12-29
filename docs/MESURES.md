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

### Deux révisions et Rust

`--base` ajoute une révision d'avant dans la même session. Celle de `outils/mesures/base.txt` sert par défaut.

- **Deux générateurs séparés.** La base est extraite de Git et construite dans son dossier, `target/revisions`. Les deux révisions compilent le même source NOVA. Avant toute mesure, le soutien que chacune joint à ses programmes est comparé octet par octet à celui de sa révision.
- **Groupes.** Base, encore la base, candidat et Rust, une fois chacun, sur la même entrée. L'ordre suit un carré de Williams : chaque programme a chaque place et suit chaque autre aussi souvent. Trois graines, douze groupes chacune, un échauffement à part.
- **Bruit.** Le rapport de la base à sa copie, mesuré dans les mêmes groupes. Un écart entre révisions ne compte que si tout son intervalle dépasse ce bruit et une marge de 2 % fixée d'avance.
- **Mêmes réponses.** Sortie, sortie d'erreur, code et fichiers laissés, à chaque passage. Une divergence annule la charge. Le candidat doit aussi répondre comme la base à douze entrées incorrectes ou extrêmes.
- **Placement.** Avec `--placements`, un écart qui change de sens est dit « sensible au placement ».
- **Au banc.** `--banc --base` compte instructions et allocations avec les outils de chaque révision. Deux fois la même révision donne exactement les mêmes comptes.

L'intervalle décrit la machine du jour, pas les autres processeurs. `outils/epreuve_mesurer.py` donne au pilote des réponses fausses exprès : il doit les refuser.

```
py -3 outils/mesurer.py --moteur target/release/nova --base
py -3 outils/mesurer.py --banc --base --charge journaux
py -3 outils/epreuve_mesurer.py --moteur target/release/nova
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

### Toutes les charges et la latence

[Exécution n°12](https://github.com/spp4tme/ORIGIN/actions/runs/52487846645), commit `554308e`, mêmes réglages. GitHub a donné d'autres processeurs : Intel Xeon 6973P-C sous Windows, AMD EPYC 9V45 sous Linux. Trente paires par ligne. Mémoire au plus haut, NOVA puis Rust.

| Charge | Système | NOVA | Rust | Rapport, 95 % | Mémoire, Mio | Conclusion |
| --- | --- | --- | --- | --- | --- | --- |
| `journaux`, 2 900 000 lignes | Windows | 224,2 ms | 162,7 ms | 1,37 [1,35 ; 1,38] | 4,0 et 3,9 | Retard |
| | Linux | 165,2 | 95,6 | 1,73 [1,72 ; 1,74] | 2,5 et 2,2 | Retard |
| `rebonds`, 65 536 corps | Windows | 46,1 | 43,3 | 1,06 [1,06 ; 1,08] | 4,8 et 4,6 | Retard faible |
| | Linux | 36,1 | 43,4 | 0,83 [0,83 ; 0,84] | 3,3 et 3,1 | Dans l'effet du placement |
| `parcours`, 1 000 000 valeurs, 200 tours | Windows | 713,7 | 768,6 | 0,93 [0,92 ; 0,94] | 11,2 et 11,2 | Avantage |
| | Linux | 647,1 | 715,1 | 0,91 [0,89 ; 0,92] | 9,8 et 9,6 | Avantage |
| `parcours`, 1 000 valeurs | Linux | 0,86 | 0,71 | 1,21 [1,19 ; 1,23] | 2,3 et 2,2 | Retard : le lancement domine |
| `dictionnaire`, 1 000 000 ajouts | Windows | 150,4 | 143,9 | 1,04 [1,03 ; 1,06] | 40,6 et 37,8 | Indécis |
| | Linux | 115,8 | 162,2 | 0,72 [0,69 ; 0,74] | 25,6 et 34,7 | Avantage |
| `demarrage`, un affichage | Windows | 6,33 | 6,10 | 1,03 [1,03 ; 1,04] | 3,9 et 3,9 | Parité pratique |
| | Linux | 0,71 | 0,60 | 1,17 [1,15 ; 1,19] | 2,3 et 2,1 | Retard, 0,1 ms |

**D'une exécution à l'autre.** GitHub change de processeur, et le classement change avec lui. Rapports à la plus grande taille, Windows puis Linux :

| Charge | n°12, Xeon 6973P-C et EPYC 9V45 | [n°15](https://github.com/spp4tme/ORIGIN/actions/runs/52497144433), EPYC 9V74 et Xeon 6975P-C | [n°16](https://github.com/spp4tme/ORIGIN/actions/runs/52499817935), EPYC 9V45 et 9V74 | Ce qui tient partout |
| --- | --- | --- | --- | --- |
| `creneaux` | non lu | 1,26 et 1,05 | 1,28 et 1,19 | Retard, de 5 à 28 % |
| `journaux` | 1,37 et 1,73 | 1,62 et 1,41 | 1,63 et 1,69 | Retard net |
| `rebonds` | 1,06 et 0,83 | 1,05 et 1,00 | 1,06 et 0,73 | Rien de plus que l'effet du placement |
| `parcours` | 0,93 et 0,91 | 0,92 et 1,02 | 0,87 et 0,93 | De la parité à un avantage de 13 % |
| `dictionnaire` | 1,04 et 0,72 | 0,93 et 1,17 | 0,75 et 0,90 | Rien : le sens change avec le processeur |

- `parcours` et `dictionnaire` n'ont pas été recompilés avec d'autres placements : leur avantage peut en venir en partie. Le code de `parcours` contrôle les débordements des deux côtés.
- **`dictionnaire` ne compare pas les mêmes tables.** Celle de NOVA garde l'ordre des ajouts et emploie un mélange rapide, sans défense contre des clés choisies pour se heurter. Le `HashMap` de Rust a cette défense, et la référence tient l'ordre dans un `Vec` à part.
- **Réunir les étapes.** `parcours`, plus grande taille : 0,56 fois le temps du même programme sans réunion sous Windows, 0,90 sous Linux. Face à une boucle NOVA écrite à la main : 1,01 et 0,90.
- **Construction.** De 0,64 à 1,15 s sous Windows contre 0,22 à 0,55 pour Rust, de 0,43 à 0,78 s contre 0,08 à 0,31 sous Linux. Aucune construction n'est incrémentale. Exécutables : 152 à 173 Kio contre 128 à 145 sous Windows.

Latence du service d'écho natif, un client, une demande à la fois, 5 000 échanges par taille et par service, en µs.

| Octets | Système | NOVA, médiane, p95, p99 | Rust, médiane, p95, p99 | Rapport des médianes, 95 % |
| --- | --- | --- | --- | --- |
| 0 | Windows | 77,8, 108,9, 124,3 | 44,1, 60,5, 72,1 | 1,76 [1,75 ; 1,77] |
| 4 096 | Windows | 77,9, 109,5, 117,6 | 46,3, 63,3, 72,5 | 1,68 [1,68 ; 1,69] |
| 0 | Linux | 38,1, 45,2, 53,3 | 24,7, 27,6, 36,5 | 1,60 [1,58 ; 1,61] |
| 4 096 | Linux | 42,4, 50,5, 59,5 | 26,8, 30,5, 39,3 | 1,56 [1,55 ; 1,57] |

NOVA est en retard pour un client seul. Son service traite tous les clients dans une boucle, et un fil par connexion lui passe ce qui arrive : ce passage est la cause probable, non mesurée à part. La référence Rust répond directement dans le fil de la connexion. Avec huit clients, NOVA répond de 26 600 à 48 800 fois par seconde et Rust de 24 900 à 46 100. Ce débit n'a été mesuré qu'une fois et dépend aussi du client Python.

**Non mesuré.** Un autre PC que ceux de GitHub, le temps de calcul sans le lancement, une mémoire réservée, un cache de construction, `parcours` et `dictionnaire` sous d'autres alignements.
