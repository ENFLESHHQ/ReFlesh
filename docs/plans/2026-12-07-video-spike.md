# Spike vidéo — GStreamer vs libmpv

- **Phase** : 2B
- **Statut** : protocole écrit, mesures à faire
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
2. Créer `spikes/video-bench`, hors `default-members`, avec deux features :
   `gst` et `mpv`. Le binaire mesure les critères 1 à 6 et écrit un JSON.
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

À remplir après mesures.

| Critère | GStreamer | libmpv |
|---|---|---|
| 1. préparation | — | — |
| 2. première image | — | — |
| 3. bascule préchargée | — | — |
| 4. bascule à froid | — | — |
| 5. décodage matériel | — | — |
| 6. dérive audio | — | — |
| 7. intégration wgpu | — | — |
| 8. packaging | — | — |
| 9. licence | — | — |

## Règle de décision

- GStreamer si les critères 1 à 6 passent, même au prix d'un packaging plus
  lourd : c'est le seul candidat dont la licence ne contamine pas l'application.
- libmpv seulement si GStreamer rate un critère bloquant (latence ou décodage)
  et si le projet accepte un binaire combiné GPL.
- Sinon : garder GStreamer et revoir l'architecture (préchargement, proxy,
  transcodage à l'import) avant de changer de moteur.
