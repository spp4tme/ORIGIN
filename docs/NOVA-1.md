# NOVA-1 | Contrat du langage

**Statut : adopté** par Anthony le 2026-12-22, voir D-017 au registre des [décisions](DECISIONS.md). La commande `nova` et le noyau l'exécutent depuis NOVA-09, avec le format [NVC-2](NVC-2.md).

NOVA-1 ajoute à NOVA-0 de quoi décider et répéter. Tout ce que dit le [contrat NOVA-0](NOVA-0.md) reste vrai, sauf ce que ce document remplace.

## Exemple

```nova
// Somme des multiples de 3 inférieurs à 10.
let mut somme = 0;
let mut n = 1;
while n < 10 {
    if n % 3 == 0 {
        somme = somme + n;
    }
    n = n + 1;
}
print(somme);
```

Ce programme affiche `18`.

## Jetons

Symboles ajoutés :

```text
{ } / % ! < > <= >= == != && ||
```

Un symbole s'étend aussi loin que possible : `<=` est un seul jeton, `< =` en fait deux. Un `&` ou un `|` isolé est un caractère inattendu.

Un **commentaire** va de `//` à la fin de la ligne ou du fichier. Il sépare les jetons comme le ferait un espace. Il accepte tous les caractères, sauf ceux qui peuvent afficher autre chose que ce qui s'exécute :

- les caractères de commande, de U+0000 à U+001F et de U+007F à U+009F, tabulation exceptée ;
- les séparateurs de ligne et les marques de direction, de U+2028 à U+202E et de U+2066 à U+2069.

Une personne relira le code écrit par EVE. Ce qu'elle voit doit être ce qui s'exécute.

## Grammaire

Elle remplace celle de NOVA-0.

```ebnf
programme   = { instruction } ;
instruction = declaration | affectation | affichage | choix | boucle | saut ;
declaration = "let" , [ "mut" ] , nom , "=" , expression , ";" ;
affectation = nom , "=" , expression , ";" ;
affichage   = "print" , "(" , expression , ")" , ";" ;
choix       = "if" , expression , bloc , [ "else" , ( choix | bloc ) ] ;
boucle      = "while" , expression , bloc ;
saut        = ( "break" | "continue" ) , ";" ;
bloc        = "{" , { instruction } , "}" ;

expression  = conjonction , { "||" , conjonction } ;
conjonction = comparaison , { "&&" , comparaison } ;
comparaison = somme , [ ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) , somme ] ;
somme       = terme , { ( "+" | "-" ) , terme } ;
terme       = facteur , { ( "*" | "/" | "%" ) , facteur } ;
facteur     = [ "-" | "!" ] , valeur ;
valeur      = entier | "true" | "false" | nom | "(" , expression , ")" ;
```

- Une comparaison ne s'enchaîne pas. `a < b < c` est refusé, il faut écrire `a < b && b < c`.
- Un seul signe devant une valeur : `--5` est refusé, `-(-5)` est accepté.
- Les accolades sont obligatoires, même pour une seule instruction. Un bloc ne se termine pas par `;` et n'existe pas seul.
- `break` et `continue` n'ont de sens que dans une boucle.

Mots encore réservés et sans rôle : `_` `fn` `for` `import` `return` `struct`.

## Noms

- `let nom = expression;` crée une variable fixe, `let mut nom = expression;` une variable modifiable.
- `nom = expression;` remplace la valeur d'une variable modifiable. L'expression est calculée avant le remplacement.
- Une variable est visible à partir de l'instruction qui suit sa déclaration, jusqu'à la fin du bloc où elle est déclarée.
- Déclarer un nom déjà visible est refusé, même dans un bloc intérieur. Deux blocs séparés peuvent employer le même nom.
- Un source contient 1 024 déclarations au plus, tous blocs confondus.

## Types

Il y a deux types, l'entier et le booléen. Une variable prend le type de sa première valeur et le garde. Aucune conversion n'existe : `1` n'est pas `true`.

| Écriture | Opérandes | Résultat |
| --- | --- | --- |
| `+` `-` `*` `/` `%`, et `-` devant une valeur | Entiers | Entier |
| `<` `<=` `>` `>=` | Entiers | Booléen |
| `==` `!=` | Deux entiers ou deux booléens | Booléen |
| `&&` `\|\|`, et `!` devant une valeur | Booléens | Booléen |

La condition de `if` et de `while` est un booléen. `print` accepte les deux types.

## Calcul

- `/` donne le quotient arrondi vers zéro : `-7 / 2` vaut `-3`.
- `%` donne le reste, avec le signe du nombre divisé : `-7 % 2` vaut `-1`. On a donc toujours `a == (a / b) * b + a % b`.
- Diviser par zéro est une erreur, pour `/` comme pour `%`.
- Diviser le plus petit entier par `-1` sort de l'intervalle, le reste de cette division vaut `0`.
- `-x` est une opération. Elle échoue sur le plus petit entier. Un entier est lu avant son signe : `-9223372036854775808` est refusé, on écrit `-9223372036854775807 - 1`.
- `&&` et `||` ne calculent leur partie droite que si la gauche ne suffit pas. `n != 0 && 10 / n > 1` n'échoue donc jamais.

