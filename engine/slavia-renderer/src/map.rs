// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! A small, dependency-free rasteriser for the atlas (ADR-0015): strokes
//! and filled polygons into an RGBA buffer, anti-aliased by distance, so a
//! map can be painted into a texture at start-up on any renderer and
//! tested headless. Coordinates are pixels, y down.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba(pub [f32; 4]);

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
    }
    pub fn with_alpha(self, a: f32) -> Self {
        Self([self.0[0], self.0[1], self.0[2], a])
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Straight (not premultiplied) RGBA, row-major, 8 bits a channel.
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize, fill: Rgba) -> Self {
        let mut px = Vec::with_capacity(width * height * 4);
        let c = to_u8(fill);
        for _ in 0..width * height {
            px.extend_from_slice(&c);
        }
        Self { width, height, px }
    }

    pub fn get(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    /// Source-over blend of `c` at `coverage` (0..=1) onto one pixel.
    fn blend(&mut self, x: i64, y: i64, c: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 || coverage <= 0.0 {
            return;
        }
        let a = (c.0[3] * coverage.min(1.0)).clamp(0.0, 1.0);
        let i = (y as usize * self.width + x as usize) * 4;
        for k in 0..3 {
            let d = self.px[i + k] as f32 / 255.0;
            self.px[i + k] = ((c.0[k] * a + d * (1.0 - a)) * 255.0).round() as u8;
        }
        let da = self.px[i + 3] as f32 / 255.0;
        self.px[i + 3] = ((a + da * (1.0 - a)) * 255.0).round() as u8;
    }

    /// A stroked polyline of the given width, round joins and caps.
    pub fn stroke(&mut self, pts: &[[f32; 2]], width: f32, c: Rgba, closed: bool) {
        let n = pts.len();
        if n == 0 {
            return;
        }
        let segs = if closed { n } else { n - 1 };
        if segs == 0 {
            self.dot(pts[0], width, c);
            return;
        }
        let r = width / 2.0;
        // Coverage per pixel is the max over segments, so overlapping joins
        // do not double-blend and go darker.
        let (minx, maxx, miny, maxy) = bbox(pts, r + 1.0);
        let (x0, x1) = (
            minx.floor().max(0.0) as i64,
            (maxx.ceil() as i64).min(self.width as i64 - 1),
        );
        let (y0, y1) = (
            miny.floor().max(0.0) as i64,
            (maxy.ceil() as i64).min(self.height as i64 - 1),
        );
        if x1 < x0 || y1 < y0 {
            return;
        }
        let w = (x1 - x0 + 1) as usize;
        let h = (y1 - y0 + 1) as usize;
        let mut cov = vec![0.0_f32; w * h];
        for i in 0..segs {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let (sx0, sx1, sy0, sy1) = bbox(&[a, b], r + 1.0);
            let sx0 = (sx0.floor() as i64).max(x0);
            let sx1 = (sx1.ceil() as i64).min(x1);
            let sy0 = (sy0.floor() as i64).max(y0);
            let sy1 = (sy1.ceil() as i64).min(y1);
            for y in sy0..=sy1 {
                for x in sx0..=sx1 {
                    let d = dist_to_segment([x as f32 + 0.5, y as f32 + 0.5], a, b);
                    let k = (r + 0.5 - d).clamp(0.0, 1.0);
                    if k > 0.0 {
                        let idx = (y - y0) as usize * w + (x - x0) as usize;
                        cov[idx] = cov[idx].max(k);
                    }
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                let k = cov[y * w + x];
                if k > 0.0 {
                    self.blend(x as i64 + x0, y as i64 + y0, c, k);
                }
            }
        }
    }

    fn dot(&mut self, p: [f32; 2], width: f32, c: Rgba) {
        self.stroke(&[p, p], width, c, false);
    }

    /// An even-odd filled polygon, anti-aliased: four sample rows per
    /// pixel row, and on each the ring's crossings sorted into spans whose
    /// horizontal overlap with every pixel is exact. Linear in edges per
    /// row, so a coastline of a thousand points fills in milliseconds; the
    /// per-sample point-in-ring test it replaces took seconds at startup.
    pub fn fill(&mut self, ring: &[[f32; 2]], c: Rgba) {
        self.fill_with(ring, |_, _| c);
    }

    /// `fill` with the colour chosen per pixel: how a shaded, tinted
    /// relief is laid down inside the land's outline and nowhere else.
    pub fn fill_with(&mut self, ring: &[[f32; 2]], colour: impl Fn(usize, usize) -> Rgba) {
        if ring.len() < 3 {
            return;
        }
        let (minx, maxx, miny, maxy) = bbox(ring, 1.0);
        let (x0, x1) = (
            minx.floor().max(0.0) as i64,
            (maxx.ceil() as i64).min(self.width as i64 - 1),
        );
        let (y0, y1) = (
            miny.floor().max(0.0) as i64,
            (maxy.ceil() as i64).min(self.height as i64 - 1),
        );
        if x1 < x0 || y1 < y0 {
            return;
        }
        const S: usize = 4;
        let w = (x1 - x0 + 1) as usize;
        let mut cov = vec![0.0f32; w];
        let mut xs: Vec<f32> = Vec::new();
        for y in y0..=y1 {
            cov.iter_mut().for_each(|v| *v = 0.0);
            let mut any = false;
            for sy in 0..S {
                let sample_y = y as f32 + (sy as f32 + 0.5) / S as f32;
                xs.clear();
                for i in 0..ring.len() {
                    let a = ring[i];
                    let b = ring[(i + 1) % ring.len()];
                    // Half-open in y so a vertex on the row counts once.
                    if (a[1] > sample_y) != (b[1] > sample_y) {
                        xs.push(a[0] + (sample_y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
                xs.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                for pair in xs.as_chunks::<2>().0 {
                    let (xa, xb) = (pair[0].max(x0 as f32), pair[1].min(x1 as f32 + 1.0));
                    if xb <= xa {
                        continue;
                    }
                    any = true;
                    let (pa, pb) = (
                        xa.floor() as i64,
                        (xb.ceil() as i64 - 1).max(xa.floor() as i64),
                    );
                    for px in pa..=pb {
                        let left = (px as f32).max(xa);
                        let right = (px as f32 + 1.0).min(xb);
                        if right > left {
                            cov[(px - x0) as usize] += (right - left) / S as f32;
                        }
                    }
                }
            }
            if any {
                for (i, k) in cov.iter().enumerate() {
                    if *k > 0.0 {
                        let x = x0 + i as i64;
                        self.blend(x, y, colour(x as usize, y as usize), k.min(1.0));
                    }
                }
            }
        }
    }
}

/// Where the light comes from, and how a height field is read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    /// Clockwise from north, degrees.
    pub azimuth_deg: f32,
    pub altitude_deg: f32,
    /// Metres a cell spans, east-west and north-south.
    pub cell_m: (f32, f32),
    /// Heights are scaled by this before the slope is taken.
    pub exaggeration: f32,
}

impl Sun {
    /// The light on flat ground.
    pub fn flat(&self) -> f32 {
        self.altitude_deg.to_radians().sin()
    }
}

/// Horn's hillshade on a height field: the fraction of light the cell at
/// `x`, `y` gets. Flat ground gives sin(altitude); a slope facing the sun
/// more, facing away less.
pub fn hillshade(h: &impl Fn(i64, i64) -> f32, x: i64, y: i64, sun: &Sun) -> f32 {
    let (dx_m, dy_m) = sun.cell_m;
    let (azimuth_deg, altitude_deg) = (sun.azimuth_deg, sun.altitude_deg);
    let z = |dx: i64, dy: i64| h(x + dx, y + dy) * sun.exaggeration;
    // Horn: weights 1,2,1 on the three cells either side.
    let dzdx = ((z(1, -1) + 2.0 * z(1, 0) + z(1, 1)) - (z(-1, -1) + 2.0 * z(-1, 0) + z(-1, 1)))
        / (8.0 * dx_m);
    // Rows grow southward, so a positive dy is downhill to the south.
    let dzdy = ((z(-1, 1) + 2.0 * z(0, 1) + z(1, 1)) - (z(-1, -1) + 2.0 * z(0, -1) + z(1, -1)))
        / (8.0 * dy_m);
    // Cosine of the angle between the surface normal (-dz/dx, -dz/dy, 1)
    // in (east, south, up) and the sun (sin az cos alt, -cos az cos alt,
    // sin alt): light on a slope that faces the sun, shadow on one that
    // faces away.
    let alt = altitude_deg.to_radians();
    let az = azimuth_deg.to_radians();
    let dot = -dzdx * az.sin() * alt.cos() + dzdy * az.cos() * alt.cos() + alt.sin();
    (dot / (1.0 + dzdx * dzdx + dzdy * dzdy).sqrt()).clamp(0.0, 1.0)
}

/// Linear blend of two colours.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba([
        a.0[0] + (b.0[0] - a.0[0]) * t,
        a.0[1] + (b.0[1] - a.0[1]) * t,
        a.0[2] + (b.0[2] - a.0[2]) * t,
        a.0[3] + (b.0[3] - a.0[3]) * t,
    ])
}

fn to_u8(c: Rgba) -> [u8; 4] {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [f(c.0[0]), f(c.0[1]), f(c.0[2]), f(c.0[3])]
}

fn bbox(pts: &[[f32; 2]], pad: f32) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in pts {
        b.0 = b.0.min(p[0]);
        b.1 = b.1.max(p[0]);
        b.2 = b.2.min(p[1]);
        b.3 = b.3.max(p[1]);
    }
    (b.0 - pad, b.1 + pad, b.2 - pad, b.3 + pad)
}

