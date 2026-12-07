# ADR-0003 — UI et moteur vidéo

- **Statut** : UI acceptée ; moteur vidéo accepté par spike le 2026-12-07
- **Date** : 2026-12-07

## UI

**Choix proposé : `egui` / `eframe`.**

- Même stack que DeckCraft, ce qui facilite l'intégration du rendu PowerPoint.
- Multi-viewport natif pour l'écran opérateur et la sortie projecteur.
- Développement rapide, adapté à un outil de régie dense en informations.
- Rendu `wgpu` commun avec la vidéo et les slides.

Alternative : `iced` (architecture retenue, plus proche d'une app classique),
mais l'intégration du rendu DeckCraft et des textures vidéo serait à refaire.

## Moteur vidéo

**Choix proposé : GStreamer**, à valider par un spike en Phase 2.
Protocole et résultats : [`2026-12-07-video-spike.md`](../plans/2026-12-07-video-spike.md).

Critères de décision :

1. démarrage d'une vidéo < 1 s ;
2. bascule d'un cue à l'autre sans écran noir ;
3. décodage matériel (H.264, HEVC) ;
4. synchro audio/image ;
5. rendu dans une texture `wgpu` (prévisu et programme) ;
6. packaging Windows maîtrisé ;
7. licence compatible (LGPL, liaison dynamique).

Résultat du spike (2026-12-07, GStreamer 1.28.9, Intel Iris Xe) : préparation
60–80 ms à chaud (≈ 500 ms au premier device D3D12), première image < 1 ms,
bascule préchargée < 1 ms, 1080p50/60 et HEVC au temps réel avec décodage
matériel `d3d12*dec`, licence LGPL compatible. **GStreamer est retenu.**

Limites consignées : le 4K30 ne tient pas le temps réel sur le chemin
`appsink` (copie GPU→CPU→RGBA) ; il faudra un rendu GPU direct ou assumer une
limitation 4K. La synchro audio reste à valider avec un vrai sink.

Alternatives :

- **libmpv** : très robuste, mais l'intégration dans une texture et le
  packaging sont moins propres.
- **FFmpeg via `ffmpeg-next`** : contrôle total, mais il faut écrire le
  pipeline (préchargement, sync, audio).
- **`craft-media` de DeckCraft** : décodage logiciel, insuffisant seul pour
  la promesse « bascule < 1 s ».

## PowerPoint

**Choix proposé : DeckCraft en sidecar d'abord, crates ensuite.**

- Phase 2 : `deckcraft-cli render` convertit les `.pptx` en images au moment
  de l'import, mises en cache. Repli PDF/LibreOffice si un fichier passe mal.
- Phase 3+ : intégrer `deckcraft-pptx`, `deckcraft-anim` et
  `deckcraft-render` pour piloter le rendu en direct, avec l'état d'animation.
- Ne pas forker l'éditeur DeckCraft : on prend le moteur, pas l'application.

## Conséquences

- Un spike vidéo est obligatoire avant d'engager la Phase 2.
- Le choix final est consigné dans ce document après le spike.