## Choix et boucles

- `if` calcule sa condition, puis exécute le premier bloc si elle est vraie, ou ce qui suit `else` s'il existe.
- `while` calcule sa condition avant chaque tour et s'arrête dès qu'elle est fausse.
- `break` quitte la boucle la plus proche. `continue` passe tout de suite au calcul suivant de sa condition.
- Une déclaration placée dans une boucle est refaite à chaque tour.

Une boucle sans fin n'est pas une erreur du langage. Celui qui exécute le programme fixe un budget d'étapes.

## Étapes

Tous les moteurs comptent les mêmes étapes. Il y en a une pour :

- chaque entier, booléen ou nom calculé ;
- chaque opérateur, signe compris, après ses opérandes. Pour `&&` et `||`, après la partie gauche ;
- chaque `let`, chaque affectation et chaque `print`, après son expression ;
- chaque condition de `if`, de `else if` et de `while`, une fois calculée ;
- chaque `break` et chaque `continue` ;
- la fin d'un bloc de `while`, qui ramène à la condition ;
- la fin d'un bloc suivi d'un `else`, qui mène après le choix.

Si le budget est épuisé avant une étape, elle n'a pas lieu et le programme s'arrête avec l'erreur B301. Les affichages précédents restent acquis. `nova run` la signale au `while` en cours le plus intérieur, ou en `1:1` hors d'une boucle. Un `while` est en cours dès le calcul de sa première condition.

## Affichage

`print` écrit un booléen sous la forme `true` ou `false`, suivie d'un octet LF.

## Ordre des contrôles

L'étape 4 devient **noms et types**. Elle suit l'ordre du source, y compris dans un code qui ne sera jamais exécuté.

- Dans un calcul, un opérateur est contrôlé après ses opérandes, comme à l'exécution. C'est aussi vrai pour `&&` et `||`.
- Dans une déclaration, le nom d'abord, puis l'expression.
- Dans une affectation, le nom (N401, puis N404), puis l'expression, puis l'accord des types.
- Pour `if` et `while`, la condition, puis son type, puis les blocs.

## Erreurs

Codes ajoutés ou précisés. Les autres gardent le sens donné par NOVA-0.

| Code | Situation | Position signalée |
| --- | --- | --- |
| N201 | S'y ajoutent `&` ou `\|` isolé, et un caractère interdit dans un commentaire | Ce caractère |
| N301 | Instruction attendue. S'y ajoutent `}` et `else` mal placés | Jeton rencontré |
| N302 | Symbole absent, `{` et `}` compris | Point d'insertion |
| N304 | Nom attendu après `let` ou `let mut` | Jeton rencontré |
| N306 | Plus de 64 blocs imbriqués | Accolade en trop |
| N307 | `break` ou `continue` hors d'une boucle | Ce mot |
| N401 | Nom utilisé alors qu'il n'est pas visible | Ce nom |
| N402 | Nom déjà visible | Nom redéclaré |
| N404 | Affectation d'une variable déclarée sans `mut` | Nom affecté |
| N405 | Type inattendu | Élément qui impose le type : opérateur, `if`, `while` ou nom affecté |
| N502 | Division par zéro | Opérateur |
| B301 | Budget d'étapes épuisé | `while` en cours le plus intérieur, sinon `1:1` |

- Une instruction qui commence par un nom est une affectation. Sans `=` juste après, c'est N302.
- À l'intérieur d'un bloc, la fin du fichier est un `}` absent.
- N307 est signalée dès le mot lu, avant un `;` éventuellement absent.

## Bornes

Celles de NOVA-0, plus 64 blocs imbriqués. Une suite de `else if` n'ajoute aucun niveau.

## Compatibilité

Un programme valide en NOVA-0 garde exactement le même résultat, erreurs d'exécution comprises. Dans le corpus NOVA-0, quatre refus changent :

| Cas | NOVA-0 | NOVA-1 |
| --- | --- | --- |
| `division-absente` | N201 | Affiche `42` |
| `moins-unaire` | N303 | Affiche `-5` |
| `mot-reserve-dans-expression` | N303 | Affiche `true` |
| `affectation-sans-let` | N301 | N404 |

## Corpus de référence

Le dossier `corpus/nova-1/` a la même forme que celui de NOVA-0. Un nom de cas qui commence par `nova-0/` désigne un fichier de l'ancien corpus dont le résultat change. Le témoin indépendant est `outils/temoin_nova1.py`.

## Toujours absent

Fonctions, boucle `for`, textes, tableaux, types écrits par le programmeur, affectation abrégée comme `+=`, lecture d'une entrée. Toutes ces écritures sont refusées, ce qui permet de les ajouter sans changer un programme valide.
