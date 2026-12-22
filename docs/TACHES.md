# ORIGIN | Registre des tâches

Les trois premières colonnes sont utilisées par l’outil facultatif de suivi. Séparer plusieurs dépendances par une virgule. Garder les identifiants stables, même si les priorités changent. La cible actuelle figure dans [la reprise](REPRISE.md). Les preuves datées sont dans [le journal](JOURNAL.md).

| ID | Statut | Dépendances | Résultat à démontrer | Développé | Compilé | Statique | Testé |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ORG-01 | VALIDE | - | Environnement identifié, suivi opérationnel et architecture initiale | oui | - | oui | - |
| CI-01 | EN_COURS | ORG-01 | Validations V-01 à V-08 exécutées par les machines de GitHub | non | - | non | non |
| NOVA-01 | VALIDE | ORG-01 | Grammaire et exemples de référence de NOVA-0 | oui | - | oui | oui |
| NOVA-02 | A_VALIDER | NOVA-01 | Premier calcul depuis un vrai fichier, erreurs comprises | oui | oui | oui | non |
| NOVA-03 | A_VALIDER | NOVA-02 | Démo tours, tests positifs et négatifs, guide vérifié | oui | oui | oui | non |
| NOVA-04 | A_VALIDER | NOVA-03 | Format .nvc versionné et compilation reproductible | oui | oui | oui | partiel |
| NOVA-05 | A_VALIDER | NOVA-04 | Machine virtuelle bornée et comparaison à la référence | oui | oui | oui | non |
| OS-01 | A_VALIDER | ORG-01 | Image x86-64 reproductible et plan de démarrage | oui | partiel | oui | partiel |
| OS-02 | A_VALIDER | OS-01 | Nouveau démarrage QEMU et trace série vérifiée | oui | partiel | oui | partiel |
| INT-01 | A_VALIDER | OS-02, NOVA-05 | Même calcul sur l’hôte et le noyau pour deux programmes | oui | partiel | oui | partiel |
| EVE-01 | A_VALIDER | NOVA-03 | Correcteur indépendant évalué sur des candidats contrôlés | oui | - | oui | partiel |
| EVE-02 | ATTENTE | EVE-01, NOVA-05 | Première génération locale isolée et résultats de référence | non | non | non | non |
| EVE-03 | ATTENTE | EVE-02 | Expérience d’adaptation avec comparaison indépendante | non | non | non | non |
| INT-02 | ATTENTE | INT-01, EVE-02 | Candidat réellement généré puis exécuté et contrôlé dans la VM | non | non | non | non |
| NOVA-08 | VALIDE | NOVA-01 | Proposition de contrat NOVA-1 (types, conditions, boucles) éprouvée par un témoin | oui | - | oui | oui |
| NOVA-09 | ATTENTE | NOVA-08, NOVA-05 | Interpréteur, compilateur, format et machine virtuelle pour NOVA-1 | non | non | non | non |
| NOVA-06 | ATTENTE | NOVA-09 | Fonctions, types composés, modules et mémoire, à décomposer | non | non | non | non |
| NOVA-07 | ATTENTE | NOVA-06 | Compilation native et reconstruction du compilateur en NOVA | non | non | non | non |
| SYS-01 | ATTENTE | OS-02 | Temps, mémoire, tâches et isolation à décomposer | non | non | non | non |
| SYS-02 | ATTENTE | SYS-01, INT-01 | Console, fichiers, shell et programmes utilisateurs | non | non | non | non |
| SYS-03 | ATTENTE | SYS-02, NOVA-07 | Migration vérifiée d’un premier composant en NOVA | non | non | non | non |
| EVO-01 | ATTENTE | INT-02 | Comparaison reproductible d’une variante à la référence | non | non | non | non |

## Comment tenir ce registre

