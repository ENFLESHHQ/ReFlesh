use std::path::PathBuf;

use reflesh_core::model::AssetKind;
use reflesh_core::{AssetId, CueId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayContent {
    Black,
    CueCard {
        cue: CueId,
        title: String,
        subtitle: Option<String>,
    },
    Image {
        cue: CueId,
        asset: AssetId,
        path: PathBuf,
    },
    MissingAsset {
        cue: CueId,
        asset: AssetId,
        path: PathBuf,
    },
    Unsupported {
        cue: CueId,
        asset: AssetId,
        kind: AssetKind,
    },
}
