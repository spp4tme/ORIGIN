# ORIGIN | Plan de démarrage du noyau

Ce plan sert OS-01 (construire l'image), OS-02 (la démarrer) et INT-01 (y exécuter un programme NOVA). Le choix technique est la décision D-010, dans [les décisions](DECISIONS.md). Le noyau est écrit dans `kernel/`. Il a démarré pour la première fois le 2026-12-22, dans QEMU 8.2.2 sur une machine de GitHub, puis le même jour dans QEMU 11.2.0 sous Windows.

## Voie retenue : une application UEFI en Rust

L'UEFI est le micrologiciel qui démarre les PC actuels. Il sait lire un volume FAT et y lancer un fichier `BOOTX64.EFI`. Rust sait produire ce fichier directement. Le noyau est donc ce fichier, sans chargeur intermédiaire.

1. QEMU lance un micrologiciel UEFI, livré avec lui.
2. Le micrologiciel lit l'image du projet et lance `EFI\BOOT\BOOTX64.EFI`.
3. Le noyau lui demande de lire ses ordres et ses programmes NOVA, s'ils existent, puis appelle `ExitBootServices`. Le micrologiciel cesse alors de piloter la machine.
4. Le noyau configure lui-même le premier port série, à l'adresse `0x3F8`, et y écrit son marqueur.
5. Il exécute le programme NOVA avec la machine virtuelle de `nova-vm`.
6. Il demande l'extinction de la machine par `ResetSystem`, l'un des rares services encore permis.

L'ordre des étapes 3 et 4 compte. Un marqueur écrit avant `ExitBootServices` montrerait une application lancée par le micrologiciel, pas un noyau maître de la machine.

## Voies comparées

| Voie | Ce qu'il faut en plus | Avantage | Pourquoi elle est écartée |
| --- | --- | --- | --- |
| Application UEFI | Cible Rust `x86_64-unknown-uefi` | Aucun code étranger dans l'image. Le même fichier peut démarrer ailleurs que dans QEMU | Retenue |
| Option `-kernel` de QEMU | Cible `x86_64-unknown-none`, assembleur | Ni image ni micrologiciel | Propre à QEMU. Le format multiboot démarre en 32 bits, il faut écrire le passage en 64 bits |
| Limine | Cible `x86_64-unknown-none`, programme Limine | Fournit carte mémoire et écran | Un programme tiers de plus à télécharger et à suivre |
| Bibliothèque `bootloader` | Compilateur Rust instable, composant `llvm-tools-preview` | BIOS et UEFI | Contredit D-007 et la version stable de Rust |

## Image

`outils/image.py` écrit un volume FAT16 brut de 8 Mio. Aucun outil externe, aucun disque monté. Dates, numéro de série et ordre des fichiers sont fixes.

```powershell
py -3 outils/image.py --construire
```

La commande compile le noyau deux fois depuis un dossier vide, compare les deux fichiers octet pour octet, puis produit une image par essai dans `target/image` :

| Image | Contenu | Sert à |
| --- | --- | --- |
| `origin.img` | Le noyau, sans programme | Démarrer |
| `panique.img` | Le noyau et l'ordre de paniquer | Vérifier que le lanceur voit une panique |
| `instruction.img`, `division.img`, `page.img`, `pile.img` | Le noyau et l'ordre de commettre cette faute | Vérifier que le noyau la nomme |
| `zero.img`, `code.img`, `constante.img`, `donnee.img` | Le noyau et l'ordre de faire un accès interdit | Vérifier que chaque page a les bons droits |
| `recursion.img` | Le noyau et l'ordre de s'appeler sans fin | Vérifier que la pile ne déborde pas ailleurs |
| `memoire.img` | Le noyau et l'ordre de tout emprunter | Vérifier que chaque page libre se prête et se rend |
| `ecran.img` | Le noyau et l'ordre de remplir l'écran | Comparer l'affichage à un second dessin |
| `accueil.img` | Le noyau et l'ordre de montrer l'écran de démarrage | Comparer le logo à son dessin, à chaque étape |
| `clavier.img` | Le noyau et l'ordre de nommer chaque touche | Comparer à la table d'un clavier français |
| `interactif.img` | Le noyau et l'ordre d'ouvrir le terminal | Taper chaque commande et vérifier l'écran |
| `programmes.img` | Le noyau, l'ordre d'ouvrir le terminal et dix programmes | Lancer chacun d'eux, interrompre ceux qui ne finissent pas |
| `catalogue.img` | De même, avec 66 programmes | Vérifier que les 64 premiers sont gardés et les autres comptés |
| `taches.img` | De même, avec deux programmes sans fin, un fautif et un long | Faire tourner plusieurs programmes à la fois |
| `etroit.img` | De même, avec sept pages libres | Vérifier le refus d'une tâche faute de mémoire, et que chaque page revient |
| `visible.img` | Le noyau et l'ordre d'échouer, terminal ouvert | Vérifier que la cause reste à l'écran |
| `horloge.img` | Le noyau et l'ordre de mesurer son horloge | Comparer deux sources de temps du PC |
| `temps.img` | Le noyau et une boucle sans fin | Vérifier qu'il l'arrête après 2 secondes |
| `vide.img` | Rien | Vérifier que le lanceur ne croit pas un succès sans noyau |

Sans rien démarrer, elle vérifie l'en-tête du noyau (PE32+ pour x86-64, application EFI, aucune bibliothèque extérieure, déplaçable en mémoire, point d'entrée dans le code) et relit chaque image avec un lecteur FAT écrit à part. Le fichier relu doit être identique à celui du compilateur.

