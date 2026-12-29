# ORIGIN | Registre des tâches

Les trois premières colonnes sont utilisées par l’outil facultatif de suivi. Séparer plusieurs dépendances par une virgule. Garder les identifiants stables, même si les priorités changent. La cible actuelle figure dans [la reprise](REPRISE.md). Les preuves datées sont dans [le journal](JOURNAL.md).

| ID | Statut | Dépendances | Résultat à démontrer | Développé | Compilé | Statique | Testé |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ORG-01 | VALIDE | - | Environnement identifié, suivi opérationnel et architecture initiale | oui | - | oui | - |
| CI-01 | VALIDE | ORG-01 | Validations V-01 à V-09 exécutées par les machines de GitHub | oui | - | oui | oui |
| NOVA-01 | VALIDE | ORG-01 | Grammaire et exemples de référence de NOVA-0 | oui | - | oui | oui |
| NOVA-02 | VALIDE | NOVA-01 | Premier calcul depuis un vrai fichier, erreurs comprises | oui | oui | oui | oui |
| NOVA-03 | VALIDE | NOVA-02 | Démo tours, tests positifs et négatifs, guide vérifié | oui | oui | oui | oui |
| NOVA-04 | VALIDE | NOVA-03 | Format .nvc versionné et compilation reproductible | oui | oui | oui | oui |
| NOVA-05 | VALIDE | NOVA-04 | Machine virtuelle bornée et comparaison à la référence | oui | oui | oui | oui |
| OS-01 | VALIDE | ORG-01 | Image x86-64 reproductible et plan de démarrage | oui | oui | oui | oui |
| OS-02 | VALIDE | OS-01 | Nouveau démarrage QEMU et trace série vérifiée | oui | oui | oui | oui |
| INT-01 | VALIDE | OS-02, NOVA-05 | Même calcul sur l’hôte et le noyau pour deux programmes | oui | oui | oui | oui |
| EVE-01 | VALIDE | NOVA-03 | Correcteur indépendant évalué sur des candidats contrôlés | oui | - | oui | oui |
| EVE-04 | VALIDE | EVE-01, NOVA-09 | Exercices à conditions et à boucles, avec candidats de contrôle | oui | - | oui | oui |
| EVE-02 | ATTENTE | EVE-04, NOVA-05 | Première génération locale isolée et résultats de référence | non | non | non | non |
| EVE-03 | ATTENTE | EVE-02 | Expérience d’adaptation avec comparaison indépendante | non | non | non | non |
| INT-03 | VALIDE | INT-01, EVE-01 | Fragment d'EVE mené du fichier d'échange au noyau, à blanc avec le témoin de la somme | oui | - | oui | oui |
| INT-02 | ATTENTE | INT-03, EVE-02 | Candidat réellement généré puis exécuté et contrôlé dans la VM | non | non | non | non |
| NOVA-08 | VALIDE | NOVA-01 | Proposition de contrat NOVA-1 (types, conditions, boucles) éprouvée par un témoin | oui | - | oui | oui |
| NOVA-09 | VALIDE | NOVA-08, NOVA-05 | Interpréteur, compilateur, format et machine virtuelle pour NOVA-1 | oui | oui | oui | oui |
| NOVA-10 | VALIDE | NOVA-09 | Contrat des fonctions (NOVA-2), éprouvé par un témoin | oui | - | oui | oui |
| NOVA-11 | VALIDE | NOVA-10 | Fonctions dans les deux moteurs, le format et le noyau | oui | oui | oui | oui |
| NOVA-14 | VALIDE | NOVA-11 | Fonction NOVA calculée depuis le terminal du PC, avec des valeurs au choix | oui | oui | oui | oui |
| NOVA-12 | VALIDE | NOVA-11 | Textes et tableaux, avec leur mémoire | oui | oui | oui | oui |
| NOVA-13 | VALIDE | NOVA-12 | Programme en plusieurs fichiers | oui | oui | oui | oui |
| NOVA-15 | VALIDE | NOVA-11 | Programme vérifié sans être exécuté, `nova check` | oui | oui | oui | oui |
| NOVA-16 | VALIDE | NOVA-14 | Suite de tests d'une bibliothèque NOVA, avec le cas qui échoue | oui | oui | oui | oui |
| NOVA-17 | VALIDE | NOVA-13 | Source NOVA mis en forme sans rien perdre, `nova fmt` | oui | oui | oui | oui |
| NOVA-18 | VALIDE | NOVA-11 | Interpréteur et machine virtuelle comparés sur un fichier au choix | oui | oui | oui | oui |
| NOVA-06 | VALIDE | NOVA-13 | Fonctions, types composés, modules et mémoire : réunit NOVA-10 à NOVA-13 | oui | oui | oui | oui |
| NOVA-07 | ATTENTE | NOVA-06 | Compilation native et reconstruction du compilateur en NOVA | non | non | non | non |
| SYS-04 | VALIDE | INT-01 | Fautes du processeur nommées dans la trace, puis arrêt propre | oui | oui | oui | oui |
| SYS-05 | VALIDE | SYS-04 | Interruptions et horloge, programme NOVA arrêté après un temps fixé | oui | oui | oui | oui |
| SYS-06 | VALIDE | SYS-04 | Pages de mémoire distribuées et rendues, zones du noyau protégées | oui | oui | oui | oui |
| SYS-09 | VALIDE | SYS-06 | Texte sur l'écran graphique du micrologiciel, relu au pixel près | oui | oui | oui | oui |
| SYS-10 | VALIDE | SYS-05, SYS-09 | Écran de démarrage avec le logo ORIGIN | oui | oui | oui | oui |
| SYS-11 | VALIDE | SYS-05 | Clavier français, touches reconnues par interruption | oui | oui | oui | oui |
| SYS-12 | VALIDE | SYS-10, SYS-11 | Terminal qui reste ouvert, avec ses sept commandes | oui | oui | oui | oui |
| SYS-13 | VALIDE | SYS-12 | Programmes NOVA lancés depuis le terminal, interrompus au clavier | oui | oui | oui | oui |
| SYS-14 | VALIDE | SYS-13 | ORIGIN OS démarré sous Windows d'un double-clic | oui | - | oui | oui |
| SYS-07 | VALIDE | SYS-05, SYS-06 | Plusieurs programmes NOVA à la fois, une erreur n'arrête que le sien | oui | oui | oui | oui |
| SYS-08 | VALIDE | SYS-07 | Programmes sans les droits du noyau, appels système contrôlés | oui | oui | oui | oui |
| SYS-01 | VALIDE | SYS-08 | Temps, mémoire, tâches et isolation : réunit SYS-04 à SYS-08 | oui | oui | oui | oui |
| SYS-02 | ATTENTE | SYS-01, SYS-13 | Fichiers modifiables, shell complet et programmes utilisateurs | non | non | non | non |
| SYS-03 | ATTENTE | SYS-02, NOVA-07 | Migration vérifiée d’un premier composant en NOVA | non | non | non | non |
| DEMO-01 | VALIDE | SYS-07, NOVA-14 | Deux démonstrations de cinq minutes, rejouables sans rien perdre | oui | - | oui | oui |
| APP-01 | VALIDE | NOVA-14 | Fenêtre de maintenance de sites fictifs, calculée en NOVA | oui | oui | oui | oui |
| DEMO-02 | VALIDE | DEMO-01, APP-01 | Dossier de démonstration Windows, sans connexion | oui | oui | oui | oui |
| GEN2-00 | VALIDE | NOVA-18 | Base isolée de l'édition moderne, commandes historiques rejouées, premier essai moderne refusé par la base | oui | oui | oui | oui |
| GEN2-01 | VALIDE | GEN2-00 | Édition `nova next` : chaîne, déclarations, affichage, messages, présentation. `points` donne 42, 63 et 72 par l'interpréteur et la machine virtuelle | oui | oui | oui | oui |
| GEN2-02 | VALIDE | GEN2-01 | Choix, boucles, listes, `each`, règles et modules | oui | oui | oui | oui |
| GEN2-03 | VALIDE | GEN2-02 | Exécutable natif complet, déplacé, avec des entrées inconnues à la compilation | oui | oui | oui | oui |
| GEN2-04 | VALIDE | GEN2-03 | Valeurs composées, résultats typés, mémoire explicite, collections | oui | oui | oui | oui |
| GEN2-05 | VALIDE | GEN2-04 | Services de l'hôte et applications : journaux, maintenance de bout en bout, classement de fichiers | oui | oui | oui | oui |
| GEN2-06 | VALIDE | GEN2-05 | Simulation déterministe, mesures et premier rapport face à Rust | oui | oui | oui | oui |
| GEN2-07 | VALIDE | GEN2-05 | Service local en réseau : client et serveur écrits en NOVA | oui | oui | oui | oui |
| GEN2-08 | VALIDE | GEN2-07 | Jeu jouable et sa simulation contrôlée | oui | oui | oui | oui |
| GEN2-09 | VALIDE | GEN2-07 | Bibliothèque, optimisations et quatrième application sans changer le compilateur | oui | oui | oui | oui |
| GEN2-10 | VALIDE | GEN2-09 | Premier outil de développement écrit en NOVA | oui | oui | oui | oui |
| GEN3-01 | EN_COURS | GEN2-10 | Comparaison appariée d'une révision de base, d'une révision candidate et de Rust, bruit et divergence compris | non | non | non | non |
| GEN3-02 | ATTENTE | GEN3-01 | Comptage de ce que coûtent les textes, sur quatre charges isolées | non | non | non | non |
| GEN3-03 | ATTENTE | GEN3-02 | Traitement des textes plus rapide à valeurs égales, retenues comprises | non | non | non | non |
| GEN3-04 | ATTENTE | GEN3-03 | Progrès étendus aux scripts, bilan de sites écrit en NOVA | non | non | non | non |
| GEN3-05 | ATTENTE | GEN3-01 | Service local : coût de l'architecture séparé de celui du langage | non | non | non | non |
| GEN3-06 | ATTENTE | GEN3-01 | Temps entre une modification et son résultat, réemploi sûr d'un résultat identique | non | non | non | non |
| EVO-01 | ATTENTE | INT-02 | Comparaison reproductible d’une variante à la référence | non | non | non | non |

