//! W4-c28 — the PLAYER-STATE `SendData` cadence (the send path).
//!
//! The C# client fans its own state out over three send paths, all ported
//! here as pure decision functions in the wave conventions of
//! `net_npc_sync.rs` (wave B) / `net_proj_sync.rs` (wave C):
//!
//! | path | C# | cadence |
//! | --- | --- | --- |
//! | input change | `Player.TrySyncingInput` (`Player.cs:6852-6916`, called `:6732`/`:25288`) | the 12-field compare vs `Main.clientPlayer`; one `13` per changed tick |
//! | state change | `Main.TrySyncingMyPlayer` (`Main.cs:17825-17983`, called `:17467` at netMode 1) | per-tick clone-compare: `5` per slot, `33` close flush, `40`, `142`, `36`, `16`/`42` (60-tick throttles), `50`+`13`, `99`/`115`, `13` (direction/shield/snapstone), `138` |
//! | heartbeat | `Main.UpdateClient` (`Main.cs:66341-66355`) | `netPlayCounter++` wrap `>3600`; `%420` → one `13`; `%900` → `36`,`16`,`40` in that order |
//!
//! The clone bookkeeping: `13`'s writer copies the control fields into
//! `Main.clientPlayer` (`NetMessage.cs:510-512` → `Player.OnControlsSynced`
//! `Player.cs:54435-54459`); `TrySyncingMyPlayer`'s tail copies the whole
//! synced set (`Player.clientClone`, `Player.cs:54461-54506`). The port keeps
//! one [`ClientClone`] mirroring both.
//!
//! Event sites ported as helpers: `Hurt`'s `13`(knockback)+`16` pair
//! (`Player.cs:38724-38731`), `HealEffect`'s `35` (`:4511-4518`), the
//! stealth-edge `84`s (`:25932-25936`, `:25979-25983`, `:26023-26026`,
//! `:26049-26052`) plus the 3106 hit resets (`:44569-44577`, `:44922-44929`,
//! A09-0088) and `TrySwitchingLoadout`'s `147` (`:5661-5674`).
//!
//! The `36 SyncPlayerZone` / `18 SetTime` BODIES are W4-c27's lane
//! (`net.rs`'s `PlayerZone`/`SetTime` + apply arms); this module carries the
//! send DECISIONS only — the intents name the fields the c27 bodies will
//! carry, so the two lanes merge without a wire change here.

#![allow(dead_code)] // the event-site helpers stay test-exercised until their callers land

use crate::net;

/// One send intent, in the C#'s emission order. The caller maps each to the
/// existing `net.rs` message by its role; `13` rides `net::PlayerState`,
/// `16` `PlayerHp`, `42` `PlayerMana`, `50` `PlayerBuffs`, `5` `Inventory`,
/// `33` `PlayerChest`, `35`/`40`/`84`/`147`/`36` the ids' bodies (36 = c27).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PlayerSend {
    /// `13 PlayerControls` (`NetMessage.cs:446-513`). The body is the
    /// decision-tick snapshot (`App::net_controls_state`, `a14-s01-3`).
    Controls,
    /// `16 PlayerLifeMana` (`NetMessage.cs:519-523`).
    Life { hp: i16, max_hp: i16 },
    /// `42 PlayerMana` (`NetMessage.cs:961-965`).
    Mana { mana: i16, max_mana: i16 },
    /// `35 PlayerHeal` (`NetMessage.cs:929-931`).
    Heal { amount: i16 },
    /// `43 ManaEffect` (`NetMessage.cs:975-978`): the restore amount.
    ManaEffect { amount: i16 },
    /// `36 SyncPlayerZone` (`NetMessage.cs:933-944`) — the c27 body's fields.
    Zone {
        zone1: u8,
        zone2: u8,
        zone3: u8,
        zone4: u8,
        zone5: u8,
        town_npcs: u8,
    },
    /// `40 TalkNPC` (`NetMessage.cs:952-955`): `(short)talkNPC`.
    TalkNpc { npc: i16 },
    /// `142 SyncProjectileTrackers` (`Main.cs:17879-17882`): the live
    /// piggy-bank and void-lens trackers + the player id.
    ProjectileTrackers {
        player_id: u8,
        piggy_bank: net::TrackedProjectileRef,
        void_lens: net::TrackedProjectileRef,
    },
    /// `122 RequestTileEntityInteraction` (`Main.cs:17883-17886`): the anchor
    /// clear (`entity_id = -1`) + the player id.
    TileEntityInteraction { entity_id: i32, player_id: u8 },
    /// `50 PlayerBuffs` (`NetMessage.cs:996-1008`): the live ids, 0-terminated.
    Buffs { ids: Vec<u16> },
    /// `84 PlayerStealth` (`NetMessage.cs:1197-1203`): the float.
    Stealth { stealth: f32 },
    /// `62 SyncDodge` (`Player.cs:38038`/`:38053`/`:38115`/`:38163`): the
    /// queued dodge handler's kind (c3147/c3148).
    SyncDodge { kind: u8 },
    /// `134 UpdatePlayerLuckFactors` (`Player.cs:29288-29292`): the live
    /// luck factors (a14-g27b-1).
    Luck { factors: net::UpdatePlayerLuckFactors },
    /// `147 SyncLoadout` (`NetMessage.cs:1624-1628`).
    Loadout { loadout: u8, hide_accessory: u16 },
    /// `5 PlayerInventory` (`NetMessage.cs:147-197`): one changed slot.
    Inventory { slot: i16 },
    /// `33 SyncPlayerChest`'s close-transition arm (`Main.cs:17856-17874`):
    /// `chest` is the LIVE (negative) index the writer carries; `name`
    /// present = the `editedChestName` flush (the `number2 == 1f` arm, text
    /// from the clone's chest).
    ChestClose { chest: i16, name: Option<String> },
    /// `99 MinionRestTarget` / `115 MinionAttackTarget` (`Main.cs:17958-17965`)
    /// — unported bodies (M6-NET-5); the decision is recorded, no wire yet.
    MinionTarget { attack: bool },
    /// `55 AddPlayerBuffPvP` (`Player.cs:5264-5271`, `NetMessage.cs:1050-1054`)
    /// — the client's `AddBuff` remote-peer branch: a pvp buff aimed at a
    /// non-local player. The body/apply/relay are W4-c27's lane
    /// (`net.rs`'s `PlayerBuffPvp`); this intent carries the send DECISION
    /// until that wire merges (the drain parks it, the c27 body lands it).
    BuffPvp { player_id: u8, buff_type: u16, time: i32 },
    /// `117 PlayerHurtV2` (`NetMessage.cs:2746-2754`, `Player.cs:38731`): the
    /// local `Hurt` tail's `SendPlayerHurt(whoAmI, damageSource, Damage,
    /// hitDirection, Crit, pvp, cooldownCounter, dodgeable)` — after the 13/16.
    HurtV2 {
        reason: net::PlayerDeathReason,
        damage: i16,
        hit_direction: i16,
        crit: bool,
        pvp: bool,
        dodgeable: bool,
        cooldown_counter: i8,
    },
    /// `118 PlayerDeathV2` (`NetMessage.cs:2756-2762`, `Player.cs:39302-39305`,
    /// A10-0002): the local client's own `KillMe` tail —
    /// `SendPlayerDeath(whoAmI, damageSource, (int)dmg, hitDirection, pvp)`.
    /// Queued by `death::death_pipeline` in netMode 1 only; the drain sends
    /// `C2s::PlayerDeathV2`.
    Death {
        reason: net::PlayerDeathReason,
        damage: i16,
        hit_direction: i16,
        pvp: bool,
    },
    /// `138 ClientSyncedInventory` (`Main.cs:17978-17981`) — a bodyless ping.
    InventorySynced,
}

/// The 12 fields `TrySyncingInput` compares (`Player.cs:6858-6905`) plus the
/// `cloneSyncedControls` extras the `13` writer copies (`:54441-54459`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ControlState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub use_item: bool,
    pub selected_item: i32,
    pub auto_reuse_all: bool,
    pub down_hold: bool,
    pub dash: bool,
    pub operating_entity: bool,
    pub last_use_success: bool,
    // The writer-copied extras (`Player.cs:54442`/`:54456-54458`).
    pub direction: i32,
    pub shield_raised: bool,
    pub snap_stone_light: bool,
    // The rest of the `13` BitsByte words (`NetMessage.cs:466-495`).
    pub pulley: bool,
    pub pulley_dir2: bool,
    pub vortex_stealth_active: bool,
    pub ghost: bool,
    pub mount_active: bool,
    pub mount_type: u16,
    pub try_keeping_hovering_up: bool,
    pub void_vault_enabled: bool,
    pub sitting: bool,
    pub downed_dd2: bool,
    pub petting: bool,
    pub pet_small: bool,
    pub potion_return: bool,
    pub potion_use: (f32, f32),
    pub potion_home: (f32, f32),
    pub try_keeping_hovering_down: bool,
    pub sleeping: bool,
    pub control_use_tile: bool,
    pub camera_target: bool,
    pub camera_target_pos: (f32, f32),
}

