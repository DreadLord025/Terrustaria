//! The fishing bobber's flight and bite machine — `AI_061_FishingBobber`
//! (`Projectile.cs:54581-54786`), its water line (`:54788-54819`), the splash
//! (`:54821-54833`), the `FishingCheck` orchestration (`:20608-20620`) and the
//! death-side catch hand-off (`Kill`'s bobber arm `:73258-73266` →
//! `AI_061_FishingBobber_GiveItemToPlayer` `:54835-54888`). S1-P-i35.
//!
//! The pure roll/scan engine lives in `tr_core::fishing` (the attempt builder,
//! the drop-level/enemy/item rolls, the bite accumulator, the pull decision,
//! the bait roll and the catch stacks); this module is the per-tick state
//! machine that drives it and the pool/world-sim wiring.
//!
//! The arm cannot see the App (the pool iterates one slot), so the player /
//! world / zone reads `FishingCheck` needs ride a per-tick [`BobberInputs`]
//! snapshot the world sim feeds through [`crate::projectile::ProjectilePool::
//! set_bobber_inputs`] (the `set_disco` precedent). The catch hand-off and the
//! splash ride back out as pool drains (`wants_mark_spawn` intent pattern).
//!
//! Deviations (ANALYSIS "Fishing rod (S1-P-i35)"):
//! - A04-0161: the arm head probes the liquid flags as a read-only SHADOW
//!   for the AI's physics reads (the C# `Update` wet machine sets them AFTER
//!   the AI, `:16790-17007`, on the pre-move box). The authoritative slot
//!   flags stay the previous tick's `wet_block` result so the post-AI
//!   `wet_block` fires the entry/exit edge on the pre-move box, and
//!   `bobber_movement` is deferred (`DeferredHandleMove::BobberMovement`) to
//!   run after wet/`Shimmer()` like `HandleMovement` (`:17023-17025`).
//! - `SpawnFakeFishInWater` (`:20498-20606`): the particle bodies are skipped
//!   (the dust/particle-skip convention) but its full `Main.rand` draw census
//!   (`Next(5)`/`Next(10)`/... — ported in p00725) runs from
//!   `fishing::spawn_fake_fish_in_water` before the `FishingCheck` hit roll,
//!   so the `UpdateProjectiles` stream matches the C#.
//! - The sonar popup (`PopupText.AssignAsSonarText`) is a draw seam with no
//!   port consumer; the `SoundID.SonarPotion` trackable cue IS ported
//!   (S1-E-21h d75 part 2): it queues on `wants_sound` (id 42, style 311)
//!   inside the bite arms (one per landed roll; a both-land tick's second cue
//!   rides `wants_sound_extra`) and rides the pool's sound drain — the
//!   `GetRandomPitch` NextFloat is audio-only, case 42 draws nothing.
//! - The chum-bucket book LANDED in the W4-d17 doc-sweep: the pool's
//!   pending/last-frame maps (`ChumBucketProjectileHelper.cs`) feed
//!   `chumsInWater` through the pond scan, and `ReduceRemainingChumsInPool`
//!   (`:54635`) rides the `wants_chum_reduce` intent to the dispatcher.
//! - The blood-moon fish enemies (586/587/618/620/621) and the red town slime
//!   (682) have no `NpcKind` rows: the enemy ROLL runs verbatim (RNG order)
//!   but the actual spawn is skipped for the unported kinds; the 682 pull
//!   still raises `unlockedSlimeRedSpawn` (`Player.cs:52429-52432`). The Duke
//!   Fishron (370) IS ported and spawns.
//! - The shimmer arm's `AddBuff(353, 60)` grant (`Projectile.cs:54670-
//!   54675`: `if (shimmerWet) { if (Main.myPlayer == owner) Main.player
//!   [owner].AddBuff(353, 60); ... }` — every wet+shimmer tick before the
//!   `localAI[2]` latch) rides the `wants_shimmered_buff` intent: the arm
//!   cannot reach the player, so the world-sim pass drains it into
//!   `player.buffs.add_buff(353, 60)` gated on `p.owner == local_owner`.
//!   The `localAI[2]` latch + sound 19/2 ride `wants_splash`.
//!
//! CODE-ONLY MODE (S1-P-i35): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked); every expected value is hand-derived from the
//! cited C# lines.

use std::sync::OnceLock;

use tr_core::fishing::{
    self, AttemptInputs, AttemptRefusal, FishDropRuleList, FishingContext,
};
use tr_core::loot::DropRng;
use tr_core::World;

use crate::projectile::{Projectile, BOBBER_KINDS};

/// `ItemID.Count` (`ItemID.cs:14861`) — the kill hook's upper bound on the
/// caught item id (`Projectile.cs:73261`).
const ITEM_ID_COUNT: f32 = 6196.0;

/// The per-tick player/world/zone snapshot `AI_061` + `FishingCheck` read out
/// of `Main.player[owner]` / `Main` / the scene metrics. The world sim builds
/// it once per projectile pass and hands it to the pool.
#[derive(Clone, Copy, Debug, Default)]
pub struct BobberInputs {
    // The kill gates (`Projectile.cs:54587-54602`).
    /// `player.inventory[selectedItem].fishingPole`.
    pub held_pole_power: i32,
    /// `player.inventory[selectedItem].shoot` (0 when the held item shoots
    /// nothing).
    pub held_shoot: u16,
    /// `player.CCed`.
    pub cced: bool,
    /// `player.noItems` (`Projectile.cs:54587` — the Cursed debuff 23).
    pub no_items: bool,
    /// `player.pulley`.
    pub pulley: bool,
    /// `player.dead`.
    pub dead: bool,
    /// `Main.myPlayer` — the local machine's player id. The C# gates the
    /// owner-hitbox kill (`:54653`) and the bite accumulator (`:54749`) on
    /// `Main.myPlayer == owner`, and `Update` runs `AI_061` only on the
    /// owner's machine. `bobber_step` is called for every aiStyle-61 slot with
    /// the LOCAL player's snapshot, so a slot whose owner differs must not
    /// count a bite or be killed against that player (`a06-x106-1`).
    pub local_owner: u8,
    // `GetFishingConditions` (`Player.cs:42176-42206`).
    /// `FinalFishingLevel` — the bite accumulator's level (`:54751`).
    pub final_level: i32,
    /// `BaitItemType`.
    pub bait_type: u16,
    /// `PoleItemType`.
    pub pole_type: u16,
    // The submerged-player gate (`:20624`).
    /// `Main.player[owner].wet`.
    pub player_wet: bool,
    /// `RotatedRelativePoint(MountedCenter).Y`.
    pub player_mounted_y: f32,
    // The attempt builder's scalars (`:20635-20708`).
    /// `Main.player[owner].luck`.
    pub luck: f32,
    /// `Main.player[owner].cratePotion`.
    pub crate_potion: bool,
    /// `Main.player[owner].sonarPotion` (the popup is a skipped draw seam).
    pub sonar_potion: bool,
    /// `Main.player[owner].accLavaFishing`.
    pub acc_lava_fishing: bool,
    /// `Main.notTheBeesWorld`.
    pub not_the_bees: bool,
    /// `Main.remixWorld`.
    pub remix: bool,
    // The enemy roll's world flags (`:20831-20858`).
    pub blood_moon: bool,
    pub day_time: bool,
    pub hard_mode: bool,
    /// `NPC.unlockedSlimeRedSpawn`.
    pub unlocked_slime_red_spawn: bool,
    /// `NPC.AnyNPCs(370)` — a living Duke Fishron.
    pub duke_alive: bool,
    // The quest probe (`:21520-21535`).
    pub quest_item: i32,
    pub player_has_quest_item: bool,
    /// `NPC.AnyNPCs(369)` — a living Angler.
    pub angler_alive: bool,
    pub angler_quest_finished: bool,
    // `PrepareFishingContext`'s zone lanes (`:20884-20935`).
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_dungeon: bool,
    pub zone_desert: bool,
    pub zone_hallow: bool,
    pub zone_glowshroom: bool,
    pub zone_beach: bool,
    /// `Main.downedBoss3` (Skeletron) — the dungeon gate.
    pub downed_boss3: bool,
    /// `NPC.combatBookWasUsed`.
    pub combat_book_was_used: bool,
}