Trois choix rendent les octets reproductibles, y compris d'un dossier à l'autre. L'option `/brepro` remplace la date par une empreinte. L'option `/debug:none` écarte le fichier de débogage, dont le chemin finissait dans le noyau. Le noyau et `nova-vm` appartiennent au même espace de travail Cargo, qui les nomme alors par leur chemin relatif et non par leur place sur le disque (D-016). Pour le vérifier, la seconde construction part d'une copie des sources rangée ailleurs.

Entre Windows et Linux, l'empreinte change sans que le code change : les messages de panique citent les sources avec `\` ou `/`, et l'empreinte interne suit. `py -3 outils/image.py --comparer A.efi B.efi` vérifie que rien d'autre ne diffère (D-016).

**Sans la cible UEFI**, `--construire --controle` compile le même noyau pour la cible Windows, avec l'éditeur de liens et les options de la cible UEFI (D-014). L'en-tête et le code sont vrais, mais quelques fonctions de base manquent. Ces images, nommées `controle-*.img`, éprouvent la construction. Elles ne démarreraient pas.

## Démarrage vérifié

`outils/demarrer.py` reconstruit les images, puis donne à chacune une VM neuve et un dossier neuf dans `target/demarrage`. La VM travaille sur une copie de l'image, sans réseau. Le lanceur n'arrête que le processus qu'il a créé.

```powershell
py -3 outils/demarrer.py --demarrer
```

Le noyau doit écrire ces quatre lignes sur le port série, puis éteindre la machine. La quantité de mémoire dépend du micrologiciel, elle doit seulement être positive.

```text
ORIGIN noyau 0.1.0
ORIGIN memoire 245000 Kio
ORIGIN programme absent
ORIGIN fin
```

QEMU enregistre le port série dans `trace.txt`. Le lanceur lit ce fichier et n'y écrit jamais. Le micrologiciel utilise le même port avant le noyau, puis se tait : tout ce qui suit la première ligne `ORIGIN` vient du noyau et doit être attendu.

