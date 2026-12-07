# ReFlesh — Phase 0/1 : fondations, domaine, store, CLI

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:executing-plans`
> (native) ou `superpowers:subagent-driven-development` (par tâche) pour
> implémenter ce plan. Les étapes sont des cases à cocher (`- [ ]`).

**Goal:** Poser un workspace Rust propre, le modèle de déroulé, le moteur
d'état du show, le format de projet portable et une CLI qui crée, remplit,
valide et rouvre un projet sans perte de données.

**Architecture:** Workspace Cargo. `reflesh-core` ne contient que le domaine
et le moteur d'état (aucune E/S). `reflesh-store` possède le dossier projet,
le manifeste, les sauvegardes atomiques et la résolution des assets.
`reflesh-cli` expose le tout en ligne de commande. L'UI arrive en Phase 3.

**Tech Stack:** Rust 1.100 / edition 2024, `serde`, `serde_json`, `uuid`,
`chrono`, `thiserror`, `clap`, `sha2`, `tempfile`, `assert_cmd`.

**Spec:** [`2026-12-07-reflesh-roadmap.md`](./2026-12-07-reflesh-roadmap.md)

---

## Contraintes globales

- Rust stable **1.100**, edition **2024**.
- `#![forbid(unsafe_code)]` dans chaque crate.
- Windows d'abord ; Linux/macOS plus tard.
- **Hors ligne** : aucune requête réseau en Phase 1.
- Licence **MIT OR Apache-2.0**.
- Erreurs typées ; pas de `unwrap()`/`expect()` dans le code de bibliothèque
  (uniquement dans les tests).
- IDs : UUID v4. Horodatages : UTC. Durées : millisecondes entières.
- Manifeste : `project.json`, `schema_version = 1`.
- Chemins d'assets **relatifs**, séparateur `/`, refus des chemins absolus
  et de `..`.
- Écriture du manifeste **atomique** ; backup à chaque sauvegarde ;
  rotation des 20 derniers.
- Tests : `cargo test --workspace`. Qualité :
  `cargo fmt --all -- --check` et
  `cargo clippy --workspace --all-targets -- -D warnings`.

## Méthode

Chaque tâche suit le cycle : test qui échoue → exécution → implémentation
minimale → exécution verte → commit. Une tâche = un livrable testable.
On ne passe pas à la phase suivante tant que la porte n'est pas franchie.

## Review Focus

Ces cinq cas sont ceux qui feront le plus mal en direct. Chacun a son test
dans la tâche qui possède le code.

1. Un cue pointe vers un asset supprimé → `validate` le signale, aucun panic,
   aucune image noire silencieuse.
2. Un cue verrouillé → `Take` échoue, et aucun chemin ne le contourne.
3. Projet copié sur un autre disque → les chemins relatifs se résolvent, le
   cache manquant est tolérable.
4. `project.json` corrompu (coupure de courant) → reprise depuis le backup,
   jamais de perte totale.
5. Deux cues partagent le même asset → aucune mutation de l'asset via un cue.

---

