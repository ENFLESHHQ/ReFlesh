use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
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
