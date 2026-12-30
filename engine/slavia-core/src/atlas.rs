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

/// The painted relief: a picture of the frame, admitted as a reference
/// asset by the owner (ADR-0015, amended 2026-12-30). A painting, not a
/// projection: longitude runs linearly from `west` to `east` across it,
/// latitude was painted by eye, so places carry a `paint` position.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Relief {
    /// Asset path, relative to the renderer's assets root.
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub west: f64,
    pub east: f64,
    /// SHA-256 of the file, so a swapped picture is noticed.
    pub sha256: String,
}

/// Where a place sits on the painting: fractions of its width and height.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PaintPos {
    pub x: f64,
    pub y: f64,
}

/// A region the map labels. `name` is the source text; the locale key is
/// `atlas.region.<id>` (ADR-0011). The label sits at `lat`, `lon`, turned
/// `tilt` degrees clockwise so lettering can follow a range or a river;
/// `paint` is its place on the painted relief, like a place's.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Region {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub tilt: f64,
    pub paint: Option<PaintPos>,
}

/// A story site: a real coordinate, an imagined place. `name` and `note`
/// are the source text; the locale keys are `atlas.<id>.name` and
/// `atlas.<id>.note` (ADR-0011).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Place {
    pub id: String,
    pub lat: f64,
    pub lon: f64,
    /// A `Region` id.
    pub region: String,
    pub kind: PlaceKind,
    /// The zone that visits it, if any.
    #[serde(default)]
    pub zone: Option<String>,
    /// Position on the painted relief, where there is one.
    #[serde(default)]
    pub paint: Option<PaintPos>,
    pub name: String,
    pub note: String,
}

/// The card's mark, as the sketch drew them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceKind {
    Spire,
    Fold,
    Tower,
    Monastery,
    Mill,
    Boat,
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
    pub relief: Option<Relief>,
    #[serde(default)]
    pub regions: Vec<Region>,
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

    /// Places whose region is not in `regions`, and ids used twice: the
    /// data errors a renderer would otherwise paper over.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for r in &self.regions {
            if !seen.insert(&r.id) {
                out.push(format!("region {} is listed twice", r.id));
            }
            if !self.bounds.contains(r.lon, r.lat) {
                out.push(format!("region {} is labelled outside the frame", r.id));
            }
            if let Some(problem) = Self::paint_problem(&self.relief, r.paint) {
                out.push(format!("region {} {problem}", r.id));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for p in &self.places {
            if !seen.insert(&p.id) {
                out.push(format!("place {} is listed twice", p.id));
            }
            if !self.regions.iter().any(|r| r.id == p.region) {
                out.push(format!("place {} names unknown region {}", p.id, p.region));
            }
            if !self.bounds.contains(p.lon, p.lat) {
                out.push(format!("place {} is outside the frame", p.id));
            }
            if let Some(problem) = Self::paint_problem(&self.relief, p.paint) {
                out.push(format!("place {} {problem}", p.id));
            }
        }
        out
    }

    /// With a relief, everything drawn over it needs a position on it, and
    /// that position must be on the picture.
    fn paint_problem(relief: &Option<Relief>, paint: Option<PaintPos>) -> Option<&'static str> {
        match (relief, paint) {
            (Some(_), None) => Some("has no paint position"),
            (_, Some(pos)) if !(0.0..=1.0).contains(&pos.x) || !(0.0..=1.0).contains(&pos.y) => {
                Some("is painted off the picture")
            }
            _ => None,
        }
    }

    pub fn region(&self, id: &str) -> Option<&Region> {
        self.regions.iter().find(|r| r.id == id)
    }
}

/// The reference lines `slavia-atlas` derives (ADR-0015): one layer per
/// source, clipped to the frame, plus the contours. Written by the tool,
/// read by renderers; the tool's tests hold the files to its manifest.
///
/// Two files: `layers.toml` carries every line's metadata and its point
/// count; `lines.bin` carries the points, in the same order, as
/// delta-coded zigzag varints of millionths of a degree (see
/// [`encode_points`]). TOML text was the heaviest way to carry a few
/// hundred thousand coordinates into the wasm (ADR-0014).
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
    /// How many points the line has in `lines.bin`.
    pub points: usize,
    /// (lon, lat) pairs, six decimals: from `lines.bin`, not the TOML.
    #[serde(skip)]
    pub pts: Vec<[f64; 2]>,
}

/// Points of every line, in layer and line order, as `lines.bin` holds
/// them: each coordinate rounded to a millionth of a degree, each line's
/// first point absolute and the rest as differences from the point
/// before, every integer zigzag-folded and written as an LEB128 varint.
/// Round-trips exactly for six-decimal coordinates.
pub fn encode_points(layers: &[Layer]) -> Vec<u8> {
    let mut out = Vec::new();
    for layer in layers {
        for line in &layer.lines {
            let (mut px, mut py) = (0i64, 0i64);
            for p in &line.pts {
                let (x, y) = (micro(p[0]), micro(p[1]));
                varint(&mut out, x - px);
                varint(&mut out, y - py);
                (px, py) = (x, y);
            }
        }
    }
    out
}

