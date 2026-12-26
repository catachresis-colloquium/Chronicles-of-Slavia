// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Chapter Map — static, matches the mock-up's own honest availability
//! labels (already consistent with `docs/design/08-level1-five-zone-map.md`
//! and `23-level-scope-and-pacing.md`: only Zone A is built).

use super::{card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use bevy::prelude::*;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    heading(p, font, &loc.text("nav.chapters.title"));
    for which in ["i", "ii", "mirror"] {
        card(
            p,
            font,
            &loc.text(&format!("chapters.{which}.title")),
            &loc.text(&format!("chapters.{which}.desc")),
        );
    }
}
