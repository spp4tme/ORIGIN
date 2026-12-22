# NOVA-0 | Contrat du langage

Ce document fait foi, complété par [NOVA-1](NOVA-1.md) pour les types, les conditions et les boucles. Un moteur NOVA-0 est correct s'il donne, pour les mêmes octets en entrée, la même sortie et la même erreur que ce qui est décrit ici. En cas de désaccord entre ce contrat et un moteur, l'un des deux a un bug : on tranche, on corrige, on note la décision.

## Exemple

```nova
let tours = 6;
print(tours * 7);
```

Ce programme affiche `42` suivi d'un saut de ligne.

## Fichier source

- Le source est une suite d'octets en UTF-8, 65 536 octets au plus. L'extension habituelle est `.nova`.
- Une marque d'ordre des octets (BOM, `EF BB BF`) au tout début est ignorée et ne compte pas dans les colonnes. PowerShell 5.1 en ajoute souvent une. Ailleurs, c'est un caractère inattendu.
- Une ligne se termine par LF ou par CR LF. Un CR isolé est un caractère inattendu.
- Espace, tabulation et fin de ligne séparent les jetons et n'ont pas d'autre rôle. Une instruction peut occuper plusieurs lignes, une ligne peut contenir plusieurs instructions.

## Jetons

| Jeton | Forme |
| --- | --- |
| Entier | `0`, ou un chiffre de 1 à 9 suivi de chiffres |
| Mot | Une lettre de A à Z, majuscule ou minuscule, ou `_`, puis des lettres, des chiffres ou `_`. 64 caractères au plus |
| Symbole | `+` `-` `*` `(` `)` `=` `;` |

Un mot ou un entier s'étend aussi loin que possible. Un entier va de 0 à 9223372036854775807. Un chiffre suivi sans espace d'une lettre ou de `_`, comme `12abc`, est un entier mal écrit. Un zéro superflu en tête, comme `007`, aussi.

Un mot est soit réservé, soit un nom. Majuscules et minuscules sont distinctes. Mots réservés :

```text
_ break continue else false fn for if import let mut print return struct true while
```

Seuls `let` et `print` servent dans NOVA-0. Les autres sont retenus dès maintenant pour que les versions suivantes puissent leur donner un sens sans casser un programme déjà valide.

## Grammaire

```ebnf
programme   = { instruction } ;
instruction = declaration | affichage ;
declaration = "let" , nom , "=" , expression , ";" ;
affichage   = "print" , "(" , expression , ")" , ";" ;
expression  = terme , { ( "+" | "-" ) , terme } ;
terme       = facteur , { "*" , facteur } ;
facteur     = entier | nom | "(" , expression , ")" ;
```

`*` passe donc avant `+` et `-`, et les opérations de même priorité se font de gauche à droite : `9 - 3 - 2` vaut `(9 - 3) - 2`. Un programme vide est valide et n'affiche rien.

## Noms

- `let nom = expression;` crée une variable. Sa valeur ne change jamais.
- Une variable est visible à partir de l'instruction qui suit sa déclaration. `let a = a + 1;` est donc refusé si `a` n'existe pas encore.
- Déclarer deux fois le même nom est refusé.
- Un programme déclare 1 024 variables au plus.

## Calcul

- Toutes les valeurs sont des entiers signés de 64 bits, de -9223372036854775808 à 9223372036854775807.
- Une opération calcule son opérande gauche, puis son opérande droit, puis son résultat.
- Si le résultat exact d'une opération sort de l'intervalle, c'est une erreur, même si la suite du calcul l'y aurait ramené. Aucun repli silencieux.
- Une variable déclarée mais jamais lue est quand même calculée, donc peut échouer.

## Affichage

`print(expression);` écrit la valeur en décimal, précédée de `-` si elle est négative, puis un seul octet LF (`0A`). Il en va de même sous Windows : aucun CR n'est ajouté.

## Ordre des étapes

1. **Décodage** du fichier.
2. **Jetons**.
3. **Syntaxe**.
4. **Noms**.
5. **Exécution**, instruction par instruction.

Une étape ne commence que si la précédente a réussi sur tout le programme. La première erreur rencontrée, dans l'ordre du source, arrête tout. On ne signale donc qu'une erreur à la fois.

Avant l'étape 5, rien n'est affiché. Si l'étape 5 échoue, les affichages déjà faits restent acquis, l'instruction fautive n'affiche rien et les suivantes ne s'exécutent pas.

