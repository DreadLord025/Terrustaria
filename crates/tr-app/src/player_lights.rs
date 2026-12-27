//! The Player `Lighting.AddLight` sources (`S1-E-5`, player family).
//!
//! C# `Lighting.AddLight` funnels every overload into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:161-167`), which appends to the active engine's per-frame
//! list behind `!Main.gamePaused && Main.netMode != 2`
//! (`LightingEngine.cs:51-57`). The engine then max-merges that list onto the
//! working light map (`LightingEngine.cs:211-238`), one frame late. There is
//! ONE list pair per engine — [`crate::entity_lights::EntityLights`] — and
//! this family feeds the same pair as the item family
//! (`entity_lights.rs::item_light`) and the NPC family (`npc_lights.rs`).
//!
//! Ported here — **32 of Player.cs's 46 `AddLight` call sites**, every
//! RNG-free one (the remaining 14 are listed under "what stays dropped"):
//!
//! * **Shine (buff 11)** — `UpdateBuffs`' arm (`Player.cs:10068-10071`):
//!   `(int)(position.X + (float)(width / 2)) / 16` — the **int** division
//!   inside the cast, so width 20 folds to exactly 10. The LIVE feed is
//!   S1-E-7a's `entity_lights::shine_light`; this family's arm is a
//!   documented skip (no double-feed), witnessed against the live feed.
//! * **Inferno (116)** `:10290`, **Electrified (144)** `:10391`, **Ice
//!   Barrier (62)** `:10541` — the other three buff-arm lights. Inferno's
//!   and Electrified's RGBs also ride `buff_effects.rs`'s accumulator
//!   (S1-E-7b); that accumulator has no consumer yet, so this module's
//!   `buff_time > 0` scan is the live wiring — when the accumulator's scan
//!   lands, these two arms move to it (the RGBs already agree).
//! * **The Jellyfish Necklace family** — `UpdateEquips`' accessory walk
//!   (`Player.cs:15325-15363`, reached by the slot-3..10
//!   `ApplyEquipFunctional` loop `:13029-13035`): 1303 / 1860 light
//!   (0.225, 0.05, 0.15) dry and (1.8, 0.4, 1.2) wet; 1861 the arctic pair.
//!   `(int)Center.X / 16` truncates **before** dividing
//!   ([`XAnchor::CenterTruncated`]).
//! * **`ItemCheck_EmitHeldItemLight`** (`Player.cs:50429-50889`) — the
//!   held-light family: the biome torch (the `num3` → `num2` torch-id
//!   chain `:50442-50512`, `TorchID.TorchColor` at full amount), the
//!   candles 105/713, the Water/Peace/Shadow candles 148/3117/5322, the
//!   glowsticks 282/286/3112/3002/4776/5643 and the Fairy Queen's magic
//!   item 4952 (holdStyle 6 at rest, `:51263-51276`; while `itemAnimation`
//!   runs the anchors are the live use-style ones, `:51420-51567` /
//!   `:52070-52083`). `num` is the C#'s local `float num = 1f` (`:50431`,
//!   never rewritten), so every `x * num` product is the literal.
//!
//! **What stays dropped, exactly** (see ANALYSIS "Entity lights (S1-E-5)"):
//!
//! * **The dust halves** (RNG + dust): `flag = this.stealth >= 1f`
//!   (`:50432`) gates them, and `Player.stealth` initialises to `1f`
//!   (`:1546`; the port's `player.rs` field defaults to `1.0`). The torch /
//!   candle 105/713 / Water Candle 148 / Peace Candle 3117 arms each draw
//!   `Main.rand.Next(maxValue)` per tick (`:50521`/`:50546`/`:50579`/
//!   `:50599`/`:50627`/`:50647`/`:50676`/`:50695`; 30/20/10 by arm, or 7
//!   while `itemAnimation > 0`), then on a 0 the `Next(3)` noGravity roll
//!   plus `Dust.NewDust`'s own internals (`Dust.cs:110-159` pool roll,
//!   `:177-182`/`:197` field rolls). The Shadow Candle 5322 arm
//!   (`:50713-50726`) draws nothing. 3542's four-iteration `NewDust` loop
//!   (`Next(2)`, `Utils.RandomVector2`, `NextFloat`, `:50847-50867`) and
//!   4952's `Next(40)` + `NextVector2Circular` + `NewDustPerfect`
//!   (`:50877-50888`) sit behind the same `flag`. The RNG half is replayed
//!   on the `UpdatePlayers` stream by [`held_item_dust_draws`] at the
//!   `ItemCheck` tail (`:43257-43260`, `world_sim/editing.rs`); the
//!   `AddLight` half is [`held_item_lights`] (RNG-free). (The glowstick
//!   `if` arms, `:50727-50846`, and 4776's `FloodFillTile`, `:50826`, draw
//!   nothing, so those kinds are parity-safe.)
//! * **4776's `Utils.FloodFillTile` spread** (`:50826`) rides the same
//!   entity list through `tile_lights::flood_fill_light_open_stop`
//!   (`SpreadLightOpen_StopForSolids`, radius 4.5) before the centre
//!   `AddLight(pos16, rgb)` line (`:50827`).
//! * **5643's Rainbow Glowstick** reads `Main.DiscoR/G/B` (`:50831-50833`);
//!   the port's `LightParams.disco` carries them.
//! * **The light pets** (Fairy Bell / Wisp in a Bottle / Magic Lantern /
//!   Suspicious Looking Tentacle / …) emit their lights from
//!   `Projectile.AI`, not Player.cs — none of Player.cs's 46 sites is a
//!   pet light; they belong to the projectile family (another worker).
//!   **NightOwl (12)** sets `nightVision` only (`:10072-10075`) — no
//!   `AddLight`, nothing to port.
//! * The remaining **14 dropped sites** (each needs a mount/armor/stealth
//!   system the port does not carry yet): the mount lights (`:21515`,
//!   `:24674-24676` Rudolph's three-tile trail, `:45504`), the armor
//!   lights (`UpdateArmorLights`, the three Vortex-stealth chains
//!   `:31569`/`:31589`/`:31609`), the wing-28/27 lights (`:29790`,
//!   `:36364`), the Snapping Stone trio (`:24753-24761`, gated on
//!   `accSnappingStoneLightUp`), and the phase-blade held light
//!   (`:45385`, needs `Item.GetPhaseColor`). The gemspark `essScale`
//!   rows are WorldItem's (already documented).
//!   `Mount.UpdateFrame`'s row `emitsLight` (`Mount.cs:3662-3666`, W7) and
//!   the Pixie's unconditional case-61 fairy light (`:3669-3673`) are fed by
//!   [`mount_light`] above.
//! * `happyFunTorchTime` (the Torch God event, W4-f33) now has a port field
//!   (`p.torch_god.happy_fun_torch_time`): the held-torch light gate
//!   (`Player.cs:50436`) reads it — during the event the held torch emits
//!   no light. `Player.UsingBiomeTorches`
//!   (`Player.cs:3937-3951`) is `unlockedBiomeTorches &&
//!   builderAccStatus[11] == 0`; the port reads
//!   `p.using_biome_torches()` — both halves wired, the builder toggle
//!   flips on the live `DrawTorchBiomeSwapIcon` click
//!   (`app/clicks.rs:4875-4876`, mirroring `Main.cs:43718`'s
//!   `builderAccStatus[11] = enabled ? 1 : 0`; the old "toggle folds to 0"
//!   deviation retired).

use glam::Vec2;
use tr_core::lighting::LightParams;
use tr_core::scene::Zones;
use tr_core::TILE_PX;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::player::Player;

/// The `AddLight` gate of `Player.ItemCheck` (`Player.cs:43257`):
/// `!JustDroppedAnItem && IsAllowedToHoldItems`. `JustDroppedAnItem` is
/// ported (S1-P-i51: the drop sets it, `Player.cs:5208`, the animation
/// expiry clears it, `:43748-43751` — `p.just_dropped_an_item`).
/// `IsAllowedToHoldItems` initialises true and `ResetEffects` re-sets it
/// true (`Player.cs:2412`/`:18378`); the ONLY writers that clear it are
/// the mount rows 55/56/61 (`Mount.cs:5203`/`:5208`, which also set
/// `noItems`) — webbed/stoned do NOT touch it and Cursed only sets
/// `noItems` (`:11808`). The port mirrors that with the mount-kind check
/// in [`held_items_allowed`]; the flag itself is not a Player field.
pub(crate) fn held_items_allowed(p: &Player) -> bool {
    !(p.mount.is_active() && matches!(p.mount.kind(), 55 | 56 | 61))
}

/// `Player.BiomeTorchHoldStyle` (`Player.cs:40688-40743`): the plain torch
/// (8) becomes the biome torch while `UsingBiomeTorches`
/// (`:3937-3951` — `unlockedBiomeTorches && builderAccStatus[11] == 0`;
/// the port reads `p.using_biome_torches()`, the builder toggle wired by
/// the `DrawTorchBiomeSwapIcon` click, W4-g21 batch 5 host 73). The caller
/// passes `p.using_biome_torches()` (W4-f33 — the builder toggle click is
/// LIVE, `app/clicks.rs:4875-4876`). The arm order is
/// the C#'s verbatim — ALL twelve arms now live (W4-f33:
/// `ZoneShimmer` `:40694` and `ZoneUndergroundDesert` `:40734` were skipped
/// while the `Zones` snapshot dropped the flags; the snapshot carries them
/// now, `scene.rs::zones`). `ZoneLihzhardTemple` (`:40702`) rides
/// `Zones.temple` and the remix-world desert arm (`:40738`) reads the
/// world's REMIX seed flag (S1-P-i42: both restored — the pre-fix port
/// dropped them, so a temple/remix torch held the wrong colour).
pub(crate) fn biome_torch_hold_style(
    kind: u16,
    using_biome_torches: bool,
    zones: Zones,
    pos_y: f32,
    world: &tr_core::world::World,
) -> u16 {
    // `:40690` — `!UsingBiomeTorches || itemType != 8` returns unchanged.
    if !using_biome_torches || kind != 8 {
        return kind;
    }
    // `:40694-40697` — the shimmer arm comes FIRST (the Aether torch 5353).
    if zones.shimmer {
        return 5353;
    }
    // `:40698-40701` — the dungeon arm comes BEFORE the temple/underworld.
    if zones.dungeon {
        return 3004;
    }
    // `:40702-40705` — `ZoneLihzhardTemple` → the Jungle torch 4388.
    if zones.temple {
        return 4388;
    }
    // `:40706` — below `Main.UnderworldLayer * 16` (`Main.cs:3000`:
    // `maxTilesY - 200`).
    let underworld_px = (world.height - 200) as f32 * TILE_PX;
    if pos_y > underworld_px {
        return 433;
    }
    if zones.glowshroom {
        return 5293; // `:40710-40713`
    }
    if zones.hallow {
        return 4387; // `:40714-40717`
    }
    if zones.corrupt {
        return 4385; // `:40718-40721`
    }
    if zones.crimson {
        return 4386; // `:40722-40725`
    }
    if zones.snow {
        return 974; // `:40726-40729`
    }
    if zones.jungle {
        return 4388; // `:40730-40733`
    }
    // `:40734-40737` — `(ZoneDesert && (double)position.Y < Main.worldSurface * 16.0) ||
    // ZoneUndergroundDesert` (W4-f33: the underground half restored — the
    // `Zones` snapshot carries `underground_desert` now).
    if (zones.desert && (pos_y as f64) < world.world_surface * TILE_PX as f64)
        || zones.underground_desert
    {
        return 4383;
    }
    // `:40738-40741` — `ZoneDesert && Main.remixWorld`: the remix seed's
    // inverted world grows its desert below the surface line, so the
    // surface gate above never fires there.
    if zones.desert && world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        return 4383;
    }
    kind
}

/// `Player.BiomeCampfireHoldStyle` (`Player.cs:40800-40855`): the campfire
/// 966's biome conversion under `UsingBiomeTorches` — the cursor icon pass
/// (`DrawInterface_40_InteractItemIcon`, `Main.cs:46201-46217`) reads it. The arm
/// order is the C#'s verbatim; all arms live — `Zones` carries `shimmer`
/// (`:40806`) and `underground_desert` (`:40846`) (the
/// `biome_torch_hold_style` snapshot precedent).
pub(crate) fn biome_campfire_hold_style(
    kind: u16,
    using_biome_torches: bool,
    zones: Zones,
    pos_y: f32,
    world: &tr_core::world::World,
) -> u16 {
    // `:40802` — `!UsingBiomeTorches || itemType != 966` returns unchanged.
    if !using_biome_torches || kind != 966 {
        return kind;
    }
    // `:40806-40809` — the shimmer (Aether) arm comes FIRST.
    if zones.shimmer {
        return 5357;
    }
    // `:40810-40813` — the glowshroom arm comes BEFORE the temple/dungeon
    // (the torch chain's order differs here).
    if zones.glowshroom {
        return 5299;
    }
    // `:40814-40817` — `ZoneLihzhardTemple` → the Jungle campfire 4694.
    if zones.temple {
        return 4694;
    }
    // `:40818-40821` — the dungeon arm.
    if zones.dungeon {
        return 3724;
    }
    // `:40822-40825` — below `Main.UnderworldLayer * 16` (`Main.cs:3000`:
    // `maxTilesY - 200`).
    let underworld_px = (world.height - 200) as f32 * TILE_PX;
    if pos_y > underworld_px {
        return 3047;
    }
    if zones.hallow {
        return 4693; // `:40826-40829`
    }
    if zones.corrupt {
        return 4691; // `:40830-40833`
    }
    if zones.crimson {
        return 4692; // `:40834-40837`
    }
    if zones.snow {
        return 3048; // `:40838-40841`
    }
    if zones.jungle {
        return 4694; // `:40842-40845`
    }
    // `:40846-40849` — `(ZoneDesert && (double)position.Y < Main.worldSurface * 16.0) ||
    // ZoneUndergroundDesert`; the `Zones` snapshot carries both flags.
    if (zones.desert && (pos_y as f64) < world.world_surface * TILE_PX as f64)
        || zones.underground_desert
    {
        return 4689;
    }
    // `:40850-40853` — `ZoneDesert && Main.remixWorld`.
    if zones.desert && world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        return 4689;
    }
    kind
}

