# Banc d'EVE | Contrat d'évaluation

Le banc dit si un fragment de programme NOVA résout un exercice. Il ne fait confiance ni au fragment, ni à son auteur. Il est éprouvé avec des candidats écrits à la main. **Aucune IA n'y est encore branchée.**

## Exercice

| Partie | Fichier | Montrée au candidat |
| --- | --- | --- |
| Consigne, entrées et leurs bornes, limites, exemples | `eve/exercices.json` | oui |
| Règle de calcul et pièges | `eve/corriges.py` | non |
| Autres cas réservés | Aucun, ils sont préparés à chaque correction | non |

La règle est écrite en Python, sans NOVA. Les exemples sont calculés à la main. Le banc vérifie que les deux concordent.

`py -3 eve/banc.py --enonce points-par-tour` affiche exactement ce que reçoit un candidat.

## Fragment

Le candidat rend uniquement des instructions NOVA. Le banc ajoute devant une seule ligne qui déclare les entrées, par exemple `let tours = 6;`. Une entrée négative s'écrit `0 - 5`. Le fragment ne peut ni redéclarer une entrée, même dans un bloc, ni la modifier.

Deux limites sont fixées par exercice : la taille en octets et le nombre d'étapes, défini dans [NOVA-1](NOVA-1.md). Les étapes de la ligne ajoutée ne sont pas à la charge du candidat.

## Exercices

Les six premiers se résolvent par un seul calcul. Les sept suivants demandent de choisir ou de répéter.

| Exercice | Entrées | À zéro et aux bornes | Coût de référence | Budget |
| --- | --- | --- | --- | --- |
| Les six premiers | voir les énoncés | calcul ordinaire | 12 étapes au plus | 200 |
| `plus-grand-de-deux` | de -1000 à 1000 | deux nombres égaux : leur valeur | 7 | 200 |
| `valeur-absolue` | de -1000 à 1000 | 0 pour 0 | 8 | 200 |
| `somme-de-1-a-n` | de 0 à 100 | 0 pour 0 | 1 310 | 4 000 |
| `factorielle` | de 0 à 20 | 1 pour 0. 20! tient dans 64 bits, 21! dépasse | 257 | 1 000 |
| `nombre-de-multiples` | n de 0 à 200, d de 1 à 20 | 0 pour n = 0, d jamais nul | 3 810 | 12 000 |
| `plus-grand-diviseur-commun` | de 0 à 200 | l'autre nombre si l'un vaut 0, 0 si les deux valent 0 | 3 304 | 10 000 |
| `nombre-premier` | de 0 à 200 | `false` pour 0 et 1 | 3 002 | 10 000 |

Le coût de référence est celui du candidat `exact` de l'exercice, dans le pire des cas joués. C'est volontairement la méthode la plus simple, pas la plus rapide. Le budget vaut au moins trois fois ce coût : une réponse juste mais maladroite passe, une réponse qui recompte tout à chaque tour ne passe pas. Le banc vérifie cette marge.

Le budget borne aussi l'affichage : une ligne coûte au moins deux étapes. Une boucle qui affiche sans fin s'arrête donc après quelques milliers de lignes.

## Cas joués

1. Les exemples publics.
2. Les cas réservés : zéro partout si les bornes le permettent, toutes les combinaisons de bornes, les pièges de l'exercice, puis 8 tirages dans les bornes.

Un piège est une entrée où se trompe une réponse presque juste : deux nombres égaux, -1 pour une valeur absolue, 25 pour un nombre premier. Il ne dépend pas du hasard.

Tous les cas sont joués, même après un échec. Les tirages dépendent d'une graine : la même graine redonne les mêmes cas.

## Verdicts

Le verdict est celui du premier cas qui échoue, exemples d'abord.

| Verdict | Situation |
| --- | --- |
| `accepte` | Tous les cas donnent exactement la sortie attendue, sans erreur |
| `trop_long` | Fragment au-delà de la limite d'octets, jamais exécuté |
| `redeclaration` | Le fragment déclare à nouveau une entrée |
| `invalide` | NOVA refuse le programme pour toute autre raison |
| `erreur_execution` | Un calcul déborde ou divise par zéro, même si la bonne réponse est déjà affichée |
| `budget` | Limite d'étapes dépassée, par exemple dans une boucle sans fin, même remarque |
| `sortie_manquante` | Moins de lignes que prévu |
| `sortie_superflue` | Plus de lignes que prévu |
| `sortie_fausse` | Bon nombre de lignes, au moins une valeur fausse |
| `constante` | Sortie fausse, et identique dans tous les cas |

Un moteur en panne n'est jamais compté contre le candidat : la correction s'arrête avec une erreur du banc.

## Message rendu au candidat

- Refus par NOVA : le code de l'erreur et sa position dans le fragment.
- Échec sur un exemple : les entrées, la sortie attendue, la sortie obtenue.
- Échec sur un cas réservé : le verdict seul. Ni les entrées, ni la sortie attendue, ni la sortie obtenue, car un fragment peut afficher ses entrées pour les faire fuiter. Le banc garde ce détail pour qui l'entretient, dans un champ à part.

## Moteurs

Le banc utilise au choix les témoins Python ou l'exécutable `nova` avec sa machine virtuelle. Les verdicts doivent être identiques.

Un programme NOVA ne sait qu'afficher des entiers, des booléens et des textes sans aucun ordre pour le terminal. Il n'a aucune instruction pour lire un fichier, l'heure ou le réseau, et la machine virtuelle borne ses étapes. C'est la seule isolation de ce banc. Elle ne suffira plus le jour où NOVA saura faire davantage.

## Candidats de contrôle

`eve/candidats.tsv` contient les fragments écrits à la main, justes et faux. Leur verdict, le cas en cause et l'erreur éventuelle ont été fixés avant l'écriture du correcteur. Colonnes : `exercice`, `candidat`, `verdict`, `cas` (`public`, `reserve` ou `-`), `erreur` (code et position dans le fragment), `fragment`, `intention`.

Pour chaque exercice à choix ou à boucle, ils comprennent au moins : une réponse juste, une constante, une réponse qui ne connaît que les exemples, une borne fausse d'un cran, un zéro oublié, un mauvais signe, une branche jamais atteinte, une boucle sans fin et une ligne en trop.

`py -3 eve/banc.py` les rejoue avec trois graines. Il fausse ensuite chaque règle, une par une, sans toucher aux exemples, et vérifie qu'un verdict change : un banc qui ne remarquerait rien serait inutile.

## Ce que ce banc ne prouve pas

- Un fragment accepté réussit les cas joués. Ce n'est pas une preuve pour toutes les entrées possibles.
- Ces candidats éprouvent le correcteur. Ils ne disent rien d'une IA.
- Les treize exercices sont courts et classiques. Un modèle a pu les voir pendant son entraînement, dans un autre langage.
- Les règles sont dans le dépôt. Pour mesurer un modèle (EVE-02), il faudra des familles d'exercices réservées, gardées hors de son contexte et de ses données d'entraînement, et une graine tirée au moment de la mesure.
