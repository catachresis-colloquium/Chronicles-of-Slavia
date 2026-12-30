// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The atlas section (ADR-0015): the frame is the cadastre's and every
//! authored place lies inside it.

use slavia_core::atlas::Bounds;
use slavia_core::spec::Spec;

#[test]
fn zone_a_carries_the_chronicle_i_frame() {
    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.expect("zone-a.sgs.toml has an [atlas] section");
    assert_eq!(atlas.frame, "chronicle-i");
    assert!(atlas.bounds.is_sane());
    // The Danube's Iron Gates, its delta, Rila and the Carpathian crest are
    // inside; Minsk is not, by decision.
    for (lon, lat) in [(22.5, 44.7), (29.7, 45.2), (23.4, 42.1), (24.6, 48.2)] {
        assert!(
            atlas.bounds.contains(lon, lat),
            "({lon}, {lat}) must be in the frame"
        );
    }
    assert!(
        !atlas.bounds.contains(27.6, 53.9),
        "Belarus is not yet in the frame"
    );
    assert_eq!(atlas.contours_m, vec![800, 1400]);
    assert!(atlas.places_outside_frame().is_empty());
    assert_eq!(atlas.problems(), Vec::<String>::new());
    assert_eq!(atlas.places.len(), 9, "the sketch's nine cards");
    assert_eq!(atlas.regions.len(), 9);
    let border = atlas.places.iter().find(|p| p.id == "border-path").unwrap();
    assert_eq!(border.zone.as_deref(), Some("A"));
    assert_eq!(border.region, "ukrainian-carpathians");
    assert_eq!(
        atlas.region("ukrainian-carpathians").unwrap().name,
        "Ukrainian Carpathians"
    );
    assert!(atlas
        .places
        .iter()
        .filter(|p| p.id != "border-path")
        .all(|p| p.zone.is_none()));
}

#[test]
fn a_place_outside_the_frame_is_reported() {
    let toml = r#"
[meta]
level = "L"
zone = "Z"
name = "N"

[atlas]
frame = "chronicle-i"
bounds = { west = 20.0, east = 34.0, south = 41.0, north = 49.5 }

[[atlas.regions]]
id = "rila"
name = "Rila mountains"

[[atlas.places]]
id = "painted-cloister"
lat = 42.13
lon = 23.34
region = "rila"
kind = "monastery"
zone = "B"
name = "The painted cloister"
note = "Bells."

[[atlas.places]]
id = "elsewhere"
lat = 53.9
lon = 27.6
region = "minsk"
kind = "mill"
name = "Elsewhere"
note = "Not yet."
"#;
    let spec = Spec::from_toml(toml).unwrap();
    let atlas = spec.atlas.unwrap();
    let outside: Vec<&str> = atlas
        .places_outside_frame()
        .iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(outside, vec!["elsewhere"]);
    assert_eq!(
        atlas.problems(),
        vec![
            "place elsewhere names unknown region minsk".to_string(),
            "place elsewhere is outside the frame".to_string()
        ]
    );
}

#[test]
fn an_inverted_box_is_not_sane() {
    let b = Bounds {
        west: 34.0,
        east: 20.0,
        south: 41.0,
        north: 49.5,
    };
    assert!(!b.is_sane());
}

#[test]
fn the_bundled_lines_cover_the_frame_with_the_four_layers() {
    let l = slavia_core::atlas::layers();
    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.unwrap();
    assert_eq!(l.bounds(), atlas.bounds);
    assert_eq!(l.frame, atlas.frame);
    let ids: Vec<&str> = l.layer.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids, ["coast", "water", "borders", "lakes"]);
    assert!(l.layer("water").unwrap().lines.len() > 20);
    assert!(l.layer("nope").is_none());
}
