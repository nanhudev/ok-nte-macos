// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    templates::find,
    vision::{Frame, Plan, H, W},
};
pub fn detect(f: &Frame) -> Option<Plan> {
    use Plan::*;
    let hit = |name| find(f, name).filter(|v| v.score >= 0.92);
    let has = |name| hit(name).is_some();
    let button = |labels: &[&str], xmin: f64, xmax: f64, ymin: f64, ymax: f64| {
        f.words
            .iter()
            .find(|w| {
                labels.iter().any(|l| w.text.eq_ignore_ascii_case(l))
                    && (xmin..=xmax).contains(&w.x)
                    && (ymin..=ymax).contains(&w.y)
            })
            .map(|w| ((w.x * W as f64) as u16, (w.y * H as f64) as u16))
    };
    if has("message_dialog") && has("message") {
        return Some(Panel("messages"));
    }
    if has("fountain_coin") {
        if let Some(h) = hit("fountain_sign") {
            return Some(Sign(h.x, h.y));
        }
        return Some(Panel("fountain"));
    }
    if has("dialog_history") {
        if let Some(h) = hit("skip_dialog") {
            return Some(Skip(h.x, h.y));
        }
        if has("dialog_click") && has("auto_play") {
            return Some(Advance);
        }
        return Some(Panel("dialog"));
    }
    if has("close_button") && has("teleport") && has("map_zoom_in") {
        return Some(
            match button(&["传送", "Teleport"], 0.7438, 0.86, 0.8736, 0.9118) {
                Some((x, y)) => Travel(x, y),
                None => Panel("map"),
            },
        );
    }
    if has("f2_panel") && has("f2_mission_panel") {
        return Some(
            match button(
                &["一键领取", "全部领取", "领取全部"],
                0.80,
                0.95,
                0.78,
                0.86,
            ) {
                Some((x, y)) => Pass(x, y),
                None => Panel("pass"),
            },
        );
    }
    if has("fish_start") {
        return Some(if has("fish_bait") { Cast } else { WaitBite });
    }
    if has("fish_frenzy_bucket") {
        return Some(if has("fish_frenzy_e") {
            Frenzy(14)
        } else if has("fish_frenzy_w") {
            Frenzy(13)
        } else if has("fish_frenzy_q") {
            Frenzy(12)
        } else {
            Panel("frenzy")
        });
    }
    if has("fish_sucess") {
        return Some(Panel("fish-result"));
    }
    for (label, other, scene) in [
        ("fish_sell", "fish_hold", "fish-sale"),
        ("heist_lock_pick", "heist_timer", "heist"),
        ("heist_interac_lock_pick", "heist_timer", "heist-interact"),
        ("volleyball_restart", "volleyball_next", "volleyball-result"),
        (
            "volleyball_wc_start",
            "volleyball_empty_player",
            "volleyball-team",
        ),
        ("f5_house_panel", "f5_house_lock", "furniture"),
        ("bond_panel", "unlimit_gift", "bond"),
        ("event_999nights_store", "f4_panel", "event-store"),
        ("event_999nights", "f4_panel", "event"),
        ("f4_permanent_events_button", "f4_panel", "events"),
        ("default_fish_bait", "fish_shop", "bait"),
        ("map_small_teleport", "map_zoom_in", "map"),
        ("trackless_station_door", "exit_1", "trackless"),
        ("trackless_nav_marker", "exit_1", "trackless-nav"),
        ("f5_coffee_panel", "", "coffee"),
        ("reward_popup", "", "reward"),
        ("heist_exit_panel", "", "heist-exit"),
        ("trackless_reward_entry", "", "trackless-reward"),
    ] {
        if has(label) && (other.is_empty() || has(other)) {
            return Some(Panel(scene));
        }
    }
    None
}
