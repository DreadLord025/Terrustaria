//! Life and mana regeneration — the `Player.UpdateLifeRegen`
//! (`Player.cs:19043-19492`) and `Player.UpdateManaRegen` /
//! `ApplyManaRegenerationDelay` (`Player.cs:19526-19675, :19502-19524`) accumulator engines.
//!
//! Everything the port does not have yet is an *input* field with a neutral
//! default: the DoT branches (M2-BUFF-3), the campfire/heart-lantern auras
//! (M2-BUFF-5), the item multipliers (M3-EQUIP) and sitting/sleeping
//! (M7-INTERACT). The engine already applies them in the original order, so
//! those tasks only fill the inputs. Known deferrals, cited inline.

use tr_core::damage::round_bankers;

/// `lifeRegenCount` yields +1 life per 120 (`Player.cs:19392`).
const LIFE_CHUNK: i32 = 120;
/// The fast-lane drain chunk: −600 counter per 5-dmg hit (`Player.cs:19421-19424`).
const FAST_LANE_CHUNK: i32 = 600;
/// `manaRegenCount` yields +1 mana per 120 (`Player.cs:19645`).
const MANA_CHUNK: i32 = 120;
/// The natural-ramp timer caps here (`Player.cs:19331-19335`).
const LIFE_REGEN_TIME_CAP: f32 = 3600.0;

/// The regen accumulators (`Player.lifeRegen`, `lifeRegenTime`,
/// `lifeRegenCount`, `manaRegen`, `manaRegenDelay`, `manaRegenCount` —
/// `Player.cs:1920-1930`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegenState {
    pub life_regen: i32,
    pub life_regen_time: f32,
    pub life_regen_count: i32,
    pub mana_regen: i32,
    pub mana_regen_delay: f32,
    pub mana_regen_count: i32,
    /// W4-e1 — the second-batch dust event counters (the engine records them;
    /// `player.rs::update_survival` drains them into the dust queues). NOT
    /// C# fields — the C# spawns inline; the port's queue convention needs the
    /// event count. `shiny_gate_time` is the `lifeRegenTime` at the sparkle
    /// gate (`:19377`); `crimson_heal_bursts` counts the crimson heal chunks
    /// (`:19398-19412`, one 10-dust burst each).
    pub shiny_gate_time: Option<f32>,
    pub crimson_heal_bursts: u32,
    /// `Player.nebulaManaCounter` (`Player.cs:914`): the Nebula Mana booster's
    /// 6-point cadence (`ApplyNebulaBuffMana` `:19677-19697`) — zeroed
    /// whenever the tier is 0 (`:19695`), NOT by `ResetEffects`.
    pub nebula_mana_counter: i32,
    /// Audit-4 c19578 — the five `(float)Main.rand.Next(20, 26) * 0.1f` dust
    /// scales rolled INLINE at the full-bar trigger (`Player.cs:19664-19667`
    /// inside `UpdateManaRegen`, after `PlaySound(25)` and before `statMana =
    /// statManaMax2`), queued for the drain's 5-dust spawn (the drain no longer
    /// draws `Next(20, 26)`). `None` until a refill triggers.
    pub mana_full_scales: Option<[f32; 5]>,
}

/// The drain lanes' death attribution — the `PlayerDeathReason.ByOther(N)`
/// numbers the drain loops pass to `KillMe` (`Player.cs:19425-19439` fast,
/// `:19468-19490` generic). The caller precomputes each lane's priority chain
/// (fast 7 → 12 → 8, generic 22 → 9 → 10 → 23 → 8) into
/// [`RegenInputs::dot_death_fast`] / [`RegenInputs::dot_death_generic`]; the
/// engine returns whichever reason its lane killed with
/// (`death.rs::death_text_for` resolves the text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DotDeath {
    /// `ByOther(1)` — drowning (`CheckDrowning`, `Player.cs:23439`;
    /// `DeathText.Drowned_*`, `Lang.cs:1091`).
    Drowned,
    /// `ByOther(7)` — suffocating (fast lane).
    Suffocation,
    /// `ByOther(8)` — both lanes' fallback (`Player.cs:19437,19488`).
    #[default]
    Burned,
    /// `ByOther(9)` — poisoned or venom (generic lane).
    Poison,
    /// `ByOther(10)` — electrified (generic lane).
    Electrified,
    /// `ByOther(12)` — tongued (fast lane).
    Tongued,
    /// `ByOther(22)` — vampireBurningInSunlight (generic lane).
    VampireSunlight,
    /// `ByOther(23)` - chlorophyteSpore (generic lane).
    ChlorophyteSpore,
    /// `ByOther(18)` — the starving lane's kill (`Player.cs:19443-19461`;
    /// `DeathText.Starved_1..3`, `Lang.cs:1142`). Not part of the two DoT
    /// priority chains: the starving branch early-returns between the fast
    /// and generic lanes.
    Starved,
    /// `ByOther(13)` - the Rod of Discord's chaos-state teleport death
    /// (`Player.cs:45995`, W4-g89f). NOT a DoT-lane reason - the rod arm
    /// books it directly; the `Next(2)` male/female variant roll
    /// (`:45996-45999`) picks between this and `TeleportFemale`.
    Teleport,
    /// `ByOther(14)` - the same death's male row (`DeathText.Teleport_2_Male`,
    /// `Player.cs:45998` `Male ? 14 : 15`; ce21109).
    TeleportGendered,
    /// `ByOther(15)` - the female row (`DeathText.Teleport_2_Female`,
    /// `Player.cs:45998`, ce21109).
    TeleportGenderedFemale,
}

/// Per-tick inputs gathered by the caller (one 60 Hz tick of player state).
/// The manual [`Default`] matters: `extra_ramp_scale` is a *multiplier* whose
/// neutral value is 1.0, not the additive 0.0 of every other field.
#[derive(Debug, Clone, Copy)]
pub struct RegenInputs {
    /// `statLifeMax2` — the EFFECTIVE max life (`Player.stat_life_max2`,
    /// rebased to `max_hp` in `ResetEffects` and raised by buffs such as
    /// Lifeforce), NEVER the base `max_hp`/`statLifeMax`. Every life-side
    /// formula reads it: the final life add (`Player.cs:19366-19368`), the
    /// Shiny Stone gate (`:19374`), the heal ceiling/clamp (`:19392-19396`),
    /// the starving setup drain (`:19255`) and the starving chunk damage
    /// (`:19445`). C0083: the production caller
    /// (`player.rs::update_survival_regen`) must pass `self.stat_life_max2`;
    /// passing `self.max_hp` under-scales regen and caps healing at the base
    /// cap whenever `statLifeMax2 > statLifeMax`.
    pub max_life: i32,
    /// `statManaMax2`.
    pub max_mana: i32,
    // — debuffs (M2-BUFF-3). The C# branches (`:19050-19196`) each clamp a
    // positive regen to 0, reset the ramp time and subtract their DoT; folding
    // them into one negative sum keeps the drain rate identical, but the chunk
    // size and the death attribution are lane-specific (below) — the caller
    // also derives `dot_fast_lane` and the two death reasons.
    pub dot_regen: i32,
    pub dot_resets_time: bool,
    /// "A DoT buff is held" — the per-buff `if (poisoned)` / `if (burned)` /
    /// … gates (`:19050-19196`), which the C# evaluates per branch and NOT on
    /// the folded net: Poisoned's −4 with Honey's +4 mitigation
    /// (`:19197-19204`) nets 0 in [`RegenInputs::dot_regen`] and is still
    /// clamped. Bleeding is NOT part of this gate — it only zeroes the ramp
    /// (`:19281-19284`). The caller derives it from the held buffs
    /// (`player.rs::derive_dot_inputs`).
    pub dot_held: bool,
    /// The fast-lane condition `burned || suffocating || (tongued && expert)`
    /// (`:19419`): −600/5 drain chunks with their own death reason and an
    /// early return before the generic lane.
    pub dot_fast_lane: bool,
    /// The fast-lane `KillMe` reason, precomputed by the caller (7 → 12 → 8).
    pub dot_death_fast: DotDeath,
    /// The generic-lane `KillMe` reason, precomputed by the caller
    /// (22 → 9 → 10 → 23 → 8).
    pub dot_death_generic: DotDeath,
    /// `Player.bleed` (`Player.cs:2346`, Bleeding 30): zeroes `lifeRegenTime`
    /// AFTER the base `+1` and every time add (`:19281-19284`) — the C# wipes
    /// those adds. [`RegenInputs::dot_resets_time`] is the pre-`+1` reset the
    /// DoT branches do (`:19213`), which is a different point.
    pub bleed: bool,
    // — auras (M2-BUFF-5) —
    /// `Player.SceneMetrics.HasCampfire`: +1 regen (`:19273-19276`), ×1.1 ramp.
    pub campfire: bool,
    /// `Player.SceneMetrics.HasHeartLantern`: +2 regen (`:19277-19280`).
    pub heart_lantern: bool,
    /// The mana-regen buff: delay cap 20 (`:19507-19510`), the still/grapple triple
    /// and `num9 = 1.0` (`:19569-19573`).
    /// `Player.manaRegenBonus` — the star-in-bottle's +10 (`:19556` adds it
    /// to the base `statManaMax2 / 3 + 1` line).
    pub mana_regen_bonus: i32,
    pub mana_regen_buff: bool,
    /// `Player.nebulaLevelMana` (`Player.cs:912`): the Nebula Mana booster
    /// tier 0..3 — `UpdateBuffs_NebulaBuffs` (`:12145-12155`) derives it from
    /// the live 176-178 slot each tick (the buff-scan lane), the grant is
    /// `NebulaLevelup` (`:57801-57806`). `ApplyNebulaBuffMana` (`:19529`)
    /// reads it BEFORE the delay countdown. W4-d117.
    pub nebula_level_mana: i32,
    /// `Player.nebulaLevelLife` (`Player.cs:910`): the Nebula Life booster
    /// tier 0..3. Any tier zeroes a negative `lifeRegen` at the pre-ramp
    /// point (`:19205-19208`) — no buff DoT drain that tick.
    pub nebula_level_life: i32,
    /// `Player.usedArcaneCrystal` (`Player.cs:842`): the permanent Arcane
    /// Crystal (5339) — −0.05 off the delay per delay tick (`:19538-19541`)
    /// and `statManaMax2 / 50` extra regen inside the expired-delay window
    /// (`:19561-19564`). The use arm
    /// (`ItemCheck_UseShimmerPermanentItems` `:45871-45876`) is W4-a6's
    /// `powerups::use_shimmer_permanent`; the engine reads the flag.
    pub used_arcane_crystal: bool,
    // — items / misc states (M3-EQUIP) —
    /// The Honey buff's `lifeRegenTime += 2f` / `lifeRegen += 2` pair
    /// (`Player.cs:19235-19239`), applied AFTER the Shiny Stone `flag` block's
    /// +4 and BEFORE the starving setup, the campfire/heart auras (the C#
    /// order). The caller still folds the timer half into
    /// [`RegenInputs::extra_time`] (`player.rs`, the `extra_time` row's
    /// `+ if self.holding(48) { 2.0 }`), so the engine strips the `2.0` out of
    /// the fold BEFORE the pre-snap add (an add-then-subtract round trip can
    /// drift 1 ulp) and re-applies it here (a08-r01-1, c2054). The C# gate is
    /// `Player.honey`, the
    /// buff-48 latch (`:10145-10148`, cleared by `ResetEffects` `:18452`;
    /// granted on honey contact `:27940`) — the caller's `holding(48)` matches
    /// (the LIQUID contact flag is `Collision.honey`, a different field).
    pub honey: bool,
    /// The remaining owner-side regen adds (`:19366-19373`): soulDrain and
    /// heartyMeal have their OWN slots below, so this folds only the other
    /// rows. Honey's flat +2 is NOT here — it has its own
    /// [`RegenInputs::honey`] slot (`:19235-19239`).
    pub extra_regen: i32,
    /// `Player.soulDrain` (the Spirit Flame swing): `> 0` adds
    /// `lifeRegenTime += 2f` BEFORE the Shiny Stone snap (`:19222-19225`),
    /// then `num3 = (5 + soulDrain) / 2` to BOTH the timer and the regen
    /// AFTER the starving setup (`:19262-19267`, integer division).
    pub soul_drain: i32,
    /// `Player.heartyMeal` (buff 336): the flat `num4 = 3 * 120 / 60` regen
    /// add (`:19268-19272`), right after the soulDrain `num3` row.
    pub hearty_meal: bool,
    /// The folded `lifeRegenTime` adds: the crimson `+1` (`:19218-19221`)
    /// PLUS honey's `+2` (`:19237`, folded by the caller's `extra_time` row:
    /// `+ if self.holding(48) { 2.0 }`) — that fold is the
    /// caller contract the split below relies on. The aegis `+0.2`
    /// (`:19214-19217`) and the soulDrain pair (`:19222-19225` /
    /// `:19262-19267`) have their OWN slots — the C# adds each at its own
    /// point in the f32 accumulation stream. Honey's add belongs AFTER the
    /// Shiny Stone snap (`:19226-19239`), so the engine strips honey's `2.0`
    /// out of this fold BEFORE the pre-snap add and re-applies it in the
    /// [`RegenInputs::honey`] arm (a08-r01-1, c2054); if the caller ever drops
    /// its `+2` term, that strip must go with it.
    pub extra_time: f32,
    /// `Player.usedAegisCrystal` (`Player.cs:838`): the 5337 permanent
    /// `lifeRegenTime += 0.2f` (`:19214-19217`) — its own slot so the add
    /// runs BETWEEN the base `+1` (`:19213`) and the crimson `+1`
    /// (`:19218-19221`) folded into `extra_time` (soulDrain now has its own
    /// slots above), the C#'s
    /// f32 accumulation order (W4-a6 reconcile: the g90 lane-7 shape,
    /// research/138 §2 — pre-summing 0.2+1.0 into `extra_time` reorders
    /// the f32 adds).
    pub aegis_crystal: bool,
    /// W4-g90-lane-7 alias of [`RegenInputs::used_arcane_crystal`] (same
    /// `Player.usedArcaneCrystal` flag, `Player.cs:842`; the g90 lane renamed
    /// the input to `arcane_crystal` — both spellings stay live so every
    /// caller keeps compiling, and the engine ORs them below).
    pub arcane_crystal: bool,
    /// crimson ×1.5 ramp scale (`:19346-19349`). The Shiny Stone's ×1.1
    /// (`:19350-19353`) and the Feral Bite arm (`:19362-19365`) get their own
    /// slots below — the rabid arm is conditional on the owned Shiny Stone.
    pub extra_ramp_scale: f32,
    /// `Player.shinyStone` (`Player.cs:1976`): the owned Shiny Stone (item
    /// 188). Distinct from [`RegenInputs::shiny_stone_still`] (the per-tick
    /// `flag`): the Feral Bite ramp arm reads the owned flag (`:19364`), and
    /// the standing package's ×1.1 (`:19350-19353`, F6) does too.
    pub shiny_stone: bool,
    /// `Player.rabid` (`Player.cs:2068`; Feral Bite 148 applies it at
    /// `:11398`): `num3 = shinyStone ? num3 * 0.75 : num3 / 2`
    /// (`:19362-19365`), right after the expert-mode arm.
    pub rabid: bool,
    /// palladium's +4 straight into the counter (`:19372`).
    pub extra_count: i32,
    // — world / difficulty —
    /// Sitting/sleeping: time +3, ramp ×1.3 (`:19336-19340`) — M7-INTERACT.
    pub sitting_or_sleeping: bool,
    pub expert_mode: bool,
    pub well_fed: bool,
    /// `Player.starving` (buff 334, the hunger scan): zeroes a positive
    /// regen, the counter and the ramp, then pins
    /// `lifeRegen = -(120 * statLifeMax2 / 3000).max(4)` (`:19240-19261`).
    /// The drain lane (`:19443-19461`) chunks `120 * num12` of the counter for
    /// `(statLifeMax2 / 50).max(2)` damage and kills with `ByOther(18)`
    /// (`DeathText.Starved_1..3`, `Lang.cs:1141-1142`).
    pub starving: bool,
    /// `Player.ZoneDesert` (`:19450`): doubles the starving drain (`dmg =
    /// (ZoneDesert || ZoneSnow) ? num12 * 2 : num12`).
    pub zone_desert: bool,
    /// `Player.ZoneSnow` — the second half of that doubling (`:19450`).
    pub zone_snow: bool,
    // — movement —
    /// `velocity.X != 0f && grappling[0] < 0` (`:19345`).
    pub moving_x: bool,
    /// `IsConsideredStandingStill` (`:3310-3320`): |v.X| < 0.05 && |v.Y| < 0.05.
    pub standing_still: bool,
    /// `grappling[0] >= 0` — hooked onto the grapple system (M2-PHYS-6).
    pub grappling: bool,
    // — W4-e1 second-batch dust gates —
    /// `flag` (`:19045-19049`): `shinyStone && IsConsideredStandingStill &&
    /// itemAnimation == 0`. Gates the still-regen block (`:19209-19212`,
    /// `:19226-19234`, `:19318-19330`), the regen sparkle (site 19273) and the
    /// `lifeRegenCount++` (`:19376`).
    pub shiny_stone_still: bool,
    /// `crimsonRegen` (`:19398`): each heal chunk spawns a 10-dust burst
    /// (site 19296).
    pub crimson_regen: bool,
}

