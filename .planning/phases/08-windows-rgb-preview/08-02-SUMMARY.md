---
phase: 08-windows-rgb-preview
plan: 02
subsystem: hardware-discovery
tags: [hidapi, windows, win32-hid, device-enumeration, grouping, diagnostics, gh-19]

# Dependency graph
requires:
  - phase: 01-foundation-and-hardware-probing
    provides: DiscoveredDevice/MonkaDeviceSet model, classify_interface role tuples
  - phase: 04-ambient-rgb-engine-matrix-mapping-two-tier-state-persistence
    provides: Interface B (Config & RGB Pipe) consumers of MonkaDeviceSet::has_interface_b
provides:
  - Windows (`vid_XXXX&pid_XXXX&mi_XX`) physical-device grouping key shared by all mi_XX collections
  - Sibling-collection collapse (incomplete → complete only) so one physical keyboard yields one complete (A+B) MonkaDeviceSet without ever dropping a second physical keyboard
  - `select_diagnostic_set` that prefers a complete set and backfills a missing role from a same-device sibling
affects: [08-windows-rgb-preview, 07-retro-pixel-desktop, doctor diagnostics, desktop diagnostics]

# Actuals (#2632) — pairs with the plan's `estimate` to calibrate future estimates.
actuals:
  tokens: 5230
  tasks: 4
  commits: 2

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Physical-device key derivation per platform (serial > Windows device-id prefix > macOS parent path)"
    - "Post-grouping collapse folds an incomplete role collection into a complete sibling, never a complete set into another"

key-files:
  created:
    - .planning/phases/08-windows-rgb-preview/08-02-SUMMARY.md
  modified:
    - crates/monkey-core/src/device.rs
    - crates/monkey-core/src/lib.rs
    - crates/monkey-core/tests/device_discovery_test.rs

key-decisions:
  - "Windows key strips `&mi_XX` and `#instance` suffixes, matching the frozen card contract; serial numbers keep precedence so distinct keyboards stay isolated."
  - "Duplicate Interface B collections (consumer 0x000C/0x0001 + vendor 0xFFFF) are folded into the complete set and retained in observed_usages instead of producing a phantom B-only device; two complete sets sharing a key are two physical keyboards and are never folded (review round 1 fix)."
  - "diagnose() now delegates to select_diagnostic_set(): complete-set preference plus a same-physical-key backfill, never a warning suppression."
  - "classify_interface role tuples and the doctor.rs Warn mapping were left untouched."

patterns-established:
  - "Platform quirks belong in physical_device_key; set assembly stays platform-agnostic."
  - "Diagnostics selection is a pure function over sets, so it is unit-testable without hardware."

requirements-completed: [DISC-01, DISC-02]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Win32 HID mi_00..mi_04 collections of one keyboard group into exactly one complete (A+B) MonkaDeviceSet"
    requirement: DISC-01
    verification:
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_group_devices_windows_multi_collection_groups_into_one_complete_set"
        status: pass
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_group_devices_windows_serialless_keyboards_keep_interface_b_grouped"
        status: pass
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_group_devices_windows_distinct_serials_stay_isolated"
        status: pass
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_group_devices_two_keyboards_same_serial_stay_isolated"
        status: pass
    human_judgment: false
  - id: D2
    description: "diagnose() set selection never reports Interface B missing while a same-physical-device sibling set holds it"
    requirement: DISC-02
    verification:
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_diagnose_selection_merges_interface_b_from_sibling_set"
        status: pass
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_diagnose_selection_prefers_complete_set"
        status: pass
      - kind: unit
        ref: "crates/monkey-core/tests/device_discovery_test.rs#test_diagnose_selection_does_not_cross_pair_unkeyed_sets"
        status: pass
    human_judgment: false
  - id: D3
    description: "macOS DevSrvsID proximity, serial-keyed isolation and Linux fallback grouping behavior unchanged"
    requirement: DISC-01
    verification:
      - kind: unit
        ref: "cargo test -p monkey-core (device_discovery_test.rs legacy cases: macos_devsrvsid_proximity, multiple_devices_closest_matching, deduplicates_macos_multi_usage_records, isolates_multiple_physical_keyboards, ambiguous_devices_without_keys_do_not_cross_pair)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Native Windows wired-USB `monkey doctor` / desktop diagnostics reports 0 failure(s), 0 warning(s) with Interface B present"
    verification: []
    human_judgment: true
    rationale: "Mock transports cannot prove what Win32 HID enumeration actually reports; requires a physical keyboard on Windows hardware (plan user_setup). Verdict is PENDING, not claimed."

# Metrics
duration: 12min
completed: 2026-11-30
status: complete
---

# Phase 8: Windows RGB Preview — Plan 02 Summary