- `ATTENTE` correspond à un lot futur ou dépendant d’un autre résultat. `PRET` signifie que les prérequis sont satisfaits et que le lot est suffisamment défini.
- `A_VALIDER` signifie « en attente de validation à domicile » : le lot est écrit, compilé et vérifié statiquement, mais ses tests n'ont pas été exécutés. On peut développer la suite dessus. Il ne compte jamais comme réussi. Les commandes à lancer sont dans [la validation à domicile](VALIDATION_MAISON.md).
- `EN_COURS` identifie le seul lot actif. `BLOQUE` demande un motif et une condition de déblocage dans la fiche. Les travaux indépendants peuvent avancer.
- Les quatre dernières colonnes disent ce qui est acquis. **Développé** : le code ou le document est écrit. **Compilé** : `cargo build` et `cargo test --no-run` réussissent. **Statique** : format conforme, Clippy sans avertissement, relecture face au contrat. **Testé** : le comportement a été observé en exécutant le lot. `partiel` renvoie à la fiche, `-` veut dire sans objet.
- Pour passer à `VALIDE`, relier la fiche à une entrée datée du journal et montrer que tous ses critères sont satisfaits. Si le comportement régresse, rouvrir le lot concerné et signaler les preuves en aval à recontrôler.
- En fin de lot, préparer la prochaine fiche, sélectionner la prochaine tâche prête et actualiser la cible. Si une tâche est trop grosse, créer des sous-tâches avec de nouveaux ID et ajuster les dépendances.
- Conserver une fiche courte par lot proche. Pour les lots éloignés, détailler le contrat et la preuve avant de les activer.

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

**État.** A_VALIDER le 2026-12-22. Code dans `crates/nova`, compilé et vérifié statiquement. Aucun test exécuté : PC-A bloque les exécutables fraîchement compilés. À lancer : V-01 de la [validation à domicile](VALIDATION_MAISON.md).

## NOVA-03 | Démonstration reproductible

**But.** Couvrir tout le contrat de NOVA-0 et le présenter dans `README.md`.

1. Terminer les déclarations, les noms et la priorité des opérateurs. Exécuter l’exemple avec 6 tours puis une copie avec 9 tours. Conserver l’original.
2. Couvrir les cas de référence du contrat, les erreurs, les fins de ligne Windows et les débordements. Vérifier le binaire en plus des tests de bibliothèque.
3. Mettre à jour `docs/COMMANDES.md` avec les commandes réellement utilisées. Tester la procédure depuis la racine.

**Preuve.** Résultats réels et contrôles négatifs datés. Une fois la démo réussie, préparer NOVA-04. OS-01 ou EVE-01 peuvent avancer séparément lorsque leurs prérequis sont remplis.

**État.** A_VALIDER le 2026-12-22. Déclarations, noms, priorités et diagnostics dans `crates/nova`. Corpus, bornes et commande couverts par 18 tests compilés, `README.md` écrit. Aucun test exécuté. À lancer : V-02 de la [validation à domicile](VALIDATION_MAISON.md).

## OS-01 | Image et plan de démarrage

**But.** Savoir comment le noyau démarre, avec quels outils, et produire une image que l'on peut reconstruire à l'identique.

1. Comparer les façons de démarrer un noyau x86-64 écrit en Rust et retenir celle qui demande le moins de code étranger.
2. Écrire le plan : chaîne de démarrage, trace attendue, arrêt, délai, critères d'échec, outils et leur source.
3. Écrire le noyau minimal, construire l'image deux fois depuis zéro et comparer les empreintes. Contrôler l'image sans la démarrer.

**Preuve.** Deux constructions propres donnent la même empreinte, et le fichier relu dans l'image est identique à celui du compilateur. Le démarrage lui-même relève d'OS-02.

**État.** A_VALIDER le 2026-12-22. Livrés : [plan](DEMARRAGE-OS.md), noyau minimal dans `kernel/`, constructeur et lecteur d'image `outils/image.py`. Testé sur PC-A avec le noyau de contrôle (D-014) : deux constructions identiques, la seconde depuis une copie des sources rangée ailleurs (D-016), et fichier relu identique. Non fait : la même épreuve avec la cible UEFI, absente de PC-A. À lancer : V-06 de la [validation à domicile](VALIDATION_MAISON.md). D-010 reste proposée jusque-là.

## NOVA-04 | Bytecode versionné

**But.** Traduire un programme NOVA en un fichier `.nvc` que l'on peut vérifier sans le source.

1. Écrire le contrat du format avant le code : en-tête, instructions, positions, somme de contrôle, bornes, erreurs. Y placer un exemple calculé à la main.
2. Écrire un second encodeur indépendant en Python et en tirer un corpus de fichiers `.nvc` valides et invalides.
3. Écrire le compilateur en Rust et la commande `nova compile`. Comparer ses octets à ceux du corpus.