/// The `num3` → `num2` torch-id chain (`Player.cs:50442-50512`): the
/// biome-torch hold style maps to its `TorchID` row. The final
/// `num3 >= 427` arm covers 427-432 (the six gem torches) as
/// `num3 - 426`; the explicit arms above it shadow the ids they name.
fn torch_id_for_hold_style(style: u16) -> i32 {
    let id = match style {
        523 => 8,
        974 => 9,
        1245 => 10,
        1333 => 11,
        2274 => 12,
        3004 => 13,
        3045 => 14,
        3114 => 15,
        4383 => 16,
        4384 => 17,
        4385 => 18,
        4386 => 19,
        4387 => 20,
        4388 => 21,
        5293 => 22,
        5353 => 23,
        n if n >= 427 => n as i32 - 426,
        _ => 0,
    };
    // `:50511` — `MathHelper.Clamp(num2, 0, TorchID.Count - 1)`.
    id.clamp(0, crate::luck::TORCH_ID_COUNT as i32 - 1)
}

/// The held item's `itemLocation` at **rest** for the lights' arms —
/// `ItemCheck_ApplyHoldStyle` (`Player.cs:50935-51288`). Every lit kind
/// except 4952 has `holdStyle = 1` (Item.cs SetDefaults), so the generic
/// arm (`:51096-51110`) places them — the same anchor the draw layer uses
/// (`render/player_layers.rs::hold_item_placement`). The glowstick
/// X nudges (`:51101`/`:51106`) are the C#'s: 282/286/3112/4776/5643 shift
/// `-2·dir`, the Spelunker Glowstick 3002 `-4·dir`. The `Y += 4`/`Y += 2`
/// in that block (`:51102`/`:51107`) are dead — `:51110` unconditionally
/// sets `itemLocation.Y = position.Y + 24 + mountOffset` after it, so the
/// Y is the same for every kind.
/// **4952 has `holdStyle = 6`** (Item.cs case 4952): its location comes
/// from the `:51263-51276` arm — `Center.X + 8·dir`,
/// `position.Y + 40 − 2 + mountOffset`, plus the headgear-row offset
/// (`Main.OffsetsPlayerHeadgear[bodyFrame.Y / 56]`, X = 0 always).
/// `frame_w` is the held item's atlas frame width (the draw's
/// `item_size[0]`); the C# live `width`/`Center.X` and the
/// `HeightOffsetHitboxCenter` `mountOffset` (`:43009` → `:3240-3254`,
/// `mount.PlayerOffsetHitbox`) are live here.
fn rest_item_location(p: &Player, kind: u16, frame_w: f32) -> Vec2 {
    let dir = p.facing as f32;
    let mount_offset = p.height_offset_hitbox_center();
    if kind == 4952 {
        // `:51268-51270` — holdStyle 6.
        let headgear = crate::player::offsets_player_headgear_y(p.body_frame as usize);
        return Vec2::new(
            p.x + p.width * 0.5 + 8.0 * dir,
            p.y + 40.0 - 2.0 + mount_offset + headgear,
        );
    }
    let mut x = p.x + p.width * 0.5 + (frame_w * 0.5 + 2.0) * dir;
    match kind {
        282 | 286 | 3112 | 4776 | 5643 => {
            x -= dir * 2.0; // `:51101`
        }
        3002 => {
            x -= 4.0 * dir; // `:51106`
        }
        _ => {}
    }
    // `:51110` — the unconditional `Y = position.Y + 24 + mountOffset`
    // discards the block's `Y += 4`/`+= 2`.
    Vec2::new(x, p.y + 24.0 + mount_offset)
}

/// The held item's **live** `itemLocation` for the light arms (B470-2). C#
/// `AnimatePlayerAndGetItemFrame` (`Player.cs:43783-43798`) recomputes the
/// field every tick — `ItemCheck_ApplyUseStyle` while `itemAnimation > 0`,
/// `ItemCheck_ApplyHoldStyle` at rest — and `ItemCheck_EmitHeldItemLight`
/// (`:50429`) then reads it, so the light follows a swung torch/candle.
/// Every lit kind but 4952 is `useStyle = 1` (the generic swing arm,
/// `:51420-51567`); 4952's `useStyle = 14` arm is `:52070-52083`.
fn held_item_location(p: &Player, kind: u16, frame_w: f32) -> Vec2 {
    if p.frame_inputs.swing_active {
        if kind == 4952 {
            return fairy_queen_use_location(p);
        }
        if crate::item::use_style(kind) == 1 {
            return swing_item_location(p, kind, frame_w);
        }
    }
    rest_item_location(p, kind, frame_w)
}

/// `ItemCheck_ApplyUseStyle`'s useStyle-1 generic `itemLocation`
/// (`Player.cs:51420-51567`). The lit kinds' `Item_<id>` sprites are all
/// under the cascade's first 32 px height threshold (the torches, candles
/// and glowsticks are small icons), so it always takes its `10` row; the
/// light feed carries only the frame WIDTH, so pin that `<= 32` bound
/// (`swing_height_num`, `melee_swing.rs`). `anim`/`max` round the f32
/// seconds timers (`round(secs * 60)`, the `player_lights_b::anim_ticks`
/// convention) and `mountOffset` is the live `HeightOffsetHitboxCenter`.
fn swing_item_location(p: &Player, kind: u16, frame_w: f32) -> Vec2 {
    // `:51483`/`:51539` — the first height threshold is `> 32`.
    const LIT_FRAME_H_BOUND: f32 = 32.0;
    let anim = (p.frame_inputs.swing_anim * 60.0).round() as i32;
    let max = (p.frame_inputs.swing_anim_max * 60.0).round().max(1.0) as i32;
    let (loc, _) = crate::melee_swing::swing_item_placement(
        kind as i32,
        anim,
        max,
        p.facing,
        1.0,
        [p.x, p.y],
        p.width,
        p.height,
        frame_w,
        LIT_FRAME_H_BOUND,
        p.height_offset_hitbox_center(),
    );
    Vec2::new(loc[0], loc[1])
}

/// 4952's `ItemCheck_ApplyUseStyle` `useStyle = 14` arm
/// (`Player.cs:52070-52083`): `Center.X + 6·dir`,
/// `position.Y + 40 − 8 + mountOffset`, plus the headgear-row offset. The
/// at-rest holdStyle-6 anchor is [`rest_item_location`]
/// (`:51268-51270`).
fn fairy_queen_use_location(p: &Player) -> Vec2 {
    let dir = p.facing as f32;
    let headgear = crate::player::offsets_player_headgear_y(p.body_frame as usize);
    Vec2::new(
        p.x + p.width * 0.5 + 6.0 * dir,
        p.y + 40.0 - 8.0 + p.height_offset_hitbox_center() + headgear,
    )
}

/// `Player.ApplyItemPositionOffsetFromMount` (`Player.cs:52109-52266`): the
/// mount-54 (Scutlix) item nudge added to `pos` before every held-item light
/// (`:50435`). Only mount 54 writes a non-zero `zero`; the flags read the
/// held item's live `itemAnimation > 0` (`swing_active`) and its use/hold
/// style table. `Directions` is `(facing, 1)` (gravDir = 1 in the port);
/// `row` is the body row (`bodyFrame.Y / bodyFrame.Height`).
pub(crate) fn item_position_offset_from_mount(p: &Player, kind: u16) -> Vec2 {
    if !p.mount.is_active() || p.mount.kind() != 54 {
        return Vec2::ZERO;
    }
    let anim = p.frame_inputs.swing_active;
    let hold = crate::item::hold_style(kind) as i32;
    if !anim && hold <= 0 {
        return Vec2::ZERO;
    }
    let dir = p.facing as f32;
    let use_style = crate::item::use_style(kind) as i32;
    let fishing = crate::registry::get(kind).is_some_and(|d| d.fishing_pole != 0);
    let is_kite = matches!(
        kind,
        4367 | 4368 | 4369 | 4370 | 4371 | 4379 | 4610 | 4611 | 4612 | 4613 | 4648 | 4649
            | 4650 | 4651 | 4669 | 4670 | 4671 | 4674 | 4675 | 4676 | 4677 | 4681 | 4683 | 4684
    );
    let is_yoyo = matches!(
        kind,
        3262 | 3278 | 3279 | 3280 | 3281 | 3282 | 3283 | 3284 | 3285 | 3286 | 3287 | 3288
            | 3289 | 3290 | 3291 | 3292 | 3315 | 3316 | 3317 | 3389 | 5294
    );
    let row = p.body_frame as i32;
    let mut zero = Vec2::ZERO;
    let mut add = |v: Vec2| zero += Vec2::new(v.x * dir, v.y);
    if use_style == 2 {
        add(if anim {
            Vec2::new(7.0, -4.0)
        } else {
            Vec2::new(3.0, 2.0)
        });
    } else if fishing {
        add(Vec2::new(-2.0, 0.0));
    } else if use_style == 9 {
        add(if anim {
            Vec2::new(14.0, -10.0)
        } else {
            Vec2::new(3.0, 2.0)
        });
    } else if use_style == 11 {
        add(if anim {
            Vec2::new(4.0, 0.0)
        } else {
            Vec2::new(1.0, 0.0)
        });
    } else if use_style == 8 {
        add(Vec2::new(6.0, 0.0));
    } else if use_style == 14 {
        add(if anim {
            Vec2::new(-6.0, 6.0)
        } else {
            Vec2::new(-10.0, 10.0)
        });
    } else if is_kite {
        add(Vec2::new(4.0, -4.0));
    } else if hold == 5 {
        add(Vec2::new(6.0, 0.0));
    } else if hold == 1 && !anim {
        add(Vec2::new(1.0, 4.0));
    } else if hold == 2 {
        if anim && kind == 186 {
            add(Vec2::new(-4.0, 0.0));
        } else {
            add(Vec2::new(6.0, 0.0));
        }
    } else if is_yoyo {
        match row {
            2 => add(Vec2::new(10.0, -10.0)),
            3 => add(Vec2::new(8.0, 0.0)),
            4 => add(Vec2::new(2.0, 2.0)),
            _ => {}
        }
    } else if kind == 3542 {
        match row {
            2 => add(Vec2::new(-10.0, 0.0)),
            3 | 4 => add(Vec2::new(10.0, 0.0)),
            _ => {}
        }
    } else if use_style == 5 {
        add(Vec2::new(4.0, 0.0));
    } else {
        match row {
            1 => add(Vec2::new(1.0, -1.0)),
            2 => add(Vec2::new(4.0, 2.0)),
            3 => add(Vec2::new(2.0, 0.0)),
            _ => {}
        }
    }
    zero
}

/// `Utils.NextVector2Circular(halfWidth, halfHeight)` (`Utils.cs:1266-1269`,
/// the `NextVector2Unit() * (hw, hh) * NextFloat()` form used by the 4952
/// dust arm): one angle draw, then one radial draw.
fn next_vec_circular(rng: &mut tr_core::UnifiedRandom, hw: f32, hh: f32) -> Vec2 {
    let angle = rng.next_float() * std::f32::consts::TAU;
    Vec2::from_angle(angle) * Vec2::new(hw, hh) * rng.next_float()
}

