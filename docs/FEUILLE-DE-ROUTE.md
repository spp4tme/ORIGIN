# ORIGIN | Les démonstrations qui guideront le projet

Les étapes décrivent les résultats recherchés. Les statuts sont dans [le registre](TACHES.md). Les décisions évoluent dans [le relevé technique](DECISIONS.md).

## 1. Un programme qui calcule sur le PC

**ORG-01 et NOVA-01 à NOVA-03.** Un fichier NOVA est lu par la commande locale. Pour 6 tours à 7 points, le programme affiche 42. Sur une copie modifiée à 9 tours, il affiche 63. Une variable absente déclenche un diagnostic localisé. Le lecteur peut relancer cette démo à partir du guide.

**Avancement** au 2026-12-22. Acquis. Langage NOVA-0 complet, testé sous Windows et sous Linux (NOVA-01 à NOVA-03).

## 2. Un programme qui voyage entre deux environnements

**NOVA-04 et NOVA-05.** Le compilateur hôte produit un fichier `.nvc`. Un second moteur interprète ses instructions sans relire le source. Comparer les résultats à ceux de l’interpréteur de référence. Refuser les fichiers tronqués ou incompatibles. Le cœur d’exécution doit pouvoir fonctionner sur la cible sans système hôte.

**OS-01 et OS-02.** En parallèle dans la feuille de route, le noyau démarre sous QEMU et écrit un marqueur sur la sortie série. Un test borne l’attente, détecte un échec et ferme uniquement la VM qu’il a lancée. Il est possible de développer cette partie quand les outils de virtualisation sont disponibles.

**INT-01.** Intégrer le bytecode à l’image. Pour chacun des deux programmes, reconstruire l’image, démarrer une VM neuve et vérifier la ligne de sortie du noyau. Contrôler qu’une image ou une sortie obsolète ne peut pas faire passer le test. La première intégration s’exécute dans le noyau, sans prétendre fournir une isolation utilisateur.

**Avancement** au 2026-12-22. Acquis. Le même fichier `.nvc` donne le même résultat sur le PC et dans le noyau, démarré par QEMU sous Linux (NOVA-04, NOVA-05, OS-01, OS-02, INT-01). QEMU pour Windows donne le même résultat.

## 3. Une IA dont on peut évaluer les propositions

**EVE-01.** Préparer des exercices et un correcteur indépendants. Pour chaque candidat, changer les entrées en conservant le même code. Le correcteur accepte les solutions exactes et refuse les réponses constantes, les programmes invalides, les sorties superflues et les dépassements de budget.

**EVE-02 et EVE-03.** Après contrôle de l’isolation, connecter un modèle disponible localement, mesurer une référence et archiver les erreurs par famille. Séparer exercices de développement et évaluation réservée. Si les données et le matériel le permettent, comparer une adaptation des poids à la référence, avec les mêmes budgets et consignes. Un gain n’est jamais garanti.

**INT-02.** Donner à EVE une consigne inédite. Compiler le candidat sur l’hôte, le lancer dans une copie jetable du système et vérifier automatiquement plusieurs entrées. Conserver une trace de la provenance du candidat, des critères et des résultats.

**Avancement** au 2026-12-23. Correcteur testé avec le vrai moteur (EVE-01). Treize exercices, dont sept à conditions et à boucles (EVE-04). Le passage d'un fragment jusqu'au noyau est prêt, essayé avec un fragment écrit à la main (INT-03). Aucune génération n'est encore prouvée : INT-02 attend EVE-02.

## 4. Du prototype au système utilisable

**SYS-04 à SYS-06, les fondations.** Nommer les fautes du processeur, recevoir les interruptions et mesurer le temps, distribuer la mémoire et protéger celle du noyau.

**SYS-09 à SYS-14, un système interactif.** Écrire sur l'écran graphique, montrer le logo ORIGIN, lire le clavier, ouvrir un terminal qui reste ouvert, y lancer des programmes NOVA, puis démarrer le tout d'un double-clic sous Windows. Le mode de validation automatique ne change pas : l'image choisit le mode, le noyau est le même.

**SYS-07, SYS-08 puis SYS-02, un vrai système.** Faire tourner plusieurs programmes, puis leur retirer les droits du noyau. Démontrer qu’une tâche en erreur ne fait pas tomber les autres. Ensuite seulement, étendre les appels système, les fichiers et le shell. Garder une image stable pour les régressions.

**NOVA-08 et NOVA-09.** Ajouter les conditions, les boucles et les variables modifiables, d'abord dans un contrat éprouvé, puis dans les moteurs et le noyau.

**NOVA-06 et NOVA-07.** Spécifier les fonctions, les types composés, les modules et la mémoire, dans cet ordre (NOVA-10 à NOVA-13). Observer leur comportement dans plusieurs moteurs. Puis introduire une cible native et reconstruire une version du compilateur en NOVA avec une chaîne d’amorçage vérifiable. Archiver les écarts et conserver une voie de reconstruction sur l’hôte.

**SYS-03.** Migrer un premier composant non critique vers NOVA et comparer son comportement avec la version de référence. Étudier l’IDE, le bureau, le réseau et les autres architectures au rythme des besoins démontrés.

**Avancement** au 2026-12-23. Conditions, boucles, variables modifiables, fonctions, textes, tableaux et programmes en plusieurs fichiers acquis, dans les deux moteurs et dans le noyau (NOVA-08 à NOVA-13). Les fondations et le système interactif sont écrits : fautes, interruptions, horloge, mémoire, écran, logo, clavier, terminal, programmes NOVA et lanceur Windows (SYS-04 à SYS-06, SYS-09 à SYS-14). Le noyau fait tourner plusieurs programmes à la fois (SYS-07), chacun séparé du reste par le processeur (SYS-08). Il ne sait pas écrire de fichier.

Le langage a aussi ses outils : calculer une fonction depuis le PC, vérifier sans exécuter, lancer une suite de cas, présenter un source et comparer les deux moteurs (NOVA-14 à NOVA-18). Une première application s'en sert, un simulateur de fenêtre de maintenance (APP-01), et un dossier permet de montrer NOVA sur un PC sans rien installer (DEMO-02).

## 5. Comparer les évolutions du système

**EVO-01.** EVE propose une modification ciblée dans une copie isolée. EVOLUTION relance la référence et la variante avec les mêmes scénarios. Montrer les régressions, la dispersion et les coûts. Garder la référence intacte et permettre à Anthony de relire puis accepter ou rejeter la proposition.

## Lorsque le temps est limité

Conserver en priorité le premier parcours reproductible. Écrire un test ciblé et laisser sa commande dans le point de reprise apporte davantage à la session suivante qu’une longue description d’un composant futur.
