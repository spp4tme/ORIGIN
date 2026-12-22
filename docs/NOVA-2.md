# NOVA-2 | Contrat du langage

**Statut : écrit pour NOVA-10**, voir D-031 au registre des [décisions](DECISIONS.md). Aucun moteur ne l'exécute encore : `nova` et le noyau suivent [NOVA-1](NOVA-1.md) jusqu'à NOVA-11.

NOVA-2 ajoute à NOVA-1 les fonctions. Tout ce que dit le [contrat NOVA-1](NOVA-1.md) reste vrai, sauf ce que ce document remplace.

## Exemple

```nova
fn maximum(a: int, b: int) -> int {
    if a > b {
        return a;
    }
    return b;
}

fn depasse(valeur: int, plafond: int) -> bool {
    return valeur > plafond;
}

let charge = maximum(42, 17);
print(charge);
print(depasse(charge, 40));
```

Ce programme affiche `42` puis `true`, en 20 étapes.

## Jetons

Symboles ajoutés :

```text
, : ->
```

`->` est un seul jeton, `- >` en fait deux. `int` et `bool` ne sont pas réservés : ils désignent un type à la place d'un type, et restent des noms permis partout ailleurs.

## Grammaire

Les règles suivantes s'ajoutent à celles de NOVA-1 ou les remplacent.

```ebnf
programme   = { fonction } , { instruction } ;
fonction    = "fn" , nom , "(" , [ parametre , { "," , parametre } ] , ")" , "->" , type , bloc ;
parametre   = nom , ":" , type ;
type        = "int" | "bool" ;
instruction = declaration | affectation | affichage | choix | boucle | saut | retour ;
retour      = "return" , expression , ";" ;
valeur      = entier | "true" | "false" | nom | appel | "(" , expression , ")" ;
appel       = nom , "(" , [ expression , { "," , expression } ] , ")" ;
```

- Les fonctions s'écrivent avant la première instruction. Il n'y en a ni dans un bloc, ni dans une autre fonction.
- `return` n'a de sens que dans une fonction. `print` n'y est pas permis.
- Une virgule sépare deux éléments. Il n'y en a pas après le dernier.
- Un appel est une valeur. Il ne forme pas une instruction à lui seul.

Mots encore réservés et sans rôle : `_` `for` `import` `struct`.

## Fonctions

- Un appel calcule ses arguments de gauche à droite, une fois chacun, puis exécute le corps de la fonction. Le premier `return` atteint termine la fonction et donne la valeur de l'appel.
- Une fonction ne voit que ses paramètres et ses propres variables. Ni les variables du programme, ni celles de la fonction qui l'appelle.
- Un paramètre est fixe. Pour le modifier, on en fait une copie : `let mut reste = n;`.
- Chaque appel a ses propres variables. Rien ne reste d'un appel au suivant.

Une fonction n'affiche rien et ne lit rien d'autre que ses paramètres. Avec les mêmes arguments, elle donne donc toujours le même résultat ou la même erreur.

### Retour garanti

Une fonction doit toujours finir par un `return`. Ce contrôle regarde la forme du programme, sans calculer les conditions :

- `return` garantit le retour ;
- `if` le garantit s'il a un `else` et si toutes ses branches le garantissent ;
- `while` ne le garantit jamais, même avec `while true` ;
- un bloc le garantit si l'une de ses instructions le garantit.

Le code placé après un `return` est permis et contrôlé, mais jamais exécuté.

### Limites

Une fonction ne peut pas s'appeler elle-même, ni directement, ni par d'autres fonctions. Une chaîne d'appels a donc une fin connue d'avance, et la mémoire aussi :

- 64 fonctions au plus sont en cours à la fois. Une fonction est en cours de son appel à son `return`.
- 256 valeurs au plus sont en attente à la fois. Une valeur attend depuis son calcul jusqu'à l'opération, l'appel ou l'instruction qui l'emploie, y compris pendant les appels faits entre-temps.

Ces deux limites se contrôlent avant l'exécution, comme si toutes les parties du programme étaient calculées. La partie gauche de `&&` ou `||` n'attend plus quand la droite commence. Les arguments n'attendent plus quand la fonction commence. Ainsi, dans `1 + f(2, 3 * 4)`, quatre valeurs attendent au moment où `4` est lu, et une seule pendant l'exécution de `f`.

## Noms

- Fonctions et variables partagent les mêmes noms. Le nom d'une fonction est visible partout, y compris avant sa définition. Aucun paramètre et aucune variable ne peut le reprendre.
- Un paramètre est visible dans tout le corps de sa fonction.
- Deux fonctions peuvent employer les mêmes noms de paramètres et de variables, et le programme aussi.
- Les 1 024 déclarations du source comprennent les paramètres, toutes fonctions confondues.

## Types

