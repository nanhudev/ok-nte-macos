// SPDX-License-Identifier: GPL-3.0-only
// Adapt CombatCheck.find_target and target_enemy to the Mac capture path.
// Use the COCO descriptor in place of the Windows OpenVINO detector.
use crate::{
    templates::{Hit, REGIONS},
    vision::{Frame, Plan, TARGET_MASK, TARGET_ROI, TARGET_TIMEOUT_MS, W},
};

pub fn locate(f: &Frame) -> Option<Hit> {
    let target = REGIONS.iter().find(|r| r.name == "target")?;
    let [_, _, w, h] = target.rect;
    let [left, top, right, bottom] = TARGET_ROI;
    let [mx, my, ex, ey] = TARGET_MASK;
    let light = |i: usize| {
        let rgb = &f.rgba[4 * i..];
        u16::from(rgb[0]) + u16::from(rgb[1]) + u16::from(rgb[2])
    };
    let mut best = None;
    let mut threshold = 0.80;
    // Look for a white core separated from the outer diamond by a dark
    // ring. Score only those candidates, independent of the annotation x,y.
    for y in top..=bottom - h {
        for x in left..=right - w {
            if x < ex && y < ey && x + w > mx && y + h > my {
                continue;
            }
            let i = (y + h / 2) * W + x + w / 2;
            let center = light(i);
            if center < 3 * 175 || light(i - 1 - W) < 3 * 150 {
                continue;
            }
            let rim = light(i - 3) + light(i + 2) + light(i - 3 * W) + light(i + 2 * W);
            if rim + 4 * 3 * 40 >= center * 4 {
                continue;
            }
            let score = target.score(f, x, y, w, h);
            if score >= threshold {
                best = Some(Hit {
                    x: (x + w / 2) as u16,
                    y: (y + h / 2) as u16,
                    score,
                });
                threshold = score;
            }
        }
    }
    best
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Wait,
    Acquire,
    Attack,
}
pub const TIMEOUT: &str = "Lock-on marker unconfirmed. Stopped without another middle click.";

