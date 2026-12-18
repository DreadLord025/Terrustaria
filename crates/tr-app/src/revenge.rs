//! The coin-loss revenge system — `CoinLossRevengeSystem.cs` + `RevengeMarker`
//! (`:36-58`) behind `NPC.RevengeManager` (`NPC.cs:6437`). The chain: the
//! player dies -> the coin items drop -> an enemy picks them up
//! (`WorldItem.cs:1125-1200`) into `NPC.extraValue` -> the enemy despawns
//! (`NPC.CheckActive` :78000-78002 caches the carrier when `extraValue >
//! 0`) -> the marker -> the player returns -> the spawn pass respawns the
//! carrier with the coins -> killing it drops them (`NPCLoot_DropMoney`
//! :79680 adds `extraValue`).
//!
//! The markers are SESSION-ONLY (network-synced, never world-saved;
//! `WorldGen.clearWorld` -> `RevengeManager.Reset()`, `WorldGen.cs:6980`) —
//! the port keeps a plain Vec on the App.

use crate::npc::{Npc, NpcKind};
use glam::Vec2;

/// `RevengeMarker.MinimumCoinsForCaching` (`:512`) — 10 silver.
pub(crate) const MIN_COINS_FOR_CACHING: u64 = 1_000;

/// `_hitbox`'s `EnemyBoxSize` (`:513`) — 2160x1440.
pub(crate) const ENEMY_BOX: [f32; 2] = [2160.0, 1440.0];

/// One cached carrier (`RevengeMarker`'s fields, `:36-58`).
#[derive(Clone, Debug)]
pub(crate) struct RevengeMarker {
    /// `_location` — the despawn spot, world pixels.
    pub location: Vec2,
    /// `_npcNetID`. The `RespawnEnemyID` 0 rows never reach here
    /// (`should_cache`); the variant-to-head remap (8/9 -> 7 …,
    /// `CoinLossRevengeSystem.cs:353-358`) is still unapplied — the marker
    /// stores the despawned kind straight (`world_sim/npcs.rs:10149`).
    pub kind: NpcKind,
    /// `_npcTypeAgainstDiscouragement` (`CoinLossRevengeSystem.cs:81`, ctor
    /// arg `npcType`): the live NPC type at cache time, distinct from the
    /// `RespawnEnemyID`-folded `_npcNetID`. `IsInvalid` reads it
    /// (`:100`) and `WouldNPCBeDiscouraged` uses the sibling ai style
    /// (a14-g19-4).
    pub npc_type: i32,
    /// `_npcAIStyleAgainstDiscouragement` (`:82`): the cached ai style used
    /// by `WouldNPCBeDiscouraged` (`:212-250`) instead of re-deriving it.
    pub npc_ai_style: i32,
    /// `_npcHPPercent` — the despawn life percent.
    pub hp_percent: f32,
    /// `_baseValue` — the NPC's own loot value (`npc.value`).
    pub base_value: f32,
    /// `_coinsValue` — the picked-up coins (`npc.extraValue`).
    pub coins_value: u64,
    /// `_expirationTime` — the absolute tick the marker expires at.
    pub expiration_tick: u64,
    /// `_uniqueID`.
    pub unique_id: u64,
    /// `_forceExpire` (`SetToExpire` on the discouragement path).
    pub force_expire: bool,
    /// `_spawnedFromStatue` (`:54`): stamped onto the respawned carrier
    /// (`:191` — `nPC.SpawnedFromStatue = this._spawnedFromStatue`).
    pub spawned_from_statue: bool,
    /// `RespawnAttemptLocked` (`:62`/`:437-441`): the one-attempt latch the
    /// player-inside-the-outer-box path sets, cleared when the player leaves
    /// (`:433`). A locked marker is skipped by `CheckRespawns` (`:437`).
    pub respawn_locked: bool,
}

