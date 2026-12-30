// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The persistent menu scaffold: topbar, left nav, and footer — spawned once
//! on entering [`crate::state::AppState::MenuShell`], torn down on leaving
//! it. Ported from `docs/design/chronicles-landing-page.html`'s `.topbar`/
//! `.menu-panel`/`.footer`.

use crate::locale::{Locale, Status};
use crate::menu::fonts::MenuFont;
use crate::menu::nav::{label, CurrentPanel, MenuView, NavButton};
use crate::menu::{scroll, theme, SaveSlot, UiLocale};
use crate::save::SaveData;
use crate::session::Session;
use bevy::prelude::*;

/// Where a save left off, in the player's language: "{who}, at {where}"
/// from the save's ids, never from the English line the save also stores.
pub fn summary(data: &SaveData, loc: &Locale) -> String {
    match Session::try_restore(data) {
        Ok(s) => loc.fill(
            "shell.summary",
            &[
                (
                    "who",
                    &loc.text(&format!("character.{}.name", s.active_id())),
                ),
                (
                    "where",
                    &loc.text(&format!("beat.{}.title", s.current_beat().id)),
                ),
            ],
        ),
        Err(_) => data.summary.clone(),
    }
}

/// Everything `spawn_shell` creates — despawned wholesale on `OnExit`.
#[derive(Component)]
pub struct MenuShellRoot;

/// The empty container panel content mounts into (`panels::mod`'s dispatch
/// system finds this by marker and spawns/despawns its children).
#[derive(Component)]
pub struct ContextPanelRoot;

/// An empty UI mount point — reserves layout space over the world-space
/// centre column so the nav/context "glass" panels either side don't
/// visually overlap where `crate::menu::heroine` draws Anya & Donna
/// underneath. Carries no content of its own.
#[derive(Component)]
pub struct CentreStageRoot;

/// The nav column's scrolling inner node.
#[derive(Component)]
pub struct NavRoot;

const NAV_ORDER: [MenuView; 8] = [
    MenuView::Continue,
    MenuView::NewChronicle,
    MenuView::Chapters,
    MenuView::WorldBook,
    MenuView::Bond,
    MenuView::Ums,
    MenuView::Settings,
    MenuView::Credits,
];

/// The nav as offered: the eight views, and Review only while reviewer
/// mode is on (ADR-0012), so a player build never lists it.
fn nav_order() -> Vec<MenuView> {
    let mut order = NAV_ORDER.to_vec();
    if crate::checkpoint::review_enabled() {
        order.push(MenuView::Review);
    }
    order
}