## Task 1 : Workspace Cargo

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/reflesh-core/Cargo.toml`, `crates/reflesh-core/src/lib.rs`
- Create: `crates/reflesh-store/Cargo.toml`, `crates/reflesh-store/src/lib.rs`
- Create: `crates/reflesh-cli/Cargo.toml`, `crates/reflesh-cli/src/main.rs`, `crates/reflesh-cli/src/lib.rs`
- Create: `apps/reflesh/Cargo.toml`, `apps/reflesh/src/main.rs`
- Create: `rust-toolchain.toml`
- Delete: `src/main.rs`

**Interfaces:**
- Produces: les noms de crates `reflesh_core`, `reflesh_store`, `reflesh_cli`,
  et le binaire `reflesh`.

- [ ] **Step 1 : Écrire le workspace**

`Cargo.toml` :

```toml
[workspace]
resolver = "3"
members = ["crates/*", "apps/*"]
default-members = ["crates/reflesh-core", "crates/reflesh-store", "crates/reflesh-cli"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"
rust-version = "1.100"

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
thiserror = "2"
clap = { version = "4", features = ["derive"] }
sha2 = "0.10"
hex = "0.4"
tempfile = "3"
assert_cmd = "2"
predicates = "3"

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = "warn"
```

`rust-toolchain.toml` :

```toml
[toolchain]
channel = "1.100"
components = ["rustfmt", "clippy"]
```

Chaque crate hérite des lints et des métadonnées :

```toml
[package]
name = "reflesh-core"
version.workspace = true
edition.workspace = true
license.workspace = true

[lints]
workspace = true
```

- [ ] **Step 2 : Créer les crates vides**

`crates/reflesh-core/src/lib.rs` :

```rust
#![forbid(unsafe_code)]
```

Idem pour `reflesh-store`. `reflesh-cli/src/lib.rs` : `#![forbid(unsafe_code)]`.
`reflesh-cli/src/main.rs` et `apps/reflesh/src/main.rs` :

```rust
fn main() {
    println!("reflesh");
}
```

- [ ] **Step 3 : Vérifier**

Run: `cargo test --workspace`
Expected: PASS, 0 test.

- [ ] **Step 4 : Commit**

```bash
git add Cargo.toml rust-toolchain.toml crates apps
git commit -m "chore: convert repo to cargo workspace"
```

---

## Task 2 : IDs et erreurs

**Files:**
- Create: `crates/reflesh-core/src/ids.rs`
- Create: `crates/reflesh-core/src/error.rs`
- Modify: `crates/reflesh-core/src/lib.rs`

**Interfaces:**
- Produces:
  - `EventId`, `InstanceId`, `CueId`, `AssetId` (newtypes sur `Uuid`,
    `Copy`, `Eq`, `Hash`, `Serialize`, `Deserialize`).
  - `EventId::new() -> EventId` (idem pour les trois autres).
  - `ShowError::{UnknownCue(CueId), NotArmed(CueId), Locked(CueId)}`.
  - `ModelError::UnknownInstance(InstanceId)`.

- [ ] **Step 1 : Test qui échoue**

`crates/reflesh-core/src/ids.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_id_json_round_trip() {
        let id = EventId::new();
        let json = serde_json::to_string(&id).unwrap();
        let back: EventId = serde_json::from_str(&json).unwrap();
        assert_eq!(id, back);
    }

    #[test]
    fn two_new_ids_differ() {
        assert_ne!(CueId::new(), CueId::new());
    }
}
```

`crates/reflesh-core/src/error.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_error_names_the_cue() {
        let id = CueId::new();
        let msg = ShowError::Locked(id).to_string();
        assert!(msg.contains("verrouillé"));
        assert!(msg.contains(&id.0.to_string()));
    }
}
```

- [ ] **Step 2 : Vérifier l'échec**

Run: `cargo test -p reflesh-core`
Expected: FAIL (types non définis).

- [ ] **Step 3 : Implémenter**

Chaque ID :

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventId(pub Uuid);

impl EventId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EventId {
    fn default() -> Self {
        Self::new()
    }
}
```

Répéter pour `InstanceId`, `CueId`, `AssetId`.

`error.rs` :

```rust
use thiserror::Error;
use crate::ids::{CueId, InstanceId};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ShowError {
    #[error("cue inconnu: {0:?}")]
    UnknownCue(CueId),
    #[error("le cue {0:?} n'est pas armé")]
    NotArmed(CueId),
    #[error("le cue {0:?} est verrouillé")]
    Locked(CueId),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ModelError {
    #[error("instance inconnue: {0:?}")]
    UnknownInstance(InstanceId),
}
```

`lib.rs` :

```rust
pub mod error;
pub mod ids;

pub use error::{ModelError, ShowError};
pub use ids::{AssetId, CueId, EventId, InstanceId};
```

Ajouter `serde_json` en `[dev-dependencies]` de `reflesh-core`.

- [ ] **Step 4 : Vérifier**

Run: `cargo test -p reflesh-core`
Expected: PASS.

- [ ] **Step 5 : Commit**

```bash
git add crates/reflesh-core
git commit -m "feat(core): typed ids and errors"
```

---

## Task 3 : Modèle Event / Instance / Cue / Asset

**Files:**
- Create: `crates/reflesh-core/src/model.rs`
- Modify: `crates/reflesh-core/src/lib.rs`

**Interfaces:**
- Produces:
  - `Project { schema_version, id, name, created_at, updated_at, assets, instances }`
  - `Instance { id, name, kind, assets, cues }`
  - `Cue { id, name, assets, notes, duration_ms, locked }`
  - `Asset { id, name, kind, relative_path, sha256, bytes, added_at }`
  - `InstanceKind`, `AssetKind`, `ValidationIssue`
  - `Project::new(name)`, `add_instance(name, kind) -> InstanceId`,
    `add_cue(instance, name) -> Result<CueId, ModelError>`,
    `add_asset(asset)`, `cue(id) -> Option<&Cue>`, `cue_mut(id)`,
    `instance_of(cue) -> Option<&Instance>`, `ordered_cues() -> Vec<CueId>`,
    `validate() -> Vec<ValidationIssue>`
  - `is_safe_relative(path: &Path) -> bool`

- [ ] **Step 1 : Tests qui échouent**

`crates/reflesh-core/src/model.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn asset(path: &str) -> Asset {
        Asset {
            id: AssetId::new(),
            name: "a".into(),
            kind: AssetKind::Video,
            relative_path: PathBuf::from(path),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn project_round_trips_json() {
        let mut p = Project::new("Conférence");
        let inst = p.add_instance("Ouverture", InstanceKind::Opening);
        p.add_cue(inst, "Mot de bienvenue").unwrap();
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn validate_flags_unknown_asset() {
        let mut p = Project::new("X");
        let inst = p.add_instance("S", InstanceKind::Segment);
        let cue = p.add_cue(inst, "C").unwrap();
        p.cue_mut(cue).unwrap().assets.push(AssetId::new());
        assert!(p.validate().iter().any(|i| matches!(i, ValidationIssue::UnknownAsset { .. })));
    }

    #[test]
    fn validate_rejects_parent_and_absolute_paths() {
        let mut p = Project::new("X");
        p.add_asset(asset("../evade.mp4"));
        p.add_asset(asset("/abs.mp4"));
        let issues = p.validate();
        assert_eq!(
            issues.iter().filter(|i| matches!(i, ValidationIssue::UnsafeAssetPath { .. })).count(),
            2
        );
    }

    #[test]
    fn ordered_cues_follow_instance_order() {
        let mut p = Project::new("X");
        let a = p.add_instance("A", InstanceKind::Segment);
        let b = p.add_instance("B", InstanceKind::Segment);
        let a1 = p.add_cue(a, "A1").unwrap();
        let a2 = p.add_cue(a, "A2").unwrap();
        let b1 = p.add_cue(b, "B1").unwrap();
        assert_eq!(p.ordered_cues(), vec![a1, a2, b1]);
    }
}
```

- [ ] **Step 2 : Vérifier l'échec**

Run: `cargo test -p reflesh-core model`
Expected: FAIL (types non définis).

- [ ] **Step 3 : Implémenter**

Constantes et types dans `model.rs` :

```rust
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub id: EventId,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub assets: BTreeMap<AssetId, Asset>,
    pub instances: Vec<Instance>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: InstanceId,
    pub name: String,
    pub kind: InstanceKind,
    pub assets: Vec<AssetId>,
    pub cues: Vec<Cue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub id: CueId,
    pub name: String,
    pub assets: Vec<AssetId>,
    pub notes: Option<String>,
    pub duration_ms: Option<u64>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub id: AssetId,
    pub name: String,
    pub kind: AssetKind,
    pub relative_path: PathBuf,
    pub sha256: Option<String>,
    pub bytes: Option<u64>,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstanceKind {
    Opening,
    Segment,
    Contest,
    Talk,
    Break,
    Closing,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Video,
    Image,
    Presentation,
    Pdf,
    Audio,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationIssue {
    UnknownAsset { cue: CueId, asset: AssetId },
    UnknownInstanceAsset { instance: InstanceId, asset: AssetId },
    DuplicateCue(CueId),
    UnsafeAssetPath { asset: AssetId, path: PathBuf },
}
```

`lib.rs` : ajouter

```rust
pub mod model;
pub use model::{Asset, AssetKind, Cue, Instance, InstanceKind, Project, ValidationIssue};
```

`Project::new` initialise les timestamps et `schema_version`.
`add_instance` pousse et retourne l'ID.
`add_cue` cherche l'instance, erreur `UnknownInstance` sinon.
`order` : parcours des `instances` puis des `cues` dans l'ordre.
`validate` :
- chaque asset : `is_safe_relative(&relative_path)` sinon `UnsafeAssetPath` ;
- chaque cue : asset inconnu → `UnknownAsset` ;
- chaque instance : asset inconnu → `UnknownInstanceAsset` ;
- doublons de `CueId` dans toutes les instances → `DuplicateCue`.

`is_safe_relative` :

```rust
pub fn is_safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}
```

- [ ] **Step 4 : Vérifier**

Run: `cargo test -p reflesh-core`
Expected: PASS.

- [ ] **Step 5 : Commit**

```bash
git add crates/reflesh-core
git commit -m "feat(core): event, instance, cue and asset model"
```

---

## Task 4 : Moteur d'état du show

**Files:**
- Create: `crates/reflesh-core/src/show.rs`
- Modify: `crates/reflesh-core/src/lib.rs`

**Interfaces:**
- Produces:
  - `ShowState { current: Option<CueId>, armed: Option<CueId>, black: bool, states: BTreeMap<CueId, CueState> }`
  - `CueState::{Upcoming, Armed, Live, Played}`
  - `Command::{Arm, Take, Lock, Unlock, Next, Back, Finish, Clear, Black}`
  - `ShowEvent::{Armed, Taken, Finished, Locked, Unlocked, Cleared, BlackChanged}`
  - `apply(project: &mut Project, state: &mut ShowState, command: Command) -> Result<Vec<ShowEvent>, ShowError>`

- [ ] **Step 1 : Tests qui échouent**

`crates/reflesh-core/src/show.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{InstanceKind, Project};

    fn fixture() -> (Project, CueId, CueId, CueId) {
        let mut p = Project::new("Show");
        let a = p.add_instance("A", InstanceKind::Segment);
        let b = p.add_instance("B", InstanceKind::Segment);
        let c1 = p.add_cue(a, "C1").unwrap();
        let c2 = p.add_cue(a, "C2").unwrap();
        let c3 = p.add_cue(b, "C3").unwrap();
        (p, c1, c2, c3)
    }

    #[test]
    fn arm_sets_preview_without_taking() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        assert_eq!(s.armed, Some(c1));
        assert_eq!(s.current, None);
    }

    #[test]
    fn take_requires_armed() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        assert_eq!(
            apply(&mut p, &mut s, Command::Take(c1)),
            Err(ShowError::NotArmed(c1))
        );
    }

    #[test]
    fn take_moves_armed_cue_live() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        assert_eq!(s.current, Some(c1));
        assert_eq!(s.states.get(&c1), Some(&CueState::Live));
        assert!(!s.black);
    }

    #[test]
    fn take_locked_cue_fails() {
        let (mut p, c1, _, _) = fixture();
        p.cue_mut(c1).unwrap().locked = true;
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        assert_eq!(
            apply(&mut p, &mut s, Command::Take(c1)),
            Err(ShowError::Locked(c1))
        );
        assert_eq!(s.current, None);
    }

    #[test]
    fn unlock_then_take_succeeds() {
        let (mut p, c1, _, _) = fixture();
        p.cue_mut(c1).unwrap().locked = true;
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Unlock(c1)).unwrap();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        assert_eq!(s.current, Some(c1));
    }

    #[test]
    fn next_finishes_current_and_arms_next() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.states.get(&c1), Some(&CueState::Played));
        assert_eq!(s.armed, Some(c2));
        assert_eq!(s.current, None);
    }

    #[test]
    fn next_crosses_instance_boundary() {
        let (mut p, _, c2, c3) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c2)).unwrap();
        apply(&mut p, &mut s, Command::Take(c2)).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, Some(c3));
    }

    #[test]
    fn back_arms_previous_without_taking() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c2)).unwrap();
        apply(&mut p, &mut s, Command::Take(c2)).unwrap();
        apply(&mut p, &mut s, Command::Back).unwrap();
        assert_eq!(s.armed, Some(c1));
        assert_eq!(s.current, Some(c2));
    }

    #[test]
    fn clear_blacks_output_and_finishes_current() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Clear).unwrap();
        assert_eq!(s.current, None);
        assert!(s.black);
        assert_eq!(s.states.get(&c1), Some(&CueState::Played));
    }

    #[test]
    fn arming_another_cue_disarms_previous() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Arm(c2)).unwrap();
        assert_eq!(s.states.get(&c1), Some(&CueState::Upcoming));
        assert_eq!(s.states.get(&c2), Some(&CueState::Armed));
    }
}
```

- [ ] **Step 2 : Vérifier l'échec**

Run: `cargo test -p reflesh-core show`
Expected: FAIL.

- [ ] **Step 3 : Implémenter**

Règles exactes :

- `Arm(id)` : cue doit exister ; si un autre cue est `Armed`, il redevient
  `Upcoming` ; le cue devient `Armed` ; `armed = Some(id)`.
- `Take(id)` : cue doit exister ; si `locked` → `ShowError::Locked` ;
  si `armed != Some(id)` → `ShowError::NotArmed` ; si un autre cue est
  `Armed`, il redevient `Upcoming` ; l'ancien `current` passe `Played` ;
  le cue passe `Live` ; `current = Some(id)`, `armed = None`,
  `black = false`.
- `Lock(id)` / `Unlock(id)` : modifient `Cue.locked` dans le projet.
- `Next` : si `current`, il passe `Played` puis `current = None` ; armer le
  cue suivant dans `ordered_cues()` ; renvoyer `Finished` puis `Armed`.
- `Back` : armer le cue précédent sans changer `current`.
- `Finish` : `current` passe `Played`, `current = None`.
- `Clear` : `current` passe `Played`, `current = None`, `black = true`.
- `Black(b)` : `black = b`.

`lib.rs` : ajouter

```rust
pub mod show;
pub use show::{apply, Command, CueState, ShowEvent, ShowState};
```

Helpers privés : `state_of`, `set_state`, `index_of`.

- [ ] **Step 4 : Vérifier**

Run: `cargo test -p reflesh-core`
Expected: PASS (tous les tests du domaine).

- [ ] **Step 5 : Commit**

```bash
git add crates/reflesh-core
git commit -m "feat(core): show state machine with locks and preview/program"
```

---

## Task 5 : Store, manifeste, sauvegarde atomique

**Files:**
- Create: `crates/reflesh-store/src/lib.rs`
- Create: `crates/reflesh-store/src/atomic.rs`
- Create: `crates/reflesh-store/src/error.rs`
- Create: `crates/reflesh-store/src/assets.rs`
- Modify: `crates/reflesh-store/Cargo.toml`

**Interfaces:**
- Produces:
  - `ProjectStore { root: PathBuf }`
  - `ProjectStore::create(root, name) -> Result<Self, StoreError>`
  - `ProjectStore::open(root) -> Result<(Self, Project), StoreError>`
  - `ProjectStore::save(&self, project: &mut Project) -> Result<(), StoreError>`
  - `ProjectStore::resolve_asset(&self, asset: &Asset) -> Result<PathBuf, StoreError>`
  - `ProjectStore::missing_assets(&self, project: &Project) -> Vec<AssetId>`
  - `hash_file(path: &Path) -> Result<String, StoreError>`
  - `StoreError` (E/S, JSON, projet existant, manifeste corrompu,
    schéma non supporté, chemin interdit)

- [ ] **Step 1 : Tests qui échouent**

`crates/reflesh-store/src/lib.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use reflesh_core::{InstanceKind, Project};
    use tempfile::tempdir;

    #[test]
    fn create_writes_manifest_and_dirs() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let _store = ProjectStore::create(&root, "Show").unwrap();
        assert!(root.join("project.json").is_file());
        for d in ["assets", "cache/thumbnails", "cache/decks", "backups", "logs"] {
            assert!(root.join(d).is_dir(), "{d}");
        }
    }

    #[test]
    fn open_round_trips() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        p.add_instance("Ouverture", InstanceKind::Opening);
        store.save(&mut p).unwrap();
        let (_store, back) = ProjectStore::open(&root).unwrap();
        assert_eq!(back.instances.len(), 1);
    }

    #[test]
    fn save_writes_a_backup() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        store.save(&mut p).unwrap();
        let backups = std::fs::read_dir(root.join("backups")).unwrap().count();
        assert!(backups >= 1);
    }

    #[test]
    fn corrupt_manifest_recovers_from_latest_backup() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        p.add_instance("A", InstanceKind::Segment);
        store.save(&mut p).unwrap();
        store.save(&mut p).unwrap();
        std::fs::write(root.join("project.json"), b"{ pas du json").unwrap();
        let (_store, back) = ProjectStore::open(&root).unwrap();
        assert_eq!(back.instances.len(), 1);
    }

    #[test]
    fn unsafe_asset_path_is_rejected() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        let asset = reflesh_core::Asset {
            id: reflesh_core::AssetId::new(),
            name: "x".into(),
            kind: reflesh_core::AssetKind::Video,
            relative_path: std::path::PathBuf::from("../x.mp4"),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        };
        let path = asset.relative_path.clone();
        p.add_asset(asset);
        assert!(matches!(store.resolve_asset(&p.assets.values().next().unwrap()), Err(StoreError::UnsafeAssetPath(p)) if p == path));
    }

    #[test]
    fn missing_assets_are_reported() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        let asset = reflesh_core::Asset {
            id: reflesh_core::AssetId::new(),
            name: "absent".into(),
            kind: reflesh_core::AssetKind::Video,
            relative_path: std::path::PathBuf::from("assets/absent.mp4"),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        };
        let id = asset.id;
        p.add_asset(asset);
        assert_eq!(store.missing_assets(&p), vec![id]);
    }
}
```

- [ ] **Step 2 : Vérifier l'échec**

Run: `cargo test -p reflesh-store`
Expected: FAIL.

- [ ] **Step 3 : Implémenter**

`error.rs` :

```rust
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("projet déjà existant: {0}")]
    AlreadyExists(PathBuf),
    #[error("pas un projet ReFlesh: {0}")]
    NotAProject(PathBuf),
    #[error("manifeste corrompu: {0}")]
    CorruptManifest(PathBuf),
    #[error("schéma non supporté: {0}")]
    UnsupportedSchema(u32),
    #[error("chemin d'asset interdit: {0}")]
    UnsafeAssetPath(PathBuf),
}
```

`atomic.rs` : `atomic_write(path, bytes)` avec `NamedTempFile::new_in(parent)`,
`write_all`, `sync_all`, `persist(path)`.

`lib.rs` :
- `create` : refuse si `project.json` existe ; crée les dossiers ;
  `Project::new(name)` ; `save`.
- `open` : lit `project.json` ; si JSON invalide, prend le backup le plus
  récent (`backups/project-*.json`) ; vérifie `schema_version`.
- `save` : met à jour `updated_at`, copie le `project.json` existant dans
  `backups/project-<UTC compact>.json` **avant** écriture, sérialise en JSON
  pretty, écrit atomiquement, garde les 20 derniers backups. Le backup
  contient donc le dernier état sain, pas l'état qu'on est en train d'écrire.
- `resolve_asset` : `is_safe_relative` sinon `UnsafeAssetPath` ;
  `Ok(root.join(relative_path))`.
- `missing_assets` : filtre les `resolve_asset` dont le fichier n'existe pas.
- `hash_file` : `Sha256` en streaming, retourne l'hexadécimal.

`assets.rs` : `hash_file` + helpers.

Dépendances `reflesh-store` : `reflesh-core`, `serde_json`, `chrono`,
`thiserror`, `tempfile`, `sha2`, `hex`.

- [ ] **Step 4 : Vérifier**

Run: `cargo test -p reflesh-store`
Expected: PASS.

- [ ] **Step 5 : Commit**

```bash
git add crates/reflesh-store
git commit -m "feat(store): portable project folder with atomic save and backups"
```

---

## Task 6 : CLI `new`, `info`, `validate`, `add-*`

**Files:**
- Create: `crates/reflesh-cli/src/lib.rs`
- Modify: `crates/reflesh-cli/src/main.rs`
- Modify: `crates/reflesh-cli/Cargo.toml`
- Create: `crates/reflesh-cli/tests/cli.rs`

**Interfaces:**
- Produces:
  - `run<I, T>(args: I) -> Result<(), CliError>`
  - commandes : `new`, `info`, `validate`, `add-asset`, `add-instance`,
    `add-cue`
  - `CliError` (Store, Model, UUID invalide, validation échouée)

- [ ] **Step 1 : Tests qui échouent**

`crates/reflesh-cli/tests/cli.rs` :

```rust
use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn new_creates_a_project() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    Command::cargo_bin("reflesh").unwrap()
        .args(["new", root.to_str().unwrap(), "--name", "Show"])
        .assert()
        .success();
    assert!(root.join("project.json").is_file());
}

