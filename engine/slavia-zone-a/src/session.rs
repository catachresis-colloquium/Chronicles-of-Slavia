// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The play session — the *only* place the renderer touches the rules.
//!
//! `Session` owns a [`slavia_core::World`] and models Zone A as a **spatial walk
//! through its seven beats** (`docs/design/02-zone-a-design.md`): each girl has a
//! position along the path, interactions are gated on being at the right beat,
//! and beats reveal as they are reached. It holds **no rendering** and no Bevy
//! types — the whole traversal is testable headlessly, and it survives any
//! future engine choice (M2) because it is engine-agnostic.

use crate::save::{SaveData, SavedPosition};
use serde::{Deserialize, Serialize};
use slavia_core::room::{Position, Room};
use slavia_core::{
    zone_a, Animal, Beat, Character, Checkpoint, CrossError, Event, How, Input, Journal,
    Observation, Response, Spec, World,
};
use std::collections::{BTreeMap, HashMap};

/// Zone A's single animal, and the beats that gate interactions.
pub const BEES: &str = "bees";
pub const GROVE_BIRDS: &str = "grove-birds";
pub const SHEEPDOG: &str = "sheepdog";
pub const MAGPIE: &str = "magpie";
const BIRD_GROVE: &str = "bird-grove";
const STREAM_BRIDGE: &str = "stream-bridge";

/// How far apart (in beat units) two girls can be and still *see* what the
/// other does; beyond it, up to [`EARSHOT`], she only *hears* something.
/// These are the placing layer's judgement, not the core's — the core has no
/// distance (`slavia_core::journal`).
pub const SIGHT: f32 = 1.0;
pub const EARSHOT: f32 = 2.5;

/// The visible mood of an animal, from the last time a girl reached it. For
/// the sheepdog `Settled` is sleep: the Zzz is how the renderer reads it
/// (`docs/design/21-manpu-legibility.md`). `Unanswering` is the diagnostic
/// signal of `docs/design/03`: the animal did not answer naturally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mood {
    Neutral,
    Stirred,
    Settled,
    Disrupted,
    Unanswering,
}

impl Mood {
    pub fn neutral() -> Mood {
        Mood::Neutral
    }

    fn from_response(r: &Response) -> Mood {
        match r {
            Response::Stirred => Mood::Stirred,
            Response::Settled => Mood::Settled,
            Response::Disrupted => Mood::Disrupted,
            Response::Unnatural(_) => Mood::Unanswering,
            Response::Unmoved => Mood::Neutral,
        }
    }
}

/// The five things a player should come to understand in Zone A
/// (`docs/design/00-start-here.md`), tracked as they actually happen.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Beats {
    pub anya_stirred: bool,
    pub donna_settled: bool,
    pub crossed: bool,
    pub rift_disrupted: bool,
}

impl Beats {
    pub fn nature_answered(&self) -> bool {
        self.anya_stirred && self.donna_settled
    }

    pub fn all(&self) -> bool {
        self.anya_stirred && self.donna_settled && self.crossed && self.rift_disrupted
    }

    pub fn count(&self) -> usize {
        [
            self.anya_stirred,
            self.donna_settled,
            self.nature_answered(),
            self.crossed,
            self.rift_disrupted,
        ]
        .iter()
        .filter(|b| **b)
        .count()
    }
}

/// Outcome of trying to settle the crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settle {
    /// Donna lowered the crossing's unsteady motion — it is now passable.
    Settled,
    /// The active girl cannot settle (she raises taxis, she does not lower).
    WrongGift,
    /// Not standing at the crossing.
    NotHere,
}

/// Outcome of trying to cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossing {
    Crossed,
    /// The crossing has not been made passable yet.
    Unpassable,
    /// Not standing at the crossing.
    NotHere,
}

/// Why a room transition was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TravelError {
    UnknownExit,
    NotHere,
}

/// Why [`Session::drive`] could not carry out an input: the world refused
/// it, or the active girl could not get to where it is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The input names nothing in this spec, or the world said no (the
    /// wrong gift at the bridge, crossing before it is steadied).
    ByWorld(Input),
    /// The spot the input needs is past the gorge and the crossing is not
    /// yet passable.
    OutOfReach { beat: String },
}

/// A live Zone A play session.
pub struct Session {
    world: World,
    /// Each animal's visible mood (view state), by spec id. Absent means
    /// no girl has reached it yet.
    moods: BTreeMap<String, Mood>,
    /// Who witnessed which logged event, and how — the placing layer's
    /// contribution to the journal. Indexes into `world.events()`.
    observations: Vec<Observation>,
    /// Which of the five success-condition beats have happened.
    pub beats: Beats,
    /// Each girl's room and local position in beat units.
    pos: HashMap<String, Position>,
    /// Which spec beats have been reached, by index (for narration / reveals).
    pub revealed: Vec<bool>,
}

impl Session {
    /// Start a fresh Zone A session — both girls at the forest entrance, Anya active.
    pub fn new() -> Self {
        Self::from_spec(zone_a())
    }

