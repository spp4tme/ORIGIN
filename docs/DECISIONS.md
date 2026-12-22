# ORIGIN | Décisions techniques

Les pistes suivantes sont des propositions de départ. Le premier développeur doit les confronter au projet présent. Une décision adoptée comporte la date UTC, son statut, le problème, l’option retenue, l’alternative écartée, les conséquences et la condition de réexamen. Une décision remplacée pointe vers celle qui lui succède.

## D-001 | Proposé | Un interpréteur de référence en Rust

Une sémantique observable sur l’hôte permettra de déboguer les programmes avant le démarrage du noyau. Alternative étudiée, compiler directement en code machine. Le coût de l’approche proposée est de maintenir des tests de concordance avec les futurs moteurs. Réévaluer si le dépôt possède déjà un moteur fonctionnel.

## D-002 | Proposé | Un bytecode commun à l’hôte et au noyau

Compiler sur l’hôte permet de limiter le travail du premier noyau. Un format versionné et vérifié exige un décodeur, des erreurs définies et des tests de données invalides. Alternative possible, intégrer directement l’analyseur au noyau. Réexaminer lorsque NOVA dispose de fonctions et d’un modèle mémoire.

## D-003 | Proposé | Un noyau x86-64 testé dans QEMU

Capturer une sortie série sur une machine virtuelle jetable permet de répéter le démarrage. La prise en charge d’un ordinateur réel reste à démontrer ultérieurement. Choisir et documenter le chargeur et la méthode de création d’image lors du premier lot OS.

## D-004 | Proposé | Un correcteur EVE avant le premier modèle

Un jeu de cas contrôlés doit pouvoir détecter une réponse constante et toute régression du langage. Le premier banc de test pourra être réalisé sans modèle. Une expérience ultérieure comparera des versions identifiées sur des familles d’exercices tenues à part.

## D-005 | Proposé | Un seul développeur actif

Les deux comptes travaillent successivement dans le même dossier. Un seul point de reprise suffit dans cette configuration. Si le travail devient parallèle, il faudra séparer les espaces de travail et organiser l’intégration avant de modifier cette convention.