/// `Player.TrySyncingInput` (`Player.cs:6852-6916`): netMode 1 only, the
/// 12-field compare vs the clone; ONE `13` when any differs. The compare
/// order is the source's (it only sets a flag, so order is behaviour-free).
pub(crate) fn try_syncing_input(now: &ControlState, clone: &ControlState, net_mode: u8) -> bool {
    if net_mode != 1 {
        return false; // `:6854`
    }
    now.up != clone.up
        || now.down != clone.down
        || now.left != clone.left
        || now.right != clone.right
        || now.jump != clone.jump
        || now.use_item != clone.use_item
        || now.selected_item != clone.selected_item
        || now.auto_reuse_all != clone.auto_reuse_all
        || now.down_hold != clone.down_hold
        || now.dash != clone.dash
        || now.operating_entity != clone.operating_entity
        || now.last_use_success != clone.last_use_success
}

/// `Main.UpdateClient`'s counter block (`Main.cs:66341-66355`): the ++/wrap
/// then the two modulo gates. Returns `(send_13, send_36_16_40)` — the trio
/// fires in the order 36, 16, 40 (`:66352-66354`).
pub(crate) fn update_client_beat(counter: &mut u32) -> (bool, bool) {
    *counter += 1; // `:66341`
    if *counter > 3600 {
        // `:66342-66345` — the reset lands BEFORE the modulo gates and then
        // FALLS THROUGH: at counter 0 both `0 % 420 == 0` and
        // `0 % 900 == 0` hold, so the wrap tick sends the `13` and the
        // `36/16/40` trio exactly like the C# (L6-6).
        *counter = 0;
    }
    (*counter % 420 == 0, *counter % 900 == 0)
}

/// The `netLife`/`netMana` throttle pair (`Main.cs:17916-17943`): a change
/// arms the flag; while the 60-tick timer runs it only decrements; at zero a
/// flagged stat sends ONE report and re-arms the timer to 60.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatThrottle {
    /// `Player.netLife` / `netMana` (`Player.cs:960-962`).
    pub pending: bool,
    /// `Player.netLifeTime` / `netManaTime` (`Player.cs:956-958`).
    pub time: i32,
}

impl StatThrottle {
    /// One tick of the `Main.cs:17916-17943` block. `changed` is the
    /// stat-vs-clone compare; returns whether the report fires THIS tick.
    pub(crate) fn step(&mut self, changed: bool) -> bool {
        if changed {
            self.pending = true; // `:17918`/`:17932`
        }
        if self.time > 0 {
            // `:17920-17923`/`:17934-17937` — the countdown tick NEVER
            // sends; the send is the `else if` on the NEXT tick, when the
            // timer already reads 0 (L6-7).
            self.time -= 1;
            false
        } else if self.pending {
            self.pending = false;
            self.time = 60; // `:17927`/`:17941`
            true
        } else {
            false
        }
    }
}

/// The zone compare (`Main.cs:17887-17915`): five BitsBytes + `townNPCs`,
/// any difference sends `36`.
pub(crate) fn zone_changed(
    now: (u8, u8, u8, u8, u8, u8),
    clone: (u8, u8, u8, u8, u8, u8),
) -> bool {
    now != clone
}

/// The port's `tr_core::scene::Zones` snapshot packed into the C# zone
/// BitsBytes (`Player.cs:3427-3821`'s property slots): zone1 bit0 Dungeon,
/// bit1 Corrupt, bit2 Hallow, bit4 Jungle, bit5 Snow, bit6 Crimson; zone2
/// bit5 Desert, bit6 Glowshroom, bit7 UndergroundDesert (`:3607-3611`);
/// zone4 bit5 Temple, bit6 Graveyard (`:3787-3797`);
/// zone1 bit3 Meteor / bit7 WaterCandle, zone2 bit0 PeaceCandle and
/// bits1-4 the four tower flags, zone3 bits0-4 the five height bands +
/// bit5 Beach / bit6 Rain / bit7 Sandstorm, and zone4 bit0 OldOneArmy,
/// bits1-4 Granite/Marble/Hive/GemCave, bit7 ShadowCandle (`Player.cs`
/// `:3414-3811`'s getter lines; a14-g24-11 fills every one from
/// `SceneMetrics`, whose `Zones` copy now carries them).
pub(crate) fn zone_bytes(
    z: &tr_core::scene::Zones,
    shimmer: bool,
    town_npcs: u8,
) -> (u8, u8, u8, u8, u8, u8) {
    let mut z1 = 0u8;
    for (bit, on) in [
        (0, z.dungeon),
        (1, z.corrupt),
        (2, z.hallow),
        (3, z.meteor), // `Player.cs:3450-3458`
        (4, z.jungle),
        // `Player.cs:3487-3497` — ZoneSnow is zone1 bit 5; crimson is bit 6
        // (`:3499-3509`). L6-5.
        (5, z.snow),
        (6, z.crimson),
        (7, z.water_candle), // `Player.cs:3498-3508`
    ] {
        if on {
            z1 |= 1 << bit;
        }
    }
    let mut z2 = 0u8;
    for (bit, on) in [
        (0, z.peace_candle),   // `Player.cs:3510-3518`
        (1, z.tower_solar),    // `:3522-3530`
        (2, z.tower_vortex),   // `:3534-3542`
        (3, z.tower_nebula),   // `:3546-3554`
        (4, z.tower_stardust), // `:3558-3566`
        (5, z.desert),
        (6, z.glowshroom),
        // `Player.cs:3607-3611` — `ZoneUndergroundDesert` is zone2 bit 7.
        (7, z.underground_desert),
    ] {
        if on {
            z2 |= 1 << bit;
        }
    }
    let mut z3 = 0u8;
    for (bit, on) in [
        (0, z.sky_height),        // `Player.cs:3606-3616`
        (1, z.overworld_height),  // `:3618-3628`
        (2, z.dirt_layer_height), // `:3630-3640`
        (3, z.rock_layer_height), // `:3642-3652`
        (4, z.underworld_height), // `:3654-3664`
        (5, z.beach),             // `:3666-3676`
        (6, z.rain),              // `:3678-3688`
        (7, z.sandstorm),         // `:3690-3700`
    ] {
        if on {
            z3 |= 1 << bit;
        }
    }
    let mut z4 = 0u8;
    for (bit, on) in [
        (0, z.old_one_army), // `Player.cs:3702-3712`
        (1, z.granite),      // `:3714-3722`
        (2, z.marble),       // `:3726-3734`
        (3, z.hive),         // `:3738-3746`
        (4, z.gem_cave),     // `:3750-3758`
        (5, z.temple),
        // `Player.cs:3787-3797` — `ZoneGraveyard` is zone4 bit 6.
        (6, z.graveyard),
        (7, z.shadow_candle), // `:3786-3794`
    ] {
        if on {
            z4 |= 1 << bit;
        }
    }
    let z5 = u8::from(shimmer); // zone5 bit0 = ZoneShimmer (`Player.cs:3811`)
    // The `36` body's trailing byte (`NetMessage.cs:950`): `townNPCs`
    // (`Player.cs:16692` = `SceneMetrics.TownNPCCount`). L6-8.
    (z1, z2, z3, z4, z5, town_npcs)
}

/// `Player.AddBuff`'s netMode-1 remote-peer branch (`Player.cs:5264-5271`):
/// on a client, a buff aimed at a NON-local player (`Main.myPlayer !=
/// whoAmI`) returns WITHOUT applying locally — it sends `55 AddPlayerBuffPvP`
/// ONLY when `Main.pvpBuff[type]` (`:5266-5268`), else drops the buff
/// (`:5270`). Returns `Some(send)` for the pvp-buff 55, `Some(None)` for the
/// non-pvp drop (both mean "do NOT apply locally"), and `None` for the
/// local-player path (the caller runs the normal `BuffSlots::add_buff`).
/// This is the remote-branch half only: the `if (buffImmune[type]) return;`
/// early return that precedes it in the C# (`:5260-5263`) is
/// [`add_buff_pre_apply`]'s first gate. The 55 body is W4-c27's
/// `PlayerBuffPvp`; the drain parks the intent until that wire merges.
pub(crate) fn add_buff_remote_pvp(
    immune: bool,
    net_mode: u8,
    is_local: bool,
    buff_type: i32,
    time: i32,
    target_id: u8,
) -> Option<Option<PlayerSend>> {
    add_buff_pre_apply(immune, net_mode, is_local, buff_type, time, target_id)
}

