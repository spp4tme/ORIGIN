# VERIFIER | Vérifier un programme sans l'exécuter

**Statut : en vigueur depuis NOVA-15.** Les raisons de ces choix sont dans D-035, au registre des [décisions](DECISIONS.md).

`nova check` lit un programme et ses modules, y cherche une erreur, puis s'arrête. Rien n'est calculé, rien n'est affiché à la place du programme, aucun fichier n'est écrit.

## Essayer

```powershell
target\release\nova.exe check examples/planning.nova
```

Réponse : `Aucune erreur dans examples/planning.nova et son module.`, code 0.

## Commande

```text
nova check [--root <dossier>] [--json] <fichier.nova>
```

- Les contrôles sont ceux de `nova run`, faits par le même analyseur, dans le même ordre. Un programme accepté ici l'est aussi par `nova run` et `nova compile`.
- Une boucle sans fin est un programme correct. Elle est donc acceptée, sans être lancée.
- Une erreur qui n'apparaît qu'en exécutant n'est pas cherchée : débordement, division par zéro, case absente, budget épuisé.
- Un fichier qui ne contient que des fonctions est accepté.

Sans `--json`, la réponse est une phrase. Une erreur est montrée comme par `nova run`, sur la sortie d'erreur.

| Code de retour | Signification |
| --- | --- |
| 0 | Aucune erreur |
| 1 | Programme refusé, erreurs N1xx à N4xx et N7xx. Un module introuvable en fait partie |
| 2 | Options mal écrites |
| 3 | Fichier donné illisible |

## Réponse pour un autre programme

Avec `--json`, la sortie standard reçoit un objet JSON sur une seule ligne, même en cas d'erreur, et la sortie d'erreur reste vide. Avec des options mal écrites, il n'y a pas de JSON : l'aide va sur la sortie d'erreur, avec le code 2.

```json
{"version":1,"verdict":"refused","modules":[],"diagnostics":[{"code":"N401","file":null,"line":2,"column":7,"end_line":2,"end_column":11,"message":"variable \u00ab tour \u00bb inconnue ici","help":"d\u00e9clarez-la plus haut avec let, dans ce bloc ou autour de lui"}]}
```

| Clé | Contenu |
| --- | --- |
| `version` | `1`. Elle ne change que si une clé disparaît ou change de sens. Ignorer une clé inconnue |
| `verdict` | `ok`, `refused` (code 1) ou `unreadable` (3) |
| `modules` | Chemin dans la racine de chaque module lu, dans l'ordre de lecture. Si l'un d'eux change, le résultat peut changer. Après une erreur, la liste peut être incomplète |
| `diagnostics` | Liste vide si tout est correct. NOVA s'arrête à la première erreur, un lecteur doit pourtant en accepter plusieurs |

Chaque diagnostic a toujours les mêmes clés. `nova call --json` les emploie aussi, voir [APPEL](APPEL.md).

| Clé | Contenu |
| --- | --- |
| `code` | Code de l'erreur, seul à avoir un sens fixe. `null` pour un fichier illisible |
| `file` | Module où se trouve l'erreur, par son chemin dans la racine, comme `calculs/vagues.nova`. `null` si c'est le fichier donné |
| `line`, `column` | Premier caractère en faute, ou `null` si aucun endroit n'est en cause |
| `end_line`, `end_column` | Caractère qui suit le dernier en faute, ou `null` |
| `message` | Explication en français, qui peut changer |
| `help` | Conseil, ou `null` |

Les textes sont en ASCII, `é` y est écrit `\u00e9`. Guillemets, barres et retours à la ligne sont protégés comme le demande JSON.

## Positions

- **Origine.** La première ligne et la première colonne ont le numéro 1.
- **Unité.** Un caractère Unicode compte pour une colonne : `é`, une tabulation et `😀` en valent chacun une.
- **Fin.** Le texte en faute va de `column` compris à `end_column` exclu, sur une seule ligne aujourd'hui. Quand il manque quelque chose, les deux se confondent.
- **Lignes.** Une ligne finit par `\n`. Un `\r` juste avant en est le dernier caractère.
- **Marque d'ordre.** Celle qui peut ouvrir un fichier UTF-8 ne compte pas.

### Dans un éditeur

VS Code, Monaco et la plupart des éditeurs en JavaScript comptent autrement : `😀` y occupe deux unités. Cette fonction donne la place dans leur texte :

```js
function offsetOf(text, line, column) {
  const lines = text.split("\n");
  const before = lines.slice(0, line - 1).reduce((total, one) => total + one.length + 1, 0);
  return before + [...(lines[line - 1] ?? "")].slice(0, column - 1).join("").length;
}
```

`text.slice(offsetOf(text, line, column), offsetOf(text, end_line, end_column))` est alors le texte à souligner. Un éditeur retire en général lui-même la marque d'ordre. Quand ce texte est vide, souligner un caractère.

Pour vérifier un programme pas encore enregistré, l'écrire dans un fichier temporaire et donner le dossier du projet avec `--root` : ses modules y seront trouvés.

## Épreuve

`outils/diagnostics.py` relit les réponses avec le lecteur JSON de Python, sur les 622 programmes du corpus. Les codes et les positions doivent être ceux des tables écrites à la main, et le texte désigné correspondre à l'erreur. Si Node est installé, la fonction ci-dessus doit retrouver les mêmes textes.

```powershell
py -3 outils/diagnostics.py --moteur target/release/nova.exe
```
