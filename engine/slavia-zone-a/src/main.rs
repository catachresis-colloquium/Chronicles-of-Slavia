// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Playable Zone A (milestone M1) — the Bevy renderer over `slavia-core`.
//!
//! Run it:            `cargo run -p slavia-zone-a`
//! Verify logic only: `cargo test -p slavia-zone-a --no-default-features`

// `Session` is the sole bridge between renderer and rules core, in both the
// headless build (below) and the M2 Bevy renderer (`render.rs`/`menu/`).
mod session;
mod view;
// Save/load — engine-agnostic like `session`, so it's available (if unused)
// in the headless build too, matching how `slavia-core` itself pulls in
// serde/toml unconditionally for its own SGS loader.
mod save;
// Player preferences (accessibility toggles) — engine-agnostic for the same
// reason, and tested headless.
mod prefs;
// Where the save and the settings are kept: files on the desktop, the URL
// fragment on the web (ADR-0013). Engine-neutral; the grammar is tested here.
mod store;
// Player-facing text by key (ADR-0011) — engine-agnostic, so the headless
// build proves every language's table is complete and in the font.
mod locale;
// Developer checkpoints (ADR-0005 replay, ADR-0012 gate) — engine-agnostic,
// so the headless build proves every beat is reachable by play.
mod checkpoint;

#[cfg(feature = "render")]
mod menu;
#[cfg(feature = "render")]
mod render;
#[cfg(feature = "render")]
mod state;

fn main() {
    #[cfg(feature = "render")]
    run();

    #[cfg(not(feature = "render"))]
    {
        // Built without the renderer (no Bevy). Prove the session still drives.
        let mut s = session::Session::new();
        println!("slavia-zone-a built headless (no `render` feature).");
        println!("Active girl: {}", s.active_name());
        let r = s.approach_birds();
        println!("Anya reaches out to the birds -> {r:?}");
    }
}

/// Builds the one `App` for the whole game. Owns the window and the single
/// persistent `Camera2d` — both the menu (`menu::MenuPlugin`) and real
/// gameplay (`render::ZoneAPlugin`) render through it, so it's spawned once
/// here rather than by either plugin, and survives every state transition.
#[cfg(feature = "render")]
/// `--checkpoint <id>`: start at a developer checkpoint (ADR-0012). Parsed
/// only in a `dev` build, and honoured only with SLAVIA_REVIEW set; any
/// other build or launch refuses it out loud rather than ignoring it.
fn review_launch() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let i = args.iter().position(|a| a == "--checkpoint")?;
    let id = args.get(i + 1).cloned().unwrap_or_default();
    if id.is_empty() {
        eprintln!("--checkpoint needs an id");
        std::process::exit(2);
    }
    if !cfg!(feature = "dev") {
        eprintln!("--checkpoint is only in a dev build (cargo run --features dev)");
        std::process::exit(2);
    }
    if !checkpoint::review_enabled() {
        eprintln!("--checkpoint needs SLAVIA_REVIEW set in the environment");
        std::process::exit(2);
    }
    Some(id)
}

#[cfg(feature = "render")]
fn run() {
    use bevy::prelude::*;
    use state::AppState;

    let review = review_launch();

    App::new()
        .insert_resource(menu::ReviewLaunch(review))
        .insert_resource(ClearColor(menu::theme::night()))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Chronicles of Slavia".into(),
                resolution: (1180_u32, 640_u32).into(),
                // On the web the page supplies the canvas (web/index.html).
                #[cfg(target_arch = "wasm32")]
                canvas: Some("#slavia".into()),
                #[cfg(target_arch = "wasm32")]
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .init_state::<AppState>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .add_plugins((menu::MenuPlugin, render::ZoneAPlugin))
        .run();
}
