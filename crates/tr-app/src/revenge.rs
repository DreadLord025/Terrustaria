//! The coin-loss revenge system — `CoinLossRevengeSystem.cs` + `RevengeMarker`
//! (`:36-58`) behind `NPC.RevengeManager` (`NPC.cs:6451`). The chain: the
//! player dies -> the coin items drop -> an enemy picks them up
//! (`WorldItem.cs:1130-1205`, `GetPickedUpByMonsters_Money` `:1203`) into
//! `NPC.extraValue` -> the enemy despawns (`NPC.CheckActive`
//! `NPC.cs:78956-78959` caches the carrier when `extraValue > 0`) -> the
//! marker -> the player returns -> the spawn pass respawns the carrier with
//! the coins -> killing it drops them (`NPCLoot_DropMoney` `NPC.cs:80652`
//! adds `extraValue`).
//!
//! The markers are SESSION-ONLY (network-synced, never world-saved;
//! `WorldGen.clearWorld` -> `RevengeManager.Reset()`, `WorldGen.cs:6928`) —
//! the port keeps a plain Vec on the App.

use crate::npc::{Npc, NpcKind, SlimeVariant};
use glam::Vec2;

/// `CoinLossRevengeSystem.MinimumCoinsForCaching` (`:315`) — 10 silver.
pub(crate) const MIN_COINS_FOR_CACHING: u64 = 1_000;

/// `_hitbox`'s `EnemyBoxSize` (`:34`) — 2160x1440.
pub(crate) const ENEMY_BOX: [f32; 2] = [2160.0, 1440.0];

/// One cached carrier (`RevengeMarker`'s fields, `:36-58`).
#[derive(Clone, Debug)]
pub(crate) struct RevengeMarker {
    /// `_location` — the despawn spot, world pixels.
    pub location: Vec2,
    /// `_npcNetID`: the `RespawnEnemyID`-folded net id
    /// (`CoinLossRevengeSystem.cs:377-384` stores the folded `num`, and
    /// `SpawnEnemy` `:187` spawns with it). The caller folds the despawned
    /// kind through [`respawn_enemy_id`] + `kind_from_wire_id`
    /// (`world_sim/npcs.rs:12640-12646`); the 0 rows never reach here
    /// (`should_cache`).
    pub kind: NpcKind,
    /// The slime colour variant restored on respawn (`SpawnEnemy`
    /// `:190-193`: `if (_npcNetID < 0) nPC.SetDefaults(_npcNetID)` — the
    /// negative `npc.netID` of Pinky / Purple / Green / ...). Every slime
    /// variant folds to `NpcKind::Slime` in `kind`, so the colour rides this
    /// field; `SlimeVariant::Blue` for every other kind (and the plain 1 id).
    pub slime: SlimeVariant,
    /// `_npcTypeAgainstDiscouragement` (`CoinLossRevengeSystem.cs:81`, ctor
    /// arg `npcType`): the live NPC type at cache time, distinct from the
    /// `RespawnEnemyID`-folded `_npcNetID`. `IsInvalid` reads it
    /// (`:100`) and `WouldNPCBeDiscouraged` uses the sibling ai style
    /// (a14-g19-4).
    pub npc_type: i32,
    /// `_npcAIStyleAgainstDiscouragement` (`:82`): the cached ai style used
    /// by `WouldNPCBeDiscouraged` (`:225-263`) instead of re-deriving it.
    pub npc_ai_style: i32,
    /// `_npcHPPercent` — the despawn life percent.
    pub hp_percent: f32,
    /// `_baseValue` — the NPC's own loot value (`npc.value`).
    pub base_value: f32,
    /// `_coinsValue` — the picked-up coins (`npc.extraValue`), a raw signed
    /// `int` (`CoinLossRevengeSystem.cs:46`; the 126 wire value is stored
    /// without a clamp, `:343`).
    pub coins_value: i32,
    /// `_expirationTime` — the absolute tick the marker expires at.
    pub expiration_tick: u64,
    /// `_uniqueID`.
    pub unique_id: u64,
    /// `_forceExpire` (`SetToExpire` on the discouragement path).
    pub force_expire: bool,
    /// `_spawnedFromStatue` (`:54`): stamped onto the respawned carrier
    /// (`:204` — `nPC.SpawnedFromStatue = this._spawnedFromStatue`).
    pub spawned_from_statue: bool,
    /// `RespawnAttemptLocked` (`:62`/`:437-441`): the one-attempt latch the
    /// player-inside-the-outer-box path sets, cleared when the player leaves
    /// (`:457` clears, `:465` sets). A locked marker is skipped by
    /// `CheckRespawns` (`:461`).
    pub respawn_locked: bool,
}

