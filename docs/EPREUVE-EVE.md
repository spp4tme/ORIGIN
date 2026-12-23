# EPREUVE-EVE | D'un fragment d'EVE au noyau

**Statut : en vigueur depuis INT-03.** Les raisons de ces choix sont dans D-039, au registre des [décisions](DECISIONS.md).

EVE propose un fragment NOVA, quelques instructions qui calculent un résultat à partir de `n`. `outils/epreuve_eve.py` vérifie ce résultat pour plusieurs entrées, sur le PC puis dans ORIGIN OS. Il garde de quoi le revérifier.

## Essayer

```powershell
cargo build --locked --release -p nova
```

```powershell
py -3 outils/epreuve_eve.py --moteur target/release/nova.exe
```

Sans autre indication, l'outil joue son témoin : la somme des entiers de 1 à `n`, écrite à la main.

```text
    n  attendu    PC  ORIGIN OS  étapes  sans préparation  bytecode
    0        0     0          0      10                 8  002680DA
    1        1     1          1      10                 8  8E6431E4
    4       10    10         10      10                 8  54BF4EE1
  100     5050  5050       5050      10                 8  D429C58D
```

Le résumé finit par `CONFORME, 1 fragment(s), 4 démarrage(s), 0 écart(s)`. La dernière colonne identifie le bytecode, le noyau l'affiche aussi.

## Export

Un export est un fichier JSON en UTF-8, 16 Kio au plus. Celui du témoin :

```json
{
  "version": 1,
  "id": "somme-de-1-a-n",
  "origine": "temoin",
  "modele": null,
  "fragment": "print(n * (n + 1) / 2);",
  "budget": 4000,
  "cas": [
    {"n": 0, "attendu": "0"},
    {"n": 1, "attendu": "1"},
    {"n": 4, "attendu": "10"},
    {"n": 100, "attendu": "5050"}
  ]
}
```

| Champ | Contenu |
| --- | --- |
| `version` | `1` |
| `id` | L'exercice, de 1 à 64 minuscules, chiffres ou tirets. Il ne sert jamais à former un chemin ou une commande |
| `origine` | `temoin`, écrit à la main, ou `modele-local` |
| `modele` | `null` pour un témoin. Sinon le nom du modèle, 160 caractères au plus |
| `fragment` | Le programme, 500 octets au plus, le même pour toutes les entrées |
| `budget` | De 1 à 4 000 étapes, sans compter la préparation |
| `cas` | De 3 à 8 cas. `n` est un entier de 0 à 100, jamais répété. `attendu` est un entier de 64 bits, écrit en décimal dans un texte |

Un champ en trop, absent ou écrit deux fois fait refuser l'export. `true` n'est pas un entier. Si le dépôt connaît l'exercice, les entrées et le budget restent aussi dans les bornes de celui-ci.

## Contrôles

L'export est copié dans le dossier de l'essai. L'empreinte est celle de la copie, et seule la copie est lue. Le fragment n'est traité que comme du NOVA, jamais comme une commande.

| Couche | Ce qui est vérifié |
| --- | --- |
| Fragment | NOVA l'accepte. Ni `import`, ni fonction. Aucune entrée déclarée de nouveau ou modifiée |
| Oracle | Les réponses attendues sont recalculées par la règle de l'exercice, sans NOVA. `non vérifié` si le dépôt ne connaît pas l'exercice |
| Témoins Python | Les deux témoins trouvent la réponse, au même coût |
| Compilation | `nova` produit les mêmes octets que le témoin. Le source est seul dans son dossier, aucun module n'est à sa portée |
| Interpréteur | `nova run` trouve la réponse |
| Machine virtuelle | `nova exec` trouve la réponse. `nova compare` confirme le nombre d'étapes du témoin |
| Noyau | Une image neuve par entrée contient les octets exécutés sur le PC. Toute la trace est comparée, ligne par ligne |

1. `nova` et QEMU ne sont lancés que pour un export et un fragment acceptés.
2. Trouver la réponse, c'est finir normalement et afficher cette seule ligne, au caractère près. Deux moteurs d'accord sur une erreur font un écart.
3. Un écart sur le PC supprime les démarrages. Le noyau n'a rien à dire d'un fragment déjà faux.
4. La première ligne du programme vient de l'outil, par exemple `let n = 4;`. Elle coûte deux étapes, comptées à part.

