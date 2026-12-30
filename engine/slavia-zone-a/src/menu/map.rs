// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The Chapter Map's picture (ADR-0015): the bundled atlas lines painted
//! into a texture once, at plugin build, with the menu's own palette. The
//! lines come from `slavia_core::atlas::layers()`, which `slavia-atlas`
//! wrote and whose tests hold it to its manifest; nothing here knows where
//! they came from. This is the painter that is to replace the admitted
//! raster layer by layer (CODE-12); its first layer is here: parchment
//! for land, a cooler tone for the sea, and the lines in ink on it.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use slavia_core::atlas::{Layers, Place};
use slavia_renderer::map::{Canvas, Projection, Rgba};

/// Pixels across. The panel is about 300 points wide at 1280×720; twice
/// that keeps lines crisp on a 2× display, and no stroke is thinner than
/// 1.5 px so a 2× downscale without mipmaps cannot break a line into dots.
pub const WIDTH_PX: usize = 640;
const MIN_STROKE_PX: f32 = 1.5;
/// The sketch's paper (`#ded0ac`, lifted a touch) and a sea that is the
/// same paper cooled, not a blue: the picture is a sheet, not a globe.
const PARCHMENT: Rgba = Rgba::rgb(0xe7, 0xdc, 0xbd);
const SEA: Rgba = Rgba::rgb(0xb9, 0xc9, 0xc8);

#[derive(Resource, Clone)]
pub struct MapImage {
    /// The lines, painted here: shown until the relief has loaded, and the
    /// whole map where there is no relief.
    pub handle: Handle<Image>,
    pub width: f32,
    pub height: f32,
    /// The painted relief (ADR-0015, admitted 2026-12-30), loaded from the
    /// assets like the fonts, with its size from the SGS.
    pub relief: Option<Relief>,
}

#[derive(Clone)]
pub struct Relief {
    pub handle: Handle<Image>,
    pub width: f32,
    pub height: f32,
}

/// Paint the frame and the story places on it. Pure: same data, same pixels.
pub fn paint(layers: &Layers, places: &[Place], width: usize) -> Canvas {
    let b = layers.bounds();
    let proj = Projection::new(b.west, b.east, b.south, b.north, width as f64);
    let height = proj.height.round() as usize;
    // Sea under everything, parchment where there is land: the sketch's
    // paper tone, cooled a little for the sea so the coast reads.
    let mut canvas = Canvas::new(width, height, SEA);
    let ink = Rgba::rgb(0x2b, 0x24, 0x19);
    let water = Rgba::rgb(0x4a, 0x73, 0x90);
    let border = Rgba::rgb(0x7a, 0x5a, 0x3a);
    let gold = Rgba::rgb(0xc4, 0x8a, 0x2a);
    let scale = width as f32 / 2160.0;
    let at_least = |w: f32| (w * scale).max(MIN_STROKE_PX);
    let px = |pts: &[[f64; 2]]| -> Vec<[f32; 2]> {
        pts.iter().map(|p| proj.to_px(p[0], p[1])).collect()
    };
    for layer in &layers.layer {
        match layer.id.as_str() {
            "land" => {
                for l in &layer.lines {
                    canvas.fill(&px(&l.pts), PARCHMENT);
                }
            }
            "lakes" => {
                for l in &layer.lines {
                    canvas.fill(&px(&l.pts), water.with_alpha(0.6));
                }
            }
            "water" => {
                for l in &layer.lines {
                    let w = match l.rank.unwrap_or(9) {
                        0..=3 => 3.0,
                        4..=6 => 2.0,
                        _ => 1.2,
                    };
                    canvas.stroke(&px(&l.pts), at_least(w), water.with_alpha(0.9), l.closed);
                }
            }
            "borders" => {
                for l in &layer.lines {
                    // Only a border is a border (ADR-0015): admin lines and
                    // unrecognised claims under the point of view stay faint.
                    let (w, a) = if l.class.starts_with("International") {
                        (1.6, 0.75)
                    } else if l.class.starts_with("Disputed") || l.class.starts_with("Indefinite") {
                        (1.6, 0.45)
                    } else {
                        (0.9, 0.25)
                    };
                    canvas.stroke(&px(&l.pts), at_least(w), border.with_alpha(a), l.closed);
                }
            }
            _ => {
                for l in &layer.lines {
                    canvas.stroke(&px(&l.pts), at_least(1.8), ink.with_alpha(0.85), l.closed);
                }
            }
        }
    }
    // Story places: a gold mark, ringed where a built zone visits it.
    for p in places {
        let c = proj.to_px(p.lon, p.lat);
        let r = (10.0 * scale).max(3.0);
        canvas.stroke(&[c, c], r * 2.0, PARCHMENT, false);
        canvas.stroke(&[c, c], r * 1.3, gold, false);
        if p.zone.is_some() {
            let ring: Vec<[f32; 2]> = (0..32)
                .map(|i| {
                    let t = i as f32 / 32.0 * std::f32::consts::TAU;
                    [c[0] + r * 2.2 * t.cos(), c[1] + r * 2.2 * t.sin()]
                })
                .collect();
            canvas.stroke(&ring, at_least(2.0), ink, true);
        }
    }
    canvas
}

