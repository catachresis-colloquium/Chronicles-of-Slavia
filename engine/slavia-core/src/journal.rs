// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The journal: what each character *knows*, folded from the event log.
//!
//! The log (`event`) is the world's own account: what happened, in order.
//! Knowledge is a different thing. Each girl has her own partial record, and
//! it is partial in a specific way the web sketch worked out first: an act is
//! known in full by the one who did it; by someone who *saw* it; or by someone
//! who was *told*. Someone who only *heard* it has an entry, but not
//! knowledge: she can ask about it, and asking again yields memory rather
//! than repetition.
//!
//! Who saw or heard what is not the core's to decide: the core has no notion
//! of distance. The layer that places the girls (zone-a's `Session`) supplies
//! an [`Observation`] per witness per event, and [`Journal::fold`] does the
//! rest. The actor of an event always knows it as her own, observation or not.
//!
//! This is the same shape as the ESM's "local, imperfect, persistent belief"
//! (`esm`), kept deliberately smaller: a journal records; it does not reason.

use crate::animal::Response;
use crate::event::Event;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How a character came to hold an entry. Only [`How::Heard`] is incomplete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    /// She did it herself.
    Own,
    /// She watched it happen.
    Saw,
    /// She heard it from a distance: an entry, not knowledge.
    Heard,
    /// Someone who knew told her.
    Told,
}

impl How {
    /// Whether this is enough to *know* the fact.
    pub fn complete(self) -> bool {
        !matches!(self, How::Heard)
    }

    /// How close a relation is to the act itself. A later, closer report
    /// upgrades an earlier one (being told resolves what was only heard);
    /// nothing ever downgrades.
    fn rank(self) -> u8 {
        match self {
            How::Heard => 0,
            How::Told => 1,
            How::Saw => 2,
            How::Own => 3,
        }
    }
}

/// One witness's relation to one event, by the event's index in the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub event: usize,
    pub who: String,
    pub how: How,
}

/// A thing that can be known. Facts are drawn from events that mean
/// something to a person; a refusal is logged but is not a fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "fact")]
pub enum Fact {
    /// An animal answered someone.
    AnimalAnswered { animal: String, response: Response },
    /// The crossing was settled.
    CrossingSettled,
    /// Someone crossed.
    Crossed,
    /// The Rift awoke.
    RiftAwake,
}

impl Fact {
    /// The fact an event establishes, if any, and who did it.
    pub fn from_event(event: &Event) -> Option<(Fact, Option<String>)> {
        match event {
            Event::Approached {
                character,
                animal,
                response,
            } => Some((
                Fact::AnimalAnswered {
                    animal: animal.clone(),
                    response: response.clone(),
                },
                Some(character.clone()),
            )),
            Event::BridgeStabilized { by } => Some((Fact::CrossingSettled, Some(by.clone()))),
            Event::Crossed { by } => Some((Fact::Crossed, Some(by.clone()))),
            Event::RiftAwakened => Some((Fact::RiftAwake, None)),
            Event::Switched { .. }
            | Event::SwitchRefused { .. }
            | Event::ApproachRefused { .. }
            | Event::StabilizeRefused { .. }
            | Event::CrossRefused { .. } => None,
        }
    }
}

/// One journal line: a fact, who established it, and each witness's relation
/// to it. `count` is how many times this same fact has been established, so a
/// repeat reads as memory ("again") rather than news.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub event: usize,
    pub fact: Fact,
    pub by: Option<String>,
    pub view: BTreeMap<String, How>,
    pub count: u32,
}

/// Every character's partial record, in event order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub entries: Vec<Entry>,
}

impl Journal {
    /// Fold the log and the witnesses into a journal. Deterministic: the same
    /// events and observations give the same journal.
    pub fn fold(events: &[Event], observations: &[Observation]) -> Journal {
        let mut entries: Vec<Entry> = Vec::new();
        for (index, event) in events.iter().enumerate() {
            let Some((fact, by)) = Fact::from_event(event) else {
                continue;
            };
            let mut view = BTreeMap::new();
            if let Some(actor) = &by {
                view.insert(actor.clone(), How::Own);
            }
            for o in observations.iter().filter(|o| o.event == index) {
                let slot = view.entry(o.who.clone()).or_insert(o.how);
                if o.how.rank() > slot.rank() {
                    *slot = o.how;
                }
            }
            let count = entries.iter().filter(|e| e.fact == fact).count() as u32 + 1;
            entries.push(Entry {
                event: index,
                fact,
                by,
                view,
                count,
            });
        }
        Journal { entries }
    }

    /// Whether `who` knows `fact`: holds a complete entry for it.
    pub fn knows(&self, who: &str, fact: &Fact) -> bool {
        self.entries
            .iter()
            .any(|e| &e.fact == fact && e.view.get(who).is_some_and(|h| h.complete()))
    }

    /// The entries `who` has any relation to, in order, complete or not.
    pub fn entries_for<'a>(&'a self, who: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries
            .iter()
            .filter(move |e| e.view.contains_key(who))
    }

    /// Entries `who` holds but does not know: what she could ask about.
    pub fn open_questions<'a>(&'a self, who: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries
            .iter()
            .filter(move |e| e.view.get(who).is_some_and(|h| !h.complete()))
    }
}