/// Replay the `Main.rand` half of `Player.ItemCheck_EmitHeldItemLight`
/// (`Player.cs:50429-50889`) on the `UpdatePlayers` stream — the ItemCheck
/// tail (`Player.cs:43257-43260`, called from `world_sim/editing.rs`). The
/// AddLight half is [`held_item_lights`] (RNG-free). Every dust arm is gated
/// on `flag = stealth >= 1f` (`:50432`): the torch / 105+713 / 148 / 3117
/// arms draw `Next(maxValue)` (30/20/10, or 7 while `itemAnimation > 0`),
/// on a 0 the full `Dust.NewDust` internals then `Next(3)`; 3542 runs four
/// `NewDust(242)` + `Next(2)` → `RandomVector2(-4,4)` + `NextFloat` +
/// `Next(2)`; 4952 draws `Next(40)` then `NextVector2Circular(4,4)` +
/// `NewDustPerfect(43)`. 5322 and the glowsticks draw nothing.
pub(crate) fn held_item_dust_draws(app: &mut crate::app::App) {
    use crate::app::RngKey::UpdatePlayers;
    use tr_core::particles::{Color, DUST_SENTINEL};

    let held = app.inventory[app.selected];
    let kind = if held.count > 0 { held.kind } else { 0 };
    if kind == 0 {
        return;
    }
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if p.just_dropped_an_item || !held_items_allowed(p) {
        return;
    }
    let pulley = p.pulley;
    let flag = p.stealth >= 1.0;
    let wet = p.wet;
    let dir = p.facing as f32;
    let swinging = p.frame_inputs.swing_active;
    let petting = p.petting.is_petting;
    let happy_fun = p.torch_god.happy_fun_torch_time;
    // Cosmetic only: the dust position feeds the `NewDust` screen cull; the
    // frame width itself does not change any RNG draw.
    let frame_w = crate::registry::get(kind).map_or(20, |d| d.width) as f32;
    let loc = held_item_location(p, kind, frame_w);
    let pos = item_position_offset_from_mount(p, kind);
    let (cx, cy) = p.center();
    let center = Vec2::new(cx, cy);
    let queen_anchor = p.rotated_relative_point(loc + Vec2::new(8.0 * dir, -10.0) + pos, 0);
    let torch = crate::entity_lights::TORCHES.contains(&kind);
    let water_torch = crate::entity_lights::WATER_TORCHES.contains(&kind);
    let torch_dust = if ((torch && !wet) || water_torch) && !pulley && !happy_fun {
        let style =
            biome_torch_hold_style(kind, p.using_biome_torches(), p.zones, p.y, &app.world);
        Some(crate::tile_draw_particles::torch_dust(
            torch_id_for_hold_style(style),
        ))
    } else {
        None
    };

    // `:50514-50568` — the torch family dust half.
    if let Some(dust_ty) = torch_dust {
        let max_value = if swinging { 7 } else { 30 };
        if flag && app.rngs.stream(UpdatePlayers).next_max(max_value) == 0 {
            let dust_pos = if dir < 0.0 {
                Vec2::new(loc.x - 16.0, loc.y - 14.0) + pos
            } else {
                Vec2::new(loc.x + 6.0, loc.y - 14.0) + pos
            };
            let idx = crate::player_dust::nd(
                app,
                dust_pos,
                4,
                4,
                dust_ty,
                0.0,
                0.0,
                100,
                Color::default(),
                1.0,
            );
            let roll = app.rngs.stream(UpdatePlayers).next_max(3);
            if idx != DUST_SENTINEL {
                let d = app.dust.slot_mut(idx);
                d.no_gravity = roll != 0;
                d.velocity *= 0.3;
                d.velocity.y -= 1.5;
                // `:50530`/`:50555` — RotatedRelativePoint on the dust position.
                if let Some(pl) = app.player.as_ref() {
                    d.position = pl.rotated_relative_point(d.position, 0);
                }
                // `:50531-50535`/`:50556-50560` — the Rainbow Torch
                // (`TorchID.Dust == 66`): disco colour, forced noGravity.
                if dust_ty == 66 {
                    d.color = Color::new(app.disco[0], app.disco[1], app.disco[2], 255);
                    d.no_gravity = true;
                }
            }
        }
    }

    // `:50570-50712` — the candle else-if chain's dust halves.
    if (kind == 105 || kind == 713) && !wet && !pulley {
        let max_value = if swinging { 7 } else { 20 };
        if flag && app.rngs.stream(UpdatePlayers).next_max(max_value) == 0 {
            let dust_pos = Vec2::new(
                if dir < 0.0 { loc.x - 12.0 } else { loc.x + 4.0 },
                loc.y - 20.0,
            ) + pos;
            let idx = crate::player_dust::nd(
                app,
                dust_pos,
                4,
                4,
                6,
                0.0,
                0.0,
                100,
                Color::default(),
                1.0,
            );
            let roll = app.rngs.stream(UpdatePlayers).next_max(3);
            if idx != DUST_SENTINEL {
                let d = app.dust.slot_mut(idx);
                d.no_gravity = roll != 0;
                d.velocity *= 0.3;
                d.velocity.y -= 1.5;
                // `:50588`/`:50608` — RotatedRelativePoint on the dust position.
                if let Some(pl) = app.player.as_ref() {
                    d.position = pl.rotated_relative_point(d.position, 0);
                }
            }
        }
    } else if kind == 148 && !pulley {
        let max_value = if swinging { 7 } else { 10 };
        if flag && app.rngs.stream(UpdatePlayers).next_max(max_value) == 0 {
            let dust_pos = Vec2::new(
                if dir < 0.0 { loc.x - 12.0 } else { loc.x + 4.0 },
                loc.y - 20.0,
            ) + pos;
            let idx = crate::player_dust::nd(
                app,
                dust_pos,
                4,
                4,
                172,
                0.0,
                0.0,
                100,
                Color::default(),
                1.0,
            );
            let roll = app.rngs.stream(UpdatePlayers).next_max(3);
            if idx != DUST_SENTINEL {
                let d = app.dust.slot_mut(idx);
                d.no_gravity = roll != 0;
                d.velocity *= 0.3;
                d.velocity.y -= 1.5;
                // `:50636`/`:50656` — RotatedRelativePoint on the dust position.
                if let Some(pl) = app.player.as_ref() {
                    d.position = pl.rotated_relative_point(d.position, 0);
                }
            }
        }
    } else if kind == 3117 && !wet && !pulley {
        let max_value = if swinging { 7 } else { 10 };
        if flag && app.rngs.stream(UpdatePlayers).next_max(max_value) == 0 {
            let x = loc.x - dir * 4.0; // `:50668` itemLocation.X -= direction * 4
            let dust_pos = Vec2::new(
                if dir < 0.0 { x - 10.0 } else { x + 6.0 },
                loc.y - 20.0,
            );
            let idx = crate::player_dust::nd(
                app,
                dust_pos,
                4,
                4,
                242,
                0.0,
                0.0,
                100,
                Color::default(),
                1.0,
            );
            let roll = app.rngs.stream(UpdatePlayers).next_max(3);
            if idx != DUST_SENTINEL {
                let d = app.dust.slot_mut(idx);
                d.no_gravity = roll != 0;
                d.velocity *= 0.3;
                d.velocity.y -= 1.5;
                // `:50685`/`:50704` — RotatedRelativePoint on the dust position.
                if let Some(pl) = app.player.as_ref() {
                    d.position = pl.rotated_relative_point(d.position, 0);
                }
            }
        }
    }

    // `:50847-50868` — the Shellphone 3542 beacon's four-dust loop. The C#
    // gate is `(type == 3542 && handPosition.HasValue) & flag`; the port's
    // `HandPosition` folds to present.
    if kind == 3542 && flag {
        // `:50849` — `vector3 = handPosition.Value - velocity`; `handPosition`
        // is `HandPosition` (`:50433`), the port's `Player::hand_position`.
        let (hand, vel) = app
            .player
            .as_ref()
            .map_or((Vec2::ZERO, Vec2::ZERO), |pl| {
                (pl.hand_position(), Vec2::new(pl.vx, pl.vy))
            });
        let vector3 = hand - vel;
        for _ in 0..4 {
            let idx = crate::player_dust::nd(
                app,
                center,
                0,
                0,
                242,
                dir * 2.0,
                0.0,
                150,
                Color::default(),
                1.3,
            );
            // `:50853-50857` — NewDust's result is overwritten: position =
            // hand - velocity, velocity zeroed then re-given the player
            // velocity, noGravity, fadeIn 1.
            if idx != DUST_SENTINEL {
                let d = app.dust.slot_mut(idx);
                d.position = vector3;
                d.velocity = Vec2::ZERO;
                d.no_gravity = true;
                d.fade_in = 1.0;
                d.velocity += vel;
            }
            if app.rngs.stream(UpdatePlayers).next_max(2) == 0 {
                let rng = app.rngs.stream(UpdatePlayers);
                // `:50858` — `Utils.RandomVector2(Main.rand, -4f, 4f)`: X then Y.
                let jitter = Vec2::new(
                    8.0 * rng.next_float() - 4.0,
                    8.0 * rng.next_float() - 4.0,
                );
                let scale_inc = rng.next_float(); // `:50859` scale += NextFloat()
                let nested = rng.next_max(2); // `:50860` nested Next(2)
                if idx != DUST_SENTINEL {
                    let d = app.dust.slot_mut(idx);
                    d.position += jitter;
                    d.scale += scale_inc;
                    if nested == 0 {
                        d.custom_player = true;
                    }
                }
            }
        }
    }

    // `:50869-50888` — the Fairy Queen's magic item 4952 dust half.
    if kind == 4952 && !petting && !pulley && flag && app.rngs.stream(UpdatePlayers).next_max(40) == 0 {
        let vector5 = next_vec_circular(app.rngs.stream(UpdatePlayers), 4.0, 4.0);
        let ctx = app.spawn_ctx();
        let idx = app.dust.new_dust_perfect(
            app.rngs.stream(UpdatePlayers),
            &ctx,
            &app.world,
            queen_anchor + vector5,
            43,
            Some(Vec2::ZERO),
            254,
            Color::new(255, 255, 0, 255),
            0.3,
        );
        if idx != DUST_SENTINEL {
            let d = app.dust.slot_mut(idx);
            d.fade_in = 0.3;
            d.no_light_emittance = true;
            if vector5 != Vec2::ZERO {
                d.velocity = (d.position - queen_anchor).normalize_or_zero() * 0.2;
            }
        }
    }
}

/// A07-0210 / `Player.cs:51153-51158` — `ItemCheck_ApplyHoldStyle`'s Lawn
/// Mower (4049) stealth dust: at rest (`itemAnimation == 0`, the caller's
/// gate), `holdStyle == 1 && !pulley`, behind `CanVisuallyHoldItem`, with
/// `stealth >= 1f`: `Main.rand.Next(4) == 0` spawns dust 31 at
/// `Center + (direction * 23, gravDir * 6f)` with alpha 127 and scale 0.7,
/// then `noGravity = true` and velocity `NextVector2Circular(1, 1) + (0, -1)`.
/// The two `NextVector2Circular` floats are drawn even if the pool refuses the
/// slot (the C# writes `Main.dust[6000]` / evaluates the RHS unconditionally).
pub(crate) fn lawn_mower_stealth_dust(app: &mut crate::app::App) {
    use crate::app::RngKey::UpdatePlayers;
    use tr_core::particles::{Color, DUST_SENTINEL};

    let held = app.inventory[app.selected];
    if held.count == 0 || held.kind != 4049 {
        return;
    }
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if p.pulley || p.stealth < 1.0 {
        return;
    }
    // `CanVisuallyHoldItem` (`Player.cs:50893-50896`): the only holdStyle-1
    // refusal is the mount gate (`DontHoldItems`: 55/56/61).
    if p.mount.is_active() && matches!(p.mount.kind(), 55 | 56 | 61) {
        return;
    }
    let dir = p.facing as f32;
    let grav = p.grav_dir;
    let (cx, cy) = p.center();
    let pos = Vec2::new(cx, cy) + Vec2::new(dir * 23.0, grav * 6.0);
    if app.rngs.stream(UpdatePlayers).next_max(4) != 0 {
        return;
    }
    let ctx = app.spawn_ctx();
    let idx = app.dust.new_dust_perfect(
        app.rngs.stream(UpdatePlayers),
        &ctx,
        &app.world,
        pos,
        31,
        Some(Vec2::ZERO),
        127,
        Color::default(),
        0.7,
    );
    let vel = next_vec_circular(app.rngs.stream(UpdatePlayers), 1.0, 1.0) + Vec2::new(0.0, -1.0);
    if idx != DUST_SENTINEL {
        let d = app.dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity = vel;
    }
}

/// The `AddLight(Vector2, …)` overload's tile form (`Lighting.cs:139-142`):
/// `(int)(v / 16f)` per axis — truncate the quotient, not the pixel.
fn light_tile(v: Vec2) -> (i32, i32) {
    ((v.x / TILE_PX) as i32, (v.y / TILE_PX) as i32)
}

/// The buff-arm lights of `Player.UpdateBuffs` (`Player.cs:10068-10541`),
/// in slot order like the C#'s `for j` scan. Returns the (tile x, tile y,
/// rgb) triples the arms add this tick.
///
/// * Shine 11 (`:10070`): `(int)(position.X + (float)(width / 2)) / 16` —
///   SKIPPED here: S1-E-7a's `entity_lights::shine_light` is the live
///   feed (same anchor form); emitting twice would double-feed.
/// * Inferno 116 (`:10290`) / Ice Barrier 62 (`:10541`):
///   `(int)(Center.X / 16f)` — truncate the quotient.
/// * Electrified 144 (`:10391`): `(int)Center.X / 16` — truncate first.
/// * Ice Barrier's half-life gate (`:10539`): `statLife <= statLifeMax2 *
///   0.5` — the buff-modified EFFECTIVE cap (`stat_life_max2`, the stat
///   `buff_effects_boosters.rs` reads; Lifeforce raises it above `max_hp`),
///   not the base `max_hp`.
pub(crate) fn player_buff_lights(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let pos = Vec2::new(p.x, p.y);
    for j in 0..p.buffs.buff_type.len() {
        let bt = p.buffs.buff_type[j];
        // `:9942-9948` skips `buffType <= 0 || buffTime <= 0` BEFORE the
        // decrement, so a slot that ticks 1 -> 0 still runs its arm
        // (`:10290`/`:10391`/`:10541`); the post-tick slot holds
        // `buff_time == 0`, which is live here (`< 0` never occurs).
        if bt == 0 || p.buffs.buff_time[j] < 0 {
            continue;
        }
        match bt {
            // `:10068-10071` — Shine. The LIVE feed is S1-E-7a's
            // `entity_lights::shine_light` (draw.rs feeds it before this
            // family); emitting it here too would double-feed the same
            // `EntityLights` pair. Skipped in the feed path only — the
            // module's own witness tests still pin the C# int-division
            // anchor form (`width / 2` = 20 → 10, height 42 → 21).
            11 => {}
            _ => {
                if let Some(light) = buff_light_at(p, bt, pos) {
                    out.push(light);
                }
            }
        }
    }
    // `Player.Update`'s expired-buff sweep (`:25791-25797`) removes the
    // 1 -> 0 slot after `UpdateBuffs` ran the arm; this feed reads the
    // post-step state, so the pre-purge snapshot (`held_before_purge`,
    // `player.rs::snapshot_held_buffs`, `Player::holding`) is the only
    // record of the expiry tick. Emit its light when no live slot already
    // did (the sweep's `DelBuff` left it out of `buff_type`).
    for bt in [116i32, 144, 62] {
        if p.buffs
            .buff_type
            .iter()
            .zip(p.buffs.buff_time.iter())
            .any(|(&t, &time)| t == bt && time >= 0)
        {
            continue;
        }
        if !p.holding(bt) {
            continue;
        }
        if let Some(light) = buff_light_at(p, bt, pos) {
            out.push(light);
        }
    }
    out
}

