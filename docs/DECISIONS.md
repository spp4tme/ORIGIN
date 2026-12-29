# ORIGIN | Décisions techniques

Une décision adoptée comporte la date UTC, son statut, le problème, l'option retenue, l'alternative écartée, les conséquences et la condition de réexamen. Une décision remplacée pointe vers celle qui lui succède. Une décision « Proposé » n'engage pas encore le projet.

## D-001 | Adopté le 2026-12-22 | Un interpréteur de référence en Rust

- **Problème.** Il faut une définition exécutable du bon résultat avant d'écrire d'autres moteurs.
- **Choix.** Un interpréteur sur l'hôte, en Rust, qui parcourt l'arbre du programme. Le dossier était vierge et Rust est présent.
- **Écarté.** Compiler directement en code machine. Un bug de compilateur serait alors indiscernable d'une règle du langage.
- **Conséquences.** Chaque nouveau moteur doit être comparé à l'interpréteur sur les mêmes programmes.
- **À revoir si** le compilateur écrit en NOVA devient la référence (NOVA-07).

## D-002 | Adopté le 2026-12-22 | Un bytecode commun à l'hôte et au noyau

- **Problème.** Le premier noyau doit exécuter du NOVA sans embarquer un analyseur de texte.
- **Choix.** Compiler sur l'hôte vers un fichier `.nvc` versionné, exécuté par une petite VM partagée avec le noyau.
- **Écarté.** Intégrer l'analyseur au noyau, plus gros et plus exposé à des entrées non fiables.
- **Conséquences.** Le format demande un contrat, un vérificateur et des tests sur données invalides.
- **À revoir si** NOVA dispose de fonctions et d'un modèle mémoire (NOVA-06).
- **Revu le 2026-12-23, NOVA-06 atteint.** Le choix tient. Fonctions, textes, tableaux et modules sont dans le même format, jusqu'à [NVC-5](NVC-5.md), et le système n'analyse toujours aucun source. Depuis D-030, l'exécuteur lit le fichier à la place du noyau. Prochaine relecture avec NOVA-07 : un compilateur écrit en NOVA pourrait vivre dans le système.

## D-003 | Adopté le 2026-12-22 | Un noyau x86-64 testé dans QEMU

Capturer une sortie série sur une machine virtuelle jetable permet de répéter le démarrage. La prise en charge d'un ordinateur réel reste à démontrer ultérieurement. Le chargeur et la méthode de création d'image sont décrits dans D-010. Premier démarrage réussi le 2026-12-22, sur une machine de GitHub (D-018).

## D-004 | Adopté le 2026-12-22 | Un correcteur EVE avant le premier modèle

- **Problème.** Sans mesure fiable, on ne peut pas savoir si une IA programme correctement.
- **Choix.** Construire et éprouver le correcteur sur des candidats écrits à la main, bons et mauvais.
- **Écarté.** Brancher un modèle d'abord et juger ses réponses à l'œil.
- **Conséquences.** EVE-01 ne prouve rien sur une IA. Il prouve seulement que le correcteur ne se laisse pas tromper par les cas prévus.
- **À revoir si** les exercices demandent des entrées que NOVA ne sait pas encore recevoir.

## D-005 | Adopté le 2026-12-22 | Un seul développeur actif à la fois

- **Problème.** Deux comptes Claude Code travaillent sur le projet, et peut-être deux machines.
- **Choix.** Des sessions successives, jamais simultanées, avec un seul point de reprise.
- **Écarté.** Des branches parallèles, qui demanderaient une procédure d'intégration.
- **Conséquences.** Une session commence par récupérer l'état distant et se termine par un envoi (voir D-006).
- **À revoir si** le travail devient réellement parallèle.

## D-006 | Adopté le 2026-12-22 | Commit et push à chaque étape validée

- **Problème.** Le kit interdit commits et envois sans accord. Anthony a donné cet accord au lancement et indiqué `https://github.com/spp4tme/ORIGIN.git`. Il travaille aussi sur deux PC.
- **Choix.** Un commit par étape validée sur `main`, aussitôt envoyé. Le dépôt distant, privé au moment du lancement, sert de relais entre machines.
- **Écarté.** Garder tout en local, ce qui obligerait à recopier le dossier d'un PC à l'autre.
- **Conséquences.** Rien de privé ne doit entrer dans le dépôt. Les commits utilisent l'adresse « noreply » du compte GitHub, pas une adresse personnelle. Aucun envoi forcé, aucune réécriture de l'historique. Les commits sont au nom d'Anthony seul : aucune mention de Claude comme co-auteur ou contributeur, à sa demande.
- **Revu le 2026-12-22.** Le dépôt est devenu public. Aucun secret, chemin personnel ou adresse privée n'y figure, contrôle refait avant chaque envoi. Sans fichier de licence, le code est lisible par tous mais personne n'a le droit de le réutiliser. En choisir une revient à Anthony.
- **À revoir si** un second contributeur arrive.

## D-007 | Adopté le 2026-12-22 | Un espace de travail Rust sans dépendance externe

- **Problème.** Organiser plusieurs composants sans alourdir le premier résultat.
- **Choix.** Un espace de travail Cargo, avec un paquet par frontière réelle, créé seulement quand il devient nécessaire. Aucune bibliothèque externe.
- **Écarté.** Des bibliothèques d'analyse syntaxique, de ligne de commande ou de sérialisation. Le langage est assez petit pour s'en passer, et la VM doit de toute façon vivre sans bibliothèque standard.
- **Conséquences.** La construction fonctionne hors ligne. Un peu plus de code est écrit à la main, mais il reste entièrement lisible dans le dépôt.
- **À revoir si** un besoin précis coûte nettement plus cher à écrire qu'à importer.

## D-008 | Adopté le 2026-12-22 | Règles de NOVA-0 laissées ouvertes par le contrat de départ

- **Problème.** Le lancement demandait de fixer l'ordre des étapes, le sort d'une erreur tardive, les mots réservés et les bornes.
- **Choix.** Tout le programme est contrôlé avant la première sortie. Une erreur d'exécution conserve les affichages déjà faits. Une seule erreur est signalée, dans un ordre fixe. Toute écriture sans signification est refusée et les mots des versions futures sont réservés dès maintenant.
- **Écarté.** Retenir les sorties jusqu'au succès complet. Dans le noyau, une ligne envoyée sur le port série ne peut pas être reprise, les deux environnements auraient donc divergé.
- **Conséquences.** Deux moteurs peuvent être comparés au caractère près, erreurs comprises. Les bornes (taille, imbrication, variables) donnent à la VM une mémoire connue d'avance.
- **À revoir si** la correction assistée d'EVE gagne à recevoir plusieurs erreurs à la fois, ou si une borne gêne un vrai programme.

## D-009 | Adopté le 2026-12-22 | Un témoin indépendant en Python

- **Problème.** Des attentes écrites par la même main que le moteur peuvent contenir la même erreur.
- **Choix.** `outils/temoin_nova0.py`, seconde implémentation écrite depuis le contrat seul, avec une autre méthode d'analyse et des entiers sans limite. Il vérifie le corpus, puis se compare au moteur Rust sur des programmes tirés au hasard.
- **Écarté.** Une relecture manuelle seule, impossible à rejouer.
- **Conséquences.** Le témoin reste figé sur NOVA-0. Il n'a pas à suivre le langage.
- **À revoir si** NOVA change de contrat : décider alors d'un nouveau témoin ou d'un autre contrôle indépendant.
- **Complété** par NOVA-08 et NOVA-09. Chaque version du langage ou du format reçoit son témoin, écrit avant les moteurs. Les anciens restent figés avec leur contrat. Seuls les plus récents se comparent à `nova`.

## D-010 | Adopté le 2026-12-22 | Le noyau est une application UEFI écrite en Rust

