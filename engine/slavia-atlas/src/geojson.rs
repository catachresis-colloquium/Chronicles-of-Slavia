// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Just enough GeoJSON: a FeatureCollection of LineString, MultiLineString,
//! Polygon and MultiPolygon features with their properties. Points and
//! holes are not needed by any layer the atlas draws and are dropped.

use crate::geo::{Line, Pt};
use serde_json::{Map, Value};

#[derive(Debug, Clone)]
pub struct Feature {
    pub props: Map<String, Value>,
    pub lines: Vec<Line>,
}

pub fn parse(text: &str) -> Result<Vec<Feature>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let feats = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or("no features array")?;
    let mut out = Vec::with_capacity(feats.len());
    for f in feats {
        let props = f
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let Some(geom) = f.get("geometry").filter(|g| !g.is_null()) else {
            continue;
        };
        let lines = lines_of(geom)?;
        if !lines.is_empty() {
            out.push(Feature { props, lines });
        }
    }
    Ok(out)
}

fn lines_of(geom: &Value) -> Result<Vec<Line>, String> {
    let kind = geom.get("type").and_then(Value::as_str).unwrap_or("");
    let coords = geom
        .get("coordinates")
        .ok_or("geometry without coordinates")?;
    Ok(match kind {
        "LineString" => vec![Line {
            closed: false,
            pts: pts(coords)?,
        }],
        "MultiLineString" => arr(coords)?
            .iter()
            .map(|c| {
                Ok(Line {
                    closed: false,
                    pts: pts(c)?,
                })
            })
            .collect::<Result<_, String>>()?,
        // Outer ring only: holes (islands in lakes) are not drawn.
        "Polygon" => outer(coords)?.into_iter().collect(),
        "MultiPolygon" => {
            let mut v = Vec::new();
            for poly in arr(coords)? {
                v.extend(outer(poly)?);
            }
            v
        }
        _ => Vec::new(),
    })
}

/// The outer ring, without GeoJSON's repeated closing point: a closed
/// `Line` joins its last point to its first by itself.
fn outer(poly: &Value) -> Result<Option<Line>, String> {
    Ok(match arr(poly)?.first() {
        Some(ring) => {
            let mut pts = pts(ring)?;
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            Some(Line { closed: true, pts })
        }
        None => None,
    })
}

fn arr(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array().ok_or_else(|| "expected an array".to_string())
}

fn pts(v: &Value) -> Result<Vec<Pt>, String> {
    arr(v)?
        .iter()
        .map(|p| {
            let c = arr(p)?;
            match (
                c.first().and_then(Value::as_f64),
                c.get(1).and_then(Value::as_f64),
            ) {
                (Some(x), Some(y)) => Ok([x, y]),
                _ => Err("a coordinate that is not two numbers".to_string()),
            }
        })
        .collect()
}

/// Write features back out as GeoJSON (the vendored, frame-clipped copy).
pub fn render(feats: &[Feature]) -> String {
    let features: Vec<Value> = feats
        .iter()
        .map(|f| {
            let open: Vec<&Line> = f.lines.iter().filter(|l| !l.closed).collect();
            let rings: Vec<&Line> = f.lines.iter().filter(|l| l.closed).collect();
            let geometry = if !rings.is_empty() {
                let polys: Vec<Value> = rings
                    .iter()
                    .map(|r| {
                        let mut ring: Vec<Value> = r.pts.iter().map(pt_json).collect();
                        ring.push(pt_json(&r.pts[0]));
                        Value::Array(vec![Value::Array(ring)])
                    })
                    .collect();
                serde_json::json!({ "type": "MultiPolygon", "coordinates": polys })
            } else {
                let ls: Vec<Value> = open
                    .iter()
                    .map(|l| Value::Array(l.pts.iter().map(pt_json).collect()))
                    .collect();
                serde_json::json!({ "type": "MultiLineString", "coordinates": ls })
            };
            serde_json::json!({ "type": "Feature", "properties": f.props, "geometry": geometry })
        })
        .collect();
    serde_json::to_string(&serde_json::json!({ "type": "FeatureCollection", "features": features }))
        .expect("GeoJSON serialises")
}

fn pt_json(p: &Pt) -> Value {
    Value::Array(vec![round(p[0]).into(), round(p[1]).into()])
}

/// Six decimals, about a tenth of a metre: enough to round-trip the clip.
fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_geometry_kind_becomes_lines_and_a_point_is_dropped() {
        let text = r#"{"type":"FeatureCollection","features":[
          {"type":"Feature","properties":{"name":"a"},"geometry":{"type":"LineString","coordinates":[[1,2],[3,4]]}},
          {"type":"Feature","properties":{},"geometry":{"type":"MultiLineString","coordinates":[[[1,2],[3,4]],[[5,6],[7,8]]]}},
          {"type":"Feature","properties":{},"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]],[[0.2,0.2],[0.3,0.2],[0.3,0.3],[0.2,0.2]]]}},
          {"type":"Feature","properties":{},"geometry":{"type":"MultiPolygon","coordinates":[[[[0,0],[1,0],[1,1],[0,0]]],[[[2,2],[3,2],[3,3],[2,2]]]]}},
          {"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[1,1]}},
          {"type":"Feature","properties":{},"geometry":null}
        ]}"#;
        let f = parse(text).unwrap();
        assert_eq!(f.len(), 4);
        assert_eq!(f[0].props["name"], "a");
        assert_eq!(f[1].lines.len(), 2);
        assert_eq!(f[2].lines.len(), 1, "holes are dropped");
        assert!(f[2].lines[0].closed);
        assert_eq!(f[3].lines.len(), 2);
        let again = parse(&render(&f)).unwrap();
        assert_eq!(again.len(), 4);
        assert_eq!(again[3].lines[1].pts, f[3].lines[1].pts);
    }
}
