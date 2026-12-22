---
name: origin-relais
description: "Documenter le dernier état fiable d’ORIGIN, préparer le changement de compte puis arrêter le travail."
disable-model-invocation: true
---

# Passer la main maintenant

N’ouvre pas un nouveau lot. Ne lance pas de compilation longue. Ne ferme pas brutalement un processus qui écrit des données.

1. Repère le dernier résultat vérifié, les fichiers modifiés et les changements encore non testés. Si une commande tourne, indique son répertoire, son état observé et comment vérifier sa fin sans la lancer en double. Ne copie aucun secret.
2. Ajoute au journal les seuls faits encore absents. Indique les échecs et les critères non démontrés. Consigne dans les décisions tout choix structurant qui resterait uniquement dans la conversation.
3. Dans `docs/TACHES.md`, vérifie l’ID, le statut, les dépendances et la preuve de tout résultat validé. Un lot partiellement terminé reste ouvert.
4. Réécris `docs/REPRISE.md` en moins de 40 lignes. Garde la ligne `Cible : ID` et indique le contexte Git, la dernière preuve, le dernier changement non testé, les fichiers utiles, le blocage, puis une seule action de reprise avec son résultat attendu. Si aucun travail ne peut avancer, écris `Cible : AUCUNE` et indique la condition de déblocage.
5. Contrôle les liens et la cohérence. Utilise l’outil facultatif de suivi si disponible et déjà examiné. Relis le point de reprise enregistré. Ne touche plus au code. Ne crée aucun commit ou envoi distant.
6. Réponds brièvement avec l’acquis, le point restant à contrôler et l’instruction de reprise dans le même dossier. Si une écriture a échoué, signale-le et donne le texte minimal de secours dans la conversation.
