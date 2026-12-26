// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Anya & Donna — sourced from `docs/design/09-anya-and-donna-backstories.md`
//! (core identity lines) and `06-attunement-and-modifiers.md` (the stir/
//! settle grammar). No animated "focus"/"demonstrate bond" figures — real
//! gameplay already demonstrates the grammar; text only here.

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use bevy::prelude::*;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    heading(p, font, &loc.text("nav.bond.title"));
    body(p, font, &loc.text("bond.intro"));
    card(
        p,
        font,
        &loc.text("bond.anya.title"),
        &loc.text("bond.anya.desc"),
    );
    card(
        p,
        font,
        &loc.text("bond.donna.title"),
        &loc.text("bond.donna.desc"),
    );
}
