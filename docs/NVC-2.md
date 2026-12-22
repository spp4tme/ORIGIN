# NVC-2 | Contrat du fichier `.nvc`, version 2

NVC-2 ajoute au bytecode ce que demande [NOVA-1](NOVA-1.md) : décider, répéter, modifier une variable. Tout ce que dit [NVC-1](NVC-1.md) reste vrai, sauf ce que ce document remplace. Les raisons de ces choix sont dans D-019, au registre des [décisions](DECISIONS.md).

## Fichier

| À l'octet | Taille | Contenu |
| --- | --- | --- |
| 0 | 4 | Signature `4E 56 43 1A` |
| 4 | 2 | Version du format, `2` |
| 6 | 2 | A, nombre d'arrivées |
| 8 | 4 | C, taille du code en octets |
| 12 | 4 | P, nombre de positions |
| 16 | C | Code |
| 16 + C | 12 × P | Positions |
| 16 + C + 12 × P | 6 × A | Arrivées |
| 16 + C + 12 × P + 6 × A | 4 | Somme de contrôle |

**Positions.** Même forme que dans NVC-1. Il y a une entrée par instruction `ADD`, `SUB`, `MUL`, `DIV`, `REM` ou `NEG`, les seules qui peuvent échouer.

**Arrivées.** Une arrivée est un endroit du code où un saut peut mener. Chaque entrée contient deux nombres : la place de l'instruction, sur 4 octets, et la hauteur de la pile à cet endroit, sur 2 octets. Les entrées suivent l'ordre du code, chaque place y figure une seule fois. Un saut désigne son arrivée par son numéro dans la table, à partir de 0.

Grâce à cette table, un seul parcours du code suffit pour prouver que la pile est la même quel que soit le chemin suivi.

## Valeurs

La machine ne connaît que des entiers. `false` est rangé comme 0 et `true` comme 1. Les instructions qui attendent un booléen tiennent toute valeur non nulle pour vraie. Le contrôle des types appartient au langage, il est déjà fait quand le fichier existe.

Une variable peut changer de valeur. Toutes valent 0 au départ.

## Instructions ajoutées

| Code | Nom | Opérande | Effet |
| --- | --- | --- | --- |
| `23` | `DIV` | - | Dépile la droite, puis la gauche, empile gauche / droite, arrondi vers zéro |
| `24` | `REM` | - | De même, reste de la division, du signe de la gauche |
| `25` | `NEG` | - | Dépile une valeur, empile son opposé |
| `28` | `EQ` | - | Dépile la droite, puis la gauche, empile 1 si elles sont égales, sinon 0 |
| `29` | `NE` | - | De même, gauche ≠ droite |
| `2A` | `LT` | - | De même, gauche < droite |
| `2B` | `LE` | - | De même, gauche ≤ droite |
| `2C` | `GT` | - | De même, gauche > droite |
| `2D` | `GE` | - | De même, gauche ≥ droite |
| `2E` | `NOT` | - | Dépile une valeur, empile 1 si elle vaut 0, sinon 0 |
| `31` | `PRINTB` | - | Dépile une valeur, affiche `false` si elle vaut 0, sinon `true` |
| `40` | `JUMP` | Arrivée, 2 octets | Continue à cette arrivée |
| `41` | `JUMPZ` | Arrivée, 2 octets | Dépile une valeur. Si elle vaut 0, continue à cette arrivée |
| `42` | `AND` | Arrivée, 2 octets | Si le sommet de la pile vaut 0, continue à cette arrivée en le gardant. Sinon, le retire |
| `43` | `OR` | Arrivée, 2 octets | Si le sommet de la pile ne vaut pas 0, continue à cette arrivée en le gardant. Sinon, le retire |

`DIV` et `NEG` peuvent déborder (N501). `DIV` et `REM` échouent si la droite vaut 0 (N502). Le reste de la division du plus petit entier par -1 vaut 0.

**Étapes.** Chaque instruction exécutée compte pour une étape, sauf `HALT`. C'est exactement le compte défini par NOVA-1.

