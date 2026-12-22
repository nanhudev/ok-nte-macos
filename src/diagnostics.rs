// SPDX-License-Identifier: GPL-3.0-only
// Read-only adaptation of CombatDetectionTestTask. No input or image export.
use crate::vision::{Frame, Plan, SAMPLE_MS};
use crate::{cancelled, read_frame, targeting, Window};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Stats {
    rounds: u32,
    lv: u32,
    bars: u32,
    markers: u32,
    fights: u32,
    repeats: u32,
    last: Option<u64>,
    window: Option<Window>,
}

fn level(s: &str) -> bool {
    let mut chars = s.chars();
    if !matches!(chars.next(), Some('l' | 'L')) || !matches!(chars.next(), Some('v' | 'V')) {
        return false;
    }
    let digits = chars.as_str().trim_start_matches(['.', '．']);
    (1..=3).contains(&digits.len()) && digits.bytes().all(|v| v.is_ascii_digit())
}

impl Stats {
    fn record(&mut self, w: Window, f: &Frame) -> Result<(), &'static str> {
        if w.wid == 0 || self.window.get_or_insert(w) != &w {
            return Err("窗口不可见或发生变化");
        }
        let p = f.plan();
        if matches!(p, Plan::Entry | Plan::Stop) {
            return Err("遇到入口或受保护页面");
        }
        let hash = f.signature_hash();
        self.repeats += u32::from(self.last.replace(hash) == Some(hash));
        self.rounds += 1;
        self.lv += u32::from(f.words.iter().any(|w| level(&w.text)));
        self.bars += u32::from(f.enemy_bar().is_some());
        self.markers += u32::from(targeting::locate(f).is_some());
        self.fights += u32::from(matches!(p, Plan::Fight | Plan::Boss));
        Ok(())
    }
    fn report(&self, seconds: f32, reason: &str) -> String {
        let n = self.rounds;
        let rate = |hits: u32| {
            if n == 0 {
                return "无样本".to_string();
            }
            let pct = 100.0 * hits as f32 / n as f32;
            format!("{hits}/{n} ({pct:.1}%)")
        };
        format!(
            "{reason}，{seconds:.1} 秒，采样 {n} 帧，疑似重复 {} 帧。\n\
             Lv 文字 {}\n敌方血条 {}\n锁定标记 {}\n战斗场景 {}\n\
             各项独立统计，命中率不代表识别准确率。未发送输入。",
            self.repeats,
            rate(self.lv),
            rate(self.bars),
            rate(self.markers),
            rate(self.fights)
        )
    }
}

pub fn sample(seconds: u64) -> Result<String, String> {
    let mut stats = Stats::default();
    let start = Instant::now();
    let limit = Duration::from_secs(seconds);
    let interval = Duration::from_millis(SAMPLE_MS);
    while start.elapsed() < limit && unsafe { cancelled() } == 0 {
        let tick = Instant::now();
        let Ok((w, f)) = read_frame(None, true) else {
            return Err(stats.report(start.elapsed().as_secs_f32(), "采集失败"));
        };
        if let Err(reason) = stats.record(w, &f) {
            return Err(stats.report(start.elapsed().as_secs_f32(), reason));
        }
        while tick.elapsed() < interval && start.elapsed() < limit && unsafe { cancelled() } == 0 {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(stats.report(start.elapsed().as_secs_f32(), "只读采样结束"))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let seconds = match args {
        [] => 10,
        [opt] => opt
            .strip_prefix("--seconds=")
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|v| (1..=300).contains(v))
            .ok_or("Expected --seconds=1..300")?,
        _ => return Err("Only --seconds=1..300 is allowed".into()),
    };
    println!("{}", sample(seconds)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the pinned ok-nte checkout"]
    fn reference_lock_and_bar_counters() {
        let base = std::path::PathBuf::from(std::env::var_os("NTE_UPSTREAM").unwrap());
        let mut stats = Stats::default();
        let w = Window {
            wid: 2,
            ..Default::default()
        };
        for i in [2, 12, 47] {
            let path = base.join(format!("ok_templates/{i}.png"));
            let frame = crate::pixels(path.to_str().unwrap()).unwrap();
            stats.record(w, &frame).unwrap();
        }
        assert_eq!((stats.rounds, stats.bars, stats.fights), (3, 3, 3));
        assert_eq!((stats.markers, stats.repeats), (2, 0));
    }
    #[test]
    fn rejects_control_flags_before_capture() {
        for opt in [
            "--execute",
            "--lock-on",
            "--background",
            "--seconds=0",
            "--seconds=301",
        ] {
            assert!(run(&[opt.into()]).unwrap_err().contains("seconds"));
        }
        assert!(run(&["--seconds=1".into(), "--execute".into()]).is_err());
    }
    #[test]
    fn counters_are_independent_and_stop_on_entry_or_window_change() {
        assert!(level("lv45") && level("LV.1") && level("Lv．75"));
        assert!(!level("LV") && !level("xxlv.1") && !level("Lv10x"));
        let mut stats = Stats::default();
        assert!(stats.report(0.0, "test").contains("无样本"));
        let mut f = Frame::new();
        let mut w = Window {
            wid: 1,
            ..Default::default()
        };
        f.words.push(crate::Word {
            text: "Lv.20".into(),
            x: 0.4,
            y: 0.5,
        });
        stats.record(w, &f).unwrap();
        f.words.clear();
        stats.record(w, &f).unwrap();
        assert_eq!(stats.repeats, 1);
        let hits = (stats.lv, stats.bars, stats.markers, stats.fights);
        assert_eq!(hits, (1, 0, 0, 0));
        let report = stats.report(1.0, "test");
        assert!(report.contains("1/2 (50.0%)"));
        assert!(!report.contains("Lv.20"));
        f.words.push(crate::Word {
            text: "进入游戏".into(),
            x: 0.5,
            y: 0.8,
        });
        assert!(stats.record(w, &f).is_err());
        f.words.clear();
        w.wid = 42;
        assert!(stats.record(w, &f).is_err());
        w.wid = 0;
        assert!(stats.record(w, &f).is_err());
        assert_eq!(stats.rounds, 2);
    }
}
