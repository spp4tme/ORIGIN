# ORIGIN | Commandes

Sauf mention contraire, le terminal est PowerShell 5.1 et le répertoire est la racine du projet. Une commande n'entre dans « Commandes testées » qu'après une exécution réelle, consignée au [journal](JOURNAL.md).

## Machines connues

| Repère | Usage | Constaté le | Système et matériel | Outils présents | Outils absents |
| --- | --- | --- | --- | --- | --- |
| PC-A | Poste de travail | 2026-12-22 | Windows 11, Ryzen 7 7435HS, 16 Go, RTX 4050 Laptop 6 Go | Git 2.54, Rust 1.100 (MSVC), Clippy, rustfmt, Python 3.12, QEMU 11.2.0 et cible Rust UEFI installés par Anthony, VirtualBox, VMware Workstation | Distribution WSL, modèle local |
| GitHub Windows | Validation automatique | 2026-12-22 | Windows Server 2025, machine neuve à chaque fois | Rust 1.100.1, Python 3.12.10, cible UEFI installée au passage | QEMU |
| GitHub Linux | Validation automatique, noyau | 2026-12-22 | Ubuntu 24.04, machine neuve à chaque fois | Rust 1.100.1, Python 3.12.3, QEMU 8.2.2 et la cible UEFI installés au passage | - |
| PC-B | PC personnel d'Anthony | 2026-12-22 | Windows 11, Core Ultra 7 255HX, 32 Go, RTX 5070 Ti Laptop | Git 2.53, Rust 1.100.0 (MSVC), Clippy, rustfmt, cible Rust UEFI, Python 3.14 (`py -3`), QEMU 11.2.0 | Accès GitHub en ligne de commande (`gh` non connecté) |

Un résultat obtenu sur une machine ne vaut pas pour l'autre. PC-B exécute ce qu'il compile : les tests Rust et `nova.exe` y tournent, le noyau aussi, dans QEMU.

**Limite de PC-A.** Une règle Microsoft Defender, posée par l'administrateur du poste, bloque les exécutables fraîchement compilés. On peut y compiler NOVA, pas y lancer ses tests : GitHub s'en charge. Le noyau y démarre, dans QEMU. Ne pas désactiver la règle, ne pas déplacer les binaires pour y échapper. Détail au journal du 2026-12-22.

## Commandes testées

### Inspecter la machine

Aucun prérequis. Elles ne modifient rien.

| Commande | Résultat de référence sur PC-A | En cas d'échec |
| --- | --- | --- |
| `rustc --version` | `rustc 1.100.0 (0ef1bc386 2026-11-09)` | Commande inconnue : Rust n'est pas installé ou le terminal date d'avant l'installation |
| `rustup target list --installed` | `x86_64-pc-windows-msvc`, `x86_64-unknown-uefi` | - |
| `git status --short --branch` | `## main...origin/main` | `not a git repository` : mauvais répertoire |
| `py -3 outils/relais.py` | Code 0, « Registre et cible cohérents » | Code 1 : écart de suivi décrit. Code 2 : document illisible |

### Vérifier les contrats sans moteur Rust

Prérequis : Python 3.8 ou plus. Chaque outil est une seconde implémentation d'un contrat. Il finit par `0 écart(s).` et le code 0.

| Commande | Résultat de référence |
| --- | --- |
| `py -3 outils/temoin_nova0.py` | `Corpus NOVA-0 : 79 cas` |
| `py -3 outils/temoin_nova1.py` | `Corpus NOVA-1 : 198 cas`, `Bornes NOVA-1 : 8 cas`, `Compatibilité NOVA-0 : 75 cas inchangés, 4 refus modifiés, 2000 programmes au hasard dont 705 valides` |
| `py -3 outils/temoin_nova2.py` | `Corpus NOVA-2 : 113 cas`, `Bornes NOVA-2 : 22 cas`, `Compatibilité NOVA-1 : 271 cas inchangés, 2 refus modifiés, 2000 programmes au hasard dont 1424 valides`, `Programmes au hasard : 2000` |
| `py -3 outils/temoin_nova3.py` | `Corpus NOVA-3 : 165 cas`, `Bornes NOVA-3 : 12 cas`, `Compatibilité NOVA-2 : 384 cas inchangés`, `Programmes au hasard : 2000` |
| `py -3 outils/temoin_nova4.py` | `Corpus NOVA-4 : 73 cas`, `Bornes NOVA-4 : 17 cas`, `Recherche sur le disque : 2 cas`, `Compatibilité NOVA-3 : 549 cas inchangés`, `Fichiers réunis : 2000 projets` |
| `py -3 outils/temoin_nvc.py` | `Format NVC-1 : 36 programmes valides, 38 fichiers invalides` |
| `py -3 outils/temoin_nvc2.py` | `Format NVC-2 : 121 programmes valides, 52 fichiers invalides, 19 fabriqués, 1067 programmes au hasard` |
| `py -3 outils/temoin_nvc3.py` | `Format NVC-3 : 33 programmes valides, 45 fichiers invalides, 9 fabriqués, 930 programmes au hasard` |
| `py -3 outils/temoin_nvc4.py` | `Format NVC-4 : 65 programmes valides, 56 fichiers invalides, 19 fabriqués, 989 programmes au hasard` |
| `py -3 outils/temoin_nvc5.py` | `Format NVC-5 : 16 programmes valides, 14 fichiers invalides, 8 fabriqués, 934 programmes au hasard` |

