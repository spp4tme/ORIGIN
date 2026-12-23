# NOVA-3 | Contrat du langage

**Statut : en vigueur depuis NOVA-12**, voir D-033 au registre des [décisions](DECISIONS.md). Les deux moteurs et le noyau l'exécutent.

NOVA-3 ajoute à NOVA-2 les textes et les tableaux. Tout ce que dit le [contrat NOVA-2](NOVA-2.md) reste vrai, sauf ce que ce document remplace.

## Exemple

```nova
fn plus_longue(durees: [int]) -> int {
    let mut trouvee = -1;
    let mut i = 0;
    while i < durees.length {
        if durees[i] > trouvee {
            trouvee = durees[i];
        }
        i = i + 1;
    }
    return trouvee;
}

let durees = [12, 19, 17];
print("Durée la plus longue, en minutes :");
print(plus_longue(durees));
```

Ce programme affiche `Durée la plus longue, en minutes :` puis `19`, en 83 étapes.

## Textes

Un texte s'écrit entre guillemets droits, sur une seule ligne : `"Durée"`. Sa valeur ne change jamais.

- Deux écritures ont un sens particulier : `\"` donne un guillemet, `\\` une barre oblique inverse. Aucune autre n'existe.
- Tout autre caractère se représente lui-même, sauf ceux que les commentaires interdisent déjà, et la tabulation. Un texte ne contient donc aucun caractère de commande, aucune fin de ligne et aucune marque de direction.
- Un texte occupe 256 octets au plus, une fois ses `\"` et `\\` remplacés. `""` est le texte vide.

Un texte a deux longueurs. `"été".bytes` vaut 5, le nombre d'octets de son écriture en UTF-8. `"été".chars` vaut 3, le nombre de caractères Unicode. Un accent écrit comme un caractère séparé compte pour un de plus.

Deux textes sont égaux si tous leurs octets sont les mêmes. `==` et `!=` les comparent, `<` ne le fait pas. On ne peut ni assembler deux textes, ni en extraire une partie.

## Tableaux

Un tableau range des valeurs du même type, `int`, `bool` ou `text`, dans des cases numérotées à partir de 0. Leur nombre est fixé par l'écriture du tableau.

| Écriture | Effet |
| --- | --- |
| `[a, b, c]` | Un tableau de trois cases, calculées et rangées de gauche à droite |
| `[v; 100]` | Cent cases, toutes avec la valeur `v`, calculée une seule fois. Le nombre s'écrit en chiffres |
| `t.length` | Nombre de cases |
| `t[i]` | Valeur de la case `i` |
| `t[i] = v;` | Remplace cette valeur, si `t` est déclaré par `let mut` |

- Lire ou écrire une case qui n'existe pas arrête le programme (N503). `t[-1]` n'existe jamais.
- `[]` est refusé : rien n'indique le type de ses cases. Un tableau vide s'écrit `[0; 0]`, `[false; 0]` ou `[""; 0]`.
- Un tableau ne contient pas de tableau.

**Un tableau entier ne se copie pas.** Il s'écrit entre crochets, après `let` ou à la place d'un argument. Son nom sert à trois choses : lire une case, connaître la longueur, le donner à une fonction. `let b = t;`, `t = u;`, `t == u`, `print(t)` et `return t;` sont refusés. Pour copier un tableau, on recopie ses cases dans une boucle, dont le coût se voit.

**Une fonction reçoit le tableau lui-même.** Un paramètre s'écrit `t: [int]` et accepte toutes les longueurs. Rien n'est copié, et personne ne peut s'en apercevoir : un paramètre est fixe, donc la fonction ne change aucune case. Une fonction ne rend pas de tableau.

## Jetons

Symboles ajoutés :

```text
[ ] .
```

`text` désigne un type à la place d'un type. `bytes`, `chars` et `length` n'ont de rôle qu'après un point. Tous les quatre restent des noms permis partout ailleurs. `1.5` n'est pas un nombre : NOVA n'a que des entiers.

## Grammaire

