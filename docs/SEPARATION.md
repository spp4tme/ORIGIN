# ORIGIN | Séparer les programmes du noyau

Contrat de SYS-08, écrit avant le code. Le choix est expliqué en D-030.

## Trois protections à ne pas confondre

1. **Le contrôle du fichier.** Le vérificateur NVC refuse un bytecode incohérent. Il prouve que le fichier est bien formé, rien de plus.
2. **La machine virtuelle.** Un programme NOVA ne connaît que sa pile et ses variables. C'est une propriété du code de cette machine : un défaut chez elle la ferait tomber.
3. **Le processeur.** Le programme et la machine virtuelle qui l'exécute tournent au niveau 3, le moins privilégié, avec leurs propres tables de pages. Un défaut de la machine virtuelle elle-même ne touche alors ni le noyau, ni une autre tâche. C'est ce que SYS-08 ajoute.

## Qui exécute quoi

L'**exécuteur** (`runner/`) est un petit programme séparé, rangé dans l'image à côté du noyau. Il contient la machine virtuelle, contrôle le fichier NVC et l'exécute. Le noyau ne lit plus aucun bytecode : il crée une tâche, lui donne du temps, répond à ses demandes et reprend sa mémoire.

## À qui appartient la mémoire

| Mémoire | Noyau | Une tâche | Les autres tâches |
| --- | --- | --- | --- |
| Noyau, sa pile, toutes les tables de pages, écran, appareils | tout | rien | rien |
| Code et constantes de l'exécuteur, seules pages partagées | tout | lire, exécuter le code | de même |
| Données et pile de la tâche | tout | lire, écrire | rien |
| Copie du fichier NVC | tout | lire | rien |

- Toutes les tâches voient les mêmes adresses, à partir de `0x4000_0000_0000`. Derrière, chacune a sa propre mémoire, dans des pages remises à zéro avant de servir.
- Aucune page n'est à la fois modifiable et exécutable. Une page interdite borde chaque côté de la pile.
- Le noyau ne suit jamais une adresse donnée par une tâche. Il la cherche dans la liste des pages de cette tâche, puis copie avant de contrôler.

## Services

Une tâche demande un service avec l'interruption 48, la seule qu'elle puisse provoquer. Le registre `rax` porte le numéro, puis la réponse. `rdi` porte le nombre d'étapes faites : un renseignement montré par `jobs`, jamais une décision.

| Numéro | Service | Arguments | Effet |
| --- | --- | --- | --- |
| 1 | Rendre la main | - | Le tour est fini |
| 2 | Afficher | `rsi` adresse, `rdx` octets | Une ligne, précédée du nom de la tâche si elle est en arrière-plan |
| 3 | Finir | - | La tâche est terminée |
| 4 | Échouer | `rsi`, `rdx` : le message | La tâche s'arrête, son message s'affiche en erreur |
| 5 | Refuser | `rsi`, `rdx` : le message | De même, pour un fichier qui n'est pas un programme |

Un texte occupe 256 octets au plus, en UTF-8, sans signe de commande : une tâche ne peut donc ni colorer, ni effacer, ni écrire sur la ligne d'une autre. Une demande mal formée ne change rien et la tâche continue, avec un motif dans `rax` :

| Réponse | Motif |
| --- | --- |
| 0 | Demande acceptée |
| 1 | Service inconnu |
| 2 | Texte trop long |
| 3 | Texte en dehors de la mémoire de la tâche |
| 4 | Ce n'est pas du texte |

Il n'y a aucun autre accès : ni appareil, ni fichier, ni réseau, ni mémoire partagée.

## Temps

Une tâche rend la main d'elle-même toutes les 10 000 étapes. Si elle ne le fait pas, l'horloge la lui reprend au bout de deux tops, soit 20 millisecondes au plus. Elle ne choisit ni son tour, ni sa durée, ni la limite de la validation automatique.

## Fautes

- **D'une tâche** : elle s'arrête, avec le numéro de la faute, son nom et l'endroit. Sa mémoire revient. Le terminal et les autres tâches continuent.
- **Du noyau**, ou du matériel pendant une tâche (faute double, alerte du matériel, table de pages abîmée) : la machine s'arrête comme avant, avec son diagnostic. Rien n'est attribué à la tâche.

## Ce qui n'est pas protégé

- Un défaut du noyau. Il garde tous les droits et reste seul juge.
- Le temps, en partie : une tâche hostile peut prendre 20 millisecondes à chaque tour quand un programme NOVA en prend moins de 5.
- Les fuites par la durée des accès (caches, prédictions). Aucune mesure n'est prise.
- Les adresses du noyau. Une instruction du processeur les révèle à tous, sans permettre d'y toucher.
- La mémoire touchée directement par un appareil. Le noyau n'en pilote aucun de ce genre.

Ce n'est pas une promesse de sécurité générale. C'est une séparation vérifiée, propriété par propriété, dans une machine virtuelle jetable.

## Ce qui est vérifié

| Propriété | Essai |
| --- | --- |
| Droits de chaque page, demandes, limites, manque de mémoire, attribution des fautes | `cargo test -p origin-system`, face à un processeur de papier |
| 58 tentatives : mémoire du noyau et d'une autre tâche, instructions réservées, ports, interruptions, boucles, mauvaises demandes, restes du programme précédent | Image `separation`, où la sonde `runner/src/probe.rs` remplace l'exécuteur. Un calcul témoin doit finir juste |
| Niveau 3, pages ouvertes, rien de modifiable en commun | Image `voisines`, où QEMU, figé en plein calcul, montre ses registres et ses tables |
| Le terminal répond pendant une faute ou une boucle hostile, la mémoire revient | Image `voisines` |
| Exécuteur absent ou remplacé par un autre fichier | Images `sans-executeur` et `executeur-abime` |

Ces deux premières images ont aussi été présentées à dix-neuf noyaux volontairement fautifs, un défaut chacun. Toutes les fautes ont été remarquées.

Deux tentatives sont refusées par une autre faute dans QEMU 8.2 que dans QEMU 11.2 : lire une adresse impossible et exécuter l'octet `F1`. Le témoin accepte les deux réponses, et seulement celles-là.
