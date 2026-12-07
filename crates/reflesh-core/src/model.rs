use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ModelError;
use crate::ids::{AssetId, CueId, EventId, InstanceId};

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
    locked: bool,
}

impl Cue {
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub(crate) fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }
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
    UnknownAsset {
        cue: CueId,
        asset: AssetId,
    },
    UnknownInstanceAsset {
        instance: InstanceId,
        asset: AssetId,
    },
    DuplicateCue(CueId),
    UnsafeAssetPath {
        asset: AssetId,
        path: PathBuf,
    },
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            schema_version: SCHEMA_VERSION,
            id: EventId::new(),
            name: name.into(),
            created_at: now,
            updated_at: now,
            assets: BTreeMap::new(),
            instances: Vec::new(),
        }
    }

    pub fn add_instance(&mut self, name: impl Into<String>, kind: InstanceKind) -> InstanceId {
        let id = InstanceId::new();
        self.instances.push(Instance {
            id,
            name: name.into(),
            kind,
            assets: Vec::new(),
            cues: Vec::new(),
        });
        id
    }

    pub fn add_cue(
        &mut self,
        instance: InstanceId,
        name: impl Into<String>,
    ) -> Result<CueId, ModelError> {
        let target = self
            .instances
            .iter_mut()
            .find(|i| i.id == instance)
            .ok_or(ModelError::UnknownInstance(instance))?;
        let cue = Cue {
            id: CueId::new(),
            name: name.into(),
            assets: Vec::new(),
            notes: None,
            duration_ms: None,
            locked: false,
        };
        let id = cue.id;
        target.cues.push(cue);
        Ok(id)
    }

    pub fn add_asset(&mut self, asset: Asset) {
        self.assets.insert(asset.id, asset);
    }

    pub fn cue(&self, id: CueId) -> Option<&Cue> {
        self.instances
            .iter()
            .flat_map(|i| i.cues.iter())
            .find(|c| c.id == id)
    }

    pub fn cue_mut(&mut self, id: CueId) -> Option<&mut Cue> {
        self.instances
            .iter_mut()
            .flat_map(|i| i.cues.iter_mut())
            .find(|c| c.id == id)
    }

    pub fn instance_of(&self, cue: CueId) -> Option<&Instance> {
        self.instances
            .iter()
            .find(|i| i.cues.iter().any(|c| c.id == cue))
    }

    pub fn ordered_cues(&self) -> Vec<CueId> {
        self.instances
            .iter()
            .flat_map(|i| i.cues.iter().map(|c| c.id))
            .collect()
    }

    pub fn validate(&self) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        for asset in self.assets.values() {
            if !is_safe_relative(&asset.relative_path) {
                issues.push(ValidationIssue::UnsafeAssetPath {
                    asset: asset.id,
                    path: asset.relative_path.clone(),
                });
            }
        }

        for instance in &self.instances {
            for asset in &instance.assets {
                if !self.assets.contains_key(asset) {
                    issues.push(ValidationIssue::UnknownInstanceAsset {
                        instance: instance.id,
                        asset: *asset,
                    });
                }
            }
        }

        let mut seen = HashSet::new();
        for instance in &self.instances {
            for cue in &instance.cues {
                if !seen.insert(cue.id) {
                    issues.push(ValidationIssue::DuplicateCue(cue.id));
                }
                for asset in &cue.assets {
                    if !self.assets.contains_key(asset) {
                        issues.push(ValidationIssue::UnknownAsset {
                            cue: cue.id,
                            asset: *asset,
                        });
                    }
                }
            }
        }

        issues
    }
}

pub fn is_safe_relative(path: &Path) -> bool {
    if path.as_os_str().is_empty() || path.to_string_lossy().contains('\\') {
        return false;
    }
    path.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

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
        assert!(
            p.validate()
                .iter()
                .any(|i| matches!(i, ValidationIssue::UnknownAsset { .. }))
        );
    }

    #[test]
    fn validate_rejects_parent_and_absolute_paths() {
        let mut p = Project::new("X");
        p.add_asset(asset("../evade.mp4"));
        p.add_asset(asset("/abs.mp4"));
        let issues = p.validate();
        assert_eq!(
            issues
                .iter()
                .filter(|i| matches!(i, ValidationIssue::UnsafeAssetPath { .. }))
                .count(),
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

    #[test]
    fn relative_paths_use_forward_slashes() {
        let mut p = Project::new("X");
        p.add_asset(asset("assets/x.mp4"));
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("assets/x.mp4"));
        assert!(!json.contains("assets\\\\"));
    }

    #[test]
    fn backslash_paths_are_unsafe() {
        assert!(!is_safe_relative(Path::new("assets\\x.mp4")));
    }

    #[test]
    fn two_cues_can_share_one_asset() {
        let mut p = Project::new("X");
        let asset = asset("assets/x.mp4");
        let id = asset.id;
        p.add_asset(asset);
        let inst = p.add_instance("A", InstanceKind::Segment);
        let c1 = p.add_cue(inst, "C1").unwrap();
        let c2 = p.add_cue(inst, "C2").unwrap();
        p.cue_mut(c1).unwrap().assets.push(id);
        p.cue_mut(c2).unwrap().assets.push(id);
        assert_eq!(p.assets.len(), 1);
        assert_eq!(p.cue(c1).unwrap().assets, vec![id]);
        assert_eq!(p.cue(c2).unwrap().assets, vec![id]);
    }
}
