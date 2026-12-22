# APPEL | Calculer une fonction NOVA depuis le PC

**Statut : en vigueur depuis NOVA-14.** Les raisons de ces choix sont dans D-032, au registre des [décisions](DECISIONS.md).

`nova call` calcule une fonction d'un fichier NOVA avec les valeurs données dans le terminal. Le fichier ne change pas, et il ne faut ni QEMU ni ORIGIN OS.

## Essayer en trois commandes

Il faut Rust 1.85 ou plus. Depuis la racine du projet :

```powershell
cargo build --release
```

Mettre à jour 30 postes, 4 à la fois, à raison de 12 minutes par vague : `96` minutes.

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 4 12
```

Combien de postes à la fois pour tenir en 90 minutes : `5`.

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova minimum 30 12 90
```

## Commande

```text
nova call [--budget <étapes>] [--json] <fichier.nova> <fonction> [valeur ...]
```

- Les options viennent avant le fichier. Après lui, plus rien n'est une option : `-5` est donc toujours une valeur. Un fichier dont le nom commence par `--` s'écrit avec son dossier, comme `./--essai.nova`.
- Le fichier ne contient que des fonctions, au sens de [NOVA-2](NOVA-2.md). Une instruction placée hors d'elles est refusée, car elle ne serait pas exécutée. `nova run` ne change pas.
- Il faut une valeur par paramètre, dans l'ordre :

| Type | Écriture |
| --- | --- |
| `int` | Un entier de NOVA, avec `-` devant s'il est négatif, de -9223372036854775808 à 9223372036854775807. Ni `+`, ni espace, ni zéro superflu en tête |
| `bool` | `true` ou `false`, en minuscules |

Une valeur n'entre jamais dans le texte du programme. Elle est lue à part, puis prend directement la place du paramètre. Écrire `1);print(2` à la place d'un nombre donne donc une erreur, jamais un autre programme.

## Réponse

La sortie standard reçoit la valeur seule, écrite comme par `print`. Les erreurs vont sur la sortie d'erreur.

| Code de retour | Signification |
| --- | --- |
| 0 | La fonction a rendu une valeur. `false` en est une |
| 1 | Fichier refusé, erreurs N1xx à N4xx et N601 |
| 2 | Demande refusée : options, fonction ou valeurs, erreurs N602 à N606 |
| 3 | Lecture du fichier ou écriture de la réponse impossible |
| 4 | Calcul interrompu : débordement, division par zéro ou budget épuisé |

Sans `--budget`, un calcul dispose de dix millions d'étapes. Elles se comptent comme dans NOVA-2, à partir de l'appel : une pour lui, puis celles de la fonction. Les valeurs données n'en coûtent aucune.

## Erreurs

| Code | Situation | Position signalée |
| --- | --- | --- |
| N601 | Le fichier contient une instruction hors de ses fonctions | Début de la première |
| N602 | Aucune fonction de ce nom | - |
| N603 | Trop ou trop peu de valeurs | - |
| N604 | Valeur mal écrite, ni entier, ni `true`, ni `false` | - |
| N605 | Entier hors des 64 bits | - |
| N606 | Type différent de celui du paramètre | - |

Les contrôles se suivent dans cet ordre : le fichier entier, N601, le nom, chaque valeur de gauche à droite, leur nombre, puis leurs types de gauche à droite.

## Réponse pour un autre programme

Avec `--json`, la sortie standard reçoit toujours un objet JSON sur une seule ligne, même en cas d'erreur, et la sortie d'erreur reste vide. Les codes de retour ne changent pas.

```json
{"version":1,"verdict":"ok","type":"int","value":96,"steps":35,"error":null}
```

| Clé | Contenu |
| --- | --- |
| `version` | `1`. Elle ne change que si une clé disparaît ou change de sens. Ignorer une clé inconnue |
| `verdict` | `ok`, `refused` (code 1), `misused` (2), `unreadable` (3) ou `failed` (4) |
| `type` | `"int"` ou `"bool"`, `null` sans valeur |
| `value` | Un nombre ou un booléen JSON, `null` sans valeur |
| `steps` | Étapes faites, 0 si le calcul n'a pas commencé |
| `error` | `null`, ou un objet avec `code`, `line`, `column`, `message` et `help`. Tout sauf `message` peut valoir `null` |

- Seul le sens de `code` est fixe. Les textes peuvent changer.
- Tout caractère hors de l'ASCII est écrit par son numéro, comme `é`. Le résultat se lit donc de la même façon quel que soit l'encodage du terminal.
- Un lecteur qui range les nombres en virgule flottante, comme JavaScript, arrondit au-delà de 2^53.
- Seule exception : si les options elles-mêmes sont mal écrites, l'aide va sur la sortie d'erreur, avec le code 2 et sans JSON.

## Exemple : préparer un déploiement

`examples/calculs/deploiement.nova` calcule combien de temps prend une mise à jour faite par vagues. Les postes d'une vague avancent ensemble, les vagues se suivent, et chacune dure le même nombre de minutes. Ce calcul n'agit sur aucun poste.

| Fonction | Résultat |
| --- | --- |
| `vagues(postes, simultanes)` | Nombre de vagues |
| `duree(postes, simultanes, minutes)` | Durée totale, en minutes |
| `tient(postes, simultanes, minutes, creneau)` | `true` si tout finit dans le créneau, égalité comprise |
| `minimum(postes, minutes, creneau)` | Plus petit nombre de postes simultanés qui tient dans le créneau |

Si une valeur est nulle ou négative, ou si aucune réponse n'existe, un nombre vaut `-1` et `tient` vaut `false`. Seule `duree` peut déborder : une durée qui dépasse 64 bits est l'erreur N501. `tient` répond quand même, sans calculer cette durée.

Dans un même fichier, `examples/vagues.nova` ajoute à ces fonctions de quoi s'exécuter avec `nova run` et dans ORIGIN OS.

`outils/deploiement.py` vérifie ces fonctions face à un calcul sans formule, qui essaie chaque taille de vague.

## Coût d'un appel

Mesuré le 2026-12-23 sur PC-B, Windows 11, `nova` optimisé, pour `duree 30 4 12`.

| Phase | Médiane | 9 fois sur 10 |
| --- | --- | --- |
| Lancement complet de `nova call` par un autre programme, 40 fois | 25,0 ms | de 21,8 à 32,3 ms, extrêmes |
| Le même lancement, réduit à `nova --version` | 23,1 ms | de 18,2 à 35,0 ms, extrêmes |
| Lecture du fichier | 48 µs | de 45 à 100 µs |
| Analyse | 20 µs | de 19 à 22 µs |
| Calcul, 35 étapes | 0,3 µs | de 0,2 à 0,4 µs |

Presque tout le temps passe à lancer un programme sous Windows. Traduire en bytecode prendrait 4 µs et ne ferait rien gagner sur un seul appel. Les trois dernières lignes se mesurent à nouveau avec :

```powershell
cargo run --release -p nova --example cost
```

## Limites

- Des entiers et des booléens seulement, comme les fonctions de NOVA-2.
- Un appel par lancement. Rien ne reste d'un appel au suivant.
- Le fichier est relu et analysé à chaque appel. Un `.nvc` ne convient pas : il ne garde pas le nom des fonctions.
