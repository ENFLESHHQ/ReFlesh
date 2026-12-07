# ADR-0001 — Architecture : cœur natif + moteurs embarqués

- **Statut** : accepté
- **Date** : 2026-12-07

## Contexte

ReFlesh doit être une seule application pour l'utilisateur, tout en couvrant
des domaines très différents : déroulé, projection, vidéo, PowerPoint, audio,
lumière, contrôle. Réécrire chaque moteur en Rust serait un projet de plusieurs
années et donnerait un résultat moins bon que les moteurs existants.

## Décision

Approche **C — cœur natif + moteurs embarqués** :

- ReFlesh possède nativement ce qui constitue sa différence : le déroulé,
  l'état du show, le prévisu/programme, les verrous, la gestion des assets,
  la sortie écran.
- Les moteurs matures sont **embarqués** : DeckCraft pour PowerPoint,
  GStreamer pour la vidéo, PDFium pour le PDF, LibreOffice en secours.
  L'utilisateur ne voit qu'une seule application et un seul installeur.
- Les outils de régie externes (vMix, SCS, Daslight, StageTimer, Companion)
  sont pilotés plus tard par OSC/HTTP/MIDI/Art-Net ; ils ne sont pas
  réimplémentés.

## Frontières des crates

```
reflesh-core   domaine, état, commandes        (aucune E/S)
reflesh-store  projet, manifeste, backups      (dépend de core)
reflesh-cli    outils headless                 (dépend de core + store)
reflesh-media  décodage média                  (Phase 2)
reflesh-render composition et sortie           (Phase 2)
reflesh-ppt    pont DeckCraft + secours        (Phase 2)
reflesh-ui     écran opérateur                 (Phase 3)
reflesh-control clavier, MIDI, OSC, remote     (Phase 5+)
```

Règle : `core` ne dépend de rien d'autre que des types. Rien ne dépend de
l'UI.

## Conséquences

- Une seule application à installer et à expliquer.
- Le cœur reste testable sans écran ni matériel.
- Les moteurs peuvent évoluer ou être remplacés sans réécrire le domaine.
- Il faut packager les moteurs dans l'installeur (Phase 2/6).
- Les licences des moteurs doivent être suivies (voir ADR-0002).
