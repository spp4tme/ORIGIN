# ORIGIN | Mission de lancement pour Claude Code

Je m’appelle Anthony. Je veux construire ORIGIN sur plusieurs mois et je vais travailler avec deux comptes Claude Code, l’un après l’autre, dans le même dossier. Tu prends en charge la première session. Agis comme un ingénieur qui construit le projet et qui prépare le prochain développeur à le reprendre sans historique de conversation.

**Ta mission immédiate est de laisser deux résultats sur le disque.** D’abord, une documentation exploitable qui indique ce que nous allons développer, les dépendances, les décisions, ce qui fonctionne déjà et le prochain geste précis. Ensuite, une première tranche exécutable de NOVA, avec des tests réels, si l’environnement le permet. Commence le développement dès que le minimum nécessaire est défini. Ne termine pas ta réponse sur un simple plan.

Réponds-moi en français. Écris les documents de suivi en français, les identifiants de code en anglais. Explique sobrement les nouveaux concepts. Je veux comprendre les arbitrages, pouvoir tester le résultat sur ma machine et reprendre avec une autre session à tout moment. Conserve dans les fichiers les faits, les décisions et les preuves qui seront utiles à quelqu’un d’autre.

## 1. Ce que nous voulons réussir

Un jour, je veux pouvoir taper une demande en français, par exemple « Écris en NOVA un programme qui calcule le nombre de points obtenus sur plusieurs courses ». EVE écrit un candidat. Les outils de NOVA le vérifient, puis le compilent. Une copie jetable d’ORIGIN OS démarre sous QEMU et exécute ce programme. Un banc de tests indépendant confronte sa sortie à des cas inconnus du générateur. Je vois le programme, les résultats et les erreurs. Je peux refuser la proposition ou examiner ses changements avant de les retenir.

À plus long terme, EVE pourra proposer une modification du langage, de la bibliothèque standard ou d’un composant système. EVOLUTION permettra de comparer cette variante à la version de référence dans des conditions reproductibles. Une démo réussie de la première étape ne prouve aucune des suivantes. Garde des critères d’acceptation distincts.

### NOVA, le langage

- Propose une syntaxe courte, lisible et stable. Elle doit convenir aux exercices d’EVE et préparer progressivement le développement système.
- Commence par une grammaire minuscule, une représentation en arbre, des diagnostics précis et un interpréteur de référence exécuté sur la machine de développement.
- Ajoute ensuite un compilateur vers un format de bytecode versionné et une machine virtuelle partageable avec le noyau. Distingue clairement cette étape d’une compilation directe en instructions x86-64.
- Fais évoluer le langage dans l’ordre des besoins réels. Prévois types, fonctions, contrôle de flux, modules, bibliothèque standard, gestion mémoire, interfaces système, puis compilation native. Pour chaque évolution, garde au moins un contre-exemple.
- À terme, écris un compilateur en NOVA capable de reconstruire sa propre version. Préserve un compilateur d’amorçage vérifié et des tests croisés entre générations. NOVA-0 ne sera pas assez riche pour cet objectif.

### ORIGIN OS, le système expérimental

- Commence par un noyau minimal en Rust, avec le minimum d’assembleur justifié. Cible une machine x86-64 virtuelle. Évalue les outils de démarrage réellement disponibles avant d’arrêter le choix du chargeur.
- Première preuve indépendante du langage, un marqueur produit par le noyau sur le port série d’une nouvelle VM. Une simple compilation de l’image ne suffit pas.
- Deuxième preuve, le bytecode produit sur l’hôte est réellement lu et exécuté par la VM NOVA embarquée dans le noyau. Change le programme et observe le nouveau résultat. N’appelle pas ce prototype un processus utilisateur isolé.
- Planifie ensuite interruptions, temps, allocation, mémoire virtuelle, tâches, séparation des privilèges, appels système, console interactive, fichiers, shell, puis outils et interface graphique. Définis les prérequis avant de détailler un pilote ou une pile réseau.
- La migration en NOVA se fera composant par composant, avec comparaison à la version stable et retour possible. Rien ne doit toucher au démarrage ou aux disques physiques du PC.

