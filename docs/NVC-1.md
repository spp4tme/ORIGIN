# NVC-1 | Contrat du fichier `.nvc`

Un fichier `.nvc` contient un programme NOVA traduit en instructions simples. Il s'exécute sans le source, sur le PC et dans le noyau. Ce document fait foi pour la version 1 du format, comme [NOVA-0](NOVA-0.md) pour le langage. [NVC-2](NVC-2.md) décrit la version 2, la seule que `nova` écrit désormais. Les deux s'exécutent.

Tous les nombres sont écrits octet de poids faible en premier, sans espace de remplissage.

## Fichier

| À l'octet | Taille | Contenu |
| --- | --- | --- |
| 0 | 4 | Signature `4E 56 43 1A` |
| 4 | 2 | Version du format, `1` |
| 6 | 2 | Réservé, `0` |
| 8 | 4 | C, taille du code en octets |
| 12 | 4 | P, nombre de positions |
| 16 | C | Code |
| 16 + C | 12 × P | Positions |
| 16 + C + 12 × P | 4 | Somme de contrôle |

**Positions.** Une entrée par instruction `ADD`, `SUB` ou `MUL`, dans l'ordre du code. Trois nombres de 4 octets : place de l'instruction dans le code, ligne et colonne de l'opérateur dans le source. Elles servent à situer un débordement.

**Somme de contrôle.** CRC-32 de tous les octets qui précèdent, le même que dans PNG et ZIP. Pour le texte `123456789`, elle vaut `CBF43926`. Elle détecte une corruption accidentelle et sert d'empreinte pour reconnaître un programme. Elle n'arrête pas un fichier fabriqué exprès, d'où les contrôles du code décrits plus bas.

Le fichier ne contient ni date, ni nom de source, ni version d'outil. Le même source donne toujours les mêmes octets.

## Instructions

La machine a une pile d'entiers signés de 64 bits et des variables numérotées à partir de 0.

| Code | Nom | Opérande | Effet |
| --- | --- | --- | --- |
| `01` | `HALT` | - | Termine le programme |
| `10` | `PUSH` | Entier signé, 8 octets | Empile cet entier |
| `11` | `LOAD` | Numéro, 2 octets | Empile la valeur de la variable |
| `12` | `STORE` | Numéro, 2 octets | Dépile une valeur et la range dans la variable |
| `20` | `ADD` | - | Dépile la droite, puis la gauche, empile gauche + droite |
| `21` | `SUB` | - | De même, gauche - droite |
| `22` | `MUL` | - | De même, gauche × droite |
| `30` | `PRINT` | - | Dépile une valeur et l'affiche comme le `print` de NOVA-0 |

Tout autre code est refusé, `00` compris.

Si le résultat exact d'un calcul sort de l'intervalle des entiers de 64 bits, l'exécution s'arrête avec l'erreur N501, à la position associée. Les affichages précédents restent acquis.

**Étapes.** Chaque instruction exécutée compte pour une étape, sauf `HALT`. L'appelant fixe un budget. S'il est épuisé avant une instruction, celle-ci ne s'exécute pas et le programme s'arrête avec l'erreur B301.

## Traduction de NOVA-0

- Un entier devient `PUSH`. Un nom devient `LOAD`.
- Les variables sont numérotées dans l'ordre de leur déclaration.
- `gauche op droite` devient le code de gauche, celui de droite, puis l'instruction de l'opérateur.
- `let` se termine par `STORE`, `print` par `PRINT`, le programme par `HALT`.
- Aucune simplification. Un calcul qui déborde doit déborder à l'exécution, à sa place.

Ces règles ne laissent aucun choix : deux compilateurs corrects produisent les mêmes octets.

## Contrôles avant exécution

Tout le fichier est contrôlé avant la première instruction. La première erreur rencontrée, dans l'ordre ci-dessous, le fait refuser.

1. Signature, sur les octets présents (B101).
2. En-tête complet (B104), version (B102), champ réservé (B103).
3. Bornes de C puis de P (B106).
4. Taille exacte du fichier (B104 s'il est trop court, B105 s'il est trop long).
5. Somme de contrôle (B107).
6. Code, instruction par instruction. Pour chacune, dans cet ordre : code connu (B201), opérande complet (B202), pile suffisante (B203), variable permise (B205), hauteur de pile (B204), position associée (B207).
7. Fin du programme. `HALT` est présent, c'est le dernier octet du code et la pile est vide (B206). Il ne reste aucune position inutilisée (B207).

Une variable est permise dans deux cas. `STORE` écrit la première variable encore vide, dans l'ordre 0, 1, 2, et 1 023 au plus. `LOAD` lit une variable déjà écrite. Une variable NOVA ne change donc jamais de valeur, même dans un fichier fabriqué à la main.

