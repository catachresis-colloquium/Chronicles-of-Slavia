// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! `slavia-atlas [--offline] [--out DIR] [--cache DIR]`
//!
//! Fetches the sources (or reads them from the cache with `--offline`),
//! clips them to the SGS frame, and writes into DIR:
//!   layers.toml            the map's lines, one layer per source
//!   sources/<file>         the frame-clipped upstream, vendored
//!   chronicle-i.svg        the picture
//!   heights.toml, heights.bin   the frame's elevation grid (Terrarium)
//!   manifest.toml          what was fetched and written, with hashes
//! Fails loudly on any source that cannot be fetched or parsed.

use slavia_atlas::manifest::{
    sha256_hex, utc_date, Manifest, OutputRecord, SourceRecord, TerrainRecord, TileRecord,
};
use slavia_atlas::sources::{NATURAL_EARTH_VERSION, SOURCES};
use slavia_atlas::terrain::{self, HeightGrid, Mosaic, TileRange};
use slavia_atlas::{build_layer, clip_features, geojson, svg, tolerance_deg, Layer, Layers};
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

    // Heights: the Terrarium tiles under the frame, cached by tile.
    let range = TileRange::covering(&b);
    let tile_dir = cache.join(format!("terrarium/{}", terrain::ZOOM));
    fs::create_dir_all(&tile_dir).map_err(|e| e.to_string())?;
    let mut mosaic = Mosaic::new(range);
    let mut tiles = Vec::with_capacity(range.count());
    for (x, y) in range.iter() {
        let path = tile_dir.join(format!("{x}_{y}.png"));
        let url = terrain::tile_url(terrain::ZOOM, x, y);
        let bytes = if path.is_file() {
            fs::read(&path).map_err(|e| e.to_string())?
        } else if offline {
            return Err(format!("offline and tile {x}/{y} is not in the cache"));
        } else {
            let bytes = fetch(&url)?;
            fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            bytes
        };
        let heights = terrain::decode_tile(&bytes).map_err(|e| format!("tile {x}/{y}: {e}"))?;
        mosaic.insert(x, y, heights);
        tiles.push(TileRecord {
            x,
            y,
            sha256: sha256_hex(&bytes),
            bytes: bytes.len() as u64,
        });
    }
    let grid = HeightGrid::resample(&mosaic, &b, terrain::GRID_WIDTH)?;
    let (lo, hi) = grid
        .data
        .iter()
        .fold((i16::MAX, i16::MIN), |(lo, hi), h| (lo.min(*h), hi.max(*h)));
    eprintln!(
        "heights  {} tiles at zoom {}, grid {}x{}, {lo}..{hi} m",
        tiles.len(),
        terrain::ZOOM,
        grid.width,
        grid.height
    );
    outputs.push(write(
        &out,
        "heights.toml",
        grid.meta_toml(&atlas.frame).as_bytes(),
    )?);
    outputs.push(write(&out, "heights.bin", &grid.encode())?);

    // Contours at the SGS's tiers, a layer under the hydrography.
    let contours = grid.contours(&atlas.contours_m, tol);
    eprintln!(
        "contours {} tiers {:?}, {:5} lines",
        atlas.contours_m.len(),
        atlas.contours_m,
        contours.lines.len()
    );
    let land_at = layers
        .iter()
        .position(|l| l.id == "land")
        .map_or(0, |i| i + 1);
    layers.insert(land_at, contours);

    let layers_toml = toml::to_string(&Layers {
        frame: atlas.frame.clone(),
        bounds: [b.west, b.east, b.south, b.north],
        layer: layers.clone(),
    })
    .map_err(|e| e.to_string())?;
    outputs.push(write(&out, "layers.toml", layers_toml.as_bytes())?);
    outputs.push(write(
        &out,
        "lines.bin",
        &slavia_core::atlas::encode_points(&layers),
    )?);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let fetched = utc_date(now);
    let terrain_record = TerrainRecord {
        url_template: terrain::TERRARIUM_URL.into(),
        registry: terrain::REGISTRY_URL.into(),
        zoom: terrain::ZOOM,
        tiles_x: [range.x0, range.x1],
        tiles_y: [range.y0, range.y1],
        tile_count: tiles.len(),
        licence: terrain::LICENCE.into(),
        citation: format!(
            "Terrain Tiles was accessed on {fetched} from {}.",
            terrain::REGISTRY_URL
        ),
        grid_width: grid.width,
        grid_height: grid.height,
        tiles,
    };

    let caption = format!(
        "Chronicle I frame. Lines: Natural Earth {NATURAL_EARTH_VERSION} (public domain). Heights: Terrain Tiles on AWS Open Data (not drawn in this SVG)."
    );
    outputs.push(write(
        &out,
        "chronicle-i.svg",
        svg::render(&b, &layers, &caption).as_bytes(),
    )?);

    let manifest = Manifest {
        tool: format!("slavia-atlas {}", env!("CARGO_PKG_VERSION")),
        adr: "ADR-0015".into(),
        fetched,
        frame: atlas.frame.clone(),
        bounds: [b.west, b.east, b.south, b.north],
        tolerance_deg: tol,
        border_point_of_view: slavia_atlas::BORDER_POINT_OF_VIEW.into(),
        sources,
        terrain: Some(terrain_record),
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

/// One GET, with three retries on a transport error (a reset connection
/// mid-tile is ordinary on a hundred small fetches); an HTTP error is
/// final, since a missing tile will stay missing.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for attempt in 0..4 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(500 * (1 << attempt)));
            eprintln!("retrying {url} ({attempt})");
        }
        match fetch_once(url) {
            Ok(bytes) => return Ok(bytes),
            Err((transient, msg)) if transient => last = msg,
            Err((_, msg)) => return Err(msg),
        }
    }
    Err(last)
}

fn fetch_once(url: &str) -> Result<Vec<u8>, (bool, String)> {
    let mut resp = ureq::get(url).call().map_err(|e| {
        let transient = !matches!(e, ureq::Error::StatusCode(_));
        (transient, format!("GET {url}: {e}"))
    })?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut resp.body_mut().with_config().limit(64 << 20).reader(),
        &mut bytes,
    )
    .map_err(|e| (true, format!("GET {url}: {e}")))?;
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