    fn from_spec(spec: Spec) -> Self {
        let start_room = spec
            .rooms
            .first()
            .expect("a session needs a room")
            .id
            .clone();
        let world = World::new(spec);
        let pos = world
            .spec()
            .characters
            .iter()
            .map(|c| {
                (
                    c.id.clone(),
                    Position {
                        room: start_room.clone(),
                        beat: 0.0,
                    },
                )
            })
            .collect();
        let mut revealed = vec![false; world.spec().beats.len()];
        let first = world
            .spec()
            .beats
            .iter()
            .position(|b| b.id == world.spec().rooms[0].beats[0])
            .expect("validated room beat");
        revealed[first] = true;
        Session {
            world,
            moods: BTreeMap::new(),
            observations: Vec::new(),
            beats: Beats::default(),
            pos,
            revealed,
        }
    }

    /// Snapshot everything needed to resume this session later.
    pub fn to_save_data(&self) -> SaveData {
        SaveData {
            active_id: self.active_id().to_string(),
            rift_active: self.world.rift_active,
            bridge_stable: self.world.bridge_stable,
            crossed: self.world.crossed,
            events: self.world.events().to_vec(),
            observations: self.observations.clone(),
            birds: self.mood_of(GROVE_BIRDS),
            moods: self.moods.clone(),
            beats: self.beats,
            pos: self
                .pos
                .iter()
                .map(|(id, p)| (id.clone(), SavedPosition::Room(p.clone())))
                .collect(),
            revealed: self.revealed.clone(),
            summary: format!("{}, at {}", self.active_name(), self.current_beat().title),
        }
    }

    /// Restore a validated save. Disk reads call `try_restore` before offering
    /// Continue; this convenience is also used by the headless contract tests.
    pub fn restore(data: &SaveData) -> Session {
        Self::try_restore(data).expect("save must be validated before continuing")
    }

    pub fn try_restore(data: &SaveData) -> Result<Session, String> {
        Self::restore_in(data, zone_a())
    }

    fn restore_in(data: &SaveData, spec: Spec) -> Result<Session, String> {
        let mut session = Self::from_spec(spec);
        if !session.switch(&data.active_id)
            || data.pos.len() != session.pos.len()
            || data.revealed.len() != session.revealed.len()
        {
            return Err("save cast or beat layout does not match this SGS".into());
        }
        for (id, saved) in &data.pos {
            let position = match saved {
                SavedPosition::Room(p) => p.clone(),
                // Pre-room saves used one float per girl along A1's path.
                SavedPosition::Legacy(beat) => Position {
                    room: session.world.spec().rooms[0].id.clone(),
                    beat: *beat,
                },
            };
            let room = session
                .world
                .spec()
                .rooms
                .iter()
                .find(|r| r.id == position.room)
                .ok_or_else(|| format!("unknown saved room: {}", position.room))?;
            if !position.beat.is_finite()
                || position.beat < 0.0
                || position.beat > (room.beats.len() - 1) as f32
            {
                return Err("saved position is outside its room".into());
            }
            let dest = session
                .pos
                .get_mut(id)
                .ok_or_else(|| format!("unknown saved character: {id}"))?;
            *dest = position;
        }
        if data.events.is_empty() {
            // A save from before the event log: trust its flags.
            session.world.rift_active = data.rift_active;
            session.world.bridge_stable = data.bridge_stable;
            session.world.crossed = data.crossed;
        } else {
            // Rebuild the world by replaying what was done, then hold the
            // saved flags to it. A disagreement means the save was edited or
            // the rules changed under it; either way, refuse loudly.
            let inputs: Vec<_> = data.events.iter().map(Event::input).collect();
            let replayed = World::replay(session.world.spec().clone(), &inputs);
            if replayed.rift_active != data.rift_active
                || replayed.bridge_stable != data.bridge_stable
                || replayed.crossed != data.crossed
                || replayed.active().id != data.active_id
            {
                return Err("saved event log does not reproduce the saved state".into());
            }
            session.world = replayed;
        }
        if data
            .observations
            .iter()
            .any(|o| o.event >= data.events.len())
        {
            return Err("saved observations point past the saved event log".into());
        }
        session.observations = data.observations.clone();
        session.moods = data.moods.clone();
        // A save from before the mood table carried the birds alone.
        session
            .moods
            .entry(GROVE_BIRDS.to_string())
            .or_insert(data.birds);
        if let Some(id) = session
            .moods
            .keys()
            .find(|id| session.world.spec().animal(id).is_none())
        {
            return Err(format!("saved mood for an animal this SGS lacks: {id}"));
        }
        session.beats = data.beats;
        session.revealed = data.revealed.clone();
        Ok(session)
    }

    pub fn active_id(&self) -> &str {
        self.world.active().id.as_str()
    }

    pub fn active_name(&self) -> &str {
        self.world.active().name.as_str()
    }

    pub fn switch(&mut self, id: &str) -> bool {
        self.world.switch_to(id)
    }

    /// Switch to the other girl (Zone A has exactly two).
    pub fn toggle_character(&mut self) {
        let other = self
            .world
            .spec()
            .characters
            .iter()
            .map(|c| c.id.clone())
            .find(|id| id != self.active_id());
        if let Some(other) = other {
            self.switch(&other);
        }
    }

    // --- space -------------------------------------------------------------

    /// Zone A's cast, as declared in the spec — for a renderer to spawn.
    pub fn characters(&self) -> &[Character] {
        &self.world.spec().characters
    }

