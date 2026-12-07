# video-bench

Banc d'essai du moteur vidéo de ReFlesh. Il mesure le preroll, la première
image, la bascule vers une vidéo préchargée, la cadence réelle et les décodeurs
effectivement utilisés.

Crate **autonome**, hors workspace : GStreamer n'est pas une dépendance du
build principal.

## Prérequis

Runtime + SDK GStreamer MSVC (1.28 ou plus récent), avec `bin` et
`pkgconfig` dans le `PATH` :

```powershell
winget install --id gstreamerproject.gstreamer --scope user
gst-inspect-1.0 --version
```

Ensuite, dans un nouveau terminal (pour récupérer le `PATH`) :

```bash
cd spikes/video-bench
cargo run --release -- ../media/a-1080p50.mp4 ../media/b-1080p60-hevc.mp4 --runs 5 --seconds 5
```

## Lecture des mesures

| Champ | Sens | Seuil |
|---|---|---|
| `preroll_ms` | temps pour préparer une vidéo en pause | < 700 ms |
| `first_frame_ms` | délai entre lecture et première image | < 300 ms |
| `switch_ms` | bascule vers une vidéo déjà préparée | < 200 ms |
| `fps` | images reçues par seconde | proche de la source |
| `realtime` | position du média / temps réel | ~1.00 |
| `decoders_*` | éléments de décodage utilisés | doit contenir `d3d11` ou `nv` si matériel |

Si `fps` s'effondre ou si `realtime` descend sous ~0.98, le pipeline ne tient
pas le temps réel (décodage logiciel trop lent, copie CPU excessive).

## Médias de test

Non versionnés. Générés avec `ffmpeg` :

```bash
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=50 -f lavfi -i sine=frequency=440 \
  -t 20 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac ../media/a-1080p50.mp4
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -f lavfi -i sine=frequency=660 \
  -t 20 -c:v libx265 -preset veryfast -pix_fmt yuv420p -c:a aac ../media/b-1080p60-hevc.mp4
ffmpeg -f lavfi -i testsrc2=size=3840x2160:rate=30 -f lavfi -i sine=frequency=880 \
  -t 20 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac ../media/c-4k30.mp4
```
