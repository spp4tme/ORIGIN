# ORIGIN | Registre des tâches

Les trois premières colonnes sont utilisées par l’outil facultatif de suivi. Séparer plusieurs dépendances par une virgule. Garder les identifiants stables, même si les priorités changent. La cible actuelle figure dans [la reprise](REPRISE.md). Les preuves datées sont dans [le journal](JOURNAL.md).

| ID | Statut | Dépendances | Résultat à démontrer | Développé | Compilé | Statique | Testé |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ORG-01 | VALIDE | - | Environnement identifié, suivi opérationnel et architecture initiale | oui | - | oui | - |
| CI-01 | VALIDE | ORG-01 | Validations V-01 à V-08 exécutées par les machines de GitHub | oui | - | oui | oui |
| NOVA-01 | VALIDE | ORG-01 | Grammaire et exemples de référence de NOVA-0 | oui | - | oui | oui |
| NOVA-02 | VALIDE | NOVA-01 | Premier calcul depuis un vrai fichier, erreurs comprises | oui | oui | oui | oui |
| NOVA-03 | VALIDE | NOVA-02 | Démo tours, tests positifs et négatifs, guide vérifié | oui | oui | oui | oui |
| NOVA-04 | VALIDE | NOVA-03 | Format .nvc versionné et compilation reproductible | oui | oui | oui | oui |
| NOVA-05 | VALIDE | NOVA-04 | Machine virtuelle bornée et comparaison à la référence | oui | oui | oui | oui |
| OS-01 | VALIDE | ORG-01 | Image x86-64 reproductible et plan de démarrage | oui | oui | oui | oui |
| OS-02 | VALIDE | OS-01 | Nouveau démarrage QEMU et trace série vérifiée | oui | oui | oui | oui |
| INT-01 | VALIDE | OS-02, NOVA-05 | Même calcul sur l’hôte et le noyau pour deux programmes | oui | oui | oui | oui |
| EVE-01 | VALIDE | NOVA-03 | Correcteur indépendant évalué sur des candidats contrôlés | oui | - | oui | oui |
| EVE-04 | PRET | EVE-01, NOVA-09 | Exercices à conditions et à boucles, avec candidats de contrôle | non | - | non | non |
| EVE-02 | ATTENTE | EVE-04, NOVA-05 | Première génération locale isolée et résultats de référence | non | non | non | non |
| EVE-03 | ATTENTE | EVE-02 | Expérience d’adaptation avec comparaison indépendante | non | non | non | non |
| INT-02 | ATTENTE | INT-01, EVE-02 | Candidat réellement généré puis exécuté et contrôlé dans la VM | non | non | non | non |
| NOVA-08 | VALIDE | NOVA-01 | Proposition de contrat NOVA-1 (types, conditions, boucles) éprouvée par un témoin | oui | - | oui | oui |
| NOVA-09 | VALIDE | NOVA-08, NOVA-05 | Interpréteur, compilateur, format et machine virtuelle pour NOVA-1 | oui | oui | oui | oui |
| NOVA-10 | PRET | NOVA-09 | Proposition de contrat pour les fonctions, éprouvée par un témoin | non | - | non | non |
| NOVA-11 | ATTENTE | NOVA-10 | Fonctions dans les deux moteurs, le format et le noyau | non | non | non | non |
| NOVA-12 | ATTENTE | NOVA-11 | Textes et tableaux, avec leur mémoire | non | non | non | non |
| NOVA-13 | ATTENTE | NOVA-12 | Programme en plusieurs fichiers | non | non | non | non |
| NOVA-06 | ATTENTE | NOVA-13 | Fonctions, types composés, modules et mémoire : réunit NOVA-10 à NOVA-13 | non | non | non | non |
| NOVA-07 | ATTENTE | NOVA-06 | Compilation native et reconstruction du compilateur en NOVA | non | non | non | non |
| SYS-04 | PRET | INT-01 | Fautes du processeur nommées dans la trace, puis arrêt propre | non | non | non | non |
| SYS-05 | ATTENTE | SYS-04 | Horloge par interruptions, programme arrêté après un temps fixé | non | non | non | non |
| SYS-06 | ATTENTE | SYS-04 | Pages de mémoire distribuées et rendues, tables de pages du noyau | non | non | non | non |
| SYS-07 | ATTENTE | SYS-05, SYS-06 | Plusieurs programmes NOVA à la fois, une erreur n'arrête que le sien | non | non | non | non |
| SYS-08 | ATTENTE | SYS-07 | Programmes sans les droits du noyau, appels système contrôlés | non | non | non | non |
| SYS-01 | ATTENTE | SYS-08 | Temps, mémoire, tâches et isolation : réunit SYS-04 à SYS-08 | non | non | non | non |
| SYS-02 | ATTENTE | SYS-01, INT-01 | Console, fichiers, shell et programmes utilisateurs | non | non | non | non |
| SYS-03 | ATTENTE | SYS-02, NOVA-07 | Migration vérifiée d’un premier composant en NOVA | non | non | non | non |
| EVO-01 | ATTENTE | INT-02 | Comparaison reproductible d’une variante à la référence | non | non | non | non |

