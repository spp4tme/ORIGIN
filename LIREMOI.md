# ORIGIN | Les deux comptes travaillent dans le même dossier

Ce kit prépare le lancement du langage NOVA, d’ORIGIN OS, d’EVE et du laboratoire EVOLUTION. Il contient les consignes, le suivi initial et un outil de contrôle documentaire. Le code de ces quatre composants reste à développer.

## Démarrer en une minute

1. Extrais l’archive **une seule fois**. Ouvre le dossier qui contient directement `CLAUDE.md`, `docs`, `outils` et `.claude`. Si tu utilises déjà un dépôt, compare les fichiers de même nom avant de les intégrer.
2. Ouvre un terminal dans ce dossier. Sous PowerShell, `Get-ChildItem -Force` permet de vérifier que `.claude` est présent. Lance `claude` si tu utilises le terminal de Claude Code.
3. Dans la conversation Claude Code du premier compte, écris **`/origin-init`**. La commande lui demande de lire le grand prompt et de commencer. Tu n’as pas besoin de coller ses pages dans chaque conversation.
4. Si tu veux faire une pause, lance **`/origin-relais`** quand Claude Code peut traiter la commande. Attends la confirmation de l’écriture. Si la session est déjà coupée, passe directement à l’étape suivante.
5. Termine la première session. Ouvre le **même dossier de travail** avec le second compte, puis écris **`/origin-reprise`**. Utilise cette même commande à chaque session suivante, y compris au retour sur le premier compte.

**Le point essentiel.** Les deux comptes doivent accéder aux fichiers modifiés et aux nouveaux fichiers. Si tu changes de machine ou utilises une session cloud, une copie ancienne du dépôt ne contient pas forcément ce travail. Transfère ou synchronise le projet à jour, y compris les fichiers utiles non suivis et les skills du projet. Exclus les secrets et les paramètres personnels. N’extrais jamais le kit d’origine par-dessus un projet qui a avancé.

## Si une commande manque

Vérifie les commandes disponibles avec `/skills`. Si les fichiers ont été ajoutés pendant la session, essaie `/reload-skills` si disponible ou relance Claude Code dans la bonne racine. Le menu `/context all` permet de vérifier le chargement du fichier de consignes. Une politique d’organisation peut limiter les skills.

Tu peux aussi envoyer l’un de ces messages directement dans Claude Code.

**Premier lancement**

> Lis CLAUDE.md et PROMPT_01_ORIGIN.md à la racine. Exécute la mission de lancement maintenant. Commence par inspecter ce dossier, complète le suivi puis code et vérifie la première tranche de NOVA.

**Passage de relais**

> Relais. Ne commence pas de nouveau lot. Consigne les résultats, le travail non testé et les blocages dans les fichiers de suivi. Vérifie la cible et laisse dans docs/REPRISE.md le premier geste exact pour le prochain compte. Termine après cette sauvegarde.

**Reprise après une coupure**

> Lis CLAUDE.md et PROMPT_02_REPRISE.md à la racine et applique-les. Contrôle les fichiers modifiés et les derniers tests. Préserve le travail en cours puis continue la tâche indiquée dans docs/REPRISE.md.

Dans une interface de chat sans accès au dossier, ces commandes ne peuvent pas modifier ton disque. Il faut donner au prochain assistant la version actuelle des fichiers et récupérer ses modifications. Le parcours ci-dessus est prévu pour Claude Code local.

## Qui s’occupe de quoi

| Commande du projet | Quand s’en servir |
| --- | --- |
| `/origin-init` | Une fois au démarrage |
| `/origin-relais` | Avant une pause volontaire ou un changement de compte |
| `/origin-reprise` | Au début de chaque session suivante, même si la précédente a été interrompue |
| `/nova-compiler` | Lorsqu’on développe la syntaxe, les erreurs, le compilateur ou la VM NOVA |
| `/origin-qemu` | Quand il faut vérifier le démarrage du noyau et la sortie série d’un programme |
| `/eve-eval` | Quand il faut vérifier le correcteur d’exercices ou comparer des modèles |

Les trois premières commandes sont à lancer manuellement. Claude peut sélectionner les trois procédures techniques selon le besoin. Chacune est lisible dans `.claude/skills/<nom>/SKILL.md`. Aucune ne préautorise de commande système. Le kit ne configure ni hook, ni service externe, ni changement automatique de compte.

## Comment voir ce qui a vraiment avancé

- [La reprise](docs/REPRISE.md) indique la seule cible actuelle et la prochaine action.
- [Le registre](docs/TACHES.md) donne les dépendances, les statuts et les preuves attendues.
- [Le journal](docs/JOURNAL.md) distingue les commandes exécutées, les échecs et les tests à faire.
- [Les décisions](docs/DECISIONS.md) expliquent les choix d’architecture.
- [La feuille de route](docs/FEUILLE-DE-ROUTE.md) présente la vision complète.

**Exemple hypothétique de coupure.** Le premier compte a écrit l’analyseur mais la session s’est arrêtée avant les tests. Le suivant devrait indiquer que le fichier existe, que le comportement reste à vérifier et qu’il va relancer le contrôle ciblé. Il conserve le fichier. Si le test échoue, il consigne l’erreur et reprend au même endroit.

## Contrôle local facultatif

Depuis la racine, dans PowerShell avec le lanceur Python installé, utilise `py -3 outils/relais.py`. Sous Linux ou WSL, utilise `python3 outils/relais.py`. Le script utilise uniquement la bibliothèque standard de Python 3.8 ou supérieur. Il affiche la cible, les tâches actives ou bloquées et un aperçu de l’état Git si ce dossier est une racine Git. Il ne modifie pas les documents.

| Code | Signification |
| --- | --- |
| 0 | Les contrôles de cohérence du registre et de la cible ont réussi |
| 1 | Un écart a été détecté dans le suivi |
| 2 | Un document nécessaire n’a pas pu être lu |

Le script ne valide ni le code, ni les preuves du journal, ni l’intégralité du graphe des dépendances. Les mises à jour régulières reposent sur les consignes données à Claude. Après une coupure, la vérification des fichiers et des tests reste indispensable.

## Pour vérifier le fonctionnement de Claude Code

Consulte la documentation officielle d’Anthropic sur [les consignes du projet](https://code.claude.com/docs/en/memory), [les skills locaux](https://code.claude.com/docs/en/skills) et [les commandes disponibles](https://code.claude.com/docs/en/commands). Les références de départ pour le noyau sont [la cible Rust sans OS](https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html) et [les options de QEMU](https://www.qemu.org/docs/master/system/invocation.html).
