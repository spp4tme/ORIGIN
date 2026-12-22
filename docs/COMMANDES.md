# ORIGIN | Commandes

Sauf mention contraire, le terminal est PowerShell 5.1 et le répertoire est la racine du projet. Une commande n'entre dans « Commandes testées » qu'après une exécution réelle, consignée au [journal](JOURNAL.md).

## Machines connues

| Repère | Usage | Constaté le | Système et matériel | Outils présents | Outils absents |
| --- | --- | --- | --- | --- | --- |
| PC-A | Poste de travail | 2026-12-22 | Windows 11, Ryzen 7 7435HS, 16 Go, RTX 4050 Laptop 6 Go | Git 2.54, Rust 1.100 (MSVC), Clippy, rustfmt, Python 3.12, VirtualBox, VMware Workstation | QEMU, distribution WSL, cible Rust sans OS, modèle local |
| PC-B | PC personnel d'Anthony | Jamais inspecté | RTX 5070 Ti annoncée dans le prompt | À relever sur place | À relever sur place |

Un résultat obtenu sur une machine ne vaut pas pour l'autre. Relever PC-B avec les commandes d'inspection ci-dessous avant d'y travailler.

**Limite de PC-A.** Une règle Microsoft Defender, posée par l'administrateur du poste, bloque les exécutables fraîchement compilés. On peut y compiler NOVA, pas y lancer ses tests. Ne pas désactiver la règle, ne pas déplacer les binaires pour y échapper. Détail au journal du 2026-12-22.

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

### Essayer la proposition NOVA-1

```powershell
py -3 outils/temoin_nova1.py
```

Résultat de référence avec Python 3.12, code 0, en une seconde environ :

```text
Corpus NOVA-1 : 198 cas, 0 écart(s).
Bornes NOVA-1 : 8 cas, 0 écart(s).
Compatibilité NOVA-0 : 75 cas inchangés, 4 refus modifiés, 2000 programmes au hasard dont 705 valides, 0 écart(s).
```

Pour lancer un programme avec des boucles, par exemple les nombres premiers inférieurs à 20 :

```powershell
py -3 outils/temoin_nova1.py --executer corpus/nova-1/nombres-premiers.nova
```

La commande `nova` refuse encore ces programmes.

### Vérifier le format `.nvc` sans moteur Rust

```powershell
py -3 outils/temoin_nvc.py
```

Résultat de référence : `Format NVC-1 : 36 programmes valides, 38 fichiers invalides, 0 écart(s).`, code 0. L'outil contrôle l'exemple du contrat, les deux tables de `corpus/nvc-1`, les bornes, tous les fichiers tronqués et tous les bits inversés de l'exemple. Après un changement voulu du contrat, `--ecrire-corpus` recrée les tables : relire alors le différentiel Git avant de l'accepter.

### Éprouver le correcteur d'EVE

```powershell
py -3 eve/banc.py
```

Résultat de référence : `Banc EVE : 6 exercices, 39 candidats, graine 1, moteur témoin, 0 écart(s).`, code 0. Un écart montre le candidat, le verdict fixé d'avance et le verdict obtenu.

Pour jouer le candidat, `py -3 eve/banc.py --enonce perimetre` affiche un énoncé et `py -3 eve/banc.py --corriger perimetre target/reponse.nova` corrige une réponse. Code 0 : acceptée. Code 1 : refusée. Code 2 : mauvaise utilisation. Code 3 : moteur en panne, aucun verdict.

### Construire l'image du noyau sans la cible UEFI

```powershell
py -3 outils/image.py
```

Résultat de référence : `Constructeur d'image : 6 volumes relus, 0 écart(s).`, code 0. Rust n'est pas nécessaire. L'outil écrit des volumes, les relit avec un lecteur indépendant et vérifie que toute retouche d'une zone de gestion est remarquée.

```powershell
py -3 outils/image.py --construire --controle
```

Résultat de référence : `Images de contrôle, à ne pas démarrer : deux constructions comparées, 0 écart(s).`, code 0. Un écart nomme la règle non respectée.

### Éprouver le lanceur du noyau sans QEMU

```powershell
py -3 outils/demarrer.py
```

Résultat de référence : `Lanceur : 18 situations, 0 écart(s).`, code 0, en six secondes environ. Un faux QEMU joue chaque situation. Un écart montre le verdict obtenu et celui attendu.

```powershell
py -3 outils/integration.py
```

Résultat de référence : `Enchaînement INT-01 : 13 essais, 0 écart(s).`, code 0. Un noyau témoin en Python lit le programme dans l'image et l'exécute, d'abord correctement, puis avec un défaut connu. Un écart signifie qu'un défaut passerait inaperçu.

### Contrôler le noyau

Depuis le dossier `kernel`. La cible est donnée à la main, car la cible UEFI manque sur PC-A.

| Commande | Résultat de référence sur PC-A |
| --- | --- |
| `cargo clippy --profile kernel --target x86_64-pc-windows-msvc -- -D warnings` | `Finished`, aucun avertissement. De même avec `--features panic-test` |

Le message `unwinding panics are not supported without std` signifie que le noyau a été compilé avec les réglages du PC. Il manque alors `--profile kernel`, ou l'option `--workspace` a été utilisée à la racine. Un éditeur qui contrôle tout l'espace de travail peut aussi l'afficher, sans conséquence.

### Compiler et contrôler NOVA

Prérequis : Rust 1.85 ou plus. Aucune dépendance à télécharger.

| Commande | Résultat de référence sur PC-A | En cas d'échec |
| --- | --- | --- |
| `cargo fmt --check` | Aucune sortie, code 0. Couvre aussi le noyau | Différences affichées : lancer `cargo fmt` |
| `cargo check --all-targets` | `Finished` | Erreur de compilation située |
| `cargo test --no-run` | `Finished`, liste des binaires de test construits, aucun lancé | Erreur de compilation située |
| `cargo clippy --all-targets -- -D warnings` | `Finished`, aucun avertissement | Avertissement traité comme une erreur, à corriger |
| `cargo build --release` | `Finished`, produit `target/release/nova.exe` | Erreur de compilation située |

Ces contrôles ne disent rien du comportement du programme. Seul `cargo test`, plus bas, le fera.

### Changer de machine

GitHub sert de relais entre PC-A et PC-B. Avant de travailler :

```powershell
git pull --ff-only
```

Un refus signifie que les deux copies ont divergé. Ne rien forcer : lire `git log --oneline --graph --all -20` et décider.

## Propositions non testées

| Commande | But | Pourquoi elle attend |
| --- | --- | --- |
| Toutes celles de [VALIDATION_MAISON](VALIDATION_MAISON.md) | Tester les lots `A_VALIDER` | Exécution bloquée sur PC-A. À lancer sur une machine autorisée |
| `rustup target add x86_64-unknown-uefi`, puis `py -3 outils/image.py --construire` | Construire l'image démarrable (OS-01) | Téléchargement de 25,1 Mo depuis le serveur officiel de Rust, accord nécessaire |
| `py -3 outils/integration.py --moteur target/release/nova.exe` | Même programme sur l'hôte et dans le noyau (INT-01) | Demande `nova`, la cible UEFI et QEMU |
| `winget install SoftwareFreedomConservancy.QEMU`, puis `py -3 outils/demarrer.py --demarrer` | Démarrer ORIGIN OS dans une VM (OS-02) | Installation de 190,0 Mo, version 11.2.0, accord nécessaire |
