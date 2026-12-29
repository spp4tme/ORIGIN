# ORIGIN | Journal des résultats

Aucune session de développement enregistrée dans le kit. Ajouter les entrées en bas. Le point de reprise doit permettre de retrouver la dernière preuve utile par date et identifiant.

## Format d’une entrée

- Date UTC et identifiant de session, puis ID de tâche.
- Changement observé et chemins relatifs.
- Terminal, répertoire et commande exacte. Utiliser une ligne par vérification décisive.
- Verdict parmi `RÉUSSI`, `ÉCHEC`, `NON TESTÉ`, `INTERROMPU`. Donner le résultat observé, son code de retour si pertinent et les critères restant à vérifier.
- Prochain geste et cause du blocage éventuel.

Une inspection documentaire peut être décrite sans commande artificielle. Marquer une commande prévue comme non exécutée. Ne jamais coller les secrets, les journaux complets ou un exemple fictif dans l’historique réel.

## Entrées

### 2026-12-22 09:27 UTC | S01 | ORG-01

- **Changement.** Dépôt Git créé sur `main`, relié à GitHub. Kit d'origine committé tel quel (`5fc35e8`) avant toute modification. Ajout de `docs/ARCHITECTURE.md`, `docs/COMMANDES.md`, `.gitignore`, `.gitattributes`. Décisions D-001 à D-007.
- **Environnement.** PC-A, poste de travail, Windows 11, PowerShell 5.1 et Git Bash. Rust 1.100.0 MSVC, Clippy, rustfmt, Python 3.12. Ce n'est pas le PC à RTX 5070 Ti décrit par le prompt. Détail dans `docs/COMMANDES.md`.
- `py -3 outils/relais.py` : RÉUSSI, code 0.
- Compilation, liaison et exécution d'un programme Rust hors projet : RÉUSSI, `42`, code 0. L'éditeur de liens des Build Tools est donc utilisable.
- `git push -u origin main` : RÉUSSI. Dépôt distant vide avant l'envoi, invisible sans authentification.
- **Manquants.** QEMU, distribution WSL, cible Rust sans OS. Sans effet sur NOVA et EVE-01. OS-02 en dépend.
- **Prochain geste.** NOVA-01, écrire `docs/NOVA-0.md` puis le corpus.

### 2026-12-22 09:30 UTC | S01 | ORG-01, correction

- **Changement.** À la demande d'Anthony, retrait de la ligne de co-auteur des deux premiers commits. Seule réécriture d'historique du projet, faite avec son accord sur deux commits que personne d'autre n'avait récupérés.
- `git push --force-with-lease` : RÉUSSI. Arbre final identique avant et après. Aucune mention restante dans `git log`.
- **Repères.** Le commit du kit cité plus haut (`5fc35e8`) est désormais `8419a1d`. ORG-01 est `a5bed1f`.
- **Règle durable.** Inscrite dans `CLAUDE.md` et appliquée par `.claude/settings.json`.

### 2026-12-22 09:34 UTC | S01 | NOVA-01

- **Changement.** `docs/NOVA-0.md`, `examples/tours.nova`, `corpus/nova-0/` (79 programmes et `attendus.tsv`), `outils/temoin_nova0.py`. Décisions D-008 et D-009.
- **Méthode.** Attentes calculées à la main depuis le contrat, puis confrontées au témoin Python. Aucun moteur Rust n'existait.
- `py -3 outils/temoin_nova0.py` (PowerShell, racine) : RÉUSSI, `79 cas, 0 écart(s)`, code 0.
- Contrôle négatif sur une copie faussée, deux attentes modifiées et un fichier orphelin : RÉUSSI, 3 écarts plantés, 3 détectés.
- **Limite.** Cette preuve porte sur le contrat et le corpus, pas sur l'interpréteur.
- **Prochain geste.** NOVA-02, premier calcul par un exécutable Rust.

### 2026-12-22 09:38 UTC | S01 | NOVA-02, blocage d'exécution sur PC-A