#[derive(Default)]
pub struct Tracker {
    last_seen: Option<Hit>,
    missing_since: Option<u64>,
    pending: Option<u64>,
    tracked: bool,
}
impl Tracker {
    // A posted event is never proof of a lock. Wait for two nearby marks.
    pub fn observe(
        &mut self,
        plan: Plan,
        confirmed: bool,
        marker: Option<Hit>,
        ms: u64,
    ) -> Result<Decision, String> {
        use Decision::*;
        if self
            .pending
            .is_some_and(|start| ms.saturating_sub(start) >= TARGET_TIMEOUT_MS)
        {
            return Err(TIMEOUT.into());
        }
        if !confirmed || !matches!(plan, Plan::Fight | Plan::Boss) {
            self.last_seen = None;
            self.missing_since = None;
        }
        if !matches!(plan, Plan::Fight | Plan::Boss) {
            return Ok(Wait);
        }
        if let Some(hit) = marker {
            self.missing_since = None;
            let prev = self.last_seen.replace(hit);
            let near = |old: Hit| old.x.abs_diff(hit.x) <= 160 && old.y.abs_diff(hit.y) <= 100;
            if prev.is_some_and(near) {
                self.pending = None;
                self.tracked = true;
                return Ok(Attack);
            }
            return Ok(Wait);
        }
        self.last_seen = None;
        let elapsed = ms.saturating_sub(*self.missing_since.get_or_insert(ms));
        let grace = if self.tracked { 500 } else { 100 };
        if !confirmed || self.pending.is_some() || elapsed < grace {
            return Ok(Wait);
        }
        Ok(Acquire)
    }
    pub fn posted(&mut self, ms: u64) {
        self.pending = Some(ms);
        self.missing_since = None;
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    fn mark(x: u16) -> Option<Hit> {
        Some(Hit {
            x,
            y: 329,
            score: 0.95,
        })
    }
    #[test]
    fn lock_requires_visual_confirmation_and_debounces_loss() {
        let mut t = Tracker::default();
        let p = Plan::Fight;
        assert_eq!(t.observe(p, false, None, 0).unwrap(), Wait);
        assert_eq!(t.observe(p, true, None, 200).unwrap(), Acquire);
        t.posted(250);
        assert_eq!(t.observe(p, true, None, 800).unwrap(), Wait);
        assert_eq!(t.observe(p, true, mark(300), 950).unwrap(), Wait);
        assert_eq!(t.observe(p, true, mark(660), 1100).unwrap(), Wait);
        assert_eq!(t.observe(p, true, mark(651), 1300).unwrap(), Attack);
        assert!(!t.pending());
        assert_eq!(t.observe(p, true, None, 1500).unwrap(), Wait);
        assert_eq!(t.observe(p, true, None, 1800).unwrap(), Wait);
        assert_eq!(t.observe(p, true, None, 2000).unwrap(), Acquire);
    }
    #[test]
    fn never_toggle_an_existing_lock_or_operate_on_other_screens() {
        let mut t = Tracker::default();
        let boss = Plan::Boss;
        assert_eq!(t.observe(boss, false, mark(300), 0).unwrap(), Wait);
        assert_eq!(t.observe(boss, true, mark(310), 100).unwrap(), Attack);
        for p in [
            Plan::Entry,
            Plan::Stop,
            Plan::Unknown,
            Plan::Daily,
            Plan::World,
        ] {
            assert_eq!(t.observe(p, true, mark(310), 200).unwrap(), Wait);
            assert_eq!(t.observe(p, true, None, 330).unwrap(), Wait);
        }
        assert_eq!(t.observe(boss, false, mark(310), 5000).unwrap(), Wait);
    }
    #[test]
    fn repeated_capture_cannot_confirm_attack_or_mid_click() {
        let mut tracker = Tracker::default();
        let mut state = crate::session::Session::default();
        let w = crate::Window::default();
        let mut tick = |ms, hash, marker| {
            let fresh = state.changed(hash);
            state.check_frozen(hash).unwrap();
            let p = Plan::Boss;
            let ready = state.confirm(w, p, ms).unwrap();
            tracker.observe(p, ready && fresh, marker, ms).unwrap()
        };
        assert_eq!(tick(0, 1, None), Wait);
        assert_eq!(tick(200, 1, None), Wait);
        assert_eq!(tick(400, 2, mark(250)), Wait);
        assert_eq!(tick(600, 2, mark(250)), Wait);
        assert_eq!(tick(800, 3, mark(252)), Attack);
    }
    #[test]
    fn missing_marker_times_out_without_retry() {
        let mut t = Tracker::default();
        t.posted(5);
        for ms in (6..2005).step_by(25) {
            assert_eq!(t.observe(Plan::Fight, true, None, ms).unwrap(), Wait);
        }
        let decision = t.observe(Plan::Fight, true, mark(400), 2005);
        assert_eq!(decision.unwrap_err(), TIMEOUT);
    }
    #[test]
    #[ignore = "requires the pinned ok-nte checkout"]
    fn moving_target_and_minimap() {
        let base = std::path::PathBuf::from(std::env::var_os("NTE_UPSTREAM").unwrap());
        let load = |name: &str| crate::pixels(base.join(name).to_str().unwrap()).unwrap();
        let mut f = load("ok_templates/12.png");
        let hit = locate(&f).expect("annotated target");
        assert_eq!((hit.x, hit.y), (559, 329));
        let mut blank = Frame::new();
        for (x, y) in [(140, 120), (1000, 400)] {
            for j in 0..10 {
                let i = ((324 + j) * W + 554) * 4;
                let dest = ((y + j) * W + x) * 4;
                blank.rgba[dest..dest + 40].copy_from_slice(&f.rgba[i..i + 40]);
            }
            if x == 140 {
                assert!(locate(&blank).is_none());
            }
        }
        let moved = locate(&blank).unwrap();
        assert_eq!((moved.x, moved.y), (1005, 405));
        for j in 324..334 {
            f.rgba[4 * (j * W + 554)..4 * (j * W + 564)].fill(0);
        }
        assert!(locate(&f).is_none());
        // The two Boss files are copies of one image. The diamond is on
        // the belt, independent of the original descriptor's source frame.
        for name in ["ok_templates/2.png", "tests/images/04.png"] {
            let boss = load(name);
            let found = locate(&boss).expect("Boss belt target");
            assert_eq!((found.x, found.y), (634, 447));
        }
        let night = locate(&load("tests/images/03.png")).expect("target on dark enemy");
        assert_eq!((night.x, night.y), (617, 338));
        let mut hits = Vec::new();
        for name in [
            "ok_templates/31.png",
            "ok_templates/37.png",
            "ok_templates/43.png",
            "ok_templates/47.png",
        ] {
            if let Some(hit) = locate(&load(name)) {
                hits.push((name, hit));
            }
        }
        assert!(hits.is_empty(), "{hits:?}");
    }
}
