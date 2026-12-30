// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! `slavia-atlas [--offline] [--out DIR] [--cache DIR]`
//!
//! Fetches the sources (or reads them from the cache with `--offline`),
//! clips them to the SGS frame, and writes into DIR:
//!   layers.toml            the map's lines, one layer per source
//!   sources/<file>         the frame-clipped upstream, vendored
//!   chronicle-i.svg        the picture
//!   manifest.toml          what was fetched and written, with hashes
//! Fails loudly on any source that cannot be fetched or parsed.

use slavia_atlas::manifest::{sha256_hex, utc_date, Manifest, OutputRecord, SourceRecord};
use slavia_atlas::sources::{NATURAL_EARTH_VERSION, SOURCES};
use slavia_atlas::{build_layer, clip_features, geojson, svg, tolerance_deg, Layer};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("slavia-atlas: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut offline = false;
    let mut out = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../slavia-core/data/atlas"
    ));
    let mut cache = std::env::var_os("SLAVIA_ATLAS_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME").unwrap_or_default();
            Path::new(&home).join(".cache/slavia-atlas")
        });
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--offline" => offline = true,
            "--out" => out = PathBuf::from(args.next().ok_or("--out needs a directory")?),
            "--cache" => cache = PathBuf::from(args.next().ok_or("--cache needs a directory")?),
            other => return Err(format!("unknown argument {other}")),
        }
    }

    let spec = slavia_core::zone_a();
    let atlas = spec.atlas.ok_or("zone-a.sgs.toml has no [atlas] section")?;
    if !atlas.bounds.is_sane() {
        return Err("the SGS frame is not a sane box".into());
    }
    let b = atlas.bounds;
    let tol = tolerance_deg(&b);
    eprintln!(
        "frame {} ({} {} {} {}), tolerance {tol:.5} deg",
        atlas.frame, b.west, b.east, b.south, b.north
    );

    fs::create_dir_all(&cache).map_err(|e| format!("cache {}: {e}", cache.display()))?;
    fs::create_dir_all(out.join("sources")).map_err(|e| format!("out {}: {e}", out.display()))?;

    let mut layers: Vec<Layer> = Vec::new();
    let mut sources = Vec::new();
    let mut outputs = Vec::new();
    for s in SOURCES {
        let path = cache.join(s.file);
        let bytes = if path.is_file() {
            fs::read(&path).map_err(|e| e.to_string())?
        } else if offline {
            return Err(format!("offline and {} is not in the cache", s.file));
        } else {
            eprintln!("fetching {}", s.url);
            let bytes = fetch(s.url)?;
            fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            bytes
        };
        let text = std::str::from_utf8(&bytes).map_err(|_| format!("{} is not UTF-8", s.file))?;
        let feats = geojson::parse(text).map_err(|e| format!("{}: {e}", s.file))?;
        let clipped = clip_features(&feats, &b);
        let layer = build_layer(s.layer, &feats, &b, tol);
        eprintln!(
            "{:8} {:6} features, {:4} in frame, {:5} lines",
            s.layer,
            feats.len(),
            clipped.len(),
            layer.lines.len()
        );
        sources.push(SourceRecord {
            layer: s.layer.into(),
            url: s.url.into(),
            version: NATURAL_EARTH_VERSION.into(),
            licence: s.licence.into(),
            attribution: s.attribution.into(),
            sha256: sha256_hex(&bytes),
            bytes: bytes.len() as u64,
            features_in: feats.len(),
            features_in_frame: clipped.len(),
        });
        let rel = format!("sources/{}", s.file);
        outputs.push(write(&out, &rel, geojson::render(&clipped).as_bytes())?);
        layers.push(layer);
    }

    #[derive(serde::Serialize)]
    struct Layers<'a> {
        frame: &'a str,
        bounds: [f64; 4],
        layer: &'a [Layer],
    }
    let layers_toml = toml::to_string(&Layers {
        frame: &atlas.frame,
        bounds: [b.west, b.east, b.south, b.north],
        layer: &layers,
    })
    .map_err(|e| e.to_string())?;
    outputs.push(write(&out, "layers.toml", layers_toml.as_bytes())?);

    let caption = format!(
        "Chronicle I frame. Lines: Natural Earth {NATURAL_EARTH_VERSION} (public domain). Relief: not yet."
    );
    outputs.push(write(
        &out,
        "chronicle-i.svg",
        svg::render(&b, &layers, &caption).as_bytes(),
    )?);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let manifest = Manifest {
        tool: format!("slavia-atlas {}", env!("CARGO_PKG_VERSION")),
        adr: "ADR-0015".into(),
        fetched: utc_date(now),
        frame: atlas.frame.clone(),
        bounds: [b.west, b.east, b.south, b.north],
        tolerance_deg: tol,
        border_point_of_view: slavia_atlas::BORDER_POINT_OF_VIEW.into(),
        sources,
        outputs,
    };
    let text = format!(
        "# Written by slavia-atlas (ADR-0015). Do not edit: regenerate.\n# Human-readable twin: docs/legal/ATLAS-SOURCES.adoc\n\n{}",
        toml::to_string(&manifest).map_err(|e| e.to_string())?
    );
    fs::write(out.join("manifest.toml"), text).map_err(|e| e.to_string())?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let mut resp = ureq::get(url)
        .call()
        .map_err(|e| format!("GET {url}: {e}"))?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut resp.body_mut().with_config().limit(64 << 20).reader(),
        &mut bytes,
    )
    .map_err(|e| format!("GET {url}: {e}"))?;
    Ok(bytes)
}

fn write(out: &Path, rel: &str, bytes: &[u8]) -> Result<OutputRecord, String> {
    fs::write(out.join(rel), bytes).map_err(|e| format!("{rel}: {e}"))?;
    Ok(OutputRecord {
        path: rel.into(),
        sha256: sha256_hex(bytes),
        bytes: bytes.len() as u64,
    })
}
