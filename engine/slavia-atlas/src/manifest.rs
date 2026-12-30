// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The manifest: what was fetched, from where, with which hash, and what
//! was written. An output without a manifest entry, or one whose hash has
//! drifted, is the hole ADR-0015 refuses.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub tool: String,
    pub adr: String,
    /// UTC date of the fetch, YYYY-MM-DD. The one field that is not
    /// reproducible; everything else is a function of the sources.
    pub fetched: String,
    pub frame: String,
    pub bounds: [f64; 4],
    pub tolerance_deg: f64,
    /// Natural Earth point-of-view column applied to the borders.
    pub border_point_of_view: String,
    pub sources: Vec<SourceRecord>,
    /// The elevation tiles behind `heights.bin`, when fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<TerrainRecord>,
    pub outputs: Vec<OutputRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerrainRecord {
    pub url_template: String,
    pub registry: String,
    pub zoom: u32,
    pub tiles_x: [u32; 2],
    pub tiles_y: [u32; 2],
    pub tile_count: usize,
    pub licence: String,
    /// The registry's own citation line, with the fetch date filled in.
    pub citation: String,
    pub grid_width: usize,
    pub grid_height: usize,
    pub tiles: Vec<TileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TileRecord {
    pub x: u32,
    pub y: u32,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceRecord {
    pub layer: String,
    pub url: String,
    pub version: String,
    pub licence: String,
    pub attribution: String,
    pub sha256: String,
    pub bytes: u64,
    pub features_in: usize,
    pub features_in_frame: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OutputRecord {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Today's UTC date without a calendar crate: civil-from-days
/// (Howard Hinnant's algorithm).
pub fn utc_date(secs_since_epoch: u64) -> String {
    let days = (secs_since_epoch / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_is_right_at_the_epoch_and_at_a_leap_day() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_798_588_800), "2026-12-30");
    }

    #[test]
    fn the_hash_is_sha256() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
