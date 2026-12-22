// SPDX-License-Identifier: GPL-3.0-only
mod combat;
mod diagnostics;
mod fishing;
mod navigation;
mod rhythm;
mod routine;
mod scenes;
mod session;
mod targeting;
mod templates;
mod vision;
use std::{
    env,
    ffi::{c_char, c_void, CStr, CString},
    process::ExitCode,
    ptr, thread,
    time::{Duration, Instant},
};
use vision::{Frame, Plan, Word, ARC, H, SKILL, ULTIMATE, W};
#[repr(C)]
#[derive(Default, Debug, Copy, Clone, PartialEq)]
struct Window {
    wid: u32,
    pid: i32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
extern "C" {
    fn handle_interrupts();
    fn combat_report(text: *const c_char);
    fn permissions() -> i32;
    fn app_panel() -> i32;
    fn cancelled() -> i32;
    fn observe(
        path: *const c_char,
        read_only: i32,
        window: *mut Window,
        pixels: *mut u8,
        cb: Option<extern "C" fn(*mut c_void, *const c_char, f64, f64, f32)>,
        ctx: *mut c_void,
    ) -> i32;
    fn send_action(w: Window, x: f64, y: f64, key: i32, bg: i32, hold: u32) -> i32;
}
extern "C" fn word(ctx: *mut c_void, text: *const c_char, x: f64, y: f64, conf: f32) {
    if conf < 0.35 || text.is_null() {
        return;
    }
    // observe calls synchronously with a pointer to this frame's words.
    let lines = unsafe { &mut *ctx.cast::<Vec<Word>>() };
    let text = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .split_whitespace()
        .collect();
    lines.push(Word { text, x, y })
}
fn scan(path: Option<&str>) -> Result<(Window, Plan), String> {
    scan_mode(path, true, false, false).map(|(w, p, ..)| (w, p))
}
fn scan_mode(
    path: Option<&str>,
    read_only: bool,
    fishing: bool,
    navigate: bool,
) -> Result<(Window, Plan, combat::Ready, u64), String> {
    let (window, f) = read_frame(path, read_only)?;
    let plan = f.plan_in_session(fishing);
    let plan = if navigate {
        navigation::classify(&f, plan)
    } else {
        plan
    };
    if path.is_none()
        && matches!(
            plan,
            Plan::Daily | Plan::Claim(..) | Plan::Gift(..) | Plan::Claimed(_)
        )
    {
        let (score, spent) = f.progress();
        eprintln!(
            "Activity {score:?}, spent {spent:?}, remaining {:?}",
            vision::remaining(score, spent, vision::DAILY_STAMINA_REQUIREMENT)
        );
    }
    let ready = if matches!(plan, Plan::Fight | Plan::Boss) {
        combat::readiness(&f)
    } else {
        combat::Ready::default()
    };
    let signature = if read_only {
        0
    } else {
        f.signature_hash()
    };
    Ok((window, plan, ready, signature))
}
fn read_frame(path: Option<&str>, read_only: bool) -> Result<(Window, Frame), String> {
    decode(path, read_only, true)
}
// Pixel-only fixtures never request a live window or invoke Vision.
fn pixels(path: &str) -> Result<Frame, String> {
    decode(Some(path), true, false).map(|(_, f)| f)
}
fn decode(path: Option<&str>, read_only: bool, ocr: bool) -> Result<(Window, Frame), String> {
    let mut f = Frame::new();
    let mut window = Window::default();
    let p = path
        .map(CString::new)
        .transpose()
        .map_err(|_| "Invalid file name")?;
    let code = unsafe {
        observe(
            p.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            i32::from(read_only),
            &mut window,
            f.rgba.as_mut_ptr(),
            if ocr || p.is_none() { Some(word) } else { None },
            ptr::addr_of_mut!(f.words).cast(),
        )
    };
    if code > 0 && path.is_none() {
        return Err("Vision unavailable; live actions disabled.".into());
    }
    if code < 0 {
        return Err(format!(
            "Capture/OCR failed ({code}). Check window, image and permissions."
        ));
    }
    if path.is_none() && !read_only && f.words.is_empty() {
        return Err("No usable OCR results. Input blocked.".into());
    }
    if path.is_none() && window.wid == 0 {
        if !read_only {
            return Err("Window is off screen. Input blocked.".into());
        }
        eprintln!("Off-screen capture. Frame may be stale. Read-only.");
    }
    if path.is_some() && env::var_os("NTE_DEBUG_FIXTURE").is_some() {
        for w in f.words.iter().filter(|w| w.y < 0.16 || w.y > 0.69) {
            eprintln!("{} {:.3} {:.3}", w.text, w.x, w.y)
        }
    }
    Ok((window, f))
}
#[derive(Debug, PartialEq)]
enum Action {
    Middle,
    Click(u16, u16),
    Key(i32),
    Hold(i32, u32),
}
fn decide(mode: &str, p: Plan, step: usize, combo: &[u8]) -> Option<Action> {
    use Plan::*;
    match (mode, p) {
        ("daily", Claim(x, y) | Gift(x, y)) | ("mail", Mail(x, y)) => Some(Action::Click(x, y)),
        ("story", Skip(x, y))
        | ("travel", Travel(x, y))
        | ("fountain", Sign(x, y))
        | ("pass", Pass(x, y)) => Some(Action::Click(x, y)),
        ("story", Advance) => Some(Action::Key(49)),
        ("fish", Cast | WaitBite) => Some(Action::Key(3)),
        ("frenzy", Frenzy(k)) => Some(Action::Key(k)),
        ("combat", Fight | Boss) => match combo[step % combo.len()] {
            b'a' => Some(Action::Click(640, 360)),
            SKILL => Some(Action::Key(14)),
            ULTIMATE => Some(Action::Key(12)),
            ARC => Some(Action::Key(15)),
            _ => None,
        },
        _ => None,
    }
}
fn same(a: Plan, b: Plan) -> bool {
    use Plan::*;
    match (a, b) {
        (Claim(x, y), Claim(u, v)) | (Mail(x, y), Mail(u, v)) | (Gift(x, y), Gift(u, v)) => {
            x.abs_diff(u) < 6 && y.abs_diff(v) < 6
        }
        _ => a == b,
    }
}
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() && unsafe { app_panel() } == 1 {
        return Ok(());
    }
    unsafe { handle_interrupts() }
    dispatch(args)
}
#[no_mangle]
extern "C" fn start_task(which: i32) -> i32 {
    if which == 15 {
        let message = diagnostics::sample(10).unwrap_or_else(|e| e);
        let Ok(report) = CString::new(message) else {
            return -1;
        };
        unsafe { combat_report(report.as_ptr()) }
        return 27;
    }
    let mode = match which {
        0 => "inspect",
        1 => "daily",
        2 => "mail",
        3 => "combat",
        4 => "story",
        5 => "travel",
        6 => "fountain",
        7 => "pass",
        8 => "fish",
        9 => "frenzy",
        10 | 14 => "combat",
        11 => "daily",
        12 => "mail",
        13 => "pass",
        _ => return -1,
    };
    if which == 0 {
        return match scan_mode(None, true, false, false) {
            Ok((_, p, ready, _)) => match p {
                Plan::Entry => 16,
                Plan::Stop => 17,
                Plan::Claimed(bits) => 100 + i32::from(bits),
                Plan::Daily => 10,
                Plan::Claim(..) => 11,
                Plan::Gift(..) => 12,
                Plan::Mail(..) => 13,
                Plan::Fight | Plan::Boss if ready.target.is_some() => 25,
                Plan::Fight | Plan::Boss => 14,
                Plan::Skip(..) | Plan::Advance => 18,
                Plan::Travel(..) => 19,
                Plan::Sign(..) => 20,
                Plan::Pass(..) => 21,
                Plan::Cast | Plan::WaitBite | Plan::Bar(_) => 22,
                Plan::Frenzy(_) => 23,
                Plan::Panel(_) => 24,
                _ => 15,
            },
            Err(_) => -1,
        };
    }
    let mut opts = vec![
        mode.into(),
        "--execute".into(),
        "--background".into(),
        "--seconds=30".into(),
        if matches!(which, 10 | 14) {
            "--combo=auto".into()
        } else {
            "--combo=a".into()
        },
    ];
    if (11..=13).contains(&which) {
        opts.push("--navigate".into())
    } else if which == 14 {
        opts.push("--lock-on".into())
    }
    match dispatch(opts) {
        Ok(()) => 0,
        Err(e) if e == targeting::TIMEOUT => 26,
        Err(_) => -1,
    }
}
fn dispatch(args: Vec<String>) -> Result<(), String> {
    let mode = args.first().map(String::as_str).unwrap_or("help");
    match mode {
        "help" | "--help" | "-h" => {
            println!("nte-mac doctor | combat-check [--seconds=1..300] | catalog | route-replay MODE FILE... | rhythm-replay MS=FILE... | routine [ID|-ID ...] | features FILE... | replay FILE... | inspect | daily | mail | combat | story | travel | fountain | pass | fish | frenzy\nLive modes observe once unless --execute. Optional --background, --navigate (daily/mail/pass), --lock-on (combat only), --seconds=1..300, --combo=aeaar or --combo=auto. Ctrl-C stops.");
            return Ok(());
        }
        "combat-check" => return diagnostics::run(&args[1..]),
        "route-replay" if args.len() > 2 => return navigation::replay(&args[1], &args[2..]),
        "rhythm-replay" if args.len() > 1 => return rhythm::replay(&args[1..]),
        "routine" => return routine::preview(&args[1..]),
        "catalog" if args.len() == 1 => {
            templates::inventory();
            return Ok(());
        }
        "features" if args.len() > 1 => {
            for path in &args[1..] {
                let (_, f) = read_frame(Some(path), true)?;
                let plan = f.plan();
                println!("Plan {plan:?}");
                if matches!(plan, Plan::Fight | Plan::Boss) {
                    println!("Lock marker {:?}", targeting::locate(&f));
                }
                templates::report(&f);
            }
            return Ok(());
        }
        "doctor" => {
            let flags = unsafe { permissions() };
            println!(
                "Screen capture: {} | Accessibility: {}",
                flags & 1 != 0,
                flags & 2 != 0
            );
            return Ok(());
        }
        "replay" if args.len() > 1 => {
            for path in &args[1..] {
                println!("{:?}", scan(Some(path))?.1)
            }
            return Ok(());
        }
        "inspect" | "daily" | "mail" | "combat" | "story" | "travel" | "fountain" | "pass"
        | "fish" | "frenzy" => {}
        _ => return Err("Unknown mode or missing file. See --help".into()),
    }
    let (mut execute, mut bg, mut seconds, mut combo) = (false, false, 30u64, "a");
    let mut navigate = false;
    let mut lock_on = false;
    for opt in &args[1..] {
        match opt.as_str() {
            "--execute" => execute = true,
            "--background" => bg = true,
            "--navigate" => navigate = true,
            "--lock-on" if mode == "combat" => lock_on = true,
            _ if opt.starts_with("--seconds=") => {
                seconds = opt[10..].parse().map_err(|_| "Invalid seconds")?
            }
            _ if opt.starts_with("--combo=") => combo = &opt[8..],
            _ => return Err("Unknown flag".into()),
        }
    }
    if !(1..=300).contains(&seconds)
        || (navigate && !matches!(mode, "mail" | "daily" | "pass"))
        || combo.is_empty()
        || combo.len() > 64
        || (combo != "auto" && !combo.bytes().all(|b| b"aeqr".contains(&b)))
        || (combo == "auto" && mode != "combat")
        || mode == "inspect" && execute
    {
        return Err("Invalid options".into());
    }
    if execute && cfg!(feature = "inspect-only") {
        return Err("This build only supports inspection.".into());
    }
    let flags = unsafe { permissions() };
    if flags & 1 == 0 || execute && flags & 2 == 0 {
        return Err("Missing permission. See doctor.".into());
    }
    let start = Instant::now();
    let limit = Duration::from_secs(seconds);
    let mut rotation = combat::Rotation::default();
    let mut state = session::Session::default();
    let mut tracker = targeting::Tracker::default();
    let mut missing: Option<Instant> = None;
    while start.elapsed() < limit && unsafe { cancelled() } == 0 {
        let before = Instant::now();
        let (w, p, skills, signature) =
            scan_mode(None, !execute, mode == "fish" && state.steps > 0, navigate)?;
        if execute && before.elapsed() > Duration::from_millis(1500) {
            return Err("Frame too old".into());
        }
        let auto = [rotation.choose(skills)];
        let sequence = if combo == "auto" {
            &auto[..]
        } else {
            combo.as_bytes()
        };
        println!("Observation {p:?}");
        if matches!(p, Plan::Fight | Plan::Boss) {
            println!("Lock marker {:?}", skills.target);
        }
        if combo == "auto" {
            let key = auto[0] as char;
            println!("Skills {:?}, suggested key {key}", skills.skills)
        }
        if !execute {
            return Ok(());
        }
        if matches!(p, Plan::Stop | Plan::Entry) {
            return Err("Protected screen".into());
        }
        let fresh = state.changed(signature);
        state.check_frozen(signature)?;
        let ms = start.elapsed().as_millis() as u64;
        let ready = state.confirm(w, p, ms)?;
        let mut acquire = false;
        if lock_on {
            let decision = tracker.observe(p, ready && fresh, skills.target, ms)?;
            if matches!(p, Plan::Fight | Plan::Boss) {
                match decision {
                    targeting::Decision::Wait => {
                        thread::sleep(Duration::from_millis(95));
                        continue;
                    }
                    targeting::Decision::Acquire => acquire = true,
                    targeting::Decision::Attack => {}
                }
            }
        }
        if mode == "combat" && state.steps > 0 && p == Plan::Unknown {
            if missing.get_or_insert_with(Instant::now).elapsed()
                >= Duration::from_millis(vision::UNCERTAIN_MS)
            {
                break;
            }
            thread::sleep(Duration::from_millis(85));
            continue;
        }
        missing = None;
        if !ready {
            thread::sleep(Duration::from_millis(95));
            continue;
        }
        if state.confirmed_result(p) {
            println!("Result indicator confirmed in two frames. Verify inventory in game.");
            return Ok(());
        }
        if mode == "fish" && matches!(p, Plan::WaitBite) && state.last == Some(p) {
            thread::sleep(Duration::from_millis(160));
            continue;
        }
        let nav = if navigate {
            navigation::step(mode, state.last, p)
        } else {
            None
        };
        let moving = nav.is_some();
        let next = if acquire {
            Some(Action::Middle)
        } else {
            nav.or(state.action(mode, p, sequence)?)
        };
        let Some(action) = next else {
            if mode == "fish" && matches!(p, Plan::Bar(_)) && state.steps > 0 {
                thread::sleep(Duration::from_millis(30));
                continue;
            }
            if state.last.is_some() {
                return Err("Scene changed. Check outcome in game.".into());
            }
            return Err("No action matched this page.".into());
        };
        if start.elapsed() >= limit || unsafe { cancelled() } != 0 {
            break;
        }
        let (x, y, k, t) = match action {
            Action::Middle => (0.5, 0.5, -2, 42),
            Action::Key(k) => (0., 0., k, 42),
            Action::Hold(k, t) => (0., 0., k, t),
            Action::Click(x, y) => (x as f64 / W as f64, y as f64 / H as f64, -1, 42),
        };
        if unsafe { send_action(w, x, y, k, bg as i32, t) } != 1 {
            return Err("Focus, permission or geometry changed".into());
        }
        println!("Posted {action:?}. Delivery unverified.");
        if acquire {
            tracker.posted(start.elapsed().as_millis() as u64);
        } else if combo == "auto" {
            rotation.sent(auto[0])
        }
        state.posted(p, &action);
        if !moving && matches!(mode, "mail" | "travel" | "story" | "fountain" | "pass")
            || mode == "daily" && state.steps >= 12
        {
            break;
        }
        let delay = match mode {
            "combat" if acquire => 300,
            "combat" => 130,
            "fish" if matches!(p, Plan::Bar(_)) => 25,
            "frenzy" => 100,
            "fish" => 350,
            _ => 950,
        };
        for _ in 0..delay / 5 {
            if start.elapsed() >= limit || unsafe { cancelled() } != 0 {
                break;
            }
            thread::sleep(Duration::from_millis(5))
        }
    }
    if tracker.pending() {
        return Err(targeting::TIMEOUT.into());
    }
    println!(
        "Stopped after {} inputs. Verify rewards in game.",
        state.steps
    );
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_are_disjoint() {
        for p in [
            Plan::Entry,
            Plan::Claimed(31),
            Plan::Unknown,
            Plan::Stop,
            Plan::Guide,
            Plan::Daily,
            Plan::Claim(1, 1),
            Plan::Mail(1, 1),
            Plan::Gift(1, 1),
        ] {
            assert_eq!(decide("combat", p, 0, b"a"), None)
        }
        assert_eq!(decide("mail", Plan::Fight, 0, b"a"), None);
        assert_eq!(decide("daily", Plan::Mail(1, 1), 0, b"a"), None);
        assert_eq!(
            decide("daily", Plan::Claim(311, 553), 0, b"a"),
            Some(Action::Click(311, 553))
        );
    }
    #[test]
    fn stamina_rules() {
        use vision::remaining;
        assert_eq!(remaining(None, None, 180), None);
        assert_eq!(remaining(Some(100), None, 180), Some(0));
        assert_eq!(remaining(None, Some(180), 200), Some(0));
        assert_eq!(remaining(Some(40), Some(60), 180), Some(120));
        assert_eq!(remaining(None, Some(80), 80), Some(0));
    }
    #[test]
    fn jitter_is_bounded() {
        assert!(same(Plan::Claim(11, 12), Plan::Claim(14, 13)));
        assert!(!same(Plan::Claim(11, 12), Plan::Claim(40, 13)));
        assert!(!same(Plan::Boss, Plan::Fight));
    }
    #[test]
    fn skill_rotation() {
        assert_eq!(
            decide("combat", Plan::Boss, 5, b"ae"),
            Some(Action::Key(14))
        );
        assert_eq!(
            decide("combat", Plan::Fight, 2, b"ae"),
            Some(Action::Click(640, 360))
        )
    }
    #[test]
    fn paused_blocks_combat() {
        let mut f = Frame::new();
        f.words.push(Word {
            text: "继续挑战".into(),
            x: 0.3,
            y: 0.6,
        });
        assert_eq!(f.plan(), Plan::Stop)
    }
    #[test]
    fn protected_screens_never_trigger_actions() {
        for label in [
            "进入游戏",
            "选择主角",
            "创建角色",
            "登录",
            "确认购买",
            "十连",
            "消耗异晶",
            "充值",
            "验证码",
            "抽取",
        ] {
            let mut frame = Frame::new();
            frame.words.push(Word {
                text: label.into(),
                x: 0.5,
                y: 0.8,
            });
            frame.words.push(Word {
                text: "邮件".into(),
                x: 0.1,
                y: 0.05,
            });
            frame.words.push(Word {
                text: "全部领取".into(),
                x: 0.12,
                y: 0.91,
            });
            let plan = frame.plan();
            assert!(
                matches!(plan, Plan::Stop | Plan::Entry),
                "{label}: {plan:?}"
            );
            for mode in [
                "daily", "mail", "combat", "story", "travel", "fountain", "pass", "fish", "frenzy",
            ] {
                assert_eq!(decide(mode, plan, 0, b"a"), None);
            }
        }
    }
    #[test]
    fn lock_on_is_a_combat_option_only() {
        for mode in ["inspect", "mail", "daily", "fish", "story"] {
            let result = dispatch(vec![mode.into(), "--lock-on".into()]);
            assert_eq!(result.unwrap_err(), "Unknown flag");
        }
        if cfg!(feature = "inspect-only") {
            let opts = ["combat", "--lock-on", "--execute"].map(String::from);
            assert!(dispatch(opts.to_vec())
                .unwrap_err()
                .contains("only supports inspection"));
        }
    }
    #[test]
    fn inspect_cannot_execute() {
        assert!(dispatch(vec!["inspect".into(), "--execute".into()]).is_err());
        if cfg!(feature = "inspect-only") {
            for mode in [
                "daily", "mail", "combat", "story", "travel", "fountain", "pass", "fish", "frenzy",
            ] {
                assert!(dispatch(vec![mode.into(), "--execute".into()])
                    .unwrap_err()
                    .contains("only supports inspection"));
            }
        }
    }
    #[test]
    fn black_frame_is_unknown() {
        assert_eq!(Frame::new().plan(), Plan::Unknown)
    }
}