## Traduction de NOVA-1

Les règles de NVC-1 restent valables. S'y ajoutent :

- `true` devient `PUSH 1`, `false` devient `PUSH 0`.
- Les variables sont numérotées dans l'ordre de leurs déclarations, tous blocs confondus. Une affectation se termine par le `STORE` de la même variable.
- `-a` devient le code de `a` puis `NEG`, `!a` le code de `a` puis `NOT`.
- `print` se termine par `PRINT` pour un entier, par `PRINTB` pour un booléen.

Les sauts suivent ces modèles. Un nom suivi de `:` marque une arrivée.

| Source | Code |
| --- | --- |
| `a && b` | `a`, `AND fin`, `b`, `fin:` |
| `a \|\| b` | `a`, `OR fin`, `b`, `fin:` |
| `if c { X }` | `c`, `JUMPZ fin`, `X`, `fin:` |
| `if c { X } else { Y }` | `c`, `JUMPZ sinon`, `X`, `JUMP fin`, `sinon:`, `Y`, `fin:` |
| `while c { X }` | `debut:`, `c`, `JUMPZ fin`, `X`, `JUMP debut`, `fin:` |
| `break`, `continue` | `JUMP fin`, `JUMP debut`, pour la boucle la plus proche |

- `else if` est un `else` dont le bloc contient seulement ce `if`.
- Un bloc `else` vide garde son `JUMP`. Le code qui suit un `break` est traduit aussi. Rien n'est simplifié.
- Deux arrivées au même endroit n'en font qu'une.

## Contrôles avant exécution

Ils remplacent la liste de NVC-1. La première erreur rencontrée fait refuser le fichier.

1. Signature, sur les octets présents (B101).
2. En-tête complet (B104), version (B102).
3. Bornes de C puis de P (B106).
4. Taille exacte du fichier (B104 s'il est trop court, B105 s'il est trop long).
5. Somme de contrôle (B107).
6. Code, instruction par instruction. Pour chacune, dans cet ordre : arrivée (B209), code connu (B201), opérande complet (B202), pile suffisante (B203), variable permise (B205), hauteur de pile (B204), saut permis (B208), position associée (B207).
7. Fin du programme. `HALT` est présent, c'est le dernier octet du code et la pile est vide (B206). Il ne reste aucune position (B207), puis aucune arrivée (B209).

Le parcours suit l'ordre du fichier et non celui de l'exécution.

- **Arrivée.** Si la prochaine entrée non utilisée a une place inférieure ou égale à celle de l'instruction, elle doit désigner exactement cette instruction et annoncer la hauteur actuelle de la pile. Elle est alors utilisée.
- **Variable.** `STORE` écrit une variable déjà rencontrée dans le code, ou la première encore jamais rencontrée, dans l'ordre 0, 1, 2, et 1 023 au plus. `LOAD` lit une variable déjà rencontrée.
- **Saut.** L'arrivée existe, et la pile y a la même hauteur qu'au moment de sauter : après avoir dépilé la condition pour `JUMPZ`, en gardant le sommet pour `AND` et `OR`.
- **Après un saut**, le parcours continue avec la hauteur obtenue sans sauter. Il en va de même après `JUMP`, même si rien n'atteint l'instruction suivante.

Un fichier accepté ne peut plus échouer que par débordement, par division par zéro, par budget épuisé ou parce que la sortie refuse l'écriture.

## Erreurs ajoutées ou précisées

| Code | Situation | Octet signalé |
| --- | --- | --- |
| B102 | Version autre que 1 ou 2 | 4 |
| B103 | N'existe plus en version 2, le champ réservé est devenu A | - |
| B208 | Saut vers une arrivée absente ou de hauteur différente | L'instruction |
| B209 | Arrivée fausse ou en trop | L'entrée fautive |

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Taille du code | 327 680 octets | Cinq octets par octet de source au plus, comme dans `1+1+1` |
| Positions | 43 690 | Deux opérateurs pour trois octets de source au plus, comme dans `a--a` |
| Arrivées | 65 535 | Plus grande valeur du champ. Une arrivée vient d'au moins trois octets de source |
| Pile | 256 valeurs | Le pire programme NOVA-1 en demande 132 |
| Variables | 1 024 | Borne de NOVA-1 |

