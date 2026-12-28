// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The Review panel: developer checkpoints as buttons (ADR-0012). Reached
//! only through a nav entry that exists while reviewer mode is on, so a
//! player build never spawns it.

use super::{body, heading};
use crate::checkpoint;
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use crate::menu::theme;
use crate::menu::LaunchMode;
use crate::state::AppState;
use bevy::prelude::*;

#[derive(Component)]
pub struct CheckpointButton(pub String);

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    heading(p, font, &loc.text("nav.review.title"));
    body(p, font, &loc.text("review.intro"));
    let spec = slavia_core::zone_a();
    let source = if spec.checkpoints.is_empty() {
        "derived from the beats"
    } else {
        "authored in the SGS"
    };
    body(p, font, &format!("Checkpoints {source}:"));
    for c in checkpoint::available(&spec) {
        let inputs: Vec<String> = c.inputs.iter().map(|i| format!("{i:?}")).collect();
        let detail = if inputs.is_empty() {
            format!("at {}", c.beat)
        } else {
            format!("at {}, after {}", c.beat, inputs.join(", "))
        };
        p.spawn((
            Button,
            CheckpointButton(c.id.clone()),
            Node {
                margin: UiRect::top(Val::Px(8.0)),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(theme::gold()),
            BackgroundColor(Color::NONE),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(c.id.clone()),
                TextFont {
                    font: font.bold.clone(),
                    font_size: 15.0,
                    ..default()
                },
                TextColor(theme::gold()),
            ));
            b.spawn((
                Text::new(detail),
                TextFont {
                    font: font.regular.clone(),
                    font_size: 12.0,
                    ..default()
                },
                TextColor(theme::ink()),
            ));
        });
    }
}

/// A checkpoint button -> [`AppState::Playing`] at that checkpoint.
pub fn start_checkpoint(
    q: Query<(&Interaction, &CheckpointButton), Changed<Interaction>>,
    mut launch: ResMut<LaunchMode>,
    mut next: ResMut<NextState<AppState>>,
) {
    for (interaction, button) in &q {
        if *interaction == Interaction::Pressed {
            *launch = LaunchMode::Checkpoint(button.0.clone());
            next.set(AppState::Playing);
        }
    }
}
