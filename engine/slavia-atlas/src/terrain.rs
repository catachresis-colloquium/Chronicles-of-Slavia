// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Heights (ADR-0015, the `heights` layer's source): Terrarium-encoded
//! elevation tiles from Terrain Tiles on AWS Open Data, decoded and
//! resampled from Web Mercator tiles into the frame's own plate carrée
//! grid, at a quarter of the picture's width. The grid is what the repo
//! carries; the tiles stay in the cache and are named by hash in the
//! manifest, so a re-fetch can be checked against them.

use crate::geo::Bounds;
use std::collections::BTreeMap;

pub const TERRARIUM_URL: &str =
    "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png";
pub const REGISTRY_URL: &str = "https://registry.opendata.aws/terrain-tiles";
pub const ZOOM: u32 = 8;
pub const TILE_PX: usize = 256;
/// A quarter of the picture's width: finer than that is not seen at the
/// panel's size, and the grid is bundled into the core.
pub const GRID_WIDTH: usize = 540;
/// Terrain Tiles are licensed per source; the registry's licence link is
/// the attribution document whose required block is reproduced in
/// `docs/legal/ATLAS-SOURCES.adoc`.
pub const LICENCE: &str =
    "Per source; see https://github.com/tilezen/joerd/blob/master/docs/attribution.md";

pub fn tile_url(z: u32, x: u32, y: u32) -> String {
    TERRARIUM_URL
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string())
}

