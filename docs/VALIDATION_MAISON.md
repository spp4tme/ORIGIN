# ORIGIN | Validation à domicile

PC-A compile le projet mais n'a pas le droit de lancer ce qu'il compile. GitHub exécute donc V-01 à V-08 à chaque envoi de code (D-018), et cette page sert de guide pour les rejouer sur sa propre machine.

| Validation | GitHub, Windows | GitHub, Linux | PC-B |
| --- | --- | --- | --- |
| V-01 à V-04, langage et machine virtuelle | Réussi | Réussi, tests Rust seulement | À faire |
| V-05, correcteur d'EVE | Réussi | - | À faire |
| V-06, image du noyau | Réussi | Réussi | À faire |
| V-07, premier démarrage | - | Réussi, QEMU 8.2.2 | À faire, QEMU pour Windows |
| V-08, NOVA dans le noyau | - | Réussi | À faire, QEMU pour Windows |

Dernier résultat lu : [exécution n°3](https://github.com/spp4tme/ORIGIN/actions/runs/51049828633), 2026-12-22. Pour connaître le plus récent :

```powershell
py -3 outils/validation.py
```

**Reste à faire à domicile.** Rejouer le parcours rapide sur PC-B, puis essayer QEMU pour Windows. Rien d'autre n'en dépend : le développement continue sans attendre.

## Comment s'en servir

1. Préparer la machine, une seule fois.
2. Lancer les validations dans l'ordre. Si l'une échoue, s'arrêter : les suivantes reposent sur elle.
3. Pour chaque réussite, cocher la case de PC-B, puis noter la commande et le résultat dans [le journal](JOURNAL.md).

Avec Claude Code, ouvrir le dossier et écrire `/origin-reprise` suffit : la session lira ce fichier et déroulera les commandes.

### Parcours rapide

Cinq commandes couvrent tous les contrôles automatiques de V-01 à V-05 :

```powershell
cargo test
```

```powershell
cargo build --release
```

```powershell
py -3 outils/temoin_nova0.py --comparer target/release/nova.exe --essais 2000
```

```powershell
py -3 outils/temoin_nvc.py --comparer target/release/nova.exe
```

```powershell
py -3 eve/banc.py --moteur target/release/nova.exe
```

**Attendu.** 48 tests réussis en tout (11, 4, 10, 3, 5 et 15), aucun `FAILED`, puis `0 écart(s)` à la fin de chacune des trois autres commandes. Il reste alors les démonstrations à la main de V-02, V-03 et V-04. En cas d'échec, reprendre les fiches une par une, elles vont du plus simple au plus complexe.

Le noyau demande deux installations de plus, voir plus bas. Ensuite, trois commandes couvrent V-06, V-07 et V-08 :

```powershell
py -3 outils/image.py --construire
```

```powershell
py -3 outils/demarrer.py --demarrer
```

```powershell
py -3 outils/integration.py --moteur target/release/nova.exe
```

**Attendu.** Encore `0 écart(s)` à la fin de chacune. La dernière montre le même programme NOVA donner 42 puis 63 sur le PC et dans le noyau. V-06 et V-07 ne dépendent pas des fiches précédentes.

## Préparer la machine

| Outil | Version minimale | Vérifier | Installer sous Windows |
| --- | --- | --- | --- |
| Git | 2.30 | `git --version` | `winget install Git.Git` |
| Rust | 1.85, projet écrit avec 1.100 | `rustc --version` | `winget install Rustlang.Rustup` |
| Éditeur de liens C++ | Build Tools 2022, charge « Développement Desktop en C++ » | Une compilation Rust aboutit | `winget install Microsoft.VisualStudio.2022.BuildTools`, puis cocher la charge |
| Python | 3.8 | `py -3 --version` | `winget install Python.Python.3.12` |
| Cible Rust UEFI, 25,1 Mo, pour le noyau seulement | celle de Rust | `rustup target list --installed` | `rustup target add x86_64-unknown-uefi` |
| QEMU, 190,0 Mo, pour le noyau seulement | 11.2.0 visée | `& "$env:ProgramFiles\qemu\qemu-system-x86_64.exe" --version` | `winget install SoftwareFreedomConservancy.QEMU` |

Première fois, dans le dossier parent de ton choix :

```powershell
git clone https://github.com/spp4tme/ORIGIN.git
```

Les fois suivantes, depuis la racine du projet :

```powershell
git pull --ff-only
```

**Répertoire.** Toutes les commandes de cette page se lancent depuis la racine du projet, le dossier qui contient `Cargo.toml` et `CLAUDE.md`.

## Validations

### V-01 | Premier calcul (NOVA-02)

**Prérequis.** Rust et l'éditeur de liens.

```powershell
cargo test -p nova --lib
```

```powershell
cargo test -p nova --test cli
```

**Attendu.** `test result: ok. 11 passed; 0 failed`, puis `test result: ok. 10 passed; 0 failed`. Les tests de `cli.rs` prouvent que l'exécutable affiche 42 pour `print(6 * 7);`, 63 pour `print(9 * 7);`, rend le code 1 pour un symbole invalide et le code 3 pour un fichier absent.

**En dépendent.** Lecture d'un fichier, jetons, positions, messages d'erreur, codes de retour. Tous les lots suivants reposent dessus.

**Si ça échoue.** Voir « Un test Rust échoue ». Un échec dans `lexer` ou `diagnostic` fausse les positions de toutes les autres erreurs : commencer par là.

### V-02 | Langage NOVA-0 complet (NOVA-03)

**Prérequis.** V-01 réussie. Python pour la dernière étape.

Le corpus de 79 programmes, puis les bornes du langage :

```powershell
cargo test -p nova --test corpus --test limits
```

La démonstration, l'original puis une copie à 9 tours :

```powershell
cargo run -q -p nova -- run examples/tours.nova
```

```powershell
(Get-Content examples/tours.nova) -replace '= 6;', '= 9;' | Set-Content -Encoding ascii target/tours-9.nova
```

```powershell
cargo run -q -p nova -- run target/tours-9.nova
```

Une faute volontaire :

```powershell
'print(tour * 7);' | Set-Content -Encoding ascii target/faute.nova
```

```powershell
cargo run -q -p nova -- run target/faute.nova
```

La comparaison avec le témoin Python sur 2 000 programmes tirés au hasard :

```powershell
cargo build --release
```

```powershell
py -3 outils/temoin_nova0.py --comparer target/release/nova.exe --essais 2000
```

**Attendu.**

- Corpus : `3 passed; 0 failed`. Bornes : `5 passed; 0 failed`.
- Démonstration : `42`, puis `63`.
- Faute : aucune sortie normale, un message qui commence par `target/faute.nova:1:7: erreur[N401]`, code de retour 1 (`$LASTEXITCODE`).
- Témoin : `Corpus NOVA-0 : 79 cas, 0 écart(s).` puis `Comparaison : 2000 programmes, graine 1, 0 écart(s).`

**En dépendent.** Variables, noms, priorités, débordements, bornes, démonstration du `README.md`. Puis le compilateur, la machine virtuelle et le correcteur EVE.

**Si ça échoue.** Le test du corpus affiche tous les écarts d'un coup, avec l'attente et la valeur obtenue. Le témoin affiche le programme fautif, son avis et celui du moteur. Dans les deux cas, chercher la règle dans [NOVA-0](NOVA-0.md) : si le moteur la respecte, c'est le témoin ou l'attente qui a tort. Un même tirage se rejoue avec `--graine 1`.

### V-03 | Bytecode `.nvc` (NOVA-04)

**Prérequis.** V-02 réussie, Python.

```powershell
cargo test -p nova --test bytecode
```

```powershell
py -3 outils/temoin_nvc.py
```

À la main, traduire l'exemple et regarder ses octets :

```powershell
cargo run -q -p nova -- compile examples/tours.nova target/tours.nvc
```

```powershell
Format-Hex target/tours.nvc
```

**Attendu.**

- Tests Rust : `4 passed; 0 failed`.
- Témoin : `Format NVC-1 : 36 programmes valides, 38 fichiers invalides, 0 écart(s).`
- Octets : ceux de l'exemple dans [NVC-1](NVC-1.md), suivis de `65 CB 52 FC`. 59 octets en tout.

**En dépendent.** La machine virtuelle, puis l'exécution d'un programme dans le noyau.

**Si ça échoue.** Le test affiche les octets attendus et obtenus pour chaque programme. Repérer le premier octet différent et chercher sa place dans le tableau « Fichier » de [NVC-1](NVC-1.md). Un écart sur les quatre derniers octets seulement désigne la somme de contrôle. Un écart dans les positions désigne l'analyseur. Ailleurs, c'est la traduction.

### V-04 | Machine virtuelle (NOVA-05)

**Prérequis.** V-03 réussie, avec le fichier `target/tours.nvc` qu'elle a produit. V-02 pour `target/tours-9.nova`. Python.

```powershell
cargo test -p nova --test machine
```

La démonstration, d'abord 6 tours :

```powershell
cargo run -q -p nova -- exec target/tours.nvc
```

Puis 9 tours :

```powershell
cargo run -q -p nova -- compile target/tours-9.nova target/tours-9.nvc
```

```powershell
cargo run -q -p nova -- exec target/tours-9.nvc
```

Les instructions du premier fichier :

```powershell
cargo run -q -p nova -- dump target/tours.nvc
```

La comparaison avec le témoin, fichiers abîmés compris :

```powershell
cargo build --release
```

```powershell
py -3 outils/temoin_nvc.py --comparer target/release/nova.exe
```

**Attendu.**

- Tests Rust : `15 passed; 0 failed`. Ils comparent les deux moteurs sur 5 000 programmes et soumettent 20 000 fichiers abîmés à la machine.
- Démonstration : `42`, puis `63`.
- Instructions : les sept lignes de l'exemple `nova dump` dans [NVC-1](NVC-1.md).
- Témoin : `Comparaison : 300 programmes, graine 1, 0 écart(s).`

**En dépendent.** L'exécution d'un programme NOVA dans le noyau (INT-01), la première génération par EVE (EVE-02), puis les conditions et les boucles (NOVA-09).

**Si ça échoue.** L'interpréteur fait référence. Si les deux moteurs diffèrent, le test affiche le programme et les deux résultats : réduire le programme à la main, puis lire ses instructions avec `nova dump`. Un message `défaut interne` ou une panique est toujours un défaut de la machine ou du contrôle du fichier, dans `crates/nova-vm/src`. Un fichier abîmé accepté à tort se cherche dans `program.rs`, dans l'ordre des contrôles de [NVC-1](NVC-1.md).

### V-05 | Correcteur d'EVE avec le vrai moteur (EVE-01)

**Prérequis.** V-04 réussie, `target/release/nova.exe` à jour, Python. Sans `--moteur`, le banc utilise les témoins Python. Les verdicts doivent être les mêmes.

```powershell
py -3 eve/banc.py --moteur target/release/nova.exe
```

Puis jouer soi-même le candidat. Lire un énoncé :

```powershell
py -3 eve/banc.py --enonce perimetre
```

Écrire une réponse et la faire corriger :

```powershell
'print(2 * (largeur + hauteur));' | Set-Content -Encoding ascii target/reponse.nova
```

```powershell
py -3 eve/banc.py --moteur target/release/nova.exe --corriger perimetre target/reponse.nova
```

**Attendu.**

- `Banc EVE : 6 exercices, 39 candidats, graine 1, moteur nova, 0 écart(s).` La commande lance `nova` environ 800 fois.
- `Accepté : tous les exemples et tous les cas réservés réussissent.`

**En dépendent.** Toute mesure d'une IA (EVE-02) et l'épreuve complète dans le système (INT-02).

**Si ça échoue.** Lancer la même commande sans `--moteur`. Si elle réussit, les deux moteurs ne sont pas d'accord : reprendre V-04. `Panne du moteur` avec le code 3 signifie que `nova` a répondu quelque chose d'imprévu, le candidat n'y est pour rien. Les règles de verdict sont dans [BANC-EVE](BANC-EVE.md).

### V-06 | Image du noyau (OS-01)

**Prérequis.** Rust, Python et la cible Rust UEFI du tableau ci-dessus. V-01 à V-05 ne sont pas nécessaires. QEMU non plus : rien ne démarre ici.

```powershell
py -3 outils/image.py
```

```powershell
py -3 outils/image.py --construire
```

**Attendu.**

- `Constructeur d'image : 6 volumes relus, 0 écart(s).`
- Trois images et leur empreinte, puis `Images : deux constructions comparées, 0 écart(s).` Celle de `vide.img` est la même sur toutes les machines : `5db84269068294b75b9f68273465b74964a6a2a17237fb38ce71e1f5ad385f32`.
- Une empreinte de noyau, à noter au journal. Avec la même version de Rust, une autre machine du même système retrouve la même. Avec Rust 1.100.1 : `121446ef…` sous Windows, `7d61aead…` sous Linux.

Entre Windows et Linux, seuls changent les séparateurs de chemins et l'empreinte interne (D-016). Pour comparer deux noyaux octet par octet : `py -3 outils/image.py --comparer A.efi B.efi`.

**En dépendent.** Le premier démarrage (V-07) et tout le système.

**Si ça échoue.**

- `La cible Rust x86_64-unknown-uefi n'est pas installée` : lancer la commande `rustup` du tableau.
- `deux constructions donnent deux noyaux différents` : comparer les fichiers `origin-kernel.efi` de `target/kernel/essai-1` et `essai-2` avec `fc.exe /b`. Des écarts limités aux premiers 200 octets désignent la date. Des écarts dispersés désignent un nom interne qui dépend du dossier : la seconde construction part d'une copie des sources. Voir D-016 et `kernel/.cargo/config.toml`.
- `le noyau contient un chemin de cette machine` : une option de compilation ou un paquet hors de l'espace de travail l'y a inscrit.
- L'empreinte du noyau diffère d'une autre machine du même système : comparer `rustc --version` sur les deux, puis les deux fichiers avec `--comparer`, qui montre chaque octet inexpliqué.
- `undefined symbol` pendant la compilation : relever le nom. Une fonction de base attendue de la cible UEFI manque.
- Un autre `ÉCART` nomme la règle non respectée. Elle est dans `defauts_efi` ou `lire_volume`, dans `outils/image.py`.

### V-07 | Premier démarrage (OS-02)

**Prérequis.** V-06 réussie et QEMU. Le lanceur le trouve seul dans son dossier d'installation habituel.

```powershell
py -3 outils/demarrer.py
```

```powershell
py -3 outils/demarrer.py --demarrer
```

**Attendu.**

- `Lanceur : 18 situations, 0 écart(s).`
- `origin : RÉUSSI` avec ses quatre lignes, `panique : PANIQUE` avec le fichier et la ligne de la panique, `vide : DÉLAI DÉPASSÉ` au bout de 30 secondes.
- `Démarrage : 3 image(s), 0 écart(s).`
- Noter au journal la version de QEMU, la durée d'`origin` et la mémoire annoncée.

**En dépendent.** L'exécution de NOVA dans le noyau (INT-01), puis les interruptions, la mémoire et les tâches (SYS-01).

**Si ça échoue.** Chaque essai laisse son dossier, indiqué à l'écran : `trace.txt` pour le port série, `qemu.txt` pour les messages de QEMU. Pour ne relancer qu'une image : `py -3 outils/demarrer.py --demarrer origin`.

| Verdict | Piste |
| --- | --- |
| LANCEMENT IMPOSSIBLE | Lire `qemu.txt`. Une option peut être refusée par cette version. QEMU installé ailleurs : ajouter `--qemu` et son chemin |
| DÉLAI DÉPASSÉ, aucune ligne `ORIGIN` | Lire `trace.txt`. Presque vide : machine lente, essayer `--delai 180`. Avec un message du micrologiciel : il n'a pas reconnu l'image |
| DÉLAI DÉPASSÉ après `ORIGIN fin` | Le noyau marche, mais le micrologiciel ignore l'extinction. Voir `shut_down` dans `kernel/src/machine.rs` |
| TRACE INCORRECTE, aucune ligne `ORIGIN` | La VM s'est arrêtée avant le port série. Suspecter `leave_firmware` dans `kernel/src/machine.rs` |
| TRACE INCORRECTE, lignes manquantes | Le défaut est juste après la dernière ligne reçue, dans `kernel/src/main.rs` |
| PANIQUE sur `origin` | La ligne de panique donne le fichier et la ligne du noyau |

### V-08 | Le même programme sur le PC et dans le noyau (INT-01)

**Prérequis.** V-04 et V-07 réussies, `target/release/nova.exe` à jour.

```powershell
cargo build --release
```

```powershell
py -3 outils/integration.py
```

```powershell
py -3 outils/integration.py --moteur target/release/nova.exe
```

**Attendu.**

- `Enchaînement INT-01 : 13 essais, 0 écart(s).`
- Quatre fois `même résultat sur l'hôte et dans le noyau`, avec ces lignes entre la mémoire et la fin :

| Programme | Lignes du noyau |
| --- | --- |
| `tours-6` | `ORIGIN programme FC52CB65`, `42`, `ORIGIN programme fini 6 etapes` |
| `tours-9` | `ORIGIN programme 5D6BCCDF`, `63`, `ORIGIN programme fini 6 etapes` |
| `deborde` | `ORIGIN programme E7CB217C`, `7`, `ORIGIN programme arrete 2:27: erreur[N501]` et la suite du message |
| `abime` | `ORIGIN programme refuse +55: erreur[B107]` et la suite du message |

- `Intégration : 4 programmes, 0 écart(s).`

**En dépendent.** Console, fichiers et shell (SYS-02), exécution d'un programme écrit par EVE (INT-02).

**Si ça échoue.** Le dossier de l'épreuve est affiché. Il contient les sources, les `.nvc`, les images et un sous-dossier par démarrage.

| Écart | Piste |
| --- | --- |
| `le fichier compilé n'est pas celui du témoin` | Reprendre V-03 |
| `l'hôte donne ...` | Reprendre V-04 |
| Le noyau dit `programme absent` | Le micrologiciel n'a pas trouvé `ORIGIN\INIT.NVC` sur l'image |
| Le noyau dit `programme illisible` | Le code vient du micrologiciel. Voir `read_file` dans `kernel/src/machine.rs` |
| Fichier correct mais refusé par le noyau | Lecture incomplète. Comparer l'octet signalé à la taille du fichier |
| Valeur ou nombre d'étapes différent de l'hôte | La machine virtuelle se comporte autrement dans le noyau : profil `kernel` du fichier `Cargo.toml` de la racine |

## Diagnostic

### Un test Rust échoue

1. Repérer dans la sortie le bloc `---- nom_du_test stdout ----`. Il donne la valeur obtenue et la valeur attendue.
2. Relancer ce test seul :

```powershell
cargo test -p nova nom_du_test -- --nocapture
```

3. Comparer avec le contrat, [NOVA-0](NOVA-0.md). C'est lui qui tranche entre le test et le moteur.
4. Corriger, relancer le test, puis toute la validation. Ne jamais modifier une attente pour faire passer un test sans l'expliquer au journal.

### Autres symptômes

| Symptôme | Cause probable | Que faire |
| --- | --- | --- |
| `Accès refusé (os error 5)` au lancement d'un test | La protection de Windows bloque aussi cette machine | Ne pas la désactiver. Noter le lot comme bloqué et utiliser une autre machine |
| `linker 'link.exe' not found` | Build Tools C++ absents | Installer la charge « Développement Desktop en C++ » |
| `requires rustc 1.85` | Rust trop ancien | `rustup update stable` |
| `py` n'est pas reconnu | Lanceur Python absent | Réinstaller Python, ou utiliser `python` |
| `could not find Cargo.toml` | Mauvais répertoire | Revenir à la racine du projet |
| Accents illisibles dans la console | Encodage du terminal | Sans conséquence. `chcp 65001` les rétablit |
| `git pull` refuse d'avancer | Les deux copies ont divergé | Ne rien forcer. Lire `git log --oneline --graph --all -20` |

## Checklist

Cocher en remplaçant `[ ]` par `[x]`, seulement après avoir vu le résultat attendu.

### Sur GitHub, cochée d'après l'exécution n°3

- [x] **V-01, premier calcul** (NOVA-02). Débloque V-02.
  - [x] Bibliothèque : 11 tests
  - [x] Exécutable : 10 tests
- [x] **V-02, langage NOVA-0 complet** (NOVA-03). Débloque V-03.
  - [x] Corpus : 3 tests, bornes : 5 tests
  - [x] Démonstration : 42, puis 63
  - [x] Faute volontaire : erreur N401, code 1
  - [x] Témoin : 2 000 programmes, 0 écart
- [x] **V-03, bytecode** (NOVA-04). Débloque V-04.
  - [x] Compilateur : 4 tests
  - [x] Octets de l'exemple conformes au contrat
- [x] **V-04, machine virtuelle** (NOVA-05). Débloque V-05, INT-01 et EVE-02.
  - [x] Machine : 15 tests
  - [x] Démonstration sans le source : 42, puis 63
  - [x] Instructions de l'exemple conformes au contrat
  - [x] Témoin : 300 programmes, 0 écart
- [x] **V-05, correcteur d'EVE** (EVE-01). Débloque EVE-02.
  - [x] Banc avec `nova` : 39 candidats, 0 écart
  - [x] Réponse écrite à la main acceptée
- [x] **V-06, image du noyau** (OS-01). Débloque V-07.
  - [x] Constructeur : 6 volumes, 0 écart
  - [x] Deux constructions identiques avec la cible UEFI
  - [x] Empreinte du noyau notée au journal
- [x] **V-07, premier démarrage** (OS-02). Débloque INT-01 et SYS-01.
  - [x] Lanceur : 18 situations, 0 écart
  - [x] `origin` : RÉUSSI, `panique` : PANIQUE, `vide` : DÉLAI DÉPASSÉ
  - [x] Version de QEMU et durée notées au journal
- [x] **V-08, NOVA dans le noyau** (INT-01). Débloque SYS-02 et INT-02.
  - [x] Enchaînement avec le noyau témoin : 13 essais, 0 écart
  - [x] 42 puis 63, identiques sur le PC et dans le noyau
  - [x] Débordement et fichier abîmé : même erreur que sur le PC

### Sur PC-B, à domicile

- [ ] **Machine prête.** Projet cloné ou à jour, versions de Rust et de Python notées dans [COMMANDES](COMMANDES.md)
- [ ] **V-01 à V-05.** Parcours rapide : tous les tests réussis, 0 écart pour chaque témoin
- [ ] **V-06.** Empreinte du noyau identique à celle de GitHub sous Windows, à version de Rust égale
- [ ] **V-07.** Trois verdicts prévus avec QEMU pour Windows, version et durée notées au journal
- [ ] **V-08.** 42 puis 63, identiques sur le PC et dans le noyau

## Consigner un résultat

À copier dans le journal, une entrée par validation :

```text
### AAAA-MM-JJ HH:MM UTC | S02 | V-01, NOVA-02

- Machine : PC-B, Windows ?, rustc ?
- `cargo test -p nova` : RÉUSSI ou ÉCHEC, N tests passés, N échecs.
- En cas d'échec : nom du test, valeur obtenue, valeur attendue.
- Prochain geste :
```
