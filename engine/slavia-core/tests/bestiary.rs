// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Zone A's bestiary as data. Every animal stands at a real beat; every
//! natural one answers each girl by her gift; the one non-natural animal is
//! the magpie, and it answers neither, which is the point.

use slavia_core::{zone_a, Nature, Response, World};

#[test]
fn every_animal_stands_at_a_beat_of_the_zone() {
    let spec = zone_a();
    assert_eq!(spec.animals.len(), 4);
    for animal in &spec.animals {
        let at = animal
            .location
            .as_deref()
            .expect("Zone A pins every animal");
        assert!(
            spec.beat(at).is_some(),
            "{} stands at unknown beat {at}",
            animal.id
        );
    }
}

#[test]
fn the_natural_animals_answer_each_girl_by_her_gift() {
    for id in ["bees", "grove-birds", "sheepdog"] {
        let mut w = World::new(zone_a());
        assert_eq!(w.approach(id), Some(Response::Stirred), "Anya stirs {id}");
        assert!(w.switch_to("donna"));
        assert_eq!(
            w.approach(id),
            Some(Response::Settled),
            "Donna settles {id}"
        );
    }
}

#[test]
fn the_magpie_is_the_one_diagnostic_signal_and_answers_neither_girl() {
    let spec = zone_a();
    let unnatural: Vec<&str> = spec
        .animals
        .iter()
        .filter(|a| !a.nature.is_natural())
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(unnatural, ["magpie"]);
    let mut w = World::new(spec);
    let expected = Some(Response::Unnatural(Nature::RiftTouched));
    assert_eq!(w.approach("magpie"), expected);
    assert!(w.switch_to("donna"));
    assert_eq!(w.approach("magpie"), expected);
}

#[test]
fn once_the_rift_wakes_the_rift_masks_the_magpie_too() {
    let mut w = World::new(zone_a());
    w.awaken_rift();
    assert_eq!(w.approach("magpie"), Some(Response::Disrupted));
    assert_eq!(w.approach("bees"), Some(Response::Disrupted));
}