**Windows HID collections now share one physical-device key, so diagnostics finds Interface B (Config & RGB Pipe) instead of warning "not found in active device set" (GH #19)**

## Performance

- **Duration:** 5 min (clock: 2026-11-30T20:06:54Z → 2026-11-30T20:11:20Z)
- **Started:** 2026-11-30T20:06:54Z
- **Completed:** 2026-11-30T20:11:20Z
- **Tasks:** 4
- **Files modified:** 3

## Accomplishments
- `physical_device_key` now recognizes Win32 HID paths: from `\\?\hid#vid_05ac&pid_024f&mi_04#7&1f2e3d4c&0&0000#{guid}` it derives `win:vid_05ac&pid_024f`, so every `mi_XX` collection of one keyboard groups together. Serial-number and macOS `/IOUSBHostInterface@` / `:1.` / `DevSrvsID` behavior is untouched.
- New `collapse_duplicate_collections` pass folds role-duplicate sibling sets into the complete set (incomplete → complete only) and preserves every observed usage tuple (consumer `0x000C/0x0001` and vendor `0xFFFF/0x0001` both stay visible).
- `MonkaDevice::diagnose()` no longer keeps a single `max_by_key` set: `select_diagnostic_set()` prefers a complete set and backfills a missing role from a sibling sharing the physical-device key — the warning cannot fire while a same-device set holds Interface B.
- Three failure modes were reproduced as failing tests before the fix: 3 sets instead of 1, an A-only set next to a B-only set (serialless), and selection landing on the B-only set.
- Review round 1 fix: `collapse_duplicate_collections` only folds a set that is missing a role into a complete sibling. Two complete sets sharing a physical key are two physical keyboards (same serial on macOS/Linux, or serialless Windows of the same model) and are both retained; a complete collection arriving after its incomplete sibling replaces it in place. Three regressions now assert `sets.len() == 2` for two same-serial keyboards, two serialless Windows keyboards, and two distinct-serial Windows keyboards.

## Task Commits

1. **Tasks 1–3 (windows grouping, selection, regressions) + Task 4 (summary)** - local commit `a1eadd4`, type `fix`.
2. **Review round 1 fix (collapse only incomplete → complete) + isolation regressions + summary update** - local commit on `wt/t_799375c4` (see handoff `head_sha`), type `fix`.

## Files Created/Modified
- `crates/monkey-core/src/device.rs` - `windows_physical_device_key`, `set_physical_key`, `absorb_missing_roles`, `collapse_duplicate_collections`, `select_diagnostic_set`; `diagnose()` now uses the selection helper.
- `crates/monkey-core/src/lib.rs` - re-export `select_diagnostic_set`.
- `crates/monkey-core/tests/device_discovery_test.rs` - 9 new tests: Windows multi-collection grouping, serialless Windows grouping + isolation, distinct-serial Windows isolation, same-serial isolation, selection merge, complete-set preference, unkeyed no-cross-pair.
- `.planning/phases/08-windows-rgb-preview/08-02-SUMMARY.md` - this summary.

## Decisions Made
- Windows key strips the `&mi_XX` interface suffix and the `#instance`/GUID suffix exactly as the frozen card contract requires; a non-empty serial number still wins, which keeps two physically distinct keyboards isolated.
- Redundant role collections are absorbed (`observed_usages` unioned) rather than deleted, so no evidence about what the device exposed is lost.
- Role classification tuples and `doctor.rs` check mapping untouched: the fix is enumeration-only, never a suppression.

## Deviations from Plan

- Review round 1 (HIGH): the first iteration's collapse absorbed any same-key set, including a complete one, so a second physical keyboard disappeared (macOS/Linux same-serial pair, serialless Windows pair). Fixed by folding only incomplete → complete; regression tests assert two sets survive. No plan-scope change.
- Plan executed as written otherwise. (Note: the phase directory `08-windows-rgb-preview/` did not exist in this worktree's HEAD; the SUMMARY file creates it.)

## Issues Encountered
- `unkeyed_role_b_count` previously counted both consumer and vendor Interface B records, flipping `is_ambiguous` to true on Windows and blocking all pairing. Reproduced by `test_group_devices_windows_multi_collection_groups_into_one_complete_set` (3 sets, expected 1).
- Over-eager collapse after the first fix dropped a whole keyboard when two physical devices shared a key. Reproduced by `test_group_devices_two_keyboards_same_serial_stay_isolated` and the serialless Windows test (`left: 1, right: 2`), fixed by `candidate.is_complete() != set.is_complete()`.

## Verification Evidence

Mock/unit evidence only (no Windows hardware attached to this machine):

| Command | Result |
|---|---|
| `cargo test -p monkey-core` | exit 0 — 96 tests passed (21 in `device_discovery_test`) |
| `cargo clippy -p monkey-core --all-targets -- -D warnings` | exit 0 — no issues |
| `cargo fmt --check -p monkey-core` | exit 0 |
| `cargo test --workspace` | exit 0 — 141 tests passed (22 suites) |
| `cargo check -p monkey-cli --all-targets` | exit 0 |

**Hardware verdict: PENDING** — the plan's `user_setup` item (maintainer connects the keyboard over wired USB on Windows and runs `monkey doctor` / desktop diagnostics expecting 0 failures, 0 warnings) has not been performed.

## Next Phase Readiness
- Enumeration fix is ready for the integration card and for human Windows evidence; no hardware behaviour is claimed beyond mock coverage.
- Residual risk: two serialless same-model keyboards share the frozen VID/PID-prefix key, so they stay two sets but their A/B collections may pair across devices (no serial or instance-derived key is allowed by the card contract). Single-keyboard diagnostics (GH #19) is unaffected; distinct serials isolate correctly (covered by tests).
- If real Win32 enumeration reports a path shape without `vid_`/`pid_` (e.g. a pure `#`-instance path), grouping falls back to the previous ambiguity rules and the human check would surface it as a remaining WARN.

---
*Phase: 08-windows-rgb-preview*
*Completed: 2026-11-30*
