// SPDX-License-Identifier: GPL-3.0-only
// RhythmTask.detect_notes and tick. Offline replay, no keyboard access.
use crate::vision::{Frame, BRIGHTNESS, NOTE_RADIUS, RATIO, RETRIGGER, TRACKS, W};
#[derive(Default)]
struct Tracks {
    held: [bool; 4],
    last: [u64; 4],
}
impl Tracks {
    fn tick(&mut self, f: &Frame, ms: u64) -> String {
        let mut out = String::new();
        let [rx, ry] = NOTE_RADIUS;
        for (i, (x, y)) in TRACKS.into_iter().enumerate() {
            let mut dark = 0;
            for j in y - ry..=y + ry {
                for k in x - rx..=x + rx {
                    let idx = (j * W + k) * 4;
                    let sum = f.rgba[idx..idx + 3]
                        .iter()
                        .map(|v| u16::from(*v))
                        .sum::<u16>();
                    dark += usize::from(sum < BRIGHTNESS * 3);
                }
            }
            let note = dark as f64 / ((2 * rx + 1) * (2 * ry + 1)) as f64 >= RATIO;
            if note && (!self.held[i] || ms.saturating_sub(self.last[i]) >= RETRIGGER) {
                out.push(b"dfjk"[i] as char);
                self.last[i] = ms;
            }
            self.held[i] = note;
        }
        out
    }
}
pub fn replay(files: &[String]) -> Result<(), String> {
    let mut prev = None;
    let mut tracks = Tracks::default();
    for arg in files {
        let (t, path) = arg.split_once('=').ok_or("Expected MS=FILE")?;
        let t = t.parse::<u64>().map_err(|_| "Invalid frame time")?;
        if prev.is_some_and(|last| t <= last) {
            return Err("Non-increasing frame time".into());
        }
        prev = Some(t);
        let (_, f) = crate::read_frame(Some(path), true)?;
        println!("{} {}", t, tracks.tick(&f, t))
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn chords_and_retrigger() {
    let mut f = Frame::new();
    f.rgba.fill(255);
    let mut state = Tracks::default();
    assert_eq!(state.tick(&f, 0), "");
    for (x, y) in [TRACKS[1], TRACKS[3]] {
        for j in y..y + 3 {
            f.rgba[(W * j + x) * 4..(W * j + x + 5) * 4].fill(20)
        }
    }
    assert_eq!(state.tick(&f, 1), "fk");
    assert_eq!(state.tick(&f, 85), "");
    assert_eq!(state.tick(&f, 86), "fk");
    f.rgba.fill(255);
    assert_eq!(state.tick(&f, 90), "");
}