    /// Zone A's animals, as declared in the spec — for a renderer to spawn.
    pub fn animals(&self) -> &[Animal] {
        &self.world.spec().animals
    }

    /// A beat's local index in the active room, for staging.
    pub fn beat_index(&self, beat: &str) -> Option<usize> {
        self.active_room().beats.iter().position(|b| b == beat)
    }

    pub fn active_room(&self) -> &Room {
        let position = &self.pos[self.active_id()];
        self.world
            .spec()
            .rooms
            .iter()
            .find(|r| r.id == position.room)
            .expect("session positions reference validated rooms")
    }

    pub fn position_of(&self, id: &str) -> Option<&Position> {
        self.pos.get(id)
    }

    /// Local position, never distance along a concatenation of rooms.
    pub fn active_pos(&self) -> f32 {
        self.pos_of(self.active_id())
    }

    pub fn pos_of(&self, id: &str) -> f32 {
        self.pos.get(id).map_or(0.0, |p| p.beat)
    }

    fn local_beat_index(&self) -> usize {
        (self.active_pos().round() as usize).min(self.active_room().beats.len() - 1)
    }

    /// Global narrative index for reveal/progress storage. Movement stays local.
    pub fn nearest_beat_index(&self) -> usize {
        let id = &self.active_room().beats[self.local_beat_index()];
        self.world
            .spec()
            .beats
            .iter()
            .position(|b| &b.id == id)
            .expect("validated room beat")
    }

    pub fn current_beat(&self) -> &Beat {
        &self.world.spec().beats[self.nearest_beat_index()]
    }

    pub fn move_active(&mut self, dx: f32) -> Option<usize> {
        self.set_active_pos(self.active_pos() + dx)
    }

    /// How far along this room a girl may stand: the whole path once the
    /// crossing is passable, the near bank of the gorge until then. The
    /// renderer draws the same rule as water (its abyss), but the rule is
    /// the session's, so a headless walk cannot teleport past the crossing.
    pub fn reach_limit(&self) -> f32 {
        let room = self.active_room();
        let max = (room.beats.len() - 1) as f32;
        if self.world.bridge_stable {
            return max;
        }
        room.beats
            .iter()
            .position(|b| b == STREAM_BRIDGE)
            .map_or(max, |i| i as f32)
    }

    /// Whether the active girl may stand at this local beat right now.
    pub fn can_stand_at(&self, local_index: usize) -> bool {
        (local_index as f32) <= self.reach_limit()
    }

    /// Clamp within this room and within reach. Crossing a boundary requires
    /// an explicit exit. Non-finite renderer input is rejected without
    /// changing session state.
    pub fn set_active_pos(&mut self, beat_units: f32) -> Option<usize> {
        if !beat_units.is_finite() {
            return None;
        }
        let max = self.reach_limit();
        let id = self.active_id().to_string();
        self.pos
            .get_mut(&id)
            .expect("active character has a position")
            .beat = beat_units.clamp(0.0, max);
        self.reveal_current()
    }

    // --- replay (ADR-0005: for development, never a player affordance) ----

    /// Carry out one core input as a player would: walk the active girl to
    /// where it is done, then do it. Refusals are reported, never hidden, so
    /// a replayed checkpoint that no longer works is seen to fail.
    pub fn drive(&mut self, input: &Input) -> Result<(), Refused> {
        match input {
            Input::SwitchTo { id } => {
                if self.switch(id) {
                    Ok(())
                } else {
                    Err(Refused::ByWorld(input.clone()))
                }
            }
            Input::Approach { animal } => {
                let beat = self
                    .animals()
                    .iter()
                    .find(|a| &a.id == animal)
                    .and_then(|a| a.location.clone())
                    .ok_or_else(|| Refused::ByWorld(input.clone()))?;
                self.walk_to(&beat)?;
                match self.approach_here() {
                    Some(_) => Ok(()),
                    None => Err(Refused::ByWorld(input.clone())),
                }
            }
            Input::StabilizeBridge => {
                self.walk_to(STREAM_BRIDGE)?;
                match self.settle_crossing() {
                    Settle::Settled => Ok(()),
                    _ => Err(Refused::ByWorld(input.clone())),
                }
            }
            Input::Cross => {
                self.walk_to(STREAM_BRIDGE)?;
                match self.cross() {
                    Crossing::Crossed => Ok(()),
                    _ => Err(Refused::ByWorld(input.clone())),
                }
            }
            Input::AwakenRift => {
                self.awaken_rift();
                Ok(())
            }
        }
    }

    /// Walk the active girl to a beat of this room, or say why she cannot.
    fn walk_to(&mut self, beat: &str) -> Result<(), Refused> {
        let index = self.beat_index(beat).ok_or_else(|| Refused::OutOfReach {
            beat: beat.to_string(),
        })?;
        if !self.can_stand_at(index) {
            return Err(Refused::OutOfReach {
                beat: beat.to_string(),
            });
        }
        self.set_active_pos(index as f32);
        Ok(())
    }