/// One `UpdateBuffs` light arm (`Player.cs:10290` Inferno 116, `:10391`
/// Electrified 144, `:10541` Ice Barrier 62 with its `:10539` half-life
/// gate). `pos` is `position`; the anchors are the C#'s `Center` forms.
fn buff_light_at(p: &Player, bt: i32, pos: Vec2) -> Option<(i32, i32, [f32; 3])> {
    match bt {
        // `:10287-10290` — Inferno (the RGB matches
        // `buff_effects.rs::DebuffEffects.inferno_light`).
        116 => Some((
            tile_x(pos, p.width, XAnchor::Center),
            tile_y(pos, p.height, XAnchor::Center),
            [0.65, 0.4, 0.1],
        )),
        // `:10388-10391` — Electrified.
        144 => Some((
            tile_x(pos, p.width, XAnchor::CenterTruncated),
            tile_y(pos, p.height, XAnchor::CenterTruncated),
            [0.3, 0.8, 1.1],
        )),
        // `:10537-10541` — Ice Barrier, only at half life or below.
        62 if p.hp as f64 <= p.stat_life_max2 as f64 * 0.5 => Some((
            tile_x(pos, p.width, XAnchor::Center),
            tile_y(pos, p.height, XAnchor::Center),
            [0.1, 0.2, 0.45],
        )),
        _ => None,
    }
}

/// The Jellyfish Necklace family's accessory lights
/// (`Player.UpdateEquips`, `Player.cs:15325-15363`): one light per worn
/// kind, `(int)Center.X / 16` (truncate first), dry/wet colour pairs.
/// The C# reaches `ApplyEquipFunctional` through the **slot-3..10**
/// accessory loop (`:13029-13035`), gated per slot by
/// `IsItemSlotUnlockedAndUsable(m)`: slot 8 needs the Demon Heart's
/// `extraAccessory` plus expert mode, slot 9 needs master mode
/// (`buffs.master_mode`, the `Main.masterMode` mirror —
/// `player.rs::is_item_slot_unlocked_and_usable`). The port's `equipped`
/// array is the same
/// `Player.armor` slot order (`world_sim/player.rs:541-543`), so the walk
/// reads `equipped[3..10]` — armor slots 0..2 and the vanity rows never
/// light.
pub(crate) fn player_accessory_lights(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let pos = Vec2::new(p.x, p.y);
    let x = tile_x(pos, p.width, XAnchor::CenterTruncated);
    let y = tile_y(pos, p.height, XAnchor::CenterTruncated);
    for (i, &kind) in p.equipped[3..10].iter().enumerate() {
        // `:13031` — `IsItemSlotUnlockedAndUsable(m)`; the port does NOT
        // fold this true (slot 8 is Demon-Heart/expert-gated, slot 9 is
        // master-mode-gated — `player.rs::is_item_slot_unlocked_and_usable`).
        if !p.is_item_slot_unlocked_and_usable(3 + i) {
            continue;
        }
        let rgb = match kind {
            // `:15325-15335` — the Jellyfish Necklace.
            1303 => {
                if p.wet {
                    [1.8, 0.4, 1.2]
                } else {
                    [0.225, 0.05, 0.15]
                }
            }
            // `:15336-15348` — the Jellyfish Diving Gear (same colours).
            1860 => {
                if p.wet {
                    [1.8, 0.4, 1.2]
                } else {
                    [0.225, 0.05, 0.15]
                }
            }
            // `:15349-15363` — the Arctic Diving Gear (the blue pair).
            1861 => {
                if p.wet {
                    [0.4, 1.2, 1.8]
                } else {
                    [0.05, 0.15, 0.225]
                }
            }
            _ => continue,
        };
        out.push((x, y, rgb));
    }
    out
}

/// `ApplyEquipFunctional` case 5107 (`Player.cs:14650-14656`): the
/// Magiluminescence's two per-tick `Utils.PlotTileLine(..., 20f,
/// DelegateMethods.CastLightOpen)` casts with `DelegateMethods.v3_1 =
/// (0.9, 0.8, 0.5)` — `Center -> Center + velocity * 6f` and `Left -> Right`.
/// The C# switch sits outside the `!hideVisibleAccessory` gate; the slot walk
/// is the same `UpdateEquips` `m = 3..10` loop gated by
/// `IsItemSlotUnlockedAndUsable`. A zero-length line (`start == end`, a
/// stationary player) lights nothing in the C# (see
/// `projectile_ai_pets124.rs`'s `PlotTileLine` note), so it is skipped.
pub(crate) fn magiluminescence_lights(
    p: &Player,
    world: &tr_core::world::World,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let worn = p.equipped[3..10]
        .iter()
        .enumerate()
        .any(|(i, &kind)| kind == 5107 && p.is_item_slot_unlocked_and_usable(3 + i));
    if !worn {
        return out;
    }
    let env = crate::tile_lights::CastLightEnv {
        rgb: [0.9, 0.8, 0.5],
        origin: Vec2::ZERO,
        range: 0.0,
    };
    let (cx, cy) = p.center();
    let lines = [
        ((cx, cy), (cx + p.vx * 6.0, cy + p.vy * 6.0)),
        ((p.x, cy), (p.x + p.width, cy)),
    ];
    for (start, end) in lines {
        if start == end {
            continue;
        }
        crate::storm_lightning::plot_tile_line(
            (start.0 as f64, start.1 as f64),
            (end.0 as f64, end.1 as f64),
            20.0,
            &mut |tx, ty| crate::tile_lights::cast_light_open(world, tx, ty, &env, &mut out),
        );
    }
    out
}

/// `Player.ItemCheck_EmitHeldItemLight` (`Player.cs:50429-50889`): the
/// held item's light contributions this tick, in the C#'s arm order.
///
/// `kind` is the selected item (0/empty = no light), `frame_w` its atlas
/// frame width (`heldItemFrame.Width`, the live anchor's X base). This is
/// the AddLight half only (RNG-free); the dust/RNG half is
/// [`held_item_dust_draws`].
/// `RotatedRelativePoint` (`Player.cs:4212-4239`) rides the player's own
/// ported method, so the sleeping/grav/mount folds match the draw.
pub(crate) fn held_item_lights(
    p: &Player,
    kind: u16,
    frame_w: f32,
    zones: Zones,
    world: &tr_core::world::World,
    params: &LightParams,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    if kind == 0 || !held_items_allowed(p) || p.just_dropped_an_item || p.pulley {
        // Every arm below gates on `!this.pulley` (`:50436` etc.); the
        // one exception (4952) gates on it too (`:50869`).
        return out;
    }
    let dir = p.facing as f32;
    let loc = held_item_location(p, kind, frame_w);
    // `pos` — `ApplyItemPositionOffsetFromMount` (`:50435`): the mount-54
    // table (zero on every other mount).
    let pos = item_position_offset_from_mount(p, kind);
    // `:50814-50828` — Fairy Glowstick 4776: `Utils.FloodFillTile(point, 4.5f,
    // DelegateMethods.SpreadLightOpen_StopForSolids)` (origin `v2_1 = point`,
    // colour `v3_1 = rgb`) before the centre `AddLight(pos16, rgb)`. Runs
    // before `emit` is created so it can push straight into `out`; the
    // 4776 arm below emits the centre line.
    if kind == 4776 {
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        let rgb = [0.9, 0.35, 1.0];
        let anchor = p.rotated_relative_point(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            0,
        );
        // `:50823` — `pos16.ToTileCoordinates()` (`Utils.cs:1893`) is
        // `(int)vec.X >> 4`, flooring negatives, unlike the truncating
        // `(int)(v / 16f)` of the `Lighting.AddLight(Vector2, …)` overload
        // (`light_tile`, kept for the centre `AddLight` at `:50827`).
        let (px, py) = ((anchor.x as i32) >> 4, (anchor.y as i32) >> 4);
        let env = crate::tile_lights::CastLightEnv {
            rgb,
            origin: Vec2::new(px as f32, py as f32),
            range: 4.5,
        };
        crate::tile_lights::flood_fill_light_open_stop(world, px, py, &env, &mut out);
    }
    let mut emit = |v: Vec2, rgb: [f32; 3]| {
        let (x, y) = light_tile(p.rotated_relative_point(v, 0));
        out.push((x, y, rgb));
    };

    // `:50436-50569` — the torch family: `(Torches[type] && !wet) ||
    // WaterTorches[type]`, `!pulley && !happyFunTorchTime` (W4-f33: the
    // event flag now exists — during the Torch God event the held torch
    // emits no light, the favor burn).
    let torch = crate::entity_lights::TORCHES.contains(&kind);
    let water_torch = crate::entity_lights::WATER_TORCHES.contains(&kind);
    if ((torch && !p.wet) || water_torch) && !p.torch_god.happy_fun_torch_time {
        let style = biome_torch_hold_style(kind, p.using_biome_torches(), zones, p.y, world);
        let id = torch_id_for_hold_style(style);
        let rgb = tr_core::tile_light::torch_color(id, params);
        // `:50537` / `:50562` — the light rides `velocity` (the dust
        // anchor does not); ±12 off the item location, -14 up.
        let off = if dir < 0.0 { -12.0 } else { 12.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0 + p.vy) + pos,
            rgb,
        );
    }

    // `:50570-50726` — the candle else-if chain.
    if (kind == 105 || kind == 713) && !p.wet {
        // `:50590` / `:50610` — the plain candles: -16/+6, (1, .95, .8).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [1.0, 0.95, 0.8],
        );
    } else if kind == 148 {
        // `:50638` / `:50658` — the Water Candle: (0, .5, 1).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [0.0, 0.5, 1.0],
        );
    } else if kind == 3117 && !p.wet {
        // `:50666-50712` — the Peace Candle nudges the location itself
        // (`:50668` `itemLocation.X -= direction * 4`); the light rides
        // `velocity.X` (`:50687` / `:50706`) but NOT the mount `+ pos`.
        let loc = Vec2::new(loc.x - dir * 4.0, loc.y);
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0),
            [0.9, 0.1, 0.75],
        );
    } else if kind == 5322 && !p.wet {
        // `:50713-50726` — the Shadow Candle: (.2, .3, .32); rides
        // `velocity.X`, no mount `+ pos` (`:50720` / `:50724`).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0),
            [0.2, 0.3, 0.32],
        );
    }

    // `:50727-50813` — the glowstick `if`s (not else-if: each is its own
    // statement, but the kinds are disjoint so only one fires).
    if kind == 282 {
        // `:50736` / `:50745` — the Glowstick: (.7, 1, .8).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [0.7, 1.0, 0.8],
        );
    }
    if kind == 3002 {
        // `:50750-50752` / `:50757` / `:50763` — the Spelunker Glowstick:
        // (1.05, .95, .55). The `spelunkerTimer` half (`:50765-50770`)
        // is the ore-spot helper, NOT a light: it is wired in
        // `world_sim/editing.rs::update_editing` (the ItemCheck held-item
        // path calls `ProjectilePool::held_spelunker_tick` ->
        // `SpelunkerProjectileHelper::held_3002_tick` on the UpdatePlayers
        // stream), so this arm emits only the light.
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [1.05, 0.95, 0.55],
        );
    }
    if kind == 286 {
        // `:50781` / `:50790` — the Sticky Glowstick: (.7, .8, 1).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [0.7, 0.8, 1.0],
        );
    }
    if kind == 3112 {
        // `:50802` / `:50811` — the Bouncy Glowstick: (1, .6, .85).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [1.0, 0.6, 0.85],
        );
    }
    if kind == 4776 {
        // `:50814-50828` — the Fairy Glowstick: (.9, .35, 1). The
        // `FloodFillTile` spread (`:50826`) ran above; this is the
        // `AddLight(pos16, rgb)` line (`:50827`).
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [0.9, 0.35, 1.0],
        );
    }
    if kind == 5643 {
        // `:50829-50846` — the Rainbow Glowstick: `Main.DiscoR/G/B / 255`.
        let off = if dir < 0.0 { -16.0 } else { 6.0 };
        emit(
            Vec2::new(loc.x + off + p.vx, loc.y - 14.0) + pos,
            [
                params.disco[0] as f32 / 255.0,
                params.disco[1] as f32 / 255.0,
                params.disco[2] as f32 / 255.0,
            ],
        );
    }
    // `:50847-50868` — 3542 (the Shellphone's beacon) is dust-only
    // (four `Dust.NewDust` draws, no `AddLight`) — its RNG half lives in
    // [`held_item_dust_draws`].
    if kind == 4952 && !p.petting.is_petting {
        // `:50869-50876` — the Fairy Queen's magic item: the light rides
        // `itemLocation + (8·dir, -10·gravDir)` (gravDir = 1 in the port)
        // on top of the live anchor (`held_item_location` — the
        // holdStyle-6 rest arm or the useStyle-14 use arm),
        // colour (1, .7, .8) × 1.3. W4-g10 FINAL: the `petting.isPetting`
        // gate is LIVE (`:50869` refuses while petting); the `Next(40)`
        // dust half is in [`held_item_dust_draws`].
        let v = loc + Vec2::new(8.0 * dir, -10.0) + pos;
        emit(v, [1.0 * 1.3, 0.7 * 1.3, 0.8 * 1.3]);
    }
    out
}

/// The frame feed's whole player family: buff lights + accessory lights +
/// the held-item lights, in that order. The C# runs the buff scan inside
/// `UpdateBuffs` (`:25747`), the accessory walk inside `UpdateEquips`
/// (`:25814`) and the held light inside `ItemCheck` — all before the draw;
/// the port collects them after the step like the item/NPC feeds. No arm
/// draws RNG, so the placement cannot move any stream.
pub(crate) fn player_lights(
    p: &Player,
    held_kind: u16,
    held_frame_w: f32,
    zones: Zones,
    world: &tr_core::world::World,
    params: &LightParams,
    player_name: &str,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = player_buff_lights(p);
    out.extend(player_accessory_lights(p));
    if p.set_forbidden {
        // `ArmorSetBonuses.Forbidden` (`ArmorSetBonuses.cs:65`):
        // `Lighting.AddLight(player.Center, 0.8f, 0.7f, 0.2f)` — the Vector2
        // overload truncates `(int)(Center.X / 16f)` per axis (`Lighting.cs:144-147`).
        let (cx, cy) = p.center();
        out.push(((cx / 16.0) as i32, (cy / 16.0) as i32, [0.8, 0.7, 0.2]));
    }
    // `ApplyEquipFunctional` case 5107 (`Player.cs:14650-14656`): the
    // Magiluminescence's two `CastLightOpen` tile-line casts.
    out.extend(magiluminescence_lights(p, world));
    out.extend(held_item_lights(p, held_kind, held_frame_w, zones, world, params));
    out.extend(mount_light(p, world, player_name));
    out.extend(golf_cart_lights(p, world));
    out.extend(mount_aim_lights(p));
    if let Some((x, y, rgb)) = p.hover_light {
        // `Mount.Hover`'s type 7 tile light (`Mount.cs:3516-3531`), written by
        // the live `player.rs` hover branch (`flight_section_with_world`).
        out.push((x, y, rgb));
    }
    out
}

