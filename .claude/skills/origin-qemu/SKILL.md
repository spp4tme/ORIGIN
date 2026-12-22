---
name: origin-qemu
description: "Construire ou vérifier un démarrage x86-64 d’ORIGIN OS dans QEMU, capturer la sortie série et contrôler le programme NOVA invité."
---

# Prouver un démarrage de l’invité

Vérifie la fiche du lot OS ou INT actif. Si seule une inspection est demandée, ne modifie rien. Si l’environnement manque, sépare le travail hôte qui reste possible du démarrage impossible à confirmer.

## Préparer

- Identifie le terminal, les versions disponibles, la cible de compilation du noyau, le chargeur, le format d’image et le firmware attendu. Vérifie les options avec l’aide de la version installée. Une cible Rust seule ne définit pas la méthode d’amorçage.
- Inspecte la recette de construction et les chemins avant usage. Utilise uniquement une image de test jetable créée dans le projet. Aucun disque physique, périphérique transmis, montage du dossier personnel ou écoute distante. Désactive le réseau pour cette démo, par exemple avec `-nic none` si pris en charge.
- Sépare la cible du noyau des tests du compilateur hôte. Garde des traces propres à chaque essai. Définis la durée maximale et le mécanisme de terminaison qui affecte uniquement le processus de cet essai.

## Obtenir une preuve

1. Reconstruis l’image et identifie l’artefact exact que le lanceur va lire. Utilise une sortie série distincte de celle des commandes hôtes. Le script ne doit pas imprimer lui-même le marqueur de succès.
2. Démarre une nouvelle VM et cherche dans sa sortie série un marqueur exact émis par le noyau. Distingue fin normale, arrêt contrôlé après succès, erreur de lancement, panique et délai dépassé. Un dépassement de délai sans signal de réussite est un échec.
3. Vérifie le contrôleur avec une trace sans marqueur afin de détecter les faux positifs. Pour INT-01, enchaîne deux compilations, deux images et deux démarrages propres. Vérifie respectivement 42 et 63 sur les lignes attendues. N’accepte pas le résultat d’un ancien journal.
4. Si le test échoue, isole l’étape concernée parmi construction, sélection de l’image, démarrage, initialisation série, lecture du bytecode et exécution. Note le dernier signal certain avant de changer une seule variable.

## Documenter

Dans la recette du projet, consigne le terminal et le répertoire, les versions, les commandes reproductibles, l’image utilisée, les marqueurs attendus et les critères d’échec. Dans le journal, note seulement les résultats observés et la prochaine vérification. Garde distinctes la preuve de compilation, la preuve de démarrage et la preuve d’exécution du programme.
