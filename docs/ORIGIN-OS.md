# ORIGIN OS | Mode d'emploi

ORIGIN OS s'ouvre dans une fenêtre de Windows, comme un ordinateur à part. Il ne touche ni au disque, ni au démarrage du PC. Fermer la fenêtre suffit pour tout arrêter.

Il montre un écran de démarrage, puis un terminal qui exécute des programmes NOVA, plusieurs à la fois si l'on veut. C'est un système expérimental : il n'a encore ni fichiers modifiables, ni réseau, ni souris.

## Préparer le PC, une seule fois

| Outil | Commande PowerShell |
| --- | --- |
| Python | `winget install Python.Python.3.12` |
| Rust | `winget install Rustlang.Rustup` |
| Cible UEFI de Rust, dans une nouvelle fenêtre | `rustup target add x86_64-unknown-uefi` |
| QEMU, la machine virtuelle | `winget install SoftwareFreedomConservancy.QEMU` |

Rien d'autre ne s'installe et rien ne se télécharge ensuite. S'il manque un outil, le lanceur donne son nom et sa commande.

## Ouvrir ORIGIN OS

Double-cliquer sur `ORIGIN.cmd`, à la racine du projet. Une fenêtre de commandes construit l'image, puis ORIGIN OS s'ouvre dans la sienne. La première construction est la plus longue.

Une touche abrège l'écran de démarrage. Pour finir, taper `shutdown`.

## Commandes

| Commande | Effet |
| --- | --- |
| `help` | Montre la liste des commandes |
| `clear` | Vide l'écran |
| `programs` | Montre les programmes NOVA de l'image |
| `run <nom>` | Exécute un programme et attend sa fin |
| `start <nom>` | Lance une tâche : le même programme, mais en arrière-plan. L'invite revient aussitôt |
| `jobs` | Montre les tâches en cours, avec leur numéro et leurs étapes |
| `stop <numéro>` | Arrête une tâche, et elle seule |
| `version` | Donne les versions du système et de NOVA |
| `memory` | Donne la mémoire libre, la mémoire occupée et la part des tâches |
| `uptime` | Donne le temps écoulé depuis le démarrage |
| `reboot` | Redémarre la machine virtuelle |
| `shutdown` | L'éteint et ferme la fenêtre |

| Touche | Effet |
| --- | --- |
| Flèches haut et bas | Retrouver les seize dernières lignes |
| Flèches gauche et droite, Début, Fin | Se déplacer dans la ligne |
| Échap | Effacer la ligne |
| Ctrl+C | Abandonner la ligne, ou interrompre un programme lancé avec `run`. Les tâches continuent |
| Ctrl+L | Vider l'écran sans perdre la ligne |

Le clavier est français, accents compris. Dans la fenêtre, Ctrl+Alt+F passe en plein écran et en revient.

## Faire tourner plusieurs programmes

```text
origin> start somme
[1 somme] Lancé.
[1 somme] 50005000
[1 somme] Terminé. Étapes : 130 010.
```

Chaque ligne d'une tâche commence par son numéro et son nom. Elle peut arriver pendant que vous tapez : votre ligne descend, avec son curseur.

- **Huit tâches au plus.** Le même programme peut en occuper plusieurs, chacune avec ses propres variables. Un numéro ne sert qu'une fois, jusqu'au prochain démarrage.
- **Le temps se partage.** Chaque tâche avance de quelques millisecondes, puis laisse sa place à la suivante. Un programme lancé avec `run` avance de la même façon, donc moins vite quand des tâches tournent.
- **Une tâche écrit 25 lignes par seconde au plus.** Au-delà, elle attend l'écran, et `jobs` le dit. Aucune ligne n'est perdue. Pour un long résultat, `run` va beaucoup plus vite.
- **Une erreur n'arrête que sa tâche.** Le message donne la ligne et la colonne. La mémoire de la tâche est rendue aussitôt.
- **Une tâche n'a pas de durée limite.** `stop` y met fin, `reboot` et `shutdown` aussi.

Le processeur tient ces programmes à l'écart les uns des autres et du système : chacun n'a accès qu'à ses 40 Kio de mémoire. S'il en sort, il s'arrête avec un message qui commence par « faute », et le reste continue. Ce qui est protégé, et ce qui ne l'est pas, est écrit dans [SEPARATION](SEPARATION.md).

Pour une démonstration, avec deux boucles sans fin, un long calcul et un programme qui échoue :