| Verdict | Condition, examinée dans cet ordre |
| --- | --- |
| PANIQUE | La trace contient une ligne `ORIGIN panique` |
| FAUTE | La trace contient une ligne `ORIGIN faute` |
| DÉLAI DÉPASSÉ | La VM tourne encore à la fin du délai, même si le marqueur est là |
| LANCEMENT IMPOSSIBLE | QEMU, le micrologiciel ou l'image manque, ou QEMU rend une erreur |
| RÉUSSI | Les lignes attendues, dans l'ordre et une seule fois, puis une extinction dans le délai |
| TRACE INCORRECTE | La VM s'éteint sans cette trace exacte : ligne absente, répétée ou imprévue |

Verdicts attendus : RÉUSSI pour `origin.img`, `ecran.img`, `accueil.img`, `clavier.img`, `interactif.img`, `programmes.img`, `catalogue.img`, `taches.img`, `etroit.img`, `separation.img`, `voisines.img`, `sans-executeur.img`, `executeur-abime.img`, `memoire.img`, `horloge.img` et `temps.img`, PANIQUE pour `panique.img`, FAUTE pour les images de fautes, DÉLAI DÉPASSÉ pour `vide.img`, où le micrologiciel attend en vain de quoi démarrer. Après une panique ou une faute, la dernière ligne de la trace doit aussi être celle prévue.

`py -3 outils/demarrer.py` éprouve le lanceur sans QEMU, avec un faux processus qui joue une trentaine de situations : trace vide, trace d'un essai précédent, marqueur répété ou cité dans une autre ligne, panique, blocage, erreur, fichier manquant.

## Fautes du processeur

Le noyau installe ses propres tables dès que le micrologiciel est écarté. Quand le processeur refuse une instruction, la trace dit laquelle et pourquoi, puis la machine s'éteint :

```text
ORIGIN faute 14 accès mémoire refusé, en noyau+0x2530, écriture en 0x700000000000, page absente
```

L'endroit est compté depuis le début du noyau, car le micrologiciel le place où il veut en mémoire. Une faute double, qui arrive quand la pile est inutilisable, est racontée depuis une pile de secours.

Les essais demandent une faute précise avec `ORIGIN\BOOT.TXT`, un fichier de l'image (D-020). Sans ce fichier, le noyau se comporte comme décrit plus haut.

## Mémoire

Dès que le micrologiciel est écarté, le noyau écrit ses propres tables de pages (D-022). Il quitte ensuite la pile du micrologiciel pour la sienne.

| Zone | Droits |
| --- | --- |
| Code du noyau | Lecture, exécution |
| Constantes et en-tête du noyau | Lecture |
| Données, pile, mémoire libre | Lecture, écriture |
| Code du micrologiciel encore utile | Tous |
| Adresse zéro, page sous la pile, adresses sans mémoire | Aucun |

Un accès interdit est une faute, racontée comme les autres. Une pile épuisée se reconnaît à l'adresse refusée :

```text
ORIGIN faute 14 accès mémoire refusé, en noyau+0x3ebe, écriture en noyau+0x4780, page protégée
ORIGIN faute 8 faute double, en noyau+0x3b07, pile épuisée
```

La mémoire libre se prête par pages de 4 Kio et se rend. La ligne `ORIGIN memoire` annonce ce qu'il en reste une fois le noyau servi. `memoire.img` emprunte tout, écrit un numéro dans chaque page, relit les numéros et rend tout.

## Interruptions et horloge

Le noyau règle ensuite le contrôleur d'interruptions et un minuteur qui le réveille 100 fois par seconde (D-021). Une interruption sauve les registres, avance le compteur de temps, puis rend la main au code interrompu. Celles que personne n'attend n'ont aucun effet.

`horloge.img` compte les tops entre deux secondes de l'horloge du calendrier, qui a sa propre source de temps. Le résultat doit être de 100, à 10 près :

```text
ORIGIN interruption imprevue sans effet
ORIGIN horloge 100 tops par seconde
```

`temps.img` contient `while true {}`. Le noyau exécute ce programme par tranches de 1 000 étapes, regarde l'heure entre deux, et l'arrête après 2 secondes. Le mode automatique garde sa limite en nombre d'étapes, qui donne toujours exactement le même résultat.

## Écran

