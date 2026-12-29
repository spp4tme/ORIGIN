# ORIGIN | Architecture

Ce document fixe qui fait quoi et qui n'a pas le droit de dépendre de qui. La colonne « État » distingue ce qui existe de ce qui est visé. Les statuts officiels sont dans [le registre](TACHES.md).

## Parcours d'un programme

```mermaid
flowchart LR
  subgraph hote["Machine de développement"]
    source["programme.nova"] --> frontal["Frontal<br/>jetons, arbre, noms, types"]
    frontal --> interp["Interpréteur<br/>de référence"]
    frontal --> compil["Compilateur"]
    compil --> nvc["programme.nvc"]
    nvc --> vmh["VM NOVA<br/>sur l'hôte"]
    interp --> sortie1["Sortie A"]
    vmh --> sortie2["Sortie B = A"]
  end
  subgraph invite["Machine virtuelle QEMU"]
    noyau["Noyau ORIGIN"] -->|"donne du temps"| vmk["Exécuteur, sans droits<br/>la même VM NOVA"]
    vmk -->|"demande un affichage"| noyau
    noyau --> serie["Port série et écran"]
  end
  nvc -.->|"inclus dans l'image"| noyau
```

Trois façons d'exécuter, à ne pas confondre :

- **Interprétation.** L'arbre du programme est parcouru directement. C'est la référence qui définit le bon résultat.
- **Bytecode.** Le programme est traduit en instructions simples pour une machine imaginaire, la VM. Le même fichier `.nvc` peut tourner sur l'hôte et dans ORIGIN OS.
- **Code machine.** `nova build` produit un exécutable x86-64 depuis un source de l'édition moderne, en passant par Rust et `rustc` (D-042). Aucun générateur propre à NOVA n'existe : c'est l'objet de NOVA-07.

## Parcours d'un programme moderne

Un source qui commence par `nova next` suit [NOVA-NEXT](NOVA-NEXT.md). Tout est dans `nova/src/next`.

```mermaid
flowchart LR
  source["programme.nova<br/>et ses modules"] --> arbre["Jetons, arbre<br/>lexer, parser"]
  arbre --> controle["Programme contrôlé<br/>check, typed"]
  controle --> interp["Interpréteur<br/>de référence"]
  controle --> portable["portable.rs<br/>édition historique"]
  portable --> nvc["programme.nvc<br/>VM NOVA, ORIGIN OS"]
  controle --> fusion["fusion.rs<br/>étapes réunies"]
  fusion --> rust["Rust produit<br/>native"]
  rust --> exe["Exécutable<br/>par rustc"]
```

| Partie | Rôle | Emplacement |
| --- | --- | --- |
| Primitives | Ce que NOVA ne peut pas écrire lui-même : nombres, textes, collections, système | `library.rs`, `primitives.rs`, `runtime.rs` |
| Bibliothèque | Règles et modules `nova.*`, écrits en NOVA | `library.nova`, `modules/` |
| Services | Fichiers, horloge et connexions locales, les mêmes pour l'interpréteur et un exécutable | `services.rs`, `host.rs` |
| Soutien des exécutables | Joint tel quel au Rust produit, sans `unsafe` | `support.rs`, `texts.rs`, `platform.rs` |
| Banc invité | La même bibliothèque dans QEMU, pour un PC qui ne lance pas ce qu'il compile (D-041) | `guest/` |

## Composants

