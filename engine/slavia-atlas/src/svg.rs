// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The picture: the layers drawn as plain SVG so a person can look at the
//! frame before any renderer does. One `<g>` per layer, ids from ADR-0015.

use crate::geo::{Bounds, Projection};
use crate::{Layer, PICTURE_WIDTH_PX};
use std::fmt::Write;

const PAPER: &str = "#e7dcbd";
const SEA: &str = "#b9c9c8";
const INK: &str = "#2b2419";
const WATER: &str = "#4a7390";
const BORDER: &str = "#7a5a3a";

pub fn render(b: &Bounds, layers: &[Layer], caption: &str) -> String {
    let proj = Projection::new(*b, PICTURE_WIDTH_PX);
    let (w, h) = (PICTURE_WIDTH_PX, proj.height().round());
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
    );
    let _ = writeln!(s, r#"<title>{}</title>"#, escape(caption));
    // Sea under everything; land is painted over it.
    let _ = writeln!(s, r#"<rect width="{w}" height="{h}" fill="{SEA}"/>"#);
    for layer in layers {
        let _ = writeln!(s, r#"<g id="{}">"#, escape(&layer.id));
        for line in &layer.lines {
            let d = path(&proj, &line.pts, line.closed);
            let style = match layer.id.as_str() {
                "land" => format!(r#"fill="{PAPER}" fill-rule="evenodd" stroke="none""#),
                "lakes" => format!(r#"fill="{WATER}" fill-opacity="0.55" stroke="none""#),
                "contours" => format!(
                    r#"fill="none" stroke="{INK}" stroke-width="0.6" stroke-opacity="0.45" stroke-linejoin="round""#
                ),
                "water" => {
                    let width = match line.rank.unwrap_or(9) {
                        0..=3 => 2.2,
                        4..=6 => 1.4,
                        _ => 0.8,
                    };
                    format!(
                        r#"fill="none" stroke="{WATER}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round""#
                    )
                }
                "borders" => {
                    // Only a border is a border. Admin lines and unrecognised
                    // claims under the point of view are kept in the data
                    // but drawn faint, so the picture says what the data says.
                    let (width, dash) = if line.class.starts_with("International") {
                        (1.6, r#" stroke-dasharray="12 5""#)
                    } else if line.class.starts_with("Disputed")
                        || line.class.starts_with("Indefinite")
                    {
                        (1.6, r#" stroke-dasharray="3 6""#)
                    } else {
                        (0.6, r#" stroke-dasharray="2 8" stroke-opacity="0.5""#)
                    };
                    format!(r#"fill="none" stroke="{BORDER}" stroke-width="{width}"{dash}"#)
                }
                _ => format!(
                    r#"fill="none" stroke="{INK}" stroke-width="1.8" stroke-linejoin="round""#
                ),
            };
            let name = line
                .name
                .as_deref()
                .map(|n| format!(r#" data-name="{}""#, escape(n)))
                .unwrap_or_default();
            let _ = writeln!(s, r#"<path d="{d}" {style}{name}/>"#);
        }
        s.push_str("</g>\n");
    }
    let _ = writeln!(
        s,
        r#"<text x="{}" y="{}" font-family="serif" font-size="22" fill="{INK}" text-anchor="end">{}</text>"#,
        w - 24.0,
        h - 24.0,
        escape(caption)
    );
    s.push_str("</svg>\n");
    s
}

fn path(proj: &Projection, pts: &[[f64; 2]], closed: bool) -> String {
    let mut d = String::new();
    for (i, p) in pts.iter().enumerate() {
        let (x, y) = proj.to_px(*p);
        let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { "M" } else { " L" }, x, y);
    }
    if closed {
        d.push_str(" Z");
    }
    d
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LayerLine;

    #[test]
    fn a_layer_becomes_a_group_and_a_ring_closes() {
        let b = Bounds {
            west: 20.0,
            east: 34.0,
            south: 41.0,
            north: 49.5,
        };
        let layers = vec![Layer {
            id: "lakes".into(),
            lines: vec![LayerLine {
                points: 3,
                name: Some("A & B".into()),
                class: "Lake".into(),
                rank: Some(1),
                closed: true,
                pts: vec![[21.0, 42.0], [22.0, 42.0], [22.0, 43.0]],
            }],
        }];
        let s = render(&b, &layers, "test");
        assert!(s.contains(r#"<g id="lakes">"#));
        assert!(s.contains(" Z\""));
        assert!(s.contains(r#"data-name="A &amp; B""#));
        assert!(s.contains(r#"width="2160""#));
    }
}