**Preuve.** Le compilateur Rust produit exactement les octets attendus pour chaque programme valide, deux compilations donnent le même fichier, et un source refusé ne produit aucun fichier.

**État.** A_VALIDER le 2026-12-22. Testé sur PC-A : le contrat [NVC-1](NVC-1.md), son exemple et le corpus, par le témoin Python `outils/temoin_nvc.py`. Compilé et vérifié statiquement, jamais exécuté : le paquet `crates/nova-vm` (format), le compilateur et `nova compile`. À lancer : V-03 de la [validation à domicile](VALIDATION_MAISON.md).

## NOVA-05 | Machine virtuelle bornée

**But.** Exécuter un `.nvc` sans le source, sur l'hôte puis dans le noyau.

1. Écrire la VM sans bibliothèque standard, sans allocation et sans code `unsafe`. L'appelant fournit la mémoire et la sortie.
2. Contrôler tout le fichier avant la première instruction. Borner la pile, les variables et le nombre d'étapes.
3. Comparer la VM à l'interpréteur sur le corpus et sur des programmes au hasard, erreurs comprises. Refuser les fichiers tronqués, modifiés ou incohérents.

**Preuve.** Même sortie et même erreur, position comprise, pour les deux moteurs. Aucun fichier invalide n'est exécuté ni ne provoque de panique.

**État.** A_VALIDER le 2026-12-22. Contrôle du fichier, machine et commandes `nova exec` et `nova dump` dans `crates/nova-vm` et `crates/nova`. Sans `unsafe`, sans allocation, sans bibliothèque standard. 14 tests compilés, aucun exécuté. À lancer : V-04 de la [validation à domicile](VALIDATION_MAISON.md).

## EVE-01 | Correcteur et candidats contrôlés

**But.** Savoir reconnaître une bonne réponse d'une mauvaise avant de brancher une IA.

1. Décrire quelques exercices : consigne publique, entrées, limites, cas publics et cas réservés. La réponse attendue est calculée sans NOVA.
2. Écrire des candidats à la main, justes et faux, avec leur verdict attendu fixé d'avance.
3. Écrire le correcteur. Il injecte les entrées devant le candidat, l'exécute sans aucun accès au système et motive son verdict.

**Preuve.** Chaque candidat reçoit le verdict prévu : réponse exacte acceptée, constante, source invalide, redéclaration, sortie superflue ou manquante et dépassement de budget refusés. Le message rendu au candidat ne révèle aucun cas réservé. Ce lot ne prouve rien sur une IA.

**État.** A_VALIDER le 2026-12-22. Livrés : [contrat](BANC-EVE.md), 6 exercices, 35 candidats écrits à la main et 4 aux limites, correcteur `eve/banc.py`. Testé sur PC-A avec les témoins Python : tous les verdicts prévus, message identique quels que soient les cas réservés. Pas encore testé avec `nova` : V-05 de la [validation à domicile](VALIDATION_MAISON.md). Le lot repose aussi sur NOVA-03, non validé.

## OS-02 | Premier démarrage vérifié

**But.** Démarrer l'image dans une machine virtuelle neuve et prouver, par sa trace série, que le noyau a pris la main puis s'est arrêté.

1. Écrire un lanceur qui prépare un dossier neuf, borne l'attente et n'arrête que son propre processus. Fixer les verdicts avant de l'écrire.
2. L'éprouver sans QEMU : trace vide, ancienne trace, marqueur répété ou cité, panique, blocage, erreur de lancement.
3. Démarrer les trois images : le noyau, le noyau qui panique et l'image sans noyau.

**Preuve.** Les trois verdicts prévus, obtenus avec QEMU sur des images reconstruites. La trace du noyau est lue dans un fichier que le lanceur n'écrit jamais.

**État.** A_VALIDER le 2026-12-22. Lanceur `outils/demarrer.py` écrit et testé sur PC-A avec de faux QEMU : 18 situations, les cinq verdicts observés. Le noyau est celui d'OS-01. Aucun démarrage réel : QEMU et la cible UEFI manquent sur PC-A. À lancer : V-07 de la [validation à domicile](VALIDATION_MAISON.md).