/// Web Mercator pixel coordinates of a point at `ZOOM` (global, origin
/// top-left, `TILE_PX` per tile).
pub fn mercator_px(lon: f64, lat: f64) -> (f64, f64) {
    let n = (1u64 << ZOOM) as f64 * TILE_PX as f64;
    let x = (lon + 180.0) / 360.0 * n;
    let lat_r = lat.to_radians();
    let y = (1.0 - (lat_r.tan() + 1.0 / lat_r.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRange {
    pub x0: u32,
    pub x1: u32,
    pub y0: u32,
    pub y1: u32,
}

impl TileRange {
    /// The tiles whose pixels the frame touches, with one pixel of margin
    /// so bilinear samples at the edge have neighbours.
    pub fn covering(b: &Bounds) -> Self {
        let (x0, y0) = mercator_px(b.west, b.north);
        let (x1, y1) = mercator_px(b.east, b.south);
        let t = |v: f64| ((v / TILE_PX as f64).floor().max(0.0)) as u32;
        Self {
            x0: t(x0 - 1.0),
            x1: t(x1 + 1.0),
            y0: t(y0 - 1.0),
            y1: t(y1 + 1.0),
        }
    }

    pub fn count(&self) -> usize {
        ((self.x1 - self.x0 + 1) * (self.y1 - self.y0 + 1)) as usize
    }

    /// Row-major, so the manifest's list and the fetch order are fixed.
    pub fn iter(&self) -> impl Iterator<Item = (u32, u32)> {
        let (x0, x1, y0) = (self.x0, self.x1, self.y0);
        (y0..=self.y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
    }
}

/// Decode a Terrarium tile to metres: `(R * 256 + G + B / 256) - 32768`.
pub fn decode_tile(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let decoder = png::Decoder::new(bytes);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if info.width as usize != TILE_PX || info.height as usize != TILE_PX {
        return Err(format!(
            "tile is {}x{}, not {TILE_PX}",
            info.width, info.height
        ));
    }
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(format!("tile colour type {other:?}, not RGB")),
    };
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!("tile bit depth {:?}, not eight", info.bit_depth));
    }
    Ok(buf[..info.line_size * TILE_PX]
        .chunks_exact(channels)
        .take(TILE_PX * TILE_PX)
        .map(|p| (p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0) - 32768.0)
        .collect())
}

/// The decoded tiles of a range, addressable by global Mercator pixel.
pub struct Mosaic {
    pub range: TileRange,
    tiles: BTreeMap<(u32, u32), Vec<f32>>,
}

impl Mosaic {
    pub fn new(range: TileRange) -> Self {
        Self {
            range,
            tiles: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, x: u32, y: u32, heights: Vec<f32>) {
        debug_assert_eq!(heights.len(), TILE_PX * TILE_PX);
        self.tiles.insert((x, y), heights);
    }

    fn at(&self, px: i64, py: i64) -> Option<f32> {
        let (tx, ty) = (px.div_euclid(TILE_PX as i64), py.div_euclid(TILE_PX as i64));
        let t = self.tiles.get(&(tx as u32, ty as u32))?;
        let (ix, iy) = (
            px.rem_euclid(TILE_PX as i64) as usize,
            py.rem_euclid(TILE_PX as i64) as usize,
        );
        Some(t[iy * TILE_PX + ix])
    }

    /// Bilinear height at a Mercator pixel position; `None` off the mosaic.
    pub fn sample(&self, x: f64, y: f64) -> Option<f32> {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let h00 = self.at(x0, y0)?;
        let h10 = self.at(x0 + 1, y0)?;
        let h01 = self.at(x0, y0 + 1)?;
        let h11 = self.at(x0 + 1, y0 + 1)?;
        let top = h00 + (h10 - h00) * tx;
        let bottom = h01 + (h11 - h01) * tx;
        Some(top + (bottom - top) * ty)
    }
}

/// The frame's heights on its own grid: rows north to south, metres,
/// rounded to whole metres and held as i16 (Terrarium's own precision is
/// finer, but a metre is below anything the painter can show).
#[derive(Debug, Clone, PartialEq)]
pub struct HeightGrid {
    pub width: usize,
    pub height: usize,
    pub bounds: Bounds,
    pub data: Vec<i16>,
}

impl HeightGrid {
    /// Resample the mosaic into the frame, matching the picture's
    /// projection (plate carrée scaled by the cosine of the mid latitude),
    /// so the grid and the lines land on the same pixels.
    pub fn resample(m: &Mosaic, b: &Bounds, width: usize) -> Result<Self, String> {
        let proj = crate::geo::Projection::new(*b, width as f64);
        let height = proj.height().round() as usize;
        let mut data = Vec::with_capacity(width * height);
        for row in 0..height {
            let lat = b.north - (row as f64 + 0.5) / height as f64 * (b.north - b.south);
            for col in 0..width {
                let lon = b.west + (col as f64 + 0.5) / width as f64 * (b.east - b.west);
                let (x, y) = mercator_px(lon, lat);
                let h = m
                    .sample(x, y)
                    .ok_or_else(|| format!("no tile under {lon:.3},{lat:.3}"))?;
                data.push(h.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16);
            }
        }
        Ok(Self {
            width,
            height,
            bounds: *b,
            data,
        })
    }

    /// Little-endian i16, row-major: what `heights.bin` holds.
    pub fn encode(&self) -> Vec<u8> {
        self.data.iter().flat_map(|h| h.to_le_bytes()).collect()
    }

    /// The grid's description, for `heights.toml`, which the core reads
    /// beside the bytes.
    pub fn meta_toml(&self, frame: &str) -> String {
        let b = self.bounds;
        format!(
            "# Written by slavia-atlas (ADR-0015). Do not edit: regenerate.\n\
             frame = \"{frame}\"\n\
             bounds = [{}, {}, {}, {}]\n\
             width = {}\n\
             height = {}\n\
             unit = \"m\"\n\
             encoding = \"i16le\"\n\
             order = \"rows north to south\"\n\
             source = \"Terrain Tiles on AWS Open Data, Terrarium, zoom {ZOOM}\"\n",
            b.west, b.east, b.south, b.north, self.width, self.height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Bounds {
        Bounds {
            west: 20.0,
            east: 34.0,
            south: 41.0,
            north: 49.5,
        }
    }

    #[test]
    fn the_frame_needs_the_expected_tiles_at_zoom_eight() {
        let r = TileRange::covering(&frame());
        assert_eq!(
            r,
            TileRange {
                x0: 142,
                x1: 152,
                y0: 87,
                y1: 95
            }
        );
        assert_eq!(r.count(), 99);
        assert_eq!(r.iter().next(), Some((142, 87)));
        assert_eq!(
            tile_url(8, 142, 87),
            "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/8/142/87.png"
        );
    }

    #[test]
    fn terrarium_decodes_to_metres() {
        // A 256x256 RGB PNG whose every pixel is (128, 100, 0): 32768 + 100 - 32768.
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 256, 256);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let row: Vec<u8> = [128u8, 100, 0].repeat(256 * 256);
            w.write_image_data(&row).unwrap();
        }
        let h = decode_tile(&png_bytes).unwrap();
        assert_eq!(h.len(), 256 * 256);
        assert!((h[0] - 100.0).abs() < 1e-3 && (h[65535] - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_flat_mosaic_resamples_flat_and_round_trips() {
        let r = TileRange::covering(&frame());
        let mut m = Mosaic::new(r);
        for (x, y) in r.iter() {
            m.insert(x, y, vec![12.4; TILE_PX * TILE_PX]);
        }
        let g = HeightGrid::resample(&m, &frame(), 54).unwrap();
        assert_eq!((g.width, g.height), (54, 47));
        assert!(g.data.iter().all(|h| *h == 12));
        let bytes = g.encode();
        assert_eq!(bytes.len(), 54 * 47 * 2);
        assert_eq!(&bytes[..2], &12i16.to_le_bytes());
        assert!(g.meta_toml("f").contains("width = 54"));
    }

    #[test]
    fn a_missing_tile_is_an_error_not_a_hole() {
        let r = TileRange::covering(&frame());
        let m = Mosaic::new(r);
        assert!(HeightGrid::resample(&m, &frame(), 10).is_err());
    }
}
