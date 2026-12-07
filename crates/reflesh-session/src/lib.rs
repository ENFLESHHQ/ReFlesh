#![forbid(unsafe_code)]

mod content;
mod error;

pub use content::DisplayContent;
pub use error::SessionError;

use std::path::{Path, PathBuf};

use reflesh_core::model::{Asset, AssetKind, Project};
use reflesh_core::show::{Command, ShowEvent, ShowState, apply};
use reflesh_core::CueId;
use reflesh_store::ProjectStore;

pub struct Session {
    store: ProjectStore,
    project: Project,
    state: ShowState,
}

impl Session {
    pub fn open(root: &Path) -> Result<Self, SessionError> {
        let (store, project) = ProjectStore::open(root)?;
        Ok(Self {
            store,
            project,
            state: ShowState::default(),
        })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn state(&self) -> &ShowState {
        &self.state
    }

    pub fn apply(&mut self, command: Command) -> Result<Vec<ShowEvent>, SessionError> {
        Ok(apply(&mut self.project, &mut self.state, command)?)
    }

    pub fn save(&mut self) -> Result<(), SessionError> {
        self.store.save(&mut self.project)?;
        Ok(())
    }

    pub fn asset_path(&self, asset: &Asset) -> Result<PathBuf, SessionError> {
        Ok(self.store.resolve_asset(asset)?)
    }

    pub fn program(&self) -> DisplayContent {
        if self.state.is_black() {
            return DisplayContent::Black;
        }
        self.content_for(self.state.current())
    }

    pub fn preview(&self) -> DisplayContent {
        self.content_for(self.state.armed())
    }

    fn content_for(&self, cue_id: Option<CueId>) -> DisplayContent {
        let Some(cue_id) = cue_id else {
            return DisplayContent::Black;
        };
        let Some(cue) = self.project.cue(cue_id) else {
            return DisplayContent::Black;
        };
        let Some(asset_id) = cue.assets.first().copied() else {
            let subtitle = self
                .project
                .instance_of(cue_id)
                .map(|instance| instance.name.clone());
            return DisplayContent::CueCard {
                cue: cue_id,
                title: cue.name.clone(),
                subtitle,
            };
        };
        let Some(asset) = self.project.assets.get(&asset_id) else {
            return DisplayContent::MissingAsset {
                cue: cue_id,
                asset: asset_id,
                path: PathBuf::new(),
            };
        };
        match asset.kind {
            AssetKind::Image => {
                let path = self
                    .asset_path(asset)
                    .unwrap_or_else(|_| asset.relative_path.clone());
                if path.is_file() {
                    DisplayContent::Image {
                        cue: cue_id,
                        asset: asset_id,
                        path,
                    }
                } else {
                    DisplayContent::MissingAsset {
                        cue: cue_id,
                        asset: asset_id,
                        path,
                    }
                }
            }
            kind => DisplayContent::Unsupported {
                cue: cue_id,
                asset: asset_id,
                kind,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reflesh_core::model::{Asset, AssetKind, InstanceKind, Project};
    use reflesh_core::show::Command;
    use reflesh_core::{AssetId, CueId};
    use reflesh_store::ProjectStore;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, CueId) {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut project = Project::new("Show");
        let instance = project.add_instance("Ouverture", InstanceKind::Opening);
        let cue = project.add_cue(instance, "Bienvenue").unwrap();
        std::fs::write(root.join("assets/picture.png"), b"png").unwrap();
        project.add_asset(Asset {
            id: AssetId::new(),
            name: "picture.png".into(),
            kind: AssetKind::Image,
            relative_path: std::path::PathBuf::from("assets/picture.png"),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        });
        store.save(&mut project).unwrap();
        (dir, root, cue)
    }

    #[test]
    fn open_exposes_the_project() {
        let (_dir, root, cue) = setup();
        let session = Session::open(&root).unwrap();
        assert_eq!(session.project().name, "Show");
        assert!(session.project().cue(cue).is_some());
        assert_eq!(session.state().current(), None);
    }

    #[test]
    fn arm_then_take_updates_the_state() {
        let (_dir, root, cue) = setup();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        assert_eq!(session.state().armed(), Some(cue));
        session.apply(Command::Take(cue)).unwrap();
        assert_eq!(session.state().current(), Some(cue));
    }

    #[test]
    fn lock_is_persisted_across_reopen() {
        let (_dir, root, cue) = setup();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Lock(cue)).unwrap();
        session.save().unwrap();
        let reopened = Session::open(&root).unwrap();
        assert!(reopened.project().cue(cue).unwrap().is_locked());
    }

    fn setup_image() -> (tempfile::TempDir, std::path::PathBuf, CueId, AssetId) {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut project = Project::new("Show");
        let instance = project.add_instance("Ouverture", InstanceKind::Opening);
        let cue = project.add_cue(instance, "Bienvenue").unwrap();
        std::fs::write(root.join("assets/picture.png"), b"png").unwrap();
        let asset = Asset {
            id: AssetId::new(),
            name: "picture.png".into(),
            kind: AssetKind::Image,
            relative_path: std::path::PathBuf::from("assets/picture.png"),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        };
        let asset_id = asset.id;
        project.add_asset(asset);
        project.cue_mut(cue).unwrap().assets.push(asset_id);
        store.save(&mut project).unwrap();
        (dir, root, cue, asset_id)
    }

    #[test]
    fn program_is_the_image_after_take() {
        let (_dir, root, cue, asset) = setup_image();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        assert_eq!(
            session.program(),
            DisplayContent::Image {
                cue,
                asset,
                path: root.join("assets/picture.png"),
            }
        );
    }

    #[test]
    fn preview_is_the_image_after_arm() {
        let (_dir, root, cue, asset) = setup_image();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        assert_eq!(
            session.preview(),
            DisplayContent::Image {
                cue,
                asset,
                path: root.join("assets/picture.png"),
            }
        );
    }

    #[test]
    fn black_hides_the_program_but_not_the_preview() {
        let (_dir, root, cue, _asset) = setup_image();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Black(true)).unwrap();
        assert_eq!(session.program(), DisplayContent::Black);
        assert!(matches!(
            session.preview(),
            DisplayContent::Image { .. }
        ));
    }

    #[test]
    fn cue_without_asset_is_a_card() {
        let (_dir, root, cue) = setup();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        assert_eq!(
            session.program(),
            DisplayContent::CueCard {
                cue,
                title: "Bienvenue".into(),
                subtitle: Some("Ouverture".into()),
            }
        );
    }

    #[test]
    fn missing_image_file_is_reported() {
        let (_dir, root, cue, asset) = setup_image();
        std::fs::remove_file(root.join("assets/picture.png")).unwrap();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        assert!(matches!(
            session.program(),
            DisplayContent::MissingAsset { cue: c, asset: a, .. } if c == cue && a == asset
        ));
    }

    #[test]
    fn video_asset_is_unsupported_in_phase_2a() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut project = Project::new("Show");
        let instance = project.add_instance("Ouverture", InstanceKind::Opening);
        let cue = project.add_cue(instance, "Clip").unwrap();
        let asset = Asset {
            id: AssetId::new(),
            name: "clip.mp4".into(),
            kind: AssetKind::Video,
            relative_path: std::path::PathBuf::from("assets/clip.mp4"),
            sha256: None,
            bytes: None,
            added_at: chrono::Utc::now(),
        };
        let asset_id = asset.id;
        project.add_asset(asset);
        project.cue_mut(cue).unwrap().assets.push(asset_id);
        store.save(&mut project).unwrap();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        assert_eq!(
            session.program(),
            DisplayContent::Unsupported {
                cue,
                asset: asset_id,
                kind: AssetKind::Video,
            }
        );
    }

    #[test]
    fn unknown_asset_reference_is_reported() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("Show.reflesh");
        let store = ProjectStore::create(&root, "Show").unwrap();
        let mut project = Project::new("Show");
        let instance = project.add_instance("Ouverture", InstanceKind::Opening);
        let cue = project.add_cue(instance, "Bienvenue").unwrap();
        let ghost = AssetId::new();
        project.cue_mut(cue).unwrap().assets.push(ghost);
        store.save(&mut project).unwrap();
        let mut session = Session::open(&root).unwrap();
        session.apply(Command::Arm(cue)).unwrap();
        session.apply(Command::Take(cue)).unwrap();
        assert!(matches!(
            session.program(),
            DisplayContent::MissingAsset { asset, .. } if asset == ghost
        ));
    }
}
