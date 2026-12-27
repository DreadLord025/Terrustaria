//! S1-I-4 wave C — the PROJECTILE `SendData` cadence (the send path).
//!
//! The C# fans projectile sync out over three cadences, all ported here as
//! pure functions over the pool + a per-slot bookkeeping state. This module
//! is deliberately disjoint from `netglue.rs` (wave A, world-item) and
//! `net_npc_sync.rs` (wave B, NPC): it does not touch the message-id table
//! (S1-I-1) — the intents below ride the existing `27`/`29` bodies.
//!
//! # Site census (decompiled/Terraria)
//!
//! | site | C# | cadence |
//! | --- | --- | --- |
//! | spawn | `Projectile.cs:11033` (`NewProjectile` tail, after `modifier`) | one `27` per spawn, no site guard — `SendData` itself returns at `netMode == 0` (`NetMessage.cs:83-88`) |
//! | kill | `Projectile.cs:71767-71785` (`Kill`; key-unchanged check `:71777`, send `:71782`) | one `29` per kill, guarded `owner == Main.myPlayer && Main.netMode != 0` (`:71780`); the position is the **entry** snapshot (`:71774` `Vector2 vector = position`), not the death position. `Despawn` (`:71742-71753`) sends `29` with `(key, NaN, NaN)` when `owner == Main.myPlayer` |
//! | per-update | `Projectile.cs:17221-17249` (`Update` tail) | the `netUpdate`/`netSpam` budget: owner gate `:17221`, `netUpdate2` promotion `:17225-17228`, inactive spam reset `:17229-17232`, budget `< 60` / cost `+5` `:17235-17239`, refill `-1` `:17246-17249`, `netUpdate = false` tail `:17255` (and the pre-AI clear `:16782`) |
//! | section recheck | `Projectile.cs:17258-17268` (`RecheckSectionsForSkippedUpdates`, host call `:17251-17254`) | one targeted `27` per player whose skipped flag is set and whose section became active |
//! | AI immediate | `:23935` (bounce chains 7/494/150/151), `:53373` (golf), `:58784` (charm/quiver/necklace retarget), `:75300` (1037/1049), `:76373` (bobbers 99/1013/727/1014/1021/1048/1053/1054/1055/1057) | one `27` at the AI moment, ahead of the update-tail cadence block |
//! | despawn mark | `Main.cs:38931-38938` (`TryDespawningProjectile_ModifyBeforeKill`) | `aiStyle == 16 && !hostile` → `ai[0] = 1000` + one `27`, before `Kill` |
//!
//! Writer bodies: `NetMessage.cs:782-851` (`case 27`: key, position, velocity,
//! `(short)type`, the two `BitsByte` flags, then the non-zero ai/damage/
//! knockBack/originalDamage fields in flag order), `:860-863` (`case 29`:
//! `number` = key, `Vector2(number2, number3)` = the entry position).
//! Broadcast tail `NetMessage.cs:1879-1905`: `flag3` (`type == 12 ||
//! Main.projPet[type] || aiStyle == 11 || netImportant`, `:1882`) exempts the
//! projectile from section culling and clears its skipped flags; otherwise a
//! client with an inactive section is skipped and remembered
//! (`netSyncSkippedForPlayer`, `Projectile.cs:389`). A targeted send clears
//! that player's flag (`NetMessage.cs:1926-1928`).
//!
//! # Wiring status (S1-I-4d SWAP)
//!
//! `netglue.rs::proj_sync_cadence` steps `ProjSync` per fixed step and
//! `drain_proj_outbox` sends the result through the existing `27`/`29` wires.
//! This REPLACED `netglue.rs::projectile_sync_plan`'s 10 Hz diff — the two send
//! paths never both run (the no-double-send witnesses pin it). The `netUpdate
//! = true` producers (337 C# AI sites) are still a follow-up: until they land,
//! an interim change-detect producer arms `mark_dirty` (recorded in ANALYSIS),
//! and the port's AI arms keep their "net code - SKIPPED" comments. The send
//! BUDGET itself is the faithful C# gate, not the diff.

// The cadence engine is wired through netglue; the event-site helpers
// (sync_now / recheck_sections) run from the live cadence (`sync_now` drains
// the pool's `net_sync_now` flags). `despawn_mark_applies` is called by the
// right-click `TryDespawningProjectile` site (`world_sim/editing.rs`,
// `try_despawning_projectile` — A04-0038), which writes `ai[0] = 1000` and
// arms `net_sync_now` before the kill.
#![allow(dead_code)]

use crate::net;
use crate::projectile::{proj_data, ProjectilePool, MAX_PROJECTILES};

/// `Main.netMode` — 0 single-player, 1 client, 2 host.
pub(crate) const NET_SP: u8 = 0;
/// `Main.netMode` host (`Netplay.InitializeServer` `:331`), the role whose
/// `Main.myPlayer` is 255 on the vanilla server (`Netplay.cs:327`).
pub(crate) const NET_HOST: u8 = 2;

/// `Projectile.cs:17221`'s sender gate (`owner != Main.myPlayer`) under the
/// port's listen-host owner model (`netglue.rs:10309-10317`, a14-g23-6): the
/// host keeps its local player at `local_id` (slot 0) AND sends the C#
/// server-owned bodies (`owner == 255`, `Main.myPlayer == 255` on the vanilla
/// server, `Netplay.cs:327`). On a client/SP only `local_id` owns the slot.
pub(crate) fn owned_locally(owner: u8, local_id: u8, net_mode: u8) -> bool {
    owner == local_id || (net_mode == NET_HOST && owner == 255)
}