| Écriture | Attendu | Résultat |
| --- | --- | --- |
| `f(a, b)` | Autant d'arguments que de paramètres, chacun du type annoncé | Le type annoncé après `->` |
| `return` | Le type annoncé après `->` | |

Il n'y a toujours aucune conversion.

## Étapes

S'ajoutent à celles de NOVA-1 :

- chaque appel, après ses arguments ;
- chaque `return`, après son expression.

Recevoir un paramètre n'en coûte aucune. Quand le budget est épuisé, `nova run` montre le `while` en cours le plus intérieur en remontant les appels : une fonction sans boucle, appelée dans une boucle, est donc signalée à cette boucle.

## Ordre des contrôles

L'étape 4, noms et types, se fait maintenant dans cet ordre :

1. les noms des fonctions ;
2. chaque fonction, dans l'ordre du source : ses paramètres, son corps, puis le retour garanti ;
3. les instructions du programme ;
4. les cycles d'appels, puis les limites, dans le même parcours des fonctions et du programme.

Dans un appel : le nom, le contenu de chaque argument de gauche à droite, le nombre d'arguments, puis leurs types de gauche à droite.

## Erreurs

Codes ajoutés ou précisés. Les autres gardent leur sens.

| Code | Situation | Position signalée |
| --- | --- | --- |
| N302 | Symbole absent, `,` `:` et `->` compris | Point d'insertion |
| N303 | Expression attendue, y compris après `return` et après une virgule | Jeton rencontré |
| N304 | Nom attendu, aussi pour une fonction ou un paramètre | Jeton rencontré |
| N305 | Plus de 64 parenthèses ouvertes, celles des appels comprises | Parenthèse en trop |
| N306 | Plus de 64 blocs imbriqués, le corps d'une fonction compris | Accolade en trop |
| N307 | Mot hors de sa place : `break` et `continue` hors d'une boucle, `return` hors d'une fonction, `print` dans une fonction, `fn` après une instruction ou dans un bloc | Ce mot |
| N308 | Type attendu, `int` ou `bool` | Jeton rencontré |
| N401 | Nom inconnu ici. Une fonction ne voit pas les variables du programme | Ce nom |
| N402 | Nom déjà pris, par une fonction ou par une variable visible | Nom redéclaré |
| N403 | Plus de 1 024 déclarations, paramètres compris | Nom en trop |
| N404 | Affectation d'une variable fixe ou d'un paramètre | Nom affecté |
| N405 | Type inattendu. S'y ajoutent un argument et un `return` | Premier jeton de l'argument, ou `return` |
| N406 | Variable appelée comme une fonction, ou fonction employée sans appel | Ce nom |
| N407 | Trop ou trop peu d'arguments | Nom de la fonction appelée |
| N408 | Retour non garanti | Accolade fermante de la fonction |
| N409 | Appel qui peut ramener à la fonction où il est écrit | Nom de la fonction appelée |
| N410 | Plus de 64 fonctions en cours, ou plus de 256 valeurs en attente | Valeur, nom ou fonction appelée qui dépasse |

- N307 est signalée dès le mot lu.
- Une instruction qui commence par un nom reste une affectation : `f(1);` est refusé par N302, juste après `f`.
- Pour N409, un appel placé dans un argument vient avant celui qui le contient. L'appel d'une fonction qui forme un cycle ailleurs n'est pas en faute.
- Pour N410, un appel dépasse si la fonction appelée et celles qu'elle appelle demandent plus que ce qui reste.

## Bornes

Celles de NOVA-1, plus 64 fonctions en cours et 256 valeurs en attente. Une fonction n'est jamais deux fois en cours, donc les 1 024 déclarations bornent aussi les variables vivantes. Le nombre de fonctions n'est limité que par la taille du source.

## Compatibilité

Un programme valide en NOVA-1 garde exactement le même résultat, étapes et erreurs d'exécution comprises. Dans les corpus précédents, deux refus changent :

| Cas | NOVA-1 | NOVA-2 |
| --- | --- | --- |
| `fn-reserve` | N301 | N302, `->` absent |
| `return-reserve` | N301 | N307 |

## Corpus de référence

Le dossier `corpus/nova-2/` a la même forme que les précédents, avec une colonne de plus : le nombre d'étapes d'un programme exécuté. Un nom de cas qui commence par `nova-1/` désigne un fichier de l'ancien corpus dont le résultat change. Le témoin indépendant est `outils/temoin_nova2.py`.

## Toujours absent

Fonction qui s'appelle elle-même, fonction sans résultat ou qui affiche, fonction rangée dans une variable, valeur par défaut, boucle `for`, textes, tableaux, types écrits ailleurs que dans une signature, lecture d'une entrée. Ces écritures sont refusées, ce qui permet de les ajouter sans changer un programme valide.
