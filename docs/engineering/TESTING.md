# Comparing a migration

**Proposed evidence for [RFC 0001](../decisions/0001-rust-native-migration.md)** ·
[Current verification rules](../ROADMAP.md#verification-protocol) ·
[Scenarios](../gameplay/GAMEPLAY_CONTRACTS.md)

**R** is the agreed retail build, **A** the unchanged Rust revision and
**B** the candidate. Decide what the comparison must show before running it.

| Change | Comparison | Stop if |
| --- | --- | --- |
| New rule | R vs B. Derive normal, edge and rejection examples from the reference before writing B. Exercise the real caller. Mark A **absent** for the missing behavior; still compare unaffected paths. | The only expected result comes from B, a caller is missing or a critical branch cannot be observed or explained. |
| Refactor | Establish R vs A, then require A and B to agree. Compare R vs B to identify any inherited difference. | A and B differ in state, random draws or effects, even if B looks closer to R. |
| Fix | Demonstrate a failing R vs A case. Require R vs B to agree there and A vs B to agree outside the intended change. | A version difference or uncontrolled starting state could explain the failure. |
| Optimization | Require the refactor checks and a matched [performance comparison](#benchmarking). | The work differs or the claimed benefit cannot be distinguished from noise. |

## Comparison record

Put the following in the implementation PR or its linked task. One record
per case is enough. Report a missing observation as **not measured**.

| Field | Minimum information |
| --- | --- |
| Case | Scenario ID, question, expected behavior, source symbol and version. Define measurement tolerances **before** the run; they do not apply to deterministic state, bytes or pixels. |
| Builds | Retail version and platform, Rust base and candidate commits, build profile, features and local content version. |
| Start | Isolated save copies or fixture recipe, character, world, seed, difficulty, session history, role, equipment and relevant random streams. |
| Conditions | Input bindings and timestamps, focus, frame skip, refresh, sync, resolution, zoom, lighting, language, network conditions and test flags. |
| Checkpoints | Step or event, state read by the next system, ordered effects, visible frame, audible cue and state after restart where relevant. |
| Result | R, A and B observations where applicable, first difference and evidence type: source inspection, fixture, live playtest or measurement. Include failures, skipped checks and uncertainty. |

For example, “R: observed takeoff on video; A/B: identical sampled input and
position by tick” would support a Rust regression check. It would **not**
show which internal tick the retail client consumed. Frame numbers from
different refresh rates are not a shared clock.

## Movement refactor

This example tests [a narrower input boundary](../architecture/ENGINE.md#movement-input),
not a new port. Compare all fields at the existing `player_input` call
inside [`update_player`](../../crates/tr-app/src/world_sim/player.rs).
Use the same captured facts for both mappings; never step one live player
twice. Add a mapping test without `App` and a caller test using the real
binding resolver.

| Sample | Required A vs B result |
| --- | --- |
| Gates open, synthetic holds off | Up and Jump are independent. Test neither, each alone and both, including keyboard and mouse rebindings. |
| [`TR_HOLD`](../../crates/tr-app/src/env.rs) requests Right or Jump | Combine with the corresponding physical hold. The override cannot cancel a press. Use a fresh process when changing the cached flag. |
| Fullscreen map or text entry, including synthetic holds | Clear left, right, up, down, jump and hook. Test each gate separately. Do not apply this shared gate to quick-use actions: the map and text entry differ. |
| All cases | Preserve `item_in_use`, `held_use_turn` and `water_style` from the same sample. |

Replay identical step inputs from the same initial state. Then run
[MOVE-01](../gameplay/GAMEPLAY_CONTRACTS.md#move-01) live at 60 Hz and a
higher refresh rate. Record event time, accepted update, world step, input,
motion and first shown pose where observable. Keep focus, sync and frame-skip
settings with each run. Use the first difference to narrow the diagnosis:

- Different bound action: inspect device state, focus and bindings.
- Same action on a different step: inspect the clock, pause and sampling point.
- Same input and step, different position: inspect starting state, movement and collision.
- Same motion, different visible response: inspect camera, pose selection and cache reuse.

Keep the old caller if a dependency is missing. On success, remove any
temporary comparison path; retain the fixtures and production caller test.

## Existing checks

These are starting points in the repository, not results from this proposal.
Prepare the [local fixtures](../../tools/ensure_fixtures.ps1) before compiling
core or app tests. Run the [workspace checks](../ROADMAP.md#verification-protocol)
in addition to focused tests.

| Question | Existing check or tool | Still needs a separate observation |
| --- | --- | --- |
| Do controls resolve correctly? | [`f5_2_up_does_not_jump_and_jump_does` and `l3_6_a_held_key_does_not_move_while_the_chat_is_open`](../../crates/tr-app/src/world_sim/player.rs), [`m7_ui_5_a_movement_rebind_steers_the_player`](../../crates/tr-app/src/app/loop.rs) | Which live update consumed a press, and when was the response shown? |
| Did a pause or phase move? | [`s1_b_3_a_paused_frame_runs_only_the_pregate_phases` and `the_draw_passes_run_in_the_csharp_order`](../../crates/tr-app/src/app/frame.rs) | What state did the first later reader actually see? |
| Are drops and tiles updated? | [`nearby_world_drops_merge_in_the_items_pass`](../../crates/tr-app/src/world_sim/items.rs), [`unsupported_torch_is_removed`](../../crates/tr-core/src/torch.rs) | Moving or reserved drops, light, sound and peer state. |
| Are saves and generated data stable? | [Save fixture generator](../../tools/WldFixtureHarness/README.md), [worldgen comparison](../../tools/WorldGenParityHarness/README.md), [world hash](../../crates/tr-core/src/worldgen/world_hash.rs) | A repeatable Rust hash is not a retail comparison. Reopen real copies in each claimed [direction](../gameplay/REFERENCE.md#compatibility-is-directional). |
| Did a frame change? | Deterministic `TR_SHOT` runs, [pixel diff](../../tools/pixel_diff.py) and [golden provenance](../GOLDEN_REPIN.md). | Test motion and latency live. Equal screenshots cannot prove either. |

For deterministic Rust comparisons, preserve exact state, draw order and
random draws. Require byte-equality proofs for changes to fixed-step order,
RNG streams or `WorldFrameKey`. Verify that two identical screenshot runs
produce the same hash before comparing versions. Check zoom 1.0, 1.5 and 2.0
for background or parallax work. Never regenerate a baseline to hide a difference.

## Benchmarking

Use the [Stage 2 workloads](../ROADMAP.md#s2-0--fresh-measurements-first-task-of-stage-2)
and add the scene affected by the proposed change. State the question first:
for instance, does conversion stall the host, or is it slow only to deliver
the new sections to a guest?

| Run | What it can establish | Limitation |
| --- | --- | --- |
| Matched release builds, `TR_BENCH=600` | [`finish_bench`](../../crates/tr-app/src/app/frame.rs) reports frame intervals (mean, p50, p95, p99, max) and final counters, then exits. | Bypasses the banked live clock. Not an input latency test or a breakdown of simulation time. |
| Add `TR_STATS=1` to both runs | [`StatsAcc`](../../crates/tr-app/src/render/debug.rs) reports 120-frame averages for light and draw, geometry and culling counts, and reuse rate. | [Draw includes lighting](../../crates/tr-app/src/render/tiles.rs); do not sum the timers. [World reuse](../../crates/tr-app/src/app/frame/draw.rs) zeros both. |
| Normal live play on the same machine | Input-to-visible response, frame pacing, stalls, peak memory and sustained play. | Use a common external measurement method for retail and Rust. Compare like settings and workloads, not unlike internal timers. |
| Cold load, warm load, explicit save and restart | Time to playable state, write completion, recovery and resulting file sizes. | `TR_SHOT` pins the step. Either `TR_SHOT` or `TR_BENCH` suppresses [`save_world`](../../crates/tr-app/src/app/saveglue.rs). Unset both and verify the new revision on disk. |

For attribution to physics, NPCs, network or storage, use a profiler or
named timing spans on both builds. Record the capture boundaries and check
instrumentation overhead. The built-in counters cannot supply those times.

Record hardware, driver, build, scene, active counts, warm-up, sample
count and run order. Alternate A and B, repeat and report run-to-run
variation. For parallel work include worker count and a serial comparison.
For a cache include forced rebuilds and hit rates. Reject gains from
skipped updates, stale state, lower detail or dropped cues. If the effect
is within run-to-run noise, report it as inconclusive.