    /// A session at an authored checkpoint: every input driven in order,
    /// then the active girl placed at its beat. Any refusal, or a beat she
    /// cannot stand at, fails the whole checkpoint.
    pub fn at_checkpoint(checkpoint: &Checkpoint) -> Result<Session, Refused> {
        let mut s = Session::new();
        for input in &checkpoint.inputs {
            s.drive(input)?;
        }
        s.walk_to(&checkpoint.beat)?;
        Ok(s)
    }

    /// The world's flags and the active girl, as one comparable value: what
    /// a search over inputs needs to tell two sessions apart.
    pub fn signature(&self) -> (String, bool, bool, bool, Vec<(String, Mood)>) {
        (
            self.active_id().to_string(),
            self.world.rift_active,
            self.world.bridge_stable,
            self.world.crossed,
            self.moods.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        )
    }

    fn reveal_current(&mut self) -> Option<usize> {
        let index = self.nearest_beat_index();
        let first_visit = !self.revealed[index];
        self.revealed[index] = true;
        first_visit.then_some(index)
    }

    /// Traverse a declared directed exit at the current beat. The other girl,
    /// birds, cooperation state and Rift consequences are all left untouched.
    pub fn take_exit(&mut self, id: &str) -> Result<(), TravelError> {
        let exit = self
            .active_room()
            .exits
            .iter()
            .find(|e| e.id == id)
            .ok_or(TravelError::UnknownExit)?;
        if self.local_beat_index() != exit.at {
            return Err(TravelError::NotHere);
        }
        let position = Position {
            room: exit.to.clone(),
            beat: exit.arrival as f32,
        };
        let active = self.active_id().to_string();
        self.pos.insert(active, position);
        self.reveal_current();
        Ok(())
    }

    // --- interactions (gated on location) ----------------------------------

    /// Reach out to whatever animal lives at the current beat. `None` means
    /// there is no animal here. The animal's own nature answers; this layer
    /// only remembers the mood it showed and who was near enough to notice.
    pub fn approach_here(&mut self) -> Option<(String, Response)> {
        let animal = self.animal_here()?.id.clone();
        let r = self
            .world
            .approach(&animal)
            .expect("an animal the spec places here is in the spec");
        self.witness();
        self.moods.insert(animal.clone(), Mood::from_response(&r));
        // Zone A's five beats are the grove's (docs/design/02); the other
        // animals teach nothing the player is scored on.
        if animal == GROVE_BIRDS {
            match &r {
                Response::Stirred => self.beats.anya_stirred = true,
                Response::Settled => self.beats.donna_settled = true,
                Response::Disrupted => self.beats.rift_disrupted = true,
                _ => {}
            }
        }
        Some((animal, r))
    }

    /// Reach out to the grove birds — only possible while standing at the grove.
    /// `None` means there are no birds here.
    pub fn approach_birds(&mut self) -> Option<Response> {
        if self.current_beat().id != BIRD_GROVE {
            return None;
        }
        self.approach_here().map(|(_, r)| r)
    }

    // --- the journal ----------------------------------------------------------

    /// After the world has logged an act, decide who else noticed it. The
    /// other girl *saw* it within [`SIGHT`] in the same room, *heard* it
    /// within [`EARSHOT`], and otherwise has no entry. The Rift's awakening
    /// has no actor and is felt by everyone.
    fn witness(&mut self) {
        let Some(event) = self.world.events().last() else {
            return;
        };
        let index = self.world.events().len() - 1;
        if matches!(event, Event::RiftAwakened) {
            for c in &self.world.spec().characters {
                self.observations.push(Observation {
                    event: index,
                    who: c.id.clone(),
                    how: How::Saw,
                });
            }
            return;
        }
        let actor = self.active_id().to_string();
        let here = self.pos[&actor].clone();
        for (id, p) in &self.pos {
            if *id == actor || p.room != here.room {
                continue;
            }
            let apart = (p.beat - here.beat).abs();
            let how = if apart <= SIGHT {
                How::Saw
            } else if apart <= EARSHOT {
                How::Heard
            } else {
                continue;
            };
            self.observations.push(Observation {
                event: index,
                who: id.clone(),
                how,
            });
        }
    }

    /// The active girl tells the other everything she knows that the other
    /// does not — only within [`SIGHT`] in the same room. Returns how many
    /// facts were passed on. Telling is not an act in the world, so the core
    /// logs nothing; it is an observation of kind `Told`.
    pub fn share_journal(&mut self) -> usize {
        let teller = self.active_id().to_string();
        let here = self.pos[&teller].clone();
        let Some(listener) = self.pos.iter().find_map(|(id, p)| {
            (*id != teller && p.room == here.room && (p.beat - here.beat).abs() <= SIGHT)
                .then(|| id.clone())
        }) else {
            return 0;
        };
        let journal = self.journal();
        let told: Vec<Observation> = journal
            .entries
            .iter()
            .filter(|e| e.view.get(&teller).is_some_and(|h| h.complete()))
            .filter(|e| !journal.knows(&listener, &e.fact))
            .map(|e| Observation {
                event: e.event,
                who: listener.clone(),
                how: How::Told,
            })
            .collect();
        let n = told.len();
        self.observations.extend(told);
        n
    }