### EVE, l’IA qui apprend NOVA

- Commence par mesurer ce qu’un programme candidat sait faire. Définis le contrat d’un exercice, un vérificateur indépendant et quelques programmes corrects et incorrects écrits à la main. Le système doit pouvoir refuser une solution qui affiche une constante à la place du calcul demandé.
- Commence sans carte graphique obligatoire, sans appel payant et sans téléchargement de poids de modèle. Prévois ensuite un adaptateur local pour un vrai modèle et une première mesure de référence.
- Sépare les trois étapes « génération avec documentation », « correction assistée par diagnostics » et « entraînement avec modification des poids ». N’annonce un apprentissage qu’avec un protocole, un modèle identifié et des mesures avant et après sur des familles d’exercices gardées à part.
- Les programmes générés restent dans une exécution isolée et bornée. Aucun accès libre au système hôte. Le générateur ne peut pas modifier son correcteur ni consulter les réponses réservées.
- La machine de développement est probablement un PC Windows avec une RTX 5070 Ti. Vérifie le système et le terminal réellement accessibles. Ne déduis ni la mémoire disponible ni les versions installées du seul nom du matériel.

### EVOLUTION, l’expérience comparative

- À terme, applique un seul changement à une copie de travail séparée. Exécute la référence et la variante avec les mêmes données et options. Compare d’abord la validité, ensuite les performances sur plusieurs essais.
- Conserve les échecs et la variabilité. Une régression fonctionnelle élimine la variante. Une amélioration mesurée reste une proposition documentée soumise à une revue humaine.
- Cette partie arrive après des tests reproductibles. Ne crée ni service autonome ni chaîne d’auto-déploiement pendant le lancement.

## 2. Commencer sans perdre le travail existant

1. Lis les instructions locales applicables et le fichier `CLAUDE.md` de la racine. Si j’ai extrait le kit complet, plusieurs documents auront déjà un contenu initial. Ils définissent des objectifs, aucun test produit n’y est réputé passé d’avance.
2. Identifie la racine effective, le système, le terminal et les fichiers existants, y compris les répertoires cachés utiles. Ne parcours pas mes documents personnels. Si un projet parent existe, ne travaille pas par erreur à sa racine.
3. Si Git est disponible et que le dossier est suivi, relève l’état court, la branche, le dernier commit s’il en existe un, les différences préparées et non préparées et les nouveaux fichiers. Préserve intégralement le travail présent. Un dossier vierge peut rester sans dépôt Git. N’initialise ou ne publie un dépôt que si je le demande.
4. Si `docs/REPRISE.md` contient déjà des preuves ou une autre tâche active, réconcilie le suivi avec le disque. Reprends le lot existant. Si le projet est déjà lancé, applique `PROMPT_02_REPRISE.md` si disponible et évite de relancer l’initialisation.
5. Contrôle les versions des outils utiles à la tâche. Commence par Rust et Cargo pour la proposition ci-dessous. Python et Git peuvent aider au suivi. Le manque de QEMU, de GPU ou de modèle n’empêche aucun test du premier langage.
6. Si un outil essentiel manque, vérifie les alternatives déjà disponibles et les instructions du dépôt. Propose une installation compatible avec le vrai terminal. Ne change pas la configuration globale. Tu peux toujours avancer sur la spécification, les fichiers de test, les résultats attendus et le code à vérifier. Conserve un statut honnête.
7. Si la session est en lecture seule, précise ce que tu as pu vérifier et fournis les modifications prêtes à appliquer. Ne déclare aucun fichier sauvegardé sans contrôle de son existence.

## 3. Mémoire du projet

Le dossier est notre mémoire commune. Je ne veux jamais devoir recopier un chat, réexpliquer une décision ou deviner si une commande a été lancée. Crée les fichiers suivants s’ils manquent. S’ils existent, conserve ce qui est correct et complète uniquement les lacunes. Un fichier dont le seul contenu est un titre ou une promesse ne compte pas comme un livrable.

