// SPDX-License-Identifier: GPL-3.0-only
use crate::vision::DAILY_TASKS;
use std::collections::HashSet;
type Row = (usize, bool);
fn normalize(input: &[Row]) -> Vec<Row> {
    let mut queue = vec![];
    let mut seen = HashSet::new();
    let mut groups = HashSet::new();
    for &(i, enabled) in input {
        if i >= DAILY_TASKS.len() || !seen.insert(i) {
            continue;
        }
        let group = DAILY_TASKS[i].3;
        queue.push((i, enabled && (group.is_empty() || groups.insert(group))));
    }
    let mut at = 0;
    for (i, &(_, _, enabled, group)) in DAILY_TASKS.iter().enumerate() {
        if let Some(n) = queue.iter().position(|v| v.0 == i) {
            at = n + 1;
            continue;
        }
        queue.insert(
            at,
            (i, enabled && (group.is_empty() || groups.insert(group))),
        );
        at += 1;
    }
    queue
}
pub fn preview(args: &[String]) -> Result<(), String> {
    let mut input = vec![];
    for item in args {
        let id = item.strip_prefix('-').unwrap_or(item);
        let index = DAILY_TASKS
            .iter()
            .position(|t| t.0 == id)
            .ok_or_else(|| format!("Unknown daily task {id}"))?;
        input.push((index, id == item));
    }
    println!("Daily queue preview only. No input will be sent.");
    for (i, enabled) in normalize(&input) {
        let (id, class, _, _) = DAILY_TASKS[i];
        let mode = match id {
            "daily_claim" => "daily / pass / mail",
            "fountain" => "fountain",
            _ => "manual",
        };
        println!(
            "[{}] {id} ({class}) - {mode}",
            if enabled { "x" } else { " " }
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_duplicates() {
        assert_eq!(normalize(&[]).iter().filter(|v| v.1).count(), 2);
        let q = normalize(&[(2, true), (2, false), (4, false), (1, true), (99, true)]);
        assert_eq!(q.len(), 10);
        assert!(q.contains(&(2, true)) && q.contains(&(1, false)) && q.contains(&(4, false)));
    }
    #[test]
    #[ignore = "requires reviewed DailyRoutineTask.py"]
    fn match_routines() {
        let out = std::process::Command::new("python3")
            .arg("tools/routine_parity.py")
            .arg(std::env::var_os("NTE_UPSTREAM").unwrap())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let lines = String::from_utf8(out.stdout).unwrap();
        assert_eq!(lines.lines().count(), 2048);
        for line in lines.lines() {
            let (saved, expected) = line.split_once('|').unwrap();
            let parse = |s: &str| {
                s.split_whitespace()
                    .map(|w| {
                        let n = w.parse::<i32>().unwrap();
                        (n.unsigned_abs() as usize - 1, n > 0)
                    })
                    .collect::<Vec<Row>>()
            };
            assert_eq!(normalize(&parse(saved)), parse(expected), "{line}");
        }
    }
}
