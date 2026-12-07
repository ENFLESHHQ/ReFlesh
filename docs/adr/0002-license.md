# ADR-0002 — Licence et politique de dépendances

- **Statut** : accepté
- **Date** : 2026-12-07

## Décision

ReFlesh est distribué sous **MIT OR Apache-2.0**, au choix de l'utilisateur.

Cette double licence :

- reste compatible avec DeckCraft (MIT/Apache) ;
- permet un usage commercial ou fermé d'une application dérivée ;
- autorise l'intégration de GStreamer (LGPL, liaison dynamique),
  LibreOffice (MPL-2.0) et PDFium (BSD-3-Clause).

## Politique de dépendances

| Licence | Statut |
|---|---|
| MIT, Apache-2.0, BSD-2/3, ISC, Zlib | autorisées |
| MPL-2.0 | autorisées, avec publication des modifications des fichiers MPL |
| LGPL-2.1/3.0 | autorisées en liaison dynamique, avec notice et possibilité de remplacer la bibliothèque |
| GPL-3.0 | à éviter dans le cœur ; acceptable pour un outil séparé |
| AGPL-3.0 | interdite dans le cœur sans décision explicite (obligations réseau) |
| Propriétaire | interdite |

## Conséquences

- ONLYOFFICE (AGPL) ne peut pas être embarqué dans un ReFlesh fermé ; il reste
  une option de backend externe si le projet passe en AGPL.
- Toute nouvelle dépendance est vérifiée avant ajout.
- Le fichier `NOTICE` liste les composants tiers et leurs licences.
