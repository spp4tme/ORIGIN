# ORIGIN

[![Validation](https://github.com/spp4tme/ORIGIN/actions/workflows/validation.yml/badge.svg)](https://github.com/spp4tme/ORIGIN/actions/workflows/validation.yml)

ORIGIN réunit quatre composants développés ensemble.

- **NOVA**, un langage de programmation.
- **ORIGIN OS**, un système expérimental x86-64 qui exécute des programmes NOVA.
- **EVE**, une IA locale qui apprendra à programmer en NOVA.
- **EVOLUTION**, un banc qui comparera une variante du système à la version stable.

## Ouvrir ORIGIN OS

Sous Windows, double-cliquer sur `ORIGIN.cmd`. ORIGIN OS s'ouvre dans une fenêtre, sans toucher au PC : un écran de démarrage, puis un terminal.

```text
origin> programs
  compte-a-rebours       96 octets
  durees                886 octets
  fonctions             125 octets
  jumeaux               329 octets
  planning              844 octets
  premiers              298 octets
  somme                 130 octets
  textes                156 octets
  tours                  59 octets
  vagues                802 octets
Pour en exécuter un : run, puis son nom. En arrière-plan : start, puis son nom.
origin> start somme
[1 somme] Lancé.
origin> run tours
42
Terminé. Étapes : 6.
[1 somme] 50005000
[1 somme] Terminé. Étapes : 130 010.
```

Huit programmes peuvent avancer en arrière-plan pendant que l'on tape, chacun séparé des autres et du noyau par le processeur. `.\ORIGIN.cmd --demo` ouvre [une démonstration de cinq minutes](docs/DEMOS.md), avec des boucles sans fin et une erreur qui n'arrête que son programme.

Il faut Python, Rust et QEMU. S'il en manque un, le lanceur donne la commande qui l'installe. La suite est dans [le mode d'emploi](docs/ORIGIN-OS.md).

## Essayer NOVA

Il faut Rust 1.85 ou plus. Depuis la racine du projet :

```powershell
cargo run -q -p nova -- run examples/tours.nova
```

Le programme calcule les points obtenus sur plusieurs tours, à 7 points le tour :

```nova
let tours = 6;
print(tours * 7);
```

Il affiche `42`, et `63` si une copie du fichier contient 9 tours.

Le même programme se traduit en bytecode, puis s'exécute sans son source dans la machine virtuelle, la même que dans ORIGIN OS :

```powershell
cargo run -q -p nova -- compile examples/tours.nova target/tours.nvc
```

```powershell
cargo run -q -p nova -- exec target/tours.nvc
```

`nova compare` donne le même programme aux deux moteurs et montre leur première différence, s'il y en a une. Le détail est dans [COMPARER](docs/COMPARER.md).

```powershell
cargo run -q -p nova -- compare examples/tours.nova
```

Dans le noyau d'ORIGIN OS, démarré par QEMU, le même programme donne cette trace :

```text
ORIGIN noyau 0.1.0
ORIGIN memoire 212372 Kio
ORIGIN programme 7960D991
42
ORIGIN programme fini 6 etapes
ORIGIN fin
```

Une faute est montrée à l'endroit exact. Avec `print(tour * 7);`, NOVA répond :

```text
examples/tours.nova:2:7: erreur[N401]: variable « tour » inconnue ici
  |
2 | print(tour * 7);
  |       ^^^^
  = conseil : déclarez-la plus haut avec let, dans ce bloc ou autour de lui
```

`nova check` cherche les fautes sans rien exécuter, et `--json` donne la réponse à un éditeur de code. Le détail est dans [VERIFIER](docs/VERIFIER.md).

```powershell
cargo run -q -p nova -- check examples/tours.nova
```

Une fonction se calcule aussi directement depuis le terminal, avec ses propres valeurs et sans modifier le fichier. Ici, la durée d'une mise à jour de 30 postes, 4 à la fois, à 12 minutes par vague :

```powershell
cargo run -q -p nova -- call examples/calculs/deploiement.nova duree 30 4 12
```

La réponse est `96`. Le détail est dans [APPEL](docs/APPEL.md).

Une suite de cas dit si une bibliothèque donne toujours les bonnes réponses, et montre le premier cas qui échoue. Le détail est dans [TESTER](docs/TESTER.md).

```powershell
cargo run -q -p nova -- test examples/calculs/deploiement.test
```

`nova fmt` affiche un source avec un retrait et des espaces réguliers, commentaires compris, sans modifier le fichier. Avec `--check`, il dit seulement si le source est déjà bien présenté. Le détail est dans [PRESENTER](docs/PRESENTER.md).

```powershell
cargo run -q -p nova -- fmt --check examples/tours.nova
```

## Une application écrite avec NOVA

Le simulateur de fenêtre de maintenance lit un tableau de sites fictifs. Il dit si la mise à jour de leurs postes tient dans le créneau prévu, et combien de postes traiter à la fois. Les règles sont en NOVA, un petit script Python lit le tableau et présente les réponses.

```powershell
cargo build --release
```

```powershell
py -3 examples/maintenance/simuler.py
```

Le premier site dépasse son créneau de 6 minutes. Avec 5 postes à la fois au lieu de 4, il lui reste 18 minutes. Le détail est dans [MAINTENANCE](docs/MAINTENANCE.md).

Pour montrer NOVA sur un autre PC, `py -3 outils/dossier.py` prépare [un dossier à emporter](docs/DEMOS.md), sans installation ni connexion.

## Ce que NOVA sait faire

Calculer, comparer, décider et répéter :

```nova
// Somme des multiples de 3 inférieurs à 10.
let mut somme = 0;
let mut n = 1;
while n < 10 {
    if n % 3 == 0 {
        somme = somme + n;
    }
    n = n + 1;
}
print(somme);
```

Ce programme affiche `18`. NOVA calcule sur des entiers de 64 bits et des booléens. Une variable ne change que si elle est déclarée avec `mut`. Un calcul qui déborde ou divise par zéro est une erreur, jamais un résultat faux, et une boucle sans fin s'arrête au bout de dix millions d'étapes.

Une fonction donne un nom à un calcul, pour le réutiliser avec d'autres valeurs :

```nova
fn maximum(a: int, b: int) -> int {
    if a > b {
        return a;
    }
    return b;
}

print(maximum(42, 17));
```

Elle ne voit que ses paramètres, rend toujours une valeur et ne peut pas s'appeler elle-même. Un exemple plus long, `examples/jumeaux.nova`, cherche des nombres premiers avec deux fonctions.

Un programme peut parler, et ranger une série de valeurs dans un tableau :

```nova
let durees = [12, 19, 17, 40, 12];
let mut total = 0;
let mut i = 0;
while i < durees.length {
    total = total + durees[i];
    i = i + 1;
}
print("Durée moyenne, en minutes :");
print(total / durees.length);
```

Il affiche `Durée moyenne, en minutes :`, puis `20`. Lire une case qui n'existe pas est une erreur, jamais une valeur au hasard. Un texte ne contient aucun ordre pour le terminal. Toute la mémoire est réservée avant de commencer : un programme trop gros est refusé, il ne s'arrête pas en chemin.

Des fonctions utiles à plusieurs programmes se rangent dans un fichier à part, un module :

```nova
import calculs.deploiement;

print(deploiement.duree(30, 4, 12));
```

`calculs/deploiement.nova` est cherché à côté du programme, jamais sur Internet. Une faute est montrée dans le fichier où elle se trouve. `nova run examples/planning.nova` en donne un exemple complet.

Les règles complètes sont dans [le contrat NOVA-0](docs/NOVA-0.md), complété par [NOVA-1](docs/NOVA-1.md), [NOVA-2](docs/NOVA-2.md), [NOVA-3](docs/NOVA-3.md) et [NOVA-4](docs/NOVA-4.md).

## État

| Composant | Développé | Compilé | Vérifié statiquement | Testé | Situation |
| --- | --- | --- | --- | --- | --- |
| Contrats NOVA-0 à NOVA-4, corpus et témoins Python | oui | sans objet | oui | oui | Acquis |
| Interpréteur NOVA et commande `nova` | oui | oui | oui | oui | Acquis pour NOVA-4 |
| Vérification sans exécution, `nova check` | oui | oui | oui | oui | Acquise pour NOVA-4, avec une réponse JSON |
| Calcul d'une fonction depuis le PC, `nova call` | oui | oui | oui | oui | Acquis pour NOVA-4, tableaux et modules compris |
| Suites de cas, `nova test` | oui | oui | oui | oui | Acquises, avec trois suites d'exemple |
| Comparaison des deux moteurs, `nova compare` | oui | oui | oui | oui | Acquise pour NOVA-4, affichages, erreurs et étapes |
| Présentation des sources, `nova fmt` | oui | oui | oui | oui | Acquise pour NOVA-4. Le fichier n'est jamais modifié |
| Simulateur de fenêtre de maintenance | oui | oui | oui | oui | Acquis, trois sites fictifs, tableau CSV et export JSON |
| Format `.nvc`, compilateur et machine virtuelle | oui | oui | oui | oui | Acquis pour NOVA-4 |
| Noyau ORIGIN OS, démarré dans QEMU | oui | oui | oui | oui | Acquis : terminal interactif, plusieurs programmes NOVA à la fois et lanceur Windows |
| Programme NOVA dans le noyau | oui | oui | oui | oui | Acquis pour NOVA-4 |
| Correcteur EVE, treize exercices | oui | sans objet | oui | oui | Acquis, aucune IA branchée |
| Fragment d'EVE vérifié dans le noyau | oui | sans objet | oui | oui | Acquis avec un fragment écrit à la main, aucune IA branchée |

Les tests s'exécutent sur les machines de GitHub à chaque envoi de code. Le détail par lot est dans [le registre](docs/TACHES.md). Pour les rejouer chez soi, suivre [la validation](docs/VALIDATION_MAISON.md).

## Où trouver quoi

| Chemin | Contenu |
| --- | --- |
| `nova` | Analyse du langage, interpréteur de référence, commande `nova` |
| `nova-vm` | Format `.nvc` et machine virtuelle, sans bibliothèque standard |
| `corpus` | Programmes et résultats attendus : 79 pour NOVA-0, 194 de plus pour NOVA-1, 111 pour NOVA-2, 165 pour NOVA-3, 73 pour NOVA-4, 531 fichiers `.nvc` valides ou non |
| `system` | Ce que le noyau décide sans toucher au matériel, testé sur le PC |
| `eve` | Exercices, candidats de contrôle et correcteur |
| `examples` | Programmes de démonstration, dont ceux de `--demo` dans `examples/demo`, fonctions et suites de cas dans `examples/calculs`, simulateur dans `examples/maintenance`, guide du dossier à emporter dans `examples/demonstration` |
| `kernel` | Noyau d'ORIGIN OS, construit à part |
| `runner` | Ce qui exécute un programme NOVA dans ORIGIN OS, sans les droits du noyau |
| `outils` | Contrôle du suivi, témoins indépendants, image et lanceur du noyau |
| `docs` | Contrats, architecture, décisions, suivi |

Les tailles et les durées relevées sont dans [les mesures](docs/MESURES.md).

Pour reprendre le développement avec Claude Code, lire [LIREMOI](LIREMOI.md), puis [le point de reprise](docs/REPRISE.md).
