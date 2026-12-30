// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The Chapter Map's picture (ADR-0015): the bundled atlas lines painted
//! into a texture once, at plugin build, with the menu's own palette. The
//! lines come from `slavia_core::atlas::layers()`, which `slavia-atlas`
//! wrote and whose tests hold it to its manifest; nothing here knows where
//! they came from. Relief is not drawn because none exists yet.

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
    // The menu's "panel-soft" glass, opaque, so the map reads as a sheet.
    let mut canvas = Canvas::new(width, height, Rgba::rgb(37, 26, 43));
    let ink = Rgba::rgb(0xf5, 0xef, 0xe4);
    let water = Rgba::rgb(0x7f, 0xa6, 0xc4);
    let gold = Rgba::rgb(0xe4, 0xbd, 0x72);
    let scale = width as f32 / 2160.0;
    let at_least = |w: f32| (w * scale).max(MIN_STROKE_PX);
    let px = |pts: &[[f64; 2]]| -> Vec<[f32; 2]> {
        pts.iter().map(|p| proj.to_px(p[0], p[1])).collect()
    };
    for layer in &layers.layer {
        match layer.id.as_str() {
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
                    canvas.stroke(&px(&l.pts), at_least(w), gold.with_alpha(a), l.closed);
                }
            }
            _ => {
                for l in &layer.lines {
                    canvas.stroke(&px(&l.pts), at_least(2.4), ink, l.closed);
                }
            }
        }
    }
    // Story places: a gold mark, ringed where a built zone visits it.
    for p in places {
        let c = proj.to_px(p.lon, p.lat);
        let r = (7.0 * scale).max(3.0);
        canvas.stroke(&[c, c], r * 2.0, Rgba::rgb(0x13, 0x0f, 0x1c), false);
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
    fn the_painted_frame_is_the_right_shape_and_has_ink_on_it() {
        let canvas = paint(&slavia_core::atlas::layers(), &[], 480);
        assert_eq!(canvas.width, 480);
        // 8.5 degrees of latitude over 14 of longitude at cos(45.25).
        assert!((canvas.height as i64 - 414).abs() <= 1, "{}", canvas.height);
        let bg = [37, 26, 43, 255];
        let painted = canvas.px.chunks(4).filter(|p| *p != bg).count();
        let total = canvas.width * canvas.height;
        assert!(
            painted * 100 / total > 2 && painted * 100 / total < 40,
            "{painted} of {total} pixels painted"
        );
        // The Danube delta's coast is near the frame's right third, mid-height.
        let proj = Projection::new(20.0, 34.0, 41.0, 49.5, 480.0);
        let [x, y] = proj.to_px(29.7, 45.2);
        let around = (-6..=6)
            .flat_map(|dy| (-6..=6).map(move |dx| (dx, dy)))
            .any(|(dx, dy)| canvas.get((x as i64 + dx) as usize, (y as i64 + dy) as usize) != bg);
        assert!(around, "something is drawn at the delta");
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