| Composant | Reçoit | Produit | Emplacement | État |
| --- | --- | --- | --- | --- |
| Frontal NOVA | Octets d'un source, et de quoi lire ses modules | Arbre vérifié ou diagnostic situé dans son fichier | `nova` | Testé avec [NOVA-4](NOVA-4.md) (NOVA-13) |
| Interpréteur de référence | Arbre vérifié, budget d'étapes | Valeurs affichées ou erreur | `nova` | Testé avec NOVA-4 (NOVA-13) |
| Compilateur | Arbre vérifié | Octets `.nvc`, [version 2](NVC-2.md), [3](NVC-3.md) s'il y a une fonction, [4](NVC-4.md) s'il y a un texte ou un tableau, [5](NVC-5.md) s'il y a une fonction d'un module | `nova` | Testé avec NOVA-4 (NOVA-13) |
| VM NOVA | Octets `.nvc` de version 1 à 5, mémoire prêtée par l'appelant, budget d'étapes | Valeurs affichées ou erreur | `nova-vm` | Testée avec NOVA-4 (NOVA-13) |
| Commande `nova` | Arguments et fichiers. Elle seule lit le disque | Sorties, diagnostics, code de retour | `nova/src/main.rs`, `nova/src/disk.rs` | Testée (NOVA-03, NOVA-13) |
| Vérification sans exécution | Source et ses modules | Première erreur, en texte ou en JSON | `nova/src/main.rs`, [contrat](VERIFIER.md) | Testée (NOVA-15) |
| Appel d'une fonction | Source sans instruction, nom, valeurs typées | Valeur ou erreur, en texte ou en JSON | `nova/src/call.rs`, [contrat](APPEL.md) | Testé (NOVA-14) |
| Suites de cas | Suite `.test`, source sans instruction | Une ligne par cas, bilan, premier échec situé | `nova/src/suite.rs`, [contrat](TESTER.md) | Testées (NOVA-16) |
| Comparaison des moteurs | Source, budget, `.nvc` au besoin | Affichages, fin et étapes identiques, ou première différence | `nova/src/compare.rs`, [contrat](COMPARER.md) | Testée (NOVA-18) |
| Présentation | Source dont la grammaire est respectée | Le même source, bien présenté, ou la première ligne à revoir | `nova/src/layout.rs`, [contrat](PRESENTER.md) | Testée, aussi par `outils/presentation.py` (NOVA-17) |
| Calcul de référence du déploiement | Postes, taille des vagues, minutes, créneau, attentes de la suite | Écarts avec les fonctions NOVA | `outils/deploiement.py` | Testé (NOVA-14, NOVA-16) |
| Lecteur des diagnostics | Corpus, réponses de `nova check` | Écarts de code, de position ou de forme | `outils/diagnostics.py` | Testé (NOVA-15) |
| Simulateur de maintenance | Tableau CSV de sites fictifs | Tableau lisible, conseils, export JSON | `examples/maintenance/simuler.py`, règles dans `examples/calculs/maintenance.nova`, [contrat](MAINTENANCE.md) | Testé par `outils/maintenance.py` (APP-01) |
| Témoins du langage | Corpus ou programmes au hasard | Écarts avec les attentes, d'une version de NOVA à la suivante, ou avec `nova` | `outils/temoin_nova0.py` à `outils/temoin_nova4.py` | Testés (NOVA-01, NOVA-08, NOVA-10, NOVA-12, NOVA-13) |
| Témoins du format | Corpus, programmes au hasard ou fichiers abîmés | Écarts avec le format ou avec `nova` | `outils/temoin_nvc.py`, puis `outils/temoin_nvc2.py` à `outils/temoin_nvc5.py` | Testés (NOVA-04, NOVA-09, NOVA-11, NOVA-12, NOVA-13) |
| Correcteur EVE | Fragment candidat, exercice, moteur au choix | Verdict motivé | `eve/banc.py`, [contrat](BANC-EVE.md) | Testé avec les témoins et avec `nova` (EVE-01) |
| Générateur EVE | Consigne publique | Fragment candidat | À définir | Prévu, EVE-02 |
| Noyau ORIGIN OS | Un ordre et des programmes `.nvc`, lus sur le volume de démarrage, puis le clavier | Port série et écran | `kernel`, voir le [plan](DEMARRAGE-OS.md) et le [mode d'emploi](ORIGIN-OS.md) | Démarré dans QEMU, terminal interactif, lance plusieurs programmes NOVA (OS-02, INT-01, SYS-04 à SYS-14) |
| Exécuteur | Fichier `.nvc`, budget d'étapes | Demandes au noyau : afficher, rendre la main, finir | `runner`, [contrat](SEPARATION.md) | Testé dans QEMU, sans les droits du noyau (SYS-08) |
| Logique du noyau | Carte de la mémoire, demandes de pages, texte à montrer, codes du clavier, tâches à partager, demandes d'un programme | Pages prêtées, tables de pages, points à peindre, touches, commandes, tâche suivante, réponses | `system` | Testée (SYS-06 à SYS-13) |
| Constructeur d'image | Noyau compilé et fichiers à embarquer | Volume FAT16 reproductible | `outils/image.py` | Testé (OS-01) |
| Dessin et témoin de l'écran | Tracés de la police, captures de QEMU | Fichier de la police, écarts point par point | `outils/dessin.py`, `outils/ecran.py` | Testés (SYS-09) |
| Pilote de QEMU et table du clavier | Trace en cours, texte à taper | Touches pressées, captures | `outils/pilote.py`, `outils/clavier.py` | Testés (SYS-11) |
| Témoin de session | Commandes et réponses attendues | Écarts entre l'écran et le texte prévu | `outils/session.py` | Testé (SYS-12) |
| Témoin des tâches | Copie du terminal, programmes | Écarts entre les lignes de chaque tâche et celles du témoin NVC-5 | `outils/taches.py` | Testé (SYS-07) |
| Sonde et témoin de la séparation | Nom d'une tentative, tables de pages montrées par QEMU | Écarts avec le contrat | `runner/src/probe.rs`, `outils/separation.py` | Testés (SYS-08) |
| Ouverture dans une fenêtre | Programmes `.nova`, Rust, QEMU | ORIGIN OS dans une fenêtre, ou le nom des outils absents | `ORIGIN.cmd`, `outils/ouvrir.py` | Testée (SYS-14) |
| Lanceur du noyau | Images, QEMU et son micrologiciel | Verdict et trace série | `outils/demarrer.py` | Testé avec QEMU sous Linux et sous Windows (OS-02) |
| Épreuve d'intégration | Programmes, `nova`, noyau et QEMU | Écarts entre hôte et noyau | `outils/integration.py` | Testée avec le vrai noyau (INT-01) |
| Épreuve d'un fragment d'EVE | Export JSON non fiable, `nova`, noyau et QEMU | Verdict de chaque couche et rapport JSON, pour plusieurs entrées | `outils/epreuve_eve.py`, [contrat](EPREUVE-EVE.md) | Testée avec le vrai noyau et un fragment écrit à la main (INT-03) |
| Dossier de démonstration | Sources, exemples nommés, guide | `target/demonstration`, utilisable sans installation | `outils/dossier.py`, `examples/demonstration/GUIDE.txt`, [guide](DEMOS.md) | Testé sous Windows (DEMO-02) |
| Validation automatique | Chaque envoi de code | Résultat des validations V-01 à V-17 | `.github/workflows/validation.yml`, lue par `outils/validation.py` | En service (CI-01) |
| Laboratoire EVOLUTION | Référence et variante | Rapport comparatif | À définir | Prévu, EVO-01 |

## Dépendances interdites

1. La VM n'utilise ni la bibliothèque standard, ni allocation, ni fichier, ni terminal. Sans cette règle, elle ne pourrait pas tourner dans ORIGIN OS.
2. La VM ne connaît pas le frontal. Elle ne reçoit que des octets, et les considère comme non fiables.
3. ORIGIN OS embarque la VM, jamais l'analyseur du langage. Le noyau lui-même ne lit aucun bytecode.
4. Le frontal et l'interpréteur ne lisent ni fichier ni terminal. Seule la commande `nova` touche au système.
5. Aucun composant ne confie l'exécution d'un programme NOVA au shell ou à une évaluation de code de l'hôte.
6. Le générateur EVE ne voit que la consigne publique d'un exercice. Il n'accède ni aux cas réservés, ni au code du correcteur.
7. Le correcteur calcule les réponses attendues sans utiliser NOVA.
8. Le code `unsafe` n'existe qu'à deux endroits : le dossier `kernel/src/machine`, et `runner` pour son entrée, ses demandes au noyau et la sonde d'essai.
9. `system` ne touche jamais au matériel. Il doit pouvoir s'éprouver sur le PC.

## Ce qu'un éditeur peut appeler

Un éditeur n'a pas besoin de réécrire l'analyseur. Il lance `nova` et lit sa réponse. Ces formes sont décrites par un contrat et vérifiées à chaque envoi de code.

| Besoin | Commande | Réponse à lire |
| --- | --- | --- |
| Souligner une erreur pendant l'écriture | `nova check --json --root <projet> <copie.nova>` | Une ligne JSON, `version` 1. [Positions et leur conversion en JavaScript](VERIFIER.md#positions) |
| Exécuter le programme | `nova run --budget <étapes> <fichier.nova>` | Affichages sur la sortie standard, erreur sur la sortie d'erreur, code 4 si le calcul s'arrête |
| Calculer une fonction | `nova call --json <fichier.nova> <fonction> <valeurs>` | Une ligne JSON, `version` 1, [contrat](APPEL.md) |
| Lancer une suite de cas | `nova test <suite.test>` | Code 0 ou 6, texte à montrer tel quel, [contrat](TESTER.md) |
| Présenter le source | `nova fmt <copie.nova>` | Nouveau texte sur la sortie standard si le code est 0, [contrat](PRESENTER.md) |
| Comparer les deux moteurs | `nova compare <fichier.nova>` | Code 0 ou 6, texte à montrer tel quel, [contrat](COMPARER.md) |

- `nova` lit des fichiers, jamais son entrée standard. Pour un texte pas encore enregistré, l'éditeur écrit une copie.
- Un code de retour garde le même sens dans toutes les commandes. Les messages et les conseils peuvent changer : ne se fier qu'au code de retour et aux codes d'erreur.
- Les réponses JSON sont en ASCII, les autres en UTF-8.
- `nova` ne modifie jamais un source. Seule `nova compile` écrit un fichier, celui qu'on lui nomme.

## Partage du temps dans le noyau

Un seul cœur, une seule pile. Le terminal, le programme lancé avec `run` et les tâches avancent dans la même boucle, `kernel/src/session.rs` :

1. Chaque programme reçoit un tour. Il rend la main de lui-même après 10 000 étapes ou une ligne affichée. Sinon, l'horloge la lui reprend au bout de 20 millisecondes.
2. Entre deux séries de tours, le noyau lit le clavier. Tous les 40 millisecondes au plus, il met l'écran à jour et laisse chaque tâche écrire une ligne de plus.
3. Si aucune tâche ne peut avancer, le processeur s'arrête jusqu'à la prochaine interruption.

Le choix de la tâche suivante, les états et les motifs de fin sont dans `system/src/tasks.rs`, sans matériel, comparés à un modèle naïf. `kernel/src/process.rs` donne à chaque programme sa mémoire et répond à ses demandes, `kernel/src/jobs.rs` tient la liste des tâches (D-029, D-030).

## Entrées non fiables

Un source `.nova`, un fichier `.nvc` et un fragment d'EVE peuvent contenir n'importe quoi. Ils doivent produire un résultat ou une erreur décrite, jamais une panique interne ni une exécution sans borne. NOVA sait boucler sans fin : c'est le budget d'étapes, compté de la même façon par les deux moteurs, qui garantit l'arrêt. Le terminal d'ORIGIN OS fait seul exception : l'utilisateur y interrompt un programme avec Ctrl+C, une tâche avec `stop` (D-027, D-029).