impl Default for RegenInputs {
    fn default() -> Self {
        Self {
            max_life: 0,
            max_mana: 0,
            dot_regen: 0,
            dot_resets_time: false,
            dot_held: false,
            dot_fast_lane: false,
            dot_death_fast: DotDeath::Burned,
            dot_death_generic: DotDeath::Burned,
            bleed: false,
            campfire: false,
            heart_lantern: false,
            mana_regen_bonus: 0,
            mana_regen_buff: false,
            nebula_level_mana: 0,
            nebula_level_life: 0,
            used_arcane_crystal: false,
            honey: false,
            extra_regen: 0,
            soul_drain: 0,
            hearty_meal: false,
            extra_time: 0.0,
            aegis_crystal: false,
            arcane_crystal: false,
            extra_ramp_scale: 1.0,
            shiny_stone: false,
            rabid: false,
            extra_count: 0,
            sitting_or_sleeping: false,
            expert_mode: false,
            well_fed: false,
            starving: false,
            zone_desert: false,
            zone_snow: false,
            moving_x: false,
            standing_still: false,
            grappling: false,
            shiny_stone_still: false,
            crimson_regen: false,
        }
    }
}

/// `Player.UpdateLifeRegen` (`Player.cs:19043-19492`), minus the dust/combat
/// text visuals and the per-debuff branches (inputs, above). A DoT drain
/// death returns the lane's [`DotDeath`] attribution for the caller's
/// `KillMe`; the three drain `while` loops run to the C# remainder with hp
/// unclamped (it may go negative) and surface one per-tick reason.
pub fn update_life_regen(
    state: &mut RegenState,
    in_: &RegenInputs,
    life: &mut i32,
) -> Option<DotDeath> {
    // `ResetEffects` zeroed the per-tick regen (`Player.cs:18434`), but the
    // accessory/buff fold (`GrantArmorBenefits` + the buff scan) has already
    // added to `lifeRegen` before `UpdateLifeRegen` runs — so the engine seeds
    // with that fold instead of 0, and the DoT branches clamp IT (`:19052` etc.).
    state.life_regen = in_.extra_regen;
    // The gate is "a DoT buff is held", not `dot_regen != 0`: the caller folds
    // honey's +4 mitigation into `dot_regen` (`player.rs::derive_dot_inputs`), so the
    // net can be 0 while a DoT is still held and vanilla still clamps
    // (`:19050-19058` etc.). That held-buff fact is the caller's `dot_held`
    // slot — `dot_resets_time` cannot carry it, because Bleeding sets that too
    // (`player.rs::derive_dot_inputs`) and must only zero the ramp (`:19281-19284`).
    let any_dot = in_.dot_held || in_.dot_regen != 0 || (in_.dot_resets_time && !in_.bleed);
    if any_dot {
        if state.life_regen > 0 {
            state.life_regen = 0;
        }
        if in_.dot_resets_time {
            state.life_regen_time = 0.0;
        }
        state.life_regen += in_.dot_regen;
    } else if in_.dot_resets_time {
        state.life_regen_time = 0.0;
    }
    state.life_regen_time += 1.0; // (`:19213`)
    // `:19214-19217` — the Aegis Crystal's +0.2, between the base +1 and the
    // crimson +1 folded into `extra_time` (W4-a6 reconcile, the g90 lane-7
    // slot — the C#'s f32 accumulation order, research/138 §3.3).
    if in_.aegis_crystal {
        state.life_regen_time += 0.2;
    }
    // `:19235-19239` — honey's `lifeRegenTime += 2f` belongs AFTER the Shiny
    // Stone `flag` block's `+4` (`:19226-19234`), but the caller folds it into
    // `extra_time` (that row adds `+ if self.holding(48) { 2.0 }`; the crimson
    // `+1` rides the same f32). Strip honey's `+2` out of the fold BEFORE the
    // add (`extra_time - 2.0` is the exact crimson `+1`) and re-apply it in
    // the honey arm below: adding `+3` then subtracting `2` can differ from
    // the C# `+1` at the same point by 1 ulp near a binade boundary (c2054),
    // while this reproduces the C# stream (`... crimson +1, snap, +4,
    // honey +2`, `:19213-19239`; a08-r01-1) bit-for-bit.
    let crimson_time = if in_.honey {
        in_.extra_time - 2.0
    } else {
        in_.extra_time
    };
    state.life_regen_time += crimson_time;
    // `:19222-19225` — soulDrain's pre-snap `lifeRegenTime += 2f`, after the
    // crimson fold and BEFORE the Shiny Stone snap (the second soulDrain row,
    // `num3`, lands after the starving setup — below).
    if in_.soul_drain > 0 {
        state.life_regen_time += 2.0;
    }
    // `:19205-19208` — the Nebula Life booster zeroes any negative regen.
    // In the C# the check runs inside `UpdateLifeRegen` after `ResetEffects`
    // has already folded the accessory rows (`GrantArmorBenefits`) and the
    // Nebula buff's `lifeRegen += 6 * level` (`:10526`) into `lifeRegen`, so
    // `18 - 20` nets to 0 here (not `0 + 18`). `extra_regen` carries that
    // accessory+buff fold, so the zero must sit AFTER it. Of the C# rows after
    // the check, honey's flat +2 (`:19235-19239`) now has its own arm below
    // (still after this zero, as in the source); only the campfire/heart
    // auras follow it here.
    if state.life_regen < 0 && in_.nebula_level_life > 0 {
        state.life_regen = 0;
    }
    // `:19209-19212` — `flag && lifeRegen < 0` halves the drain (the Shiny
    // Stone's negative-regen mitigation). In the C# this runs AFTER the
    // `ResetEffects` accessory/buff fold (the port's `extra_regen`, applied
    // above) and AFTER the Nebula Life zero (`:19205-19208`), and BEFORE the
    // `flag` block's own `+4` below — hence this slot, not the DoT block.
    if in_.shiny_stone_still && state.life_regen < 0 {
        state.life_regen /= 2;
    }
    // `:19226-19234` — the Shiny Stone `flag` block: snap a mid ramp to 1800,
    // then `lifeRegenTime += 4` / `lifeRegen += 4`. The port's folded
    // `extra_time`/`extra_regen` slots carry the other adds; the snap and this
    // +4 pair cannot ride a multiplier, hence the inline arm.
    if in_.shiny_stone_still {
        if state.life_regen_time > 90.0 && state.life_regen_time < 1800.0 {
            state.life_regen_time = 1800.0;
        }
        state.life_regen_time += 4.0;
        state.life_regen += 4;
    }
    // `:19235-19239` — the Honey buff's pair: `lifeRegenTime += 2f` AND
    // `lifeRegen += 2`, AFTER the Shiny Stone `flag` block's +4 and BEFORE the
    // starving setup, the soulDrain/heartyMeal rows and the campfire/heart
    // auras (the C# order, `Player.cs:19226-19239`). The caller folds the timer
    // half into `extra_time` (its `+ if self.holding(48) { 2.0 }` term); the
    // pre-snap add above strips it out of the fold before adding (c2054), so
    // the f32 stream here is the C#'s (flag's +4, then honey's +2) rather
    // than honey-at-the-fold (a08-r01-1).
    if in_.honey {
        state.life_regen_time += 2.0;
        state.life_regen += 2;
    }
    // `:19240-19261` — the starving setup: wipe a positive regen, the counter
    // and the ramp, then pin the flat drain `num2 = 120 * statLifeMax2 / 3000`
    // (floor 4). It runs after honey and before the soulDrain `num3` row.
    if in_.starving {
        if state.life_regen > 0 {
            state.life_regen = 0;
        }
        if state.life_regen_count > 0 {
            state.life_regen_count = 0;
        }
        if state.life_regen_time > 0.0 {
            state.life_regen_time = 0.0;
        }
        let num2 = (120 * in_.max_life / 3000).max(4);
        state.life_regen = -num2;
    }
    // `:19262-19267` — soulDrain's second row: `num3 = (5 + soulDrain) / 2`
    // (integer division) into BOTH the timer and the regen.
    if in_.soul_drain > 0 {
        let num3 = (5 + in_.soul_drain) / 2;
        state.life_regen_time += num3 as f32;
        state.life_regen += num3;
    }
    // `:19268-19272` — heartyMeal's flat `num4 = 3 * 120 / 60` = 6 regen.
    if in_.hearty_meal {
        state.life_regen += 6;
    }
    if in_.campfire {
        state.life_regen += 1;
    }
    if in_.heart_lantern {
        state.life_regen += 2;
    }
    // `:19281-19284` — bleeding zeroes the ramp timer AFTER the base `+1` and
    // every time add (aegis/crimson/soulDrain/honey/shinyStone), so those adds
    // are wiped and the next tick's ramp restarts from 0.
    if in_.bleed {
        state.life_regen_time = 0.0;
    }
    // `:19443-19461` — the starving lane's drain lives AFTER the fast lane and
    // before the generic `-120` loop (the C# `if (starving) { … return; }`);
    // the setup block above (`:19240-19261`) pins the negative regen that
    // feeds its counter. See the branch below.
    let mut num3 = 0.0f32;
    for t in [300.0, 600.0, 900.0, 1200.0, 1500.0, 1800.0, 2400.0, 3000.0] {
        if state.life_regen_time >= t {
            num3 += 1.0;
        }
    }
    if in_.shiny_stone_still {
        // `:19318-19330` — shine's `(lifeRegenTime − 3000)/300` extra tiers,
        // capped at 30.
        let num4 = (state.life_regen_time - 3000.0) / 300.0;
        if num4 > 0.0 {
            num3 += num4.min(30.0);
        }
    } else if state.life_regen_time >= LIFE_REGEN_TIME_CAP {
        num3 += 1.0;
        state.life_regen_time = LIFE_REGEN_TIME_CAP;
    }
    if in_.sitting_or_sleeping {
        state.life_regen_time += 3.0;
        num3 *= 1.3;
    }
    num3 = if in_.moving_x {
        num3 * 0.5
    } else {
        num3 * 1.25
    };
    num3 *= in_.extra_ramp_scale;
    // `:19350-19353` — the owned Shiny Stone's ×1.1, BEFORE the campfire arm
    // (`:19354`); both are f32 multiplies so in-order application matches the
    // C# bit-for-bit. `:19358-19365` — the expert (then rabid) arms use
    // `!shinyStone ? /2 : *0.75`.
    if in_.shiny_stone {
        num3 *= 1.1;
    }
    if in_.campfire {
        num3 *= 1.1;
    }
    if in_.expert_mode && !in_.well_fed {
        num3 = if in_.shiny_stone {
            num3 * 0.75
        } else {
            num3 / 2.0
        };
    }
    // `:19362-19365` — Feral Bite: ×0.75 while the Shiny Stone is owned,
    // otherwise ÷2 (the same shape as the expert arm above).
    if in_.rabid {
        num3 = if in_.shiny_stone {
            num3 * 0.75
        } else {
            num3 / 2.0
        };
    }
    // `(int)Math.Round(num3 * (statLifeMax2 / 400f * 0.85f + 0.15f))` — banker's
    // rounding on the f32 product (`:19366-19368`).
    state.life_regen +=
        round_bankers((num3 * (in_.max_life as f32 / 400.0f32 * 0.85f32 + 0.15f32)) as f64) as i32;
    state.life_regen_count += state.life_regen;
    state.life_regen_count += in_.extra_count;
    // W4-e1 — `:19374-19391`: the shiny-stone still-regen sparkle. `flag`
    // (shinyStone && still && no item animation) adds one counter tick and
    // records the gate moment (`lifeRegenTime` at `:19377`); the drain rolls
    // `Next(30000) < time || Next(30)==0` and spawns the type-55 sparkle
    // (site 19273). The gate draws ride the UpdatePlayers stream AFTER the
    // regen chunk loop below — the C# order (`:19377` precedes `:19392`, but
    // the dust spawn is a visual the port defers to the drain; the counter
    // increment is the sim half and stays here).
    if in_.shiny_stone_still && state.life_regen > 0 && *life < in_.max_life {
        state.life_regen_count += 1;
        state.shiny_gate_time = Some(state.life_regen_time);
    }
    while state.life_regen_count >= LIFE_CHUNK {
        state.life_regen_count -= LIFE_CHUNK;
        if *life < in_.max_life {
            *life += 1;
            // W4-e1 — `:19398-19412`: the crimson heal chunk spawns a 10-dust
            // burst (site 19296); the engine counts it, the drain replays.
            if in_.crimson_regen {
                state.crimson_heal_bursts += 1;
            }
        }
        if *life > in_.max_life {
            *life = in_.max_life;
        }
    }
    // The C# has NO `statLife <= 0` early exit between the heal loop and the
    // drain lanes (`:19418-19419`): a dead player still runs the fast /
    // starving / generic chunk loops, whose `statLife <= 0` arm fires `KillMe`
    // on every chunk (`:19425-19439`, `:19456-19459`, `:19468-19490`). The
    // port drains each `while` loop to the C# remainder with `statLife`
    // unclamped (negative after a killing chunk, exactly as in the C#) and
    // surfaces one per-tick `Some(reason)` for the death pipeline; the drain
    // itself still runs when hp is already gone (c2056, c19570/c19571).
    // The fast drain lane (`:19419-19442`): burned || suffocating ||
    // (tongued && expert) — −600 counter chunks of 5 dmg, then a return that
    // keeps the generic lane out of this tick. C#
    // (`Player.cs:19421-19440`):
    //   while (lifeRegenCount <= -600) {
    //       lifeRegenCount += 600;
    //       HurtLifeRegen(5);
    //       if (statLife <= 0 && whoAmI == Main.myPlayer) { ... KillMe(...); }
    //   }
    // — no break: a deep counter keeps chunking and calls `KillMe` on every
    // chunk with `statLife` driven negative (−2, −7, ...). Death resolves
    // `KillMe(ByOther(dot_death_fast))` (`:19425-19439`).
    if in_.dot_fast_lane {
        let mut died = false;
        while state.life_regen_count <= -FAST_LANE_CHUNK {
            state.life_regen_count += FAST_LANE_CHUNK;
            *life -= 5; // `HurtLifeRegen(5)` (`:19424`) — no iframes.
            // `:19425-19439` — every chunk past the first hp ≤ 0 crossing
            // fires `KillMe` with `statLife` negative; the loop keeps going.
            if *life <= 0 {
                died = true;
            }
        }
        return if died { Some(in_.dot_death_fast) } else { None };
    }
    // `:19443-19461` — the starving lane, between the fast and generic drains:
    // `num12 = (statLifeMax2 / 50).max(2)`, `dmg = (ZoneDesert || ZoneSnow) ?
    // num12 * 2 : num12`, `num13 = 120 * num12`, then the chunk loop whose
    // kill is `ByOther(18)` (`DeathText.Starved_1..3`, `Lang.cs:1142`). The
    // setup block earlier (`:19240-19261`) pins the regen that fills the
    // counter this loop walks.
    if in_.starving {
        let num12 = (in_.max_life / 50).max(2);
        let dmg = if in_.zone_desert || in_.zone_snow {
            num12 * 2
        } else {
            num12
        };
        let num13 = 120 * num12;
        let mut died = false;
        while state.life_regen_count <= -num13 {
            state.life_regen_count += num13;
            *life -= dmg; // `HurtLifeRegen(dmg)` (`:19455`)
            // `:19452-19460` — no break: the loop keeps calling
            // `KillMe(ByOther(18), 10, 0)` on every chunk with `statLife`
            // negative; the remainder matches the C#.
            if *life <= 0 {
                died = true;
            }
        }
        return if died { Some(DotDeath::Starved) } else { None };
    }
    // The generic negative drain (`:19463-19491`): at most 4 hp per examined
    // chunk, scaling with how deep the counter is; death resolves
    // `KillMe(ByOther(dot_death_generic))` (`:19468-19490`).
    let mut died = false;
    while state.life_regen_count <= -LIFE_CHUNK {
        let num11 = (state.life_regen_count / -LIFE_CHUNK).min(4);
        state.life_regen_count += LIFE_CHUNK * num11;
        *life -= num11;
        // `:19468-19490` — no break: keep chunking (`HurtLifeRegen(num14)`)
        // to the C# remainder with `statLife` negative; `KillMe` fires per
        // chunk and one per-tick reason surfaces.
        if *life <= 0 {
            died = true;
        }
    }
    if died {
        Some(in_.dot_death_generic)
    } else {
        None
    }
}

