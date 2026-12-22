# ORIGIN

ORIGIN réunit quatre composants développés ensemble.

- **NOVA**, un langage de programmation.
- **ORIGIN OS**, un système expérimental x86-64 qui exécutera des programmes NOVA.
- **EVE**, une IA locale qui apprendra à programmer en NOVA.
- **EVOLUTION**, un banc qui comparera une variante du système à la version stable.

## Essayer NOVA

Il faut Rust 1.85 ou plus. Depuis la racine du projet :

```powershell
cargo run -q -p nova -- run examples/tours.nova
```

Le programme calcule les points obtenus sur plusieurs tours, à 7 points le tour :

```nova
let tours = 6;
print(tours * 7);
```

Il doit afficher `42`, et `63` si une copie du fichier contient 9 tours.

Le même programme se traduit en bytecode, puis s'exécute sans son source dans la machine virtuelle qui servira au noyau :

```powershell
cargo run -q -p nova -- compile examples/tours.nova target/tours.nvc
```

```powershell
cargo run -q -p nova -- exec target/tours.nvc
```

Une faute est montrée à l'endroit exact. Avec `print(tour * 7);`, NOVA doit répondre :

```text
examples/tours.nova:2:7: erreur[N401]: variable « tour » inconnue
  |
2 | print(tour * 7);
  |       ^^^^
  = conseil : déclarez-la dans une instruction précédente, avec let
```

Ces résultats sont ceux qu'impose le contrat du langage. L'exécutable n'a pas encore été lancé, voir l'état ci-dessous.

## Ce que NOVA sait faire

NOVA-0 connaît les entiers de 64 bits, les variables qui ne changent pas, `+`, `-`, `*`, les parenthèses et `print`. Un calcul qui déborde est une erreur, jamais un résultat faux. Les règles complètes sont dans [le contrat NOVA-0](docs/NOVA-0.md).

Les conditions et les boucles sont décrites dans [la proposition NOVA-1](docs/NOVA-1.md). La commande `nova` ne les connaît pas encore. Les fonctions viendront ensuite.

## État

| Composant | Développé | Compilé | Vérifié statiquement | Testé | Situation |
| --- | --- | --- | --- | --- | --- |
| Contrat NOVA-0, corpus et témoin Python | oui | sans objet | oui | oui | Acquis |
| Proposition NOVA-1, corpus et témoin Python | oui | sans objet | oui | oui | À relire par Anthony |
| Interpréteur NOVA et commande `nova` | oui | oui | oui | non | En attente de validation à domicile |
| Format `.nvc`, corpus et témoin Python | oui | sans objet | oui | oui | Acquis |
| Compilateur vers `.nvc` | oui | oui | oui | non | En attente de validation à domicile |
| Machine virtuelle | oui | oui | oui | non | En attente de validation à domicile |
| Noyau ORIGIN OS et programme NOVA dans le noyau | oui | sans la cible UEFI | oui | non | En attente de validation à domicile |
| Constructeur d'image | oui | sans objet | oui | sans la cible UEFI | En attente du même contrôle avec la cible UEFI |
| Lanceur du noyau et épreuve hôte contre noyau | oui | sans objet | oui | avec de faux QEMU | En attente de QEMU |
| Correcteur EVE | oui | sans objet | oui | avec les témoins | En attente du même contrôle avec `nova` |

Le détail par lot est dans [le registre](docs/TACHES.md). Les tests à lancer sont dans [la validation à domicile](docs/VALIDATION_MAISON.md).

## Où trouver quoi

| Chemin | Contenu |
| --- | --- |
| `crates/nova` | Analyse du langage, interpréteur de référence, commande `nova` |
| `crates/nova-vm` | Format `.nvc` et machine virtuelle, sans bibliothèque standard |
| `corpus` | Programmes et résultats attendus : 79 pour NOVA-0, 194 de plus pour NOVA-1, 74 fichiers `.nvc` valides ou non |
| `eve` | Exercices, candidats de contrôle et correcteur |
| `examples` | Programmes de démonstration |
| `kernel` | Noyau d'ORIGIN OS, construit à part |
| `outils` | Contrôle du suivi, témoins indépendants, image et lanceur du noyau |
| `docs` | Contrats, architecture, décisions, suivi |

Pour reprendre le développement avec Claude Code, lire [LIREMOI](LIREMOI.md), puis [le point de reprise](docs/REPRISE.md).