    /// What each girl knows, folded from the log and the witnesses.
    pub fn journal(&self) -> Journal {
        Journal::fold(self.world.events(), &self.observations)
    }

    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// Settle the crossing — only at the bridge, and only a lowering gift (Donna).
    pub fn settle_crossing(&mut self) -> Settle {
        if self.current_beat().id != STREAM_BRIDGE {
            return Settle::NotHere;
        }
        let settled = self.world.stabilize_bridge();
        self.witness();
        if settled {
            Settle::Settled
        } else {
            Settle::WrongGift
        }
    }

    /// Cross — only at the bridge, and only once it has been made passable.
    pub fn cross(&mut self) -> Crossing {
        if self.current_beat().id != STREAM_BRIDGE {
            return Crossing::NotHere;
        }
        let crossed = self.world.cross();
        self.witness();
        match crossed {
            Ok(()) => {
                self.beats.crossed = true;
                Crossing::Crossed
            }
            Err(CrossError::BridgeUnstable) => Crossing::Unpassable,
        }
    }

    /// The Fracture: awaken the Rift. Every animal a girl has reached stops
    /// answering at once (docs/design/02: "the birds stop answering normally").
    pub fn awaken_rift(&mut self) {
        self.world.awaken_rift();
        self.witness();
        for mood in self.moods.values_mut() {
            *mood = Mood::Disrupted;
        }
    }

    /// An animal's visible mood; `Neutral` until a girl has reached it.
    pub fn mood_of(&self, animal: &str) -> Mood {
        self.moods.get(animal).copied().unwrap_or(Mood::Neutral)
    }

    /// The animal the spec places at the active girl's beat, if any.
    pub fn animal_here(&self) -> Option<&Animal> {
        let here = &self.current_beat().id;
        self.world
            .spec()
            .animals
            .iter()
            .find(|a| a.location.as_deref() == Some(here.as_str()))
    }

    pub fn crossing_passable(&self) -> bool {
        self.world.bridge_stable
    }

    pub fn rift_active(&self) -> bool {
        self.world.rift_active
    }

