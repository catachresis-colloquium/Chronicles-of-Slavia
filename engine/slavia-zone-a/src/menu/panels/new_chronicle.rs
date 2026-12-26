// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! "Begin a New Chronicle" — the only panel with a real, working action.
//! Lists all three of the mock-up's modes, but only Story Chronicle exists;
//! the other two get an honest "Not implemented" tag rather than the
//! mock-up's misleading "Reflective"/"Exploratory" labels.

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use crate::menu::theme;
use bevy::prelude::*;

/// The "Begin New Chronicle" button — the one real transition in the whole
/// menu. Read by `begin_chronicle` in `menu/mod.rs`.
#[derive(Component)]
pub struct BeginChronicleButton;

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    heading(p, font, &loc.text("nav.new.title"));
    card(
        p,
        font,
        &loc.text("new.story.title"),
        &loc.text("new.story.desc"),
    );
    card(p, font, &loc.text("new.memory-walk"), "");
    card(p, font, &loc.text("new.living-world"), "");

    p.spawn((
        Button,
        BeginChronicleButton,
        Node {
            margin: UiRect::top(Val::Px(16.0)),
            padding: UiRect::axes(Val::Px(20.0), Val::Px(10.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(theme::gold()),
        BackgroundColor(Color::NONE),
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(loc.text("new.begin")),
            TextFont {
                font: font.bold.clone(),
                font_size: 15.0,
                ..default()
            },
            TextColor(theme::gold()),
        ));
    });

    body(p, font, &loc.text("new.where"));
}
