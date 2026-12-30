// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The startup interface — a real, working implementation of the mock-up at
//! `docs/design/chronicles-landing-page.html` (documented in `docs/design/
//! 20-startup-interface-mockup.md`), as a genuine Bevy in-game menu rather
//! than a second (Elixir/web) tech stack, since it needs to read real save
//! state and hand off directly into actual gameplay.
//!
//! "Continue the Chronicle" reads a real save, written by `crate::render`'s
//! `teardown`/`announce_progress` — see `panels::continue_chronicle`.
//!
//! Structure: [`opening`] (title card) -> [`shell`] (nav + [`panels`]) ->
//! [`crate::render::ZoneAPlugin`]'s `AppState::Playing`, driven entirely by
//! `crate::state::AppState` — this plugin never touches `render.rs` directly.

pub mod a11y;
mod background;
pub mod fonts;
mod heroine;
pub mod map;
pub mod nav;
mod opening;
mod panels;
pub mod scroll;
mod shell;
pub mod theme;

use crate::locale::{Lang, Locale};
use crate::save::SaveData;
use crate::state::AppState;
use bevy::prelude::*;
pub use heroine::BondFocus;
use nav::{CurrentPanel, UiSettings};

/// The live table of player-facing text (ADR-0011), for the language in
/// [`UiSettings`]. Replaced by [`apply_language`] when that changes; every
/// spawn site reads its words from here.
#[derive(Resource, Clone)]
pub struct UiLocale(pub Locale);

impl std::ops::Deref for UiLocale {
    type Target = Locale;
    fn deref(&self) -> &Locale {
        &self.0
    }
}

fn load_locale(lang: Lang) -> Locale {
    Locale::load(lang).unwrap_or_else(|e| {
        eprintln!("(locale {}: {e}; falling back to English)", lang.tag());
        Locale::source()
    })
}

/// Raised by [`apply_language`] when the table is swapped, consumed by the
/// shell respawn. A flag rather than `resource_changed::<UiLocale>`, which
/// also reads as "changed" the first time a system sees the resource and
/// would tear the freshly spawned shell down on entering the menu.
#[derive(Resource, Default)]
struct RebuildShell(bool);

/// Swaps the table when the chosen language changes. Only a real change
/// touches the resource, so nothing rebuilds on an unrelated toggle.
fn apply_language(
    settings: Res<UiSettings>,
    mut locale: ResMut<UiLocale>,
    mut rebuild: ResMut<RebuildShell>,
) {
    if settings.language != locale.lang() {
        locale.0 = load_locale(settings.language);
        rebuild.0 = true;
    }
}

fn shell_needs_rebuild(flag: Res<RebuildShell>) -> bool {
    flag.0
}

fn shell_rebuilt(mut flag: ResMut<RebuildShell>) {
    flag.0 = false;
}

/// The last save on disk, read once at startup and refreshed by
/// `render::teardown` every time gameplay is left. `None` means no save
/// exists yet — "Continue the Chronicle" stays disabled.
#[derive(Resource)]
pub struct SaveSlot(pub Option<SaveData>);

/// Which session `render::setup` should build on the next
/// `OnEnter(AppState::Playing)` — set by whichever menu button makes the
/// transition into gameplay.
#[derive(Resource, Default, Clone, PartialEq, Eq)]
pub enum LaunchMode {
    #[default]
    New,
    Continue,
    /// A developer checkpoint by id (ADR-0012); the session is replayed to
    /// it and the player's save is left alone.
    Checkpoint(String),
}

/// A checkpoint named on the command line (`--checkpoint <id>`), to start
/// in straight away. `main.rs` inserts it; only a `dev` build parses it.
#[derive(Resource, Default)]
pub struct ReviewLaunch(pub Option<String>);

/// Skip the title card and the shell when a checkpoint was asked for.
fn launch_review(
    review: Res<ReviewLaunch>,
    mut launch: ResMut<LaunchMode>,
    mut next: ResMut<NextState<AppState>>,
) {
    if let Some(id) = &review.0 {
        *launch = LaunchMode::Checkpoint(id.clone());
        next.set(AppState::Playing);
    }
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        // Loaded synchronously here, not as a `Startup` system — see
        // `fonts::load`'s doc comment for why.
        let font = {
            let assets = app.world().resource::<AssetServer>();
            fonts::load(assets)
        };
        let map = {
            let assets = app.world().resource::<AssetServer>().clone();
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            map::load(&mut images, &assets)
        };
        let prefs = crate::prefs::read();
        app.insert_resource(font)
            .insert_resource(map)
            .insert_resource(SaveSlot(crate::save::read()))
            .init_resource::<LaunchMode>()
            .init_resource::<ReviewLaunch>()
            .add_systems(Startup, launch_review)
            .init_resource::<CurrentPanel>()
            .insert_resource(UiLocale(load_locale(prefs.language)))
            .init_resource::<RebuildShell>()
            .insert_resource(UiSettings(prefs))
            .init_resource::<BondFocus>()
            .add_systems(
                OnEnter(AppState::Opening),
                (
                    background::spawn.run_if(background::absent),
                    opening::spawn_opening,
                ),
            )
            .add_systems(OnExit(AppState::Opening), opening::despawn_opening)
            .add_systems(
                Update,
                opening::enter_button.run_if(in_state(AppState::Opening)),
            )
            .add_systems(
                OnEnter(AppState::MenuShell),
                (
                    background::spawn.run_if(background::absent),
                    heroine::spawn.run_if(heroine::absent),
                    shell::spawn_shell,
                ),
            )
            .add_systems(
                OnExit(AppState::MenuShell),
                (background::despawn, heroine::despawn, shell::despawn_shell),
            )
            .add_systems(
                Update,
                (
                    nav::nav_click,
                    nav::nav_highlight,
                    nav::keyboard_shortcuts,
                    panels::dispatch,
                    panels::settings::toggle_click,
                    panels::settings::language_click,
                    panels::begin_chronicle,
                    panels::continue_chronicle,
                    panels::review::start_checkpoint,
                    scroll::reset,
                    scroll::wheel,
                    scroll::keys,
                    scroll::draw_thumb,
                )
                    .chain()
                    .run_if(in_state(AppState::MenuShell)),
            )
            // A new language means new words everywhere: the shell is
            // respawned (which also re-fills the current panel) in the
            // frame after the table was swapped.
            .add_systems(
                Update,
                (shell::despawn_shell, shell::spawn_shell, shell_rebuilt)
                    .chain()
                    .run_if(in_state(AppState::MenuShell).and(shell_needs_rebuild)),
            )
            .add_systems(
                Update,
                (
                    background::animate_rift,
                    background::animate_birds,
                    background::animate_mist,
                    background::animate_fireflies,
                    heroine::apply_focus,
                )
                    .run_if(not(in_state(AppState::Playing))),
            )
            // Not state-gated: text size and contrast apply to gameplay's
            // caption bar as much as to the menu, and a change made on the
            // Settings panel must reach disk whatever screen is showing.
            .add_systems(
                Update,
                (
                    apply_language.run_if(resource_changed::<UiSettings>),
                    a11y::apply_text,
                    a11y::apply_backgrounds,
                    a11y::persist.run_if(resource_changed::<UiSettings>),
                ),
            );
    }
}