Les règles suivantes s'ajoutent à celles de NOVA-2 ou les remplacent.

```ebnf
fonction    = "fn" , nom , "(" , [ parametre , { "," , parametre } ] , ")" , "->" , simple , bloc ;
parametre   = nom , ":" , ( simple | "[" , simple , "]" ) ;
simple      = "int" | "bool" | "text" ;
affectation = nom , [ "[" , expression , "]" ] , "=" , expression , ";" ;
valeur      = base , { "[" , expression , "]" | "." , ( "bytes" | "chars" | "length" ) } ;
base        = entier | texte | tableau | "true" | "false" | nom | appel | "(" , expression , ")" ;
tableau     = "[" , expression , ( { "," , expression } | ";" , entier ) , "]" ;
```

- Les crochets et les points passent avant le signe : `-t[0]` est l'opposé de la première case.
- Ils se suivent sans parenthèses : `noms[2].chars`, `[7, 8, 9][i]`.

## Types

| Écriture | Attendu | Résultat |
| --- | --- | --- |
| `==` `!=` | Deux entiers, deux booléens ou deux textes | Booléen |
| `print(…)` | Un entier, un booléen ou un texte | |
| `[a, b]`, `[v; n]` | Des valeurs du même type, `int`, `bool` ou `text` | Tableau de ce type |
| `t[i]` | Un tableau, un entier | Le type des cases |
| `t[i] = v;` | Un tableau, un entier, une valeur du type des cases | |
| `x.bytes`, `x.chars` | Un texte | Entier |
| `t.length` | Un tableau | Entier |

Il n'y a toujours aucune conversion.

## Mémoire

Chaque tableau écrit dans le source a ses propres cases, réservées avant l'exécution. Elles comptent avec les variables : un programme dispose de **1 024 places**, une par déclaration et une par case, toutes fonctions et tous blocs confondus. Un tableau nommé de `n` cases en prend donc `n + 1`. Un programme qui en demande trop est refusé avant de commencer. La mémoire ne peut jamais manquer en cours de route.

- **Qui réserve.** L'analyse du source. Rien n'est réservé pendant l'exécution.
- **Qui remplit.** L'écriture entre crochets, à chaque passage. Dans une boucle, le même tableau reprend les mêmes cases et les remplit à nouveau.
- **Qui rend.** Personne pendant l'exécution, toute la mémoire disparaît avec le programme. Dans ORIGIN OS, les pages d'une tâche sont remises à zéro avant de servir à une autre.

Les textes sont rangés une seule fois chacun, à côté du programme. Ils ne prennent aucune de ces places.

## Étapes

S'ajoutent à celles de NOVA-2 :

- chaque texte calculé, comme un entier ;
- `.bytes`, `.chars`, `.length`, et la lecture d'une case, après ce qu'ils emploient ;
- un tableau entre crochets : une par case, juste après la valeur qu'elle reçoit, plus une pour le tableau ;
- `t[i] = v;` : une pour `t`, puis l'indice, la valeur, et une pour l'écriture ;
- `print` d'un texte : une par tranche de 16 octets commencée, une au moins.

Aucun travail proportionnel à une longueur ne se cache dans une étape. `[0; 500]` en demande 502, afficher 256 octets en demande 16. Comparer deux textes n'en demande qu'une, car un même texte n'est rangé qu'une fois : il suffit de comparer leurs places.

Si le budget s'épuise pendant l'affichage d'un texte, rien n'en est affiché.

## Affichage

`print` écrit les octets du texte, puis un octet LF. Un texte est toujours une seule ligne et ne contient aucun ordre pour le terminal : il ne peut ni changer une couleur, ni déplacer le curseur, ni effacer.

Dans ORIGIN OS, un texte de programme garde la couleur ordinaire. Le nom d'une tâche, l'invite et les messages du système ont la leur, qu'un programme ne peut pas prendre. Un caractère absent de la police y devient un cadre vide. L'espace insécable en fait partie.

## Ordre des contrôles