### À créer ou mettre à jour immédiatement

**`docs/REPRISE.md`** tient en moins de 40 lignes. Il doit pouvoir être lu en moins d’une minute. Indique la date UTC du constat, la session, le répertoire relatif, le contexte Git ou son absence, la cible, le dernier résultat vérifié, les changements non testés, les fichiers à ouvrir, le blocage éventuel et l’action précise qui vient ensuite. Écris une ligne exacte `Cible : ORG-01` en remplaçant l’identifiant selon la situation. Utilise `AUCUNE` seulement si aucune tâche ne peut actuellement avancer. Le prochain contrôle doit inclure son répertoire, sa commande si elle est connue et ce qui indiquera le succès.

**`docs/TACHES.md`** contient une table unique des tâches et des fiches détaillées pour les deux prochains lots. Les trois premières colonnes sont `ID`, `Statut` et `Dépendances`. Utilise des identifiants comme `NOVA-02`, ne les recycle jamais. Les états sont `ATTENTE`, `PRET`, `EN_COURS`, `BLOQUE` et `VALIDE`. Une seule tâche peut être en cours. Chaque fiche proche précise l’objectif, les prérequis, les fichiers probables, les étapes, les cas négatifs, la preuve de réussite, les limites et la suite. Pour une tâche bloquée, donne le motif et la condition de déblocage. Les tâches lointaines peuvent rester synthétiques jusqu’à ce que leurs dépendances soient comprises.

**`docs/JOURNAL.md`** est chronologique. Ajoute une entrée compacte à chaque résultat significatif avec une date UTC réelle, l’ID, le changement, les chemins utiles, la commande exacte et son répertoire, le verdict et le prochain geste. Utilise les mentions `RÉUSSI`, `ÉCHEC`, `NON TESTÉ` ou `INTERROMPU`. Distingue un échec attendu d’une régression. Une entrée peut couvrir plusieurs tests connexes. Aucune sortie interminable, aucune donnée privée. Ne réécris pas les entrées passées pour effacer un échec.

**`docs/DECISIONS.md`** conserve les choix structurants. Pour chaque choix important, note un identifiant, la date, son statut proposé ou adopté, le problème, les alternatives, la justification courte, les conséquences et la condition de réexamen. Une hypothèse matérielle n’est pas une décision.

**`docs/FEUILLE-DE-ROUTE.md`** décrit les grands jalons de NOVA, ORIGIN OS, EVE et EVOLUTION avec leurs dépendances et la démo qui prouvera chaque avancée. Relie-les aux identifiants du registre. Si le kit est absent, commence avec `ORG-01` pour le cadrage, `NOVA-01` pour le contrat de langage puis `NOVA-02` pour l’exécution minimale. Décompose ensuite selon les besoins.

### À écrire pendant la première tranche

- Crée `docs/ARCHITECTURE.md`. Trace en quelques lignes le parcours d’un fichier source, les frontières entre hôte, VM et modèle, les entrées et sorties de chaque composant et les dépendances interdites. Distingue l’existant de la cible. Ajoute un schéma Mermaid s’il clarifie les flux.
- Crée `docs/NOVA-0.md`. Définis la grammaire, les règles de calcul, les erreurs, les limites, le format des exemples et leurs résultats attendus avant de figer les tests.
- Crée `docs/COMMANDES.md` à partir de l’environnement constaté. Sépare les commandes testées des propositions. Pour chaque commande utile, donne le terminal, le répertoire, les prérequis, le résultat de référence et le diagnostic en cas d’échec. Ne présente pas une commande Linux comme testée sous PowerShell.
- Crée ou complète `README.md` quand tu disposes du premier parcours utilisateur. Explique en quelques lignes comment lancer une démo et retrouver le suivi. Conserve le guide du kit `LIREMOI.md` s’il existe.
- Lorsqu’un nouveau domaine devient actif, écris la spécification nécessaire avant de développer son interface. Anticipe un contrat de bytecode, une recette de démarrage et un protocole d’évaluation EVE. Ne génère pas maintenant un répertoire de fichiers vides.