/// One send intent, in the C#'s emission order. The caller maps `Sync` to
/// `S2c::Projectile`/`C2s::Projectile` and `Kill` to `ProjectileDead` by its
/// role — the ids stay the I-1 table's `27`/`29`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ProjSend {
    /// `SendData(27, -1, -1, null, whoAmI)` — broadcast.
    Sync(net::ProjectileState),
    /// `SendData(27, i, -1, null, whoAmI)` — targeted (the section recheck).
    SyncTo {
        state: net::ProjectileState,
        client: u8,
    },
    /// `SendData(29, -1, -1, null, key, x, y)` — the kill/despawn `29`
    /// (`Kill` carries the entry position, `Despawn` carries `(NaN, NaN)`).
    Kill { key: i32, x: f32, y: f32 },
}

/// The per-slot net bookkeeping the C# carries on each `Projectile`
/// (`Projectile.cs:781-784`'s `SetDefaults` clear, `:389`'s skipped array).
#[derive(Clone, Debug)]
struct SlotNet {
    /// `this.netUpdate` — an AI arm dirtied the slot this tick.
    net_update: bool,
    /// `this.netUpdate2` — the budget parked a send; retry next tick.
    net_update2: bool,
    /// `this.netSpam` — the send budget (cost 5, cap 60, refill 1/tick).
    net_spam: i32,
    /// `netSyncSkippedForPlayer[255]` (`Projectile.cs:389`).
    sync_skipped: [bool; 255],
}

impl Default for SlotNet {
    fn default() -> Self {
        Self {
            net_update: false,
            net_update2: false,
            net_spam: 0,
            sync_skipped: [false; 255],
        }
    }
}

/// The projectile sync engine: one [`SlotNet`] per pool slot, plus the
/// per-site send functions. The C# keeps the bookkeeping on the projectile
/// itself; the port keeps it beside the pool so `projectile.rs` stays
/// untouched by this wave.
pub(crate) struct ProjSync {
    slots: Vec<SlotNet>,
}

impl Default for ProjSync {
    fn default() -> Self {
        Self {
            slots: vec![SlotNet::default(); MAX_PROJECTILES],
        }
    }
}

/// The `case 27` body's field snapshot (`NetMessage.cs:782-851`): the key,
/// position/velocity, `(short)type`, and the flag-gated ai/damage fields.
/// The `(short)` casts are C# unchecked truncations — Rust `as i16` matches.
/// `bannerIdToRespondTo` rides as `(ushort)` when non-zero (`:797-800`,
/// `:830-833`) — the spawn site fills the pool field.
pub(crate) fn state_of(pool: &ProjectilePool, slot: usize) -> net::ProjectileState {
    pool.slots()[slot].wire_state(pool.key_of(slot))
}

/// A09-0262 — the sub-step `substep`'s `case 27` body as captured at that
/// sub-step's budget point (`Projectile.cs:16710-16785,17233-17240`: the
/// `SendData(27)` runs INSIDE the sub-step `while`, so the writer serialises
/// that sub-step's position/velocity/ai, not the tick's final state). Falls
/// back to the live `state_of` when no snapshot exists (a pool that never ran
/// `update` this tick, or a send driven only by `mark_dirty`/direct callers).
fn state_of_substep(pool: &ProjectilePool, slot: usize, substep: u32) -> net::ProjectileState {
    let p = &pool.slots()[slot];
    p.net_substep_states
        .iter()
        .rev()
        .find(|(j, _)| u32::from(*j) == substep)
        .map_or_else(|| state_of(pool, slot), |(_, st)| *st)
}

/// `flag3` (`NetMessage.cs:1882`): the section-culling exemption —
/// `type == 12 || Main.projPet[type] || aiStyle == 11 || netImportant`.
/// `proj_pet` is a parameter so the pure tests can pin each leg; the live
/// callers pass `crate::projectile::proj_pet(kind)` (the verbatim
/// `Main.projPet` table, `Main.cs:9014-9138` — W4-g52).
pub(crate) fn sync_ignores_sections(
    kind: u16,
    proj_pet: bool,
    ai_style: u8,
    net_important: bool,
) -> bool {
    kind == 12 || proj_pet || ai_style == 11 || net_important
}

impl ProjSync {
    /// `Projectile.ClearAll()`'s sync half (`WorldGen.cs:7141`): every
    /// slot's `netUpdate` / `netSpam` bookkeeping returns to a fresh slot.
    pub(crate) fn reset(&mut self) {
        for s in self.slots.iter_mut() {
            *s = SlotNet::default();
        }
    }

    /// Marks a slot dirty — the port-side stand-in for the C# AI arms'
    /// `this.netUpdate = true` writes (337 sites). The AI-arm wiring is the
    /// follow-up; until then only tests and explicit callers set it.
    pub(crate) fn mark_dirty(&mut self, slot: usize) {
        if slot < self.slots.len() {
            self.slots[slot].net_update = true;
        }
    }

    /// The spawn site (`Projectile.cs:11033`): `NewProjectile`'s tail sends
    /// one `27` for the fresh slot, unguarded at the site — the only gate is
    /// `SendData`'s own `netMode == 0` return (`NetMessage.cs:83-88`). The
    /// send rides **after** `modifier`, so the caller invokes this once the
    /// slot is fully set up.
    pub(crate) fn spawn_sync(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        net_mode: u8,
    ) -> Option<ProjSend> {
        // `SetDefaults` runs on every spawn and zeroes the net state
        // (`Projectile.cs:781-784`: `netUpdate = false; netUpdate2 = false;
        // netSpam = 0; Array.Clear(netSyncSkippedForPlayer, 0, ...)`). The pool
        // recycles indices (`allocate_slot`), so the new occupant must not
        // inherit the dead one's `netSpam` / `netUpdate2` / skipped flags.
        // This subsumes the old flag3-only skipped-flag clear.
        self.slots[slot] = SlotNet::default();
        if net_mode == NET_SP {
            return None;
        }
        Some(ProjSend::Sync(state_of(pool, slot)))
    }