## Comment tenir ce registre

- `ATTENTE` correspond à un lot futur ou dépendant d’un autre résultat. `PRET` signifie que les prérequis sont satisfaits et que le lot est suffisamment défini.
- `A_VALIDER` signifie que le lot est écrit, compilé et vérifié statiquement, mais que le résultat de ses tests n'a pas encore été lu. GitHub les exécute à chaque envoi (D-018). On peut développer la suite dessus. Il ne compte jamais comme réussi.
- `EN_COURS` identifie le seul lot actif. `BLOQUE` demande un motif et une condition de déblocage dans la fiche. Les travaux indépendants peuvent avancer.
- Les quatre dernières colonnes disent ce qui est acquis. **Développé** : le code ou le document est écrit. **Compilé** : `cargo build` et `cargo test --no-run` réussissent. **Statique** : format conforme, Clippy sans avertissement, relecture face au contrat. **Testé** : le comportement a été observé en exécutant le lot. `partiel` renvoie à la fiche, `-` veut dire sans objet.
- Pour passer à `VALIDE`, relier la fiche à une entrée datée du journal et montrer que tous ses critères sont satisfaits. Si le comportement régresse, rouvrir le lot concerné et signaler les preuves en aval à recontrôler.
- En fin de lot, préparer la prochaine fiche, sélectionner la prochaine tâche prête et actualiser la cible. Si une tâche est trop grosse, créer des sous-tâches avec de nouveaux ID et ajuster les dépendances.
- Conserver une fiche courte par lot proche. Pour les lots éloignés, détailler le contrat et la preuve avant de les activer.

## Suite retenue le 2026-12-23

Demande d'Anthony. Dans cet ordre, chaque lot utilisable seul. Un lot qui attend une réponse n'arrête pas les autres.

1. DEMO-01, consolider les deux démonstrations. Relancer `--demo` ne doit jamais effacer un programme modifié.
2. NOVA-12, textes puis tableaux, et NOVA-13, modules locaux. Ensuite seulement, le bilan NOVA-06.
3. NOVA-15, `nova check`, avec une réponse JSON.
4. NOVA-16, `nova test`, avec la suite du déploiement.
5. APP-01, simulateur de fenêtre de maintenance : un CSV local, les règles en NOVA.
6. NOVA-17, `nova fmt`, si les commentaires sont conservés.
7. NOVA-18, une commande qui compare les moteurs.
8. DEMO-02, dossier de démonstration construit sous `target`, jamais versionné.

## ORG-01 | Connaître le point de départ

**But.** Donner à une nouvelle session les informations nécessaires pour travailler sans rien écraser.

1. Lire les consignes, relever la racine, le terminal, les fichiers préexistants, l’état de Git et les versions trouvées. Décrire ce qui est manquant sans supposer qu’un outil est installé.
2. Actualiser le point de reprise et les premières décisions. Conserver les décisions techniques ouvertes comme propositions.
3. Créer `docs/ARCHITECTURE.md` avec le parcours source, interpréteur, compilateur, bytecode, VM, puis le rôle séparé du noyau et de l’évaluateur. Distinguer les parties existantes et prévues.
4. Commencer `docs/COMMANDES.md` avec les contrôles effectivement réalisés. Si un outil est absent, décrire la piste de déblocage et les lots indépendants possibles.

**Preuve.** Un autre développeur peut trouver la racine, le terminal, les commandes déjà exécutées, les décisions retenues, les contraintes et la prochaine tâche. L’absence de Git ou de QEMU ne bloque pas cette inspection. La présence d’un dossier antérieur demande de conserver son contenu.

**État.** VALIDE le 2026-12-22, voir l’entrée ORG-01 du [journal](JOURNAL.md). Livrés : [architecture](ARCHITECTURE.md), [commandes](COMMANDES.md), [décisions](DECISIONS.md) D-001 à D-007.

## NOVA-01 | Figer le petit langage de départ

**But.** Faire en sorte que deux implémentations indépendantes puissent interpréter les mêmes exemples.

1. Créer `docs/NOVA-0.md` et `examples/tours.nova`. Écrire une grammaire courte incluant les priorités et les règles de déclaration.
2. Spécifier les bornes, la portée, l’encodage, les positions de diagnostic et la distinction entre sortie normale et erreur. Définir le sort d’un programme vide, des instructions multiples et des erreurs tardives.
3. Écrire des cas de référence avec les résultats attendus, notamment 42, 63, 14, 20 et 4 selon le prompt de lancement. Ajouter les erreurs d’identifiant, de syntaxe et de dépassement de capacité.

**Preuve.** Vérification manuelle de la concordance entre grammaire, exemples et attentes, documentée dans le journal. Ce contrôle ne valide pas l’interpréteur. Si Rust manque, les jeux de cas peuvent tout de même être préparés.

**État.** VALIDE le 2026-12-22, voir l'entrée NOVA-01 du [journal](JOURNAL.md). Livrés : [contrat](NOVA-0.md), `examples/tours.nova`, 79 cas dans `corpus/nova-0/`, témoin `outils/temoin_nova0.py`. Aucun moteur Rust n'est concerné par cette preuve.

## NOVA-02 | Première exécution réelle

**But.** Lire `print(6 * 7);` depuis un fichier et suivre le calcul jusqu’à la sortie.

1. Créer ou réutiliser un paquet hôte et un exécutable. Isoler la logique du langage de la lecture des fichiers.
2. Lire les positions, analyser les expressions et calculer avec vérification des bornes. Rendre les erreurs lisibles.
3. Tester un deuxième produit avec une autre valeur, un symbole invalide et un fichier absent. Vérifier les flux et codes de sortie.

