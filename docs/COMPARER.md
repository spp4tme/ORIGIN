# COMPARER | Les deux moteurs sur le même programme

**Statut : en vigueur depuis NOVA-18.** Les raisons de ces choix sont dans D-038, au registre des [décisions](DECISIONS.md).

NOVA a deux moteurs. L'interpréteur de référence définit le bon résultat. La machine virtuelle exécute le bytecode, sur le PC comme dans ORIGIN OS. `nova compare` leur donne le même programme et montre la première chose qu'ils ne font pas de la même façon.

## Essayer

```powershell
target\release\nova.exe compare examples/tours.nova
```

```text
tours.nova, 10000000 étapes au plus.
Affichage 1 : 42
Arrêt : fin normale après 6 étapes.
Aucune différence entre l'interpréteur et la machine virtuelle.
```

Un budget trop court arrête les deux au même endroit, après les mêmes affichages :

```powershell
target\release\nova.exe compare --budget 38 examples/compte-a-rebours.nova
```

```text
compte-a-rebours.nova, 38 étapes au plus.
Affichage 1 : 3
Affichage 2 : 2
Affichage 3 : 1
Arrêt : erreur[B301] en 2:1 après 38 étapes, budget de 38 étapes épuisé.
Aucune différence entre l'interpréteur et la machine virtuelle.
```

## Commande

```text
nova compare [--budget <étapes>] [--root <dossier>] <fichier.nova> [bytecode.nvc]
```

- Le source est lu une seule fois. Les deux moteurs partent donc des mêmes octets, sans fichier intermédiaire. Rien n'est écrit, et le noyau n'est pas reconstruit.
- Un second fichier remplace le bytecode de ce source. On sait ainsi si un `.nvc` déjà produit correspond toujours à son source.

Sont comparés, dans l'ordre : chaque affichage, puis la façon de finir, l'erreur, son endroit et son message, et le nombre d'étapes. Un budget épuisé n'a pas d'endroit commun : la machine ne connaît que la place de l'instruction dans son fichier.

La comparaison s'arrête à la première différence :

```text
neuf-tours.nova et tours.nvc, 10000000 étapes au plus.
Première différence, après 0 affichage identique :
  interpréteur       affiche 63
  machine virtuelle  affiche 42
```

Les dix premiers affichages identiques sont montrés, les suivants sont comptés.

| Code de retour | Signification |
| --- | --- |
| 0 | Aucune différence. Le programme peut avoir fini par une erreur, si elle est la même |
| 1 | Source refusé |
| 2 | Options mal écrites |
| 3 | Fichier illisible |
| 5 | Bytecode refusé |
| 6 | Au moins une différence, montrée dans le rapport |

Les deux moteurs sont dans `nova.exe`. S'il manque ou si Windows le refuse, c'est le terminal qui le dit et aucun rapport ne sort : le code 6 vient toujours d'une vraie différence.

Le rapport nomme les fichiers sans leur dossier. Il peut donc être transmis tel quel.

## Aller plus loin

| Pour comparer | Commande |
| --- | --- |
| `nova` à un témoin Python indépendant, sur des programmes au hasard | `py -3 outils/temoin_nova4.py --comparer target/release/nova.exe` |
| Le PC à ORIGIN OS, dans QEMU | `py -3 outils/integration.py --moteur target/release/nova.exe` |
