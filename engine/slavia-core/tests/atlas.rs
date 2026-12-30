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
    let relief = atlas
        .relief
        .as_ref()
        .expect("the painted relief is admitted");
    assert_eq!(relief.file, "atlas/chronicle-i-relief.webp");
    assert_eq!((relief.width, relief.height), (3600, 2070));
    // Longitude is linear across the painting: a place's paint.x is where its
    // longitude falls between west and east.
    for p in &atlas.places {
        let x = (p.lon - relief.west) / (relief.east - relief.west);
        let paint = p.paint.expect("every place is placed on the painting");
        assert!((paint.x - x).abs() < 0.002, "{}: {} vs {x}", p.id, paint.x);
    }
}

#[test]
fn the_painted_relief_on_disk_is_the_one_the_sgs_names() {
    let spec = slavia_core::zone_a();
    let relief = spec.atlas.unwrap().relief.unwrap();
    let path =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../slavia-zone-a/assets/").to_string() + &relief.file;
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(&bytes[8..12], b"WEBP");
    // SHA-256 without a dependency: the renderer's asset is the data's twin,
    // so the core keeps the check here with a tiny implementation.
    assert_eq!(
        sha256_hex(&bytes),
        relief.sha256,
        "the picture was swapped without the SGS"
    );
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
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
fn with_a_relief_every_place_needs_a_position_on_the_picture() {
    let toml = r#"
[meta]
level = "L"
zone = "Z"
name = "N"

[atlas]
frame = "chronicle-i"
bounds = { west = 20.0, east = 34.0, south = 41.0, north = 49.5 }
relief = { file = "x.webp", width = 10, height = 10, west = 17.5, east = 35.5, sha256 = "0" }

[[atlas.regions]]
id = "rila"
name = "Rila"
lat = 42.1
lon = 23.5
paint = { x = 0.3, y = 0.8 }

[[atlas.places]]
id = "a"
lat = 42.0
lon = 23.0
region = "rila"
kind = "mill"
name = "A"
note = "a"

[[atlas.places]]
id = "b"
lat = 42.0
lon = 23.0
region = "rila"
kind = "mill"
paint = { x = 1.2, y = 0.5 }
name = "B"
note = "b"
"#;
    let atlas = Spec::from_toml(toml).unwrap().atlas.unwrap();
    assert_eq!(
        atlas.problems(),
        vec![
            "place a has no paint position".to_string(),
            "place b is painted off the picture".to_string()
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
fn every_region_is_lettered_in_the_frame_and_on_the_picture() {
    let atlas = slavia_core::zone_a().atlas.unwrap();
    assert_eq!(atlas.regions.len(), 9);
    for r in &atlas.regions {
        assert!(
            atlas.bounds.contains(r.lon, r.lat),
            "{} off the frame",
            r.id
        );
        let p = r
            .paint
            .unwrap_or_else(|| panic!("{} has no paint position", r.id));
        assert!(
            (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y),
            "{}",
            r.id
        );
        assert!(
            r.tilt.abs() <= 60.0,
            "{} is tilted past reading: {}",
            r.id,
            r.tilt
        );
        // Longitude runs linearly across the painting (17.5..35.5 E).
        let x = (r.lon - 17.5) / 18.0;
        assert!((p.x - x).abs() < 0.002, "{}: paint x {} vs {x}", r.id, p.x);
    }
}

#[test]
fn a_region_lettered_off_the_frame_or_without_a_paint_position_is_a_problem() {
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
    assert!(
        problems
            .iter()
            .any(|p| p == "region far has no paint position"),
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
