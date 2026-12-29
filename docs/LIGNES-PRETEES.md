# Lignes prêtées | GEN3-03, conception en cours

But : une boucle qui lit une entrée ne copie plus chaque ligne et ne compte plus ses détenteurs. Les morceaux désignent le bloc reçu, le temps d'un tour. Seul ce que le programme garde est copié. Aucune réponse ne change.

## Ce que les essais montrent

Instructions par ligne de `journaux`, au banc, dans la même image :

| Écriture | Instructions |
| --- | --- |
| Traduction actuelle | 992 |
| Traduction retouchée, lignes prêtées | 811 |
| De même, une seule recherche du premier séparateur | 788 |
| Référence Rust | 680 |
| Borne : même lecture, morceaux en `&str`, écrite à la main | 534 |
| De même, une seule recherche | 506 |

- `py -3 outils/essais/essayer.py journaux outils/essais/journaux_*.rs` les redonne. Les comptes varient jusqu'à 8 % selon les programmes réunis dans l'image. Base et candidat se comparent avec `mesurer.py --banc --base`, où ils sont réunis de la même façon.
- L'écart entre 811 et 534 n'est pas expliqué. Pistes : valeurs `Read` et `Result` passées par la mémoire, cas de `Text` examinés à chaque emploi, destructions que `rustc` n'élimine pas. Une trace QEMU entière (`-d exec,in_asm`) dépasse 640 Mo pour 500 lignes : la limiter au programme avec `-dfilter`.
- Le bloc entier partagé (expérience C) est écarté : presque aucun gain, et `gardees` retient deux fois plus de mémoire.

## Ce qui est écrit

`texts.rs` : `Text<'t>` a un cas `Lent(&'t str)`, et `before_at`, `after_at` se servent d'une recherche déjà faite. `support.rs` : `lend` prend les lignes de la console, `Loan::row` les prête, la fin de la boucle les rend. Les programmes produits emploient toujours `Text<'static>` et l'ancien chemin.

## Ce que le traducteur doit faire

1. **Boucles concernées.** Celles qui parcourent un flux, si rien de ce que le corps atteint, règles et actions comprises, ne lit la console. Sinon, l'ancien chemin. À ajouter dans `lend` : pendant un prêt, une autre lecture de la console doit s'arrêter net. Aujourd'hui elle sauterait le bloc déjà reçu.
2. **Types.** Une forme ou un choix qui contient un texte devient `D13<'t>`. Une règle a une version de plus quand elle reçoit une valeur prêtée, comme elle en a déjà pour ce qu'elle reçoit en propre.
3. **Niveau de chaque valeur.** Dans l'ordre : durable, contenu d'un `state` reçu, valeur reçue, ligne de la première boucle, ligne de la boucle qu'elle contient. Une valeur qui va dans un endroit plus durable qu'elle est copiée.
4. **Endroits où copier.** Affectation, ajout dans une collection, `give` et `try` dans la boucle, valeur donnée à une action quand la boucle est dans la règle qui la reçoit.
5. **Une seule place par valeur gardée.** Les textes d'une même forme se copient ensemble, sinon charger un tableau coûterait une allocation par champ au lieu de deux par ligne.
6. **Dictionnaires.** Une clé n'est copiée que si elle est nouvelle. `&Table` accepte une clé prêtée, `&mut Table` non : il faut y chercher d'après le texte.
7. **Actions.** Laisser `rustc` déduire le type d'une action qui reçoit un texte prêté : une durée écrite dans ses paramètres serait nouvelle à chaque appel.
8. **Quand prêter coûte plus.** Un programme qui garde plusieurs morceaux de chaque ligne gagne à la copier une fois. Le lecteur peut compter les copies du bloc précédent et revenir à l'ancien chemin, sans rien changer au code produit.

`rustc` refuse un emprunt trop court : une erreur de cette analyse empêche de construire, elle ne donne pas une réponse fausse. Reste à décider si `nova build` doit alors reprendre l'ancien chemin de lui-même.

## Avant de valider

- `next.py --cas lecture`, `natif.py`, `lecture.py`, puis `hasard.py` étendu aux boucles de lecture, dictionnaires, ensembles, files et `try`.
- Durées sur GitHub, base, candidat et Rust, avec `gardees`, `cles` et `messages`, puis placements.
- Chaque intervention mesurée seule : lignes prêtées, puis recherche unique.