/// `ItemID.Sets.IsLavaBait` (`ItemID.cs:1306`): the three lava baits.
fn is_lava_bait(bait: u16) -> bool {
    matches!(bait, 4849 | 4845 | 4847)
}

/// `ItemID.Sets.CanFishInLava` (`ItemID.cs:1305`): the Hotline pole 2422.
fn pole_fishes_lava(pole: u16) -> bool {
    pole == 2422
}

/// The vanilla drop table, built once (`GameContentFishDropPopulator.Populate`,
/// the 158 rules). `FishingCheck` walks it on every bite.
fn vanilla_rules() -> &'static FishDropRuleList {
    static RULES: OnceLock<FishDropRuleList> = OnceLock::new();
    RULES.get_or_init(fishing::vanilla_drop_rules)
}

/// One tick of `AI_061_FishingBobber` (`Projectile.cs:54581-54786`). `owner`
/// is the owner player's centre (`Main.player[owner].Center`); `None` = no
/// player link (the orphan bobber kills). `rng` is the pool's
/// `UpdateProjectiles` stream (`Main.cs:17775`). `chums_at` is the pool's
/// last-frame chum book (`GetChumsInLocation`, the W4-d17 doc-sweep — the
/// pond scan sums it into `chums_in_water`, `:21603`). Returns `true` when the
/// caller must schedule movement — always, including the kill tick: C#
/// `Update` runs `HandleMovement` after `AI()` and only then checks `!active`
/// (`:17025-17040`).
pub(crate) fn bobber_step(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    inputs: &BobberInputs,
    rng: &mut dyn DropRng,
    chums_at: &dyn Fn(i32, i32) -> i32,
) -> bool {
    // `:54584` — the glow-bobber family ignores the shoot-mismatch gate.
    let glow = (986..=993).contains(&p.kind);
    // `:54585` — the life refresh (the bobber never times out while held).
    p.time_left = 60;
    // A slot owned by another player reads `Main.player[owner]` in C#
    // (`:54583`); this client snapshots only the local player, so the
    // AI_061 kill gates/physics must not run against that snapshot
    // (`a06-x106-1`). Leave the foreign slot alive for movement integration.
    if p.owner != inputs.local_owner {
        return true;
    }
    // A04-0161 / `Projectile.cs:16785-17025` — the head probe is a READ-ONLY
    // shadow for the AI's liquid reads (the documented fresh read); the
    // slot's authoritative wet flags stay the previous tick's `wet_block`
    // result, which the post-AI `wet_block` compares against the fresh probe
    // on the PRE-move box (`:16806-16851`; `bobber_movement` is deferred to
    // run after it, the `HandleMovement` position `:17025`).
    let (wet_now, honey_now, shimmer_now, lava_now) = peek_wet(p, world);
    // `:54587-54607` — the kill gates.
    let kill = inputs.held_pole_power == 0
        || inputs.cced
        || inputs.no_items
        || (inputs.held_shoot != p.kind && !glow)
        || inputs.pulley
        || inputs.dead;
    if kill {
        // `:54605-54606` — `Kill(); return;` exits AI() only: `Update` still
        // runs `HandleMovement` on the death tick (`:17025`), so the caller
        // must still schedule movement (return true) even though the slot is
        // inactive.
        p.active = false;
        p.time_left = 0;
        return true;
    }
    let Some((pcx, pcy)) = owner else {
        p.active = false;
        p.time_left = 0;
        return true;
    };
    // `:54609-54616` — a reeled catch clears localAI[1] + splashes.
    if p.ai[1] > 0.0 && p.local_ai[1] != 0.0 {
        p.local_ai[1] = 0.0;
        if !lava_now && !honey_now {
            do_a_splash(p);
        }
    }
    // `:54617-54658` — the reel state (ai[0] >= 1).
    if p.ai[0] >= 1.0 {
        if p.ai[0] == 2.0 {
            p.ai[0] += 1.0;
            // `SoundID.Item17` (`:54622`) — the reel cue.
            p.wants_sound = Some((2, 17, p.pos.x, p.pos.y, 0.0, 1.0));
            if !lava_now && !honey_now {
                do_a_splash(p);
            }
        }
        if p.local_ai[0] < 100.0 {
            p.local_ai[0] += 1.0;
        }
        if p.frame_counter == 0 {
            p.frame_counter = 1;
            // `ReduceRemainingChumsInPool` (`:54635`) — the W4-d17
            // doc-sweep landed the book: the pool-side reduction rides
            // this intent (the arm cannot see the sibling chum slots).
            p.wants_chum_reduce = true;
        }
        p.tile_collide = false;
        let (cx, cy) = p.center();
        let mut dx = pcx - cx;
        let mut dy = pcy - cy;
        let mut dist = (dx * dx + dy * dy).sqrt();
        if dist > 3000.0 {
            // `:54643-54645` — `Kill()` does NOT return: the velocity lerp /
            // rotation and the hitbox intersect below still run on this tick.
            p.active = false;
            p.time_left = 0;
        }
        // `:54647-54651` — the velocity lerp toward the owner at 15.9/dist.
        dist = 15.9 / dist;
        dx *= dist;
        dy *= dist;
        p.vel.x = (p.vel.x * 9.0 + dx) / 10.0;
        p.vel.y = (p.vel.y * 9.0 + dy) / 10.0;
        p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
        // `:54651-54656` — the owner hitbox intersect kills, gated on
        // `Main.myPlayer == owner` (the catch rides the pool's death hook).
        // Both rects are the C# `Hitbox`
        // (`new Rectangle((int)position.X, (int)position.Y, width, height)`),
        // so the fractional coordinates are int-truncated before the
        // strict-edge test (F6).
        let px = (pcx - crate::player::WIDTH * 0.5) as i32;
        let py = (pcy - crate::player::HEIGHT * 0.5) as i32;
        if p.owner == inputs.local_owner
            && intersects(
                p.pos.x as i32,
                p.pos.y as i32,
                p.w as i32,
                p.h as i32,
                px,
                py,
                crate::player::WIDTH as i32,
                crate::player::HEIGHT as i32,
            )
        {
            p.active = false;
            p.time_left = 0;
        }
        // Return true: `Update` runs HandleMovement before `if (!active) return`
        // (`:17025-17040`), even when the reel/hitbox killed the slot.
        return true;
    }
    // `:54659-54667` — the cast state: the rotation faces the owner, and a
    // >900 px line snaps to the reel.
    let (cx, cy) = p.center();
    let dx = pcx - cx;
    let dy = pcy - cy;
    p.rot = dy.atan2(dx) + 1.57;
    if (dx * dx + dy * dy).sqrt() > 900.0 {
        p.ai[0] = 1.0;
    }
    // `:54668-54736` — the wet/dry physics.
    let mut settled = false;
    if wet_now {
        // `:54668-54681` — the shimmer arm: `shimmerWet` grants the owner
        // buff 353 (Shimmered) for 60 ticks EVERY wet+shimmer tick while
        // `Main.myPlayer == owner` (`:54672-54675`), then the `localAI[2]`
        // latch + sound 19 style 2 (`:54676-54680`). The arm cannot reach
        // the player, so the grant rides the `wants_shimmered_buff` intent
        // to the world-sim drain (`player.buffs.add_buff(353, 60)`).
        if shimmer_now {
            if p.owner == inputs.local_owner {
                p.wants_shimmered_buff = true;
            }
            if p.local_ai[2] == 0.0 {
                p.local_ai[2] = 1.0;
                // `SoundEngine.PlaySound(19, x, y, 2)` (`:54679`) — the
                // splash family, style 2 (the shimmer cut), at the PLAYER's
                // `position` top-left (the C# reads `Main.player[owner].
                // position`, int-truncated — not the owner's centre) (F5).
                let ox = (pcx - crate::player::WIDTH * 0.5) as i32 as f32;
                let oy = (pcy - crate::player::HEIGHT * 0.5) as i32 as f32;
                p.wants_splash = Some((2, ox, oy));
            }
        }
        p.rot = 0.0;
        p.vel.x *= 0.9;
        if p.vel.y > 0.0 {
            p.vel.y *= 0.5;
        }
        let water_line = fishing::bobber_water_line(
            world,
            (cx / 16.0) as i32,
            (cy / 16.0) as i32,
            p.pos.y,
            p.h,
        );
        if cy > water_line {
            p.vel.y -= 0.1;
            if p.vel.y < -8.0 {
                p.vel.y = -8.0;
            }
            if cy + p.vel.y < water_line {
                p.vel.y = water_line - cy;
            }
        } else {
            p.vel.y = water_line - cy;
        }
        if (-0.01..=0.01).contains(&p.vel.y) {
            settled = true;
        }
    } else {
        if p.vel.y == 0.0 {
            p.vel.x *= 0.95;
        }
        p.vel.x *= 0.98;
        p.vel.y += 0.2;
        if p.vel.y > 15.9 {
            p.vel.y = 15.9;
        }
    }
    // `:54737-54740` — the Truffle Worm bait warning for the local owner:
    // every tick that reaches the settled test (before the `ai[1]` override)
    // writes `displayedFishingInfo = GameUI.FishingWarning`.
    if p.owner == inputs.local_owner && inputs.bait_type == 2673 {
        p.wants_fishing_info = Some(FishingInfoText::FishingWarning);
    }
    // `:53816-53819` — a running bite countdown counts as settled.
    if p.ai[1] != 0.0 {
        settled = true;
    }
    if !settled {
        return true;
    }
    // `:53824-53842` — the bite accumulator (`ai[1] == 0`, local owner only:
    // the C# gates it on `Main.myPlayer == owner`, `:54749`).
    if p.ai[1] == 0.0 && p.owner == inputs.local_owner {
        let t = fishing::accumulate_bite(p.local_ai[1], inputs.final_level, rng);
        p.local_ai[1] = t;
        if p.local_ai[1] > 660.0 {
            p.local_ai[1] = 0.0;
            fishing_check(p, world, inputs, rng, chums_at);
        }
    } else if p.ai[1] < 0.0 {
        // `:53843-53860` — the negative-countdown kick + advance.
        let (ai1, la1, kick, net) =
            fishing::bite_kick(p.ai[1], p.local_ai[1], p.vel.y, honey_now, rng);
        if let Some((vx, vy)) = kick {
            p.vel.x = vx;
            p.vel.y = vy;
            p.wet = false;
            p.lava_wet = false;
            p.honey_wet = false;
        }
        p.ai[1] = ai1;
        p.local_ai[1] = la1;
        if net {
            p.net_update = true;
        }
    }
    true
}