impl RevengeMarker {
    /// `_hitbox` (`:86`/`:34`) — the despawn-spot-centered 2160x1440 box,
    /// truncated to ints like `Utils.CenteredRectangle(_location,
    /// EnemyBoxSize)` (`Utils.cs:961-964`: `(int)(center.X - size.X / 2f)`,
    /// `(int)(center.Y - size.Y / 2f)`, `(int)size.X`, `(int)size.Y`).
    pub(crate) fn hitbox(&self) -> [f32; 4] {
        [
            (self.location.x - ENEMY_BOX[0] * 0.5) as i32 as f32,
            (self.location.y - ENEMY_BOX[1] * 0.5) as i32 as f32,
            ENEMY_BOX[0],
            ENEMY_BOX[1],
        ]
    }

    pub(crate) fn expired(&self, tick: u64) -> bool {
        self.force_expire || self.expiration_tick <= tick
    }
}

/// `_expirationCompCopper/Silver/Gold/Plat` (`:20-26`): 1c / 1s / 1g / 1p.
const COMP_COPPER: i64 = 1;
const COMP_SILVER: i64 = 100;
const COMP_GOLD: i64 = 10_000;
const COMP_PLAT: i64 = 1_000_000;

/// `Utils.GetLerpValue(from, to, v)` (`Utils.cs:315,342`): the unclamped
/// `(v - from) / (to - from)` — C#'s `clamped` parameter defaults to `false`.
fn get_lerp_value(from: i64, to: i64, v: i64) -> f32 {
    if to <= from {
        return 1.0;
    }
    (v as f32 - from as f32) / (to as f32 - from as f32)
}

/// The expiration add-on (`:161-178`, verbatim brackets): base 18000 ticks
/// (5 min) plus the value-scaled bracket — <1s: 0-1 min extra; <1g: 10-30
/// min; >=1p: 120 min; else `Lerp(108000, 216000, GetLerpValue(1s, 1g, v))`
/// — 30-60 min at 1g, extrapolating unclamped past 1.0 up to just under 1p
/// (~51.6 h). The last bracket's lerp bounds read the silver/gold comps in
/// this decompile (the noted artifact — ported verbatim).
pub(crate) fn expiration_addon(coin_value: i32) -> u64 {
    // `CalculateExpirationTime` (`CoinLossRevengeSystem.cs:161-178`) takes the
    // raw signed `int coinValue`; signed maths keeps negative wire values
    // faithful (the C# `(int)` casts truncate toward zero).
    let v = i64::from(coin_value);
    let extra: i64 = if v < COMP_SILVER {
        (3600.0 * get_lerp_value(COMP_COPPER, COMP_SILVER, v)) as i64
    } else if v < COMP_GOLD {
        (36000.0f32 + 72000.0 * get_lerp_value(COMP_SILVER, COMP_GOLD, v)) as i64
    } else if v >= COMP_PLAT {
        432_000
    } else {
        // The artifact bracket: the lerp bounds read the silver/gold comps
        // and `GetLerpValue` is unclamped (`:174`), so >=1-gold extrapolates.
        (108000.0f32 + 108000.0 * get_lerp_value(COMP_SILVER, COMP_GOLD, v)) as i64
    };
    (extra + 18_000).max(0) as u64
}

/// The 8-kind boss proxy the `AnyDanger` / projectile arms use
/// (`projectile.rs:18155`, `world_sim/weather.rs:69`). It is NOT `CacheEnemy`'s
/// gate: `should_cache` reads the per-kind `NPC.boss` table
/// (`Npc::is_boss_kind`, `npc.rs:3659` — all 21 `SetDefaults` rows).
pub(crate) const BOSS_KINDS: &[NpcKind] = &[
    NpcKind::EyeOfCthulhu,
    NpcKind::QueenBee,
    NpcKind::SkeletronHead,
    NpcKind::WallOfFlesh,
    NpcKind::Retinazer,
    NpcKind::Spazmatism,
    NpcKind::SkeletronPrime,
    // W4-d125: the Empress is a `boss = true` row (`NPC.cs:17246`,
    // `SetDefaults` case 636) — `CacheEnemy`'s boss gate
    // (`CoinLossRevengeSystem.cs:371-376`) refuses her coin marker.
    NpcKind::EmpressOfLight,
];

