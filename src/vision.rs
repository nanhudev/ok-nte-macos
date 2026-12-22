// SPDX-License-Identifier: GPL-3.0-only
// Rust adaptation of DailyClaimTask.py and CombatCheck.py. See NOTICE.md.
include!("features.rs");
pub const W: usize = 1280;
pub const H: usize = 720;
pub struct Word {
    pub text: String,
    pub x: f64,
    pub y: f64,
}
pub struct Frame {
    pub rgba: Vec<u8>,
    pub words: Vec<Word>,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Plan {
    Stop,
    Entry,
    Claimed(u8),
    Unknown,
    Guide,
    ActivityTab(u16, u16),
    World,
    MailMenu,
    PassTab,
    Daily,
    Claim(u16, u16),
    Gift(u16, u16),
    Mail(u16, u16),
    Fight,
    Boss,
    Panel(&'static str),
    Skip(u16, u16),
    Advance,
    Travel(u16, u16),
    Pass(u16, u16),
    Sign(u16, u16),
    Cast,
    WaitBite,
    Frenzy(i32),
    Bar(crate::fishing::Bar),
}
fn pink(r: u8, g: u8, b: u8) -> bool {
    r > 180 && g < 150 && b > 85 && b < 215 && r.saturating_sub(g) > 70
}
fn white(r: u8, g: u8, b: u8) -> bool {
    r > 220 && g > 220 && b > 220
}
fn red(r: u8, g: u8, b: u8) -> bool {
    [r, g, b]
        .into_iter()
        .zip(ENEMY)
        .all(|(v, (l, h))| v >= l && v <= h)
        && u32::from(r.saturating_sub(g.min(b))) * 255 >= MIN_SAT * u32::from(r)
}
impl Frame {
    pub fn new() -> Self {
        Self {
            rgba: vec![0; W * H * 4],
            words: vec![],
        }
    }
    fn has(&self, s: &str) -> bool {
        self.words.iter().any(|w| w.text.contains(s))
    }
    fn head(&self, s: &str) -> bool {
        self.words
            .iter()
            .any(|w| w.text.contains(s) && w.x < 0.23 && w.y < 0.16)
    }
    fn count(
        &self,
        x: usize,
        y: usize,
        dx: usize,
        dy: usize,
        color: fn(u8, u8, u8) -> bool,
    ) -> usize {
        let mut n = 0;
        for j in y.saturating_sub(dy)..(y + dy).min(H) {
            for i in x.saturating_sub(dx)..(x + dx).min(W) {
                let p = &self.rgba[4 * (j * W + i)..];
                n += color(p[0], p[1], p[2]) as usize
            }
        }
        n
    }
    // Require thin horizontal runs in adjacent rows. Broad red backgrounds do not count.
    fn bar(
        &self,
        ys: std::ops::Range<usize>,
        xs: std::ops::Range<usize>,
        min: usize,
        max: usize,
        color: fn(u8, u8, u8) -> bool,
    ) -> bool {
        let mut prev = Vec::<usize>::new();
        for y in ys {
            let mut current = vec![];
            let mut len = 0;
            for x in xs.clone() {
                let p = &self.rgba[4 * (y * W + x)..];
                if color(p[0], p[1], p[2]) {
                    len += 1;
                    continue;
                }
                if (min..=max).contains(&len) {
                    let mid = x - len / 2;
                    if prev.iter().any(|i| i.abs_diff(mid) < 5)
                        && self.count(mid, y.saturating_sub(10), min / 3, 1, color) < min / 3
                        && self.count(mid, y + 10, min / 3, 1, color) < min / 3
                    {
                        return true;
                    }
                    current.push(mid);
                }
                len = 0;
            }
            prev = current;
        }
        false
    }
    // Match compact title signatures, including a vertical window-title inset.
    pub(crate) fn signature(
        &self,
        sig: &[u8],
        cols: usize,
        x: usize,
        rows: std::ops::Range<usize>,
    ) -> bool {
        for y in rows {
            for x0 in x - 3..=x + 3 {
                let mut sum = 0;
                for (i, &value) in sig.iter().enumerate() {
                    let mut total = 0;
                    for dy in 0..3 {
                        for dx in 0..3 {
                            let start =
                                ((y + 3 * (i / cols) + dy) * W + x0 + 3 * (i % cols) + dx) * 4;
                            total += self.rgba[start..start + 3]
                                .iter()
                                .map(|v| *v as usize)
                                .sum::<usize>();
                        }
                    }
                    sum += (total / 27).abs_diff(value as usize);
                    if sum > 24 * sig.len() {
                        break;
                    }
                }
                if sum <= 24 * sig.len() {
                    return true;
                }
            }
        }
        false
    }
    pub fn progress(&self) -> (Option<u32>, Option<u32>) {
        let inside =
            |w: &Word, [x, y, x2, y2]: [f64; 4]| (x..=x2).contains(&w.x) && (y..=y2).contains(&w.y);
        let score = self
            .words
            .iter()
            .filter(|w| inside(w, ACTIVITY_BOX))
            .find_map(|w| w.text.parse().ok());
        let spent = self
            .words
            .iter()
            .filter(|w| inside(w, MISSION_BOX))
            .find_map(|w| {
                w.text
                    .strip_suffix(&format!("/{DAILY_STAMINA_REQUIREMENT}"))?
                    .parse()
                    .ok()
            });
        (score, spent)
    }
    fn entry_screen(&self) -> bool {
        // ok-nte's login_setting anchors the top-right gear. The mainland
        // client also displays an orange age label across from the gear.
        let [x, y] = GEAR;
        self.has("进入游戏")
            || (self.count(x, y + 15, 23, 40, white) > 100
                && self.count(65, 97, 42, 72, |r, g, b| {
                    r > 210 && (120..211).contains(&g) && b < 90
                }) > 650)
    }
    fn claimed_marks(&self, y: usize) -> u8 {
        let mut bits = 0;
        for (i, x) in CHESTS.into_iter().enumerate() {
            if self.count(x, y, 19, 21, pink) > 35
                && self.signature(CHECK_MARK, 8, x - 13, y - 30..y + 4)
            {
                bits |= 1 << i;
            }
        }
        bits
    }
    pub fn plan(&self) -> Plan {
        self.plan_in_session(false)
    }
    pub fn plan_in_session(&self, fishing: bool) -> Plan {
        use Plan::*;
        if [
            "重新挑战",
            "继续挑战",
            "退出挑战",
            "复活",
            "登录",
            "选择主角",
            "选择角色",
            "创建角色",
            "角色创建",
            "选择性别",
            "请输入昵称",
            "购买",
            "订购",
            "抽取",
            "十连",
            "单抽",
            "抽卡",
            "契约招募",
            "兑换确认",
            "验证码",
            "支付",
            "充值",
            "消耗异晶",
            "是否",
            "断线",
            "重新连接",
            "网络异常",
            "选择异能者",
            "获得奖励",
            "恭喜获得",
            "点击空白",
            "挑战成功",
            "挑战失败",
        ]
        .iter()
        .any(|s| self.has(s))
        {
            return Stop;
        }
        if self.entry_screen() {
            return Entry;
        }
        if self.head("邮件") || self.signature(MAIL, 16, 72, 20..90) {
            if self.signature(BUTTON, 28, 122, 647..662) {
                return Mail(MAIL_POINT[0] as u16, MAIL_POINT[1] as u16);
            }
            for w in &self.words {
                if ["领取全部", "全部领取", "一键领取"].contains(&w.text.as_str())
                    && (0.07..0.18).contains(&w.x)
                    && (0.84..0.97).contains(&w.y)
                {
                    return Mail((w.x * W as f64) as u16, (w.y * H as f64) as u16);
                }
            }
            return Stop;
        }
        if self.head("探索指南") || self.signature(GUIDE, 32, 72, 20..90) {
            // Locate the blue activity badge rather than assuming a 16:9 layout.
            let blue =
                |r: u8, g: u8, b: u8| b > 160 && r < 120 && g > 60 && b.saturating_sub(r) > 70;
            let Some(y) = (125..215)
                .max_by_key(|y| self.count(BADGE_X, *y, 26, 23, blue))
                .filter(|y| self.count(BADGE_X, *y, 26, 23, blue) > 220)
            else {
                return Guide;
            };
            // All five milestone circles sit on a dark track. Reject other guide tabs.
            let dark = |r: u8, g: u8, b: u8| r < 65 && g < 65 && b < 65;
            if CHESTS
                .iter()
                .filter(|&&x| self.count(x, y, 24, 22, dark) > 850)
                .count()
                < 4
                || self.count(207, y, 24, 20, white) < 90
            {
                return Guide;
            }
            // Fast path from ok-nte's f1_activity_mission label and DailyClaimTask.
            let [mx, my] = MISSION_POINT;
            if self.signature(MISSION_EDGE, 14, 238, 527..539)
                && self.count(mx, my, 22, 10, pink) > 25
            {
                return Claim(mx as u16, my as u16);
            }
            // Only a pink outlined mission button on the activity page is actionable.
            for word in &self.words {
                if word.text == "领取"
                    && (0.17..0.86).contains(&word.x)
                    && (0.69..0.82).contains(&word.y)
                {
                    let (x, y) = ((word.x * W as f64) as usize, (word.y * H as f64) as usize);
                    if self.count(x, y, 64, 22, pink) > 100 {
                        return Claim(x as u16, y as u16);
                    }
                }
            }
            // Require both horizontal and vertical outline segments plus a pink label.
            for x in [305, 515, 725, 935] {
                for row in 505..580 {
                    if self.count(x, row, 20, 10, pink) > 25
                        && self.count(x, row - 16, 52, 3, pink) > 55
                        && self.count(x, row + 16, 52, 3, pink) > 55
                        && self.count(x - 62, row, 4, 11, pink) > 10
                        && self.count(x + 62, row, 4, 11, pink) > 10
                    {
                        return Claim(x as u16, row as u16);
                    }
                }
            }
            // DailyClaimTask.get_activity_reward_box selects the rightmost bright chest.
            for x in CHESTS.into_iter().rev() {
                if self.count(x, y, 14, 15, |r, g, b| r.min(g).min(b) >= BRIGHT) > 115
                    && self.count(x, y, 19, 19, pink) < 12
                {
                    return Gift(x as u16, y as u16);
                }
            }
            let claimed = self.claimed_marks(y);
            if claimed != 0 {
                return Claimed(claimed);
            }
            return Daily;
        }
        if self.head("设置") || self.head("背包") {
            return Stop;
        }
        if let Some(scene) = crate::scenes::detect(self) {
            return scene;
        }
        if self.has("领取") {
            return Stop;
        }
        if fishing {
            if let Some(bar) = crate::fishing::detect(self) {
                return Bar(bar);
            }
        }
        if self.bar(619..706, 455..810, 30, 235, white) {
            return self.enemy_bar().unwrap_or(Unknown);
        }
        Unknown
    }
    pub fn enemy_bar(&self) -> Option<Plan> {
        if self.bar(32..99, 330..930, 110, 520, red) {
            return Some(Plan::Boss);
        }
        if self.bar(90..575, 125..1150, 49, 103, red) {
            return Some(Plan::Fight);
        }
        None
    }
    pub fn signature_hash(&self) -> u64 {
        self.rgba
            .iter()
            .step_by(397)
            .fold(0u64, |h, &v| h.rotate_left(7).wrapping_add(v as u64))
    }
}

// Mirrors BaseStaminaTask.calculate_remaining_stamina. Missing is not zero.
pub fn remaining(score: Option<u32>, spent: Option<u32>, target: u32) -> Option<u32> {
    if target == 0
        || spent.is_some_and(|s| s >= target || s >= DAILY_STAMINA_REQUIREMENT)
        || score.is_some_and(|a| a >= DAILY_ACTIVITY_REQUIREMENT)
    {
        return Some(0);
    }
    score?;
    Some(target.saturating_sub(spent?))
}
