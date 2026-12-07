#![forbid(unsafe_code)]

mod assets;
mod atomic;
mod error;

pub use assets::hash_file;
pub use error::StoreError;

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use reflesh_core::model::{SCHEMA_VERSION, is_safe_relative};
use reflesh_core::{Asset, AssetId, Project};

pub const MANIFEST_FILE: &str = "project.json";
const BACKUP_KEEP: usize = 20;

#[derive(Debug, Clone)]
pub struct ProjectStore {
    root: PathBuf,
}

impl ProjectStore {
    pub fn create(root: &Path, name: &str) -> Result<Self, StoreError> {
        if root.join(MANIFEST_FILE).exists() {
            return Err(StoreError::AlreadyExists(root.to_path_buf()));
        }
        fs::create_dir_all(root)?;
        for dir in [
            "assets",
            "cache/thumbnails",
            "cache/decks",
            "backups",
            "logs",
        ] {
            fs::create_dir_all(root.join(dir))?;
        }
        let store = Self {
            root: root.to_path_buf(),
        };
        let mut project = Project::new(name);
        store.save(&mut project)?;
        Ok(store)
    }

    pub fn open(root: &Path) -> Result<(Self, Project), StoreError> {
        let store = Self {
            root: root.to_path_buf(),
        };
        let manifest = root.join(MANIFEST_FILE);
        let project = match fs::read(&manifest) {
            Ok(bytes) => match manifest_schema(&bytes) {
                Some(version) if version != SCHEMA_VERSION => {
                    return Err(StoreError::UnsupportedSchema(version));
                }
                Some(_) => match serde_json::from_slice::<Project>(&bytes) {
                    Ok(project) => project,
                    Err(_) => store.load_latest_backup()?,
                },
                None => store.load_latest_backup()?,
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match store.load_latest_backup() {
                    Ok(project) => project,
                    Err(StoreError::CorruptManifest(_)) => {
                        return Err(StoreError::NotAProject(root.to_path_buf()));
                    }
                    Err(other) => return Err(other),
                }
            }
            Err(error) => return Err(StoreError::Io(error)),
        };
        Ok((store, project))
    }

    pub fn save(&self, project: &mut Project) -> Result<(), StoreError> {
        project.updated_at = Utc::now();
        let manifest = self.root.join(MANIFEST_FILE);
        if manifest.is_file() && manifest_is_valid(&manifest) {
            self.backup_manifest(&manifest)?;
        }
        let bytes = serde_json::to_vec_pretty(project)?;
        atomic::atomic_write(&manifest, &bytes)?;
        self.write_latest(&bytes)?;
        self.prune_backups()?;
        Ok(())
    }

    fn write_latest(&self, bytes: &[u8]) -> Result<(), StoreError> {
        let dir = self.root.join("backups");
        fs::create_dir_all(&dir)?;
        atomic::atomic_write(&dir.join("latest.json"), bytes)?;
        Ok(())
    }

    pub fn resolve_asset(&self, asset: &Asset) -> Result<PathBuf, StoreError> {
        if !is_safe_relative(&asset.relative_path) {
            return Err(StoreError::UnsafeAssetPath(asset.relative_path.clone()));
        }
        Ok(self.root.join(&asset.relative_path))
    }

    pub fn missing_assets(&self, project: &Project) -> Vec<AssetId> {
        project
            .assets
            .values()
            .filter(|asset| self.resolve_asset(asset).is_ok_and(|path| !path.is_file()))
            .map(|asset| asset.id)
            .collect()
    }

    fn backup_manifest(&self, manifest: &Path) -> Result<(), StoreError> {
        let dir = self.root.join("backups");
        fs::create_dir_all(&dir)?;
        let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        let mut target = dir.join(format!("project-{stamp}.json"));
        let mut suffix = 0_u32;
        while target.exists() {
            suffix += 1;
            target = dir.join(format!("project-{stamp}-{suffix}.json"));
        }
        fs::copy(manifest, target)?;
        Ok(())
    }

    fn load_latest_backup(&self) -> Result<Project, StoreError> {
        let dir = self.root.join("backups");
        if let Some(project) = read_project(&dir.join("latest.json")) {
            return Ok(project);
        }
        let mut entries = rotated_entries(&dir)?;
        entries.sort();
        for entry in entries.iter().rev() {
            if let Some(project) = read_project(entry) {
                return Ok(project);
            }
        }
        Err(StoreError::CorruptManifest(self.root.join(MANIFEST_FILE)))
    }

