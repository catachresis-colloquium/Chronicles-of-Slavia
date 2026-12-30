// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Chapter Map — the Chronicle I frame (ADR-0015) over the mock-up's own
//! honest availability labels (consistent with `docs/design/
//! 08-level1-five-zone-map.md` and `23-level-scope-and-pacing.md`: only
//! Zone A is built). The picture is the atlas's reference lines only; the
//! caption says so, and says where they come from.

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use crate::menu::map::MapImage;
use crate::menu::theme;
use bevy::prelude::*;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale, map: &MapImage) {
    heading(p, font, &loc.text("nav.chapters.title"));
    p.spawn((
        ImageNode::new(map.handle.clone()),
        Node {
            width: Val::Percent(100.0),
            aspect_ratio: Some(map.width / map.height),
            // The panel is a shrinking flex column (CODE-6); the picture
            // keeps its shape and the column scrolls instead.
            flex_shrink: 0.0,
            margin: UiRect::vertical(Val::Px(8.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(theme::line()),
    ));
    body(p, font, &loc.text("chapters.map.caption"));
    for which in ["i", "ii", "mirror"] {
        card(
            p,
            font,
            &loc.text(&format!("chapters.{which}.title")),
            &loc.text(&format!("chapters.{which}.desc")),
        );
    }
}
