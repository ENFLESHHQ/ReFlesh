# ReFlesh — Plan directeur

> Plan de suivi du projet. Les cases se cochent au fil du développement.
> Plan détaillé de la première phase : [`2026-12-07-reflesh-phase-1-foundations.md`](./2026-12-07-reflesh-phase-1-foundations.md)

---

## 1. Ce qu'on construit

**ReFlesh** est une console de régie et de projection pour spectacles vivants :
conférences, cérémonies, festivals. Une seule application, un seul déroulé,
un seul bouton « à l'antenne ».

Le problème résolu, observé sur le terrain :

- un régisseur qui ne trouve pas la vidéo d'un participant et l'oublie ;
- une affiche « surprise » projetée trop tôt, qui gâche le suspense ;
- des fichiers éparpillés, des assets perdus, une recherche stressante en direct.

La promesse : **aucun cue oublié, aucune surprise grillée, aucune panique
devant l'écran.**

---

## 2. Décisions verrouillées

| Décision | Choix | Raison |
|---|---|---|
| Approche d'architecture | **C — cœur natif + moteurs embarqués** | Une seule app pour l'utilisateur, sans réécrire FFmpeg/LibreOffice |
| Langage | **Rust** (edition 2024, stable 1.100) | Performance, fiabilité, écosystème |
| Moteur PowerPoint | **DeckCraft** (MIT/Apache, Rust pur) | Import `.pptx` natif, transitions, animations, CLI de rendu |
| Intégration PPT v1 | **CLI DeckCraft en sidecar**, cache d'images | Découplage, robustesse, testable tout de suite |
| Budget | **0 $** | Pas de licence commerciale (Aspose, iSpring, ONLYOFFICE) |
| Licence ReFlesh | **MIT OR Apache-2.0** (à confirmer) | Compatible DeckCraft, GStreamer, LibreOffice, PDFium |
| Premier événement | **Conférence d'abord**, festival ensuite (à confirmer) | Plus petit rayon d'explosion pour un premier show live |
| Périmètre v1 | **Écran uniquement** : déroulé, prévisu/programme, vidéo/image/PPT, chrono | Pas de lumière, pas de mixage, pas de multi-machine |
| Orchestration (vMix, SCS, Daslight, StageTimer, Companion) | **Après la v1**, par OSC/HTTP/MIDI/Art-Net | Ne pas bloquer le cœur sur des intégrations |

---

## 3. Décisions à confirmer

- [ ] **Premier événement** : conférence IFC ou festival cosplay ? Quelle date ?
- [ ] **Licence** : MIT/Apache-2.0 ou AGPLv3 ? (MIT/Apache recommandé)
- [ ] **UI** : `egui`/`eframe` (recommandé, aligné avec DeckCraft) ou `iced` ?
- [ ] **Moteur vidéo** : GStreamer (recommandé) ou libmpv ? (spike en Phase 2)
- [ ] **Matériel exact** : modèle de console, interface lumière, projecteur, PC de régie
- [ ] **Langue de l'interface** : français d'abord, prêt pour l'i18n ?

---

## 4. Architecture cible

```
ReFlesh-Projet/
├─ Cargo.toml                  workspace
├─ apps/
│  └─ reflesh/                 binaire desktop (UI + câblage)
├─ crates/
│  ├─ reflesh-core/            domaine, état du show, commandes, erreurs
│  ├─ reflesh-store/           projet, manifeste, sauvegarde, assets
│  ├─ reflesh-media/           vidéo, image, PDF, audio (Phase 2)
│  ├─ reflesh-render/          composition, sortie écran, wgpu (Phase 2)
│  ├─ reflesh-ppt/             pont DeckCraft + fallback PDF (Phase 2)
│  ├─ reflesh-ui/              écran opérateur egui (Phase 3)
│  ├─ reflesh-control/         clavier, MIDI, OSC, télécommande (Phase 5+)
│  └─ reflesh-cli/             outils headless (Phase 1)
├─ docs/
│  └─ adr/                     décisions d'architecture
└─ tests/                      tests d'intégration et fixtures
```

Règle de dépendance : `core` ne dépend de rien d'autre que des types ;
`store` dépend de `core` ; `cli` dépend de `core` + `store` ; l'UI dépend de
tout mais rien ne dépend de l'UI.

---

## 5. Modèle du déroulé

```
Événement
└─ Instance   (un moment : ouverture, concours, conférence, remise, clôture)
   └─ Cue    (un participant, une vidéo, un discours, une affiche)
      └─ Assets (vidéo, image, présentation, PDF, audio)
```

Chaque cue a un état : **à venir → armé → à l'antenne → passé**.
Un cue peut être **verrouillé** : il ne peut pas être pris avant son point
du déroulé, et le déverrouillage exige un geste explicite.

Un asset vit dans une **bibliothèque d'événement** et peut être référencé par
plusieurs instances et plusieurs cues, sans duplication.

### Règles du moteur

- `Arm(cue)` : place le cue en prévisu. Autorisé même si verrouillé
  (le prévisu est privé, la salle ne voit rien).
