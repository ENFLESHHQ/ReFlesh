#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use reflesh_core::model::{Asset, AssetKind, InstanceKind, Project, ValidationIssue};
use reflesh_core::{AssetId, CueId, InstanceId, ModelError};
use reflesh_store::{ProjectStore, StoreError, hash_file};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(name = "reflesh", version, about = "Console de régie ReFlesh")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Crée un nouveau projet ReFlesh.
    New {
        path: PathBuf,
        #[arg(long)]
        name: String,
    },
    /// Affiche les compteurs du projet.
    Info { path: PathBuf },
    /// Vérifie le projet et signale les assets manquants.
    Validate { path: PathBuf },
    /// Copie un fichier dans le projet et l'enregistre comme asset.
    AddAsset {
        path: PathBuf,
        #[arg(long)]
        file: PathBuf,
    },
    /// Lie un asset existant à un cue.
    AttachAsset {
        path: PathBuf,
        #[arg(long)]
        cue: String,
        #[arg(long)]
        asset: String,
    },
    /// Ajoute une instance (un moment du déroulé).
    AddInstance {
        path: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "segment")]
        kind: InstanceKindArg,
    },
    /// Ajoute un cue dans une instance.
    AddCue {
        path: PathBuf,
        #[arg(long)]
        instance: String,
        #[arg(long)]
        name: String,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum InstanceKindArg {
    Opening,
    Segment,
    Contest,
    Talk,
    Break,
    Closing,
    Custom,
}

impl From<InstanceKindArg> for InstanceKind {
    fn from(value: InstanceKindArg) -> Self {
        match value {
            InstanceKindArg::Opening => Self::Opening,
            InstanceKindArg::Segment => Self::Segment,
            InstanceKindArg::Contest => Self::Contest,
            InstanceKindArg::Talk => Self::Talk,
            InstanceKindArg::Break => Self::Break,
            InstanceKindArg::Closing => Self::Closing,
            InstanceKindArg::Custom => Self::Custom,
        }
    }
}

#[derive(Debug, Error)]
pub enum CliError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("UUID invalide: {0}")]
    InvalidUuid(String),
    #[error("cue inconnu: {0}")]
    UnknownCue(String),
    #[error("asset inconnu: {0}")]
    UnknownAsset(String),
    #[error("validation échouée: {0} problème(s)")]
    Validation(usize),
}

pub fn run<I, T>(args: I) -> Result<(), CliError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = Cli::parse_from(args);
    match cli.command {
        Commands::New { path, name } => {
            ProjectStore::create(&path, &name)?;
            println!("projet créé: {}", path.display());
            Ok(())
        }
        Commands::Info { path } => {
            let (_store, project) = ProjectStore::open(&path)?;
            print_info(&project);
            Ok(())
        }
        Commands::Validate { path } => {
            let (store, project) = ProjectStore::open(&path)?;
            validate(&store, &project)
        }
        Commands::AddAsset { path, file } => add_asset(&path, &file),
        Commands::AttachAsset { path, cue, asset } => attach_asset(&path, &cue, &asset),
        Commands::AddInstance { path, name, kind } => add_instance(&path, &name, kind.into()),
        Commands::AddCue {
            path,
            instance,
            name,
        } => add_cue(&path, &instance, &name),
    }
}

fn print_info(project: &Project) {
    let cues: usize = project.instances.iter().map(|i| i.cues.len()).sum();
    println!("nom: {}", project.name);
    println!("instances: {}", project.instances.len());
    println!("cues: {cues}");
    println!("assets: {}", project.assets.len());
}

fn validate(store: &ProjectStore, project: &Project) -> Result<(), CliError> {
    let issues = project.validate();
    let missing = store.missing_assets(project);
    for issue in &issues {
        eprintln!("{}", format_issue(issue));
    }
    for asset_id in &missing {
        if let Some(asset) = project.assets.get(asset_id) {
            eprintln!("asset manquant: {}", asset.relative_path.display());
        }
    }
    let total = issues.len() + missing.len();
    if total > 0 {
        return Err(CliError::Validation(total));
    }
    println!("projet valide");
    Ok(())
}

