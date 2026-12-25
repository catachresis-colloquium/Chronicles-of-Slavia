// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Save/load — a TOML snapshot of everything [`crate::session::Session`]
//! needs to resume exactly where a play session left off. Engine-agnostic
//! (no Bevy types), like `session.rs` itself.

use crate::session::{Beats, Mood};
use serde::{Deserialize, Serialize};
use slavia_core::{Event, Observation};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::{fs, io};

/// Read old scalar A1 saves as well as room-aware snapshots. New saves always
/// write the room form; a legacy scalar is migrated to the SGS's first room.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SavedPosition {
    Room(slavia_core::room::Position),
    Legacy(f32),
}

/// Everything needed to reconstruct a [`crate::session::Session`]. Does not
/// save `Spec` — it's reconstructed fresh from `zone_a()` on every load, the
/// same as a new session does.
#[derive(Serialize, Deserialize)]
pub struct SaveData {
    pub active_id: String,
    pub rift_active: bool,
    pub bridge_stable: bool,
    pub crossed: bool,
    /// The core's event log, in order. On restore the world is rebuilt by
    /// replaying it (ADR-0005: checkpoints are replay, never snapshots) and
    /// the three flags above are checked against the result. Saves from
    /// before the log have none and fall back to the flags.
    #[serde(default)]
    pub events: Vec<Event>,
    /// Who witnessed which event, and how; the journal is folded from the
    /// two lists on load, never stored.
    #[serde(default)]
    pub observations: Vec<Observation>,
    /// The grove birds' mood, kept as its own field so saves from before the
    /// mood table still load; `moods` is the whole table.
    #[serde(default = "Mood::neutral")]
    pub birds: Mood,
    #[serde(default)]
    pub moods: BTreeMap<String, Mood>,
    pub beats: Beats,
    pub pos: HashMap<String, SavedPosition>,
    pub revealed: Vec<bool>,
    /// A human-readable line describing where this save left off (e.g.
    /// "Anya, at the grove"), computed once at save time so the menu never
    /// needs its own beat-lookup logic to describe a save.
    pub summary: String,
}

/// Where the save file lives: next to the running executable, falling back
/// to the current directory. A proper OS-appropriate save directory (e.g.
/// via a `dirs`-style crate) is the correct long-term answer but isn't
/// worth a new dependency yet — deliberate v1 simplification.
pub(crate) fn data_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default()
}

fn save_path() -> PathBuf {
    data_dir().join("chronicles-of-slavia-save.toml")
}

pub fn write(data: &SaveData) -> io::Result<()> {
    let text = toml::to_string(data).map_err(io::Error::other)?;
    fs::write(save_path(), text)
}

/// Reads back the last save, if any. A missing file and an unparseable one
/// are both treated as "no save" — not worth distinguishing yet.
pub fn read() -> Option<SaveData> {
    let text = fs::read_to_string(save_path()).ok()?;
    let data = toml::from_str(&text).ok()?;
    if let Err(error) = crate::session::Session::try_restore(&data) {
        eprintln!("Cannot continue from this save: {error}");
        return None;
    }
    Some(data)
}