- `Take(cue)` : exige que le cue soit armé **et** non verrouillé.
  Le cue précédemment à l'antenne passe à « passé ».
- `Unlock(cue)` : seul moyen de rendre un cue verrouillé prenable.
- `Next` / `Back` : arment le cue suivant/précédent, sans prendre à l'antenne.
- `Finish` : marque le cue courant « passé » et coupe l'antenne.
- `Clear` : coupe l'antenne et passe au noir.
- `Black(bool)` : noir sans changer l'état du cue.

---

## 6. Format de projet

Un projet est **un dossier portable** qu'on copie d'une machine à l'autre :

```
MaConference.reflesh/
├─ project.json          manifeste (schéma versionné)
├─ assets/               fichiers copiés, nommés par hash
├─ cache/
│  ├─ thumbnails/
│  └─ decks/<sha256>/slide-0001.png
├─ backups/              sauvegardes horodatées
└─ logs/
```

Règles :

- chemins **relatifs** uniquement, séparateur `/` ;
- refus des chemins absolus et de `..` ;
- écriture **atomique** du manifeste (fichier temporaire + remplacement) ;
- sauvegarde à chaque `save`, rotation des 20 dernières ;
- reprise automatique depuis le backup le plus récent si `project.json` est corrompu ;
- vérification des fichiers manquants au chargement et à la validation.

---

## 7. Phases et cases à cocher

### Phase 0 — Cadrage et fondations (1–2 semaines)

- [x] Convertir le dépôt en workspace Cargo (`apps/`, `crates/`)
- [x] CI : `fmt`, `clippy -D warnings`, `test` sur Windows
- [x] ADR-0001 : architecture (approche C, frontières des crates)
- [x] ADR-0002 : licence (MIT/Apache) et politique de dépendances
- [x] ADR-0003 : UI (egui) et moteur vidéo (GStreamer)
- [x] `README.md`, `CONTRIBUTING.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`
- [ ] Lister le matériel réel disponible (console, lumière, projecteur, PC)
- [ ] Fixer le premier événement et sa date
- [x] Écrire les critères de réussite du premier show (voir § 8)

**Porte :** le workspace compile, la CI est verte, les décisions sont écrites.

### Phase 1 — Domaine, projet, CLI (2–3 semaines)

- [x] IDs typés (`EventId`, `InstanceId`, `CueId`, `AssetId`) + erreurs
- [x] Modèle `Project` / `Instance` / `Cue` / `Asset` + validation
- [x] Moteur d'état du show (arm / take / lock / next / back / finish / clear)
- [x] Store : création, ouverture, sauvegarde atomique, backups, reprise
- [x] Résolution des assets, fichiers manquants, sécurité des chemins, hash
- [x] CLI : `new`, `info`, `validate`, `add-asset`, `add-instance`, `add-cue`, `attach-asset`
- [x] Fixture « golden » + test de bout en bout
- [x] Documentation et tag `v0.1.0-phase1`

**Porte :** on crée un projet en CLI, on y ajoute des assets et des cues, on
le valide, on le rouvre, et une coupure simulée ne perd rien.

### Phase 2 — Affichage et médias (3–5 semaines)

> Plan détaillé 2A : [`2026-12-07-reflesh-phase-2a-session-output.md`](./2026-12-07-reflesh-phase-2a-session-output.md)

- [x] Fenêtre de sortie sur l'écran choisi (`--output-monitor`, plein écran)
- [x] Prévisu / programme + `Take` + noir
- [x] Application opérateur minimale (déroulé, clavier, sauvegarde)
- [x] Rendu image `contain` (cadrage sans déformation)
- [x] Projet de démo (`demo/Conf.reflesh`, non versionné)
- [x] `--list-monitors` + repli en fenêtre si l'index est invalide
- [x] Raccourcis clavier actifs même quand la fenêtre Sortie a le focus
- [x] Spike vidéo : GStreamer retenu (1080p50/60, HEVC, bascule < 1 ms)
- [ ] Rendu 4K : `d3d11videosink` en surimpression ou limitation documentée
- [ ] Synchro audio réelle avec un sink WASAPI
- [ ] Logo / écran d'attente
- [ ] Rendu image `cover` / orientation / fond
- [ ] Répétition manuelle sur second écran
- [ ] Lecture vidéo + audio, préchargement, bascule < 1 s, synchro son/image
- [ ] Rendu PDF (`pdfium-render`) et import PDF direct
- [ ] Pont DeckCraft : `.pptx` → images en cache ; fallback PDF/LibreOffice
- [ ] Transitions cut / fade
- [ ] Tests sur 1 vrai deck + 3 vidéos + 1 PDF
- [ ] Documentation du pipeline média

**Porte :** une conférence factice se déroule de bout en bout sur le
projecteur, sans crash, avec des vidéos qui démarrent en moins d'une seconde.

### Phase 3 — Déroulé et UI opérateur (3–4 semaines)