#[cfg(test)]
mod replay_tests {
    use super::*;
    use std::path::PathBuf;
    #[test]
    #[ignore = "requires the pinned upstream checkout in NTE_UPSTREAM"]
    fn claimed_milestones() {
        let file = PathBuf::from(env::var_os("NTE_UPSTREAM").unwrap()).join("ok_templates/9.png");
        let mut f = pixels(file.to_str().unwrap()).unwrap();
        // Remove the mission cards from the reference to expose the reward track.
        f.rgba[350 * W * 4..].fill(0);
        f.words.clear();
        assert_eq!(f.plan(), Plan::Claimed(0b00011));
        for y in 130..195 {
            f.rgba[(y * W + 430) * 4..(y * W + 666) * 4].fill(0);
        }
        assert_eq!(f.plan(), Plan::Daily);
    }
    #[test]
    #[ignore = "requires the pinned upstream checkout in NTE_UPSTREAM"]
    fn upstream() {
        let base = PathBuf::from(env::var_os("NTE_UPSTREAM").unwrap());
        let read = |name: &str| scan(Some(base.join(name).to_str().unwrap())).unwrap().1;
        for i in 1..=4 {
            let p = read(&format!("tests/images/{i:02}.png"));
            match i {
                1 | 2 => assert!(matches!(p, Plan::Unknown | Plan::Stop)),
                3 => assert_eq!(p, Plan::Fight),
                _ => assert_eq!(p, Plan::Boss),
            }
        }
        let mut count = 0;
        for entry in std::fs::read_dir(base.join("ok_templates")).unwrap() {
            let file = entry.unwrap().file_name().into_string().unwrap();
            if !file.ends_with(".png") {
                continue;
            }
            count += 1;
            let path = base.join("ok_templates").join(&file);
            let mut frame = pixels(path.to_str().unwrap()).unwrap();
            let p = frame.plan();
            for region in templates::REGIONS
                .iter()
                .filter(|r| format!("{}.png", r.source) == file)
            {
                assert!(region.locate(&frame).is_some(), "missed {}", region.name);
            }
            for (name, text, x, y) in [
                ("10.png", "一键领取", 0.878, 0.819),
                ("13.png", "传送", 0.80, 0.89),
            ] {
                if file != name {
                    continue;
                }
                assert!(matches!(p, Plan::Panel(_)));
                frame.words.push(Word {
                    text: text.into(),
                    x: 0.04,
                    y,
                });
                assert_eq!(frame.plan(), p);
                frame.words[0].x = x;
                assert!(matches!(frame.plan(), Plan::Travel(..) | Plan::Pass(..)));
            }
            if matches!(
                file.as_str(),
                "5.png" | "8.png" | "9.png" | "10.png" | "13.png" | "57.png" | "58.png"
            ) {
                frame.words.push(Word {
                    text: "确认购买".into(),
                    x: 0.5,
                    y: 0.5,
                });
                assert_eq!(frame.plan(), Plan::Stop);
            }
            match file.as_str() {
                "5.png" => assert!(matches!(p, Plan::Skip(..))),
                "8.png" => assert_eq!(p, Plan::Cast),
                "57.png" => assert!(matches!(p, Plan::Sign(..))),
                "58.png" => assert_eq!(p, Plan::Frenzy(14)),
                "21.png" => assert_eq!(p, Plan::Entry),
                "3.png" => assert!(matches!(p, Plan::Mail(145..=182, 645..=685))),
                "9.png" => assert!(matches!(p, Plan::Claim(285..=960, 530..=570))),
                "51.png" => assert!(matches!(p, Plan::Guide | Plan::Stop | Plan::Unknown)),
                "2.png" | "43.png" => assert_eq!(p, Plan::Boss),
                "12.png" | "31.png" | "37.png" | "47.png" => assert_eq!(p, Plan::Fight),
                _ => assert!(
                    matches!(
                        p,
                        Plan::Stop
                            | Plan::Daily
                            | Plan::Unknown
                            | Plan::Guide
                            | Plan::Entry
                            | Plan::Panel(_)
                    ),
                    "{file} unexpectedly gave {p:?}"
                ),
            }
        }
        assert_eq!(count, 64);
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires the reviewed BaseStaminaTask.py"]
fn upstream_stamina_parity() {
    let output = std::process::Command::new("python3")
        .arg("tools/parity.py")
        .arg(env::var_os("NTE_UPSTREAM").unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let values = String::from_utf8(output.stdout).unwrap();
    assert_eq!(values.lines().count(), 144);
    for line in values.lines() {
        let nums: Vec<_> = line
            .split_whitespace()
            .map(|v| {
                if v == "None" {
                    None
                } else {
                    Some(v.parse::<u32>().unwrap())
                }
            })
            .collect();
        assert_eq!(
            vision::remaining(nums[0], nums[1], nums[2].unwrap()),
            nums[3],
            "{line}"
        );
    }
}