## Comment tenir ce registre

- `ATTENTE` correspond à un lot futur ou dépendant d’un autre résultat. `PRET` signifie que les prérequis sont satisfaits et que le lot est suffisamment défini.
- `A_VALIDER` signifie que le lot est écrit, compilé et vérifié statiquement, mais que le résultat de ses tests n'a pas encore été lu. GitHub les exécute à chaque envoi (D-018). On peut développer la suite dessus. Il ne compte jamais comme réussi.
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

1. Lire un fichier `.nvc` du volume avant d'écarter le micrologiciel, puis l'exécuter avec le paquet `crates/nova-vm`, sans le modifier.
2. Écrire dans la trace l'empreinte du programme et son résultat, erreurs comprises. Une ancienne image ou une ancienne trace doit se voir.
3. Enchaîner pour 6 puis 9 tours : compilation, exécution sur l'hôte, image neuve, démarrage, comparaison. Ajouter un programme qui déborde et un fichier abîmé.

**Preuve.** 42 puis 63 affichés par le noyau, sur deux images reconstruites, avec l'empreinte du `.nvc` compilé. Même erreur que sur l'hôte pour les deux autres. Le programme tourne avec les droits du noyau : ce lot ne prouve aucune isolation.

**État.** VALIDE le 2026-12-22. Le noyau affiche 42 puis 63, avec l'empreinte du fichier compilé et le même nombre d'étapes que l'hôte. Même erreur que l'hôte pour le débordement et le fichier abîmé (V-08). Aucune isolation prouvée. Preuves au [journal](JOURNAL.md), entrée CI-01.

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

**État.** PRET. Première des cinq étapes de SYS-01. L'horloge, la mémoire et les tâches ont besoin d'elle.

## EVE-04 | Exercices à conditions et à boucles

**But.** Les six exercices d'EVE-01 se résolvent par un seul calcul. Une IA qui les réussit n'aurait montré ni choix ni répétition.

1. Ajouter des familles : choisir (plus grand de deux nombres, valeur absolue), répéter (somme de 1 à n, factorielle), combiner (compter les multiples, plus grand diviseur commun), répondre par `true` ou `false`.
2. Calculer les réponses sans NOVA. Fixer les étapes accordées d'après une solution écrite à la main, avec une marge écrite dans l'exercice.
3. Écrire les candidats et leur verdict avant de les lancer : juste, borne fausse d'un cran, zéro oublié, boucle sans fin, réponse constante, exemples seulement.

**Preuve.** Verdicts prévus avec les témoins et avec `nova`. Un correcteur volontairement faussé est remarqué.

**État.** PRET. Utile avant EVE-02, pour que la première mesure d'un modèle ait un sens. Peut s'éprouver sur PC-A.

## NOVA-10 | Proposer les fonctions

**But.** Permettre à un programme NOVA de nommer un calcul et de le réutiliser, sans changer un programme déjà valide. `fn` et `return` sont déjà réservés.

1. Écrire la proposition et signaler les choix d'Anthony : types écrits ou devinés, fonction sans résultat, ordre des déclarations, récursion et profondeur maximale, accès aux variables extérieures.
2. Écrire les cas de référence à la main, puis un témoin tiré du seul contrat.
3. Prévoir la suite : appels et retours dans le format, contrôle toujours fait avant l'exécution, pile d'appels bornée.

**Preuve.** La même que pour NOVA-08 : résultats écrits d'avance, anciens programmes inchangés, défauts plantés remarqués. Aucun moteur Rust n'est modifié.

**État.** PRET. Première des quatre étapes de NOVA-06.
