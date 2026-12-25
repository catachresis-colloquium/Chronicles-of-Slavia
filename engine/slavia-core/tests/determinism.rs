// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Determinism of the rules core, held to account through the event log.
//!
//! The core has no randomness and no clock, so its "seed" is the spec. The
//! invariants here are the ones a replay-by-input checkpoint (ADR-0005) and
//! a journal both rest on:
//!
//! 1. the same spec and the same inputs give the same state and the same log;
//! 2. the log is complete: one event per input, refusals included, in order;
//! 3. a log turns back into its inputs, and replaying those rebuilds the world;
//! 4. the log survives a serde round trip unchanged.

use slavia_core::{zone_a, CrossError, Event, Input, Response, World};

/// A full Zone A run with every kind of refusal in it.
fn script() -> Vec<Input> {
    vec![
        Input::Approach {
            animal: "grove-birds".into(),
        },
        Input::StabilizeBridge, // Anya cannot: refused
        Input::Cross,           // not yet passable: refused
        Input::SwitchTo {
            id: "nobody".into(),
        },
        Input::SwitchTo { id: "donna".into() },
        Input::Approach {
            animal: "grove-birds".into(),
        },
        Input::Approach {
            animal: "no-such-animal".into(),
        },
        Input::StabilizeBridge,
        Input::Cross,
        Input::AwakenRift,
        Input::Approach {
            animal: "grove-birds".into(),
        },
    ]
}

fn flags(w: &World) -> (String, bool, bool, bool) {
    (
        w.active().id.clone(),
        w.rift_active,
        w.bridge_stable,
        w.crossed,
    )
}

#[test]
fn same_spec_and_inputs_give_the_same_world_and_log() {
    let a = World::replay(zone_a(), &script());
    let b = World::replay(zone_a(), &script());
    assert_eq!(a.events(), b.events());
    assert_eq!(flags(&a), flags(&b));
    assert_eq!(flags(&a), ("donna".to_string(), true, true, true));
}

#[test]
fn the_log_is_complete_ordered_and_keeps_refusals() {
    let inputs = script();
    let w = World::replay(zone_a(), &inputs);
    assert_eq!(w.events().len(), inputs.len(), "one event per input");
    let expected = vec![
        Event::Approached {
            character: "anya".into(),
            animal: "grove-birds".into(),
            response: Response::Stirred,
        },
        Event::StabilizeRefused { by: "anya".into() },
        Event::CrossRefused {
            by: "anya".into(),
            error: CrossError::BridgeUnstable,
        },
        Event::SwitchRefused {
            id: "nobody".into(),
        },
        Event::Switched {
            from: "anya".into(),
            to: "donna".into(),
        },
        Event::Approached {
            character: "donna".into(),
            animal: "grove-birds".into(),
            response: Response::Settled,
        },
        Event::ApproachRefused {
            character: "donna".into(),
            animal: "no-such-animal".into(),
        },
        Event::BridgeStabilized { by: "donna".into() },
        Event::Crossed { by: "donna".into() },
        Event::RiftAwakened,
        Event::Approached {
            character: "donna".into(),
            animal: "grove-birds".into(),
            response: Response::Disrupted,
        },
    ];
    assert_eq!(w.events(), expected.as_slice());
    let changes = w.events().iter().filter(|e| e.changed_world()).count();
    assert_eq!(changes, 7, "refusals are recorded but change nothing");
}

#[test]
fn a_log_turns_back_into_its_inputs_and_replays_to_the_same_world() {
    let inputs = script();
    let w = World::replay(zone_a(), &inputs);
    let recovered: Vec<Input> = w.events().iter().map(Event::input).collect();
    assert_eq!(recovered, inputs);
    let again = World::replay(zone_a(), &recovered);
    assert_eq!(again.events(), w.events());
    assert_eq!(flags(&again), flags(&w));
}

#[test]
fn a_refused_input_changes_nothing_but_the_log() {
    let mut w = World::new(zone_a());
    let before = flags(&w);
    w.apply(&Input::Cross);
    w.apply(&Input::StabilizeBridge);
    w.apply(&Input::SwitchTo {
        id: "nobody".into(),
    });
    assert_eq!(flags(&w), before);
    assert_eq!(w.events().len(), 3);
    assert!(w.events().iter().all(|e| !e.changed_world()));
}

#[test]
fn the_log_round_trips_through_toml_unchanged() {
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Log {
        events: Vec<Event>,
    }
    let w = World::replay(zone_a(), &script());
    let text = toml::to_string(&Log {
        events: w.events().to_vec(),
    })
    .unwrap();
    let back: Log = toml::from_str(&text).unwrap();
    assert_eq!(back.events.as_slice(), w.events());
}