/// Called from `MenuPlugin::build`, like the fonts: the texture exists
/// before any panel can ask for it; the relief is requested from the asset
/// server and arrives when it arrives.
pub fn load(images: &mut Assets<Image>, assets: &AssetServer) -> MapImage {
    let spec = slavia_core::zone_a();
    let (places, relief) = spec.atlas.map(|a| (a.places, a.relief)).unwrap_or_default();
    let relief = relief.map(|r| Relief {
        handle: assets.load(r.file.clone()),
        width: r.width as f32,
        height: r.height as f32,
    });
    let canvas = paint(&slavia_core::atlas::layers(), &places, WIDTH_PX);
    let image = Image::new(
        Extent3d {
            width: canvas.width as u32,
            height: canvas.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        canvas.px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    MapImage {
        handle: images.add(image),
        width: canvas.width as f32,
        height: canvas.height as f32,
        relief,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_painted_frame_is_the_right_shape_with_sea_land_and_ink() {
        let canvas = paint(&slavia_core::atlas::layers(), &[], 480);
        assert_eq!(canvas.width, 480);
        // 8.5 degrees of latitude over 14 of longitude at cos(45.25).
        assert!((canvas.height as i64 - 414).abs() <= 1, "{}", canvas.height);
        let proj = Projection::new(20.0, 34.0, 41.0, 49.5, 480.0);
        let at = |lon: f64, lat: f64| {
            let [x, y] = proj.to_px(lon, lat);
            canvas.get(x as usize, y as usize)
        };
        let bytes = |c: Rgba| c.0.map(|v| (v * 255.0).round() as u8);
        let sea = bytes(SEA);
        let parchment = bytes(PARCHMENT);
        assert_eq!(at(31.5, 43.0), sea, "the middle of the Black Sea");
        assert_eq!(at(28.6, 47.4), parchment, "the Moldovan steppe");
        assert_eq!(at(25.5, 44.0), parchment, "the Wallachian plain");
        // The Danube delta's coast is ink, neither sea nor parchment.
        let [x, y] = proj.to_px(29.7, 45.2);
        let around = (-6..=6)
            .flat_map(|dy| (-6..=6).map(move |dx| (dx, dy)))
            .any(|(dx, dy)| {
                let p = canvas.get((x as i64 + dx) as usize, (y as i64 + dy) as usize);
                p != sea && p != parchment
            });
        assert!(around, "something is drawn at the delta");
        // For a look at the sheet: SLAVIA_MAP_DUMP=path.ppm writes it.
        if let Some(path) = std::env::var_os("SLAVIA_MAP_DUMP") {
            let big = paint(
                &slavia_core::atlas::layers(),
                &slavia_core::zone_a().atlas.unwrap().places,
                1280,
            );
            let mut out = format!("P6 {} {} 255\n", big.width, big.height).into_bytes();
            out.extend(big.px.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(path, out).unwrap();
        }
    }

    #[test]
    fn painting_is_deterministic() {
        let l = slavia_core::atlas::layers();
        let places = slavia_core::zone_a().atlas.unwrap().places;
        assert_eq!(paint(&l, &places, 240).px, paint(&l, &places, 240).px);
    }

    #[test]
    fn a_place_leaves_a_gold_mark_where_it_is() {
        let l = slavia_core::atlas::layers();
        let places = slavia_core::zone_a().atlas.unwrap().places;
        let bare = paint(&l, &[], 480);
        let marked = paint(&l, &places, 480);
        let proj = Projection::new(20.0, 34.0, 41.0, 49.5, 480.0);
        let cloister = places.iter().find(|p| p.id == "painted-cloister").unwrap();
        let [x, y] = proj.to_px(cloister.lon, cloister.lat);
        let (x, y) = (x as usize, y as usize);
        assert_ne!(bare.get(x, y), marked.get(x, y));
        let [r, g, b, _] = marked.get(x, y);
        assert!(
            r > b && g > b,
            "gold, not blue or ink: {:?}",
            marked.get(x, y)
        );
    }
}

#[cfg(test)]
mod timing {
    /// The texture is painted synchronously at plugin build, before the
    /// opening screen; a fill that took seconds here blocked it once.
    #[test]
    fn painting_at_panel_width_does_not_hold_up_the_opening_screen() {
        let t = std::time::Instant::now();
        let c = super::paint(&slavia_core::atlas::layers(), &[], super::WIDTH_PX);
        let took = t.elapsed();
        eprintln!("PAINT {}x{} in {took:?}", c.width, c.height);
        assert!(
            took.as_millis() < 1500,
            "{took:?} (debug builds are slower; release is ~15 ms)"
        );
    }
}
