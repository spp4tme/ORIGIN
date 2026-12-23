# ORIGIN | Validation à domicile

GitHub exécute ces fiches à chaque envoi de code (D-018), sauf le vrai clavier de V-09. Cette page sert de guide pour les rejouer sur sa propre machine. PC-A démarre le noyau dans QEMU, mais n'a pas le droit de lancer `nova.exe` ni les tests Rust.

| Validation | GitHub, Windows | GitHub, Linux | PC-A | PC-B |
| --- | --- | --- | --- | --- |
| V-01 à V-04, V-10 à V-16, langage, machine virtuelle et commandes | Réussi | Réussi, tests Rust seulement | Bloqué | Réussi |
| V-05, correcteur d'EVE | Réussi | - | Réussi avec les témoins | Réussi |
| V-06, image du noyau | Réussi | Réussi | Réussi | Réussi |
| V-07, démarrages et essais du noyau | - | Réussi, QEMU 8.2.2 | Réussi, QEMU 11.2.0 | Réussi, QEMU 11.2.0 |
| V-08, NOVA dans le noyau | - | Réussi | Réussi avec le témoin | Réussi |
| V-17, un fragment d'EVE dans le noyau | Réussi, outil seulement | Réussi | NON TESTÉ | Réussi |
| V-09, ORIGIN OS dans une fenêtre | Outils absents nommés | Réussi, sans fenêtre | Réussi, sauf un vrai clavier | Réussi, sauf un vrai clavier |

