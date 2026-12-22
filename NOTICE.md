# Attribution

Unofficial Rust port, modified 2026-12-22. Distributed under GNU GPL version 3.
Based on [BnanZ0/ok-nte](https://github.com/BnanZ0/ok-nte/tree/9b2db22cfd4dec40b4b63f0968ecd873e27ff9f2), by the ok-nte contributors.
Original license text in LICENSE. No warranty.

* src/vision.rs adapts the RGB ranges, normalized bar geometry, and activity
  reward search order from src/combat/CombatCheck.py and src/tasks/daily/DailyClaimTask.py.
* src/main.rs replaces the Windows executor with a bounded Rust state machine.
* src/apple.m is the new Apple SDK adapter. No upstream weights, gameplay
  screenshots, or proprietary game files are redistributed.

The generated constants and small luminance descriptors in src/features.rs
derive from src/config.py, BaseStaminaTask, CombatCheck, DailyClaimTask, BaseNTETask login detection and
ok_templates/coco_annotations.json with its referenced panels. tools/parity.py
compares against the two pinned upstream stamina methods. No full screenshots
are included.