`py -3 outils/diagnostics.py` contrôle l'exemple et la fonction du contrat [VERIFIER](VERIFIER.md), avec Node s'il est installé.

En cas d'écart, l'outil affiche le cas, l'attente et ce qu'il a obtenu. L'erreur est alors dans la table du corpus, dans le contrat ou dans le témoin. Après un changement voulu d'un format, `--ecrire-corpus` recrée ses tables : relire le différentiel Git avant de l'accepter.

Sur une machine qui ne peut pas lancer `nova`, le témoin exécute aussi un programme :

```powershell
py -3 outils/temoin_nova4.py --executer examples/planning.nova
```

`py -3 outils/deploiement.py` vérifie de la même façon le calcul de [déploiement](APPEL.md) : `Exemples : un fichier ou plusieurs, mêmes affichages en 275 étapes, 0 écart(s).`, `Suite : 23 attentes recalculées, 0 écart(s).`, puis `Déploiement : 19 cas fixes et 600 au hasard, 2419 appels, graine 1, moteur témoin, 0 écart(s).` Le premier écart serait conservé dans `target/deploiement`.

Avec `--comparer target/release/nova.exe`, `temoin_nova4.py` et `temoin_nvc5.py`, les plus récents, confrontent le vrai moteur à leurs propres résultats, sur des programmes tirés au hasard. Voir [la validation](VALIDATION_MAISON.md), V-02 et V-04.

### Éprouver le correcteur d'EVE

```powershell
py -3 eve/banc.py
```

Résultat de référence : `Banc EVE : 13 exercices, 139 candidats, graines 1 2 3, moteur témoin, 0 écart(s).`, code 0. Un écart montre le candidat, le verdict fixé d'avance et le verdict obtenu.

Pour jouer le candidat, `py -3 eve/banc.py --enonce perimetre` affiche un énoncé et `py -3 eve/banc.py --corriger perimetre target/reponse.nova` corrige une réponse. Code 0 : acceptée. Code 1 : refusée. Code 2 : mauvaise utilisation. Code 3 : moteur en panne, aucun verdict.

### Construire l'image du noyau

```powershell
py -3 outils/image.py
```

Résultat de référence : `Constructeur d'image : 8 volumes relus, 0 écart(s).`, code 0. Rust n'est pas nécessaire. L'outil écrit des volumes, les relit avec un lecteur indépendant et vérifie que toute retouche d'une zone de gestion est remarquée.

```powershell
py -3 outils/image.py --construire
```

Résultat de référence : `Images : deux constructions comparées, 0 écart(s).`, code 0. Un écart nomme la règle non respectée. Sans la cible UEFI, ajouter `--controle` : les images servent alors à vérifier la construction, pas à démarrer.

### Éprouver le lanceur du noyau sans QEMU

```powershell
py -3 outils/demarrer.py
```

Résultat de référence : `Lanceur : 35 situations, 0 écart(s).`, code 0, en six secondes environ. Un faux QEMU joue chaque situation. Un écart montre le verdict obtenu et celui attendu.

```powershell
py -3 outils/ecran.py
```

Résultat de référence : `Témoin de l'écran : 14 captures, 0 écart(s).`, code 0. Il compare des captures justes ou abîmées au dessin attendu. `py -3 outils/dessin.py` vérifie de même que les dessins rangés sont à jour.

```powershell
py -3 outils/session.py
```

Résultat de référence : `Témoin de session : 18 listes, 0 écart(s).`, code 0. Un terminal de papier donne des listes de programmes justes, puis fausses. Un écart signifie que l'outil qui conduit ORIGIN OS dans QEMU laisserait passer une erreur.

```powershell
py -3 outils/taches.py
```

Résultat de référence : `Témoin des tâches : 27 noyaux de papier, 0 écart(s).`, code 0, en dix secondes environ. Deux noyaux de papier font tourner des tâches correctement, vingt-cinq ont chacun un défaut. Un écart nomme le défaut que l'outil laisserait passer.