- **Changement.** Espace de travail Cargo et paquet `crates/nova` : jetons, expressions, `print`, interpréteur, commande `run`. Variables non traitées, elles relèvent de NOVA-03.
- `cargo test -p nova` : INTERROMPU. Le code compile, puis Windows refuse de lancer le binaire de test, « Accès refusé (os error 5) ».
- **Cause.** Règle Microsoft Defender ASR `01443614-cd74-433a-b99e-2ecdc07bfc25`, événement 1121 : les exécutables peu répandus ou récents sont bloqués. Elle est posée par l'administrateur du poste de travail. Elle n'est ni désactivée ni contournée. En particulier, on ne déplace pas les binaires vers un dossier où ils pourraient passer.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --release` : RÉUSSI. Ces contrôles ne prouvent pas le comportement.
- **État.** Écrit, NON TESTÉ. NOVA-02 n'est pas validé.
- **Déblocage.** Exécuter les tests ailleurs que sur PC-A (PC-B ou intégration continue), ou obtenir une exception du service informatique.

### 2026-12-22 09:51 UTC | S01 | NOVA-02 et suivi, consigne « valider à domicile »

- **Consigne d'Anthony.** Poursuivre sans toucher aux protections de Windows, distinguer six états, préparer les tests à lancer chez lui. Décision D-011.
- `cargo check --all-targets`, `cargo test --no-run`, `cargo clippy --all-targets`, `cargo fmt --check` (PowerShell, racine) : RÉUSSI, code 0 pour les quatre. Trois binaires de test construits, aucun lancé.
- NOVA-02 passe de bloqué à `A_VALIDER`. Comportement : NON TESTÉ.
- **Règle en cause**, d'après la documentation Microsoft : « Block executable files from running unless they meet a prevalence, age, or trusted list criterion ». Elle dépend d'une vérification dans le cloud. L'essai hors projet de 09:27 était passé, ce qui ne garantit rien pour les suivants.
- `outils/relais.py` : statut `A_VALIDER` ajouté. Règles vérifiées sur 8 registres factices, dont 6 erreurs attendues : RÉUSSI.

### 2026-12-22 09:51 UTC | S01 | OS-01, plan de démarrage

- **Changement.** `docs/DEMARRAGE-OS.md`, fiche OS-01, décision D-010 proposée.
- `rustc --print cfg --target x86_64-unknown-uefi` : la cible est connue de ce compilateur, `panic="abort"`, ni SSE ni calcul flottant. Sa bibliothèque `core` n'est pas installée.
- Tailles relevées par requête d'en-tête, sans téléchargement : cible UEFI 25,1 Mo, QEMU 11.2.0 190,0 Mo.
- **Limite.** Étude documentaire. Rien n'a été construit ni démarré. La spécification UEFI n'a pas pu être relue (accès refusé), les faits ont été recoupés ailleurs, voir les sources du plan.

### 2026-12-22 09:57 UTC | S01 | NOVA-03

- **Changement.** `crates/nova/src` : instruction `let`, variables, étape de contrôle des noms (`names.rs`). Tests `corpus.rs` (3), `limits.rs` (5), `cli.rs` porté à 10. `README.md` créé.
- `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test --no-run`, `cargo build --release`, `cargo fmt --check` : RÉUSSI. 29 tests construits, aucun lancé.
- Relecture du code face aux 79 attentes du corpus : aucun écart trouvé. Ce n'est pas un test.
- `outils/temoin_nova0.py --comparer`, mode jamais utilisé jusqu'ici, éprouvé avec de faux moteurs Python sur 150 programmes : RÉUSSI. 0 écart avec un moteur fidèle, écarts détectés pour chacun des 4 défauts plantés (priorité, colonne, fins de ligne, code de retour).
- Commandes PowerShell de préparation du guide essayées : RÉUSSI. Le témoin rend 42, 63 et N401 en 1:7 sur les fichiers produits. L'exemple d'origine est intact.
- **État.** Comportement du moteur Rust : NON TESTÉ. Validation V-02 préparée.
- **Prochain geste.** NOVA-04, contrat du format `.nvc`.

### 2026-12-22 10:03 UTC | S01 | NOVA-04

- **Changement.** Contrat `docs/NVC-1.md`, témoin `outils/temoin_nvc.py`, corpus `corpus/nvc-1/` (36 fichiers valides, 38 invalides), paquet `crates/nova-vm` (format), compilateur `crates/nova/src/compiler.rs`, commande `nova compile`, 4 tests. Décision D-012.
- **Méthode.** Exemple du contrat et attentes des fichiers invalides écrits à la main, puis confrontés au témoin : 0 écart dès le premier passage.
- `py -3 outils/temoin_nvc.py` (racine) : RÉUSSI, code 0. Pire pile de NOVA-0 mesurée : 131 valeurs. Les 59 fichiers tronqués et les 472 bits inversés de l'exemple sont tous refusés.
- Contrôles négatifs sur une copie : attente faussée, exemple faussé, borne faussée. RÉUSSI, les trois sont détectés.
- `cargo check`, `clippy -D warnings`, `test --no-run`, `build --release`, `fmt --check` : RÉUSSI. La valeur de référence du CRC-32 est vérifiée par le compilateur à chaque construction.
- **État.** Format testé par le témoin. Compilateur Rust : NON TESTÉ. Validation V-03 préparée.
- **Prochain geste.** NOVA-05, chargement contrôlé puis exécution.

### 2026-12-22 10:11 UTC | S01 | NOVA-05

- **Changement.** `crates/nova-vm/src/program.rs` (contrôle du fichier) et `machine.rs` (exécution), commandes `nova exec` et `nova dump`, 14 tests dans `crates/nova/tests/machine.rs`. Le contrat précise la forme de `nova dump` et le budget de `nova exec`. Le témoin compare aussi `dump` et abîme les fichiers de façon ciblée.
- `cargo check`, `clippy -D warnings`, `test --no-run`, `build --release`, `fmt --check` : RÉUSSI. 47 tests Rust construits en tout, aucun lancé.
- `py -3 outils/temoin_nvc.py` : RÉUSSI, 0 écart, vue de l'exemple comprise.
- Tirages des tests Rust rejoués en Python : 5 000 programmes, 0 écart entre les deux témoins. **Défaut trouvé dans le test** : 61 % des programmes débordaient, hors de la limite fixée. Générateur corrigé, 37 % maintenant.
- Comparateur éprouvé avec de faux moteurs : le fidèle passe, cinq défauts plantés sont détectés. **Défaut trouvé dans le comparateur** : plantage sur un programme vide, corrigé. Une double écriture de variable échappait au hasard : mutations ciblées ajoutées, 2 écarts attendus en 300 essais, calculés sans moteur.
- **État.** Machine virtuelle : NON TESTÉ. Validation V-04 préparée, checklist passée en cases à cocher, parcours rapide ajouté.
- **Prochain geste.** EVE-01, exercices et correcteur.

### 2026-12-22 10:19 UTC | S01 | EVE-01

- **Changement.** `docs/BANC-EVE.md`, `eve/exercices.json` (6 exercices), `eve/corriges.py` (règles sans NOVA), `eve/candidats.tsv` (35 candidats), `eve/banc.py`. Option `nova exec --budget`, avec un test. Décision D-013.
- **Méthode.** Verdict, cas en cause et position d'erreur de chaque candidat fixés à la main avant l'écriture du correcteur.
- `py -3 eve/banc.py` (racine) : RÉUSSI, code 0, 39 candidats, 0 écart, les dix verdicts observés.
- 200 graines : 0 écart, et le message de chaque candidat reste identique quels que soient les cas réservés.
- Contrôle négatif : 15 défauts plantés un par un dans une copie du correcteur. 13 signalés par un écart, 1 par un plantage. Le dernier, un budget trop large d'une étape, n'est pas observable : un programme NOVA-0 consomme toujours un nombre pair d'étapes.
- **Défaut trouvé dans un lot précédent.** Windows ne trouve pas `target/release/nova.exe` quand Python le lance sans chemin complet. La comparaison de V-02 et celle de V-04 auraient échoué à domicile. Corrigé dans `temoin_nova0.py`, qui sert maintenant aux trois outils, et vérifié avec des moteurs factices désignés par un chemin relatif.
- `cargo check`, `clippy -D warnings`, `test --no-run`, `build --release`, `fmt --check` : RÉUSSI. 48 tests Rust construits, aucun lancé.
- **État.** Correcteur testé avec les témoins. Avec `nova` : NON TESTÉ, V-05 préparée. Rien n'est prouvé sur une IA.
- **Prochain geste.** OS-01, noyau minimal et image.

### 2026-12-22 10:35 UTC | S01 | OS-01

- **Changement.** Paquet `kernel/` hors de l'espace hôte : point d'entrée UEFI, sortie du micrologiciel, port série, extinction (`machine.rs`), carte mémoire (`memory.rs`). Constructeur et lecteur d'image `outils/image.py`. Décision D-014, fiche V-06.
- `py -3 outils/image.py` (racine) : RÉUSSI, code 0, 6 volumes relus, 0 écart. L'outil `file` reconnaît aussi un volume FAT16.
- `py -3 outils/image.py --construire --controle` : ÉCHEC au premier essai, deux constructions donnaient deux noyaux différents. Cause : identifiant et chemin du fichier de débogage. `strip` ne suffit pas, `/debug:none` corrige. RÉUSSI ensuite, noyau de 11 264 octets, `206a3471…` à chaque passage et depuis un autre dossier.
- `py -3 outils/image.py --construire` : refus attendu, cible UEFI absente.
- Contrôle négatif : 15 défauts plantés dans des copies du constructeur et du lecteur. 4 échappaient à l'épreuve, complétée depuis. Les 15 sont signalés.
- `cargo fmt --check` et `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings` dans `kernel`, avec et sans `panic-test` : RÉUSSI.
- Code machine du noyau relu avec `dumpbin` : champs `58h` et `60h` de la table système, appels `38h`, `E8h` et `68h`, second essai avec une nouvelle clé, ports `3F8h` à `3FDh`. Conforme à la spécification recoupée.
- **État.** Le noyau n'a jamais démarré : NON TESTÉ. Avec la cible UEFI : NON TESTÉ, V-06 préparée.
- **Prochain geste.** OS-02, lanceur et verdicts.

### 2026-12-22 10:37 UTC | S01 | OS-02

- **Changement.** `outils/demarrer.py` : recherche de QEMU et de son micrologiciel, essai dans un dossier neuf, cinq verdicts. Le verdict « sans marqueur » du plan devient « trace incorrecte », qui couvre aussi un marqueur répété ou incomplet. Fiche V-07.
- `py -3 outils/demarrer.py` (racine) : RÉUSSI, code 0, 17 situations, 0 écart, 5,4 s.
- Contrôle négatif : 11 défauts plantés dans des copies. 2 échappaient à l'épreuve, complétée depuis. Les 11 sont signalés.
- `py -3 outils/demarrer.py --demarrer` : LANCEMENT IMPOSSIBLE, QEMU absent, code 1. C'est la réponse attendue sur PC-A.
- **État.** Premier démarrage : NON TESTÉ, V-07 préparée. Les options de QEMU viennent de sa documentation.
- **Prochain geste.** INT-01, lecture d'un `.nvc` par le noyau.

### 2026-12-22 10:45 UTC | S01 | INT-01

- **Changement.** `kernel/src/program.rs` et lecture de fichier par le micrologiciel dans `machine.rs`. `outils/integration.py` : quatre programmes du source à la trace, avec un noyau témoin en Python. Le lanceur n'admet plus aucune ligne imprévue après le démarrage du noyau. Décision D-015, fiche V-08.
- `py -3 outils/integration.py` (racine) : RÉUSSI, code 0, 13 essais, 0 écart. `py -3 outils/demarrer.py` : RÉUSSI, 18 situations. `py -3 outils/image.py` : RÉUSSI, 6 volumes.
- Contrôle négatif sur les trois outils : 35 défauts plantés un par un dans des copies, tous signalés. Un essai de position d'erreur manquait, ajouté.
- **Défaut trouvé** en construisant depuis un autre dossier : la dépendance vers `crates/nova-vm` inscrivait le chemin complet du projet dans le noyau. Deux machines auraient obtenu deux images différentes. Corrigé avec `--remap-path-prefix`. Deux dossiers donnent maintenant la même empreinte `9a3de59b…`, même avec une apostrophe et des accents dans le chemin.
- `cargo fmt --check`, `clippy -D warnings` pour le noyau (deux variantes) et l'hôte, `cargo test --no-run` : RÉUSSI. Clippy a refusé l'accès unique aux zones réservées : exception locale, motivée dans le code.
- Code machine relu : appels `98h` deux fois, champ `18h`, `8`, `8`, `20h`, tampon de 720 917 octets, débordements testés par `jo` et `jno`. Pile de 216 octets au plus par fonction.
- `py -3 outils/integration.py --moteur target/release/nova.exe` : refus attendu, QEMU absent.
- **État.** Le noyau n'a jamais démarré ni exécuté de programme : NON TESTÉ, V-08 préparée.
- **Prochain geste.** Validation à domicile, V-01 d'abord.

### 2026-12-22 10:51 UTC | S01 | OS-01 et INT-01, contrôle depuis une copie neuve

- **Contrôle.** Copie neuve du dépôt envoyé (`a39e71e`) dans un autre dossier. Tous les outils Python, `cargo fmt`, `check`, `clippy` et `test --no-run`, `cargo build --release` : RÉUSSI.
- **Défaut trouvé.** Cette copie donnait un autre noyau de contrôle, `17504b98…` au lieu de `9a3de59b…`, avec 154 octets différents sur 19 968. Cause : `crates/nova-vm` était nommé d'après son chemin complet.
- **Rectification de l'entrée INT-01.** « Deux dossiers donnent maintenant la même empreinte » n'était vrai que par hasard. Les deux dossiers comparés avaient des identifiants internes différents, qui rangeaient le code dans le même ordre.
- **Correction.** Le noyau rejoint l'espace de travail (D-016). Trois dossiers donnent les mêmes identifiants et le même noyau, `34515bfe…`.
- **Épreuve renforcée.** `py -3 outils/image.py --construire --controle` compile la seconde fois depuis une copie rangée sous un nom avec espaces, accents et apostrophe, et refuse tout chemin de la machine dans le noyau : RÉUSSI, 0 écart. Avec l'ancienne structure, reconstituée dans une copie : 2 écarts, code 1.
- **Effet de bord relevé.** `cargo clippy --workspace` inclut maintenant le noyau et échoue. Le guide donne la commande sans cette option.
- **État.** Inchangé : le noyau n'a jamais démarré, NON TESTÉ.

### 2026-12-22 11:04 UTC | S01 | NOVA-08

- **Changement.** Proposition `docs/NOVA-1.md` : types, `if`, `while`, `mut`, division, commentaires. Corpus `corpus/nova-1`, témoin `outils/temoin_nova1.py`, décision D-017 à l'état proposé. NOVA-06 découpée : contrat (NOVA-08), moteurs (NOVA-09), fonctions et suite (NOVA-06).
- **Ordre suivi.** Contrat, puis 192 attentes écrites à la main (empreinte de la table `2e27c84c…`), puis témoin.
- `py -3 outils/temoin_nova1.py` (racine) : RÉUSSI, code 0. Aucun écart sur les 192 cas dès le premier passage, ni sur les 198 après ajouts. 8 bornes. 75 cas NOVA-0 et 705 programmes valides tirés au hasard gardent leur résultat.
- **Contrôle négatif.** 101 défauts plantés dans le témoin, un seul passait inaperçu : `break` dans un `else`. Six cas ajoutés, dont deux sur le point d'insertion avant un commentaire. Les 103 défauts du second passage sont signalés.
- **Solidité.** 96 000 sources abîmées au hasard : aucune exception, toujours un code du contrat et une position située dans le fichier.
- **Limite.** Contrat, attentes et témoin ont le même auteur. Ces résultats prouvent leur cohérence, pas la justesse des choix de langage.
- **Prochain geste.** Relecture de D-017 par Anthony. Aucun moteur Rust modifié.

### 2026-12-22 12:01 UTC | S01 | CI-01, V-01 à V-08 exécutées

- **Changement.** `.github/workflows/validation.yml` exécute les huit validations sur les machines de GitHub. `outils/validation.py` en lit le résultat sans compte. Le lanceur reconnaît le micrologiciel d'Ubuntu.
- **Exécution n°1**, commit `79cfa4a`, https://github.com/spp4tme/ORIGIN/actions/runs/51047465896 : ÉCHEC, 47 tests sur 48. `source_size_is_bounded` demandait une largeur de texte de 65 536, Rust s'arrête à 65 535. Défaut du test, pas du langage. Cette exécution prouve aussi qu'un échec est bien signalé.
- **Exécution n°2**, commit `88a66d4`, https://github.com/spp4tme/ORIGIN/actions/runs/51048013538 : RÉUSSIE. **Exécution n°3**, commit `719d9bc`, https://github.com/spp4tme/ORIGIN/actions/runs/51049828633 : RÉUSSIE. Rust 1.100.1, Python 3.12.
- V-01 à V-04 : 48 tests (11, 4, 10, 3, 5, 15) sous Windows et sous Linux, 0 échec. V-02 : 79 cas, 2 000 programmes, 0 écart. V-03 et V-04 : 36 fichiers valides, 38 invalides, 300 programmes, 0 écart. V-05 : 39 candidats avec `nova`, 0 écart.
- Démonstrations du guide, sous PowerShell 5.1 : 42, 63, `target/faute.nova:1:7: erreur[N401]` avec le code 1, 59 octets finissant par `65 CB 52 FC`, sept instructions conformes au contrat, réponse acceptée par le banc.
- V-06 : deux constructions identiques sur chaque système. Noyau de 18 944 octets, `121446ef994274b476a68b0b147b01711a225b64d128cde55d979ee389088796` sous Windows, `7d61aead65ca0232d4bfc2b7fd8278fd0eca82afd33d6ccc8d3a5c20208f7845` sous Linux.
- V-07, QEMU 8.2.2 : `origin` RÉUSSI en 1,5 s, `panique` PANIQUE en 1,4 s (`kernel/src/main.rs:33:9`), `vide` DÉLAI DÉPASSÉ. **Premier démarrage d'ORIGIN OS.**
- V-08 : 42 (`FC52CB65`) et 63 (`5D6BCCDF`) en 6 étapes, débordement en `2:27`, fichier abîmé refusé en `+55`. Même résultat sur l'hôte et dans le noyau, 0 écart.
- **Pourquoi deux empreintes de noyau.** `outils/image.py --comparer` classe chaque octet. 20 octets diffèrent en 14 endroits : 12 séparateurs de chemins dans les messages de panique, et 2 fois 4 octets pour l'empreinte que l'éditeur de liens calcule sur le contenu. Le reste, code machine compris, est identique. Même taille, car `\` et `/` occupent un octet chacun. Le guide promettait la même empreinte partout : corrigé.
- **Contrôle négatif.** Sept défauts plantés dans la comparaison, tous signalés, dont un seul octet de code changé.
- **Décisions.** D-003, D-010, D-017 et D-018 adoptées. D-017 par Anthony, pour ses six points.
- **Limites.** QEMU sous Windows et PC-B n'ont pas été essayés.
- **Prochain geste.** NOVA-09, contrat du format NVC-2.

### 2026-12-22 12:16 UTC | S01 | NOVA-09, format NVC-2, témoin et corpus

- Écrits : [NVC-2](NVC-2.md), D-019, le compte des étapes dans [NOVA-1](NOVA-1.md), `outils/temoin_nvc2.py`, `corpus/nvc-2/`, `examples/compte-a-rebours.nova`.
- `python outils/temoin_nvc2.py` : 121 programmes valides, 52 fichiers invalides, 19 fabriqués, 1 067 programmes au hasard, 0 écart. L'exemple calculé à la main donne les mêmes octets et les mêmes 39 étapes.
- `python outils/temoin_nova1.py` : 198 cas, 8 bornes, 0 écart. Il compte maintenant les étapes et tire des programmes avec boucles.
- 38 défauts plantés un par un dans le témoin NVC-2 : tous signalés.
- Programme NOVA-0 : même code et mêmes positions qu'en version 1, vérifié sur les 36 fichiers de l'ancien corpus.
- Aucun moteur Rust ne lit encore ce format.

### 2026-12-22 12:34 UTC | S01 | NOVA-09, moteurs Rust écrits, pas encore exécutés

- **Changement.** `crates/nova` lit NOVA-1 : jetons, analyse, noms et types, interpréteur, compilateur. `crates/nova-vm` lit les versions 1 et 2 du format, contrôle les sauts et exécute. Le noyau suit sans autre changement que les messages. `nova run` accepte `--budget`.
- Tests : 59, dont 5 000 programmes au hasard comparés entre les deux moteurs, étapes comprises, et 20 000 fichiers abîmés. Le générateur de ces programmes, porté en Python, ne produit que des programmes valides : 2 971 finissent, 1 239 divisent par zéro, 493 débordent, 297 épuisent leur budget.
- Outils : les témoins NOVA-1 et NVC-2 remplacent les anciens pour comparer `nova`. `outils/integration.py` suit neuf programmes jusque dans le noyau, 22 essais. Le banc d'EVE parle NOVA-1, 48 candidats, verdicts fixés avant de lancer le correcteur.
- `cargo fmt --check`, `clippy --all-targets -D warnings`, `cargo test --no-run`, clippy du noyau dans ses deux variantes : RÉUSSI. Tous les outils Python : 0 écart. Les deux comparaisons ont été éprouvées avec un faux moteur : 10 défauts plantés, 10 signalés.
- **Deux défauts trouvés à la relecture.** Un test attendait un mauvais découpage de `====`. Dans la version sans optimisation, le programme le plus imbriqué demande environ 1,5 Mio de pile, mesuré dans l'assembleur, et Windows n'en donne qu'un : `nova` travaille maintenant sur une pile de 8 Mio.
- Exécution n°5, commit `b995db1`, https://github.com/spp4tme/ORIGIN/actions/runs/51055179365 : RÉUSSIE. Elle couvre le témoin NVC-2 et son corpus, pas ces moteurs.
- **État.** Compilé, NON TESTÉ : PC-A ne peut pas lancer les tests.
- **Prochain geste.** Lire l'exécution que cet envoi déclenche.

### 2026-12-22 12:40 UTC | S01 | NOVA-09, première exécution des moteurs NOVA-1

- [Exécution n°6](https://github.com/spp4tme/ORIGIN/actions/runs/51058797094), commit `8a420c0`, lue avec `py -3 outils/validation.py --attendre --detail` : RÉUSSI, code 0, toutes les étapes.
- **Tests Rust.** 59 réussis sous Windows, les mêmes 59 sous Linux : 13, 5, 12, 3, 8, 16 et 2.
- **Langage face au témoin NOVA-1.** 2 000 programmes au hasard, budget de 2 000 étapes, 0 écart. 784 finissent, 216 échouent en calculant, 55 épuisent le budget, les autres sont refusés avant l'exécution.
- **Format et machine face au témoin NVC-2.** 500 programmes, les fichiers du corpus et leurs copies abîmées, 0 écart.
- **Compatibilité NOVA-0.** Les 75 cas du corpus que NOVA-1 ne change pas donnent le même résultat, et les fichiers `.nvc` de version 1 s'exécutent toujours. Les 4 autres cas étaient des refus, ils restent des refus.
- **EVE.** 48 candidats avec `nova`, 0 écart.
- **Noyau sous QEMU 8.2.2.** Neuf programmes, même résultat que sur l'hôte : 6 tours, 9 tours, nombres premiers (1 292 étapes), booléens, fichier de version 1, débordement, division par zéro, boucle sans fin arrêtée à dix millions d'étapes, fichier abîmé.
- **Noyaux.** 22 016 octets. `ac8ef1bd…` sous Windows, `5d091995…` sous Linux, 20 octets différents, tous expliqués.
- **Complété ensuite.** L'épreuve du noyau ne remarquait pas un mauvais code d'erreur à la bonne position. Essai ajouté, 23 essais. Onze défauts plantés dans `outils/integration.py`, onze signalés. L'outil affiche aussi la durée de chaque démarrage.
- **Prochain geste.** Lire l'exécution suivante, noter la durée de la boucle sans fin dans le noyau, puis mettre à jour les guides et clore NOVA-09.

### 2026-12-22 12:43 UTC | S01 | NOVA-09, clôture

- [Exécution n°7](https://github.com/spp4tme/ORIGIN/actions/runs/51059857398), commit `fbcf70b` : RÉUSSI, code 0. Mêmes résultats que l'exécution n°6, avec 23 essais au lieu de 22 pour l'enchaînement INT-01.
- **Durée dans le noyau.** La boucle sans fin prend 3,5 secondes sous QEMU, contre 2,4 pour chacun des huit autres programmes. Dix millions d'étapes y coûtent donc environ une seconde, loin du délai de 30.
- **Noyaux.** Mêmes empreintes que l'exécution n°6, sur des machines neuves.
- **Correction de l'entrée précédente.** Sur les quatre refus de NOVA-0 que NOVA-1 change, trois deviennent des programmes valides (division, signe moins, `true`). Le quatrième reste refusé, avec un autre code. La liste est dans [NOVA-1](NOVA-1.md), « Compatibilité ».
- **Documents.** Validation, commandes, README, architecture, démarrage, banc d'EVE, contrats et feuille de route mis à jour. Les anciennes commandes `temoin_nova0.py --comparer` et `temoin_nvc.py --comparer` n'existent plus, remplacées par celles des témoins récents.
- **Registre.** SYS-01 et NOVA-06 découpés en neuf lots. EVE-04 ajouté. Trois sont prêts : SYS-04, EVE-04 et NOVA-10.
- **Limites.** Contrats, moteurs, tests et témoins ont le même auteur : une règle mal choisie passerait partout. Le noyau n'a tourné que sous Linux, dans l'émulation de QEMU.
- **Prochain geste.** SYS-04, sauf autre choix d'Anthony.

### 2026-12-22 13:13 UTC | S01 | SYS-04, fautes du processeur, écrit et compilé

- **Demande d'Anthony.** Un ORIGIN OS utilisable : écran, logo, clavier, terminal, programmes NOVA, lanceur Windows, sans perdre la validation automatique. Découpé en SYS-04 à SYS-06, puis SYS-09 à SYS-14. Décision D-020.
- **Changement.** `kernel/src/machine.rs` devient le dossier `kernel/src/machine/`, toujours seul à contenir du code `unsafe`. Le noyau installe ses segments, sa table de 32 fautes et une pile de secours pour la faute double. Il nomme la faute, donne l'instruction par rapport à son propre début, puis s'éteint.
- **Essais.** L'image contient `ORIGIN\BOOT.TXT`. Quatre fautes et la panique sont provoquées par le noyau ordinaire. La variante de compilation `panic-test` a disparu.
- **Lanceur.** Verdict FAUTE, et la dernière ligne d'une panne doit être exactement celle prévue. `py -3 outils/demarrer.py` : RÉUSSI, 31 situations. Quinze défauts plantés dans le lanceur, quinze signalés, après correction d'une situation qui n'éprouvait rien.
- `cargo fmt --check`, Clippy du noyau, `py -3 outils/image.py --construire --controle` : RÉUSSI. Les 32 entrées ont été relues octet par octet dans le noyau de contrôle, et l'installation des tables dans l'assembleur.
- **État.** Comportement NON TESTÉ. Prochain geste : lire l'exécution que cet envoi déclenche.

### 2026-12-22 13:15 UTC | S01 | SYS-05, exécution par tranches, session interrompue

- **Changement.** `Machine::restart` et `Machine::advance` dans `crates/nova-vm`. `run` s'en sert et garde son comportement. Les 5 000 programmes au hasard sont aussi exécutés par tranches, et un test essaie toutes les tailles de tranche sur le compte à rebours.
- `cargo clippy --all-targets -- -D warnings` et `cargo test --no-run` : RÉUSSI. Tests NON EXÉCUTÉS.
- **SYS-04.** L'exécution GitHub du commit `e41493a` n'était pas finie à cet instant : résultat NON LU.
- **Arrêt.** Limite d'utilisation du compte atteinte, au milieu de SYS-05.
- **Prochain geste.** `py -3 outils/validation.py --attendre --detail`. L'exécution de ce commit couvre SYS-04 et les tranches. Un seul test de plus est attendu, soit 60.

### 2026-12-22 13:16 UTC | S01 | SYS-04, clôture

- [Exécution n°8](https://github.com/spp4tme/ORIGIN/actions/runs/51066477963), commit `e41493a` : RÉUSSI, code 0, toutes les étapes, au premier essai.
- **Fautes.** Instruction invalide en noyau+0x26e4, division impossible en noyau+0x263f, écriture en 0x700000000000 refusée en noyau+0x2530, faute double en noyau+0x2848 avec sa pile en 0x700000000000. Chaque machine s'éteint seule, en 2,3 à 3,1 secondes.
- **Inchangé.** `origin` RÉUSSI, `panique` PANIQUE, `vide` DÉLAI DÉPASSÉ, neuf programmes identiques sur l'hôte et dans le noyau, 59 tests sous Windows et sous Linux.
- **Noyau.** 27 136 octets. `e11c110b…` sous Windows, `074fffc6…` sous Linux, aucune différence inexpliquée.
- **Prochain geste.** Lire l'exécution du commit `eaf0b93`, qui couvre les tranches de SYS-05, puis écrire l'horloge.

### 2026-12-22 13:54 UTC | S01 | SYS-05, interruptions et horloge, testées sur PC-A

- [Exécution n°9](https://github.com/spp4tme/ORIGIN/actions/runs/51066895541), commit `eaf0b93` : RÉUSSI, code 0. Les tranches de la machine virtuelle donnent les mêmes résultats qu'une exécution d'un trait. 60 tests sous Windows et sous Linux.
- **PC-A a changé.** Anthony y a installé QEMU 11.2.0 et la cible Rust UEFI. Le noyau démarre donc ici : il s'exécute dans la machine virtuelle, pas sous Windows. La règle Microsoft Defender n'est pas touchée et bloque toujours `nova.exe`.
- **QEMU pour Windows** est livré sans le fichier de réglages du micrologiciel. Essai de quatre façons de faire : sans ce fichier, le démarrage réussit en 2,0 secondes. Un fichier rempli de `0xFF` bloque plus de 40 secondes. Le lanceur s'en passe désormais, sauf avec le paquet `ovmf` de Linux, qui le fournit.
- **Changement.** `kernel/src/machine/interrupts.rs` et `clock.rs`. La table passe à 48 entrées. L'horloge tourne dans tous les modes.
- `py -3 outils/demarrer.py --demarrer` : RÉUSSI, neuf images. Horloge : 99 et 100 tops entre deux secondes de l'horloge du calendrier. Une interruption que personne n'a demandée laisse les registres intacts. `while true {}` arrêté après 2 secondes, machine éteinte en 4.
- `py -3 outils/integration.py --moteur temoin` : RÉUSSI, neuf programmes. Nouveau : le témoin Python tient le rôle de l'hôte quand `nova` ne peut pas s'exécuter.
- **Corrigé.** Le lanceur refusait la panique sous Windows, où le chemin cité contient `\`. Aucun registre vectoriel dans l'assembleur du noyau, donc rien d'autre à sauver pendant une interruption.
- **Prochain geste.** Lire l'exécution de cet envoi, puis SYS-06.

### 2026-12-22 14:03 UTC | S01 | SYS-05, clôture, puis SYS-06, mémoire protégée et distribuée

- [Exécution n°10](https://github.com/spp4tme/ORIGIN/actions/runs/51075190741), commit `90af4d7` : RÉUSSI, code 0. Sous Linux, l'horloge donne aussi 100 tops par seconde et la boucle sans fin s'arrête après 2 secondes. Neuf images, neuf programmes, 60 tests, 0 octet inexpliqué entre les deux noyaux.
- **SYS-06, écrit.** Nouveau paquet `crates/system`, sans matériel ni `unsafe` : carte du micrologiciel, pages libres, tables de pages. `kernel/src/machine/memory.rs` et `image.rs` les appliquent. Décision D-022.
- **Droits.** Code du noyau en lecture et exécution, constantes en lecture, données et pile en écriture sans exécution, page zéro absente. Le noyau quitte la pile du micrologiciel pour la sienne, 128 Kio, avec une page interdite dessous.
- `py -3 outils/demarrer.py --demarrer` : RÉUSSI sur PC-A pour les images de ce lot. Lire l'adresse zéro, écrire dans le code, écrire dans une constante, exécuter une donnée : quatre refus nommés, à la bonne adresse. Récursion sans fin : `pile épuisée`. `memoire` : 51 573 pages prêtées, numérotées, relues et rendues, il n'en manque aucune.
- **Autres machines virtuelles**, essayées une fois à la main : processeur complet de QEMU, 4 processeurs, carte mère `pc`, 96 Mio, 6 Gio. `origin` et `horloge` : RÉUSSI partout.
- `cargo test -p origin-system --no-run` : RÉUSSI. Dix tests NON EXÉCUTÉS sur PC-A, attendus sur GitHub, soit 70 en tout.
- **Limite.** Environ 50 Mio restent au micrologiciel, même ce qu'il n'utilise plus.
- **Prochain geste.** Lire l'exécution de cet envoi, puis l'écran (SYS-09).

### 2026-12-22 14:11 UTC | S01 | SYS-06, noyaux de Windows et de Linux de nouveau identiques

- [Exécution n°11](https://github.com/spp4tme/ORIGIN/actions/runs/51076986576), commit `57ac495` : ÉCHEC, sur le seul contrôle final. Tests et démarrages RÉUSSIS : 70 tests sous Windows et sous Linux, quinze images, neuf programmes. Les deux noyaux fonctionnaient, mais 1 509 octets de code les séparaient sans explication.
- **Première hypothèse, écartée.** Changer seulement les séparateurs des chemins cités dans le code : 0 octet inexpliqué.
- **Cause trouvée.** Renommer le dossier `crates`, sans rien d'autre, change le code du noyau pour deux noms sur cinq, dont une fois de 1 509 octets. L'ordre des fonctions dépend du chemin des paquets. Un seul paquet dans ce dossier ne le montrait pas.
- **Correction.** Paquets déplacés à la racine, D-023. `cargo test --no-run`, Clippy, `py -3 outils/image.py --construire` : RÉUSSI. L'identité des deux noyaux reste à lire sur GitHub.

### 2026-12-22 14:16 UTC | S01 | SYS-06, clôture, puis SYS-09, texte à l'écran

- [Exécution n°12](https://github.com/spp4tme/ORIGIN/actions/runs/51078784027), commit `ef45828` : RÉUSSI, code 0. 70 tests sous Windows et sous Linux, quinze images, neuf programmes. Les noyaux de Windows et de Linux ont de nouveau le même code, 0 octet inexpliqué : la correction D-023 est la bonne.
- **SYS-09, écrit.** Le noyau demande au micrologiciel la place et la forme de l'écran, puis y peint lui-même. `system` contient la police, les couleurs et la grille de texte, `kernel/src/terminal.rs` écrit à la fois à l'écran et sur le port série. Décision D-024.
- **Police.** 150 dessins de 10 x 20 points, tracés par `outils/dessin.py`, accents français compris. GitHub vérifie que le fichier rangé est celui que le script redessine.
- **Preuve.** Essai `ecran` : soixante lignes qui défilent, chaque signe dans quatre couleurs, un texte plus long qu'une ligne, le curseur. QEMU photographie l'écran, `outils/ecran.py` le redessine d'après la copie série et compare : 1 024 000 points identiques, au premier démarrage.
- **Témoin éprouvé.** Dix captures, dont huit abîmées : un point du bord, une couleur changée d'une unité, un signe, un accent, une encre, le curseur, rouge et bleu échangés, image décalée. Toutes signalées.
- **Sans écran**, comme en validation automatique, le noyau continue sur le port série.
- `cargo test -p origin-system --no-run` : RÉUSSI. Cinq tests de plus NON EXÉCUTÉS ici, soit 75 attendus sur GitHub.
- **Prochain geste.** Lire l'exécution de cet envoi, puis le logo et l'écran de démarrage (SYS-10).

### 2026-12-22 14:26 UTC | S01 | SYS-09, clôture, puis SYS-10, écran de démarrage

- [Exécution n°13](https://github.com/spp4tme/ORIGIN/actions/runs/51079856464), commit `ba30883` : RÉUSSI, code 0. 75 tests sous Windows et sous Linux, seize images, neuf programmes, 0 octet inexpliqué entre les deux noyaux. L'essai `ecran` y réussit aussi avec QEMU 8.2.2 et un autre micrologiciel.
- **Défaut du compte rendu.** La dernière ligne des démarrages y manquait. GitHub garde 4 096 octets par résultat, et la coupe comptait des signes : les accents la dépassaient. Coupe refaite en octets. Le lanceur n'écrit plus que l'essentiel pour une image réussie.
- **SYS-10, écrit.** Logo dessiné par `outils/dessin.py` : un point lumineux trace un anneau. `system/src/splash.rs` le peint, `kernel/src/welcome.rs` mène les vérifications. Rien n'est simulé : le point avance quand la mémoire a été prêtée, relue et rendue, puis quand l'horloge a été comparée au calendrier.
- **Preuve.** Essai `accueil` : `outils/ecran.py` redessine l'écran à partir de l'étape annoncée. Captures identiques point par point, à mi-chemin et logo fini. RÉUSSI au premier démarrage.
- **Témoin éprouvé** avec quatre dessins de plus : un juste, puis un pas de trop, un accent perdu, deux lignes échangées. Tous jugés comme prévu.
- Dix-sept images démarrées sur PC-A : RÉUSSI, 0 écart. `cargo test --no-run`, Clippy : RÉUSSI. Trois tests de plus NON EXÉCUTÉS ici, soit 78 attendus sur GitHub.
- **Prochain geste.** Lire l'exécution de cet envoi, puis le clavier (SYS-11).

### 2026-12-22 14:33 UTC | S01 | SYS-10, clôture, puis SYS-11, clavier français

- [Exécution n°14](https://github.com/spp4tme/ORIGIN/actions/runs/51081925297), commit `c561d89` : RÉUSSI, code 0. 78 tests sous Windows et sous Linux, dix-sept images, neuf programmes, 0 octet inexpliqué entre les deux noyaux. Le compte rendu des démarrages est de nouveau complet.
- **Outil de lecture.** GitHub a mis plus de deux minutes à annoncer cette exécution, et l'attente a rendu le code 2, résultat inconnu. Délai porté à cinq minutes.
- **SYS-11, écrit.** `kernel/src/machine/keyboard.rs` règle le contrôleur et range les codes reçus par interruption. `system/src/keyboard.rs` les traduit : disposition française, Maj, verrouillages, AltGr, Ctrl, accents circonflexe et tréma, flèches et pavé numérique. Décision D-025.
- **Preuve.** Essai `clavier` : QEMU presse chaque touche seule, avec Maj, avec AltGr et sous verrouillage, puis les accents, les touches spéciales et le pavé. Le noyau nomme 313 touches, exactement celles de `outils/clavier.py`, une table écrite à part. RÉUSSI au premier démarrage.
- Une touche abrège l'écran de démarrage, vérifié par le même essai. Sans contrôleur, `i8042=off`, le noyau écrit `Clavier : absent` et continue. Machine `pc` : RÉUSSI aussi.
- `cargo test --no-run`, Clippy : RÉUSSI. Douze tests de plus NON EXÉCUTÉS ici, soit 90 attendus sur GitHub.
- **Prochain geste.** Lire l'exécution de cet envoi, puis le terminal interactif (SYS-12).

### 2026-12-22 14:42 UTC | S01 | SYS-11, clôture, puis SYS-12, terminal interactif

- [Exécution n°15](https://github.com/spp4tme/ORIGIN/actions/runs/51083662290), commit `89d030f` : RÉUSSI, code 0. 90 tests sous Windows et sous Linux, dix-huit images dont `clavier`, neuf programmes, 0 octet inexpliqué.
- **SYS-12, écrit.** L'ordre `interactif` montre l'écran de démarrage puis ouvre un terminal qui reste ouvert : `kernel/src/session.rs`. Ligne modifiable avec historique, commandes et mesures dans `system`. Les commandes `help`, `clear`, `version`, `memory`, `uptime`, `reboot` et `shutdown` répondent. Sans cet ordre, la validation automatique est inchangée.
- **Une panne reste lisible.** En mode interactif, sa cause s'affiche dans un bandeau rouge jusqu'à ce qu'une touche redémarre la machine. En validation automatique, elle éteint toujours la machine aussitôt.
- **Preuve, image `interactif`.** QEMU tape chaque commande, corrige une ligne au milieu, retrouve une ancienne ligne, en abandonne une, vide l'écran, redémarre, abrège le second démarrage, puis éteint. `outils/session.py` vérifie tout le texte de l'écran à chaque étape, puis le compare point par point : dix-huit captures, 0 écart, 10 secondes.
- **Preuve, image `visible`.** Pile épuisée volontairement dans un terminal ouvert : le bandeau est identique au dessin attendu, et une touche quitte la machine.
- `memory` annonce 200,8 Mio libres sur 255,1. Les 54 Mio occupés sont surtout ceux du micrologiciel, que le noyau ne reprend pas encore.
- **Un écart, expliqué.** Lancé en même temps que les compilations, l'essai `accueil` a mesuré 72 tops par seconde au lieu de 100. L'hôte était saturé et QEMU perdait des interruptions. La mesure exacte reste exigée par l'essai `horloge`, `accueil` ne juge plus que l'affichage.
- **Un second écart, dans le lanceur.** L'essai `visible` avait une capture et une trace justes, mais QEMU était parti avant de répondre à la dernière touche, celle qui arrête la machine. Le pilote admet maintenant ce départ, et seulement là.
- `cargo test --no-run`, Clippy : RÉUSSI. Dix tests de plus NON EXÉCUTÉS ici, soit 100 attendus sur GitHub.
- Trente répétitions des essais `visible`, `clavier` et `interactif`, puis les vingt images : RÉUSSI, 0 écart.
- **Prochain geste.** Lire l'exécution de cet envoi, puis les programmes NOVA depuis le terminal (SYS-13).

### 2026-12-22 14:57 UTC | S01 | SYS-12, clôture, puis SYS-13, programmes NOVA depuis le terminal

- [Exécution n°16](https://github.com/spp4tme/ORIGIN/actions/runs/51086416308), commit `61968fb` : RÉUSSI, code 0. 100 tests sous Windows et sous Linux, vingt images dont `interactif` et `visible`, neuf programmes, 0 octet inexpliqué.
- **SYS-13, écrit.** Le noyau lit `ORIGIN\PROGRAMS\*.nvc` avant d'écarter le micrologiciel. `programs` les liste, `run <nom>` en exécute un, Ctrl+C l'interrompt. Aucune limite d'étapes dans le terminal. La validation automatique garde la sienne.
- La lecture du volume a son module, `kernel/src/machine/volume.rs`. Chaque fichier occupe une mémoire à sa taille, au lieu d'une réserve fixe de 1,2 Mio.
- `outils/image.py` écrit et relit les noms longs, avec accents et minuscules. Le micrologiciel de QEMU les relit aussi.
- **Preuve, image `programmes`.** Neuf programmes, dont deux refusés, une division par zéro et deux boucles sans fin. Même texte que le témoin NVC-2, écran comparé point par point. Pour la boucle qui affiche, le témoin refait le même nombre d'étapes et doit afficher les mêmes milliers de lignes.
- **Mesure dans QEMU, sans accélération, sur PC-A.** 3,8 millions d'étapes en 0,7 seconde environ. Avec une ligne affichée toutes les neuf étapes, 13 000 lignes dans le même temps.
- **Essais uniques.** Un fichier à la place du dossier, un dossier vide, soixante-dix programmes, un fichier de 3 Mo : le terminal reste utilisable. Au-delà de 64 programmes, `programs` dit combien manquent.
- Un défaut du scénario `interactif`, corrigé : deux commandes de plus dans l'historique.
- `cargo test --no-run`, Clippy : RÉUSSI. Un test de plus NON EXÉCUTÉ ici, soit 101 attendus sur GitHub.
- Vingt et une images et neuf programmes INT-01 dans QEMU, témoins, constructeur et lanceur : RÉUSSI, 0 écart.
- **Prochain geste.** Lire l'exécution de cet envoi, puis le lanceur Windows (SYS-14).

### 2026-12-22 15:05 UTC | S01 | SYS-13, clôture, puis SYS-14, lanceur Windows

- [Exécution n°17](https://github.com/spp4tme/ORIGIN/actions/runs/51089146114), commit `58f42a1` : RÉUSSI, code 0. 101 tests sous Windows et sous Linux, vingt et une images dont `programmes`, neuf programmes, 0 octet inexpliqué.
- **SYS-14, écrit.** `ORIGIN.cmd`, à la racine, appelle `outils/ouvrir.py` : il nomme les outils absents, traduit les programmes de `examples` et les fichiers déposés dessus, compile le noyau, construit l'image et ouvre QEMU. Mode d'emploi : [ORIGIN-OS](ORIGIN-OS.md).
- **Preuve dans une vraie fenêtre, PC-A.** Lancé par `ORIGIN.cmd`, écran de démarrage puis terminal photographiés. Des messages de touches envoyés à cette seule fenêtre, avec les places d'un clavier français, y tapent `programs`, `run tours`, `clear` et `shutdown`. Réponses justes, code 0. Des doigts sur un vrai clavier : NON TESTÉ, c'est la fiche V-09.
- **Preuve sans fenêtre.** `py -3 outils/ouvrir.py --essai` : trois programmes exécutés, redémarrage, extinction, 0 écart, 10 secondes.
- **Outils absents.** Avec un chemin de recherche réduit, `ORIGIN.cmd` nomme Rust et QEMU et rend le code 1. Sans Python, il le dit aussi.
- **Un défaut trouvé et corrigé.** QEMU ne protège pas l'image qu'il utilise : une seconde fenêtre écrasait celle de la première. Chaque fenêtre a maintenant son dossier, effacé à la fermeture.
- **Place disque.** Les essais réussis gardaient leurs copies d'image et leurs captures, soit 3,8 Go accumulés sur PC-A. Ils ne gardent plus que leur trace, sauf avec `--garder`.
- Vingt et une images, neuf programmes INT-01, témoins, constructeur, lanceur, Clippy et `cargo test --no-run` : RÉUSSI, 0 écart.
- **Prochain geste.** Lire l'exécution de cet envoi, puis clore SYS-14.

### 2026-12-22 15:10 UTC | S01 | SYS-14, première exécution en échec, corrigée

- [Exécution n°18](https://github.com/spp4tme/ORIGIN/actions/runs/51091187397), commit `a2150ff` : ÉCHEC, code 1, dans l'étape « V-02 à V-05, démonstrations ». Toutes ses vérifications étaient justes, y compris les deux outils absents nommés par `ORIGIN.cmd`. GitHub reprend le code de la dernière commande, ici le 1 attendu du lanceur. Le script finit maintenant par `exit 0`, et un écart l'interrompt toujours.
- Le reste a réussi : 101 tests par système, vingt et une images, neuf programmes, image du lanceur démarrée en 8,2 secondes avec 0 écart, 0 octet inexpliqué.
- **Corrigé dans le même envoi.** Un arrêt brutal de QEMU donne son code et laisse la fenêtre de commandes ouverte. Certains codes de Windows passaient pour un succès.
- **Autres machines virtuelles, sur PC-A.** L'image du lanceur réussit la même session avec 128 Mio, 2 Gio et 6 Gio de mémoire, quatre processeurs, la carte mère `pc`, le processeur `max`, et des écrans de 800 x 600 et 1920 x 1080. Essai unique, 0 écart.
- **Prochain geste.** Lire l'exécution suivante, puis clore SYS-14.

### 2026-12-22 15:13 UTC | S01 | SYS-14, clôture : ORIGIN OS est utilisable

- [Exécution n°19](https://github.com/spp4tme/ORIGIN/actions/runs/51091815505), commit `badb4df` : RÉUSSI, code 0. 101 tests sous Windows et sous Linux, vingt et une images, neuf programmes, 0 octet inexpliqué. L'image du lanceur démarre sous Linux avec 0 écart. Sous Windows, `ORIGIN.cmd` nomme les deux outils absents et rend le code 1.
- **Essais uniques sur PC-A.** La suite de commandes de la fiche V-09, tapée par QEMU, donne ce que la fiche annonce. Le lanceur réussit aussi depuis une copie neuve du dépôt, dans un chemin avec espace et accent. Sur une machine sans contrôleur de clavier, le terminal prévient puis s'éteint après 10 secondes.
- La demande d'Anthony est satisfaite, de SYS-04 à SYS-14, chaque étape lue sur GitHub. La validation automatique existante n'a pas changé de comportement.
- **Reste à Anthony.** La fiche V-09 sur un vrai clavier, ici puis sur PC-B.
- **Prochain geste.** Choisir la suite : SYS-07, plusieurs programmes à la fois, NOVA-10, les fonctions, ou EVE-04, des exercices à boucles.

### 2026-12-22 20:25 UTC | S02 | SYS-07, prise en main sur PC-B

- Demande d'Anthony : continuer seul, en commençant par plusieurs programmes à la fois. SYS-07 passe `EN_COURS`.
- **Première session sur PC-B.** Windows 11, Core Ultra 7 255HX, 32 Go, Rust 1.100.0, QEMU 11.2.0, Python 3.14. Aucune règle n'y bloque les exécutables fraîchement compilés.
- **Référence, commit `56ed88d`, avant toute modification.** `cargo fmt --check`, Clippy (hôte et noyau) : RÉUSSI. `cargo test --no-fail-fast` : 101 tests réussis, 0 échec, première exécution native sur un PC du projet.
- Témoins NOVA-0, NOVA-1, NVC-1, NVC-2, dessin, écran, image, lanceur, enchaînement : 0 écart. Comparaisons à `target/release/nova.exe` : 0 écart. Banc EVE, graines 1 et 22122026 : 0 écart.
- QEMU : vingt et une images en 36 secondes, neuf programmes INT-01, image du lanceur, 0 écart. Noyau de 256 512 octets, empreinte `d35a9747…`.
- Parcours court : `tours` donne 42, `compte-a-rebours` finit avec 39 étapes et s'arrête par B301 après ses trois lignes avec 38, `print(tour * 7);` est refusé en 1:7 par N401.
- **Deux défauts reproduits, hors du dépôt.** `traduire` reçoit `Mon jeu.nova` et `mon-jeu.nova` : un seul programme sort, celui donné en dernier. De même pour deux noms aux 32 premiers signes égaux, et pour `().nova` et `[].nova`. `Session.lister({})` lève `ValueError`.
- NON TESTÉ : ORIGIN OS avec un vrai clavier, fiche V-09.
- **Prochain geste.** Cas de régression, corrections, puis la politique de partage de SYS-07.

### 2026-12-22 20:31 UTC | S02 | SYS-07, préparation : noms en double et image sans programme

- **Noms.** `traduire`, dans `outils/ouvrir.py`, refuse maintenant tous les fichiers différents qui demandent le même nom, les cite et dit d'en renommer un. L'ordre des fichiers n'y change rien. Le même fichier donné par plusieurs chemins ne compte qu'une fois. Les originaux ne sont pas touchés.
- **Preuve.** Cas écrits avant la correction, 33 écarts sur l'ancien code, 0 ensuite : sept conflits dans tous les ordres, dont trois fichiers pour un nom, deux contenus identiques et un fichier déposé face à un exemple. La fenêtre prévient avant d'écrire l'image, `--essai` rend le code 1.
- **Liste des programmes.** `Session.lister` accepte une image sans programme et compte ceux que le noyau laisse de côté au-delà de 64. Le témoin vérifie désormais aussi les lignes sorties de l'écran : la première ligne d'une longue liste pouvait être fausse sans être remarquée.
- **Preuve.** `py -3 outils/session.py`, nouveau : dix-huit listes sur un terminal de papier, justes puis fausses, 0 écart en 4 secondes. Dans QEMU, image `interactif` sans programme et nouvelle image `catalogue` de 66 programmes : RÉUSSI.
- `py -3 outils/ouvrir.py --essai` : 0 écart. Témoins de l'écran, de l'image et du lanceur : 0 écart. Aucun fichier Rust modifié, même noyau `d35a9747…`.
- Raccordé à la CI : `session` et `ouvrir --outil` sous Windows, l'image `catalogue` et `ouvrir --essai` sous Linux. NON LU sur GitHub.
- **Prochain geste.** La politique de partage entre programmes, dans `system`.

### 2026-12-22 21:03 UTC | S02 | SYS-07, les tâches vivent dans le noyau

- [Exécution n°20](https://github.com/spp4tme/ORIGIN/actions/runs/51162714343), commit `ba692a1` : RÉUSSI. Vingt-deux images, dont `catalogue`, ouverture, neuf programmes, banc EVE : 0 écart.
- **Écrit.** `system/src/tasks.rs` : une file de huit tâches au plus, un tour de 1 000 étapes chacune, un numéro qui ne sert qu'une fois. `start`, `jobs` et `stop` dans `system/src/command.rs`. `kernel/src/jobs.rs` : trois pages prêtées par tâche, rendues dès sa fin.
- **Une tâche bavarde attend.** La sortie peut dire qu'elle est pleine : la VM rend la main juste après l'affichage. Une ligne par tâche et par image, vingt-cinq par seconde au plus, aucune perdue.
- `examples/somme.nova` donne 50005000 en 130 010 étapes. Avec 130 009, B301 en `+88` sans rien afficher.
- **Preuves sur l'hôte.** `cargo test -p nova --test machine` : 22 réussis. `cargo test -p origin-system` : RÉUSSI, dont cinq pour les tâches : modèle par ancienneté, attente bornée, saturation, dernier numéro, 10 000 opérations avec pages rendues, vrais programmes à tour de rôle comparés à leur exécution seule. Clippy hôte et noyau : aucun avertissement.
- **Essais uniques dans QEMU, à la main.** Deux boucles sans fin avancent sans frappe, `somme` et `division` finissent à côté, deux `bavard` écrivent pendant une saisie corrigée au milieu, l'invite revient avec son curseur.
- Reste à écrire : la démonstration vérifiée, ses contrôles négatifs, le mode démonstration du lanceur.
- **Prochain geste.** `outils/taches.py`.

### 2026-12-22 21:21 UTC | S02 | SYS-07, démonstration des tâches réussie sur PC-B

- **Écrit.** `outils/taches.py`, images `taches` et `etroit`, `ORIGIN.cmd --demo`, décision D-029, mode d'emploi et architecture à jour. Délai par défaut du lanceur porté de 30 à 90 secondes : la démonstration en prend 25.
- **Preuve, un seul démarrage de `taches`, 0 écart.** Deux boucles sans fin gagnent le même nombre d'étapes sans aucune frappe. À côté d'elles : `somme` donne 50005000 en 130 010 étapes, `tours` 42 en 6, `division` 3 puis 6 puis N502 en 3:13. Pendant un calcul de 2 700 008 étapes au premier plan, chaque boucle en gagne au moins 2,7 millions.
- Un bavard écrit pendant qu'une ligne se corrige au milieu : texte et curseur identiques avant et après chacune de ses lignes. Ctrl+C, Ctrl+L, Échap, flèche haut et `programs` répondent comme avant. Ctrl+C n'arrête que le premier plan.
- Onze demandes refusées sans effet, numéro périmé compris. Huit tâches : 96 Kio, neuvième refusée. Après leur arrêt, 0 Kio. Un redémarrage oublie les tâches en cours.
- **Preuve de `etroit`, sept pages libres.** La troisième tâche est refusée sans user de numéro. Une place libérée resert quatre fois de suite.
- **Le témoin est éprouvé.** Vingt-sept noyaux de papier : deux justes acceptés, vingt-cinq fautifs refusés, chacun pour sa vraie raison.
- **Mesures, une exécution, QEMU 11.2.0 sans accélération.** 3,0 à 3,7 millions d'étapes par seconde pour chacune des deux boucles. Invite revenue en 32 à 44 ms avec trois tâches. `Machine` : 10 264 octets. Noyau : 272 384 octets, `ba34ae0d…`.
- **Dans une vraie fenêtre, PC-B.** `.\ORIGIN.cmd --demo`, commandes tapées par messages à cette seule fenêtre : deux tâches lancées, arrêtées une par une, `shutdown`, code 0. Vrai clavier : NON TESTÉ.
- `cargo test --no-fail-fast` : 111 réussis, 0 échec. `cargo fmt --check`, Clippy hôte et noyau : RÉUSSI. Vingt-quatre images, `ouvrir.py --essai` avec quatre programmes, neuf programmes INT-01 avec `nova`, comparaisons à `nova.exe`, banc EVE, onze témoins et outils : 0 écart.
- **Deux attentes corrigées dans les outils.** `stop -1` répond que les numéros commencent à 1. Deux commandes de plus dans l'historique du scénario `interactif`.
- **Prochain geste.** Envoyer, lire l'exécution de GitHub, clore SYS-07, puis écrire la fiche SYS-08.

### 2026-12-22 21:31 UTC | S02 | SYS-07 validé par GitHub, SYS-08 ouvert

- **Preuve.** [Exécution n°21](https://github.com/spp4tme/ORIGIN/actions/runs/51173220024), commit `9f157e6` : RÉUSSIE. 111 tests Rust sous Windows et sous Linux, vingt-quatre images comme prévu dans QEMU sous Linux, quatre programmes dans l'image du lanceur, neuf programmes INT-01, onze outils à 0 écart. Noyaux de Windows et de Linux : 272 384 octets, 0 octet inexpliqué.
- SYS-07 passe à `VALIDE`.
- **SYS-08, contrat écrit avant le code** : `docs/SEPARATION.md`. L'exécuteur est un programme séparé au niveau 3, cinq services, la mémoire et les fautes ont chacune un propriétaire.
- **Prochain geste.** Droit « utilisateur » et tables d'une tâche dans `system/src/address_space.rs`, comparés à un processeur naïf.

### 2026-12-22 21:50 UTC | S02 | SYS-08, étape 1 écrite et éprouvée sur le PC, étape 2 commencée

Écrit, pas encore enregistré dans Git : `system/src/` (`address_space.rs` avec le droit « utilisateur », `executable.rs`, `space.rs`, `service.rs`, `fault.rs` venu du noyau), leurs tests `system/tests/address_space.rs` et `programs.rs`, un processeur de papier `system/tests/common/processor.rs`, puis le paquet `runner/` (exécuteur, `src/probe.rs` provisoire).
`Machine::advance` distingue maintenant une sortie pleine (`Blocked`) d'étapes dépensées (`Paused`) ; `Machine::exhausted` donne l'erreur B301.
Commandes : `cargo test -p origin-system --test address_space --test programs` (7 et 7 réussis), `cargo test -p nova --test machine` (réussi). 33 défauts introduits un à un : 31 remarqués, un texte mal visé, un sans effet possible (une adresse qui fait le tour n'est de toute façon pas lisible).
Reste à faire : passage au niveau 3 dans `kernel/src/machine/processor.rs`, `kernel/src/process.rs`, branchement de `run`, `start` et de la validation automatique, images. Le noyau actuel exécute encore les programmes avec ses droits.

### 2026-12-22 22:09 UTC | S02 | SYS-08, le noyau exécute les programmes au niveau 3

- **Correction de l'entrée précédente.** `cargo test -p nova --test machine` y était dit réussi : il ne compilait pas, deux branches manquaient après l'ajout de `Blocked`. Corrigé, et le contrôle par tranches compare maintenant aussi l'erreur B301.
- `cargo test --no-fail-fast` : 120 réussis, 0 échec.
- **Écrit, pas encore enregistré dans Git.** Segments et porte du niveau 3 dans `kernel/src/machine/processor.rs`, tâches dans `kernel/src/process.rs`. `run`, `start` et la validation automatique passent par l'exécuteur, le noyau ne lit plus aucun bytecode. `outils/image.py` construit et range l'exécuteur.
- **Premier démarrage** : `py -3 outils/demarrer.py --demarrer`, 24 images, 21 comme prévu, dont toutes les fautes du noyau. Trois écarts, tous dans les attentes : une tâche prend 40 Kio au lieu de 12 (`taches`, `etroit`), et un programme abîmé est refusé par l'exécuteur, donc après le lancement (`programmes`).
- **Mesure, 5 démarrages par réglage, calcul de 9 900 008 étapes.** 7,5 millions d'étapes par seconde avant SYS-08, 7,3 à 8,7 selon la tranche. Écart dans le bruit : la tranche reste à 10 000 étapes.
- **Prochain geste.** Ces trois scénarios, puis la sonde qui tente ce qui est interdit.

### 2026-12-22 22:20 UTC | S02 | SYS-08, la sonde tente ce qui est interdit et rien ne passe

- **Écrit.** `runner/src/probe.rs`, une sonde qui prend la place de l'exécuteur dans deux images : `separation` (51 tentatives l'une après l'autre, à tour de rôle avec un calcul témoin) et `voisines` (un terminal, de vrais programmes et la sonde à côté). `outils/separation.py` dit ce qui doit en sortir et relit les tables de pages que montre QEMU.
- **Preuve**, `py -3 outils/demarrer.py --demarrer programmes taches etroit voisines separation sans-executeur executeur-abime` : 7 images, 0 écart. Lire ou écrire le noyau, une autre tâche, son propre code, exécuter sa pile, toucher un port, l'horloge ou les tables : chaque fois une faute au nom de la tâche, avec son motif. Le témoin finit avec le bon résultat.
- `voisines` : QEMU, figé en plein calcul, montre deux programmes au niveau 3 avec 14 pages chacun. Seuls le code et les constantes de l'exécuteur sont communs. Invite revenue en 63 ms à côté d'une boucle qui ne rend jamais la main.
- Sans exécuteur, ou avec un autre fichier à sa place : message clair, le terminal répond.
- **Trouvé par l'essai** : `push gs` s'assemble sur deux octets avec cet assembleur, ce qui décalait les registres relus par la sonde. Corrigé dans la sonde.
- **Prochain geste.** Des noyaux volontairement fautifs, que ces deux images doivent refuser. Puis mesures, CI et documentation.

### 2026-12-22 22:38 UTC | S02 | SYS-08, séparation éprouvée, lot prêt à envoyer

- **Consigne d'Anthony, reçue pendant le lot** : réduire les vérifications supplémentaires et garder l'essentiel. Les campagnes ci-dessous étaient déjà faites. La suite s'en tient aux contrôles qui prouvent chaque lot.
- **Correction de l'entrée précédente.** La sonde fait 58 tentatives, et non 51.
- **Dix-neuf noyaux volontairement fautifs**, un défaut chacun, présentés à `separation` puis à `voisines`. Dix-huit remarqués. Le dernier gardait les tables d'un programme après son tour : `voisines` compare maintenant l'état du processeur au repos, et le remarque.
- Quatre modèles de processeur de QEMU (`max`, `qemu64`, `Nehalem`, `EPYC`) : même résultat.
- **Consommation, même machine et même QEMU, 3 passages, médiane.** Au repos 1,2 % d'un cœur avant et après SYS-08. Deux boucles : 98,8 % puis 99,2 %. Aucune différence visible.
- **Contrôles du lot**, PC-B : `cargo test --no-fail-fast` 120 réussis, 0 échec ; Clippy hôte, noyau et exécuteur sans avertissement ; `py -3 outils/image.py --construire` et `--construire --controle` 0 écart ; `py -3 outils/demarrer.py --demarrer` 28 images, 0 écart ; `py -3 outils/integration.py --moteur target/release/nova.exe` 9 programmes, 0 écart ; `py -3 outils/ouvrir.py --essai` 0 écart.
- **Deux oublis trouvés par ces contrôles** : l'épreuve de `ouvrir.py` attendait un programme abîmé dans la démonstration, et la construction de contrôle refusait `__chkstk`, une fonction que seule la cible UEFI fournit. Corrigés dans les outils.
- Noyau 281 088 octets, `0200a6aa…`. Exécuteur 18 944 octets, `89f16444…`. Une tâche : 40 Kio.
- **Écrit.** Décision D-030, architecture, mode d'emploi, plan, commandes et validation à jour. La CI contrôle aussi l'exécuteur et compare ceux de Windows et de Linux.
- **Prochain geste.** Lire l'exécution de GitHub, clore SYS-08, puis SYS-01.

### 2026-12-22 22:48 UTC | S02 | SYS-08, une attente dépendait de la version de QEMU ; SYS-01 écrit

- **Échec consigné.** [Exécution n°22](https://github.com/spp4tme/ORIGIN/actions/runs/51188576097), commit `52f8c28` : 27 images sur 28 comme prévu sous Linux, `separation` en écart. QEMU 8.2 refuse deux tentatives par une autre faute que QEMU 11.2 : lire une adresse impossible (faute 14 au lieu de 13) et exécuter l'octet `F1` (faute 6 au lieu de 1). Le noyau arrête la tâche dans les deux cas, aucune protection n'est en cause. Les tests Rust sous Linux, placés après, n'ont pas été lancés.
- **Corrigé** dans `outils/separation.py` : chacune de ces deux tentatives a deux réponses admises. Les 35 tentatives visibles dans la trace de Linux y répondent. Les 23 autres étaient coupées, la prochaine exécution les jugera.
- `outils/demarrer.py` ne montre plus que les lignes en écart, à la fin, où GitHub les garde.
- **SYS-01 écrit.** `voisines` réunit maintenant temps, mémoire, tâches, fautes et séparation. `py -3 outils/demarrer.py --demarrer voisines` : RÉUSSI, invite revenue en 32 ms, horloge à 0,8 s de celle du PC après 5 s, limite 2 s. Tableau des propriétés dans `docs/DEMARRAGE-OS.md`.
- Contrôles : `outils/separation.py`, `outils/demarrer.py`, `outils/taches.py` et les images `separation` et `voisines`, 0 écart.
- **Prochain geste.** Lire l'exécution de GitHub, clore SYS-08 et SYS-01, puis le contrat des fonctions (NOVA-10).

### 2026-12-22 22:54 UTC | S02 | SYS-08 et SYS-01 validés par GitHub, NOVA-10 ouvert

- **Preuve.** [Exécution n°23](https://github.com/spp4tme/ORIGIN/actions/runs/51190449844), commit `4008ad6` : RÉUSSIE. 28 images comme prévu dans QEMU 8.2 sous Linux, dont les 58 tentatives de la sonde ; 120 tests Rust sous Windows et sous Linux ; quatre programmes dans l'image du lanceur, neuf programmes INT-01, onze outils à 0 écart. Noyau de 281 088 octets et exécuteur de 18 944 octets, construits sous Windows et sous Linux : 0 octet inexpliqué.
- SYS-08 et SYS-01 passent à `VALIDE`. Les fondations du système sont réunies.
- **NOVA-10 commencé.** Contrat écrit dans `docs/NOVA-2.md`, avant tout moteur et tout témoin.
- **Prochain geste.** Cas de référence écrits à la main dans `corpus/nova-2/`, puis `outils/temoin_nova2.py`.

### 2026-12-22 23:03 UTC | S02 | NOVA-10, contrat des fonctions éprouvé par un témoin

- **Écrit.** `docs/NOVA-2.md`, `docs/NVC-3.md` (proposition du format), décision D-031, `corpus/nova-2/` (111 programmes et deux anciens refus qui changent), `outils/temoin_nova2.py`. Aucun fichier Rust modifié.
- **Attentes écrites avant le témoin**, à la main, étapes comprises. Au premier passage, 112 cas sur 113 et 20 bornes sur 21 étaient d'accord. Les deux écarts étaient des erreurs de mon compte, relues puis corrigées : une colonne (`depassement-dans-une-fonction`, 1:37 et non 1:36) et un total d'étapes (266 et non 264).
- **Preuve.** `py -3 outils/temoin_nova2.py` : 113 cas, 21 bornes, 271 anciens cas inchangés avec leurs étapes, 2 000 programmes au hasard comparés à NOVA-1 et 2 000 programmes à fonctions rejoués au budget exact puis avec une étape de moins, graine 1. 0 écart.
- **Témoin éprouvé.** Douze défauts plantés dans une copie, dont les arguments inversés, une étape oubliée et des variables partagées entre deux appels. Tous remarqués.
- `outils/temoin_nova1.py` est réorganisé pour être prolongé. Il tire les mêmes 5 000 programmes au hasard qu'avant.
- **Prochain geste.** Lire l'exécution de GitHub, puis NOVA-11 : témoin du format NVC-3, puis les fonctions dans l'interpréteur Rust.

### 2026-12-22 23:28 UTC | S02 | NOVA-10 validé par GitHub ; NOVA-11, les deux moteurs exécutent les fonctions

- **Preuve de NOVA-10.** [Exécution n°24](https://github.com/spp4tme/ORIGIN/actions/runs/51193295787), commit `eeea6bf` : RÉUSSIE. Témoins NOVA-0 à NOVA-2 et NVC-1 à NVC-2, tests Rust sous Windows et sous Linux, 28 images dans QEMU, 0 écart. NOVA-10 passe à `VALIDE`.
- **Témoin du format écrit** : `outils/temoin_nvc3.py` et `corpus/nvc-3/`. `py -3 outils/temoin_nvc3.py` : 33 programmes valides, 45 fichiers invalides, 9 fabriqués, 930 programmes au hasard, 0 écart. L'ordre exact des contrôles est ajouté à `docs/NVC-3.md`.
- **Erreur du témoin NOVA-2 corrigée.** Il comptait les fonctions dans les 1 024 déclarations. Le contrat n'y met que les variables et les paramètres. Un cas à 1 100 fonctions est ajouté.
- `outils/temoin_nova1.py` et `outils/temoin_nvc2.py` ne se comparent plus au moteur Rust : `temoin_nova2.py` et `temoin_nvc3.py` s'en chargent.
- **Écrit en Rust** : `nova/src/ast.rs`, `lexer.rs`, `parser.rs`, `checker.rs`, `calls.rs` (nouveau), `interpreter.rs`, `compiler.rs`, et dans `nova-vm` : `format.rs`, `instruction.rs`, `program.rs`, `verifier.rs` (nouveau), `machine.rs`.
- **Premier essai réussi.** `py -3 outils/temoin_nova2.py --comparer target/release/nova.exe` : corpus, bornes et 2 000 programmes au hasard, 0 écart. `py -3 outils/temoin_nvc3.py --comparer target/release/nova.exe` : 500 programmes, leurs octets, leurs étapes et leurs fichiers abîmés, 0 écart.
- **Reste à tester** : les essais Rust ne connaissent pas encore les fonctions, l'image et le noyau n'ont pas été reconstruits. La CI appelle encore les anciens témoins avec `--comparer` : à corriger avant tout envoi.
- **Prochain geste.** `nova/tests`, puis les outils et l'image.

### 2026-12-22 23:38 UTC | S02 | NOVA-11, les fonctions s'exécutent du PC au noyau

- **Essais Rust adaptés** aux corpus `nova-2` et `nvc-3` : octets, étapes, fichiers fabriqués et abîmés, bornes (64 fonctions en cours, 256 valeurs en attente, 1 024 déclarations avec les paramètres), programmes au hasard à fonctions, machine coupée à chaque étape dans des appels imbriqués. `cargo test --no-fail-fast` : 125 réussis, 0 échec. Clippy sans avertissement.
- **Pile de la commande.** Le programme le plus profond (64 fonctions, 63 blocs et 64 parenthèses chacune) demande 60 Mio sans optimisation et 5,6 Mio avec. `nova` réserve maintenant 128 Mio d'adresses au lieu de 8. Un essai lance ce programme avec le vrai exécutable.
- **Exemples** : `examples/fonctions.nova` (celui du contrat) et `examples/jumeaux.nova` (20 726 étapes, donc coupé en trois tours dans le noyau).
- **Outils** : image, session, tâches, lanceur, INT-01 et banc EVE emploient `temoin_nvc3.py` et `temoin_nova2.py`. Le lanceur explique un code d'après le contrat le plus récent.
- **Preuve dans QEMU, PC-B.** `py -3 outils/image.py --construire` : deux constructions identiques, noyau de 281 088 octets, exécuteur de 21 504 octets (18 944 avant). `py -3 outils/demarrer.py --demarrer` : 28 images, 0 écart, avec `jumeaux` lancé à côté de deux boucles sans fin. `py -3 outils/integration.py --moteur target/release/nova.exe` : 11 programmes, 0 écart, dont `fonctions` et `echec-profond`, nouveaux. `py -3 outils/ouvrir.py --essai` : 6 programmes, 0 écart.
- Une tâche garde ses 40 Kio. La machine NOVA passe de 10 264 à 10 528 octets, dans une pile de 20 Kio où l'exécuteur en occupe 11.
- **Reste.** Documents à jour, puis envoi et lecture de GitHub.

### 2026-12-22 23:46 UTC | S02 | NOVA-11 validé, NOVA-14 commencé

- [Exécution n°25](https://github.com/spp4tme/ORIGIN/actions/runs/51200214242), commit `0231d9a` : RÉUSSIE. Windows et Linux : 125 tests Rust, comparaisons aux témoins NOVA-2 (2 000 programmes) et NVC-3 (500), 28 images, 11 programmes INT-01, lanceur, 0 écart.
- NOVA-14 : contrat de `nova call` écrit avant le code, [APPEL](APPEL.md), décision D-032. Reste : commande, bibliothèque de déploiement, vérification par énumération.

### 2026-12-22 23:53 UTC | S02 | NOVA-14, une fonction NOVA calculée depuis le terminal

- `nova call` : `nova/src/call.rs` (valeurs typées, contrôles, calcul par l'interpréteur de référence) et `nova/src/answer.rs` (JSON en ASCII). Erreurs N601 à N606. Fonctions de déploiement dans `examples/calculs/deploiement.nova`, version à exécuter dans `examples/vagues.nova`.
- Les sept résultats demandés par Anthony sont obtenus. `py -3 outils/deploiement.py --moteur target/release/nova.exe` : 19 cas fixes, 600 au hasard, 2 419 appels, étapes et positions comparées au témoin, 31 demandes lues par le lecteur JSON de Python, 0 écart en 9 s. `ConvertFrom-Json` de PowerShell 5.1 relit aussi la réponse, accents et plus grand entier compris.
- Deux attentes fausses dans mon premier essai de l'outil, corrigées : un nom de fichier du corpus qui n'existe pas, et une tabulation attendue comme caractère masqué. `nova` avait raison.
- **Coût mesuré, PC-B** : 25,0 ms par lancement, dont 23,1 pour démarrer un programme. Lecture 48 µs, analyse 20 µs, calcul 0,3 µs (médianes).
- `cargo test --no-fail-fast` : 127 réussis, 0 échec. Images `programmes`, `catalogue`, `interactif` et image du lanceur dans QEMU avec le nouvel exemple : 0 écart.
- Reste : envoi et lecture de GitHub.

### 2026-12-23 00:01 UTC | S02 | NOVA-14 validé, EVE-04 écrit, DEMO-01 commencé

- [Exécution n°26](https://github.com/spp4tme/ORIGIN/actions/runs/51202249133), commit `06db924` : RÉUSSIE. Windows et Linux : 127 tests Rust, `nova call` comparé à l'énumération, 0 écart. NOVA-14 passe à `VALIDE`.
- **EVE-04.** Sept exercices de plus : plus grand de deux nombres, valeur absolue, somme de 1 à n, factorielle, nombre de multiples, plus grand diviseur commun, nombre premier. 91 candidats de plus, dont les verdicts ont été écrits avant tout lancement. Au premier passage, les 91 verdicts étaient ceux prévus.
- `py -3 eve/banc.py` : 13 exercices, 139 candidats, graines 1, 2 et 3, 0 écart en 3 s. Avec `--moteur target/release/nova.exe` : 0 écart en 32 s.
- **Correcteur éprouvé.** Le banc fausse chaque règle sans toucher aux exemples et vérifie qu'un verdict change. Un faux moteur donne « Panne du moteur, aucun verdict », code 3. Une réponse apprise par cœur, une borne fausse d'un cran et une boucle sans fin sont refusées.
- Les règles répondaient par des entiers seulement. Elles acceptent maintenant `true` et `false`, comparés tels que NOVA les affiche.
- **Demande d'Anthony, reçue pendant ce lot** : six lots de plus après NOVA-13. Ordre dans [TACHES](TACHES.md), sous « Suite retenue ».
- **Prochain geste.** DEMO-01 : reproduire dans un dossier temporaire l'effacement des programmes modifiés par `--demo`.

### 2026-12-23 00:16 UTC | S02 | EVE-04 validé, DEMO-01 écrit, NOVA-12 commencé

- [Exécution n°27](https://github.com/spp4tme/ORIGIN/actions/runs/51203678564), commit `408d491` : RÉUSSIE. EVE-04 passe à `VALIDE`.
- **Effacement reproduit.** Dans un dossier temporaire, un second appel de `ecrire_demonstration` remettait l'original à la place d'un programme modifié. Aucune vraie copie n'a été touchée.
- **Corrigé.** Les originaux sont dans `examples/demo`. `--demo` ne crée que les copies absentes de `target/origin/demo`, nomme celles qui diffèrent et les garde. `--origine` rejoue la version d'origine sans les lire. Le contrôle est dans `py -3 outils/ouvrir.py --outil`.
- La trace d'une séance ne remplace plus celle d'avant : elle devient `trace-precedente.txt`. Un micrologiciel absent n'est plus annoncé comme un QEMU absent. Une faute dans un programme s'affiche même s'il manque un outil.
- **Deux démonstrations**, dans [DEMOS](DEMOS.md). `py -3 outils/ouvrir.py --essai` tape les dix commandes de la première dans QEMU, `py -3 outils/deploiement.py --moteur target/release/nova.exe` joue les six de la seconde.
- **Preuve, PC-B.** Depuis une copie propre du projet, dans un dossier « ORIGIN démo été » hors du dépôt, `ORIGIN.cmd --essai` : 7 puis 11 programmes, 0 écart, code 0, 17 s avec la compilation à froid. Déploiement : 2 419 appels, 31 demandes, 6 commandes, 0 écart.
- Un premier essai de cette copie avait échoué par ma faute : `tar` ne lit pas un chemin écrit à la façon de Windows.
- Mesures dans [MESURES](MESURES.md).
- **Prochain geste.** NOVA-12 : contrat des textes et des tableaux, `docs/NOVA-3.md`, avant tout code.

### 2026-12-23 00:45 UTC | S02 | DEMO-01 validé ; NOVA-12, contrats et témoins des textes et des tableaux

- [Exécution n°28](https://github.com/spp4tme/ORIGIN/actions/runs/51206506739), commit `1db1ccb` : RÉUSSIE. DEMO-01 passe à `VALIDE`.
- **Contrats écrits avant tout code** : [NOVA-3](NOVA-3.md) pour le langage, [NVC-4](NVC-4.md) pour le bytecode, D-033 pour les choix. Une valeur n'est jamais une adresse : un texte et un tableau sont un numéro dans une table vérifiée.
- **Témoins** : `outils/temoin_nova3.py` et `corpus/nova-3/`, 165 cas dont chaque attente, étapes comprises, a été calculée à la main. 0 écart au premier lancement. 384 anciens cas inchangés, 2 000 programmes NOVA-2 au hasard avec les mêmes étapes.
- `outils/temoin_nvc4.py` et `corpus/nvc-4/` : 65 programmes valides, 56 fichiers invalides, 19 fabriqués, 989 programmes au hasard comparés à l'arbre étape par étape, 0 écart. Deux de mes attentes étaient fausses, des places mal comptées, corrigées après un nouveau calcul à la main.
- Les témoins NOVA-1, NOVA-2, NVC-2 et NVC-3 ont reçu des points de prolongement. Mêmes corpus, mêmes programmes au hasard, mêmes résultats qu'avant.
- **Reste.** Rust : `nova-vm`, `nova`, `runner`. Puis les outils, l'image et QEMU.
- **Prochain geste.** `nova-vm/src/format.rs` : version 4, bornes et tables.

### 2026-12-23 01:07 UTC | S02 | NOVA-12, textes et tableaux dans les moteurs Rust

- `nova-vm` : version 4, tables vérifiées avant l'exécution (`nova-vm/src/tables.rs`), dix instructions de plus, refus B212 et B213, arrêts N503 et B302. `nova` : lecture des textes, tableaux, contrôles N205 à N207, N309 et N310, `nova call` avec des arguments de type `text` et tableau.
- Le compilateur choisit la plus ancienne version qui connaît toutes les instructions du programme. Un source NOVA-2 donne donc les mêmes octets qu'avant.
- `py -3 outils/temoin_nova3.py --comparer target/release/nova.exe` : 2 000 programmes, 0 écart au premier lancement. `py -3 outils/temoin_nvc4.py --comparer target/release/nova.exe --essais 500` : 0 écart, fichiers abîmés compris.
- `cargo test --no-fail-fast` : deux essais de limites échouaient, leurs attentes étaient fausses. Corrigées, 15 sur 15.
- **Coût évité.** Compter les étapes à chaque instruction ralentissait la machine d'environ 15 %. Le compte supplémentaire est réservé à `FILL` et `PRINTT` : durées de nouveau comparables à celles d'avant.
- Exemple : `nova call examples/calculs/durees.nova moyenne "[12, 19, 17, 40, 12]"` donne 20.
- **Reste.** `cargo test` entier après la dernière retouche, l'exécuteur, le noyau, les outils, QEMU, la CI.
- **Prochain geste.** `py -3 outils/image.py --construire`, puis les outils qui importent `temoin_nova2` ou `temoin_nvc3`.

### 2026-12-23 01:17 UTC | S02 | NOVA-12, textes et tableaux jusque dans ORIGIN OS

- **Noyau.** Rien à changer dans `kernel` : le service d'affichage refusait déjà les signes de commande. `runner/src/lib.rs` affiche maintenant une ligne même quand le texte est vide.
- **Taille.** Exécuteur 21 504 puis 30 208 octets, noyau inchangé à 281 088. Une tâche tient toujours dans 40 Kio.
- **QEMU, PC-B.** 28 images : 27 conformes au premier passage. Dans `taches`, une boucle avait un tour de retard sur l'autre. Le noyau était juste : l'hôte avait suspendu la machine, l'horloge avait coupé un tour, comme le prévoit [SEPARATION](SEPARATION.md). Le témoin tolérait 1 000 étapes, l'ancienne taille d'un tour, au lieu de 10 000. Il admet maintenant un tour ou un dixième du gain. Son noyau de papier « une boucle délaissée » reste refusé. `taches`, `programmes`, `voisines` et `etroit` rejouées : 0 écart.
- **Aucun reste d'une tâche à l'autre.** Dans l'image `programmes`, `cases-pleines` remplit 1 000 cases, puis `cases-vides`, un fichier fabriqué, compte les siennes sans les avoir remplies : 0.
- **Hôte et noyau.** `py -3 outils/integration.py --moteur target/release/nova.exe` : 15 programmes, 0 écart, dont des accents, une ligne vide, des signes qui imitent un ordre d'écran, une case absente et un programme qui écrit les mêmes mots que le noyau.
- **Lanceur.** `py -3 outils/ouvrir.py --essai` : images de 9 et 13 programmes, 0 écart.
- `cargo test --no-fail-fast` : 136 réussis, 0 échec. Les deux comparaisons, `eve/banc.py --moteur` et `outils/deploiement.py --moteur` : 0 écart.
- **À l'usage.** PowerShell 5.1 retire les guillemets d'un tableau de textes donné à `nova call`. Le message d'erreur le dit maintenant, et [APPEL](APPEL.md) donne l'écriture qui marche.
- Les comparaisons au moteur quittent `temoin_nova2.py` et `temoin_nvc3.py` pour les témoins qui les prolongent.
- **Reste** : envoi et lecture de GitHub.

### 2026-12-23 01:26 UTC | S02 | NOVA-12 validé, NOVA-13 commencé

- [Exécution n°29](https://github.com/spp4tme/ORIGIN/actions/runs/51216989331) du commit `256fffc` : RÉUSSIE. Windows et Linux, 28 images, 15 programmes INT-01, 0 écart. NOVA-12 passe à `VALIDE`.
- NOVA-13 : contrats [NOVA-4](NOVA-4.md) et [NVC-5](NVC-5.md) écrits, choix dans D-034. Aucun code.
- **Prochain geste.** `outils/temoin_nova4.py` et `corpus/nova-4/`, un dossier par cas.

### 2026-12-23 01:51 UTC | S02 | NOVA-13, modules dans les moteurs, les outils et le noyau

- Témoins `temoin_nova4.py` et `temoin_nvc5.py` écrits avant le code Rust, avec `corpus/nova-4/` (73 cas) et `corpus/nvc-5/` (38 fichiers).
- `nova-vm` : version 5, une erreur nomme son module. `nova` : `nova/src/project.rs` suit les imports sans lire le disque, `nova/src/disk.rs` lit les fichiers. Option `--root` pour `run`, `compile` et `call`. L'erreur JSON de `nova call` gagne la clé `file`.
- Tests Rust de l'hôte : 144 réussis, 0 échec. `cargo fmt --check` et clippy (hôte, `kernel`, `runner`) : rien à signaler.
- QEMU, PC-B : `demarrer.py --demarrer` 28 images, `integration.py --moteur` 17 programmes, `ouvrir.py --essai` images de 10 et 14 programmes, 0 écart partout. Une division par zéro dans un module s'affiche `calculs/vagues.nova:3:25` dans le noyau.
- Exemple `examples/planning.nova` : mêmes affichages que `examples/vagues.nova`, 275 étapes chacun. Exécuteur : 30 720 octets, noyau inchangé.
- Les comparaisons au moteur quittent `temoin_nova3.py` et `temoin_nvc4.py` pour les deux nouveaux témoins.
- Avec le binaire final : `temoin_nova4.py --comparer` 2 000 programmes, `temoin_nvc5.py --comparer` 500, `eve/banc.py --moteur`, 0 écart. `deploiement.py --moteur` a d'abord signalé deux écarts, dus à son attente : avec 274 étapes, la dernière valeur ne s'affiche pas encore. Attente corrigée, moteur inchangé.
- **Reste** : lire l'exécution GitHub, puis `VALIDE`, puis le bilan NOVA-06.

### 2026-12-23 08:00 UTC | S02 | NOVA-13 et NOVA-06 validés, NOVA-15 commencé

- [Exécution n°30](https://github.com/spp4tme/ORIGIN/actions/runs/51222550021) du commit `8cb464b` : RÉUSSIE. Windows et Linux, 144 tests Rust, 28 images, 17 programmes INT-01, 0 écart. NOVA-13 passe à `VALIDE`.
- Bilan NOVA-06 dans [TACHES](TACHES.md) : fonctions, textes, tableaux, modules et mémoire, chacun avec son contrat et sa preuve. Ce que NOVA ne sait pas faire et le prochain jalon y sont écrits.
- `outils/validation.py` s'arrêtait sur une erreur quand le réseau coupait une réponse de GitHub. Il relit la page, trois fois au plus, puis annonce un résultat inconnu. Vérifié avec une réponse coupée, simulée.
- NOVA-15 : contrat d'abord, dans `docs/VERIFIER.md`.

### 2026-12-23 08:06 UTC | S02 | NOVA-15 développé et testé sur PC-B

- `nova check` vérifie un programme et ses modules sans rien exécuter ni écrire. `--json` donne la réponse à un éditeur, avec le début et la fin du texte en faute. Contrat dans [VERIFIER](VERIFIER.md), choix dans D-035.
- `py -3 outils/diagnostics.py --moteur target/release/nova.exe` : 622 programmes du corpus, dont 387 refusés, mêmes codes et mêmes positions que les tables. 8 situations d'éditeur depuis un dossier avec espace et accent : boucle sans fin acceptée sans tourner, variable inconnue, erreur de type, fichier absent, module en faute, copie temporaire avec `--root`. 0 écart.
- La fonction JavaScript du contrat, lancée par Node, retrouve le texte des 393 erreurs, accents et émojis compris.
- Écart corrigé en route : l'exemple du contrat citait un conseil abrégé. L'outil compare maintenant cet exemple à la vraie réponse.
- `nova call --json` gagne `end_line` et `end_column` dans son erreur. Sa version reste `1`, une clé s'ajoute.
- `cargo test` : 146 réussis, 0 échec. Clippy et `cargo fmt --check` : rien. Les autres outils Python et `outils/deploiement.py --moteur` : 0 écart. Le noyau n'est pas modifié, QEMU n'a pas été relancé.

### 2026-12-23 08:15 UTC | S02 | NOVA-15 validé, NOVA-16 développé et testé sur PC-B

- [Exécution n°31](https://github.com/spp4tme/ORIGIN/actions/runs/51282784697) du commit `e096b46` : RÉUSSIE sur Windows et Linux, V-11 comprise. NOVA-15 passe à `VALIDE`.
- `nova test` compare les réponses d'une bibliothèque à celles d'une suite, écrites comme des appels NOVA. Contrat dans [TESTER](TESTER.md), choix dans D-036, lecture dans `nova/src/suite.rs`.
- Deux suites livrées : `examples/calculs/deploiement.test`, 23 cas en 643 étapes, et `examples/calculs/durees.test`, 11 cas en 587 étapes. Code 0.
- Dans une copie, `duree(30, 4, 12) == 97` donne `ÉCHEC … réponse obtenue : 96`, la ligne 10 de la suite et le code 6. 16 suites mal écrites et 7 sources mal désignés : code 2, aucun cas joué.
- `py -3 outils/deploiement.py --moteur target/release/nova.exe` : 23 attentes recalculées sans la formule de la bibliothèque, 0 écart.
- 1 500 suites abîmées au hasard, une seule fois, hors du dépôt : codes 0, 2 ou 6, jamais d'arrêt brutal.
- `cargo test` : 154 réussis, 0 échec. Clippy et `cargo fmt --check` : rien. Le langage, le bytecode et le noyau ne changent pas, QEMU n'a pas été relancé.

### 2026-12-23 08:20 UTC | S02 | APP-01 développée et testée sur PC-B

- Première application écrite avec NOVA : `examples/maintenance/simuler.py` lit un CSV de sites fictifs, demande chaque calcul à `nova call --json` et présente les réponses. Les règles sont dans `examples/calculs/maintenance.nova`, qui importe `deploiement.nova`. Contrat dans [MAINTENANCE](MAINTENANCE.md).
- `py -3 examples/maintenance/simuler.py` : pour 30 postes, 4 à la fois, 12 minutes par vague et 90 minutes de créneau, 8 vagues, 96 minutes, dépassement de 6 minutes, 5 à la fois conseillés avec 72 minutes et 18 de marge. Un site dont une seule vague dépasse le créneau est `impossible`. Code 1.
- `py -3 outils/maintenance.py --moteur target/release/nova.exe`, depuis un dossier avec espaces et accents : tableau du contrat au caractère près, export relu, export existant et tableau lu jamais effacés, 15 tableaux mal écrits refusés avec leur ligne, 60 sites au hasard égaux à un calcul qui compte les vagues une par une. 0 écart.
- `nova test examples/calculs/maintenance.test` : 15 cas réussis en 1070 étapes.
- Un tableau vide annonçait « 0 sites ». Il annonce maintenant l'en-tête attendu.

### 2026-12-23 08:26 UTC | S02 | NOVA-16 et APP-01 validés, NOVA-17 développé et testé sur PC-B

- [Exécution n°32](https://github.com/spp4tme/ORIGIN/actions/runs/51284518391) du commit `d18757e` : RÉUSSIE. NOVA-16 passe à `VALIDE`. L'exécution n°33 du commit `3dd2f6b` est RÉUSSIE aussi, V-13 comprise. APP-01 passe à `VALIDE`.
- `nova fmt` présente un source sur la sortie standard, sans modifier le fichier. `--check` dit s'il est déjà bien présenté. Contrat dans [PRESENTER](PRESENTER.md), choix dans D-037, code dans `nova/src/layout.rs`.
- L'analyse ne gardait pas les commentaires. Le lecteur de jetons les donne maintenant à part. Le résultat est relu avant d'être affiché.
- `py -3 outils/presentation.py --moteur target/release/nova.exe` : 696 fichiers du corpus, dont 203 refusés au même endroit que le témoin, et 300 programmes bousculés. Mêmes éléments, mêmes commentaires, mêmes affichages, mêmes étapes, second passage sans effet. 0 écart.
- Les 17 exemples du projet sont déjà conformes, sans aucune retouche. Remis sur une seule ligne, ils retrouvent leur forme.
- Deux écarts du premier essai venaient de l'épreuve : elle confondait une boucle placée en 1:1 avec un budget épuisé hors d'une boucle. L'épreuve est corrigée, le moteur n'a pas changé.
- `cargo test` : 160 réussis, 0 échec. Clippy et `cargo fmt --check` : rien. QEMU n'a pas été relancé, le noyau ne change pas.

### 2026-12-23 08:33 UTC | S02 | NOVA-17 validé, NOVA-18 développé et testé sur PC-B

- [Exécution n°34](https://github.com/spp4tme/ORIGIN/actions/runs/51286394648) du commit `2a5a8a2` : RÉUSSIE sur Windows et Linux, V-14 comprise. NOVA-17 passe à `VALIDE`.
- `nova compare` donne le même programme à l'interpréteur et à la machine virtuelle, puis montre leur première différence. Contrat dans [COMPARER](COMPARER.md), choix dans D-038, code dans `nova/src/compare.rs`.
- `nova compare examples/tours.nova` : `42`, fin normale après 6 étapes, aucune différence. Avec `--budget 38`, `compte-a-rebours.nova` affiche `3`, `2`, `1`, puis s'arrête en B301 dans les deux moteurs. Code 0.
- Avec le bytecode de `tours.nova`, `premiers.nova` montre une vraie différence : `2` d'un côté, `42` de l'autre. Code 6.
- Tout le corpus, avec cinq budgets de 0 à 2 000 : mêmes affichages, même fin, mêmes étapes, y compris au moment d'une erreur. Six sortes de différences fabriquées sont montrées.
- Un programme qui affiche un texte de 250 caractères sans fin, 10 000 000 d'étapes : comparé en moins d'une seconde.
- `cargo test` : 165 réussis, 0 échec. Clippy et `cargo fmt --check` : rien. Le noyau n'est pas modifié.
- Une ligne de commande de ma part est restée bloquée deux minutes sur une saisie. Elle a été arrêtée, aucun fichier n'en dépendait.

### 2026-12-23 08:37 UTC | S02 | DEMO-02 développé et testé sur PC-B

- `py -3 outils/dossier.py` construit `target/demonstration` : `nova.exe`, onze fichiers d'exemple, un guide de cinq minutes et la liste des empreintes. 14 fichiers, 856 Kio. Rien n'est publié ni versionné. Guide dans `examples/demonstration/GUIDE.txt`, explications dans [DEMOS](DEMOS.md).
- Constat : `target/release/nova.exe` demande `VCRUNTIME140.dll`, qui n'est pas dans un Windows neuf. Le dossier contient une construction qui porte cette bibliothèque en elle. L'outil relit les noms de `.dll` du binaire et refuse ce qui ne vient pas de Windows.
- Deux constructions dans deux dossiers différents donnent le même `nova.exe`, empreinte `164ea80f`. Aucun chemin de ce PC n'y figure, l'outil le vérifie dans chaque fichier.
- `py -3 outils/dossier.py --essai` copie le dossier ailleurs, avec espaces et accents, sans Rust ni projet dans le chemin des commandes. Les 7 commandes du guide donnent la réponse annoncée. Les 3 changements proposés aussi : `63`, un cas en échec avec le code 6, puis 18 minutes de marge. Deux commandes lancées depuis un autre dossier réussissent. Un dossier modifié n'est pas remplacé. 0 écart.
- Le tableau `sites-fictifs.csv` commence maintenant par une marque d'ordre, pour qu'Excel montre bien ses accents. `outils/maintenance.py` : 0 écart.
- NON TESTÉ : le dossier sur un second PC Windows, sans Visual C++.

### 2026-12-23 08:42 UTC | S02 | NOVA-18 et DEMO-02 validés, liste du 23 décembre terminée

- [Exécution n°35](https://github.com/spp4tme/ORIGIN/actions/runs/51287683146) du commit `eff3c3d` : RÉUSSIE sous Windows et Linux, image, démarrages dans QEMU et comparaison compris. NOVA-18 passe à `VALIDE`.
- [Exécution n°36](https://github.com/spp4tme/ORIGIN/actions/runs/51288446602) du commit `98e41dd` : RÉUSSIE. L'étape V-16, qui construit le dossier de démonstration et joue son guide, a réussi. DEMO-02 passe à `VALIDE`.
- Constat : le texte de V-16 manquait dans `outils/validation.py --detail`. GitHub garde dix annotations par étape, le travail Windows en publiait douze. Dans la n°35, celui des versions manquait déjà. Aucun échec n'était caché, chaque étape a son propre résultat. Dans `validation.yml`, les textes courts partagent maintenant une annotation, et un dépassement fait échouer l'étape. Essai sur PC-B : douze textes en trois annotations, 0 perdu.
- `py -3 outils/ouvrir.py --essai` sur PC-B : image ordinaire de 10 programmes et démonstration de 14 programmes démarrées dans QEMU, session tapée sur un clavier simulé, 0 écart.
- `nova compare` sur ses cas limites : fichier de fonctions seules, division par zéro, source fautif (code 1), fichier absent (3), fichier qui n'est pas un bytecode (5), budget nul. Réponses conformes au contrat.
- Décisions D-002, D-019, D-022, D-029 et D-032 : leur condition de relecture était atteinte, la suite donnée y est notée.
- [ARCHITECTURE](ARCHITECTURE.md) décrit ce qu'un éditeur peut appeler. Liens internes des 41 pages : 0 faux.
- NON TESTÉ : V-09 au vrai clavier, et le dossier de démonstration sur un second PC.

### 2026-12-23 08:47 UTC | S02 | Lecture de GitHub moins gourmande

- Constat : après quatre exécutions attendues en moins d'une heure, `outils/validation.py --attendre` répond « 403, limite de lecture atteinte ». La limite est de 60 lectures par heure sans compte.
- `outils/validation.py` interroge maintenant GitHub une fois par minute au lieu de deux, et donne l'heure à laquelle la lecture redevient possible. Essayé sur le refus réel : `limite de lecture atteinte jusqu'à 10:01`, code 2. Quatre refus simulés, avec et sans limite : messages justes.
- L'exécution du commit `81a0e55` n'a pas été lue. Celle de ce commit la remplace, elle rejoue les mêmes étapes.
- Prochain geste : `py -3 outils/validation.py --detail` après 10:02, heure de Paris.