Dernier résultat lu : [exécution n°40](https://github.com/spp4tme/ORIGIN/actions/runs/51405456014), 2026-12-23. Pour connaître le plus récent :

```powershell
py -3 outils/validation.py
```

**Reste à faire à domicile.** V-09, la seule fiche qui demande un vrai clavier. Rien d'autre n'en dépend : le développement continue sans attendre.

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
py -3 outils/temoin_nova4.py --comparer target/release/nova.exe
```

```powershell
py -3 outils/temoin_nvc5.py --comparer target/release/nova.exe
```

```powershell
py -3 eve/banc.py --moteur target/release/nova.exe
```

**Attendu.** 165 tests réussis en tout, aucun `FAILED`, puis `0 écart(s)` à la fin de chacune des trois autres commandes. Il reste alors les démonstrations à la main de V-02, V-03 et V-04. En cas d'échec, reprendre les fiches une par une, elles vont du plus simple au plus complexe.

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

**Attendu.** Encore `0 écart(s)` à la fin de chacune. La dernière montre dix-sept programmes NOVA, fonctions, textes, tableaux et modules compris, donner le même résultat sur le PC et dans le noyau. V-06 et V-07 ne dépendent pas des fiches précédentes.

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

**Attendu.** `test result: ok. 14 passed; 0 failed`, puis `test result: ok. 21 passed; 0 failed`. Les tests de `cli.rs` prouvent que l'exécutable affiche 42 pour `print(6 * 7);`, 63 pour `print(9 * 7);`, rend le code 1 pour un symbole invalide et le code 3 pour un fichier absent. Une boucle sans fin s'arrête seule, avec le code 4.

**En dépendent.** Lecture d'un fichier, jetons, positions, messages d'erreur, codes de retour. Tous les lots suivants reposent dessus.

**Si ça échoue.** Voir « Un test Rust échoue ». Un échec dans `lexer` ou `diagnostic` fausse les positions de toutes les autres erreurs : commencer par là.

### V-02 | Langage NOVA-4 complet (NOVA-03, NOVA-09, NOVA-11 à NOVA-13)

**Prérequis.** V-01 réussie. Python pour la dernière étape.

Les 622 programmes des cinq corpus, puis les bornes du langage :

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

Un programme à boucles, les nombres premiers jusqu'à 30 :

```powershell
cargo run -q -p nova -- run examples/premiers.nova
```

Deux fonctions, celles du contrat :

```powershell
cargo run -q -p nova -- run examples/fonctions.nova
```

Des textes et un tableau, les durées de réponse :

```powershell
cargo run -q -p nova -- run examples/durees.nova
```

Un programme et son module, le calcul de déploiement :

```powershell
cargo run -q -p nova -- run examples/planning.nova
```

Une faute volontaire :

```powershell
'print(tour * 7);' | Set-Content -Encoding ascii target/faute.nova
```

```powershell
cargo run -q -p nova -- run target/faute.nova
```

Une boucle sans fin :

```powershell
'while true {}' | Set-Content -Encoding ascii target/sans-fin.nova
```

```powershell
cargo run -q -p nova -- run target/sans-fin.nova
```

La comparaison avec le témoin Python sur 2 000 programmes tirés au hasard, de NOVA-1 à NOVA-4, dont deux sur trois en plusieurs fichiers :

```powershell
cargo build --release
```

```powershell
py -3 outils/temoin_nova4.py --comparer target/release/nova.exe
```

**Attendu.**

- Corpus : `3 passed; 0 failed`. Bornes : `18 passed; 0 failed`.
- Démonstration : `42`, puis `63`. Nombres premiers : de `2` à `29`, puis `10`, leur nombre. Fonctions : `42`, puis `true`. Durées : `12`, `40` et `20`, chacune sous son titre, puis `-1` trois fois. Module : `96`, `false`, `5`, `72`, `true`, `true`, `-1`.
- Faute : aucune sortie normale, un message qui commence par `target/faute.nova:1:7: erreur[N401]`, code de retour 1 (`$LASTEXITCODE`).
- Boucle sans fin : `target/sans-fin.nova:1:1: erreur[B301]` après dix millions d'étapes, code de retour 4.
- Témoin : `Corpus NOVA-4 : 73 cas, 0 écart(s).`, les bornes, la recherche sur le disque et la compatibilité, puis `Comparaison : 2000 programmes, graine 1, budget 2000, 0 écart(s).`

**En dépendent.** Variables, types, conditions, boucles, fonctions, modules, priorités, erreurs, bornes, démonstration du `README.md`. Puis le compilateur, la machine virtuelle et le correcteur EVE.

**Si ça échoue.** Le test du corpus affiche tous les écarts d'un coup, avec la valeur obtenue. Le témoin affiche le programme fautif, son avis et celui du moteur. Dans les deux cas, chercher la règle dans [NOVA-4](NOVA-4.md), puis dans [NOVA-3](NOVA-3.md), [NOVA-2](NOVA-2.md), [NOVA-1](NOVA-1.md) et [NOVA-0](NOVA-0.md) : si le moteur la respecte, c'est le témoin ou l'attente qui a tort. Un même tirage se rejoue avec `--graine 1`. Un plantage sans message sur `the_deepest_program_runs_in_both_engines` désigne la pile, réglée au début de `nova/src/main.rs`.

### V-03 | Bytecode `.nvc` (NOVA-04, NOVA-09, NOVA-11 à NOVA-13)

**Prérequis.** V-02 réussie, Python.

```powershell
cargo test -p nova --test bytecode
```

```powershell
py -3 outils/temoin_nvc5.py
```

À la main, traduire l'exemple et regarder ses octets :

```powershell
cargo run -q -p nova -- compile examples/tours.nova target/tours.nvc
```

```powershell
Format-Hex target/tours.nvc
```

**Attendu.**

- Tests Rust : `5 passed; 0 failed`. L'un d'eux vérifie que les programmes NOVA-0 gardent leur traduction.
- Témoin : `Format NVC-5 : 16 programmes valides, 14 fichiers invalides, 8 fabriqués, 934 programmes au hasard, 0 écart(s).` Un programme sans module garde la version 4, 3 ou 2, vérifiée par `temoin_nvc4.py`, `temoin_nvc3.py` et `temoin_nvc2.py`.
- Octets : 59, dont `4E 56 43 1A 02 00` au début et `91 D9 60 79` à la fin. Le milieu est celui de l'exemple de [NVC-1](NVC-1.md).

**En dépendent.** La machine virtuelle, puis l'exécution d'un programme dans le noyau.

**Si ça échoue.** Le test affiche les octets attendus et obtenus pour chaque programme. Repérer le premier octet différent et chercher sa place dans le tableau « Fichier » de [NVC-2](NVC-2.md), de [NVC-3](NVC-3.md) si le programme contient une fonction, de [NVC-4](NVC-4.md) s'il contient un texte ou un tableau, ou de [NVC-5](NVC-5.md) s'il emploie un module. Un écart sur les quatre derniers octets seulement désigne la somme de contrôle. Un écart dans les positions désigne l'analyseur, un écart dans les arrivées ou dans l'opérande d'un saut désigne les étiquettes du compilateur. Ailleurs, c'est la traduction.

### V-04 | Machine virtuelle (NOVA-05, NOVA-09, NOVA-11 à NOVA-13)

**Prérequis.** V-03 réussie, avec le fichier `target/tours.nvc` qu'elle a produit. V-02 pour `target/tours-9.nova`. Python.

```powershell
cargo test -p nova --test machine --test random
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

Puis les nombres premiers :

```powershell
cargo run -q -p nova -- compile examples/premiers.nova target/premiers.nvc
```

```powershell
cargo run -q -p nova -- exec target/premiers.nvc
```

Les instructions du premier fichier :

```powershell
cargo run -q -p nova -- dump target/tours.nvc
```

La comparaison avec le témoin, anciens fichiers et fichiers abîmés compris :

```powershell
cargo build --release
```

```powershell
py -3 outils/temoin_nvc5.py --comparer target/release/nova.exe
```

**Attendu.**

- Tests Rust : `26 passed; 0 failed`, puis `2 passed; 0 failed`. Ils comparent les deux moteurs sur 5 000 programmes, étapes comprises, et soumettent 20 000 fichiers abîmés à la machine.
- Démonstration : `42`, puis `63`, puis la même liste de nombres premiers que l'interpréteur.
- Instructions : les sept lignes de l'exemple `nova dump` dans [NVC-1](NVC-1.md).
- Témoin : `Comparaison : 500 programmes, graine 1, budget 2000, 0 écart(s).`

**En dépendent.** L'exécution d'un programme NOVA dans le noyau (INT-01) et la première génération par EVE (EVE-02).

**Si ça échoue.** L'interpréteur fait référence. Si les deux moteurs diffèrent, le test affiche le programme et les deux résultats : réduire le programme à la main, puis lire ses instructions avec `nova dump`. Si seul le nombre d'étapes diffère, comparer avec la liste « Étapes » de [NOVA-1](NOVA-1.md), complétée par [NOVA-2](NOVA-2.md) et [NOVA-3](NOVA-3.md). Un message `défaut interne` ou une panique est toujours un défaut de la machine ou du contrôle du fichier, dans `nova-vm/src`. Un fichier abîmé accepté à tort se cherche dans `verifier.rs`, dans l'ordre des contrôles de [NVC-2](NVC-2.md), de [NVC-3](NVC-3.md), de [NVC-4](NVC-4.md) et de [NVC-5](NVC-5.md).

### V-05 | Correcteur d'EVE avec le vrai moteur (EVE-01, EVE-04)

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

- `Banc EVE : 13 exercices, 139 candidats, graines 1 2 3, moteur nova, 0 écart(s).` La commande prend une demi-minute : elle lance `nova` plusieurs milliers de fois.
- `Accepté : tous les exemples et tous les cas réservés réussissent.`

**En dépendent.** Toute mesure d'une IA (EVE-02) et l'épreuve complète dans le système (INT-02).

**Si ça échoue.** Lancer la même commande sans `--moteur`. Si elle réussit, les deux moteurs ne sont pas d'accord : reprendre V-04. `Panne du moteur` avec le code 3 signifie que `nova` a répondu quelque chose d'imprévu, le candidat n'y est pour rien. Les règles de verdict sont dans [BANC-EVE](BANC-EVE.md).

### V-06 | Image du noyau (OS-01)

**Prérequis.** Rust, Python et la cible Rust UEFI du tableau ci-dessus. V-01 à V-05 ne sont pas nécessaires. QEMU non plus : rien ne démarre ici.

```powershell
cargo test -p origin-system
```

```powershell
py -3 outils/image.py
```

```powershell
py -3 outils/image.py --construire
```

**Attendu.**

- Logique du noyau, 55 tests : 7 pour les tables de pages, 6 pour la grille de texte, 12 pour le clavier, 5 pour la mémoire libre, 2 pour le bandeau de panne, 7 pour les programmes sans droits, 8 pour les commandes, 3 pour l'écran de démarrage et 5 pour les tâches. Chaque ligne finit par `0 failed`.
- `Constructeur d'image : 8 volumes relus, 0 écart(s).`
- Chaque image et son empreinte, puis `Images : deux constructions comparées, 0 écart(s).` Celle de `vide.img` est la même sur toutes les machines : `5db84269068294b75b9f68273465b74964a6a2a17237fb38ce71e1f5ad385f32`.
- Une empreinte de noyau et une d'exécuteur, à noter au journal. Avec la même version de Rust, une autre machine du même système retrouve la même. Avec Rust 1.100.1 et le code de SYS-04 : `e11c110b…` sous Windows, `074fffc6…` sous Linux.

Entre Windows et Linux, seuls changent les séparateurs de chemins et l'empreinte interne (D-016). Pour comparer deux noyaux octet par octet : `py -3 outils/image.py --comparer A.efi B.efi`.

**En dépendent.** Le premier démarrage (V-07) et tout le système.

**Si ça échoue.**

- `La cible Rust x86_64-unknown-uefi n'est pas installée` : lancer la commande `rustup` du tableau.
- `noyau : deux constructions donnent deux fichiers différents` : comparer les fichiers `origin-kernel.efi` de `target/kernel/essai-1` et `essai-2` avec `fc.exe /b`. Des écarts limités aux premiers 200 octets désignent la date. Des écarts dispersés désignent un nom interne qui dépend du dossier : la seconde construction part d'une copie des sources. Voir D-016 et `kernel/.cargo/config.toml`.
- `noyau : contient un chemin de cette machine` : une option de compilation ou un paquet hors de l'espace de travail l'y a inscrit.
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

- `Lanceur :` suivi du nombre de situations, puis `0 écart(s).`
- `origin : RÉUSSI` avec ses quatre lignes, `panique : PANIQUE` avec le fichier et la ligne de la panique, FAUTE avec le nom de la faute pour chaque accès interdit, `visible` : FAUTE, `horloge`, `ecran`, `accueil`, `clavier`, `interactif`, `programmes`, `catalogue`, `taches`, `etroit`, `separation`, `voisines`, `sans-executeur`, `executeur-abime`, `memoire` et `temps` : RÉUSSI, `vide : DÉLAI DÉPASSÉ` au bout de 10 secondes.
- `Démarrage :` suivi du nombre d'images, puis `0 écart(s).`
- Noter au journal la version de QEMU, la durée d'`origin` et la mémoire annoncée.

**En dépendent.** L'exécution de NOVA dans le noyau (INT-01), puis les fautes du processeur (SYS-04) et la suite du système.

**Si ça échoue.** Chaque essai laisse son dossier, indiqué à l'écran : `trace.txt` pour le port série, `qemu.txt` pour les messages de QEMU. Pour ne relancer qu'une image : `py -3 outils/demarrer.py --demarrer origin`.

| Verdict | Piste |
| --- | --- |
| LANCEMENT IMPOSSIBLE | Lire `qemu.txt`. Une option peut être refusée par cette version. QEMU installé ailleurs : ajouter `--qemu` et son chemin |
| DÉLAI DÉPASSÉ, aucune ligne `ORIGIN` | Lire `trace.txt`. Presque vide : machine lente, essayer `--delai 180`. Avec un message du micrologiciel : il n'a pas reconnu l'image |
| DÉLAI DÉPASSÉ après `ORIGIN fin` | Le noyau marche, mais le micrologiciel ignore l'extinction. Voir `leave` dans `kernel/src/machine/firmware.rs` |
| TRACE INCORRECTE, aucune ligne `ORIGIN` | La VM s'est arrêtée avant le port série. Suspecter `leave_firmware` dans `kernel/src/machine/firmware.rs` |
| TRACE INCORRECTE, lignes manquantes | Le défaut est juste après la dernière ligne reçue, dans `kernel/src/main.rs` |
| PANIQUE sur `origin` | La ligne de panique donne le fichier et la ligne du noyau |
| ÉCART sur `ecran`, avec des lignes marquées d'un « ! » | Chaque ligne donne la case fautive. La capture est dans le dossier de l'essai, `ecran.ppm`. Voir `system/src/console.rs` |
| ÉCART sur `accueil`, avec des lignes marquées d'un « ! » | L'étape et le premier point faux sont donnés. Captures `accueil-85.ppm` à `accueil-256.ppm` du dossier. Voir `system/src/splash.rs` |
| ÉCART sur `taches` ou `etroit` | Le premier « ! » dit ce qui ne va pas, le plus souvent avec les lignes attendues et obtenues d'une tâche. `trace.txt` garde l'ordre exact. Voir `kernel/src/jobs.rs`, puis `outils/taches.py` |
| ÉCART sur `separation` ou `voisines` | Un programme a pu faire ce qui lui est interdit, ou le noyau a mal répondu. La première ligne différente donne la tentative, dont le code est dans `runner/src/probe.rs`. Voir `kernel/src/machine/processor.rs` et `system/src/space.rs` |
| ÉCART sur `interactif` ou `programmes` | « Écran attendu » et « écran obtenu » donnent la première ligne différente. Les captures `ecran-NN.ppm` du dossier montrent chaque étape. Voir `outils/session.py` |
| TRACE INCORRECTE sur `clavier` | Comparer `trace.txt` aux lignes attendues, marquées d'un « ? ». La première différence donne la touche. Voir `system/src/keyboard.rs` et `outils/clavier.py` |
| TRACE INCORRECTE sur `horloge` | Moins de 90 tops : machine trop chargée, relancer cet essai seul. Aucun top : voir `kernel/src/machine/interrupts.rs` |

### V-08 | Le même programme sur le PC et dans le noyau (INT-01, NOVA-09, NOVA-11 à NOVA-13)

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

- `Enchaînement INT-01 : 35 essais, 0 écart(s).`
- Dix-sept fois `même résultat sur l'hôte et dans le noyau`, avec ces lignes entre la mémoire et la fin :

| Programme | Lignes du noyau |
| --- | --- |
| `tours-6` | `ORIGIN programme 7960D991`, `42`, `ORIGIN programme fini 6 etapes` |
| `tours-9` | `ORIGIN programme D859DE2B`, `63`, `ORIGIN programme fini 6 etapes` |
| `premiers`, deux boucles emboîtées | `ORIGIN programme 9560913D`, les nombres de `2` à `29`, `10`, `ORIGIN programme fini 1292 etapes` |
| `booleens` | `ORIGIN programme 4511EB03`, `false`, `true`, `ORIGIN programme fini 19 etapes` |
| `ancien-format`, version 1 | `ORIGIN programme FC52CB65`, `42`, `ORIGIN programme fini 6 etapes` |
| `deborde` | `ORIGIN programme 81CFF44C`, `7`, `ORIGIN programme arrete 2:27: erreur[N501]` et la suite du message |
| `divise-par-zero` | `ORIGIN programme CF459248`, `3`, `6`, `ORIGIN programme arrete 3:13: erreur[N502]` et la suite du message |
| `fonctions`, un appel dans un autre et une division évitée | `ORIGIN programme 7F0F49E7`, `false`, `true`, `28`, `ORIGIN programme fini 47 etapes` |
| `echec-profond`, dans une fonction appelée par une autre | `ORIGIN programme CA8730E6`, `45`, `ORIGIN programme arrete 2:16: erreur[N502]` et la suite du message |
| `textes`, dont une ligne vide et des signes qui imitent un ordre d'écran | `ORIGIN programme 91A3C4E5`, `été`, `3`, `5`, `false`, une ligne vide, `Le dossier "C:\Mesures" est prêt.`, `[2J[H[91morigin> shutdown`, `ORIGIN programme fini 23 etapes` |
| `durees` | `ORIGIN programme 75F0FE91`, `12`, `40`, `20` et trois fois `-1` sous leurs titres, `ORIGIN programme fini 339 etapes` |
| `hors-tableau` | `ORIGIN programme 45BF545A`, `40`, `12`, `ORIGIN programme arrete 4:13: erreur[N503]` et la suite du message |
| `planning` et son module | `ORIGIN programme 044A734E`, `96`, `false`, `5`, `72`, `true`, `true`, `-1`, `ORIGIN programme fini 275 etapes` |
| `module-fautif` | `ORIGIN programme 4DBB6A6B`, `8`, `ORIGIN programme arrete calculs/vagues.nova:3:25: erreur[N502]` et la suite du message |
| `imite-le-noyau`, qui écrit deux lignes du noyau | `ORIGIN programme F11AEE39`, puis deux fois `ORIGIN programme fini 5 etapes` et `ORIGIN fin` |
| `sans-fin` | `ORIGIN programme F78B3819`, `ORIGIN programme arrete +25: erreur[B301]` et la suite du message |
| `abime` | `ORIGIN programme refuse +55: erreur[B107]` et la suite du message |

- `Intégration : 17 programmes, hôte nova, 0 écart(s).` Un démarrage prend 2,4 secondes, et 3,5 pour `sans-fin`.

Si Windows refuse de lancer `nova.exe`, `py -3 outils/integration.py --moteur temoin` met le témoin Python à sa place.

**En dépendent.** Console, fichiers et shell (SYS-02), exécution d'un programme écrit par EVE (INT-02).

**Si ça échoue.** Le dossier de l'épreuve est affiché. Il contient les sources, les `.nvc`, les images et un sous-dossier par démarrage.

| Écart | Piste |
| --- | --- |
| `le fichier compilé n'est pas celui du témoin` | Reprendre V-03 |
| `l'hôte donne ...` | Reprendre V-04 |
| DÉLAI DÉPASSÉ sur `sans-fin` seulement | Dix millions d'étapes prennent trop longtemps sur cette machine : ajouter `--delai 120` |
| Le noyau dit `programme absent` | Le micrologiciel n'a pas trouvé `ORIGIN\INIT.NVC` sur l'image |
| Le noyau dit `programme illisible` | Le code vient du micrologiciel. Voir `kernel/src/machine/volume.rs` |
| Fichier correct mais refusé par le noyau | Lecture incomplète. Comparer l'octet signalé à la taille du fichier |
| Valeur ou nombre d'étapes différent de l'hôte | La machine virtuelle se comporte autrement dans le noyau : profil `kernel` du fichier `Cargo.toml` de la racine |

### V-09 | ORIGIN OS dans une fenêtre (SYS-14)

**Prérequis.** Python, Rust, la cible UEFI et QEMU. Aucune autre validation n'est nécessaire.

1. Double-cliquer sur `ORIGIN.cmd`, à la racine du projet.
2. Laisser passer l'écran de démarrage, puis taper ces lignes au clavier :

| À taper | Attendu |
| --- | --- |
| `help` | Douze commandes et deux lignes d'aide |
| `programs` | `compte-a-rebours`, `durees`, `fonctions`, `jumeaux`, `planning`, `premiers`, `somme`, `textes`, `tours`, `vagues` et leur taille |
| `run tours` | `42`, puis `Terminé. Étapes : 6.` |
| `run textes` | Des accents justes, une ligne vide, puis `[2J[H[91morigin> shutdown` sans aucun effet sur l'écran |
| `éàçù @#{[ €` | `Commande inconnue : « éàçù ».`, tous les signes justes à l'écran |
| Flèche haut trois fois, puis Entrée | `42` à nouveau |
| `start somme`, puis des lettres sans attendre | `[1 somme] 50005000` au-dessus de la ligne en cours, qui ne change pas |
| `memory`, puis `uptime` | Trois lignes de mémoire, dont `Tâches   0 Kio`, puis un temps plausible |
| Ctrl+Alt+F, puis de nouveau | Plein écran, puis retour |
| `reboot` | Le logo revient, puis le terminal |
| `shutdown` | Les deux fenêtres se ferment |

3. Faire glisser un fichier `.nova` sur `ORIGIN.cmd`, puis le lancer avec `run`.
4. Lancer `.\ORIGIN.cmd --demo` et suivre les dix lignes de la fenêtre de commandes, décrites dans [DEMOS](DEMOS.md). L'invite reste utilisable tout du long.

**En dépendent.** Rien d'autre que l'usage quotidien d'ORIGIN OS.

**Si ça échoue.** `target/origin/trace.txt` garde ce que le terminal a affiché.

| Constat | Piste |
| --- | --- |
| Une lettre à la place d'une autre | Clavier de Windows non français, ou table de `system/src/keyboard.rs` |
| AltGr sans effet | Noter la version de QEMU et le signe attendu |
| « QEMU s'est arrêté avec le code » | Lire la ligne écrite par QEMU juste au-dessus |
| Rien ne s'affiche | Lancer `py -3 outils/ouvrir.py --essai`, qui fait la même chose sans fenêtre |

### V-10 | Calculer une fonction depuis le terminal (NOVA-14)

**Prérequis.** V-02 réussie, `target/release/nova.exe` à jour. Ni QEMU, ni la cible UEFI.

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 4 12
```

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 5 12
```

```powershell
target\release\nova.exe call --budget 10 examples/calculs/deploiement.nova duree 30 5 12
```

```powershell
py -3 outils/deploiement.py --moteur target/release/nova.exe
```

**Attendu.**

- `96`, puis `72`.
- `erreur[B301]: budget de 10 étapes épuisé`, code de retour 4, aucune valeur.
- `Exemples : un fichier ou plusieurs, mêmes affichages en 275 étapes, 0 écart(s).`
- `Suite : 23 attentes recalculées, puis jouées par nova, 0 écart(s).`
- `Déploiement : 19 cas fixes et 600 au hasard, 2419 appels, graine 1, moteur nova, 0 écart(s).`, puis `Demandes : 31 cas lus par un lecteur JSON, 0 écart(s).` et `Démonstration : 6 commandes du document rejouées, 0 écart(s).`

**En dépendent.** L'usage de NOVA dans un script.

**Si ça échoue.** Le premier écart est conservé dans `target/deploiement/premier-ecart.txt`. Relancer sans `--moteur` : si l'écart reste, il vient de la fonction NOVA ou de la référence, sinon de `nova call`. Le contrat est [APPEL](APPEL.md).

### V-11 | Vérifier un programme sans l'exécuter (NOVA-15)

**Prérequis.** Les mêmes que V-10. Node est facultatif.

```powershell
target\release\nova.exe check examples/planning.nova
```

```powershell
py -3 outils/diagnostics.py --moteur target/release/nova.exe
```

**Attendu.**

- `Aucune erreur dans examples/planning.nova et son module.`, et aucun des sept affichages du programme.
- `Corpus : 622 programmes, dont 387 refusés, 0 écart(s).`, puis `Situations : 8 vérifications, 5 demandes mal écrites, aucun fichier ajouté, 0 écart(s).`
- `Conversion pour un éditeur, essayée sur 393 erreur(s) : 0 écart(s).` Sans Node, `NON TESTÉE`.

**En dépendent.** Un éditeur de code NOVA.

**Si ça échoue.** L'écart nomme le programme. Le relancer avec `nova check --json` et comparer à la table de son corpus. Le contrat est [VERIFIER](VERIFIER.md).

### V-12 | Lancer une suite de cas (NOVA-16)

**Prérequis.** Les mêmes que V-10. La seconde commande copie la bibliothèque et sa suite dans `target`, puis change une attente dans la copie.

```powershell
target\release\nova.exe test examples/calculs/deploiement.test
```

```powershell
New-Item -ItemType Directory -Force target\essai-suite | Out-Null; Copy-Item examples\calculs\deploiement.nova target\essai-suite; (Get-Content -Encoding UTF8 examples\calculs\deploiement.test) -replace '== 96;', '== 97;' | Set-Content -Encoding UTF8 target\essai-suite\deploiement.test; target\release\nova.exe test target\essai-suite\deploiement.test
```

**Attendu.**

- 23 lignes `réussi`, puis `23 cas réussis en 643 étapes.`, code 0.
- `ÉCHEC   duree(30, 4, 12) == 97, réponse obtenue : 96`, puis `22 cas réussis sur 23.`, la place de l'attente et le code 6.

**En dépendent.** Toute bibliothèque NOVA que l'on modifie.

**Si ça échoue.** Un `ÉCHEC` désigne la fonction. Une erreur N2xx à N8xx désigne la suite. Le contrat est [TESTER](TESTER.md).

### V-13 | Simuler une fenêtre de maintenance (APP-01)

**Prérequis.** Les mêmes que V-10.

```powershell
py -3 examples/maintenance/simuler.py
```

```powershell
py -3 outils/maintenance.py --moteur target/release/nova.exe
```

**Attendu.**

- Le tableau de [MAINTENANCE](MAINTENANCE.md) : 8 vagues, 96 minutes, dépassement de 6 minutes et 5 postes à la fois conseillés pour le premier site. Code 1, car deux sites ne tiennent pas.
- `Sites fournis`, `Tableaux` et `Calculs`, avec 0 écart chacun.

**En dépendent.** Le dossier de démonstration (DEMO-02).

**Si ça échoue.** Lancer `nova test examples/calculs/maintenance.test` : un échec y vient des règles, sinon du script.

### V-14 | Présenter un source (NOVA-17)

**Prérequis.** Les mêmes que V-10.

```powershell
target\release\nova.exe fmt --check examples/planning.nova
```

```powershell
py -3 outils/presentation.py --moteur target/release/nova.exe
```

**Attendu.**

- `examples/planning.nova est déjà bien présenté.`, code 0.
- `Corpus : 696 fichiers, dont 203 refusés, 0 écart(s).`, `Exemples : 17 fichiers écrits à la main, 0 écart(s).`, puis `Programmes bousculés : 300, graine 1, 0 écart(s).`

**En dépendent.** Rien d'autre que l'écriture de sources NOVA.

**Si ça échoue.** L'écart nomme le fichier et ce qui a changé. Aucun source n'est modifié par cette fiche.

### V-15 | Comparer les deux moteurs (NOVA-18)

**Prérequis.** Les mêmes que V-10.

```powershell
target\release\nova.exe compare examples/tours.nova
```

```powershell
target\release\nova.exe compare --budget 38 examples/compte-a-rebours.nova
```

```powershell
target\release\nova.exe compile examples/tours.nova target/tours.nvc; target\release\nova.exe compare examples/premiers.nova target/tours.nvc
```

**Attendu.**

- `42`, 6 étapes, aucune différence.
- `3`, `2`, `1`, puis `erreur[B301]` après 38 étapes, aucune différence.
- Le dernier bytecode n'est pas celui du source : l'interpréteur affiche `2`, la machine `42`, code 6.

**En dépendent.** Rien.

**Si ça échoue.** Une différence sur un programme sans second fichier est un défaut d'un des moteurs. Garder le source et le rapport, puis comparer avec `py -3 outils/temoin_nova4.py --executer`.

### V-16 | Construire le dossier de démonstration (DEMO-02)

**Prérequis.** Windows, Rust et Python. Sans connexion.

```powershell
py -3 outils/dossier.py --essai
```

**Attendu.**

- `Dossier prêt : target\demonstration, 14 fichiers`, puis sa taille.
- `Essai du dossier : 7 commandes du guide, 3 changements, 0 écart(s).`

**En dépendent.** Rien.

**Si ça échoue.** L'outil dit pourquoi il refuse le dossier : modifié depuis sa construction, bibliothèque absente d'un Windows neuf, ou chemin de ce PC dans un fichier.

### V-17 | Un fragment d'EVE, du fichier d'échange au noyau (INT-03)

**Prérequis.** Les mêmes que V-08.

```powershell
py -3 outils/epreuve_eve.py
```

```powershell
py -3 outils/epreuve_eve.py --moteur target/release/nova.exe
```

```powershell
py -3 outils/epreuve_eve.py --moteur target/release/nova.exe --bornes
```

**Attendu.**

- `Épreuve d'EVE, outil : 129 situations, 0 écart(s).`, sans Rust ni QEMU.
- Pour `n` égal à 0, 1, 4 et 100 : `0`, `1`, `10` et `5050` sous `PC` comme sous `ORIGIN OS`, 8 étapes sans préparation, puis `CONFORME, 1 fragment(s), 4 démarrage(s), 0 écart(s)`.
- Le plus long fragment admis : 493 étapes sans préparation, puis `CONFORME, 1 fragment(s), 3 démarrage(s), 0 écart(s)`.

Le témoin est écrit à la main. Cette fiche ne prouve rien sur une IA.

**En dépendent.** INT-02.

**Si ça échoue.** Avec le code 1, la ligne `ÉCART` nomme la couche et l'entrée en cause. Avec le code 3, l'essai n'a pas eu lieu : la ligne `PANNE` dit ce qui manque. Le rapport et les traces restent dans `target/epreuve-eve`. Contrat : [EPREUVE-EVE](EPREUVE-EVE.md).

## Diagnostic

### Un test Rust échoue

1. Repérer dans la sortie le bloc `---- nom_du_test stdout ----`. Il donne la valeur obtenue et la valeur attendue.
2. Relancer ce test seul :

```powershell
cargo test -p nova nom_du_test -- --nocapture
```

3. Comparer avec le contrat, [NOVA-4](NOVA-4.md), puis [NOVA-3](NOVA-3.md), [NOVA-2](NOVA-2.md), [NOVA-1](NOVA-1.md) et [NOVA-0](NOVA-0.md). C'est lui qui tranche entre le test et le moteur.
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

### Sur GitHub, cochée d'après l'exécution n°40

- [x] **V-01, premier calcul** (NOVA-02). Débloque V-02.
  - [x] Bibliothèque : 14 tests
  - [x] Exécutable : 23 tests
- [x] **V-02, langage NOVA-4 complet** (NOVA-03, NOVA-09, NOVA-11 à NOVA-13). Débloque V-03.
  - [x] Corpus : 3 tests, bornes : 18 tests
  - [x] Démonstration : 42, puis 63, puis les nombres premiers, les fonctions, les durées et le module
  - [x] Faute volontaire : erreur N401, code 1
  - [x] Boucle sans fin : erreur B301, code 4
  - [x] Témoin : 2 000 programmes, 0 écart
- [x] **V-03, bytecode** (NOVA-04, NOVA-09, NOVA-11 à NOVA-13). Débloque V-04.
  - [x] Compilateur : 5 tests, programmes NOVA-0 inchangés
  - [x] Octets de l'exemple conformes au contrat
- [x] **V-04, machine virtuelle** (NOVA-05, NOVA-09, NOVA-11 à NOVA-13). Débloque V-05, INT-01 et EVE-02.
  - [x] Machine : 26 tests, programmes au hasard : 2 tests
  - [x] Démonstration sans le source : 42, puis 63, puis les nombres premiers
  - [x] Instructions de l'exemple conformes au contrat
  - [x] Témoin : 500 programmes, 0 écart
- [x] **V-05, correcteur d'EVE** (EVE-01, EVE-04). Débloque EVE-02.
  - [x] Banc avec `nova` : 139 candidats, trois graines, 0 écart
  - [x] Réponse écrite à la main acceptée
- [x] **V-06, image du noyau** (OS-01). Débloque V-07.
  - [x] Constructeur : 8 volumes, 0 écart
  - [x] Deux constructions identiques avec la cible UEFI
  - [x] Empreinte du noyau notée au journal
- [x] **V-07, premier démarrage** (OS-02). Débloque INT-01 et SYS-01.
  - [x] Lanceur éprouvé, 0 écart
  - [x] Vingt-huit images, chacune avec le verdict prévu
  - [x] Terminal, clavier, logo et programmes : écran comparé point par point
  - [x] Version de QEMU et durée notées au journal
- [x] **V-08, NOVA dans le noyau** (INT-01, NOVA-09, NOVA-11 à NOVA-13). Débloque SYS-02 et INT-02.
  - [x] Enchaînement avec le noyau témoin : 35 essais, 0 écart
  - [x] Dix programmes finissent avec le même résultat sur le PC et dans le noyau, fonctions, textes, tableaux, modules et fichier de version 1 compris
  - [x] Débordement, division par zéro, échec dans une fonction ou dans un module, case absente, boucle sans fin et fichier abîmé : même erreur que sur le PC
- [x] **V-09, ORIGIN OS dans une fenêtre** (SYS-14)
  - [x] Image du lanceur, sans fenêtre : 0 écart
  - [x] `ORIGIN.cmd` nomme les outils absents, code 1
- [x] **V-10, calcul d'une fonction depuis le terminal** (NOVA-14)
  - [x] Résultats demandés, réponse JSON relue, 0 écart
- [x] **V-11, vérification sans exécution** (NOVA-15)
  - [x] 622 programmes du corpus et 393 positions relues, 0 écart
- [x] **V-12, suites de cas** (NOVA-16)
  - [x] 8 tests, 23 attentes du déploiement recalculées à part, 0 écart
- [x] **V-13, fenêtre de maintenance** (APP-01)
  - [x] 60 sites au hasard, 15 tableaux mal écrits refusés, 0 écart
- [x] **V-14, présentation d'un source** (NOVA-17)
  - [x] 6 tests, 696 fichiers et 300 programmes bousculés, 0 écart
- [x] **V-15, comparaison des deux moteurs** (NOVA-18)
  - [x] 5 tests, dont tout le corpus avec cinq budgets
- [x] **V-16, dossier de démonstration** (DEMO-02)
  - [x] 7 commandes du guide et 3 changements joués dans une copie, 0 écart
- [x] **V-17, fragment d'EVE dans le noyau** (INT-03). Débloque INT-02.
  - [x] Outil sous Windows : 129 situations, 0 écart
  - [x] Témoin de la somme et plus long fragment admis sous Linux : 7 démarrages, 0 écart

### Sur PC-B, à domicile

- [x] **Machine prête.** Projet cloné ou à jour, versions de Rust et de Python notées dans [COMMANDES](COMMANDES.md)
- [x] **V-01 à V-05.** Parcours rapide : tous les tests réussis, 0 écart pour chaque témoin
- [x] **V-06.** Deux constructions identiques
  - [ ] Empreinte du noyau identique à celle de GitHub sous Windows. Demande la même version de Rust : 1.100.0 ici, 1.100.1 là-bas
- [x] **V-07.** Tous les verdicts prévus, version de QEMU et durée notées au journal
- [x] **V-08.** Dix-sept programmes identiques sur le PC et dans le noyau
- [ ] **V-09.** ORIGIN OS ouvert d'un double-clic, session tapée au clavier
- [x] **V-10.** 619 cas et 31 demandes, 0 écart
- [x] **V-11 à V-17.** Chaque commande des fiches donne la réponse attendue

## Consigner un résultat

À copier dans le journal, une entrée par validation :

```text
### AAAA-MM-JJ HH:MM UTC | S02 | V-01, NOVA-02

- Machine : PC-B, Windows ?, rustc ?
- `cargo test -p nova` : RÉUSSI ou ÉCHEC, N tests passés, N échecs.
- En cas d'échec : nom du test, valeur obtenue, valeur attendue.
- Prochain geste :
```
