//! S1-I-4 wave B — the NPC-STATE sync subsystem's SendData cadence.
//!
//! The C# server does not broadcast the whole NPC set on a timer: every NPC
//! carries its own throttle (`NPC.netUpdate` / `NPC.netSpam`, `NPC.cs:6147-6159`)
//! and the send sites fan out from `NPC.UpdateNPC`'s tail (`NPC.cs:91752-91754`)
//! through `NPC.UpdateNetworkCode` (`NPC.cs:91822-91871`), with the per-client
//! culling in `NetMessage.SendData`'s `case 23` / `case 28` arms
//! (`NetMessage.cs:1824-1855` / `1856-1867`). This module ports that cadence 1:1 as pure
//! decision functions over an outbox of [`NpcSend`]s, in the exact C# send
//! order.
//!
//! WIRED (S1-I-4d): `netglue.rs::npc_sync_cadence` steps `update_network_code`
//! per NPC per fixed step (host-only) and `flush_npc_outbox` drains the result
//! through the existing `S2c::NpcInfo` / `NpcHouse` / `NpcBuffs` wires. This
//! REPLACED the old whole-set 10 Hz broadcast — the two paths never both run.
//! No message-id table changes (I-1).
//!
//! Site map (the NPC life/ai/buff sync sites of the research/17 census):
//! - `23 SyncNPC` cadence gate: `NPC.UpdateNetworkCode`'s netSpam throttle
//!   (`NPC.cs:91841-91857`).
//! - `23` fan-out + section culling: `NetMessage.cs:1824-1855`; targeted
//!   `SendData(23, i)`: `NetMessage.cs:1919-1931`.
//! - `23` proximity stream: `NPC.StreamUpdatesToNearbyPlayers`
//!   (`NPC.cs:91873-91914`); skipped-section recheck
//!   `NPC.RecheckSectionsForSkippedUpdates` (`NPC.cs:91916-91926`).
//! - `23` on death: `UpdateNPC`'s `life <= 0` arm (`NPC.cs:91619-91626`).
//! - `28 DamageNPC`: client strike `NPC.StrikeNPC` (`NPC.cs:82172-82216`),
//!   the server's `spawnNeedsSyncing` cascade (`NetMessage.cs:104-108`) and
//!   the `case 28` section-culled relay (`NetMessage.cs:1856-1867`).
//! - `53/54/137` buffs: `AddBuff` (`NPC.cs:91190-91247`), `DelBuff`
//!   (`NPC.cs:91266-91287`), `RequestBuffRemoval` (`NPC.cs:91249-91264`),
//!   the expired-buff sweep `UpdateNPC_BuffClearExpiredBuffs`
//!   (`NPC.cs:93152-93171`), `Transform`'s pair (`NPC.cs:82111-82115`).
//! - `153 NPCHurtByDebuff`: `ApplyEelWhipDoT` (`NPC.cs:93105-93124`).
//! - `60 NPCHomeChange`: `UpdateNetworkCode`'s town tail
//!   (`NPC.cs:91860-91870`).
//! - The `Main.cs` UpdateNPCs loop itself sends nothing: `UpdateWorld_NPCs`
//!   (`Main.cs:18228-18232`) only calls `NPC.UpdateNPC(k)` per slot in index
//!   order — every NPC send rides the per-NPC tail above.

use glam::Vec2;
use std::sync::atomic::{AtomicU64, Ordering};

/// `NPC.netSpamPacketLimit` (`NPC.cs:6153`).
pub(crate) const NET_SPAM_PACKET_LIMIT: i32 = 3;
/// `NPC.netSpamTicksPerPacket` (`NPC.cs:6155`).
pub(crate) const NET_SPAM_TICKS_PER_PACKET: i32 = 30;
/// `NPC.netSpamTicksPerPacketForBosses` (`NPC.cs:6157`).
pub(crate) const NET_SPAM_TICKS_PER_PACKET_FOR_BOSSES: i32 = 5;
/// `Main.npcStreamSpeed`'s default (`Main.cs:453`). The `npcstream=` override
/// (`Main.cs:5350-5356`) only exists in `Main.LoadDedConfig`, reached from
/// `LaunchInitializer.LoadServerParameters` under `Main.dedServ`
/// (`LaunchInitializer.cs:15-18, 201-205`); the port has no DedServ
/// bootstrap (`main.rs`, `settings.rs`), so the in-window host keeps 30.
pub(crate) const NPC_STREAM_SPEED: i32 = 30;

/// `NPC.PlayerNetSyncState` (`NPC.cs:32-37`): the per-player stream/skip
/// counters, cleared by `Array.Clear` on a priority `23`
/// (`NetMessage.cs:1835`) and by a targeted send (`NetMessage.cs:1924`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PlayerNetSyncState {
    pub skipped_syncs: u8,
    pub stream_counter: u8,
}

/// The per-NPC network fields (`NPC.cs:6147-6167`: `netUpdate`, the two
/// pending cooldowns, `netSpam`, `spawnNeedsSyncing`, `netStream`,
/// `playerNetSyncState`). `SetDefaults` resets them with `netUpdate = true`
/// and both pending flags false (`NPC.cs:8570-8572`); this Rust `Default`
/// keeps `net_update: false`, so the caller arms it (`netglue.rs`
/// `npc_sync_cadence` sets `net_update` on a body change and
/// `spawn_needs_syncing` on first sight).
#[derive(Clone, Debug)]
pub(crate) struct NpcNetState {
    /// `NPC.netUpdate` (`NPC.cs:6147`) — the AI sets it; `UpdateNPC`'s tail
    /// clears it after `UpdateNetworkCode` (`NPC.cs:91754`; also `:91623` on
    /// the death arm).
    pub net_update: bool,
    /// `NPC.netUpdatePendingSpamCooldown` (`NPC.cs:6149`).
    pub pending_spam_cooldown: bool,
    /// `NPC.netUpdatePendingFullSpamCooldown` (`NPC.cs:6151`).
    pub pending_full_spam_cooldown: bool,
    /// `NPC.netSpam` (`NPC.cs:6159`).
    pub net_spam: i32,
    /// `NPC.netStream` (`NPC.cs:6165`) — the proximity-stream tick counter.
    pub net_stream: i32,
    /// `NPC.spawnNeedsSyncing` (`NPC.cs:6163`; set at `NPC.cs:81764`).
    pub spawn_needs_syncing: bool,
    /// `NPC.playerNetSyncState[255]` (`NPC.cs:6167`).
    pub sync: [PlayerNetSyncState; 255],
    /// `NPC.oldHomeless` / `oldHomeTileX` / `oldHomeTileY` — the `60`
    /// change-detect tail's previous values (`NPC.cs:91862-91869`). The C#
    /// field initialisers seed them `(false, -1, -1)` (`NPC.cs:6571-6575`).
    pub old_home: (bool, i32, i32),
}

impl Default for NpcNetState {
    fn default() -> Self {
        Self {
            net_update: false,
            pending_spam_cooldown: false,
            pending_full_spam_cooldown: false,
            net_spam: 0,
            net_stream: 0,
            spawn_needs_syncing: false,
            sync: [PlayerNetSyncState::default(); 255],
            old_home: (false, -1, -1),
        }
    }
}

/// The NPC fields the cadence reads. The caller (a future `net_tick` hook)
/// fills this from `crate::npc::Npc`; `boss`/`net_always` come from the
/// kind's `SetDefaults` (`NPC.cs:8466`; `boss = true` e.g. `:8756`,
/// `net_always = true` e.g. `:8819`), `proximity_sync` from
/// `NPCID.Sets.UsesMultiplayerProximitySyncing` (`NPCID.cs:4817` =
/// `Factory.CreateBoolSet(true, 398, 397, 396)`, `SetFactory.cs:97-108` —
/// TRUE for every type EXCEPT 396/397/398, the Martian saucer parts, which
/// `NPC.StreamUpdatesToNearbyPlayers` skips at `NPC.cs:91875`), `section` from
/// `NPC.NetSectionCoordinates` (`NPC.cs:6930`), `has_head_index` from
/// `NPC.TypeToDefaultHeadIndex(type) > 0` (`NPC.cs:91860`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct NpcView {
    pub active: bool,
    pub life: i32,
    pub boss: bool,
    pub town_npc: bool,
    pub net_always: bool,
    pub proximity_sync: bool,
    pub vx: f32,
    pub vy: f32,
    pub center: Vec2,
    pub section: (i32, i32),
    pub has_head_index: bool,
    /// `(homeless, homeTileX, homeTileY)` — the town tail's current values.
    pub home: (bool, i32, i32),
}