- [ ] Liste du déroulé : instances, cues, états, réordonnancement
- [ ] Écran opérateur : déroulé, prévisu, programme, prochain cue, horloge
- [ ] Éditeur de cue : assets, notes, durée, verrou
- [ ] Clavier : suivant / précédent / prendre / noir / annuler
- [ ] Undo/redo et confirmations des actions destructives
- [ ] Sauvegarde automatique + reprise au cue N
- [ ] Tests d'ergonomie : tenir un show sans souris

**Porte :** un opérateur seul déroule une conférence complète au clavier.

### Phase 4 — Assets et import de dossiers (2–3 semaines)

- [ ] Bibliothèque d'assets : vignettes, recherche, tags
- [ ] Import d'un dossier en vrac → proposition d'instances et de cues
- [ ] Hash, doublons, relink, fichiers manquants
- [ ] Portabilité : copie du projet sur une autre machine
- [ ] Rapport d'import (ce qui a été reconnu, ce qui manque)

**Porte :** on importe un dossier de festival mal rangé et on obtient un
déroulé utilisable en moins de dix minutes.

### Phase 5 — Chrono, vue confiance, télécommande (2 semaines)

- [ ] Chrono par cue et par instance, dépassement signalé
- [ ] Vue confiance pour l'hôte (second écran ou page web locale)
- [ ] Télécommande téléphone (WebSocket) avec permissions
- [ ] Verrou respecté côté télécommande
- [ ] Journal des actions (qui a projeté quoi, quand)

**Porte :** l'hôte voit son chrono, et la télécommande ne peut pas griller
une affiche verrouillée.

### Phase 6 — Robustesse et premier vrai show (3–4 semaines)

- [ ] Panneau « santé de la régie » (écrans, audio, cache, assets)
- [ ] Watchdog, logs, reprise au cue N, écran de secours
- [ ] Mode répétition / dry run
- [ ] Procédure de machine de secours
- [ ] Répétition générale avec le vrai contenu
- [ ] Corrections issues de la répétition

**Porte :** le premier événement réel passe avec les critères du § 8.

### Phase 7+ — Orchestration et extension (post-v1)

- [ ] Actions par cue : OSC / HTTP / MIDI
- [ ] Profils vMix, Show Cue Systems, Daslight, StageTimer, Companion
- [ ] Sortie DMX / Art-Net native (scènes simples)
- [ ] Cues audio natifs (musique, jingles) + ducking via la console
- [ ] Multi-machine (régie + projection) et failover
- [ ] Mixage micro natif (le plus tard possible)
- [ ] Multi-salle, NDI, streaming

---

## 8. Critères de réussite du premier show

- [ ] 100 % des cues passés — aucun oubli
- [ ] 0 affichage prématuré — aucune surprise grillée
- [ ] 0 crash, 0 redémarrage
- [ ] Bascule vidéo < 1 s
- [ ] Un opérateur seul, sans formation, tient le show
- [ ] Le projet est copiable sur une machine de secours et reprend au bon cue

---

## 9. Risques et parades

| Risque | Impact | Parade |
|---|---|---|
| Vidéo qui saccade ou démarre en retard | Show raté | Spike Phase 2, préchargement, décodage matériel, test sur le PC réel |
| DeckCraft encore en alpha | API instable, bugs | CLI en sidecar d'abord, commit épinglé, fallback PDF/LibreOffice |
| Fidélité PPTX insuffisante | Slides déformées | Corpus de vrais fichiers, fallback PDF, contribution amont |
| Crash GPU / pilote sur le PC de régie | Écran noir | Test sur matériel réel, backend de secours, watchdog |
| Assets perdus ou déplacés | Cue vide en direct | Hash, chemins relatifs, validation, sauvegardes |
| `project.json` corrompu | Perte du déroulé | Écriture atomique + backups + reprise |
| Périmètre « tout-en-un » trop large | Projet jamais fini | Portes de phase, non-goals v1, orchestration après la v1 |
| Matériel inconnu | Intégrations fictives | Inventaire en Phase 0, tests sur le matériel réel |
| Licence H.264 / codecs | Blocage de distribution | Vérifier avant diffusion, décoder open source ou conseil juridique |

---

## 10. Non-goals de la v1

- Montage vidéo ou édition de slides dans ReFlesh
- Mixage micro natif
- Contrôle lumière DMX natif
- Streaming / NDI
- Multi-salle et collaboration cloud
- Application mobile (seule la télécommande web est envisagée)
- Remplacement de vMix, SCS, Daslight ou Companion

---

## 11. Journal des décisions

| Date | Décision | Contexte |
|---|---|---|
| 2026-12-07 | Approche C retenue | Un seul logiciel pour l'utilisateur, moteurs embarqués dessous |
| 2026-12-07 | DeckCraft comme moteur PPT | Rust pur, MIT/Apache, 48/48 transitions, 64 effets (~85 % des usages) |
| 2026-12-07 | Budget 0 $ | Pas d'Aspose/iSpring/ONLYOFFICE |
| 2026-12-07 | v1 écran uniquement | Priorité aux deux ratés observés |
| 2026-12-07 | Conférence avant festival | Réduire le risque du premier show réel |
