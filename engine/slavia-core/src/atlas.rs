// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The atlas section of the SGS (ADR-0015): the frame the map covers, the
//! contours it draws, and the story places on it. Reference data (coast,
//! rivers, borders, relief) is not here; `slavia-atlas` derives it from
//! sources named in its manifest. What is here is authored.

use serde::{Deserialize, Serialize};

/// Degrees of longitude and latitude bounding the map.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Bounds {
    pub west: f64,
    pub east: f64,
    pub south: f64,
    pub north: f64,
}

impl Bounds {
    /// True when the box is non-empty and inside the world.
    pub fn is_sane(&self) -> bool {
        self.west < self.east
            && self.south < self.north
            && (-180.0..=180.0).contains(&self.west)
            && (-180.0..=180.0).contains(&self.east)
            && (-90.0..=90.0).contains(&self.south)
            && (-90.0..=90.0).contains(&self.north)
    }

    pub fn contains(&self, lon: f64, lat: f64) -> bool {
        (self.west..=self.east).contains(&lon) && (self.south..=self.north).contains(&lat)
    }
}

/// A story site: a real coordinate, an imagined place. Its name and note
/// are locale keys `atlas.<id>.name` and `atlas.<id>.note` (ADR-0011).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Place {
    pub id: String,
    pub lat: f64,
    pub lon: f64,
    /// Locale key `atlas.region.<region>`.
    pub region: String,
    pub kind: PlaceKind,
    /// The zone that visits it, if any.
    #[serde(default)]
    pub zone: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceKind {
    Monastery,
    Gate,
    Steps,
    Bridge,
    Town,
    River,
    Path,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Atlas {
    /// The cadastre's frame; `chronicle-i` excludes Belarus by decision.
    pub frame: String,
    pub bounds: Bounds,
    /// Elevation bands the `heights` layer draws, in metres.
    #[serde(default)]
    pub contours_m: Vec<u32>,
    #[serde(default)]
    pub places: Vec<Place>,
}

impl Atlas {
    /// Every place must lie inside the frame: a place outside it is a
    /// typo or a frame the cadastre has not yet ruled on.
    pub fn places_outside_frame(&self) -> Vec<&Place> {
        self.places
            .iter()
            .filter(|p| !self.bounds.contains(p.lon, p.lat))
            .collect()
    }
}

/// The reference lines `slavia-atlas` derives (ADR-0015): one layer per
/// source, clipped to the frame. Written by the tool, read by renderers;
/// the tool's tests hold the file to its manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layers {
    pub frame: String,
    /// west, east, south, north
    pub bounds: [f64; 4],
    pub layer: Vec<Layer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub lines: Vec<LayerLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerLine {
    /// Natural Earth's `name`, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Natural Earth's `featurecla` after the point of view: "River",
    /// "Lake Centerline", "Reservoir", "International boundary (verify)",
    /// "Admin-1 boundary", ...
    pub class: String,
    /// Natural Earth's `scalerank` (0 = most important), where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
    pub closed: bool,
    /// (lon, lat) pairs, six decimals.
    pub pts: Vec<[f64; 2]>,
}

impl Layers {
    pub fn bounds(&self) -> Bounds {
        Bounds {
            west: self.bounds[0],
            east: self.bounds[1],
            south: self.bounds[2],
            north: self.bounds[3],
        }
    }

    pub fn layer(&self, id: &str) -> Option<&Layer> {
        self.layer.iter().find(|l| l.id == id)
    }
}

/// The bundled lines for the Chronicle I frame.
pub fn layers() -> Layers {
    toml::from_str(include_str!("../data/atlas/layers.toml"))
        .expect("bundled data/atlas/layers.toml was written by slavia-atlas")
}
