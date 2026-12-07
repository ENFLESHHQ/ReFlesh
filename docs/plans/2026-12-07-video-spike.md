# Spike vidéo — GStreamer vs libmpv

- **Phase** : 2B
- **Statut** : mesuré le 2026-12-07 — GStreamer retenu
- **Date** : 2026-12-07
- **Décision liée** : [`ADR-0003`](../adr/0003-ui-and-video-engine.md)

## But

Choisir le moteur vidéo de ReFlesh avec des mesures, pas des impressions. Le
spike doit répondre à une seule question : **quelle bibliothèque permet une
bascule de cue quasi instantanée, avec son synchronisé, sur du 1080p50/60 et
du HEVC, tout en restant packagable sur Windows sans licence payante ?**

## Contraintes

- Windows 10/11 x64 d'abord ; macOS/Linux plus tard.
- Budget 0 $, licence compatible MIT/Apache pour l'application.
- Vidéo **et** audio, préchargement, bascule sans écran noir.
- Intégration dans `eframe`/`egui` (rendu `wgpu`).
- Démarrage d'un cue < 1 s, bascule < 1 s, pas de dérive audio > 50 ms sur 60 s.
- Taille d'installation et procédure d'installation acceptables pour un poste
  de régie.

## Candidats

| Candidat | Version | Licence | Packaging Windows |
|---|---|---|---|
| GStreamer + `gstreamer-rs` | 1.28.x / crate 0.25 | LGPL-2.1 (liaison dynamique) | MSI officiel (`winget`), runtime ~1 Go installé |
| libmpv + `libmpv` (crate) | mpv 0.42 / libmpv 2.x | GPL-2.0+ sur les builds publics | DLL `libmpv-2.dll` (~40 Mo) + `mpv-2.dll` deps |

Notes :

- GStreamer est le choix de l'ADR-0003. On ne passe à libmpv que si GStreamer
  échoue sur un critère bloquant.
- Les builds publics de libmpv sont GPL : distribuables, mais le binaire
  combiné ReFlesh devrait alors être GPL. Acceptable pour un projet ouvert,
  bloquant si une version fermée est un jour prévue.
- `ffmpeg` est déjà présent sur le poste de développement : il sert uniquement
  à générer les fichiers de test.

## Critères et seuils

| # | Critère | Seuil | Comment mesurer |
|---|---|---|---|
| 1 | Temps de préparation (NULL → PAUSED preroll) | < 700 ms | chrono autour de `set_state(PAUSED)` |
| 2 | Première image affichée après `PLAYING` | < 300 ms | timestamp du premier sample appsink |
| 3 | Bascule cue A → cue B préchargé | < 200 ms | chrono entre `Take` et premier sample B |
| 4 | Bascule sans préchargement | < 1 s | idem, pipeline créé à la volée |
| 5 | Décodage matériel | actif sur H.264 et HEVC | `d3d11videosink`/`dxvah264dec` présent, CPU < 25 % sur 1080p60 |
| 6 | Synchro audio | dérive < 50 ms sur 60 s | comparer position audio et vidéo, ou enregistrement |
| 7 | Intégration `wgpu` | texture mise à jour sans copie GPU→CPU→GPU | revue de code + CPU |
| 8 | Packaging | installation reproductible, documentée | procédure + taille |
| 9 | Licence | compatible MIT/Apache pour l'app | revue |

## Médias de test

À générer avec `ffmpeg` (déjà installé) dans `spikes/media/` (non versionné) :

```bash
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=50 -f lavfi -i sine=frequency=440 \
  -t 20 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac media/a-1080p50.mp4
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -f lavfi -i sine=frequency=660 \
  -t 20 -c:v libx265 -preset veryfast -pix_fmt yuv420p -c:a aac media/b-1080p60-hevc.mp4
ffmpeg -f lavfi -i testsrc2=size=3840x2160:rate=30 -f lavfi -i sine=frequency=880 \
  -t 20 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac media/c-4k30.mp4
```

Un fichier `testsrc2` permet de voir immédiatement une image figée, un
décrochage ou une désynchro (compteur incrusté).

## Protocole

1. Installer le runtime GStreamer MSVC et vérifier `gst-launch-1.0 --version`.
2. Le banc d'essai est `spikes/video-bench` (crate autonome, hors workspace) :
   il mesure les critères 1 à 6 et imprime une ligne par run.