- **Problème.** Choisir ce qui lance le noyau et la forme de l'image, sans multiplier les outils.
- **Choix.** Une application UEFI construite pour la cible Rust `x86_64-unknown-uefi`, posée sur un petit volume FAT écrit par un script du dépôt. Détail dans [le plan de démarrage](DEMARRAGE-OS.md).
- **Écarté.** L'option `-kernel` de QEMU, propre à cet émulateur et qui demande de passer en mode 64 bits en assembleur. Limine, un programme tiers de plus dans la chaîne. La bibliothèque `bootloader`, qui exige un compilateur Rust instable et contredit D-007.
- **Conséquences.** Une cible Rust à télécharger. Aucun autre code étranger que le micrologiciel de la machine virtuelle. Pas de calcul flottant dans le noyau au départ, NOVA n'en a pas besoin.
- **Adoption.** Image construite deux fois à l'identique avec la cible UEFI, puis démarrée dans QEMU, le 2026-12-22 sur GitHub.
- **À revoir si** le projet doit démarrer sur une machine sans UEFI.

## D-011 | Adopté le 2026-12-22 | Développer sur PC-A, valider à domicile

- **Problème.** PC-A compile mais n'a pas le droit de lancer ce qu'il compile. S'arrêter là gèlerait tous les lots NOVA.
- **Choix.** À la demande d'Anthony, le développement continue. Un lot écrit, compilé et vérifié statiquement prend le statut `A_VALIDER`. Ses tests attendent dans [VALIDATION_MAISON](VALIDATION_MAISON.md). `VALIDE` reste réservé aux tests réellement exécutés.
- **Conséquences pour Git.** Un lot `A_VALIDER` est committé et envoyé, sinon il n'atteindrait jamais PC-B. Le titre du commit porte alors « (compilé, non testé) ». Ce point complète D-006.
- **Conséquences pour les outils.** `outils/relais.py` connaît le nouveau statut. Il refuse toujours un lot `VALIDE` qui repose sur un lot non testé. Les outils annexes (témoins, constructeur d'image, lanceur, correcteur) sont écrits en Python quand rien ne s'y oppose, car ils peuvent être testés dès maintenant.
- **Écarté.** Contourner ou désactiver la protection de Windows. Attendre PC-B sans rien développer.
- **Risque accepté.** Une erreur trouvée dans un lot ancien peut en toucher plusieurs. Les validations se font donc dans l'ordre, de la couche la plus basse à la plus haute.
- **Complété** par D-018 : GitHub exécute les tests, sans attendre PC-B.
- **À revoir si** PC-A obtient une exception ou si tout le développement passe sur PC-B.

## D-012 | Adopté le 2026-12-22 | Un bytecode sans saut, contrôlé en une seule passe

- **Problème.** Le noyau exécutera des fichiers venus d'ailleurs, un jour écrits par EVE. Il doit pouvoir les refuser avant d'afficher quoi que ce soit.
- **Choix.** Huit instructions à opérandes de taille fixe, une pile, des variables écrites une seule fois et dans l'ordre. Un parcours unique prouve que la pile, les variables et les positions sont cohérentes. Contrat dans [NVC-1](NVC-1.md).
- **Écarté.** Des entiers de taille variable, plus compacts mais avec plusieurs écritures possibles du même nombre. Des positions mêlées aux instructions, qui auraient alourdi le code exécuté. Une somme cryptographique : le CRC-32 suffit contre une corruption, et le contrôle du code protège du reste.
- **Conséquences.** Conditions, boucles et fonctions demanderont des sauts, donc une version 2 du format et un contrôle plus riche. Un fichier de version inconnue est refusé, il suffit de recompiler le source.
- **Complété** par D-019, qui apporte les sauts avec la version 2 du format.

## D-013 | Adopté le 2026-12-22 | Le banc d'EVE est en Python, avec un moteur interchangeable

- **Problème.** L'architecture prévoyait un paquet Rust `crates/eve-bench`. Il n'aurait pas pu être testé sur PC-A, et un correcteur jamais éprouvé ne vaut rien.
- **Choix.** `eve/banc.py`, avec la seule bibliothèque standard. Le moteur se choisit au lancement : témoins Python ou exécutable `nova`. Les cas réservés sont préparés à chaque correction à partir d'une graine. Contrat dans [BANC-EVE](BANC-EVE.md).
- **Écarté.** Le paquet Rust. Des cas réservés écrits d'avance, plus faciles à retenir et à faire fuiter. Un verdict qui montre la sortie obtenue sur un cas réservé, car un fragment peut afficher ses entrées.
- **Conséquences.** `nova exec` reçoit une option `--budget`. Les règles des exercices sont dans le dépôt : EVE-02 devra garder des familles à part.
- **À revoir si** le nombre de corrections rend Python trop lent, ou si NOVA reçoit des instructions qui touchent au système.

## D-014 | Adopté le 2026-12-22 | Un noyau de contrôle pour éprouver la construction

- **Problème.** La cible Rust UEFI manque sur PC-A et son téléchargement attend un accord. Le constructeur d'image serait resté sans essai réel.
- **Choix.** Compiler le même noyau pour la cible Windows, avec l'éditeur de liens et les options de la cible UEFI. On obtient un vrai en-tête et le vrai code, sans quelques fonctions de base que seule la cible UEFI fournit. Commande : `py -3 outils/image.py --construire --controle`.
- **Écarté.** Un faux noyau écrit à la main. Il n'aurait pas montré que deux constructions donnaient deux fichiers différents, défaut trouvé et corrigé dès le premier essai.
- **Conséquences.** Ces images s'appellent `controle-*.img`. Le lanceur ne les utilise jamais. Leur réussite ne valide pas OS-01.
- **À retirer** quand toutes les machines du projet auront la cible UEFI.

## D-015 | Adopté le 2026-12-22 | Le micrologiciel lit le programme, puis s'en va

- **Problème.** Le noyau doit recevoir un `.nvc` alors qu'il n'a ni pilote de disque ni système de fichiers.
- **Choix.** Le noyau demande `ORIGIN\INIT.NVC` au micrologiciel avant de l'écarter, dans un tampon d'un octet de plus que la limite du format. La trace donne l'empreinte du fichier et le nombre d'étapes, pour qu'une ancienne image ou un ancien résultat se voie.
- **Écarté.** Inclure le programme dans le noyau à la compilation : il faudrait reconstruire le noyau pour chaque programme. Écrire dès maintenant un pilote de disque et un lecteur FAT : beaucoup de code avant la première preuve.
- **Conséquences.** Un seul programme par démarrage. Changer de programme ne change que l'image, le noyau reste identique octet pour octet.
- **À revoir** avec SYS-02, qui demandera un vrai accès aux fichiers.

## D-016 | Adopté le 2026-12-22 | Le noyau rejoint l'espace de travail Cargo

- **Problème.** Le même code donnait deux noyaux différents selon le dossier du projet. Cargo nomme un paquet extérieur à l'espace de travail d'après son chemin complet, et ce nom change l'ordre du code dans le fichier. L'option `--remap-path-prefix` n'y peut rien.
- **Choix.** `kernel` devient membre de l'espace de travail, hors des paquets par défaut, avec son propre profil de compilation. La seconde construction part d'une copie des sources rangée sous un autre chemin.
- **Écarté.** Imposer le même dossier sur toutes les machines. Recopier la machine virtuelle dans le noyau.
- **Conséquences.** Un seul `Cargo.lock`. Les commandes lancées à la racine ignorent toujours le noyau, sauf `cargo fmt`, qui le met aussi en forme. L'option `--workspace` l'inclut et échoue : ne pas l'utiliser.
- **Limite constatée le 2026-12-22.** Windows et Linux donnent deux empreintes. Sur 18 944 octets, 20 diffèrent : 12 séparateurs `\` ou `/` dans les chemins cités par les messages de panique, et les 4 octets de l'empreinte interne, écrits à deux endroits. Le code machine est identique. Une empreinte se compare donc entre machines du même système. GitHub refait ce contrôle à chaque envoi et échouerait sur tout autre écart.
- **À revoir si** Cargo permet un jour de fixer la cible et la gestion des paniques paquet par paquet.

## D-017 | Adopté le 2026-12-22 | NOVA-1 : décider et répéter

- **Problème.** NOVA-0 ne sait ni choisir ni répéter. EVE n'a donc presque rien à apprendre, et aucun composant du système ne peut s'écrire en NOVA.
- **Choix.** Contrat complet dans [NOVA-1](NOVA-1.md). Six points confirmés par Anthony :
  1. `&&`, `||` et `!` plutôt que `and`, `or` et `not`. Ces mots ne sont pas réservés : en faire des mots clés casserait des programmes valides.
  2. Un bloc ne redéclare pas un nom visible. C'est plus strict que Rust, mais un nom désigne toujours une seule chose.
  3. Deux types, l'entier et le booléen, jamais écrits et jamais convertis.
  4. Division arrondie vers zéro, comme le processeur et Rust. Python arrondit vers le bas.
  5. Aucune limite de durée dans le langage. Le budget appartient à celui qui exécute.
  6. Caractères invisibles interdits dans les commentaires. Une personne qui relit voit ce qui s'exécute.
- **Écarté.** Attendre les fonctions pour tout livrer d'un coup. Élargir NOVA-0, dont le corpus doit rester figé.
- **Conséquences.** Un programme NOVA-0 valide garde son résultat. Le format `.nvc` demandera des sauts, donc une version 2.
- **Adoption** par Anthony le 2026-12-22, pour les six points. Les moteurs l'exécutent depuis NOVA-09.

## D-018 | Adopté le 2026-12-22 | Valider sur les machines de GitHub

- **Problème.** PC-A n'a pas le droit de lancer ce qu'il compile. Huit lots attendaient donc une soirée sur PC-B, et chaque nouveau lot reposait sur du code jamais lancé.
- **Choix.** Sur proposition d'Anthony, [validation.yml](../.github/workflows/validation.yml) exécute V-01 à V-08 à chaque envoi de code sur `main`. Une exécution réussie vaut test. Le lot passe à `VALIDE` avec l'adresse de l'exécution au journal.
- **Machines.** Windows pour le langage et EVE, comme les PC du projet. Linux pour démarrer le noyau, car QEMU s'y installe en quelques secondes. L'image est construite sur les deux.
- **Garde-fous.** Droits de lecture seule, aucun secret, rien de publié. Une seule action externe, celle de GitHub, figée par son empreinte.
- **Écarté.** Relier PC-B à GitHub comme machine de test : sur un dépôt public, un inconnu pourrait y faire exécuter son code. Télécharger QEMU pour Windows à chaque envoi, 190 Mo pris sur le serveur d'un bénévole.
- **Conséquences.** `A_VALIDER` devient l'état entre l'envoi et la lecture du résultat. D-011 reste vraie pour PC-A, mais la suite n'attend plus PC-B.
- **Limites.** Ces machines suivent la version de Rust choisie par GitHub. QEMU sous Windows reste à essayer sur PC-B.
- **À revoir si** le dépôt redevient privé, le temps de calcul serait alors décompté du forfait.

## D-019 | Adopté le 2026-12-22 | Un bytecode avec sauts, toujours contrôlé en une passe

- **Problème.** Conditions et boucles demandent des sauts. Avec eux, lire le code une fois ne suffit plus à connaître la pile : on peut arriver au même endroit par plusieurs chemins.
- **Choix.** Le fichier contient la table des arrivées, avec la hauteur de pile annoncée pour chacune. Le contrôle vérifie chaque annonce en passant. Il reste en une seule lecture, sans mémoire supplémentaire, et le noyau peut toujours refuser un fichier avant d'en exécuter une instruction. Contrat dans [NVC-2](NVC-2.md).
- **La machine ne connaît que des entiers.** Un booléen y vaut 0 ou 1. Les types sont contrôlés une fois, par le langage. Une valeur étrange dans un fichier fabriqué donne un résultat défini, jamais un comportement imprévu.
- **Étapes.** Une instruction par étape de NOVA-1. L'interpréteur et la machine s'arrêtent donc au même moment pour un même budget, ce qui permet de les comparer jusque dans les boucles sans fin.
- **Version 1.** Toujours acceptée, avec ses propres règles. Le coût est de quatre conditions dans le contrôle.
- **Écarté.** Des blocs emboîtés comme WebAssembly : une pile de contrôle de plus, et une règle d'emboîtement à expliquer. Des types sur la pile : le contrôle devrait les comparer à chaque arrivée. Des sauts vers une place écrite dans l'instruction : vérifier qu'elle tombe au début d'une instruction demanderait de garder la liste de tous les débuts.
- **Remplace** l'interdiction des sauts de D-012. Le reste de D-012 tient.
- **À revoir si** NOVA reçoit des valeurs qui ne sont pas des nombres, comme des textes ou des tableaux. Une valeur prise pour une autre deviendrait dangereuse.
- **Revu avec NOVA-12.** Un texte et un tableau restent des entiers, contrôlés à chaque emploi, voir D-033.

## D-020 | Adopté le 2026-12-22 | Un seul noyau, un mode choisi par l'image

- **Problème.** Il faut un ORIGIN OS qui reste allumé et répond au clavier, sans perdre la validation automatique qui démarre, vérifie et s'éteint. Il faut aussi provoquer des pannes volontaires pour les tests.
- **Choix.** Un fichier de l'image, `ORIGIN\BOOT.TXT`, dit au noyau quoi faire. Absent : validation automatique, comme avant. `interactif` : le terminal. `essai` suivi d'un nom : une panne ou une mesure demandée par un test.
- **Écarté.** Un noyau par usage, choisi à la compilation : les tests porteraient sur un autre fichier que celui qu'on utilise. Un choix au clavier au démarrage : il ralentirait chaque test automatique.
- **Conséquences.** Le noyau contient de quoi provoquer ses propres pannes, seulement si l'image le demande. L'option de compilation `panic-test` disparaît.
- **À revoir si** l'image de démarrage peut un jour être modifiée par un programme.

## D-021 | Adopté le 2026-12-22 | Le contrôleur 8259 et le minuteur 8254

- **Problème.** Le noyau doit compter le temps et recevoir le clavier. Un PC propose deux générations de matériel pour cela.
- **Choix.** La plus ancienne, que tout PC compatible et QEMU connaissent sans configuration. Le contrôleur propre au processeur laisse passer les signaux du 8259 et rien d'autre. L'horloge bat 100 fois par seconde.
- **Écarté.** Le minuteur du processeur (APIC) et l'horloge HPET. Il faudrait lire les tables ACPI pour les trouver, puis régler le premier à l'aide du 8254.
- **Conséquences.** Une durée est connue à un centième de seconde près. Un seul processeur travaille.
- **Limite constatée.** Sur un PC hôte saturé, QEMU perd des interruptions : 72 tops par seconde mesurés une fois au lieu de 100. Le temps du noyau retarde alors d'autant.
- **À revoir** pour utiliser plusieurs processeurs, ou pour un PC qui n'aurait plus ces circuits.

## D-022 | Adopté le 2026-12-22 | Décider dans un paquet à part, prêter la mémoire par pages

- **Problème.** Le noyau doit distribuer la mémoire libre et protéger la sienne. Ce code est long, et ses erreurs ne se voient qu'après coup.
- **Choix.** `system` contient ce que le noyau décide sans toucher au matériel. Il n'a ni `unsafe` ni allocation, et ses tests comparent chaque décision à un modèle naïf, sur le PC. `kernel/src/machine` applique ces décisions.
- **Mémoire.** Une liste des plages libres, prêtées et rendues par pages de 4 Kio. Chaque adresse permise mène à la même adresse en mémoire, avec les seuls droits nécessaires. Le reste n'existe pas.
- **Exception.** Le code du micrologiciel garde tous les droits. `ResetSystem`, qui éteint la machine, range ses variables à côté de son code.
- **Écarté.** Une carte de bits : trouver une grande zone demanderait de la parcourir en entier. Un tas général : rien n'en a encore besoin. Reprendre la mémoire que le micrologiciel n'utilise plus : certains PC s'en servent encore.
- **Conséquences.** Au plus 128 morceaux de mémoire libre. Les tables sont écrites une fois, au démarrage.
- **À revoir** avec SYS-08, qui donnera à chaque programme ses propres tables.
- **Revu avec SYS-08.** C'est fait, voir D-030.

## D-023 | Adopté le 2026-12-22 | Chaque paquet Rust à la racine

- **Problème.** Avec un second paquet dans `crates/`, le noyau construit sous Windows n'avait plus le même code que celui de Linux : 1 509 octets différents. Les deux fonctionnaient.
- **Cause.** Cargo donne à chaque paquet une empreinte, calculée avec le texte de son chemin depuis la racine : `crates\system` ou `crates/system`. Le compilateur range les fonctions d'après ces empreintes, puis prend des décisions différentes. Vérifié en renommant seulement le dossier `crates` : sur cinq noms essayés, un donne exactement les mêmes 1 509 octets d'écart, un autre 213, trois aucun.
- **Choix.** `nova`, `nova-vm`, `system` et `kernel` sont à la racine. Un chemin sans séparateur est le même partout.
- **Écarté.** Compiler en un seul morceau : l'écart devient plus fréquent, 209 octets au moins. Renoncer à comparer : un essai sous Linux ne dirait alors plus rien du noyau de Windows.
- **Conséquences.** Un paquet utilisé par le noyau ne se range jamais dans un sous-dossier. GitHub compare les deux noyaux à chaque envoi.

## D-024 | Adopté le 2026-12-22 | L'écran du micrologiciel, une police à nous, une copie sur le port série

- **Problème.** Un système utilisable doit écrire à l'écran, avec les accents français. Et cet affichage doit se vérifier sans personne devant.
- **Écran.** Celui que le micrologiciel a réglé, à sa résolution. Le noyau y écrit directement, sans pilote de carte graphique.
- **Police.** Dessinée pour le projet, à la plume, par un script qui ne calcule qu'avec des opérations exactes. Le résultat est le même partout et n'emprunte rien à une police existante, donc aucune licence à suivre.
- **Copie.** Tout ce qui s'écrit dans le terminal part aussi sur le port série, avec les codes de couleur habituels. Le témoin rejoue cette copie, redessine l'écran et le compare à la capture, point par point.
- **Écarté.** Une police libre existante : une licence de plus à transmettre avec chaque copie. Le mode texte des anciens PC : absent avec l'UEFI. Comparer à une image rangée dans le dépôt : elle serait à refaire à chaque changement de texte.
- **Limites.** Une seule taille de lettres. Sur un écran très fin, elles paraîtront petites. Seuls les signes dessinés s'affichent, les autres deviennent un cadre vide.
- **À revoir** pour un écran de très haute définition, en doublant les points.

## D-025 | Adopté le 2026-12-22 | Clavier du contrôleur 8042, disposition française

- **Problème.** Le micrologiciel sait lire un clavier, mais ce service disparaît avec lui.
- **Choix.** Le noyau parle au contrôleur 8042, présent dans tout PC et dans QEMU. L'interruption range chaque code dans une file sans verrou, et le noyau les traduit quand il en a le temps. La traduction est dans `system`, donc testée sur le PC.
- **Disposition.** Celle des claviers français sous Windows. Le verrouillage des majuscules donne aussi les chiffres. Seule liberté prise : `~` et l'accent grave d'AltGr s'écrivent aussitôt, sans attendre de lettre, parce qu'ils servent surtout à programmer.
- **Écarté.** Un clavier USB : il demande un pilote complet, bien plus gros que le reste du noyau. La disposition américaine : ce n'est pas celle d'Anthony.
- **Limites.** Une seule disposition. Un PC récent sans contrôleur 8042 n'aurait pas de clavier. Les voyants du clavier ne suivent pas les verrouillages.
- **À revoir** pour une seconde disposition, ou un démarrage hors de QEMU.

## D-026 | Adopté le 2026-12-22 | Un seul texte pour l'écran et le port série

- **Problème.** Modifier une ligne au milieu, colorer, vider l'écran : autant d'ordres que la copie série doit transmettre, sinon un témoin ne peut plus redessiner l'écran.
- **Choix.** Le terminal écrit partout le même texte. Les couleurs, la place du curseur et l'effacement y sont écrits avec les codes habituels des terminaux, et la grille du noyau leur obéit. L'écran et la copie ne peuvent donc pas diverger.
- **Ligne de commande.** Une seule rangée, sans retour à la ligne, avec les seize dernières commandes. Les commandes portent des noms anglais, demandés par Anthony, et répondent en français. Les majuscules ne comptent pas.
- **Pannes.** En mode interactif, la cause reste à l'écran jusqu'à une touche. Ce message n'utilise ni la grille ni les interruptions, que la panne a pu laisser dans n'importe quel état.
- **Écarté.** Des ordres séparés pour l'écran et pour la copie : deux chemins à garder d'accord. Un éditeur sur plusieurs rangées : inutile pour des commandes courtes.
- **Limites.** Pas de retour en arrière dans les textes sortis de l'écran.

## D-027 | Adopté le 2026-12-22 | Les programmes se lisent au démarrage

- **Problème.** Le terminal doit lancer plusieurs programmes, mais le noyau n'a ni pilote de disque ni lecteur FAT.
- **Choix.** Le micrologiciel sait lire l'image. Le noyau lui fait lire tout le dossier `ORIGIN\PROGRAMS` avant de l'écarter, 64 programmes au plus. Le nom d'un programme est celui de son fichier sans `.nvc`.
- **Exécution.** La même machine virtuelle que `nova exec`, par tranches de 1 000 étapes. Entre deux tranches, le noyau regarde le clavier et met l'écran à jour, 25 fois par seconde au plus. Pas de limite d'étapes : c'est à l'utilisateur d'interrompre.
- **Écarté.** Un pilote de disque dès maintenant : c'est un lot en soi, utile quand les programmes voudront écrire. Une limite d'étapes comme `nova exec` : elle arrêterait un long calcul voulu.
- **Conséquences.** Ajouter un programme demande de reconstruire l'image et de redémarrer. Le lanceur s'en charge (SYS-14). Les touches tapées pendant un programme sont perdues, sauf Ctrl+C.
- **À revoir** avec le premier pilote de disque (SYS-02).

## D-028 | Adopté le 2026-12-22 | Le lanceur construit l'image à chaque ouverture

- **Problème.** Ouvrir ORIGIN OS doit tenir en un double-clic, sur un PC où l'on écrit aussi les programmes et le noyau.
- **Choix.** `ORIGIN.cmd` contient le minimum et confie le travail à `outils/ouvrir.py`. L'image est refaite à chaque fois, avec les programmes du moment. La compilation reprend là où elle en était, donc une seconde ouverture est presque immédiate.
- **Traduction des programmes.** Par le témoin Python, et non par `nova compile` : PC-A n'a pas le droit de lancer un exécutable fraîchement compilé. Les deux donnent les mêmes octets, ce que GitHub vérifie à chaque envoi sur plus de mille programmes.
- **Outils absents.** Le lanceur les nomme avec leur commande d'installation et s'arrête. Il n'installe rien lui-même.
- **Écarté.** Un exécutable : la protection de Windows le bloquerait. L'accélération matérielle WHPX de QEMU : il faudrait activer une fonction de Windows, et le noyau est assez rapide sans elle.
- **Conséquences.** Python, Rust et QEMU sont nécessaires pour ouvrir ORIGIN OS.
- **À revoir** pour donner ORIGIN OS à quelqu'un qui ne développe pas : une image toute prête suffirait alors.

## D-029 | Adopté le 2026-12-22 | Des tâches à tour de rôle, une ligne par image

- **Problème.** Faire avancer plusieurs programmes sur un seul cœur, garder un terminal réactif, et qu'un programme n'en gêne jamais un autre.
- **Partage.** Une file. La première tâche prête avance de 1 000 étapes, puis passe derrière les autres. Avec huit tâches, aucune n'attend donc plus de sept tours. C'est une équité en tours, pas en durée : un tour qui affiche une ligne dure plus longtemps qu'un tour de calcul. Rien n'est interrompu de force, la machine virtuelle compte ses étapes et rend la main.
- **Affichage.** Une tâche écrit une ligne par image au plus, soit 25 par seconde, puis attend la suivante. Rien ne se perd, il n'y a donc aucune ligne omise à compter, et le dernier message d'une tâche s'affiche toujours. La ligne que tape l'utilisateur s'efface, puis revient avec son curseur.
- **Numéros.** De 1 à 4 294 967 295, jamais donnés deux fois. Ensuite, `start` refuse. L'indice d'une place dans le tableau ne sort pas du noyau.
- **Mémoire.** Une machine NOVA occupe 10 264 octets. Chaque tâche emprunte trois pages, rendues dès qu'elle finit.
- **Budget.** Aucun en arrière-plan, comme avec `run` : une fin de tour n'est pas une limite. La commande `nova` et la validation automatique gardent leurs dix millions d'étapes.
- **Écarté.** Un tableau de huit machines dans le noyau : plus simple et sans code `unsafe`, mais 80 Kio pris en permanence, et à défaire pour SYS-08, qui donnera à chaque tâche ses propres pages. Jeter les lignes d'une tâche trop bavarde : ses résultats seraient incomplets. Choisir selon l'ordre des numéros : des tâches lancées sans cesse pourraient passer devant une ancienne.
- **Limites.** Une tâche garde les droits du noyau. Huit au plus. Une tâche très bavarde devient lente.
- **À revoir** avec SYS-08, puis avec un second cœur.
- **Revu avec SYS-08.** D-030 remplace la longueur du tour et la mémoire par tâche. Une tâche n'a plus les droits du noyau.

## D-030 | Adopté le 2026-12-22 | Un exécuteur séparé, au niveau de privilège le plus bas

- **Problème.** Un défaut de la machine virtuelle NOVA donnait accès à tout le noyau. SYS-08 demande que le processeur l'empêche.
- **Choix.** La machine virtuelle sort du noyau. Elle vit dans `runner/`, un petit programme rangé dans l'image sous `ORIGIN\RUNNER.BIN`, que le noyau lance au niveau 3 avec des tables de pages propres à chaque tâche. Le contrat est [SEPARATION](SEPARATION.md).
- **Demandes.** Une seule entrée, l'interruption 48, et cinq services. Le noyau copie un texte avant de le contrôler et ne suit jamais une adresse reçue. `syscall` et `sysenter` sont fermés : plus rapides, mais avec des réglages de plus à prouver.
- **Temps.** L'exécuteur rend la main toutes les 10 000 étapes. Sinon l'horloge la reprend au bout de 20 millisecondes. L'attente bornée à sept tours de D-029 ne change pas, et aucun programme ne choisit la durée de son tour.
- **Mémoire.** 40 Kio par tâche au lieu de 12 : quatre tables, cinq pages de pile et la copie du fichier. Le code de l'exécuteur, sept pages, est commun et personne ne peut l'écrire.
- **Fichier de l'exécuteur.** Le même format que le noyau, à une adresse fixe : pas de déplacement à calculer, pas de second format à lire. Il n'a aucune donnée modifiable, `outils/image.py` le vérifie.
- **Conséquences.** Le noyau ne lit plus aucun bytecode. Un fichier abîmé est refusé par l'exécuteur, donc après « Lancé. ». Sans exécuteur, le système démarre et le dit au premier `run`. Le code `unsafe` a un second foyer, `runner/`, limité à l'entrée, aux demandes et à la sonde d'essai.
- **Mesuré**, QEMU 11.2.0 sans accélération, même machine : aucune perte de vitesse visible, 1 % d'un cœur au repos avant comme après.
- **Écarté.** Un indicateur logiciel « utilisateur » dans la machine virtuelle : il ne protège de rien si elle a un défaut. Donner au noyau ses propres adresses, loin des programmes : plus sûr contre les fuites par la durée des accès, mais inutile dans une machine virtuelle jetable.
- **Remplace**, dans D-029, le tour de 1 000 étapes et les trois pages par tâche.
- **À revoir** quand des programmes liront des fichiers (SYS-02), ou avec un second cœur.

## D-031 | Adopté le 2026-12-22 | NOVA-2 : des fonctions sans récursion

- **Problème.** Un calcul NOVA ne peut ni se nommer ni se réutiliser. EVE ne peut rendre qu'un programme entier, jamais une fonction que l'on vérifie sur mille entrées.
- **Choix.** Contrat dans [NOVA-2](NOVA-2.md), format dans [NVC-3](NVC-3.md). La mission d'Anthony fixe les grandes lignes : types écrits dans la signature, résultat obligatoire, paramètres fixes, ni affichage ni variable extérieure, aucune récursion. Le reste relève des choix qu'elle délègue :
  1. `int` et `bool` ne deviennent pas des mots réservés. Un ancien programme peut s'en servir comme noms.
  2. Les fonctions s'écrivent avant les instructions. On sait ainsi où commence le programme sans mot de plus.
  3. Fonctions et variables partagent les mêmes noms, comme D-017 le veut déjà : un nom désigne une seule chose.
  4. 64 fonctions en cours et 256 valeurs en attente, contrôlées avant l'exécution. Un appel ne peut donc jamais échouer par manque de place, quelles que soient les valeurs.
  5. Les erreurs d'emplacement partagent un code, N307 : `return`, `print` ou `fn` au mauvais endroit, comme `break`.
- **Dans le bytecode.** Sans récursion, une fonction n'est jamais deux fois en cours : ses variables ont une place fixe, et un appel ne range que l'endroit où revenir. Le programme vient d'abord, puis les fonctions, chacune avant celles qu'elle appelle. Le contrôle reste en une lecture, sans mémoire supplémentaire, comme D-019.
- **Écarté.** Deviner le type des paramètres : une erreur dans le corps serait signalée chez l'appelant. Une récursion bornée pendant l'exécution : le même programme échouerait ou non selon ses valeurs. Des variables rangées sur une pile d'appels : utiles seulement avec la récursion.
- **Conséquences.** La version 3 n'est écrite que pour un source qui contient une fonction. Les autres programmes gardent leurs octets.
- **Mesuré à la réalisation, NOVA-11.** La machine NOVA passe de 10 264 à 10 528 octets : une tâche tient toujours dans 40 Kio. L'interpréteur de référence, lui, s'appelle vraiment lui-même : le programme le plus profond demande 60 Mio de pile sans optimisation et 6 avec, d'où 128 Mio d'adresses réservées par la commande `nova`.
- **À revoir** pour autoriser la récursion, avec un budget de profondeur explicite, ou pour des fonctions sans résultat.

## D-032 | Adopté le 2026-12-23 | Appeler une fonction NOVA avec des valeurs du PC

- **Problème.** Pour changer une donnée, il faut modifier le source. Un calcul NOVA ne peut donc servir ni à un script, ni à quelqu'un qui ne programme pas.
- **Choix.** `nova call fichier fonction valeurs`, contrat dans [APPEL](APPEL.md) :
  1. Les valeurs sont lues à part, puis placées dans les paramètres. Le texte reçu ne devient jamais du code.
  2. Le fichier ne contient que des fonctions. Exécuter ses instructions mêlerait leur affichage au résultat, les ignorer tromperait le lecteur.
  3. L'interpréteur de référence fait le calcul, comme pour `nova run`. Il n'y a donc pas de troisième façon de compter les étapes.
  4. Les options précèdent le fichier. Un nombre négatif ne peut alors pas passer pour une option.
  5. Les erreurs d'appel ont leur famille, N6xx. Le code de retour dit à qui revient la faute : fichier, demande, lecture ou calcul.
  6. `--json` écrit une ligne en ASCII, sans bibliothèque supplémentaire. PowerShell 5.1 lirait mal les accents d'une sortie en UTF-8.
- **Écarté.** Fabriquer `print(f(…));` avec le texte reçu : une valeur pourrait contenir du code, et le plus petit entier ne s'écrit pas en NOVA. Passer par un `.nvc` : il ne garde pas le nom des fonctions.
- **À revoir** quand une valeur pourra être un texte ou un tableau (NOVA-12), et si beaucoup d'appels se suivent : le fichier est relu à chaque fois.
- **Revu avec NOVA-12 et NOVA-16.** Textes et tableaux sont acceptés, voir D-033. `nova test` enchaîne jusqu'à 1 000 appels après une seule lecture, voir D-036.

## D-033 | Adopté le 2026-12-23 | NOVA-3 : textes et tableaux désignés par un numéro

- **Problème.** Un programme NOVA n'affiche que des nombres, et ne peut pas parcourir une série de mesures. D-019 prévoyait de revoir la machine pour cela : une valeur prise pour une autre pourrait devenir dangereuse.
- **Choix.** Contrat dans [NOVA-3](NOVA-3.md), format dans [NVC-4](NVC-4.md).
  1. La machine garde ses entiers. Un texte et un tableau y sont un numéro dans une table du fichier, jamais une adresse. Les tables sont vérifiées avant l'exécution, le numéro et l'indice à chaque emploi. Un nombre pris pour un tableau ne peut donc atteindre que la mémoire du même programme.
  2. Toute la mémoire est réservée avant l'exécution. Sans récursion, chaque tableau écrit dans le source a une place fixe, prise sur les 1 024 places des variables. Rien n'est alloué ni rendu en cours de route, et la mémoire ne peut pas manquer après le départ.
  3. Un tableau entier ne se copie pas et ne se rend pas. Donné à une fonction, il est partagé sans que cela se voie, puisqu'un paramètre est fixe. Aucune copie coûteuse ne se cache derrière un signe.
  4. Un texte est fixe et rangé une seule fois. Comparer deux textes compare deux numéros, en une étape.
  5. Ce qui dépend d'une longueur coûte autant d'étapes : une par case remplie, une par tranche de 16 octets affichée. La machine peut s'interrompre au milieu.
  6. Un texte n'accepte aucun caractère de commande. Le langage, le vérificateur du bytecode et le service du noyau le refusent chacun de leur côté.
  7. `text`, `bytes`, `chars` et `length` ne sont pas réservés, comme `int` et `bool` dans D-031.
- **Écarté.**
  - Des types suivis sur la pile par le vérificateur. Le contrôle devrait les comparer à chaque arrivée, et la table des arrivées les décrire. Il n'apporterait qu'un refus plus précoce : la mémoire est déjà protégée.
  - Une valeur qui contient l'adresse et la longueur du tableau. Un nombre fabriqué pourrait alors désigner n'importe quelle place, variables comprises.
  - Un tas, avec un ramasse-miettes ou un comptage. Il faudrait décider que faire quand il est plein, en plein calcul.
  - Une copie à chaque affectation ou à chaque appel, plus simple à raconter, mais dont le coût dépendrait d'une longueur que la ligne ne montre pas.
  - Un ordre alphabétique entre textes. L'ordre des octets surprendrait dès le premier accent.
- **Conséquences.** La version 4 n'est écrite que pour un source qui s'en sert. Les autres programmes gardent leurs octets et leurs étapes. Un texte lu au clavier ou dans un fichier demandera une autre représentation que la table du fichier.
- **Complète** D-019, dont le reste tient : une instruction par étape, sauf `FILL` et `PRINTT` qui en comptent plusieurs.
- **Dans `nova call`**, qui l'attendait depuis D-032. Un texte est pris tel quel, sans guillemets : tout caractère permis passe, et rien n'est interprété. Un tableau s'écrit comme dans un source. Une fonction qui en reçoit n'a donc pas besoin d'un fichier de données.
- **Mesuré à la réalisation, NOVA-12.** La machine passe de 10 528 à 10 536 octets, une tâche tient toujours dans 40 Kio. L'exécuteur, commun à toutes les tâches, passe de 21 504 à 30 208 octets. Compter les étapes à chaque instruction ralentissait la machine d'environ 15 % : seules `FILL` et `PRINTT` passent maintenant par ce compte.
- **À revoir** pour assembler des textes, rendre un tableau, ou avec la récursion.

## D-034 | Adopté le 2026-12-23 | NOVA-4 : des modules locaux, réunis avant la compilation

- **Problème.** Une fonction utile à deux programmes doit être recopiée. Les deux copies finissent par différer.
- **Choix.** Contrat dans [NOVA-4](NOVA-4.md), format dans [NVC-5](NVC-5.md). La mission d'Anthony fixe les grandes lignes : modules du projet courant, racine explicite, aucun téléchargement, aucun chemin personnel dans le résultat. Le reste relève des choix qu'elle délègue :
  1. Un programme en plusieurs fichiers se comporte comme un seul fichier. Les bornes portent sur l'ensemble, 65 536 octets compris. La machine et ses contrôles n'ont donc pas à changer.
  2. Une fonction importée s'appelle avec le nom de son module, `vagues.nombre(30, 4)`. On voit d'où elle vient, et deux modules peuvent employer les mêmes noms.
  3. Le chemin s'écrit avec des noms NOVA, à partir d'une seule racine. Aucune écriture ne permet de sortir du projet : il n'y a rien à filtrer.
  4. Un nom doit être celui du disque, majuscules comprises, et ne passe par aucun lien. Un programme qui marche sous Windows marche ainsi sous Linux.
  5. Un module ne contient que des fonctions. L'importer ne fait donc rien, et l'ordre des imports ne change aucun résultat.
  6. Les cycles sont refusés dès l'import. Aucune fonction ne pouvant s'appeler elle-même, deux modules qui s'importent n'apporteraient rien.
- **Dans le bytecode.** La version 5 ajoute, pour chaque fonction, le nom du fichier où elle est écrite. Une erreur dans ORIGIN OS nomme ainsi le bon fichier. Le chemin est celui de l'import, jamais celui du PC.
- **Dans les outils.** La bibliothèque suit les imports et demande chaque fichier par son nom. Seule la commande `nova` touche au disque.
- **Écarté.**
  - Importer les noms des fonctions, sans celui du module. Ajouter une fonction à un module pourrait casser les programmes qui l'emploient.
  - Un chemin entre guillemets, relatif au fichier. Il faudrait interpréter `..`, les barres et les lettres de disque.
  - Un numéro de fichier dans chaque entrée de la table des positions : plus gros, pour une information qui ne change jamais au milieu d'une fonction.
  - Garder la version 4, sans nom de fichier. La ligne 3 de quel module ?
  - Des modules compilés à part, puis assemblés. Utile pour de gros projets, sans intérêt sous 65 536 octets.
- **Conséquences.** Toutes les fonctions d'un module sont compilées, même inutilisées.
- **Corrigé le 2026-12-23.** Il était écrit ici qu'un programme d'ORIGIN OS est limité à 4 Kio. C'est faux : un bytecode de 585 233 octets y donne le bon résultat. Les seules limites sont celles du format et la place dans l'image. Preuve au [journal](JOURNAL.md), entrée INT-03.
- **Complète** D-031, dont les fonctions restent les mêmes, et D-032 : `nova call` lit aussi un fichier qui importe des modules.
- **Mesuré à la réalisation.** L'exécuteur passe de 30 208 à 30 720 octets, le noyau ne change pas. `examples/planning.nova` et `examples/vagues.nova` font le même calcul en 275 étapes. Le bytecode du premier a 42 octets de plus, pour nommer le module.
- **À revoir** pour des fonctions privées, un autre nom à l'import, ou des bibliothèques partagées entre projets.

## D-035 | Adopté le 2026-12-23 | Vérifier un programme sans l'exécuter

- **Problème.** Pour savoir si un programme est correct, il faut le lancer ou le compiler. Un éditeur ne peut faire ni l'un ni l'autre à chaque touche, et le message destiné à un humain se lit mal depuis un programme.
- **Choix.** `nova check`, contrat dans [VERIFIER](VERIFIER.md) :
  1. L'analyseur de `nova run`, sans variante. Deux analyseurs finiraient par ne plus être d'accord.
  2. Une réponse JSON avec une liste de diagnostics, même si NOVA s'arrête à la première erreur. En montrer plusieurs plus tard ne changera pas le format.
  3. Les positions restent en caractères, comme dans les messages. L'éditeur les convertit, avec une fonction donnée dans le contrat et éprouvée.
  4. Le même objet décrit une erreur dans `nova call --json`, qui gagne la fin du texte en faute.
  5. La liste des modules lus, pour qu'un éditeur sache quand vérifier à nouveau.
- **Écarté.** Des positions en octets ou en unités UTF-16 : l'une ou l'autre conviendrait à certains éditeurs et tromperait les autres. Le protocole LSP : un serveur qui reste ouvert, sans besoin démontré pour des fichiers de 65 536 octets.
- **À revoir** si l'analyseur sait continuer après une erreur, ou si un éditeur a besoin d'un serveur.

## D-036 | Adopté le 2026-12-23 | Des suites de cas pour une bibliothèque

- **Problème.** `nova call` vérifie une réponse à la fois, et c'est à la personne de la relire. Rien ne dit si une bibliothèque modifiée donne encore les bonnes réponses.
- **Choix.** `nova test`, contrat dans [TESTER](TESTER.md) :
  1. Une suite est un fichier à part, avec l'écriture d'un appel NOVA : `duree(30, 4, 12) == 96;`. Un développeur NOVA la lit sans rien apprendre, et l'analyseur existant donne déjà la place des fautes.
  2. Elle ne contient aucune commande, aucun chemin qui remonte, aucun calcul. L'ouvrir ne peut rien lancer d'autre que le source nommé.
  3. Tout est contrôlé avant le premier cas, types des réponses compris. Attendre `0` d'une fonction qui rend un booléen est une faute de la suite, pas un échec.
  4. Le code de retour 6 est réservé à un cas qui échoue. Un script distingue ainsi un calcul faux d'une suite mal écrite.
  5. Tous les cas sont joués, un par un, chacun avec son budget. Seul le premier échec est détaillé.
- **Écarté.** Des blocs `test` dans le langage : ils changeraient NOVA et le bytecode pour un besoin de l'hôte. Un fichier JSON : pénible à écrire à la main, et sa lecture demanderait un analyseur de plus. Un outil Python au-dessus de `nova call` : un lancement par cas, et Python à installer.
- **À revoir** si un éditeur a besoin du rapport en JSON, ou si une bibliothèque demande plus de 1 000 cas.

## D-037 | Adopté le 2026-12-23 | Présenter un source sans rien perdre

- **Problème.** Deux personnes n'écrivent pas les mêmes espaces. Les différences de présentation cachent alors les vraies, et un éditeur ne peut pas remettre un source en ordre.
- **Choix.** `nova fmt`, contrat dans [PRESENTER](PRESENTER.md) :
  1. Le travail part des jetons. L'arbre ne garde pas les commentaires, le lecteur de jetons les donne maintenant à part, sans changer l'analyse.
  2. Le résultat va sur la sortie standard, jamais dans le fichier. Remplacer un source reste le geste de la personne.
  3. Le résultat est relu avant d'être affiché. Un élément ou un commentaire différent arrête `nova` sans rien écrire.
  4. Les coupures de ligne à l'intérieur d'une instruction et les lignes vides restent le choix de l'auteur. Tout le reste est fixé, sans réglage.
  5. `--check` emploie le code 6, comme un cas qui échoue dans `nova test` : le contrôle demandé a eu lieu, sa réponse est non.
- **Écarté.** Reconstruire le source depuis l'arbre : les commentaires seraient à replacer, donc à deviner. Couper les lignes longues : il faudrait des règles bien plus nombreuses, pour des lignes que l'auteur sait couper.
- **À revoir** si un éditeur demande d'écrire dans le fichier, ou si la grammaire gagne une construction qui tient mal sur ces règles.

## D-038 | Adopté le 2026-12-23 | Comparer les moteurs depuis `nova`

- **Problème.** Voir si les deux moteurs s'accordent sur un programme demandait trois commandes, un fichier intermédiaire et une relecture à l'œil. Les témoins Python comparent des programmes au hasard, pas celui que l'on vient d'écrire.
- **Choix.** `nova compare`, contrat dans [COMPARER](COMPARER.md) :
  1. Les deux moteurs sont déjà dans `nova.exe`. Une seule lecture du source leur donne les mêmes octets.
  2. Ils avancent ensemble, chacun dans son fil. Un affichage est comparé dès qu'il existe, puis oublié : la mémoire ne dépend pas de la longueur de la sortie.
  3. Le nombre d'étapes est comparé aussi. Deux moteurs qui affichent la même chose à un coût différent ne sont pas d'accord.
  4. Un `.nvc` peut remplacer celui du source. On peut ainsi voir une vraie différence, et vérifier un bytecode ancien.
  5. Le rapport nomme les fichiers sans leur dossier.
- **Écarté.** Un script Python autour de `run`, `compile` et `exec` : il faudrait distinguer un moteur absent d'un écart, et relire des messages faits pour une personne. Garder les deux sorties entières avant de les comparer : dix millions d'étapes peuvent en écrire plus d'un gibioctet.
- **À revoir** si un troisième moteur apparaît, par exemple du code machine (NOVA-07).

## D-039 | Adopté le 2026-12-23 | Mener un fragment d'EVE jusqu'au noyau

- **Problème.** INT-02 demande qu'un programme écrit par une IA soit vérifié dans ORIGIN OS, pour plusieurs entrées. Le banc d'EVE s'arrête au PC, et l'épreuve d'INT-01 ne joue que nos propres programmes. Le fragment vient d'une autre copie du projet : c'est une donnée non fiable.
- **Choix.** `outils/epreuve_eve.py`, contrat dans [EPREUVE-EVE](EPREUVE-EVE.md) :
  1. Un fichier d'échange court et fermé. Tout ce qui sort du contrat est refusé avant de lancer un programme.
  2. Un seul bytecode par entrée, le même sur le PC et dans le noyau, dans une image neuve. Un programme NOVA ne lit aucune entrée : la valeur de `n` fait partie du source.
  3. Le noyau ne change pas. Il garde ses 10 000 000 d'étapes. Le budget de l'exercice est appliqué sur le PC, puis le coût annoncé par le noyau est comparé au même nombre.
  4. Quatre codes de retour. Une panne de QEMU ou un fichier absent n'est jamais un mauvais résultat du fragment.
  5. La provenance reste une déclaration. Aucun essai ne la transforme en preuve.
- **Écarté.**
  - Donner au noyau le budget de l'exercice. Il faudrait changer l'ordre de démarrage et le noyau, pour une garantie que le coût comparé apporte déjà.
  - Ajouter ces programmes à `outils/integration.py`. Ses 17 cas sont fixes et connus, ceux-ci viennent de l'extérieur.
  - Mettre toutes les entrées dans une seule image. Un défaut sur une entrée pourrait cacher le suivant.
- **À revoir** si un exercice demande plusieurs entrées, des textes, ou plus de 4 000 étapes.

## D-040 | Adopté le 2026-12-28 | Une édition moderne à côté de l'édition historique

- **Problème.** La syntaxe demandée pour NOVA (`6 : points 7 : show`, `is`, `becomes`, blocs fermés par `end`) contredit celle de NOVA-0 à NOVA-4 sur presque chaque ligne. Les programmes, les témoins, le noyau et le banc d'EVE reposent sur l'ancienne.
- **Choix.**
  1. Un source moderne commence par `nova next`. Tout autre source garde exactement le sens et les messages de NOVA-4. L'édition se lit dans les premiers octets, avant toute analyse.
  2. L'édition moderne a sa propre analyse, dans `nova/src/next`. L'ancienne n'est pas touchée : ses 622 programmes de corpus le prouvent à chaque lot.
  3. Un seul programme contrôlé, `typed.rs`, sert de départ à tous les moteurs modernes. L'interpréteur de référence le suit sans rien simplifier.
  4. Les opérations fournies par le langage sont déclarées par une signature écrite en NOVA. Ce qui peut s'écrire en NOVA l'est, dans `library.nova`.
  5. Un module historique importé par un source moderne est refusé, et l'inverse aussi, tant qu'un passage entre les deux n'est pas défini.
- **Écarté.** Étendre l'ancienne grammaire : deux façons d'écrire chaque chose, et des messages qui ne savent plus laquelle conseiller. Remplacer l'ancienne : il faudrait réécrire d'un coup les corpus, les témoins et les images du noyau.
- **À revoir** quand un outil sait convertir un source historique.

## D-041 | Adopté le 2026-12-28 | Essayer le langage dans une machine virtuelle sans disque

- **Problème.** PC-A refuse de lancer un exécutable qui vient d'être construit (règle ASR de Defender). La règle reste en place. Attendre GitHub à chaque essai rend le développement d'un langage impraticable, et la CI ne part que sur `main`.
- **Choix.** Le paquet `guest` est la bibliothèque `nova` construite pour démarrer seule dans QEMU, comme le noyau d'ORIGIN depuis OS-01. `outils/invite.py` lui passe les commandes et les fichiers en mémoire, et lit les réponses sur la console de mise au point. Rien n'est lancé sous Windows, aucun disque ni réseau n'est donné à la machine. `nova/src/command.rs` contient les commandes, sans accès au PC : l'exécutable et le banc emploient le même code.
- **Limites.** Ce banc ne prouve rien de l'exécutable Windows ou Linux, ni de ses durées. Les tests Rust et les exécutables restent vérifiés par GitHub. `nova compare` demande deux fils, que cette machine n'a pas : le banc emploie `compile` puis `exec`.
- **Écarté.** Déplacer ou renommer les exécutables, ou demander une exception : ce serait contourner la règle. Traduire le moteur en Python : ce serait un autre programme.
- **À revoir** si PC-A autorise un jour ces exécutables.

## D-042 | Adopté le 2026-12-28 | Produire un exécutable en passant par Rust

- **Problème.** Un programme moderne doit devenir un exécutable qui se déplace seul. Les PC du projet ont `rustc` et son éditeur de liens, déjà nécessaires pour construire NOVA, mais ni compilateur C, ni LLVM séparé. D-007 écarte toute dépendance.
- **Choix.**
  1. `nova build` traduit le programme contrôlé (`typed.rs`) en Rust, puis lance `rustc`. **Ce n'est pas un générateur de code machine indépendant** : la qualité finale vient de LLVM. Une comparaison avec Rust mesure donc surtout ce que la traduction ajoute.
  2. Le Rust produit interdit `unsafe`. Une erreur de possession ou d'emprunt dans la traduction est alors refusée par `rustc`, au lieu de donner un exécutable faux.
  3. Les règles de NOVA (débordement, case absente, division, conversion, profondeur) sont écrites dans le programme. Les contrôles de `rustc` sont coupés, pour que rien ne dépende de son profil.
  4. `runtime.rs` (affichage, textes, tables, messages) est le même fichier pour l'interpréteur et pour les exécutables. Il est joint tel quel.
  5. La construction a lieu dans un dossier temporaire. Le résultat n'est mis à sa place qu'en cas de succès : un exécutable plus ancien n'est ni modifié, ni lancé à sa place.
  6. Sur PC-A, `outils/natif.py` réunit les programmes produits dans une seule image pour QEMU (D-041). GitHub exécute les vrais fichiers.
- **Limites.** `rustc` est nécessaire sur le PC qui construit, pas sur celui qui exécute. Une faute nomme le fichier source, sans son dossier.
- **Écarté.** Émettre du C : aucun compilateur ici, et il faudrait neutraliser ses comportements non définis. Écrire un générateur x86-64 et ses formats d'exécutable : bien plus long, pour un premier résultat plus lent. Cranelift : une dépendance.
- **À revoir** quand un PC sans Rust doit construire, ou si ORIGIN OS doit charger du code machine (NOVA-07).

## D-043 | Adopté le 2026-12-28 | Une fenêtre est une page que le programme sert lui-même

- **Problème.** Un jeu demande des formes à l'écran et des touches tenues. Une fenêtre du système demande une bibliothèque (D-007 l'écarte) ou des appels `unsafe`, différents sous Windows et sous Linux.
- **Choix.** `nova.window`, écrit en NOVA, sert une page sur `127.0.0.1` et lui parle par WebSocket. La page est la même pour tous les programmes : elle dessine les formes reçues et rend les touches. Elle demande chaque image quand la précédente est affichée, donc une page lente ne fait rien attendre. Tout ce qui se décide l'est par le programme.
- **Protections.** Le port n'écoute que sur ce PC. Une autre page du navigateur est refusée par son origine, une autre adresse par son nom d'hôte. Une demande de plus de 8 192 octets, un message de plus de 256 octets ou une dix-septième page sont refusés.
- **Limites.** Il faut un navigateur, et l'ouvrir à l'adresse affichée. Ce n'est pas une fenêtre du système. Ni image, ni son, ni souris pour l'instant.
- **Écarté.** Un terminal : ni touche tenue, ni forme. Appeler Win32 depuis le Rust produit : `unsafe`, et rien sous Linux.
- **À revoir** si le langage sait un jour appeler une bibliothèque du système.

## D-044 | Adopté le 2026-12-28 | Un module se cherche d'abord à côté de qui l'apporte

- **Problème.** Les modules se cherchaient depuis le dossier du programme principal seulement. Un dossier de modules ne pouvait donc pas être employé par un programme placé ailleurs.
- **Choix.** `bring regles` cherche à côté du fichier qui l'écrit, puis depuis la racine. Un module du langage s'écrit `nova.nom` et ne vient que du langage. `bring "page.html" as page` donne le contenu d'un fichier texte voisin, lu à la compilation : un exécutable le contient et se déplace seul.
- **Limites.** Un fichier joint est un voisin, sans chemin, en UTF-8.

## D-045 | Adopté le 2026-12-28 | Relier la machine du banc aux connexions de ce PC

- **Problème.** Un jeu ou un serveur ne s'éprouve pas entièrement par un scénario écrit d'avance, et PC-A ne lance pas les programmes qu'il vient de construire.
- **Choix.** La machine n'a toujours ni disque, ni réseau. `outils/direct.py` lui parle par une ligne série et tient les connexions à sa place, sur `127.0.0.1` seulement. L'horloge du programme suit alors celle du PC.
- **Limites.** Ces durées sont celles d'une machine émulée, qui calcule les réels par logiciel. Elles montrent que le jeu se joue, pas ce que vaut un exécutable.

## D-046 | Adopté le 2026-12-29 | Réunir les étapes d'une chaîne en un parcours

- **Problème.** `values : keep positive : map double : sum` demandait un parcours et une liste par étape. L'écriture la plus lisible était la plus chère.
- **Choix.** Le sens ne change pas : chaque étape finit avant la suivante, et l'interpréteur le fait vraiment. `nova build` réunit les étapes en un parcours quand une au plus peut s'arrêter sur une faute ou agir hors du calcul (`fusion.rs`). `sum` peut déborder sans l'empêcher : les étapes d'avant finissent alors leur parcours avant que la faute soit annoncée. De même pour `any` et `all`, qui connaissent parfois la réponse avant la fin.
- **Visible.** `nova cost fichier.nova` dit, pour chaque chaîne, le nombre de parcours et de listes, et l'endroit des deux calculs qui empêchent d'en faire un seul. `nova build --simple` renonce à la réunion, pour comparer.
- **Limites.** Une règle récursive, une boucle `while` ou une action reçue comptent comme visibles, même si elles ne le sont pas. `joined`, `sorted` et `first` reçoivent toujours une vraie liste.
- **Écarté.** Des vues paresseuses dans le langage : la première faute dépendrait alors de qui lit le résultat.
