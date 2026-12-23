# NVC-4 | Contrat du fichier `.nvc`, version 4

**Statut : en vigueur depuis NOVA-12.** Les raisons de ces choix sont dans D-033, au registre des [décisions](DECISIONS.md).

NVC-4 ajoute au bytecode les textes et les tableaux de [NOVA-3](NOVA-3.md). Tout ce que dit [NVC-3](NVC-3.md) reste vrai, sauf ce que ce document remplace.

`nova compile` écrit la version 4 seulement si le code emploie une instruction ajoutée ici. Sinon, il écrit la version 3 ou la version 2, avec exactement les mêmes octets qu'avant.

## Fichier

L'en-tête, le code, les positions et les arrivées gardent leur place. Quatre nombres suivent, puis quatre tables.

| Dans l'ordre | Taille | Contenu |
| --- | --- | --- |
| En-tête | 16 | Comme NVC-3, avec la version `4` |
| Code | C | Comme NVC-3 |
| Positions | 12 × P | Comme NVC-3 |
| Arrivées | 6 × A | Comme NVC-3 |
| Nombre de fonctions | 2 | F |
| Nombre de textes | 2 | T |
| Taille des textes | 2 | B, en octets |
| Nombre de tableaux | 2 | N |
| Fonctions | 12 × F | Comme NVC-3 |
| Textes | 4 × T | Une entrée par texte |
| Octets des textes | B | Les textes à la suite, en UTF-8, sans rien entre eux |
| Tableaux | 2 × N | Une entrée par tableau |
| Somme de contrôle | 4 | Comme NVC-3 |

| Dans l'entrée d'un texte | Taille | Contenu |
| --- | --- | --- |
| Fin | 2 | Nombre d'octets de tous les textes, jusqu'à la fin de celui-ci |
| Caractères | 2 | Nombre de caractères Unicode de ce texte |

L'entrée d'un tableau ne contient que sa fin : le nombre de cases de tous les tableaux, jusqu'à la dernière du sien. Un texte et un tableau portent le numéro de leur entrée, à partir de 0. Chacun commence là où finit le précédent.

**Les textes sont rangés dans l'ordre de leurs octets.** Aucun n'est donc écrit deux fois, et deux textes sont égaux exactement quand leurs numéros le sont.

## Valeurs

La machine ne connaît toujours que des entiers. Un texte y est représenté par son numéro, un tableau par le sien. **Une valeur n'est jamais une adresse.** Le numéro est comparé au nombre d'entrées à chaque emploi, l'indice à la longueur donnée par la table. Les bornes de chaque texte et de chaque tableau ont été vérifiées avant l'exécution.

Un fichier fabriqué peut confondre un nombre avec un texte ou un tableau. S'il ne désigne aucune entrée, le programme s'arrête (B302). S'il en désigne une, il la lit ou l'écrit comme le ferait n'importe quelle autre instruction du même fichier. Rien ne sort de la mémoire du programme.

## Cases

Les cases des tableaux occupent la fin des 1 024 places de la machine, les variables leur début. Avec S cases en tout, les variables ont les places 0 à 1 023 - S. La case `c`, comptée tous tableaux confondus, a la place 1 024 - S + `c`. Elles valent 0 au départ, comme les variables.

## Instructions ajoutées

| Code | Nom | Opérande | Effet | Étapes |
| --- | --- | --- | --- | --- |
| `13` | `TEXT` | Texte, 2 octets | Empile son numéro | 1 |
| `14` | `ARRAY` | Tableau, 2 octets | Empile son numéro | 1 |
| `15` | `CELL` | Case, 2 octets | Dépile une valeur et la range dans cette case, comptée tous tableaux confondus | 1 |
| `16` | `FILL` | Tableau, 2 octets | Dépile une valeur, la range dans toutes ses cases, empile son numéro | Une par case, plus une |
| `32` | `PRINTT` | - | Dépile un texte et l'affiche | Une par tranche de 16 octets commencée, une au moins |
| `60` | `GET` | - | Dépile l'indice, puis le tableau, empile la valeur de la case | 1 |
| `61` | `SET` | - | Dépile la valeur, puis l'indice, puis le tableau, range la valeur dans la case | 1 |
| `62` | `LENGTH` | - | Dépile un tableau, empile son nombre de cases | 1 |
| `63` | `BYTES` | - | Dépile un texte, empile son nombre d'octets | 1 |
| `64` | `CHARS` | - | Dépile un texte, empile son nombre de caractères | 1 |

`GET` et `SET` échouent si la case n'existe pas (N503). Elles ont une entrée dans la table des positions, comme `DIV`.

`FILL` et `PRINTT` peuvent s'interrompre entre deux étapes quand le budget ou le tour s'épuise, et reprendre au même endroit. L'affichage a lieu à la dernière étape. Un numéro qui ne désigne rien est signalé à la première.

## Traduction de NOVA-3

Les règles de NVC-3 restent valables. S'y ajoutent :