/// `Player.AddBuff`'s full pre-apply gate (`Player.cs:5258-5271`):
/// `if (buffImmune[type]) return;` (`:5260-5263`) runs FIRST, before the
/// `Main.netMode == 1 && Main.myPlayer != whoAmI` remote-peer branch
/// (`:5264-5271`). `immune == true` returns `Some(None)` (send nothing and do
/// not apply locally) on every mode/target; otherwise the remote-branch
/// decision is [`add_buff_remote_pvp`]'s (`Some(Some(55))` for a pvp buff on
/// a non-local client target, `Some(None)` for a non-pvp one, `None` for the
/// local-player path).
pub(crate) fn add_buff_pre_apply(
    immune: bool,
    net_mode: u8,
    is_local: bool,
    buff_type: i32,
    time: i32,
    target_id: u8,
) -> Option<Option<PlayerSend>> {
    if immune {
        return Some(None); // `:5260-5263` — return before the remote branch.
    }
    if net_mode == 1 && !is_local {
        // `:5264-5270` — the pvpBuff gate, then the 55; `:5270` the drop.
        let send: Option<PlayerSend> = crate::buffs::is_pvp_buff(buff_type).then(|| PlayerSend::BuffPvp {
            player_id: target_id,
            buff_type: buff_type.clamp(0, u16::MAX as i32) as u16,
            time,
        });
        return Some(send);
    }
    None
}

/// `Player.Hurt`'s client tail (`Player.cs:38724-38731`): netMode 1, local,
/// not quiet — the knockback-gated `13` FIRST (`!noKnockback &&
/// hitDirection != 0 && (!mount.Active || !mount.Cart)`), then `16`. The
/// caller (`player_sync_cadence`) collapses the three-clause gate into the
/// `no_knockback`/`hit_direction` pair from the `pending_hurt_net` queue and
/// pushes the `117` `SendPlayerHurt` (`:38731`) right after these two.
pub(crate) fn hurt_sends(
    net_mode: u8,
    quiet: bool,
    no_knockback: bool,
    hit_direction: i32,
    hp: i32,
    max_hp: i32,
    out: &mut Vec<PlayerSend>,
) {
    if net_mode != 1 || quiet {
        return;
    }
    if !no_knockback && hit_direction != 0 {
        out.push(PlayerSend::Controls); // `:38373`
    }
    out.push(PlayerSend::Life {
        hp: hp.clamp(0, i16::MAX as i32) as i16,
        max_hp: max_hp.clamp(0, i16::MAX as i32) as i16,
    }); // `:38375`
}

/// `Player.HealEffect` (`Player.cs:4511-4518`): `broadcast && Main.netMode ==
/// 1 && whoAmI == Main.myPlayer` (`:4514-4517`) → one `35` with the heal
/// amount. This 4-argument entry is the local-only call shape of the sole
/// production caller (`world_sim/items.rs`: the local player's pickup);
/// [`heal_effect_for`] carries the full C# gate with `is_local`.
pub(crate) fn heal_effect(
    amount: i32,
    broadcast: bool,
    net_mode: u8,
    out: &mut Vec<PlayerSend>,
) {
    heal_effect_for(amount, broadcast, net_mode, true, out);
}

/// `Player.HealEffect`'s full condition (`Player.cs:4511-4518`): the `35`
/// fires only when `broadcast && Main.netMode == 1 && whoAmI == Main.myPlayer`
/// (`:4514-4516`). `is_local` is `whoAmI == Main.myPlayer`; a remote player's
/// `HealEffect` broadcasts no `35`.
pub(crate) fn heal_effect_for(
    amount: i32,
    broadcast: bool,
    net_mode: u8,
    is_local: bool,
    out: &mut Vec<PlayerSend>,
) {
    if broadcast && net_mode == 1 && is_local {
        out.push(PlayerSend::Heal {
            amount: amount.clamp(0, i16::MAX as i32) as i16,
        });
    }
}

/// `Player.ManaEffect` (`Player.cs:4520-4527`): `CombatText.NewText` runs
/// unconditionally (the caller spawns the text) and the `43 ManaEffect` fires
/// when `Main.netMode == 1 && whoAmI == Main.myPlayer` (`:4523-4525`). The
/// sole production caller (`world_sim/items.rs`, the local player's star /
/// 4143 pickup) is the local player, so the 3-argument local shape mirrors
/// [`heal_effect`].
pub(crate) fn mana_effect(amount: i32, net_mode: u8, out: &mut Vec<PlayerSend>) {
    if net_mode == 1 {
        out.push(PlayerSend::ManaEffect {
            amount: amount.clamp(0, i16::MAX as i32) as i16,
        });
    }
}

/// The stealth-edge `84` sites: the C# sends only on the 0/1 REACH edges
/// (`stealth == 0 && num != stealth`, `Player.cs:26023-26026`'s vortex pair;
/// the shroomite/psychoscope fade-outs `:25932-25936`/`:25979-25983` send at
/// the `<= 0` clamp). The 3106 hit resets (`:44569-44577`, `:44922-44929`)
/// are the separate [`stealth_hit_reset`] (no edge test). Returns whether an
/// edge fired.
pub(crate) fn stealth_edge(
    before: f32,
    after: f32,
    net_mode: u8,
    out: &mut Vec<PlayerSend>,
) -> bool {
    let edge = (after == 0.0 && before != 0.0) || (after == 1.0 && before != 1.0);
    if edge && net_mode == 1 {
        out.push(PlayerSend::Stealth { stealth: after });
    }
    edge
}

/// The 3106 stealth-reset `84` (`Player.cs:44569-44577`
/// `ItemCheck_MeleeHitPVP` / `:44922-44929` `ApplyNPCOnHitEffects`): a hit
/// while holding item 3106 sets `stealth = 1f` and sends the `84`
/// UNCONDITIONALLY — no 0/1 edge test (unlike [`stealth_edge`]). Wired at
/// the PvE hit site (`world_sim/editing.rs::resolve_melee_strike`, A09-0088);
/// the PvP melee path is not ported. L6-13.
pub(crate) fn stealth_hit_reset(net_mode: u8, out: &mut Vec<PlayerSend>) -> bool {
    if net_mode == 1 {
        out.push(PlayerSend::Stealth { stealth: 1.0 });
        true
    } else {
        false
    }
}

/// `Player.TrySwitchingLoadout`'s send (`Player.cs:5674`): one `147` with the
/// new index + the visibility mask. The swap gate and the C#
/// `whoAmI == Main.myPlayer` identity gate (`:5668`) are the caller's; the
/// only netMode effect left here is `SendData`'s no-op at netMode 0.
pub(crate) fn loadout_switch(
    loadout: u8,
    hide_accessory: u16,
    net_mode: u8,
    out: &mut Vec<PlayerSend>,
) {
    if net_mode != 0 {
        out.push(PlayerSend::Loadout {
            loadout,
            hide_accessory,
        });
    }
}

/// `Main.TrySyncingMyPlayer`'s close-transition `33` (`Main.cs:17856-17874`):
/// the clone's chest was open (`>= 0`), the live one is closed (`< 0`). The
/// writer's `number` is the LIVE chest (`Main.player[myPlayer].chest`,
/// negative — so `NetMessage.cs:884-889` writes coords 0/0); the
/// `editedChestName` flag picks the named arm, whose text reads
/// `Main.chest[player.chest]` — the CLONE's chest (`:17860`), `None` when
/// that array slot is null (`:17864-17867`). C# clears
/// `Main.player[myPlayer].editedChestName = false` at `:17868` for the WHOLE
/// `editedChestName` branch — both the named arm and the null-source nameless
/// `33` arm — so the caller owns the clear (`edited && live < 0 && clone >= 0`).
/// Returns the intent when the edge fires.
pub(crate) fn chest_close_flush(
    live_chest: i32,
    clone_chest: i32,
    edited_name: bool,
    name: impl FnOnce() -> Option<String>,
) -> Option<PlayerSend> {
    if !(live_chest < 0 && clone_chest >= 0) {
        return None;
    }
    Some(PlayerSend::ChestClose {
        chest: live_chest as i16,
        name: if edited_name { name() } else { None },
    })
}

/// `Item.IsNetStateDifferent`'s field set as the clone carries it
/// (`Player.clientCloneItem`, `Player.cs:54517-54523`: type/stack/prefix/
/// favorited). The port's chest/inventory slots compare on the same four.
pub(crate) fn item_net_state(slot: &crate::item::ItemSlot, favorited: bool) -> (u16, u32, u16, bool) {
    (slot.kind, slot.count, slot.prefix, favorited)
}

/// The `50` body's live-id list (`NetMessage.cs:996-1008`): every
/// `buffType > 0` in slot order (the writer does NOT gate on time).
pub(crate) fn buff_ids(buffs: &crate::buffs::BuffSlots) -> Vec<u16> {
    buffs
        .buff_type
        .iter()
        .filter(|t| **t > 0)
        .map(|t| *t as u16)
        .collect()
}

/// The `Main.cs:17944-17957` buff compare: ANY slot's `buffType` differs →
/// `50` then `13`, in that order (times are not compared).
pub(crate) fn buff_list_changed(
    now: &crate::buffs::BuffSlots,
    clone: &[i32; crate::buffs::MAX_BUFFS],
    out: &mut Vec<PlayerSend>,
) {
    if now.buff_type.iter().zip(clone.iter()).any(|(a, b)| a != b) {
        out.push(PlayerSend::Buffs { ids: buff_ids(now) });
        out.push(PlayerSend::Controls);
    }
}

