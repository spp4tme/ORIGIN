# PRESENTER | Présenter un source NOVA

**Statut : en vigueur depuis NOVA-17.** Les raisons de ces choix sont dans D-037, au registre des [décisions](DECISIONS.md).

`nova fmt` affiche un source avec un retrait et des espaces réguliers. Il ne change que des espaces et des fins de ligne : chaque mot, chaque signe, chaque texte et chaque commentaire reste, dans le même ordre. Le fichier n'est jamais modifié.

## Essayer

```powershell
target\release\nova.exe fmt --check examples/planning.nova
```

Réponse : `examples/planning.nova est déjà bien présenté.`, code 0.

Ce source est juste, mais difficile à relire :

```text
fn double(n:int)->int{return n*2;} // deux fois
let mut n=0;while n<3{n=n+1;
      // un, deux, trois
print( double( n ) );}
```

`nova fmt` affiche :

```nova
fn double(n: int) -> int {
    return n * 2;
} // deux fois
let mut n = 0;
while n < 3 {
    n = n + 1;
    // un, deux, trois
    print(double(n));
}
```

## Commande

```text
nova fmt [--check] <fichier.nova>
```

- Sans option, le source présenté va sur la sortie standard.
- Avec `--check`, rien n'est affiché à la place du source. La réponse dit s'il est déjà présenté ainsi, sinon elle montre la première ligne à revoir.
- Il suffit que la grammaire soit respectée. Une variable inconnue ou un module absent n'empêchent rien, et aucun module n'est lu.

| Code de retour | Signification |
| --- | --- |
| 0 | Source affiché, ou déjà bien présenté |
| 1 | Source refusé, erreurs N1xx à N3xx. Rien n'est affiché sur la sortie standard |
| 2 | Options mal écrites |
| 3 | Fichier illisible |
| 6 | Avec `--check`, présentation à revoir, erreur N901 |

## Garder le résultat

L'écrire dans un autre fichier, le comparer, puis remplacer soi-même l'ancien. Le terminal vide le fichier de sortie avant de lancer `nova` : donner deux fois le même nom effacerait le source.

PowerShell 5.1 réécrit ce qui passe par `>` dans un autre encodage. Il faut donc passer par `cmd` :

```powershell
cmd /c "target\release\nova.exe fmt examples\planning.nova > target\planning-presente.nova"
```

## Règles

- **Lignes.** Chaque import, chaque fonction et chaque instruction commence une ligne. Une accolade ouvrante finit la sienne, une fermante commence la sienne, et `else` la suit. Un bloc sans rien s'écrit `{}`.
- **Retrait.** Quatre espaces par bloc ouvert.
- **Instruction sur plusieurs lignes.** Les coupures choisies sont gardées, avec quatre espaces de plus. Une ligne qui commence par `)` ou `]` revient au niveau de l'instruction. Aucune ligne n'est coupée, même longue.
- **Espaces.** Un de chaque côté d'un opérateur, de `=` et de `->`, un après `,`, `:` et le `;` d'un tableau, un avant `{`. Aucun à l'intérieur des parenthèses et des crochets, avant une ponctuation, autour d'un point, entre une fonction et sa parenthèse, après un signe `-` ou `!`.
- **Lignes vides.** Une seule de suite est gardée. Il n'y en a pas au début, à la fin, après `{` ni avant `}`.
- **Commentaires.** Leur texte n'est jamais touché. Un commentaire seul sur sa ligne y reste, avec le retrait du code voisin. Un commentaire placé après du code y reste, séparé par une espace.
- **Fichier.** Fins de ligne LF, une à la fin, et pas de marque d'ordre.

## Garanties

- Avant d'afficher, `nova` relit son résultat. S'il n'y retrouve pas exactement les mêmes éléments, il s'arrête sans rien afficher.
- Présenter deux fois donne le même texte que présenter une fois.
- Le programme garde ses affichages et ses étapes. Ses erreurs changent seulement de ligne ou de colonne.
- Un source qui dépasserait 65 536 octets une fois présenté est refusé avec N101.

## Épreuve

`outils/presentation.py` présente tous les programmes du corpus, puis des programmes au hasard dont les espaces et les commentaires ont été bousculés. Il compare les éléments, les commentaires, les affichages et les étapes avec le témoin NOVA-4.

```powershell
py -3 outils/presentation.py --moteur target/release/nova.exe
```