## Exemple complet

`examples/compte-a-rebours.nova` :

```nova
let mut n = 3;
while n > 0 {
    print(n);
    n = n - 1;
}
```

Son code, sur 52 octets :

| Place | Octets | Instruction |
| --- | --- | --- |
| 0 | `10 03 00 00 00 00 00 00 00` | `PUSH 3` |
| 9 | `12 00 00` | `STORE 0` |
| 12 | `11 00 00` | `LOAD 0`, arrivée 0 |
| 15 | `10 00 00 00 00 00 00 00 00` | `PUSH 0` |
| 24 | `2C` | `GT` |
| 25 | `41 01 00` | `JUMPZ`, vers l'arrivée 1 |
| 28 | `11 00 00` | `LOAD 0` |
| 31 | `30` | `PRINT` |
| 32 | `11 00 00` | `LOAD 0` |
| 35 | `10 01 00 00 00 00 00 00 00` | `PUSH 1` |
| 44 | `21` | `SUB`, ligne 4, colonne 11 |
| 45 | `12 00 00` | `STORE 0` |
| 48 | `40 00 00` | `JUMP`, vers l'arrivée 0 |
| 51 | `01` | `HALT`, arrivée 1 |

Le fichier entier, 96 octets, avant la somme de contrôle :

```text
4E 56 43 1A 02 00 02 00 34 00 00 00 01 00 00 00
10 03 00 00 00 00 00 00 00 12 00 00
11 00 00 10 00 00 00 00 00 00 00 00 2C 41 01 00
11 00 00 30
11 00 00 10 01 00 00 00 00 00 00 00 21 12 00 00
40 00 00 01
2C 00 00 00 04 00 00 00 0B 00 00 00
0C 00 00 00 00 00 33 00 00 00 00 00
```

Il affiche `3`, `2` et `1` en 39 étapes : 2 pour la déclaration, 11 pour chacun des trois tours, 4 pour la dernière condition.

## Fichiers de version 1

Un fichier de version 1 reste accepté. Il suit NVC-1 à la lettre : mêmes instructions, mêmes contrôles, même résultat, même nombre d'étapes.

`nova compile` écrit toujours la version 2. Pour un programme NOVA-0, le code et les positions ne changent pas : seules changent la version et la somme de contrôle.

## Commandes

| Commande | Effet |
| --- | --- |
| `nova run [--budget <étapes>] <fichier.nova>` | Exécute un source avec l'interpréteur de référence |
| `nova compile <source.nova> <sortie.nvc>` | Traduit le source |
| `nova exec [--budget <étapes>] <fichier.nvc>` | Contrôle le fichier puis l'exécute avec la machine virtuelle |
| `nova dump <fichier.nvc>` | Affiche les instructions d'un fichier accepté |

Sans `--budget`, `nova run`, `nova exec` et le noyau accordent dix millions d'étapes.

`nova dump` montre un saut avec l'octet du fichier où il mène, le même que dans la première colonne. Pour l'exemple précédent :

```text
+16	PUSH 3
+25	STORE 0
+28	LOAD 0
+31	PUSH 0
+40	GT
+41	JUMPZ +67
+44	LOAD 0
+47	PRINT
+48	LOAD 0
+51	PUSH 1
+60	SUB	4:11
+61	STORE 0
+64	JUMP +28
+67	HALT
```

## Corpus de référence

`corpus/nvc-2/` a la même forme que `corpus/nvc-1/`. Dans `valides.tsv`, un nom de cas qui commence par `nova-0/` désigne un programme de l'ancien corpus. Le corpus `nvc-1` reste valable pour les fichiers de version 1, sauf son cas `version-2` : ce numéro est maintenant connu, le fichier est donc refusé pour sa somme de contrôle (B107). Le témoin indépendant est `outils/temoin_nvc2.py`.
