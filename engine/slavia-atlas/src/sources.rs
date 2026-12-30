// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The sources the tool may fetch. Each is pinned to a release so that the
//! bytes behind a hash can be fetched again; `docs/legal/ATLAS-SOURCES.adoc`
//! is the human-readable twin and must agree.

pub struct Source {
    /// The layer it feeds (ADR-0015's fixed set).
    pub layer: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub licence: &'static str,
    pub attribution: &'static str,
}

pub const NE: &str =
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/";
const NE_LICENCE: &str = "Public domain (Natural Earth, naturalearthdata.com)";
const NE_ATTRIBUTION: &str = "Made with Natural Earth.";

pub const NATURAL_EARTH_VERSION: &str = "v5.1.2";

pub const SOURCES: &[Source] = &[
    // First is lowest: land is a fill under everything else.
    Source {
        layer: "land",
        file: "ne_10m_land.geojson",
        url: concat_url!("ne_10m_land.geojson"),
        licence: NE_LICENCE,
        attribution: NE_ATTRIBUTION,
    },
    Source {
        layer: "coast",
        file: "ne_10m_coastline.geojson",
        url: concat_url!("ne_10m_coastline.geojson"),
        licence: NE_LICENCE,
        attribution: NE_ATTRIBUTION,
    },
    Source {
        layer: "water",
        file: "ne_10m_rivers_lake_centerlines.geojson",
        url: concat_url!("ne_10m_rivers_lake_centerlines.geojson"),
        licence: NE_LICENCE,
        attribution: NE_ATTRIBUTION,
    },
    Source {
        layer: "borders",
        file: "ne_10m_admin_0_boundary_lines_land.geojson",
        url: concat_url!("ne_10m_admin_0_boundary_lines_land.geojson"),
        licence: NE_LICENCE,
        attribution: NE_ATTRIBUTION,
    },
    Source {
        layer: "lakes",
        file: "ne_10m_lakes.geojson",
        url: concat_url!("ne_10m_lakes.geojson"),
        licence: NE_LICENCE,
        attribution: NE_ATTRIBUTION,
    },
];

macro_rules! concat_url {
    ($f:literal) => {
        concat!(
            "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/",
            $f
        )
    };
}
use concat_url;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_is_pinned_to_the_release_and_feeds_one_layer() {
        for s in SOURCES {
            assert!(s.url.starts_with(NE), "{}", s.url);
            assert!(s.url.contains(NATURAL_EARTH_VERSION));
            assert!(s.url.ends_with(s.file));
        }
        let mut layers: Vec<&str> = SOURCES.iter().map(|s| s.layer).collect();
        layers.sort_unstable();
        layers.dedup();
        assert_eq!(layers.len(), SOURCES.len());
    }
}