/// One player slot as the cadence sees it: `Main.player[i].active`,
/// `ReportedCameraPosition` (`NPC.cs:90649`) and
/// `Netplay.Clients[i].IsSectionActive(npc.NetSectionCoordinates)`
/// (`NetMessage.cs:1740`). Index = the client id.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerView {
    pub active: bool,
    pub connected: bool,
    pub camera: Vec2,
    /// Precomputed per (player, NPC-section) by the caller.
    pub section_active: bool,
}

/// One queued send, in C# emission order. `to: None` is `remoteClient = -1`
/// (broadcast); `Some(i)` is the targeted `SendData(23, i, ...)` of the
/// stream/recheck sites. The bodies ride the existing `net.rs` messages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NpcSend {
    /// `23 SyncNPC` (`NetMessage.cs:686-748`).
    State { slot: i16, to: Option<u32> },
    /// `28 DamageNPC` (`NetMessage.cs:844-850`); `to: None` = the client's
    /// send-to-server, `Some(i)` = one leg of the server relay.
    Strike { slot: i16, to: Option<u32> },
    /// `54 NPCBuffs` — the full live list (`NetMessage.cs:1024-1039`).
    BuffList { slot: i16 },
    /// `53 AddNPCBuff` (`NetMessage.cs:1019-1022`).
    AddBuff { slot: i16, buff: u16, time: i16 },
    /// `137 RemoveNPCBuff` (`NetMessage.cs:1583`).
    RemoveBuff { slot: i16, buff: u16 },
    /// `153 NPCHurtByDebuff` (`NetMessage.cs:1646`).
    DebuffDot { slot: i16, amount: i32 },
    /// `60 NPCHomeChange` (`NetMessage.cs:1067-1071`).
    TownHome {
        slot: i16,
        homeless: bool,
        x: i32,
        y: i32,
    },
}

/// `NetMessage.SendData`'s `case 23` fan-out (`NetMessage.cs:1719-1749`)
/// and the targeted arm (`NetMessage.cs:1814-1825`). Mutates the NPC's
/// sync state exactly like the C#: a priority send (`flag4`) clears every
/// counter; a non-priority broadcast skips a client whose section is
/// inactive up to 4 times, then forces through; a targeted send always
/// lands and resets that client's state.
fn send_state(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    to: Option<u32>,
    players: &[PlayerView; 256],
    out: &mut Vec<NpcSend>,
) {
    if let Some(i) = to {
        // NetMessage.cs:1814-1825: targeted — reset the slot's state, send.
        // The sync array is 255 long (`NPC.cs:6167`); client 255 is never
        // connected, so a targeted 255 never reaches the reset.
        if (i as usize) < 255 && players[i as usize].connected {
            st.sync[i as usize] = PlayerNetSyncState::default();
            out.push(NpcSend::State { slot, to: Some(i) });
        }
        return;
    }
    // NetMessage.cs:1722: the priority test.
    let priority = view.boss
        || view.net_always
        || view.town_npc
        || !view.active
        || view.life <= 0
        || st.spawn_needs_syncing;
    if priority {
        // NetMessage.cs:1725-1730.
        st.spawn_needs_syncing = false;
        st.net_stream = 0;
        st.net_update = false;
        st.pending_spam_cooldown = false;
        st.pending_full_spam_cooldown = false;
        st.sync = [PlayerNetSyncState::default(); 255];
    }
    // NetMessage.cs:1732 loops 256 but slot 255 is never connected; the C#
    // sync array is 255 long (`NPC.cs:6167`), so stop before slot 255.
    for (i, p) in players.iter().take(255).enumerate() {
        if !p.connected {
            continue; // NetMessage.cs:1734 (ignoreClient is -1 at every site here)
        }
        if !priority {
            // NetMessage.cs:1740-1744.
            if st.sync[i].skipped_syncs < 4 && !p.section_active {
                st.sync[i].skipped_syncs += 1;
                continue;
            }
            st.sync[i] = PlayerNetSyncState::default(); // NetMessage.cs:1745
        }
        out.push(NpcSend::State {
            slot,
            to: Some(i as u32),
        });
    }
}

/// A09-0312 — `NetMessage.SendData(23, -1, -1, null, slot)` at a live event
/// site that does NOT spend the `netSpam` budget (`NPC.cs:80851`, the Mystic
/// Frog teleport): the same `case 23` fan-out `send_state` runs for the
/// cadence — the `flag4` priority clear only when the NPC qualifies, else the
/// per-client `IsSectionActive` skip budget up to 4 (`NetMessage.cs:1824-1855`).
/// The caller serialises its body BEFORE the call (the C# writer reads
/// `spawnNeedsSyncing` before the fan-out clears it) and sends it to each
/// `to: Some(client)` target emitted here.
pub(crate) fn send_state_now(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    players: &[PlayerView; 256],
    out: &mut Vec<NpcSend>,
) {
    send_state(st, view, slot, None, players, out);
}

/// `NPC.NetUpdateIgnoreSpamLimit` (`NPC.cs:91807-91815`). The C# calls it from
/// the AI transition sites (`NetUpdateIgnoreSpamLimit()` callers across
/// `NPC.cs`); the port's AI arms the `Npc.net_update_ignore_spam` latch
/// (`npc_ai_style16.rs`, the aiStyle-16 flop, `NPC.cs:24124`) and
/// `netglue.rs::npc_sync_cadence` routes it here before the plain `netUpdate`
/// flag so a transition spends one packet of the `netSpam` budget and syncs
/// immediately. The interim body-diff producer still arms a plain `netUpdate`
/// (it runs every tick a body changes, so spending the budget there would
/// defeat the `netSpam` gate).
pub(crate) fn net_update_ignore_spam_limit(st: &mut NpcNetState, boss: bool) {
    let num = if boss {
        NET_SPAM_TICKS_PER_PACKET_FOR_BOSSES
    } else {
        NET_SPAM_TICKS_PER_PACKET
    };
    if !st.net_update || st.net_spam > num * NET_SPAM_PACKET_LIMIT {
        st.net_spam -= num;
    }
    st.net_update = true;
}

/// `NPC.NetUpdateLowPriority` (`NPC.cs:91817-91820`).
pub(crate) fn net_update_low_priority(st: &mut NpcNetState) {
    st.pending_full_spam_cooldown = true;
}

/// `NPC.RecheckSectionsForSkippedUpdates` (`NPC.cs:91916-91926`): a client
/// that was skipped and whose section became active gets a targeted `23`.
fn recheck_sections(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    players: &[PlayerView; 256],
    out: &mut Vec<NpcSend>,
) {
    // NPC.cs:91919 loops `array.Length` = 255 (playerNetSyncState[255]).
    for (i, p) in players.iter().take(255).enumerate() {
        if st.sync[i].skipped_syncs > 0 && p.active && p.section_active {
            send_state(st, view, slot, Some(i as u32), players, out);
        }
    }
}

/// `NPC.StreamUpdatesToNearbyPlayers` (`NPC.cs:91873-91914`): the
/// distance-banded proximity stream for the saucer parts.
fn stream_updates_to_nearby_players(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    players: &[PlayerView; 256],
    npc_stream_speed: i32,
    out: &mut Vec<NpcSend>,
) {
    // NPC.cs:91875: the four-way gate (the C# double compare of the sum).
    if npc_stream_speed <= 0
        || view.town_npc
        || !view.proximity_sync
        || (view.vx.abs() + view.vy.abs()) as f64 <= 0.5
    {
        return;
    }
    st.net_stream += 1; // NPC.cs:91879
    if st.net_stream < npc_stream_speed {
        return;
    }
    st.net_stream = 0; // NPC.cs:91884
    // NPC.cs:91885 walks `i < 255` (slot 255 is vanilla's "no player" slot).
    for (i, p) in players.iter().take(255).enumerate() {
        if !p.active {
            continue; // NPC.cs:91887
        }
        let dist = (view.center - p.camera).length();
        // NPC.cs:91889-91906: boss 8, else the 250/500/1000/1500 px bands.
        let add: u8 = if view.boss {
            8
        } else if dist < 250.0 {
            8
        } else if dist < 500.0 {
            4
        } else if dist < 1000.0 {
            2
        } else if dist < 1500.0 {
            1
        } else {
            0
        };
        // NPC.cs:91907: `playerNetSyncState[i].streamCounter += (byte)num2`
        // — the C# byte add wraps mod 256 (`NPC.cs:36` `public byte streamCounter`).
        st.sync[i].stream_counter = st.sync[i].stream_counter.wrapping_add(add);
        if st.sync[i].stream_counter >= 8 {
            // NPC.cs:91908-91910 — the targeted send resets the counter via
            // NetMessage.cs:1923-1925.
            send_state(st, view, slot, Some(i as u32), players, out);
        }
    }
}

