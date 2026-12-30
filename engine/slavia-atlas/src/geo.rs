// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Plane geometry on (lon, lat) pairs: clipping to the frame, simplifying,
//! and the one projection the picture uses. Pure functions, tested here.

pub use slavia_core::atlas::Bounds;

pub type Pt = [f64; 2];

/// A run of points; `closed` means a ring (the last point joins the first).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub closed: bool,
    pub pts: Vec<Pt>,
}

/// Clip an open polyline to the box. Where it leaves and re-enters, the
/// result is several pieces, each entirely inside.
pub fn clip_polyline(pts: &[Pt], b: &Bounds) -> Vec<Vec<Pt>> {
    let mut out = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    for w in pts.windows(2) {
        match clip_segment(w[0], w[1], b) {
            Some((a, c)) => {
                if cur.is_empty() || cur.last() != Some(&a) {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.push(a);
                }
                cur.push(c);
            }
            None => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out.retain(|p| p.len() >= 2);
    out
}

/// Liang–Barsky: the part of segment `p`→`q` inside the box, if any.
pub fn clip_segment(p: Pt, q: Pt, b: &Bounds) -> Option<(Pt, Pt)> {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let checks = [
        (-dx, p[0] - b.west),
        (dx, b.east - p[0]),
        (-dy, p[1] - b.south),
        (dy, b.north - p[1]),
    ];
    for (den, num) in checks {
        if den == 0.0 {
            if num < 0.0 {
                return None;
            }
        } else {
            let t = num / den;
            if den < 0.0 {
                if t > t1 {
                    return None;
                }
                if t > t0 {
                    t0 = t;
                }
            } else {
                if t < t0 {
                    return None;
                }
                if t < t1 {
                    t1 = t;
                }
            }
        }
    }
    let a = [p[0] + t0 * dx, p[1] + t0 * dy];
    let c = [p[0] + t1 * dx, p[1] + t1 * dy];
    Some((a, c))
}

/// Sutherland–Hodgman: a ring clipped to the box is a ring (possibly empty).
pub fn clip_ring(ring: &[Pt], b: &Bounds) -> Vec<Pt> {
    let mut out: Vec<Pt> = ring.to_vec();
    if out.first() == out.last() && out.len() > 1 {
        out.pop();
    }
    for edge in 0..4 {
        if out.is_empty() {
            break;
        }
        let inside = |p: Pt| match edge {
            0 => p[0] >= b.west,
            1 => p[0] <= b.east,
            2 => p[1] >= b.south,
            _ => p[1] <= b.north,
        };
        let cross = |p: Pt, q: Pt| -> Pt {
            match edge {
                0 | 1 => {
                    let x = if edge == 0 { b.west } else { b.east };
                    let t = (x - p[0]) / (q[0] - p[0]);
                    [x, p[1] + t * (q[1] - p[1])]
                }
                _ => {
                    let y = if edge == 2 { b.south } else { b.north };
                    let t = (y - p[1]) / (q[1] - p[1]);
                    [p[0] + t * (q[0] - p[0]), y]
                }
            }
        };
        let input = std::mem::take(&mut out);
        let n = input.len();
        for i in 0..n {
            let cur = input[i];
            let prev = input[(i + n - 1) % n];
            match (inside(prev), inside(cur)) {
                (true, true) => out.push(cur),
                (true, false) => out.push(cross(prev, cur)),
                (false, true) => {
                    out.push(cross(prev, cur));
                    out.push(cur);
                }
                (false, false) => {}
            }
        }
    }
    if out.len() < 3 {
        return Vec::new();
    }
    out
}

/// Douglas–Peucker with a tolerance in degrees. A ring is simplified as a
/// line from its first point round to itself.
pub fn simplify(pts: &[Pt], tol: f64) -> Vec<Pt> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, c)) = stack.pop() {
        if c <= a + 1 {
            continue;
        }
        let (mut best, mut far) = (a, 0.0);
        for i in a + 1..c {
            let d = point_segment_distance(pts[i], pts[a], pts[c]);
            if d > far {
                far = d;
                best = i;
            }
        }
        if far > tol {
            keep[best] = true;
            stack.push((a, best));
            stack.push((best, c));
        }
    }
    pts.iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

