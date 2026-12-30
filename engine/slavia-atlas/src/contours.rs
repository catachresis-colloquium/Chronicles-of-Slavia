// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Contours (ADR-0015): isolines traced from the height grid at the
//! SGS's tiers by marching squares, joined into chains, simplified like
//! every other layer, and written as the `contours` layer so the picture
//! and the painter draw them as lines. The band is the data between two
//! of them; the line is what is carried.

use crate::geo::{simplify, Pt};
use crate::terrain::HeightGrid;
use slavia_core::atlas::{Layer, LayerLine};
use std::collections::HashMap;

/// An edge of the grid, between two neighbouring samples: the key a
/// crossing is shared under, so chains join exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    /// Between (row, col) and (row, col + 1).
    Across(usize, usize),
    /// Between (row, col) and (row + 1, col).
    Down(usize, usize),
}

impl HeightGrid {
    fn h(&self, row: usize, col: usize) -> f64 {
        self.data[row * self.width + col] as f64
    }

    /// Where a crossing of `level` sits on an edge, in sample coordinates
    /// (col, row), interpolated between the two samples.
    fn crossing(&self, e: Edge, level: f64) -> Pt {
        let (r0, c0, r1, c1) = match e {
            Edge::Across(r, c) => (r, c, r, c + 1),
            Edge::Down(r, c) => (r, c, r + 1, c),
        };
        let (a, b) = (self.h(r0, c0), self.h(r1, c1));
        let t = if (b - a).abs() < f64::EPSILON {
            0.5
        } else {
            ((level - a) / (b - a)).clamp(0.0, 1.0)
        };
        [
            c0 as f64 + (c1 as f64 - c0 as f64) * t,
            r0 as f64 + (r1 as f64 - r0 as f64) * t,
        ]
    }

    /// Sample coordinates to degrees: a sample is the centre of its cell.
    fn to_lon_lat(&self, p: Pt) -> Pt {
        let b = &self.bounds;
        [
            b.west + (p[0] + 0.5) / self.width as f64 * (b.east - b.west),
            b.north - (p[1] + 0.5) / self.height as f64 * (b.north - b.south),
        ]
    }

