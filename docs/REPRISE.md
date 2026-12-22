# ORIGIN | Point de reprise

Cible : EVE-01

## Situation

- Constat du 2026-12-22, session S01, PC-A (poste de travail), racine du projet, branche `main`.
- Testé : contrat NOVA-0 et format NVC-1, par les témoins Python `outils/temoin_nova0.py` et `outils/temoin_nvc.py`.
- Compilé, NON TESTÉ : langage NOVA-0, compilateur vers `.nvc` et machine virtuelle (NOVA-02 à NOVA-05). PC-A n'a pas le droit de lancer ce qu'il compile, voir D-011.
- En cours : exercices et correcteur d'EVE, en Python, dans `eve/`. Rien ne dit encore quoi que ce soit d'une IA.

## Prochain geste

- **Sur une machine autorisée (PC-B)** : suivre `docs/VALIDATION_MAISON.md`, en commençant par le parcours rapide.
- **Sur PC-A** : EVE-01. Écrire le contrat du banc, les exercices, les candidats aux verdicts fixés d'avance, puis le correcteur. Succès : chaque candidat reçoit le verdict prévu.

## Changer de machine

`git pull --ff-only` avant de commencer. Voir `docs/COMMANDES.md`.
