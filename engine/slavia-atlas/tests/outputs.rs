// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The committed outputs agree with their manifest, the SGS frame, and
//! ADR-0015's layer set. A hand edit, a stale regeneration or a frame
//! change without a rerun fails here.

use slavia_atlas::manifest::{sha256_hex, Manifest};
use slavia_atlas::sources::SOURCES;
use slavia_atlas::Layers;
use std::fs;
use std::path::PathBuf;

fn out() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../slavia-core/data/atlas"
    ))
}

fn manifest() -> Manifest {
    toml::from_str(&fs::read_to_string(out().join("manifest.toml")).unwrap()).unwrap()
}

fn layers() -> Layers {
    Layers::load(
        &fs::read_to_string(out().join("layers.toml")).unwrap(),
        &fs::read(out().join("lines.bin")).unwrap(),
    )
    .unwrap()
}

#[test]
fn every_output_matches_its_manifest_hash() {
    let m = manifest();
    assert_eq!(
        m.outputs.len(),
        SOURCES.len() + 5,
        "sources, layers.toml, lines.bin, the picture, heights.toml, heights.bin"
    );
    for o in &m.outputs {
        let bytes = fs::read(out().join(&o.path)).unwrap_or_else(|e| panic!("{}: {e}", o.path));
        assert_eq!(bytes.len() as u64, o.bytes, "{}", o.path);
        assert_eq!(
            sha256_hex(&bytes),
            o.sha256,
            "{} was edited or is stale",
            o.path
        );
    }
}

#[test]
fn the_manifest_names_every_source_with_a_licence_and_a_hash() {
    let m = manifest();
    assert_eq!(m.adr, "ADR-0015");
    assert_eq!(m.border_point_of_view, slavia_atlas::BORDER_POINT_OF_VIEW);
    assert_eq!(m.sources.len(), SOURCES.len());
    for (rec, src) in m.sources.iter().zip(SOURCES) {
        assert_eq!(rec.layer, src.layer);
        assert_eq!(rec.url, src.url);
        assert_eq!(rec.licence, src.licence);
        assert_eq!(rec.attribution, src.attribution);
        assert_eq!(rec.sha256.len(), 64);
        assert!(rec.features_in_frame > 0 && rec.features_in_frame <= rec.features_in);
    }
}

#[test]
fn the_layers_carry_the_sgs_frame_and_every_point_lies_inside_it() {
    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.unwrap();
    let b = atlas.bounds;
    let l = layers();
    assert_eq!(l.frame, atlas.frame);
    assert_eq!(l.bounds, [b.west, b.east, b.south, b.north]);
    assert_eq!(
        manifest().bounds,
        l.bounds,
        "manifest and layers were written together"
    );
    let ids: Vec<&str> = l.layer.iter().map(|x| x.id.as_str()).collect();
    // One layer per source, with the contours traced from the heights
    // inserted after the land, under the hydrography.
    let mut want: Vec<&str> = SOURCES.iter().map(|s| s.layer).collect();
    let land = want.iter().position(|l| *l == "land").map_or(0, |i| i + 1);
    want.insert(land, "contours");
    assert_eq!(ids, want);
    for layer in &l.layer {
        assert!(!layer.lines.is_empty(), "{} is empty", layer.id);
        for line in &layer.lines {
            assert!(line.pts.len() >= 2);
            for p in &line.pts {
                assert!(
                    b.contains(p[0], p[1]),
                    "{}: {:?} is outside the frame",
                    layer.id,
                    p
                );
            }
        }
    }
}

#[test]
fn the_frame_holds_the_danube_and_the_ukraine_view_makes_crimea_an_admin_line() {
    let l = layers();
    let water = l.layer.iter().find(|x| x.id == "water").unwrap();
    assert!(water
        .lines
        .iter()
        .any(|x| x.name.as_deref() == Some("Danube")));
    assert!(water
        .lines
        .iter()
        .any(|x| x.name.as_deref() == Some("Dniester")));
    let borders = l.layer.iter().find(|x| x.id == "borders").unwrap();
    assert!(borders.lines.iter().any(|x| x.class == "Admin-1 boundary"));
    assert!(borders
        .lines
        .iter()
        .any(|x| x.class.starts_with("International")));
}

#[test]
fn the_core_bundles_the_same_lines_the_tool_wrote() {
    assert_eq!(slavia_core::atlas::layers(), layers());
}

#[test]
fn the_picture_has_one_group_per_layer() {
    let svg = fs::read_to_string(out().join("chronicle-i.svg")).unwrap();
    for s in SOURCES {
        assert!(
            svg.contains(&format!(r#"<g id="{}">"#, s.layer)),
            "{}",
            s.layer
        );
    }
    assert!(svg.contains(r#"<g id="contours">"#));
    assert!(svg.contains("Natural Earth"));
}
