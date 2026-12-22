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

In alpha.3, tools/catalog.py derives the region index, contrast descriptors
and registered task names from the same upstream revision. The routines in
src/scenes.rs, src/fishing.rs, src/rhythm.rs, src/routine.rs and src/combat.rs
adapt SkipDialogTask, FastTravelTask, FountainTask, FishFrenzyTask, FishingTask,
RhythmTask, DailyRoutineTask, BaseCombatTask and the default planner scores.
tools/fishing_parity.py and tools/routine_parity.py select reviewed Python
methods from a local reference checkout for comparison tests.

The opt-in panel navigation in src/navigation.rs adapts BaseNTETask,
BaseStaminaTask and DailyClaimTask. tools/sync.py reads the menu coordinates
from src/scene/PositionMap.py and derives a mail icon descriptor.

src/targeting.rs adapts the scan bounds, minimap mask, timeout and middle
click from CombatCheck.find_target and target_enemy. It searches with the
existing target descriptor from the upstream COCO annotation. Two-frame
confirmation and the single outstanding click are local safeguards.

src/diagnostics.rs adapts the sampling interval and separate signal counts
of src/tasks/debug/CombatDetectionTestTask.py. It uses Apple Vision for Lv
text and the existing Rust bar and target detectors.
