// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The live world: which girl is active, what the Rift has done, and the
//! handful of state transitions that make up Zone A.

use crate::animal::Response;
use crate::character::{Character, Taxis};
use crate::error::CrossError;
use crate::event::{Event, Input};
use crate::spec::Spec;

/// The mutable state of a play session over a [`Spec`].
///
/// The core exposes only the transitions Zone A needs. Everything the renderer
/// wants to *show* it reads back off these fields; everything it wants to *do*
/// goes through these methods, so the rules can never be bypassed. Every
/// method that can change the world appends one [`Event`] to the log, refused
/// or not, so [`World::events`] is a complete ordered account and
/// [`World::replay`] rebuilds the same world from the same inputs.
#[derive(Debug, Clone)]
pub struct World {
    spec: Spec,
    active_id: String,
    events: Vec<Event>,
    /// Whether the Rift has awakened (the Fracture beat).
    pub rift_active: bool,
    /// Whether the stream crossing has been made passable.
    pub bridge_stable: bool,
    /// Whether anyone has crossed the passable crossing.
    pub crossed: bool,
}

impl World {
    /// Begin a session. The first character in the spec starts active.
    pub fn new(spec: Spec) -> Self {
        let active_id = spec
            .characters
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        World {
            spec,
            active_id,
            events: Vec::new(),
            rift_active: false,
            bridge_stable: false,
            crossed: false,
        }
    }

    /// The spec this world is playing.
    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    /// Everything that has been asked of this world, in order, with its answer.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Ask the world to do one thing and get the event it recorded. The
    /// named methods below are the same transitions with typed answers;
    /// this is the one door a recorded or replayed run goes through.
    pub fn apply(&mut self, input: &Input) -> &Event {
        match input {
            Input::SwitchTo { id } => {
                self.switch_to(id);
            }
            Input::Approach { animal } => {
                self.approach(animal);
            }
            Input::StabilizeBridge => {
                self.stabilize_bridge();
            }
            Input::Cross => {
                let _ = self.cross();
            }
            Input::AwakenRift => self.awaken_rift(),
        }
        self.events
            .last()
            .expect("every input appends exactly one event")
    }

    /// Fold `inputs` over a fresh world on `spec`. With the same spec and the
    /// same inputs this gives the same world and the same log, every time:
    /// the core has no randomness and no clock.
    pub fn replay<'a>(spec: Spec, inputs: impl IntoIterator<Item = &'a Input>) -> World {
        let mut world = World::new(spec);
        for input in inputs {
            world.apply(input);
        }
        world
    }

    fn record(&mut self, event: Event) {
        self.events.push(event);
    }

    /// The character the player currently controls.
    pub fn active(&self) -> &Character {
        self.spec
            .character(&self.active_id)
            .expect("active character id is always a valid spec character")
    }

    /// Switch control to another character. Returns `false` (and changes
    /// nothing) if no such character exists.
    pub fn switch_to(&mut self, id: &str) -> bool {
        if self.spec.character(id).is_some() {
            let from = std::mem::replace(&mut self.active_id, id.to_string());
            self.record(Event::Switched {
                from,
                to: id.to_string(),
            });
            true
        } else {
            self.record(Event::SwitchRefused { id: id.to_string() });
            false
        }
    }

    /// The active character reaches out to an animal. Returns `None` if there is
    /// no such animal; otherwise the animal's [`Response`] under the current
    /// world state (the character's attunement, and whether the Rift is active).
    /// Reaching out is an act, so it is logged even though no flag changes:
    /// what an animal answered, and in what order, is what a journal is made of.
    pub fn approach(&mut self, animal_id: &str) -> Option<Response> {
        let character = self.active_id.clone();
        let Some(animal) = self.spec.animal(animal_id) else {
            self.record(Event::ApproachRefused {
                character,
                animal: animal_id.to_string(),
            });
            return None;
        };
        let response = animal.respond(self.active().attunement, self.rift_active);
        self.record(Event::Approached {
            character,
            animal: animal_id.to_string(),
            response: response.clone(),
        });
        Some(response)
    }

    /// Settle the unsteady stream crossing so it can be crossed.
    ///
    /// In Zone A the only available way is **Donna** — a character whose gift
    /// *lowers* taxis stills the crossing's unsteady motion. Returns `false` if
    /// the active character cannot (Anya cannot; she raises, she does not
    /// settle). The crossing is a *multi-solution* puzzle: other means (felling
    /// a tree, stepping stones) could also set it passable in later zones — the
    /// gift is one solution, not the only one (`docs/design/06`).
    pub fn stabilize_bridge(&mut self) -> bool {
        let by = self.active_id.clone();
        if self.active().attunement == Some(Taxis::Lower) {
            self.bridge_stable = true;
            self.record(Event::BridgeStabilized { by });
            true
        } else {
            self.record(Event::StabilizeRefused { by });
            false
        }
    }

    /// Cross the crossing. Crossing is not a gift — anyone crosses what is
    /// passable — so this needs only that the crossing has been made passable.
    pub fn cross(&mut self) -> Result<(), CrossError> {
        let by = self.active_id.clone();
        if !self.bridge_stable {
            let error = CrossError::BridgeUnstable;
            self.record(Event::CrossRefused {
                by,
                error: error.clone(),
            });
            return Err(error);
        }
        self.crossed = true;
        self.record(Event::Crossed { by });
        Ok(())
    }

    /// The Fracture: the Rift awakens. From here, animals stop answering normally.
    pub fn awaken_rift(&mut self) {
        self.rift_active = true;
        self.record(Event::RiftAwakened);
    }
}