3. Lancer 10 fois chaque scénario, garder la médiane et le pire cas.
4. Refaire la même chose avec libmpv si GStreamer échoue.
5. Consigner les résultats dans ce document et trancher dans l'ADR-0003.

Scénarios :

- **S1** : ouverture A, mesure préparation + première image.
- **S2** : A joue, B préchargé en PAUSED, `Take` → mesure bascule.
- **S3** : A joue, B non préchargé, `Take` → mesure bascule.
- **S4** : lecture 60 s de A, mesure dérive audio et CPU.
- **S5** : répétition de S2 20 fois, mesure mémoire et stabilité.

## Installation du runtime (Windows, poste de dev)

```powershell
winget install --id gstreamerproject.gstreamer --scope user
```

Puis vérifier que le dossier `bin` du runtime est dans `PATH` :

```powershell
gst-launch-1.0 --version
```

Le runtime n'est **pas** versionné et ne fait pas partie du dépôt.

## Résultats

Mesuré le 2026-12-07 sur Windows, Rust 1.100.1, GPU Intel Iris Xe, GStreamer
1.28.9 (MSVC), `spikes/video-bench` en release, 3 runs de 5 s par scénario.

| Critère | GStreamer | libmpv |
|---|---|---|
| 1. préparation | 60–80 ms à chaud ; 470–540 ms au tout premier usage (création du device D3D12) | non testé |
| 2. première image | 0–1 ms (pipeline prérollé) | non testé |
| 3. bascule préchargée | 0–1 ms | non testé |
| 4. bascule à froid | ≈ temps de préroll (60–500 ms) | non testé |
| 5. décodage matériel | `d3d12h264dec` / `d3d12h265dec` actifs | non testé |
| 6. dérive audio | non mesurée (branche audio sur `fakesink`) | non testé |
| 7. intégration wgpu | images RGBA via `appsink`, 1080p50/60 à 1.00× | non testé |
| 8. packaging | MSI officiel, ~1 Go installé (dev) | non testé |
| 9. licence | LGPL, liaison dynamique : compatible | GPL sur les builds publics |

Détail des runs :

| Média | Décodeur | fps | temps réel |
|---|---|---|---|
| 1080p50 H.264, matériel | `d3d12h264dec` | 49.7–50.0 | 1.00–1.01 |
| 1080p60 HEVC, matériel | `d3d12h265dec` | 59.7–60.0 | 1.00–1.01 |
| 1080p50 H.264, logiciel | `avdec_h264` | 49.7–49.9 | 1.00–1.01 |
| 1080p60 HEVC, logiciel | `avdec_h265` | 59.8–59.9 | 1.00 |
| 4K30 H.264, matériel | `d3d12h264dec` | 17.4–17.8 | **0.59–0.61** |

Constats :

- **1080p50/60 et HEVC tiennent le temps réel**, en matériel comme en logiciel.
- Le **premier** pipeline matériel paie ~0.5 s de création du device D3D12 ; les
  suivants tombent à ~60 ms. Le seuil de 700 ms est tenu, y compris à froid.
- Une vidéo **préchargée** bascule en moins d'une milliseconde : le preroll
  contient déjà l'image. La bascule à froid coûte le préroll.
- Le **4K30 ne tient pas** sur le chemin `appsink` (décodage GPU puis copie CPU
  en RGBA) : ~0.6×. Il faudra soit un rendu GPU direct (`d3d11videosink` en
  surimpression), soit documenter 4K comme non supporté en v1.
- Le son n'est pas encore validé : la branche audio est drainée dans un
  `fakesink` pour que qtdemux ne tombe pas en `not-linked`. La synchro réelle
  se mesure avec un vrai sink audio dans l'application.

Piège rencontré : `decodebin` expose des pads nommés `src_N`, pas
`video_N`/`audio_N`. Le routage se fait sur les caps (`video/`, `audio/`),
sinon le pipeline échoue en `not-linked`.

## Décision

**GStreamer est retenu.** Il passe les critères bloquants à 1080p, le décodage
matériel fonctionne, la bascule préchargée est immédiate et la licence reste
compatible avec MIT/Apache.

Points à traiter en Phase 2B :

1. rendu 4K : `d3d11videosink` en surimpression ou limitation explicite ;
2. synchro audio réelle avec `wasapi2sink` ;
3. mesure de la charge CPU du chemin `appsink` en conditions de show ;
4. réduction du runtime livré (plugins strictement nécessaires) pour le
   packaging.