/// `NPCID.Sets.RespawnEnemyID` (`NPCID.cs:4470-4514`), keyed by
/// `NPC.netID` (`crate::npc::wire_net_id`): the segment/family kinds fold to
/// their head (8/9 -> 7, 11/12 -> 10, 40/41 -> 39, 96/97 -> 95, 99/100 ->
/// 98, 88-92 -> 87, 118/119 -> 117, 511/512 -> 510, 514/515 -> 513,
/// 622/623 -> 621) and the 0 rows (EoW 13/14/15, the Destroyer 134/135/136,
/// the saucer 392/393/394, the crawltipede 412/413/414, the cultist dragon
/// 454-459, the pirate ship 491/492) produce no marker at all.
pub(crate) const RESPAWN_ENEMY_ID: &[(i16, i16)] = &[
    (492, 0),
    (491, 0),
    (394, 0),
    (393, 0),
    (392, 0),
    (13, 0),
    (14, 0),
    (15, 0),
    (412, 0),
    (413, 0),
    (414, 0),
    (134, 0),
    (135, 0),
    (136, 0),
    (454, 0),
    (455, 0),
    (456, 0),
    (457, 0),
    (458, 0),
    (459, 0),
    (8, 7),
    (9, 7),
    (11, 10),
    (12, 10),
    (40, 39),
    (41, 39),
    (96, 95),
    (97, 95),
    (99, 98),
    (100, 98),
    (88, 87),
    (89, 87),
    (90, 87),
    (91, 87),
    (92, 87),
    (118, 117),
    (119, 117),
    (514, 513),
    (515, 513),
    (511, 510),
    (512, 510),
    (622, 621),
    (623, 621),
];

/// `CacheEnemy`'s `num = RespawnEnemyID[num]`, `if (num != 0)`
/// (`CoinLossRevengeSystem.cs:377-383`): the mapped net id (the id itself
/// when the table has no row), 0 = no marker.
pub(crate) fn respawn_enemy_id(net_id: i16) -> i16 {
    RESPAWN_ENEMY_ID
        .iter()
        .find(|(k, _)| *k == net_id)
        .map(|(_, v)| *v)
        .unwrap_or(net_id)
}

