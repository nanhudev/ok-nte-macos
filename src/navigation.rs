// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    templates::find,
    vision::{Frame, Plan, MAIL_ICON, MAIL_MENU, PASS_MISSION},
    Action,
};
pub fn classify(f: &Frame, p: Plan) -> Plan {
    use Plan::*;
    let hit = |name| find(f, name).filter(|h| h.score >= 0.92);
    let has = |name| hit(name).is_some();
    match p {
        Guide if has("f1_panel") => {
            if let Some(h) = hit("f1_activity") {
                return ActivityTab(h.x, h.y);
            }
        }
        Unknown
            if has("health_bar_slash")
                && (has("is_current_char") || has("mini_map_arrow"))
                && has("char_1_text")
                && has("char_2_text")
                && !has("exit_1")
                && !has("exit_2") =>
        {
            return World
        }
        Unknown if has("box_all_esc_options") && has("esc_option") => {
            let [x, y] = MAIL_MENU.map(usize::from);
            if f.signature(MAIL_ICON, 12, x - 18, y - 17..y - 12) {
                return MailMenu;
            }
        }
        Unknown if has("f2_panel") && !has("f2_mission_panel") => return PassTab,
        _ => (),
    }
    p
}
pub fn step(mode: &str, last: Option<Plan>, p: Plan) -> Option<Action> {
    use Plan::*;
    match (mode, last, p) {
        ("daily", None, World) => Some(Action::Key(122)), // F1
        ("pass", None, World) => Some(Action::Key(120)),  // F2
        ("mail", None, World) => Some(Action::Key(53)),   // Escape
        ("daily", Some(World) | None, ActivityTab(x, y)) => Some(Action::Click(x, y)),
        ("mail", Some(World) | None, MailMenu) => Some(Action::Click(MAIL_MENU[0], MAIL_MENU[1])),
        ("pass", Some(World) | None, PassTab) => {
            Some(Action::Click(PASS_MISSION[0], PASS_MISSION[1]))
        }
        _ => None,
    }
}
// Each file represents a settled scene. This route simulator has no input sink.
pub fn replay(mode: &str, files: &[String]) -> Result<(), String> {
    if !matches!(mode, "daily" | "mail" | "pass") {
        return Err("Invalid route".into());
    }
    let mut state = crate::session::Session::default();
    for (i, path) in files.iter().enumerate() {
        let (_, mut f) = crate::read_frame(Some(path), true)?;
        f.words.clear(); // Deterministic pixels only, independent of Vision availability.
        let p = classify(&f, f.plan());
        let nav = step(mode, state.last, p);
        let moving = nav.is_some();
        if let Some(a) = nav.or(state.action(mode, p, b"a")?) {
            println!("{} {p:?} -> {a:?}", i + 1);
            state.posted(p, &a);
            if !moving && mode != "daily" {
                return Ok(());
            }
        } else {
            println!("{} {p:?} -> stop", i + 1);
            break;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_reentry_or_crossovers() {
        use Plan::*;
        for mode in ["daily", "pass", "mail"] {
            assert!(step(mode, None, World).is_some());
            assert!(step(mode, Some(World), World).is_none());
            for p in [
                Entry,
                Stop,
                Fight,
                Boss,
                Unknown,
                Panel("heist"),
                Panel("map"),
            ] {
                assert_eq!(step(mode, None, p), None);
                assert_eq!(step(mode, Some(World), p), None)
            }
        }
        assert_eq!(step("daily", Some(World), MailMenu), None);
        assert_eq!(step("mail", Some(World), PassTab), None);
        assert_eq!(step("pass", Some(World), ActivityTab(60, 220)), None);
        assert_eq!(
            step("daily", Some(Claim(301, 551)), ActivityTab(60, 220)),
            None
        );
    }
    #[test]
    #[ignore = "requires the upstream world and menu fixtures"]
    fn from_world() {
        let base = std::path::PathBuf::from(std::env::var_os("NTE_UPSTREAM").unwrap())
            .join("ok_templates");
        let fixture = |n: u8| {
            let (_, mut f) =
                crate::read_frame(Some(base.join(format!("{n}.png")).to_str().unwrap()), true)
                    .unwrap();
            f.words.clear();
            let p = classify(&f, f.plan());
            f.words.push(crate::Word {
                text: "登录".into(),
                x: 0.1,
                y: 0.1,
            });
            assert_eq!(classify(&f, f.plan()), Plan::Stop);
            p
        };
        let world = fixture(0);
        assert_eq!(fixture(1), Plan::World);
        assert_eq!(world, Plan::World);
        for (mode, middle, last, key) in [("daily", 51, 9, 122), ("mail", 11, 3, 53)] {
            assert_eq!(step(mode, None, world), Some(Action::Key(key)));
            let entry = fixture(middle);
            assert!(
                matches!(step(mode, Some(world), entry), Some(Action::Click(..))),
                "{entry:?}"
            );
            assert!(matches!(
                crate::decide(mode, fixture(last), 2, b"a"),
                Some(Action::Click(..))
            ));
        }
        for n in [2, 5, 8, 9, 14, 21, 24, 31, 34, 37, 43, 47, 57, 58] {
            let p = fixture(n);
            assert!(step("daily", None, p).is_none(), "{n} {p:?}");
        }
    }
}
