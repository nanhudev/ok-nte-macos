// SPDX-License-Identifier: GPL-3.0-only
use crate::{decide, same, Action, Plan, Window};
#[derive(Default)]
pub struct Session {
    window: Option<Window>,
    signature: Option<u64>,
    unchanged: u8,
    previous: Option<(Plan, u64)>,
    history: Vec<Plan>,
    direction: Option<i32>,
    controlled: bool,
    pub steps: usize,
    middle_clicks: usize,
    pub last: Option<Plan>,
}
impl Session {
    pub fn changed(&self, signature: u64) -> bool {
        self.signature != Some(signature)
    }
    pub fn check_frozen(&mut self, signature: u64) -> Result<(), String> {
        if self.signature.replace(signature) == Some(signature) && self.steps > 0 {
            self.unchanged = self.unchanged.saturating_add(1);
            if self.unchanged >= 3 {
                return Err("Identical frames after input. Capture may be frozen.".into());
            }
        } else {
            self.unchanged = 0
        }
        Ok(())
    }
    pub fn confirm(&mut self, w: Window, p: Plan, ms: u64) -> Result<bool, String> {
        if self.window.get_or_insert(w) != &w {
            return Err("Window changed".into());
        }
        let prior = self.previous.replace((p, ms));
        let Some((prev, then)) = prior else {
            return Ok(false);
        };
        if ms < then || ms - then > 2000 {
            return Ok(false);
        }
        if let (Plan::Bar(a), Plan::Bar(b)) = (prev, p) {
            return Ok(a.center.abs_diff(b.center) < 80 && a.width.abs_diff(b.width) < 40);
        }
        Ok(same(prev, p))
    }
    pub fn action(&self, mode: &str, p: Plan, combo: &[u8]) -> Result<Option<Action>, String> {
        if mode == "fish" {
            match p {
                Plan::WaitBite if self.last != Some(Plan::Cast) => return Ok(None),
                Plan::Bar(bar)
                    if matches!(self.last, Some(Plan::Cast | Plan::WaitBite | Plan::Bar(_))) =>
                {
                    return Ok(bar.control(self.direction).map(|(k, t)| Action::Hold(k, t)))
                }
                _ => {}
            }
        }
        if mode == "frenzy"
            && matches!(self.last, Some(Plan::Frenzy(_)))
            && matches!(p, Plan::Frenzy(_))
        {
            return Ok(Some(Action::Click(640, 274)));
        }
        let a = decide(mode, p, self.steps - self.middle_clicks, combo);
        if a.is_some()
            && !matches!(mode, "combat" | "frenzy")
            && self.history.iter().any(|&v| same(v, p))
        {
            return Err("No confirmed change. Stopped before repeat.".into());
        }
        Ok(a)
    }
    pub fn posted(&mut self, p: Plan, a: &Action) {
        self.steps += 1;
        if matches!(a, Action::Middle) {
            self.middle_clicks += 1;
        }
        self.last = Some(p);
        if let Action::Hold(k, _) = a {
            self.direction = Some(*k);
            self.controlled = true
        }
        if !matches!(p, Plan::Fight | Plan::Boss | Plan::Frenzy(_) | Plan::Bar(_)) {
            self.history.push(p)
        }
        if matches!((p, a), (Plan::Frenzy(_), Action::Click(..))) {
            self.last = Some(Plan::Panel("frenzy-cast"))
        }
        if !matches!(p, Plan::Fight | Plan::Boss | Plan::Bar(_)) {
            self.previous = None
        }
    }
    pub fn confirmed_result(&self, p: Plan) -> bool {
        match (self.last, p) {
            (Some(Plan::Gift(x, _)), Plan::Claimed(bits)) => crate::vision::CHESTS
                .iter()
                .enumerate()
                .any(|(i, &cx)| cx == usize::from(x) && bits & (1 << i) != 0),
            (Some(Plan::Bar(_)), Plan::Panel("fish-result")) => self.controlled,
            _ => false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternating_duplicate_and_stale_window() {
        let w = Window {
            wid: 22,
            pid: 42,
            ..Default::default()
        };
        let mut s = Session::default();
        let a = Plan::Claim(302, 551);
        let b = Plan::Claim(509, 550);
        assert!(!s.confirm(w, a, 0).unwrap());
        assert!(!s.confirm(w, a, 2500).unwrap());
        assert!(s.confirm(w, a, 2700).unwrap());
        for p in [a, b] {
            let act = s.action("daily", p, b"a").unwrap().unwrap();
            s.posted(p, &act);
        }
        assert!(s.action("daily", Plan::Claim(303, 549), b"a").is_err());
        assert!(s.confirm(Window { pid: 43, ..w }, b, 2800).is_err());
    }
    #[test]
    fn middle_click_preserves_rotation_and_counts_for_freeze_checks() {
        let mut state = Session::default();
        state.posted(Plan::Fight, &Action::Middle);
        assert_eq!(state.steps, 1);
        let next = || state.action("combat", Plan::Fight, b"ea").unwrap();
        assert_eq!(next(), Some(Action::Key(14)));
        state.posted(Plan::Fight, &Action::Key(14));
        state.posted(Plan::Fight, &Action::Middle);
        assert_eq!(
            state.action("combat", Plan::Fight, b"ea").unwrap(),
            Some(Action::Click(640, 360))
        );
    }
    #[test]
    fn unchanged_after_input() {
        let mut state = Session::default();
        assert!(state.changed(1));
        for _ in 0..10 {
            state.check_frozen(1).unwrap();
            assert!(!state.changed(1));
            assert!(state.changed(2));
        }
        state.posted(Plan::Fight, &Action::Key(14));
        state.check_frozen(1).unwrap();
        state.check_frozen(1).unwrap();
        state.check_frozen(2).unwrap();
        state.check_frozen(2).unwrap();
        state.check_frozen(2).unwrap();
        assert!(state.check_frozen(2).is_err());
    }
    #[test]
    fn noisy_stream() {
        let mut s = Session::default();
        let w = Window::default();
        for i in 0..100000 {
            let p = if i % 2 == 0 {
                Plan::Unknown
            } else {
                Plan::Boss
            };
            assert!(!s.confirm(w, p, i * 100).unwrap())
        }
        assert_eq!(s.steps, 0);
    }
    #[test]
    fn fish_requires_cast() {
        let mut s = Session::default();
        let bar = Plan::Bar(crate::fishing::Bar {
            pointer: 40,
            center: 60,
            width: 100,
        });
        for plan in [Plan::WaitBite, bar] {
            assert!(s.action("fish", plan, b"a").unwrap().is_none())
        }
        for plan in [Plan::Cast, Plan::WaitBite, bar] {
            let act = s.action("fish", plan, b"a").unwrap().unwrap();
            s.posted(plan, &act)
        }
        assert!(s.confirmed_result(Plan::Panel("fish-result")));
        assert!(!s.confirmed_result(Plan::Unknown));
    }
}
