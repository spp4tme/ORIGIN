# APPEL | Calculer une fonction NOVA depuis le PC

**Statut : en vigueur depuis NOVA-14.** Les raisons de ces choix sont dans D-032, au registre des [décisions](DECISIONS.md).

`nova call` calcule une fonction d'un fichier NOVA avec les valeurs données dans le terminal. Le fichier ne change pas, et il ne faut ni QEMU ni ORIGIN OS.

## Essayer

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

Durée moyenne de cinq interventions : `20`.

```powershell
target\release\nova.exe call examples/calculs/durees.nova moyenne "[12, 19, 17, 40, 12]"
```

## Commande

```text
nova call [--budget <étapes>] [--root <dossier>] [--json] <fichier.nova> <fonction> [valeur ...]
```

- Les options viennent avant le fichier. Après lui, plus rien n'est une option : `-5` est donc toujours une valeur. Un fichier dont le nom commence par `--` s'écrit avec son dossier, comme `./--essai.nova`.
- Le fichier ne contient que des fonctions, au sens de [NOVA-3](NOVA-3.md), et au besoin des imports. Une instruction placée hors d'elles est refusée, car elle ne serait pas exécutée. `nova run` ne change pas.
- La fonction est dans ce fichier. Elle peut employer celles de ses [modules](NOVA-4.md), cherchés à côté du fichier ou dans le dossier donné par `--root`. Pour appeler directement une fonction d'un module, il suffit de donner le fichier du module.
- Il faut une valeur par paramètre, dans l'ordre :

| Type | Écriture |
| --- | --- |
| `int` | Un entier de NOVA, avec `-` devant s'il est négatif, de -9223372036854775808 à 9223372036854775807. Ni `+`, ni espace, ni zéro superflu en tête |
| `bool` | `true` ou `false`, en minuscules |
| `text` | Le texte lui-même, sans guillemets autour. Il peut être vide. Mêmes caractères et même longueur que dans NOVA-3 |
| `[int]`, `[bool]`, `[text]` | Les valeurs entre crochets : `[12, 19]`, `[true]`, `["Lyon", "Paris"]`. `[]` est un tableau vide. Un texte y garde ses guillemets, et s'écrit comme dans un source |

Le terminal lit la ligne avant `nova`. Une valeur qui contient une espace se met donc entre guillemets : `"[12, 19]"`. PowerShell 5.1 retire de lui-même les guillemets droits placés à l'intérieur. Pour un tableau de textes, il faut écrire `'[\"Lyon\", \"Paris\"]'`.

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

Sans `--budget`, un calcul dispose de dix millions d'étapes. Elles se comptent comme dans NOVA-3, à partir de l'appel : une pour lui, puis celles de la fonction. Les valeurs données n'en coûtent aucune.

## Erreurs

| Code | Situation | Position signalée |
| --- | --- | --- |
| N601 | Le fichier contient une instruction hors de ses fonctions | Début de la première |
| N602 | Aucune fonction de ce nom | - |
| N603 | Trop ou trop peu de valeurs | - |
| N604 | Valeur mal écrite pour son type, ou caractère interdit dans un texte | - |
| N605 | Valeur trop grande : entier hors des 64 bits, texte de plus de 256 octets, ou trop de cases | - |
| N606 | Type différent de celui du paramètre | - |

Les contrôles se suivent dans cet ordre : le fichier entier, N601, le nom, chaque valeur de gauche à droite, leur nombre, leurs types de gauche à droite, puis la place des tableaux. Une valeur en trop se lit comme la dernière attendue.

Les tableaux donnés prennent la place qu'un programme aurait prise pour les écrire. Ensemble, ils disposent des 1 024 places de NOVA-3, moins celles du fichier.

## Réponse pour un autre programme

Avec `--json`, la sortie standard reçoit toujours un objet JSON sur une seule ligne, même en cas d'erreur, et la sortie d'erreur reste vide. Les codes de retour ne changent pas.

```json
{"version":1,"verdict":"ok","type":"int","value":96,"steps":35,"error":null}
```

| Clé | Contenu |
| --- | --- |
| `version` | `1`. Elle ne change que si une clé disparaît ou change de sens. Ignorer une clé inconnue |
| `verdict` | `ok`, `refused` (code 1), `misused` (2), `unreadable` (3) ou `failed` (4) |
| `type` | `"int"`, `"bool"` ou `"text"`, `null` sans valeur |
| `value` | Un nombre, un booléen ou une chaîne JSON, `null` sans valeur |
| `steps` | Étapes faites, 0 si le calcul n'a pas commencé |
| `error` | `null`, ou un objet avec `code`, `file`, `line`, `column`, `message` et `help`. Tout sauf `message` peut valoir `null` |

`file` nomme le module où se trouve l'erreur, par son chemin dans la racine, comme `calculs/vagues.nova`. Il vaut `null` si c'est le fichier donné.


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

Deux programmes s'en servent avec `nova run` et dans ORIGIN OS, avec les mêmes résultats en autant d'étapes : `examples/planning.nova` importe ce fichier, `examples/vagues.nova` en recopie les fonctions.

`outils/deploiement.py` vérifie ces fonctions face à un calcul sans formule, qui essaie chaque taille de vague.

## Exemple : des durées de réponse

`examples/calculs/durees.nova` reçoit un tableau de durées, dans l'unité de son choix. Aucune n'est négative.

| Fonction | Résultat |
| --- | --- |
| `minimum(durees)`, `maximum(durees)` | La plus courte, la plus longue |
| `moyenne(durees)` | La moyenne entière, arrondie vers le bas |
| `engagement(durees, limite)` | `tenu` si aucune durée ne dépasse la limite, `dépassé` sinon, `aucune mesure` pour un tableau vide |

Pour un tableau vide, les trois nombres valent `-1`. Une somme qui dépasse 64 bits est l'erreur N501.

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

- Une fonction reçoit des tableaux mais n'en rend pas, comme dans NOVA-3.
- Un appel par lancement. Rien ne reste d'un appel au suivant.
- Le fichier est relu et analysé à chaque appel. Un `.nvc` ne convient pas : il ne garde pas le nom des fonctions.