### 2026-12-23 08:48 UTC | S02 | Guide du dossier de démonstration complété

- `examples/demonstration/GUIDE.txt` dit quoi faire quand Python est installé sans la commande `py` : `python examples/maintenance/simuler.py` donne la même réponse, essayé sur PC-B.
- `py -3 outils/dossier.py --essai` : 14 fichiers, 7 commandes du guide, 3 changements, 0 écart.
- Prochain geste : lire l'exécution de ce commit, elle remplace celles de `81a0e55` et `dc689b2`.

### 2026-12-23 09:02 UTC | S02 | Exécution n°39 réussie, mission terminée

- [Exécution n°39](https://github.com/spp4tme/ORIGIN/actions/runs/51290478197) du commit `59ffb94` : RÉUSSIE sous Windows et Linux. Elle couvre aussi `81a0e55` et `dc689b2`, dont les exécutions n'ont pas été lues.
- Les douze résultats du travail Windows sont tous lisibles avec `--detail`, V-16 compris : 7 commandes du guide, 3 changements, 0 écart. Le titre d'une annotation partagée ne montre que son premier nom, chaque texte garde le sien.
- `target/demonstration` est reconstruit sur PC-B depuis `59ffb94`.
- La liste du 23 décembre est terminée, aucune tâche n'est ouverte. Prochain geste : fiche V-09 au vrai clavier, par Anthony, puis choix d'une cible dans [REPRISE](REPRISE.md).

### 2026-12-23 18:20 UTC | S02 | INT-03, un fragment d'EVE jusqu'au noyau, développé et testé sur PC-B

- Pour cette étape, Anthony permet deux sessions à la fois, chacune dans sa copie du projet. D-005 reste la règle à l'intérieur d'une copie. Cette session garde `main`, NOVA, le noyau et le suivi. L'autre prépare la génération, EVE-02.
- Départ : `dd4cb06`, égal à `origin/main`, index vide. `py -3 outils/validation.py` : la dernière exécution, n°39, porte sur `59ffb94`. `dd4cb06` ne change que quatre documents et n'en a pas.
- `outils/epreuve_eve.py` mène un fragment de son fichier d'échange au noyau. Contrat dans [EPREUVE-EVE](EPREUVE-EVE.md), choix dans D-039. Aucun changement de Rust, ni dans `eve/`. Dans `outils/integration.py`, le noyau témoin accepte maintenant un dossier.
- `py -3 outils/epreuve_eve.py` : 129 situations, 0 écart, en 10 secondes. 55 exports et 11 fragments sont refusés sans lancer un seul processus. Les treize candidats de la somme reçoivent le verdict prévu. Moteurs fautifs, noyaux fautifs, image pleine et pannes de QEMU sont reconnus.
- Les candidats `exact` et `exact-formule` sont justes sur les 101 entrées de 0 à 100, en 66 660 et 808 étapes sans préparation.
- `cargo build --locked --release -p nova`, puis `py -3 outils/epreuve_eve.py --moteur target/release/nova.exe` : `0`, `1`, `10` et `5050` sur le PC et dans ORIGIN OS, 10 étapes chacun dont 2 de préparation. Quatre images neuves, QEMU 11.2.0, 0 écart, code 0.
- Avec le vrai moteur, chaque essai qui doit échouer échoue. Attendu changé en `5051` et fragment `print(10);` : code 1, aucun démarrage. Budget `true` : code 2. `import` : code 1, `nova` n'est pas lancé. Export absent, QEMU absent, une seconde par machine : code 3.
- La boucle et la formule, comparées dans le noyau sur les mêmes quatre entrées : 1 405 et 32 étapes, 8 démarrages, 0 écart. Pour `n` = 100 : 1 310 et 8. Les deux sont écrites à la main.
- 307 511 fragments tirés au sort en 40 secondes, moteur de papier : chacun reçoit un verdict, l'outil ne tombe jamais.
- Défaut trouvé en relisant l'outil : une sortie sans fin de ligne aurait été acceptée. La sortie est maintenant comparée au caractère près, un essai le garde.
- Correction : D-034 et le bilan de NOVA-06 annonçaient 4 Kio de bytecode au plus dans ORIGIN OS. C'est faux. Dans le vrai noyau, un bytecode de 5 764 octets finit en 495 étapes, un autre de 585 233 octets en 55 002 étapes, résultats justes. Les deux textes sont corrigés.
- `py -3 outils/integration.py` : 35 essais, 0 écart. Avec `--moteur target/release/nova.exe` : 17 programmes, 0 écart. `cargo test` n'a pas été relancé, le Rust ne change pas.
- NON TESTÉ : un fragment réellement généré. V-09 au vrai clavier et le dossier sur un second PC le restent aussi.
- Prochain geste : lire l'exécution de GitHub sur ce commit, V-17 comprise.

### 2026-12-23 18:27 UTC | S02 | INT-03 validé

- [Exécution n°40](https://github.com/spp4tme/ORIGIN/actions/runs/51405456014) du commit `fe9999c` : RÉUSSIE sous Windows et Linux. Dans le travail Linux, V-17 démarre le témoin de la somme et le plus long fragment admis : sept images neuves, 0 écart. INT-03 passe à `VALIDE`.
- À 18:26 UTC, une lecture des quatre noms d'exports convenus. L'autre copie a déposé `temoin.json`, empreinte `21567540`, mais ni `reference.json`, ni `variante.json`, ni `candidat.json`. Rejoué sur PC-B avec `--export` : `0`, `1`, `10` et `5050` sur le PC et dans quatre images neuves, 0 écart, code 0. Son fragment a la même empreinte que le témoin inclus dans l'outil. Les deux moitiés du passage se rejoignent, avec un fragment écrit à la main.
- INT-02, EVE-02 et EVO-01 restent en `ATTENTE` : aucune génération n'est prouvée.
- Prochain geste : rejouer les exports d'EVE quand ils existent, avec la commande donnée sous INT-03 dans [TACHES](TACHES.md).

### 2026-12-28 | S03 | Édition moderne : base isolée, langage et interpréteur, sur PC-A

- Mission d'Anthony : développer l'édition moderne de NOVA, sur une branche dédiée, avec des envois réguliers. `main` reste intacte.
- Départ : `b31db46`, égal à `origin/main` après `git fetch`. Branche locale `genesis/nova-language-v2`, créée depuis ce commit. Fichiers non suivis d'Anthony laissés en place.
- Base rejouée : `cargo check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` et `cargo test --no-run` réussissent. `./target/release/nova.exe` : `Permission denied`, code 126, règle ASR. Pas de second essai. Les dix témoins Python : 0 écart.
- Essai rouge : `py -3 outils/temoin_nova4.py --executer` sur `points` écrit pour l'édition moderne : `1:5: erreur[N302]`, code 1.
- Écrit : `nova/src/next` (lecture, contrôle des types, interpréteur, opérations), `nova/src/command.rs` (commandes séparées de l'accès au PC), paquet `guest`, `outils/invite.py`, `outils/next.py`, `outils/historique.py`, `corpus/next`. Choix dans D-040 et D-041.
- `py -3 outils/next.py` : 113 cas, 0 écart, dans la machine virtuelle. `points` donne 42, 63 et 72. Les huit exemples de la mission donnent le résultat attendu sans être changés.
- `py -3 outils/historique.py` : 622 programmes historiques interprétés, traduits et exécutés, 0 écart avec le témoin Python.
- Défauts trouvés par le corpus et corrigés : une règle dont le receveur a un type composé n'était pas reconnue, `2.7 : int` arrivait jusqu'à l'interpréteur, une faute dans une action en entraînait une seconde, `[[], [1]]` n'avait pas de type.
- NON TESTÉ : l'exécutable sous Windows et Linux, les tests Rust de cette branche. Aucun ne peut partir d'ici, et la CI de `main` ne concerne pas cette branche.
- Prochain geste : présentation (`nova fmt`) et passage par la machine virtuelle pour l'édition moderne, puis une validation GitHub propre à la branche.

### 2026-12-28 | S03 | Édition moderne : présentation, machine virtuelle, modules

- Premier envoi : `b10c856`, branche distante `genesis/nova-language-v2` confirmée par `git ls-remote`.
- `nova fmt`, `compile`, `compare`, `call` et `test` acceptent les deux éditions. La présentation part des jetons (`next/layout.rs`). Le bytecode passe par l'arbre historique (`next/portable.rs`) : mêmes contrôles, même format NVC. Ce que la machine n'a pas est refusé, N420, à son endroit.
- `py -3 outils/next.py` : 132 cas, 0 écart. 73 sources présentés, stables et de même réponse. 29 programmes sur 70 passent aussi par la machine virtuelle, même sortie, même code et même position d'erreur que l'interpréteur. `py -3 outils/historique.py` : 622 programmes, 0 écart.
- Défauts trouvés et corrigés : un texte avec un signe de commande donnait un bytecode refusé, une case absente était située après le crochet dans la machine, une faute à l'intérieur de `library.nova` n'avait pas d'endroit montrable.
- `.github/workflows/genesis.yml` : validation propre à la branche, sous Windows et Linux, sans toucher à `validation.yml`. Lecture avec `py -3 outils/validation.py --serie genesis`.
- Prochain geste : lire cette première exécution, puis l'exécutable natif (GEN2-03).

### 2026-12-28 | S03 | GEN2-01 et GEN2-02 validés, premier exécutable natif

- [Exécution n°1](https://github.com/spp4tme/ORIGIN/actions/runs/52291688185) de `genesis.yml`, commit `70c934e` : RÉUSSIE sous Windows et Linux. Tests Rust : 0 échec. Corpus moderne avec les vrais exécutables : 132 cas, 73 sources présentés, 29 programmes de la machine virtuelle, 0 écart. GEN2-01 et GEN2-02 passent à `VALIDE`.
- Correction : la première entrée du 28 décembre annonçait dix témoins Python rejoués. Neuf l'avaient été. Le dixième, `outils/temoin_nvc.py`, vient de l'être : 36 programmes valides, 38 fichiers invalides, 0 écart.
- `nova build source.nova sortie` : le programme contrôlé est traduit en Rust (`nova/src/next/native`), puis compilé par `rustc`. `--rust dossier` écrit seulement ce Rust. Le programme produit n'a aucun code `unsafe`, et garde les contrôles de NOVA même sans ceux de `rustc`. Choix dans D-042.
- `corpus/next/memoire.txt` : 18 cas sur les copies, les alias, l'ordre des calculs, les échecs et les sorties de boucle, écrits avant le passage au natif. Le corpus a maintenant 151 cas.
- `py -3 outils/natif.py` : 88 programmes traduits, compilés pour le banc invité et exécutés, 0 écart avec les réponses écrites à la main, mêmes messages d'erreur que l'interpréteur. Trois défauts introduits exprès (addition sans contrôle, endroit décalé, intervalle sans sa fin) sont vus.
- Défaut trouvé : `line becomes line + line` donnait un Rust refusé par `rustc`. Corrigé, le cas est gardé.
- `py -3 outils/next.py` : 151 cas, 0 écart. `py -3 outils/historique.py` : 622 programmes, 0 écart. Clippy et `cargo fmt --check` : rien.
- NON TESTÉ : de vrais exécutables produits par `nova build`. L'étape « Programmes natifs » de `genesis.yml` les construit, les déplace seuls dans un dossier vide et les exécute sans autre variable d'environnement.
- Prochain geste : lire cette exécution, puis écrire en NOVA les charges de la mission et leurs références Rust.

### 2026-12-28 | S03 | Vrais exécutables natifs, trois charges face à Rust, première optimisation

- [Exécution n°2](https://github.com/spp4tme/ORIGIN/actions/runs/52295869004), commit `a64d56e` : ÉCHEC de l'étape « Programmes natifs ». Les 88 exécutables produits sous Windows et sous Linux donnent la bonne réponse. Deux essais de construction de l'outil employaient un source faux (`show 42`). Corrigés.
- `examples/next/creneaux.nova`, `journaux.nova` et `rebonds.nova` : trois charges de la mission, écrites en NOVA. Leurs références Rust sont dans `outils/mesures`. `outils/mesurer.py` compare les réponses, puis les temps par paires alternées, trois graines, dix paires chacune, médiane des rapports et intervalle à 95 %. `--banc` compte les instructions et les allocations dans la machine virtuelle.
- Les trois programmes passent les scénarios du contrôleur de la mission, interprétés et natifs : 63 chacun, 0 écart. Ce contrôleur n'est pas dans le dépôt.
- [Exécution n°3](https://github.com/spp4tme/ORIGIN/actions/runs/52297264986), commit `d9414df` : RÉUSSIE. 151 cas, 88 programmes natifs, 0 écart sous les deux systèmes. Retards constatés avant optimisation, plus grande taille, Windows puis Linux : créneaux 2,57 et 1,96 fois le temps de Rust, journaux 3,02 et 2,65, rebonds 1,15 et 0,88.
- Causes trouvées en comptant les instructions : une copie de chaque ligne et de chaque morceau de texte, une valeur prêtée puis recopiée par la règle qui la garde, l'UTF-8 contrôlé ligne par ligne. Remèdes : textes partagés (`texts.rs`), valeurs données en propre à leur dernier emploi, contrôle par blocs de 64 Kio. Allocations pour 20 000 lignes : créneaux de 97 440 à 20 009, journaux de 40 005 à 3.
- [Exécution n°4](https://github.com/spp4tme/ORIGIN/actions/runs/52300006250), commit `d8b8f5a` : RÉUSSIE. Mêmes contrôles, 0 écart. Après optimisation : créneaux 1,27 et 1,18, journaux 1,48 et 1,80, rebonds 1,06 et 0,83. Le détail est dans la page de cette exécution. NOVA reste derrière Rust sur les textes, à parité ou devant sur les rebonds selon le système.

### 2026-12-28 | S03 | Fichiers, dossiers et connexions locales

- `bring nova.files`, `nova.net`, `nova.bytes` et `nova.frames` : modules écrits en NOVA et livrés avec le langage. Dessous, 19 opérations du système (`services.rs`), réalisées sur le PC par `host.rs`, le même code pour l'interpréteur et pour un exécutable natif. La machine virtuelle et ORIGIN OS les refusent (N420).
- Une écriture passe par un fichier voisin, un échec laisse donc l'ancien contenu. Un déplacement ne remplace jamais un fichier. Le réseau n'écoute et n'appelle que `127.0.0.1`.
- Dans le banc, les fichiers et les connexions sont en mémoire (`guest/src/memory.rs`), et un scénario donne les événements du réseau un par un.
- `py -3 outils/next.py` : 169 cas, 0 écart. `py -3 outils/natif.py` : 103 programmes, 0 écart. Le serveur `examples/next/echo.nova` passe dans le banc un scénario de cinq connexions : trame coupée à chaque octet, trames réunies, longueur interdite, message coupé, en-tête coupé, message de 4 096 octets.
- Deux défauts trouvés et corrigés : une variable et une règle de même nom et de même rang se confondaient dans le Rust produit, une faute dans un module du langage montrait une ligne que le programme n'a pas.
- NON TESTÉ : `host.rs` lui-même, que ce PC ne peut pas exécuter. Ses tests et les cas du corpus avec de vrais fichiers et de vraies connexions attendent GitHub.

### 2026-12-28 | S03 | GEN2-03 et GEN2-04 validés, trois applications

- [Exécution n°5](https://github.com/spp4tme/ORIGIN/actions/runs/52305613159), commit `c7aec72` : RÉUSSIE sous Windows et Linux. Tests Rust de `host.rs`, 169 cas avec de vrais fichiers et de vraies connexions, 103 programmes natifs, 0 écart. Un exécutable construit une fois, seul dans un dossier neuf, répond à deux entrées et refuse la troisième. GEN2-03 et GEN2-04 passent à `VALIDE`.
- `examples/next/analyse.nova` (journaux, filtre, JSON), `maintenance.nova` (le simulateur existant, de la lecture du CSV à l'export) et `classer.nova` (rangement d'un dossier, aperçu par défaut). Modules `nova.csv`, `nova.json`, `nova.options` et `nova.tables`, écrits en NOVA.
- `py -3 outils/applications.py` : 115 essais créés après la compilation, comparés à un témoin Python. Pour la maintenance, ce témoin est le programme d'origine. Interpréteur et natif : 0 écart, graines 1 et 7. Lire dix fois plus de lignes demande la même mémoire, 65 704 octets.
- Ajouts au langage que ces programmes demandaient : `case broken reason or unreadable reason`, listes, formes et cas constants, `else` au début de la ligne suivante, `failAs`, `isPrintable`, `files.create`, `files.isSame`. Une lecture qui échoue donne `unreadable`, distinct d'une ligne illisible.
- Défauts trouvés par les attentes écrites à la main et corrigés : ligne d'un guillemet CSV jamais fermé, colonne de trois fautes JSON, message obscur pour `whole -3`.
- `py -3 outils/next.py` : 186 cas, 0 écart. `py -3 outils/natif.py` : 116 programmes, 0 écart. `py -3 outils/historique.py` : 622 programmes, 0 écart.
- NON TESTÉ : ces applications avec de vrais fichiers. L'étape « Applications » de `genesis.yml` le fait, avec une graine différente à chaque exécution.

### 2026-12-28 | S03 | GEN2-05 validé, service de scores

- [Exécution n°6](https://github.com/spp4tme/ORIGIN/actions/runs/52311967999), commit `b5d0f09` : RÉUSSIE sous Windows et Linux. Applications avec de vrais fichiers, graine 6 : 115 essais, 0 écart, interprétées et natives. Analyse native de 50 000 puis 500 000 lignes : 2,42 et 2,51 Mo au plus haut sous Linux, 4,23 et 4,23 Mo sous Windows. GEN2-05 passe à `VALIDE`.
- `examples/next/scores` : `serveur.nova` et `client.nova`, deux programmes qui partagent `protocole.nova`. `classement.nova` contient la règle, sans réseau ni fichier. Une demande est un objet JSON dans un message précédé de sa longueur. Limites : 64 clients, 4 096 octets par message, 1 Mio en attente par client, une connexion muette est fermée.
- `py -3 outils/service.py` : 86 essais au banc, échanges au hasard comparés à un témoin Python, un message coupé à chaque octet, client muet, client qui ne lit plus, fichier illisible, options, et toutes les réponses que le client peut recevoir. 0 écart, interprété et natif, graines 1 et 2.
- Le pilote à vraies connexions de cet outil a été éprouvé face à un serveur et un client écrits en Python, hors du dépôt : 0 écart.
- NON TESTÉ : le service NOVA avec de vraies connexions, l'étape « Service local » de `genesis.yml` le fait.

### 2026-12-28 | S03 | GEN2-07 validé, un jeu dans une page servie par NOVA

- [Exécution n°7](https://github.com/spp4tme/ORIGIN/actions/runs/52313916029), commit `e0db70e` : RÉUSSIE sous Windows et Linux. Service de scores par de vraies connexions, 59 contrôles pour chaque moteur, 0 écart. Échange natif, un client : médiane 43 µs sous Linux et 67 µs sous Windows, p99 66 et 109 µs, sur 2 700 échanges. Huit clients et huit demandes d'avance : 26 680 et 36 209 réponses par seconde, aucune perdue. À côté d'un client lent et d'un client muet, le plus long des 300 échanges natifs dure 11 et 12 ms. GEN2-07 passe à `VALIDE`.
- `examples/next/balises` : `regles.nova` (règles, pas de 1/120 s, hasard en NOVA), `partie.nova` (partie enregistrée, points de contrôle), `vue.nova`, `jeu.nova` (au clavier), `rejouer.nova` et `cadence.nova` (sans fenêtre). La fenêtre est une page que le programme sert lui-même sur `127.0.0.1` (D-043).
- Modules `nova.digest`, `nova.base64`, `nova.http`, `nova.websocket` et `nova.window`, écrits en NOVA. Un module se cherche d'abord à côté du fichier qui l'apporte, et `bring "page.html" as page` joint un fichier voisin au programme (D-044).
- `py -3 outils/jeu.py` : un témoin Python refait les règles de son côté. 21 parties au plus de 14 400 pas, refaites au bit près, ou refusées à la bonne place si elles sont changées ou tronquées. Session simulée au clavier, chaque image comparée à un état de la partie. Même partie à 30 et 144 images par seconde. Interprété et natif, graines 1 à 5 et 9 : 0 écart.
- `py -3 outils/direct.py` relie la machine du banc à ce PC (D-045) : le jeu s'y joue vraiment, dans un navigateur, alors que PC-A refuse `nova.exe`. `py -3 outils/jeu.py --vue` le fait avec Edge sans fenêtre, au clavier, et lit les pixels : 60 images par seconde en natif, de la touche à l'image 15,7 ms en médiane et 21,2 ms au pire sur 20 essais, 0 écart. Ces durées sont celles d'une machine émulée.
- Le dessin a montré un coût : ajouter à un texte rangé dans une forme le recopiait. Il grandit maintenant sur place, et chaque morceau y est écrit directement. Par image : de 422 à 22 allocations, de 105 à 5,3 Ko demandés, de 358 600 à 87 600 instructions, même empreinte. La simulation n'alloue rien. Au banc, les réels sont calculés par logiciel : ses instructions ne disent rien d'un calcul sur des réels.
- `fixed` écrit ses chiffres par un calcul entier exact : 60 000 valeurs comparées à Python, 0 écart, interprété et natif.
- Un nom d'opération inconnu reçoit un meilleur conseil : `sort` mène à `sorted`, `filter` à `keep`. `items : get rank` lit une case qui manque peut-être. `nova fmt` écrit `between -1` et laisse à sa place un appel sans valeur. Les 35 sources modernes du dépôt sont contrôlés par `outils/next.py`.
- `py -3 outils/next.py` : 211 cas, 0 écart. `py -3 outils/natif.py` : 134 programmes, 0 écart. `outils/applications.py`, `outils/service.py` et `outils/historique.py` : 0 écart.
- NON TESTÉ : le jeu par de vrais exécutables, et dans le navigateur de Windows et de Linux. Les étapes « Jeu » de `genesis.yml` le font.

### 2026-12-28 | S03 | Réemploi des parties, régression de vitesse vue par GitHub

- [Exécution n°8](https://github.com/spp4tme/ORIGIN/actions/runs/52323851260), commit `03b4fd0`, lue avant sa fin : sous Linux, corpus, natifs, applications, service et « Jeu » réussis, « Jeu dans un navigateur » en cours. Sous Windows, réussie jusqu'aux applications, la suite en cours. L'envoi suivant l'interrompt : lire l'exécution n°9.
- **Régression à corriger.** Plus grande taille, rapport au temps de Rust, exécution n°4 puis n°8. Windows : journaux 1,48 puis 1,89, rebonds 1,06 puis 1,42, créneaux 1,27 puis 1,25. Linux : journaux 1,80 puis 1,73, créneaux 1,18 puis 1,02, rebonds face à Rust sans contrôle 1,01 puis 1,17. Cause non établie. Le banc compte 1,80 fois les instructions de Rust pour journaux, 1,70 avant le changement de `row`.
- `examples/next/bilan.nova` : relit des parties, les refait, en tire des statistiques et peut déposer le meilleur score au service. Aucun changement du compilateur pour lui. L'échange avec le service, commun avec `client.nova`, est dans `scores/appel.nova`. Au banc, deux parties donnent les scores du témoin, 180 et 240, et un fichier absent donne le code 1.
- Conseils : `x : fixed 1 when a else b` dit où fermer l'étape, un cas écrit avec son module dit de l'écrire sans lui.
- `py -3 outils/next.py` : 211 cas, 37 sources présentés, 0 écart. `py -3 outils/service.py --graine 12` : 86 essais, 0 écart, interprété et natif.
- NON TESTÉ : `bilan.nova --service`, `bilan.nova` natif, et les deux nouveaux conseils, qui n'ont pas de cas dans le corpus. `outils/natif.py` n'a pas été rejoué depuis ces conseils.
- Prochain geste : lire l'exécution n°9 et valider GEN2-08, puis trouver la cause de la régression.

### 2026-12-29 | S03 | GEN2-08 validé, règles placées à l'endroit de l'appel, pause perdue corrigée

- [Exécution n°9](https://github.com/spp4tme/ORIGIN/actions/runs/52324725155), commit `1f8d6a9` : RÉUSSIE sous Windows et Linux. Jeu par de vrais exécutables : 21 relectures, même partie à 30 et 144 images, session réelle entre 119,4 et 120,0 pas par seconde, 0 écart. Un pas natif dure 0,1 µs en médiane, 0,2 µs au 99e centile. Une image : 4,3 à 4,5 µs en médiane, 5,5 à 7,0 µs au 99e centile, 92 µs au pire. Dans Chrome, 60 images par seconde et 16 ms de la touche à l'image. GEN2-08 passe à `VALIDE`.
- Vitesse : le Rust et l'assembleur de la boucle de `rebonds` sont les mêmes aux commits `d8b8f5a` et `1f8d6a9`, à l'ordre des blocs près. Le programme n'a donc pas régressé. L'écart vient du placement du code ou du processeur, que l'outil ne notait pas. Il le note maintenant.
- Les règles courtes de la bibliothèque et celles appelées à un seul endroit sont placées dans l'appelant. Instructions au banc, rapport à Rust : créneaux 1,40 puis 1,28, journaux 1,80 puis 1,49, rebonds 1,18 puis 1,17.
- [Exécution n°10](https://github.com/spp4tme/ORIGIN/actions/runs/52480997487), commit `7b95c83` : ÉCHEC de deux étapes, les autres réussies. Mesures, plus grande taille, même processeur (AMD EPYC 9V74) sous les deux systèmes. Windows : créneaux 1,28, journaux 1,58, rebonds 1,05. Linux : créneaux 1,19, journaux 1,72, rebonds 0,73 face à Rust qui contrôle les débordements, 0,85 face à Rust sans contrôle. NOVA garde un retard net sur les textes.
- Premier échec, « Placement du code » : `nova build --rust` ne créait pas le dossier demandé. Le banc le créait, ce qui cachait l'écart. Les deux font maintenant pareil.
- Second échec, « Jeu dans un navigateur », natif : la fenêtre quittée dans le même pas qu'une reprise ne mettait pas la partie en pause. Défaut réel de `jeu.nova`, présent depuis le début. `outils/jeu.py` le reproduit au banc à coup sûr, puis donne 0 écart après correction.
- `py -3 outils/bilan.py` : neuf bilans face à un témoin, dépôt au service, refus, partie tronquée, puis la règle de score passée de 10 à 15 points dans le seul `regles.nova`. Les parties d'avant sont refusées, les nouvelles acceptées. 0 écart, interprété et natif, graines 1 et 2.
- `next.py` : 211 cas. `natif.py` : 134. `applications.py` et `service.py`, graine 21 : 115 et 86 essais. 0 écart.
- NON TESTÉ : la pause corrigée, le bilan et les placements par de vrais exécutables, l'exécution n°11 le fait.

### 2026-12-29 | S03 | Cause de la « régression » établie, étapes réunies en un parcours

- [Exécution n°11](https://github.com/spp4tme/ORIGIN/actions/runs/52484677475), commit `0055d46` : RÉUSSIE sous Windows et Linux, dans les navigateurs aussi. Le bilan de parties dépose ses scores au vrai service, interprété et natif, 0 écart.
- La régression de `rebonds` n'en était pas une : le même code, aligné autrement, va de 0,88 à 1,42 sous Windows. Chiffres et protocole dans [MESURES](MESURES.md).
- Réunion des étapes d'une chaîne (D-046), `nova cost`, `nova build --simple`. Au banc, `parcours`, 200 tours de trois étapes sur 20 000 valeurs : 3 allocations et 226 Ko demandés, contre 2 603 et 52,6 Mo sans réunion. 44,4 millions d'instructions, contre 63,9 sans réunion et 40,5 pour une boucle écrite à la main.
- Douze cas dans `corpus/next/chaines.txt`, dont l'ordre des effets, la première faute et le débordement de `sum`. Deux mutations essayées puis retirées, tout réunir et ne pas finir les étapes d'avant : 2 et 3 cas échouent. Mêmes réponses avec et sans réunion.
- Trois charges de plus, `parcours`, `dictionnaire` et `demarrage`, et `outils/latence.py`, un service d'écho face au même en Rust.
- `next.py` : 223 cas, 5 coûts expliqués, 41 sources présentés. `natif.py` : 146. 0 écart.
- NON TESTÉ : ces trois charges en durée, et la latence. L'exécution n°12 le fait.

### 2026-12-29 | S03 | GEN2-06 validé, un outil d'ORIGIN écrit en NOVA

- [Exécution n°12](https://github.com/spp4tme/ORIGIN/actions/runs/52487846645), commit `554308e` : RÉUSSIE sous Windows et Linux. 223 cas, 146 programmes natifs, 0 écart. Rapport face à Rust dans [MESURES](MESURES.md) : retards sur les textes et la latence, avantage sur `parcours`, résultats partagés ailleurs. GEN2-06 passe à `VALIDE`. Les lignes `creneaux` manquent dans les annotations, coupées à 3 900 octets : `outils/resultats.py` découpe maintenant les mesures.
- `examples/next/sections.nova` lit les fichiers NVC des versions 1 à 5 : enveloppe, somme de contrôle, sections, fonctions, textes. Il ne lit pas les instructions. Le compilateur n'a pas changé pour lui. `crc32` rejoint `nova.digest`.
- `py -3 outils/sections.py` : 1 030 fichiers, ceux des cinq corpus et autant d'abîmés au hasard, dont 560 à refuser. Même code et même octet que les témoins Python, 0 écart, interprété et natif. Une borne changée de 256 à 257 dans une copie est détectée.
- NON TESTÉ : ce lecteur par de vrais exécutables, l'exécution suivante le fait.

### 2026-12-29 | S03 | Contrat de l'édition moderne, nova new

- [NOVA-NEXT](NOVA-NEXT.md) décrit le langage tel qu'il est. `outils/next.py` en rejoue les huit programmes et compare ce qu'ils affichent : deux affirmations fausses du premier jet trouvées ainsi, puis corrigées.
- `nova new dossier` écrit un programme et un module, et refuse un dossier qui existe. `outils/next.py` crée ce projet, le lance avec une bonne et une mauvaise valeur, et vérifie sa présentation.
- `next.py` : 223 cas, 44 sources présentés, 0 écart.

### 2026-12-29 | S03 | Programmes au hasard, conditions, collections remplies

- [Exécution n°14](https://github.com/spp4tme/ORIGIN/actions/runs/52491615185), commit `5334335` : RÉUSSIE. Lecteur de sections par de vrais exécutables, 1 030 fichiers, 0 écart. Contrat rejoué et `nova new` éprouvé sous Windows et Linux.
- `outils/hasard.py` écrit des programmes modernes valides et compare quatre chemins : interpréteur, natif, natif `--simple`, source remis en forme. Graines 2 et 5 : 200 programmes, 10 finissent par une faute, 0 écart. Un premier essai de 30 programmes montrait un écart, dû à une écriture fautive du générateur. Un lot de 120 a été interrompu par sa limite de temps, sans résultat. Il ne couvre ni dictionnaire, ni ensemble, ni file, ni `try`.
- `condition : expect "raison"` arrête le programme si la condition est fausse (N509). Vérifié à l'exécution, rien n'est prouvé d'avance.
- `map ["a" = 1]`, `set [1, 2]` et `queue [1, 2]` : ce que `show` montre peut s'écrire. Le contrat l'affirmait déjà à tort.
- La lacune native notée sur `table[table["a"]] becomes …` ne se reproduit pas. Deux cas la gardent, dans `corpus/next/lacunes.txt`.
- `next.py` : 233 cas, 156 présentations, 9 programmes du contrat. `natif.py` : 153. 0 écart.
- NON TESTÉ : ces ajouts par de vrais exécutables.

### 2026-12-29 | S03 | GEN2-09 et GEN2-10 validés, démonstration depuis une copie propre

- [Exécution n°15](https://github.com/spp4tme/ORIGIN/actions/runs/52497144433), commit `ca444af` : RÉUSSIE sous Windows et Linux. `expect`, collections remplies, lecteur de sections, et 40 programmes au hasard, dont 2 finissent par une faute, 0 écart.
- D'autres processeurs donnent d'autres rapports : `dictionnaire` passe de 0,72 à 1,17 sous Linux, `parcours` de 0,91 à 1,02. [MESURES](MESURES.md) compare les deux exécutions et ne garde que ce qui tient.
- `py -3 outils/demonstration.py --graine 31`, dans une copie neuve du dépôt dont le chemin contient un espace et un accent : six étapes, chaque attente remplie, 759 s. Dans la machine virtuelle : aucun vrai exécutable n'y est lancé.
- GEN2-09 : contrat, bibliothèque, réunion des étapes, `nova new`, applications sans changement du compilateur. GEN2-10 : lecteur NVC en NOVA, éprouvé face aux témoins. Les deux passent à `VALIDE`.
- Restent ouverts dans ces lots : construction incrémentale, tâches en parallèle, appel de bibliothèques du système, `nova migrate`. Retard de 37 à 73 % sur les textes : la ligne lue est copiée, et chaque morceau compte ses détenteurs. Des tranches empruntées à la ligne sont la piste, non essayée.

### 2026-12-29 | S03 | Dernière exécution de la mission

- [Exécution n°16](https://github.com/spp4tme/ORIGIN/actions/runs/52499817935), commit `269cb4e` : RÉUSSIE sous Windows et Linux, toutes les étapes, première étape de la démonstration comprise. 233 cas, 153 programmes natifs, 1 030 fichiers NVC, 40 programmes au hasard, 0 écart. Mesures ajoutées à [MESURES](MESURES.md).
- Les commandes du rapport final ont été lancées une à une par la machine virtuelle. `outils/invite.py` ne savait plus écrire dans un dossier existant du PC, ni créer celui de `nova new` : corrigé, puis `compile`, `exec` et `new` rejoués. Seul cet outil de PC-A était touché.

### 2026-12-29 | S04 | Mission GEN3 ouverte : comparaison appariée et textes gardés

- Branche `genesis/nova-performance-v3` créée depuis `af99183`, pointe validée de `genesis/nova-language-v2` ([exécution n°19](https://github.com/spp4tme/ORIGIN/actions/runs/52503389782), RÉUSSIE). Aucune différence indexée ou locale au départ.
- Avant toute optimisation : dix cas dans `corpus/next/lecture.txt`, où un morceau de ligne est gardé dans une forme, une liste, une clé, une file, un ensemble, une raison d'échec, ou rendu depuis un parcours, avec lecture imbriquée et écriture entre deux lignes. 0 écart sur la base, interprété et natif au banc.
- `py -3 outils/lecture.py` : 175 entrées face à un témoin Python, 0 écart, interprété et natif au banc. Fins de ligne, caractères de deux à quatre octets, octets incorrects de chaque côté d'un bloc de 65 536 octets, lignes de 65 535 à 196 608 octets, morceaux gardés jusqu'à la fin.
- `outils/mesurer.py --base` compare base, base encore, candidat et Rust par groupes équilibrés. `outils/revision.py` extrait et construit la base à part. `py -3 outils/epreuve_mesurer.py` : ordres équilibrés, cinq réponses fausses refusées, 0 écart.
- `py -3 outils/mesurer.py --banc --base` : la base contre elle-même donne les mêmes comptes exactement. `journaux` : 1,46 fois les instructions de Rust, 10 allocations pour 40 000 lignes. `creneaux` : 1,26 fois, une allocation par ligne.
- NON TESTÉ : ces outils avec de vrais exécutables. L'exécution GitHub de ce commit le fait.

### 2026-12-29 | S04 | GEN3-01 validé, premiers comptes des textes

- [Exécution n°20](https://github.com/spp4tme/ORIGIN/actions/runs/52547432156), commit `53e2e87` : RÉUSSIE sous Windows et Linux, les trois travaux. Base et candidat ont le même soutien, `ff0c63ebb768` : c'est la base contre elle-même.
- Bruit de la session, plus grandes tailles : médiane de 0,99 à 1,01 et intervalles d'un point, sauf `dictionnaire` sous Linux, [0,98 ; 1,05]. Aucune des 32 comparaisons ne conclut à une différence. Face à Rust, `journaux` 1,61 sous Windows et 1,68 sous Linux, `creneaux` 1,28 et 1,19, même processeur (EPYC 9V74).
- Le pilote refuse les quatre copies faussées d'un vrai programme : durée limite, niveau confondu, message en trop, code changé. GEN3-01 passe à `VALIDE`.
- `nova build --count` : le programme compte ses copies, partages et recherches de textes, et les montre à la fin. `py -3 outils/mesurer.py --comptes` les ramène à une ligne lue. `journaux` recopie 23 octets par ligne, toujours à la même place, partage trois morceaux et cherche trois fois. L'assembleur optimisé garde bien les trois recherches, dont deux fois la même.
- `cles`, une clé de trois signes gardée par ligne de 2 000 octets : 896 clés retiennent 1,9 Mo, contre quelques dizaines de Kio pour Rust qui ne copie que la clé.
- Premier essai du comptage : désactivé, il coûtait encore jusqu'à 14 % d'instructions, car un argument calculé pour rien changeait les choix de `rustc`. Corrigé : de 0,98 à 1,01 fois les instructions de la base.
- Six charges de plus : `lignes`, `champs`, `durees`, parts de `journaux`, puis `messages`, `gardees` et `cles`.
- NON TESTÉ : ces charges en durée. L'exécution suivante le fait.

### 2026-12-29 | S04 | GEN3-02 validé, première intervention de GEN3-03 en cours

- [Exécution n°21](https://github.com/spp4tme/ORIGIN/actions/runs/52550621646), commit `a184343` : RÉUSSIE. Durées médianes pour 720 000 lignes, base puis Rust, en ms, sur EPYC 9V74. Windows : `lignes` 37,5 et 31,3, `champs` 58,8 et 41,9, `durees` 63,0 et 46,9, `journaux` 79,6 et 51,9. Linux : 28,9 et 23,1, 53,6 et 35,6, 55,2 et 38,1, 70,9 et 42,2. GEN3-02 passe à `VALIDE`.
- Candidat / Rust aux plus grandes tailles, Windows puis Linux : `gardees` 2,01 et 1,94, `journaux` 1,59 et 1,68, `cles` 1,29 et 1,72, `messages` 1,19 et 1,32, `creneaux` 1,29 et 1,19. Mémoire de `gardees` : 72,8 contre 43,9 Mio, puis 64,7 contre 32,8.
- Le candidat fait le même travail que la base, comptage éteint, et pourtant `messages` à 45 000 lignes donne 1,04 [1,03 ; 1,06] sous Windows et 0,95 [0,94 ; 0,95] sous Linux, `champs` 0,96 sous Linux. Un écart de cette taille ne prouve donc rien à lui seul. Cause NON ISOLÉE, le placement du code est à contrôler.
- Hypothèse réfutée : recopier la ligne n'est pas le coût dominant. Désigner le bloc lu, partagé, au lieu de copier (expérience C) change peu les instructions au banc : `journaux` 928 puis 940 par ligne, `lignes` 501 puis 449. La mémoire de `gardees` passe de 390 à 762 Ko. Essai retiré du code.
- Ce que coûtent les détenteurs : la même lecture écrite à la main avec des `&str` demande 534 instructions par ligne de `journaux`, et 506 avec une seule recherche du premier séparateur, contre 635 à 680 pour la référence Rust. Ces comptes varient jusqu'à 8 % selon les programmes réunis dans la même image.
- Écrit et contrôlé : `Text<'t>` peut désigner une partie de ligne prêtée, `lend` et `Loan` lisent sans copier. Le traducteur ne s'en sert pas encore : aucun programme produit ne change de travail. `py -3 outils/natif.py` : 163 cas, 0 écart. `cargo fmt`, Clippy sur l'hôte et l'invité, `cargo test --no-run` : réussis.
- Traduction de `journaux` retouchée à la main pour prêter ses lignes : 811 instructions par ligne au lieu de 992 dans la même image, 788 avec une seule recherche, réponse exacte. À rejouer avec `outils/essais/essayer.py`, conception dans `docs/LIGNES-PRETEES.md`. Encore loin de 534 : la différence n'est pas expliquée. Un relevé des blocs exécutés était en cours à l'arrêt, sans résultat.
- NON TESTÉ : durée des lignes prêtées, coût du cas de plus dans `Text` pour les programmes ordinaires, et tests Rust de cet état, que l'exécution GitHub lance.
