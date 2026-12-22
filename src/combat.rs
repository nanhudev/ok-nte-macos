// SPDX-License-Identifier: GPL-3.0-only
// Single-character subset of BaseCombatTask.available and planner/core.py.
use crate::{
    templates::{Hit, REGIONS},
    vision::{Frame, ACTION_SCORES, H, SKILL, TEXT_WHITE, ULTIMATE, W},
};
#[derive(Debug, Default, Copy, Clone)]
pub struct Ready {
    pub skills: [bool; 2],
    pub target: Option<Hit>,
}
pub fn readiness(f: &Frame) -> Ready {
    let mut ready = Ready {
        target: crate::targeting::locate(f),
        ..Default::default()
    };
    for (slot, key) in ["box_skill", "box_ultimate"].iter().enumerate() {
        let Some(reg) = REGIONS.iter().find(|r| r.name == *key) else {
            continue;
        };
        let [x, y, w, h] = reg.rect;
        let blocked = f.words.iter().any(|word| {
            let dx = (word.x * W as f64 - (x + w / 2) as f64).abs();
            let dy = (word.y * H as f64 - (y + h / 2) as f64).abs();
            dx <= w as f64 * 0.75
                && dy <= h as f64 * 0.75
                && word.text.bytes().any(|b| b.is_ascii_digit())
        });
        if blocked {
            continue;
        }
        let lit = (y..y + h)
            .flat_map(|j| (x..x + w).map(move |i| 4 * (j * W + i)))
            .filter(|&i| {
                f.rgba[i..i + 3]
                    .iter()
                    .zip(TEXT_WHITE)
                    .all(|(&v, (l, h))| (l..=h).contains(&v))
            })
            .count();
        ready.skills[slot] = (4..w * h / 2).contains(&lit)
    }
    ready
}
#[derive(Default)]
pub struct Rotation {
    previous: Ready,
    locked: [bool; 2],
}
impl Rotation {
    pub fn choose(&mut self, now: Ready) -> u8 {
        let mut best = 0;
        for i in 0..2 {
            if !now.skills[i] && !self.previous.skills[i] {
                self.locked[i] = false
            }
            if now.skills[i]
                && self.previous.skills[i]
                && !self.locked[i]
                && ACTION_SCORES[i + 1] > ACTION_SCORES[best]
            {
                best = i + 1
            }
        }
        self.previous = now;
        [b'a', SKILL, ULTIMATE][best]
    }
    pub fn sent(&mut self, key: u8) {
        for (i, k) in [SKILL, ULTIMATE].iter().enumerate() {
            if *k == key {
                self.locked[i] = true
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priorities_and_cooldowns() {
        let mut f = Frame::new();
        for x in [1110, 1200] {
            f.rgba[(642 * W + x) * 4..(642 * W + x + 10) * 4].fill(255)
        }
        let ready = readiness(&f);
        assert_eq!(ready.skills, [true, true]);
        let mut rot = Rotation::default();
        assert_eq!(rot.choose(ready), b'a');
        assert_eq!(rot.choose(ready), ULTIMATE);
        rot.sent(ULTIMATE);
        assert_eq!(rot.choose(ready), SKILL);
        rot.sent(SKILL);
        assert_eq!(rot.choose(ready), b'a');
        f.words.push(crate::Word {
            text: "3.2".into(),
            x: 1208. / 1280.,
            y: 648. / 720.,
        });
        let cd = readiness(&f);
        assert_eq!(cd.skills, [true, false]);
        for _ in 0..2 {
            assert_eq!(rot.choose(cd), b'a')
        }
        assert_eq!(rot.choose(ready), b'a');
        assert_eq!(rot.choose(ready), ULTIMATE)
    }
}
