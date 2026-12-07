use std::collections::BTreeMap;

use crate::error::ShowError;
use crate::ids::CueId;
use crate::model::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CueState {
    #[default]
    Upcoming,
    Armed,
    Live,
    Played,
}

#[derive(Debug, Clone, Default)]
pub struct ShowState {
    pub current: Option<CueId>,
    pub armed: Option<CueId>,
    pub black: bool,
    pub states: BTreeMap<CueId, CueState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Arm(CueId),
    Take(CueId),
    Lock(CueId),
    Unlock(CueId),
    Next,
    Back,
    Finish,
    Clear,
    Black(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowEvent {
    Armed(CueId),
    Taken(CueId),
    Finished(CueId),
    Locked(CueId),
    Unlocked(CueId),
    Cleared,
    BlackChanged(bool),
}

pub fn apply(
    project: &mut Project,
    state: &mut ShowState,
    command: Command,
) -> Result<Vec<ShowEvent>, ShowError> {
    match command {
        Command::Arm(id) => {
            project.cue(id).ok_or(ShowError::UnknownCue(id))?;
            arm(state, id);
            Ok(vec![ShowEvent::Armed(id)])
        }
        Command::Take(id) => {
            let cue = project.cue(id).ok_or(ShowError::UnknownCue(id))?;
            if cue.locked {
                return Err(ShowError::Locked(id));
            }
            if state.armed != Some(id) {
                return Err(ShowError::NotArmed(id));
            }
            if let Some(previous) = state.current.filter(|previous| *previous != id) {
                set_state(state, previous, CueState::Played);
            }
            set_state(state, id, CueState::Live);
            state.current = Some(id);
            state.armed = None;
            state.black = false;
            Ok(vec![ShowEvent::Taken(id)])
        }
        Command::Lock(id) => {
            let cue = project.cue_mut(id).ok_or(ShowError::UnknownCue(id))?;
            cue.locked = true;
            Ok(vec![ShowEvent::Locked(id)])
        }
        Command::Unlock(id) => {
            let cue = project.cue_mut(id).ok_or(ShowError::UnknownCue(id))?;
            cue.locked = false;
            Ok(vec![ShowEvent::Unlocked(id)])
        }
        Command::Next => {
            let order = project.ordered_cues();
            let mut events = Vec::new();
            let target = if let Some(current) = state.current {
                set_state(state, current, CueState::Played);
                state.current = None;
                events.push(ShowEvent::Finished(current));
                index_of(&order, current).map(|index| index + 1)
            } else {
                Some(0)
            };
            if let Some(target) = target.and_then(|index| order.get(index)).copied() {
                arm(state, target);
                events.push(ShowEvent::Armed(target));
            }
            Ok(events)
        }
        Command::Back => {
            let order = project.ordered_cues();
            let target = match state.current {
                Some(current) => index_of(&order, current).and_then(|index| index.checked_sub(1)),
                None => (!order.is_empty()).then_some(0),
            };
            if let Some(target) = target.and_then(|index| order.get(index)).copied() {
                arm(state, target);
                return Ok(vec![ShowEvent::Armed(target)]);
            }
            Ok(Vec::new())
        }
        Command::Finish => {
            if let Some(current) = state.current {
                set_state(state, current, CueState::Played);
                state.current = None;
                return Ok(vec![ShowEvent::Finished(current)]);
            }
            Ok(Vec::new())
        }
        Command::Clear => {
            if let Some(current) = state.current {
                set_state(state, current, CueState::Played);
                state.current = None;
            }
            state.black = true;
            Ok(vec![ShowEvent::Cleared])
        }
        Command::Black(black) => {
            state.black = black;
            Ok(vec![ShowEvent::BlackChanged(black)])
        }
    }
}

fn state_of(state: &ShowState, id: CueId) -> CueState {
    state.states.get(&id).copied().unwrap_or_default()
}

fn set_state(state: &mut ShowState, id: CueId, cue_state: CueState) {
    state.states.insert(id, cue_state);
}

fn arm(state: &mut ShowState, id: CueId) {
    let previous = state
        .armed
        .filter(|previous| *previous != id && state_of(state, *previous) == CueState::Armed);
    if let Some(previous) = previous {
        set_state(state, previous, CueState::Upcoming);
    }
    set_state(state, id, CueState::Armed);
    state.armed = Some(id);
}

fn index_of(order: &[CueId], id: CueId) -> Option<usize> {
    order.iter().position(|cue| *cue == id)
}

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