```powershell
.\ORIGIN.cmd --demo
```

La fenêtre de commandes montre ce qu'il faut taper. [DEMOS](DEMOS.md) décrit chaque étape, et dit où modifier ces programmes sans rien perdre.

## Exécuter son propre programme

1. Écrire le programme dans un fichier `.nova`, par exemple `table.nova` :

```nova
// Table de 7.
let mut n = 1;
while n <= 10 {
    print(n * 7);
    n = n + 1;
}
```

2. Le ranger dans le dossier `examples`, ou le faire glisser sur `ORIGIN.cmd`.
3. Dans ORIGIN OS, taper `run table`. Il affiche les nombres de `7` à `70`.

Le nom à taper est celui du fichier, en minuscules et sans `.nova`. Les espaces et les signes spéciaux deviennent des tirets, et le nom s'arrête au 32e signe. ORIGIN OS lit ses programmes au démarrage : après un changement, il faut donc le rouvrir. Il en accepte 64.

Deux fichiers différents ne peuvent pas porter le même nom. `Mon jeu.nova` et `mon-jeu.nova` donnent tous deux `mon-jeu` : le lanceur les cite et ne prend aucun des deux, pour ne jamais exécuter l'un à la place de l'autre. Renommer l'un d'eux suffit.

Un programme peut employer des fonctions rangées dans d'autres fichiers, ses modules. Ils restent dans son dossier, comme `calculs/deploiement.nova` pour `examples/planning.nova`. Le lanceur les y trouve et réunit le tout en un seul programme : rien d'autre n'est à copier.

Si le programme contient une faute, la fenêtre de commandes montre sa place avant d'ouvrir ORIGIN OS :

```text
Refusé : table.nova:2:7: erreur[N401]: nom utilisé sans déclaration antérieure
```

Une faute qui n'apparaît qu'à l'exécution, comme une division par zéro, s'affiche dans le terminal avec sa ligne et sa colonne, précédées du nom du fichier si c'est un module. Un programme n'a pas de durée limite : Ctrl+C l'interrompt.

Les règles du langage sont dans [le contrat NOVA-0](NOVA-0.md), complété par [NOVA-1](NOVA-1.md), par [NOVA-2](NOVA-2.md) pour les fonctions, par [NOVA-3](NOVA-3.md) pour les textes et les tableaux et par [NOVA-4](NOVA-4.md) pour les modules. `examples/jumeaux.nova`, `examples/durees.nova` et `examples/planning.nova` en montrent l'usage.

Un texte s'affiche tel qu'il est écrit. Il ne peut ni changer une couleur, ni déplacer le curseur, ni effacer l'écran. Une ligne trop longue continue sur la rangée suivante. Un caractère absent de la police devient un cadre vide : elle contient les lettres et les signes du français, pas les autres alphabets.

## Si quelque chose ne va pas

| Constat | Que faire |
| --- | --- |
| « manque. Pour l'installer » | Taper la commande indiquée, puis recommencer |
| « Le micrologiciel de QEMU manque » | QEMU est là, mais incomplet. Le réinstaller |
| Aucune fenêtre ne s'ouvre | Lire le message de la fenêtre de commandes, qui reste ouverte |
| Un bandeau rouge « ORIGIN OS s'est arrêté » | Le noyau a rencontré une panne. Noter la ligne qui la nomme, puis presser une touche pour redémarrer |
| « Programme inconnu » | Taper `programs` pour voir les noms, ou rouvrir ORIGIN OS après avoir ajouté un fichier |
| Le démarrage dure plus de vingt secondes | Machine très occupée. Fermer les autres programmes lourds |

La fenêtre fermée laisse dans `target/origin/trace.txt` tout ce que le terminal a affiché. Cette trace suffit en général pour chercher une panne. Celle de la séance d'avant devient `trace-precedente.txt`. Si une séance n'écrit rien, il n'y a pas de `trace.txt` : on ne peut donc pas lire l'ancienne à sa place.

## Pour les développeurs

Ce mode est distinct de la validation automatique, qui démarre, vérifie et s'éteint seule. L'image choisit le mode, le noyau est le même. Voir [le démarrage](DEMARRAGE-OS.md) et [les commandes](COMMANDES.md).

```powershell
py -3 outils/ouvrir.py --essai
```

Cette commande construit la même image et la démarre sans fenêtre : un programme y tape les commandes et compare l'écran point par point. Elle joue ensuite la démonstration, avec les commandes de son guide.
