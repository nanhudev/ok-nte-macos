// SPDX-License-Identifier: GPL-3.0-only
// FishingTask.detect_fishing_bar_state and apply_bar_control_discrete.
use crate::vision::{Frame, W};
const WIDTH: usize = 475;
const HEIGHT: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub pointer: i32,
    pub center: i32,
    pub width: i32,
}
impl Bar {
    pub fn control(self, last: Option<i32>) -> Option<(i32, u32)> {
        let delta = self.pointer - self.center;
        let d = delta.abs();
        if d <= 2.max(self.width * 8 / 100) {
            return None;
        }
        let key = if delta < 0 { 2 } else { 0 };
        let t = (d as f64 * 2. / self.width as f64).min(1.);
        let hold = (0.01 + t * t * (3. - 2. * t) * 0.18) * if last == Some(key) { 1. } else { 0.6 };
        Some((key, (hold.clamp(0.01, 0.2) * 1000.).round() as u32))
    }
}
fn hsv(p: &[u8]) -> (i32, i32, i32) {
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    let v = r.max(g).max(b);
    let diff = v - r.min(g).min(b);
    if diff == 0 {
        return (0, 0, v);
    }
    let hue = if v == r {
        g - b
    } else if v == g {
        2 * diff + b - r
    } else {
        4 * diff + r - g
    };
    (
        ((hue * 30 + diff / 2).div_euclid(diff)).rem_euclid(180),
        (diff * 255 + v / 2) / v,
        v,
    )
}
fn neighbors(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % WIDTH, i / WIDTH);
    (y.saturating_sub(1)..=(y + 1).min(HEIGHT - 1)).flat_map(move |v| {
        (x.saturating_sub(1)..=(x + 1).min(WIDTH - 1)).map(move |u| v * WIDTH + u)
    })
}
fn components(mut mask: Vec<bool>, min: usize) -> Vec<(usize, usize, usize)> {
    // 3x3 opening followed by closing. Outside the crop use the neutral border.
    let mut next = vec![false; mask.len()];
    for dilate in [false, true, true, false] {
        for (i, n) in next.iter_mut().enumerate() {
            *n = neighbors(i).any(|j| mask[j] == dilate) == dilate;
        }
        std::mem::swap(&mut next, &mut mask);
    }
    let mut out = vec![];
    let mut stack = Vec::new();
    for i in 0..mask.len() {
        if !mask[i] {
            continue;
        }
        stack.push(i);
        mask[i] = false;
        let (mut l, mut r, mut t, mut b) = (WIDTH, 0, HEIGHT, 0);
        while let Some(k) = stack.pop() {
            l = l.min(k % WIDTH);
            r = r.max(k % WIDTH + 1);
            t = t.min(k / WIDTH);
            b = b.max(k / WIDTH + 1);
            for n in neighbors(k) {
                if mask[n] {
                    mask[n] = false;
                    stack.push(n)
                }
            }
        }
        if r - l >= min && b - t >= min {
            out.push((l, r, (r - l) * (b - t)))
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.2));
    out
}
pub fn detect(f: &Frame) -> Option<Bar> {
    for y in [46, 70, 65, 76] {
        let mut green = Vec::with_capacity(WIDTH * HEIGHT);
        let mut yellow = Vec::with_capacity(WIDTH * HEIGHT);
        for j in y..y + HEIGHT {
            for i in 405..405 + WIDTH {
                let px = &f.rgba[4 * (W * j + i)..];
                let val = hsv(px);
                green.push(matches!(val, (50..=160, 150..=220, 160..=255)));
                yellow.push(matches!(val, (20..=55, 60..=200, 195..=255)));
            }
        }
        if green.iter().filter(|v| **v).count() < 25 || yellow.iter().filter(|v| **v).count() < 3 {
            continue;
        }
        let zones = components(green, 5);
        let markers = components(yellow, 1);
        if let (Some(&(a, b, _)), Some(&(px, pr, _))) = (zones.first(), markers.first()) {
            let (l, r) = zones
                .get(1)
                .map_or((a, b), |&(c, d, _)| (a.min(c), b.max(d)));
            let width = r - l;
            let pointer = (px + pr) / 2;
            let center = (l + r) / 2;
            if !(WIDTH * 5..=WIDTH * 55).contains(&(width * 100))
                || ((l <= 1 || r >= WIDTH - 2) && pointer.abs_diff(center) > WIDTH * 38 / 100)
            {
                continue;
            }
            return Some(Bar {
                pointer: pointer as i32,
                center: center as i32,
                width: width as i32,
            });
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segmented_bar() {
        for y in [46, 70] {
            let mut f = Frame::new();
            for j in y..y + 8 {
                for x in 110..=209 {
                    let offset = (j * W + x + 405) * 4;
                    f.rgba[offset..offset + 3].copy_from_slice(if (130..135).contains(&x) {
                        &[240, 204, 100]
                    } else {
                        &[60, 220, 150]
                    });
                }
            }
            let bar = detect(&f).unwrap();
            assert_eq!(
                bar,
                Bar {
                    pointer: 132,
                    center: 160,
                    width: 100
                }
            );
            assert_eq!(bar.control(None), Some((2, 70)));
            assert_eq!(bar.control(Some(2)), Some((2, 116)));
            assert_eq!(
                Bar {
                    pointer: 168,
                    ..bar
                }
                .control(None),
                None
            );
            assert_eq!(
                Bar {
                    pointer: 230,
                    ..bar
                }
                .control(Some(2)),
                Some((0, 114))
            );
        }
    }
}
#[cfg(test)]
#[test]
#[ignore = "requires reviewed upstream FishingTask.py"]
fn upstream_discrete_control() {
    let output = std::process::Command::new("python3")
        .arg("tools/fishing_parity.py")
        .arg(std::env::var_os("NTE_UPSTREAM").unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines = String::from_utf8(output.stdout).unwrap();
    assert_eq!(lines.lines().count(), 5418);
    for row in lines.lines() {
        let v: Vec<i32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let b = Bar {
            pointer: 220 + v[1],
            center: 220,
            width: v[0],
        };
        let actual = b.control((v[2] >= 0).then_some(v[2]));
        assert_eq!(actual, (v[3] >= 0).then_some((v[3], v[4] as u32)), "{row}");
    }
}