/// `NPC.UpdateNetworkCode` (`NPC.cs:91822-91871`) — the per-tick cadence
/// gate. Call once per NPC per fixed step, in slot order (the
/// `Main.UpdateWorld_NPCs` loop, `Main.cs:17948-17952`); the caller clears
/// `net_update` afterwards (`NPC.cs:91752-91754`, see [`npc_sync_tick`]).
pub(crate) fn update_network_code(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    net_mode: u8,
    players: &[PlayerView; 256],
    npc_stream_speed: i32,
    out: &mut Vec<NpcSend>,
) {
    // NPC.cs:91825-91828: an inactive slot always wants a (despawn) update.
    if !view.active {
        st.net_update = true;
    }
    if net_mode != 2 {
        return; // NPC.cs:91829-91832
    }
    if view.town_npc {
        // NPC.cs:91833-91836: town NPCs never bank more than one packet.
        st.net_spam = st.net_spam.min(NET_SPAM_TICKS_PER_PACKET);
    }
    if !view.active {
        st.net_spam = 0; // NPC.cs:91837-91840
    }
    // NPC.cs:91841-91853: the throttle.
    if st.net_update
        || st.pending_spam_cooldown
        || (st.pending_full_spam_cooldown && st.net_spam == 0)
    {
        let num = if view.boss {
            NET_SPAM_TICKS_PER_PACKET_FOR_BOSSES
        } else {
            NET_SPAM_TICKS_PER_PACKET
        };
        if st.net_spam <= NET_SPAM_PACKET_LIMIT * num {
            st.net_spam += num;
            send_state(st, view, slot, None, players, out); // NPC.cs:91847
        } else {
            st.pending_spam_cooldown = true; // NPC.cs:91851
        }
    }
    if st.net_spam > 0 {
        st.net_spam -= 1; // NPC.cs:91854-91857
    }
    // NPC.cs:91858-91859: the two per-player passes, in this order.
    recheck_sections(st, view, slot, players, out);
    stream_updates_to_nearby_players(st, view, slot, players, npc_stream_speed, out);
    // NPC.cs:91860-91870: the town home change-detect tail.
    if view.active && view.town_npc && view.has_head_index {
        let (homeless, hx, hy) = view.home;
        if st.old_home != (homeless, hx, hy) {
            out.push(NpcSend::TownHome {
                slot,
                homeless,
                x: hx,
                y: hy,
            });
        }
        st.old_home = (homeless, hx, hy);
    }
}

/// The `UpdateNPC` tail hook `net_tick` can call: per slot, in index order,
/// `UpdateNetworkCode(i)` then `netUpdate = false` (`NPC.cs:91752-91754`).
/// The death arm (`NPC.cs:91622-91623`) is the same pair with `active`
/// already false — the caller marks the view inactive and this tick emits
/// the despawn `23` (priority via `!active`, `NetMessage.cs:1827`).
pub(crate) fn npc_sync_tick(
    states: &mut [NpcNetState],
    views: &[NpcView],
    net_mode: u8,
    players: &[PlayerView; 256],
    npc_stream_speed: i32,
) -> Vec<NpcSend> {
    let mut out = Vec::new();
    for (i, (st, view)) in states.iter_mut().zip(views.iter()).enumerate() {
        update_network_code(
            st,
            view,
            i as i16,
            net_mode,
            players,
            npc_stream_speed,
            &mut out,
        );
        st.net_update = false; // NPC.cs:91754 (and :91623 on the death arm)
    }
    out
}

/// `NPC.StrikeNPC`'s client send (`NPC.cs:82187-82206`): a non-simulated
/// strike goes to the wire as `28` before the local damage applies. The
/// seeded-world `Slimefors` guard (`:82178-82181`) returns before the active
/// check, a `netMode == 1` strike from a foreign `owner` (`:82189-82193`) is
/// the simulated-strike assert and sends nothing, and a nested strike while a
/// predicted strike is current returns before the send (`:82196-82200`).
/// `SendData(28, ...)` (`:82201`) early-returns only at `netMode == 0`
/// (`NetMessage.cs:85-88`), so `netMode == 2` broadcasts too
/// (`NetMessage.cs:1856-1865`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn client_strike(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    net_mode: u8,
    owner: i32,
    my_player: i32,
    npc_type: i32,
    given_name: &str,
    only_shimmer_ocean_worlds: bool,
    out: &mut Vec<NpcSend>,
) {
    client_strike_with_pending(
        st,
        view,
        slot,
        net_mode,
        owner,
        my_player,
        npc_type,
        given_name,
        only_shimmer_ocean_worlds,
        false,
        out,
    );
}

/// [`client_strike`] with the client's `_currentStrikePendingDamage` gate
/// (`NPC.cs:82196-82200`): `pending_strike` mirrors
/// `_currentStrikePendingDamage != null`; when set, a nested strike returns
/// before `SendData(28)` and before the `PushPendingDamage` entry
/// (`:82201-82205`). The caller associates that entry after the send.
#[allow(clippy::too_many_arguments)]
pub(crate) fn client_strike_with_pending(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    net_mode: u8,
    owner: i32,
    my_player: i32,
    npc_type: i32,
    given_name: &str,
    only_shimmer_ocean_worlds: bool,
    pending_strike: bool,
    out: &mut Vec<NpcSend>,
) {
    let _ = st;
    let owner = if owner < 0 { my_player } else { owner }; // NPC.cs:82174-82177
    if only_shimmer_ocean_worlds && npc_type == 680 && given_name == "Slimefors" {
        return; // NPC.cs:82178-82181
    }
    if !view.active || view.life <= 0 {
        return; // NPC.cs:82182-82185
    }
    if net_mode == 1 && owner != my_player {
        // NPC.cs:82189-82193: a simulated strike from another client asserts
        // and never reaches the wire.
        return;
    }
    if pending_strike {
        // NPC.cs:82196-82200: "Nested strikes not supported" — returns before
        // SendData(28) / PushPendingDamage.
        return;
    }
    if net_mode != 0 {
        // NPC.cs:82201 -> SendData(28, -1, -1, null, whoAmI, ...): only
        // netMode 0 early-returns (`NetMessage.cs:85-88`).
        out.push(NpcSend::Strike { slot, to: None });
    }
}

/// The server's `28` path: `SendData`'s pre-switch cascade
/// (`NetMessage.cs:104-109` — a `spawnNeedsSyncing` NPC gets a full `23`
/// FIRST) then the `case 28` relay (`NetMessage.cs:1856-1866` — every
/// connected client except the striker (`ignore_client`, the C#
/// `ignoreClient` of `TrySendData(28, -1, whoAmI, ...)`, `MessageBuffer.cs:1882`),
/// whose section is active, or all when the NPC died). The `MessageBuffer`
/// `28` handler then sends an immediate full `23` when the relayed strike
/// killed the NPC (`MessageBuffer.cs:1883-1886`) and a second `23` for the
/// `realLife` carrier when the carrier's life <= 0 (`:1887-1890`).
///
/// `real_life` is the carrier `(slot, life, state)` when `nPC6.realLife >= 0`
/// (`None` otherwise); the carrier `23` is emitted after the struck slot's
/// death `23`, in that exact C# order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn server_relay_strike(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    ignore_client: Option<u32>,
    players: &[PlayerView; 256],
    real_life: Option<(i16, i32, &mut NpcNetState)>,
    out: &mut Vec<NpcSend>,
) {
    if st.spawn_needs_syncing {
        send_state(st, view, slot, None, players, out); // NetMessage.cs:105-108
    }
    for (i, p) in players.iter().enumerate() {
        if Some(i as u32) != ignore_client && p.connected && (view.life <= 0 || p.section_active) {
            out.push(NpcSend::Strike {
                slot,
                to: Some(i as u32),
            }); // NetMessage.cs:1856-1866
        }
    }
    if view.life <= 0 {
        send_state(st, view, slot, None, players, out); // MessageBuffer.cs:1883-1886
    }
    if let Some((carrier, carrier_life, carrier_st)) = real_life {
        if carrier_life <= 0 {
            // MessageBuffer.cs:1887-1890: `nPC6.realLife >= 0 &&
            // Main.npc[nPC6.realLife].life <= 0` -> a second `23` for the
            // carrier slot. `SendData`'s `case 23` reads `flag4` from
            // `Main.npc[number]` (`NetMessage.cs:1826-1827`), which is
            // priority because the carrier's life <= 0, so it reaches every
            // connected client and clears the carrier's sync state.
            let mut carrier_view = *view;
            carrier_view.life = 0;
            send_state(carrier_st, &carrier_view, carrier, None, players, out);
        }
    }
}

