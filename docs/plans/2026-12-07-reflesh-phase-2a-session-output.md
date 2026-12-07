# ReFlesh — Phase 2A : session, sortie écran, images

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:executing-plans`
> (native) ou `superpowers:subagent-driven-development` (par tâche).
> Les étapes sont des cases à cocher (`- [ ]`).

**Goal:** Ouvrir un projet, piloter le déroulé depuis une fenêtre opérateur,
et projeter sur un écran choisi une image, une carte de cue ou du noir —
avec prévisu/programme, verrous et bascule au clavier.

**Architecture:** `reflesh-session` relie le domaine, le store et l'état du
show, et calcule le contenu à projeter. `reflesh-ui` contient la géométrie
pure (cadrage des images). `apps/reflesh` est l'application `eframe` : une
fenêtre opérateur et un viewport de sortie plein écran sur le moniteur choisi.
La vidéo, le PDF et le PPT arrivent en Phase 2B/2C.

**Tech Stack:** Rust 1.100, `eframe`/`egui` 0.38, `image` 0.25,
`reflesh-core`, `reflesh-store`.

**Spec:** [`2026-12-07-reflesh-roadmap.md`](./2026-12-07-reflesh-roadmap.md)

---

## Contraintes globales

- Windows d'abord, hors ligne, `#![forbid(unsafe_code)]`.
- Aucune image ne doit être décodée sur le chemin critique du direct sans
  cache : le contenu est chargé une fois par asset, puis réutilisé.
- Un asset manquant affiche une **carte rouge visible**, jamais un écran noir
  silencieux.
- Un cue verrouillé ne peut pas être pris (déjà garanti par `reflesh-core`).
- Le viewport de sortie est sans décoration, plein écran, sur le moniteur
  demandé (`--output-monitor <index>`), sinon le moniteur courant.
- L'application ne panique pas sur un projet absent, un asset illisible ou
  un moniteur invalide : elle affiche une erreur et continue.

## Review Focus

1. Un asset image supprimé → carte « Asset manquant » avec le chemin, pas de
   panique, pas de noir silencieux.
2. Un cue sans asset → carte avec le nom du cue, pas un écran noir.
3. Un asset vidéo/PPT/PDF en Phase 2A → carte « non pris en charge » avec le
   type, pas un noir silencieux.
4. Un moniteur de sortie invalide → repli sur le moniteur courant, message.
5. Une image très large ou très haute → cadrage `contain` sans déformation.

---

## Task 1 : crate `reflesh-session`

**Files:**
- Create: `crates/reflesh-session/Cargo.toml`, `src/lib.rs`, `src/error.rs`, `src/content.rs`
- Modify: `Cargo.toml` (workspace member auto via `crates/*`, deps `eframe`, `egui`, `image`)

**Interfaces:**
- `Session { store, project, state }`
- `Session::open(root) -> Result<Self, SessionError>`
- `Session::project()`, `Session::state()`
- `Session::apply(command) -> Result<Vec<ShowEvent>, SessionError>`
- `Session::save() -> Result<(), SessionError>`
- `SessionError::{Store, Show}`

- [ ] **Step 1 : test qui échoue**

Créer un projet, une instance, un cue, un asset image factice ; ouvrir la
session ; armer puis prendre ; vérifier `state().current()`.

- [ ] **Step 2 : implémenter** `Session` au-dessus de `ProjectStore` et
`reflesh_core::show::apply`.

- [ ] **Step 3 : vérifier** `cargo test -p reflesh-session`.

## Task 2 : contenu à projeter

**Files:**
- Create: `crates/reflesh-session/src/content.rs`
- Modify: `src/lib.rs`

**Interfaces:**
- `DisplayContent::{Black, CueCard, Image, MissingAsset, Unsupported}`
- `Session::program() -> DisplayContent`
- `Session::preview() -> DisplayContent`
- `Session::asset_path(&Asset) -> Result<PathBuf, SessionError>`

Règles :
- `program()` renvoie `Black` si `state.is_black()`, sinon le contenu du cue
  courant.
