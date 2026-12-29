# NOVA, édition moderne | Contrat du langage

Un source qui commence par `nova next` suit ce document. Les autres suivent [NOVA-4](NOVA-4.md) et les contrats d'avant, sans aucun changement. Chaque programme de cette page est rejoué par `outils/next.py`, avec la sortie écrite dessous.

```nova
nova next

rounds int : points rate int gives int
    give rounds * rate
end

6 : points 7 : show
```

```text
42
```

Une phrase NOVA part d'une valeur et la suit : `6 : points 7 : show` prend 6, en fait des points à 7 l'un, puis montre le résultat. La règle s'écrit comme on l'emploie.

## Un fichier

- UTF-8, 1 Mio au plus. `//` ouvre un commentaire jusqu'à la fin de la ligne.
- Dans cet ordre : `nova next`, les `bring`, les déclarations (`constant`, `shape`, `choice`, règles), puis les instructions du programme. Un module n'a pas d'instructions.
- Une instruction par ligne. Une ligne continue après une virgule, dans une parenthèse ou un crochet, et quand la suivante commence par `:`. `else` peut commencer la ligne qui suit `valeur when condition`.
- Un bloc se ferme par `end`. L'indentation ne décide de rien, `nova fmt` la remet en place.

## Valeurs et noms

| Écriture | Sens |
| --- | --- |
| `name is e` | Donne un nom à une valeur, qui ne change plus |
| `name int is e` | De même, avec son type |
| `state name is e` | Le nom pourra recevoir une autre valeur |
| `place becomes e` | Change une variable `state`, un de ses champs ou une de ses cases |
| `constant name is e` | Valeur connue à la compilation, visible dans tout le fichier |

Un nom ne peut pas en cacher un autre (N402). Une valeur est copiée quand elle change de nom : changer l'une ne change jamais l'autre.

**Types.** `int` (64 bits), `byte`, `nat16`, `nat32`, `real`, `real32`, `bool`, `text`, `range`, `list of T`, `map of K, V`, `set of T`, `queue of T`, `maybe of T`, `outcome of T, E`, `reading of T`, `stream of T`, `row`, et ceux du programme, dont le nom commence par une majuscule. `T` vient d'un paramètre `any T` dans une règle à types ouverts.

**Textes.** `"été {n + 1}"` contient la valeur du calcul. `\n`, `\t`, `\"`, `\\`, `\{`, `\}` et `\u{...}` y sont permis. `.bytes`, `.chars` et `.length` mesurent un texte, un texte et une collection.

## Calculs

Du plus fort au plus faible : `x.champ`, `x[i]` et `x.length` ; `-x` ; `*`, `/`, `%` ; `+`, `-` ; les comparaisons, `=` et `!=`, qui ne s'enchaînent pas ; `not` ; `and` ; `or` ; `valeur when condition else autre` ; la chaîne `:`.

- Tout se calcule de gauche à droite. `and` et `or` s'arrêtent dès que la réponse est connue.
- Un entier qui dépasse son type arrête le programme (N501), comme une division par zéro (N502) ou une case absente (N503). La division tronque vers zéro. `wrapAdd` et `wrapMultiply` tournent au lieu de s'arrêter.
- Lire et changer la même variable dans un seul calcul est refusé (N419).
- `a to b` comprend `b`, `a until b` ne le comprend pas.

## Chaînes

`valeur : règle a, b` applique une règle, ou une opération du langage. La valeur vient d'abord, les autres après le nom. Une règle sans valeur de départ s'écrit `: nom`, et dans un calcul `(: nom)`.

- La chaîne est ce qu'il y a de plus faible : `2 + 3 : show` montre 5.
- La dernière valeur d'une étape va aussi loin que possible, jusqu'à la prochaine `:`. Il faut des parenthèses avant de comparer, ou d'écrire `and`, `or` ou `when` : `when (n : max 3) > 2`.
- Un résultat dont personne ne fait rien est refusé (N416). `: ignore` le jette.
- Une règle se donne comme action par son nom, `values : keep positive`, ou s'écrit sur place, `values : keep (n gives n > limit)`.