/// One push target for the buff send sites: production appends to the
/// `Vec<NpcSend>` outbox; the ordering tests pass a unified journal so the
/// wire send and the local mutation share one ordered log.
pub(crate) trait SendSink {
    fn push_send(&mut self, send: NpcSend);
}

impl SendSink for Vec<NpcSend> {
    fn push_send(&mut self, send: NpcSend) {
        self.push(send);
    }
}

/// `NPC.AddBuff`'s send sites (`NPC.cs:91190-91247`). `immune` is the C#
/// `buffImmune[type]` check (`:91192-91195`), which returns BEFORE the
/// client's `53`; `apply` runs the later mutation (the longer-existing-time
/// early return included) between the two sends and returns whether the buff
/// was actually written.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_buff(
    slot: i16,
    buff: u16,
    time: i16,
    net_mode: u8,
    quiet: bool,
    immune: bool,
    out: &mut impl SendSink,
    apply: impl FnOnce() -> bool,
) {
    if immune {
        return; // NPC.cs:91192-91195
    }
    if !quiet && net_mode == 1 {
        out.push_send(NpcSend::AddBuff { slot, buff, time }); // NPC.cs:91196-91199
    }
    let written = apply();
    if written && !quiet && net_mode == 2 {
        out.push_send(NpcSend::BuffList { slot }); // NPC.cs:91243-91246
    }
}

/// `NPC.DelBuff`'s send site (`NPC.cs:91266-91287`): the compaction runs
/// first, then the server pushes the full list.
pub(crate) fn del_buff(
    slot: i16,
    net_mode: u8,
    quiet: bool,
    out: &mut impl SendSink,
    compact: impl FnOnce(),
) {
    compact();
    if !quiet && net_mode == 2 {
        out.push_send(NpcSend::BuffList { slot }); // NPC.cs:91283-91286
    }
}

/// `BuffID.Sets.CanBeRemovedByNetMessage` (`BuffID.cs:48`): the set is
/// created EMPTY in this decompilation and never filled — the `137` request
/// is gated off for every buff id.
pub(crate) fn can_be_removed_by_net_message(_buff: u16) -> bool {
    false
}

/// `NPC.RequestBuffRemoval` (`NPC.cs:91249-91264`): gate → find → `DelBuff`
/// (local, quiet-by-omission: the C# calls the non-quiet overload, so on a
/// server it would also push `54`) → the client's `137`.
pub(crate) fn request_buff_removal(
    slot: i16,
    buff: u16,
    net_mode: u8,
    found: bool,
    out: &mut impl SendSink,
    compact: impl FnOnce(),
) {
    if !can_be_removed_by_net_message(buff) {
        return; // NPC.cs:91251-91254
    }
    if found {
        del_buff(slot, net_mode, false, out, compact); // NPC.cs:91258
        if net_mode == 1 {
            out.push_send(NpcSend::RemoveBuff { slot, buff }); // NPC.cs:91259-91262
        }
    }
}

/// `UpdateNPC_BuffClearExpiredBuffs` (`NPC.cs:91890-91909`): the sweep runs
/// server-side only and pushes ONE `54` when at least one buff expired —
/// the per-slot `DelBuff`s are quiet.
pub(crate) fn expired_buff_sweep(
    slot: i16,
    net_mode: u8,
    any_expired: bool,
    out: &mut Vec<NpcSend>,
) {
    if net_mode == 1 {
        return; // NPC.cs:91892-91895
    }
    if any_expired && net_mode == 2 {
        out.push(NpcSend::BuffList { slot }); // NPC.cs:91905-91908
    }
}

/// `NPC.Transform`'s pair (`NPC.cs:82111-82115`): `23` then `54`, in that
/// order, server-only. `Transform` runs `SetDefaults(newType)` first
/// (`NPC.cs:82076`), which sets `netUpdate = true` and clears both pending
/// cooldown flags (`NPC.cs:8570-8572`); that reset precedes the sends on every
/// net mode. The `23`'s `flag4` clear (`NetMessage.cs:1827-1835`) is
/// priority-only, so a normal active mob keeps `netUpdate = true` after it.
pub(crate) fn transform_sends(
    st: &mut NpcNetState,
    view: &NpcView,
    slot: i16,
    net_mode: u8,
    players: &[PlayerView; 256],
    out: &mut Vec<NpcSend>,
) {
    if net_mode != 1 {
        // `SetDefaults`' net reset (`NPC.cs:8570-8572`), before the 23/54.
        st.net_update = true;
        st.pending_spam_cooldown = false;
        st.pending_full_spam_cooldown = false;
    }
    if net_mode == 2 {
        send_state(st, view, slot, None, players, out); // NPC.cs:82113
        out.push(NpcSend::BuffList { slot }); // NPC.cs:82114
    }
}

/// `NPC.ApplyEelWhipDoT` (`NPC.cs:93105-93124`): every 60th tick `counter`
/// resets and `SoundEngine.PlaySound(HitSound, Center)` (`:93114`) fires in
/// EVERY net mode; `GetHurtByDebuff(50)` (`:93118`) and the `153` send
/// (`:93121`) are gated on `netMode != 1`. Returns whether the 60th tick
/// fired (`true` on clients too) so the caller plays the HitSound at the NPC
/// centre; on `true` with `net_mode != 1` the caller runs
/// `GetHurtByDebuff(EEL_WHIP_DOT_DAMAGE)`, and `out` carries the `153` only
/// on `net_mode == 2`.
pub(crate) const EEL_WHIP_DOT_DAMAGE: i32 = 50; // NPC.cs:93108

pub(crate) fn eel_whip_dot(
    counter: &mut i32,
    slot: i16,
    net_mode: u8,
    out: &mut Vec<NpcSend>,
    play_hit_sound: impl FnOnce(),
) -> bool {
    *counter += 1; // NPC.cs:93109 (++electricEelCounter)
    if *counter < 60 {
        return false; // NPC.cs:93109-93112
    }
    *counter = 0; // NPC.cs:93113
    play_hit_sound(); // NPC.cs:93114 — HitSound fires on the client too
    if net_mode == 1 {
        return true; // NPC.cs:93115 — no GetHurtByDebuff / 153 on netMode 1
    }
    if net_mode == 2 {
        out.push(NpcSend::DebuffDot {
            slot,
            amount: EEL_WHIP_DOT_DAMAGE,
        }); // NPC.cs:93119-93122
    }
    true
}

/// `NPC.PendingDamage` (`NPC.cs:39-57`): one client-side predicted strike
/// awaiting the host's `162 DamageNPCAck`. `Matches` compares the slot AND
/// the generation (`:49-56`) — a recycled slot's stale entry never matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PendingDamage {
    /// Stable handle identity (`_currentStrikePendingDamage` is the object
    /// reference in C#, `NPC.cs:91934-91940` / `:82204`; a `Vec` index would
    /// shift on `RemoveAt(0)` at `:91967`).
    pub id: u64,
    /// `index` — the host's NPC slot (`(short)struck.whoAmI`, `:91936`).
    pub index: i16,
    /// `generation` — the slot's spawn generation (`:91937`).
    pub generation: u8,
    /// `damage` — the accumulated predicted damage (`AddStrikeDamage`,
    /// `:91943-91949`).
    pub damage: i32,
    /// `phaseChange` — a phase transition fired during the strike
    /// (`SetStrikePhaseChange`, `:91951-91957`); the `23` reader then keeps
    /// the LOCAL life/ai instead of the wire's (`MessageBuffer.cs:1720-1728`).
    pub phase_change: bool,
}

impl PendingDamage {
    /// `PendingDamage.Matches` (`NPC.cs:49-56`).
    pub(crate) fn matches(&self, slot: i16, generation: u8) -> bool {
        self.index == slot && self.generation == generation
    }
}

/// `NPC.PushPendingDamage` (`NPC.cs:91928-91941`): append a fresh entry for
/// the struck slot (the `realLife` redirect `:91930-91933` is the caller's —
/// the port resolves the carrier before pushing). Returns the new entry's
/// stable id (the `_currentStrikePendingDamage` handle).
pub(crate) fn push_pending_damage(
    queue: &mut Vec<PendingDamage>,
    slot: i16,
    generation: u8,
) -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    queue.push(PendingDamage {
        id,
        index: slot,
        generation,
        damage: 0,
        phase_change: false,
    });
    id
}

/// `NPC.AddStrikeDamage` (`NPC.cs:91943-91949`): the landed damage folds
/// into the CURRENT strike's entry when it matches the target (the client
/// gate `netMode == 1` is the caller's). `current` is the stable id the
/// matching [`push_pending_damage`] returned, not a queue index.
pub(crate) fn add_strike_damage(
    queue: &mut [PendingDamage],
    current: Option<u64>,
    slot: i16,
    generation: u8,
    damage: i32,
) {
    if let Some(id) = current {
        if let Some(p) = queue.iter_mut().find(|p| p.id == id) {
            if p.matches(slot, generation) {
                p.damage += damage; // `:91947`
            }
        }
    }
}