/// `Main.TrySyncingMyPlayer`'s `142`/`122` send intents (`Main.cs:17879-17886`),
/// emitted between the `40` talk-NPC send and the `36` zone block. The tail
/// maps them into [`PlayerSend::ProjectileTrackers`] /
/// [`PlayerSend::TileEntityInteraction`]; the `netglue` drain sends them as
/// `C2s::ProjectileTrackers` / `C2s::TileEntityInteraction`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PlayerAnchorSend {
    /// `142 SyncProjectileTrackers` (`Main.cs:17879-17882`,
    /// `NetMessage.cs:1639-1646`): `(byte)myPlayer`, then the LIVE
    /// `piggyBankProjTracker` and `voidLensChest` (`MessageBuffer.cs:4388-4397`).
    ProjectileTrackers {
        player_id: u8,
        piggy_bank: net::TrackedProjectileRef,
        void_lens: net::TrackedProjectileRef,
    },
    /// `122 RequestTileEntityInteraction` (`Main.cs:17883-17886`,
    /// `NetMessage.cs:1505-1508`): `(int)-1` (the clear) + `(byte)myPlayer`.
    TileEntityInteraction { entity_id: i32, player_id: u8 },
}

/// The clone half of the `142`/`122` compare: `Player.clientClone` copies
/// `tileEntityAnchor`, `piggyBankProjTracker` and `voidLensChest` verbatim
/// (`Player.cs:55203`/`:55206-55207`). `new Player()` clears the anchor
/// (`:56773` → `interactEntityID = -1`, `PlayerInteractionAnchor.cs:13-18`)
/// and the two trackers default to zero (`:56816-56817`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClientAnchorState {
    pub void_lens_chest: net::TrackedProjectileRef,
    pub piggy_bank_proj_tracker: net::TrackedProjectileRef,
    pub tile_entity_anchor: i32,
}

impl Default for ClientAnchorState {
    fn default() -> Self {
        Self {
            void_lens_chest: net::TrackedProjectileRef::default(),
            piggy_bank_proj_tracker: net::TrackedProjectileRef::default(),
            tile_entity_anchor: -1,
        }
    }
}

/// `Main.TrySyncingMyPlayer`'s `142`/`122` arms (`Main.cs:17879-17886`), in
/// source order and between the `40` (`:17875-17878`) and the `36` zone
/// block (`:17887-17910`):
///
/// - `142` when `Main.player[myPlayer].voidLensChest != player.voidLensChest`
///   OR `piggyBankProjTracker != ...` (`:17879-17882`; the comparison is
///   `TrackedProjectileReference`'s key+type equality, `:48-70`);
/// - `122` when the LIVE anchor id differs from the clone's AND the live id
///   is `< 0` (`:17883-17886`) — the body is the literal `number = -1`.
///
/// Copies the three live fields into the clone (the `clientClone` tail,
/// `Player.cs:55203`/`:55206-55207`).
pub(crate) fn anchor_tail_sends(
    clone: &mut ClientAnchorState,
    now: ClientAnchorState,
    player_id: u8,
    out: &mut Vec<PlayerAnchorSend>,
) {
    if now.void_lens_chest != clone.void_lens_chest
        || now.piggy_bank_proj_tracker != clone.piggy_bank_proj_tracker
    {
        out.push(PlayerAnchorSend::ProjectileTrackers {
            player_id,
            piggy_bank: now.piggy_bank_proj_tracker,
            void_lens: now.void_lens_chest,
        });
    }
    if now.tile_entity_anchor != clone.tile_entity_anchor && now.tile_entity_anchor < 0 {
        out.push(PlayerAnchorSend::TileEntityInteraction {
            entity_id: -1, // `Main.cs:17885` — `number = -1`, not the live id
            player_id,
        });
    }
    clone.void_lens_chest = now.void_lens_chest;
    clone.piggy_bank_proj_tracker = now.piggy_bank_proj_tracker;
    clone.tile_entity_anchor = now.tile_entity_anchor;
}

/// The full `TrySyncingMyPlayer` decision pass (`Main.cs:17825-17983`), minus
/// the arrays the caller diffs (the `5`s) — this carries the scalar tail in
/// the source's order: 33-close, 40, 142, 122, 36, 16, 42, 50+13, 99, 115,
/// 13-direction, 13-shield, 13-snapstone, 138. The caller runs the `5` array
/// diffs FIRST (`:17829-17855`) and passes `synced_any_inventory`. The
/// `142` (voidLensChest/piggyBankProjTracker, `Main.cs:17879-17882`) and
/// `122` (tileEntityAnchor, `:17883-17886`) decisions live in
/// [`anchor_tail_sends`]/[`ClientAnchorState`]; the tail calls that helper
/// between the `40` and `36` arms (its copy of the three fields is the
/// `clientClone` tail's, `Player.cs:55203`/`:55206-55207`).
#[derive(Clone, Debug)]
pub(crate) struct ClientClone {
    pub controls: ControlState,
    pub zones: (u8, u8, u8, u8, u8, u8),
    pub hp: i32,
    pub max_hp: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub life: StatThrottle,
    pub mana_throttle: StatThrottle,
    pub buff_type: [i32; crate::buffs::MAX_BUFFS],
    pub chest: i32,
    pub talk_npc: i32,
    pub minion_rest: (f32, f32),
    pub minion_attack: i32,
    pub anchor: ClientAnchorState,
}

impl Default for ClientClone {
    /// `Main.clientPlayer = new Player()` (`Main.cs:2131`): the clone starts
    /// at the C# ctor's values — `statLife = statLifeMax = 100`
    /// (`Player.cs:1908`/`:1912`), `statMana = 0` / `statManaMax = 20`
    /// (`:1914` + the ctor `:56802`), `direction = 1` (`Entity.cs:20`), `chest = -1`
    /// (`Player.cs:2860`), `talkNPC = -1` (the ctor `:56815`), `MinionAttackTargetNPC
    /// = -1` (`:2992`) — NOT an all-zero struct: a zero-hp live player must
    /// compare DIFFERENT on the first tick (the C# sends its 16 then).
    fn default() -> Self {
        Self {
            controls: ControlState {
                direction: 1,
                // `accSnappingStoneLightUp` = cooldown == 0 (`Player.cs:3378`),
                // true for a fresh `new Player()`.
                snap_stone_light: true,
                ..Default::default()
            },
            zones: (0, 0, 0, 0, 0, 0),
            hp: 100,
            max_hp: 100,
            mana: 0,
            max_mana: 20,
            life: StatThrottle::default(),
            mana_throttle: StatThrottle::default(),
            buff_type: [0; crate::buffs::MAX_BUFFS],
            chest: -1,
            talk_npc: -1,
            minion_rest: (0.0, 0.0),
            minion_attack: -1,
            anchor: ClientAnchorState::default(),
        }
    }
}

