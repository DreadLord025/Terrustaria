# Engine boundaries and state ownership

**Proposed design for [RFC 0001](../decisions/0001-rust-native-migration.md)** ·
[Current modules](../ARCHITECTURE.md#where-to-look) · [Current frame flow](../ARCHITECTURE.md#frame-flow)

Keep the five crates. Change what a rule can read and write before moving
files. The test for a useful boundary is whether a contributor can run the
rule with its actual inputs, without constructing `App` or opening a device.

## Where the work belongs

```text
Window events and UI                 Peer messages
        | bindings, focus, aim              | decode, identify sender
        +------------------+----------------+
                           v
            tr-app/src/app: session, clock, phase order
                           | actions and borrowed state
                           v
            tr-app/src/world_sim and entity modules
                           | world operations
                           v
            tr-core: world data and invariants
```

This is the call direction for an authoritative action. Results return to
the caller. The simulation applies gameplay consequences in order; the
application passes views and cues to presentation, confirmed changes to
peers and a consistent revision to storage when requested. None of these
arrows requires an event bus, another thread or a copy of the whole world.

| Boundary today | Target responsibility |
| --- | --- |
| [`App`](../../crates/tr-app/src/app/mod.rs) connects devices, settings, world, character and session. | Keep composition here. On entry, bind a character, world and role. The [frame coordinator](../../crates/tr-app/src/app/frame/world.rs) checks gates and lends each phase only the state it needs. |
| [`world_sim`](../../crates/tr-app/src/world_sim/) functions often take `&mut App`. | Keep player and entity decisions here. Pass small values, read-only views, disjoint mutable borrows and the assigned random stream. Return outcomes, not callbacks into `App`. |
| [`tr-core` edits](../../crates/tr-core/src/edit.rs) already return results such as [`TileKill`](../../crates/tr-core/src/edit/kill.rs). | Extend that pattern. Core owns tile invariants; the caller resolves game-specific consequences. No upward imports or second world model. |
| UI, drawing, sound, networking and saves have access to live state. | Translate inputs or consume results. A screen can show a cost, not charge it. A packet handler cannot independently award a drop. |

Prefer the existing types and generated tables. Distinguish tile coordinates
from pixels, durable content IDs from live entity handles, and rejection
from a stale handle or an I/O error. Validate handles after slot reuse.
Do not replace `App` with an equally broad context or split out a crate
until there is an independent caller and a clear dependency direction.

## Movement input

[`update_player`](../../crates/tr-app/src/world_sim/player.rs) already passes
[`PlayerInput`](../../crates/tr-app/src/player.rs) to movement. The dependency
to remove is on the **input** side. These are illustrative signatures, not
new APIs:

```text
Today:    player_input(&App, bindings, map_open, text_input, hold_right, hold_jump)
            -> PlayerInput
Proposed: sample at the same point in update_player using App and input_map
            -> resolved actions, focus gates, test holds, item and water facts
          map those values without App -> PlayerInput
```

Keep keyboard and mouse resolution in the [binding adapter](../../crates/tr-app/src/input_map.rs).
Read the swing, selected item's `use_turn` and water style at the original
sample, not at the window event. End these reads before borrowing the player
for movement. Leave quick-use edges, physics and the clock alone. Check the
[mapping in isolation and through its caller](../engineering/TESTING.md#movement-refactor).

## One placement from input to disk

Today [`can_place`](../../crates/tr-app/src/world_sim/editing.rs) reads
`&App`; a guest request also reaches a [different host path](../gameplay/REFERENCE.md#guest-placement).
For an ordinary consumable torch, the proposed division is:

1. **Request.** A screen consumes its own click or passes the selected slot
   and aim to the game, never both. A peer adapter identifies the actor and
   session. Neither path supplies a trusted claim that placement succeeded.
2. **Decide.** Borrow the actor's reach and use state, selected stack and
   relevant world data. Check the current item, target, occupancy and
   support. A preview cannot authorize a later commit against a changed
   cell. Share the rule, not necessarily the call time: moving a peer edit
   from network dispatch to item use can change what an intervening reader sees.
3. **Apply once.** A successful action changes the tile and charges the
   stack before the next dependent read. A rejection does neither. Preserve
   any distinct failure effects. Resolve support changes and drops in their
   required order; expose the affected cells and neighbors to framing and
   lighting. Do not publish half a multi-tile edit.
4. **Present and confirm.** Select cues once per actual action. Match the
   host result to the guest's prediction. Correct both tile and stack on
   refusal, then reconsider later pending actions in order. A redraw or
   confirmation must not repeat a charge, drop or cue.
5. **Persist.** A save after confirmation includes the edit and its cost.
   Reopen the world and character; remove the support and check the next
   outcome in [LIGHT-01](../gameplay/GAMEPLAY_CONTRACTS.md#light-01).

[S2-4](../ROADMAP.md#s2-4--multiplayer-architecture) already chooses host
authority, prediction, interpolation and interest management. The network
design must explain how to correlate a refusal, refresh a region whose base
is stale and discard old-session results. This is not a claim that current
packets carry action IDs. Interpolation changes the displayed pose, not
which hit or edit the host accepts.

## What must stay ordered

- **Clocks.** The [live clock](../../crates/tr-app/src/app/frame.rs) accepts
  one 1/60-second update when due and banks at most three more. A world
  step can still be gated; some systems have [their own accumulators](../../crates/tr-app/src/world_sim/step.rs).
  Keep pre-gate work, accepted updates, world steps and presentations
  distinct. Do not add catch-up steps in a refactor.
- **Readers.** A later hit may need to see a death before a slot is
  reclaimed. A stack transfer can change the next distance check. Identify
  the first reader of each write before deferring it to a batch.
- **Storage and workers.** [S2-1](../ROADMAP.md#s2-1--the-entity-engine-soa--two-phase-tick)
  specifies manual structure-of-arrays storage, stable IDs, a spatial
  grid and two phases, not an ECS framework. Compare layout changes with
  the serial walk first. Parallelize only independent reads and writes;
  preserve source order for ties. Compare serial, one-worker and multi-worker
  results at the first dependent reader, not just at the end of the tick.
- **Randomness.** Preserve stream identity, branch and draw order, including
  [cross-world history](../gameplay/REFERENCE.md#random-streams). A headless
  test that omits a shared draw-time consumer proves only the isolated rule.

## Presentation and audio

[`draw_half_pre_snapshots`](../../crates/tr-app/src/app/frame/world.rs)
advances camera and background state. Dust in [`draw_region`](../../crates/tr-app/src/app/frame/draw.rs)
can read `drawn_this_update` and consume `rngs.global()` before the frame
marks the update drawn. Prepare those decisions at the established point.
Retrying [GPU submission](../../crates/tr-render/src/sprite.rs) should reuse
prepared ranges, not repeat scene preparation. Keep [decoding](../../crates/tr-content/src/lib.rs)
independent of the GPU. Preserve layer order, source rectangles, snapping,
tint math, blending and UI scale.

For each `WorldFrameKey` change, list the range's inputs and invalidation
sites. Compare reuse with a forced rebuild and the first frame after a
change in camera, zoom, viewport, light, animation or entities. Test movement
within a camera tile and across its edge. A cheaper stale frame is a failure.

Keep [audibility and pitch](../../crates/tr-app/src/sound.rs) separate from
[playback](../../crates/tr-app/src/audio.rs). Preserve voice checks that
precede random draws. Two real hits can produce two cues; repainting one
hit cannot. Check loop removal, pause, world exit and music transitions
through a boss encounter. A cue log does not test mixing or audible timing.

## Session changes and durable state

Bindings, settings and reusable content survive a world change. Inventory
and equipment follow the character; tiles, containers and boss flags follow
the world. The explored map belongs to the pair. Rebuild derived indexes
and clear old peer handles, predictions, world caches and voices. Test
world A → B → A with two characters, a failed load and a late job result.

For **Save & Exit**, capture the role, destinations and session identity
before teardown. Single-player and host own the world; a guest never writes
it. Each player saves their confirmed character and applicable map.

1. Stop accepting actions at a known boundary. Resolve pending confirmations
   and choose a complete revision. If [Hardmode conversion](../gameplay/REFERENCE.md#hardmode)
   is in progress, coordinate with it rather than saving a partial change.
2. Give background work owned inputs and a base revision. Check identity
   before installing a result **and before publishing a file**. Ignoring a
   stale callback cannot undo an older autosave overwriting a newer save.
3. Validate writes and retain the last good state. Replacing one file cannot
   atomically transfer an item between a character file and a world chest.
   Recover a matched native set or report an incomplete save before resuming.
4. Release the session only after required writes succeed. On failure, keep
   enough state to retry without replaying the action. [SAVE-01](../gameplay/GAMEPLAY_CONTRACTS.md#save-01)
   distinguishes explicit exit, disconnect and window close.