**Jetons.** Un texte est lu de gauche à droite. Sa longueur est contrôlée à la fin, après son guillemet fermant.

**Noms et types.**

- Un tableau entre crochets : ses places, puis chaque case de gauche à droite, son contenu puis son type.
- `v[i]` : ce qui précède le crochet, le contenu de l'indice, puis qu'il s'agit d'un tableau, puis le type de l'indice.
- `v.length` et les deux autres : ce qui précède le point, puis son type.
- `t[i] = v;` : le nom (N401 ou N406, N404, puis N405 si ce n'est pas un tableau), le contenu de l'indice, son type, le contenu de la valeur, puis l'accord des types.

**Exécution.** Dans `t[i] = v;`, l'indice est calculé, puis la valeur, et la case est cherchée en dernier.

## Erreurs

Codes ajoutés ou précisés. Les autres gardent leur sens.

| Code | Situation | Position signalée |
| --- | --- | --- |
| N201 | Caractère inconnu, ou interdit dans un commentaire ou un texte. Un texte n'admet pas la tabulation | Ce caractère |
| N205 | Texte sans guillemet fermant sur sa ligne | Son guillemet ouvrant |
| N206 | Dans un texte, `\` suivi d'autre chose que `"` ou `\` | Cette barre |
| N207 | Texte de plus de 256 octets | Son guillemet ouvrant |
| N302 | Symbole absent, `]` compris | Point d'insertion |
| N303 | Expression attendue, y compris après `[` | Jeton rencontré |
| N305 | Plus de 64 parenthèses et crochets ouverts, hors d'un type | Celui en trop |
| N308 | Type attendu : `int`, `bool`, `text`, ou l'un d'eux entre crochets pour un paramètre | Jeton rencontré |
| N309 | Après un point, autre chose que `bytes`, `chars` ou `length` | Jeton rencontré |
| N310 | Nombre de cases attendu, écrit en chiffres | Jeton rencontré |
| N403 | Plus de 1 024 places | Nom en trop, ou crochet ouvrant du tableau en trop |
| N404 | Affectation d'une variable fixe, d'un paramètre ou de l'une de leurs cases | Nom affecté |
| N405 | Type inattendu | Voir la table ci-dessous, puis celle de NOVA-2 |
| N503 | Case qui n'existe pas | Premier jeton de l'indice |

Un N405 est signalé :

| Situation | Position |
| --- | --- |
| Case d'un type différent de la première, ou qui est un tableau | Premier jeton de cette case |
| Crochet après autre chose qu'un tableau | Ce crochet |
| Indice qui n'est pas un entier | Premier jeton de l'indice |
| `bytes`, `chars` ou `length` sur une valeur d'un autre type | Ce mot |
| `let b = t;` où `t` est un tableau déjà nommé | Nom déclaré |
| `t = u;`, `t[i] = v;` avec une valeur du mauvais type, ou si `t` n'est pas un tableau | Nom affecté |
| Tableau comparé, affiché ou rendu | Opérateur, `print` ou `return` |

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Octets d'un texte | 256 | Une ligne pour le service d'affichage d'ORIGIN OS |
| Places | 1 024 | Celles de NOVA-0, partagées avec les cases |

Les autres bornes sont celles de NOVA-2. Un tableau nommé a donc 1 023 cases au plus.

## Compatibilité

Un programme valide en NOVA-2 garde exactement le même résultat, étapes et erreurs d'exécution comprises. Aucun refus des corpus précédents ne change.

## Corpus de référence

`corpus/nova-3/` a la même forme que `corpus/nova-2/`. Dans la colonne `sortie`, `\n` marque une fin de ligne et `\\` une barre oblique inverse. Le témoin indépendant est `outils/temoin_nova3.py`.

## Toujours absent

Assembler ou découper des textes, comparer leur ordre, lire un caractère, convertir un nombre en texte, copier un tableau d'un coup, le rendre, en changer la longueur, tableaux de tableaux, boucle `for`, lecture d'une entrée. Ces écritures sont refusées, ce qui permet de les ajouter sans changer un programme valide.
