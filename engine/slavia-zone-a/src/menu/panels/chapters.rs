// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Chapter Map — the Chronicle I frame (ADR-0015) over the mock-up's own
//! honest availability labels (consistent with `docs/design/
//! 08-level1-five-zone-map.md` and `23-level-scope-and-pacing.md`: only
//! Zone A is built). The picture is the sheet the painter makes from the
//! atlas's data; the story places are crisp marks over it and the
//! regions' names are lettered over it, both placed by coordinate through
//! the sheet's own plate. The caption says where the picture comes from.
//! The places' cards follow, then the chapters.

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
    let (w, h) = (map.width, map.height);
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
        pic.spawn((ImageNode::new(map.handle.clone()), full));
        if let Some(atlas) = atlas {
            // Region names lettered over the sheet at their anchors,
            // turned to follow a range or a river; UI text, so the locale
            // and the panel's width both apply.
            for region in &atlas.regions {
                let (x, y) = atlas.bounds.fraction(region.lon, region.lat);
                pic.spawn((
                    Text::new(loc.text(&format!("atlas.region.{}", region.id))),
                    TextFont {
                        font: font.regular.clone(),
                        font_size: 12.0,
                        ..default()
                    },
                    // The sheet's ink, with a halo of its paper so the
                    // letters read across contours and rivers.
                    TextColor(theme::map_ink()),
                    TextShadow {
                        offset: Vec2::splat(1.0),
                        color: theme::map_paper(),
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(x as f32 * 100.0),
                        top: Val::Percent(y as f32 * 100.0),
                        ..default()
                    },
                    UiTransform {
                        translation: Val2::new(Val::Percent(-50.0), Val::Percent(-50.0)),
                        rotation: Rot2::degrees(region.tilt as f32),
                        ..default()
                    },
                ));
            }
            // Marks at the places' coordinates, crisp at any panel width,
            // over the painter's own.
            for place in &atlas.places {
                let (x, y) = atlas.bounds.fraction(place.lon, place.lat);
                let visited = place.zone.is_some();
                let size = if visited { 14.0 } else { 9.0 };
                pic.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(x as f32 * 100.0),
                        top: Val::Percent(y as f32 * 100.0),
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
                    BorderColor::all(theme::map_ink()),
                ));
            }
        }
    });
    body(p, font, &loc.text("chapters.map.caption"));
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
