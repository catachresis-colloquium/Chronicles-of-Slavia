// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The event log: the ordered record of everything a [`World`] has been asked
//! to do and how it answered.
//!
//! Every mutator on `World` appends exactly one [`Event`], refused actions
//! included, so the log is a complete account and nothing is skipped
//! silently. The log is the foundation for the journal (what a character
//! knows, in order), for replay-by-input checkpoints (the only kind ADR-0005
//! allows), and for the proof surface: a `World` is a left fold of
//! [`Input`]s over a [`Spec`], and [`World::replay`] is that fold.
//!
//! There is no randomness in the core. The "seed" of a run is its spec; the
//! same spec and the same inputs give the same log and the same state, and
//! `tests/determinism.rs` holds that to account.
//!
//! [`World`]: crate::world::World
//! [`World::replay`]: crate::world::World::replay
//! [`Spec`]: crate::spec::Spec

use crate::animal::Response;
use crate::error::CrossError;
use serde::{Deserialize, Serialize};

/// Something the player asks the world to do. Inputs are data, so a run can
/// be recorded, stored and replayed without the renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "input")]
pub enum Input {
    SwitchTo { id: String },
    Approach { animal: String },
    StabilizeBridge,
    Cross,
    AwakenRift,
}

/// What the world did in answer to an [`Input`]. Each carries enough to be
/// read back as a journal line without the world it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "event")]
pub enum Event {
    /// Control passed from one character to another.
    Switched { from: String, to: String },
    /// A switch to an unknown character was refused; nothing changed.
    SwitchRefused { id: String },
    /// A character reached out to an animal and it answered.
    Approached {
        character: String,
        animal: String,
        response: Response,
    },
    /// A character reached out to an animal that is not in this spec.
    ApproachRefused { character: String, animal: String },
    /// A character settled the crossing.
    BridgeStabilized { by: String },
    /// A character tried to settle the crossing and could not.
    StabilizeRefused { by: String },
    /// A character crossed.
    Crossed { by: String },
    /// A character tried to cross and was refused.
    CrossRefused { by: String, error: CrossError },
    /// The Fracture.
    RiftAwakened,
}

impl Event {
    /// The input that produced this event. Every event has one, so a log can
    /// be turned back into the inputs that made it and replayed.
    pub fn input(&self) -> Input {
        match self {
            Event::Switched { to, .. } => Input::SwitchTo { id: to.clone() },
            Event::SwitchRefused { id } => Input::SwitchTo { id: id.clone() },
            Event::Approached { animal, .. } | Event::ApproachRefused { animal, .. } => {
                Input::Approach {
                    animal: animal.clone(),
                }
            }
            Event::BridgeStabilized { .. } | Event::StabilizeRefused { .. } => {
                Input::StabilizeBridge
            }
            Event::Crossed { .. } | Event::CrossRefused { .. } => Input::Cross,
            Event::RiftAwakened => Input::AwakenRift,
        }
    }

    /// Whether the world changed because of this event. A refusal is still
    /// recorded, but it is not a change.
    pub fn changed_world(&self) -> bool {
        !matches!(
            self,
            Event::SwitchRefused { .. }
                | Event::ApproachRefused { .. }
                | Event::StabilizeRefused { .. }
                | Event::CrossRefused { .. }
        )
    }
}