    /// The despawn site (`Projectile.cs:71742-71753`, `Despawn`):
    /// `OnKillOrDespawn(); active = false; if (owner == Main.myPlayer)
    /// NetMessage.TrySendData(29, -1, -1, null, key, float.NaN, float.NaN);`
    /// (no explicit netMode test at the site — `SendData` returns at
    /// `netMode == 0`, `NetMessage.cs:83-88`). Receivers see the NaN position
    /// and silently clear `active` without the `Kill` effects
    /// (`MessageBuffer.cs:1910-1918`), unlike the finite-position `29`.
    pub(crate) fn despawn_sync(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        local_id: u8,
        net_mode: u8,
    ) -> Option<ProjSend> {
        let p = &pool.slots()[slot];
        if net_mode == NET_SP || !owned_locally(p.owner, local_id, net_mode) {
            return None;
        }
        self.slots[slot] = SlotNet::default();
        Some(ProjSend::Kill {
            key: pool.key_of(slot),
            x: f32::NAN,
            y: f32::NAN,
        })
    }

    /// The `Kill` key-unchanged gate (`Projectile.cs:71773-71777`):
    /// `ProjectileKey projectileKey = key; ... if ((int)projectileKey ==
    /// (int)key)`. Returns `None` when the slot's key no longer equals
    /// `key_before` (the slot was recycled during the kill hooks), otherwise
    /// delegates to [`Self::kill_sync`].
    pub(crate) fn kill_sync_checked(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        key_before: i32,
        entry_pos: (f32, f32),
        local_id: u8,
        net_mode: u8,
    ) -> Option<ProjSend> {
        if pool.key_of(slot) != key_before {
            return None;
        }
        self.kill_sync(pool, slot, entry_pos, local_id, net_mode)
    }

    /// The kill site (`Projectile.cs:71767-71785`, `Kill`): `Kill` snapshots
    /// `key` (:71773) and `position` (:71774), runs `OnKillOrDespawn` +
    /// `Kill_Inner`, and only when the key is unchanged (:71777) clears
    /// `active` and sends one `29` if `owner == Main.myPlayer && Main.netMode
    /// != 0` (:71780-71783). `entry_pos` is the position snapshot taken at
    /// `Kill`'s entry (:71774) — the death effects may move the projectile
    /// before the send, and the wire carries the **entry** position
    /// regardless. `local_id` is THIS machine's `Main.myPlayer` (0 on the
    /// port's listen host) and the owner gate is [`owned_locally`], matching
    /// `update_cadence` (on the vanilla server `Main.myPlayer == 255`, so
    /// host-owned owner-255 bodies send too).
    pub(crate) fn kill_sync(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        entry_pos: (f32, f32),
        local_id: u8,
        net_mode: u8,
    ) -> Option<ProjSend> {
        let p = &pool.slots()[slot];
        if net_mode == NET_SP || !owned_locally(p.owner, local_id, net_mode) {
            return None;
        }
        // The slot's bookkeeping dies with it (`SetDefaults` clears on the
        // next spawn, `Projectile.cs:781-784`); the C# leaves the fields on
        // the dead object, but nothing reads them before the next defaults.
        self.slots[slot] = SlotNet::default();
        Some(ProjSend::Kill {
            key: pool.key_of(slot),
            x: entry_pos.0,
            y: entry_pos.1,
        })
    }

    /// The per-update cadence block (`Projectile.cs:17221-17249`), run once
    /// per fixed step in ascending slot order (the C# `Main.projectile` loop).
    /// The block sits at the tail of EACH sub-step `while` (`:16710`), after
    /// the `:16782` head clear (`netUpdate = false`) and that sub-step's
    /// `AI()` (`:16785`): per sub-step `netUpdate2` promotion (`:17225`) →
    /// the budget gate (`< 60` send / cost 5, else park) → the refill
    /// decrement (`:17246`). `update_dust` records the active sub-step count
    /// (`net_substeps`) and the sub-steps whose AI re-armed `netUpdate`
    /// (`net_dirty_mask`), so each sub-step replays its own send decision
    /// (extraUpdates > 0 can send once per dirty sub-step). The
    /// `netUpdate = false` tail (`:17255`) is **outside** the loop and the
    /// owner gate — it clears every slot's flag every tick, remote ones
    /// included.
    ///
    /// c2639-c2646: a pool that never ran `update` this tick (direct cadence
    /// callers/tests) has `net_substeps == 0` and falls back to one sub-step
    /// carrying only the `mark_dirty` flag.
    pub(crate) fn update_cadence(
        &mut self,
        pool: &ProjectilePool,
        local_id: u8,
        net_mode: u8,
    ) -> Vec<ProjSend> {
        let mut sends = Vec::new();
        for slot in 0..MAX_PROJECTILES {
            let p = &pool.slots()[slot];
            // `SendData`'s early return still lets the bookkeeping run in
            // the C# (the fields tick in single-player too); the port keeps
            // the same state motion, minus the sends. A slot that died of a
            // prior sub-step still ran its earlier sub-steps (`net_substeps`
            // > 0), so the replay keys on `owned_locally` and the record.
            if owned_locally(p.owner, local_id, net_mode)
                && (p.active || p.net_substeps > 0)
            {
                let (substeps, mask) = if p.net_substeps == 0 {
                    (1u32, 0u32)
                } else {
                    (p.net_substeps, p.net_dirty_mask)
                };
                for j in 0..substeps {
                    // `:16785` — this sub-step's AI arm (after the head clear
                    // it recorded). `mark_dirty` (the interim producer/tests)
                    // rides the first sub-step's `net_update`.
                    if j < 32 && (mask >> j) & 1 == 1 {
                        self.slots[slot].net_update = true;
                    }
                    self.cadence_slot(pool, slot, j, local_id, net_mode, &mut sends);
                    // `:16782` — the next sub-step starts clean; only its own
                    // AI arm or a carried `netUpdate2` can send.
                    self.slots[slot].net_update = false;
                }
            }
            // `:17255` — the tail clear, every slot, once per update.
            self.slots[slot].net_update = false;
        }
        sends
    }