#[test]
fn add_instance_and_cue_persist() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    Command::cargo_bin("reflesh").unwrap().args(["new", r, "--name", "Show"]).assert().success();
    let out = Command::cargo_bin("reflesh").unwrap()
        .args(["add-instance", r, "--name", "Ouverture"])
        .output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let id = stdout.trim().rsplit(' ').next().unwrap().to_string();
    Command::cargo_bin("reflesh").unwrap()
        .args(["add-cue", r, "--instance", &id, "--name", "Bienvenue"])
        .assert().success();
    Command::cargo_bin("reflesh").unwrap()
        .args(["info", r])
        .assert().success()
        .stdout(predicate::str::contains("cues: 1"));
}

#[test]
fn add_asset_copies_the_file() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    let src = dir.path().join("clip.mp4");
    std::fs::write(&src, b"fake video").unwrap();
    Command::cargo_bin("reflesh").unwrap().args(["new", r, "--name", "Show"]).assert().success();
    Command::cargo_bin("reflesh").unwrap()
        .args(["add-asset", r, "--file", src.to_str().unwrap()])
        .assert().success();
    let assets = std::fs::read_dir(root.join("assets")).unwrap().count();
    assert_eq!(assets, 1);
}

#[test]
fn validate_fails_on_missing_asset() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    let src = dir.path().join("clip.mp4");
    std::fs::write(&src, b"x").unwrap();
    Command::cargo_bin("reflesh").unwrap().args(["new", r, "--name", "Show"]).assert().success();
    Command::cargo_bin("reflesh").unwrap()
        .args(["add-asset", r, "--file", src.to_str().unwrap()])
        .assert().success();
    std::fs::remove_file(root.join("assets").join(std::fs::read_dir(root.join("assets")).unwrap().next().unwrap().unwrap().file_name())).unwrap();
    Command::cargo_bin("reflesh").unwrap()
        .args(["validate", r])
        .assert()
        .failure()
        .stderr(predicate::str::contains("manquant"));
}
```

- [ ] **Step 2 : Vérifier l'échec**

Run: `cargo test -p reflesh-cli`
Expected: FAIL.

- [ ] **Step 3 : Implémenter**

`clap` derive :

```rust
#[derive(Parser)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    New { path: PathBuf, #[arg(long)] name: String },
    Info { path: PathBuf },
    Validate { path: PathBuf },
    AddAsset { path: PathBuf, #[arg(long)] file: PathBuf },
    AddInstance {
        path: PathBuf,
        #[arg(long)] name: String,
        #[arg(long, default_value = "segment")] kind: InstanceKindArg,
    },
    AddCue {
        path: PathBuf,
        #[arg(long)] instance: String,
        #[arg(long)] name: String,
    },
}
```

`InstanceKindArg` est un `ValueEnum` qui mappe vers `InstanceKind`.
`add-instance` imprime `instance <uuid>` sur stdout ; `add-cue` prend
`--instance <uuid>` et `--name` ; `add-asset` copie le fichier dans
`assets/<sha256>.<ext>` et enregistre `relative_path`, `sha256`, `bytes`.
`info` imprime les compteurs (`instances: N`, `cues: N`, `assets: N`).
`validate` affiche les `ValidationIssue` et les assets manquants (message
exact : `asset manquant: <chemin>`), puis renvoie `CliError::Validation(n)`.

`main.rs` :

```rust
use std::process::ExitCode;