```powershell
py -3 outils/separation.py
```

Résultat de référence : `Témoin de séparation : 10 mémoires de papier, 0 écart(s).`, code 0. Un écart signifie que l'outil laisserait passer une mémoire partagée entre deux programmes.

```powershell
py -3 outils/integration.py
```

Résultat de référence : `Enchaînement INT-01 : 35 essais, 0 écart(s).`, code 0. Un noyau témoin en Python lit le programme dans l'image et l'exécute, d'abord correctement, puis avec un défaut connu. Un écart signifie qu'un défaut passerait inaperçu.

```powershell
py -3 outils/epreuve_eve.py
```

Résultat de référence : `Épreuve d'EVE, outil : 129 situations, 0 écart(s).`, code 0, en dix secondes environ. Exports mal écrits, fragments faux, moteurs et noyaux fautifs, pannes de QEMU : un écart nomme la situation que l'outil jugerait mal.

### Ouvrir ORIGIN OS

Double-cliquer sur `ORIGIN.cmd`, ou depuis un terminal :

| Commande | Résultat de référence sur PC-A |
| --- | --- |
| `.\ORIGIN.cmd` | ORIGIN OS dans une fenêtre. Code 0 après `shutdown` |
| `.\ORIGIN.cmd mon-programme.nova` | De même, avec ce programme en plus |
| `.\ORIGIN.cmd --demo` | De même, avec vos copies des programmes de [la démonstration](DEMOS.md), jamais remplacées. Essayé sur PC-B |
| `.\ORIGIN.cmd --origine` | La démonstration d'origine, sans toucher à vos copies |
| `py -3 outils/ouvrir.py --essai` | `Ouverture : image de 10 programmes démarrée`, `Démonstration : image de 14 programmes démarrée`, puis `Lanceur : 0 écart(s).`, sans fenêtre |
| `py -3 outils/ouvrir.py --outil` | `Lanceur de fenêtre : 0 écart(s).`, sans Rust ni QEMU |

Le mode d'emploi est dans [ORIGIN-OS](ORIGIN-OS.md).

### Démarrer le noyau dans QEMU

| Commande | Résultat de référence sur PC-A |
| --- | --- |
| `py -3 outils/demarrer.py --demarrer` | Un verdict par image, tous comme prévu, 0 écart, en 45 secondes environ |
| `py -3 outils/demarrer.py --demarrer taches etroit` | Les deux essais des tâches seulement, avec la vitesse mesurée |
| `py -3 outils/demarrer.py --demarrer separation voisines` | Ce qu'un programme tente contre le noyau et ses voisins, refusé. Essayé sur PC-B |
| `py -3 outils/demarrer.py --demarrer horloge` | `ORIGIN horloge 100 tops par seconde`, à 10 près |
| `py -3 outils/integration.py --moteur temoin` | `Intégration : 17 programmes, hôte témoin Python, 0 écart(s).` |

Chaque démarrage laisse un dossier dans `target`, avec sa trace. Les captures d'écran d'un essai réussi sont effacées, sauf avec `--garder`.

### Contrôler le noyau

Depuis le dossier `kernel`, puis depuis le dossier `runner`.

| Commande | Résultat de référence sur PC-A |
| --- | --- |
| `cargo clippy --profile kernel -- -D warnings` | `Finished`, aucun avertissement |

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

Ces contrôles ne disent rien du comportement du programme. Seule l'exécution le fait.

### Exécuter NOVA

Sur une machine qui en a le droit, donc pas PC-A. Les commandes complètes sont dans [la validation](VALIDATION_MAISON.md).

