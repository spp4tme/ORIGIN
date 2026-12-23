# TESTER | Vérifier une bibliothèque NOVA avec une suite de cas

**Statut : en vigueur depuis NOVA-16.** Les raisons de ces choix sont dans D-036, au registre des [décisions](DECISIONS.md).

`nova test` appelle les fonctions d'un fichier NOVA avec des valeurs choisies, compare chaque réponse à celle attendue, et montre le premier cas qui échoue.

## Essayer

```powershell
target\release\nova.exe test examples/calculs/deploiement.test
```

La dernière ligne est `23 cas réussis en 643 étapes.`, avec le code 0.

## Écrire une suite

Une suite est un fichier de texte, rangé à côté de son source. Elle ne contient que des appels, leurs réponses et des budgets, jamais une commande à lancer.

```text
// À lancer avec : nova test deploiement.test
source "deploiement.nova";

duree(30, 4, 12) == 96;
tient(30, 4, 12, 90) == false;

// Un calcul peut être attendu en erreur.
duree(9223372036854775807, 1, 2) == error N501;

// Étapes accordées à chacun des cas qui suivent.
budget 20;
vagues(30, 4) == 8;
```

- **`source`** vient en premier. Son chemin part du dossier de la suite et ne peut que descendre, avec des `/`. Les majuscules comptent, et un lien n'est pas suivi. Ce fichier ne contient que des fonctions, comme pour [`nova call`](APPEL.md), et au besoin des imports.
- **Un cas** est un appel, `==`, puis la réponse. La fonction est dans le source. Les valeurs s'écrivent comme dans NOVA : `-5`, `true`, `"Lyon"`, `[12, 19]`. Le plus petit entier est permis.
- **La réponse** est une valeur du type que rend la fonction, ou `error` suivi d'un code : `N501` pour un débordement, `N502` pour une division par zéro, `N503` pour une case absente, `B301` pour un budget épuisé.
- **`budget`** donne les étapes de chaque cas suivant, de 1 à 10 000 000. Sans lui, c'est le maximum, comme pour `nova call`. Un petit budget signale aussi un calcul devenu trop long.
- Un commentaire commence par `//`. Les fins de ligne sont libres.

`false`, `0`, `""` et une erreur sont quatre réponses différentes. Une fonction NOVA finit toujours par une valeur ou par une erreur : un cas ne peut pas rester sans réponse.

## Commande

```text
nova test [--root <dossier>] <suite.test>
```

`--root` donne le dossier des modules du source, comme pour les autres commandes.

La sortie standard reçoit une ligne par cas, dans l'ordre du fichier, puis le bilan. Tous les cas sont exécutés, même après un échec. Le premier échec est ensuite détaillé sur la sortie d'erreur :

```text
réussi  duree(30, 4, 12) == 96
ÉCHEC   tient(30, 4, 12, 90) == true, réponse obtenue : false
1 cas réussi sur 2.
essai.test:4:25: erreur[N804]: true attendu, false obtenu
  |
4 | tient(30, 4, 12, 90) == true;
  |                         ^^^^
```

Si la réponse obtenue est une erreur inattendue, son endroit dans le source est montré aussi.

| Code de retour | Signification |
| --- | --- |
| 0 | Tous les cas ont réussi |
| 1 | Source refusé, comme par `nova call` |
| 2 | Suite mal écrite, ou options mal écrites. Aucun cas n'est exécuté |
| 3 | Suite illisible |
| 6 | Au moins un cas a échoué |

Quand un cas échoue, corriger le calcul. Changer la réponse attendue n'est juste que si la règle elle-même a changé.

## Erreurs d'une suite

Toute la suite est contrôlée avant le premier cas. L'erreur est montrée à sa place dans la suite.

| Code | Situation |
| --- | --- |
| N101, N102, N2xx | Taille, encodage, caractères, nombres et textes, comme dans un source |
| N301 | Ni un cas, ni `budget` |
| N302, N303 | Signe ou valeur manquante |
| N602, N603, N605, N606 | Appel impossible, comme avec `nova call`. N606 vaut aussi pour une réponse d'un autre type que celui de la fonction |
| N801 | `source` absent ou mal placé, chemin qui ne descend pas, fichier introuvable |
| N802 | Aucun cas, ou plus de 1 000 |
| N803 | Budget hors limites, ou code d'erreur qu'une fonction ne peut pas donner |
| N804 | Réponse différente de celle attendue. Seule erreur qui vient après l'exécution |

## Bornes

| Borne | Valeur |
| --- | --- |
| Octets d'une suite | 65 536 |
| Cas | 1 000 |
| Étapes d'un cas | 10 000 000 |

## Épreuve

Les réponses de `examples/calculs/deploiement.test` sont recalculées par `outils/deploiement.py`, sans la formule de la bibliothèque. Une attente fausse serait donc remarquée, même si le calcul se trompait de la même façon.

```powershell
py -3 outils/deploiement.py --moteur target/release/nova.exe
```
