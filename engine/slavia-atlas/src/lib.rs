// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The atlas tool (ADR-0015). Reference data in, map data out, with a
//! manifest that names every source. The frame comes from the SGS: the
//! tool has no opinion about where the known world ends.
//!
//! Milestone one, the vector layers: coast, rivers, borders, lakes from
//! Natural Earth 1:10m, clipped to the frame and simplified to half a
//! pixel of the picture. Relief and contours (Terrarium) are the next
//! milestone and are not here.

pub mod geo;
pub mod geojson;
pub mod manifest;
pub mod sources;
pub mod svg;

use geo::{Bounds, Line};
use geojson::Feature;
use serde::{Deserialize, Serialize};

/// The picture's width in pixels; the sketch's atlas canvas was this wide.
pub const PICTURE_WIDTH_PX: f64 = 2160.0;

/// One drawable layer: the clipped, simplified lines of one source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub id: String,
    pub lines: Vec<LayerLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayerLine {
    /// Natural Earth's `name`, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Natural Earth's `featurecla`: "River", "Lake Centerline", "Reservoir",
    /// "International boundary (verify)", "Disputed (please verify)", ...
    pub class: String,
    /// Natural Earth's `scalerank` (0 = most important), where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
    pub closed: bool,
    /// (lon, lat) pairs, six decimals.
    pub pts: Vec<[f64; 2]>,
}

/// Natural Earth's boundary file carries one `FCLASS_<xx>` column per
/// point of view. The sketch drew the "Ukraine view"; where that column
/// is set it replaces the default class, so the line between Crimea and
/// the mainland is an admin line and Kosovo's border is unrecognised.
pub const BORDER_POINT_OF_VIEW: &str = "UA";

/// A property by name in either case: the physical files are lower-case,
/// the cultural files upper-case.
pub fn prop<'a>(f: &'a Feature, key: &str) -> Option<&'a serde_json::Value> {
    f.props
        .get(key)
        .or_else(|| f.props.get(&key.to_ascii_uppercase()))
        .filter(|v| !v.is_null())
}