fn main() -> ExitCode {
    match reflesh_cli::run(std::env::args_os()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
```

Dépendances : `clap`, `reflesh-core`, `reflesh-store`, `uuid`, `thiserror` ;
dev : `tempfile`, `assert_cmd`, `predicates`.

- [ ] **Step 4 : Vérifier**

Run: `cargo test -p reflesh-cli`
Expected: PASS.

- [ ] **Step 5 : Commit**

```bash
git add crates/reflesh-cli
git commit -m "feat(cli): create, inspect, validate and fill projects"
```

---

## Task 7 : Test de bout en bout « golden »

**Files:**
- Create: `crates/reflesh-store/tests/e2e_show.rs`

**Interfaces:**
- Consomme : `ProjectStore`, `Project`, `apply`, `Command`.

- [ ] **Step 1 : Test qui échoue**

```rust
use reflesh_core::model::{InstanceKind, Project};
use reflesh_core::show::{apply, Command, CueState, ShowState};
use reflesh_store::ProjectStore;
use tempfile::tempdir;

#[test]
fn full_show_survives_reopen_and_corruption() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let store = ProjectStore::create(&root, "Show").unwrap();
    let mut p = Project::new("Show");

    let opening = p.add_instance("Ouverture", InstanceKind::Opening);
    let talk = p.add_instance("Conférence", InstanceKind::Talk);
    let c1 = p.add_cue(opening, "Bienvenue").unwrap();
    let c2 = p.add_cue(talk, "Keynote").unwrap();
    let c3 = p.add_cue(talk, "Questions").unwrap();
    store.save(&mut p).unwrap();

    let (_store, mut p) = ProjectStore::open(&root).unwrap();
    let mut s = ShowState::default();
    apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
    apply(&mut p, &mut s, Command::Take(c1)).unwrap();
    apply(&mut p, &mut s, Command::Next).unwrap();
    assert_eq!(s.armed, Some(c2));
    assert_eq!(s.states.get(&c1), Some(&CueState::Played));

    apply(&mut p, &mut s, Command::Take(c2)).unwrap();
    apply(&mut p, &mut s, Command::Next).unwrap();
    assert_eq!(s.armed, Some(c3));

    std::fs::write(root.join("project.json"), b"corrompu").unwrap();
    let (_store, back) = ProjectStore::open(&root).unwrap();
    assert_eq!(back.instances.len(), 2);
}
```

- [ ] **Step 2 : Vérifier l'échec puis l'implémentation**

Run: `cargo test -p reflesh-store --test e2e_show`
Expected: FAIL tant que les tâches 1–6 ne sont pas faites ; PASS ensuite.

- [ ] **Step 3 : Commit**

```bash
git add crates/reflesh-store/tests/e2e_show.rs
git commit -m "test(store): end-to-end show with reopen and corruption recovery"
```

---

## Task 8 : Documentation et ADR

**Files:**
- Create: `README.md`
- Create: `CONTRIBUTING.md`
- Create: `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`
- Create: `docs/adr/0001-architecture.md`
- Create: `docs/adr/0002-license.md`
- Create: `docs/adr/0003-ui-and-video-engine.md`

**Interfaces:**
- Aucune. Documentation uniquement.

- [ ] **Step 1 : README**

Contenu minimal : ce qu'est ReFlesh, l'état (Phase 1), les commandes CLI,
comment lancer les tests, le lien vers le plan directeur.

- [ ] **Step 2 : ADR**

- 0001 : approche C, frontières des crates, règle de dépendance.
- 0002 : MIT OR Apache-2.0, dépendances autorisées (MIT, Apache, BSD, MPL,
  LGPL dynamique), interdiction de l'AGPL dans le cœur.
- 0003 : egui/eframe pour l'UI ; GStreamer pour la vidéo (à confirmer par
  spike en Phase 2) ; DeckCraft en sidecar d'abord.

- [ ] **Step 3 : Commit**

```bash
git add README.md CONTRIBUTING.md LICENSE-MIT LICENSE-APACHE NOTICE docs/adr
git commit -m "docs: readme, contributing and architecture decision records"
```

---

## Task 9 : Porte de phase

- [ ] **Step 1 : Format**

Run: `cargo fmt --all -- --check`
Expected: aucun diff.

- [ ] **Step 2 : Lints**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS, 0 warning.

- [ ] **Step 3 : Tests**

Run: `cargo test --workspace`
Expected: PASS.

- [ ] **Step 4 : Démonstration manuelle**

```bash
cargo run -p reflesh-cli -- new demo/Conf.reflesh --name "Conférence"
cargo run -p reflesh-cli -- add-instance demo/Conf.reflesh --name "Ouverture"
cargo run -p reflesh-cli -- info demo/Conf.reflesh
cargo run -p reflesh-cli -- validate demo/Conf.reflesh
```

Expected: le projet est créé, l'instance apparaît, la validation passe.

- [ ] **Step 5 : Commit et tag**

```bash
git add .
git commit -m "chore: phase 1 gate"
git tag v0.1.0-phase1
```

---

## Porte de sortie de la Phase 1

- [ ] Un projet se crée en CLI, se remplit, se valide et se rouvre.
- [ ] Une suppression d'asset est signalée par `validate`.
- [ ] Un cue verrouillé ne peut pas être pris.
- [ ] Un `project.json` corrompu est repris depuis un backup.
- [ ] Un projet copié dans un autre dossier fonctionne (chemins relatifs).
- [ ] `fmt`, `clippy -D warnings` et `test --workspace` sont verts.

Quand ces cases sont cochées, on passe à la **Phase 2** : fenêtre de sortie,
prévisu/programme, vidéo, images, PDF et pont DeckCraft.
