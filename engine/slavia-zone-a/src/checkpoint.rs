// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Developer checkpoints (ADR-0005: replay from inputs, never a player
//! affordance; ADR-0012: how reviewer mode is gated).
//!
//! Two sources, one shape:
//!
//! * **Derived**: for every beat, the shortest sequence of core inputs that
//!   lets a girl stand there, found by breadth-first search over the
//!   session. This is the reachability proof: every beat the SGS names can
//!   be reached by play, or the test says which cannot.
//! * **Authored**: the SGS's `[[checkpoints]]`, for the spots a reviewer
//!   wants that a shortest path does not describe (the magpie met, the
//!   Rift awake). Each is replayed by the test and must arrive.
//!
//! The Review panel and `--checkpoint` list the authored set, and fall back
//! to the derived set for a spec that authors none.

use crate::session::{Refused, Session};
use slavia_core::{Checkpoint, Input, Spec};
use std::collections::{BTreeSet, VecDeque};

/// Reviewer mode is compiled in only with the `dev` feature and switched on
/// per launch by `SLAVIA_REVIEW` in the environment. Both, so a release
/// binary cannot contain it and a dev binary does not show it by accident.
pub fn review_enabled() -> bool {
    cfg!(feature = "dev") && std::env::var_os("SLAVIA_REVIEW").is_some()
}

/// Every input a search may try on this spec.
fn alphabet(spec: &Spec) -> Vec<Input> {
    let mut out = Vec::new();
    for c in &spec.characters {
        out.push(Input::SwitchTo { id: c.id.clone() });
    }
    for a in &spec.animals {
        out.push(Input::Approach {
            animal: a.id.clone(),
        });
    }
    out.extend([Input::StabilizeBridge, Input::Cross, Input::AwakenRift]);
    out
}

/// The shortest accepted input sequence after which the active girl can
/// stand at `beat`, or `None` if no sequence over the alphabet reaches it.
/// Breadth-first over session signatures; the world has a handful of flags,
/// so this is small, and it is deterministic because the alphabet is.
pub fn shortest_path_to(spec: &Spec, beat: &str) -> Option<Vec<Input>> {
    let alphabet = alphabet(spec);
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<Vec<Input>> = VecDeque::from([Vec::new()]);
    while let Some(path) = queue.pop_front() {
        let mut s = Session::new();
        if path.iter().any(|i| s.drive(i).is_err()) {
            continue;
        }
        if !seen.insert(s.signature()) {
            continue;
        }
        if let Some(index) = s.beat_index(beat) {
            if s.can_stand_at(index) {
                return Some(path);
            }
        }
        for input in &alphabet {
            let mut next = path.clone();
            next.push(input.clone());
            queue.push_back(next);
        }
    }
    None
}

/// One derived checkpoint per beat of the spec, in beat order; a beat no
/// sequence reaches has no entry.
pub fn derived(spec: &Spec) -> Vec<Checkpoint> {
    spec.beats
        .iter()
        .filter_map(|b| {
            shortest_path_to(spec, &b.id).map(|inputs| Checkpoint {
                id: format!("beat:{}", b.id),
                beat: b.id.clone(),
                inputs,
            })
        })
        .collect()
}

/// What the Review panel offers: the SGS's own checkpoints, else the
/// derived set.
pub fn available(spec: &Spec) -> Vec<Checkpoint> {
    if spec.checkpoints.is_empty() {
        derived(spec)
    } else {
        spec.checkpoints.clone()
    }
}

/// Find a checkpoint by id among what is available.
pub fn find(spec: &Spec, id: &str) -> Option<Checkpoint> {
    available(spec).into_iter().find(|c| c.id == id)
}

/// Replay an authored checkpoint and say whether it arrives.
pub fn check(checkpoint: &Checkpoint) -> Result<(), Refused> {
    Session::at_checkpoint(checkpoint).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Mood;
    use slavia_core::zone_a;

    /// The experiment behind the design (scaffold step 6): what does a
    /// search over the core alone know about each beat? Printed so the
    /// answer is read, not assumed.
    #[test]
    fn derived_paths_reach_every_beat_and_are_minimal() {
        let spec = zone_a();
        let d = derived(&spec);
        for c in &d {
            println!("{:<18} {:?}", c.beat, c.inputs);
        }
        assert_eq!(d.len(), spec.beats.len(), "a beat is unreachable");
        for c in &d {
            check(c).unwrap_or_else(|e| panic!("{}: {e:?}", c.id));
        }
        // The near bank needs nothing; the far bank needs Donna's gift.
        let near: Vec<_> = d.iter().take(4).map(|c| c.inputs.len()).collect();
        assert_eq!(near, [0, 0, 0, 0]);
        for c in d.iter().skip(4) {
            assert_eq!(
                c.inputs,
                [
                    Input::SwitchTo { id: "donna".into() },
                    Input::StabilizeBridge
                ],
                "{}",
                c.beat
            );
        }
    }

    #[test]
    fn derivation_is_deterministic() {
        let spec = zone_a();
        assert_eq!(derived(&spec), derived(&spec));
    }

    #[test]
    fn a_girl_cannot_stand_past_the_gorge_until_it_is_steadied() {
        let mut s = Session::new();
        let overlook = s.beat_index("overlook").unwrap();
        assert!(!s.can_stand_at(overlook));
        s.set_active_pos(overlook as f32);
        assert_eq!(s.current_beat().id, "stream-bridge");
        s.drive(&Input::SwitchTo { id: "donna".into() }).unwrap();
        s.drive(&Input::StabilizeBridge).unwrap();
        assert!(s.can_stand_at(overlook));
        s.set_active_pos(overlook as f32);
        assert_eq!(s.current_beat().id, "overlook");
    }

    #[test]
    fn driving_refuses_what_play_refuses() {
        let mut s = Session::new();
        // Anya has the wrong gift for the bridge.
        assert_eq!(
            s.drive(&Input::StabilizeBridge),
            Err(Refused::ByWorld(Input::StabilizeBridge))
        );
        // The magpie is across the gorge.
        assert_eq!(
            s.drive(&Input::Approach {
                animal: "magpie".into()
            }),
            Err(Refused::OutOfReach {
                beat: "overlook".into()
            })
        );
        assert_eq!(
            s.drive(&Input::SwitchTo {
                id: "nobody".into()
            }),
            Err(Refused::ByWorld(Input::SwitchTo {
                id: "nobody".into()
            }))
        );
    }

    #[test]
    fn every_authored_checkpoint_arrives_and_leaves_the_world_as_it_says() {
        let spec = zone_a();
        assert!(
            !spec.checkpoints.is_empty(),
            "Zone A authors its checkpoints"
        );
        for c in &spec.checkpoints {
            let s = Session::at_checkpoint(c).unwrap_or_else(|e| panic!("{}: {e:?}", c.id));
            assert_eq!(s.current_beat().id, c.beat, "{}", c.id);
        }
        let s = Session::at_checkpoint(&find(&spec, "fracture").unwrap()).unwrap();
        assert!(s.rift_active());
        assert_eq!(s.mood_of("magpie"), Mood::Disrupted);
        let s = Session::at_checkpoint(&find(&spec, "overlook-magpie").unwrap()).unwrap();
        assert_eq!(s.mood_of("magpie"), Mood::Unanswering);
        assert!(s.beats.crossed);
    }

    #[test]
    fn review_is_off_without_the_variable() {
        // The test binary is built with or without `dev`; either way an
        // unset variable means off.
        std::env::remove_var("SLAVIA_REVIEW");
        assert!(!review_enabled());
    }
}
