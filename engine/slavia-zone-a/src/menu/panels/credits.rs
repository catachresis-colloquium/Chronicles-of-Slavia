// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Credits & Provenance — copy corrected against `LICENSE-INTENT.md`/
//! ADR-0008, not copied verbatim from the mock-up. The mock-up says engine
//! code is MPL-2.0; it is actually AGPL-3.0-or-later, with MPL-2.0 only for
//! specific incorporated components (permitted under MPL-2.0 §3.3).

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use bevy::prelude::*;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    heading(p, font, &loc.text("nav.credits.title"));
    body(p, font, &loc.text("credits.intro"));
    for which in ["engine", "content", "marks"] {
        card(
            p,
            font,
            &loc.text(&format!("credits.{which}.title")),
            &loc.text(&format!("credits.{which}.desc")),
        );
    }
    body(p, font, &loc.text("credits.mpl"));
    card(
        p,
        font,
        &loc.text("credits.typeface.title"),
        &loc.text("credits.typeface.desc"),
    );
    // The atlas's sources (ADR-0015, docs/legal/ATLAS-SOURCES.adoc): the
    // terrain tiles' attribution is required wherever the picture appears.
    card(
        p,
        font,
        &loc.text("credits.atlas.title"),
        &loc.text("credits.atlas.desc"),
    );
}