/// `Mount.UpdateFrame`'s `emitsLight` block (`Mount.cs:3662-3666`): the active
/// mount row's `lightColor` at the player's `Center` tile. Rows 8 (Drill),
/// 45 (Spooky Wood) and 49 (LavaShark) set it. RNG-free.
///
/// The per-type switch below it (`:3667-3673`) — case 61 (Pixie) — adds an
/// UNCONDITIONAL light the row's `emitsLight` does not cover:
/// `GetFairyQueenWeaponsColorFull(whoAmI, Center, 0.41f, 1f, 0.1f).ToVector3()
/// * 0.55f` (opacity 1, luminance the 0.5 default). `player_name` is the
/// local character's name (`Main.player[whoAmI].name`, `App.player_name`),
/// read by the helper's dev-name switch (`Projectile.cs:21704-21958`).
fn mount_light(
    p: &Player,
    world: &tr_core::world::World,
    player_name: &str,
) -> Option<(i32, i32, [f32; 3])> {
    if !p.mount.is_active() {
        return None;
    }
    let kind = p.mount.kind();
    let row = crate::mount::mount_data(kind)?;
    let (cx, cy) = p.center();
    // `Mount.cs:3664`/`:3671` -> `Center.ToTileCoordinates()`
    // (`Utils.cs:1891-1894`): `(int)v >> 4` per axis, NOT truncating
    // `(v / 16) as i32` — they differ for negative non-multiples of 16
    // (Center.Y = -5 -> C# -1, truncation 0).
    let (tx, ty) = ((cx as i32) >> 4, (cy as i32) >> 4);
    if row.emits_light {
        return Some((
            tx,
            ty,
            [row.light_color.0, row.light_color.1, row.light_color.2],
        ));
    }
    if kind == 14 {
        // `Mount.cs:4125-4128` — the Basilisk's deep-underground red light:
        // `if ((double)mountedPlayer.position.Y > Main.worldSurface * 16.0 +
        // 160.0) Lighting.AddLight(mountedPlayer.Center, 0.5f, 0.1f, 0.1f);`
        // The Vector2 overload truncates `(int)(Center.X / 16f)` per axis.
        if (p.y as f64) > world.world_surface * 16.0 + 160.0 {
            let bx = (cx / 16.0) as i32;
            let by = (cy / 16.0) as i32;
            return Some((bx, by, [0.5, 0.1, 0.1]));
        }
        return None;
    }
    if kind == 61 {
        // `:3669-3673` — the Pixie's fairy light: the weapon colour × 0.55.
        let c = crate::mount_dust::fairy_queen_weapons_color_full(
            player_name,
            true,
            Vec2::new(cx, cy),
            Vec2::new(cx, cy),
            0.41,
            1.0,
            0.1,
            1.0,
            0.5,
        );
        return Some((
            tx,
            ty,
            [
                c.r as f32 / 255.0 * 0.55,
                c.g as f32 / 255.0 * 0.55,
                c.b as f32 / 255.0 * 0.55,
            ],
        ));
    }
    None
}

/// `Mount.AimAbility`'s eye-glow / muzzle lights (`Mount.cs:5460-5481`
/// Scutlix, `:5515-5526` Santank): while `AbilityCharge > 0` the Scutlix
/// adds two red eye lights `(1 * charge, 0, 0)` at the `scutlixEyePositions`
/// anchors and the Santank adds two `(0.7, 0.4, 0.4)` lights at its muzzle.
/// The aim is live while `_aiming` (`:5403`, cleared by `ResetHeadPosition`
/// `:5353`) is set. RNG-free.
fn mount_aim_lights(p: &Player) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    if !p.mount.is_active() || !p.mount.aiming() {
        return out;
    }
    let charge = p.mount.ability_charge_ratio();
    if charge <= 0.0 {
        return out;
    }
    // `:5464-5465`/`:5519-5520` — the head anchor (`width / 2` is the C#
    // int division).
    let anchor = Vec2::new(p.x + (p.width as i32 / 2) as f32, p.y + p.height);
    let dir = p.facing;
    match p.mount.kind() {
        9 => {
            let Some(row) = crate::mount::mount_data(9) else {
                return out;
            };
            let fe = p.mount.frame_extra();
            // `:5466` — `(_frameExtra - 6) * 2`; guard the index for an
            // unarmed band (`frame_extra` is 6..=10 once AimAbility ran).
            if !(6..=10).contains(&fe) {
                return out;
            }
            let eyes = crate::mount::MountState::scutlix_eye_positions();
            let base = ((fe - 6) * 2) as usize;
            for i in 0..2 {
                let (ex, ey) = eyes[base + i];
                // `:5470-5478` — Y without yOffset; X mirrored by the facing
                // with ± xOffset.
                let x = if dir == -1 {
                    anchor.x - ex - row.x_offset as f32
                } else {
                    anchor.x + ex + row.x_offset as f32
                };
                let y = anchor.y + ey;
                // `:5479` — `(int)(X / 16f)` per axis, colour `(charge, 0, 0)`.
                out.push((
                    (x / TILE_PX) as i32,
                    (y / TILE_PX) as i32,
                    [charge, 0.0, 0.0],
                ));
            }
        }
        46 => {
            // `:5521-5525` — two `(0.7, 0.4, 0.4)` lights at the muzzle
            // `(anchor.X + width * direction, anchor.Y - 12)`.
            let x = anchor.x + (p.width as i32 * dir) as f32;
            let y = anchor.y - 12.0;
            for _ in 0..2 {
                out.push(((x / TILE_PX) as i32, (y / TILE_PX) as i32, [0.7, 0.4, 0.4]));
            }
        }
        _ => {}
    }
    out
}