/// The scalar tail of `TrySyncingMyPlayer` in emission order. `now_*` are the
/// live values; the clone updates in place (the `clientClone` tail,
/// `Main.cs:17982`). `chest_name` resolves the edited-name flush's source.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_syncing_my_player_tail(
    clone: &mut ClientClone,
    zones: (u8, u8, u8, u8, u8, u8),
    hp: i32,
    max_hp: i32,
    mana: i32,
    max_mana: i32,
    buffs: &crate::buffs::BuffSlots,
    live_chest: i32,
    edited_chest_name: bool,
    chest_name: impl FnOnce() -> Option<String>,
    talk_npc: i32,
    minion_rest: (f32, f32),
    minion_attack: i32,
    controls: &ControlState,
    synced_any_inventory: bool,
    anchor: ClientAnchorState,
    my_player: u8,
    out: &mut Vec<PlayerSend>,
) {
    // `Main.cs:17856-17874` — the close-transition 33 (the flag clears on the send).
    if let Some(send) = chest_close_flush(live_chest, clone.chest, edited_chest_name, chest_name) {
        out.push(send);
    }
    // `Main.cs:17875-17878` — the talk-NPC change.
    if talk_npc != clone.talk_npc {
        out.push(PlayerSend::TalkNpc {
            npc: talk_npc.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
        });
    }
    // `Main.cs:17879-17886` — the 142 projectile-tracker and 122 tile-entity
    // anchor-clear arms, before the zone compare.
    let mut anchor_out = Vec::new();
    anchor_tail_sends(&mut clone.anchor, anchor, my_player, &mut anchor_out);
    for send in anchor_out {
        out.push(match send {
            PlayerAnchorSend::ProjectileTrackers { player_id, piggy_bank, void_lens } => {
                PlayerSend::ProjectileTrackers { player_id, piggy_bank, void_lens }
            }
            PlayerAnchorSend::TileEntityInteraction { entity_id, player_id } => {
                PlayerSend::TileEntityInteraction { entity_id, player_id }
            }
        });
    }
    // `Main.cs:17887-17915` — the zone compare → 36.
    if zone_changed(zones, clone.zones) {
        let (zone1, zone2, zone3, zone4, zone5, town_npcs) = zones;
        out.push(PlayerSend::Zone {
            zone1,
            zone2,
            zone3,
            zone4,
            zone5,
            town_npcs,
        });
    }
    // `Main.cs:17916-17943` — the two 60-tick stat throttles.
    if clone.life.step(hp != clone.hp || max_hp != clone.max_hp) {
        out.push(PlayerSend::Life {
            hp: hp.clamp(0, i16::MAX as i32) as i16,
            max_hp: max_hp.clamp(0, i16::MAX as i32) as i16,
        });
    }
    if clone
        .mana_throttle
        .step(mana != clone.mana || max_mana != clone.max_mana)
    {
        out.push(PlayerSend::Mana {
            mana: mana.clamp(0, i16::MAX as i32) as i16,
            max_mana: max_mana.clamp(0, i16::MAX as i32) as i16,
        });
    }
    // `Main.cs:17944-17957` — the buff list → 50 then 13. On a client
    // `SendData(13)` synchronously runs `OnControlsSynced(Main.clientPlayer)`
    // (`NetMessage.cs:515-518` → `Player.cs:55158-55182`), which copies the
    // live controls into the clone, so the tail's own compares below see the
    // fresh clone and do not fire a second `13`.
    let before_buffs = out.len();
    buff_list_changed(buffs, &clone.buff_type, out);
    if out.len() > before_buffs {
        clone.controls = *controls; // the buff pair's 13 ran OnControlsSynced
    }
    // `Main.cs:17958-17965` — the minion targets (bodies unported, decisions kept).
    if minion_rest != clone.minion_rest {
        out.push(PlayerSend::MinionTarget { attack: false });
    }
    if minion_attack != clone.minion_attack {
        out.push(PlayerSend::MinionTarget { attack: true });
    }
    // `Main.cs:17966-17977` — direction / shieldRaised / accSnappingStoneLightUp:
    // the FIRST differing field sends ONE `13`, whose writer's
    // `OnControlsSynced` (`Player.cs:55158-55182`) copies direction,
    // shieldRaised and accSnappingStoneLightUp into the clone, so the later
    // compares are false (at most one `13` for the whole group).
    if controls.direction != clone.controls.direction
        || controls.shield_raised != clone.controls.shield_raised
        || controls.snap_stone_light != clone.controls.snap_stone_light
    {
        out.push(PlayerSend::Controls);
    }
    // `Main.cs:17978-17981` — the inventory-synced ping.
    if synced_any_inventory {
        out.push(PlayerSend::InventorySynced);
    }
    // `Main.cs:17982` — the clientClone tail: the scalar set the next tick compares.
    // (The anchor fields were copied by `anchor_tail_sends` above.)
    clone.controls = *controls;
    clone.zones = zones;
    clone.hp = hp;
    clone.max_hp = max_hp;
    clone.mana = mana;
    clone.max_mana = max_mana;
    clone.buff_type = buffs.buff_type;
    clone.chest = live_chest;
    clone.talk_npc = talk_npc;
    clone.minion_rest = minion_rest;
    clone.minion_attack = minion_attack;
}