/// The `Player.displayedFishingInfo` texts the bobber writes
/// (`Projectile.cs:54737-54740` in `AI_061` and
/// `:20641`/`:20648`/`:20676`/`:20698` in `TryBuildFishingContext`). The arm
/// parks the row on the projectile; the world-sim pass drains it into
/// `Player.displayed_fishing_info` via [`FishingInfoText::format`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FishingInfoText {
    /// `GameUI.NotEnoughWater` (`:20641`).
    NotEnoughWater,
    /// `GameUI.FishingWarning` (`:20648`, `:54739`).
    FishingWarning,
    /// `GameUI.FishingPower` (`:20676`): `fisher.fishingLevel` after the
    /// chum bonuses, before the quality/luck scaling.
    FishingPower(i32),
    /// `GameUI.FullFishingPower` (`:20698`): the level after the quality
    /// scaling and `-Math.Round(waterQuality * 100f)` as the percent arg.
    FullFishingPower(i32, i32),
}

impl FishingInfoText {
    /// `Language.GetTextValue` of the row at the C# write site.
    pub fn format(self) -> String {
        match self {
            FishingInfoText::NotEnoughWater => crate::lang::game_ui("NotEnoughWater"),
            FishingInfoText::FishingWarning => crate::lang::game_ui("FishingWarning"),
            FishingInfoText::FishingPower(level) => crate::lang::game_ui_fmt("FishingPower", level),
            FishingInfoText::FullFishingPower(level, pct) => crate::lang::text_args(
                "GameUI.FullFishingPower",
                &[level.to_string(), pct.to_string()],
            ),
        }
    }
}