**Preuve.** Exécuter le binaire depuis le terminal sur les cas annoncés. Noter la commande, les résultats et les fonctionnalités que cette tranche n’implémente pas encore. Si la compilation est impossible, le lot reste ouvert.

**État.** VALIDE le 2026-12-22. 11 tests de bibliothèque et 10 de l'exécutable réussis sous Windows et sous Linux (V-01). Preuves au [journal](JOURNAL.md), entrée CI-01.

## NOVA-03 | Démonstration reproductible

**But.** Couvrir tout le contrat de NOVA-0 et le présenter dans `README.md`.

1. Terminer les déclarations, les noms et la priorité des opérateurs. Exécuter l’exemple avec 6 tours puis une copie avec 9 tours. Conserver l’original.
2. Couvrir les cas de référence du contrat, les erreurs, les fins de ligne Windows et les débordements. Vérifier le binaire en plus des tests de bibliothèque.
3. Mettre à jour `docs/COMMANDES.md` avec les commandes réellement utilisées. Tester la procédure depuis la racine.

**Preuve.** Résultats réels et contrôles négatifs datés. Une fois la démo réussie, préparer NOVA-04. OS-01 ou EVE-01 peuvent avancer séparément lorsque leurs prérequis sont remplis.

**État.** VALIDE le 2026-12-22. Corpus de 79 cas, bornes, démonstration 42 puis 63, faute située, et 2 000 programmes au hasard comparés au témoin Python : 0 écart (V-02). Preuves au [journal](JOURNAL.md), entrée CI-01.

## OS-01 | Image et plan de démarrage

**But.** Savoir comment le noyau démarre, avec quels outils, et produire une image que l'on peut reconstruire à l'identique.

1. Comparer les façons de démarrer un noyau x86-64 écrit en Rust et retenir celle qui demande le moins de code étranger.
2. Écrire le plan : chaîne de démarrage, trace attendue, arrêt, délai, critères d'échec, outils et leur source.
3. Écrire le noyau minimal, construire l'image deux fois depuis zéro et comparer les empreintes. Contrôler l'image sans la démarrer.

**Preuve.** Deux constructions propres donnent la même empreinte, et le fichier relu dans l'image est identique à celui du compilateur. Le démarrage lui-même relève d'OS-02.

**État.** VALIDE le 2026-12-22. Avec la cible UEFI, deux constructions identiques, sous Windows comme sous Linux. Entre les deux systèmes, 20 octets diffèrent et tous sont expliqués, voir D-016 (V-06). [Plan](DEMARRAGE-OS.md), constructeur `outils/image.py`. Preuves au [journal](JOURNAL.md), entrée CI-01.

## NOVA-04 | Bytecode versionné

**But.** Traduire un programme NOVA en un fichier `.nvc` que l'on peut vérifier sans le source.

1. Écrire le contrat du format avant le code : en-tête, instructions, positions, somme de contrôle, bornes, erreurs. Y placer un exemple calculé à la main.
2. Écrire un second encodeur indépendant en Python et en tirer un corpus de fichiers `.nvc` valides et invalides.
3. Écrire le compilateur en Rust et la commande `nova compile`. Comparer ses octets à ceux du corpus.

**Preuve.** Le compilateur Rust produit exactement les octets attendus pour chaque programme valide, deux compilations donnent le même fichier, et un source refusé ne produit aucun fichier.

**État.** VALIDE le 2026-12-22. Les 36 programmes valides du corpus donnent exactement les octets du témoin Python. Contrat [NVC-1](NVC-1.md) (V-03). Preuves au [journal](JOURNAL.md), entrée CI-01.

## NOVA-05 | Machine virtuelle bornée

**But.** Exécuter un `.nvc` sans le source, sur l'hôte puis dans le noyau.

1. Écrire la VM sans bibliothèque standard, sans allocation et sans code `unsafe`. L'appelant fournit la mémoire et la sortie.
2. Contrôler tout le fichier avant la première instruction. Borner la pile, les variables et le nombre d'étapes.
3. Comparer la VM à l'interpréteur sur le corpus et sur des programmes au hasard, erreurs comprises. Refuser les fichiers tronqués, modifiés ou incohérents.

**Preuve.** Même sortie et même erreur, position comprise, pour les deux moteurs. Aucun fichier invalide n'est exécuté ni ne provoque de panique.

**État.** VALIDE le 2026-12-22. Mêmes résultats que l'interpréteur sur 5 000 programmes, 20 000 fichiers abîmés sans panique, 300 programmes comparés au témoin : 0 écart (V-04). Preuves au [journal](JOURNAL.md), entrée CI-01.

## EVE-01 | Correcteur et candidats contrôlés

**But.** Savoir reconnaître une bonne réponse d'une mauvaise avant de brancher une IA.

1. Décrire quelques exercices : consigne publique, entrées, limites, cas publics et cas réservés. La réponse attendue est calculée sans NOVA.
2. Écrire des candidats à la main, justes et faux, avec leur verdict attendu fixé d'avance.
3. Écrire le correcteur. Il injecte les entrées devant le candidat, l'exécute sans aucun accès au système et motive son verdict.

**Preuve.** Chaque candidat reçoit le verdict prévu : réponse exacte acceptée, constante, source invalide, redéclaration, sortie superflue ou manquante et dépassement de budget refusés. Le message rendu au candidat ne révèle aucun cas réservé. Ce lot ne prouve rien sur une IA.

**État.** VALIDE le 2026-12-22. Les 39 candidats reçoivent le verdict prévu, avec les témoins Python comme avec `nova` (V-05). Ils sont 48 depuis NOVA-1, toujours sans écart. [Contrat](BANC-EVE.md), 6 exercices, correcteur `eve/banc.py`. Aucune IA évaluée. Preuves au [journal](JOURNAL.md), entrée CI-01.

## OS-02 | Premier démarrage vérifié

**But.** Démarrer l'image dans une machine virtuelle neuve et prouver, par sa trace série, que le noyau a pris la main puis s'est arrêté.

1. Écrire un lanceur qui prépare un dossier neuf, borne l'attente et n'arrête que son propre processus. Fixer les verdicts avant de l'écrire.
2. L'éprouver sans QEMU : trace vide, ancienne trace, marqueur répété ou cité, panique, blocage, erreur de lancement.
3. Démarrer les trois images : le noyau, le noyau qui panique et l'image sans noyau.

**Preuve.** Les trois verdicts prévus, obtenus avec QEMU sur des images reconstruites. La trace du noyau est lue dans un fichier que le lanceur n'écrit jamais.

**État.** VALIDE le 2026-12-22. Premier démarrage dans QEMU 8.2.2 en 1,5 seconde. Les trois images donnent les trois verdicts prévus (V-07). QEMU sous Windows reste à essayer sur PC-B. Preuves au [journal](JOURNAL.md), entrée CI-01.

## INT-01 | Le même programme sur le PC et dans le noyau

**But.** Compiler un programme NOVA sur l'hôte, le placer dans l'image et obtenir du noyau le même résultat que sur l'hôte.

1. Lire un fichier `.nvc` du volume avant d'écarter le micrologiciel, puis l'exécuter avec le paquet `nova-vm`, sans le modifier.
2. Écrire dans la trace l'empreinte du programme et son résultat, erreurs comprises. Une ancienne image ou une ancienne trace doit se voir.
3. Enchaîner pour 6 puis 9 tours : compilation, exécution sur l'hôte, image neuve, démarrage, comparaison. Ajouter un programme qui déborde et un fichier abîmé.

**Preuve.** 42 puis 63 affichés par le noyau, sur deux images reconstruites, avec l'empreinte du `.nvc` compilé. Même erreur que sur l'hôte pour les deux autres. Le programme tourne avec les droits du noyau : ce lot ne prouve aucune isolation.