/// The `13` control-bit packing for `net::PlayerState.flags_a`/`flags_b`/
/// `flags_c`/`flags_d` and the gated mount/PotionOfReturn/netCameraTarget
/// bodies (`NetMessage.cs:456-514`, `case 13`).
pub(crate) fn apply_control_bits(ps: &mut net::PlayerState, c: &ControlState) {
    // bitsByte26 (`NetMessage.cs:456-465`).
    ps.flags_a.set(0, c.up);
    ps.flags_a.set(1, c.down);
    ps.flags_a.set(2, c.left);
    ps.flags_a.set(3, c.right);
    ps.flags_a.set(4, c.jump);
    ps.flags_a.set(5, c.use_item);
    ps.flags_a.set(6, c.direction == 1);
    ps.flags_a.set(7, c.dash);
    // bitsByte27 (`NetMessage.cs:466-475`).
    ps.flags_b.set(0, c.pulley);
    ps.flags_b.set(1, c.pulley && c.pulley_dir2);
    ps.flags_b.set(2, ps.vx != 0.0 || ps.vy != 0.0); // velocity != Vector2.Zero
    ps.flags_b.set(3, c.vortex_stealth_active);
    // The port has no flipped-gravity state: `gravDir` is the normal 1f
    // (`world_sim/player.rs`), so `gravDir == 1f` holds.
    ps.flags_b.set(4, true);
    ps.flags_b.set(5, c.shield_raised); // `NetMessage.cs:472`
    ps.flags_b.set(6, c.ghost);
    ps.flags_b.set(7, c.mount_active);
    // bitsByte28 (`NetMessage.cs:476-485`).
    ps.flags_c.set(0, c.try_keeping_hovering_up);
    ps.flags_c.set(1, c.void_vault_enabled);
    ps.flags_c.set(2, c.sitting);
    ps.flags_c.set(3, c.downed_dd2);
    ps.flags_c.set(4, c.petting);
    ps.flags_c.set(5, c.pet_small);
    ps.flags_c.set(6, c.potion_return);
    ps.flags_c.set(7, c.try_keeping_hovering_down);
    // bitsByte29 (`NetMessage.cs:486-495`).
    ps.flags_d.set(0, c.sleeping);
    ps.flags_d.set(1, c.auto_reuse_all);
    ps.flags_d.set(2, c.down_hold);
    ps.flags_d.set(3, c.operating_entity);
    ps.flags_d.set(4, c.control_use_tile);
    ps.flags_d.set(5, c.camera_target);
    ps.flags_d.set(6, c.last_use_success);
    ps.flags_d.set(7, c.snap_stone_light); // `NetMessage.cs:494`
    // The conditional bodies (`NetMessage.cs:498-514`): mount.Type,
    // PotionOfReturn use+home, netCameraTarget.
    if c.mount_active {
        ps.mount_type = c.mount_type;
    }
    if c.potion_return {
        ps.potion_use = c.potion_use;
        ps.potion_home = c.potion_home;
    }
    if c.camera_target {
        ps.camera_target = c.camera_target_pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctl() -> ControlState {
        ControlState {
            direction: 1,
            snap_stone_light: true, // fresh player: cooldown == 0 (`Player.cs:3378`)
            ..Default::default()
        }
    }

    // --- TrySyncingInput (Player.cs:6852-6916) ---

    #[test]
    fn the_input_compare_sends_on_any_of_the_twelve_fields() {
        let base = ctl();
        assert!(!try_syncing_input(&base, &base, 1), "unchanged sends nothing");
        assert!(!try_syncing_input(&base, &base, 0), "SP never sends");
        assert!(!try_syncing_input(&base, &base, 2), "the host never sends");
        let mut now = base;
        now.jump = true;
        assert!(try_syncing_input(&now, &base, 1));
        now = base;
        now.selected_item = 3;
        assert!(try_syncing_input(&now, &base, 1));
        now = base;
        now.last_use_success = true;
        assert!(try_syncing_input(&now, &base, 1));
        // The writer-copied extras are NOT in the 12-field compare — a
        // direction-only change rides the TrySyncingMyPlayer tail instead.
        now = base;
        now.direction = -1;
        assert!(!try_syncing_input(&now, &base, 1));
    }

    // --- UpdateClient's counter (Main.cs:66341-66355) ---

    #[test]
    fn the_client_beat_fires_13_every_420_and_the_trio_every_900() {
        let mut c = 0u32;
        let mut beats13 = Vec::new();
        let mut trios = Vec::new();
        for tick in 1..=3601u32 {
            let (b13, trio) = update_client_beat(&mut c);
            if b13 {
                beats13.push(tick);
            }
            if trio {
                trios.push(tick);
            }
        }
        // The wrap tick (3601) resets to 0 and FALLS THROUGH the modulo
        // gates, so it sends both the 13 and the trio (L6-6).
        assert_eq!(
            beats13,
            vec![420, 840, 1260, 1680, 2100, 2520, 2940, 3360, 3601]
        );
        assert_eq!(trios, vec![900, 1800, 2700, 3600, 3601]);
        assert_eq!(c, 0);
        let (b13, trio) = update_client_beat(&mut c);
        assert!(!b13 && !trio && c == 1);
    }

    // --- the netLife/netMana throttle (Main.cs:17916-17943) ---

    #[test]
    fn the_stat_throttle_sends_once_then_holds_for_60_ticks() {
        let mut t = StatThrottle::default();
        assert!(t.step(true), "the first change sends at once (time 0)");
        assert_eq!(t.time, 60);
        // Continuous change: the flag re-arms every tick but the timer holds.
        for _ in 0..59 {
            assert!(!t.step(true), "the 60-tick window suppresses");
        }
        assert_eq!(t.time, 1);
        // The decrement tick (timer 1 -> 0) never sends; the send is the
        // following tick (`Main.cs:17920-17928` — L6-7).
        assert!(!t.step(true), "the countdown tick at 1 -> 0 is silent");
        assert_eq!(t.time, 0);
        assert!(t.step(true), "the next tick sends the parked change");
        // No change: the timer drains silently, then nothing.
        let mut t2 = StatThrottle::default();
        assert!(t2.step(true));
        for _ in 0..120 {
            assert!(!t2.step(false), "no change, no send");
        }
        assert_eq!(t2.time, 0);
        assert!(!t2.pending);
    }

    // --- Hurt / HealEffect (Player.cs:38724-38731, :4511-4518) ---

    #[test]
    fn hurt_sends_the_knockback_13_then_the_16() {
        let mut out = Vec::new();
        hurt_sends(1, false, false, 1, 80, 100, &mut out);
        assert_eq!(
            out,
            vec![
                PlayerSend::Controls,
                PlayerSend::Life { hp: 80, max_hp: 100 }
            ]
        );
        out.clear();
        hurt_sends(1, false, true, 1, 80, 100, &mut out);
        assert_eq!(out, vec![PlayerSend::Life { hp: 80, max_hp: 100 }]);
        out.clear();
        hurt_sends(1, false, false, 0, 80, 100, &mut out);
        assert_eq!(out.len(), 1, "no hit direction, no 13");
        out.clear();
        hurt_sends(1, true, false, 1, 80, 100, &mut out);
        hurt_sends(0, false, false, 1, 80, 100, &mut out);
        hurt_sends(2, false, false, 1, 80, 100, &mut out);
        assert!(out.is_empty(), "quiet / SP / host send nothing");
    }

    #[test]
    fn heal_effect_sends_35_only_on_the_client_broadcast() {
        let mut out = Vec::new();
        heal_effect(20, true, 1, &mut out);
        assert_eq!(out, vec![PlayerSend::Heal { amount: 20 }]);
        out.clear();
        heal_effect(20, false, 1, &mut out);
        heal_effect(20, true, 0, &mut out);
        assert!(out.is_empty());
        // `Player.cs:4514` — `whoAmI == Main.myPlayer`: a remote player's
        // HealEffect broadcasts no 35 even on a client.
        heal_effect_for(20, true, 1, false, &mut out);
        assert!(out.is_empty(), "a non-local whoAmI sends no 35");
        heal_effect_for(20, true, 1, true, &mut out);
        assert_eq!(out, vec![PlayerSend::Heal { amount: 20 }]);
    }

    #[test]
    fn mana_effect_sends_43_only_on_the_client() {
        let mut out = Vec::new();
        mana_effect(100, 1, &mut out);
        assert_eq!(out, vec![PlayerSend::ManaEffect { amount: 100 }]);
        out.clear();
        mana_effect(50, 1, &mut out);
        assert_eq!(out, vec![PlayerSend::ManaEffect { amount: 50 }]);
        out.clear();
        mana_effect(100, 0, &mut out);
        mana_effect(100, 2, &mut out);
        assert!(out.is_empty(), "SP / host send no 43");
    }

    // --- AddBuff's remote-peer 55 branch (Player.cs:5258-5271) ---

    #[test]
    fn the_remote_pvp_buff_sends_55_only_for_a_pvp_buff_on_a_non_local_target() {
        // A pvp buff (Poisoned 20) aimed at a non-local player on a client:
        // the 55 intent, no local apply.
        let send = add_buff_remote_pvp(false, 1, false, 20, 300, 3);
        assert_eq!(
            send,
            Some(Some(PlayerSend::BuffPvp { player_id: 3, buff_type: 20, time: 300 }))
        );
        // A NON-pvp buff (Ironskin 5) on a non-local target: the remote
        // branch still returns (drop), but no 55 — `Some(None)`.
        assert_eq!(add_buff_remote_pvp(false, 1, false, 5, 300, 3), Some(None));
        // The LOCAL player: falls through to the normal apply (`None`).
        assert_eq!(add_buff_remote_pvp(false, 1, true, 20, 300, 0), None);
        // SP / host: never the remote branch.
        assert_eq!(add_buff_remote_pvp(false, 0, false, 20, 300, 3), None);
        assert_eq!(add_buff_remote_pvp(false, 2, false, 20, 300, 3), None);
        // `Player.cs:5260-5263` — `if (buffImmune[type]) return;` runs BEFORE
        // the remote-peer branch: an immune target gets no 55 and no apply.
        assert_eq!(add_buff_remote_pvp(true, 1, false, 20, 300, 3), Some(None));
        // `Player.cs:5260-5263` — `if (buffImmune[type]) return;` runs BEFORE
        // the remote-peer branch: an immune target gets no 55 and no apply on
        // every mode/target (including the local/SP path).
        assert_eq!(add_buff_pre_apply(true, 1, false, 20, 300, 3), Some(None));
        assert_eq!(add_buff_pre_apply(true, 1, true, 20, 300, 0), Some(None));
        assert_eq!(add_buff_pre_apply(true, 0, true, 20, 300, 0), Some(None));
        assert_eq!(add_buff_pre_apply(true, 2, false, 20, 300, 3), Some(None));
        // Not immune: the remote branch decision is unchanged.
        assert_eq!(
            add_buff_pre_apply(false, 1, false, 20, 300, 3),
            Some(Some(PlayerSend::BuffPvp { player_id: 3, buff_type: 20, time: 300 }))
        );
        assert_eq!(add_buff_pre_apply(false, 1, false, 5, 300, 3), Some(None));
        assert_eq!(add_buff_pre_apply(false, 1, true, 20, 300, 0), None);
    }

    // --- the stealth edges (Player.cs:25841-25844 etc.) ---

    #[test]
    fn the_stealth_send_fires_only_on_the_reach_edges() {
        let mut out = Vec::new();
        assert!(stealth_edge(0.04, 0.0, 1, &mut out), "the fade-out edge");
        assert_eq!(out, vec![PlayerSend::Stealth { stealth: 0.0 }]);
        out.clear();
        assert!(stealth_edge(0.96, 1.0, 1, &mut out), "the fade-in edge");
        assert!(!stealth_edge(0.5, 0.46, 1, &mut out), "mid-fade is silent");
        assert!(!stealth_edge(0.0, 0.0, 1, &mut out), "already 0 is silent");
        assert!(out.len() == 1);
        out.clear();
        stealth_edge(0.5, 0.0, 0, &mut out);
        assert!(out.is_empty(), "SP never sends");

        // L6-13: the 3106 hit sends on EVERY hit, even when stealth is
        // already 1 (the C# has no edge gate at these two sites).
        out.clear();
        assert!(stealth_hit_reset(1, &mut out));
        assert!(stealth_hit_reset(1, &mut out));
        assert_eq!(
            out,
            vec![
                PlayerSend::Stealth { stealth: 1.0 },
                PlayerSend::Stealth { stealth: 1.0 }
            ]
        );
        out.clear();
        assert!(!stealth_hit_reset(0, &mut out));
        assert!(out.is_empty());
    }

    // --- the zone packing (Player.cs:3427-3821) ---

    #[test]
    fn the_zone_bytes_pack_the_csharp_bit_slots() {
        let z = tr_core::scene::Zones {
            dungeon: true,
            jungle: true,
            snow: true,
            desert: true,
            temple: true,
            ..Default::default()
        };
        let (z1, z2, z3, z4, z5, town) = zone_bytes(&z, true, 7);
        assert_eq!(z1, 0b0011_0001, "dungeon 0 + jungle 4 + snow 5");
        assert_eq!(z2, 1 << 5, "desert bit 5");
        assert_eq!(z3, 0);
        assert_eq!(z4, 1 << 5, "temple bit 5");
        assert_eq!(z5, 1, "shimmer bit 0");
        assert_eq!(town, 7, "the townNPCs byte (L6-8)");
        // a14-g24-11: the remaining 22 bits each land in their C# slot.
        let all = tr_core::scene::Zones {
            meteor: true,
            water_candle: true,
            peace_candle: true,
            tower_solar: true,
            tower_vortex: true,
            tower_nebula: true,
            tower_stardust: true,
            sky_height: true,
            overworld_height: true,
            dirt_layer_height: true,
            rock_layer_height: true,
            underworld_height: true,
            beach: true,
            rain: true,
            sandstorm: true,
            old_one_army: true,
            granite: true,
            marble: true,
            hive: true,
            gem_cave: true,
            shadow_candle: true,
            ..tr_core::scene::Zones::default()
        };
        let (a1, a2, a3, a4, _, _) = zone_bytes(&all, false, 0);
        assert_eq!(a1, 0b1000_1000, "meteor bit3 + water candle bit7");
        assert_eq!(a2, 0b0001_1111, "peace candle 0 + the four towers 1-4");
        assert_eq!(a3, 0xFF, "the height bands + beach/rain/sandstorm");
        assert_eq!(a4, 0b1001_1111, "oldOneArmy 0, granite..gemCave 1-4, shadow 7");
        // Crimson still rides bit 6 (`Player.cs:3499-3509`).
        let crim = tr_core::scene::Zones {
            crimson: true,
            snow: true,
            ..Default::default()
        };
        assert_eq!(zone_bytes(&crim, false, 0).0, 0b0110_0000);
        assert!(zone_changed((1, 0, 0, 0, 0, 0), (0, 0, 0, 0, 0, 0)));
        assert!(!zone_changed((1, 2, 3, 4, 5, 6), (1, 2, 3, 4, 5, 6)));
    }

    // --- the close-transition 33 (Main.cs:17856-17874) ---

    #[test]
    fn the_chest_close_flush_rides_the_live_index_and_the_edited_name() {
        // The writer's `number` is the LIVE chest (`Main.cs:17872` passes
        // `Main.player[myPlayer].chest`, negative) — the clone index only
        // gates the edge and feeds the name source.
        let s = chest_close_flush(-1, 7, true, || Some("Loot".into()));
        assert_eq!(
            s,
            Some(PlayerSend::ChestClose {
                chest: -1,
                name: Some("Loot".into())
            })
        );
        let s = chest_close_flush(-1, 7, false, || Some("Loot".into()));
        assert_eq!(s, Some(PlayerSend::ChestClose { chest: -1, name: None }));
        // The null-chest arm (`Main.cs:17864-17867`): edited, but the name
        // source is null — the nameless 33 still fires.
        let s = chest_close_flush(-1, 7, true, || None);
        assert_eq!(s, Some(PlayerSend::ChestClose { chest: -1, name: None }));
        assert_eq!(chest_close_flush(3, 7, true, || None), None, "still open");
        assert_eq!(chest_close_flush(-1, -1, true, || None), None, "was closed");
    }

    // --- the full scalar tail (Main.cs:17825-17983) ---

    #[test]
    fn the_tail_emits_in_the_csharp_order_and_clones_at_the_end() {
        // The clone starts at `new Player()` (100/100 hp, 0/20 mana,
        // direction 1, chest/talk -1): a fresh 100-hp player observes NO
        // life change; the mana 0 → 20 compare fires at time 0.
        let mut clone = ClientClone::default();
        let buffs = crate::buffs::BuffSlots::default();
        let mut out = Vec::new();
        let zones = (1, 0, 0, 0, 0, 0);
        try_syncing_my_player_tail(
            &mut clone,
            zones,
            100,
            100,
            20,
            20,
            &buffs,
            -1,
            false,
            || None,
            -1,
            (0.0, 0.0),
            -1,
            &ctl(),
            false,
            ClientAnchorState::default(),
            1,
            &mut out,
        );
        // Order: 36 (zones 0 → 1), 42 (mana 0 → 20). No 16 (hp matches the
        // ctor), no 13 (direction 1 matches).
        assert!(matches!(out[0], PlayerSend::Zone { zone1: 1, .. }));
        assert!(matches!(out[1], PlayerSend::Mana { mana: 20, .. }));
        assert_eq!(out.len(), 2);
        assert_eq!(clone.zones, zones);
        assert_eq!(clone.mana, 20);
        // Second identical pass: the throttles hold, nothing changed.
        out.clear();
        try_syncing_my_player_tail(
            &mut clone, zones, 100, 100, 20, 20, &buffs, -1, false, || None,
            -1, (0.0, 0.0), -1, &ctl(), false, ClientAnchorState::default(), 1, &mut out,
        );
        assert!(out.is_empty(), "the clone suppresses the unchanged pass");
        // A hurt to 80 hp: the life throttle sat at 0, so the 16 fires at
        // once; the mana throttle is still inside its 60-tick window.
        try_syncing_my_player_tail(
            &mut clone, zones, 80, 100, 20, 20, &buffs, -1, false, || None,
            -1, (0.0, 0.0), -1, &ctl(), false, ClientAnchorState::default(), 1, &mut out,
        );
        assert_eq!(out, vec![PlayerSend::Life { hp: 80, max_hp: 100 }]);
        assert_eq!(clone.hp, 80);
    }

    #[test]
    fn the_clone_defaults_are_the_csharp_player_ctor() {
        // `Main.clientPlayer = new Player()` (`Main.cs:67158`) — a zero-hp
        // dead player MUST compare different on the first tick.
        let mut c = ClientClone::default();
        assert_eq!((c.hp, c.max_hp, c.mana, c.max_mana), (100, 100, 0, 20));
        assert_eq!(c.controls.direction, 1);
        assert_eq!(c.chest, -1);
        assert_eq!(c.talk_npc, -1);
        assert_eq!(c.minion_attack, -1);
        assert!(c.life.step(false) == false && c.mana_throttle.time == 0);
    }

    #[test]
    fn the_buff_change_sends_50_then_one_13_and_syncs_the_clone() {
        let mut clone = ClientClone {
            controls: ctl(),
            ..Default::default()
        };
        // Pre-seed the throttles so only the buff/direction arms fire.
        clone.life.time = 60;
        clone.mana_throttle.time = 60;
        let mut buffs = crate::buffs::BuffSlots::default();
        buffs.buff_type[0] = 20;
        buffs.buff_time[0] = 300;
        let mut c = ctl();
        c.direction = -1;
        c.shield_raised = true;
        c.snap_stone_light = true;
        let mut out = Vec::new();
        try_syncing_my_player_tail(
            &mut clone, (0, 0, 0, 0, 0, 0), 0, 0, 0, 0, &buffs, -1, false,
            || None, -1, (0.0, 0.0), -1, &c, true, ClientAnchorState::default(), 1,
            &mut out,
        );
        // `NetMessage.cs:515-518` → `Player.cs:55158-55182`: the buff pair's
        // `13` runs `OnControlsSynced(Main.clientPlayer)` synchronously, so the
        // direction/shield/snapstone compares read the fresh clone — ONE `13`.
        assert_eq!(
            out,
            vec![
                PlayerSend::Buffs { ids: vec![20] },
                PlayerSend::Controls,
                PlayerSend::InventorySynced,
            ]
        );
        assert_eq!(clone.controls, c, "the 13 sync absorbed the controls");
    }

    #[test]
    fn the_direction_shield_snapstone_arms_send_one_13_between_them() {
        let mut clone = ClientClone::default();
        clone.controls = ctl();
        clone.life.time = 60;
        clone.mana_throttle.time = 60;
        let buffs = crate::buffs::BuffSlots::default();
        let mut c = ctl();
        c.direction = -1;
        c.shield_raised = true;
        c.snap_stone_light = true;
        let mut out = Vec::new();
        try_syncing_my_player_tail(
            &mut clone, (0, 0, 0, 0, 0, 0), 0, 0, 0, 0, &buffs, -1, false,
            || None, -1, (0.0, 0.0), -1, &c, false, ClientAnchorState::default(), 1,
            &mut out,
        );
        // All three fields changed, yet the first `13`'s `OnControlsSynced`
        // (`Player.cs:55180-55181`) copies them all: exactly ONE Controls.
        assert_eq!(out, vec![PlayerSend::Controls]);
        assert_eq!(clone.controls, c);
        // Only shieldRaised differs now: one more 13.
        out.clear();
        c.shield_raised = false;
        try_syncing_my_player_tail(
            &mut clone, (0, 0, 0, 0, 0, 0), 0, 0, 0, 0, &buffs, -1, false,
            || None, -1, (0.0, 0.0), -1, &c, false, ClientAnchorState::default(), 1,
            &mut out,
        );
        assert_eq!(out, vec![PlayerSend::Controls]);
    }

    #[test]
    fn the_tail_full_change_emits_every_arm_in_the_csharp_order() {
        let mut clone = ClientClone::default();
        clone.chest = 7; // the clone's chest was open; the live one is closed
        clone.controls = ctl();
        let mut buffs = crate::buffs::BuffSlots::default();
        buffs.buff_type[0] = 20;
        buffs.buff_time[0] = 300;
        let mut c = ctl();
        c.direction = -1;
        c.shield_raised = true;
        c.snap_stone_light = true;
        let mut out = Vec::new();
        let call = |clone: &mut ClientClone, synced: bool, out: &mut Vec<PlayerSend>| {
            try_syncing_my_player_tail(
                clone,
                (1, 2, 3, 4, 5, 6),
                80,
                100,
                5,
                25,
                &buffs,
                -1,
                true,
                || Some("Loot".into()),
                5,
                (1.0, 2.0),
                7,
                &c,
                synced,
                ClientAnchorState::default(),
                1,
                out,
            );
        };
        call(&mut clone, true, &mut out);
        // C# order (`Main.cs:17856-17982`): 33, 40, 36, 16, 42, 50+13, 99,
        // 115, (no second 13: the buffs' 13 synced the clone), 138.
        assert_eq!(
            out,
            vec![
                PlayerSend::ChestClose { chest: -1, name: Some("Loot".into()) },
                PlayerSend::TalkNpc { npc: 5 },
                PlayerSend::Zone { zone1: 1, zone2: 2, zone3: 3, zone4: 4, zone5: 5, town_npcs: 6 },
                PlayerSend::Life { hp: 80, max_hp: 100 },
                PlayerSend::Mana { mana: 5, max_mana: 25 },
                PlayerSend::Buffs { ids: vec![20] },
                PlayerSend::Controls,
                PlayerSend::MinionTarget { attack: false },
                PlayerSend::MinionTarget { attack: true },
                PlayerSend::InventorySynced,
            ]
        );
        // Both throttles re-armed to 60, the clone fully absorbed.
        assert_eq!((clone.life.time, clone.mana_throttle.time), (60, 60));
        assert_eq!(clone.controls, c);
        assert_eq!((clone.chest, clone.talk_npc), (-1, 5));
        assert_eq!(clone.buff_type[0], 20);
        assert_eq!((clone.minion_rest, clone.minion_attack), ((1.0, 2.0), 7));
        // The next tick with the same state and no item-array diff
        // (`syncedAnyInventoryContents == false`, `Main.cs:17828`): only the
        // throttle countdown, no repeated 138.
        out.clear();
        call(&mut clone, false, &mut out);
        assert!(out.is_empty(), "the clone absorbed every arm: {:?}", out);
        assert_eq!((clone.life.time, clone.mana_throttle.time), (59, 59));
    }

    // --- the 142/122 anchor arms (Main.cs:17879-17886) ---

    #[test]
    fn the_anchor_tail_emits_142_then_122_between_the_talk_npc_and_the_zones() {
        use crate::net::TrackedProjectileRef;
        let mut clone = ClientAnchorState::default();
        assert_eq!(clone.tile_entity_anchor, -1, "new Player() clears the anchor");
        assert_eq!(
            (clone.void_lens_chest, clone.piggy_bank_proj_tracker),
            (TrackedProjectileRef::default(), TrackedProjectileRef::default())
        );
        let mut out = Vec::new();

        // Unchanged: neither arm fires.
        let same = clone;
        anchor_tail_sends(&mut clone, same, 7, &mut out);
        assert!(out.is_empty());

        // `:17879-17882` — voidLensChest differs alone: one 142 carrying the
        // LIVE piggyBankProjTracker + voidLensChest.
        let lens = TrackedProjectileRef { key: 0x10_2003, kind: 734 };
        let mut now = clone;
        now.void_lens_chest = lens;
        anchor_tail_sends(&mut clone, now, 7, &mut out);
        assert_eq!(
            out,
            vec![PlayerAnchorSend::ProjectileTrackers {
                player_id: 7,
                piggy_bank: TrackedProjectileRef::default(),
                void_lens: lens,
            }]
        );
        assert_eq!(clone.void_lens_chest, lens);

        // piggyBankProjTracker differs alone: still one 142.
        out.clear();
        let piggy = TrackedProjectileRef { key: 0x2222, kind: 29 };
        let mut now = clone;
        now.piggy_bank_proj_tracker = piggy;
        anchor_tail_sends(&mut clone, now, 7, &mut out);
        assert_eq!(
            out,
            vec![PlayerAnchorSend::ProjectileTrackers {
                player_id: 7,
                piggy_bank: piggy,
                void_lens: lens,
            }]
        );

        // `:17883-17886` — the live anchor cleared (-1) from clone 42 → 122
        // with `number = -1` and `number2 = myPlayer`.
        out.clear();
        clone.tile_entity_anchor = 42;
        let mut now = clone;
        now.tile_entity_anchor = -1;
        anchor_tail_sends(&mut clone, now, 7, &mut out);
        assert_eq!(
            out,
            vec![PlayerAnchorSend::TileEntityInteraction { entity_id: -1, player_id: 7 }]
        );
        assert_eq!(clone.tile_entity_anchor, -1);

        // A positive live anchor id (opening) is NOT the 122 arm: the C#
        // requires `LocalPlayer.tileEntityAnchor.interactEntityID < 0`.
        out.clear();
        let mut now = clone;
        now.tile_entity_anchor = 5;
        anchor_tail_sends(&mut clone, now, 7, &mut out);
        assert!(out.is_empty());
        assert_eq!(clone.tile_entity_anchor, 5, "the clone still copies the live id");

        // Both tracker and clear differ: 142 first, then 122 (`:17879-17886`).
        out.clear();
        clone.tile_entity_anchor = 42;
        let mut now = clone;
        now.void_lens_chest = TrackedProjectileRef::default();
        now.tile_entity_anchor = -1;
        anchor_tail_sends(&mut clone, now, 7, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(
            out[0],
            PlayerAnchorSend::ProjectileTrackers {
                player_id: 7,
                piggy_bank: piggy,
                void_lens: TrackedProjectileRef::default(),
            }
        );
        assert_eq!(
            out[1],
            PlayerAnchorSend::TileEntityInteraction { entity_id: -1, player_id: 7 }
        );
    }

    #[test]
    fn the_tail_emits_40_142_122_36_in_order() {
        use crate::net::TrackedProjectileRef;
        let mut clone = ClientClone::default();
        clone.anchor.tile_entity_anchor = 42;
        let buffs = crate::buffs::BuffSlots::default();
        let lens = TrackedProjectileRef { key: 0x10_2003, kind: 734 };
        let anchor = ClientAnchorState {
            void_lens_chest: lens,
            piggy_bank_proj_tracker: TrackedProjectileRef::default(),
            tile_entity_anchor: -1,
        };
        let mut out = Vec::new();
        try_syncing_my_player_tail(
            &mut clone,
            (1, 0, 0, 0, 0, 0),
            100,
            100,
            0,
            20,
            &buffs,
            -1,
            false,
            || None,
            3,
            (0.0, 0.0),
            -1,
            &ctl(),
            false,
            anchor,
            7,
            &mut out,
        );
        assert_eq!(out.len(), 4);
        assert_eq!(out[0], PlayerSend::TalkNpc { npc: 3 });
        assert_eq!(
            out[1],
            PlayerSend::ProjectileTrackers {
                player_id: 7,
                piggy_bank: TrackedProjectileRef::default(),
                void_lens: lens,
            }
        );
        assert_eq!(
            out[2],
            PlayerSend::TileEntityInteraction { entity_id: -1, player_id: 7 }
        );
        assert!(matches!(out[3], PlayerSend::Zone { zone1: 1, .. }));
        assert_eq!(clone.anchor, anchor);
    }

    #[test]
    fn the_control_bits_land_in_the_csharp_flag_slots() {
        let mut ps = net::PlayerState::default();
        let c = ControlState {
            up: true,
            down: true,
            left: true,
            right: true,
            jump: true,
            use_item: true,
            direction: 1,
            dash: true,
            pulley: true,
            pulley_dir2: true,
            vortex_stealth_active: true,
            ghost: true,
            mount_active: true,
            mount_type: 42,
            try_keeping_hovering_up: true,
            void_vault_enabled: true,
            sitting: true,
            downed_dd2: true,
            petting: true,
            pet_small: true,
            potion_return: true,
            potion_use: (1.5, 2.5),
            potion_home: (3.5, 4.5),
            try_keeping_hovering_down: true,
            sleeping: true,
            auto_reuse_all: true,
            down_hold: true,
            operating_entity: true,
            control_use_tile: true,
            camera_target: true,
            camera_target_pos: (5.5, 6.5),
            last_use_success: true,
            snap_stone_light: true,
            shield_raised: true,
            ..Default::default()
        };
        ps.vx = 1.0; // velocity != Vector2.Zero (`NetMessage.cs:469`)
        apply_control_bits(&mut ps, &c);
        // All four BitsByte words (`NetMessage.cs:456-495`).
        assert_eq!(ps.flags_a.0, 0xFF, "bitsByte26 controls");
        assert_eq!(ps.flags_b.0, 0xFF, "bitsByte27 pulley..mount");
        assert_eq!(ps.flags_c.0, 0xFF, "bitsByte28 hover..potion");
        assert_eq!(ps.flags_d.0, 0xFF, "bitsByte29 sleep..snapStone");
        // The gated bodies (`NetMessage.cs:498-514`).
        assert_eq!(ps.mount_type, 42);
        assert_eq!(ps.potion_use, (1.5, 2.5));
        assert_eq!(ps.potion_home, (3.5, 4.5));
        assert_eq!(ps.camera_target, (5.5, 6.5));
        // Empty state: only the normal `gravDir == 1f` bit (`NetMessage.cs:471`)
        // rides true; the conditional payloads stay off the wire.
        let mut ps = net::PlayerState::default();
        let empty = ControlState {
            direction: 1,
            ..Default::default()
        };
        apply_control_bits(&mut ps, &empty);
        assert_eq!(ps.flags_a.0, 0b0100_0000, "direction == 1 only");
        assert_eq!(ps.flags_b.0, 0b0001_0000, "gravDir == 1f");
        assert_eq!(ps.flags_c.0, 0);
        assert_eq!(ps.flags_d.0, 0);
        assert_eq!(
            (ps.mount_type, ps.potion_use, ps.camera_target),
            (0, (0.0, 0.0), (0.0, 0.0))
        );
    }
}