## INT-01 | Le même programme sur le PC et dans le noyau

**But.** Compiler un programme NOVA sur l'hôte, le placer dans l'image et obtenir du noyau le même résultat que sur l'hôte.

1. Lire un fichier `.nvc` du volume avant d'écarter le micrologiciel, puis l'exécuter avec le paquet `crates/nova-vm`, sans le modifier.
2. Écrire dans la trace l'empreinte du programme et son résultat, erreurs comprises. Une ancienne image ou une ancienne trace doit se voir.
3. Enchaîner pour 6 puis 9 tours : compilation, exécution sur l'hôte, image neuve, démarrage, comparaison. Ajouter un programme qui déborde et un fichier abîmé.

**Preuve.** 42 puis 63 affichés par le noyau, sur deux images reconstruites, avec l'empreinte du `.nvc` compilé. Même erreur que sur l'hôte pour les deux autres. Le programme tourne avec les droits du noyau : ce lot ne prouve aucune isolation.

**État.** A_VALIDER le 2026-12-22. Lecture et exécution d'un `.nvc` dans `kernel/`, épreuve complète `outils/integration.py`. Compilé et contrôlé avec le noyau de contrôle (D-014). L'enchaînement est testé sur PC-A avec un noyau témoin en Python : 4 programmes, et 9 défauts plantés tous reconnus. Le vrai noyau n'a rien exécuté. À lancer : V-08 de la [validation à domicile](VALIDATION_MAISON.md).

## NOVA-08 | Proposer le contrat de NOVA-1

**But.** Donner à NOVA de quoi décider et répéter, sans changer un seul programme déjà valide. Le contrat est éprouvé avant d'écrire un moteur.

1. Écrire la proposition : grammaire, types, portée des noms, calculs, erreurs et bornes. Signaler les choix qu'Anthony doit confirmer.
2. Écrire les cas de référence à la main, puis un témoin Python tiré du seul contrat.
3. Rejouer le corpus NOVA-0 et des programmes au hasard avec les deux témoins. Planter des défauts dans le nouveau témoin pour mesurer la qualité du corpus.

**Preuve.** Le témoin donne les résultats écrits d'avance, tout programme NOVA-0 valide garde son résultat, et le corpus remarque chaque défaut planté. Aucun moteur Rust n'est modifié.

**État.** VALIDE le 2026-12-22 comme proposition éprouvée, voir l'entrée NOVA-08 du [journal](JOURNAL.md). Livrés : [proposition NOVA-1](NOVA-1.md), 198 cas dans `corpus/nova-1`, témoin `outils/temoin_nova1.py`. Le contrat lui-même attend l'accord d'Anthony (D-017).

## NOVA-09 | Exécuter NOVA-1

**But.** Donner conditions et boucles aux deux moteurs, puis au noyau.

1. Étendre l'analyse et l'interpréteur. Passer les corpus NOVA-0 et NOVA-1.
2. Écrire la version 2 du format `.nvc` : sauts, hauteur de pile contrôlée à chaque arrivée, compte des étapes. Décider du sort des fichiers de version 1.
3. Étendre le compilateur et la machine virtuelle. Comparer les moteurs et le témoin sur des programmes au hasard, boucles sans fin comprises.

**Preuve.** Aucun écart sur les deux corpus pour les deux moteurs, puis un même programme à boucle sur l'hôte et dans le noyau.

**État.** ATTENTE. Demande l'accord d'Anthony sur D-017 et la validation de NOVA-02 à NOVA-05.

## CI-01 | Valider sur GitHub

**But.** Exécuter V-01 à V-08 sur les machines de GitHub, puisque PC-A n'a pas le droit de lancer ce qu'il compile.

1. Faire reconnaître au lanceur le micrologiciel fourni par Ubuntu.
2. Écrire `.github/workflows/validation.yml` avec les commandes de [la validation](VALIDATION_MAISON.md).
3. Lire les résultats, corriger, puis seulement changer le statut des lots concernés.

**Preuve.** Une exécution dont l'adresse est au journal et dont chaque étape donne le résultat attendu. Une exécution avec un défaut doit échouer.