Un fichier accepté ne peut plus échouer que par débordement, par budget épuisé ou parce que la sortie refuse l'écriture.

## Erreurs

L'octet signalé est compté depuis le début du fichier, à partir de 0.

| Code | Situation | Octet signalé |
| --- | --- | --- |
| B101 | Signature absente | 0 |
| B102 | Version inconnue | 4 |
| B103 | Champ réservé non nul | 6 |
| B104 | Fichier tronqué | Taille du fichier |
| B105 | Octets en trop | Premier octet en trop |
| B106 | Borne dépassée | 8 pour C, 12 pour P |
| B107 | Somme de contrôle fausse | Début de la somme |
| B201 | Instruction inconnue | L'instruction |
| B202 | Opérande incomplet | L'instruction |
| B203 | Pile insuffisante | L'instruction |
| B204 | Pile trop haute | L'instruction |
| B205 | Variable interdite | L'instruction |
| B206 | Fin de programme incorrecte | `HALT`, ou la fin du code s'il est absent |
| B207 | Position absente, fausse ou en trop | L'instruction si aucune entrée ne reste, sinon l'entrée fautive |
| B301 | Budget d'étapes épuisé | L'instruction non exécutée |

Une entrée de position est fausse si elle ne désigne pas l'instruction en cours, ou si sa ligne ou sa colonne vaut 0.

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Taille du code | 327 680 octets | Cinq fois la taille maximale d'un source, ce qu'aucun programme NOVA-0 ne dépasse |
| Positions | 32 768 | Un opérateur occupe au moins deux octets du source avec son opérande |
| Pile | 256 valeurs | Le pire programme NOVA-0 en demande 131 |
| Variables | 1 024 | Borne de NOVA-0 |

## Exemple complet

`examples/tours.nova` :

```nova
let tours = 6;
print(tours * 7);
```

Son code, sur 27 octets :

| Place | Octets | Instruction |
| --- | --- | --- |
| 0 | `10 06 00 00 00 00 00 00 00` | `PUSH 6` |
| 9 | `12 00 00` | `STORE 0` |
| 12 | `11 00 00` | `LOAD 0` |
| 15 | `10 07 00 00 00 00 00 00 00` | `PUSH 7` |
| 24 | `22` | `MUL`, ligne 2, colonne 13 |
| 25 | `30` | `PRINT` |
| 26 | `01` | `HALT` |

Le fichier entier, 59 octets, avant la somme de contrôle :

```text
4E 56 43 1A 01 00 00 00 1B 00 00 00 01 00 00 00
10 06 00 00 00 00 00 00 00 12 00 00 11 00 00
10 07 00 00 00 00 00 00 00 22 30 01
18 00 00 00 02 00 00 00 0D 00 00 00
```

Il s'exécute en 6 étapes et affiche `42`.

## Commandes

| Commande | Effet |
| --- | --- |
| `nova compile <source.nova> <sortie.nvc>` | Traduit le source. Le nom de sortie doit finir par `.nvc`, pour ne jamais écraser un source par erreur |
| `nova exec [--budget <étapes>] <fichier.nvc>` | Contrôle le fichier puis l'exécute avec la machine virtuelle |
| `nova dump <fichier.nvc>` | Affiche les instructions d'un fichier accepté |

Un source refusé ne crée ni ne modifie aucun fichier `.nvc`.

Sans `--budget`, `nova exec` accorde dix millions d'étapes. Faute de boucle, aucun fichier de cette version n'en demande autant.

`nova dump` écrit une ligne par instruction : l'octet du fichier où elle commence, son nom avec son opérande, puis la position de l'opérateur pour un calcul. Les colonnes sont séparées par une tabulation. Pour l'exemple précédent :

```text
+16	PUSH 6
+25	STORE 0
+28	LOAD 0
+31	PUSH 7
+40	MUL	2:13
+41	PRINT
+42	HALT
```

Les codes de retour de NOVA-0 restent valables. S'y ajoute `5`, bytecode refusé (B1xx et B2xx). Un débordement ou un budget épuisé rend `4`.

La première ligne d'erreur a la forme `fichier.nvc:+31: erreur[B201]: message`, où `+31` est l'octet signalé. Pour un débordement, c'est `fichier.nvc:2:13: erreur[N501]: message`, avec la ligne et la colonne du source d'origine.

## Corpus de référence

`corpus/nvc-1/` contient deux tables, colonnes séparées par une tabulation. Les octets y sont écrits en hexadécimal, pour rester lisibles et comparables dans Git.

| Table | Colonnes |
| --- | --- |
| `valides.tsv` | `cas` (nom du programme dans `corpus/nova-0`), `etapes` jusqu'à la fin ou l'erreur, `empreinte`, `octets` du fichier |
| `invalides.tsv` | `cas`, `resultat`, `octet` signalé, `octets` du fichier, `intention` |