/// `FishingCheck` (`Projectile.cs:20583-20595`): the attempt builder, the
/// fake-fish draw census (particles skipped), the hit roll and the results.
/// The RNG draw order is the C#'s verbatim.
/// `chums_at` is the pool's last-frame chum book — `GetFishingPondState`
/// sums it into `chumsInWater` (`:21599`, the W4-d17 doc-sweep).
fn fishing_check(
    p: &mut Projectile,
    world: &World,
    inputs: &BobberInputs,
    rng: &mut dyn DropRng,
    chums_at: &dyn Fn(i32, i32) -> i32,
) {
    let (cx, cy) = p.center();
    let x = (cx / 16.0) as i32;
    let y = (cy / 16.0) as i32;
    // `:20609` — the pond scan's chum out-param (the +11/+6/+3 bonuses
    // below read it, `:20638-20649`).
    let chums = fishing::get_fishing_pond_state_chums(world, x, y, chums_at).chums_in_water;
    let can_lava = pole_fishes_lava(inputs.pole_type)
        || is_lava_bait(inputs.bait_type)
        || inputs.acc_lava_fishing;
    let mut zones = FishingContext {
        zone_corrupt: inputs.zone_corrupt,
        zone_crimson: inputs.zone_crimson,
        zone_jungle: inputs.zone_jungle,
        zone_snow: inputs.zone_snow,
        zone_dungeon: inputs.zone_dungeon,
        zone_desert: inputs.zone_desert,
        zone_hallow: inputs.zone_hallow,
        zone_glowshroom: inputs.zone_glowshroom,
        zone_beach: inputs.zone_beach,
        downed_boss3: inputs.downed_boss3,
        hard_mode: inputs.hard_mode,
        remix_world: inputs.remix,
        not_the_bees_world: inputs.not_the_bees,
        blood_moon: inputs.blood_moon,
        combat_book_was_used: inputs.combat_book_was_used,
        world_width: world.width,
        ..Default::default()
    };
    let attempt_inputs = AttemptInputs {
        player_wet: inputs.player_wet,
        bobber_center_y: cy,
        player_mounted_y: inputs.player_mounted_y,
        not_the_bees: inputs.not_the_bees,
        remix: inputs.remix,
        base_level: inputs.final_level,
        bait_type: inputs.bait_type,
        can_fish_in_lava: can_lava,
        luck: inputs.luck,
        crate_potion: inputs.crate_potion,
        chums_in_water: chums,
        duke_alive: inputs.duke_alive,
        quest_item: inputs.quest_item,
        player_has_quest_item: inputs.player_has_quest_item,
        angler_alive: inputs.angler_alive,
        angler_quest_finished: inputs.angler_quest_finished,
    };
    match fishing::try_build_fishing_attempt(world, x, y, p.pos.y, &attempt_inputs, &mut zones, rng) {
        // `:20639-20643` — fewer than 75 water tiles shows NotEnoughWater.
        Err(AttemptRefusal::NotEnoughWater) => {
            p.wants_fishing_info = Some(FishingInfoText::NotEnoughWater);
        }
        // `:20620-20631` — the Truffle Worm's duke arm writes the countdown;
        // `:20646-20648` wrote the warning for both arm outcomes.
        Err(AttemptRefusal::TruffleWorm { duke_arm: true }) => {
            p.wants_fishing_info = Some(FishingInfoText::FishingWarning);
            p.ai[1] = rng.next_range(-180, -60) as f32 - 100.0;
            p.local_ai[1] = 1.0;
            p.local_ai[2] = 2673.0;
            p.net_update = true;
        }
        Err(AttemptRefusal::TruffleWorm { duke_arm: false }) => {
            p.wants_fishing_info = Some(FishingInfoText::FishingWarning);
        }
        // `:20599-20602` (submerged player) and `:20659-20662` (zero level)
        // return before any `displayedFishingInfo` write.
        Err(_) => {}
        Ok(attempt) => {
            // `:20676` / `:20696-20698` — the displayed fishing power text:
            // the level after the chum bonuses (+11/+6/+3) is written first,
            // then overwritten with FullFishingPower when the pond is below
            // the needed size (the level then scaled by the quality, before
            // the luck rolls — reconstructed from the attempt inputs the
            // way the C# computes them).
            let mut level = inputs.final_level
                + if chums > 0 { 11 } else { 0 }
                + if chums > 1 { 6 } else { 0 }
                + if chums > 2 { 3 } else { 0 };
            let mut info = FishingInfoText::FishingPower(level);
            if attempt.water_tiles_count < attempt.water_needed {
                let quality = attempt.water_tiles_count as f32 / attempt.water_needed as f32;
                if quality < 1.0 {
                    level = (level as f32 * quality) as i32;
                }
                let water_quality = 1.0 - quality;
                // `Math.Round` is banker's rounding on the f64-widened
                // product (`fisher.waterQuality * 100f`).
                let pct = ((water_quality * 100.0) as f64).round_ties_even() as i32;
                info = FishingInfoText::FullFishingPower(level, -pct);
            }
            p.wants_fishing_info = Some(info);
            // `:20613` — `SpawnFakeFishInWater`: its `Main.rand` draw census
            // runs before the hit roll (the particles stay skipped).
            fishing::spawn_fake_fish_in_water(world, &zones, vanilla_rules(), x, y, rng);
            // `:20589-20591` — the hit roll.
            if fishing::fishing_check_roll(attempt.fishing_level, rng) {
                let res = fishing::set_fishing_check_results(
                    &attempt,
                    &zones,
                    vanilla_rules(),
                    inputs.bait_type,
                    inputs.pole_type,
                    inputs.blood_moon,
                    inputs.day_time,
                    inputs.hard_mode,
                    inputs.unlocked_slime_red_spawn,
                    is_lava_bait(inputs.bait_type),
                    inputs.acc_lava_fishing,
                    // A04-0032 / `:20869-20879` — `FishingCheck_RollItemDrop`'s
                    // sonar branch's `Main.rand` draws ride the caller stream.
                    inputs.sonar_potion,
                    rng,
                );
                p.ai[1] = res.ai1;
                p.local_ai[1] = res.local_ai1;
                p.local_ai[2] = res.local_ai2;
                if res.net_update {
                    p.net_update = true;
                }
                // S1-E-21h d75 part 2 — the sonar bite cues + popup intents
                // (`:20773-20779`/`:20789-20793`): the cue sounds ride
                // `wants_sound*`, the popup text rides `wants_sonar_*` to the
                // world-sim PopupText pool (SonarAlert).
                sonar_bite_cues(p, inputs.sonar_potion, res.rolled_item, res.rolled_enemy);
                // W4-c36 — `:20798-20801`: the lava-fishing achievement
                // queues for the world-sim drain (the pool carries no
                // manager — the `wants_splash` convention).
                if res.lava_fishing_achievement {
                    p.wants_lava_fishing_achievement = true;
                }
                // The sonar popup + cue (`:20773-20793`) now both ride their
                // intents (`wants_sonar_*` / `wants_sound*`).
            }
        }
    }
}

/// `AI_061_FishingBobber_DoASplash` (`Projectile.cs:54821-54833`): the 100
/// water dusts emit in the pool's aiStyle-61 arm right after `bobber_step`
/// ([`splash_dusts`], `wants_splash_dusts` counts the calls this tick); the
/// sound 19 style 0 rides the pool's splash drain.
fn do_a_splash(p: &mut Projectile) {
    p.wants_splash = Some((0, p.pos.x, p.pos.y));
    p.wants_splash_dusts = p.wants_splash_dusts.saturating_add(1);
}

/// `AI_061_FishingBobber_DoASplash`'s dust loop (`Projectile.cs:54823-54831`):
/// 100 × `Dust.NewDust(position - (6, 10), width + 12, 24, Dust.dustWater())`
/// on the pass stream, then `velocity.Y -= 4f`, `velocity.X *= 2.5f`,
/// `scale = 0.8f`, `alpha = 100`, `noGravity = true` per dust.
pub(crate) fn splash_dusts(
    p: &Projectile,
    world: &World,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    water_style: i32,
) {
    let dust_type = tr_core::particles::dust_water(water_style);
    let pos = glam::Vec2::new(p.pos.x - 6.0, p.pos.y - 10.0);
    let width = p.w as i32 + 12;
    for _ in 0..100 {
        let idx = dust.new_dust(
            &mut crate::projectile_dust::ProjDustRng(&mut *rng),
            ctx,
            world,
            pos,
            width,
            24,
            dust_type,
            0.0,
            0.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
        let d = dust.slot_mut(idx);
        d.velocity.y -= 4.0;
        d.velocity.x *= 2.5;
        d.scale = 0.8;
        d.alpha = 100;
        d.no_gravity = true;
    }
}

/// The sonar potion popup intent (`Projectile.cs:20773-20777` item arm /
/// `:20789-20791` enemy arm): the rolled item id or enemy net id at the
/// bobber's `Center`, drained by the world sim into
/// `popup_text::Context::SonarAlert` + `AssignAsSonarText`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SonarPopup {
    Item { id: u16, x: f32, y: f32 },
    Enemy { id: i32, x: f32, y: f32 },
}