Avant de l'écarter, le noyau demande au micrologiciel où se trouvent les points de l'écran et comment ils sont rangés (D-024). Il y peint ensuite lui-même une grille de texte, avec la police du projet. Sans écran, il continue sur le port série : c'est le cas en validation automatique.

`ecran.img` démarre sur une machine dotée d'un écran. Le lanceur la fige, la photographie, puis `outils/ecran.py` redessine l'écran d'après la copie envoyée sur le port série. Les deux images doivent être identiques, point par point.

```powershell
py -3 outils/ecran.py
```

Cette commande éprouve le témoin avec des captures abîmées. Pour voir une capture et son texte : `py -3 outils/ecran.py --montrer CAPTURE.ppm IMAGE.png`. Pour voir la police : `py -3 outils/dessin.py --planche IMAGE.png`.

### Écran de démarrage

Un point lumineux fait le tour du logo et trace l'anneau derrière lui. Il n'avance que lorsqu'une vérification réelle est finie :

1. **Mémoire.** Chaque page libre est prêtée, numérotée, relue puis rendue.
2. **Clavier.** Il doit répondre à l'ordre de se mettre en marche.
3. **Horloge.** Le minuteur est comparé à une seconde entière de l'horloge du calendrier. Cette mesure se fait pendant le tracé.

Chaque étape franchie s'écrit aussi dans la trace, avec le nombre de pas du point sur les 256 d'un tour : `ORIGIN accueil 85 Mémoire : 200 Mio disponibles`. Le témoin redessine l'écran à partir de cette seule ligne.

N'importe quelle touche abrège cet écran.

## Clavier

Le contrôleur 8042 signale chaque touche par une interruption. Le noyau range son code, puis le traduit avec la disposition française (D-025).

`clavier.img` attend des touches et les nomme sur le port série. QEMU les presse à la demande du lanceur : chacune seule, avec Maj, avec AltGr, sous verrouillage, puis les accents, les touches spéciales et le pavé numérique. La trace doit correspondre exactement à la table de `outils/clavier.py`, écrite à part de celle du noyau.

## Mode interactif

