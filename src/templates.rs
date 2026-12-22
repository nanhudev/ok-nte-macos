// SPDX-License-Identifier: GPL-3.0-only
use crate::vision::{Frame, H, W};

pub struct Region {
    pub name: &'static str,
    pub source: u8,
    pub rect: [usize; 4],
    low: bool,
    contrast: [u8; 32],
}
include!("catalog.rs");

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub x: u16,
    pub y: u16,
    pub score: f32,
}
impl Region {
    pub(crate) fn score(&self, f: &Frame, x: usize, y: usize, w: usize, h: usize) -> f32 {
        if x + w > W || y + h > H || h == 0 || w == 0 {
            return 0.0;
        }
        let (mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0i64, 0i64, 0i64, 0i64, 0i64);
        for i in 0..64 {
            let mut v = 0;
            for a in [1, 3] {
                for b in [1, 3] {
                    let at =
                        4 * ((y + (4 * (i / 8) + a) * h / 32) * W + x + (4 * (i % 8) + b) * w / 32);
                    let p = &f.rgba[at..];
                    v += i64::from(p[0]) + i64::from(p[1]) + i64::from(p[2]);
                }
            }
            let t = i64::from((self.contrast[i / 2] >> (4 * (1 - i % 2))) & 15);
            let v = v / 12;
            sx += v;
            sy += t;
            sxx += v * v;
            syy += t * t;
            sxy += t * v;
        }
        let vx = 64 * sxx - sx * sx;
        let vy = 64 * syy - sy * sy;
        if vx < 64 * 64 * (if self.low { 9 } else { 64 }) || vy < 1024 {
            return 0.0;
        }
        (64 * sxy - sx * sy) as f32 / ((vx * vy) as f32).sqrt()
    }
    pub fn locate(&self, f: &Frame) -> Option<Hit> {
        let [x, y, w, h] = self.rect;
        let mut best = Hit {
            x: 0,
            y: 0,
            score: 0.0,
        };
        // 16:9 client and macOS title bar heights normalized to 720 px.
        for top in [0, 26, 20, 32] {
            let y0 = top + (y * (H - top) + H / 2) / H;
            let hh = (h * (H - top) + H / 2) / H;
            for dx in [0i32, -1, 1] {
                for dy in [0i32, -1, 1, -2, 2] {
                    let xx = (x as i32 + dx).max(0) as usize;
                    let yy = (y0 as i32 + dy).max(0) as usize;
                    let score = self.score(f, xx, yy, w, hh);
                    if score > best.score {
                        best = Hit {
                            x: (xx + w / 2) as u16,
                            y: (yy + hh / 2) as u16,
                            score,
                        };
                    }
                    if score > 0.98 {
                        return Some(best);
                    }
                }
            }
        }
        (best.score >= if self.low { 0.90 } else { 0.86 }).then_some(best)
    }
}
pub fn find(f: &Frame, name: &str) -> Option<Hit> {
    REGIONS.iter().find(|r| r.name == name)?.locate(f)
}
pub fn inventory() {
    for (kind, id, title) in UPSTREAM {
        println!("{kind}\t{id}\t{title}");
    }
    println!(
        "{} upstream entries, {} annotation regions",
        UPSTREAM.len(),
        REGIONS.len()
    );
}
pub fn report(f: &Frame) {
    for r in REGIONS {
        if let Some(h) = r.locate(f) {
            println!(
                "{} ({},{}) {:.3} [ref {}]",
                r.name, h.x, h.y, h.score, r.source
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_integrity() {
        let mut names = std::collections::HashSet::new();
        assert_eq!(REGIONS.len(), 118);
        assert_eq!(UPSTREAM.len(), 37);
        let blank = Frame::new();
        for r in REGIONS {
            assert!(names.insert(r.name));
            let [x, y, w, h] = r.rect;
            assert!(x + w <= W && y + h <= H && w > 0 && h > 0);
            assert!(r.locate(&blank).is_none());
        }
        assert!(find(&blank, "no_such_region").is_none());
    }
}
#[cfg(test)]
#[test]
fn registry_documented() {
    let doc = include_str!("../PARITY.md");
    for (_, id, _) in UPSTREAM {
        assert_eq!(doc.matches(&format!("| {id} |")).count(), 1, "{id}");
    }
}
