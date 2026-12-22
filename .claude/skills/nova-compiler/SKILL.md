---
name: nova-compiler
description: "Développer ou vérifier la grammaire, les diagnostics, l’interpréteur, le compilateur ou le bytecode de NOVA."
---

# Vérifier une évolution de NOVA

Travaille sur la tâche sélectionnée. Laisse les autres moteurs dans leur état actuel si la fonctionnalité ne les concerne pas encore. Si cette commande est appelée seule, identifie le premier lot NOVA prêt et respecte les dépendances avant de modifier le code.

## Partir du comportement voulu

1. Lis `docs/NOVA-0.md` si le contrat existe, la décision pertinente et les tests voisins. En son absence, utilise la section « Première démonstration » de `PROMPT_01_ORIGIN.md` pour écrire le contrat minimal.
2. Prépare un exemple valide, un autre qui diffère d’une seule valeur et un cas d’erreur. Écris les résultats indépendamment du moteur en cours de modification.
3. Vérifie la frontière concernée, de la lecture des octets à la sortie du binaire. Les diagnostics donnent le fichier, la position et un message exploitable. Ne laisse pas une erreur utilisateur provoquer une panique interne.

## Batterie courte selon le lot

- Jetons et analyse syntaxique. Tester les positions aux fins de ligne LF et CRLF, un symbole inattendu, les mots réservés et les délimiteurs manquants.
- Calcul. Tester `2 + 3 * 4`, `(2 + 3) * 4` et `9 - 3 - 2`. Résultats respectifs 14, 20 et 4. Tester une soustraction négative et un dépassement de capacité dans les profils pris en charge.
- Noms. Tester la lecture avant déclaration, une redéclaration et une variable absente. Contrôler l’absence de sortie partielle selon le contrat.
- CLI. Exécuter un vrai fichier, puis sa copie modifiée. Contrôler la sortie normale, les erreurs, le code de retour et l’échec sur fichier absent.
- Bytecode. Documenter version, encodage, limites, effets de pile et erreurs. Refuser version inconnue, troncature, instruction invalide et pile incohérente. Comparer les résultats et les catégories d’erreur entre interpréteur et VM sur un corpus partagé, avec des résultats attendus indépendants.

## Preuve

Lance d’abord le test ciblé puis les contrôles de régression applicables. Relève les commandes réelles. Indique quel moteur a exécuté chaque exemple. Si seul l’interpréteur tourne, conserve le statut du compilateur en attente. Consigne toute évolution de la sémantique et laisse le prochain test précis.
