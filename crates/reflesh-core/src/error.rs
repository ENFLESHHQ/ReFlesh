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