```nova
nova next

amount int : positive gives bool
    give amount > 0
end

values is [3, -4, 0, 7]
values : keep positive : map (n gives n * 2) : sum : show
values : count (n gives n < 1) : show
(values : first : otherwise 0) + 1 : show
```

```text
20
2
4
```

Chaque étape finit avant la suivante. Un exécutable réunit les étapes en un seul parcours si rien ne permet de le voir, et `nova cost` dit où et pourquoi (D-046).

## Règles

```nova
nova next

value any T : clampTo low T, high T gives T
    when value < low
        give low
    else when value > high
        give high
    end
    give value
end

state numbers list of int : double gives nothing
    each state n in numbers
        n becomes n * 2
    end
end

12 : clampTo 0, 10 : show
state all is [1, 2]
all : double
all : show
```

```text
10
[2, 4]
```

- La valeur de départ, les autres, puis `gives` et le type rendu. `gives nothing` ne rend rien.
- `state` devant la première valeur : la règle la change sur place, là où elle se trouve chez l'appelant. Les autres valeurs ne sont que lues.
- Toute fin possible rend une valeur (N408). Une règle peut s'appeler elle-même, 5 000 fois l'une dans l'autre au plus (N505).

## Choisir et répéter

`when`, `else when`, `else` ; `while` ; `each x in e`, avec le rang par `each x, rank in e` et sur place par `each state x in e`. Sur un dictionnaire, `each key, value in e`. `stop` quitte la boucle, `skip` passe à la suite. Changer la collection parcourue ne change pas le parcours.

`inspect` choisit d'après un cas ou une valeur. Tous les cas doivent être traités, sinon `else` (N414).

```nova
nova next

choice Shape
    dot
    disc radius int
    box width int, height int
end

one Shape : area gives int
    inspect one
        case dot
            give 0
        case disc radius
            give 3 * radius * radius
        case box width, height
            give width * height
    end
end

each one in [dot, (disc 2), (box 3, 4)]
    one : area : show
end
inspect 7
    case 1, 2 or 3
        "petit" : show
    case 4 to 9
        "moyen" : show
    else
        "grand" : show
end
```

```text
0
12
12
moyen
```

Un cas s'écrit sans son module. Une variable du même nom le cache. Entre des virgules ou dans un calcul, un cas qui porte une valeur se met entre parenthèses.

## Formes

```nova
nova next

shape Site
    name text
    posts int
end

site is Site at name = "nord", posts = 40
larger is site with posts = site.posts + 5
"{site.name} {site.posts}, puis {larger.posts}" : show
larger : show
```

```text
nord 40, puis 45
Site at name = "nord", posts = 45
```

Tous les champs sont donnés à la création (N413). `with` copie en changeant quelques champs.

## Ce qui peut manquer ou échouer

- `maybe of T` : `some valeur` ou `none`. `outcome of T, E` : `ok valeur` ou `fail raison`. `reading of T` : `number valeur` ou `invalid`.
- `: otherwise autre` donne une valeur de remplacement. `: orFail raison` change une absence en échec. `: failAs (reason gives ...)` change la raison.
- `: try` donne la valeur, ou finit la règle avec le même échec. Dans les instructions du programme, un échec l'arrête (N506).

```nova
nova next

line text : amount gives outcome of int, text
    name is line : before "=" : orFail "« = » attendu" : try
    value is line : after "=" : orFail "« = » attendu" : try
    number is value : trim : natural : orFail "{name : trim} n'est pas un nombre" : try
    give ok number
end

each line in ["postes = 40", "postes : 40", "postes = dix"]
    inspect (line : amount)
        case ok number
            number : show
        case fail reason
            reason : show
    end
end
```

```text
40
« = » attendu
postes n'est pas un nombre
```

## Ce qui doit être vrai

`condition : expect "raison"` arrête le programme si la condition est fausse (N509). La condition est **vérifiée à l'exécution**, à chaque passage, par tous les moteurs qui l'acceptent. Rien n'est prouvé d'avance et aucun contrôle n'est retiré. Au début d'une règle, elle dit ce que la règle demande, avant `give`, ce qu'elle promet, et dans une boucle, ce qui reste vrai. Une erreur que l'utilisateur peut commettre se traite plutôt avec `fail`.