| Source | Code |
| --- | --- |
| `"été"` | `TEXT n` |
| `[a, b]` | `a`, `CELL c`, `b`, `CELL c+1`, `ARRAY n` |
| `[v; 100]` | `v`, `FILL n` |
| `t[i]` | `t`, `i`, `GET` |
| `t[i] = v;` | `t`, `i`, `v`, `SET` |
| `t.length`, `x.bytes`, `x.chars` | `t` ou `x`, puis `LENGTH`, `BYTES` ou `CHARS` |
| `print(x)` pour un texte | `x`, `PRINTT` |

- Une variable qui contient un texte ou un tableau en contient le numéro. `LOAD`, `STORE`, `CALL` et `RETURN` ne changent pas.
- Les tableaux sont numérotés dans l'ordre du code, au moment où leur crochet ouvrant est traduit. Leurs cases aussi : un tableau écrit dans une case d'un autre a donc les suivantes.
- La position de `GET` et de `SET` est celle du premier jeton de l'indice.

## Contrôles avant exécution

Ils complètent la liste de NVC-3, toujours en un seul parcours et sans mémoire supplémentaire.

- **Taille.** Les quatre nombres doivent être présents (B104). F, T, puis N ne dépassent pas leur borne (B106). La taille du fichier est ensuite exacte.
- **Textes**, après la somme de contrôle, dans l'ordre de la table. Pour chacun (B212) : sa fin ne précède pas celle du texte précédent et ne dépasse pas B, il occupe 256 octets au plus, c'est de l'UTF-8 sans caractère interdit par NOVA-3, le nombre de caractères est exact, et il suit strictement le précédent dans l'ordre des octets. La dernière fin vaut B, ou B vaut 0 s'il n'y a aucun texte (B212).
- **Tableaux**, ensuite. Chaque fin ne précède pas la précédente et ne dépasse pas 1 024 (B213).
- **Numéro.** `TEXT` désigne un texte de la table (B212), `ARRAY` et `FILL` un tableau (B213), `CELL` une case (B213). Ce contrôle suit celui de l'opérande et précède celui de la pile.
- **Variables.** Elles s'arrêtent à la place 1 023 - S, paramètres compris (B205 pour un `STORE`, B211 pour l'entrée d'une fonction).

## Erreurs ajoutées ou précisées

| Code | Situation | Octet signalé |
| --- | --- | --- |
| B102 | Version autre que 1, 2, 3 ou 4 | 4 |
| B106 | S'y ajoutent T et N | Le champ |
| B212 | Texte absent ou mal décrit | L'instruction, l'entrée du texte, ou le champ B |
| B213 | Tableau ou case absents, tableau mal décrit | L'instruction ou l'entrée du tableau |
| B302 | Pendant l'exécution : la valeur ne désigne aucun texte, ou aucun tableau | L'instruction |

B302 a le même code de retour que B301. Le compilateur n'écrit jamais un fichier qui y mène.

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Taille du code | 330 752 octets | Celle de NVC-3, plus les 3 octets de `CELL` pour chacune des 1 024 places |
| Textes | 16 384 | Quatre octets de source au moins, comme `"a",` |
| Taille des textes | 65 535 octets | Un source ne dépasse pas 65 536 octets |
| Tableaux | 16 384 | Quatre octets de source au moins, comme `[a],` |

Les autres bornes sont celles de NVC-3.

## Exemple complet

```nova
let t = [12, 40];
print("Max");
print(t[1]);
```

Le fichier entier, 98 octets, avant la somme de contrôle :

```text
4E 56 43 1A 04 00 00 00 31 00 00 00 01 00 00 00
10 0C 00 00 00 00 00 00 00 15 00 00
10 28 00 00 00 00 00 00 00 15 01 00
14 00 00 12 00 00
13 00 00 32
11 00 00 10 01 00 00 00 00 00 00 00 60 30 01
2E 00 00 00 03 00 00 00 09 00 00 00
00 00 01 00 03 00 01 00
03 00 03 00 4D 61 78
02 00
```

Vu par `nova dump`, qui ajoute le texte ou le nombre de cases :

```text
+16	PUSH 12
+25	CELL 0
+28	PUSH 40
+37	CELL 1
+40	ARRAY 0	cases : 2
+43	STORE 0
+46	TEXT 0	"Max"
+49	PRINTT
+50	LOAD 0
+53	PUSH 1
+62	GET	3:9
+63	PRINT
+64	HALT
```

Il affiche `Max` puis `40`, en 12 étapes.

## Fichiers des versions 1 à 3

Ils restent acceptés, avec les mêmes contrôles et le même résultat. Les instructions ajoutées y sont inconnues (B201).

Le corpus `nvc-3` reste valable, sauf son cas `version-4` : ce numéro est maintenant connu. Lu comme un fichier de version 4, il est trop court (B104, octet 75).

## Corpus de référence

`corpus/nvc-4/` a la même forme que `corpus/nvc-3/`. Son fichier `valides.tsv` contient les programmes valides du corpus `nova-3`. Le témoin indépendant est `outils/temoin_nvc4.py`.