/// `DebugOptions.ManaV2` (`Testing/DebugOptions.cs:26`, field initializer
/// `= true`; 1.4.6.2 has no static ctor; no command or config in the
/// decompile ever writes it false — S1-P-i19 census). The 1.4.5 mana rework
/// is the SHIPPED mana machine: weapons never refuse on low mana (`CheckMana`
/// `Player.cs:53237-53278` drains to 0 and arms `slowMagicUse` instead), the
/// regen delay caps at 4 (`:19511-19523`), the sub-4 window regenerates at
/// ×0.05 (`:19545-19549`, `:19580-19583`) and the full-bar sound/dust is
/// suppressed while an item animation runs (`:19654-19672` — the mana point
/// itself still lands).
/// The port folds the flag to this constant — the
/// V1 lanes stay unreachable exactly as in the source.
pub const MANA_V2: bool = true;

/// `Player.GetSlowMagicMultiplier` (`Player.cs:47540-47543`): the out-of-mana
/// cast stretches the use animation/time by 2.5×.
pub const SLOW_MAGIC_MULTIPLIER: f32 = 2.5;

/// `UpdateManaRegen`'s animation input — the C# `flag`
/// (`Player.cs:19528`): `itemAnimation > 0 || reuseDelay > 0`. While true the
/// ManaV2 arm (`:19654-19657`) clears `flag4` AFTER the point was granted —
/// the bar still fills; only the full-bar sound + dust (`:19662-19672`) is
/// suppressed mid-animation.
#[derive(Debug, Clone, Copy, Default)]
pub struct ManaRegenFlags {
    pub item_in_use: bool,
}

/// `Player.ApplyManaRegenerationDelay` (`Player.cs:19502-19524`). The caller
/// invokes it whenever mana is consumed (`ItemCheck_ApplyManaRegenDelay`
/// `:51290-51296` EVERY animation tick of a mana item — not once per cast —
/// and the direct pays `:57627`).
pub fn apply_mana_regen_delay(state: &mut RegenState, max_mana: i32, mana: i32, buff: bool) {
    state.mana_regen_delay =
        (((1.0f32 - mana as f32 / max_mana as f32) * 60.0 * 4.0 + 45.0) * 0.7) as i32 as f32;
    if buff && state.mana_regen_delay > 20.0 {
        state.mana_regen_delay = 20.0;
    }
    if MANA_V2 {
        // `:19511-19523`: cap at 4, then a bar with ANY mana left pins the
        // delay to 4 (the emptier-bar curve above only survives at mana 0).
        let num = 4.0;
        let num2 = 4.0;
        if state.mana_regen_delay > num2 {
            state.mana_regen_delay = num2;
        }
        if mana > 0 {
            state.mana_regen_delay = num;
        }
    }
}

/// `Player.CheckMana` (`Player.cs:53237-53278`) — the pool-side pure pay for
/// callers without an inventory. `slow_magic_use` is the Player field the
/// entry clears (`:53239`) and the ManaV2 empty arm arms
/// (`DoRunOutOfManaEffect` `:53280-53283`). Under the shipped ManaV2 the
/// check NEVER refuses: enough mana pays `(int)(amount * mana_cost)`
/// (`:53240-53248`); not enough drains the bar to 0 and arms the 2.5× slow
/// cast (`:53271-53276`). This wrapper is the `manaFlower == false` arm (see
/// [`check_mana_with_quick_mana`] for the full C# order with the flower
/// lane `:53249-53270`; the App-level twin is
/// `potions::check_mana_with_flower_on`). The V1 refusal lanes (`:53269`,
/// `:53277`) are unreachable while [`MANA_V2`] stands.
pub fn check_mana(
    mana: &mut i32,
    slow_magic_use: &mut bool,
    amount: i32,
    mana_cost: f32,
    pay: bool,
) -> bool {
    check_mana_with_quick_mana(mana, slow_magic_use, amount, mana_cost, pay, false, |_| {})
}

/// `Player.CheckMana` (`Player.cs:53237-53278`) WITH the manaFlower arm
/// (`:53249-53270`, c19572-c19575/c19577): after the enough-mana pay
/// (`:53240-53248`), a worn Mana Flower runs `QuickMana()` (`:53253` — the
/// `quick_mana` seam, which restores `mana`), re-tests `statMana >= num`
/// (`:53255`) and pays/returns true (`:53255-53262`); only a bar still short
/// falls into the flower lane's ManaV2 empty arm (`:53263-53268`: drain to 0,
/// arm `slowMagicUse`). Without the flower the plain ManaV2 arm
/// (`:53271-53276`) runs as before.
pub fn check_mana_with_quick_mana<F: FnOnce(&mut i32)>(
    mana: &mut i32,
    slow_magic_use: &mut bool,
    amount: i32,
    mana_cost: f32,
    pay: bool,
    mana_flower: bool,
    quick_mana: F,
) -> bool {
    *slow_magic_use = false; // `:53239`
    let num = (amount as f32 * mana_cost) as i32; // `:53240`
    if *mana >= num {
        if pay {
            *mana -= num; // `:53245`
        }
        return true;
    }
    if mana_flower {
        quick_mana(mana); // `:53253` — QuickMana()
        if *mana >= num {
            if pay {
                *mana -= num; // `:53257-53260`
            }
            return true; // `:53261`
        }
        // `:53263-53268` — the flower lane's ManaV2 twin of the empty arm.
        if MANA_V2 {
            *mana = 0;
            *slow_magic_use = true;
            return true;
        }
        return false;
    }
    if MANA_V2 {
        // `:53271-53276`: `statMana = 0; DoRunOutOfManaEffect(); return true`.
        *mana = 0;
        *slow_magic_use = true;
        return true;
    }
    false
}