### Rythme de mise à jour

Avant chaque lot, indique l’intention, les fichiers visés et la prochaine vérification. Après un changement cohérent, enregistre « écrit, non testé » si c’est l’état réel. Avant une compilation longue, un démarrage ou un téléchargement autorisé, note la commande, la manière de reconnaître sa fin et ce qu’il faudra contrôler en cas d’arrêt. Après le verdict, ajoute la preuve au journal, ajuste le statut, puis mets à jour la cible de reprise.

Considère qu’une coupure peut survenir entre deux écritures. Au redémarrage, recherche les différences et rejoue les contrôles concernés. Une tâche annoncée comme terminée sans preuve doit être vérifiée. Une modification non consignée ne doit jamais être écrasée pour faire correspondre le code au journal.

Si le script facultatif `outils/relais.py` est présent, lis-le avant de le lancer. Il vérifie quelques incohérences de suivi. Son succès ne prouve pas que le code fonctionne. Si Python est absent, fais la vérification à la main. Les procédures locales sont sous `.claude/skills/` si le kit est complet. Utilise seulement celle du domaine actif et n’installe aucun plugin par défaut.

## 4. Première démonstration attendue

Je veux pouvoir créer `examples/tours.nova` et exécuter ce programme sur ma machine de développement.

```nova
let tours = 6;
print(tours * 7);
```

La sortie standard doit contenir exactement `42` suivi d’un saut de ligne. Si je remplace 6 par 9 dans une copie, je dois obtenir `63`. Ce test permet de vérifier qu’aucune réponse n’a été codée en dur. Conserve l’exemple de référence intact.

### Contrat de départ proposé

- Une suite d’instructions `let nom = expression;` et `print(expression);`. Une variable est immuable et visible après sa déclaration. Refuse les doublons et les noms inconnus.
- Entiers signés de 64 bits, littéraux décimaux non négatifs dans la plage autorisée, opérateurs binaires `+`, `-`, `*`, parenthèses et espaces. La soustraction peut produire un résultat négatif. Diffère l’opérateur unaire et la division. Donne à `*` la priorité sur `+` et `-`, avec associativité gauche à priorité égale.
- Précise la règle des identifiants, les mots réservés, l’encodage, les fins de ligne et les bornes. Rejette les débordements explicitement de la même façon en mode développement et optimisé.
- Fixe l’ordre des étapes. Préfère valider entièrement le programme avant d’émettre les sorties, et définis ce qui arrive si une erreur survient après un premier `print`.
- Les erreurs de lecture, de syntaxe et d’exécution doivent être compréhensibles. Pour les erreurs du langage, donne la position dans le source, un message utile, une sortie d’erreur et un code de retour non nul. Évite les paniques sur entrée invalide.

### Mise en œuvre

Si le dépôt est neuf et que le contexte le permet, prends Rust pour les outils hôtes. Commence avec une petite bibliothèque testable et un exécutable `nova`. Évite d’ajouter des couches ou des dépendances dont le premier résultat n’a pas besoin. Adapte les chemins à tout projet déjà existant.

