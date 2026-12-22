---
name: eve-eval
description: "Concevoir les exercices NOVA, contrôler le banc d’évaluation EVE ou mesurer un modèle et ses éventuelles adaptations."
---

# Évaluer EVE sans confondre les étapes

Vérifie l’état des lots NOVA et EVE avant de générer ou d’exécuter quoi que ce soit. La première étape est un test du correcteur avec des exemples maîtrisés. Aucun modèle n’est requis pour cette étape.

## Construire un exercice

- Donne-lui un ID, une version de NOVA, une consigne, un format de réponse, une limite de taille, les entrées, la règle de calcul indépendante, les sorties attendues et les budgets d’exécution. Les réponses et cas réservés restent hors du contexte du générateur.
- Exemple initial. Demander un fragment qui affiche sept fois la valeur de `tours`. Le correcteur ajoute lui-même une déclaration immuable de `tours` pour chaque entrée. Rejouer le même fragment sur plusieurs valeurs dont zéro. Refuser une redéclaration, un résultat constant, les sorties en trop et les erreurs ignorées.
- Tester le correcteur avec un fragment écrit à la main correct, un autre constant, un troisième syntaxiquement invalide et un dernier qui affiche une ligne superflue. Documenter les verdicts attendus avant de les comparer aux observations.

## Mesurer un modèle réel

1. Isoler les familles d’exercices de développement, de validation et d’évaluation réservée. Détecter les doublons et les variantes triviales entre ensembles. Préserver les tests réservés pendant les itérations.
2. Enregistrer le modèle, sa révision, le contexte NOVA fourni, les paramètres de génération, les budgets et les versions du compilateur et du banc. Ne pas transmettre de données ou de code à un service externe sans accord.
3. Traiter le texte généré comme une entrée non fiable. Limiter la taille, le temps, la mémoire, les étapes et la sortie. Utiliser une exécution isolée et bornée sans secrets ni accès arbitraire au système ou au réseau. Aucun accès du candidat au correcteur. Si cette frontière manque, conserver le texte et marquer son exécution non vérifiée.
4. Mesurer séparément la validité syntaxique, la réussite de tous les tests au premier essai, le succès après correction et les causes d’échec. Donner le numérateur et le dénominateur. Compter les dépassements de budget.
5. Pour une adaptation des poids, conserver la référence et répéter le protocole à budget identique sur des familles réservées. Signaler les incertitudes, les absences de gain et les régressions. Une amélioration du prompt relève de l’assistance par contexte.

## Trace à laisser

Distingue les résultats du correcteur, du générateur réel et du modèle adapté. Note l’ID du protocole, une commande reproductible et le prochain échec à traiter. Les exemples ci-dessus ne sont jamais des preuves de généralisation.
