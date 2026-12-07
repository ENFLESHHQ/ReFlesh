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
    pub(crate) current: Option<CueId>,
    pub(crate) armed: Option<CueId>,
    pub(crate) cursor: Option<CueId>,
    pub(crate) black: bool,
    pub(crate) states: BTreeMap<CueId, CueState>,
}

impl ShowState {
    pub fn current(&self) -> Option<CueId> {
        self.current
    }

    pub fn armed(&self) -> Option<CueId> {
        self.armed
    }

    pub fn is_black(&self) -> bool {
        self.black
    }

    pub fn state_of(&self, id: CueId) -> CueState {
        state_of(self, id)
    }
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
            if cue.is_locked() {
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
            state.cursor = Some(id);
            state.armed = None;
            state.black = false;
            Ok(vec![ShowEvent::Taken(id)])
        }
        Command::Lock(id) => {
            let cue = project.cue_mut(id).ok_or(ShowError::UnknownCue(id))?;
            cue.set_locked(true);
            Ok(vec![ShowEvent::Locked(id)])
        }
        Command::Unlock(id) => {
            let cue = project.cue_mut(id).ok_or(ShowError::UnknownCue(id))?;
            cue.set_locked(false);
            Ok(vec![ShowEvent::Unlocked(id)])
        }
        Command::Next => {
            let order = project.ordered_cues();
            let mut events = Vec::new();
            let anchor = state.current.or(state.armed).or(state.cursor);
            if let Some(current) = state.current {
                set_state(state, current, CueState::Played);
                state.cursor = Some(current);
                state.current = None;
                events.push(ShowEvent::Finished(current));
            }
            let target = match anchor {
                Some(id) => index_of(&order, id).and_then(|index| index.checked_add(1)),
                None => (!order.is_empty()).then_some(0),
            };
            if let Some(target) = target.and_then(|index| order.get(index)).copied() {
                arm(state, target);
                events.push(ShowEvent::Armed(target));
            }
            Ok(events)
        }
        Command::Back => {
            let order = project.ordered_cues();
            let anchor = state.current.or(state.armed).or(state.cursor);
            let target = match anchor {
                Some(id) => index_of(&order, id).and_then(|index| index.checked_sub(1)),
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
                state.cursor = Some(current);
                state.current = None;
                return Ok(vec![ShowEvent::Finished(current)]);
            }
            Ok(Vec::new())
        }
        Command::Clear => {
            if let Some(current) = state.current {
                set_state(state, current, CueState::Played);
                state.cursor = Some(current);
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
    if state.current == Some(id) {
        state.armed = Some(id);
        return;
    }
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
        p.cue_mut(c1).unwrap().set_locked(true);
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
        p.cue_mut(c1).unwrap().set_locked(true);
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

    #[test]
    fn finish_then_next_continues_after_the_finished_cue() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Finish).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, Some(c2));
        assert_eq!(s.states.get(&c1), Some(&CueState::Played));
    }

    #[test]
    fn clear_then_next_continues_after_the_cleared_cue() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Clear).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, Some(c2));
        assert!(s.black);
    }

    #[test]
    fn next_at_the_end_does_not_wrap() {
        let (mut p, _, _, c3) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c3)).unwrap();
        apply(&mut p, &mut s, Command::Take(c3)).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, None);
        assert_eq!(s.states.get(&c3), Some(&CueState::Played));
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, None);
    }

    #[test]
    fn arm_then_next_advances_from_the_armed_cue() {
        let (mut p, _, c2, c3) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c2)).unwrap();
        apply(&mut p, &mut s, Command::Next).unwrap();
        assert_eq!(s.armed, Some(c3));
    }

    #[test]
    fn arming_the_live_cue_keeps_it_live() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        assert_eq!(s.states.get(&c1), Some(&CueState::Live));
        assert_eq!(s.current, Some(c1));
        assert_eq!(s.armed, Some(c1));
    }

    #[test]
    fn arming_another_cue_keeps_the_live_cue_live() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Arm(c2)).unwrap();
        assert_eq!(s.states.get(&c1), Some(&CueState::Live));
        assert_eq!(s.states.get(&c2), Some(&CueState::Armed));
        assert_eq!(s.current, Some(c1));
    }

    #[test]
    fn lock_command_prevents_take_until_unlock() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Lock(c1)).unwrap();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        assert_eq!(
            apply(&mut p, &mut s, Command::Take(c1)),
            Err(ShowError::Locked(c1))
        );
        apply(&mut p, &mut s, Command::Unlock(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        assert_eq!(s.current, Some(c1));
    }

    #[test]
    fn black_command_toggles_blackout() {
        let (mut p, _, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Black(true)).unwrap();
        assert!(s.black);
        apply(&mut p, &mut s, Command::Black(false)).unwrap();
        assert!(!s.black);
    }

    #[test]
    fn finish_marks_current_played() {
        let (mut p, c1, _, _) = fixture();
        let mut s = ShowState::default();
        apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
        apply(&mut p, &mut s, Command::Take(c1)).unwrap();
        apply(&mut p, &mut s, Command::Finish).unwrap();
        assert_eq!(s.current, None);
        assert_eq!(s.states.get(&c1), Some(&CueState::Played));
    }

    fn assert_invariants(project: &Project, state: &ShowState) {
        let live = project
            .ordered_cues()
            .into_iter()
            .filter(|id| state.states.get(id) == Some(&CueState::Live))
            .count();
        assert!(live <= 1, "plus d'un cue Live: {live}");
        if let Some(current) = state.current {
            assert_eq!(state.states.get(&current), Some(&CueState::Live));
        }
        let armed = project
            .ordered_cues()
            .into_iter()
            .filter(|id| state.states.get(id) == Some(&CueState::Armed))
            .count();
        assert!(armed <= 1, "plus d'un cue Armed: {armed}");
    }

    #[test]
    fn command_sequences_keep_the_invariants() {
        let (mut p, c1, c2, _) = fixture();
        let mut s = ShowState::default();
        for command in [
            Command::Arm(c1),
            Command::Take(c1),
            Command::Arm(c2),
            Command::Take(c2),
            Command::Next,
            Command::Finish,
            Command::Next,
            Command::Back,
            Command::Clear,
            Command::Black(false),
        ] {
            apply(&mut p, &mut s, command).unwrap();
            assert_invariants(&p, &s);
        }
    }
}