```nova
nova next

total int : shared people int gives int
    people > 0 : expect "au moins une personne"
    state rest is total
    state part is 0
    while rest >= people
        rest becomes rest - people
        part becomes part + 1
        part * people + rest = total : expect "rien ne se perd"
    end
    rest >= 0 and rest < people : expect "le reste est plus petit que le groupe"
    give part
end

17 : shared 5 : show
17 : shared 0 : show
```

```text
3
principal.nova:4:18: erreur[N509]: condition non remplie : au moins une personne
  |
4 |     people > 0 : expect "au moins une personne"
  |                  ^^^^^^
  = conseil : ce que le programme tenait pour vrai ne l'est pas ici, cherchez pourquoi
```

## Collections

`[1, 2]`, `map ["a" = 1]`, `set [1, 2]` et `queue [1, 2]`, comme `show` les montre. `[]`, `map of K, V`, `set of T` et `queue of T` sont vides. Un dictionnaire et un ensemble gardent l'ordre des ajouts. `table[clé]` arrête le programme si la clé manque, `table : get clé` donne un `maybe`. Un type qui contient un réel ne peut pas être une clé.

```nova
nova next

state counts is map of text, int
each word in ("le chat et le chien" : split " ")
    counts[word] becomes (counts : get word : otherwise 0) + 1
end
counts : show
counts : keys : keep (word gives counts[word] = 1) : sorted : joined ", " : show
```

```text
map ["le" = 2, "chat" = 1, "et" = 1, "chien" = 1]
chat, chien, et
```

## Opérations sans module