pub fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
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

pub fn point_in_ring(p: [f32; 2], ring: &[[f32; 2]]) -> bool {
    let n = ring.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Maps (lon, lat) into a `width`-wide picture of the box, plate carrée
/// scaled by the cosine of the middle latitude, y down: the projection
/// `slavia-atlas` uses for its own picture, so the two agree.
pub struct Projection {
    west: f64,
    north: f64,
    k: f64,
    cos_mid: f64,
    pub width: f64,
    pub height: f64,
}

impl Projection {
    pub fn new(west: f64, east: f64, south: f64, north: f64, width: f64) -> Self {
        let cos_mid = ((south + north) / 2.0).to_radians().cos();
        let k = width / ((east - west) * cos_mid);
        Self {
            west,
            north,
            k,
            cos_mid,
            width,
            height: (north - south) * k,
        }
    }

    pub fn to_px(&self, lon: f64, lat: f64) -> [f32; 2] {
        [
            ((lon - self.west) * self.cos_mid * self.k) as f32,
            ((self.north - lat) * self.k) as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Rgba = Rgba::rgb(255, 255, 255);
    const BG: Rgba = Rgba::rgb(0, 0, 0);

    #[test]
    fn a_horizontal_stroke_covers_its_pixels_fully_and_its_edges_softly() {
        let mut c = Canvas::new(20, 10, BG);
        // Centre on row 5's middle, two pixels wide: row 5 is covered,
        // rows 4 and 6 half, rows 3 and 7 not at all.
        c.stroke(&[[2.0, 5.5], [18.0, 5.5]], 2.0, INK, false);
        assert_eq!(c.get(10, 5), [255, 255, 255, 255]);
        assert_eq!(c.get(10, 4), [128, 128, 128, 255]);
        assert_eq!(c.get(10, 6), [128, 128, 128, 255]);
        assert_eq!(c.get(10, 3), [0, 0, 0, 255]);
        assert_eq!(c.get(10, 7), [0, 0, 0, 255]);
        assert_eq!(c.get(0, 5), [0, 0, 0, 255], "before the cap");
    }

    #[test]
    fn a_join_does_not_double_blend() {
        let mut c = Canvas::new(20, 20, BG);
        let half = INK.with_alpha(0.5);
        c.stroke(&[[2.0, 10.0], [10.0, 10.0], [18.0, 10.0]], 3.0, half, false);
        assert_eq!(
            c.get(10, 10),
            c.get(5, 10),
            "the join pixel equals a plain pixel"
        );
        assert_eq!(c.get(5, 10)[0], 128);
    }

    #[test]
    fn a_filled_square_is_solid_inside_and_empty_outside() {
        let mut c = Canvas::new(20, 20, BG);
        c.fill(&[[4.0, 4.0], [16.0, 4.0], [16.0, 16.0], [4.0, 16.0]], INK);
        assert_eq!(c.get(10, 10), [255, 255, 255, 255]);
        assert_eq!(c.get(2, 2), [0, 0, 0, 255]);
        assert_eq!(
            c.get(4, 10),
            [255, 255, 255, 255],
            "edge on a pixel boundary"
        );
    }

    #[test]
    fn the_projection_matches_the_tools_corners() {
        let p = Projection::new(20.0, 34.0, 41.0, 49.5, 2160.0);
        assert_eq!(p.to_px(20.0, 49.5), [0.0, 0.0]);
        let [x, y] = p.to_px(34.0, 41.0);
        assert!((x - 2160.0).abs() < 1e-3);
        assert!((y as f64 - p.height).abs() < 1e-3);
    }

    #[test]
    fn drawing_off_canvas_is_harmless() {
        let mut c = Canvas::new(4, 4, BG);
        c.stroke(&[[-10.0, -10.0], [-5.0, -5.0]], 2.0, INK, false);
        c.fill(&[[10.0, 10.0], [12.0, 10.0], [12.0, 12.0]], INK);
        assert!(c.px.chunks(4).all(|p| p == [0, 0, 0, 255]));
    }
}

#[cfg(test)]
mod relief_tests {
    use super::*;

    #[test]
    fn flat_ground_gets_the_sun_s_altitude_and_a_slope_faces_it_or_not() {
        let sun = Sun {
            azimuth_deg: 315.0,
            altitude_deg: 45.0,
            cell_m: (100.0, 100.0),
            exaggeration: 1.0,
        };
        let flat = |_: i64, _: i64| 100.0;
        let s = hillshade(&flat, 5, 5, &sun);
        assert!((s - sun.flat()).abs() < 1e-4, "{s}");
        // Rising to the south-east, so the slope faces the north-west sun:
        // brighter. Rows grow southward, so y increases with height here.
        let faces_sun = |x: i64, y: i64| (x as f32 + y as f32) * 50.0;
        let lit = hillshade(&faces_sun, 5, 5, &sun);
        // Rising to the north-west faces away from it: in shadow.
        let faces_away = |x: i64, y: i64| (-(x as f32) - y as f32) * 50.0;
        let dark = hillshade(&faces_away, 5, 5, &sun);
        assert!(lit > s && s > dark, "{lit} > {s} > {dark}");
    }

    #[test]
    fn fill_with_asks_the_colour_per_pixel() {
        let mut c = Canvas::new(4, 4, Rgba::rgb(0, 0, 0));
        c.fill_with(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], |x, _| {
            if x < 2 {
                Rgba::rgb(255, 0, 0)
            } else {
                Rgba::rgb(0, 0, 255)
            }
        });
        assert_eq!(c.get(0, 1), [255, 0, 0, 255]);
        assert_eq!(c.get(3, 1), [0, 0, 255, 255]);
        assert_eq!(
            mix(Rgba::rgb(0, 0, 0), Rgba::rgb(255, 255, 255), 0.5).0[0],
            0.5
        );
    }
}
