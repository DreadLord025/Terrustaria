# Gameplay contracts

**Proposed checks for [RFC 0001](../decisions/0001-rust-native-migration.md)** ·
[Reference builds](REFERENCE.md) · [How to record a result](../engineering/TESTING.md#comparison-record)

These are proposed checks, not results or a second [task catalog](../ROADMAP.md#task-catalog).
Use equivalent starting states and record the first difference, even when
the final state agrees. Distinguish retail observations from fixture results
and Rust design requirements, especially for conflict resolution and recovery.

| Area | Cases |
| --- | --- |
| Controls and UI | [Movement](#move-01), [tool reach](#reach-01), [language changes](#lang-01) |
| World interactions | [Moving stacks](#drop-01), [torch support](#light-01), [seed combinations](#seed-01) |
| Progress and ownership | [Hardmode](#hm-01), [conflicting edits](#net-01), [host restart](#save-01), [full route](#play-01) |

## MOVE-01

**Jump, release and jump again.** Start grounded on a level platform with
fixed equipment, no movement buffs, no mount and auto-jump off. Record the
bindings, frame-skip mode, focus, zoom and refresh rate.

1. Press Up alone, then Jump alone. Compare a tap with a held jump, release
   in flight, reverse direction and jump again after landing.
2. Repeat with keyboard and mouse rebindings, then chat, search, sign and
   chest editing and the fullscreen map separately. Check map panning
   without movement and focus changes while a key is held.
3. Compare the sampled actions, takeoff, apex, platform edge, landing and
   first permitted second jump. Measure when the first changed pose appears
   separately from when motion starts.

Test the [other retail gates](REFERENCE.md#control-gates) separately:
blocked input, controller UI and each radial menu during fade-out. Mark
unavailable paths as unsupported or not measured. The [Rust refactor check](../engineering/TESTING.md#movement-refactor)
does not add those behaviors.

## DROP-01

**Combine nearby drops.** Unless varied below, use passively stackable
items with matching kind, prefix and shimmer state, no active shimmer timer,
both reserved for the acting player. Keep players out of pickup range.
Measure local pixel offsets and velocity at transfer, before later motion.

| Fixture | Expected from `WorldItem.TryCombiningIntoNearbyItems` in 1.4.6.2 |
| --- | --- |
| Earlier slot: nine at x = 0. Later slot: one at x = 20. Equal y and room for ten. | Ten in the earlier slot, with a weighted x position of 2. Reverse the slots: the earlier slot still receives the items. Compare each order against its own floating-point result. |
| Receiving stack one below capacity, donor contains three. | Only one transfers. Two remain in the donor. Weight position and velocity by the transferred quantity, not the original donor count. |
| Earlier slot exactly 30 pixels away horizontally, moving away from a stationary later slot. | The inclusive check succeeds before movement. Repeat with absolute x/y gaps of 20/10 (inside) and 20/11 (outside) to distinguish Manhattan distance from a circular radius. |
| Earlier slot reserved for the acting player, later slot reserved for someone else. | No transfer. Reverse the reservations to exercise the other guard. |

The [1.4.6 notes](REFERENCE.md) describe smaller stacks moving into larger
ones. In the inspected code, **slot order selects the receiver** and the
transferred quantity determines how far it moves. Check both: the final
position alone cannot identify the surviving slot.

The [reference call order](REFERENCE.md#tracing-gameplay-across-engines)
differs from [`update_items`](../../crates/tr-app/src/world_sim/items.rs):
`drop.update` precedes [`combine_nearby`](../../crates/tr-app/src/item.rs).
The [S1-P-i47 analysis](../ANALYSIS.md#the-ground-item-pickupstacking-census-s1-p-i47-tasks1-p-i47-item-pickup-stack-2026-11-20-code-only-mode)
already records the order and `swap_remove` differences. Trace both
reservations and add a third drop to expose reordering. Keep any correction
separate from a storage refactor.

## LIGHT-01

**Remove a torch's support.** Place a torch on a single supporting block
with no wall or side support. Mine the block. Check removal of the torch,
the recovered item, changed light, sprite, placement and break cues, then
reload. Repeat with a second valid support and compare the surviving frame
and light. [Repaint and force a rebuild](../architecture/ENGINE.md#presentation-and-audio):
neither should create another drop or replay the action.

## REACH-01

**Act at the reach boundary.** With the same tool, stance, equipment and
zoom, try the last reachable tile and its immediate neighbor on each side.
Compare the mouse and manual gamepad cursor, not smart selection. Repeat
with a mining tool and a placeable item, then vary zoom and gravity. Record
cursor limit, highlight, edit permission, stack change and cue separately.
An aimable but forbidden tile is not evidence of an input error. A missing
controller route cannot pass on a mouse result.

## LANG-01

**Change language during a session.** Open the Bestiary, leave search
empty, change languages and reopen without restarting. Check the first
visible hint, clipping and results. Compare reactivating a retained search
bar with constructing a fresh one; record which path the screen took.
Repeat in crafting, which [resolves the hint differently](REFERENCE.md#tracing-gameplay-across-engines).
Test a real query and clearing it: the hint must never become filter text.
A cached string by itself does not prove a stale screen.

## SEED-01

**Generate, load and join.** Hold the numeric seed, size, difficulty and
world evil fixed. Compare no modifiers, Arachnophobia, Creepy Crawlies and
both together. The [1.4.6.2 source predicate](REFERENCE.md#tracing-gameplay-across-engines)
is true only for Arachnophobia without Creepy Crawlies. For each combination
record the resolved modifiers, generation decision, cave output and eligible
spawns. Compare the effective flag after reload and guest join. Test an older
import separately. Do not infer combined behavior from the patch summary
or infer a spawn prohibition from one quiet night.

## HM-01

**Enter Hardmode once.** Record a pre-Hardmode world, defeat the Wall of
Flesh and compare the flag, terrain conversion, drops, announcement and
new encounter eligibility. Request a save and a join during conversion
where possible, then repeat after completion. Record whether each request
waited, completed or failed. Reload, reconnect and defeat the boss again.
Check that the initial conversion does not repeat. A forced flag bypasses
the [transition being tested](REFERENCE.md#hardmode). If conversion finishes
inline, report the unavailable overlap rather than claiming a concurrency test.

## NET-01

**Resolve a conflicting placement.** Have two Rust guests target the same
cell. Record both predictions and the host's processing order, not just
arrival times. Reverse the order and repeat with a delayed confirmation.

- **Two accepted writes:** under [S2-4](../ROADMAP.md#s2-4--multiplayer-architecture)
  the last accepted write in host tick order wins. Verify the cost of each
  accepted action exactly once, even if its visible result was overwritten.
- **One refusal:** try a protected or otherwise invalid second edit. Verify
  that the refusal cannot overwrite the first result or leave a charge on
  the losing guest. Check corrections, pending actions, drops and cues.

Exercise the [actual wire path](REFERENCE.md#guest-placement). If the host
cannot accept both placements in live play, test that ordering in a labeled
fixture. Compare the final cell and both inventories after leaving the area,
returning and reconnecting. Run the retail comparison in a separate session.

## SAVE-01

**Restart a host before autosave.** Use disposable copies, a known world
path and a normal live run. Unset `TR_SHOT` and `TR_BENCH`. Verify that no
autosave occurred; [turning off the preference is insufficient](REFERENCE.md#host-shutdown).

1. Start a host and guest. Record an empty cell, an empty chest and one
   identifiable item in the host's inventory. Place a block and move the
   item into the chest. Have the guest confirm both changes.
2. Let the guest leave. Choose **Save & Exit** before autosave. Close the
   process, reopen the same character and world, then reconnect the guest.
3. Check the block, progression and each player's map. The item must exist
   exactly once, in the chest. Compare with single-player and a host that
   did autosave. Record file paths by role and revision, not private names.
4. Test a failed write, an interrupted publish and a late older autosave
   separately on disposable fixtures. Verify recovery after another restart.
   Keep window close and guest disconnect separate from explicit exit.

## PLAY-01

**Complete a progression route.** From a fresh character, mine, build,
craft, fight, die and respawn. Record equipment, crafting costs, combat
timing, drops, respawn point and map reveal before a restart. Continue via
[HM-01](#hm-01) through Moon Lord, recording boss rewards, unlocks, music
and persistent world changes. Repeat the core loop with a Rust host and
guest. Keep accelerated fixtures separate from the unassisted playthrough.
