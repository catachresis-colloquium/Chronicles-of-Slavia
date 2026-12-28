// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Settings & Accessibility — four toggles that flip [`UiSettings`] on
//! click. Each one drives something (`menu::a11y` for text size, contrast
//! and persistence; `background` and `render` for motion; the gameplay
//! caption bar for captions), and the state survives restarts via
//! `prefs`.

use crate::locale::Locale;
use crate::menu::a11y::BaseBackground;
use crate::menu::fonts::MenuFont;
use crate::menu::nav::UiSettings;
use crate::menu::theme;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    ReducedMotion,
    HighContrast,
    LargeText,
    Captions,
}

#[derive(Component)]
pub struct SettingToggle(pub Setting);

/// The language button: each press moves to the next shipped language
/// (ADR-0011). The whole menu is respawned in the new words by
/// `menu::MenuPlugin`, so this button repaints itself for free.
#[derive(Component)]
pub struct LanguageButton;

fn is_on(s: &UiSettings, which: Setting) -> bool {
    match which {
        Setting::ReducedMotion => s.reduced_motion,
        Setting::HighContrast => s.high_contrast,
        Setting::LargeText => s.large_text,
        Setting::Captions => s.captions,
    }
}

fn flip(s: &mut UiSettings, which: Setting) {
    let target = match which {
        Setting::ReducedMotion => &mut s.reduced_motion,
        Setting::HighContrast => &mut s.high_contrast,
        Setting::LargeText => &mut s.large_text,
        Setting::Captions => &mut s.captions,
    };
    *target = !*target;
}

fn row(
    p: &mut ChildSpawnerCommands,
    font: &MenuFont,
    settings: &UiSettings,
    which: Setting,
    label: &str,
) {
    let on = is_on(settings, which);
    let regular = font.regular.clone();
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(10.0),
        margin: UiRect::top(Val::Px(8.0)),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Button,
            SettingToggle(which),
            Node {
                width: Val::Px(44.0),
                height: Val::Px(24.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(theme::gold()),
            BackgroundColor(if on { theme::gold() } else { Color::NONE }),
        ));
        row.spawn((
            Text::new(label.to_string()),
            TextFont {
                font: regular,
                font_size: 14.0,
                ..default()
            },
            TextColor(theme::ink()),
        ));
    });
}

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale, settings: &UiSettings) {
    super::heading(p, font, &loc.text("nav.settings.title"));
    // Where the settings live differs by build (ADR-0013): a file on the
    // desktop, the page's link on the web. Say the true one.
    let kept = if cfg!(target_arch = "wasm32") {
        "settings.kept.web"
    } else {
        "settings.kept.desktop"
    };
    let intro = format!("{} {}", loc.text(kept), loc.text("settings.intro"));
    super::body(p, font, &intro);
    row(
        p,
        font,
        settings,
        Setting::ReducedMotion,
        &loc.text("settings.reduced-motion"),
    );
    row(
        p,
        font,
        settings,
        Setting::HighContrast,
        &loc.text("settings.high-contrast"),
    );
    row(
        p,
        font,
        settings,
        Setting::LargeText,
        &loc.text("settings.large-text"),
    );
    row(
        p,
        font,
        settings,
        Setting::Captions,
        &loc.text("settings.captions"),
    );
    language_row(p, font, loc);
}

/// "Language" and a button carrying the current language's own name.
fn language_row(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(10.0),
        margin: UiRect::top(Val::Px(14.0)),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Text::new(loc.text("settings.language")),
            TextFont {
                font: font.regular.clone(),
                font_size: 14.0,
                ..default()
            },
            TextColor(theme::ink()),
        ));
        row.spawn((
            Button,
            LanguageButton,
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(theme::gold()),
            BackgroundColor(Color::NONE),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(loc.name().to_string()),
                TextFont {
                    font: font.bold.clone(),
                    font_size: 14.0,
                    ..default()
                },
                TextColor(theme::gold()),
            ));
        });
    });
}

/// Moves the settings to the next language; `menu::apply_language` and the
/// shell respawn do the rest.
pub fn language_click(
    q: Query<&Interaction, (Changed<Interaction>, With<LanguageButton>)>,
    mut settings: ResMut<UiSettings>,
) {
    for interaction in &q {
        if *interaction == Interaction::Pressed {
            let next = settings.language.next();
            settings.language = next;
        }
    }
}

/// Flips the backing `UiSettings` bool and repaints the toggle pill.
/// Standalone from `panels::dispatch` because this panel doesn't get
/// rebuilt on every click — only nav changes trigger a rebuild.
#[allow(clippy::type_complexity)]
pub fn toggle_click(
    mut q: Query<
        (
            &Interaction,
            &SettingToggle,
            &mut BackgroundColor,
            Option<&mut BaseBackground>,
        ),
        Changed<Interaction>,
    >,
    mut settings: ResMut<UiSettings>,
) {
    for (interaction, toggle, mut bg, base) in &mut q {
        if *interaction == Interaction::Pressed {
            flip(&mut settings, toggle.0);
            let color = if is_on(&settings, toggle.0) {
                theme::gold()
            } else {
                Color::NONE
            };
            *bg = color.into();
            // `a11y::apply_backgrounds` restyles every node from its base
            // when the settings change, which this click just did.
            if let Some(mut base) = base {
                base.0 = color;
            }
        }
    }
}
