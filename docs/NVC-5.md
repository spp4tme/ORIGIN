# NVC-5 | Contrat du fichier `.nvc`, version 5

**Statut : en vigueur depuis NOVA-13.** Les raisons de ces choix sont dans D-034, au registre des [décisions](DECISIONS.md).

NVC-5 garde, pour chaque fonction, le nom du fichier où elle est écrite. Une erreur pendant l'exécution d'un programme en plusieurs fichiers, au sens de [NOVA-4](NOVA-4.md), est ainsi signalée au bon endroit, dans `nova exec` comme dans ORIGIN OS. Tout ce que dit [NVC-4](NVC-4.md) reste vrai, sauf ce que ce document remplace.

`nova compile` écrit la version 5 seulement si une fonction vient d'un module. Sinon, il écrit la version 2, 3 ou 4, avec exactement les mêmes octets qu'avant.

## Fichier

Une table s'ajoute après celle des tableaux, avant la somme de contrôle :

| Dans l'ordre | Taille | Contenu |
| --- | --- | --- |
| En-tête | 16 | Comme NVC-4, avec la version `5` |
| Du code aux tableaux | - | Comme NVC-4 |
| Fichiers | 2 × F | Une entrée par fonction |
| Somme de contrôle | 4 | Comme NVC-4 |

L'entrée d'une fonction vaut `0` si elle est écrite dans le fichier principal. Sinon, elle vaut le numéro d'un texte, plus un. Ce texte nomme le fichier : son chemin dans la racine, avec `/` sur tous les systèmes, comme `calculs/vagues.nova`.

Le nom du fichier principal n'est pas gardé, ni celui de la racine. Le fichier `.nvc` ne dépend donc ni du dossier, ni de la machine, ni de la commande qui l'a produit.

## Traduction de NOVA-4

- Les textes de la table sont ceux du programme et les chemins des modules qui ont au moins une fonction, sans doublon et toujours dans l'ordre de leurs octets.
- Les fonctions sont rangées par chaîne décroissante, puis dans l'ordre des fichiers, puis dans l'ordre du source. Le fichier principal est le premier, un module vient à sa première lecture.
- Un appel se traduit de la même façon, que la fonction vienne d'un module ou non.

## Contrôles avant exécution

- **Fichiers**, après les tableaux : aucune entrée ne dépasse T (B212, à cette entrée).

Rien d'autre n'est exigé de ce texte. Il ne sert qu'à être montré, et tous les textes sont déjà sans signe de commande.

## Affichage

Une erreur à une position du source, dans une fonction d'un module, commence par son fichier :

```text
calculs/vagues.nova:3:25: erreur[N502]: division par zéro, 29 / 0
```

Dans le fichier principal, elle commence par la ligne, comme avant. `nova dump` ajoute le fichier à l'annonce d'une fonction.

## Erreurs précisées

| Code | Situation | Octet signalé |
| --- | --- | --- |
| B102 | Version autre que 1 à 5 | 4 |
| B212 | S'y ajoute une fonction dont le fichier n'est nommé par aucun texte | Son entrée dans la table des fichiers |

Les bornes sont celles de NVC-4.

## Exemple complet

`principal.nova`, puis `aire.nova` :

```nova
import aire;

print(aire.carre(12));
```

```nova
fn carre(n: int) -> int {
    return n * n;
}
```

Le fichier entier, 90 octets, avant la somme de contrôle :

```text
4E 56 43 1A 05 00 00 00 17 00 00 00 01 00 00 00
10 0C 00 00 00 00 00 00 00 50 00 00 30 01
11 00 00 11 00 00 22 51 01
14 00 00 00 02 00 00 00 0E 00 00 00
01 00 01 00 09 00 00 00
0E 00 00 00 00 00 01 00 01 00 02 00
09 00 09 00
61 69 72 65 2E 6E 6F 76 61
01 00
```

Vu par `nova dump` :

```text
+16	PUSH 12
+25	CALL 0
+28	PRINT
+29	HALT
fonction 0, paramètres : 1, fichier : aire.nova
+30	LOAD 0
+33	LOAD 0
+36	MUL	2:14
+37	RETURN
+38	HALT
```

Il affiche `144` en 7 étapes.

## Fichiers des versions 1 à 4

Ils restent acceptés, avec les mêmes contrôles et le même résultat. Une erreur n'y nomme jamais de fichier.

Tout le corpus `nvc-4` reste valable, sauf son cas `version-5`. Cette version existe maintenant : le même fichier est refusé un peu plus loin, pour sa somme de contrôle (B107, octet 94).

## Corpus de référence

`corpus/nvc-5/` a la même forme que `corpus/nvc-4/`. Son fichier `valides.tsv` contient les programmes valides du corpus `nova-4`. Le témoin indépendant est `outils/temoin_nvc5.py`.