/// `Mount.UpdateFrame_GolfCart` (`Mount.cs:4672`) — `EmitGolfCartlight`
/// (`:4693-4711`): while the Golf Cart (17) is active, five `PlotTileLine`
/// rays (8 px wide, 200 px long, angles `base + π/32 * (i - 2)` with base 0
/// facing right / π facing left) start at `Bottom + (direction * 40, -20)`
/// and cast `CastLightOpen_StopForSolids_ScaleWithDistance` with
/// `v3_1 = (0.7, 0.7, 0.7)`, origin `worldLocation.ToTileCoordinates()`
/// (`>> 4`) and `f_1 = 200 / 16 = 12.5`. Runs every tick (RNG-free).
pub(crate) fn golf_cart_lights(
    p: &Player,
    world: &tr_core::world::World,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    if !p.mount.is_active() || p.mount.kind() != 17 {
        return out;
    }
    let dir = p.facing;
    let bottom = Vec2::new(p.x + p.width * 0.5, p.y + p.height);
    let location = bottom + Vec2::new(dir as f32 * 40.0, -20.0); // `:4672`/`:4693`
    let base = if dir == -1 { std::f32::consts::PI } else { 0.0 }; // `:4695-4699`
    let num2 = std::f32::consts::PI / 32.0; // `:4700`
    let num3 = 5; // `:4701`
    let num4 = 200.0f32; // `:4702`
    let env = crate::tile_lights::CastLightEnv {
        rgb: [0.7, 0.7, 0.7], // `:4705` — v3_1
        // `:4703` — v2_1 = worldLocation.ToTileCoordinates().ToVector2() (`>> 4`).
        origin: Vec2::new(
            ((location.x as i32) >> 4) as f32,
            ((location.y as i32) >> 4) as f32,
        ),
        range: num4 / 16.0, // `:4704` — f_1
    };
    for i in 0..num3 {
        let angle = base + num2 * (i as f32 - (num3 / 2) as f32); // `:4708`
        let vector = Vec2::new(angle.cos(), angle.sin());
        let end = location + vector * num4;
        crate::storm_lightning::plot_tile_line(
            (location.x as f64, location.y as f64),
            (end.x as f64, end.y as f64),
            8.0, // `:4709`
            &mut |tx, ty| {
                crate::tile_lights::cast_light_open_stop_scale(world, tx, ty, &env, &mut out)
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::world::World;

    fn player() -> Player {
        Player::spawn(&World::new("t".into(), 64, 800))
    }

    fn params() -> LightParams {
        LightParams {
            sky: [1.0; 3],
            hell_glow: 0.55,
            mouse_text_color: 255,
            demon_torch: 0.0,
            disco: [0, 0, 0],
            master_color: 1.0,
            global_time: 0.0,
            time_for_visuals: 0.0,
            time: 0.0,
            day_time: true,
            raining: false,
            shimmer_darken: 0.0,
            shimmer_alpha: 0.0,
            sundial_cooldown: 0,
            moondial_cooldown: 0,
            cage_mode: [[0u8; tr_core::tile_light::CAGE_FRAMES]; 3],
            rng_seed: 0,
            draw_invisible_walls: false,
            water_style: 0,
            air_light_decay: 1.0,
            solid_light_decay: 1.0,
            night_vision: false,
            blind: false,
            blackout: false,
            headcovered: false,
            net_mode: 0,
            my_player: 0,
        }
    }

    fn zones() -> Zones {
        Zones {
            snow: false,
            desert: false,
            corrupt: false,
            crimson: false,
            hallow: false,
            jungle: false,
            glowshroom: false,
            graveyard: false,
            dungeon: false,
            temple: false,
            shimmer: false,
            underground_desert: false,
            ..Default::default()
        }
    }

    #[test]
    fn shine_is_skipped_here_and_agrees_with_the_live_feed() {
        // `:10070` — `(int)(position.X + (float)(width / 2)) / 16`: the
        // int division makes width 20 fold to 10. At (160, 176):
        // x = (160+10)/16 = 10, y = (176+21)/16 = 12. The LIVE feed is
        // S1-E-7a's `entity_lights::shine_light` — this family skips
        // buff 11 so the pair never double-feeds; pin both the skip and
        // the agreement with the live feed's anchor.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.buffs.buff_type[0] = 11;
        p.buffs.buff_time[0] = 600;
        assert!(player_buff_lights(&p).is_empty(), "no double-feed");
        assert_eq!(
            crate::entity_lights::shine_light(&p),
            Some((10, 12, [0.8, 0.95, 1.0]))
        );
    }

    #[test]
    fn shine_negative_position_truncates_then_divides() {
        // The int form truncates the pixel sum BEFORE dividing: at
        // x = -30: (-30+10) = -20, -20/16 = -1. The live S1-E-7a feed
        // owns the emission; pin its negative tile (this family skips).
        let mut p = player();
        p.x = -30.0;
        p.y = -30.0;
        p.buffs.buff_type[0] = 11;
        p.buffs.buff_time[0] = 600;
        assert!(player_buff_lights(&p).is_empty(), "no double-feed");
        let (x, y, _) = crate::entity_lights::shine_light(&p).expect("Shine emits");
        // x: (-30 + 10) = -20 -> -20/16 = -1; y: (-30 + 21) = -9 -> 0.
        assert_eq!(x, -1);
        assert_eq!(y, 0);
    }

    #[test]
    fn inferno_and_electrified_use_their_own_anchor_forms() {
        // Inferno `:10290` truncates the quotient; Electrified `:10391`
        // truncates the pixel first. At a fractional centre they differ.
        let mut p = player();
        p.x = 150.5; // centre x = 160.5
        p.y = 176.0; // centre y = 197
        p.buffs.buff_type[0] = 116;
        p.buffs.buff_time[0] = 600;
        p.buffs.buff_type[1] = 144;
        p.buffs.buff_time[1] = 600;
        let lights = player_buff_lights(&p);
        assert_eq!(lights.len(), 2);
        // Both land on tile 10 here (160.5/16 = 10.03 -> 10; 160/16 = 10).
        assert_eq!(lights[0], (10, 12, [0.65, 0.4, 0.1]));
        assert_eq!(lights[1], (10, 12, [0.3, 0.8, 1.1]));
        // Both forms truncate toward zero, so they agree on every
        // integer-plus-fraction input ((int)(x/16) == (int)x/16 for all
        // x — the fractional part can never cross a 16-px boundary).
        // The port keeps each arm's own C# form anyway; pin the tiles.
        p.x = 5.9; // centre x = 15.9
        let lights = player_buff_lights(&p);
        // Inferno: (int)(15.9/16) = 0; Electrified: (int)15.9/16 = 15/16 = 0.
        assert_eq!(lights[0].0, 0);
        assert_eq!(lights[1].0, 0);
    }

    #[test]
    fn ice_barrier_only_lights_at_half_life() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.buffs.buff_type[0] = 62;
        p.buffs.buff_time[0] = 600;
        p.max_hp = 200;
        p.stat_life_max2 = 200; // the effective cap the gate reads (`:10539`)
        p.hp = 150; // above half — the C# would DelBuff; no light.
        assert!(player_buff_lights(&p).is_empty());
        p.hp = 100; // exactly half — `<=` gates it on.
        let lights = player_buff_lights(&p);
        assert_eq!(lights, vec![(10, 12, [0.1, 0.2, 0.45])]);
        // Lifeforce raises the effective cap above `max_hp` (`stat_life_max2`
        // 240 vs `max_hp` 200): hp 110 is above half of `max_hp` but inside
        // half of the effective cap, so the gate opens — the old `max_hp`
        // form refused it.
        p.stat_life_max2 = 240;
        p.hp = 110;
        assert_eq!(player_buff_lights(&p).len(), 1);
    }

    #[test]
    fn the_pixie_mount_emits_its_frame_light() {
        // `Mount.cs:3662-3673` — the rows that set `emitsLight` keep their
        // `lightColor`; the Pixie (61) adds the fairy light even though its
        // row's `emitsLight` is false. Mounts with neither stay dark.
        let mut p = player();
        let w = World::new("t".into(), 64, 800);
        p.x = 160.0;
        p.y = 176.0;
        assert!(mount_light(&p, &w, "Player").is_none(), "no mount → no light");
        // Production `Player::set_mount` applies the bottom-anchored hitbox
        // resize (`Mount.cs:6317-6350`) BEFORE `UpdateFrame` reads Center:
        // Pixie 8x14 -> Center (170, 211) -> tile (10, 13).
        p.set_mount(61, false);
        let light = mount_light(&p, &w, "Player").expect("the Pixie lights");
        assert_eq!((light.0, light.1), (10, 13), "the Center tile after the 8x14 resize");
        assert!(light.2.iter().all(|c| *c > 0.0 && *c <= 0.55));
        // A row without `emitsLight` and not the Pixie stays dark.
        p.set_mount(52, false);
        assert!(mount_light(&p, &w, "Player").is_none());
        // The Drill (8) keeps its row colour: 42 + 16 = 58 high -> Center
        // (170, 189) -> tile (10, 11).
        p.set_mount(8, false);
        assert_eq!(mount_light(&p, &w, "Player"), Some((10, 11, [0.3, 0.3, 0.4])));
        // `Mount.cs:3664`/`:3671` -> `Center.ToTileCoordinates()`
        // (`Utils.cs:1891-1894`): `(int)v >> 4`. A negative non-multiple of
        // 16 floors on the high bits: Center (-15, -4) -> tile (-1, -1);
        // truncating `(v / 16) as i32` would have given (0, 0). The Drill's
        // resized box is 8 wide x 58 high (the Pixie's 8 width persists), so
        // position (-19, -33) gives Center (-19 + 4, -33 + 29) = (-15, -4).
        p.x = -19.0;
        p.y = -33.0;
        assert_eq!(mount_light(&p, &w, "Player"), Some((-1, -1, [0.3, 0.3, 0.4])));
        // `Mount.cs:4125-4128` — the Basilisk (14) deep-underground red light
        // is gated on `position.Y > worldSurface * 16 + 160`.
        let mut w = World::new("t".into(), 64, 800);
        w.world_surface = 100.0;
        p.set_mount(14, false);
        p.x = 160.0;
        p.y = 1760.0; // 1760 == 100 * 16 + 160 -> not below
        assert!(mount_light(&p, &w, "Player").is_none());
        p.y = 1761.0;
        assert_eq!(mount_light(&p, &w, "Player"), Some((10, 111, [0.5, 0.1, 0.1])));
    }

    /// c13999-c14002 — `Mount.cs:3672` passes `mountedPlayer.whoAmI`, so the
    /// light colour switches on the local character's name
    /// (`Projectile.cs:21704-21958`): the dev-name "Cenx" arm must be reachable.
    #[test]
    fn the_pixie_mount_light_reads_the_player_name() {
        let mut p = player();
        let w = World::new("t".into(), 64, 800);
        p.x = 160.0;
        p.y = 176.0;
        p.set_mount(61, false);
        let plain = mount_light(&p, &w, "Player").expect("the Pixie lights");
        let cenx = mount_light(&p, &w, "Cenx").expect("the Pixie lights");
        assert_eq!((cenx.0, cenx.1), (plain.0, plain.1));
        assert_ne!(cenx.2, plain.2, "the Cenx dev-name tint reaches the Pixie light");
    }

    /// c13997/c13998 — `Player.cs:50814-50828`: the held Fairy Glowstick 4776
    /// runs `Utils.FloodFillTile(point, 4.5f, SpreadLightOpen_StopForSolids)`
    /// before the centre `AddLight(pos16, rgb)`; the port emits the spread
    /// tiles plus the centre point into the same list.
    #[test]
    fn c13997_fairy_glowstick_4776_floods_open_tiles_and_keeps_the_centre() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.vx = 0.0;
        p.vy = 0.0;
        let mut w = World::new("t".into(), 64, 800);
        // `SpreadLightOpen_StopForSolids` (`DelegateMethods.cs:812`) refuses
        // an inactive solid-type tile and the default tile is inactive dirt
        // (type 0, `tileSolid[0] == true`), so open the area around the hand:
        // active non-solid tiles (type 4, torch) are what the 4776 flood
        // spreads through.
        for y in 0..24 {
            for x in 0..24 {
                let t = w.tile_mut(x, y).unwrap();
                t.kind = 4;
                t.flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let lights = held_item_lights(&p, 4776, 20.0, zones(), &w, &params());
        assert!(lights.len() > 1, "the radius-4.5 flood fills multiple tiles");
        assert!(lights.iter().all(|(_, _, c)| *c == [0.9, 0.35, 1.0]));
        // The first spread tile IS the origin tile (`FloodFillTile` plots the
        // start point first); the 4776 arm's `AddLight(pos16, rgb)` adds the
        // same tile a second time.
        let centre = (lights[0].0, lights[0].1);
        let centre_count = lights
            .iter()
            .filter(|(x, y, _)| (*x, *y) == centre)
            .count();
        assert_eq!(centre_count, 2, "the origin tile is flooded and AddLight-ed again");
    }

    #[test]
    fn the_golf_cart_headlight_casts_five_rays() {
        // `Mount.cs:4672`/`:4693-4711` — the every-tick `EmitGolfCartlight`.
        let w = World::new("t".into(), 64, 800);
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        assert!(golf_cart_lights(&p, &w).is_empty(), "no mount -> no light");
        p.mount.set_mount(17, false);
        let lights = golf_cart_lights(&p, &w);
        assert!(!lights.is_empty(), "the Golf Cart headlight lights open tiles");
        assert!(
            lights.iter().all(|(_, _, c)| c[0] >= 0.7 * 0.65 - 1e-6 && c[0] <= 0.7 + 1e-6
                && (c[0] - c[1]).abs() < 1e-6 && (c[0] - c[2]).abs() < 1e-6),
            "CastLightOpen_StopForSolids_ScaleWithDistance scales (0.7, 0.7, 0.7) by 0.65..1"
        );
        p.mount.set_mount(5, false); // Bee: no headlight
        assert!(golf_cart_lights(&p, &w).is_empty());
    }

    #[test]
    fn night_owl_emits_no_light() {
        // `:10072-10075` — NightOwl sets nightVision only.
        let mut p = player();
        p.buffs.buff_type[0] = 12;
        p.buffs.buff_time[0] = 600;
        assert!(player_buff_lights(&p).is_empty());
    }

    #[test]
    fn jellyfish_necklace_dry_and_wet_colours() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.equipped[3] = 1303;
        p.wet = false;
        let lights = player_accessory_lights(&p);
        // Centre (170, 197): (int)170/16 = 10, (int)197/16 = 12.
        assert_eq!(lights, vec![(10, 12, [0.225, 0.05, 0.15])]);
        p.wet = true;
        let lights = player_accessory_lights(&p);
        assert_eq!(lights, vec![(10, 12, [1.8, 0.4, 1.2])]);
        p.equipped[3] = 1861; // the arctic pair.
        let lights = player_accessory_lights(&p);
        assert_eq!(lights, vec![(10, 12, [0.4, 1.2, 1.8])]);
        p.wet = false;
        let lights = player_accessory_lights(&p);
        assert_eq!(lights, vec![(10, 12, [0.05, 0.15, 0.225])]);
    }

    #[test]
    fn only_the_accessory_slots_3_to_9_light() {
        // The C# reaches the arms through the slot-3..10 loop
        // (`:13029-13035`) gated by `IsItemSlotUnlockedAndUsable(m)` — a
        // necklace kind in an armor slot (0..2), a later row, or a locked
        // accessory slot 8/9 never lights.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.equipped[0] = 1303;
        p.equipped[10] = 1303;
        assert!(player_accessory_lights(&p).is_empty());
        // Slot 7 is always usable.
        p.equipped[7] = 1303;
        assert_eq!(player_accessory_lights(&p).len(), 1);
        // Slot 8 needs the Demon Heart + expert mode
        // (`player.rs::is_item_slot_unlocked_and_usable`).
        p.equipped[8] = 1303;
        assert_eq!(player_accessory_lights(&p).len(), 1);
        p.extra_accessory = true;
        p.buffs.expert_mode = true;
        assert_eq!(player_accessory_lights(&p).len(), 2);
        // Slot 9 needs master mode (`buffs.master_mode` mirrors
        // `Main.masterMode`; `player.rs::is_item_slot_unlocked_and_usable`):
        // locked in classic/expert, lit in master.
        p.equipped[9] = 1303;
        assert_eq!(player_accessory_lights(&p).len(), 2);
        p.buffs.master_mode = true;
        assert_eq!(player_accessory_lights(&p).len(), 3);
    }

    #[test]
    fn c13148_magiluminescence_casts_both_tile_lines() {
        // `Player.cs:14650-14656`: 5107 plots Center->Center+velocity*6 and
        // Left->Right (width 20) with v3_1 = (0.9, 0.8, 0.5) on open tiles.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.vx = 0.0;
        p.vy = 0.0;
        let w = World::new("t".into(), 64, 800);
        assert!(magiluminescence_lights(&p, &w).is_empty());
        // Armor slot 0 is not a functional accessory slot.
        p.equipped[0] = 5107;
        assert!(magiluminescence_lights(&p, &w).is_empty());
        p.equipped[0] = 0;
        p.equipped[3] = 5107;
        let lights = magiluminescence_lights(&p, &w);
        assert!(!lights.is_empty(), "the Left->Right line casts");
        assert!(lights.iter().all(|l| l.2 == [0.9, 0.8, 0.5]));
        // `Utils.PlotLine` (`Utils.cs:2351-2405`) walks the end EXCLUSIVE and
        // the inner `jump: false` pass over the (0, +10) perpendicular band of
        // the line (160, 197) -> (180, 197) has a zero minor step: its
        // accumulator never goes negative, so only the start cell `(10, 11)`
        // is plotted (the outer walk runs tile 10 and stops before 11).
        assert_eq!(lights, vec![(10, 11, [0.9, 0.8, 0.5])]);
        // Moving adds the tail line (Center -> Center + velocity * 6): at
        // 20 px/tick the 120 px line spans tiles 10..=17 (still end-exclusive).
        p.vx = 20.0;
        let moving = magiluminescence_lights(&p, &w);
        assert!(moving.len() > lights.len(), "the velocity tail casts too");
        assert!(moving.iter().any(|l| (l.0, l.1) == (17, 11)));
    }

    #[test]
    fn held_torch_lights_the_biome_colour_at_the_hand() {
        // A plain torch (8) in no biome zone: torch id 0, the plain
        // torch colour. Facing right, frame 20 wide: loc.x = x + 10 +
        // (10+2) = x + 22; the light rides +12 + vx, -14 + vy.
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.vx = 0.0;
        p.vy = 0.0;
        let w = World::new("t".into(), 64, 800);
        let lights = held_item_lights(&p, 8, 20.0, zones(), &w, &params());
        assert_eq!(lights.len(), 1);
        // loc = (182, 200); light point = (194, 186) -> tile (12, 11).
        assert_eq!((lights[0].0, lights[0].1), (12, 11));
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(0, &params()));
    }

    #[test]
    fn a_wet_plain_torch_goes_dark_but_the_cursed_torch_stays_lit() {
        let mut p = player();
        p.wet = true;
        let w = World::new("t".into(), 64, 800);
        assert!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).is_empty());
        // 523 is a WaterTorches row — it lights under water.
        let lights = held_item_lights(&p, 523, 20.0, zones(), &w, &params());
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(8, &params()));
    }

    #[test]
    fn the_biome_torch_substitution_follows_the_zone_order() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.unlocked_biome_torches = true;
        let w = World::new("t".into(), 64, 800);
        let mut z = zones();
        z.snow = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        // Snow → 974 → torch id 9 (the Ice torch).
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(9, &params()));
        // Hallow shadows snow (the C# order: hallow before snow).
        z.hallow = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(20, &params()));
        // Below the underworld line the Demon torch wins over everything
        // except the dungeon (`:40698` comes before `:40706`).
        p.y = (w.height - 100) as f32 * TILE_PX;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(7, &params()));
        // The dungeon arm (`:40698-40701`) shadows even the underworld.
        z.dungeon = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(13, &params()));
    }

    /// W4-f33 — the RESTORED hold arms: shimmer (`:40694-40697`, the Aether
    /// torch 5353 → id 23) shadows everything; the underground-desert half
    /// of `:40734` converts below the surface line without the remix seed.
    #[test]
    fn w4_f33_the_shimmer_and_underground_desert_hold_arms() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.unlocked_biome_torches = true;
        let w = World::new("t".into(), 64, 800);
        // Shimmer FIRST: it shadows the dungeon + snow arms.
        let mut z = zones();
        z.shimmer = true;
        z.dungeon = true;
        z.snow = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(23, &params()));
        // Underground desert: below the surface line, no remix, no snow —
        // the `|| ZoneUndergroundDesert` half fires (`:40734`).
        let mut z = zones();
        z.underground_desert = true;
        p.y = (w.world_surface as f32 + 10.0) * TILE_PX;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(16, &params()));
        // The jungle arm (`:40730-40733`) → 4388 → id 21.
        let mut z = zones();
        z.jungle = true;
        p.y = 176.0;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(21, &params()));
        // The temple arm (`:40702-40705`) shares the jungle torch 4388.
        let mut z = zones();
        z.temple = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(21, &params()));
        // The glowshroom arm (`:40710-40713`) → 5293 → id 22.
        let mut z = zones();
        z.glowshroom = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(22, &params()));
        // The corrupt/crimson pair (`:40718-40725`) → 4385/4386 → 18/19.
        let mut z = zones();
        z.corrupt = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(18, &params()));
        let mut z = zones();
        z.crimson = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(19, &params()));
    }

    /// c1472 — the desert surface gate is a DOUBLE compare in C#
    /// (`Player.cs:40734`/`:40846`: `(ZoneDesert && (double)position.Y <
    /// Main.worldSurface * 16.0)`). At the f32-rounded surface line the old
    /// f32 compare refused the gate; the f64 compare opens it because
    /// 3200.0 < 200.000001 * 16.0 (the f32 product rounds down to 3200.0).
    #[test]
    fn biome_desert_surface_compare_is_f64_like_csharp() {
        let mut w = World::new("t".into(), 64, 800);
        w.world_surface = 200.000001; // f32-rounds down to 200.0
        let pos_y = 3200.0;
        let mut z = zones();
        z.desert = true;
        assert_eq!(biome_torch_hold_style(8, true, z, pos_y, &w), 4383);
        assert_eq!(biome_campfire_hold_style(966, true, z, pos_y, &w), 4689);
    }

    #[test]
    fn the_biome_torch_needs_the_torch_god_unlock() {
        // `UsingBiomeTorches` (`:3937-3951`) reads `unlockedBiomeTorches`
        // first — without the unlock the plain torch stays plain even in
        // a biome zone (`:40690` returns the item type unchanged).
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.unlocked_biome_torches = false;
        let w = World::new("t".into(), 64, 800);
        let mut z = zones();
        z.snow = true;
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(0, &params()));
    }

    /// W4-f33 — the builder-toggle half of `UsingBiomeTorches`
    /// (`Player.cs:3945`): the unlock alone is not enough —
    /// `builderAccStatus[11] == 1` (the toggle OFF) keeps the plain torch
    /// plain even with the favor used. The 5043 use sets the slot to 0
    /// (`:45704` → the setter `:3947-3950`); the toggle click is LIVE
    /// (`app/clicks.rs:4875-4876` mirroring `Main.cs:43718`), so this
    /// pins the current gate, not a future shape.
    #[test]
    fn w4_f33_the_builder_toggle_gates_the_hold_conversion() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.unlocked_biome_torches = true;
        let w = World::new("t".into(), 64, 800);
        let mut z = zones();
        z.snow = true;
        // The ctor slot 0 (on): the snow conversion fires.
        assert!(p.using_biome_torches());
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(9, &params()));
        // Toggle OFF (`builderAccStatus[11] = 1`): the property reads
        // false (`:3945`) and the torch stays plain (`:40690`).
        p.builder_acc_status[11] = 1;
        assert!(!p.using_biome_torches());
        let lights = held_item_lights(&p, 8, 20.0, z, &w, &params());
        assert_eq!(lights[0].2, tr_core::tile_light::torch_color(0, &params()));
        // The setter pair (`:3947-3950`): true → 0, false → 1.
        p.set_using_biome_torches(true);
        assert_eq!(p.builder_acc_status[11], 0);
        p.set_using_biome_torches(false);
        assert_eq!(p.builder_acc_status[11], 1);
        // The unlock gates the property regardless of the slot.
        p.builder_acc_status[11] = 0;
        p.unlocked_biome_torches = false;
        assert!(!p.using_biome_torches());
    }

    #[test]
    fn w4_f33_the_torch_god_event_kills_the_held_torch_light() {
        // `Player.cs:50436` — `!happyFunTorchTime`: during the Torch God
        // event the held torch (plain OR water) emits no light. The candle
        // family is unaffected (the gate is torch-only).
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        let w = World::new("t".into(), 64, 800);
        // Baseline: the plain torch lights.
        assert_eq!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).len(), 1);
        // The event runs → the torch goes dark.
        p.torch_god.happy_fun_torch_time = true;
        assert!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).is_empty());
        // The water torch (523) too — the gate covers the whole family.
        assert!(held_item_lights(&p, 523, 20.0, zones(), &w, &params()).is_empty());
        // The candle (105) keeps its light — the gate is torch-only.
        assert_eq!(held_item_lights(&p, 105, 20.0, zones(), &w, &params()).len(), 1);
        // The event ends → the torch lights again.
        p.torch_god.happy_fun_torch_time = false;
        assert_eq!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).len(), 1);
    }

    /// W4-g79 — `BiomeCampfireHoldStyle` (`Player.cs:40800-40855`): the
    /// campfire 966's zone ladder, the glowshroom-before-temple order (the
    /// torch chain differs), the underworld line and the unlock gate.
    #[test]
    fn w4_g79_the_biome_campfire_substitution_follows_the_zone_order() {
        let w = World::new("t".into(), 64, 800);
        let mut z = zones();
        // No unlock: the plain campfire stays plain even in a biome.
        assert_eq!(biome_campfire_hold_style(966, false, z, 176.0, &w), 966);
        // A non-campfire kind never converts.
        assert_eq!(biome_campfire_hold_style(8, true, z, 176.0, &w), 8);
        // Snow → 3048 (the Snow campfire).
        z.snow = true;
        assert_eq!(biome_campfire_hold_style(966, true, z, 176.0, &w), 3048);
        // Hallow shadows snow (`:40826` before `:40838`).
        z.hallow = true;
        assert_eq!(biome_campfire_hold_style(966, true, z, 176.0, &w), 4693);
        // The glowshroom arm (`:40810`) shadows even the hallow.
        z.glowshroom = true;
        assert_eq!(biome_campfire_hold_style(966, true, z, 176.0, &w), 5299);
        // Below the underworld line the Demon campfire 3047 wins over the
        // hallow/snow but not the glowshroom/temple/dungeon above it.
        let deep_y = (w.height - 100) as f32 * TILE_PX;
        z.glowshroom = false;
        assert_eq!(biome_campfire_hold_style(966, true, z, deep_y, &w), 3047);
        // The dungeon arm (`:40818`) shadows the underworld.
        z.dungeon = true;
        assert_eq!(biome_campfire_hold_style(966, true, z, deep_y, &w), 3724);
        // The temple arm (`:40814`) shadows the dungeon.
        z.temple = true;
        assert_eq!(biome_campfire_hold_style(966, true, z, deep_y, &w), 4694);
    }

    #[test]
    fn the_glowstick_family_colours_and_nudges() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        let w = World::new("t".into(), 64, 800);
        // 282: loc = (x+22-2, y+24) = (180, 200) — the C#'s `Y += 4`
        // (`:51102`) is discarded by the unconditional `Y = position.Y + 24`
        // (`:51110`); light +6, -14 → (186, 186) → tile (11, 11),
        // colour (.7, 1, .8).
        let lights = held_item_lights(&p, 282, 20.0, zones(), &w, &params());
        assert_eq!(lights, vec![(11, 11, [0.7, 1.0, 0.8])]);
        // 3002: loc = (x+22-4, y+24) = (178, 200) — the C#'s `Y += 2`
        // (`:51107`) is likewise discarded (`:51110`); light (184, 186) →
        // tile (11, 11), colour (1.05, .95, .55).
        let lights = held_item_lights(&p, 3002, 20.0, zones(), &w, &params());
        assert_eq!(lights, vec![(11, 11, [1.05, 0.95, 0.55])]);
        // 286 / 3112 share the 282 nudge.
        let lights = held_item_lights(&p, 286, 20.0, zones(), &w, &params());
        assert_eq!(lights[0].2, [0.7, 0.8, 1.0]);
        let lights = held_item_lights(&p, 3112, 20.0, zones(), &w, &params());
        assert_eq!(lights[0].2, [1.0, 0.6, 0.85]);
    }

    #[test]
    fn the_candles_gate_on_wet_and_the_peace_candle_nudges_the_location() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        let w = World::new("t".into(), 64, 800);
        // 105 dry: loc (182, 200), light (188, 186) → (11, 11).
        let lights = held_item_lights(&p, 105, 20.0, zones(), &w, &params());
        assert_eq!(lights, vec![(11, 11, [1.0, 0.95, 0.8])]);
        p.wet = true;
        assert!(held_item_lights(&p, 105, 20.0, zones(), &w, &params()).is_empty());
        // 148 (Water Candle) lights even wet.
        let lights = held_item_lights(&p, 148, 20.0, zones(), &w, &params());
        assert_eq!(lights[0].2, [0.0, 0.5, 1.0]);
        p.wet = false;
        // 3117 (Peace Candle): loc.x -= 4 → (178, 200), light (184, 186)
        // → (11, 11), colour (.9, .1, .75).
        let lights = held_item_lights(&p, 3117, 20.0, zones(), &w, &params());
        assert_eq!(lights, vec![(11, 11, [0.9, 0.1, 0.75])]);
        // 5322 (Shadow Candle): (.2, .3, .32).
        let lights = held_item_lights(&p, 5322, 20.0, zones(), &w, &params());
        assert_eq!(lights[0].2, [0.2, 0.3, 0.32]);
    }

    #[test]
    fn the_rainbow_glowstick_reads_the_disco_colour() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        let w = World::new("t".into(), 64, 800);
        let mut pr = params();
        pr.disco = [255, 128, 0];
        let lights = held_item_lights(&p, 5643, 20.0, zones(), &w, &pr);
        assert_eq!(lights[0].2, [1.0, 128.0 / 255.0, 0.0]);
    }

    #[test]
    fn the_fairy_queen_item_lights_at_the_gravity_offset() {
        // `:50873-50876` — loc + (8·dir, -10), colour ×1.3. The location
        // is the holdStyle-6 arm (`:51268-51270`): Center.X + 8·dir,
        // y + 40 − 2 + headgear (row 0 → +2).
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        let w = World::new("t".into(), 64, 800);
        let lights = held_item_lights(&p, 4952, 20.0, zones(), &w, &params());
        assert_eq!(lights.len(), 1);
        // loc = (170 + 8, 176 + 38 + 2) = (178, 216); + (8, -10) =
        // (186, 206) → tile (11, 12).
        assert_eq!((lights[0].0, lights[0].1), (11, 12));
        assert_eq!(lights[0].2, [1.3, 0.7 * 1.3, 0.8 * 1.3]);
    }

    #[test]
    fn facing_left_mirrors_the_light_offset() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.facing = -1;
        let w = World::new("t".into(), 64, 800);
        // Torch: loc.x = 160 + 10 - 12 = 158; light -12 → 146, y 186.
        let lights = held_item_lights(&p, 8, 20.0, zones(), &w, &params());
        assert_eq!((lights[0].0, lights[0].1), (9, 11));
        // Glowstick 282: loc.x = 158 + 2 = 160; light -16 → 144 → tile 9.
        let lights = held_item_lights(&p, 282, 20.0, zones(), &w, &params());
        assert_eq!(lights[0].0, 9);
    }

    #[test]
    fn the_pulley_and_empty_hand_emit_nothing() {
        let mut p = player();
        let w = World::new("t".into(), 64, 800);
        assert!(held_item_lights(&p, 0, 20.0, zones(), &w, &params()).is_empty());
        p.pulley = true;
        assert!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).is_empty());
        assert!(held_item_lights(&p, 4952, 20.0, zones(), &w, &params()).is_empty());
    }

    #[test]
    fn the_hold_lock_mounts_refuse_the_held_light() {
        // `Player.cs:43257` — `IsAllowedToHoldItems`; only the mount rows
        // 55/56/61 clear it (`Mount.cs:5203`/`:5208`). A mounted Pixie
        // (61) at rest still holds no item light; a Drill (8) does.
        let mut p = player();
        let w = World::new("t".into(), 64, 800);
        p.mount.set_mount(61, false);
        assert!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).is_empty());
        p.mount.set_mount(8, false);
        assert_eq!(held_item_lights(&p, 8, 20.0, zones(), &w, &params()).len(), 1);
    }

    /// W4-d21 fold 2 — the petting gate on the 4952 light (`:50869`):
    /// while petting, the Fairy Queen item's light refuses; the other
    /// held lights keep burning (their gates read pulley only).
    #[test]
    fn w4_d21_the_petting_gate_refuses_the_fairy_queen_light() {
        let mut p = player();
        let w = World::new("t".into(), 64, 800);
        assert!(!held_item_lights(&p, 4952, 20.0, zones(), &w, &params()).is_empty());
        p.petting.is_petting = true;
        assert!(
            held_item_lights(&p, 4952, 20.0, zones(), &w, &params()).is_empty(),
            ":50869 — the petting refusal"
        );
        assert!(
            !held_item_lights(&p, 8, 20.0, zones(), &w, &params()).is_empty(),
            "the torch light has no petting gate"
        );
    }

    #[test]
    fn the_torch_id_chain_matches_the_csharp_arms() {
        // Every explicit arm of `:50442-50510` plus the `>= 427` tail.
        assert_eq!(torch_id_for_hold_style(523), 8);
        assert_eq!(torch_id_for_hold_style(974), 9);
        assert_eq!(torch_id_for_hold_style(1245), 10);
        assert_eq!(torch_id_for_hold_style(1333), 11);
        assert_eq!(torch_id_for_hold_style(2274), 12);
        assert_eq!(torch_id_for_hold_style(3004), 13);
        assert_eq!(torch_id_for_hold_style(3045), 14);
        assert_eq!(torch_id_for_hold_style(3114), 15);
        assert_eq!(torch_id_for_hold_style(4383), 16);
        assert_eq!(torch_id_for_hold_style(4384), 17);
        assert_eq!(torch_id_for_hold_style(4385), 18);
        assert_eq!(torch_id_for_hold_style(4386), 19);
        assert_eq!(torch_id_for_hold_style(4387), 20);
        assert_eq!(torch_id_for_hold_style(4388), 21);
        assert_eq!(torch_id_for_hold_style(5293), 22);
        assert_eq!(torch_id_for_hold_style(5353), 23);
        assert_eq!(torch_id_for_hold_style(427), 1);
        assert_eq!(torch_id_for_hold_style(432), 6);
        assert_eq!(torch_id_for_hold_style(8), 0);
        // The clamp (`:50511`): an out-of-range tail id clamps to 23.
        assert_eq!(torch_id_for_hold_style(4389), 23);
    }

    /// c13983/c13984/c13985 — the 1 → 0 expiry tick still lights: C# checks
    /// `buffTime[j] <= 0` BEFORE the decrement (`Player.cs:9942-9948`) and
    /// then runs the arm (`:10290`/`:10391`/`:10541`), so a post-tick slot at
    /// `buff_time == 0` must emit. (The live tick also purges the slot after
    /// `UpdateBuffs`; that path rides `Player::holding` / `held_before_purge`.)
    #[test]
    fn c13983_the_buff_expiry_tick_still_lights() {
        let mut p = player();
        p.x = 160.0;
        p.y = 176.0;
        p.hp = 100;
        p.max_hp = 200;
        p.stat_life_max2 = 200;
        p.buffs.buff_type[0] = 116;
        p.buffs.buff_time[0] = 0;
        p.buffs.buff_type[1] = 144;
        p.buffs.buff_time[1] = 0;
        p.buffs.buff_type[2] = 62;
        p.buffs.buff_time[2] = 0;
        let lights = player_buff_lights(&p);
        assert_eq!(lights.len(), 3);
        assert_eq!(lights[0], (10, 12, [0.65, 0.4, 0.1]));
        assert_eq!(lights[1], (10, 12, [0.3, 0.8, 1.1]));
        assert_eq!(lights[2], (10, 12, [0.1, 0.2, 0.45]));
    }

    /// Minimal App rig for the `held_item_dust_draws` tests (M019): a 64×800
    /// world, full dust budget, camera on the player (the `NewDust` off-screen
    /// cull passes), player at (160, 176) facing right, holding `kind` in the
    /// selected slot, the `UpdatePlayers` stream pinned to `seed`.
    fn dust_rig(kind: u16, seed: i32) -> crate::app::App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 64, 800);
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(170.0, 197.0);
        let mut p = Player::spawn(&app.world);
        p.x = 160.0;
        p.y = 176.0;
        p.facing = 1;
        p.vx = 0.0;
        p.vy = 0.0;
        p.stealth = 1.0;
        p.held_item_kind = kind;
        app.player = Some(p);
        app.selected = 0;
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind,
            name: "",
            count: 1,
            prefix: 0,
        };
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) =
            tr_core::UnifiedRandom::new(seed);
        app
    }

    /// The first seed whose FIRST `Next(max)` on the `UpdatePlayers` stream is
    /// 0 (every dust arm's gate draw is the stream's first draw).
    fn dust_gate_seed(max: i32) -> i32 {
        (0..100_000)
            .find(|s| tr_core::UnifiedRandom::new(*s).next_max(max) == 0)
            .expect("a seed with a zero gate roll")
    }

    fn active_dusts(app: &crate::app::App) -> Vec<tr_core::particles::Dust> {
        app.dust
            .slots()
            .iter()
            .filter(|d| d.active)
            .copied()
            .collect()
    }

    /// A01-0060 — `Player.cs:50531-50535` / `:50556-50560`: the Rainbow Torch
    /// (`3045` → hold style 3045 → TorchID 14 → `TorchID.Dust == 66`) sets
    /// `dust.color = new Color(DiscoR, DiscoG, DiscoB)` and forces
    /// `noGravity = true` even when the `Next(3)` roll left it false.
    #[test]
    fn a01_0060_rainbow_torch_dust_gets_disco_colour_and_no_gravity() {
        // Gate hit (Next(30) == 0) AND the Next(3) roll == 0 after the six
        // default Dust.NewDust draws (type 66 has no per-type draw).
        let seed = (0..100_000)
            .find(|&s| {
                let mut r = tr_core::UnifiedRandom::new(s);
                if r.next_max(30) != 0 {
                    return false;
                }
                for _ in 0..6 {
                    let _ = r.next();
                }
                r.next_max(3) == 0
            })
            .expect("a seed with gate hit and roll == 0");
        let mut app = dust_rig(3045, seed);
        app.disco = [12, 200, 77];
        held_item_dust_draws(&mut app);
        let dust = active_dusts(&app);
        assert_eq!(dust.len(), 1, "one torch dust on the gate hit");
        let d = dust[0];
        assert_eq!(d.dust_type, 66, "3045 -> TorchID 14 -> TorchID.Dust 66");
        assert_eq!(
            d.color,
            tr_core::particles::Color::new(12, 200, 77, 255),
            "the 66 branch writes the disco RGB at alpha 255"
        );
        assert!(d.no_gravity, "the 66 branch forces noGravity even on roll == 0");
    }

    /// A01-0061 — `Player.cs:50530`/`:50555`/`:50588`/`:50608`/`:50636`/
    /// `:50656`/`:50685`/`:50704`: the torch, 105/713, 148 and 3117 dust
    /// positions pass through `RotatedRelativePoint` after the velocity write.
    /// Compare the same seed at `fullRotation = 0` (identity) and `!= 0`.
    #[test]
    fn a01_0061_held_dust_positions_rotate_with_full_rotation() {
        for (kind, gate, dust_ty) in [(8u16, 30, 6), (105, 20, 6), (148, 10, 172), (3117, 10, 242)] {
            let seed = dust_gate_seed(gate);
            let mut flat = dust_rig(kind, seed);
            held_item_dust_draws(&mut flat);
            let p0 = active_dusts(&flat);
            assert_eq!(p0.len(), 1, "kind {kind}: one dust on the gate hit");
            assert_eq!(p0[0].dust_type, dust_ty, "kind {kind}: dust type");

            let mut spun = dust_rig(kind, seed);
            {
                let p = spun.player.as_mut().unwrap();
                p.full_rotation = 1.25;
                p.sleeping = false;
            }
            held_item_dust_draws(&mut spun);
            let p1 = active_dusts(&spun);
            assert_eq!(p1.len(), 1, "kind {kind}: one dust on the gate hit");
            let want = spun
                .player
                .as_ref()
                .unwrap()
                .rotated_relative_point(p0[0].position, 0);
            assert!(
                (p1[0].position - want).length() < 1e-3,
                "kind {kind}: dust must ride RotatedRelativePoint at fullRotation != 0 \
                 (got {:?}, want {want:?}, unrotated {:?})",
                p1[0].position,
                p0[0].position
            );
            assert!(
                (p1[0].position - p0[0].position).length() > 1.0,
                "kind {kind}: the rotation actually moves the dust"
            );
        }
    }

    /// A01-0062 — `Player.cs:50849-50861`: each of the four Shellphone 3542
    /// beacon dusts is overwritten after `NewDust(242)`: position =
    /// HandPosition - velocity, velocity zeroed then += player velocity,
    /// noGravity, fadeIn 1; on `Next(2) == 0` position += RandomVector2(-4,4),
    /// scale += NextFloat and the nested `Next(2) == 0` tags `customData = this`.
    #[test]
    fn a01_0062_shellphone_beacon_dust_applies_the_csharp_overrides() {
        let seed = 0x3542;
        let mut app = dust_rig(3542, seed);
        {
            let p = app.player.as_mut().unwrap();
            p.vx = 3.5;
            p.vy = -1.25;
        }
        let (hand, vel) = {
            let p = app.player.as_ref().unwrap();
            (p.hand_position(), Vec2::new(p.vx, p.vy))
        };
        held_item_dust_draws(&mut app);
        let dust = active_dusts(&app);
        assert_eq!(dust.len(), 4, "the 3542 loop spawns four dusts");

        // Independent replay of the UpdatePlayers stream: per dust the seven
        // NewDust(242) draws (default block + the type-242 velocity.Y tweak),
        // then Next(2), and on a hit RandomVector2 X/Y + NextFloat + nested
        // Next(2).
        let mut r = tr_core::UnifiedRandom::new(seed);
        for (i, d) in dust.iter().enumerate() {
            let _ = r.next_max(1); // pos.x (max(0, 5) - 4)
            let _ = r.next_max(1); // pos.y
            let _ = r.next_range(-20, 21); // velocity.x
            let _ = r.next_range(-20, 21); // velocity.y
            let _ = r.next_max(3); // frame row
            // `Dust.cs:221-225`: the type-242 tweak arm also multiplies the
            // scale by 0.7 before the inner branch's `scale += NextFloat()`.
            let base_scale = (1.0 + r.next_range(-20, 21) as f32 * 0.01) * 1.3 * 0.7;
            let _ = r.next_range(-10, 6); // type-242 velocity.Y tweak
            assert_eq!(d.dust_type, 242, "dust {i}");
            assert!(d.no_gravity, "dust {i}: noGravity = true (:50855)");
            assert_eq!(d.fade_in, 1.0, "dust {i}: fadeIn = 1 (:50856)");
            assert_eq!(
                d.velocity, vel,
                "dust {i}: velocity zeroed then += player velocity (:50854/:50857)"
            );
            let mut want_pos = hand - vel;
            let mut want_scale = base_scale;
            let mut want_custom = false;
            if r.next_max(2) == 0 {
                let rx = 8.0 * r.next_float() - 4.0;
                let ry = 8.0 * r.next_float() - 4.0;
                let inc = r.next_float();
                let nested = r.next_max(2) == 0;
                want_pos += Vec2::new(rx, ry);
                want_scale += inc;
                want_custom = nested;
            }
            assert!(
                (d.position - want_pos).length() < 1e-3,
                "dust {i}: position {:?} vs {want_pos:?}",
                d.position
            );
            assert!(
                (d.scale - want_scale).abs() < 1e-4,
                "dust {i}: scale {} vs {want_scale}",
                d.scale
            );
            assert_eq!(d.custom_player, want_custom, "dust {i}: customData = this (:50860)");
        }
    }

    /// A01-0063 — `Player.cs:50823` + `Utils.cs:1893`: the Fairy Glowstick
    /// 4776 `FloodFillTile` origin is `pos16.ToTileCoordinates()` =
    /// `((int)x >> 4, (int)y >> 4)`, not the truncating `(int)(v / 16f)` of
    /// the `AddLight(Vector2)` overload. With the anchor at y = -10 the shift
    /// lands on tile row -1 (out of world → FloodFillTile returns at once),
    /// while truncation would land on row 0 and flood inside the world.
    #[test]
    fn a01_0063_fairy_glowstick_flood_anchor_uses_to_tile_coordinates_shift() {
        let mut p = player();
        p.x = 160.0;
        p.y = -20.0; // anchor y = p.y + 24 - 14 = -10
        p.facing = 1;
        p.vx = 0.0;
        p.vy = 0.0;
        let mut w = World::new("t".into(), 64, 800);
        for y in 0..24 {
            for x in 0..24 {
                let t = w.tile_mut(x, y).unwrap();
                t.kind = 4;
                t.flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let lights = held_item_lights(&p, 4776, 20.0, zones(), &w, &params());
        // Only the centre `AddLight(pos16, rgb)` line (`:50827`, truncating
        // `light_tile`): x = 160 + 10 + 12 - 2 + 6 = 186 → 11; y = -10 → 0.
        assert_eq!(
            lights,
            vec![(11, 0, [0.9, 0.35, 1.0])],
            "the flood is refused at tile row -1; only the centre AddLight remains"
        );
    }

    /// A07-0210 — `Player.cs:51153-51158`: Lawn Mower (4049) holdStyle-1
    /// stealth dust at rest with `stealth >= 1`: `Main.rand.Next(4) == 0`
    /// spawns dust 31 at `Center + (direction * 23, gravDir * 6)`, alpha 127,
    /// scale 0.7, `noGravity = true`, velocity `NextVector2Circular(1,1) +
    /// (0, -1)`.
    #[test]
    fn a07_0210_lawn_mower_stealth_dust_rolls_and_spawns_type_31() {
        let seed = dust_gate_seed(4);
        let mut app = dust_rig(4049, seed);
        {
            let p = app.player.as_mut().unwrap();
            p.facing = -1;
            p.grav_dir = -1.0;
        }
        lawn_mower_stealth_dust(&mut app);
        let dust = active_dusts(&app);
        assert_eq!(dust.len(), 1, "one dust on the Next(4) == 0 hit");
        let d = dust[0];
        assert_eq!(d.dust_type, 31);
        assert!(d.no_gravity);
        assert_eq!(d.alpha, 127);
        // Center (170, 197) + (direction * 23, gravDir * 6) = (147, 191).
        assert!((d.position.x - 147.0).abs() < 1e-4, "{:?}", d.position);
        assert!((d.position.y - 191.0).abs() < 1e-4, "{:?}", d.position);
        // Replay the UpdatePlayers stream: Next(4), the six NewDust(0x0)
        // default draws (type 31 has no per-type tweak), then
        // NextVector2Circular(1,1) + (0,-1).
        let mut r = tr_core::UnifiedRandom::new(seed);
        assert_eq!(r.next_max(4), 0);
        let _ = r.next_max(1);
        let _ = r.next_max(1);
        let _ = r.next_range(-20, 21);
        let _ = r.next_range(-20, 21);
        let _ = r.next_max(3);
        let _ = r.next_range(-20, 21); // scale draw
        let want_vel = next_vec_circular(&mut r, 1.0, 1.0) + Vec2::new(0.0, -1.0);
        assert!(
            (d.velocity - want_vel).length() < 1e-5,
            "{:?} vs {:?}",
            d.velocity,
            want_vel
        );
        assert!((d.scale - 0.7).abs() <= 0.14 + 1e-4, "scale {}", d.scale);

        // Not full stealth: no roll, no dust.
        let mut low = dust_rig(4049, seed);
        low.player.as_mut().unwrap().stealth = 0.99;
        lawn_mower_stealth_dust(&mut low);
        assert!(active_dusts(&low).is_empty());
        // A non-zero first Next(4): no dust.
        let miss = (0..100_000)
            .find(|s| tr_core::UnifiedRandom::new(*s).next_max(4) != 0)
            .unwrap();
        let mut other = dust_rig(4049, miss);
        lawn_mower_stealth_dust(&mut other);
        assert!(active_dusts(&other).is_empty());
        // Pulley refuses the holdStyle-1 visual hold.
        let mut rope = dust_rig(4049, seed);
        rope.player.as_mut().unwrap().pulley = true;
        lawn_mower_stealth_dust(&mut rope);
        assert!(active_dusts(&rope).is_empty());
    }
}
