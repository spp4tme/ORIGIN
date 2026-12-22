# NVC-3 | Contrat du fichier `.nvc`, version 3

**Statut : en vigueur depuis NOVA-11.** Les raisons de ces choix sont dans D-031, au registre des [décisions](DECISIONS.md).

NVC-3 ajoute au bytecode les fonctions de [NOVA-2](NOVA-2.md). Tout ce que dit [NVC-2](NVC-2.md) reste vrai, sauf ce que ce document remplace.

`nova compile` écrit la version 3 seulement si le source contient une fonction. Sinon, il écrit la version 2, avec exactement les mêmes octets qu'avant.

## Fichier

Les 16 premiers octets, le code, les positions et les arrivées gardent leur place. Une table s'ajoute avant la somme de contrôle.

| Dans l'ordre | Taille | Contenu |
| --- | --- | --- |
| En-tête | 16 | Comme NVC-2, avec la version `3` |
| Code | C | Le programme, puis chaque fonction |
| Positions | 12 × P | Comme NVC-2 |
| Arrivées | 6 × A | Comme NVC-2 |
| Nombre de fonctions | 2 | F |
| Fonctions | 12 × F | Une entrée par fonction |
| Somme de contrôle | 4 | Comme NVC-2 |

Le code est découpé en morceaux : d'abord le programme, puis les fonctions dans l'ordre de leur table. Chaque morceau finit par son `HALT`, qui n'apparaît nulle part ailleurs. Une fonction porte le numéro de son entrée, à partir de 0.

| Dans une entrée | Taille | Contenu |
| --- | --- | --- |
| Début | 4 | Place de sa première instruction dans le code |
| Première variable | 2 | Numéro de sa première variable |
| Paramètres | 2 | Nombre de valeurs prises sur la pile |
| Chaîne | 2 | Fonctions en cours au plus, elle comprise |
| Pile | 2 | Valeurs en attente au plus, appels compris |

## Variables

Une fonction n'est jamais deux fois en cours. Ses variables ont donc une place fixe, à elle seule. Les numéros se suivent dans tout le code : ceux du programme, puis ceux de chaque fonction, paramètres d'abord.

Un morceau ne lit et n'écrit que ses propres variables. Toutes valent 0 au départ. Une variable garde ensuite sa valeur jusqu'au `STORE` suivant, même d'un appel à l'autre. Le compilateur n'en dépend jamais : il écrit toujours une variable avant de la lire.

## Instructions ajoutées

| Code | Nom | Opérande | Effet |
| --- | --- | --- | --- |
| `50` | `CALL` | Fonction, 2 octets | Dépile les arguments, le dernier d'abord, et les range dans les paramètres. Continue au début de la fonction |
| `51` | `RETURN` | - | Quitte la fonction et continue après le `CALL`. La valeur restée au sommet de la pile est le résultat |

Chacune compte pour une étape. `HALT` termine le programme, où qu'il soit atteint. Dans une fonction, le compilateur ne le rend jamais atteignable.

Le format ne reprend pas toutes les règles du langage. Un fichier dont une fonction affiche une valeur est accepté : il ne met rien en danger.

## Traduction de NOVA-2

Les règles de NVC-2 restent valables. S'y ajoutent :

- `f(a, b)` devient `a`, `b`, `CALL f`. `return a;` devient `a`, `RETURN`.
- Les fonctions sont rangées par chaîne décroissante, puis dans l'ordre du source. Une fonction vient donc toujours avant celles qu'elle appelle.
- Toutes les fonctions sont traduites, même jamais appelées. Le code qui suit un `return` l'est aussi. Rien n'est simplifié.

## Contrôles avant exécution

Ils complètent la liste de NVC-2. Un seul parcours du code suffit encore, sans mémoire supplémentaire : la table annonce ce que chaque fonction demande, et le parcours vérifie chaque annonce en arrivant à cette fonction.