/// The class a line is drawn as, after the point of view.
pub fn class_of(f: &Feature) -> String {
    let pov = format!("fclass_{}", BORDER_POINT_OF_VIEW.to_ascii_lowercase());
    prop(f, &pov)
        .or_else(|| prop(f, "featurecla"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// Clip every feature to the frame, simplify, and keep the properties
/// the renderer needs. Deterministic: same input, same output.
pub fn build_layer(id: &str, feats: &[Feature], b: &Bounds, tol: f64) -> Layer {
    let mut lines = Vec::new();
    for f in feats {
        let name = prop(f, "name").and_then(|v| v.as_str()).map(str::to_string);
        let class = class_of(f);
        let rank = prop(f, "scalerank")
            .and_then(|v| v.as_f64())
            .map(|r| r.clamp(0.0, 255.0) as u8);
        for l in &f.lines {
            for pts in clip_line(l, b) {
                let pts = geo::simplify(&pts, tol);
                if pts.len() < 2 {
                    continue;
                }
                lines.push(LayerLine {
                    name: name.clone(),
                    class: class.clone(),
                    rank,
                    closed: l.closed,
                    pts: pts.iter().map(|p| [round6(p[0]), round6(p[1])]).collect(),
                });
            }
        }
    }
    Layer {
        id: id.to_string(),
        lines,
    }
}

fn clip_line(l: &Line, b: &Bounds) -> Vec<Vec<[f64; 2]>> {
    if l.closed {
        let r = geo::clip_ring(&l.pts, b);
        if r.is_empty() {
            Vec::new()
        } else {
            vec![r]
        }
    } else {
        geo::clip_polyline(&l.pts, b)
    }
}

/// The frame-clipped features themselves, for the vendored GeoJSON copy.
pub fn clip_features(feats: &[Feature], b: &Bounds) -> Vec<Feature> {
    feats
        .iter()
        .filter_map(|f| {
            let lines: Vec<Line> = f
                .lines
                .iter()
                .flat_map(|l| {
                    clip_line(l, b).into_iter().map(move |pts| Line {
                        closed: l.closed,
                        pts,
                    })
                })
                .collect();
            (!lines.is_empty()).then(|| {
                let mut props = serde_json::Map::new();
                let pov = format!("fclass_{}", BORDER_POINT_OF_VIEW.to_ascii_lowercase());
                for k in [
                    "name",
                    "featurecla",
                    "scalerank",
                    "adm0_left",
                    "adm0_right",
                    &pov,
                ] {
                    if let Some(v) = prop(f, k) {
                        props.insert(k.to_string(), v.clone());
                    }
                }
                Feature { props, lines }
            })
        })
        .collect()
}

pub fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

/// Half a pixel of the picture, in degrees of longitude at the frame's
/// middle latitude: finer than that cannot be seen.
pub fn tolerance_deg(b: &Bounds) -> f64 {
    let cos_mid = ((b.south + b.north) / 2.0).to_radians().cos();
    0.5 * (b.east - b.west) * cos_mid / PICTURE_WIDTH_PX / cos_mid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(json: &str) -> Feature {
        geojson::parse(&format!(
            r#"{{"type":"FeatureCollection","features":[{json}]}}"#
        ))
        .unwrap()
        .remove(0)
    }

    #[test]
    fn properties_are_read_in_either_case_and_the_point_of_view_wins() {
        let lower = feature(
            r#"{"type":"Feature","properties":{"featurecla":"River","name":"Olt","scalerank":8},"geometry":{"type":"LineString","coordinates":[[24,45],[24,46]]}}"#,
        );
        assert_eq!(class_of(&lower), "River");
        assert_eq!(prop(&lower, "name").unwrap(), "Olt");
        let upper = feature(
            r#"{"type":"Feature","properties":{"FEATURECLA":"Disputed (please verify)","FCLASS_UA":"Admin-1 boundary","NAME":null},"geometry":{"type":"LineString","coordinates":[[33,46],[34,46]]}}"#,
        );
        assert_eq!(class_of(&upper), "Admin-1 boundary");
        assert!(prop(&upper, "name").is_none(), "null is absent");
        let plain = feature(
            r#"{"type":"Feature","properties":{"FEATURECLA":"International boundary (verify)"},"geometry":{"type":"LineString","coordinates":[[22,45],[22,46]]}}"#,
        );
        assert_eq!(class_of(&plain), "International boundary (verify)");
    }

    #[test]
    fn a_layer_is_clipped_simplified_and_rounded() {
        let b = Bounds {
            west: 20.0,
            east: 34.0,
            south: 41.0,
            north: 49.5,
        };
        let f = feature(
            r#"{"type":"Feature","properties":{"featurecla":"River","scalerank":2},"geometry":{"type":"LineString","coordinates":[[19,45],[21,45.0000001],[23,45],[23,60]]}}"#,
        );
        let layer = build_layer("water", &[f], &b, tolerance_deg(&b));
        assert_eq!(layer.lines.len(), 1);
        let pts = &layer.lines[0].pts;
        assert_eq!(pts.first(), Some(&[20.0, 45.0]));
        assert_eq!(pts.last(), Some(&[23.0, 49.5]));
        assert_eq!(pts.len(), 3, "the near-collinear point is dropped: {pts:?}");
        assert_eq!(layer.lines[0].rank, Some(2));
    }

    #[test]
    fn the_tolerance_is_half_a_pixel() {
        let b = Bounds {
            west: 20.0,
            east: 34.0,
            south: 41.0,
            north: 49.5,
        };
        assert!((tolerance_deg(&b) - 0.5 * 14.0 / PICTURE_WIDTH_PX).abs() < 1e-12);
    }
}