    /// The segments of `level` through every cell, each between two edges.
    fn segments(&self, level: f64) -> Vec<(Edge, Edge)> {
        let mut out = Vec::new();
        for r in 0..self.height - 1 {
            for c in 0..self.width - 1 {
                // Corners clockwise from the top-left: tl, tr, br, bl.
                let above = [
                    self.h(r, c) >= level,
                    self.h(r, c + 1) >= level,
                    self.h(r + 1, c + 1) >= level,
                    self.h(r + 1, c) >= level,
                ];
                let case = above
                    .iter()
                    .enumerate()
                    .fold(0u8, |k, (i, a)| k | ((*a as u8) << i));
                let (top, right, bottom, left) = (
                    Edge::Across(r, c),
                    Edge::Down(r, c + 1),
                    Edge::Across(r + 1, c),
                    Edge::Down(r, c),
                );
                match case {
                    0 | 15 => {}
                    1 | 14 => out.push((left, top)),
                    2 | 13 => out.push((top, right)),
                    3 | 12 => out.push((left, right)),
                    4 | 11 => out.push((right, bottom)),
                    6 | 9 => out.push((top, bottom)),
                    7 | 8 => out.push((left, bottom)),
                    5 | 10 => {
                        // A saddle: two opposite corners are high. The
                        // centre's own height decides whether they join
                        // through the cell. Case 5 is top-left and
                        // bottom-right high: joined, the lines pass the
                        // other two corners (top-right, bottom-left);
                        // apart, they cut the high corners off.
                        let centre = (self.h(r, c)
                            + self.h(r, c + 1)
                            + self.h(r + 1, c + 1)
                            + self.h(r + 1, c))
                            / 4.0;
                        let high_joined = centre >= level;
                        if high_joined == (case == 5) {
                            out.push((top, right));
                            out.push((left, bottom));
                        } else {
                            out.push((left, top));
                            out.push((right, bottom));
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
        out
    }

    /// The isolines of `level`, as chains of sample coordinates; a chain
    /// whose two ends meet is closed.
    fn chains(&self, level: f64) -> Vec<(Vec<Pt>, bool)> {
        let segs = self.segments(level);
        let mut at: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (i, (a, b)) in segs.iter().enumerate() {
            at.entry(*a).or_default().push(i);
            at.entry(*b).or_default().push(i);
        }
        let mut used = vec![false; segs.len()];
        let mut out = Vec::new();
        // Open chains first, each walked from a free end (an edge with one
        // segment only), so a loop is only what is left.
        for pass in 0..2 {
            for i in 0..segs.len() {
                if used[i] {
                    continue;
                }
                let (a, b) = segs[i];
                let free_a = at[&a].len() == 1;
                let free_b = at[&b].len() == 1;
                if pass == 0 && !(free_a || free_b) {
                    continue;
                }
                let from = if free_b { b } else { a };
                let (edges, closed) = walk(&segs, &at, &mut used, i, from);
                let pts: Vec<Pt> = edges.iter().map(|e| self.crossing(*e, level)).collect();
                out.push((pts, closed));
            }
        }
        out
    }

    /// The `contours` layer: every tier, each chain simplified to `tol`
    /// degrees and dropped when too short to see.
    pub fn contours(&self, tiers_m: &[u32], tol: f64) -> Layer {
        let mut lines = Vec::new();
        for (rank, tier) in tiers_m.iter().enumerate() {
            for (pts, closed) in self.chains(*tier as f64) {
                let geo: Vec<Pt> = pts.into_iter().map(|p| self.to_lon_lat(p)).collect();
                let pts = simplify(&geo, tol);
                if pts.len() < if closed { 4 } else { 2 } {
                    continue;
                }
                lines.push(LayerLine {
                    points: pts.len(),
                    name: None,
                    class: format!("{tier} m"),
                    rank: Some(rank as u8),
                    closed,
                    pts: pts.iter().map(|p| [round6(p[0]), round6(p[1])]).collect(),
                });
            }
        }
        Layer {
            id: "contours".into(),
            lines,
        }
    }
}

/// Follow segments from `start`, leaving by the edge that is not `from`,
/// until the chain ends or comes back to its first edge.
fn walk(
    segs: &[(Edge, Edge)],
    at: &HashMap<Edge, Vec<usize>>,
    used: &mut [bool],
    start: usize,
    from: Edge,
) -> (Vec<Edge>, bool) {
    let (p, q) = segs[start];
    let mut b = if p == from { q } else { p };
    used[start] = true;
    let mut edges = vec![from, b];
    while let Some(i) = at[&b].iter().copied().find(|i| !used[*i]) {
        used[i] = true;
        let (p, q) = segs[i];
        b = if p == b { q } else { p };
        edges.push(b);
        if b == edges[0] {
            break;
        }
    }
    let closed = edges.len() > 2 && edges.first() == edges.last();
    if closed {
        edges.pop();
    }
    (edges, closed)
}

fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Bounds;

    fn grid(w: usize, h: usize, f: impl Fn(usize, usize) -> i16) -> HeightGrid {
        HeightGrid {
            width: w,
            height: h,
            bounds: Bounds {
                west: 0.0,
                east: w as f64,
                south: 0.0,
                north: h as f64,
            },
            data: (0..h)
                .flat_map(|r| (0..w).map(move |c| (r, c)))
                .map(|(r, c)| f(r, c))
                .collect(),
        }
    }

    #[test]
    fn a_hill_in_the_middle_gives_one_closed_ring_per_tier() {
        // A cone: height falls with distance from the centre.
        let g = grid(21, 21, |r, c| {
            let d = ((r as f64 - 10.0).powi(2) + (c as f64 - 10.0).powi(2)).sqrt();
            (2000.0 - d * 150.0).max(0.0) as i16
        });
        let layer = g.contours(&[800, 1400], 0.0);
        assert_eq!(layer.id, "contours");
        assert_eq!(
            layer.lines.len(),
            2,
            "{:?}",
            layer.lines.iter().map(|l| l.pts.len()).collect::<Vec<_>>()
        );
        for l in &layer.lines {
            assert!(l.closed, "{}", l.class);
            // The ring of 800 m is 8 samples out, of 1400 m 4 samples out.
            let radius = l
                .pts
                .iter()
                .map(|p| ((p[0] - 10.5).powi(2) + (p[1] - 10.5).powi(2)).sqrt())
                .fold(0.0, f64::max);
            let want = if l.class == "800 m" { 8.0 } else { 4.0 };
            assert!((radius - want).abs() < 0.6, "{}: {radius}", l.class);
        }
        assert_eq!(layer.lines[0].class, "800 m");
        assert_eq!(layer.lines[0].rank, Some(0));
    }

    #[test]
    fn a_slope_gives_one_open_line_from_edge_to_edge() {
        let g = grid(10, 6, |_, c| (c as i16) * 200);
        let layer = g.contours(&[700], 0.0);
        assert_eq!(layer.lines.len(), 1);
        let l = &layer.lines[0];
        assert!(!l.closed);
        // Between columns 3 (600) and 4 (800): x = 3.5 + 0.5 = 4.0 in degrees here.
        assert!(
            l.pts.iter().all(|p| (p[0] - 4.0).abs() < 1e-6),
            "{:?}",
            l.pts
        );
        assert_eq!(l.pts.len(), 2, "simplified to its two ends");
    }

    /// Two high corners across a saddle: joined when the centre is high,
    /// so one chain runs through; cut off when it is low, so each high
    /// corner gets its own line.
    #[test]
    fn a_saddle_joins_its_high_corners_only_when_the_centre_is_high() {
        // A 2x2 of samples: tl and br high (case 5). The level sits where
        // the mean decides: 200+200+0+0 over 4 = 100.
        let case5 =
            |level: u32| grid(2, 2, |r, c| if r == c { 200 } else { 0 }).contours(&[level], 0.0);
        // Centre 100 >= 90: joined, two lines each passing a low corner.
        let joined = case5(90);
        assert_eq!(joined.lines.len(), 2);
        // Both lines run from a horizontal edge to a vertical edge next
        // to the same low corner: top-right (top,right) and bottom-left
        // (left,bottom). In sample coordinates the top-right corner is
        // (1, 0): its line's points average to x > 0.5 and y < 0.5.
        let mean = |l: &LayerLine| {
            let n = l.pts.len() as f64;
            (
                l.pts.iter().map(|p| p[0]).sum::<f64>() / n,
                l.pts.iter().map(|p| p[1]).sum::<f64>() / n,
            )
        };
        // to_lon_lat maps x -> x + 0.5 and y -> 2 - (y + 0.5) here.
        let mut rounds: Vec<(bool, bool)> = joined
            .lines
            .iter()
            .map(|l| {
                let (x, y) = mean(l);
                (x > 1.0, y > 1.0)
            })
            .collect();
        rounds.sort();
        // The top-right corner (east, north) and the bottom-left (west, south).
        assert_eq!(rounds, vec![(false, false), (true, true)]);
        // Centre 100 < 110: apart, the lines cut off the high corners
        // top-left (west, north) and bottom-right (east, south).
        let apart = case5(110);
        assert_eq!(apart.lines.len(), 2);
        let mut rounds: Vec<(bool, bool)> = apart
            .lines
            .iter()
            .map(|l| {
                let (x, y) = mean(l);
                (x > 1.0, y > 1.0)
            })
            .collect();
        rounds.sort();
        assert_eq!(rounds, vec![(false, true), (true, false)]);
        // Case 10 (tr and bl high) mirrors it.
        let case10 =
            |level: u32| grid(2, 2, |r, c| if r != c { 200 } else { 0 }).contours(&[level], 0.0);
        let mut rounds: Vec<(bool, bool)> = case10(90)
            .lines
            .iter()
            .map(|l| {
                let (x, y) = mean(l);
                (x > 1.0, y > 1.0)
            })
            .collect();
        rounds.sort();
        assert_eq!(
            rounds,
            vec![(false, true), (true, false)],
            "joined: lines pass tl and br"
        );
    }

    #[test]
    fn flat_ground_has_no_contours() {
        let g = grid(5, 5, |_, _| 100);
        assert!(g.contours(&[800, 1400], 0.0).lines.is_empty());
    }
}