**État.** VALIDE le 2026-12-22. Le noyau affiche 42 puis 63, avec l'empreinte du fichier compilé et le même nombre d'étapes que l'hôte. Même erreur que l'hôte pour le débordement et le fichier abîmé (V-08). Aucune isolation prouvée. Preuves au [journal](JOURNAL.md), entrée CI-01.

## INT-03 | Préparer le passage d'un fragment d'EVE jusqu'au noyau

**But.** Prouver qu'un fragment NOVA proposé par EVE donne le résultat attendu sur le PC et dans ORIGIN OS, pour plusieurs entrées. Ce lot construit le passage, à blanc, avec un fragment écrit à la main. Il ne prouve rien sur une IA : c'est INT-02, qui attend EVE-02.

1. **Lecture.** Un fichier JSON d'échange, traité comme une donnée non fiable. Tout ce qui sort du contrat est refusé avant de lancer quoi que ce soit.
2. **PC.** Pour chaque entrée, un seul source et un seul bytecode. L'oracle, les témoins Python, l'interpréteur et la machine virtuelle doivent s'accorder, coût compris.
3. **Noyau.** Le même bytecode, une image neuve par entrée, et la trace entière comparée.
4. **Rapport.** Un JSON local, sous `target`, avec les empreintes, les limites, le verdict de chaque couche et le premier écart. Deux fragments peuvent y être rapprochés.

**Preuve.** Le témoin de la somme donne 0, 1, 10 et 5050 partout. Un attendu faux, un fragment constant, un autre programme et un coût contradictoire sont remarqués. Une panne de QEMU n'est jamais comptée contre le fragment.

