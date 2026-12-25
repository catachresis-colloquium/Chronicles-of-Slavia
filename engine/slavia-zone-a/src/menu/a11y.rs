// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The consumers of [`UiSettings`] that are generic over the whole
//! interface: text size, text contrast, panel opacity, and writing the
//! settings back to disk. Motion and captions are consumed where the motion
//! and the words are (`background`, `render`).
//!
//! Each text entity and each coloured panel remembers how it was spawned
//! ([`BaseText`], [`BaseBackground`]) so a toggle can be applied and undone
//! any number of times without drift, and without every spawn site knowing
//! the settings exist.

use crate::menu::nav::UiSettings;
use crate::prefs;
use bevy::prelude::*;

/// Font size and colour as spawned, before any accessibility adjustment.
#[derive(Component, Clone, Copy)]
pub struct BaseText {
    size: f32,
    color: Color,
}

/// Background colour as spawned. A widget that repaints itself (the
/// Settings toggle pill) must update this too, or the next restyle puts
/// the spawn-time colour back.
#[derive(Component, Clone, Copy)]
pub struct BaseBackground(pub Color);

/// Pure white or pure black, chosen by the colour's own luminance.
pub fn contrast_color(c: Color) -> Color {
    let s = c.to_srgba();
    let level = prefs::contrast_level(s.red, s.green, s.blue);
    Color::srgb(level, level, level)
}

fn styled_text(base: BaseText, settings: &UiSettings) -> (f32, Color) {
    let size = base.size * settings.text_scale();
    let color = if settings.high_contrast {
        contrast_color(base.color)
    } else {
        base.color
    };
    (size, color)
}

/// Translucent panels go solid under high contrast; fully transparent ones
/// (layout wrappers) stay transparent.
fn styled_background(base: BaseBackground, settings: &UiSettings) -> Color {
    let alpha = base.0.alpha();
    if settings.high_contrast && alpha > 0.0 && alpha < 1.0 {
        base.0.with_alpha(1.0)
    } else {
        base.0
    }
}

/// Newly spawned text gets its base recorded and the current settings
/// applied; when the settings change, every text is restyled from its base.
#[allow(clippy::type_complexity)]
pub fn apply_text(
    mut commands: Commands,
    settings: Res<UiSettings>,
    mut fresh: Query<(Entity, &mut TextFont, &mut TextColor), Without<BaseText>>,
    mut known: Query<(&BaseText, &mut TextFont, &mut TextColor)>,
) {
    for (e, mut font, mut color) in &mut fresh {
        let base = BaseText {
            size: font.font_size,
            color: color.0,
        };
        let (size, c) = styled_text(base, &settings);
        font.font_size = size;
        color.0 = c;
        commands.entity(e).insert(base);
    }
    if settings.is_changed() {
        for (base, mut font, mut color) in &mut known {
            let (size, c) = styled_text(*base, &settings);
            font.font_size = size;
            color.0 = c;
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn apply_backgrounds(
    mut commands: Commands,
    settings: Res<UiSettings>,
    mut fresh: Query<(Entity, &mut BackgroundColor), (With<Node>, Without<BaseBackground>)>,
    mut known: Query<(&BaseBackground, &mut BackgroundColor), With<Node>>,
) {
    for (e, mut bg) in &mut fresh {
        let base = BaseBackground(bg.0);
        bg.0 = styled_background(base, &settings);
        commands.entity(e).insert(base);
    }
    if settings.is_changed() {
        for (base, mut bg) in &mut known {
            bg.0 = styled_background(*base, &settings);
        }
    }
}

/// Writes the settings to disk on every change. A failed write is reported
/// once per change and never stops play.
pub fn persist(settings: Res<UiSettings>) {
    if let Err(e) = prefs::write(&settings.0) {
        eprintln!("(could not save settings: {e})");
    }
}