- **Taille.** Le nombre F doit être présent (B104) et ne pas dépasser sa borne (B106), puis la taille du fichier doit être exacte.
- **Appel.** Dans le programme, toute fonction de la table est permise. Dans une fonction, seulement celles qui la suivent : aucun cycle n'est donc possible (B210). Ce contrôle suit celui de l'opérande et précède celui de la pile.
- **Hauteurs.** Un appel retire ses arguments, puis ajoute à la pile ce que la fonction annonce, et à la chaîne sa propre chaîne. 256 valeurs et 64 fonctions au plus (B204). Il laisse ensuite une valeur.
- **Retour.** `RETURN` n'existe que dans une fonction (B210), avec une seule valeur sur la pile (B203 si elle est vide, B206 s'il en reste). Le parcours continue ensuite avec une pile vide.
- **Saut.** L'arrivée est dans le même morceau (B208).

Un `HALT` termine un morceau. Sont alors contrôlés, dans cet ordre :

1. la pile, qui doit être vide (B206) ;
2. si c'est une fonction, la chaîne et la pile de son entrée, qui doivent être exactement celles trouvées (B211) ;
3. s'il reste une fonction, son entrée : elle désigne l'octet qui suit et la première variable encore libre, et ses paramètres tiennent dans les 1 024 variables (B211) ;
4. sinon, la fin du code (B206), des positions (B207), puis des arrivées (B209).

Une fonction peut servir avant d'avoir été lue. C'est sans danger : si son annonce est fausse, le parcours refuse le fichier en y arrivant, donc avant toute exécution.

## Erreurs ajoutées ou précisées

| Code | Situation | Octet signalé |
| --- | --- | --- |
| B102 | Version autre que 1, 2 ou 3 | 4 |
| B106 | S'y ajoute F | Le champ F |
| B204 | Plus de 256 valeurs en attente, ou plus de 64 fonctions en cours | L'instruction |
| B205 | Variable d'un autre morceau, lue trop tôt ou écrite hors de son tour | L'instruction |
| B206 | Fin de programme ou de fonction incorrecte | L'instruction, ou la fin du code |
| B210 | Appel d'une fonction absente ou qui ne suit pas, `RETURN` dans le programme | L'instruction |
| B211 | Fonction mal décrite | Son entrée |

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Fonctions | 2 978 | 22 octets de source au moins, comme `fn a()->int{return 1;}` |
| Fonctions en cours | 64 | Borne de NOVA-2, 256 octets dans la machine |

Les autres bornes sont celles de NVC-2.

## Exemple complet

```nova
fn double(n: int) -> int {
    return n * 2;
}

print(double(21));
```

Le fichier entier, 75 octets, avant la somme de contrôle :

```text
4E 56 43 1A 03 00 00 00 1D 00 00 00 01 00 00 00
10 15 00 00 00 00 00 00 00 50 00 00 30 01
11 00 00 10 02 00 00 00 00 00 00 00 22 51 01
1A 00 00 00 02 00 00 00 0E 00 00 00
01 00
0E 00 00 00 00 00 01 00 01 00 02 00
```

Vu par `nova dump` :

```text
+16	PUSH 21
+25	CALL 0
+28	PRINT
+29	HALT
fonction 0, paramètres : 1
+30	LOAD 0
+33	PUSH 2
+42	MUL	2:14
+43	RETURN
+44	HALT
```

Il affiche `42` en 7 étapes.

## Fichiers des versions 1 et 2

Ils restent acceptés, avec les mêmes contrôles et le même résultat. `CALL` et `RETURN` y sont des instructions inconnues (B201).

Le corpus `nvc-2` reste valable, sauf son cas `version-3` : ce numéro est maintenant connu. Le fichier est refusé pour son nombre de fonctions (B106, octet 92).

## Corpus de référence

`corpus/nvc-3/` a la même forme que `corpus/nvc-2/`. Son fichier `valides.tsv` contient les programmes valides du corpus `nova-2`. Le témoin indépendant est `outils/temoin_nvc3.py`.