| Commande | Résultat de référence sur GitHub |
| --- | --- |
| `cargo test` | 165 tests réussis, sous Windows et sous Linux |
| `cargo run -q -p nova -- run examples/tours.nova` | `42` |
| `cargo run -q -p nova -- check examples/planning.nova` | `Aucune erreur dans examples/planning.nova et son module.` Rien n'est exécuté |
| `py -3 outils/diagnostics.py --moteur target/release/nova.exe` | 622 programmes vérifiés avec `nova check --json`, 8 situations d'éditeur, 0 écart |
| `cargo run -q -p nova -- run examples/premiers.nova` | Les nombres premiers de `2` à `29`, puis `10` |
| `cargo run -q -p nova -- run examples/fonctions.nova` | `42`, puis `true` |
| `cargo run -q -p nova -- run examples/durees.nova` | `12`, `40` et `20`, chacun sous son titre, puis trois fois `-1` sans mesure |
| `cargo run -q -p nova -- call examples/calculs/deploiement.nova duree 30 4 12` | `96` |
| `cargo run -q -p nova -- call examples/calculs/durees.nova moyenne "[12, 19, 17, 40, 12]"` | `20` |
| `cargo run -q -p nova -- test examples/calculs/deploiement.test` | Une ligne par cas, puis `23 cas réussis en 643 étapes.` |
| `cargo run -q -p nova -- test examples/calculs/durees.test` | Une ligne par cas, puis `11 cas réussis en 587 étapes.` |
| `cargo run -q -p nova -- test examples/calculs/maintenance.test` | Une ligne par cas, puis `15 cas réussis en 1070 étapes.` |
| `cargo run -q -p nova -- compare examples/tours.nova` | `Affichage 1 : 42`, fin après 6 étapes, `Aucune différence entre l'interpréteur et la machine virtuelle.` |
| `cargo run -q -p nova -- compare --budget 38 examples/compte-a-rebours.nova` | `3`, `2`, `1`, `erreur[B301]` après 38 étapes, aucune différence |
| `cargo run -q -p nova -- fmt --check examples/planning.nova` | `examples/planning.nova est déjà bien présenté.` |
| `py -3 outils/presentation.py --moteur target/release/nova.exe` | 696 fichiers du corpus, 17 exemples et 300 programmes bousculés, 0 écart |
| `py -3 outils/dossier.py --essai` (Windows) | `Dossier prêt : target\demonstration, 14 fichiers`, puis `Essai du dossier : 7 commandes du guide, 3 changements, 0 écart(s).` |
| `py -3 examples/maintenance/simuler.py` | Trois sites, dont un dépassement de 6 min avec 5 postes à la fois conseillés. Code 1, car deux sites ne tiennent pas |
| `py -3 outils/maintenance.py --moteur target/release/nova.exe` | Tableau du contrat, 15 tableaux refusés, 60 sites au hasard, 0 écart |
| `py -3 outils/deploiement.py --moteur target/release/nova.exe` | Les mêmes 619 cas avec `nova call --json`, 31 demandes, puis les 6 commandes de [la démonstration](DEMOS.md), 0 écart |
| `cargo run -q -p nova -- run --budget 38 examples/compte-a-rebours.nova` | `3`, `2`, `1`, puis `erreur[B301]` en `2:1`, code 4. Avec 39 étapes, aucune erreur |
| `py -3 outils/image.py --construire` | `deux constructions comparées, 0 écart(s)` |
| `python3 outils/demarrer.py --demarrer` (Linux) | `origin : RÉUSSI`, `panique : PANIQUE`, `vide : DÉLAI DÉPASSÉ`, 0 écart |
| `python3 outils/integration.py --moteur target/release/nova` (Linux) | 17 programmes, 0 écart |
| `py -3 outils/epreuve_eve.py --moteur target/release/nova.exe` | Somme de 1 à `n` : `0`, `1`, `10` et `5050` sur le PC et dans ORIGIN OS, 0 écart. Contrat : [EPREUVE-EVE](EPREUVE-EVE.md) |

### Lire la validation automatique

Chaque envoi de code sur `main` lance [la validation](https://github.com/spp4tme/ORIGIN/actions/workflows/validation.yml) sur les machines de GitHub. Un envoi qui ne change que la documentation n'en lance pas.

1. Ouvrir la page ci-dessus et cliquer sur la dernière exécution. Vert : tout est conforme. Rouge : le nom de l'étape donne la fiche concernée.
2. Le bas de la page montre les résultats de chaque étape, sans compte. Le détail complet demande d'être connecté à GitHub.
3. Pour la relancer sans rien envoyer : **Run workflow**, à droite de la liste.

Le même résultat se lit depuis le terminal, sans compte :

```powershell
py -3 outils/validation.py --attendre
```

Résultat de référence : `Exécution n°7, commit fbcf70b : RÉUSSIE`, code 0. Code 1 : échec, avec les messages de l'étape fautive. Code 2 : résultat inconnu, par exemple si GitHub est injoignable. `--detail` ajoute les traces de chaque étape. Sans compte, GitHub accorde 60 lectures par heure. Un appel en demande six au plus, et `--attendre` une de plus par minute. Une fois la limite atteinte, la réponse donne l'heure à laquelle réessayer.

C'est la seule façon d'exécuter `nova` depuis PC-A.

### Changer de machine

GitHub sert de relais entre PC-A et PC-B. Avant de travailler :

```powershell
git pull --ff-only
```

Un refus signifie que les deux copies ont divergé. Ne rien forcer : lire `git log --oneline --graph --all -20` et décider.