fn add_asset(path: &Path, file: &Path) -> Result<(), CliError> {
    let (store, mut project) = ProjectStore::open(path)?;
    let sha256 = hash_file(file)?;
    let extension = file
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("bin");
    let relative_path = PathBuf::from(format!("assets/{sha256}.{extension}"));
    let destination = path.join(&relative_path);
    std::fs::copy(file, &destination)?;
    let bytes = std::fs::metadata(&destination)?.len();
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("asset")
        .to_string();
    let asset = Asset {
        id: AssetId::new(),
        name,
        kind: asset_kind(file),
        relative_path,
        sha256: Some(sha256),
        bytes: Some(bytes),
        added_at: Utc::now(),
    };
    let id = asset.id;
    project.add_asset(asset);
    store.save(&mut project)?;
    println!("asset {}", id.0);
    Ok(())
}

fn add_instance(path: &Path, name: &str, kind: InstanceKind) -> Result<(), CliError> {
    let (store, mut project) = ProjectStore::open(path)?;
    let id = project.add_instance(name, kind);
    store.save(&mut project)?;
    println!("instance {}", id.0);
    Ok(())
}

fn add_cue(path: &Path, instance: &str, name: &str) -> Result<(), CliError> {
    let (store, mut project) = ProjectStore::open(path)?;
    let instance_id = Uuid::parse_str(instance)
        .map(InstanceId)
        .map_err(|_| CliError::InvalidUuid(instance.to_string()))?;
    let cue = project.add_cue(instance_id, name)?;
    store.save(&mut project)?;
    println!("cue {}", cue.0);
    Ok(())
}

fn attach_asset(path: &Path, cue: &str, asset: &str) -> Result<(), CliError> {
    let (store, mut project) = ProjectStore::open(path)?;
    let cue_id = Uuid::parse_str(cue)
        .map(CueId)
        .map_err(|_| CliError::InvalidUuid(cue.to_string()))?;
    let asset_id = Uuid::parse_str(asset)
        .map(AssetId)
        .map_err(|_| CliError::InvalidUuid(asset.to_string()))?;
    if !project.assets.contains_key(&asset_id) {
        return Err(CliError::UnknownAsset(asset.to_string()));
    }
    let target = project
        .cue_mut(cue_id)
        .ok_or_else(|| CliError::UnknownCue(cue.to_string()))?;
    if !target.assets.contains(&asset_id) {
        target.assets.push(asset_id);
    }
    store.save(&mut project)?;
    println!("cue {} <- asset {}", cue_id.0, asset_id.0);
    Ok(())
}

fn asset_kind(path: &Path) -> AssetKind {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("mp4" | "mov" | "mkv" | "avi" | "webm") => AssetKind::Video,
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp") => AssetKind::Image,
        Some("pptx" | "ppt" | "ppsx" | "odp") => AssetKind::Presentation,
        Some("pdf") => AssetKind::Pdf,
        Some("mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a") => AssetKind::Audio,
        _ => AssetKind::Other,
    }
}

fn format_issue(issue: &ValidationIssue) -> String {
    match issue {
        ValidationIssue::UnknownAsset { cue, asset } => {
            format!("asset inconnu: cue {cue:?}, asset {asset:?}")
        }
        ValidationIssue::UnknownInstanceAsset { instance, asset } => {
            format!("asset d'instance inconnu: instance {instance:?}, asset {asset:?}")
        }
        ValidationIssue::DuplicateCue(cue) => format!("cue dupliqué: {cue:?}"),
        ValidationIssue::UnsafeAssetPath { asset, path } => {
            format!("chemin d'asset interdit: {asset:?} -> {}", path.display())
        }
    }
}