/// `Player.ApplyNebulaBuffMana` (`Player.cs:19677-19697`): the Nebula Mana
/// booster's direct grant — `UpdateManaRegen` calls it FIRST (`:19529`),
/// before the delay countdown and the regen line. The counter accrues the
/// tier per tick and yields ONE mana point per 6 (a single `if`, not a loop —
/// tier 3 still grants at most +1/tick), clamped at the max with `>=`
/// (`:19687`). Tier 0 zeroes the counter (`:19695`).
fn apply_nebula_buff_mana(state: &mut RegenState, level: i32, mana: &mut i32, max_mana: i32) {
    if level > 0 {
        state.nebula_mana_counter += level; // `:19682`
        if state.nebula_mana_counter >= 6 {
            state.nebula_mana_counter -= 6; // `:19685`
            *mana += 1; // `:19686`
            if *mana >= max_mana {
                *mana = max_mana; // `:19687-19690`
            }
        }
    } else {
        state.nebula_mana_counter = 0; // `:19695`
    }
}

/// `Player.UpdateManaRegen` (`Player.cs:19526-19675`). Returns true when this
/// tick refilled the last missing mana point (the full-bar sound + dust in the
/// C# — W4-d79 wired the cue + burst through the `pending_mana_full` lane).
/// Audit-4 c19578: the five `Next(20, 26) * 0.1f` dust-scale draws are taken
/// INLINE here on `rng` (the UpdatePlayers stream) at the `:19664-19671` point
/// — before the rest of `Player.Update` — and stored in
/// [`RegenState::mana_full_scales`] for the drain's `NewDust` spawns; only the
/// unpositioned sound cue stays on the pending flag.
/// `manaRegenDelayBonus` has no grant source in the source (`:18757` is
/// its only write, 0f) — folded out (noted in ANALYSIS). The
/// `DebugOptions.DrawManaEstimates` block (`:19594-19643`, flag TRUE at
/// `Testing/DebugOptions.cs:24`) computes a sustain estimate whose only use is a
/// discarded `f.ToString("F2")` — zero state writes, folded out (ANALYSIS,
/// W4-d117). The Arcane Crystal's two rows ride
/// `RegenInputs::used_arcane_crystal` (W4-a6). `flags.item_in_use` is the
/// C# `flag` (`:19528`) feeding the ManaV2 animation gate. The caller
/// applies the `Player.Update` tail clamps (`:26180-26187`: negative
/// count → 0, over-max mana → max) after this call.
/// C# — M6-AUDIO polish). `manaRegenDelayBonus` has no grant source in the
/// source (`:18757` is its only write) — folded out (noted in ANALYSIS); the
/// arcane crystal now rides `in_.arcane_crystal` (W4-g90 lane 7).
/// `flags.item_in_use` is the C# `flag`
/// (`:19528`) feeding the ManaV2 animation gate.
pub fn update_mana_regen(
    state: &mut RegenState,
    in_: &RegenInputs,
    mana: &mut i32,
    flags: ManaRegenFlags,
    rng: &mut dyn tr_core::loot::DropRng,
) -> bool {
    apply_nebula_buff_mana(state, in_.nebula_level_mana, mana, in_.max_mana); // `:19529`
    if state.mana_regen_delay > 0.0 {
        state.mana_regen_delay -= 1.0;
        // `:19533`: `-= manaRegenDelayBonus` — always 0 (no grant source).
        if in_.standing_still || in_.grappling || in_.mana_regen_buff {
            state.mana_regen_delay -= 1.0;
        }
        // `:19538-19541` — the Arcane Crystal's permanent −0.05 per delay
        // tick (inside the `> 0` guard, after the still/grapple extra;
        // W4-g90 lane 7 keeps the `arcane_crystal` alias live via the OR).
        if in_.used_arcane_crystal || in_.arcane_crystal {
            state.mana_regen_delay -= 0.05;
        }
    }
    // `:19545-19549`: the ManaV2 sub-4 window counts as expired (flag3) and
    // scales the regen line by 0.05 below (`:19580-19583`).
    let mut flag2 = state.mana_regen_delay <= 0.0;
    let mut flag3 = false;
    if MANA_V2 && !flag2 && state.mana_regen_delay < 4.0 {
        flag2 = true;
        flag3 = true;
    }
    let mut refilled = false;
    if flag2 {
        // `Player.cs:19556`: `statManaMax2 / 3 + manaRegenBonus + 1`.
        let num5 = in_.max_mana / 3 + in_.mana_regen_bonus + 1;
        state.mana_regen = num5;
        if in_.standing_still || in_.grappling || in_.mana_regen_buff {
            state.mana_regen += num5;
        }
        // `:19561-19564` — the Arcane Crystal's `statManaMax2 / 50` extra
        // (integer division), after the still/grapple double (W4-g90 lane 7
        // keeps the `arcane_crystal` alias live via the OR).
        if in_.used_arcane_crystal || in_.arcane_crystal {
            state.mana_regen += in_.max_mana / 50;
        }
        let num6 = *mana as f32 / in_.max_mana as f32;
        let num9: f32 = if in_.mana_regen_buff { 1.0 } else { 0.5 };
        let mut num10 = num9 + (1.0 - num9) * num6;
        if MANA_V2 && flag3 {
            num10 *= 0.05; // `:19580-19583` (num7/num8 are both 1f, `:19566-19577`)
        }
        state.mana_regen = (state.mana_regen as f32 * num10) as i32;
        if state.mana_regen < 2 {
            state.mana_regen = 2;
        }
    } else {
        state.mana_regen = 0;
    }
    state.mana_regen_count += state.mana_regen;
    while state.mana_regen_count >= MANA_CHUNK {
        state.mana_regen_count -= MANA_CHUNK;
        let mut flag4 = false;
        if *mana < in_.max_mana {
            *mana += 1;
            flag4 = true;
        }
        if MANA_V2 && flags.item_in_use {
            // `:19654-19657`: flag4 clears AFTER the grant — the point
            // landed above; only the full-bar sound/dust below is gated.
            flag4 = false;
        }
        if *mana >= in_.max_mana {
            // `:19658-19673`: the bar hit max — the sound + 5× dust-45 block
            // fires only when a point was actually granted THIS chunk, then
            // `statMana = statManaMax2`.
            if flag4 {
                refilled = true;
                // `:19664-19667` — the chime (case 25, no draws), then the
                // five `(float)Main.rand.Next(20, 26) * 0.1f` scale draws
                // INLINE on the UpdatePlayers stream at the C# point, ahead of
                // the rest of `Player.Update` (audit-4 c19578). The drain
                // replays only the `NewDust` spawns with these scales.
                let mut scales = [0.0f32; 5];
                for s in scales.iter_mut() {
                    *s = rng.next_range(20, 26) as f32 * 0.1;
                }
                state.mana_full_scales = Some(scales);
            }
            *mana = in_.max_mana;
        }
    }
    refilled
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_mana_spend_resets_the_regen_delay() {
        // `ApplyManaRegenerationDelay` (`Player.cs:19502-19524`) under the
        // shipped ManaV2 (`Testing/DebugOptions.cs:26`): the V2 cap pins EVERY delay
        // above 4 down to 4 (`:19511-19518`), then mana > 0 pins 4 again
        // (`:19519-19522`). The long curve (199 at an empty bar) is capped to
        // 4 — the pre-V2 "emptier bar waits longer" ladder no longer ships.
        let mut st = RegenState::default();
        apply_mana_regen_delay(&mut st, 100, 100, false);
        let full = st.mana_regen_delay;
        apply_mana_regen_delay(&mut st, 100, 0, false);
        let empty = st.mana_regen_delay;
        assert_eq!(full, 4.0, "the full bar pins 4");
        assert_eq!(empty, 4.0, "the V2 cap pins the empty bar's 199 down to 4");
        // The regen-buff cap (20, `:19507-19510`) runs before the V2 cap —
        // both leave 4.
        apply_mana_regen_delay(&mut st, 100, 0, true);
        assert!(st.mana_regen_delay <= 20.0);
        assert_eq!(st.mana_regen_delay, 4.0);
    }

    use super::*;

    fn inputs(max_life: i32, max_mana: i32) -> RegenInputs {
        RegenInputs {
            max_life,
            max_mana,
            ..RegenInputs::default()
        }
    }

    #[test]
    fn ramp_tiers_build_up_over_five_standing_seconds() {
        // max 400 → scale = 1.0; standing ×1.25. Tier 1 → 1.25 → 1 hp add.
        let mut st = RegenState::default();
        let mut life = 300;
        let in_ = inputs(400, 20);
        for _ in 0..299 {
            let _ = update_life_regen(&mut st, &in_, &mut life);
        }
        assert_eq!(st.life_regen_time, 299.0);
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen, 1); // 1 tier × 1.25 → banker's(1.25) = 1
        assert_eq!(life, 300); // count = 1 < 120 — nothing yet
    }

    #[test]
    fn banker_rounding_differs_from_half_up_on_midpoints() {
        // max 400, tier 1, moving: 1 × 0.5 = 0.5 → banker's → 0 (half-up: 1).
        let mut st = RegenState {
            life_regen_time: 300.0,
            ..Default::default()
        };
        let mut life = 300;
        let mut in_ = inputs(400, 20);
        in_.moving_x = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen, 0);
        // Tier 2 standing: 2 × 1.25 = 2.5 → banker's → 2 (half-up: 3).
        let mut st2 = RegenState {
            life_regen_time: 600.0,
            ..Default::default()
        };
        let mut life2 = 300;
        let _ = update_life_regen(&mut st2, &inputs(400, 20), &mut life2);
        assert_eq!(st2.life_regen, 2);
    }

    #[test]
    fn moving_halves_and_still_boosts_the_ramp() {
        let mut moving = RegenState::default();
        let mut still = RegenState::default();
        let mut life_a = 400;
        let mut life_b = 400;
        let mut in_ = inputs(400, 20);
        in_.moving_x = true;
        for _ in 0..300 {
            let _ = update_life_regen(&mut moving, &in_, &mut life_a);
        }
        for _ in 0..300 {
            let _ = update_life_regen(&mut still, &inputs(400, 20), &mut life_b);
        }
        assert_eq!(moving.life_regen, 0); // 1 × 0.5 → 0
        assert_eq!(still.life_regen, 1); // 1 × 1.25 → 1
        assert_eq!(still.life_regen_count, 1); // one point granted on tick 300
        assert_eq!(moving.life_regen_count, 0);
    }

    #[test]
    fn accumulator_yields_one_hp_per_120_and_caps() {
        // max 400, tier 8 (time 3000+), standing: 8 × 1.25 = 10 regen/tick —
        // the counter crosses 120 roughly every 12 ticks.
        let mut st = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut life = 380;
        let in_ = inputs(400, 20);
        for _ in 0..24 {
            let _ = update_life_regen(&mut st, &in_, &mut life);
        }
        assert!(life > 380 && life <= 400);
        // Overfilling clamps at max.
        let mut st2 = RegenState {
            life_regen_count: 120 * 50,
            ..Default::default()
        };
        let mut life2 = 399;
        for _ in 0..3 {
            let _ = update_life_regen(&mut st2, &inputs(400, 20), &mut life2);
        }
        assert_eq!(life2, 400);
    }

    #[test]
    fn ramp_time_caps_at_3600_and_freezes_the_bonus() {
        let mut st = RegenState {
            life_regen_time: 3599.0,
            ..Default::default()
        };
        let mut life = 300;
        let _ = update_life_regen(&mut st, &inputs(400, 20), &mut life);
        // time hit 3600 inside this tick: tier 8 + the cap tier = 9 → 11.25.
        assert_eq!(st.life_regen_time, 3600.0);
        assert_eq!(st.life_regen, round_bankers(11.25) as i32);
        // The next tick stays at the cap — no further growth.
        let _ = update_life_regen(&mut st, &inputs(400, 20), &mut life);
        assert_eq!(st.life_regen, round_bankers(11.25) as i32);
    }

    #[test]
    fn dot_drains_clamp_positive_regen_and_reset_the_ramp() {
        let mut st = RegenState {
            life_regen_time: 2000.0,
            ..Default::default()
        };
        let mut life = 300;
        let mut in_ = inputs(400, 20);
        in_.dot_regen = -4; // poisoned
        in_.dot_resets_time = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen_time, 1.0); // reset, then +1
                                             // The reset also wiped the ramp — this tick is pure DoT.
        assert_eq!(st.life_regen, -4);
        // A heavy DoT keeps the counter negative and drains through the
        // generic −120 loop (max 4 hp per examined chunk, `:19465`).
        let mut st2 = RegenState::default();
        let mut life2 = 100;
        in_.dot_regen = -60;
        for _ in 0..20 {
            let _ = update_life_regen(&mut st2, &in_, &mut life2);
        }
        assert!(life2 < 100);
    }

    #[test]
    fn campfire_and_expert_modify_the_ramp() {
        let mut st = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut life = 300;
        let mut in_ = inputs(400, 20);
        in_.campfire = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        // 8 × 1.1 × 1.25 = 11.0, +1 campfire regen → 12.
        assert_eq!(st.life_regen, 12);
        let mut st2 = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut life2 = 300;
        let mut in2 = inputs(400, 20);
        in2.expert_mode = true; // not well fed → ÷2
        let _ = update_life_regen(&mut st2, &in2, &mut life2);
        assert_eq!(st2.life_regen, 5); // banker's(8 × 1.25 / 2 = 5.0)
    }

    #[test]
    fn mana_delay_ramps_with_missing_mana_and_counts_down() {
        let mut st = RegenState::default();
        apply_mana_regen_delay(&mut st, 200, 200, false); // full
        // ManaV2 (`Player.cs:19511-19523`): the (0×240+45)×0.7 = 31 curve
        // caps at 4 — a bar with mana left always waits exactly 4 ticks.
        assert_eq!(st.mana_regen_delay, 4.0);
        apply_mana_regen_delay(&mut st, 200, 100, false); // half
        assert_eq!(st.mana_regen_delay, 4.0); // (120+45)×0.7 = 115 → cap 4
        apply_mana_regen_delay(&mut st, 200, 0, false); // empty: the V2 cap pins 4
        assert_eq!(st.mana_regen_delay, 4.0); // (240+45)×0.7 = 199 → V2 cap 4
                                                // Standing still counts the delay down twice per tick.
        let mut in_ = inputs(400, 200);
        in_.standing_still = true;
        let mut mana = 100;
        apply_mana_regen_delay(&mut st, 200, mana, false); // 4
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.mana_regen_delay, 2.0); // −1 base −1 still
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert!(st.mana_regen_delay <= 0.0); // 4 − 2×2 → 0
                                             // Once the delay is gone the regen line starts: base 200/3+1 = 67,
                                             // doubled while still → 134, ×(0.5+0.5·frac).
        assert!(st.mana_regen > 0);
    }

    /// W4-a6 — the Arcane Crystal's two rows (`Player.cs:19538-19541`,
    /// `:19561-19564`): −0.05 off the delay per delay tick (after the
    /// still/grapple extra) and `statManaMax2 / 50` extra regen inside the
    /// expired-delay window.
    #[test]
    fn the_arcane_crystal_shaves_the_delay_and_adds_regen() {
        let mut st = RegenState::default();
        let mut mana = 100;
        let mut in_ = inputs(400, 200);
        in_.standing_still = true;
        in_.used_arcane_crystal = true;
        apply_mana_regen_delay(&mut st, 200, mana, false); // 4
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        // −1 base −1 still −0.05 crystal = 1.95 (the plain path lands 2.0).
        assert!((st.mana_regen_delay - 1.95).abs() < 1e-5);
        // Drain the delay, then pin the regen line: base 200/3+1 = 67,
        // doubled while still → 134, + 200/50 = 4 → 138, ×(0.5+0.5·0.5).
        st.mana_regen_delay = 0.0;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.mana_regen, (138.0 * 0.75) as i32, "the +max/50 row");
    }

    /// W4-a6 reconcile — the Aegis Crystal's +0.2 rides its OWN input slot
    /// (`Player.cs:19214-19217`), added BETWEEN the base +1 (`:19213`) and
    /// the crimson +1 folded into `extra_time` (`:19218-19221`) — the C#'s
    /// f32 accumulation order (the g90 lane-7 shape, research/138 §2).
    #[test]
    fn the_aegis_crystal_adds_between_the_base_and_the_crimson() {
        let mut st = RegenState::default();
        let mut life = 100;
        let mut in_ = inputs(400, 200);
        in_.aegis_crystal = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert!(
            (st.life_regen_time - 1.2).abs() < 1e-5,
            "base +1 then crystal +0.2 (`:19213-19217`)"
        );
        // With the crimson row: +1 base, +0.2 crystal, +1 crimson = 2.2 —
        // the crystal's add lands BEFORE the extra_time fold, verbatim.
        in_.extra_time = 1.0;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert!((st.life_regen_time - 3.4).abs() < 1e-5, "1.2 + 1.0 + 1.2");
    }

    /// a08-r01-1 / c2054 — the Honey buff's `lifeRegenTime += 2f`
    /// (`Player.cs:19237`) lands AFTER the Shiny Stone `flag` block's snap/+4
    /// (`:19226-19234`), not with the crimson `+1` fold (`:19218-19221`) the
    /// caller packs it into (`player.rs`'s `extra_time` row adds
    /// `+ if self.holding(48) { 2.0 }`). Ramp 1796 + base 1 + crimson 1 = 1798
    /// → snap 1800 → +4 = 1804 → honey's +2 = 1806.
    #[test]
    fn honey_timer_add_lands_after_the_shiny_stone_block() {
        let mut st = RegenState::default();
        st.life_regen_time = 1796.0;
        let mut life = 100;
        let mut in_ = inputs(400, 200);
        in_.shiny_stone_still = true;
        in_.honey = true;
        in_.extra_time = 3.0; // crimson +1 and honey +2, the caller's fold
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen_time, 1806.0, "snap, +4, then honey's +2");
    }

    /// c2054 — the honey timer add must not ride the crimson `+1` fold: the
    /// old `(t + 1 + 3) - 2` add-then-subtract round trip loses an ulp at a
    /// binade boundary (`Player.cs:19218-19221` crimson `lifeRegenTime++` and
    /// `:19237` honey `lifeRegenTime += 2f` are separate statements). At
    /// 16_777_215.0 the base `++` hits 16_777_216.0 (ulp 2): the old stream
    /// gave 16_777_224.0, the C# order gives 16_777_222.0.
    #[test]
    fn c2054_honey_timer_add_matches_the_csharp_f32_stream_at_the_binade() {
        let mut st = RegenState::default();
        st.life_regen_time = 16_777_215.0;
        let mut life = 100;
        let mut in_ = inputs(400, 200);
        in_.shiny_stone_still = true; // the +4 block, no snap at 16.7M
        in_.honey = true;
        in_.extra_time = 3.0; // crimson +1 + honey +2 fold
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(
            st.life_regen_time, 16_777_222.0,
            "base +1 → 16_777_216, crimson +1 → 16_777_216, flag +4 → \
             16_777_220, honey +2 → 16_777_222 (`:19213-19239`)"
        );
    }

    /// a08-r01-4 — the starving lane: the setup (`Player.cs:19240-19261`)
    /// wipes the positive regen/counter/ramp and pins
    /// `-(120 * statLifeMax2 / 3000).max(4)`, and the drain (`:19443-19461`)
    /// chunks `120 * num12` of the counter for `(statLifeMax2 / 50).max(2)`
    /// damage, doubled in the desert/snow, killing with `ByOther(18)`.
    #[test]
    fn the_starving_lane_pins_the_drain_and_chunks_the_counter() {
        // max 200 → the setup pins -(120*200/3000) = -8; num12 = 200/50 = 4,
        // num13 = 480. A pre-armed counter -600 (minus the tick's -8) crosses
        // one chunk: count -128, 4 hp lost.
        let mut st = RegenState {
            life_regen_time: 2000.0,
            life_regen_count: -600,
            ..Default::default()
        };
        let mut life = 200;
        let mut in_ = inputs(200, 20);
        in_.starving = true;
        let death = update_life_regen(&mut st, &in_, &mut life);
        assert!(death.is_none(), "one chunk, still alive");
        assert_eq!(st.life_regen_count, -128, "-608 + 480");
        assert_eq!(life, 196, "HurtLifeRegen(4)");
        assert_eq!(st.life_regen, -8, "the pinned -(120*max/3000) drain");
        assert_eq!(
            st.life_regen_time, 0.0,
            "the setup wipes the ramp after the base +1 (`:19240-19261`)"
        );
        // `(ZoneDesert || ZoneSnow)` doubles the damage (`:19450`).
        let mut st = RegenState {
            life_regen_count: -600,
            ..Default::default()
        };
        let mut life = 200;
        let mut snow = in_;
        snow.zone_snow = true;
        let _ = update_life_regen(&mut st, &snow, &mut life);
        assert_eq!(life, 192, "the snow/desert doubling");
        // The killing chunk books `DotDeath::Starved` (`ByOther(18)`).
        let mut st = RegenState {
            life_regen_count: -600,
            ..Default::default()
        };
        let mut life = 3;
        let death = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(death, Some(DotDeath::Starved));
        // C# `:19452-19460` leaves statLife at −1 (3 − 4) when the loop exits
        // (`HurtLifeRegen` does not clamp; c19570/c19571).
        assert_eq!(life, -1);
        // `DeathText.Starved_1..3` (`Lang.cs:1142`).
        let (key, variants) = crate::death::death_text_key(DotDeath::Starved);
        assert_eq!((key, variants), ("DeathText.Starved", 3));
    }

    #[test]
    fn mana_regen_floor_and_refill_per_120() {
        // Nearly full bar, not still: 67 × (0.5 + 0.5·0.99) ≈ 66 → floor n/a;
        // the floor matters at tiny max mana: max 20 → 7 → ×~0.5 → 3 ≥ 2.
        let mut st = RegenState::default();
        let mut mana = 19;
        let in_ = inputs(400, 20);
        for _ in 0..60 {
            update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        }
        assert_eq!(mana, 20);
        assert!(st.mana_regen_count >= 0 && st.mana_regen_count < 120);
    }

    #[test]
    fn mana_refill_returns_true_on_the_last_point() {
        let mut st = RegenState::default();
        let mut mana = 20;
        let mut in_ = inputs(400, 20);
        in_.standing_still = true;
        // Drain the delay instantly and fill from 19 to 20 — the tick that
        // grants the final point returns true (the C# sound hook).
        st.mana_regen_delay = 0.0;
        mana = 19;
        let mut refills = 0;
        for _ in 0..40 {
            if update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default()) {
                refills += 1;
            }
            if mana == 20 && refills > 0 {
                break;
            }
        }
        assert_eq!(mana, 20);
        assert_eq!(refills, 1);
    }

    #[test]
    fn grapple_counts_as_still_for_mana() {
        let mut st = RegenState::default();
        st.mana_regen_delay = 1.0;
        let mut mana = 100;
        let mut in_ = inputs(400, 200);
        in_.grappling = true;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert!(st.mana_regen_delay <= 0.0); // −1 base −1 grapple
                                             // The regen line doubles while grappled: (200/3+1)×2 = 134, then
                                             // ×(0.5+0.5·(100/200)) = ×0.75 → 100.
        assert_eq!(st.mana_regen, 100);
    }

    // ---- S1-P-i19: the shipped ManaV2 machine --------------------------------

    #[test]
    fn s1_p_i19_check_mana_pays_the_scaled_cost_and_never_refuses() {
        // `Player.CheckMana` (`Player.cs:53237-53278`) under ManaV2
        // (`Testing/DebugOptions.cs:26`): enough mana pays `(int)(amount*manaCost)`;
        // the entry clears slowMagicUse (`:53239`).
        let mut mana = 20;
        let mut slow = true;
        assert!(check_mana(&mut mana, &mut slow, 9, 0.74, true));
        assert_eq!(mana, 20 - 6); // (int)(9 × 0.74) = 6
        assert!(!slow, "the entry clears the flag");
        // pay: false checks without spending (`:53243-53247`).
        assert!(check_mana(&mut mana, &mut slow, 9, 1.0, false));
        assert_eq!(mana, 14);
        // Not enough: the ManaV2 arm drains to 0, arms the slow cast and
        // STILL returns true (`:53271-53276`) — the weapon fires.
        let mut mana = 3;
        assert!(check_mana(&mut mana, &mut slow, 9, 1.0, true));
        assert_eq!(mana, 0);
        assert!(slow, "DoRunOutOfManaEffect arms slowMagicUse (:53282)");
        // Exactly enough pays to zero WITHOUT the slow flag (`:53241`).
        let mut mana = 9;
        let mut slow = true;
        assert!(check_mana(&mut mana, &mut slow, 9, 1.0, true));
        assert_eq!(mana, 0);
        assert!(!slow, "the >= arm never arms the slow cast");
    }

    #[test]
    fn s1_p_i19_check_mana_flower_lane_drinks_then_pays_before_the_v2_arm() {
        // `Player.cs:53249-53270`: a short pay with the Mana Flower runs
        // `QuickMana()` (`:53253`) and re-tests `statMana >= num`; paying from
        // the refilled bar leaves `slowMagicUse` false. The seam models a
        // drink that restores 20 mana.
        let mut mana = 3;
        let mut slow = true;
        let mut drank = 0;
        assert!(check_mana_with_quick_mana(
            &mut mana,
            &mut slow,
            9,
            1.0,
            true,
            true,
            |m| {
                drank += 1;
                *m = (*m + 20).min(20);
            },
        ));
        assert_eq!(drank, 1, "QuickMana ran once");
        assert_eq!(mana, 11, "refilled to 20, then paid 9");
        assert!(!slow, "the post-drink pay never arms slowMagicUse");
        // A drink that still cannot cover the cost falls to the flower lane's
        // ManaV2 empty arm (`:53263-53268`): drain to 0 + slow cast.
        let mut mana = 3;
        let mut slow = false;
        assert!(check_mana_with_quick_mana(
            &mut mana, &mut slow, 9, 1.0, true, true, |_| {},
        ));
        assert_eq!(mana, 0);
        assert!(slow);
        // Without the flower the seam never drinks (`:53271-53276`).
        let mut mana = 3;
        let mut slow = false;
        let mut drank = 0;
        assert!(check_mana_with_quick_mana(
            &mut mana,
            &mut slow,
            9,
            1.0,
            true,
            false,
            |_| drank += 1,
        ));
        assert_eq!(drank, 0);
        assert_eq!(mana, 0);
        assert!(slow);
    }

    #[test]
    fn s1_p_i19_the_mana_v2_delay_caps_at_four_and_pins_while_mana_remains() {
        // `ApplyManaRegenerationDelay` (`Player.cs:19511-19523`): the V2 cap
        // pins EVERY delay above 4 down to 4, then mana > 0 pins 4 again.
        // The empty bar's long curve (199) is capped to 4 — it does NOT
        // survive the V2 cap (the pre-V2 ladder no longer ships).
        let mut st = RegenState::default();
        apply_mana_regen_delay(&mut st, 200, 1, false);
        assert_eq!(st.mana_regen_delay, 4.0);
        apply_mana_regen_delay(&mut st, 200, 0, false);
        assert_eq!(st.mana_regen_delay, 4.0); // (1×240+45)×0.7 = 199 → V2 cap 4
        // The regen buff's 20 cap (`:19507-19510`) runs BEFORE the V2 cap —
        // both leave 4.
        apply_mana_regen_delay(&mut st, 200, 1, true);
        assert_eq!(st.mana_regen_delay, 4.0);
    }

    #[test]
    fn s1_p_i19_the_sub_four_window_regens_at_five_percent() {
        // `UpdateManaRegen` (`Player.cs:19545-19549`, `:19580-19583`): a
        // delay in (0, 4) counts as expired with flag3, scaling num10 by
        // 0.05 — the floor of 2 (`:19585-19588`) still applies.
        let mut st = RegenState {
            mana_regen_delay: 3.0,
            ..Default::default()
        };
        let mut mana = 100;
        let in_ = inputs(400, 200);
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        // delay 3 → 2 (still in the window); base 67 × (0.5+0.5·0.5) = 50.25
        // × 0.05 = 2.5125 → 2.
        assert_eq!(st.mana_regen_delay, 2.0);
        assert_eq!(st.mana_regen, 2);
        // At delay 5 the tick decrements to 4 and the window stays CLOSED
        // (`< 4f` is strict, evaluated AFTER the decrement `:19530-19549`):
        // the regen line stays 0 this tick.
        let mut st = RegenState {
            mana_regen_delay: 5.0,
            ..Default::default()
        };
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.mana_regen_delay, 4.0);
        assert_eq!(st.mana_regen, 0);
    }

    #[test]
    fn s1_p_i19_the_animation_gate_suppresses_only_the_full_bar_trigger() {
        // `UpdateManaRegen` (`Player.cs:19645-19657`): the chunk's +1 lands
        // BEFORE `flag4 = false` — while `itemAnimation > 0 || reuseDelay > 0`
        // the bar still fills, only the full-bar sound/dust trigger
        // (`:19662-19672`, gated on flag4) stays quiet.
        let mut st = RegenState {
            mana_regen_count: 119,
            mana_regen_delay: 0.0,
            ..Default::default()
        };
        let mut mana = 19;
        let mut in_ = inputs(400, 20);
        in_.standing_still = true;
        let flags = ManaRegenFlags { item_in_use: true };
        let refilled = update_mana_regen(&mut st, &in_, &mut mana, flags, &mut tr_core::UnifiedRandom::default());
        // base (20/3+1)×2 = 14 × (0.5+0.5·0.95) = 13.65 → 13; 119+13 = 132
        // → one chunk, the point lands, the trigger is suppressed.
        assert_eq!(mana, 20, "the point lands even mid-animation");
        assert!(!refilled, "the full-bar trigger is gated by flag4");
        assert_eq!(st.mana_regen_count, 12);
        // The gate down with a missing point: the same chunk shape grants
        // AND fires the trigger (`:19662-19673`).
        let mut st = RegenState {
            mana_regen_count: 119,
            mana_regen_delay: 0.0,
            ..Default::default()
        };
        let mut mana = 19;
        let refilled = update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(mana, 20);
        assert!(refilled, "the last point fires the sound/dust trigger");
    }

    /// Audit-4 c19578 — the five `Next(20, 26)` dust-scale draws ride the
    /// UpdatePlayers stream INLINE inside `UpdateManaRegen`
    /// (`Player.cs:19664-19667`), at the refill point (before the rest of
    /// `Player.Update`), and are stored for the drain. A full-bar idling tick
    /// (flag4 false) consumes no stream step.
    #[test]
    fn c19578_the_full_bar_refill_rolls_five_scales_inline_and_queues_them() {
        let mut st = RegenState {
            mana_regen_count: 119,
            mana_regen_delay: 0.0,
            ..Default::default()
        };
        let mut mana = 19;
        let mut in_ = inputs(400, 20);
        in_.standing_still = true;
        let mut rng = tr_core::UnifiedRandom::new(1234);
        let mut twin = tr_core::UnifiedRandom::new(1234);
        let refilled = update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut rng);
        assert!(refilled);
        assert_eq!(mana, 20);
        // Exactly the five `(float)Next(20, 26) * 0.1f` scale draws, in order.
        let expected = [
            twin.next_range(20, 26) as f32 * 0.1,
            twin.next_range(20, 26) as f32 * 0.1,
            twin.next_range(20, 26) as f32 * 0.1,
            twin.next_range(20, 26) as f32 * 0.1,
            twin.next_range(20, 26) as f32 * 0.1,
        ];
        assert_eq!(st.mana_full_scales, Some(expected));
        assert_eq!(rng, twin, "exactly five Next(20, 26) draws, no more");
        // Full bar idling: a chunk crosses 120 but flag4 stays false — no draws.
        let mut st2 = RegenState {
            mana_regen_count: 240,
            mana_regen_delay: 0.0,
            ..Default::default()
        };
        let mut mana2 = 20;
        let mut rng2 = tr_core::UnifiedRandom::new(99);
        let mut twin2 = tr_core::UnifiedRandom::new(99);
        assert!(!update_mana_regen(
            &mut st2,
            &in_,
            &mut mana2,
            ManaRegenFlags::default(),
            &mut rng2
        ));
        assert_eq!(st2.mana_full_scales, None);
        assert_eq!(rng2, twin2, "no draws on a full bar");
    }

    #[test]
    fn s1_p_i19_the_full_bar_trigger_only_fires_on_a_granted_point() {
        // `Player.cs:19658-19673`: at max mana with no point granted
        // (flag4 false) the clamp runs but the trigger stays quiet — a
        // full bar idling never re-fires the sound every chunk.
        let mut st = RegenState {
            mana_regen_count: 240,
            mana_regen_delay: 0.0,
            ..Default::default()
        };
        let mut mana = 20;
        let in_ = inputs(400, 20);
        let refilled = update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(mana, 20);
        assert!(!refilled, "already full — no trigger");
    }

    /// W4-f49 lane 12 census — the Mana Regeneration Potion (item 293,
    /// buffType 6 / buffTime 28800, `Item.cs:4293-4304`) ladder, end to end
    /// on the engine. Buff 6 (`:10039-10042` → `RegenInputs::mana_regen_buff`)
    /// acts at FOUR sites, all pinned here against the no-buff twin at the
    /// same bar fraction (moving, so `standing_still`/`grappling` cannot
    /// masquerade as the buff):
    /// 1. the delay cap 20 (`:19507-19510`, pre-V2 — under the shipped V2
    ///    cap both land at 4, the i19 witness pins that);
    /// 2. the extra delay decrement (`:19534-19537`);
    /// 3. the regen-line doubling (`:19557-19560`);
    /// 4. `num9 = 1` (`:19569-19573`) — the mana-fraction scaler pins at
    ///    1.0 instead of ramping 0.5→1.0 with the bar.
    /// There is NO per-tier ladder: buff 6 is a single boolean, one slot.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f49_the_buff_six_ladder_doubles_the_line_and_pins_the_scaler() {
        // Site 2 — the countdown: delay 4, moving. Without the buff −1 → 3
        // (inside the V2 sub-4 window, ×0.05); with it −1 −1 → 2.
        let mut off = RegenState { mana_regen_delay: 4.0, ..Default::default() };
        let mut on = RegenState { mana_regen_delay: 4.0, ..Default::default() };
        let in_off = inputs(400, 200);
        let mut in_on = inputs(400, 200);
        in_on.mana_regen_buff = true;
        let mut mana = 100;
        update_mana_regen(&mut off, &in_off, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        update_mana_regen(&mut on, &in_on, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(off.mana_regen_delay, 3.0);
        assert_eq!(on.mana_regen_delay, 2.0, "the buff's extra decrement");
        // Both are inside the (0,4) window → the ×0.05 floor arm: base 67,
        // off 67 × 0.75 × 0.05 = 2.5125 → 2; on 134 × 1.0 × 0.05 = 6.7 → 6.
        assert_eq!(off.mana_regen, 2);
        assert_eq!(on.mana_regen, 6, "doubled line × pinned scaler, floored");
        // Sites 3+4 — the expired-delay line at the SAME fraction (0.5):
        // off 67 × (0.5 + 0.5·0.5) = 50.25 → 50; on (67×2) × 1.0 = 134.
        let mut off = RegenState::default();
        let mut on = RegenState::default();
        let mut mana = 100;
        update_mana_regen(&mut off, &in_off, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        update_mana_regen(&mut on, &in_on, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(off.mana_regen, 50, "the 0.5-base fraction ramp");
        assert_eq!(on.mana_regen, 134, "the doubling + the 1.0 scaler");
        // The scaler pin holds at an EMPTY bar too (num6 = 0): off would
        // halve (67 × 0.5 = 33.5 → 33), the buff keeps the full 134.
        let mut off = RegenState::default();
        let mut on = RegenState::default();
        let mut mana = 0;
        update_mana_regen(&mut off, &in_off, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        update_mana_regen(&mut on, &in_on, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(off.mana_regen, 33, "0.5 at the empty bar");
        assert_eq!(on.mana_regen, 134, "num9 = 1 ignores the fraction");
        // The buff does NOT stack per slot: `manaRegenBuff` is a bool assign
        // (`:10041`), two 6-slots leave the same ladder (the scan witness in
        // player.rs pins the flag; here the engine takes one bool).
    }

    // ---- W4-d117: the mana-regen census fill --------------------------------

    #[test]
    fn w4_d117_nebula_counter_grants_one_mana_per_six_and_zeroes_at_tier_zero() {
        // `ApplyNebulaBuffMana` (`Player.cs:19677-19697`): tier accrual, the
        // single-if ≥6 grant (at most +1/tick even at tier 3), the ≥max clamp
        // (`:19687`) and the tier-0 counter wipe (`:19695`).
        let mut st = RegenState::default();
        let mut mana = 10;
        let mut in_ = inputs(400, 200);
        in_.nebula_level_mana = 1;
        st.mana_regen_delay = 100.0; // the regen line stays off — pure nebula
        for _ in 0..5 {
            update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        }
        assert_eq!(st.nebula_mana_counter, 5);
        assert_eq!(mana, 10); // 5 < 6 — nothing yet
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(mana, 11); // counter 6 → −6 → +1 (`:19683-19686`)
        assert_eq!(st.nebula_mana_counter, 0);
        // Tier 3: counter 0→3→6 grants at tick 2, then 3→6 grants again at
        // tick 4 — ONE point per crossing, never a loop of multiple grants.
        let mut st = RegenState {
            mana_regen_delay: 100.0,
            ..Default::default()
        };
        let mut mana = 10;
        in_.nebula_level_mana = 3;
        let mut gains = 0;
        for _ in 0..4 {
            let before = mana;
            update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
            let gain = mana - before;
            assert!(gain <= 1, "single-if grant, got {gain}");
            gains += gain;
        }
        assert_eq!(gains, 2);
        assert_eq!(st.nebula_mana_counter, 0); // 3×4 = 12 = two clean chunks
        // The ≥max clamp fires on the grant tick (`:19687-19690`).
        let mut st = RegenState {
            nebula_mana_counter: 5,
            ..Default::default()
        };
        let mut mana = 200;
        in_.nebula_level_mana = 1;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(mana, 200); // +1 → 201 → clamped back to max
        assert_eq!(st.nebula_mana_counter, 0);
        // Tier 0 zeroes a partial counter (`:19695`) — NOT ResetEffects.
        in_.nebula_level_mana = 0;
        st.nebula_mana_counter = 4;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.nebula_mana_counter, 0);
    }

    #[test]
    fn w4_d117_nebula_runs_before_the_delay_countdown() {
        // `Player.cs:19529`: the FIRST statement of UpdateManaRegen — a
        // primed counter grants even while the delay still blocks the line.
        let mut st = RegenState {
            nebula_mana_counter: 5,
            mana_regen_delay: 4.0,
            ..Default::default()
        };
        let mut mana = 10;
        let mut in_ = inputs(400, 200);
        in_.nebula_level_mana = 1;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(mana, 11); // the nebula point landed
        assert_eq!(st.mana_regen_delay, 3.0); // countdown ran after
        // The sub-4 window opened this same tick (flag3) — the line runs at
        // ×0.05 with the floor of 2 (`:19545-19549`, `:19585-19588`).
        assert_eq!(st.mana_regen, 2);
    }

    #[test]
    fn w4_d117_arcane_crystal_shaves_the_delay_by_five_hundredths() {
        // `Player.cs:19538-19541`: −0.05 per tick, stacked on the base −1 and
        // the still/grapple/buff −1, ONLY while the delay is positive.
        let mut st = RegenState {
            mana_regen_delay: 4.0,
            ..Default::default()
        };
        let mut mana = 100;
        let mut in_ = inputs(400, 200);
        in_.standing_still = true;
        in_.used_arcane_crystal = true;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert!(
            (st.mana_regen_delay - 1.95).abs() < 1e-6,
            "4 −1 −1 −0.05 = 1.95, got {}",
            st.mana_regen_delay
        );
        // Without the crystal the same tick leaves 2.0.
        let mut st = RegenState {
            mana_regen_delay: 4.0,
            ..Default::default()
        };
        in_.used_arcane_crystal = false;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.mana_regen_delay, 2.0);
        // An expired delay is not decremented at all (`:19530`).
        let mut st = RegenState::default();
        in_.used_arcane_crystal = true;
        update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
        assert_eq!(st.mana_regen_delay, 0.0);
    }

    #[test]
    fn w4_d117_arcane_crystal_adds_max_over_fifty_to_the_regen_line() {
        // `Player.cs:19561-19564`: +statManaMax2/50 AFTER the still doubling
        // and BEFORE the bar-fraction scale.
        let tick = |crystal: bool, still: bool| -> i32 {
            let mut st = RegenState::default();
            let mut mana = 100;
            let mut in_ = inputs(400, 200);
            in_.used_arcane_crystal = crystal;
            in_.standing_still = still;
            update_mana_regen(&mut st, &in_, &mut mana, ManaRegenFlags::default(), &mut tr_core::UnifiedRandom::default());
            st.mana_regen
        };
        // Moving, no crystal: 67 × (0.5+0.5·0.5) = 50.25 → 50.
        assert_eq!(tick(false, false), 50);
        // Moving, crystal: (67+4) × 0.75 = 53.25 → 53.
        assert_eq!(tick(true, false), 53);
        // Still, crystal: (134+4) × 0.75 = 103.5 → 103 — the +4 rides AFTER
        // the doubling (before it: (67+4)×2 × 0.75 = 106.5 → 106), so the
        // still arm is the order witness.
        assert_eq!(tick(true, true), 103);
    }

    #[test]
    fn w4_d117_expert_halving_uses_the_world_difficulty() {
        // `Player.cs:19358`: `Main.expertMode && !wellFed` — the WORLD flag,
        // not a player buff. The caller wires `buffs.expert_mode` into the
        // input; without it the expert world never halves the ramp.
        let ramp = |expert: bool, fed: bool| -> i32 {
            let mut st = RegenState {
                life_regen_time: 3000.0,
                ..Default::default()
            };
            let mut life = 300;
            let mut in_ = inputs(400, 20);
            in_.expert_mode = expert;
            in_.well_fed = fed;
            let _ = update_life_regen(&mut st, &in_, &mut life);
            st.life_regen
        };
        assert_eq!(ramp(false, false), 10); // 8 × 1.25 → banker's 10
        assert_eq!(ramp(true, false), 5); // ÷2 → 5
        assert_eq!(ramp(true, true), 10); // well fed cancels the halving
    }

    #[test]
    fn fast_lane_takes_exactly_five_per_600_chunk_and_returns_early() {
        // DW-1.1 — Player.cs:19419-19442: `while count <= -600` chunks of
        // HurtLifeRegen(5), then `return` keeps the generic −120 lane out of
        // the tick.
        let mut in_ = inputs(400, 20);
        in_.dot_fast_lane = true;
        // One chunk at −720 leaves −120 in the counter: the generic lane
        // would take 1 more hp — exactly 5 proves the early return.
        let mut st = RegenState {
            life_regen_count: -720,
            ..Default::default()
        };
        let mut life = 100;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(life, 95);
        assert_eq!(st.life_regen_count, -120);
        // The `<=` boundary: −599 does not chunk, −600 does.
        let mut st2 = RegenState {
            life_regen_count: -599,
            ..Default::default()
        };
        let mut life2 = 100;
        let _ = update_life_regen(&mut st2, &in_, &mut life2);
        assert_eq!(life2, 100);
        let mut st3 = RegenState {
            life_regen_count: -600,
            ..Default::default()
        };
        let mut life3 = 100;
        let _ = update_life_regen(&mut st3, &in_, &mut life3);
        assert_eq!(life3, 95);
        // A deep counter chunks repeatedly: −1300 → two 5-dmg chunks.
        let mut st4 = RegenState {
            life_regen_count: -1300,
            ..Default::default()
        };
        let mut life4 = 100;
        let _ = update_life_regen(&mut st4, &in_, &mut life4);
        assert_eq!(life4, 90);
        assert_eq!(st4.life_regen_count, -100);
    }

    #[test]
    fn generic_lane_chunks_are_at_most_four_per_120() {
        // DW-1.2 — Player.cs:19463-19465: num11 = Min(count/−120, 4) hp per
        // chunk; the counter absorbs 120*num11 before the next chunk.
        let chunk = |start: i32, life: i32| -> (i32, i32, Option<DotDeath>) {
            let mut st = RegenState {
                life_regen_count: start,
                ..Default::default()
            };
            let mut hp = life;
            let death = update_life_regen(&mut st, &inputs(400, 20), &mut hp);
            (hp, st.life_regen_count, death)
        };
        assert_eq!(chunk(-119, 100), (100, -119, None)); // below the lane
        assert_eq!(chunk(-120, 100), (99, 0, None)); // one 1-hp chunk
        assert_eq!(chunk(-121, 100), (99, -1, None)); // division truncates
        assert_eq!(chunk(-240, 100), (98, 0, None)); // one 2-hp chunk
        assert_eq!(chunk(-360, 100), (97, 0, None));
        assert_eq!(chunk(-480, 100), (96, 0, None)); // the 4-hp cap
        assert_eq!(chunk(-601, 100), (95, -1, None)); // capped: chunks 4 + 1
    }

    #[test]
    fn generic_lane_death_reasons_follow_the_lane_split() {
        // DW-1.2 — Player.cs:19425-19439 (fast: 7/12/8) and :19468-19490
        // (generic: 22/9/10/23/8): the engine returns the caller-precomputed
        // reason of the killing lane — one unit per number. The priority
        // *selection* itself is Phase 2's derivation.
        let kill = |fast: bool, reason: DotDeath| -> Option<DotDeath> {
            let mut st = RegenState {
                life_regen_count: if fast { -600 } else { -120 },
                ..Default::default()
            };
            let mut in_ = inputs(400, 20);
            in_.dot_fast_lane = fast;
            if fast {
                in_.dot_death_fast = reason;
            } else {
                in_.dot_death_generic = reason;
            }
            let mut hp = 1; // the first chunk kills in both lanes
            update_life_regen(&mut st, &in_, &mut hp)
        };
        for reason in [DotDeath::Suffocation, DotDeath::Tongued, DotDeath::Burned] {
            assert_eq!(kill(true, reason), Some(reason));
        }
        for reason in [
            DotDeath::VampireSunlight,
            DotDeath::Poison,
            DotDeath::Electrified,
            DotDeath::ChlorophyteSpore,
            DotDeath::Burned,
        ] {
            assert_eq!(kill(false, reason), Some(reason));
        }
    }

    #[test]
    fn counter_minus_2000_yields_several_chunks_and_one_reason() {
        // c2057 — `Player.cs:19421/19463`: a deeply negative counter chunks
        // repeatedly in one tick; at most one death reason comes out.
        // Generic lane (`:19463-19490`): −2000 on the counter → four capped
        // 4-hp chunks (hp 100 → 84, counter −2000 + 480×4 = −80).
        let mut st = RegenState::default();
        let mut hp = 100;
        let mut in_ = inputs(400, 20);
        in_.dot_regen = -2000; // one-tick dump onto the counter
        let death = update_life_regen(&mut st, &in_, &mut hp);
        assert_eq!(hp, 84); // 4 × 4 hp
        assert_eq!(st.life_regen_count, -80); // −2000 + 480×4
        assert_eq!(death, None);
        // Fast lane killing mid-way (`:19421-19440`): −2000 → three 600
        // chunks to −200; hp 12 → 7 → 2 → −3. C# leaves statLife at −3 and
        // calls KillMe on the third chunk; the engine returns one per-tick
        // reason (c19570/c19571).
        let mut st2 = RegenState::default();
        let mut hp2 = 12;
        in_.dot_fast_lane = true;
        in_.dot_death_fast = DotDeath::Suffocation;
        let death2 = update_life_regen(&mut st2, &in_, &mut hp2);
        assert_eq!(hp2, -3, "C# statLife 12 − 5 − 5 − 5 = −3");
        assert_eq!(death2, Some(DotDeath::Suffocation));
        assert_eq!(st2.life_regen_count, -200); // three 600-chunks
    }

    #[test]
    fn dot_drain_still_runs_when_hp_already_gone() {
        // c2056 — C# `:19419-19442`: the fast lane has NO `statLife <= 0`
        // guard before `while (lifeRegenCount <= -600)`; an already-dead player
        // still drains to the C# remainder (`lifeRegenCount += 600;
        // HurtLifeRegen(5);` and the `statLife <= 0` arm fires `KillMe`,
        // `:19425-19439`). −2000 at hp 0 → three chunks: count −200, hp −15.
        let mut st = RegenState {
            life_regen_count: -2000,
            ..Default::default()
        };
        let mut hp = 0;
        let mut in_ = inputs(400, 20);
        in_.dot_fast_lane = true;
        let death = update_life_regen(&mut st, &in_, &mut hp);
        assert_eq!(death, Some(DotDeath::Burned)); // `ByOther(8)` `:19437`
        assert_eq!(hp, -15, "C# `:19424-19425` chunks 3 × 5 with no clamp");
        assert_eq!(st.life_regen_count, -200); // −2000 + 600×3
        // The generic lane has no early exit either (`:19463-19491`): −120 at
        // hp 0 drains the chunk, count 0, hp −1, and returns the reason.
        let mut st2 = RegenState {
            life_regen_count: -120,
            ..Default::default()
        };
        let mut hp2 = 0;
        let death2 = update_life_regen(&mut st2, &inputs(400, 20), &mut hp2);
        assert_eq!(death2, Some(DotDeath::Burned));
        assert_eq!(hp2, -1, "C# `:19467` leaves statLife at −1");
        assert_eq!(st2.life_regen_count, 0);
    }

    /// c2057 / c19570 / c19571 — C# parity: the drain loops have NO break
    /// (`Player.cs:19421-19440` `while (lifeRegenCount <= -600)`,
    /// `:19452-19460`, `:19463-19490`), so a deep counter keeps chunking and
    /// calls `KillMe` on every chunk with `statLife` driven negative
    /// (−1300 → −700 → −100, statLife −7). The engine drains the loop to the
    /// C# remainder and surfaces one per-tick death reason.
    #[test]
    fn dot_chunk_loop_drains_to_completion_like_csharp() {
        // Generic lane (`:19463-19490`): hp 1 dies on the single −120
        // chunk (count → 0, hp → 0).
        let mut st = RegenState {
            life_regen_count: -120,
            ..Default::default()
        };
        let mut hp = 1;
        let death = update_life_regen(&mut st, &inputs(400, 20), &mut hp);
        assert_eq!(death, Some(DotDeath::Burned)); // the default generic reason
        assert_eq!(hp, 0, "1 hp − 1 = 0");
        assert_eq!(st.life_regen_count, 0); // the killing chunk already added 120
        // Deeper counter (`:19421-19440`): C# runs −1300 → −700 → −100 and
        // leaves hp at −7 with two KillMe calls; the engine drains both
        // 600-chunks and returns the lane reason.
        let mut st2 = RegenState {
            life_regen_count: -1300,
            ..Default::default()
        };
        let mut hp2 = 3;
        let mut in2 = inputs(400, 20);
        in2.dot_fast_lane = true;
        let death2 = update_life_regen(&mut st2, &in2, &mut hp2);
        assert_eq!(death2, Some(DotDeath::Burned));
        assert_eq!(hp2, -7, "C# statLife 3 − 5 − 5 = −7");
        assert_eq!(st2.life_regen_count, -100, "C#: −1300 + 600×2 = −100");
    }

    /// W4-g89i — the Aegis Crystal's permanent +0.2 lifeRegenTime
    /// (`Player.cs:19214-19217`), added BETWEEN the base +1 (`:19213`) and
    /// the crimson +1 folded into `extra_time` (`:19218-19221`) — the C#'s
    /// f32 accumulation order (the g90 lane-7 shape, research/138 §3.3;
    /// the a6 reconcile adopted it over the pre-summed `extra_time` fold).
    #[test]
    fn w4_g89i_the_aegis_crystal_adds_between_the_base_and_the_crimson() {
        let mut st = RegenState::default();
        let mut life = 100;
        let mut in_ = inputs(400, 200);
        in_.aegis_crystal = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert!(
            (st.life_regen_time - 1.2).abs() < 1e-5,
            "base +1 then crystal +0.2 (`:19213-19217`)"
        );
        // With the crimson row: +1 base, +0.2 crystal, +1 crimson = 2.2 —
        // the crystal's add lands BEFORE the extra_time fold, verbatim.
        in_.extra_time = 1.0;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert!((st.life_regen_time - 3.4).abs() < 1e-5, "1.2 + 1.0 + 1.2");
        // Without the crystal the same two ticks read 1.0 then 2.0 + 1.0.
        let mut plain = RegenState::default();
        let mut life2 = 100;
        let mut in2 = inputs(400, 200);
        let _ = update_life_regen(&mut plain, &in2, &mut life2);
        assert_eq!(plain.life_regen_time, 1.0, "no crystal, base only");
        in2.extra_time = 1.0;
        let _ = update_life_regen(&mut plain, &in2, &mut life2);
        assert_eq!(plain.life_regen_time, 3.0, "1.0 + 1.0 + 1.0");
    }

    // ---- a08-r01: the held-DoT gate and the missing regen rows --------------

    #[test]
    fn a08_r01_dot_held_clamps_when_the_folded_net_is_zero() {
        // `:19050-19058` — the clamp is per buff, not on the folded net:
        // Poisoned's −4 plus Honey's +4 mitigation (`:19197-19204`) nets 0 in
        // `dot_regen`, and vanilla still zeroes a positive regen. Bleeding sets
        // `dot_resets_time` too (`player.rs::derive_dot_inputs`), so that flag cannot
        // be the gate — the caller's `dot_held` is.
        let tick = |held: bool| -> i32 {
            let mut st = RegenState {
                life_regen_time: 2000.0,
                ..Default::default()
            };
            let mut life = 300;
            let mut in_ = inputs(400, 20);
            in_.extra_regen = 5; // the accessory fold — a POSITIVE regen
            in_.dot_regen = 0; // poisoned −4 + honey +4
            in_.dot_resets_time = true;
            in_.bleed = true; // the buff that made the flag ambiguous
            in_.dot_held = held;
            let _ = update_life_regen(&mut st, &in_, &mut life);
            st.life_regen
        };
        assert_eq!(tick(false), 5, "no held fact → the DoT clamp is skipped");
        assert_eq!(tick(true), 0, "the held DoT zeroes the positive fold");
    }

    #[test]
    fn a08_r01_soul_drain_and_hearty_meal_add_their_rows() {
        // `:19222-19225` — the pre-snap `lifeRegenTime += 2f`; `:19262-19267` —
        // `num3 = (5 + soulDrain) / 2` into BOTH the timer and the regen;
        // `:19268-19272` — `num4 = 3 * 120 / 60` = 6 regen, no timer.
        let mut st = RegenState::default();
        let mut life = 100;
        let mut in_ = inputs(400, 20);
        in_.soul_drain = 3;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen_time, 7.0, "base +1, pre-snap +2, num3 +4");
        assert_eq!(st.life_regen, 4, "num3 = (5 + 3) / 2");
        let mut st2 = RegenState::default();
        let mut in2 = inputs(400, 20);
        in2.hearty_meal = true;
        let _ = update_life_regen(&mut st2, &in2, &mut life);
        assert_eq!(st2.life_regen, 6, "3 * 120 / 60");
        assert_eq!(st2.life_regen_time, 1.0, "heartyMeal adds no timer");
    }

    #[test]
    fn a08_r01_starving_wipes_the_ramp_and_pins_the_flat_drain() {
        // `:19240-19261` — the positive regen, the counter and the ramp are
        // wiped, then `lifeRegen = -(120 * statLifeMax2 / 3000).max(4)`.
        let mut st = RegenState {
            life_regen_time: 2000.0,
            life_regen_count: 50,
            ..Default::default()
        };
        let mut life = 300;
        let mut in_ = inputs(400, 20);
        in_.starving = true;
        let _ = update_life_regen(&mut st, &in_, &mut life);
        assert_eq!(st.life_regen_time, 0.0, "the ramp is wiped");
        assert_eq!(st.life_regen, -16, "120 * 400 / 3000 = 16");
        assert_eq!(st.life_regen_count, -16, "the counter wiped, then the drain");
        // The floor of 4: max 100 → 120 * 100 / 3000 = 4 exactly.
        let mut st2 = RegenState::default();
        let mut in2 = inputs(100, 20);
        in2.starving = true;
        let _ = update_life_regen(&mut st2, &in2, &mut life);
        assert_eq!(st2.life_regen, -4, "the floor of 4 (`:19256-19259`)");
    }

    /// C0083 — `RegenInputs.max_life` is the EFFECTIVE `statLifeMax2` (e.g.
    /// 500 base + Lifeforce 20% = 600), not the base `statLifeMax`: the regen
    /// scale (`Player.cs:19366-19368`), the Shiny Stone gate (`:19374`), the
    /// heal ceiling/clamp (`:19392-19396`), the starving drain rate
    /// (`:19255` / `:19445`) and the starving kill timing (`:19452-19460`) all
    /// read `statLifeMax2` in the C#. The engine honors `max_life` as 600 in
    /// every one of them; the fix on the caller side
    /// (`player.rs::update_survival_regen` passing `self.stat_life_max2`) is
    /// guarded by `a5_c0083_player_caller_passes_stat_life_max2`.
    #[test]
    fn a5_c0083_life_regen_uses_effective_stat_life_max2() {
        // 1. Regen scale: tier 8 standing = 8 * 1.25 = 10; 10 * (600/400 *
        //    0.85 + 0.15) = 14.25 -> 14, vs 12.125 -> 12 at the base 500.
        let mut eff = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut base = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut life_e = 550;
        let mut life_b = 550;
        let _ = update_life_regen(&mut eff, &inputs(600, 20), &mut life_e);
        let _ = update_life_regen(&mut base, &inputs(500, 20), &mut life_b);
        assert_eq!(eff.life_regen, 14, "statLifeMax2 600 scales the add");
        assert_eq!(base.life_regen, 12, "base 500 scales the add lower");

        // 2. Shiny Stone gate (`:19374`): with hp 550 between the base 500 and
        //    the effective 600 the sparkle counter fires only at 600.
        let mut eff = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut base = RegenState {
            life_regen_time: 3000.0,
            ..Default::default()
        };
        let mut in_e = inputs(600, 20);
        in_e.shiny_stone_still = true;
        let mut in_b = inputs(500, 20);
        in_b.shiny_stone_still = true;
        let mut life_e = 550;
        let mut life_b = 550;
        let _ = update_life_regen(&mut eff, &in_e, &mut life_e);
        let _ = update_life_regen(&mut base, &in_b, &mut life_b);
        assert_eq!(eff.shiny_gate_time, Some(3005.0), "gate opens at 550 < 600");
        assert_eq!(eff.life_regen_count, 19, "18 regen + 1 gate tick");
        assert_eq!(base.shiny_gate_time, None, "no gate at 550 >= 500");
        assert_eq!(base.life_regen_count, 16, "no gate tick at the base cap");

        // 3. Heal ceiling/clamp (`:19392-19396`): a full chunk heals 550 -> 551
        //    at the effective 600, while the base 500 clamps 550 down to 500.
        let mut st_e = RegenState {
            life_regen_count: 120,
            ..Default::default()
        };
        let mut st_b = RegenState {
            life_regen_count: 120,
            ..Default::default()
        };
        let mut life_e = 550;
        let mut life_b = 550;
        let _ = update_life_regen(&mut st_e, &inputs(600, 20), &mut life_e);
        let _ = update_life_regen(&mut st_b, &inputs(500, 20), &mut life_b);
        assert_eq!(life_e, 551, "heal lands past the base cap");
        assert_eq!(life_b, 500, "base cap clamps the over-max bar");

        // 4. Starving drain rate (`:19255` + `:19445`): at 600 the setup pins
        //    -(120 * 600 / 3000) = -24 and a 1440 chunk deals 600/50 = 12;
        //    at the base 500 those are -20 and a 1200 chunk for 10.
        let mut st_e = RegenState {
            life_regen_count: -1500,
            ..Default::default()
        };
        let mut st_b = RegenState {
            life_regen_count: -1500,
            ..Default::default()
        };
        let mut in_e = inputs(600, 20);
        in_e.starving = true;
        let mut in_b = inputs(500, 20);
        in_b.starving = true;
        let mut life_e = 600;
        let mut life_b = 600;
        let _ = update_life_regen(&mut st_e, &in_e, &mut life_e);
        let _ = update_life_regen(&mut st_b, &in_b, &mut life_b);
        assert_eq!(st_e.life_regen, -24, "-(120 * 600 / 3000)");
        assert_eq!(st_e.life_regen_count, -84, "-1524 + 1440");
        assert_eq!(life_e, 588, "HurtLifeRegen(600 / 50 = 12)");
        assert_eq!(st_b.life_regen, -20, "-(120 * 500 / 3000)");
        assert_eq!(st_b.life_regen_count, -320, "-1520 + 1200");
        assert_eq!(life_b, 590, "HurtLifeRegen(500 / 50 = 10)");

        // 5. Starving death timing (`:19452-19460`): at hp 11 the 12-dmg
        //    chunk kills at 600 (11 - 12 = -1), the 10-dmg chunk leaves 1 at
        //    the base 500.
        let mut st_e = RegenState {
            life_regen_count: -1500,
            ..Default::default()
        };
        let mut st_b = RegenState {
            life_regen_count: -1500,
            ..Default::default()
        };
        let mut life_e = 11;
        let mut life_b = 11;
        let death_e = update_life_regen(&mut st_e, &in_e, &mut life_e);
        let death_b = update_life_regen(&mut st_b, &in_b, &mut life_b);
        assert_eq!(death_e, Some(DotDeath::Starved));
        assert_eq!(life_e, -1, "one 12-dmg chunk kills");
        assert_eq!(death_b, None, "10 dmg leaves hp 1");
        assert_eq!(life_b, 1);
    }

    /// C0083 — source-scan: the single production caller
    /// (`player.rs::update_survival_regen`) must build `RegenInputs` with
    /// `max_life: self.stat_life_max2` (the effective `statLifeMax2`, rebased
    /// at `ResetEffects` and raised by Lifeforce), not the base `self.max_hp`.
    /// RED until the cross-file one-liner from the ch-24 report is applied;
    /// GREEN after.
    #[test]
    fn a5_c0083_player_caller_passes_stat_life_max2() {
        let src = include_str!("player.rs");
        assert!(
            src.contains("max_life: self.stat_life_max2"),
            "player.rs::update_survival_regen must pass stat_life_max2 (C0083)"
        );
        assert!(
            !src.contains("max_life: self.max_hp"),
            "base max_hp must not feed RegenInputs.max_life (C0083)"
        );
    }
}