/// S1-E-21h d75 part 2 — `SetFishingCheckResults`'s sonar cues
/// (`Projectile.cs:20778` item arm / `:20792` enemy arm): `SoundID.SonarPotion`
/// (id 42, style 311 — the `Sounds/Custom/sonar_potion` trackable,
/// `SoundID.cs:1740`) at `base.position`, ONE independent play per landed
/// roll. The single `wants_sound` slot folds a same-tick pair, so when both
/// rolls land the ENEMY cue (the later statement) rides
/// `wants_sound_extra` — both drain into `pending_proj_sounds` and play, i.e.
/// two plays, matching the two `PlaySound` calls. The style's
/// `GetRandomPitch` NextFloat (variance 0.03) is audio-only and case 42
/// draws nothing from the pass stream. The matching sonar popups ride
/// `wants_sonar_item` / `wants_sonar_enemy` to the world-sim PopupText pool.
fn sonar_bite_cues(p: &mut Projectile, sonar: bool, rolled_item: u16, rolled_enemy: i32) {
    if !sonar {
        return;
    }
    let cue = (42, 311, p.pos.x, p.pos.y, 0.0, 1.0);
    if rolled_item > 0 {
        p.wants_sound = Some(cue);
        p.wants_sonar_item = rolled_item;
    }
    if rolled_enemy > 0 {
        p.wants_sonar_enemy = rolled_enemy;
        // The enemy arm's own `PlaySound(12)`/`PlaySound(42)` (`:20792`), not
        // a replacement of the item arm's: both play when both rolls landed.
        if rolled_item > 0 {
            p.wants_sound_extra = Some(cue);
        } else {
            p.wants_sound = Some(cue);
        }
    }
}

/// The kill hook's catch hand-off (`Projectile.cs:71986-71994` →
/// `GiveItemToPlayer` `:53907-53958`): when a bobber dies carrying a reeled
/// item (`0 < ai[1] < ItemID.Count`), roll its stack and queue the catch;
/// `ai[1]` zeroes either way. Returns `(item, stack)` for the pool to drain.
/// `level` is the owner's `GetFishingConditions().FinalFishingLevel`.
pub(crate) fn kill_hook(p: &mut Projectile, level: i32, rng: &mut dyn DropRng) -> Option<(u16, i32)> {
    let mut out = None;
    if p.ai[1] > 0.0 && p.ai[1] < ITEM_ID_COUNT {
        let item = p.ai[1] as u16;
        let stack = fishing::catch_stack(item, level, rng);
        out = Some((item, stack));
    }
    p.ai[1] = 0.0;
    out
}

/// `Collision.WetCollision` (`Collision.cs:1572-1651`) + `LavaCollision`
/// (`:1653-1684`) folded into one pure probe: `(wet, honey, shimmer, lava)`
/// for the slot's current box — the inset rectangle for wet/honey/shimmer,
/// the FULL box for lava. A04-0161 — the bobber arm reads this as a shadow
/// at the AI head without clobbering the authoritative previous-tick flags
/// the post-AI `wet_block` compares against (`Projectile.cs:16806-16851`).
fn peek_wet(p: &Projectile, world: &World) -> (bool, bool, bool, bool) {
    // `WetCollision` returns on the FIRST overlapping cell: the honey/shimmer
    // out-flags come from that one cell (`:1613-1624`) and a dry sloped tile
    // with liquid directly above it still counts as wet (`:1626-1646`). The
    // authoritative port is `player::wet_collision_flags` (F1-19); the copy
    // that lived here dropped both branches (F1/F2, audit 486).
    let (wet, honey, shimmer) =
        crate::player::wet_collision_flags(world, p.pos.x, p.pos.y, p.w, p.h);
    // `LavaCollision` (`:1653-1684`) is a separate scan over the FULL box
    // (no inset, unlike `WetCollision`); its lava flag is independent of wet.
    let lava = crate::player::lava_collision(world, p.pos.x, p.pos.y, p.w, p.h);
    (wet, honey, shimmer, lava)
}

/// [`peek_wet`] written into the slot's four flags (`Collision.WetCollision`
/// + `LavaCollision` of the slot's current box).
/// `pub(crate)`: the aiStyle-25 boulder arm probes at its head the same way
/// (W4-d3).
/// `pub(crate)` since W4-d4: the beach-ball arm (aiStyle 32) reads the same
/// probe at its tick head (the one-tick-lag convention, ANALYSIS "Fishing
/// rod (S1-P-i35)").
/// W4-d17: `pub(crate)` — the chum arm (aiStyle 163) probes at its tick head
/// (the same one-tick-lag stand-in the bobber records, ANALYSIS).
pub(crate) fn probe_wet(p: &mut Projectile, world: &World) {
    let (wet, honey, shimmer, lava) = peek_wet(p, world);
    p.wet = wet;
    p.honey_wet = honey;
    p.shimmer_wet = shimmer;
    p.lava_wet = lava;
}

/// `Rectangle.Intersects` — the axis-aligned box overlap over the C#
/// int `Hitbox` rects (strict edges, half-open).
fn intersects(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
}

/// Whether a kind is a fishing bobber (the aiStyle-61 dispatch gate).
pub(crate) fn handles(kind: u16) -> bool {
    BOBBER_KINDS.contains(&kind)
}

/// `HandleMovement`'s aiStyle-61 blocked-move arm (`Projectile.cs:19615-19625`,
/// W4-d7 F1): a blocked X reflects at 0.3 (`velocity.X = lastVelocity.X *
/// -0.3`); a blocked Y reflects at 0.3 ONLY when `lastVelocity.Y > 1` (a slow
/// rise/fall just stops). NO `Kill()` — the bobber bounces off the tile, it
/// does not die on contact (the `kill_step` kill-on-tile stand-in this
/// replaces). The wiring caller invokes it when the collision pass changed
/// the velocity, with the pre-collision velocity.
pub(crate) fn bobber_bounce(p: &mut Projectile, last_vel: glam::Vec2) {
    if p.vel.x != last_vel.x {
        p.vel.x = last_vel.x * -0.3;
    }
    if p.vel.y != last_vel.y && last_vel.y > 1.0 {
        p.vel.y = last_vel.y * -0.3;
    }
}