## Commandes

| Commande | Effet |
| --- | --- |
| `py -3 outils/epreuve_eve.py` | Éprouve l'outil lui-même, sans Rust ni QEMU |
| `… --moteur target/release/nova.exe` | Joue le témoin |
| `… --moteur target/release/nova.exe --export candidat.json` | Joue un export |
| `… --moteur target/release/nova.exe --export reference.json variante.json` | Joue deux exports, puis les compare |
| `… --moteur target/release/nova.exe --bornes` | Joue le plus long fragment admis |

`--qemu` donne le chemin de QEMU s'il n'est pas trouvé seul. `--delai` change les 30 secondes laissées à chaque machine.

| Code | Sens |
| --- | --- |
| 0 | Conforme partout |
| 1 | Écart. La ligne `ÉCART` nomme la couche, l'entrée, ce qui était attendu et ce qui a été obtenu |
| 2 | Demande mal écrite, export hors du contrat, ou deux exports qui ne se comparent pas |
| 3 | Essai impossible : outil ou fichier absent, construction en échec, machine trop lente. Le fragment n'est pas jugé |

Un écart constaté l'emporte sur une panne.

## Limites

| Limite | Valeur | Appliquée par |
| --- | --- | --- |
| Budget de l'exercice | Celui de l'export, plus deux étapes de préparation | `nova`, sur le PC |
| Budget du noyau | 10 000 000 étapes et 60 secondes, pour tout programme | Le noyau, qui ignore celui de l'exercice |
| Une commande `nova` | 20 secondes, 1 Mio de sortie | L'outil |
| Une machine | 30 secondes, trois à la fois | L'outil |

Le noyau annonce le nombre d'étapes du programme. L'outil vérifie qu'il est celui du PC, donc dans le budget de l'exercice.

Le plus long fragment admis donne 5 764 octets de bytecode, soit deux pages de mémoire. Le noyau l'exécute. Un programme trop gros pour l'image donnerait l'écart `trop_grand`.

## Rapport

Chaque essai laisse `target/epreuve-eve/<date>/rapport.json`, à côté des exports copiés, des programmes et des traces du noyau. Rien de cela n'est versionné. Le rapport ne contient aucun chemin du PC.

| Champ | Contenu |
| --- | --- |
| `verdict` | `conforme`, `ecart`, `refuse` ou `impossible` |
| `base`, `moteur`, `systeme` | Commit et présence de modifications, empreintes de `nova`, du noyau, de l'exécuteur et du micrologiciel, version de QEMU |
| `limites` | Celles du tableau ci-dessus |
| `exports` | Pour chacun : empreintes de l'export, du fragment et de l'épreuve, provenance déclarée, verdict de chaque couche, nombre d'écarts et premier écart |
| `exports`, `cas` | Pour chaque entrée : empreintes du source et du bytecode, octets, étapes avec et sans préparation, réponse du PC, réponse du noyau |
| `rapprochement` | La comparaison de deux exports justes |
| `erreurs` | Ce qui a empêché un essai |
| `temps_reel` | De l'allumage à l'arrêt de QEMU, micrologiciel compris. Ce n'est pas la durée du calcul |

## Comparer deux fragments

Le premier export est la référence, le second la variante. L'exercice, le budget, les entrées et les réponses attendues doivent être les mêmes, sinon rien n'est lancé. Si les deux fragments sont justes, l'outil montre leurs étapes par entrée, leurs tailles, et ce que la variante coûte de plus.

Un nombre d'étapes est exact et se retrouve à l'identique. Il ne donne pas une vitesse. L'outil n'accepte aucune évolution du projet : cette décision appartient à Anthony.

## Ce que l'épreuve ne prouve pas

- **Qu'une IA a écrit le fragment.** `origine` est une déclaration. Il faut aussi le journal de génération, avec la même empreinte de fragment. Le rapport garde donc `generation_prouvee` à `false`.
- **Que le fragment est juste ailleurs.** Seules les entrées de l'export sont essayées. Le [banc d'EVE](BANC-EVE.md) a ses propres cas réservés.
- **Que deux exports répondent à la même consigne**, si le dépôt ne connaît pas l'exercice. L'export ne transmet pas la consigne.
- **La durée du calcul**, sur le PC comme dans le noyau. Il faudrait la mesurer des deux côtés avant de parler de vitesse.