fn point_segment_distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// The picture's projection: plate carrée scaled by the cosine of the
/// frame's middle latitude, so a kilometre is the same length both ways
/// there. Returns pixel (x, y) with y down, for a picture `width` wide.
pub struct Projection {
    b: Bounds,
    k: f64,
    cos_mid: f64,
}

impl Projection {
    pub fn new(b: Bounds, width: f64) -> Self {
        let cos_mid = ((b.south + b.north) / 2.0).to_radians().cos();
        let k = width / ((b.east - b.west) * cos_mid);
        Self { b, k, cos_mid }
    }

    pub fn height(&self) -> f64 {
        (self.b.north - self.b.south) * self.k
    }

    pub fn to_px(&self, p: Pt) -> (f64, f64) {
        (
            (p[0] - self.b.west) * self.cos_mid * self.k,
            (self.b.north - p[1]) * self.k,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Bounds {
        Bounds {
            west: 20.0,
            east: 34.0,
            south: 41.0,
            north: 49.5,
        }
    }

    #[test]
    fn a_segment_crossing_the_west_edge_is_cut_at_it() {
        let (a, c) = clip_segment([18.0, 45.0], [22.0, 45.0], &frame()).unwrap();
        assert_eq!(a, [20.0, 45.0]);
        assert_eq!(c, [22.0, 45.0]);
        assert!(clip_segment([10.0, 45.0], [19.0, 45.0], &frame()).is_none());
    }

    #[test]
    fn a_line_that_leaves_and_returns_becomes_two_pieces() {
        let pts = [[21.0, 45.0], [21.0, 60.0], [25.0, 60.0], [25.0, 45.0]];
        let pieces = clip_polyline(&pts, &frame());
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0], vec![[21.0, 45.0], [21.0, 49.5]]);
        assert_eq!(pieces[1], vec![[25.0, 49.5], [25.0, 45.0]]);
    }

    #[test]
    fn a_ring_over_the_corner_keeps_the_corner() {
        let ring = [
            [30.0, 45.0],
            [40.0, 45.0],
            [40.0, 55.0],
            [30.0, 55.0],
            [30.0, 45.0],
        ];
        let out = clip_ring(&ring, &frame());
        assert_eq!(out.len(), 4);
        assert!(out.contains(&[34.0, 49.5]));
        assert!(out.iter().all(|p| frame().contains(p[0], p[1])));
        let far = [[40.0, 55.0], [41.0, 55.0], [41.0, 56.0]];
        assert!(clip_ring(&far, &frame()).is_empty());
    }

    #[test]
    fn simplify_drops_only_what_is_within_tolerance() {
        let pts = [[0.0, 0.0], [1.0, 0.001], [2.0, 0.0], [3.0, 1.0], [4.0, 0.0]];
        assert_eq!(
            simplify(&pts, 0.01),
            vec![[0.0, 0.0], [2.0, 0.0], [3.0, 1.0], [4.0, 0.0]]
        );
        assert_eq!(simplify(&pts, 10.0), vec![[0.0, 0.0], [4.0, 0.0]]);
    }

    #[test]
    fn the_projection_puts_the_corners_at_the_corners() {
        let p = Projection::new(frame(), 2160.0);
        let (x, y) = p.to_px([20.0, 49.5]);
        assert!((x).abs() < 1e-9 && y.abs() < 1e-9);
        let (x, y) = p.to_px([34.0, 41.0]);
        assert!((x - 2160.0).abs() < 1e-9);
        assert!((y - p.height()).abs() < 1e-9);
    }
}