/// `NPC.SetStrikePhaseChange` (`NPC.cs:91951-91957`): a phase transition fired
/// during the current predicted strike (`PrepareForDeathAnimation`,
/// `:78988-78994`) marks the CURRENT entry's `phase_change` when it matches
/// the target; the `23` reader then keeps the local life/ai
/// (`MessageBuffer.cs:1720-1728`). The client gate `netMode == 1` is the
/// caller's, like [`add_strike_damage`]; `current` is the stable id
/// [`push_pending_damage`] returned (C#'s `_currentStrikePendingDamage`).
/// `netglue.rs::send_npc_strike` calls it right after the push when the local
/// strike resolved a `checkDead` phase arm (371/396/397/398/517/422/507/493).
pub(crate) fn set_strike_phase_change(
    queue: &mut [PendingDamage],
    current: Option<u64>,
    slot: i16,
    generation: u8,
) {
    if let Some(id) = current {
        if let Some(p) = queue.iter_mut().find(|p| p.id == id) {
            if p.matches(slot, generation) {
                p.phase_change = true; // `:91955`
            }
        }
    }
}

/// `NPC.AckDamage` (`NPC.cs:91959-91969`; the `162` reader is
/// `MessageBuffer.cs:1894-1899`): pops the OLDEST
/// entry (FIFO — the host acks in strike order). An empty queue is the C#'s
/// `Invariant.Assert(false)` (`:91963`); the port logs and no-ops (a stray
/// ack must not panic the client).
pub(crate) fn ack_damage(queue: &mut Vec<PendingDamage>) {
    if queue.is_empty() {
        log::debug!("NPCDamageAck with no pending damage?"); // `:91963`
        return;
    }
    queue.remove(0); // `:91967`
}