- `preview()` renvoie le contenu du cue armé, même si le programme est noir.
- Cue sans asset → `CueCard { title, subtitle: instance.name }`.
- Premier asset image existant → `Image { asset, path }`.
- Asset introuvable ou fichier absent → `MissingAsset { asset, path }`.
- Asset non-image → `Unsupported { asset, kind }`.

- [ ] **Step 1 : tests** image, cue card, missing, unsupported, black.
- [ ] **Step 2 : implémenter**.
- [ ] **Step 3 : vérifier**.

## Task 3 : géométrie de cadrage

**Files:**
- Create: `crates/reflesh-ui/Cargo.toml`, `src/lib.rs`

**Interfaces:**
- `fit_rect(content: egui::Vec2, target: egui::Rect) -> egui::Rect`
  (équivalent `contain`, centré, sans déformation).

- [ ] **Step 1 : tests** image large, image haute, même ratio.
- [ ] **Step 2 : implémenter**.
- [ ] **Step 3 : vérifier**.

## Task 4 : application eframe, fenêtre opérateur

**Files:**
- Modify: `apps/reflesh/Cargo.toml`
- Create: `apps/reflesh/src/app.rs`
- Modify: `apps/reflesh/src/main.rs`

**Interfaces:**
- `ReFleshApp::new(cc, session, output_decision)`
- `impl eframe::App for ReFleshApp` avec `fn ui(&mut self, ui: &mut Ui, frame: &mut Frame)`
- `--project <path>` obligatoire, `--output-monitor <index>` optionnel, `--list-monitors` pour afficher les écrans.

Fenêtre opérateur : liste du déroulé (instances/cues/états), aperçu
prévisu/programme, boutons `Armer`, `Prendre`, `Noir`, `Suivant`.

- [ ] **Step 1 : scaffold** qui compile et affiche le projet.
- [ ] **Step 2 : liste du déroulé** et sélection.
- [ ] **Step 3 : boutons** branchés sur `Session::apply`.

## Task 5 : viewport de sortie

**Files:**
- Modify: `apps/reflesh/src/app.rs`

**Interfaces:**
- `show_viewport_immediate` avec `ViewportId` dédié.
- `ViewportBuilder::with_decorations(false).with_fullscreen(true)`,
  `with_monitor(index)` si fourni.

Rendu : noir, carte de cue, image cadrée, carte asset manquant, carte non
pris en charge. Cache `HashMap<AssetId, TextureHandle>`.

- [ ] **Step 1 : viewport vide noir**.
- [ ] **Step 2 : rendu des cartes**.
- [ ] **Step 3 : rendu image + cache**.
- [ ] **Step 4 : repli moniteur invalide**.

## Task 6 : clavier, noir, sauvegarde

- [ ] Flèches : armer précédent/suivant.
- [ ] Entrée/Espace : prendre le cue armé.
- [ ] `N` : suivant ; `B` : noir ; `Ctrl+S` : sauvegarder.
- [ ] Le focus clavier reste dans la fenêtre opérateur.

## Task 7 : répétition manuelle et docs

- [ ] Générer un projet de démo avec 3 images et 1 cue sans asset.
- [ ] Dérouler au clavier, vérifier la sortie sur le second écran.
- [ ] Mettre à jour l'ADR-0003 (eframe/egui confirmé, API 0.38).
- [ ] `cargo fmt`, `clippy -D warnings`, `cargo test --workspace`.
- [ ] Commit et tag `v0.2.0-phase2a`.

## Porte de sortie

- [ ] Un projet s'ouvre, le déroulé s'affiche.
- [ ] Une image est projetée sur l'écran choisi, cadrée sans déformation.
- [ ] Un asset manquant et un cue sans asset affichent une carte visible.
- [ ] `B` met au noir, `Entrée` prend le cue armé.
- [ ] Aucun panic sur projet absent, asset illisible, moniteur invalide.
- [ ] Tests, fmt et clippy verts.