    #[allow(clippy::too_many_arguments)]
    fn cadence_slot(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        substep: u32,
        local_id: u8,
        net_mode: u8,
        sends: &mut Vec<ProjSend>,
    ) {
        let p = &pool.slots()[slot];
        // `:17221` — `if (!this.active || this.owner != Main.myPlayer)
        // continue;`: a remote slot pays nothing, not even the spam refill.
        // The active term is the caller's `net_substeps` record (only an
        // active sub-step is counted); a18-015: on the host `Main.myPlayer`
        // is 255, so the server-owned owner-255 bodies pass `owned_locally`.
        if !owned_locally(p.owner, local_id, net_mode) {
            return;
        }
        let online = net_mode != NET_SP;
        let sn = &mut self.slots[slot];
        // `:17225-17228` — the parked retry promotes first.
        if sn.net_update2 {
            sn.net_update = true;
        }
        // `:17233-17244` — the budget gate.
        if sn.net_update {
            if sn.net_spam < 60 {
                sn.net_spam += 5;
                if online {
                    // A09-0262 — the snapshot of THIS sub-step's budget point
                    // (`net_substeps == 0` is the direct-caller live fallback).
                    let st = if pool.slots()[slot].net_substeps == 0 {
                        state_of(pool, slot)
                    } else {
                        state_of_substep(pool, slot, substep)
                    };
                    sends.push(ProjSend::Sync(st));
                }
                sn.net_update2 = false;
            } else {
                sn.net_update2 = true;
            }
        }
        // `:17246-17249` — the refill, after the send decision.
        if sn.net_spam > 0 {
            sn.net_spam -= 1;
        }
    }

    /// The section recheck (`Projectile.cs:17246-17256`, host only per
    /// `:17240-17243`): for each player whose skipped flag is set, an active
    /// player with an active section gets one targeted `27`, and the flag
    /// clears (`NetMessage.cs:1821-1823`). `player_active` and
    /// `section_active` are the `Main.player[i].active` and
    /// `Netplay.Clients[i].IsSectionActive(NetSectionCoordinates)` reads.
    /// `Main.player[i].active` is slot OCCUPANCY, not aliveness: a dead player
    /// still reads `active == true` (hence the C#'s `active && !dead` pair,
    /// `Player.cs:4951`), so the caller must not pass an hp>0 aliveness test
    /// here or a dead peer's parked `27` waits for the respawn (a14-g23-2).
    pub(crate) fn recheck_sections(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        player_active: &[bool; 255],
        section_active: impl Fn(u8) -> bool,
    ) -> Vec<ProjSend> {
        let mut sends = Vec::new();
        let p = &pool.slots()[slot];
        if !p.active {
            return sends;
        }
        let state = state_of(pool, slot);
        for i in 0..255usize {
            if self.slots[slot].sync_skipped[i] && player_active[i] && section_active(i as u8) {
                self.slots[slot].sync_skipped[i] = false;
                sends.push(ProjSend::SyncTo {
                    state,
                    client: i as u8,
                });
            }
        }
        sends
    }

    /// The broadcast tail's section bookkeeping (`NetMessage.cs:1879-1904`,
    /// `case 27`): `flag3` (`type == 12 || projPet || aiStyle == 11 ||
    /// netImportant`, `:1882`) clears ALL 255 skipped flags with
    /// `Array.Clear` (`:1883-1886`) regardless of the client filter. Otherwise
    /// each client the loop reaches — `receives(c)` is the C#'s
    /// `num26 != ignoreClient && buffer[num26].broadcast &&
    /// Netplay.Clients[num26].IsConnected()` (`:1889`) — is parked skipped
    /// when its section is inactive (`:1895-1898`) and cleared when active
    /// (`:1900`); clients skipped by the `:1889` continue keep their prior
    /// flag untouched. The packet fan-out itself is the server's.
    pub(crate) fn note_broadcast_clients(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        receives: impl Fn(u8) -> bool,
        section_active: impl Fn(u8) -> bool,
    ) {
        let p = &pool.slots()[slot];
        let ai_style = proj_data(p.kind).map_or(255, |d| d.ai_style);
        // W4-g52: the `projPet` table landed (`Main.cs:8728-8852`).
        if sync_ignores_sections(p.kind, crate::projectile::proj_pet(p.kind), ai_style, p.net_important) {
            self.slots[slot].sync_skipped = [false; 255];
            return;
        }
        for i in 0..255usize {
            if !receives(i as u8) {
                continue;
            }
            self.slots[slot].sync_skipped[i] = !section_active(i as u8);
        }
    }

    /// Compatibility wrapper over [`Self::note_broadcast_clients`] with an
    /// all-true client predicate (every slot receives). The live callers in
    /// `netglue.rs` currently snapshot/restore the unreached flags around
    /// this call; migrating them to `note_broadcast_clients` with the
    /// `ignoreClient`/`broadcast`/`IsConnected` predicate is the F193 c0253
    /// cross-file remainder.
    pub(crate) fn note_broadcast(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        section_active: impl Fn(u8) -> bool,
    ) {
        self.note_broadcast_clients(pool, slot, |_| true, section_active);
    }

    /// The despawn-mark site (`Main.cs:38931-38938`, A04-0038): a non-hostile
    /// aiStyle-16 (the bomb/dynamite family) projectile gets `ai[0] = 1000`
    /// and one `27` before `Kill`. Returns whether the mark applies; the
    /// caller (`world_sim::editing::try_despawning_projectile`) writes
    /// `ai[0] = 1000` through the pool, arms `net_sync_now` (the send is
    /// unguarded at the site — only `SendData`'s netMode gate applies, the
    /// cadence's `sync_now` drain) and then kills.
    pub(crate) fn despawn_mark_applies(ai_style: u8, hostile: bool) -> bool {
        ai_style == 16 && !hostile
    }