/// `NPC.GetPendingDamage` (`NPC.cs:91971-91983`): the summed predicted
/// damage + the OR of the phase flags over every entry matching the slot.
/// The `23` reader subtracts the damage from the wire life and skips the ai
/// copy on a phase change (`MessageBuffer.cs:1720-1728`).
pub(crate) fn get_pending_damage(
    queue: &[PendingDamage],
    slot: i16,
    generation: u8,
) -> (i32, bool) {
    let mut damage = 0;
    let mut phase_change = false;
    for p in queue {
        if p.matches(slot, generation) {
            damage += p.damage;
            phase_change |= p.phase_change;
        }
    }
    (damage, phase_change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players_none() -> [PlayerView; 256] {
        [PlayerView {
            active: false,
            connected: false,
            camera: Vec2::ZERO,
            section_active: false,
        }; 256]
    }

    fn players_two() -> [PlayerView; 256] {
        let mut p = players_none();
        p[0] = PlayerView {
            active: true,
            connected: true,
            camera: Vec2::ZERO,
            section_active: true,
        };
        p[1] = PlayerView {
            active: true,
            connected: true,
            camera: Vec2::ZERO,
            section_active: true,
        };
        p
    }

    fn mob() -> NpcView {
        NpcView {
            active: true,
            life: 50,
            boss: false,
            town_npc: false,
            net_always: false,
            proximity_sync: false,
            vx: 1.0,
            vy: 0.0,
            center: Vec2::ZERO,
            section: (0, 0),
            has_head_index: false,
            home: (true, 0, 0),
        }
    }

    fn states(n: usize) -> Vec<NpcNetState> {
        (0..n).map(|_| NpcNetState::default()).collect()
    }

    // --- the 23 cadence gate (NPC.cs:91841-91857) ---

    #[test]
    fn a_single_flag_sends_one_23_then_the_spam_decays_silently() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        // One 23 per connected client, netSpam = 30 - 1 (NPC.cs:91844-91847/91854-91856).
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        assert_eq!(st.net_spam, 29);
        // No further flags: the tail clears netUpdate (NPC.cs:91754), the
        // counter decays 1/tick, nothing sends.
        for _ in 0..29 {
            out.clear();
            st.net_update = false; // the UpdateNPC tail, NPC.cs:91754
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            assert!(
                out.is_empty(),
                "sent without a flag (netSpam {})",
                st.net_spam
            );
        }
        assert_eq!(st.net_spam, 0);
    }

    #[test]
    fn a_continuously_flagged_mob_bursts_four_packets_then_throttles_to_one_per_30() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        // The gate is netSpam <= 3*30 (NPC.cs:91844): four back-to-back
        // flagged ticks all send (spam 29/58/87/116 after the decrement).
        for k in 0..4 {
            out.clear();
            st.net_update = true;
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            assert_eq!(
                out,
                vec![
                    NpcSend::State {
                        slot: 0,
                        to: Some(0)
                    },
                    NpcSend::State {
                        slot: 0,
                        to: Some(1)
                    },
                ],
                "burst send {}",
                k + 1
            );
        }
        assert_eq!(st.net_spam, 116);
        // Tick 5 defers (116 > 90) and arms the pending cooldown.
        out.clear();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty());
        assert!(st.pending_spam_cooldown);
        // The pending flag retries every tick; the next send lands when the
        // decayed counter reaches 90 again — 26 ticks later (tick 31).
        let mut next_send = None;
        for t in 6..=40 {
            out.clear();
            st.net_update = true;
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            if !out.is_empty() {
                next_send = Some(t);
                break;
            }
        }
        assert_eq!(
            next_send,
            Some(31),
            "sustained rate is one packet per 30 ticks"
        );
    }

    #[test]
    fn a_boss_uses_the_5_tick_packet_cost() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let mut v = mob();
        v.boss = true;
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(st.net_spam, 4); // +5 then -1 (NPC.cs:91843-91846/91854-91856)
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        // Continuously flagged: the 3*5 gate lets 4 packets burst, then the
        // sustained rate is one per 5 ticks.
        for k in 0..3 {
            out.clear();
            st.net_update = true;
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            assert_eq!(
                out,
                vec![
                    NpcSend::State {
                        slot: 0,
                        to: Some(0)
                    },
                    NpcSend::State {
                        slot: 0,
                        to: Some(1)
                    },
                ],
                "boss burst send {}",
                k + 2
            );
        }
        assert_eq!(st.net_spam, 16); // 4 packets * 5 - 4 decrements
        out.clear();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty(), "16 > 15 defers");
        out.clear();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ],
            "spam decayed to 15 -> the 6th tick sends"
        );
    }

    #[test]
    fn the_spam_limit_defers_a_burst_until_the_cooldown_drains() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        // Four back-to-back forced sends bank 4*30; the 4th exceeds the
        // limit*30 gate AFTER the send (netSpam 90 > 90 is false at 90, so
        // the 4th still sends; the 5th defers). NPC.cs:91844.
        for k in 0..4 {
            st.net_update = true;
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            assert_eq!(out.len(), 2 * (k + 1), "send {} went through", k + 1);
        }
        assert_eq!(st.net_spam, 4 * 30 - 4);
        out.clear();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty(), "the 5th burst send is deferred");
        assert!(st.pending_spam_cooldown);
        // The pending flag keeps trying every tick until the gate opens.
        let mut sent = false;
        for _ in 0..40 {
            out.clear();
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            if !out.is_empty() {
                sent = true;
                break;
            }
        }
        assert!(sent, "the deferred update lands once netSpam drains");
    }

    #[test]
    fn ignore_spam_limit_and_low_priority_match_the_csharp_helpers() {
        let mut st = NpcNetState::default();
        // NPC.cs:91810-91814: netUpdate false -> subtract one packet's worth.
        st.net_spam = 30;
        net_update_ignore_spam_limit(&mut st, false);
        assert_eq!(st.net_spam, 0);
        assert!(st.net_update);
        // netUpdate true and under the limit -> no subtraction.
        st.net_spam = 30;
        net_update_ignore_spam_limit(&mut st, false);
        assert_eq!(st.net_spam, 30);
        // Over the limit -> subtract even when flagged (boss window 5).
        st.net_spam = 16;
        net_update_ignore_spam_limit(&mut st, true);
        assert_eq!(st.net_spam, 11);
        // Low priority only arms the full-cooldown flag (NPC.cs:91817-91820).
        let mut st = NpcNetState::default();
        net_update_low_priority(&mut st);
        assert!(st.pending_full_spam_cooldown && !st.net_update);
        // It fires only at netSpam == 0 (NPC.cs:91841).
        let p = players_two();
        let v = mob();
        let mut out = Vec::new();
        st.net_spam = 3;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty());
        st.net_spam = 0;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ],
            "low-priority update fires at netSpam 0"
        );
    }

    #[test]
    fn single_player_and_client_run_no_server_cadence() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 0, &p, NPC_STREAM_SPEED, &mut out);
        update_network_code(&mut st, &v, 0, 1, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty(), "netMode 0/1 never run the server gate");
        // The inactive flag still arms on the client (NPC.cs:91825-91828).
        let mut dead = mob();
        dead.active = false;
        st.net_update = false;
        update_network_code(&mut st, &dead, 0, 1, &p, NPC_STREAM_SPEED, &mut out);
        assert!(st.net_update);
    }

    #[test]
    fn a_dead_npc_despawns_immediately_and_clears_the_throttle() {
        let p = players_two();
        let mut st = NpcNetState::default();
        st.net_spam = 87; // mid-window
        let mut v = mob();
        v.active = false;
        v.life = 0;
        let mut states = vec![st.clone()];
        let out = npc_sync_tick(&mut states, &[v], 2, &p, NPC_STREAM_SPEED);
        // NPC.cs:91837-91840 zeroes netSpam; the priority arm sends at once.
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        assert_eq!(states[0].net_spam, 29); // 0 + 30 - 1
        assert!(
            !states[0].net_update,
            "the tail clears netUpdate (NPC.cs:91623/91754)"
        );
    }

    // --- the 23 fan-out culling (NetMessage.cs:1824-1854) ---

    #[test]
    fn an_inactive_section_is_skipped_four_times_then_forced() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        for k in 0..4 {
            out.clear();
            st.net_update = true;
            st.net_spam = 0;
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
            assert_eq!(
                out,
                vec![NpcSend::State {
                    slot: 0,
                    to: Some(0)
                }],
                "tick {k}"
            );
            assert_eq!(st.sync[1].skipped_syncs, (k + 1) as u8);
        }
        out.clear();
        st.net_update = true;
        st.net_spam = 0;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        // The 5th send forces through and resets the counter (NetMessage.cs:1850).
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        assert_eq!(st.sync[1], PlayerNetSyncState::default());
    }

    #[test]
    fn a_priority_npc_bypasses_the_section_cull_and_clears_the_counters() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut st = NpcNetState::default();
        st.sync[1].skipped_syncs = 3;
        st.spawn_needs_syncing = true;
        st.pending_spam_cooldown = true;
        let v = mob();
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ],
            "spawnNeedsSyncing forces both clients"
        );
        assert!(!st.spawn_needs_syncing && !st.pending_spam_cooldown);
        assert_eq!(st.sync[1], PlayerNetSyncState::default());
    }

    #[test]
    fn a_skipped_client_gets_a_targeted_23_when_its_section_activates() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut st = NpcNetState::default();
        st.sync[1].skipped_syncs = 2;
        let v = mob();
        let mut out = Vec::new();
        // No cadence send this tick; only the recheck fires (NPC.cs:91921-91923).
        p[1].section_active = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![NpcSend::State {
                slot: 0,
                to: Some(1)
            }]
        );
        assert_eq!(st.sync[1], PlayerNetSyncState::default());
    }

    // --- the proximity stream (NPC.cs:91873-91914) ---

    #[test]
    fn the_stream_fires_every_30_ticks_with_distance_banded_counters() {
        let mut p = players_none();
        // near (<250): +8 -> fires on the first stream tick;
        // mid (<500): +4 -> every 2nd; far (<1000): +2 -> every 4th.
        p[0] = PlayerView {
            active: true,
            connected: true,
            camera: Vec2::ZERO,
            section_active: true,
        };
        p[1] = PlayerView {
            active: true,
            connected: true,
            camera: Vec2::new(300.0, 0.0),
            section_active: true,
        };
        p[2] = PlayerView {
            active: true,
            connected: true,
            camera: Vec2::new(700.0, 0.0),
            section_active: true,
        };
        let mut v = mob();
        v.proximity_sync = true; // NPCID.cs:4817 (true for all types except 396/397/398, the Moon Lord parts)
        let mut st = NpcNetState::default();
        let mut out = Vec::new();
        for _ in 0..29 {
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        }
        assert!(out.is_empty(), "no stream send before tick 30");
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![NpcSend::State {
                slot: 0,
                to: Some(0)
            }]
        );
        assert_eq!(st.sync[1].stream_counter, 4);
        assert_eq!(st.sync[2].stream_counter, 2);
        // Second stream tick (tick 60): the mid player fires.
        out.clear();
        for _ in 0..30 {
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        }
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        assert_eq!(st.sync[2].stream_counter, 4);
    }

    #[test]
    fn the_stream_gate_needs_speed_non_town_proximity_and_motion() {
        let mut p = players_two();
        p[0].camera = Vec2::ZERO;
        let mut st = NpcNetState::default();
        st.net_stream = 29; // one tick from firing
        let mut out = Vec::new();
        let mut v = mob();
        v.proximity_sync = true;
        v.vx = 0.25;
        v.vy = 0.25; // sum 0.5 -> the <= 0.5 gate blocks (NPC.cs:91875)
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty() && st.net_stream == 29);
        v.vx = 0.6;
        v.town_npc = true; // town NPCs never stream
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert!(out.is_empty());
        v.town_npc = false;
        update_network_code(&mut st, &v, 0, 2, &p, 0, &mut out);
        assert!(out.is_empty(), "npcStreamSpeed 0 disables the stream");
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ],
            "moving proximity NPC streams to both near players"
        );
        assert_eq!(st.net_stream, 0);
    }

    /// `NPC.cs:91907`: `playerNetSyncState[i].streamCounter += (byte)num2`
    /// is a `byte` add and wraps mod 256 (`NPC.cs:36` `public byte
    /// streamCounter`). An active-but-not-connected `PlayerView` keeps
    /// adding +8 every stream tick because the targeted `send_state` skips
    /// the reset for an unconnected slot (`NetMessage.cs:1919`); the old
    /// plain `+=` panicked in debug on the 32nd fired stream tick.
    #[test]
    fn the_stream_counter_byte_add_wraps_instead_of_panicking() {
        let mut p = players_none();
        p[0] = PlayerView {
            active: true,
            connected: false, // active but not connected: no reset, no send
            camera: Vec2::ZERO,
            section_active: true,
        };
        let mut v = mob();
        v.proximity_sync = true;
        let mut st = NpcNetState::default();
        st.net_stream = NPC_STREAM_SPEED - 1; // one tick from firing
        st.sync[0].stream_counter = 250;
        let mut out = Vec::new();
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        // 250 + 8 = 258 -> wraps to 2 (C# byte add), below the >= 8 gate.
        assert_eq!(st.sync[0].stream_counter, 2);
        assert!(out.is_empty());
        // 40 more fired stream ticks (1200 cadence ticks): the counter keeps
        // wrapping (250 + 8 * 41 = 578 mod 256 = 66) and never panics.
        for _ in 0..40 * NPC_STREAM_SPEED {
            update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        }
        assert_eq!(st.sync[0].stream_counter, 66);
        assert!(out.is_empty(), "an unconnected slot is never sent to");
    }

    // --- the 28 strike path (NPC.cs:82172-82216, NetMessage.cs:104-109/1856-1866) ---

    #[test]
    fn a_client_strike_sends_28_and_a_dead_npc_sends_nothing() {
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        client_strike(&mut st, &v, 3, 1, -1, 0, 0, "", false, &mut out);
        assert_eq!(out, vec![NpcSend::Strike { slot: 3, to: None }]);
        out.clear();
        client_strike(&mut st, &v, 3, 0, -1, 0, 0, "", false, &mut out);
        assert!(out.is_empty(), "single-player never sends");
        let mut dead = mob();
        dead.life = 0;
        client_strike(&mut st, &dead, 3, 1, -1, 0, 0, "", false, &mut out);
        assert!(out.is_empty(), "NPC.cs:82182-82185 blocks a dead target");
    }

    // --- the 162 pending-damage queue (NPC.cs:91928-91983, W4-g51 id-162) ---

    /// `PushPendingDamage` + `AddStrikeDamage` + `GetPendingDamage`: two
    /// strikes on one slot sum; a generation bump breaks the match; a second
    /// slot's entry is independent.
    #[test]
    fn w4_g51_the_pending_queue_sums_per_slot_and_generation() {
        let mut q = Vec::new();
        let a = push_pending_damage(&mut q, 3, 1);
        add_strike_damage(&mut q, Some(a), 3, 1, 40);
        let b = push_pending_damage(&mut q, 3, 1);
        add_strike_damage(&mut q, Some(b), 3, 1, 25);
        assert_eq!(get_pending_damage(&q, 3, 1), (65, false));
        // A recycled slot (generation 2) matches nothing.
        assert_eq!(get_pending_damage(&q, 3, 2), (0, false));
        // A mismatched current handle folds nothing (`Matches` gate).
        add_strike_damage(&mut q, Some(b), 9, 1, 99);
        assert_eq!(get_pending_damage(&q, 3, 1), (65, false));
        assert_eq!(get_pending_damage(&q, 9, 1), (0, false));
        // The phase flag ORs across entries.
        let bi = q.iter().position(|p| p.id == b).unwrap();
        q[bi].phase_change = true;
        assert_eq!(get_pending_damage(&q, 3, 1), (65, true));
    }

    /// `AckDamage` pops FIFO; an empty queue is the C#'s assert (the port
    /// no-ops, `NPC.cs:91959-91969`).
    #[test]
    fn w4_g51_the_ack_pops_fifo_and_an_empty_queue_no_ops() {
        let mut q = Vec::new();
        push_pending_damage(&mut q, 3, 1);
        push_pending_damage(&mut q, 7, 2);
        ack_damage(&mut q);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].index, 7, "the OLDEST (slot 3) popped");
        ack_damage(&mut q);
        assert!(q.is_empty());
        ack_damage(&mut q); // the stray ack must not panic
        assert!(q.is_empty());
    }

    #[test]
    fn the_server_cascades_a_full_23_before_the_28_when_spawn_needs_syncing() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut st = NpcNetState::default();
        st.spawn_needs_syncing = true;
        let v = mob();
        let mut out = Vec::new();
        // Client 1 is the striker (`ignoreClient = whoAmI`,
        // MessageBuffer.cs:1882), so the relay skips it.
        server_relay_strike(&mut st, &v, 5, Some(1), &p, None, &mut out);
        // Order: the priority 23 to BOTH clients (NetMessage.cs:105-108),
        // then the 28 only to the section-active client (NetMessage.cs:1861).
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 5,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(1)
                },
                NpcSend::Strike {
                    slot: 5,
                    to: Some(0)
                },
            ]
        );
        assert!(!st.spawn_needs_syncing);
    }

    #[test]
    fn a_killing_strike_relays_to_every_client_except_the_striker() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut st = NpcNetState::default();
        let mut v = mob();
        v.life = 0;
        let mut out = Vec::new();
        // Client 0 is the striker: `NetMessage.TrySendData(28, -1, whoAmI,
        // null, num214, ...)` (`MessageBuffer.cs:1882`) relays the 28 with
        // ignoreClient = striker, while its `life <= 0` bypasses the section
        // gate (`NetMessage.cs:1861`). The death 23 is
        // `TrySendData(23, -1, -1, null, num214)` (`MessageBuffer.cs:1883-1886`):
        // ignoreClient = -1 skips nobody, so it reaches BOTH clients.
        server_relay_strike(&mut st, &v, 5, Some(0), &p, None, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::Strike {
                    slot: 5,
                    to: Some(1)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(1)
                },
            ]
        );
    }

    /// `MessageBuffer.cs:1883-1890`: after the struck slot's death `23`,
    /// `if (nPC6.realLife >= 0 && Main.npc[nPC6.realLife].life <= 0)`
    /// `NetMessage.TrySendData(23, -1, -1, null, nPC6.realLife)` — a second
    /// priority `23` for the carrier slot, in that exact order, independent
    /// of the struck NPC's own life (`:1883` and `:1887` are separate `if`s).
    #[test]
    fn a_dead_real_life_carrier_gets_a_second_23_after_the_struck_slot() {
        let mut p = players_two();
        p[1].section_active = false;
        let mut v = mob();
        v.life = 0;
        let mut st = NpcNetState::default();
        let mut carrier_st = NpcNetState {
            spawn_needs_syncing: true,
            ..NpcNetState::default()
        };
        carrier_st.sync[1].skipped_syncs = 2;
        let mut out = Vec::new();
        // Striker = client 0; struck slot 5, realLife carrier slot 9 (life 0).
        server_relay_strike(
            &mut st,
            &v,
            5,
            Some(0),
            &p,
            Some((9, 0, &mut carrier_st)),
            &mut out,
        );
        assert_eq!(
            out,
            vec![
                // 28 relay (`MessageBuffer.cs:1882`, ignoreClient = striker):
                // life <= 0 bypasses the section gate (`NetMessage.cs:1861`).
                NpcSend::Strike {
                    slot: 5,
                    to: Some(1)
                },
                // Struck slot's death 23 (`MessageBuffer.cs:1883-1886`).
                NpcSend::State {
                    slot: 5,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(1)
                },
                // Carrier's death 23 (`MessageBuffer.cs:1887-1890`).
                NpcSend::State {
                    slot: 9,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 9,
                    to: Some(1)
                },
            ]
        );
        // The carrier's `23` is priority (`flag4` reads the CARRIER's
        // life <= 0, NetMessage.cs:1826-1827) and clears the carrier's sync
        // state (`NetMessage.cs:1828-1835`), leaving the struck `st` alone.
        assert!(!carrier_st.spawn_needs_syncing);
        assert_eq!(carrier_st.sync, [PlayerNetSyncState::default(); 255]);
        // A live carrier emits no second 23.
        let mut alive_carrier = NpcNetState::default();
        out.clear();
        server_relay_strike(
            &mut st,
            &v,
            5,
            Some(0),
            &p,
            Some((9, 50, &mut alive_carrier)),
            &mut out,
        );
        assert_eq!(
            out,
            vec![
                NpcSend::Strike {
                    slot: 5,
                    to: Some(1)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 5,
                    to: Some(1)
                },
            ]
        );
        // A dead carrier still gets its 23 when the struck NPC is alive.
        let p3 = players_two();
        let alive_struck = mob();
        let mut st3 = NpcNetState::default();
        let mut dead_carrier = NpcNetState::default();
        out.clear();
        server_relay_strike(
            &mut st3,
            &alive_struck,
            5,
            Some(0),
            &p3,
            Some((9, 0, &mut dead_carrier)),
            &mut out,
        );
        assert_eq!(
            out,
            vec![
                NpcSend::Strike {
                    slot: 5,
                    to: Some(1)
                },
                NpcSend::State {
                    slot: 9,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 9,
                    to: Some(1)
                },
            ]
        );
    }

    // --- the buff sites (NPC.cs:91190-91287, 93152-93171, 82111-82115) ---

    /// One unified event journal for the buff ordering tests: the `SendSink`
    /// outbox and the mutation closure both append to the same `Vec<Ev>`, so
    /// a swapped send/mutation order fails the assertion.
    #[derive(Clone, Debug, PartialEq)]
    enum Ev {
        Send(NpcSend),
        Apply(&'static str),
    }

    #[derive(Clone)]
    struct Journal(std::rc::Rc<std::cell::RefCell<Vec<Ev>>>);

    impl Journal {
        fn new() -> Self {
            Self(std::rc::Rc::new(std::cell::RefCell::new(Vec::new())))
        }
        fn apply(&self, name: &'static str) {
            self.0.borrow_mut().push(Ev::Apply(name));
        }
        fn snapshot(&self) -> Vec<Ev> {
            self.0.borrow().clone()
        }
        fn clear(&self) {
            self.0.borrow_mut().clear();
        }
    }

    impl SendSink for Journal {
        fn push_send(&mut self, send: NpcSend) {
            self.0.borrow_mut().push(Ev::Send(send));
        }
    }

    #[test]
    fn add_buff_sends_53_before_the_mutation_on_a_client_and_54_after_on_a_server() {
        let mut journal = Journal::new();
        let mark = journal.clone();
        // Client: `NetMessage.SendData(53, -1, -1, null, whoAmI, type, time)`
        // (`NPC.cs:91196-91199`) precedes the buff write (`:91241-91242`).
        add_buff(2, 20, 300, 1, false, false, &mut journal, || {
            mark.apply("apply");
            true
        });
        assert_eq!(
            journal.snapshot(),
            vec![
                Ev::Send(NpcSend::AddBuff {
                    slot: 2,
                    buff: 20,
                    time: 300
                }),
                Ev::Apply("apply"),
            ]
        );
        // Server: the write (`:91241-91242`) precedes the 54
        // (`:91243-91246`).
        journal.clear();
        add_buff(2, 20, 300, 2, false, false, &mut journal, || {
            mark.apply("apply");
            true
        });
        assert_eq!(
            journal.snapshot(),
            vec![
                Ev::Apply("apply"),
                Ev::Send(NpcSend::BuffList { slot: 2 }),
            ]
        );
        // The longer-existing-time early return (`NPC.cs:91205-91208`) sits
        // AFTER the client 53 (`:91196-91199`) and BEFORE the server 54
        // (`:91243-91246`).
        journal.clear();
        add_buff(2, 20, 100, 2, false, false, &mut journal, || {
            mark.apply("apply");
            false
        });
        assert_eq!(journal.snapshot(), vec![Ev::Apply("apply")]);
        journal.clear();
        add_buff(2, 20, 100, 1, false, false, &mut journal, || {
            mark.apply("apply");
            false
        });
        assert_eq!(
            journal.snapshot(),
            vec![
                Ev::Send(NpcSend::AddBuff {
                    slot: 2,
                    buff: 20,
                    time: 100
                }),
                Ev::Apply("apply"),
            ]
        );
        // quiet suppresses both (`NPC.cs:91196/91243`).
        journal.clear();
        add_buff(2, 20, 100, 2, true, false, &mut journal, || {
            mark.apply("apply");
            true
        });
        add_buff(2, 20, 100, 1, true, false, &mut journal, || {
            mark.apply("apply");
            true
        });
        assert_eq!(
            journal.snapshot(),
            vec![Ev::Apply("apply"), Ev::Apply("apply")]
        );
    }

    #[test]
    fn del_buff_pushes_the_full_list_after_the_compaction_on_the_server() {
        let mut journal = Journal::new();
        let mark = journal.clone();
        // Server: `DelBuff` compacts first (`NPC.cs:91268-91282`), then
        // sends the 54 (`:91283-91286`).
        del_buff(4, 2, false, &mut journal, || mark.apply("compact"));
        assert_eq!(
            journal.snapshot(),
            vec![
                Ev::Apply("compact"),
                Ev::Send(NpcSend::BuffList { slot: 4 }),
            ]
        );
        journal.clear();
        del_buff(4, 1, false, &mut journal, || mark.apply("compact"));
        del_buff(4, 2, true, &mut journal, || mark.apply("compact"));
        assert_eq!(
            journal.snapshot(),
            vec![Ev::Apply("compact"), Ev::Apply("compact")],
            "client and quiet deletions send nothing"
        );
    }

    #[test]
    fn the_expired_sweep_sends_one_54_per_tick_only_when_something_expired() {
        let mut out = Vec::new();
        expired_buff_sweep(6, 2, true, &mut out);
        assert_eq!(out, vec![NpcSend::BuffList { slot: 6 }]);
        out.clear();
        expired_buff_sweep(6, 2, false, &mut out);
        expired_buff_sweep(6, 1, true, &mut out);
        expired_buff_sweep(6, 0, true, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_137_removal_request_is_gated_off_by_the_empty_buffid_set() {
        // BuffID.cs:24 creates CanBeRemovedByNetMessage empty; the request
        // never reaches the wire in this decompilation.
        let mut out = Vec::new();
        let mut compacted = false;
        request_buff_removal(1, 20, 1, true, &mut out, || compacted = true);
        assert!(out.is_empty() && !compacted);
        assert!(!can_be_removed_by_net_message(20));
    }

    #[test]
    fn transform_sends_the_23_then_the_54_in_order() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let v = mob();
        let mut out = Vec::new();
        transform_sends(&mut st, &v, 7, 2, &p, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 7,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 7,
                    to: Some(1)
                },
                NpcSend::BuffList { slot: 7 },
            ]
        );
        out.clear();
        transform_sends(&mut st, &v, 7, 1, &p, &mut out);
        assert!(out.is_empty());
    }

    // --- the 153 DoT site (dead `ApplyEelWhipDoT` parity, NPC.cs:93105-93124) ---

    /// Dead-function parity witness for `ApplyEelWhipDoT` (`NPC.cs:93105-93124`),
    /// which has zero call sites in 1.4.6.2. The LIVE `markedByEelWhip` DoT is
    /// the DOTTally `none.Add(100, 50)` inside `UpdateNPC_BuffApplyDOTs`
    /// (`NPC.cs:92921-92924`, ported in `npc_buffs.rs`); `flush_npc_outbox` in
    /// `netglue.rs` drops `NpcSend::DebuffDot`, so this helper is conservative
    /// dead-code parity only and must not be read as the live 153 path.
    #[test]
    fn the_eel_whip_dot_fires_every_60th_tick_on_the_server_and_client() {
        let mut counter = 0;
        let mut out = Vec::new();
        let mut hit_sounds = 0;
        for _ in 0..59 {
            assert!(!eel_whip_dot(&mut counter, 8, 2, &mut out, || {
                hit_sounds += 1;
            }));
        }
        assert!(out.is_empty() && hit_sounds == 0);
        assert!(eel_whip_dot(&mut counter, 8, 2, &mut out, || hit_sounds += 1));
        assert_eq!(
            out,
            vec![NpcSend::DebuffDot {
                slot: 8,
                amount: EEL_WHIP_DOT_DAMAGE
            }]
        );
        assert_eq!(counter, 0);
        assert_eq!(hit_sounds, 1, "HitSound fires on the server's 60th tick");
        // The client counts, resets the counter and plays HitSound on the
        // 60th tick too (`NPC.cs:93113-93114`), but neither damages nor
        // sends (`:93115`).
        out.clear();
        for tick in 1..=60 {
            let fired = eel_whip_dot(&mut counter, 8, 1, &mut out, || hit_sounds += 1);
            assert_eq!(fired, tick == 60, "tick {tick}");
        }
        assert!(out.is_empty() && counter == 0);
        assert_eq!(hit_sounds, 2, "the client's 60th tick plays HitSound");
        // Single-player (netMode 0): fires and applies damage, no wire send.
        out.clear();
        for _ in 0..60 {
            if eel_whip_dot(&mut counter, 8, 0, &mut out, || hit_sounds += 1) {
                assert!(out.is_empty(), "netMode 0 never sends 153");
            }
        }
        assert_eq!(counter, 0);
        assert_eq!(hit_sounds, 3);
    }

    // --- the town home tail (NPC.cs:91860-91870) ---

    #[test]
    fn the_town_home_change_sends_60_once_per_change_after_the_23() {
        let p = players_two();
        let mut st = NpcNetState::default();
        let mut v = mob();
        v.town_npc = true;
        v.has_head_index = true;
        v.home = (false, 100, 200);
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        // First observation counts as a change: the C# field-initialiser
        // defaults are (false, -1, -1) (`NPC.cs:6571-6575`) and the port's
        // `NpcNetState::default` matches them, so the home (false, 100, 200)
        // always differs on the first tick (no None / special case).
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
                NpcSend::TownHome {
                    slot: 0,
                    homeless: false,
                    x: 100,
                    y: 200
                },
            ]
        );
        out.clear();
        st.net_update = true;
        st.net_spam = 0;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ],
            "no 60 while the home is unchanged"
        );
        v.home = (true, 0, 0);
        out.clear();
        st.net_spam = 0;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        assert_eq!(
            out,
            vec![NpcSend::TownHome {
                slot: 0,
                homeless: true,
                x: 0,
                y: 0
            }]
        );
    }

    #[test]
    fn a_town_npc_never_banks_more_than_one_packet_of_spam() {
        let p = players_two();
        let mut st = NpcNetState::default();
        st.net_spam = 90;
        let mut v = mob();
        v.town_npc = true;
        let mut out = Vec::new();
        st.net_update = true;
        update_network_code(&mut st, &v, 0, 2, &p, NPC_STREAM_SPEED, &mut out);
        // Clamped to 30 first (NPC.cs:91835), so the gate passes.
        assert_eq!(
            out,
            vec![
                NpcSend::State {
                    slot: 0,
                    to: Some(0)
                },
                NpcSend::State {
                    slot: 0,
                    to: Some(1)
                },
            ]
        );
        assert_eq!(st.net_spam, 59); // 30 + 30 - 1
    }

    // --- the tick hook: slot order + the netUpdate reset ---

    #[test]
    fn the_tick_walks_slots_in_order_and_clears_every_net_update_flag() {
        let p = players_two();
        let mut sts = states(3);
        for st in sts.iter_mut() {
            st.net_update = true;
        }
        let views = [mob(), mob(), mob()];
        let out = npc_sync_tick(&mut sts, &views, 2, &p, NPC_STREAM_SPEED);
        // Main.cs:18228-18232: slot order; two clients per slot.
        let slots: Vec<i16> = out
            .iter()
            .map(|s| match s {
                NpcSend::State { slot, .. } => *slot,
                _ => panic!("unexpected send"),
            })
            .collect();
        assert_eq!(slots, vec![0, 0, 1, 1, 2, 2]);
        assert!(sts.iter().all(|st| !st.net_update), "NPC.cs:91754");
    }
}