## Erreurs

Le premier chiffre du code indique l'étape.

| Code | Situation | Position signalée |
| --- | --- | --- |
| N101 | Source de plus de 65 536 octets | Ligne 1, colonne 1 |
| N102 | Octets qui ne forment pas de l'UTF-8 | Premier octet fautif |
| N201 | Caractère qui n'appartient à aucun jeton | Ce caractère |
| N202 | Entier mal écrit | Début de l'entier |
| N203 | Entier supérieur à 9223372036854775807 | Début de l'entier |
| N204 | Mot de plus de 64 caractères | Début du mot |
| N301 | Instruction attendue : ni `let` ni `print` | Jeton rencontré |
| N302 | Symbole absent parmi `=` `(` `)` `;` | Point d'insertion |
| N303 | Expression attendue | Jeton rencontré |
| N304 | Nom attendu après `let` | Jeton rencontré |
| N305 | Plus de 64 parenthèses ouvertes à la fois | Parenthèse en trop |
| N401 | Nom utilisé sans déclaration antérieure | Ce nom |
| N402 | Nom déjà déclaré | Nom redéclaré |
| N403 | Plus de 1 024 variables | Nom en trop |
| N501 | Résultat hors de l'intervalle des entiers | Opérateur |

Règles de position :

- Lignes et colonnes commencent à 1. Une colonne correspond à un caractère, une tabulation compte pour un.
- Le **point d'insertion** est la colonne qui suit le dernier caractère du jeton précédent. Pour un `;` oublié en fin de ligne, l'erreur montre donc la fin de cette ligne et non la ligne suivante.
- Quand le jeton rencontré est la fin du fichier, la position est aussi le point d'insertion.
- Pour N305, la parenthèse de `print(` ne compte pas.
- Pour un entier qui serait à la fois mal écrit et trop grand, N202 l'emporte.
- Dans une déclaration, on contrôle le nom déclaré (N402, puis N403) avant les noms de l'expression (N401).

Le texte des messages est libre. Seuls le code et la position font partie du contrat.

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Taille du source | 65 536 octets | Mémoire et durée d'analyse bornées, même pour un source produit par une machine |
| Longueur d'un mot | 64 caractères | Diagnostics lisibles |
| Parenthèses imbriquées | 64 | Profondeur d'analyse et de pile connue d'avance, y compris dans le noyau |
| Variables | 1 024 | Mémoire de la VM connue d'avance |

Une version suivante pourra les relever sans invalider un programme existant.

## Commande

```text
nova run <fichier>
```

- La sortie standard ne contient que les affichages du programme.
- Les erreurs vont sur la sortie d'erreur. Pour une erreur du langage, la première ligne a la forme `fichier:ligne:colonne: erreur[CODE]: message`. Un extrait et un conseil peuvent suivre.

| Code de retour | Signification |
| --- | --- |
| 0 | Programme exécuté jusqu'au bout |
| 1 | Source refusé (étapes 1 à 4), rien n'a été affiché |
| 2 | Commande mal utilisée |
| 3 | Lecture du fichier ou écriture de la sortie impossible |
| 4 | Erreur pendant l'exécution (étape 5), les affichages précédents sont conservés |

## Corpus de référence

Le dossier `corpus/nova-0/` contient un fichier `.nova` par cas et la table `attendus.tsv`. Les attentes ont été écrites avant tout moteur. Colonnes séparées par une tabulation :

| Colonne | Contenu |
| --- | --- |
| `cas` | Nom du fichier sans extension |
| `resultat` | `ok` ou le code d'erreur |
| `position` | `ligne:colonne`, ou `-` si le résultat est `ok` |
| `sortie` | Sortie standard exacte, `\n` pour un octet LF, `-` si elle est vide |
| `intention` | Ce que le cas vérifie |

Les cas aux limites de taille et de nombre de variables sont fabriqués par les tests, pour ne pas stocker de gros fichiers.

## Volontairement absent

Signe unaire (`-5` s'écrit `0 - 5`), division, commentaires, textes, booléens, conditions, boucles, fonctions, modification d'une variable, lecture d'une entrée. Toutes ces écritures sont refusées aujourd'hui, ce qui permet de les ajouter plus tard sans changer le sens d'un programme valide. [NOVA-1](NOVA-1.md) en ajoute une partie.