impl RevengeMarker {
    /// `_hitbox` (`:86`/`:513`) — the despawn-spot-centered 2160x1440 box,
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

/// `_expirationCompCopper/Silver/Gold/Plat` (`:291-294`): 1c / 1s / 1g / 1p.
const COMP_COPPER: u64 = 1;
const COMP_SILVER: u64 = 100;
const COMP_GOLD: u64 = 10_000;
const COMP_PLAT: u64 = 1_000_000;

/// `Utils.GetLerpValue(from, to, v)` (`Utils.cs:315,342`): the unclamped
/// `(v - from) / (to - from)` — C#'s `clamped` parameter defaults to `false`.
fn get_lerp_value(from: u64, to: u64, v: u64) -> f32 {
    if to <= from {
        return 1.0;
    }
    (v as f32 - from as f32) / (to as f32 - from as f32)
}

/// The expiration add-on (`:161-176`, verbatim brackets): base 18000 ticks
/// (5 min) plus the value-scaled bracket — <1s: 0-1 min extra; <1g: 10-30
/// min; >=1p: 120 min; else `Lerp(108000, 216000, GetLerpValue(1s, 1g, v))`
/// — 30-60 min at 1g, extrapolating unclamped past 1.0 up to just under 1p
/// (~51.6 h). The last bracket's lerp bounds read the silver/gold comps in
/// this decompile (the noted artifact — ported verbatim).
pub(crate) fn expiration_addon(coin_value: u64) -> u64 {
    // `(int)` casts in the C# truncate toward zero; signed accumulation
    // keeps the sub-copper (coin_value == 0) case exact.
    let extra: i64 = if coin_value < COMP_SILVER {
        (3600.0
            * get_lerp_value(COMP_COPPER, COMP_SILVER, coin_value))
            as i64
    } else if coin_value < COMP_GOLD {
        (36000.0f32
            + 72000.0 * get_lerp_value(COMP_SILVER, COMP_GOLD, coin_value))
            as i64
    } else if coin_value >= COMP_PLAT {
        432_000
    } else {
        // The artifact bracket: the lerp bounds read the silver/gold comps
        // and `GetLerpValue` is unclamped (`:174`), so >=1-gold extrapolates.
        (108000.0f32
            + 108000.0 * get_lerp_value(COMP_SILVER, COMP_GOLD, coin_value))
            as i64
    };
    (extra + 18_000).max(0) as u64
}

/// The 8-kind boss proxy the `AnyDanger` / projectile arms use
/// (`world_sim/npcs.rs:59`, `projectile.rs:16175`). It is NOT `CacheEnemy`'s
/// gate: `should_cache` reads the per-kind `NPC.boss` table
/// (`Npc::is_boss_kind`, `npc.rs:3726` — all 21 `SetDefaults` rows).
pub(crate) const BOSS_KINDS: &[NpcKind] = &[
    NpcKind::EyeOfCthulhu,
    NpcKind::QueenBee,
    NpcKind::SkeletronHead,
    NpcKind::WallOfFlesh,
    NpcKind::Retinazer,
    NpcKind::Spazmatism,
    NpcKind::SkeletronPrime,
    // W4-d125: the Empress is a `boss = true` row (`NPC.cs:17202`) —
    // `CacheEnemy`'s boss gate (`CoinLossRevengeSystem.cs:347-371`)
    // refuses her coin marker.
    NpcKind::EmpressOfLight,
];

/// `NPCID.Sets.RespawnEnemyID` (`NPCID.cs:10134-10179`), keyed by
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
/// (`CoinLossRevengeSystem.cs:353-358`): the mapped net id (the id itself
/// when the table has no row), 0 = no marker.
pub(crate) fn respawn_enemy_id(net_id: i16) -> i16 {
    RESPAWN_ENEMY_ID
        .iter()
        .find(|(k, _)| *k == net_id)
        .map(|(_, v)| *v)
        .unwrap_or(net_id)
}

/// `CoinLossRevengeSystem.CacheEnemy`'s gates (`:347-371`): the bosses
/// (`npc.boss` — the per-kind `SetDefaults` table, `npc.rs:3726`), the
/// `RespawnEnemyID` 0 rows and the sub-10-silver carriers skip;
/// `CheckActive`'s gate (`:78000`) is the `extraValue > 0` driver.
///
/// Documented gaps (each needs a caller, not this file): the worm-tail arm
/// (`realLife != -1` — no `Npc` field), the rare arm (`rarity > 0` — no
/// field), the four world-edge insets (`Main.leftWorld … :349` — the bounds
/// are not on `Npc`; `world_sim/npcs.rs:10140`), the variant remap onto the
/// marker (`world_sim/npcs.rs:10149` stores the raw kind) and
/// `RevengeMarker.IsInvalid` (`:98-150` — needs the live event state in the
/// 60-tick sweep, `world_sim/npcs.rs:7460`).
pub(crate) fn should_cache(n: &Npc) -> bool {
    n.extra_value >= MIN_COINS_FOR_CACHING
        && !n.is_boss_kind()
        && respawn_enemy_id(crate::npc::wire_net_id(n.kind)) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiration_brackets_follow_the_lerp_table() {
        // `:161-176`: base 18000 (5 min) + the brackets — a sub-silver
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
        let mut n = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        n.extra_value = 999;
        assert!(!should_cache(&n), "9.99 silver skips");
        n.extra_value = 1_000;
        assert!(should_cache(&n));
        n.kind = NpcKind::EyeOfCthulhu;
        assert!(!should_cache(&n), "bosses skip");
    }

    #[test]
    fn hitbox_is_the_2160x1440_box_centered_on_the_spot() {
        let m = RevengeMarker {
            location: Vec2::new(1000.0, 2000.0),
            kind: NpcKind::Zombie,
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