    /// W4-g52 — one player's skipped flag (`Projectile.cs:386`'s
    /// `netSyncSkippedForPlayer[i]`). The `27` relay's ignoreClient leg
    /// (`NetMessage.cs:1784`) never touches the sender's flag, so the
    /// netglue caller snapshots/restores it around `note_broadcast`.
    pub(crate) fn skipped_for(&self, slot: usize, player: u8) -> bool {
        self.slots
            .get(slot)
            .and_then(|sn| sn.sync_skipped.get(player as usize).copied())
            .unwrap_or(false)
    }

    /// W4-g52 — restore one player's skipped flag (the ignoreClient leg).
    pub(crate) fn set_skipped_for(&mut self, slot: usize, player: u8, v: bool) {
        if let Some(sn) = self.slots.get_mut(slot) {
            if let Some(f) = sn.sync_skipped.get_mut(player as usize) {
                *f = v;
            }
        }
    }

    /// W4-g52 — the whole skipped-flag row, for the not-connected legs the
    /// `:1784` continue skips before the flag write (`:1792`/`:1795`).
    pub(crate) fn skipped_snapshot(&self, slot: usize) -> [bool; 255] {
        self.slots
            .get(slot)
            .map(|sn| sn.sync_skipped)
            .unwrap_or([false; 255])
    }

    /// The AI immediate sites (`Projectile.cs:23744`/`:23760`/`:23780`,
    /// `:52472`, `:57818`, `:73866`, `:74845`): one `27` at the AI moment.
    /// The site guards differ (the bounce chains and golf gate on
    /// `owner == Main.myPlayer`; `:57818` is unguarded; `:73866`/`:74845`
    /// gate on `owner == Main.myPlayer && netMode != 0`) — the caller
    /// applies its site's guard and then calls this, which carries only
    /// `SendData`'s own netMode gate (`NetMessage.cs:83-86`).
    pub(crate) fn sync_now(
        &mut self,
        pool: &ProjectilePool,
        slot: usize,
        net_mode: u8,
    ) -> Option<ProjSend> {
        if net_mode == NET_SP {
            return None;
        }
        Some(ProjSend::Sync(state_of(pool, slot)))
    }

