# Banc d'EVE | Contrat d'évaluation

Le banc dit si un fragment de programme NOVA résout un exercice. Il ne fait confiance ni au fragment, ni à son auteur. Il est éprouvé avec des candidats écrits à la main. **Aucune IA n'y est encore branchée.**

## Exercice

| Partie | Fichier | Montrée au candidat |
| --- | --- | --- |
| Consigne, entrées et leurs bornes, limites, exemples | `eve/exercices.json` | oui |
| Règle de calcul | `eve/corriges.py` | non |
| Cas réservés | Aucun, ils sont préparés à chaque correction | non |

La règle est écrite en Python, sans NOVA. Les exemples sont calculés à la main. Le banc vérifie que les deux concordent.

`py -3 eve/banc.py --enonce points-par-tour` affiche exactement ce que reçoit un candidat.

## Fragment

Le candidat rend uniquement des instructions NOVA. Le banc ajoute devant une seule ligne qui déclare les entrées, par exemple `let tours = 6;`. Une entrée négative s'écrit `0 - 5`. Le fragment ne peut ni redéclarer une entrée, même dans un bloc, ni la modifier.

Deux limites sont fixées par exercice : la taille en octets et le nombre d'étapes, défini dans [NOVA-1](NOVA-1.md). Les étapes de la ligne ajoutée ne sont pas à la charge du candidat.

## Cas joués

1. Les exemples publics.
2. Les cas réservés : zéro partout si les bornes le permettent, toutes les combinaisons de bornes, puis 8 tirages dans les bornes.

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
- Échec sur un cas réservé : le verdict seul. Ni les entrées, ni la sortie attendue, ni la sortie obtenue, car un fragment peut afficher ses entrées pour les faire fuiter.

## Moteurs

Le banc utilise au choix les témoins Python ou l'exécutable `nova` avec sa machine virtuelle. Les verdicts doivent être identiques.

Un programme NOVA-1 ne sait qu'afficher des entiers et des booléens. Il n'a aucune instruction pour lire un fichier, l'heure ou le réseau, et la machine virtuelle borne ses étapes. C'est la seule isolation de ce banc. Elle ne suffira plus le jour où NOVA saura faire davantage.

## Candidats de contrôle

`eve/candidats.tsv` contient les fragments écrits à la main, justes et faux. Leur verdict, le cas en cause et l'erreur éventuelle ont été fixés avant l'écriture du correcteur. Colonnes : `exercice`, `candidat`, `verdict`, `cas` (`public`, `reserve` ou `-`), `erreur` (code et position dans le fragment), `fragment`, `intention`.

## Ce que ce banc ne prouve pas

- Un fragment accepté réussit les cas joués. Ce n'est pas une preuve pour toutes les entrées possibles.
- Ces candidats éprouvent le correcteur. Ils ne disent rien d'une IA.
- Les six exercices se résolvent sans condition ni boucle. Ceux qui en demandent restent à écrire (EVE-04).
- Les règles sont dans le dépôt. Pour mesurer un modèle (EVE-02), il faudra des familles d'exercices réservées, gardées hors de son contexte et de ses données d'entraînement, et une graine tirée au moment de la mesure.