pub fn spawn_shell(
    mut commands: Commands,
    mut current: ResMut<CurrentPanel>,
    font: Res<MenuFont>,
    save_slot: Res<SaveSlot>,
    loc: Res<UiLocale>,
) {
    let regular = font.regular.clone();
    let bold = font.bold.clone();
    let loc = loc.clone();
    // A provisional table says so beside the title (ADR-0011): a draft is
    // never passed off as a translation.
    let subtitle = match loc.status() {
        Status::Provisional => format!(
            "{} · {}",
            loc.text("shell.subtitle"),
            loc.text("locale.draft")
        ),
        Status::Source | Status::Reviewed => loc.text("shell.subtitle"),
    };
    // Force a change signal even if the panel selection is unchanged from
    // last time — `panels::dispatch` only (re)populates `ContextPanelRoot`
    // on `CurrentPanel::is_changed()`, and re-entering the menu (e.g. Esc
    // from gameplay) respawns an empty `ContextPanelRoot` that otherwise
    // wouldn't get filled again.
    current.set_changed();
    commands
        .spawn((
            MenuShellRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            // Transparent: the world layer (`crate::menu::background`/
            // `heroine`) shows through behind the UI; only the topbar/nav/
            // context "glass" panels below keep their own backgrounds.
            BackgroundColor(Color::NONE),
        ))
        .with_children(|root| {
            // topbar
            root.spawn(Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            })
            .insert(BorderColor::all(theme::line()))
            .with_children(|top| {
                top.spawn((
                    Text::new(loc.text("app.title")),
                    TextFont {
                        font: bold.clone(),
                        font_size: 22.0,
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                top.spawn((
                    Text::new(subtitle),
                    TextFont {
                        font: regular.clone(),
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(theme::muted()),
                ));
            });

            // body: nav aside + panel-mount container
            // min_height 0: a flex item's minimum is otherwise its content,
            // which would let a long panel push the body past the window
            // instead of scrolling inside it.
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|body| {
                // nav: a scrolling column (`menu::scroll`), since large
                // text at a short window overflows it.
                scroll::column(
                    body,
                    Node {
                        width: Val::Px(300.0),
                        border: UiRect::right(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(theme::line()),
                    NavRoot,
                    Node {
                        padding: UiRect::all(Val::Px(12.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                    |nav| {
                        for view in nav_order() {
                            let enabled = match view {
                                MenuView::Continue => save_slot.0.is_some(),
                                _ => true,
                            };
                            let (title_key, sub_key, key) = label(view);
                            let title = loc.text(title_key);
                            let sub = loc.text(sub_key);
                            let border = if current.0 == view {
                                theme::gold()
                            } else {
                                Color::NONE
                            };
                            nav.spawn((
                                Button,
                                NavButton { view, enabled },
                                Node {
                                    padding: UiRect::all(Val::Px(10.0)),
                                    flex_direction: FlexDirection::Column,
                                    border: UiRect::left(Val::Px(3.0)),
                                    ..default()
                                },
                                BorderColor::all(border),
                                BackgroundColor(Color::NONE),
                            ))
                            .with_children(|b| {
                                let title_color = if enabled {
                                    theme::ink()
                                } else {
                                    theme::faint()
                                };
                                b.spawn((
                                    Text::new(format!("{title}  [{key}]")),
                                    TextFont {
                                        font: bold.clone(),
                                        font_size: 15.0,
                                        ..default()
                                    },
                                    TextColor(title_color),
                                ));
                                b.spawn((
                                    Text::new(if !enabled {
                                        loc.fill("shell.no-save", &[("sub", &sub)])
                                    } else if view == MenuView::Continue {
                                        save_slot
                                            .0
                                            .as_ref()
                                            .map(|d| summary(d, &loc))
                                            .unwrap_or_else(|| sub.clone())
                                    } else {
                                        sub.clone()
                                    }),
                                    TextFont {
                                        font: regular.clone(),
                                        font_size: 12.0,
                                        ..default()
                                    },
                                    TextColor(theme::faint()),
                                ));
                            });
                        }
                    },
                );

                // centre stage: reserves layout space over the world-space
                // heroine figures (`crate::menu::heroine`) — no content of
                // its own, so nothing renders here but the world behind it.
                body.spawn((
                    CentreStageRoot,
                    Node {
                        flex_grow: 1.0,
                        ..default()
                    },
                ));

                // panel mount point: a scrolling column (`menu::scroll`);
                // `panels::dispatch` fills it.
                scroll::column(
                    body,
                    Node {
                        width: Val::Px(360.0),
                        ..default()
                    },
                    BackgroundColor(theme::panel()),
                    ContextPanelRoot,
                    Node {
                        padding: UiRect::all(Val::Px(24.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        ..default()
                    },
                    |_| {},
                );
            });

            // footer
            root.spawn(Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::top(Val::Px(1.0)),
                ..default()
            })
            .insert(BorderColor::all(theme::line()))
            .with_children(|footer| {
                footer.spawn((
                    Text::new(loc.text("shell.motto")),
                    TextFont {
                        font: regular.clone(),
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(theme::muted()),
                ));
            });
        });
}

pub fn despawn_shell(mut commands: Commands, q: Query<Entity, With<MenuShellRoot>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}