/// Fill every line's `pts` from `lines.bin`, by its `points` count.
pub fn decode_points(layers: &mut [Layer], bytes: &[u8]) -> Result<(), String> {
    let mut at = 0usize;
    for layer in layers.iter_mut() {
        for line in &mut layer.lines {
            let (mut px, mut py) = (0i64, 0i64);
            line.pts = Vec::with_capacity(line.points);
            for _ in 0..line.points {
                px += unvarint(bytes, &mut at)?;
                py += unvarint(bytes, &mut at)?;
                line.pts.push([px as f64 / 1e6, py as f64 / 1e6]);
            }
        }
    }
    if at != bytes.len() {
        return Err(format!(
            "lines.bin has {} bytes past the last line",
            bytes.len() - at
        ));
    }
    Ok(())
}

fn micro(v: f64) -> i64 {
    (v * 1e6).round() as i64
}

fn varint(out: &mut Vec<u8>, v: i64) {
    let mut z = ((v << 1) ^ (v >> 63)) as u64;
    loop {
        let byte = (z & 0x7f) as u8;
        z >>= 7;
        if z == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn unvarint(bytes: &[u8], at: &mut usize) -> Result<i64, String> {
    let mut z = 0u64;
    let mut shift = 0;
    loop {
        let byte = *bytes.get(*at).ok_or("lines.bin ends inside a point")?;
        *at += 1;
        z |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift > 63 {
            return Err("lines.bin has a varint too long".into());
        }
    }
    Ok(((z >> 1) as i64) ^ -((z & 1) as i64))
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
/// The frame's elevation grid, as `slavia-atlas` wrote it from the
/// Terrarium tiles (`data/atlas/heights.{toml,bin}`): metres, i16 little
/// endian, rows north to south. Bundled, so the painter needs no file.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    pub frame: String,
    pub bounds: Bounds,
    pub width: usize,
    pub height: usize,
    data: &'static [u8],
}

#[derive(Deserialize)]
struct HeightsMeta {
    frame: String,
    bounds: [f64; 4],
    width: usize,
    height: usize,
    encoding: String,
}

impl Heights {
    /// Height in metres at a grid cell; the row is counted from the north.
    pub fn at(&self, col: usize, row: usize) -> f32 {
        let i = (row.min(self.height - 1) * self.width + col.min(self.width - 1)) * 2;
        i16::from_le_bytes([self.data[i], self.data[i + 1]]) as f32
    }

    /// Bilinear height at a point; clamped to the grid at its edges.
    pub fn sample(&self, lon: f64, lat: f64) -> f32 {
        let b = &self.bounds;
        let fx = ((lon - b.west) / (b.east - b.west) * self.width as f64 - 0.5)
            .clamp(0.0, (self.width - 1) as f64);
        let fy = ((b.north - lat) / (b.north - b.south) * self.height as f64 - 0.5)
            .clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let top = self.at(x0, y0) + (self.at(x0 + 1, y0) - self.at(x0, y0)) * tx;
        let bottom = self.at(x0, y0 + 1) + (self.at(x0 + 1, y0 + 1) - self.at(x0, y0 + 1)) * tx;
        top + (bottom - top) * ty
    }

    /// Metres per grid cell, east-west and north-south, at the frame's
    /// middle latitude: what a slope needs.
    pub fn cell_metres(&self) -> (f32, f32) {
        let b = &self.bounds;
        let mid = ((b.south + b.north) / 2.0).to_radians();
        let dy = (b.north - b.south) / self.height as f64 * 111_320.0;
        let dx = (b.east - b.west) / self.width as f64 * 111_320.0 * mid.cos();
        (dx as f32, dy as f32)
    }
}

pub fn heights() -> Heights {
    let meta: HeightsMeta = toml::from_str(include_str!("../data/atlas/heights.toml"))
        .expect("bundled data/atlas/heights.toml was written by slavia-atlas");
    assert_eq!(meta.encoding, "i16le", "heights.bin encoding");
    let data: &'static [u8] = include_bytes!("../data/atlas/heights.bin");
    assert_eq!(data.len(), meta.width * meta.height * 2, "heights.bin size");
    let [west, east, south, north] = meta.bounds;
    Heights {
        frame: meta.frame,
        bounds: Bounds {
            west,
            east,
            south,
            north,
        },
        width: meta.width,
        height: meta.height,
        data,
    }
}

impl Layers {
    /// The lines from their two files, as the tool wrote them.
    pub fn load(toml_text: &str, points: &[u8]) -> Result<Layers, String> {
        let mut layers: Layers = toml::from_str(toml_text).map_err(|e| e.to_string())?;
        decode_points(&mut layers.layer, points)?;
        Ok(layers)
    }
}

pub fn layers() -> Layers {
    Layers::load(
        include_str!("../data/atlas/layers.toml"),
        include_bytes!("../data/atlas/lines.bin"),
    )
    .expect("bundled data/atlas/{layers.toml,lines.bin} were written by slavia-atlas")
}
