// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Player preferences (the accessibility toggles) — engine-neutral, like
//! `session` and `save`, so the headless build can test the round trip and
//! the scale rules without Bevy.
//!
//! The file is `chronicles-of-slavia-settings.toml`, beside the save file
//! (same deliberate v1 location, see `save::data_dir`). It is separate from
//! the save because preferences belong to the player, not to the chronicle:
//! starting a new chronicle must not reset them.

use crate::locale::Lang;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fs, io};

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct Prefs {
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub large_text: bool,
    pub captions: bool,
    /// The interface language (ADR-0011). A tag this build does not ship
    /// reads as English rather than discarding the rest of the file.
    pub language: Lang,
}

/// Motion factor under reduced motion. Decorative animation (mist, fireflies,
/// the Rift pulse, walking bounce and breathing) is scaled by this; movement
/// the player commands is never slowed.
pub const REDUCED_MOTION_SCALE: f32 = 0.25;
/// Font-size factor under large text.
pub const LARGE_TEXT_SCALE: f32 = 1.3;
/// Luminance below which high contrast renders text black rather than white.
pub const CONTRAST_DARK_LINE: f32 = 0.25;

impl Prefs {
    pub fn motion_scale(self) -> f32 {
        if self.reduced_motion {
            REDUCED_MOTION_SCALE
        } else {
            1.0
        }
    }

    pub fn text_scale(self) -> f32 {
        if self.large_text {
            LARGE_TEXT_SCALE
        } else {
            1.0
        }
    }
}

/// High contrast maps every text colour to pure white or pure black by its
/// relative luminance (sRGB, Rec. 709 weights, inputs in 0..=1). The whole
/// interface is light text on the night palette, so the line sits low: only
/// text that is already dark (set on a gold button, say) goes to black;
/// cream, gold, muted and faint all go to white. Returns the grey level.
pub fn contrast_level(r: f32, g: f32, b: f32) -> f32 {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if lum >= CONTRAST_DARK_LINE {
        1.0
    } else {
        0.0
    }
}

fn path() -> PathBuf {
    crate::save::data_dir().join("chronicles-of-slavia-settings.toml")
}

/// Missing or unreadable file means defaults: a broken settings file must
/// never stop the game from starting.
pub fn read() -> Prefs {
    read_from(&path())
}

pub fn write(prefs: &Prefs) -> io::Result<()> {
    write_to(&path(), prefs)
}

fn read_from(p: &std::path::Path) -> Prefs {
    fs::read_to_string(p)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_to(p: &std::path::Path, prefs: &Prefs) -> io::Result<()> {
    let text = toml::to_string(prefs).map_err(io::Error::other)?;
    fs::write(p, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let p = Prefs {
            reduced_motion: true,
            high_contrast: false,
            large_text: true,
            captions: true,
            language: Lang::Uk,
        };
        let text = toml::to_string(&p).unwrap();
        assert!(text.contains("language = \"uk\""), "{text}");
        let back: Prefs = toml::from_str(&text).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn missing_fields_default_to_off() {
        let back: Prefs = toml::from_str("captions = true\n").unwrap();
        assert_eq!(
            back,
            Prefs {
                captions: true,
                ..Prefs::default()
            }
        );
    }

    #[test]
    fn unreadable_file_means_defaults() {
        let dir = std::env::temp_dir().join(format!("slavia-prefs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.toml");
        assert_eq!(read_from(&p), Prefs::default());
        fs::write(&p, "this is not toml = = =").unwrap();
        assert_eq!(read_from(&p), Prefs::default());
        let want = Prefs {
            high_contrast: true,
            ..Prefs::default()
        };
        write_to(&p, &want).unwrap();
        assert_eq!(read_from(&p), want);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn scales_follow_the_toggles() {
        let off = Prefs::default();
        assert_eq!(off.motion_scale(), 1.0);
        assert_eq!(off.text_scale(), 1.0);
        let on = Prefs {
            reduced_motion: true,
            large_text: true,
            ..Prefs::default()
        };
        assert_eq!(on.motion_scale(), REDUCED_MOTION_SCALE);
        assert_eq!(on.text_scale(), LARGE_TEXT_SCALE);
        assert!(on.motion_scale() < 1.0 && on.text_scale() > 1.0);
    }

    #[test]
    fn contrast_keeps_light_text_light_and_dark_text_dark() {
        // theme::ink (cream) and theme::gold stay on the light side
        assert_eq!(contrast_level(0.96, 0.94, 0.89), 1.0);
        assert_eq!(contrast_level(0.89, 0.74, 0.45), 1.0);
        // theme::faint (0x88,0x7c,0x78), mid-grey on a dark panel, must go
        // to white, not black, or it would vanish
        assert_eq!(contrast_level(0.53, 0.49, 0.47), 1.0);
        // only genuinely dark text (night on gold) goes to black
        assert_eq!(contrast_level(0.07, 0.06, 0.11), 0.0);
    }
}