    fn prune_backups(&self) -> Result<(), StoreError> {
        let dir = self.root.join("backups");
        let mut entries = rotated_entries(&dir)?;
        if entries.len() <= BACKUP_KEEP {
            return Ok(());
        }
        entries.sort();
        let remove_count = entries.len() - BACKUP_KEEP;
        for path in entries.into_iter().take(remove_count) {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

fn manifest_is_valid(path: &Path) -> bool {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Project>(&bytes).ok())
        .is_some()
}

fn manifest_schema(bytes: &[u8]) -> Option<u32> {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|value| value.get("schema_version")?.as_u64())
        .and_then(|version| u32::try_from(version).ok())
}

fn read_project(path: &Path) -> Option<Project> {
    let bytes = fs::read(path).ok()?;
    let project = serde_json::from_slice::<Project>(&bytes).ok()?;
    (project.schema_version == SCHEMA_VERSION).then_some(project)
}

fn rotated_entries(dir: &Path) -> Result<Vec<PathBuf>, StoreError> {
    Ok(fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("project-") && name.ends_with(".json"))
        })
        .collect())
}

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
        for d in [
            "assets",
            "cache/thumbnails",
            "cache/decks",
            "backups",
            "logs",
        ] {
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
        let result = store.resolve_asset(p.assets.values().next().unwrap());
        assert!(matches!(result, Err(StoreError::UnsafeAssetPath(rejected)) if rejected == path));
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

    #[test]
    fn missing_asset_referenced_by_a_cue_is_reported() {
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
        let inst = p.add_instance("A", InstanceKind::Segment);
        let cue = p.add_cue(inst, "C").unwrap();
        p.cue_mut(cue).unwrap().assets.push(id);
        assert_eq!(store.missing_assets(&p), vec![id]);
        assert!(p.validate().is_empty());
    }

    #[test]
    fn missing_manifest_recovers_from_latest_backup() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        p.add_instance("A", InstanceKind::Segment);
        store.save(&mut p).unwrap();
        store.save(&mut p).unwrap();
        std::fs::remove_file(root.join("project.json")).unwrap();
        let (_store, back) = ProjectStore::open(&root).unwrap();
        assert_eq!(back.instances.len(), 1);
    }

    #[test]
    fn latest_save_is_recovered() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        p.add_instance("A", InstanceKind::Segment);
        store.save(&mut p).unwrap();
        std::fs::write(root.join("project.json"), b"corrompu").unwrap();
        let (_store, back) = ProjectStore::open(&root).unwrap();
        assert_eq!(back.instances.len(), 1);
    }

    #[test]
    fn unsupported_schema_is_rejected_without_falling_back() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        ProjectStore::create(&root, "Show").unwrap();
        std::fs::write(root.join("project.json"), br#"{"schema_version":2}"#).unwrap();
        assert!(matches!(
            ProjectStore::open(&root),
            Err(StoreError::UnsupportedSchema(2))
        ));
    }

    #[test]
    fn already_existing_project_is_rejected() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        ProjectStore::create(&root, "Show").unwrap();
        assert!(matches!(
            ProjectStore::create(&root, "Show"),
            Err(StoreError::AlreadyExists(_))
        ));
    }

    #[test]
    fn backup_rotation_keeps_twenty() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut p = Project::new("Show");
        for _ in 0..25 {
            store.save(&mut p).unwrap();
        }
        let rotated = std::fs::read_dir(root.join("backups"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("project-"))
            .count();
        assert_eq!(rotated, 20);
    }

    fn copy_dir(source: &std::path::Path, target: &std::path::Path) {
        std::fs::create_dir_all(target).unwrap();
        for entry in std::fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let destination = target.join(entry.file_name());
            if path.is_dir() {
                copy_dir(&path, &destination);
            } else {
                std::fs::copy(&path, &destination).unwrap();
            }
        }
    }

    #[test]
    fn project_is_portable_to_another_directory() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let source = dir.path().join("clip.mp4");
        std::fs::write(&source, b"video").unwrap();
        let sha = hash_file(&source).unwrap();
        let relative = format!("assets/{sha}.mp4");
        std::fs::copy(&source, root.join(&relative)).unwrap();
        let mut p = Project::new("Show");
        let asset = reflesh_core::Asset {
            id: reflesh_core::AssetId::new(),
            name: "clip.mp4".into(),
            kind: reflesh_core::AssetKind::Video,
            relative_path: std::path::PathBuf::from(&relative),
            sha256: Some(sha),
            bytes: Some(5),
            added_at: chrono::Utc::now(),
        };
        let id = asset.id;
        p.add_asset(asset);
        let inst = p.add_instance("A", InstanceKind::Segment);
        let cue = p.add_cue(inst, "C").unwrap();
        p.cue_mut(cue).unwrap().assets.push(id);
        store.save(&mut p).unwrap();

        let copy = dir.path().join("Copie.reflesh");
        copy_dir(&root, &copy);
        let (copied_store, copied) = ProjectStore::open(&copy).unwrap();
        assert_eq!(copied.assets.len(), 1);
        assert!(copied_store.missing_assets(&copied).is_empty());
    }
}
