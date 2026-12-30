// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Chapter Map — the Chronicle I frame (ADR-0015) over the mock-up's own
//! honest availability labels (consistent with `docs/design/
//! 08-level1-five-zone-map.md` and `23-level-scope-and-pacing.md`: only
//! Zone A is built). The picture is the painted relief where the SGS has
//! one, with the atlas's lines showing until it loads; the story places
//! are marks over it at their painted positions, and the regions' names
//! are lettered over it at theirs, light with a shadow so they read on
//! the dark painting. The caption says where
//! the picture comes from. The places' cards follow, then the chapters.

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use crate::menu::map::MapImage;
use crate::menu::theme;
use bevy::prelude::*;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale, map: &MapImage) {
    heading(p, font, &loc.text("nav.chapters.title"));
    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.as_ref();
    let (w, h) = match &map.relief {
        Some(r) => (r.width, r.height),
        None => (map.width, map.height),
    };
    p.spawn((
        Node {
            width: Val::Percent(100.0),
            aspect_ratio: Some(w / h),
            margin: UiRect::vertical(Val::Px(8.0)),
            border: UiRect::all(Val::Px(1.0)),
            // The panel is a shrinking flex column (CODE-6); the picture
            // keeps its shape and the column scrolls instead.
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            ..default()
        },
        BorderColor::all(theme::line()),
    ))
    .with_children(|pic| {
        let full = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        };
        // The lines, always: the picture before the relief arrives.
        pic.spawn((ImageNode::new(map.handle.clone()), full.clone()));
        if let Some(r) = &map.relief {
            pic.spawn((ImageNode::new(r.handle.clone()), full));
            // Region names lettered over the picture at their anchors,
            // turned to follow a range or a river; UI text, so the locale
            // and the panel's width both apply.
            if let Some(atlas) = atlas {
                for region in &atlas.regions {
                    let Some(pos) = region.paint else { continue };
                    pic.spawn((
                        Text::new(loc.text(&format!("atlas.region.{}", region.id))),
                        TextFont {
                            font: font.regular.clone(),
                            font_size: 12.0,
                            ..default()
                        },
                        // Light on the dark painting, with a shadow so it
                        // reads over the ranges; the painter's own sheet,
                        // when it takes over, will want the map ink instead.
                        TextColor(theme::ink()),
                        TextShadow {
                            offset: Vec2::splat(1.0),
                            color: theme::night(),
                        },
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(pos.x as f32 * 100.0),
                            top: Val::Percent(pos.y as f32 * 100.0),
                            ..default()
                        },
                        UiTransform {
                            translation: Val2::new(Val::Percent(-50.0), Val::Percent(-50.0)),
                            rotation: Rot2::degrees(region.tilt as f32),
                            ..default()
                        },
                    ));
                }
                // Marks at the painted positions, crisp at any panel width.
                for place in &atlas.places {
                    let Some(pos) = place.paint else { continue };
                    let visited = place.zone.is_some();
                    let size = if visited { 14.0 } else { 9.0 };
                    pic.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(pos.x as f32 * 100.0),
                            top: Val::Percent(pos.y as f32 * 100.0),
                            width: Val::Px(size),
                            height: Val::Px(size),
                            margin: UiRect::new(
                                Val::Px(-size / 2.0),
                                Val::Auto,
                                Val::Px(-size / 2.0),
                                Val::Auto,
                            ),
                            border: UiRect::all(Val::Px(if visited { 3.0 } else { 2.0 })),
                            ..default()
                        },
                        BorderRadius::MAX,
                        BackgroundColor(theme::gold()),
                        BorderColor::all(if visited {
                            theme::ink()
                        } else {
                            theme::night()
                        }),
                    ));
                }
            }
        }
    });
    body(
        p,
        font,
        &loc.text(if map.relief.is_some() {
            "chapters.map.caption"
        } else {
            "chapters.map.caption.lines"
        }),
    );
    if let Some(atlas) = atlas {
        for place in &atlas.places {
            card(
                p,
                font,
                &format!(
                    "{} · {}",
                    loc.text(&format!("atlas.{}.name", place.id)),
                    loc.text(&format!("atlas.region.{}", place.region))
                ),
                &loc.text(&format!("atlas.{}.note", place.id)),
            );
        }
    }
    for which in ["i", "ii", "mirror"] {
        card(
            p,
            font,
            &loc.text(&format!("chapters.{which}.title")),
            &loc.text(&format!("chapters.{which}.desc")),
        );
    }
}
