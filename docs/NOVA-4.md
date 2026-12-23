# NOVA-4 | Contrat du langage

**Statut : en vigueur depuis NOVA-13**, voir D-034 au registre des [décisions](DECISIONS.md). Les deux moteurs et le noyau l'exécutent.

NOVA-4 permet d'écrire un programme en plusieurs fichiers. Tout ce que dit le [contrat NOVA-3](NOVA-3.md) reste vrai, sauf ce que ce document remplace. Un programme sans `import` ne change en rien.

## Exemple

Le fichier principal, `planning.nova` :

```nova
import calculs.vagues;

print(vagues.nombre(30, 4));
```

Un module, `calculs/vagues.nova` :

```nova
// Nombre de vagues, la dernière pouvant être incomplète.
fn nombre(postes: int, simultanes: int) -> int {
    return (postes - 1) / simultanes + 1;
}
```

`nova run planning.nova` affiche `8`, en 12 étapes.

## Fichiers

- Le **fichier principal** est celui que l'on donne à la commande. Un **module** est un fichier importé.
- La **racine** est le dossier du fichier principal. L'option `--root` en nomme un autre.
- `import a.b.c;` désigne le fichier `a/b/c.nova` de la racine. Il en va de même dans un module, quel que soit son dossier : un fichier a donc le même nom partout dans le programme.
- Chaque nom du chemin est un nom NOVA : lettres sans accent, chiffres et `_`. Il n'existe aucune écriture pour remonter d'un dossier, nommer un disque ou une adresse. Rien n'est cherché ailleurs, et rien n'est téléchargé.
- Un module ne contient que des imports et des fonctions. L'importer n'exécute donc rien.

Un fichier n'est lu qu'une fois, même importé par plusieurs autres. Ses fonctions n'existent qu'en un exemplaire.

**La même recherche sur tous les systèmes.** Chaque nom est comparé au contenu du dossier, majuscules comprises, même sous Windows. Deux fichiers ou deux dossiers d'un programme ne peuvent pas différer seulement par leurs majuscules : Linux les distingue, Windows non. Un lien, un dossier à la place d'un fichier ou un fichier illisible sont refusés. Seule la racine elle-même peut passer par un lien.

## Grammaire

Les règles suivantes remplacent celles de NOVA-3. `import` était déjà un mot réservé.

```ebnf
programme = { import } , { fonction } , { instruction } ;
import    = "import" , nom , { "." , nom } , ";" ;
appel     = [ nom , "." ] , nom , "(" , [ expression , { "," , expression } ] , ")" ;
```

Un nom, un point, un nom puis `(` forment un appel. Dans tous les autres cas, un point annonce toujours `bytes`, `chars` ou `length`.

Mots encore réservés et sans rôle : `_` `for` `struct`.

## Noms

- `import calculs.vagues;` donne au module le nom `vagues`, le dernier du chemin, dans ce fichier seulement.
- Ses fonctions s'appellent avec ce nom devant : `vagues.nombre(30, 4)`. On voit ainsi d'où vient chaque fonction, et deux modules peuvent employer les mêmes noms.
- Le nom d'un module se partage avec ceux des fonctions et des variables du fichier : aucun ne peut le reprendre. Importer deux fois le même fichier, ou deux fichiers qui ont le même dernier nom, est donc refusé.
- Un import ne se transmet pas. Pour appeler une fonction, un fichier importe lui-même son module.
- Toutes les fonctions d'un module peuvent être appelées.

## Ce qui ne change pas

Un programme en plusieurs fichiers se comporte exactement comme un seul fichier qui contiendrait toutes ses fonctions. Un import ne coûte aucune étape. Les bornes sont celles du programme entier : 1 024 places, 64 fonctions en cours, 256 valeurs en attente, et **65 536 octets pour tous les fichiers réunis**.

Partout où un contrat précédent parle de l'ordre du source, il faut lire : les fichiers dans l'ordre où ils sont lus, puis l'ordre dans chacun.

## Ordre des contrôles

1. Le fichier principal est lu, puis analysé en entier (N1xx à N3xx).
2. Ses imports sont suivis dans l'ordre. Pour chacun :
   1. la longueur du chemin (N704), puis ses majuscules face aux fichiers et aux dossiers déjà connus (N701) ;
   2. un fichier en cours de lecture forme un cycle (N702), un fichier déjà lu ne l'est pas une seconde fois ;
   3. le nombre de modules (N704), la recherche et la lecture (N701), puis la taille totale (N704) ;
   4. l'analyse du module en entier (N1xx à N3xx), puis l'absence d'instruction (N703) ;
   5. les imports de ce module, de la même façon, avant de passer au suivant.
3. Dans chaque fichier, les noms des modules, puis ceux des fonctions (N402).
4. Les fonctions de chaque fichier, puis les instructions du programme.
5. Les cycles d'appels, puis les limites.

Dans un appel qui nomme un module : ce nom, celui de la fonction, puis comme en NOVA-2.

## Erreurs

Codes ajoutés ou précisés. Les autres gardent leur sens. Une erreur est toujours signalée dans le fichier où elle se trouve, avec sa ligne et sa colonne dans ce fichier.

| Code | Situation | Position signalée |
| --- | --- | --- |
| N304 | Nom attendu, aussi après `import` et après un point du chemin | Jeton rencontré |
| N307 | Mot hors de sa place. S'y ajoute `import` après une fonction, après une instruction ou dans un bloc | Ce mot |
| N401 | Nom inconnu ici, ou fonction absente du module nommé | Ce nom, ou celui de la fonction |
| N402 | Nom déjà pris, par un module, par une fonction ou par une variable visible | Nom redéclaré, ou dernier nom de l'import |
| N406 | Nom employé pour autre chose que ce qu'il est : variable, fonction ou module | Ce nom |
| N701 | Aucun fichier utilisable pour ce module | Premier nom de l'import |
| N702 | Import qui ramène à un fichier dont la lecture n'est pas finie | Premier nom de l'import |
| N703 | Instruction dans un module | Début de la première |
| N704 | Plus de 64 modules, plus de 65 536 octets en tout, ou chemin de plus de 128 octets | Premier nom de l'import |

## Bornes

| Borne | Valeur | Raison |
| --- | --- | --- |
| Modules | 64 | Une chaîne d'imports ne peut donc pas être plus longue |
| Octets de tous les fichiers | 65 536 | Celle d'un seul fichier : aucune borne du bytecode ne change |
| Octets du chemin d'un module, comme `calculs/vagues.nova` | 128 | Avec un message d'erreur, il tient dans une ligne d'ORIGIN OS |

## Compatibilité

Un programme valide en NOVA-3 garde exactement le même résultat, les mêmes étapes et le même bytecode. Aucun refus des corpus précédents ne change.

## Corpus de référence

`corpus/nova-4/` contient un dossier par cas. Le fichier principal s'y appelle toujours `principal.nova`, les autres sont ses modules. Dans `attendus.tsv`, une position dans un module commence par son chemin : `calculs/vagues.nova:3:25`. Le témoin indépendant est `outils/temoin_nova4.py`.

## Toujours absent

Donner un autre nom à un module, n'importer que certaines fonctions, rendre une fonction privée, importer depuis un autre projet ou depuis Internet. Ces écritures sont refusées, ce qui permet de les ajouter sans changer un programme valide.
