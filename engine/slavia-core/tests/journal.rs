// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The journal is a fold over the event log and the witnesses the placing
//! layer supplies. These tests pin what "knowing" means: own, seen or told
//! counts; heard does not; refusals are not facts; the fold is deterministic.

use slavia_core::{zone_a, Fact, How, Input, Journal, Observation, Response, World};

fn walk() -> World {
    let inputs = [
        Input::Approach {
            animal: "grove-birds".into(),
        }, // 0: Anya stirs the birds
        Input::StabilizeBridge, // 1: refused — Anya cannot settle
        Input::SwitchTo { id: "donna".into() }, // 2
        Input::Approach {
            animal: "sheepdog".into(),
        }, // 3: Donna settles the dog
        Input::Approach {
            animal: "sheepdog".into(),
        }, // 4: and again
        Input::AwakenRift,      // 5
    ];
    World::replay(zone_a(), &inputs)
}

fn obs(event: usize, who: &str, how: How) -> Observation {
    Observation {
        event,
        who: who.into(),
        how,
    }
}

fn dog_settled() -> Fact {
    Fact::AnimalAnswered {
        animal: "sheepdog".into(),
        response: Response::Settled,
    }
}

#[test]
fn the_actor_knows_her_own_acts_and_nobody_else_does_unobserved() {
    let world = walk();
    let journal = Journal::fold(world.events(), &[]);
    let birds = Fact::AnimalAnswered {
        animal: "grove-birds".into(),
        response: Response::Stirred,
    };
    assert!(journal.knows("anya", &birds));
    assert!(!journal.knows("donna", &birds));
    assert!(journal.knows("donna", &dog_settled()));
    assert!(!journal.knows("anya", &dog_settled()));
}

#[test]
fn refusals_and_switches_are_logged_but_are_not_facts() {
    let world = walk();
    let journal = Journal::fold(world.events(), &[]);
    // Six events; the refusal (1) and the switch (2) leave no entry.
    assert_eq!(world.events().len(), 6);
    let logged: Vec<usize> = journal.entries.iter().map(|e| e.event).collect();
    assert_eq!(logged, vec![0, 3, 4, 5]);
}

#[test]
fn seeing_or_being_told_is_knowing_but_hearing_is_only_a_question() {
    let world = walk();
    let heard = Journal::fold(world.events(), &[obs(3, "anya", How::Heard)]);
    assert!(!heard.knows("anya", &dog_settled()));
    assert_eq!(heard.open_questions("anya").count(), 1);

    let saw = Journal::fold(world.events(), &[obs(3, "anya", How::Saw)]);
    assert!(saw.knows("anya", &dog_settled()));
    assert_eq!(saw.open_questions("anya").count(), 0);

    let told = Journal::fold(world.events(), &[obs(3, "anya", How::Told)]);
    assert!(told.knows("anya", &dog_settled()));
}

#[test]
fn being_told_resolves_what_was_only_heard_and_nothing_downgrades() {
    let world = walk();
    let journal = Journal::fold(
        world.events(),
        &[
            obs(3, "anya", How::Heard),
            obs(3, "anya", How::Told),
            obs(3, "anya", How::Heard),
        ],
    );
    assert_eq!(journal.entries[1].view["anya"], How::Told);
    assert!(journal.knows("anya", &dog_settled()));
}

#[test]
fn a_report_never_downgrades_the_actor_s_own_knowledge() {
    let world = walk();
    let journal = Journal::fold(world.events(), &[obs(3, "donna", How::Heard)]);
    assert_eq!(journal.entries[1].view["donna"], How::Own);
    assert!(journal.knows("donna", &dog_settled()));
}

#[test]
fn the_same_fact_twice_counts_up_so_a_repeat_reads_as_memory() {
    let world = walk();
    let journal = Journal::fold(world.events(), &[]);
    let dog: Vec<u32> = journal
        .entries
        .iter()
        .filter(|e| e.fact == dog_settled())
        .map(|e| e.count)
        .collect();
    assert_eq!(dog, vec![1, 2]);
}

#[test]
fn the_rift_has_no_actor_and_is_known_only_through_witnesses() {
    let world = walk();
    let nobody = Journal::fold(world.events(), &[]);
    assert!(!nobody.knows("anya", &Fact::RiftAwake));
    let both = Journal::fold(
        world.events(),
        &[obs(5, "anya", How::Saw), obs(5, "donna", How::Saw)],
    );
    assert!(both.knows("anya", &Fact::RiftAwake));
    assert!(both.knows("donna", &Fact::RiftAwake));
    assert_eq!(both.entries.last().unwrap().by, None);
}

#[test]
fn the_fold_is_deterministic_and_round_trips_through_toml() {
    let world = walk();
    let observations = [obs(3, "anya", How::Heard), obs(5, "donna", How::Saw)];
    let a = Journal::fold(world.events(), &observations);
    let b = Journal::fold(world.events(), &observations);
    assert_eq!(a, b);

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Wrap {
        observations: Vec<Observation>,
        journal: Journal,
    }
    let text = toml::to_string(&Wrap {
        observations: observations.to_vec(),
        journal: a.clone(),
    })
    .unwrap();
    let back: Wrap = toml::from_str(&text).unwrap();
    assert_eq!(back.journal, a);
    assert_eq!(back.observations, observations.to_vec());
}