// --- S1-P-i35 witnesses (WRITTEN NOT RUN — code-only mode) -----------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::BOBBER_WOODEN;
    use tr_core::tile_light::FastRandom;

    fn bobber(x: f32, y: f32) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = BOBBER_WOODEN;
        p.owner = 0;
        p.w = 14.0;
        p.h = 14.0;
        p.pos = glam::Vec2::new(x, y);
        p
    }

    fn world() -> World {
        World::new("t".into(), 1200, 400)
    }

    fn inputs() -> BobberInputs {
        BobberInputs {
            held_pole_power: 5,
            held_shoot: BOBBER_WOODEN,
            final_level: 100,
            bait_type: 2674,
            pole_type: 2289,
            ..Default::default()
        }
    }

    #[test]
    fn the_kill_gates_drop_the_bobber() {
        // `:53664-53684`: no held pole / CC / pulley / dead kills.
        let w = world();
        let mut rng = FastRandom::new(1);
        let mut ins = inputs();
        let mut p = bobber(100.0, 100.0);
        ins.held_pole_power = 0;
        assert!(bobber_step(&mut p, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0));
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
        // The shoot mismatch kills a plain bobber but not a glow one.
        let mut p = bobber(100.0, 100.0);
        ins.held_pole_power = 5;
        ins.held_shoot = 999;
        assert!(bobber_step(&mut p, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0));
        assert!(!p.active);
        let mut g = bobber(100.0, 100.0);
        g.kind = 986;
        assert!(bobber_step(&mut g, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0));
        assert!(g.active);
    }

    #[test]
    fn the_reel_state_flies_home_and_kills_on_intersect() {
        // `:53694-53733`: ai[0] >= 1 lerps toward the owner; the hitbox
        // intersect kills.
        let w = world();
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        let mut p = bobber(200.0, 100.0);
        p.ai[0] = 1.0;
        // Owner far enough not to intersect, the velocity lerps toward it.
        assert!(bobber_step(&mut p, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0));
        assert!(p.vel.x < 0.0, "pulled toward the owner at -x");
        assert!(!p.tile_collide);
        // Owner on top of the bobber: the intersect kills (movement still
        // scheduled on the death tick, `Projectile.cs:17025-17040`).
        let mut p2 = bobber(100.0, 100.0);
        p2.ai[0] = 1.0;
        assert!(bobber_step(&mut p2, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0));
        assert!(!p2.active);
    }

    #[test]
    fn the_cast_state_snaps_to_reel_past_900() {
        // `:53741-53744`: a >900 px line sets ai[0] = 1.
        let w = world();
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        let mut p = bobber(0.0, 0.0);
        p.pos = glam::Vec2::new(16.0, 16.0);
        bobber_step(&mut p, &w, Some((2000.0, 16.0)), &ins, &mut rng, &|_, _| 0);
        assert_eq!(p.ai[0], 1.0);
    }

    #[test]
    fn the_kill_hook_gives_the_reeled_item() {
        // `:71986-71994`: 0 < ai[1] < 6196 gives the item; ai[1] zeroes.
        let mut rng = FastRandom::new(1);
        let mut p = bobber(0.0, 0.0);
        p.ai[1] = 2300.0; // a plain fish — stack 1
        let catch = kill_hook(&mut p, 100, &mut rng);
        assert_eq!(catch, Some((2300, 1)));
        assert_eq!(p.ai[1], 0.0);
        // A negative ai[1] (an enemy / countdown) gives nothing.
        let mut p2 = bobber(0.0, 0.0);
        p2.ai[1] = -586.0;
        assert_eq!(kill_hook(&mut p2, 100, &mut rng), None);
        // An out-of-range id gives nothing.
        let mut p3 = bobber(0.0, 0.0);
        p3.ai[1] = 7000.0;
        assert_eq!(kill_hook(&mut p3, 100, &mut rng), None);
    }

    #[test]
    fn the_bite_accumulator_fires_fishing_check() {
        // `:53824-53842`: a settled bobber accumulates; >660 fires the check.
        // A dry bobber at rest (vel 0) over a big pond accumulates toward the
        // bite. Level 300 adds ~12-74/tick, so a few ticks cross 660.
        let mut w = world();
        for x in 20..60 {
            for y in 110..130 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let mut rng = FastRandom::new(3);
        let mut ins = inputs();
        ins.final_level = 300;
        // Gate V3: `bobber_step` computes velocity only (the pool integrates
        // position). To probe the SETTLED bite accumulator, park the bobber's
        // centre exactly on the water line: column 30, the pond's top row 110
        // (liquid 255) gives waterLine = (110+1)*16 − 255/16 = 1761. Centre.Y
        // = pos.Y + h/2 = 1761 → pos.Y = 1754. Then `cy > waterLine` is false,
        // vel.Y = waterLine − cy = 0 → settled, and the bite timer accumulates.
        let mut p = bobber(30.0 * 16.0, 1754.0);
        p.wet = true;
        p.vel = glam::Vec2::ZERO;
        let mut fired = false;
        for _ in 0..200 {
            bobber_step(&mut p, &w, Some((30.0 * 16.0, 100.0 * 16.0)), &ins, &mut rng, &|_, _| 0);
            if p.ai[1] != 0.0 || p.local_ai[2] != 0.0 {
                fired = true;
                break;
            }
        }
        assert!(fired, "the bite timer crossed 660 and FishingCheck ran");
    }

    /// S1-E-21h d75 part 2 — the sonar bite cues (`:20778`/`:20792`): the
    /// trackable intent (42, 311) at `base.position`, one independent play per
    /// landed roll, gated on the potion flag; when both land, two plays (the
    /// item cue primary, the enemy cue on `wants_sound_extra`). No potion, no
    /// roll → no intent.
    #[test]
    fn s1_e_21h_d75_p2_the_sonar_bite_queues_the_trackable() {
        let mut p = bobber(480.0, 320.0);
        // No potion: nothing queues.
        sonar_bite_cues(&mut p, false, 2300, 586);
        assert_eq!(p.wants_sound, None);
        // No roll: nothing queues either.
        sonar_bite_cues(&mut p, true, 0, 0);
        assert_eq!(p.wants_sound, None);
        // The item arm.
        sonar_bite_cues(&mut p, true, 2300, 0);
        assert_eq!(p.wants_sound, Some((42, 311, 480.0, 320.0, 0.0, 1.0)));
        // The enemy arm alone.
        p.wants_sound = None;
        sonar_bite_cues(&mut p, true, 0, 586);
        assert_eq!(p.wants_sound, Some((42, 311, 480.0, 320.0, 0.0, 1.0)));
        // Both land: two independent plays — the item arm keeps the primary
        // slot, the enemy arm's cue rides the follow-up (`:20778`+`:20792`).
        p.wants_sound = None;
        p.wants_sound_extra = None;
        sonar_bite_cues(&mut p, true, 2300, 586);
        assert_eq!(p.wants_sound, Some((42, 311, 480.0, 320.0, 0.0, 1.0)));
        assert_eq!(
            p.wants_sound_extra,
            Some((42, 311, 480.0, 320.0, 0.0, 1.0)),
            "the enemy arm's second play"
        );
        // One roll only: one play, no follow-up.
        p.wants_sound = None;
        p.wants_sound_extra = None;
        sonar_bite_cues(&mut p, true, 2300, 0);
        assert!(p.wants_sound.is_some() && p.wants_sound_extra.is_none());
    }

    /// W4-d7 F1 — the aiStyle-61 bounce (`:19615-19625`): a blocked X
    /// reflects at 0.3; a blocked Y reflects at 0.3 only when
    /// `lastVelocity.Y > 1`; NO Kill. The caller passes the pre-collision
    /// velocity and the post-collision velocity already on the slot.
    #[test]
    fn w4_d7_f1_the_bobber_bounce_reflects_at_03() {
        // Both axes blocked, fast fall: both reflect at 0.3.
        let mut p = bobber(100.0, 100.0);
        let last = glam::Vec2::new(4.0, 6.0);
        p.vel = glam::Vec2::ZERO; // the collision stopped both axes
        bobber_bounce(&mut p, last);
        assert!((p.vel.x - -1.2).abs() < 1e-6, "4 * -0.3");
        assert!((p.vel.y - -1.8).abs() < 1e-6, "6 * -0.3 (lastY > 1)");
        assert!(p.active, "the bounce does NOT kill");
        // A slow fall (lastY <= 1): the Y stays stopped, no reflect.
        let mut p2 = bobber(100.0, 100.0);
        let last2 = glam::Vec2::new(4.0, 0.5);
        p2.vel = glam::Vec2::ZERO;
        bobber_bounce(&mut p2, last2);
        assert!((p2.vel.x - -1.2).abs() < 1e-6, "the X still reflects");
        assert_eq!(p2.vel.y, 0.0, "lastY 0.5 <= 1 — the Y stays stopped");
        // An unblocked axis is untouched.
        let mut p3 = bobber(100.0, 100.0);
        let last3 = glam::Vec2::new(4.0, 6.0);
        p3.vel = glam::Vec2::new(4.0, 0.0); // only Y blocked
        bobber_bounce(&mut p3, last3);
        assert_eq!(p3.vel.x, 4.0, "the unblocked X holds");
        assert!((p3.vel.y - -1.8).abs() < 1e-6, "the blocked Y reflects");
    }

    /// `Projectile.cs:54670-54675` and `:54583`/`:54587-54602` — a shimmer-wet
    /// bobber queues the owner's Shimmered grant every wet+shimmer tick; a
    /// foreign-owned slot is not driven by the local player's snapshot.
    #[test]
    fn the_shimmer_wet_bobber_queues_the_shimmered_buff() {
        let mut w = world();
        let i = w.index(6, 6);
        w.tiles[i].liquid = 255;
        w.tiles[i].set_liquid_kind(tr_core::tile::LiquidKind::Shimmer);
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        let mut p = bobber(100.0, 100.0);
        bobber_step(&mut p, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0);
        // A04-0161 — the AI head probe is a shadow; the authoritative flags
        // are written by the post-AI wet machine on the same pre-move box.
        crate::projectile_wet::wet_block(&mut p, &w);
        assert!(p.shimmer_wet, "the wet probe saw shimmer");
        assert!(p.wants_shimmered_buff, "the Shimmered grant intent is set");
        // Foreign owner: the local snapshot must not kill or fish it.
        let mut q = bobber(100.0, 100.0);
        q.owner = 3;
        let mut ins_kill = inputs();
        ins_kill.held_pole_power = 0;
        assert!(bobber_step(&mut q, &w, Some((100.0, 100.0)), &ins_kill, &mut rng, &|_, _| 0));
        assert!(q.active, "a foreign bobber is not killed by the local snapshot");
        assert!(!q.wants_shimmered_buff);
    }

    /// p00725 — `:54737-54740`: the local owner holding the Truffle Worm
    /// (bait 2673) writes the FishingWarning every tick that reaches the
    /// settled test; a foreign-owned slot writes nothing.
    #[test]
    fn p00725_truffle_worm_sets_the_fishing_warning() {
        let w = world();
        let mut rng = FastRandom::new(1);
        let mut ins = inputs();
        ins.bait_type = 2673;
        let mut p = bobber(100.0, 100.0);
        bobber_step(&mut p, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0);
        assert_eq!(p.wants_fishing_info, Some(FishingInfoText::FishingWarning));
        let mut q = bobber(100.0, 100.0);
        q.owner = 3;
        bobber_step(&mut q, &w, Some((100.0, 100.0)), &ins, &mut rng, &|_, _| 0);
        assert_eq!(q.wants_fishing_info, None);
    }

    /// p00725 — `TryBuildFishingContext`'s `displayedFishingInfo` writes
    /// (`:20641` NotEnoughWater, `:20648` FishingWarning, `:20676`/`:20698`
    /// FishingPower / FullFishingPower).
    #[test]
    fn p00725_fishing_check_sets_the_displayed_info() {
        // Dry world: the 75-tile floor refuses with NotEnoughWater.
        let dry = world();
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        let mut p = bobber(30.0 * 16.0, 100.0 * 16.0);
        fishing_check(&mut p, &dry, &ins, &mut rng, &|_, _| 0);
        assert_eq!(p.wants_fishing_info, Some(FishingInfoText::NotEnoughWater));

        // A 41x20 pond (820 water tiles): the Truffle Worm writes the warning.
        let mut w = world();
        for x in 20..61 {
            for y in 100..120 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let mut worm = ins;
        worm.bait_type = 2673;
        let mut p = bobber(30.0 * 16.0, 105.0 * 16.0 - 7.0);
        fishing_check(&mut p, &w, &worm, &mut rng, &|_, _| 0);
        assert_eq!(p.wants_fishing_info, Some(FishingInfoText::FishingWarning));

        // A normal bait takes the hit-roll path and writes the power row.
        let mut p = bobber(30.0 * 16.0, 105.0 * 16.0 - 7.0);
        fishing_check(&mut p, &w, &ins, &mut rng, &|_, _| 0);
        assert!(matches!(
            p.wants_fishing_info,
            Some(FishingInfoText::FishingPower(_))
                | Some(FishingInfoText::FullFishingPower(_, _))
        ));
    }

    /// p00725 — `SpawnFakeFishInWater` (`:20498-20606`) draw census: one
    /// eligible water column takes Next(5) … Next(9)×2 in the C# order
    /// before the hit roll; an empty displayable list draws nothing.
    #[test]
    fn p00725_spawn_fake_fish_takes_the_rng_census() {
        struct LogRng(Vec<String>);
        impl DropRng for LogRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.0.push(format!("r({min},{max})"));
                min
            }
            fn next_float(&mut self) -> f32 {
                self.0.push("f".to_string());
                0.0
            }
        }
        let mut w = world();
        // A 5-deep single-column pond at column 30 (rows 10..15).
        for y in 10..15 {
            let i = w.index(30, y);
            w.tiles[i].liquid = 255;
        }
        let mut rules = fishing::FishDropRuleList { rules: Vec::new() };
        rules.add(fishing::FishRarity::Any, 1, 1, &[2300], &[]);
        let ctx = fishing::FishingContext::default();
        let mut rng = LogRng(Vec::new());
        fishing::spawn_fake_fish_in_water(&w, &ctx, &rules, 30, 10, &mut rng);
        assert_eq!(
            rng.0,
            vec![
                "r(0,5)", "r(4,13)", "r(20,77)", "f", "r(0,10)", "r(4,13)", "r(20,77)", "f",
                "r(0,4)", "r(30,31)", "r(30,31)", "r(1,4)", "r(64,112)", "r(0,9)", "r(0,9)",
            ]
        );
        // No displayable drops: the early return draws nothing.
        let mut none = fishing::FishDropRuleList { rules: Vec::new() };
        none.add(
            fishing::FishRarity::Any,
            1,
            1,
            &[2300],
            &[fishing::FishCondition::InLava],
        );
        let mut rng = LogRng(Vec::new());
        fishing::spawn_fake_fish_in_water(&w, &ctx, &none, 30, 10, &mut rng);
        assert!(rng.0.is_empty(), "empty displayable list: no draws");
    }

    /// A04-0032 — `FishingCheck`'s wiring forwards the player's sonar flag
    /// into `fishing::set_fishing_check_results`, where the
    /// `FishingCheck_RollItemDrop` sonar branch (`Projectile.cs:20869-20879`)
    /// consumes its `Main.rand` draws on the pass stream.
    #[test]
    fn a04_0032_fishing_check_forwards_the_sonar_flag() {
        let src = include_str!("projectile_bobber.rs");
        let start = src
            .find("fishing::set_fishing_check_results(")
            .expect("the call site exists");
        let call = &src[start..];
        let args = &call[..call.find(");").expect("the call closes")];
        assert!(
            args.contains("inputs.sonar_potion"),
            "the sonar flag must reach set_fishing_check_results"
        );
    }

    /// A04-0161 — `Projectile.cs:16785-17025`: the AI head probe is a shadow
    /// read; the authoritative wet flags stay the previous tick's `wet_block`
    /// result so `wet_block` fires the entry/exit edge on the pre-move box
    /// (a world-driven change under a stationary bobber now splashes).
    #[test]
    fn a04_0161_wet_edge_uses_previous_tick_flags_on_the_pre_move_box() {
        let mut w = World::new("a04".into(), 200, 200);
        for x in 20..30 {
            for y in 100..104 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        let owner = Some((25.0 * 16.0, 60.0 * 16.0));
        let mut p = bobber(25.0 * 16.0, 100.0 * 16.0); // probe box inside the pond
        // Tick 1 (in water): the shadow probe feeds the AI, the slot flag stays false.
        assert!(bobber_step(&mut p, &w, owner, &ins, &mut rng, &|_, _| 0));
        assert!(!p.wet, "the head probe must not clobber the previous-tick wet flag");
        assert!(!crate::projectile_wet::wet_block(&mut p, &w));
        assert!(p.wet, "wet_block writes the fresh probe flag");
        assert_eq!(
            p.wants_wet_splash.take(),
            Some((true, crate::projectile_wet::SplashKind::Water))
        );
        // Same world, same box: no edge on the next tick.
        assert!(bobber_step(&mut p, &w, owner, &ins, &mut rng, &|_, _| 0));
        assert!(!crate::projectile_wet::wet_block(&mut p, &w));
        assert!(p.wants_wet_splash.is_none());
        // The world drains under the stationary bobber: the exit edge fires.
        for x in 20..30 {
            for y in 100..104 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 0;
            }
        }
        assert!(bobber_step(&mut p, &w, owner, &ins, &mut rng, &|_, _| 0));
        assert!(!crate::projectile_wet::wet_block(&mut p, &w));
        assert!(!p.wet);
        assert_eq!(
            p.wants_wet_splash.take(),
            Some((false, crate::projectile_wet::SplashKind::Water))
        );
        assert_eq!(p.wet_count, 9, "10 armed at :16936, tail decrements");
    }

    /// A04-0161 — `Projectile.cs:16785-17025`: the pool runs AI → wet machine
    /// → HandleMovement. The bobber arm defers `bobber_movement`
    /// (`DeferredHandleMove::BobberMovement`), so the tick that moves the
    /// bobber into water does NOT splash; the next tick's pre-move
    /// `wet_block` fires the entry edge.
    #[test]
    fn a04_0161_bobber_entry_splash_fires_on_the_tick_after_the_move() {
        fn tick(
            pool: &mut crate::projectile::ProjectilePool,
            w: &mut World,
            rng: &mut FastRandom,
        ) {
            use crate::projectile::{FlailInputs, YoyoInputs};
            let mut npcs: [crate::npc::Npc; 0] = [];
            pool.update(
                w,
                &mut npcs,
                Some((407.0, 1400.0)),
                None,
                None,
                YoyoInputs::default(),
                FlailInputs::default(),
                rng,
                0,
                false,
            );
        }
        let mut w = World::new("a04pool".into(), 200, 200);
        for x in 20..30 {
            for y in 100..104 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let mut pool = crate::projectile::ProjectilePool::new();
        let mut rng = FastRandom::new(1);
        // pos.y 1585: dry probe (probe rows 1589..1596 < 1600.06); vel.y 5 →
        // dry AI 5.2 → moves to 1590.2 (probe 1594.2..1601.2 overlaps row
        // 100), so the move crosses the water line on tick 1.
        let slot = pool
            .spawn_with_data_ai_owned(BOBBER_WOODEN, 0, 400.0, 1585.0, 0.0, 5.0, 0, 0.0, 0.0, 0.0)
            .expect("bobber slot");
        pool.set_bobber_inputs(Some(BobberInputs {
            held_pole_power: 5,
            held_shoot: BOBBER_WOODEN,
            final_level: 100,
            bait_type: 2674,
            pole_type: 2289,
            ..Default::default()
        }));
        tick(&mut pool, &mut w, &mut rng);
        let s = &pool.slots()[slot];
        assert!(
            s.pos.y > 1589.06,
            "the dry move crossed into the pond: {}",
            s.pos.y
        );
        assert!(!s.wet, "wet_block ran on the pre-move (dry) box");
        assert!(
            !pool.drain_dust_bursts().iter().any(|b| matches!(
                b,
                crate::projectile_dust::DustBurst::WetSplash { entry: true, .. }
            )),
            "no entry splash on the move tick (C# fires it on the next AI tick)"
        );
        tick(&mut pool, &mut w, &mut rng);
        let s = &pool.slots()[slot];
        assert!(s.wet, "the pre-move probe is now wet");
        assert!(
            pool.drain_dust_bursts().iter().any(|b| matches!(
                b,
                crate::projectile_dust::DustBurst::WetSplash {
                    entry: true,
                    kind: crate::projectile_wet::SplashKind::Water,
                    ..
                }
            )),
            "the entry splash fires from the pre-move wet_block"
        );
    }

    /// C0913 — `Projectile.cs:17025-17040, 54603-54606, 54643-54657`: the
    /// bobber's kill paths must not cancel `HandleMovement` on the death tick,
    /// and the `> 3000` reel branch still runs its velocity lerp + rotation
    /// after `Kill()`.
    #[test]
    fn a5_c0913_bobber_kill_tick_still_schedules_movement() {
        let w = world();
        let mut rng = FastRandom::new(1);
        let ins = inputs();
        // Kill gate (`:54603-54606`): slot dies, movement still scheduled.
        let mut p = bobber(100.0, 100.0);
        let mut dead = ins;
        dead.dead = true;
        assert!(
            bobber_step(&mut p, &w, Some((100.0, 100.0)), &dead, &mut rng, &|_, _| 0),
            "movement is still scheduled on the kill tick"
        );
        assert!(!p.active, "the kill gate deactivates the slot");
        assert_eq!(p.time_left, 0);
        // Reel distance > 3000 (`:54643-54652`): Kill() does not return, so
        // the velocity lerp and rotation are still written.
        let mut p = bobber(100.0, 100.0);
        p.ai[0] = 1.0;
        p.vel = glam::Vec2::ZERO;
        let owner = (3100.0 + 107.0, 107.0);
        assert!(
            bobber_step(&mut p, &w, Some(owner), &ins, &mut rng, &|_, _| 0),
            "movement is still scheduled after the >3000 Kill"
        );
        assert!(!p.active, ">3000 kills the bobber");
        assert_eq!(p.time_left, 0);
        assert!(
            (p.vel.x - 1.59).abs() < 1e-3,
            "velocity lerp still ran after Kill: {:?}",
            p.vel
        );
        assert!(
            (p.rot - 1.57).abs() < 1e-3,
            "rotation still written after Kill: {}",
            p.rot
        );
    }
}
