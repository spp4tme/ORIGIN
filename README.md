# ORIGIN

[![Validation](https://github.com/spp4tme/ORIGIN/actions/workflows/validation.yml/badge.svg)](https://github.com/spp4tme/ORIGIN/actions/workflows/validation.yml)

ORIGIN réunit quatre composants développés ensemble.

- **NOVA**, un langage de programmation.
- **ORIGIN OS**, un système expérimental x86-64 qui exécute des programmes NOVA.
- **EVE**, une IA locale qui apprendra à programmer en NOVA.
- **EVOLUTION**, un banc qui comparera une variante du système à la version stable.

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

Le même programme se traduit en bytecode, puis s'exécute sans son source dans la machine virtuelle, la même que celle du noyau :

```powershell
cargo run -q -p nova -- compile examples/tours.nova target/tours.nvc
```

```powershell
cargo run -q -p nova -- exec target/tours.nvc
```

Une faute est montrée à l'endroit exact. Avec `print(tour * 7);`, NOVA répond :

```text
examples/tours.nova:2:7: erreur[N401]: variable « tour » inconnue
  |
2 | print(tour * 7);
  |       ^^^^
  = conseil : déclarez-la dans une instruction précédente, avec let
```

Dans le noyau d'ORIGIN OS, démarré par QEMU, le même programme donne cette trace :

```text
ORIGIN noyau 0.1.0
ORIGIN memoire 212888 Kio
ORIGIN programme FC52CB65
42
ORIGIN programme fini 6 etapes
ORIGIN fin
```

## Ce que NOVA sait faire

NOVA-0 connaît les entiers de 64 bits, les variables qui ne changent pas, `+`, `-`, `*`, les parenthèses et `print`. Un calcul qui déborde est une erreur, jamais un résultat faux. Les règles complètes sont dans [le contrat NOVA-0](docs/NOVA-0.md).

Les conditions et les boucles sont décrites dans [le contrat NOVA-1](docs/NOVA-1.md). La commande `nova` ne les connaît pas encore. Les fonctions viendront ensuite.

## État

| Composant | Développé | Compilé | Vérifié statiquement | Testé | Situation |
| --- | --- | --- | --- | --- | --- |
| Contrat NOVA-0, corpus et témoin Python | oui | sans objet | oui | oui | Acquis |
| Interpréteur NOVA et commande `nova` | oui | oui | oui | oui | Acquis pour NOVA-0 |
| Format `.nvc`, compilateur et machine virtuelle | oui | oui | oui | oui | Acquis pour NOVA-0 |
| Noyau ORIGIN OS, démarré dans QEMU | oui | oui | oui | sous Linux | QEMU pour Windows à essayer |
| Programme NOVA dans le noyau | oui | oui | oui | sous Linux | QEMU pour Windows à essayer |
| Correcteur EVE | oui | sans objet | oui | oui | Acquis, aucune IA branchée |
| Contrat NOVA-1, corpus et témoin Python | oui | sans objet | oui | oui | Adopté |
| Moteurs NOVA-1 | en cours | non | non | non | En développement |

Les tests s'exécutent sur les machines de GitHub à chaque envoi de code. Le détail par lot est dans [le registre](docs/TACHES.md). Pour les rejouer chez soi, suivre [la validation](docs/VALIDATION_MAISON.md).

## Où trouver quoi

| Chemin | Contenu |
| --- | --- |
| `crates/nova` | Analyse du langage, interpréteur de référence, commande `nova` |
| `crates/nova-vm` | Format `.nvc` et machine virtuelle, sans bibliothèque standard |
| `corpus` | Programmes et résultats attendus : 79 pour NOVA-0, 194 de plus pour NOVA-1, 74 fichiers `.nvc` valides ou non |
| `eve` | Exercices, candidats de contrôle et correcteur |
| `examples` | Programmes de démonstration |
| `kernel` | Noyau d'ORIGIN OS, construit à part |
| `outils` | Contrôle du suivi, témoins indépendants, image et lanceur du noyau |
| `docs` | Contrats, architecture, décisions, suivi |

Pour reprendre le développement avec Claude Code, lire [LIREMOI](LIREMOI.md), puis [le point de reprise](docs/REPRISE.md).