/// `CoinLossRevengeSystem.CacheEnemy`'s gates (`:371-376`, the condition at
/// `:373`): a boss (`npc.boss` — the per-kind table, `npc.rs:3659`, and the
/// live `boss` field), a `realLife` link (`realLife != -1 && realLife !=
/// whoAmI` — the port's `has_carrier()` stand-in, `npc.rs:12601`), the rare
/// arm (`npc.rarity > 0` — [`crate::bestiary_data::rarity`] keyed by the
/// NPC's own net id), the sub-10-silver carriers, the `RespawnEnemyID` 0
/// rows and the four world-edge insets (`Main.leftWorld + 640 + 16`,
/// `rightWorld - 640 - 32`, `topWorld + 640 + 16`,
/// `bottomWorld - 640 - 32 - height` — `world_bounds` is
/// `[left, top, right, bottom]`, read from `&World` at the caller);
/// `CheckActive`'s gate (`NPC.cs:78956`) is the `extraValue > 0` driver.
///
/// The `num = npc.netID` fold (`:377`) reads the NPC's OWN net id (negative
/// for the slime variants), not the bestiary-folded wire id.
///
/// `RevengeMarker.IsInvalid` (`:98-150`) is not part of this gate: it lives
/// in the 60-tick sweep as `revenge_marker_invalid` (`world_sim/npcs.rs:10593`,
/// called at `:10867` and `:19495`). The `should_cache` caller reads
/// `world_bounds` at `world_sim/npcs.rs:15758` and applies the gate at `:15792`
/// behind the `extra_value > 0` `CheckActive` driver.
pub(crate) fn should_cache(n: &Npc, world_bounds: [f32; 4]) -> bool {
    // `int num = npc.netID;` (`:377`). Pinky (-4) carries `rarity = 2`
    // (`NPC.cs:7732`), so the rarity row reads the own id too.
    let own_net_id = crate::world_sim::npcs::npc_own_net_id(n);
    if n.extra_value < MIN_COINS_FOR_CACHING as i32
        || n.is_boss_kind()
        || n.boss
        || n.has_carrier()
        || crate::bestiary_data::rarity(own_net_id) > 0
        || respawn_enemy_id(own_net_id as i16) == 0
    {
        return false;
    }
    // `npc.width` / `npc.height` are the int hitbox (`(float)npc.width` in
    // the C#), so truncate the port's f32 box.
    let [left, top, right, bottom] = world_bounds;
    let (w, h) = n.size();
    let (w, h) = (w as i32 as f32, h as i32 as f32);
    n.x >= left + 640.0 + 16.0
        && n.x + w <= right - 640.0 - 32.0
        && n.y >= top + 640.0 + 16.0
        && n.y <= bottom - 640.0 - 32.0 - h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiration_brackets_follow_the_lerp_table() {
        // `:161-178`: base 18000 (5 min) + the brackets — a sub-silver
        // carrier gets 0-1 min, the sub-gold 10-30 min, 1 gold 60 min and
        // the 1g..<1p else-arm extrapolates unclamped (`Utils.GetLerpValue`
        // defaults to `clamped: false`); platinum is 120 min.
        assert_eq!(expiration_addon(1), 18_000, "1 copper: no add-on");
        assert_eq!(expiration_addon(0), 18_000 - 36, "0c: (0-1)/99 of 3600 truncates to -36");
        assert_eq!(expiration_addon(50), 18_000 + 1781, "50c: (50-1)/99 of the 3600 bracket");
        assert_eq!(
            expiration_addon(5_000),
            18_000 + 71_636,
            "50 silver: (5000-100)/9900 of the 36000..108000 lerp"
        );
        assert_eq!(
            expiration_addon(10_000),
            18_000 + 216_000,
            "1 gold: the unclamped lerp sits exactly at 1.0"
        );
        assert_eq!(
            expiration_addon(50_000),
            18_000 + 652_363,
            "5 gold: 108000 + 108000*(49900/9900)"
        );
        assert_eq!(
            expiration_addon(500_000),
            18_000 + 5_561_454,
            "50 gold: the unclamped silver..gold lerp extrapolates past 1.0 (CoinLossRevengeSystem.cs:174)"
        );
        assert_eq!(expiration_addon(2_000_000), 18_000 + 432_000, "2 platinum");
    }

    #[test]
    fn cache_gate_needs_ten_silver_and_no_boss() {
        // A 4000x4000 world: the insets are 656 (left/top) and 672 (right/bottom).
        let bounds = [0.0f32, 0.0f32, 4000.0, 4000.0];
        let mut n = Npc::new(NpcKind::Zombie, 1000.0, 1000.0, 1, 0.0);
        n.extra_value = 999;
        assert!(!should_cache(&n, bounds), "9.99 silver skips");
        n.extra_value = 1_000;
        assert!(should_cache(&n, bounds));
        n.kind = NpcKind::EyeOfCthulhu;
        assert!(!should_cache(&n, bounds), "bosses skip");
        // `npc.rarity > 0` (`CoinLossRevengeSystem.cs:373`): Pinky (netID -4)
        // has rarity 2 (`NPC.cs:7732`), keyed by the OWN net id (-4), while
        // the plain Blue Slime (1) stays rarity 0.
        n.kind = NpcKind::Slime;
        n.slime = SlimeVariant::Pinky;
        assert!(!should_cache(&n, bounds), "rarity > 0 skips");
        n.slime = SlimeVariant::Blue;
        assert!(should_cache(&n, bounds), "Blue Slime (rarity 0) caches");
        // The four world-edge insets (`:373`): `position.X < leftWorld + 656`,
        // `position.X + width > rightWorld - 672`, `position.Y < topWorld +
        // 656`, `position.Y > bottomWorld - 672 - height`.
        n.x = 655.0;
        assert!(!should_cache(&n, bounds), "x < leftWorld + 656 skips");
        n.x = 3312.0; // 3312 + 24 > 3328
        assert!(!should_cache(&n, bounds), "x + width > rightWorld - 672 skips");
        n.x = 1000.0;
        n.y = 655.0;
        assert!(!should_cache(&n, bounds), "y < topWorld + 656 skips");
        n.y = 3312.0; // > 3328 - 18
        assert!(!should_cache(&n, bounds), "y > bottomWorld - 672 - height skips");
        n.y = 1000.0;
        assert!(should_cache(&n, bounds), "inside every inset caches again");
    }

    /// c2272 (a05-384): `CacheEnemy`'s `realLife != -1 && realLife !=
    /// whoAmI` arm (`CoinLossRevengeSystem.cs:373`) maps to the port's
    /// `has_carrier()` stand-in (`npc.rs:12601`): a linked worm segment
    /// never caches, its head (its own carrier) still does.
    #[test]
    fn cache_gate_skips_real_life_links_like_the_csharp() {
        let bounds = [0.0f32, 0.0f32, 4000.0, 4000.0];
        let mut n = Npc::new(NpcKind::DevourerTail, 1000.0, 1000.0, 1, 0.0);
        n.extra_value = 2_000;
        n.worm_id = 9;
        n.seg_index = 2;
        assert!(!should_cache(&n, bounds), "realLife != whoAmI: worm links never cache");
        n.seg_index = 0;
        assert!(should_cache(&n, bounds), "the head is its own carrier (realLife == whoAmI)");
        n.seg_index = 2;
        n.worm_id = 0;
        assert!(should_cache(&n, bounds), "an unlinked kind keeps the pre-wiring behaviour");
        let mut b = Npc::new(NpcKind::Zombie, 1000.0, 1000.0, 1, 0.0);
        b.extra_value = 2_000;
        b.boss = true;
        assert!(!should_cache(&b, bounds), "the live NPC.boss field gates too");
    }

    /// c2269 (a05-385): the `RespawnEnemyID` fold table (`NPCID.cs:4470-4514`)
    /// maps segment families to their head and 0-rows produce no marker.
    #[test]
    fn respawn_enemy_id_folds_the_family_table() {
        assert_eq!(respawn_enemy_id(8), 7);
        assert_eq!(respawn_enemy_id(9), 7);
        assert_eq!(respawn_enemy_id(514), 513);
        assert_eq!(respawn_enemy_id(622), 621);
        assert_eq!(respawn_enemy_id(13), 0, "EoW segments produce no marker");
        assert_eq!(respawn_enemy_id(492), 0);
        // The Destroyer's 134/135/136 are 0 rows too (`NPCID.cs:4483-4485`):
        // `CacheEnemy` skips num == 0, so no marker is ever created for them.
        assert_eq!(respawn_enemy_id(134), 0);
        assert_eq!(respawn_enemy_id(135), 0);
        assert_eq!(respawn_enemy_id(136), 0);
        // DevourerBody/Tail 11/12 fold to the head 10 (`NPCID.cs:4494-4495`).
        assert_eq!(respawn_enemy_id(11), 10);
        assert_eq!(respawn_enemy_id(12), 10);
        assert_eq!(respawn_enemy_id(3), 3, "no row: identity");
    }

    #[test]
    fn hitbox_is_the_2160x1440_box_centered_on_the_spot() {
        let m = RevengeMarker {
            location: Vec2::new(1000.0, 2000.0),
            kind: NpcKind::Zombie,
            slime: SlimeVariant::Blue,
            npc_type: i32::from(crate::npc::wire_net_id(NpcKind::Zombie)),
            npc_ai_style: NpcKind::Zombie.ai_style() as i32,
            hp_percent: 1.0,
            base_value: 0.0,
            coins_value: 1_000,
            expiration_tick: 0,
            unique_id: 1,
            force_expire: false,
            spawned_from_statue: false,
            respawn_locked: false,
        };
        assert_eq!(
            m.hitbox(),
            [1000.0 - 1080.0, 2000.0 - 720.0, 2160.0, 1440.0]
        );
        // Fractional spots truncate toward zero like `(int)(center - size/2)`
        // (`Utils.cs:963`): 1000.75 - 1080 = -79.25 -> -79, 2000.75 - 720 =
        // 1280.75 -> 1280.
        let mut f = m.clone();
        f.location = Vec2::new(1000.75, 2000.75);
        assert_eq!(f.hitbox(), [-79.0, 1280.0, 2160.0, 1440.0]);
    }
}