    /// The per-fixed-step hook `netglue.rs::proj_sync_cadence` calls (S1-I-4d,
    /// replacing `netglue.rs::projectile_sync_plan`): the update-tail cadence
    /// pass over the whole pool, in slot order. Spawn/kill/AI immediate sends
    /// are event-driven at their simulation sites and are NOT re-emitted here
    /// — that split is what keeps the C#'s send order.
    pub(crate) fn step(
        &mut self,
        pool: &ProjectilePool,
        local_id: u8,
        net_mode: u8,
    ) -> Vec<ProjSend> {
        self.update_cadence(pool, local_id, net_mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::ProjectilePool;

    /// A pool with one local-owned arrow (kind 1, aiStyle 1) at slot 0.
    fn pool_with_arrow(owner: u8) -> ProjectilePool {
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data_owned(1, owner, 100.0, 200.0, 4.0, -1.0, 10, 2.0, 0.0, 0.0)
            .expect("a free slot");
        pool
    }

    /// The spawn site (`Projectile.cs:11096`): one `27` per spawn online,
    /// nothing in single-player (`NetMessage.cs:83-86`).
    #[test]
    fn the_spawn_site_sends_one_27_online_and_nothing_offline() {
        let pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        let send = sync.spawn_sync(&pool, 0, 2).expect("the spawn send");
        match send {
            ProjSend::Sync(st) => {
                assert_eq!(st.key, pool.key_of(0));
                assert_eq!((st.x, st.y), (100.0, 200.0));
                assert_eq!((st.vx, st.vy), (4.0, -1.0));
                assert_eq!(st.kind, 1);
                assert_eq!(st.damage, 10);
                assert_eq!(st.knock_back, 2.0);
                assert_eq!(st.ai0, None, "ai[0] == 0 rides no flag");
            }
            other => panic!("expected a 27 Sync, got {other:?}"),
        }
        assert_eq!(sync.spawn_sync(&pool, 0, NET_SP), None);
        // The client role sends too — the site has no role guard.
        assert!(sync.spawn_sync(&pool, 0, 1).is_some());
    }

    /// The kill site (`Projectile.cs:77254-77257`): the owner gate, the
    /// netMode gate, and the **entry** position (`:70648`), not the current.
    #[test]
    fn the_kill_site_sends_29_with_the_entry_position_and_owner_gate() {
        let mut pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        // The death effects moved the slot after Kill's entry snapshot. A
        // locally spawned slot is not in `key_to_index` (that map only tracks
        // remote arrivals), so `upsert_remote` would spawn a duplicate rather
        // than move this slot — mutate the slot directly instead.
        let entry = (pool.slots()[0].pos.x, pool.slots()[0].pos.y);
        pool.slots_mut()[0].pos.x = 999.0;
        pool.slots_mut()[0].pos.y = 999.0;
        assert_eq!(pool.slots()[0].pos.x, 999.0, "the slot moved post-entry");
        let send = sync
            .kill_sync(&pool, 0, entry, 0, 2)
            .expect("the kill send");
        assert_eq!(
            send,
            ProjSend::Kill {
                key: pool.key_of(0),
                x: 100.0,
                y: 200.0,
            },
            "the wire carries the entry snapshot"
        );
        // A remote owner's kill sends nothing (the owner's machine sends).
        let remote = pool_with_arrow(1);
        assert_eq!(sync.kill_sync(&remote, 0, entry, 0, 2), None);
        // Single-player sends nothing.
        assert_eq!(sync.kill_sync(&pool, 0, entry, 0, NET_SP), None);
    }

    /// The budget arithmetic (`Projectile.cs:17224-17238`): cost 5, cap 60,
    /// refill 1/tick — a continuously-dirty slot sends 15 ticks, parks on
    /// the 16th, and resumes when the refill drops the budget under 60.
    #[test]
    fn the_update_cadence_budget_matches_the_csharp_arithmetic() {
        let pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        let mut sent = 0usize;
        // Ticks 1..=15: spam before the gate is 4*(k-1) < 60 → send.
        for k in 1..=15usize {
            sync.mark_dirty(0);
            let sends = sync.update_cadence(&pool, 0, 2);
            assert_eq!(sends.len(), 1, "tick {k} sends");
            sent += sends.len();
            assert_eq!(sync.slots[0].net_spam, 4 * k as i32, "tick {k} budget");
            assert!(!sync.slots[0].net_update2);
        }
        // Tick 16: spam 60 is not < 60 → park (netUpdate2), refill to 59.
        sync.mark_dirty(0);
        assert!(sync.update_cadence(&pool, 0, 2).is_empty(), "tick 16 parks");
        assert!(sync.slots[0].net_update2);
        assert_eq!(sync.slots[0].net_spam, 59);
        // Tick 17: the promotion retries, 59 < 60 → send again.
        let sends = sync.update_cadence(&pool, 0, 2);
        assert_eq!(
            sends.len(),
            1,
            "the parked retry sends once the budget frees"
        );
        assert!(!sync.slots[0].net_update2);
        assert_eq!(sent, 15);
    }

    /// The owner gate and the tail clear (`Projectile.cs:17210`, `:17244`):
    /// a remote slot never sends; a clean local slot never sends; the dirty
    /// flag clears every tick whether or not the send fired.
    #[test]
    fn the_update_cadence_gates_on_owner_and_clears_the_flag() {
        let pool = pool_with_arrow(1); // remote-owned
        let mut sync = ProjSync::default();
        sync.mark_dirty(0);
        assert!(sync.update_cadence(&pool, 0, 2).is_empty());
        assert_eq!(sync.slots[0].net_spam, 0, "a remote slot pays nothing");
        assert!(
            !sync.slots[0].net_update,
            "the :17244 tail clears even a remote slot's flag"
        );
        // Local, but clean.
        let pool = pool_with_arrow(0);
        assert!(sync.update_cadence(&pool, 0, 2).is_empty());
        // Dirty once → one send, then the flag is gone.
        sync.mark_dirty(0);
        assert_eq!(sync.update_cadence(&pool, 0, 2).len(), 1);
        assert!(!sync.slots[0].net_update);
        assert!(sync.update_cadence(&pool, 0, 2).is_empty());
        // Single-player keeps the state motion but emits nothing.
        let mut sync = ProjSync::default();
        sync.mark_dirty(0);
        assert!(sync.update_cadence(&pool, 0, NET_SP).is_empty());
        assert_eq!(sync.slots[0].net_spam, 4, "the budget still ticks offline");
    }

    /// a18-015 — the host role admits the server-owned `owner == 255` bodies
    /// (`Main.myPlayer == 255` on the vanilla server, `Netplay.cs:327`) in
    /// both the outer gate and `cadence_slot`; a client never owns 255 and
    /// still pays nothing for it.
    #[test]
    fn the_update_cadence_host_admits_owner_255_but_client_skips_it() {
        let pool = pool_with_arrow(255);
        let mut host_sync = ProjSync::default();
        host_sync.mark_dirty(0);
        let sends = host_sync.update_cadence(&pool, 0, NET_HOST);
        assert_eq!(sends.len(), 1, "the host cadences the server-owned body");
        assert_eq!(host_sync.slots[0].net_spam, 4, "the budget was spent");
        assert!(!host_sync.slots[0].net_update, "the tail clears the flag");
        // Client role (local id 1): owner 255 is not its own.
        let mut client_sync = ProjSync::default();
        client_sync.mark_dirty(0);
        assert!(client_sync.update_cadence(&pool, 1, 1).is_empty());
        assert_eq!(client_sync.slots[0].net_spam, 0, "a foreign slot pays nothing");
        assert!(!client_sync.slots[0].net_update);
        // Host local-owned bodies still pass the same predicate.
        let local = pool_with_arrow(0);
        let mut local_sync = ProjSync::default();
        local_sync.mark_dirty(0);
        assert_eq!(local_sync.update_cadence(&local, 0, NET_HOST).len(), 1);
    }

    /// The section recheck (`Projectile.cs:17246-17256`): only the skipped,
    /// active players with an active section get the targeted `27`, and the
    /// flag clears on send (`NetMessage.cs:1821-1823`).
    #[test]
    fn the_section_recheck_targets_only_skipped_active_players() {
        let pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        // The broadcast skipped clients 1 and 2 (inactive sections).
        sync.note_broadcast(&pool, 0, |c| c != 1 && c != 2);
        assert!(sync.slots[0].sync_skipped[1]);
        assert!(sync.slots[0].sync_skipped[2]);
        let mut active = [false; 255];
        active[1] = true;
        active[2] = true;
        active[3] = true;
        // Client 1's section came back; client 2's did not.
        let sends = sync.recheck_sections(&pool, 0, &active, |c| c == 1);
        assert_eq!(sends.len(), 1);
        match sends[0] {
            ProjSend::SyncTo { client, state } => {
                assert_eq!(client, 1);
                assert_eq!(state.key, pool.key_of(0));
            }
            other => panic!("expected a targeted 27, got {other:?}"),
        }
        assert!(!sync.slots[0].sync_skipped[1], "the send clears the flag");
        assert!(
            sync.slots[0].sync_skipped[2],
            "the still-inactive stays parked"
        );
        // Client 3 was never skipped — no send even though active.
        assert!(sync.recheck_sections(&pool, 0, &active, |_| true).len() == 1);
    }

    /// `flag3` (`NetMessage.cs:1777`): type 12, pets, aiStyle 11 and
    /// netImportant projectiles bypass section culling and clear the flags.
    #[test]
    fn flag3_projectiles_ignore_sections() {
        assert!(sync_ignores_sections(12, false, 0, false));
        assert!(sync_ignores_sections(1, true, 0, false));
        assert!(sync_ignores_sections(1, false, 11, false));
        assert!(sync_ignores_sections(1, false, 0, true));
        assert!(!sync_ignores_sections(1, false, 1, false));
        // A netImportant spawn clears stale skipped flags on the recycled
        // index; the broadcast note keeps them clear. The Hornet minion
        // (373) carries netImportant in proj_data (`minion || sentry`).
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_owned(
                crate::projectile::HORNET,
                0,
                0.0,
                0.0,
                0.0,
                0.0,
                10,
                0.0,
                0.0,
                0.0,
            )
            .expect("a free slot");
        assert!(
            pool.slots()[slot].net_important,
            "the Hornet is netImportant"
        );
        let mut sync = ProjSync::default();
        sync.slots[slot].sync_skipped[1] = true;
        sync.spawn_sync(&pool, slot, 2).expect("the spawn send");
        assert!(!sync.slots[slot].sync_skipped[1], "flag3 cleared the flags");
        sync.note_broadcast(&pool, slot, |_| false);
        assert!(
            !sync.slots[slot].sync_skipped[1],
            "flag3 never re-parks a client"
        );
    }

    /// The despawn mark (`Main.cs:37899-37906`): only non-hostile aiStyle-16
    /// yoyos get the `ai[0] = 1000` + `27` before the kill.
    #[test]
    fn the_despawn_mark_applies_only_to_friendly_yoyos() {
        assert!(ProjSync::despawn_mark_applies(16, false));
        assert!(!ProjSync::despawn_mark_applies(16, true));
        assert!(!ProjSync::despawn_mark_applies(1, false));
    }

    /// The AI immediate sites (`Projectile.cs:52472` etc.): one `27` at the
    /// AI moment, gated only by `SendData`'s netMode return.
    #[test]
    fn the_ai_immediate_site_sends_one_27_online() {
        let pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        let send = sync.sync_now(&pool, 0, 1).expect("the immediate send");
        assert!(matches!(send, ProjSend::Sync(st) if st.key == pool.key_of(0)));
        assert_eq!(sync.sync_now(&pool, 0, NET_SP), None);
        // The immediate send does not touch the budget — the C# site is a
        // bare SendData, outside the netSpam block.
        assert_eq!(sync.slots[0].net_spam, 0);
    }

    /// The budget block sits inside the sub-step `while` (`Projectile.cs:16710`),
    /// and the C# clears `netUpdate` at the HEAD of every sub-step (`:16782`)
    /// before `AI()` (`:16785`) re-arms it — so with `extraUpdates > 0` a
    /// per-sub-step AI can send `27` once per dirty sub-step (a18-024).
    /// `update_dust` records the active sub-step count (`net_substeps`) and
    /// the sub-steps whose AI re-armed the flag (`net_dirty_mask`); the
    /// replay sends and spends budget per dirty sub-step.
    #[test]
    fn the_update_cadence_runs_per_sub_step() {
        let mut pool = ProjectilePool::new();
        pool.spawn_with_data_owned(
            crate::projectile::MUSKET_BALL,
            0,
            0.0,
            0.0,
            0.0,
            0.0,
            10,
            0.0,
            0.0,
            0.0,
        )
        .expect("a free slot");
        assert_eq!(pool.slots()[0].extra_updates, 1);
        let mut sync = ProjSync::default();
        // Two sub-steps, both re-arming netUpdate (`:16782` head clear then
        // AI per sub-step): two 27s and +5 budget each, refill 1 each.
        pool.slots_mut()[0].net_substeps = 2;
        pool.slots_mut()[0].net_dirty_mask = 0b11;
        let sends = sync.update_cadence(&pool, 0, 2);
        assert_eq!(sends.len(), 2, "one 27 per dirty sub-step");
        assert_eq!(sync.slots[0].net_spam, 5 * 2 - 2);
        assert!(!sync.slots[0].net_update, "the tail clear runs once");
        // The next clean tick pays only the two refills.
        pool.slots_mut()[0].net_substeps = 2;
        pool.slots_mut()[0].net_dirty_mask = 0;
        assert!(sync.update_cadence(&pool, 0, 2).is_empty());
        assert_eq!(sync.slots[0].net_spam, 6);
        // Dirty only in the second sub-step: one send, two refills.
        pool.slots_mut()[0].net_substeps = 2;
        pool.slots_mut()[0].net_dirty_mask = 0b10;
        assert_eq!(sync.update_cadence(&pool, 0, 2).len(), 1);
        assert_eq!(sync.slots[0].net_spam, 6 - 1 + 5 - 1);
    }

    /// A09-0262 — each sub-step's `27` carries the snapshot captured at that
    /// sub-step's budget point (`Projectile.cs:17233-17240` sends INSIDE the
    /// sub-step loop), not the live end-of-tick state; a slot with no
    /// snapshots (direct caller / `mark_dirty`) keeps the live fallback.
    #[test]
    fn a09_0262_substep_sync_uses_per_substep_snapshot() {
        let mut pool = pool_with_arrow(0);
        pool.slots_mut()[0].pos.x = 130.0; // the tick's final state
        let mut mid = state_of(&pool, 0);
        mid.x = 110.0;
        let mut fin = state_of(&pool, 0);
        fin.x = 130.0;
        let p = &mut pool.slots_mut()[0];
        p.net_substep_states = vec![(0, mid), (1, fin)];
        p.net_substeps = 2;
        p.net_dirty_mask = 0b11;
        let mut sync = ProjSync::default();
        let xs: Vec<f32> = sync
            .update_cadence(&pool, 0, 2)
            .into_iter()
            .map(|s| match s {
                ProjSend::Sync(st) => st.x,
                other => panic!("expected Sync, got {other:?}"),
            })
            .collect();
        assert_eq!(xs, vec![110.0, 130.0], "sub-step 0 sends the mid-tick snapshot");
        // Carried `netUpdate2` (no AI arm this sub-step) still reads the
        // sub-step's own snapshot.
        let mut sync = ProjSync::default();
        sync.slots[0].net_update2 = true;
        pool.slots_mut()[0].net_dirty_mask = 0;
        let sends = sync.update_cadence(&pool, 0, 2);
        assert_eq!(sends.len(), 1);
        assert!(matches!(sends[0], ProjSend::Sync(st) if st.x == 110.0));
        // No snapshots (direct cadence caller / `mark_dirty`): live fallback.
        pool.slots_mut()[0].net_substep_states.clear();
        pool.slots_mut()[0].net_substeps = 0;
        let mut sync = ProjSync::default();
        sync.mark_dirty(0);
        let sends = sync.update_cadence(&pool, 0, 2);
        assert!(matches!(sends.as_slice(), [ProjSend::Sync(st)] if st.x == 130.0));
    }

    /// The `case 27` field snapshot (`NetMessage.cs:776-841`): the non-zero
    /// ai flags, the `(short)` truncations, the originalDamage field.
    #[test]
    fn the_state_snapshot_matches_the_case27_body() {
        let mut pool = pool_with_arrow(0);
        let slot = pool
            .spawn_with_data_owned(1, 0, 0.0, 0.0, 0.0, 0.0, 70000, 0.0, 1.5, 2.5)
            .expect("a free slot");
        pool.set_original_damage(slot, 70000);
        let st = state_of(&pool, slot);
        assert_eq!(st.ai0, Some(1.5));
        assert_eq!(st.ai1, Some(2.5));
        assert_eq!(st.ai2, None);
        // `(short)70000` truncates to 4464 in the C# unchecked cast.
        assert_eq!(st.damage, 70000i32 as i16);
        assert_eq!(st.original_damage, 70000i32 as i16);
    }

    /// F193 c0253 — `NetMessage.cs:1889-1901`: the `case 27` loop continues
    /// past `ignoreClient` / `!broadcast` / `!IsConnected()` BEFORE the flag
    /// write, so those clients keep their prior flag; the reached clients
    /// park `true` on `!IsSectionActive` and clear `false` when active.
    #[test]
    fn c0253_note_broadcast_writes_only_reached_clients() {
        let pool = pool_with_arrow(0);
        let mut sync = ProjSync::default();
        sync.slots[0].sync_skipped[1] = true; // ignoreClient: preserved
        sync.slots[0].sync_skipped[2] = false; // reached, inactive: true
        sync.slots[0].sync_skipped[3] = true; // !broadcast: preserved
        sync.slots[0].sync_skipped[4] = true; // reached, active: false
        sync.slots[0].sync_skipped[5] = true; // !IsConnected: preserved
        sync.note_broadcast_clients(&pool, 0, |c| c != 1 && c != 3 && c != 5, |c| c == 4);
        assert!(sync.slots[0].sync_skipped[1], "ignoreClient: flag untouched");
        assert!(sync.slots[0].sync_skipped[2], "reached inactive: parked");
        assert!(sync.slots[0].sync_skipped[3], "!broadcast: flag untouched");
        assert!(!sync.slots[0].sync_skipped[4], "reached active: cleared");
        assert!(sync.slots[0].sync_skipped[5], "!IsConnected: flag untouched");
    }

    /// F193 c0253 — `NetMessage.cs:1882-1886`: `flag3` clears ALL 255 flags
    /// (`Array.Clear`) before the per-client loop, regardless of the filter.
    #[test]
    fn c0253_note_broadcast_flag3_clears_every_slot() {
        let mut pool = ProjectilePool::new();
        let slot = pool
            .spawn_with_data_owned(
                crate::projectile::HORNET,
                0,
                0.0,
                0.0,
                0.0,
                0.0,
                10,
                0.0,
                0.0,
                0.0,
            )
            .expect("a free slot");
        let mut sync = ProjSync::default();
        sync.slots[slot].sync_skipped = [true; 255];
        sync.note_broadcast_clients(&pool, slot, |_| false, |_| false);
        assert_eq!(
            sync.slots[slot].sync_skipped,
            [false; 255],
            "flag3 clears all 255 flags"
        );
    }

    /// c2649 — an AI-moment immediate `27` site arms the pool's
    /// `net_sync_now` flag; the drain returns the flagged slots in order and
    /// clears them, and `sync_now` sends one `27` outside the `netSpam`
    /// budget (`Sync` on any online role, nothing in single-player).
    #[test]
    fn c2649_the_ai_immediate_flag_drains_through_sync_now() {
        let mut pool = pool_with_arrow(0);
        pool.slots_mut()[0].net_sync_now = true;
        let slots = pool.take_sync_now_slots();
        assert_eq!(slots, vec![0]);
        assert!(pool.take_sync_now_slots().is_empty(), "the drain clears the flag");
        let mut sync = ProjSync::default();
        let send = sync.sync_now(&pool, slots[0], 2).expect("the immediate send");
        assert!(matches!(send, ProjSend::Sync(st) if st.key == pool.key_of(0)));
        assert_eq!(sync.slots[0].net_spam, 0, "outside the budget");
        // `clear_net_update_flags` (the world-switch cleanup) clears it too.
        pool.slots_mut()[0].net_sync_now = true;
        pool.clear_net_update_flags();
        assert!(!pool.slots()[0].net_sync_now);
        // Single-player: the helper emits nothing (`SendData` netMode gate).
        assert_eq!(sync.sync_now(&pool, 0, NET_SP), None);
    }
}