**Fichiers visés.** `outils/epreuve_eve.py`, `docs/EPREUVE-EVE.md`, `.github/workflows/validation.yml`. Rien dans `eve/`, `evolution/` ni `studio/`. Le noyau et le moteur ne changent pas.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°40](https://github.com/spp4tme/ORIGIN/actions/runs/51405456014) : témoin de la somme et plus long fragment admis, sept démarrages dans QEMU, 0 écart. Le témoin déposé par l'autre copie passe aussi, sur PC-B. Aucune génération n'est prouvée. Preuves au [journal](JOURNAL.md), entrées INT-03.

**Ensuite, pour INT-02.** L'autre copie dépose ses exports dans `$HOME\ORIGIN-EVE\target\eve\export` : `reference.json` et `variante.json`, ou `candidat.json`. Les rejouer :

```powershell
py -3 outils/epreuve_eve.py --moteur target/release/nova.exe --export "$HOME\ORIGIN-EVE\target\eve\export\reference.json" "$HOME\ORIGIN-EVE\target\eve\export\variante.json"
```

INT-02 demande en plus une consigne inédite, au moins trois entrées publiques, et un journal de génération avec la même empreinte de fragment.

## NOVA-08 | Proposer le contrat de NOVA-1

**But.** Donner à NOVA de quoi décider et répéter, sans changer un seul programme déjà valide. Le contrat est éprouvé avant d'écrire un moteur.

1. Écrire la proposition : grammaire, types, portée des noms, calculs, erreurs et bornes. Signaler les choix qu'Anthony doit confirmer.
2. Écrire les cas de référence à la main, puis un témoin Python tiré du seul contrat.
3. Rejouer le corpus NOVA-0 et des programmes au hasard avec les deux témoins. Planter des défauts dans le nouveau témoin pour mesurer la qualité du corpus.

**Preuve.** Le témoin donne les résultats écrits d'avance, tout programme NOVA-0 valide garde son résultat, et le corpus remarque chaque défaut planté. Aucun moteur Rust n'est modifié.

**État.** VALIDE le 2026-12-22, voir l'entrée NOVA-08 du [journal](JOURNAL.md). Livrés : [contrat NOVA-1](NOVA-1.md), 198 cas dans `corpus/nova-1`, témoin `outils/temoin_nova1.py`. Anthony a adopté les six points de D-017 le même jour.

## NOVA-09 | Exécuter NOVA-1

**But.** Donner conditions et boucles aux deux moteurs, puis au noyau.

1. Étendre l'analyse et l'interpréteur. Passer les corpus NOVA-0 et NOVA-1.
2. Écrire la version 2 du format `.nvc` : sauts, hauteur de pile contrôlée à chaque arrivée, compte des étapes. Décider du sort des fichiers de version 1.
3. Étendre le compilateur et la machine virtuelle. Comparer les moteurs et le témoin sur des programmes au hasard, boucles sans fin comprises.

**Preuve.** Aucun écart sur les deux corpus pour les deux moteurs, puis un même programme à boucle sur l'hôte et dans le noyau.

**État.** VALIDE le 2026-12-22, [exécution n°7](https://github.com/spp4tme/ORIGIN/actions/runs/51059857398). Livrés : les deux moteurs, le format [NVC-2](NVC-2.md), les témoins `outils/temoin_nova1.py` et `outils/temoin_nvc2.py`, `examples/premiers.nova`. 59 tests, 2 500 programmes comparés aux témoins et neuf programmes dans le noyau, 0 écart. Preuves au [journal](JOURNAL.md), entrées NOVA-09.

## CI-01 | Valider sur GitHub

**But.** Exécuter V-01 à V-08 sur les machines de GitHub, puisque PC-A n'a pas le droit de lancer ce qu'il compile.

1. Faire reconnaître au lanceur le micrologiciel fourni par Ubuntu.
2. Écrire `.github/workflows/validation.yml` avec les commandes de [la validation](VALIDATION_MAISON.md).
3. Lire les résultats, corriger, puis seulement changer le statut des lots concernés.

**Preuve.** Une exécution dont l'adresse est au journal et dont chaque étape donne le résultat attendu. Une exécution avec un défaut doit échouer.

**État.** VALIDE le 2026-12-22. [Exécution n°3](https://github.com/spp4tme/ORIGIN/actions/runs/51049828633) réussie. Une exécution précédente, avec un test en échec, a bien été signalée en échec. Lire un résultat : `py -3 outils/validation.py`. Preuves au [journal](JOURNAL.md), entrée CI-01.

## SYS-04 | Nommer les fautes du processeur

**But.** Le noyau ne traite encore aucune faute du processeur. S'il en commet une, la suite dépend de ce que le micrologiciel a laissé en mémoire : le lanceur verrait un échec, sans sa cause. Le noyau doit nommer la faute, donner son adresse, puis s'arrêter proprement.

1. Fixer d'abord la ligne de trace, par exemple `ORIGIN exception 14 page absente, code 0x2, adresse 0x...`, et le verdict du lanceur. Jouer ce cas avec le faux QEMU.
2. Installer les segments, la table des interruptions et une pile à part pour la faute double. Rust stable n'a pas de fonction d'interruption : les points d'entrée s'écrivent avec `global_asm!`, dans `kernel/src/machine.rs`.
3. Provoquer quatre fautes, une par image : instruction invalide, division par zéro, page absente, pile inutilisable.

**Preuve.** Chaque image donne la faute prévue, par son nom et son numéro, puis une extinction propre. L'image normale et les neuf programmes d'INT-01 ne changent pas.

**État.** VALIDE le 2026-12-22, [exécution n°8](https://github.com/spp4tme/ORIGIN/actions/runs/51066477963). Quatre fautes provoquées, quatre nommées, extinction propre. Les autres images et les neuf programmes d'INT-01 n'ont pas changé. Preuves au [journal](JOURNAL.md), entrées SYS-04.

## EVE-04 | Exercices à conditions et à boucles

**But.** Les six exercices d'EVE-01 se résolvent par un seul calcul. Une IA qui les réussit n'aurait montré ni choix ni répétition.

1. Ajouter des familles : choisir (plus grand de deux nombres, valeur absolue), répéter (somme de 1 à n, factorielle), combiner (compter les multiples, plus grand diviseur commun), répondre par `true` ou `false`.
2. Calculer les réponses sans NOVA. Fixer les étapes accordées d'après une solution écrite à la main, avec une marge écrite dans l'exercice.
3. Écrire les candidats et leur verdict avant de les lancer : juste, borne fausse d'un cran, zéro oublié, boucle sans fin, réponse constante, exemples seulement.

**Preuve.** Verdicts prévus avec les témoins et avec `nova`. Un correcteur volontairement faussé est remarqué.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°27](https://github.com/spp4tme/ORIGIN/actions/runs/51203678564) : 13 exercices, 139 candidats, trois graines, 0 écart avec les deux moteurs. EVE-02 attend le choix d'un modèle par Anthony.

## NOVA-10 | Proposer les fonctions

**But.** Permettre à un programme NOVA de nommer un calcul et de le réutiliser, sans changer un programme déjà valide. `fn` et `return` sont déjà réservés.

1. Écrire le contrat, [NOVA-2](NOVA-2.md). La mission d'Anthony en fixe les grandes lignes : types écrits dans la signature, résultat obligatoire, fonctions placées avant les instructions, ni récursion ni accès aux variables extérieures.
2. Écrire les cas de référence à la main dans `corpus/nova-2/`, puis un témoin tiré du seul contrat, `outils/temoin_nova2.py`.
3. Prévoir la suite dans [NVC-3](NVC-3.md) : appels et retours dans le format, contrôle toujours fait avant l'exécution, pile d'appels bornée.

**Preuve.** La même que pour NOVA-08 : résultats écrits d'avance, anciens programmes inchangés, défauts plantés remarqués. Aucun moteur Rust n'est modifié.

**État.** Validé le 22 décembre 2026 par l'[exécution n°24](https://github.com/spp4tme/ORIGIN/actions/runs/51193295787). Première des quatre étapes de NOVA-06.

## NOVA-11 | Exécuter les fonctions, du PC au noyau

**But.** Le même programme à fonctions donne le même résultat avec `nova run`, avec `nova exec` et dans ORIGIN OS.

1. Témoin du format : `outils/temoin_nvc3.py` et `corpus/nvc-3/`, tirés du seul contrat [NVC-3](NVC-3.md).
2. Analyse, noms, types et interpréteur dans `nova/src/`, face au corpus `nova-2`.
3. Compilateur, contrôle du fichier et machine virtuelle, dans `nova/src/` et `nova-vm/src/`. Un source sans fonction garde ses octets.
4. Exemples, commande, exécuteur, image et noyau. Un programme à fonctions tourne dans QEMU à côté d'un autre.

**Preuve.** Corpus `nova-2` et `nvc-3`, programmes au hasard comparés aux témoins, machine coupée en tranches à chaque étape, neuf programmes INT-01 et un programme à fonctions dans le noyau, puis la CI.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°25](https://github.com/spp4tme/ORIGIN/actions/runs/51200214242) : 125 tests Rust, 28 images, 11 programmes INT-01 dont deux à fonctions, 0 écart. Deuxième des quatre étapes de NOVA-06.

## NOVA-14 | Calculer une fonction depuis le PC

**But.** Réutiliser un calcul NOVA avec d'autres valeurs sans modifier son fichier, sans QEMU ni ORIGIN OS.

1. Écrire le contrat, [APPEL](APPEL.md) : commande, valeurs, codes de retour, réponse pour un autre programme.
2. `nova call` dans `nova/src/`, avec des valeurs typées. Aucun source n'est fabriqué à partir des valeurs reçues.
3. Bibliothèque de calcul d'un déploiement par vagues, `examples/calculs/deploiement.nova`, et sa version à exécuter.
4. `outils/deploiement.py` : calcul indépendant par énumération, au moins 500 cas, puis lecture du JSON par un vrai lecteur.

**Preuve.** Les sept résultats demandés par Anthony, 0 écart avec l'énumération, erreurs distinguées de `false`, coût d'un appel mesuré.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°26](https://github.com/spp4tme/ORIGIN/actions/runs/51202249133) : 619 cas et 2 419 appels comparés, 31 demandes lues en JSON, 0 écart.

## DEMO-01 | Deux démonstrations de cinq minutes

**But.** Montrer ORIGIN à quelqu'un, sans préparation et sans rien perdre d'une fois à l'autre.

1. **Ne rien effacer.** `ORIGIN.cmd --demo` écrit ses programmes dans `target/origin/demo`, où l'on est invité à les modifier. Une relance remettait les originaux. Garder toute copie modifiée et laisser la version d'origine accessible.
2. **Système.** Ouvrir, lancer deux tâches, lire leurs compteurs, provoquer une erreur, arrêter une tâche, vérifier que l'autre continue, éteindre.
3. **Langage.** Déploiement à 4 postes, puis à 5, puis un budget insuffisant et son diagnostic.
4. **Erreurs du lanceur.** Python, Rust, cible UEFI, QEMU et micrologiciel absents : un message distinct pour chacun. Chemins avec espaces et accents.
5. **Mesures.** Valeurs relevées avec leur médiane et leur étendue, ou « non mesuré ».

**Preuve.** Les deux parcours sont rejoués par un outil, tels qu'ils sont écrits dans le document. Une copie modifiée survit à une seconde ouverture, dans un dossier temporaire. L'essai au vrai clavier reste V-09.

**Fichiers visés.** `outils/ouvrir.py`, `docs/DEMOS.md`, `docs/ORIGIN-OS.md`, `ORIGIN.cmd` si un message manque.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°28](https://github.com/spp4tme/ORIGIN/actions/runs/51206506739). [DEMOS](DEMOS.md) et [MESURES](MESURES.md). Rejoué depuis une copie propre du projet, dans un dossier dont le nom contient un espace et des accents.

## NOVA-12 | Textes et tableaux

**But.** Écrire un programme utile à quelqu'un d'autre : des phrases, une série de mesures, un résultat.

1. **Contrat.** [NOVA-3](NOVA-3.md) pour le langage, [NVC-4](NVC-4.md) pour le bytecode, D-033 pour les choix, qui revoit D-019.
2. **Textes**, puis **tableaux**, d'abord dans deux témoins Python et leurs corpus, ensuite dans l'interpréteur, le compilateur et la machine virtuelle.
3. **Noyau.** Les mêmes programmes dans l'exécuteur séparé. Aucun ordre de terminal ne passe par un texte. Aucune case d'un programme fini ne se lit depuis le suivant.
4. **Exemple.** Durées de réponse : pour 12, 19, 17, 40 et 12, minimum 12, maximum 40, moyenne entière 20. Pour un tableau vide, `-1` : une durée n'est jamais négative.

**Preuve.** 0 écart entre témoins, moteurs Rust et noyau. Limite exacte et dépassement d'une unité pour les 256 octets d'un texte et les 1 024 places. Anciens programmes : mêmes octets, mêmes étapes, mêmes erreurs.

**Fichiers.** `docs/NOVA-3.md`, `docs/NVC-4.md`, `outils/temoin_nova3.py`, `outils/temoin_nvc4.py`, `corpus/nova-3/`, `corpus/nvc-4/`, `nova-vm/src`, `nova/src`, `runner/src/lib.rs`, `examples/durees.nova`, `examples/textes.nova`, puis les outils qui emploient les témoins.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°29](https://github.com/spp4tme/ORIGIN/actions/runs/51216989331) : 136 tests Rust, 0 écart entre témoins et moteurs, 28 images et 15 programmes INT-01 dans QEMU. Troisième des quatre étapes de NOVA-06.

## NOVA-13 | Programme en plusieurs fichiers

**But.** Réutiliser des fonctions d'un programme à l'autre sans les recopier.

1. **Contrat.** [NOVA-4](NOVA-4.md) pour le langage, [NVC-5](NVC-5.md) pour le bytecode, D-034 pour les choix. Modules locaux seulement, à partir d'une racine explicite.
2. **Témoins** et corpus, avant les moteurs : imports partagés, doublons, cycles, fichier manquant, majuscules, liens, tailles.
3. **Moteurs.** La bibliothèque suit les imports sans lire elle-même un fichier. La commande `nova` lit les modules. `nova call` ne change pas pour un seul fichier.
4. **Noyau.** Un programme compilé ne contient aucun chemin du PC. Une erreur y nomme le module où elle se produit.
5. **Exemple.** Le déploiement en deux fichiers, un module de calcul et une entrée, comparé à `examples/vagues.nova`.

**Preuve.** Mêmes résultats et mêmes étapes que le programme en un seul fichier. Erreurs dans le bon fichier, à la bonne ligne. Deux constructions depuis deux dossiers différents donnent les mêmes octets. Anciens programmes inchangés.

**Fichiers.** `docs/NOVA-4.md`, `docs/NVC-5.md`, `outils/temoin_nova4.py`, `outils/temoin_nvc5.py`, `corpus/nova-4/`, `corpus/nvc-5/`, `nova/src`, `nova-vm/src`, `examples/planning.nova`, puis les outils qui emploient les témoins.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°30](https://github.com/spp4tme/ORIGIN/actions/runs/51222550021) : 144 tests Rust, 0 écart entre témoins et moteurs, 28 images et 17 programmes INT-01 dans QEMU. Dernière des quatre étapes de NOVA-06.

## NOVA-15 | Vérifier un programme sans l'exécuter

**But.** Savoir si un programme est correct sans le lancer, depuis un terminal ou depuis un éditeur.

1. **Contrat.** [VERIFIER](VERIFIER.md) et D-035 : commande, codes de retour, réponse JSON, positions et leur conversion pour un éditeur.
2. **Commande.** `nova check`, avec l'analyseur de `nova run`. Rien n'est exécuté, rien n'est écrit.
3. **Épreuve.** `outils/diagnostics.py` relit les réponses avec un vrai lecteur JSON : tout le corpus, puis une boucle sans fin, une variable inconnue, une erreur de type, un fichier absent et une erreur dans un module.

**Preuve.** Mêmes codes et mêmes positions que les tables du corpus. La boucle sans fin est acceptée sans tourner. Le texte désigné par une position convertie est bien celui de la faute.

**Fichiers.** `docs/VERIFIER.md`, `nova/src/main.rs`, `nova/src/answer.rs`, `nova/src/project.rs`, `nova/tests/cli.rs`, `outils/diagnostics.py`.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°31](https://github.com/spp4tme/ORIGIN/actions/runs/51282784697) : 146 tests Rust, 622 programmes du corpus et 393 positions relues, 0 écart.

## NOVA-16 | Tester une bibliothèque NOVA

**But.** Savoir en une commande si une bibliothèque donne toujours les bonnes réponses, et quel cas échoue.

1. **Contrat.** [TESTER](TESTER.md) et D-036 : suite, cas, réponses, budget, bornes et codes de retour.
2. **Lecture.** `nova/src/suite.rs`, avec les jetons et l'analyseur de NOVA. Tout est contrôlé avant le premier cas.
3. **Commande.** `nova test`, une ligne par cas, le bilan, puis le premier échec situé dans la suite et dans le source.
4. **Suites.** `examples/calculs/deploiement.test` et `examples/calculs/durees.test`.

**Preuve.** Les deux suites passent. Une attente changée dans une copie donne un échec situé et le code 6. Une suite invalide n'exécute rien et donne le code 2. Les attentes du déploiement sont recalculées sans la formule de la bibliothèque.

**État.** Validé le 23 décembre 2026 sur PC-B et par l'[exécution n°32](https://github.com/spp4tme/ORIGIN/actions/runs/51284518391) : 154 tests Rust, 34 cas dans les deux suites, 1 500 suites abîmées au hasard sans arrêt brutal.

## APP-01 | Simulateur de fenêtre de maintenance

**But.** Savoir, pour plusieurs sites fictifs, si une mise à jour par vagues tient dans son créneau, et combien de postes traiter à la fois.

1. **Règles.** `examples/calculs/maintenance.nova` réutilise `deploiement.nova`. Aucune règle dans l'hôte.
2. **Hôte.** `examples/maintenance/simuler.py` lit un CSV local, appelle `nova call --json`, présente un tableau et exporte un JSON sur demande.
3. **Données.** Trois sites fictifs. Aucun annuaire, aucun réseau, aucun outil d'administration.
4. **Contrat.** [MAINTENANCE](MAINTENANCE.md) : colonnes, unités, hypothèses, codes de retour et export.

**Preuve.** Site de 30 postes, 4 à la fois, 12 minutes par vague, créneau de 90 : 8 vagues, 96 minutes, dépassement de 6, 5 à la fois conseillés. Avec 5 : 72 minutes, marge de 18. Un créneau impossible se distingue d'une ligne mal écrite. Aucun export n'en remplace un autre. Le tout depuis un dossier avec espaces et accents.

**État.** Développé et testé le 23 décembre 2026 sur PC-B : 60 sites au hasard comparés à un calcul indépendant, 15 tableaux mal écrits refusés, 0 écart. Validé par l'[exécution n°33](https://github.com/spp4tme/ORIGIN/actions/runs/51285284584).

## NOVA-17 | Présenter un source NOVA

**But.** Donner la même présentation à tous les sources, sans jamais perdre un commentaire ni changer un résultat.

1. **Contrat.** `docs/PRESENTER.md` et D-037 : retrait, espaces, fins de ligne, commentaires, ce qui n'est jamais touché.
2. **Mise en forme.** À partir des jetons, pas de l'arbre : les commentaires y sont encore. Le fichier n'est jamais réécrit, le résultat va sur la sortie standard.
3. **Commande.** `nova fmt` pour voir le résultat, `nova fmt --check` pour savoir si un source est déjà présenté.

**Preuve.** Sur tout le corpus et tous les exemples : mêmes jetons et mêmes commentaires avant et après, un second passage ne change rien, un source invalide n'est pas touché.

**État.** Développé et testé le 23 décembre 2026 sur PC-B : 160 tests Rust, 696 fichiers du corpus, 17 exemples déjà conformes sans retouche et 300 programmes bousculés, 0 écart. Validé par l'[exécution n°34](https://github.com/spp4tme/ORIGIN/actions/runs/51286394648).

## NOVA-18 | Comparer les deux moteurs

**But.** Savoir en une commande si l'interpréteur et la machine virtuelle font la même chose avec un programme donné, et sinon où ils se séparent.

1. **Commande.** `nova compare`, avec un fichier et un budget. Les deux moteurs reçoivent les mêmes octets, lus une seule fois.
2. **Réponse.** Affichages, étapes et arrêt identiques, ou première différence : numéro de l'affichage, valeurs, endroit de l'arrêt.
3. **Limites.** Rien du noyau n'est reconstruit. Le rapport ne contient aucun chemin complet.

**Preuve.** Le programme qui affiche 42, une interruption par budget avec sa sortie partielle, et une différence fabriquée dans un test.

**État.** Développé et testé le 23 décembre 2026 sur PC-B : 165 tests Rust, dont tout le corpus avec cinq budgets, étapes comprises. Six sortes de différences fabriquées sont montrées. Validé par l'[exécution n°35](https://github.com/spp4tme/ORIGIN/actions/runs/51287683146).

## DEMO-02 | Dossier de démonstration Windows

**But.** Montrer NOVA sur un PC Windows sans connexion, ni Rust, ni projet, à partir d'un seul dossier.

1. **Recette.** `outils/dossier.py` construit `target/demonstration` : `nova.exe`, sources, données fictives, guide de cinq minutes. Rien de tout cela n'est versionné ni publié.
2. **Dépendances.** Le premier calcul ne demande que `nova.exe` et un fichier. Le simulateur demande Python, et le guide le dit.
3. **Contenu.** Seulement des fichiers du projet. Aucun binaire tiers, aucun modèle, aucun micrologiciel, aucun chemin personnel.

**Preuve.** Le dossier, copié dans un autre emplacement avec espaces et accents, rejoue chaque commande de son guide avec la réponse annoncée.

**État.** Développé et testé le 23 décembre 2026 sur PC-B : 14 fichiers, 856 Kio, 7 commandes du guide et 3 changements joués dans une copie, 0 écart. `nova.exe` n'y demande que Windows. Validé par l'[exécution n°36](https://github.com/spp4tme/ORIGIN/actions/runs/51288446602).

## NOVA-06 | Bilan du langage

**But.** Constater qu'un programme NOVA peut nommer ses calculs, ranger des données, se répartir en plusieurs fichiers, et que sa mémoire suit des règles écrites.

- **Fonctions.** Contrat [NOVA-2](NOVA-2.md), D-031. Prouvées par NOVA-10 et NOVA-11, exécutions n°24 et n°25.
- **Types composés**, textes et tableaux. Contrat [NOVA-3](NOVA-3.md), D-033. Prouvés par NOVA-12, exécution n°29.
- **Modules.** Contrat [NOVA-4](NOVA-4.md), D-034. Prouvés par NOVA-13, exécution n°30.
- **Mémoire.** Règles dans [NOVA-3](NOVA-3.md) et [SEPARATION](SEPARATION.md) : 1 024 places, réservées avant l'exécution. Limite exacte et dépassement d'une unité éprouvés par NOVA-12. Aucune case d'un programme fini ne se lit depuis le suivant.

Les quatre contrats sont suivis par l'interpréteur, la machine virtuelle du PC et celle d'ORIGIN OS. Chacun a son témoin indépendant et son corpus, 622 programmes en tout. Un programme valide d'une version garde son résultat, ses étapes et ses octets dans les suivantes.

**Ce que NOVA ne sait pas faire.**

- Assembler ou découper un texte, en lire un caractère, convertir un nombre en texte.
- Rendre un tableau, en changer la longueur, regrouper des valeurs de types différents (`struct`), répéter avec `for`, appeler une fonction depuis elle-même.
- Lire une entrée ou un fichier. Un programme ne connaît que ses propres valeurs, ou celles données à `nova call`.
- Dépasser 65 536 octets de source et 1 024 places.

**Prochain jalon.** NOVA-07 demande du code machine, puis un compilateur écrit en NOVA. La seconde moitié n'est pas à portée : un compilateur lit des caractères et produit des octets, ce que NOVA ne sait pas faire. Le contrat à écrire avant est donc celui des textes que l'on parcourt et que l'on construit. NOVA-07 reste en `ATTENTE`, ces choix demandent l'avis d'Anthony.

**État.** Validé le 23 décembre 2026, par ses quatre étapes.

## SYS-05 | Interruptions et horloge

**But.** Que le matériel puisse interrompre le noyau, et que le noyau connaisse le temps qui passe.

1. Régler le contrôleur d'interruptions et une horloge à 100 tops par seconde. Une interruption imprévue ne bloque pas le noyau.
2. Laisser la machine virtuelle NOVA avancer par tranches, sans perdre son état, pour rendre la main entre deux.
3. Arrêter une boucle sans fin après un temps fixé, et non plus seulement après un nombre d'étapes.

**Preuve.** Le nombre de tops en une seconde est comparé à l'horloge interne du PC, une autre source de temps. Un programme découpé en tranches donne le même résultat et le même nombre d'étapes que d'un seul trait.

**Piste.** Contrôleur 8259 déplacé sur les vecteurs 32 à 47, horloge 8254 à 100 Hz, table portée à 48 entrées dans `processor.rs`. Laisser passer le 8259 dans le contrôleur local : LINT0 en mode ExtINT, son minuteur masqué, d'après l'adresse lue dans le registre 0x1B. Essais `horloge` (tops entre deux secondes de l'horloge CMOS, 90 à 110 admis) et `temps` (`while true {}` arrêté après 2 secondes).

**État.** VALIDE le 2026-12-22, [exécution n°10](https://github.com/spp4tme/ORIGIN/actions/runs/51075190741) et PC-A. 100 tops par seconde face à l'horloge du calendrier, interruption imprévue sans effet, boucle sans fin arrêtée après 2 secondes, mêmes résultats par tranches que d'un trait. Preuves au [journal](JOURNAL.md), entrées SYS-05.

## SYS-06 | Gestion de la mémoire

**But.** Que le noyau distribue lui-même la mémoire libre, et qu'une erreur ne puisse pas abîmer son propre code.

1. Tirer les pages libres de la carte du micrologiciel, les prêter et les reprendre. La logique est à part, sans matériel, et s'éprouve sur le PC.
2. Installer des tables de pages : le code du noyau ne s'écrit pas, ses données ne s'exécutent pas, l'adresse zéro n'existe pas.
3. Donner au noyau sa propre pile, avec une page interdite en dessous.

**Preuve.** Toute la mémoire est prêtée, remplie, relue puis rendue, sans qu'une page soit donnée deux fois. Écrire dans le code, lire l'adresse zéro et épuiser la pile donnent chacun la faute prévue.

**Piste.** Une liste de plages libres plutôt qu'une carte de bits, dans un nouveau paquet `system`, sans matériel ni `unsafe`, testé par `cargo test`. N'employer que la mémoire de type 7 : la pile et les tables du micrologiciel sont dans le type 4. Laisser exécutable le code de type 5, dont `ResetSystem` a besoin.

**État.** VALIDE le 2026-12-22, [exécution n°12](https://github.com/spp4tme/ORIGIN/actions/runs/51078784027) et PC-A. Toute la mémoire libre se prête et se rend, chaque accès interdit donne la faute prévue, et la pile épuisée est reconnue. Preuves au [journal](JOURNAL.md), entrées SYS-06.

## SYS-09 | Écran graphique

**But.** Écrire du texte lisible sur l'écran que prépare le micrologiciel, sans perdre la trace série.

1. Demander au micrologiciel l'adresse et la forme de l'écran avant de l'écarter. Sans écran, le noyau continue comme avant.
2. Dessiner une police propre au projet, avec les accents français.
3. Écrire, passer à la ligne, faire défiler, effacer.

**Preuve.** Une capture faite par QEMU est relue caractère par caractère, puis comparée au pixel près à une image dessinée par un témoin Python.

**Piste.** Protocole GOP par `LocateProtocol`, à l'octet 0x140 des services de démarrage. Garder la résolution du micrologiciel, 1280 x 800 sous QEMU. Police tracée par un script Python, puis rangée dans le dépôt. Capture avec la commande QMP `screendump`.

**État.** VALIDE le 2026-12-22, [exécution n°13](https://github.com/spp4tme/ORIGIN/actions/runs/51079856464) et PC-A. L'écran de 1280 x 800 est identique point par point au dessin du témoin, sur les deux systèmes. Preuves au [journal](JOURNAL.md), entrées SYS-09.

## SYS-10 | Écran de démarrage

**But.** Montrer le logo ORIGIN pendant que le système se prépare, avec l'avancement réel de cette préparation.

1. Dessiner le logo pour le projet.
2. L'afficher avec le nom, la version et les étapes franchies, puis laisser la place au terminal.

**Preuve.** Capture de QEMU identique au dessin attendu, à chaque étape. La touche qui passe l'écran sans attendre est reportée à SYS-11, où le clavier arrive.

**État.** VALIDE le 2026-12-22, [exécution n°14](https://github.com/spp4tme/ORIGIN/actions/runs/51081925297) et PC-A. Captures identiques au dessin attendu, à chaque étape et sur les deux systèmes. Preuves au [journal](JOURNAL.md), entrée SYS-10.

## SYS-11 | Clavier

**But.** Reconnaître chaque touche, avec la disposition française.

1. Régler le contrôleur du clavier et recevoir ses codes par interruption.
2. Traduire les codes en caractères et en touches spéciales : majuscules, verrouillage, AltGr, flèches, pavé numérique. Cette traduction s'éprouve sur le PC.
3. Passer l'écran de démarrage d'une touche.

**Preuve.** QEMU appuie sur les touches, le noyau écrit dans la trace ce qu'il a compris.

**Piste.** Contrôleur 8042, interruption 1, codes du jeu 1. Touches envoyées par QEMU avec la commande QMP `send-key`.

**État.** VALIDE le 2026-12-22, [exécution n°15](https://github.com/spp4tme/ORIGIN/actions/runs/51083662290) et PC-A. Le noyau nomme les 313 touches pressées par QEMU, et une touche abrège l'écran de démarrage. Preuves au [journal](JOURNAL.md), entrée SYS-11.

## SYS-12 | Terminal interactif

**But.** Un système qui reste allumé et répond à ce qu'on lui tape.

1. Modifier la ligne en cours : effacer, se déplacer, retrouver les commandes précédentes.
2. Répondre à `help`, `clear`, `version`, `memory`, `uptime`, `reboot` et `shutdown`.
3. Choisir ce mode par un fichier de l'image (D-020). Sans ce fichier, la validation automatique se déroule comme avant.

**Preuve.** QEMU tape chaque commande. L'écran capturé et la trace montrent la réponse prévue, `reboot` redémarre la machine et `shutdown` l'éteint.

**État.** VALIDE le 2026-12-22, [exécution n°16](https://github.com/spp4tme/ORIGIN/actions/runs/51086416308) et PC-A. Session complète, dix-huit captures identiques, redémarrage et extinction compris. Une panne reste lisible à l'écran. Preuves au [journal](JOURNAL.md), entrée SYS-12.

## SYS-13 | Programmes NOVA depuis le terminal

**But.** Lancer un programme NOVA par son nom et voir ses résultats à l'écran.

1. Lire les programmes de l'image avant d'écarter le micrologiciel, puis les lister.
2. En lancer un, afficher ses valeurs ou son erreur, revenir au terminal. Une touche interrompt un programme trop long.

**Preuve.** Même résultat que `nova exec` pour chaque programme. Une boucle sans fin est interrompue et le terminal répond encore.

**Piste.** Avancer par `Machine::advance` et lire le clavier entre deux tranches : aucune limite d'étapes n'est alors nécessaire.

**État.** VALIDE le 2026-12-22, [exécution n°17](https://github.com/spp4tme/ORIGIN/actions/runs/51089146114) et PC-A. Neuf programmes lancés dans QEMU, dont deux sans fin interrompus, même résultat que le témoin NVC-2. Preuves au [journal](JOURNAL.md), entrée SYS-13.

## SYS-14 | Démarrer sous Windows

**But.** Un double-clic construit l'image et ouvre ORIGIN OS dans une fenêtre.

1. Vérifier les outils nécessaires et dire précisément ce qui manque. Rien n'est installé sans accord.
2. Traduire les programmes NOVA du dossier `examples`, construire l'image, ouvrir QEMU.

**Preuve.** Le lanceur ouvre ORIGIN OS avec QEMU pour Windows. Chaque outil absent donne un message utile.

**Piste.** Un fichier `ORIGIN.cmd` à la racine, qui appelle un outil Python. QEMU avec `-device VGA`, sans `-no-reboot`.

**État.** VALIDE le 2026-12-22, [exécution n°19](https://github.com/spp4tme/ORIGIN/actions/runs/51091815505) et PC-A. `ORIGIN.cmd` ouvre ORIGIN OS dans une fenêtre, programmes et touches vérifiés. Reste à Anthony une session tapée sur un vrai clavier, fiche V-09. Preuves au [journal](JOURNAL.md), entrée SYS-14.

## SYS-07 | Plusieurs programmes à la fois

**But.** Faire tourner plusieurs programmes NOVA ensemble. L'erreur de l'un n'arrête que le sien.

1. Une machine NOVA par programme, avancée tour à tour par tranches. Le terminal répond pendant ce temps.
2. Lancer un programme sans l'attendre, montrer ceux qui tournent, en arrêter un. Sa sortie dit de qui elle vient.

**Preuve.** Un calcul finit avec le résultat de `nova exec` pendant que deux boucles sans fin tournent. Une division par zéro n'arrête que son programme. Le terminal reste utilisable et la mémoire revient.

**Fait.** Politique de partage et numéros dans `system/src/tasks.rs`, commandes `start`, `jobs` et `stop`, machines NOVA dans des pages prêtées (`kernel/src/jobs.rs`), décision D-029. Avant cela, deux défauts des outils corrigés : programmes de même nom, image sans programme.

**Où est la preuve.**

- Chaque tâche a son tour, attente bornée à sept tours : `system/tests/tasks.rs`, modèle naïf et pire cas.
- Un numéro ne sert qu'une fois, saturation comprise : même fichier, et `taches.img`.
- Un programme découpé en tranches de 1 à 100 000 étapes donne le même résultat que d'une traite : `nova/tests/machine.rs`, `system/tests/tasks.rs`.
- `somme`, `division` et un bavard justes à côté de deux boucles, écran et curseur compris : `taches.img`, avec `outils/taches.py`.
- Mémoire rendue, refus sans dégât quand elle manque : `etroit.img`.
- Le témoin ne se laisse pas tromper : `py -3 outils/taches.py`, vingt-quatre défauts.

**Pas démontré.** Aucune isolation par le processeur : c'est SYS-08. Au vrai clavier : fiche V-09, NON TESTÉ.

**État.** VALIDE le 2026-12-22, [exécution n°21](https://github.com/spp4tme/ORIGIN/actions/runs/51173220024) et PC-B. Preuves au [journal](JOURNAL.md), entrées SYS-07.

## SYS-08 | Programmes sans les droits du noyau

**But.** Le processeur lui-même empêche un programme de toucher au noyau ou à un autre programme. Le contrat est [SEPARATION](SEPARATION.md).

1. **Sur le PC.** Droit « utilisateur » dans les tables de pages, tables d'une tâche à côté de celles du noyau, lecture du fichier de l'exécuteur, demandes et refus. Chacun comparé à un modèle naïf.
2. **Première tâche au niveau 3.** Un programme de sonde lit son propre niveau de privilège et revient au noyau.
3. **NOVA au niveau 3.** `run`, `start` et la validation automatique passent par l'exécuteur. Le noyau ne lit plus de bytecode.
4. **Plusieurs tâches.** Les démonstrations de SYS-07 rejouées, lecture et écriture croisées refusées.
5. **Fautes.** Chaque faute d'une sonde n'arrête que la sonde. Celles du noyau gardent leur diagnostic.
6. **Nettoyage.** Pages, numéros et registres repris après chaque fin, aucun reste chez la tâche suivante. Consommation comparée au repos et en charge.

**Preuve.** Une image dont l'exécuteur est remplacé par une sonde hostile. Pendant chaque tentative, un calcul témoin continue jusqu'à son résultat et le terminal répond. QEMU, interrogé de l'extérieur, confirme le niveau 3 et les pages accessibles.

**État.** VALIDE le 2026-12-22, [exécution n°23](https://github.com/spp4tme/ORIGIN/actions/runs/51190449844) et PC-B. Preuves au [journal](JOURNAL.md), entrées SYS-08.

## SYS-01 | Les fondations ensemble

**But.** Montrer dans une seule session que temps, mémoire, tâches, fautes et séparation tiennent en même temps, et pas seulement chacun dans son essai.

1. Compléter l'image `voisines` : une division par zéro à côté des fautes, l'horloge du noyau comparée à celle du PC du début à la fin.
2. Relier chaque propriété à cette session et à son essai propre, dans [le plan du noyau](DEMARRAGE-OS.md).

**Preuve.** `py -3 outils/demarrer.py --demarrer voisines` : 0 écart, puis toutes les images par la CI.

**Pas démontré.** Fichiers modifiables, second cœur, vrai clavier (V-09).

**État.** VALIDE le 2026-12-22, [exécution n°23](https://github.com/spp4tme/ORIGIN/actions/runs/51190449844) et PC-B. Preuves au [journal](JOURNAL.md), entrées SYS-01.
