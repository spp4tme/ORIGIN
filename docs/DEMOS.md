# ORIGIN | Démonstrations de cinq minutes

La première montre ORIGIN OS, la deuxième le langage NOVA, la troisième tient dans un dossier à emporter. Elles sont indépendantes. Toutes les commandes de cette page sont disponibles, et un outil les rejoue telles qu'elles sont écrites ici.

| Démonstration | Il faut | Vérifiée par |
| --- | --- | --- |
| Système | Python, Rust avec sa cible UEFI, QEMU | `py -3 outils/ouvrir.py --essai` |
| Langage | Rust | `py -3 outils/deploiement.py --moteur target/release/nova.exe` |
| Dossier à emporter | Rust et Python pour le construire, rien pour s'en servir | `py -3 outils/dossier.py --essai` |

Les outils et leur installation sont dans [le mode d'emploi](ORIGIN-OS.md). L'essai du système tape sur un clavier simulé. Un essai par une personne, à son vrai clavier, reste à faire (V-09).

## Système : plusieurs programmes, une erreur

Depuis la racine du projet :

```powershell
.\ORIGIN.cmd --demo
```

ORIGIN OS s'ouvre dans une fenêtre. Une touche abrège l'écran de démarrage. Taper ensuite :

| À taper | Ce que l'on voit |
| --- | --- |
| `programs` | Les programmes de l'image, avec leur taille |
| `start sans-fin` | `[1 sans-fin] Lancé.` L'invite revient aussitôt, alors que la boucle ne finira jamais |
| `start bavard` | Des nombres arrivent, signés `[2 bavard]`, pendant que l'on tape |
| `jobs` | Les deux tâches, avec leurs étapes |
| `run patience` | `300000`, après 2,7 millions d'étapes. Le bavard continue |
| `start division` | `3`, `6`, puis une division par zéro, avec sa ligne et sa colonne. Seule cette tâche s'arrête |
| `stop 2` | Le bavard se tait |
| `jobs` | Il reste la première boucle. Ses étapes ont augmenté |
| `memory` | `Tâches   40 Kio` : la mémoire des autres est rendue |
| `shutdown` | La machine s'éteint, sa fenêtre se ferme |

### Modifier ces programmes

La première ouverture en copie les sources dans `target\origin\demo`. Vous pouvez les modifier, puis relancer `.\ORIGIN.cmd --demo` : vos copies ne sont jamais remplacées. La fenêtre de commandes nomme celles qui diffèrent de l'original.

Pour rejouer la démonstration d'origine sans toucher à vos copies :

```powershell
.\ORIGIN.cmd --origine
```

Les originaux sont dans `examples\demo`. Une copie supprimée est recréée à l'ouverture suivante. `cargo clean` efface tout le dossier `target`, copies comprises : ranger dans `examples` un programme que l'on veut garder.

## Langage : préparer un déploiement

30 postes à mettre à jour, 12 minutes par vague, un créneau de 90 minutes. Combien de postes à la fois ? Ce calcul n'agit sur aucun poste.

Construire la commande, une seule fois :

```powershell
cargo build --release
```

**Avec 4 postes à la fois**, il faut huit vagues :

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 4 12
```

Réponse : `96`, code 0. Six minutes de trop :

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova tient 30 4 12 90
```

Réponse : `false`, code 0. C'est une réponse, pas une erreur.

**Combien en faut-il au moins ?**

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova minimum 30 12 90
```

Réponse : `5`, code 0.

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 5 12
```

Réponse : `72`, code 0. Tout tient dans le créneau.

**Un calcul trop long s'arrête.** Avec dix étapes au lieu de dix millions :

```powershell
target\release\nova.exe call --budget 10 examples/calculs/deploiement.nova duree 30 5 12
```

Réponse : `erreur[B301]: budget de 10 étapes épuisé`, code 4. Le message donne la ligne atteinte et un conseil. Aucune valeur n'est rendue.

**Une valeur mal écrite est refusée avant tout calcul :**

```powershell
target\release\nova.exe call examples/calculs/deploiement.nova duree 30 cinq 12
```

Réponse : `erreur[N604]`, code 2.

Dans PowerShell, `$LASTEXITCODE` donne le code de la dernière commande. Le détail est dans [APPEL](APPEL.md).

## Un dossier à emporter

Montrer NOVA sur un autre PC Windows, sans connexion, sans Rust et sans le projet.

```powershell
py -3 outils/dossier.py
```

`target\demonstration` contient alors `nova.exe`, onze fichiers d'exemple, `GUIDE.txt` et `CONTENU.txt`, 856 Kio en tout. Copier ce dossier où l'on veut, puis suivre son guide.

| Partie du guide | Il faut |
| --- | --- |
| Premier calcul, bibliothèque, suite de cas, comparaison des moteurs | Windows 10 ou 11, 64 bits |
| Simulateur de maintenance | Python 3.8 ou plus en supplément |

- Le premier calcul ne demande que `nova.exe` et `tours.nova`. Le `nova.exe` habituel de `target\release` attend une bibliothèque de Microsoft, absente d'un Windows neuf. Celui du dossier l'a déjà en lui, l'outil le vérifie.
- Aucun programme d'un autre projet n'est ajouté : ni QEMU, ni Python, ni modèle. ORIGIN OS n'est donc pas dans le dossier.
- L'outil refuse un fichier qui contiendrait un chemin de ce PC. Il ne prend que les exemples nommés dans sa liste.
- Relancer l'outil remplace le dossier seulement s'il est resté tel quel. Sinon, le renommer pour garder ses changements.
- `nova.exe` n'est pas signé. Un poste géré par une entreprise ou une école peut le refuser : ne pas passer outre.
- Rien n'est publié ni versionné. `CONTENU.txt` donne le commit d'origine et l'empreinte de chaque fichier.