Avec l'ordre `interactif` dans `ORIGIN\BOOT.TXT`, le noyau montre l'écran de démarrage puis ouvre un terminal, qui reste ouvert jusqu'à `shutdown` ou `reboot` (D-020, D-026). `ORIGIN.cmd` construit une telle image et l'ouvre dans une fenêtre (D-028). Les commandes et les touches sont dans [le mode d'emploi](ORIGIN-OS.md).

Si le noyau échoue, la cause s'affiche dans un bandeau rouge, et une touche redémarre la machine. En validation automatique, une panne éteint toujours la machine aussitôt.

Les programmes sont les fichiers `.nvc` du dossier `ORIGIN\PROGRAMS`, lus avant de quitter le micrologiciel (D-027). Ils s'exécutent sans limite d'étapes, avec les mêmes messages d'erreur que `nova exec`.

Avec `start`, un programme devient une tâche. Huit tâches au plus se partagent le temps avec le terminal et le programme lancé par `run`, à tour de rôle (D-029). Chacune a sa propre mémoire, 40 Kio prêtés puis rendus.

`programmes.img` lance quatorze programmes et compare chaque résultat à celui du témoin NVC-3. `interactif.img` joue une session entière. QEMU tape, et `outils/session.py` vérifie tout le texte de l'écran à chaque étape, puis compare une capture à son propre dessin.

`taches.img` montre en un seul démarrage qu'un calcul finit juste pendant que deux boucles sans fin tournent, même interrompu dans ses fonctions, qu'une division par zéro n'arrête que son programme, et qu'une tâche bavarde laisse la ligne en cours intacte. `outils/taches.py` range les lignes par numéro de tâche. Il ne fixe pas l'ordre entre deux tâches, mais celui de chacune doit être exactement celui du témoin, pour le même nombre d'étapes. Sans QEMU, il s'éprouve sur un noyau de papier auquel on donne ses défauts un par un :

```powershell
py -3 outils/taches.py
```

## Programmes sans droits

Le noyau n'exécute lui-même aucun programme. `ORIGIN\RUNNER.BIN`, l'exécuteur, contient la machine virtuelle NOVA. Le noyau en lance un par programme, au niveau de privilège le plus bas, avec sa propre mémoire (D-030, [SEPARATION](SEPARATION.md)).

Dans `separation.img` et `voisines.img`, une sonde prend la place de l'exécuteur et tente ce qui est interdit. `outils/separation.py` dit ce qui doit en sortir. L'essai se rejoue seul :

```powershell
py -3 outils/demarrer.py --demarrer separation voisines
```

## Les fondations ensemble

`voisines.img` réunit en une seule session ce qui a été construit séparément (SYS-01) : un terminal, de vrais calculs, un programme qui garde un secret et un autre qui le cherche, une division par zéro, quatre fautes et une boucle qui ne rend jamais la main.

| Ce qui doit tenir | Dans cette session | Essai propre |
| --- | --- | --- |
| Fautes (SYS-04) | Chaque faute n'arrête que son programme, avec son motif et son numéro | Images de fautes, pour celles du noyau |
| Temps (SYS-05) | L'horloge du noyau suit celle du PC à deux secondes près, même quand un programme tente de l'arrêter | `horloge` |
| Mémoire (SYS-06) | 40 Kio par programme, tout revient à la fin | `memoire`, `etroit` |
| Tâches (SYS-07) | Le long calcul finit juste, l'invite revient en moins d'une seconde | `taches` |
| Séparation (SYS-08) | Le secret n'est jamais trouvé, QEMU voit les programmes au niveau 3 dans des pages à eux | `separation` |

Limites connues : un seul cœur, huit programmes, aucune écriture de fichier, et ce que [SEPARATION](SEPARATION.md) dit ne pas protéger.

## Programme embarqué

En validation automatique, le noyau fait exécuter `ORIGIN\INIT.NVC`. C'est un fichier comme un autre, donc non fiable : la machine virtuelle le contrôle en entier avant la première instruction. Il a dix millions d'étapes, comme avec `nova exec`, et une minute. Une boucle sans fin ne bloque donc pas le noyau.

Avec l'exemple à 6 tours, la ligne « programme absent » laisse la place à ces trois lignes :

```text
ORIGIN programme 7960D991
42
ORIGIN programme fini 6 etapes
```

| Ligne du noyau | Sens |
| --- | --- |
| `ORIGIN programme <empreinte>` | Fichier trouvé, avec la somme de contrôle calculée par le noyau. Elle relie la trace au fichier compilé |
| `ORIGIN programme fini <n> etapes` | Fin normale |
| `ORIGIN programme arrete <erreur>` | Arrêt en cours de route, avec le texte de `nova exec` |
| `ORIGIN programme refuse <erreur>` | Fichier refusé, avec le texte de `nova exec` |
| `ORIGIN programme impossible <raison>` | L'exécuteur est absent ou refusé, rien n'a été lancé |
| `ORIGIN programme illisible <code>` | Le fichier existe peut-être, mais le micrologiciel n'a pas pu le lire |

`outils/integration.py` mène dix-sept programmes du source à la trace : 6 tours, 9 tours, les nombres premiers jusqu'à 30, des booléens, un fichier de version 1, des appels emboîtés, un débordement, deux divisions par zéro dont une au fond de deux fonctions, des textes, des durées de réponse, une case qui n'existe pas, un programme en deux fichiers, une erreur dans un module, un programme qui écrit les mêmes mots que le noyau, une boucle sans fin et un fichier abîmé.

```powershell
py -3 outils/integration.py --moteur target/release/nova.exe
```

Sur une machine qui ne peut pas lancer `nova`, `--moteur temoin` met le témoin Python à la place de l'hôte. Le noyau reste le vrai.

Pour chacun, `nova` compile et exécute sur l'hôte, puis une image neuve démarre. Trois résultats doivent être identiques : celui calculé à la main, celui de l'hôte et celui du noyau. Le fichier compilé doit aussi être celui du témoin Python.

## Contraintes du noyau

- Il ne fait pas partie des commandes hôtes. `cargo test` ne doit jamais essayer de le construire pour Windows. `kernel` est donc absent des paquets par défaut de l'espace de travail. Il se construit depuis son dossier, avec le profil `kernel`.
- Il a besoin de code `unsafe` pour parler au port série et au micrologiciel. Ces lignes restent dans le dossier `kernel/src/machine`. L'exécuteur en a quelques-unes, pour entrer et pour parler au noyau. Le reste du projet se l'interdit.
- Le compilateur vérifie la place de chaque champ lu dans les tables du micrologiciel. Un décalage faux appellerait une autre fonction.
- La cible UEFI désactive par défaut MMX, SSE et le calcul flottant. NOVA n'utilise que des entiers, ce n'est pas gênant.
- Pas de tas. La VM NOVA est conçue pour s'en passer. Les zones de taille connue (carte mémoire, pile de la VM) sont réservées dans l'image du noyau, et les fichiers lus occupent une mémoire demandée au micrologiciel. Les autres se prêtent par pages.
- Ce que le noyau décide sans toucher au matériel va dans `system`, testé sur le PC.
- Le micrologiciel lit les programmes avant de partir (D-015, D-027). Le noyau n'a donc ni pilote de disque ni lecteur FAT.

## Outils requis

| Outil | Sert à | Source et taille | PC-A |
| --- | --- | --- | --- |
| Cible Rust `x86_64-unknown-uefi` | Construire l'image | Serveur officiel de Rust, 25,1 Mo pour Rust 1.100.0 | Présente |
| QEMU 11.2.0, micrologiciel compris | Démarrer l'image | `qemu.weilnetz.de`, source indiquée par qemu.org, 190,0 Mo | Présent |

Anthony les a installés sur PC-A le 2026-12-22. GitHub les installe sur ses propres machines à chaque exécution.

## Ce que les premiers démarrages ont montré

Relevé sur GitHub avec QEMU 8.2.2, son émulation logicielle et le micrologiciel OVMF d'Ubuntu 24.04.

- QEMU accepte toutes les options du lanceur.
- Le micrologiciel lit un volume FAT sans table de partitions.
- L'extinction par `ResetSystem` fonctionne.
- Un démarrage complet prend 1,5 à 2,4 secondes selon les exécutions. Le délai par défaut est maintenant de 90 secondes, la démonstration des tâches en demande 25.
- Une boucle sans fin, arrêtée à dix millions d'étapes, prend 3,5 secondes de l'allumage à l'extinction.
- Le micrologiciel laisse environ 212 400 Kio libres sur les 256 Mio de la machine.

Avec QEMU 11.2.0 pour Windows, sur PC-A : mêmes verdicts et mêmes traces. `origin` prend 2,0 à 2,2 secondes et dispose de 206 592 Kio.

## Sources

Consultées le 2026-12-22. La spécification UEFI n'a pas pu être relue, son site refuse la lecture automatique. Les faits qui en dépendent ont été recoupés avec la documentation des bibliothèques Rust `uefi` et `uefi-raw`.

- [Cible UEFI de Rust](https://doc.rust-lang.org/rustc/platform-support/unknown-uefi.html), aussi livrée avec Rust
- [Démarrer une application UEFI dans QEMU](https://rust-osdev.github.io/uefi-rs/tutorial/vm.html)
- [Sortie des services de démarrage](https://docs.rs/uefi/latest/uefi/boot/fn.exit_boot_services.html) et [extinction](https://docs.rs/uefi/latest/uefi/runtime/fn.reset.html)
- [Options de QEMU](https://www.qemu.org/docs/master/system/invocation.html) et [téléchargements](https://www.qemu.org/download/)
- [Bibliothèque bootloader](https://github.com/rust-osdev/bootloader) et [Limine](https://github.com/limine-bootloader/limine)
