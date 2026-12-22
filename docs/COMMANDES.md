# ORIGIN | Commandes

Sauf mention contraire, le terminal est PowerShell 5.1 et le répertoire est la racine du projet. Une commande n'entre dans « Commandes testées » qu'après une exécution réelle, consignée au [journal](JOURNAL.md).

## Machines connues

| Repère | Usage | Constaté le | Système et matériel | Outils présents | Outils absents |
| --- | --- | --- | --- | --- | --- |
| PC-A | Poste de travail | 2026-12-22 | Windows 11, Ryzen 7 7435HS, 16 Go, RTX 4050 Laptop 6 Go | Git 2.54, Rust 1.100 (MSVC), Clippy, rustfmt, Python 3.12, VirtualBox, VMware Workstation | QEMU, distribution WSL, cible Rust sans OS, modèle local |
| PC-B | PC personnel d'Anthony | Jamais inspecté | RTX 5070 Ti annoncée dans le prompt | À relever sur place | À relever sur place |

Un résultat obtenu sur une machine ne vaut pas pour l'autre. Relever PC-B avec les commandes d'inspection ci-dessous avant d'y travailler.

## Commandes testées

### Inspecter la machine

Aucun prérequis. Elles ne modifient rien.

| Commande | Résultat de référence sur PC-A | En cas d'échec |
| --- | --- | --- |
| `rustc --version` | `rustc 1.100.0 (0ef1bc386 2026-11-09)` | Commande inconnue : Rust n'est pas installé ou le terminal date d'avant l'installation |
| `rustup target list --installed` | `x86_64-pc-windows-msvc` seulement | - |
| `git status --short --branch` | `## main...origin/main` | `not a git repository` : mauvais répertoire |
| `py -3 outils/relais.py` | Code 0, « Registre et cible cohérents » | Code 1 : écart de suivi décrit. Code 2 : document illisible |

### Vérifier le contrat NOVA-0 sans moteur Rust

Prérequis : Python 3.8 ou plus.

```powershell
py -3 outils/temoin_nova0.py
```

Résultat de référence : `Corpus NOVA-0 : 79 cas, 0 écart(s).`, code 0. En cas d'écart, l'outil affiche le cas, l'attente et ce qu'il a obtenu. L'erreur est alors dans `corpus/nova-0/attendus.tsv`, dans le contrat ou dans le témoin.

### Changer de machine

GitHub sert de relais entre PC-A et PC-B. Avant de travailler :

```powershell
git pull --ff-only
```

Un refus signifie que les deux copies ont divergé. Ne rien forcer : lire `git log --oneline --graph --all -20` et décider.

## Propositions non testées

| Commande | But | Pourquoi elle attend |
| --- | --- | --- |
| `rustup target add x86_64-unknown-uefi` | Compiler un noyau sans système hôte | Téléchargement et changement de la chaîne Rust, accord nécessaire |
| `winget install SoftwareFreedomConservancy.QEMU` | Démarrer ORIGIN OS dans une VM | Installation globale sur un poste de travail, accord nécessaire |
