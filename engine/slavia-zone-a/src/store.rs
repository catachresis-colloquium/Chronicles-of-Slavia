// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Where the save and the settings live (ADR-0013). Both are TOML text;
//! this module only decides where that text is kept.
//!
//! Native: two files beside the executable (the deliberate v1 location).
//! Web: the page's URL fragment, `#save=…&settings=…`, each value the TOML
//! in URL-safe base64. A run is then a link: copy the address bar and the
//! chronicle travels with it, and nothing is written to the device. The
//! fragment never reaches the server, and the page never adds a history
//! entry for it. The cost is that the event log grows the URL; Zone A's
//! complete log is a few kilobytes, well inside what browsers carry.

use std::io;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Save,
    Settings,
}

impl Slot {
    /// The fragment key on the web and the file name on the desktop.
    fn key(self) -> &'static str {
        match self {
            Slot::Save => "save",
            Slot::Settings => "settings",
        }
    }
}

/// The text kept in `slot`, if any. Absent and unreadable are the same
/// answer: a broken store must never stop the game from starting.
pub fn read(slot: Slot) -> Option<String> {
    backend::read(slot)
}

pub fn write(slot: Slot, text: &str) -> io::Result<()> {
    backend::write(slot, text)
}

/// The fragment grammar, pure so the headless build proves it: `key=value`
/// pairs joined by `&`, values base64url without padding. Unknown pairs are
/// kept as they are, so a key this build does not know survives a write.
pub mod fragment {
    /// The value under `key` in `fragment` (with or without its leading
    /// `#`), decoded. A value that is not base64url reads as absent.
    pub fn get(fragment: &str, key: &str) -> Option<String> {
        pairs(fragment)
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| decode(v))
            .and_then(|bytes| String::from_utf8(bytes).ok())
    }

    /// `fragment` with `key` set to `text`, other pairs untouched, no `#`.
    pub fn set(fragment: &str, key: &str, text: &str) -> String {
        let encoded = encode(text.as_bytes());
        let mut out: Vec<String> = Vec::new();
        let mut placed = false;
        for (k, v) in pairs(fragment) {
            if k == key {
                out.push(format!("{key}={encoded}"));
                placed = true;
            } else {
                out.push(format!("{k}={v}"));
            }
        }
        if !placed {
            out.push(format!("{key}={encoded}"));
        }
        out.join("&")
    }

    fn pairs(fragment: &str) -> impl Iterator<Item = (&str, &str)> {
        fragment
            .trim_start_matches('#')
            .split('&')
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.split_once('='))
    }

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    /// RFC 4648 §5 base64url, unpadded: no `+`, `/` or `=`, so the value
    /// needs no escaping in a fragment.
    pub fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
            let count = chunk.len() + 1;
            for i in 0..count {
                let index = (n >> (18 - 6 * i)) & 63;
                out.push(ALPHABET[index as usize] as char);
            }
        }
        out
    }

    pub fn decode(text: &str) -> Option<Vec<u8>> {
        if text.len() % 4 == 1 {
            return None;
        }
        let mut out = Vec::with_capacity(text.len() * 3 / 4);
        for chunk in text.as_bytes().chunks(4) {
            let mut n = 0u32;
            for (i, c) in chunk.iter().enumerate() {
                let v = ALPHABET.iter().position(|a| a == c)? as u32;
                n |= v << (18 - 6 * i);
            }
            for i in 0..chunk.len() - 1 {
                out.push(((n >> (16 - 8 * i)) & 255) as u8);
            }
        }
        Some(out)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod backend {
    use super::Slot;
    use std::path::PathBuf;
    use std::{fs, io};

    /// Next to the running executable, falling back to the current
    /// directory. An OS-appropriate data directory (via a `dirs`-style
    /// crate) is the long-term answer; not worth a dependency yet.
    fn data_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default()
    }

    fn path(slot: Slot) -> PathBuf {
        data_dir().join(format!("chronicles-of-slavia-{}.toml", slot.key()))
    }

    pub fn read(slot: Slot) -> Option<String> {
        fs::read_to_string(path(slot)).ok()
    }

    pub fn write(slot: Slot, text: &str) -> io::Result<()> {
        fs::write(path(slot), text)
    }
}

#[cfg(target_arch = "wasm32")]
mod backend {
    use super::{fragment, Slot};
    use std::io;

    fn location() -> io::Result<web_sys::Location> {
        web_sys::window()
            .map(|w| w.location())
            .ok_or_else(|| io::Error::other("no window"))
    }

    pub fn read(slot: Slot) -> Option<String> {
        let hash = location().ok()?.hash().ok()?;
        fragment::get(&hash, slot.key())
    }

    /// Rewrites the fragment in place: `replaceState`, not `location.hash`,
    /// so a save never adds a history entry and the page never scrolls.
    pub fn write(slot: Slot, text: &str) -> io::Result<()> {
        let window = web_sys::window().ok_or_else(|| io::Error::other("no window"))?;
        let location = window.location();
        let hash = location.hash().map_err(|_| io::Error::other("no hash"))?;
        let next = fragment::set(&hash, slot.key(), text);
        let url = format!("#{next}");
        window
            .history()
            .map_err(|_| io::Error::other("no history"))?
            .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url))
            .map_err(|_| io::Error::other("replaceState refused"))
    }
}

#[cfg(test)]
mod tests {
    use super::fragment::{decode, encode, get, set};

    #[test]
    fn base64url_round_trips_every_length_and_byte() {
        for len in 0..40 {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let text = encode(&bytes);
            assert!(
                text.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
                "{text}"
            );
            assert_eq!(
                decode(&text).as_deref(),
                Some(bytes.as_slice()),
                "len {len}"
            );
        }
        assert_eq!(encode(b"Anya"), "QW55YQ");
        assert_eq!(encode(&[0xfb, 0xff]), "-_8");
        assert_eq!(
            decode("QW55YQ=="),
            None,
            "padding is not part of the grammar"
        );
        assert_eq!(decode("Q"), None, "a lone sextet is not a byte");
    }

    #[test]
    fn the_fragment_keeps_two_slots_and_a_stranger_apart() {
        let f = set("", "save", "active_id = \"anya\"\n");
        let f = set(&format!("#{f}&other=zzz"), "settings", "captions = true\n");
        assert_eq!(get(&f, "save").as_deref(), Some("active_id = \"anya\"\n"));
        assert_eq!(get(&f, "settings").as_deref(), Some("captions = true\n"));
        assert_eq!(
            f.matches("other=zzz").count(),
            1,
            "unknown pairs survive: {f}"
        );
        let f = set(&f, "save", "active_id = \"donna\"\n");
        assert_eq!(get(&f, "save").as_deref(), Some("active_id = \"donna\"\n"));
        assert_eq!(
            f.matches("save=").count(),
            1,
            "a slot is rewritten, not appended: {f}"
        );
        assert_eq!(get(&f, "journal"), None);
        assert_eq!(get("#save=not*base64", "save"), None);
        assert_eq!(get("", "save"), None);
    }
}