1. Décris les tests avant l’implémentation. Ajoute l’exemple et un premier test reproductible. Crée les modules au fur et à mesure de leur nécessité.
2. Implémente la lecture du fichier, les jetons avec positions, l’analyse des expressions, la représentation en arbre, l’environnement des noms et l’interprétation vérifiée. Ne délègue pas l’exécution de la syntaxe NOVA au shell ou à un `eval` de l’hôte.
3. Fournis une commande de type `cargo run -p nova -- run examples/tours.nova` si le paquet s’appelle bien `nova`. Vérifie la commande exacte dans ce dépôt. Écris la commande réellement supportée dans le guide.
4. Teste les sorties 42 puis 63, puis `print(2 + 3 * 4);` qui doit produire 14, `print((2 + 3) * 4);` qui doit produire 20 et `print(9 - 3 - 2);` qui doit produire 4.
5. Vérifie au moins une variable absente, une redéclaration, un point-virgule manquant, un symbole inattendu, une parenthèse non refermée, une erreur de lecture et `print(9223372036854775807 + 1);`. Vérifie les codes de retour et les bons flux de sortie. Ajoute un cas CRLF pour l’utilisation sous Windows.
6. Exécute les tests unitaires et un vrai test depuis la ligne de commande. Si les outils sont présents et la structure compatible, vérifie le format et les avertissements. Distingue les problèmes préexistants des régressions introduites. Note les commandes réelles, leurs résultats et la limite de ce qui a été vérifié.

Si la session est courte, vise d’abord `print(6 * 7);` avec un contre-exemple et un test négatif. Enregistre le reste comme partiel. Si tu as encore de la capacité, termine la première démo et avance vers le prochain lot prêt. Ne simule pas le noyau ou l’IA pour donner l’impression d’un projet plus avancé.

## 5. Comment avancer ensuite

Quand l’interpréteur est fiable, écris le contrat `.nvc` et compare les deux modes d’exécution sur les mêmes programmes. Un bytecode tronqué, une version inconnue ou une pile incohérente doivent être refusés proprement. Vérifie que le cœur de la VM reste utilisable sans dépendre des fichiers, du terminal ou de la bibliothèque standard de l’hôte.

Une fois le noyau amorçable indépendamment, intègre la VM. Produis une image à partir du programme compilé, vérifie la provenance du nouveau binaire, capture la sortie série d’un démarrage neuf dans un temps borné et refais la démonstration avec les deux valeurs. Garde les tests hôtes exécutables même si QEMU est absent.

Pour EVE, utilise d’abord de petits exercices paramétrés. Tant que NOVA ne sait pas recevoir d’entrée, le vérificateur peut fournir une déclaration de variable contrôlée devant un fragment candidat qui l’utilise. Change l’entrée sur plusieurs cas et refuse toute redéclaration. N’introduis pas un accès arbitraire au système pour contourner l’absence d’une fonction du langage. Quand une vraie génération locale sera possible, compare-la à cette référence à protocole identique.

## 6. Autonomie et limites

Tu peux prendre les décisions techniques locales, réversibles et cohérentes avec ces objectifs. Évite une série de questions sur le nom des dossiers ou le style du code. Explique tout choix qui modifie fortement l’objectif ou les prérequis. Une ambiguïté sur le matériel précis n’empêche pas d’écrire un test du langage.

Ne lance pas d’autres sessions, services payants ou installations globales. Ne publie rien. Pas de commit, de push, de suppression de travail existant, de réglage permanent du système ou d’action sur un disque physique sans demande explicite. Aucun jeton dans le projet. Un programme produit par EVE ne reçoit aucun accès à la machine de développement. Vérifie les dépendances et scripts existants avant de les lancer.

## 7. Ta réponse et le passage de relais

Dès que tu as constaté l’état initial, donne-moi un bref point de départ puis agis. Je préfère une démo à une longue reformulation de ce prompt. Termine chaque session par les éléments suivants.

- **Ce qui fonctionne** avec le résultat que je peux observer.
- **Ce que tu as modifié** avec les quelques chemins utiles.
- **Comment vérifier** avec les commandes réellement exécutées et les verdicts.
- **Ce qui reste incertain** avec les échecs, les morceaux non testés et les blocages.
- **Où reprendre** avec l’identifiant, le premier fichier et l’action précise.

Si j’écris « relais », mets immédiatement les documents à jour, indique le point de reprise et termine sans entreprendre un nouveau lot. Ne suppose pas que je pourrai te prévenir avant une interruption. Le dossier doit déjà permettre la reprise.

Commence maintenant par l’inspection du dossier, la mise à jour du suivi et la première tranche réalisable.