    /// Everything the rules core has been asked to do this session, in order.
    pub fn events(&self) -> &[Event] {
        self.world.events()
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole Zone A arc as a spatial walk — driven through the exact intents
    /// the renderer calls. A headless regression test for the rules and
    /// traversal wiring; it is not a universal or formal proof.
    #[test]
    fn walks_zone_a_in_space() {
        let mut s = Session::new();
        assert_eq!(s.active_name(), "Anya");

        // Away from the grove, there are no birds to reach.
        assert_eq!(s.approach_birds(), None);

        // 1. Anya walks to the grove and stirs the birds.
        s.move_active(1.0);
        assert_eq!(s.current_beat().id, "bird-grove");
        assert_eq!(s.approach_birds(), Some(Response::Stirred));
        assert_eq!(s.mood_of(GROVE_BIRDS), Mood::Stirred);

        // 2. Donna walks to the grove and settles them.
        s.toggle_character();
        assert_eq!(s.active_name(), "Donna");
        s.move_active(1.0);
        assert_eq!(s.approach_birds(), Some(Response::Settled));
        assert!(s.beats.nature_answered()); // 4. Nature answered.

        // 3. Donna steadies the crossing; Anya crosses it.
        s.move_active(2.0); // Donna: grove(1) -> bridge(3)
        assert_eq!(s.current_beat().id, "stream-bridge");
        assert_eq!(s.settle_crossing(), Settle::Settled);
        s.toggle_character(); // Anya, still at the grove
        s.move_active(2.0); // Anya: grove(1) -> bridge(3)
        assert_eq!(s.cross(), Crossing::Crossed);
        assert!(s.beats.crossed);

        // 5. The Rift interrupts the answer.
        s.awaken_rift();
        s.move_active(-2.0); // Anya back to the grove
        assert_eq!(s.approach_birds(), Some(Response::Disrupted));
        assert_eq!(s.mood_of(GROVE_BIRDS), Mood::Disrupted);

        assert!(s.beats.all());
        assert_eq!(s.beats.count(), 5);
    }

    #[test]
    fn cannot_settle_away_from_the_bridge() {
        let mut s = Session::new();
        assert_eq!(s.settle_crossing(), Settle::NotHere);
    }

    #[test]
    fn anya_at_the_bridge_cannot_settle_it() {
        let mut s = Session::new();
        s.move_active(3.0); // Anya to the bridge
        assert_eq!(s.current_beat().id, "stream-bridge");
        assert_eq!(s.settle_crossing(), Settle::WrongGift);
    }

    #[test]
    fn cannot_cross_an_unsteadied_crossing() {
        let mut s = Session::new();
        s.move_active(3.0);
        assert_eq!(s.cross(), Crossing::Unpassable);
    }

    /// A save round-trips through an actual TOML string (not just the
    /// struct) and restores an in-progress walk exactly: both girls'
    /// positions, revealed beats, and world transition state.
    #[test]
    fn save_round_trips_through_toml() {
        let mut s = Session::new();
        s.move_active(1.0); // Anya to the grove
        assert_eq!(s.approach_birds(), Some(Response::Stirred));
        s.toggle_character();
        s.move_active(3.0); // Donna: entrance(0) -> bridge(3)
        assert_eq!(s.settle_crossing(), Settle::Settled);

        let data = s.to_save_data();
        let toml_text = toml::to_string(&data).expect("serializes");
        let restored: crate::save::SaveData = toml::from_str(&toml_text).expect("deserializes");
        let s2 = Session::restore(&restored);

        assert_eq!(s2.active_name(), "Donna");
        assert_eq!(s2.active_pos(), 3.0);
        assert_eq!(s2.pos_of("anya"), 1.0);
        assert!(s2.beats.anya_stirred);
        assert!(s2.crossing_passable());
        assert!(s2.revealed[1]); // the grove, reached along the way
        assert_eq!(s2.mood_of(GROVE_BIRDS), Mood::Stirred);
    }

    #[test]
    fn reaching_the_shrine_reveals_its_words() {
        let mut s = Session::new();
        assert!(!s.revealed[2]);
        s.move_active(2.0); // to the shrine
        assert_eq!(s.current_beat().id, "shrine");
        assert!(s.revealed[2]);
        assert_eq!(
            s.current_beat().text.as_deref(),
            Some("Two lands, one heart.")
        );
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;
    use slavia_core::room::Exit;

    /// The gorge is passable only once Donna has steadied it (the session's
    /// own rule, not just the renderer's water): Donna walks to the bridge,
    /// settles it, walks back, and Anya is active again at the entrance.
    fn steadied() -> Session {
        let mut s = Session::new();
        s.toggle_character();
        s.set_active_pos(3.0);
        assert_eq!(s.settle_crossing(), Settle::Settled);
        s.set_active_pos(0.0);
        s.toggle_character();
        s
    }

    // Synthetic topology over the unchanged A1 vocabulary. This is a test
    // fixture, not authored A2 content or a ruling about future zone layout.
    fn split_spec() -> Spec {
        let mut spec = zone_a();
        spec.rooms = vec![
            Room {
                id: "woods".into(),
                beats: spec.beats[..3].iter().map(|b| b.id.clone()).collect(),
                exits: vec![Exit {
                    id: "crossing".into(),
                    at: 2,
                    to: "river".into(),
                    arrival: 0,
                }],
            },
            Room {
                id: "river".into(),
                beats: spec.beats[3..].iter().map(|b| b.id.clone()).collect(),
                exits: vec![Exit {
                    id: "return".into(),
                    at: 0,
                    to: "woods".into(),
                    arrival: 2,
                }],
            },
        ];
        spec
    }

    #[test]
    fn traversal_is_explicit_local_and_does_not_move_the_other_girl() {
        let mut s = Session::from_spec(split_spec());
        assert_eq!(s.take_exit("crossing"), Err(TravelError::NotHere));
        assert_eq!(s.take_exit("missing"), Err(TravelError::UnknownExit));
        s.move_active(999.0);
        assert_eq!(s.active_room().id, "woods");
        assert_eq!(s.active_pos(), 2.0);
        s.take_exit("crossing").unwrap();
        assert_eq!(s.active_room().id, "river");
        assert_eq!(s.active_pos(), 0.0);
        assert_eq!(s.current_beat().id, "stream-bridge");
        assert!(s.revealed[3]);
        assert_eq!(s.approach_birds(), None);
        s.move_active(1.0); // same local index as the grove, different room
        assert_eq!(s.approach_birds(), None);
        s.toggle_character();
        assert_eq!(s.active_room().id, "woods");
        assert_eq!(s.active_pos(), 0.0);
        s.move_active(1.0);
        assert_eq!(s.approach_birds(), Some(Response::Settled));
    }

    #[test]
    fn round_trip_between_rooms_preserves_consequences_and_both_positions() {
        let mut s = Session::from_spec(split_spec());
        s.set_active_pos(2.0);
        s.take_exit("crossing").unwrap();
        s.awaken_rift();
        s.take_exit("return").unwrap();
        assert!(s.rift_active());
        assert_eq!(s.active_pos(), 2.0);
        s.take_exit("crossing").unwrap();
        s.move_active(1.25);
        let text = toml::to_string(&s.to_save_data()).unwrap();
        let data: SaveData = toml::from_str(&text).unwrap();
        let restored = Session::restore_in(&data, split_spec()).unwrap();
        for id in ["anya", "donna"] {
            assert_eq!(restored.position_of(id), s.position_of(id));
        }
        assert_eq!(restored.revealed, s.revealed);
        assert!(restored.rift_active());
        assert_eq!(restored.events(), s.events());
    }

    #[test]
    fn a_save_is_restored_by_replaying_its_log() {
        let mut s = Session::new();
        s.set_active_pos(1.0);
        s.approach_birds();
        s.toggle_character();
        s.set_active_pos(1.0);
        s.approach_birds();
        s.set_active_pos(3.0);
        assert_eq!(s.settle_crossing(), Settle::Settled);
        assert_eq!(s.cross(), Crossing::Crossed);
        let data = s.to_save_data();
        assert_eq!(data.events.len(), 5);
        let r = Session::try_restore(&data).unwrap();
        assert_eq!(r.events(), s.events());
        assert!(r.crossing_passable());
        assert_eq!(r.active_id(), "donna");
    }

    #[test]
    fn a_save_whose_flags_contradict_its_log_is_refused() {
        let mut s = Session::new();
        s.awaken_rift();
        let mut data = s.to_save_data();
        data.rift_active = false;
        let err = match Session::try_restore(&data) {
            Ok(_) => panic!("a contradicting save must be refused"),
            Err(e) => e,
        };
        assert!(err.contains("does not reproduce"));
    }

    #[test]
    fn a_save_without_a_log_still_restores_from_its_flags() {
        let mut data = Session::new().to_save_data();
        data.events.clear();
        data.rift_active = true;
        let r = Session::try_restore(&data).unwrap();
        assert!(r.rift_active());
        // A pre-log save has no history to give back; the only event a
        // restore may add is the switch to the saved active character.
        assert!(r
            .events()
            .iter()
            .all(|e| matches!(e, Event::Switched { .. })));
        assert!(r.events().len() <= 1);
    }

    #[test]
    fn donna_settles_the_sheepdog_and_anya_only_hears_it_from_the_overlook() {
        let mut s = steadied();
        // Anya walks to the far end (beat 6); Donna to the ridge (beat 4).
        s.set_active_pos(6.0);
        s.toggle_character();
        s.set_active_pos(4.0);
        assert_eq!(s.current_beat().id, "ridge-path");
        let (animal, r) = s.approach_here().expect("a dog lies at the ridge");
        assert_eq!(animal, SHEEPDOG);
        assert_eq!(r, Response::Settled);
        assert_eq!(s.mood_of(SHEEPDOG), Mood::Settled);
        assert_eq!(
            s.mood_of(GROVE_BIRDS),
            Mood::Neutral,
            "the dog is not the birds"
        );
        let dog_slept = slavia_core::Fact::AnimalAnswered {
            animal: SHEEPDOG.into(),
            response: Response::Settled,
        };
        let j = s.journal();
        assert!(j.knows("donna", &dog_slept));
        assert!(
            !j.knows("anya", &dog_slept),
            "two beats off, she only heard"
        );
        assert_eq!(j.open_questions("anya").count(), 1);
        assert_eq!(s.share_journal(), 0, "too far apart to tell");

        // Donna walks over and tells her: the dog, and the steadying Anya
        // never heard of at all; the open question closes.
        s.set_active_pos(5.5);
        assert_eq!(s.share_journal(), 2);
        let j = s.journal();
        assert!(j.knows("anya", &dog_slept));
        assert_eq!(j.open_questions("anya").count(), 0);
        assert_eq!(s.share_journal(), 0, "nothing left to tell");

        // Back at the fold with Anya beside her, Anya sees it for herself.
        s.toggle_character();
        s.set_active_pos(4.5);
        s.toggle_character();
        s.set_active_pos(4.0);
        s.approach_here();
        let last = s.journal().entries.last().cloned().unwrap();
        assert_eq!(last.view["anya"], How::Saw);
        assert_eq!(last.count, 2);
    }

    #[test]
    fn anya_wakes_the_sheepdog_and_nothing_here_counts_toward_the_five_beats() {
        let mut s = steadied();
        s.set_active_pos(4.0);
        let (_, r) = s.approach_here().unwrap();
        assert_eq!(r, Response::Stirred);
        assert_eq!(s.mood_of(SHEEPDOG), Mood::Stirred);
        assert_eq!(s.beats.count(), 0, "Zone A's five beats are the grove's");
        assert!(s.approach_here().is_some());
        assert_eq!(s.journal().entries.last().unwrap().count, 2);
    }

    #[test]
    fn observations_and_the_dog_survive_a_save_and_the_journal_refolds_the_same() {
        let mut s = steadied();
        s.set_active_pos(4.0);
        s.toggle_character();
        s.set_active_pos(4.0);
        s.approach_here();
        s.awaken_rift();
        let before = s.journal();
        let data = s.to_save_data();
        assert_eq!(
            data.observations.len(),
            3,
            "Anya saw the dog; both felt the Rift (Donna's own acts need no witness)"
        );
        let text = toml::to_string(&data).unwrap();
        let back: SaveData = toml::from_str(&text).unwrap();
        let restored = Session::try_restore(&back).expect("a consistent save restores");
        assert_eq!(
            restored.mood_of(SHEEPDOG),
            Mood::Disrupted,
            "the Rift woke after the dog slept, so it stopped answering"
        );
        assert_eq!(restored.journal(), before);
        assert!(restored
            .journal()
            .knows("anya", &slavia_core::Fact::RiftAwake));
    }

    #[test]
    fn the_same_session_always_saves_the_same_bytes() {
        // On the web the save is the page's URL (ADR-0013); it must not
        // change between two writes of one state. The position table is
        // keyed by girl, so it has to come out in one order every time.
        let texts: Vec<String> = (0..8)
            .map(|_| toml::to_string(&Session::new().to_save_data()).unwrap())
            .collect();
        assert!(texts.iter().all(|t| t == &texts[0]), "{}", texts[0]);
        let anya = texts[0].find("[pos.anya]").expect("anya's position");
        let donna = texts[0].find("[pos.donna]").expect("donna's position");
        assert!(anya < donna, "ordered by id:\n{}", texts[0]);
    }

    #[test]
    fn a_save_whose_observations_outrun_its_log_is_refused() {
        let mut s = steadied();
        s.set_active_pos(4.0);
        s.approach_here();
        let mut data = s.to_save_data();
        data.observations.push(Observation {
            event: 7,
            who: "donna".into(),
            how: How::Saw,
        });
        assert!(Session::try_restore(&data).is_err());
    }

    #[test]
    fn the_bees_at_the_entrance_answer_and_the_magpie_at_the_overlook_does_not() {
        let mut s = steadied();
        assert_eq!(s.animal_here().map(|a| a.id.as_str()), Some(BEES));
        let (_, r) = s.approach_here().unwrap();
        assert_eq!(r, Response::Stirred);
        assert_eq!(s.mood_of(BEES), Mood::Stirred);
        s.toggle_character();
        assert_eq!(s.approach_here().unwrap().1, Response::Settled);
        assert_eq!(s.mood_of(BEES), Mood::Settled);
        assert_eq!(s.beats.count(), 0, "only the grove counts");

        s.set_active_pos(5.0);
        assert_eq!(s.animal_here().map(|a| a.id.as_str()), Some(MAGPIE));
        let (_, r) = s.approach_here().unwrap();
        assert_eq!(r, Response::Unnatural(slavia_core::Nature::RiftTouched));
        assert_eq!(s.mood_of(MAGPIE), Mood::Unanswering);
        s.toggle_character();
        s.set_active_pos(5.0);
        assert_eq!(
            s.approach_here().unwrap().1,
            Response::Unnatural(slavia_core::Nature::RiftTouched)
        );
        let j = s.journal();
        assert_eq!(j.entries.len(), 5, "the steadying is an entry too");
        assert_eq!(j.entries[1].view.len(), 2, "both at the entrance");
        assert_eq!(j.entries[3].view.len(), 1, "Donna was five beats behind");
        assert_eq!(
            j.entries[4].view.len(),
            2,
            "then beside her at the overlook"
        );
    }

    #[test]
    fn the_rift_disrupts_every_animal_a_girl_has_reached() {
        let mut s = steadied();
        s.approach_here();
        s.set_active_pos(4.0);
        s.approach_here();
        s.awaken_rift();
        assert_eq!(s.mood_of(BEES), Mood::Disrupted);
        assert_eq!(s.mood_of(SHEEPDOG), Mood::Disrupted);
        assert_eq!(
            s.mood_of(GROVE_BIRDS),
            Mood::Neutral,
            "never reached, so nothing to show"
        );
        s.set_active_pos(1.0);
        assert_eq!(s.approach_birds(), Some(Response::Disrupted));
        assert_eq!(s.mood_of(GROVE_BIRDS), Mood::Disrupted);
    }

    #[test]
    fn a_save_with_only_the_birds_field_loads_and_an_unknown_animal_mood_is_refused() {
        let mut s = Session::new();
        s.set_active_pos(1.0);
        s.approach_here();
        let mut data = s.to_save_data();
        data.moods.clear();
        let restored = Session::try_restore(&data).unwrap();
        assert_eq!(restored.mood_of(GROVE_BIRDS), Mood::Stirred);

        data.moods.insert("wolf".into(), Mood::Stirred);
        assert!(Session::try_restore(&data).is_err());
    }

    #[test]
    fn legacy_scalar_saves_migrate_to_a1() {
        let mut data = Session::new().to_save_data();
        data.pos.insert("anya".into(), SavedPosition::Legacy(1.5));
        data.pos.insert("donna".into(), SavedPosition::Legacy(3.0));
        let text = toml::to_string(&data).unwrap();
        let data: SaveData = toml::from_str(&text).unwrap();
        let s = Session::try_restore(&data).unwrap();
        assert_eq!(s.active_room().id, "border-path");
        assert_eq!(s.pos_of("anya"), 1.5);
        assert_eq!(s.pos_of("donna"), 3.0);
    }

    #[test]
    fn invalid_saves_are_rejected_instead_of_panicking_during_play() {
        for beat in [f32::NAN, f32::INFINITY, -1.0, 7.0] {
            let mut data = Session::new().to_save_data();
            data.pos.insert("anya".into(), SavedPosition::Legacy(beat));
            assert!(Session::try_restore(&data).is_err());
        }
        let mut data = Session::new().to_save_data();
        data.pos.insert(
            "anya".into(),
            SavedPosition::Room(Position {
                room: "missing".into(),
                beat: 0.0,
            }),
        );
        assert!(Session::try_restore(&data).is_err());
        let mut data = Session::new().to_save_data();
        data.revealed.clear();
        assert!(Session::try_restore(&data).is_err());
        let mut data = Session::new().to_save_data();
        data.pos.remove("donna");
        assert!(Session::try_restore(&data).is_err());
        let mut data = Session::new().to_save_data();
        data.active_id = "missing".into();
        assert!(Session::try_restore(&data).is_err());
    }

    #[test]
    fn reveals_are_first_visit_only_and_nonfinite_motion_is_ignored() {
        let mut s = Session::new();
        assert_eq!(s.move_active(1.0), Some(1));
        assert_eq!(s.move_active(-1.0), None);
        assert_eq!(s.move_active(1.0), None);
        s.move_active(f32::NAN);
        assert_eq!(s.active_pos(), 1.0);
    }
}
