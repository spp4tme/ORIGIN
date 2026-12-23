# MAINTENANCE | Simuler une fenêtre de maintenance

**Statut : en vigueur depuis APP-01.** Première application écrite avec NOVA.

On met à jour les postes de plusieurs sites, quelques-uns à la fois. Tout doit finir avant la fin d'un créneau. Le simulateur dit combien de vagues il faut, combien de temps cela prend, et combien de postes traiter à la fois si le créneau est dépassé.

Les trois sites fournis sont fictifs. Aucune machine n'est contactée : ni annuaire, ni réseau, ni outil d'administration.

## Essayer

Il faut Python 3.8 ou plus, et `nova` compilé une fois avec `cargo build --release`.

```powershell
py -3 examples/maintenance/simuler.py
```

```text
Site         Postes  À la fois  Vagues    Durée  Créneau  Résultat              Minimum
Agence Nord      30          4       8   96 min   90 min  dépassement de 6 min        5
Siège            24          6       4   60 min   90 min  marge de 30 min             4
Dépôt Sud        18          6       3  120 min   30 min  impossible                  -

Agence Nord : 5 à la fois suffisent, 72 min et 18 min de marge.
Dépôt Sud : une seule vague dure 40 min, plus que le créneau de 30 min.

1 site sur 3 tient dans son créneau.
```

`Minimum` est le plus petit nombre de postes à la fois qui tient dans le créneau.

## Ses propres sites

Copier `examples/maintenance/sites-fictifs.csv`, changer les valeurs, puis donner la copie :

```powershell
py -3 examples/maintenance/simuler.py target/mes-sites.csv --export target/plan.json
```

La première ligne est toujours `site;postes;simultanes;minutes;creneau`.

| Colonne | Contenu |
| --- | --- |
| `site` | Nom, 40 caractères au plus |
| `postes` | Postes à mettre à jour |
| `simultanes` | Postes traités à la fois, dans une même vague |
| `minutes` | Durée d'une vague, en minutes |
| `creneau` | Durée du créneau, en minutes |

- Les nombres sont entiers, de 1 à 100 000.
- Le fichier est en UTF-8, avec des `;` ou des `,` : dans Excel, « CSV UTF-8 ». Il a 200 sites et 65 536 octets au plus. Une ligne vide est ignorée.
- Une ligne mal écrite est annoncée avec son numéro, et rien n'est calculé. Un site oublié ne passe donc pas inaperçu.
- Un créneau trop court n'est pas une ligne mal écrite : le site apparaît dans le tableau, avec le résultat `impossible`.

## Hypothèses

- Les postes d'une vague avancent ensemble et finissent ensemble.
- Une vague commence dès que la précédente finit. La dernière peut être incomplète, elle dure autant que les autres.
- Finir à la dernière minute du créneau convient.
- Préparation, pannes et retours en arrière ne sont pas comptés. Il faut les ajouter à la durée d'une vague, ou les retirer du créneau.

## Commande

```text
simuler.py [--export <fichier>] [--remplacer] [--nova <binaire>] [tableau.csv]
```

- `--export` écrit aussi les résultats en JSON. Un fichier existant n'est jamais effacé sans `--remplacer`. Le tableau lu ne peut pas être remplacé.
- `--nova` désigne l'exécutable. Sans lui, le script prend celui du dossier du projet. Il n'en cherche pas un autre dans Windows.

| Code de retour | Signification |
| --- | --- |
| 0 | Tous les sites tiennent dans leur créneau |
| 1 | Un site au moins ne tient pas |
| 2 | Tableau ou options à corriger, export déjà présent |
| 3 | Fichier illisible, `nova` absent ou sans réponse |

## Export

Un objet JSON en ASCII, `é` y est écrit `\u00e9`. `version` vaut `1`, `source` est le nom du tableau, sans son dossier, et `sites` suit l'ordre des lignes. Chaque site reprend ses cinq colonnes, puis :

| Clé | Contenu |
| --- | --- |
| `etat` | `tient`, `dépasse` ou `impossible` |
| `vagues`, `duree` | Nombre de vagues et durée totale |
| `marge` | Minutes qui restent, négatives en cas de dépassement |
| `minimum` | Plus petit nombre de postes à la fois qui tient, `null` si aucun ne convient |
| `conseil` | Pour un dépassement : `simultanes`, `duree` et `marge` avec ce minimum. Sinon `null` |

## Où sont les règles

Dans deux fichiers NOVA, que l'on peut lire, modifier et vérifier sans toucher au reste :

- `examples/calculs/deploiement.nova` compte les vagues, la durée et le minimum.
- `examples/calculs/maintenance.nova` donne l'état d'un plan, sa marge et les valeurs permises.

```powershell
target\release\nova.exe test examples/calculs/maintenance.test
```

Le script Python lit le tableau, appelle ces fonctions et présente leurs réponses. Il ne calcule aucune durée.

## Épreuve

`outils/maintenance.py` lance le simulateur comme le ferait une personne, depuis un dossier dont le nom a des espaces et des accents. Les résultats de 60 sites tirés au hasard sont comparés à un calcul qui compte les vagues une par une.

```powershell
py -3 outils/maintenance.py --moteur target/release/nova.exe
```
