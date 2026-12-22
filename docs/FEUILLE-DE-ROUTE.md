# ORIGIN | Les démonstrations qui guideront le projet

Les étapes décrivent les résultats recherchés. Les statuts sont dans [le registre](TACHES.md). Les décisions évoluent dans [le relevé technique](DECISIONS.md).

## 1. Un programme qui calcule sur le PC

**ORG-01 et NOVA-01 à NOVA-03.** Un fichier NOVA est lu par la commande locale. Pour 6 tours à 7 points, le programme affiche 42. Sur une copie modifiée à 9 tours, il affiche 63. Une variable absente déclenche un diagnostic localisé. Le lecteur peut relancer cette démo à partir du guide.

**Avancement** au 2026-12-22. Contrat, corpus et témoin Python testés (NOVA-01). Langage NOVA-0 complet développé, compilé, vérifié statiquement et en attente de validation à domicile (NOVA-02 et NOVA-03).

## 2. Un programme qui voyage entre deux environnements

**NOVA-04 et NOVA-05.** Le compilateur hôte produit un fichier `.nvc`. Un second moteur interprète ses instructions sans relire le source. Comparer les résultats à ceux de l’interpréteur de référence. Refuser les fichiers tronqués ou incompatibles. Le cœur d’exécution doit pouvoir fonctionner sur la cible sans système hôte.

**OS-01 et OS-02.** En parallèle dans la feuille de route, le noyau démarre sous QEMU et écrit un marqueur sur la sortie série. Un test borne l’attente, détecte un échec et ferme uniquement la VM qu’il a lancée. Il est possible de développer cette partie quand les outils de virtualisation sont disponibles.

**INT-01.** Intégrer le bytecode à l’image. Pour chacun des deux programmes, reconstruire l’image, démarrer une VM neuve et vérifier la ligne de sortie du noyau. Contrôler qu’une image ou une sortie obsolète ne peut pas faire passer le test. La première intégration s’exécute dans le noyau, sans prétendre fournir une isolation utilisateur.

**Avancement** au 2026-12-22. Format `.nvc` et son témoin testés. Compilateur et machine virtuelle développés, compilés, vérifiés statiquement et en attente de validation à domicile (NOVA-04 et NOVA-05). Noyau minimal et constructeur d'image développés. La construction reproductible est testée sans la cible UEFI et en attente de validation avec elle (OS-01). Lanceur testé avec de faux QEMU, premier démarrage réel en attente (OS-02). Le noyau sait lire et exécuter un `.nvc`. L'épreuve complète est testée avec un noyau témoin et attend le vrai (INT-01).

## 3. Une IA dont on peut évaluer les propositions

**EVE-01.** Préparer des exercices et un correcteur indépendants. Pour chaque candidat, changer les entrées en conservant le même code. Le correcteur accepte les solutions exactes et refuse les réponses constantes, les programmes invalides, les sorties superflues et les dépassements de budget.

**EVE-02 et EVE-03.** Après contrôle de l’isolation, connecter un modèle disponible localement, mesurer une référence et archiver les erreurs par famille. Séparer exercices de développement et évaluation réservée. Si les données et le matériel le permettent, comparer une adaptation des poids à la référence, avec les mêmes budgets et consignes. Un gain n’est jamais garanti.

**INT-02.** Donner à EVE une consigne inédite. Compiler le candidat sur l’hôte, le lancer dans une copie jetable du système et vérifier automatiquement plusieurs entrées. Conserver une trace de la provenance du candidat, des critères et des résultats.

**Avancement** au 2026-12-22. Correcteur développé et testé avec les témoins Python. Même contrôle avec le vrai moteur en attente de validation à domicile (EVE-01). Aucun modèle utilisé.

## 4. Du prototype au système utilisable

**SYS-01 et SYS-02.** Construire par lots des interruptions fiables, un minuteur, un allocateur, puis des tâches, de la mémoire virtuelle et une séparation des privilèges. Démontrer qu’une tâche en erreur ne fait pas tomber les autres. Ensuite seulement, étendre les appels système, les fichiers, la console et le shell. Garder une image stable pour les régressions.

**NOVA-08 et NOVA-09.** Ajouter les conditions, les boucles et les variables modifiables, d'abord dans un contrat éprouvé, puis dans les moteurs et le noyau.

**NOVA-06 et NOVA-07.** Spécifier les fonctions, les types composés, les modules et la mémoire. Observer leur comportement dans plusieurs moteurs. Puis introduire une cible native et reconstruire une version du compilateur en NOVA avec une chaîne d’amorçage vérifiable. Archiver les écarts et conserver une voie de reconstruction sur l’hôte.

**SYS-03.** Migrer un premier composant non critique vers NOVA et comparer son comportement avec la version de référence. Étudier l’IDE, le bureau, le réseau et les autres architectures au rythme des besoins démontrés.

**Avancement** au 2026-12-22. Proposition NOVA-1 écrite et éprouvée par un témoin Python, à relire par Anthony (NOVA-08). Aucun moteur ne l'applique encore.

## 5. Comparer les évolutions du système

**EVO-01.** EVE propose une modification ciblée dans une copie isolée. EVOLUTION relance la référence et la variante avec les mêmes scénarios. Montrer les régressions, la dispersion et les coûts. Garder la référence intacte et permettre à Anthony de relire puis accepter ou rejeter la proposition.

## Lorsque le temps est limité

Conserver en priorité le premier parcours reproductible. Écrire un test ciblé et laisser sa commande dans le point de reprise apporte davantage à la session suivante qu’une longue description d’un composant futur.
