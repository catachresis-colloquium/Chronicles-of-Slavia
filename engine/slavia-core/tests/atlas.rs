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
fn a_coordinate_falls_on_the_sheet_where_the_frame_puts_it() {
    let b = Bounds {
        west: 20.0,
        east: 34.0,
        south: 41.0,
        north: 49.5,
    };
    assert_eq!(b.fraction(20.0, 49.5), (0.0, 0.0));
    assert_eq!(b.fraction(34.0, 41.0), (1.0, 1.0));
    assert_eq!(b.fraction(27.0, 45.25), (0.5, 0.5));
    // Every authored place and label anchor is on the sheet.
    let atlas = slavia_core::zone_a().atlas.unwrap();
    for (lon, lat) in atlas
        .places
        .iter()
        .map(|p| (p.lon, p.lat))
        .chain(atlas.regions.iter().map(|r| (r.lon, r.lat)))
    {
        let (x, y) = atlas.bounds.fraction(lon, lat);
        assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
    }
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
lat = 42.1
lon = 23.5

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
fn the_bundled_lines_cover_the_frame_with_the_six_layers() {
    let l = slavia_core::atlas::layers();
    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.unwrap();
    assert_eq!(l.bounds(), atlas.bounds);
    assert_eq!(l.frame, atlas.frame);
    let ids: Vec<&str> = l.layer.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        ["land", "contours", "coast", "water", "borders", "lakes"]
    );
    assert!(l.layer("land").unwrap().lines.iter().all(|x| x.closed));
    // Contours at the SGS's tiers, traced from the bundled heights: every
    // point of the 1400 m lines is high ground on the grid.
    let contours = l.layer("contours").unwrap();
    let h = slavia_core::atlas::heights();
    let classes: std::collections::BTreeSet<&str> =
        contours.lines.iter().map(|x| x.class.as_str()).collect();
    assert_eq!(classes.into_iter().collect::<Vec<_>>(), ["1400 m", "800 m"]);
    let high: Vec<_> = contours
        .lines
        .iter()
        .filter(|x| x.class == "1400 m")
        .collect();
    assert!(high.len() > 5, "{}", high.len());
    for line in high {
        for p in &line.pts {
            let hm = h.sample(p[0], p[1]);
            assert!((1100.0..1700.0).contains(&hm), "{p:?} at {hm} m");
        }
    }
    assert!(l.layer("water").unwrap().lines.len() > 20);
    assert!(l.layer("nope").is_none());
}

#[test]
fn every_region_is_lettered_in_the_frame() {
    let atlas = slavia_core::zone_a().atlas.unwrap();
    assert_eq!(atlas.regions.len(), 9);
    for r in &atlas.regions {
        assert!(
            atlas.bounds.contains(r.lon, r.lat),
            "{} off the frame",
            r.id
        );
        assert!(
            r.tilt.abs() <= 60.0,
            "{} is tilted past reading: {}",
            r.id,
            r.tilt
        );
    }
}

#[test]
fn a_region_lettered_off_the_frame_is_a_problem() {
    let toml = r#"
[meta]
level = "L"
zone = "Z"
name = "N"

[atlas]
frame = "f"
bounds = { west = 20.0, east = 34.0, south = 41.0, north = 49.5 }
relief = { file = "x.webp", width = 10, height = 10, west = 17.5, east = 35.5, sha256 = "0" }

[[atlas.regions]]
id = "far"
name = "Far"
lat = 55.0
lon = 25.0
"#;
    let spec = Spec::from_toml(toml).unwrap();
    let problems = spec.atlas.unwrap().problems();
    assert!(
        problems
            .iter()
            .any(|p| p == "region far is labelled outside the frame"),
        "{problems:?}"
    );
}

#[test]
fn the_points_round_trip_through_lines_bin_exactly() {
    use slavia_core::atlas::{decode_points, encode_points, Layer, LayerLine};
    let line = |pts: Vec<[f64; 2]>, closed: bool| LayerLine {
        name: None,
        class: "c".into(),
        rank: None,
        closed,
        points: pts.len(),
        pts,
    };
    let layers = vec![
        Layer {
            id: "a".into(),
            lines: vec![
                line(
                    vec![[20.0, 41.0], [20.000001, 41.5], [-0.5, -89.999999]],
                    false,
                ),
                line(vec![], false),
                line(
                    vec![
                        [179.999999, 89.999999],
                        [-179.999999, -89.999999],
                        [0.0, 0.0],
                        [1.0, 1.0],
                    ],
                    true,
                ),
            ],
        },
        Layer {
            id: "b".into(),
            lines: vec![line(vec![[33.123456, 48.654321]], false)],
        },
    ];
    let bytes = encode_points(&layers);
    // A first point at world scale costs four or five bytes a coordinate;
    // a small delta one or two. Eight points, well under a hundred bytes.
    assert!(bytes.len() < 80, "{}", bytes.len());
    let mut back = layers.clone();
    for l in back.iter_mut().flat_map(|l| l.lines.iter_mut()) {
        l.pts.clear();
    }
    decode_points(&mut back, &bytes).unwrap();
    assert_eq!(back, layers);
    assert!(decode_points(&mut back, &bytes[..bytes.len() - 1]).is_err());
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(decode_points(&mut back, &longer).is_err());
}

#[test]
fn the_bundled_points_match_their_counts_and_the_two_files_stay_small() {
    let l = slavia_core::atlas::layers();
    for line in l.layer.iter().flat_map(|x| x.lines.iter()) {
        assert_eq!(line.pts.len(), line.points);
    }
    // The pair replaced a 540 KB TOML (ADR-0014); hold it to under half.
    let bin = include_bytes!("../data/atlas/lines.bin").len();
    let toml = include_str!("../data/atlas/layers.toml").len();
    assert!(
        bin + toml < 250_000,
        "layers.toml {toml} B + lines.bin {bin} B"
    );
}