| Sur | Opérations |
| --- | --- |
| Tout | `show`, `warn` (sortie d'erreur), `text`, `ignore` |
| Condition | `expect raison` |
| Nombres | `min`, `max`, `abs`, `clamp`, `int`, `real`, `real32`, `byte`, `nat16`, `nat32`, `wrapAdd`, `wrapMultiply`, `wrapByte`, `wrapNat16`, `wrapNat32`, `bitAnd`, `bitOr`, `bitXor`, `shiftLeft`, `shiftRight` |
| Réels | `floor`, `ceiling`, `round`, `truncate`, `squareRoot`, `sine`, `cosine`, `isFinite`, `fixed chiffres` |
| Textes | `starts`, `ends`, `contains`, `find`, `before`, `after`, `split`, `trim`, `slice`, `replace`, `repeat`, `upper`, `lower`, `padStart`, `padEnd`, `joined`, `characters`, `codes`, `decimal`, `decimalReal`, `natural`, `utf8`, `isPrintable` |
| Listes | `add`, `insert`, `remove`, `removeLast`, `clear`, `reserve`, `swap`, `slice`, `reversed`, `contains`, `find`, `sorted`, `sortedBy`, `keep`, `map`, `reduce`, `sum`, `count`, `any`, `all`, `first`, `last`, `get`, `copies`, `decodeUtf8`, `decodeCodes` |
| Dictionnaires | `put`, `get`, `has`, `remove`, `keys`, `values`, `clear` |
| Ensembles, files | `add`, `has`, `remove`, `values`, `clear` ; `push`, `pull`, `clear` |

Sans `bring` non plus : `(: console.lines)`, `(: console.rows limite)`, `console.write`, `console.writeError`, `(: program.arguments)`, `code : program.exit`, `(: clock.nanoseconds)`, `ms : clock.sleep`.

## Modules

`bring regles` cherche `regles.nova` à côté du fichier, puis depuis la racine. `bring calculs.vagues` cherche dans un dossier. `bring "page.html" as page` donne le contenu d'un fichier voisin. Ce qui vient d'un module s'écrit avec son nom : `6 : regles.points`, `regles.Site`. Un cycle est refusé (N702).

| Module du langage | Pour |
| --- | --- |
| `nova.files` | Lire, écrire, déplacer, lister. Une lecture a une limite, un déplacement ne remplace rien |
| `nova.net`, `nova.frames` | Connexions sur `127.0.0.1` seulement, messages précédés de leur longueur |
| `nova.http`, `nova.websocket`, `nova.window` | Une fenêtre dans le navigateur, servie par le programme |
| `nova.json`, `nova.csv`, `nova.tables`, `nova.options` | Formats, colonnes alignées, options d'une commande |
| `nova.bytes`, `nova.digest`, `nova.base64` | Nombres dans des octets, `sha256`, `crc32`, texte sûr |

Ils sont écrits en NOVA, dans `nova/src/next/modules`. Chaque règle y est expliquée au-dessus d'elle.

## Commandes et moteurs

| Commande | Effet |
| --- | --- |
| `nova new dossier` | Prépare un programme, un module et de quoi les contrôler, dans un dossier neuf |
| `nova run f.nova valeurs` | Interprète le source. C'est la référence |
| `nova check f.nova`, avec `--json` | Montre toutes les fautes trouvées, sans rien exécuter |
| `nova fmt f.nova` | Affiche le source bien présenté |
| `nova cost f.nova` | Compte les parcours de chaque chaîne |
| `nova build f.nova sortie` | Produit un exécutable de ce système. `rustc` est nécessaire ici, pas là où il s'exécute (D-042) |
| `nova build --count f.nova sortie` | De même, et le programme compte ses copies de textes, montrées à la fin sur la sortie d'erreur |
| `nova compile f.nova f.nvc`, `nova compare f.nova` | Bytecode, et comparaison des deux moteurs |

La machine virtuelle et ORIGIN OS n'acceptent qu'une partie de l'édition : entiers, booléens, textes écrits d'avance, listes d'entiers de longueur connue, boucles et règles. Le reste est refusé à la traduction (N420), jamais exécuté de travers. Fichiers, réseau et collections demandent l'interpréteur ou un exécutable.

**Codes de retour.** 0 réussite, 1 source refusé, 2 commande incorrecte, 3 fichier illisible, 4 faute pendant l'exécution, 5 bytecode refusé, 6 contrôle négatif. `program.exit` choisit de 0 à 255.

## Fautes

Une faute donne le fichier, la ligne, la colonne, ce qui ne va pas et souvent un conseil.

```nova
nova next

rounds int : points rate int gives int
    give rounds * rat
end

6 : points 7 : show
```

```text
principal.nova:4:19: erreur[N401]: nom « rat » inconnu
  |
4 |     give rounds * rat
  |                   ^^^
  = conseil : « rate » existe
```

| Code | Situation |
| --- | --- |
| N201 à N207 | Caractère, nombre, mot ou texte mal écrit |
| N301 à N311 | Instruction incomplète ou mal placée. N311 : opération attendue après `:` |
| N401, N402, N404 à N408 | Nom inconnu, nom déjà pris, valeur qui ne change pas, mauvais type, mauvaise sorte de nom, nombre de valeurs, fin sans `give` |
| N411, N412, N413 | Opération inconnue pour ce type, champ inconnu, champs manquants ou en trop |
| N414, N415 | Cas oublié, cas qui ne sert jamais |
| N416 | Résultat perdu |
| N417, N418 | Type inconnu, type qui se contient lui-même |
| N419 | La même variable est lue et changée dans un calcul |
| N420 | Hors de ce que ce moteur sait faire |
| N421 | Valeur que la compilation ne peut pas connaître |
| N501, N502, N503 | Débordement, division par zéro, case ou clé absente |
| N504, N505 | Valeur, décalage ou longueur hors limites, trop de règles en cours |
| N506, N507, N508 | Échec non traité, entrée illisible, tranche au milieu d'un caractère |
| N509 | Condition de `expect` non remplie |
| N701, N702 | Module introuvable, modules en cercle |
| B301 | Budget d'étapes épuisé, avec `--budget` |

## Ce que l'édition n'a pas

Tâches en parallèle, appel d'une bibliothèque du système, UDP, connexion hors de ce PC, son et souris dans une fenêtre, compilation incrémentale, dépendances téléchargées. Aucun mot n'est réservé pour elles et aucune n'est imitée.
