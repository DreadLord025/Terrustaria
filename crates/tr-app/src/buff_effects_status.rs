//! S1-E-7 wave E — the `Player.UpdateBuffs` fourth missing block
//! (`Player.cs:11481-12087`, 37 ids: the late pet family 84…136, the
//! DoT/status tail 80/320/353/163/164/194/195/196/197/198/145/43, Werewolf
//! 28, the hunger tiers 333/334 and Hearty Meal 336).
//!
//! Claim + live-set census: `docs/research/28e-wave-e-claim.md` (c16 owns
//! `:9914-10048`, c17 `:10318-10461`, c18 `:10462-10976`; wave B's
//! `:10049-10317` rows stay wave-B-owned even where still unwired).
//!
//! Disjoint-wave design (the wave-B seam pattern): this module is a PURE
//! effect table — `apply_status_effect_arm` matches one `buffType[j]` id
//! and folds its writes into a `StatusEffects` accumulator, exactly like
//! the C# arm writes into the `Player` fields. `run_status_buff_chain` is
//! the slot-ordered driver over `&mut BuffSlots` mirroring the C# `for j`
//! loop with the `DelBuff(j); j--` rescan (Werewolf `:11982-11983`) and
//! the delete-without-rescan `continue` (Shimmering `:11872`/`:11898`).
//! The arms are LIVE, not test-only: `buff_frame_wiring.rs` imports
//! `apply_status_effect_arm` and calls it per slot inside
//! `update_buff_frame`, which `player.rs` drives from the `UpdateBuffs`
//! slot of the live update path (`player.rs:14865`, before the
//! `remove_expired_buffs` purge). `run_status_buff_chain` is the
//! slot-ordered test driver (the single-player tick uses the wiring loop).
//!
//! RNG census of the block: ZERO direct `Main.rand` draws. The only
//! indirect rolls are the pet `Projectile.NewProjectile` init draws
//! (`:11492` etc.) — recorded as spawn REQUESTS, the pool seam owns them
//! (the wired accessory module's `pool.spawn` precedent).

use crate::buffs::{BuffSlots, MAX_BUFFS};

/// The per-tick context the arms read besides `buffType`/`buffTime`.
/// `whoAmI == Main.myPlayer` collapses to true in the single-player port
/// (Shimmering's remote-player early `continue` `:11864-11867` never fires),
/// matching every other ported `UpdateBuffs` arm.
pub struct StatusEffectContext<'a> {
    /// `ownedProjectileCounts` (`Player.cs:12293-12301` recount) — the pet
    /// spawn gates read it (`:11486` etc.).
    pub owned_projectile_counts: &'a [i32],
    /// `Main.dayTime` — the Werewolf arm's gate (`:11970`).
    pub day_time: bool,
    /// `wolfAcc` / `merman` (`:11970`) — the Moon Charm / Neptune's Shell
    /// accessory flags (`UpdateEquips` writes them, `:15237-15238`, `:15285`;
    /// the `merman` gate at `:25759-25770`).
    pub wolf_acc: bool,
    pub merman: bool,
    /// `shimmerWet` (`:11876`).
    pub shimmer_wet: bool,
    /// The entity box — the pet spawn centre (`base.position + width/2,
    /// height/2`, `:11492`) and Shimmering's tile scan / fallStart
    /// (`:11863-11891`).
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    /// `Main.UnderworldLayer` (`:11868`).
    pub underworld_layer: f32,
    /// `WorldGen.SolidTile3(x, y)` (`:11886`) — supplied by the caller so
    /// this table stays world-free; the scan loop itself is ported here.
    pub solid3: &'a dyn Fn(i32, i32) -> bool,
}

/// One late-pet row: the buff id, the `Player` pet-flag field name (the
/// C# bool the arm sets), the pet projectile kind and the C# arm head.
/// The 20 plain rows are verbatim copies of the
/// `BuffHandle_SpawnPetIfNeededAndSetTime` shape (`Player.cs:12303-12334`):
/// pin 18000, set the flag, spawn at the entity centre only while the
/// owned count is 0. Crystal Leaf (60) has its own arm (the dedupe walk).
pub struct StatusPetArm {
    pub buff: i32,
    pub flag: &'static str,
    pub proj: u16,
}

/// The late pet family (`Player.cs:11481-11781`), in C# chain order.
pub const STATUS_PET_ARMS: &[StatusPetArm] = &[
    StatusPetArm { buff: 84, flag: "blackCat", proj: 319 },        // `:11481-11494`
    StatusPetArm { buff: 61, flag: "dino", proj: 236 },            // `:11495-11508`
    StatusPetArm { buff: 154, flag: "babyFaceMonster", proj: 499 }, // `:11509-11522`
    StatusPetArm { buff: 65, flag: "eyeSpring", proj: 268 },       // `:11523-11536`
    StatusPetArm { buff: 66, flag: "snowman", proj: 269 },         // `:11537-11550`
    StatusPetArm { buff: 42, flag: "turtle", proj: 127 },          // `:11551-11564`
    StatusPetArm { buff: 45, flag: "eater", proj: 175 },           // `:11565-11578`
    StatusPetArm { buff: 50, flag: "skeletron", proj: 197 },       // `:11579-11592`
    StatusPetArm { buff: 51, flag: "hornet", proj: 198 },          // `:11593-11606`
    StatusPetArm { buff: 52, flag: "tiki", proj: 199 },            // `:11607-11620`
    StatusPetArm { buff: 53, flag: "lizard", proj: 200 },          // `:11621-11634`
    StatusPetArm { buff: 54, flag: "parrot", proj: 208 },          // `:11635-11648`
    StatusPetArm { buff: 55, flag: "truffle", proj: 209 },         // `:11649-11662`
    StatusPetArm { buff: 56, flag: "sapling", proj: 210 },         // `:11663-11676`
    StatusPetArm { buff: 85, flag: "cSapling", proj: 324 },        // `:11677-11690`
    StatusPetArm { buff: 81, flag: "spider", proj: 313 },          // `:11691-11704`
    StatusPetArm { buff: 82, flag: "squashling", proj: 314 },      // `:11705-11718`
    StatusPetArm { buff: 57, flag: "wisp", proj: 211 },            // `:11719-11732`
    StatusPetArm { buff: 127, flag: "zephyrfish", proj: 380 },     // `:11754-11767`
    StatusPetArm { buff: 136, flag: "miniMinotaur", proj: 398 },   // `:11768-11781`
];

/// Fixed-capacity inline list for the per-slot pet writes: one status arm
/// runs per slot (`Player.cs:11553-11563` writes the bool/spawns directly), so
/// neither list ever allocates on the heap.
#[derive(Clone, Debug)]
pub struct InlineList<T: Copy, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> Default for InlineList<T, N> {
    fn default() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }
}

impl<T: Copy + PartialEq, const N: usize> PartialEq for InlineList<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Eq, const N: usize> Eq for InlineList<T, N> {}

impl<T: Copy, const N: usize> InlineList<T, N> {
    pub fn push(&mut self, value: T) {
        assert!(self.len < N, "InlineList capacity exceeded");
        self.items[self.len] = value;
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items[..self.len]
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.as_slice().iter()
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn len(&self) -> usize {
        self.len
    }
}

impl<'a, T: Copy, const N: usize> IntoIterator for &'a InlineList<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<T: Copy + PartialEq, const N: usize> PartialEq<Vec<T>> for InlineList<T, N> {
    fn eq(&self, other: &Vec<T>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

/// One tick's accumulated writes of the block. Flags OR, stats ADD per
/// slot exactly like the C# chain (two Hungry slots stack); the `Option`
/// setters are assignments (`buffTime[j] = …`, `fallStart = …`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatusEffects {
    /// `DelBuff(j)` (`:11872`, `:11898`, `:11982`).
    pub delete_buff: bool,
    /// The `j--` rescan after the delete — only Werewolf does it
    /// (`:11983`); Shimmering's deletes `continue` WITHOUT the rescan.
    pub rescan_slot: bool,
    /// `buffTime[j] = …` — 18000 (pets), 60/6 (Shimmering).
    pub buff_time_set: Option<i32>,
    /// The pet flags the arms set (the C# bool field name, one per row).
    pub pet_flags: InlineList<&'static str, 1>,
    /// `Projectile.NewProjectile(source, position.X + width/2,
    /// position.Y + height/2, 0, 0, kind, 0, 0f, whoAmI)` requests
    /// (`:11492` etc.) — only when the owned count is 0.
    pub pet_spawns: InlineList<u16, 1>,
    /// Crystal Leaf (60): kill every owned 226 beyond the first
    /// (`:11738-11748`); the pool walk itself rides the wiring step.
    pub crystal_leaf_dedupe: bool,
    // DoT / status flags (`:11802-11960`).
    pub blackout: bool,               // 80, `:11804`
    pub dripping_sparkle_slime: bool, // 320, `:11833`
    pub shimmering: bool,             // 353, `:11861`
    pub frozen: bool,                 // 353, `:11862`
    pub headcovered: bool,            // 163, `:11903`
    pub bleed: bool,                  // 163, `:11904`
    pub vortex_debuff: bool,          // 164, `:11908`
    pub wind_pushed: bool,            // 194, `:11912`
    pub withered_armor: bool,         // 195, `:11916`
    pub withered_weapon: bool,        // 196, `:11924`
    pub slow_ogre_spit: bool,         // 197, `:11928`
    pub parry_damage_buff: bool,      // 198, `:11932`
    pub moon_leech: bool,             // 145, `:11936`
    pub defended_by_paladin: bool,    // 43, `:11959`
    pub were_wolf: bool,              // 28, `:11973`
    pub hungry: bool,                 // 333, `:12056`
    pub starving: bool,               // 334, `:12071`
    pub hearty_meal: bool,            // 336, `:12086`
    /// Shimmering's `fallStart = (int)(position.Y / 16f)` (`:11863`).
    pub fall_start_set: Option<i32>,
    // Stat adds (per-slot, summed like the C# chain).
    pub stat_defense: i32,
    pub melee_crit: i32,
    pub ranged_crit: i32,
    pub magic_crit: i32,
    pub melee_damage: f32,
    pub ranged_damage: f32,
    pub magic_damage: f32,
    pub minion_damage: f32,
    pub minion_kb: f32,
    pub melee_speed: f32,
    pub move_speed: f32,
    /// Signed like the C#: Hungry/Starving ADD to `pickSpeed` (a higher
    /// pickSpeed mines slower); the wiring maps it onto the port's
    /// positive-bonus convention with the sign flip.
    pub pick_speed: f32,
    pub life_regen: i32,
}

/// The plain late-pet arm (`Player.cs:11481-11494` shape, the inline copy
/// of `BuffHandle_SpawnPetIfNeededAndSetTime` `:12303-12334`): pin the
/// time, set the flag, spawn at the entity centre when the owned count
/// is 0. The `whoAmI == Main.myPlayer` gate (`:11490`) is always true in
/// the single-player port.
fn apply_plain_pet_arm(e: &mut StatusEffects, ctx: &StatusEffectContext, arm: &StatusPetArm) {
    e.buff_time_set = Some(18000); // `:11483`
    e.pet_flags.push(arm.flag); // `:11484`
    let owned = ctx
        .owned_projectile_counts
        .get(usize::from(arm.proj))
        .copied()
        .unwrap_or(0);
    if owned == 0 {
        e.pet_spawns.push(arm.proj); // `:11490-11493`
    }
}

/// The Crystal Leaf arm (`Player.cs:11733-11753`): unlike the other pets
/// it walks the pool and kills every owned 226 beyond the first
/// (`:11738-11748`); it spawns only when NONE is owned. The kill walk
/// rides the wiring step (`crystal_leaf_dedupe`); the count gates are
/// exact from the `UpdateProjectileCaches` recount.
fn apply_crystal_leaf_arm(e: &mut StatusEffects, ctx: &StatusEffectContext) {
    e.buff_time_set = Some(18000); // `:11735`
    e.pet_flags.push("crystalLeaf"); // `:11736`
    let owned = ctx.owned_projectile_counts.get(226).copied().unwrap_or(0);
    if owned > 1 {
        e.crystal_leaf_dedupe = true; // `:11742-11745`
    }
    if owned == 0 {
        e.pet_spawns.push(226); // `:11749-11752`
    }
}

/// The Shimmering arm (`Player.cs:11859-11900`): the absorbed state —
/// `shimmering + frozen`, `fallStart` reset; below the underworld layer
/// the buff dies, in shimmer it holds 60 ticks, overlapping a solid tile
/// holds 6, otherwise it dies. The `SolidTile3` box scan
/// (`:11882-11891`) is ported verbatim against the caller's predicate —
/// the loop bounds keep the C#'s float comparison (`(float)num <=
/// (pos + size) / 16f`), inclusive on the far edge. None of the three
/// deletes rescans the slot (the C# `continue`s, unlike Werewolf).
fn apply_shimmering_arm(e: &mut StatusEffects, ctx: &StatusEffectContext) {
    e.shimmering = true; // `:11861`
    e.frozen = true; // `:11862`
    e.fall_start_set = Some((ctx.y / 16.0) as i32); // `:11863`
    if ctx.y / 16.0 > ctx.underworld_layer {
        // `:11868-11875`
        e.delete_buff = true;
        return;
    }
    if ctx.shimmer_wet {
        // `:11876-11880`
        e.buff_time_set = Some(60);
        return;
    }
    let mut flag32 = false; // `:11881`
    let mut num20 = (ctx.x / 16.0) as i32;
    while num20 as f32 <= (ctx.x + ctx.width as f32) / 16.0 {
        let mut num21 = (ctx.y / 16.0) as i32;
        while num21 as f32 <= (ctx.y + ctx.height as f32) / 16.0 {
            if (ctx.solid3)(num20, num21) {
                flag32 = true; // `:11886-11890`
            }
            num21 += 1;
        }
        num20 += 1;
    }
    if flag32 {
        e.buff_time_set = Some(6); // `:11892-11895`
    } else {
        e.delete_buff = true; // `:11896-11900`
    }
}

/// The Werewolf arm (`Player.cs:11968-11985`): night + Moon Charm + not
/// merman grants the stat block, else the buff dies AND the slot rescans
/// (`DelBuff(j); j--`, `:11982-11983`). The `meleeSpeed` add is 0.051f —
/// NOT the damage 0.05f of the fed tiers.
fn apply_werewolf_arm(e: &mut StatusEffects, ctx: &StatusEffectContext) {
    if !ctx.day_time && ctx.wolf_acc && !ctx.merman {
        // `:11970-11978`
        e.life_regen += 1;
        e.were_wolf = true;
        e.melee_crit += 2;
        e.melee_damage += 0.051;
        e.melee_speed += 0.051;
        e.stat_defense += 3;
        e.move_speed += 0.05;
    } else {
        e.delete_buff = true; // `:11982`
        e.rescan_slot = true; // `:11983`
    }
}

/// The hunger tiers (`Player.cs:12054-12083`): Hungry (333) and Starving
/// (334) subtract the fed-tier stat block — no `moveSpeed` line in either
/// arm (the C# omits it), and `pickSpeed` ADDS (mines slower).
fn apply_hunger_arm(e: &mut StatusEffects, starving: bool) {
    let (def, crit, dmg, kb, pick) = if starving {
        (4, 4, 0.1, 1.0, 0.15) // `:12069-12083`
    } else {
        (2, 2, 0.05, 0.5, 0.05) // `:12054-12068`
    };
    if starving {
        e.starving = true; // `:12071`
    } else {
        e.hungry = true; // `:12056`
    }
    e.stat_defense -= def;
    e.melee_crit -= crit;
    e.melee_damage -= dmg;
    e.melee_speed -= dmg;
    e.magic_crit -= crit;
    e.magic_damage -= dmg;
    e.ranged_crit -= crit;
    e.ranged_damage -= dmg;
    e.minion_damage -= dmg;
    e.minion_kb -= kb;
    e.pick_speed += pick;
}

/// One arm of the block (`Player.cs:11481-12087`). Returns `true` when the
/// id is handled (the caller's `else if` chain stops), `false` for ids
/// outside this wave's range — the dispatch hook the merge-step wiring
/// calls per active slot, in slot order. `buff_time` is unused: no arm in
/// the block reads the remaining time (the pets pin 18000, Shimmering
/// assigns 60/6, the stat arms are time-free); the parameter keeps the
/// wave-B/C/D signature shape for the merge.
pub fn apply_status_effect_arm(
    e: &mut StatusEffects,
    ctx: &StatusEffectContext,
    buff_type: i32,
    _buff_time: i32,
) -> bool {
    if let Some(arm) = STATUS_PET_ARMS.iter().find(|a| a.buff == buff_type) {
        apply_plain_pet_arm(e, ctx, arm);
        return true;
    }
    match buff_type {
        60 => apply_crystal_leaf_arm(e, ctx), // `:11733-11753`
        80 => e.blackout = true,              // `:11802-11805`
        320 => e.dripping_sparkle_slime = true, // `:11831-11834`
        353 => apply_shimmering_arm(e, ctx),  // `:11859-11900`
        163 => {
            // Obstructed (`:11901-11905`) — the C# sets BOTH fields.
            e.headcovered = true;
            e.bleed = true;
        }
        164 => e.vortex_debuff = true,     // `:11906-11909`
        194 => e.wind_pushed = true,       // `:11910-11913`
        195 => e.withered_armor = true,    // `:11914-11917`
        196 => e.withered_weapon = true,   // `:11922-11925`
        197 => e.slow_ogre_spit = true,    // `:11926-11929`
        198 => e.parry_damage_buff = true, // `:11930-11933`
        145 => e.moon_leech = true,        // `:11934-11937`
        43 => e.defended_by_paladin = true, // `:11957-11960`
        28 => apply_werewolf_arm(e, ctx),  // `:11968-11985`
        333 => apply_hunger_arm(e, false), // `:12054-12068`
        334 => apply_hunger_arm(e, true),  // `:12069-12083`
        336 => e.hearty_meal = true,       // `:12084-12087`
        _ => return false,
    }
    true
}

/// The slot-ordered driver — the block's slice of the C# `for j` loop
/// (`Player.cs:9940-12087`), fed POST-tick slots (`buffs::update_buffs_tick`
/// owns the `:9946-9949` decrement and marks a slot that was already dead
/// at loop entry `-1`). The C# `buffTime[j] <= 0` skip (`:9942-9945`) runs
/// BEFORE that decrement, so a buff that reached 0 THIS tick still runs its
/// arm: skip only empty slots and `buff_time < 0`, and treat `buff_time ==
/// 0` as the 1 -> 0 expiry tick. Per slot: run the arm; on a delete,
/// `DelBuff(j)` compacts the bar and the loop either rescans the slot
/// (Werewolf's `j--`, `:11982-11983`) or advances (Shimmering's `continue`).
/// Returns the per-slot accumulators in visit order (the wiring step
/// folds them onto the live fields; the tests read them directly).
pub fn run_status_buff_chain(
    slots: &mut BuffSlots,
    ctx: &StatusEffectContext,
) -> Vec<StatusEffects> {
    let mut out = Vec::new();
    let mut j = 0usize;
    while j < MAX_BUFFS {
        // `Player.cs:9942-9945` — `if (buffType[j] <= 0 || buffTime[j] <= 0)
        // continue;` runs BEFORE the `:9946-9949` decrement, so a buff that
        // reached 0 THIS tick still runs its arm (the purge is at the end of
        // the tick). This driver is fed POST-tick slots: `buffs::
        // update_buffs_tick` marked an already-dead slot `-1`, so `time == 0`
        // here is exactly the 1 -> 0 expiry tick — skip only `< 0`, the same
        // guard as the live wiring (`buff_frame_wiring.rs` / `player.rs`).
        if slots.buff_type[j] <= 0 || slots.buff_time[j] < 0 {
            j += 1;
            continue;
        }
        let mut e = StatusEffects::default();
        if apply_status_effect_arm(&mut e, ctx, slots.buff_type[j], slots.buff_time[j]) {
            if let Some(t) = e.buff_time_set {
                slots.buff_time[j] = t; // `buffTime[j] = …`
            }
            if e.delete_buff {
                slots.del_buff(j); // `DelBuff(j)`
                if !e.rescan_slot {
                    j += 1; // the `continue` arms do NOT rescan
                }
                // Werewolf's `j--` then the loop's `j++` net to a rescan
                // of the same index — the compacted buff runs this pass.
            } else {
                j += 1;
            }
            out.push(e);
        } else {
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(
        owned: &'a [i32],
        solid: &'a dyn Fn(i32, i32) -> bool,
    ) -> StatusEffectContext<'a> {
        StatusEffectContext {
            owned_projectile_counts: owned,
            day_time: false,
            wolf_acc: true,
            merman: false,
            shimmer_wet: false,
            x: 320.0,
            y: 160.0,
            width: 20,
            height: 42,
            underworld_layer: 2000.0,
            solid3: solid,
        }
    }

    fn run(buff: i32, c: &StatusEffectContext) -> StatusEffects {
        let mut e = StatusEffects::default();
        assert!(apply_status_effect_arm(&mut e, c, buff, 600), "id {buff}");
        e
    }

    const NO_SOLID: fn(i32, i32) -> bool = |_, _| false;

    #[test]
    fn s1_e_7e_every_late_pet_row_pins_sets_and_spawns() {
        // One assertion set per id — the 20 rows of `Player.cs:11481-11781`.
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        assert_eq!(STATUS_PET_ARMS.len(), 20);
        for arm in STATUS_PET_ARMS {
            let e = run(arm.buff, &c);
            assert_eq!(e.buff_time_set, Some(18000), "buff {}", arm.buff);
            assert_eq!(e.pet_flags, vec![arm.flag], "buff {}", arm.buff);
            assert_eq!(e.pet_spawns, vec![arm.proj], "buff {}", arm.buff);
            assert!(!e.crystal_leaf_dedupe);
        }
    }

    #[test]
    fn s1_e_7e_the_pet_spawn_gate_is_the_owned_count() {
        // `:11485-11489`: owned > 0 → flag + pin still run, NO spawn.
        let mut owned = vec![0i32; 1000];
        owned[319] = 1;
        let c = ctx(&owned, &NO_SOLID);
        let e = run(84, &c);
        assert_eq!(e.buff_time_set, Some(18000));
        assert_eq!(e.pet_flags, vec!["blackCat"]);
        assert!(e.pet_spawns.is_empty());
    }

    #[test]
    fn s1_e_7e_crystal_leaf_spawns_at_zero_dedupes_past_one() {
        // `Player.cs:11733-11753`: the pool walk keeps the first owned 226.
        let mut owned = vec![0i32; 1000];
        let c0 = ctx(&owned, &NO_SOLID);
        let e = run(60, &c0);
        assert_eq!(e.buff_time_set, Some(18000));
        assert_eq!(e.pet_flags, vec!["crystalLeaf"]);
        assert_eq!(e.pet_spawns, vec![226]);
        assert!(!e.crystal_leaf_dedupe);
        owned[226] = 1;
        let c1 = ctx(&owned, &NO_SOLID);
        let e = run(60, &c1);
        assert!(e.pet_spawns.is_empty());
        assert!(!e.crystal_leaf_dedupe);
        owned[226] = 3;
        let c3 = ctx(&owned, &NO_SOLID);
        let e = run(60, &c3);
        assert!(e.pet_spawns.is_empty());
        assert!(e.crystal_leaf_dedupe);
    }

    #[test]
    fn s1_e_7e_the_bare_status_flag_arms() {
        // One assertion per bare-flag id (`Player.cs:11802-11960`).
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        assert!(run(80, &c).blackout); // `:11804`
        assert!(run(320, &c).dripping_sparkle_slime); // `:11833`
        let e = run(163, &c); // `:11903-11904` — BOTH fields
        assert!(e.headcovered && e.bleed);
        assert!(run(164, &c).vortex_debuff); // `:11908`
        assert!(run(194, &c).wind_pushed); // `:11912`
        assert!(run(195, &c).withered_armor); // `:11916`
        assert!(run(196, &c).withered_weapon); // `:11924`
        assert!(run(197, &c).slow_ogre_spit); // `:11928`
        assert!(run(198, &c).parry_damage_buff); // `:11932`
        assert!(run(145, &c).moon_leech); // `:11936`
        assert!(run(43, &c).defended_by_paladin); // `:11959`
        assert!(run(336, &c).hearty_meal); // `:12086` — flag ONLY
        let e = run(336, &c);
        assert_eq!(e.stat_defense, 0);
        assert_eq!(e.move_speed, 0.0);
    }

    #[test]
    fn s1_e_7e_shimmering_pins_state_and_fall_start() {
        // `Player.cs:11861-11863`: shimmering + frozen + fallStart, always.
        let owned = vec![0i32; 1000];
        let solid: fn(i32, i32) -> bool = |_, _| true;
        let c = ctx(&owned, &solid);
        let e = run(353, &c);
        assert!(e.shimmering && e.frozen);
        assert_eq!(e.fall_start_set, Some(10)); // (int)(160 / 16)
        assert_eq!(e.buff_time_set, Some(6)); // solid overlap
        assert!(!e.delete_buff && !e.rescan_slot);
    }

    #[test]
    fn s1_e_7e_shimmering_dies_below_the_underworld_layer() {
        // `:11868-11875`: position.Y / 16 > UnderworldLayer → DelBuff.
        let owned = vec![0i32; 1000];
        let mut c = ctx(&owned, &NO_SOLID);
        c.y = 32_016.0; // 2001 tiles > 2000
        let e = run(353, &c);
        assert!(e.delete_buff);
        assert!(!e.rescan_slot); // the C# `continue` — NO j--
        assert_eq!(e.buff_time_set, None);
        assert!(e.shimmering); // the state writes ran BEFORE the delete
    }

    #[test]
    fn s1_e_7e_shimmering_holds_sixty_in_shimmer() {
        // `:11876-11880`: shimmerWet → buffTime = 60, no tile scan.
        let owned = vec![0i32; 1000];
        let mut c = ctx(&owned, &NO_SOLID);
        c.shimmer_wet = true;
        let e = run(353, &c);
        assert_eq!(e.buff_time_set, Some(60));
        assert!(!e.delete_buff);
    }

    #[test]
    fn s1_e_7e_shimmering_dies_without_a_solid_tile() {
        // `:11881-11899`: no SolidTile3 in the box → DelBuff (no rescan).
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let e = run(353, &c);
        assert!(e.delete_buff);
        assert!(!e.rescan_slot);
        assert_eq!(e.buff_time_set, None);
    }

    #[test]
    fn s1_e_7e_shimmering_scan_bounds_are_inclusive_floats() {
        // `:11882-11884`: `(float)num <= (pos + size) / 16f` — the far-edge
        // tile counts. Box 320..340 x 160..202 → x tiles 20..=21, y 10..=12.
        let owned = vec![0i32; 1000];
        let solid = |x: i32, y: i32| x == 21 && y == 12;
        let c = ctx(&owned, &solid);
        let e = run(353, &c);
        assert_eq!(e.buff_time_set, Some(6));
        // One tile past the far edge must NOT count.
        let solid_out = |x: i32, y: i32| x == 22 || y == 13;
        let c = ctx(&owned, &solid_out);
        let e = run(353, &c);
        assert!(e.delete_buff);
    }

    #[test]
    fn s1_e_7e_werewolf_grants_the_night_stat_block() {
        // `Player.cs:11970-11979`: 0.051f damage AND speed (not 0.05).
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let e = run(28, &c);
        assert!(e.were_wolf);
        assert_eq!(e.life_regen, 1);
        assert_eq!(e.melee_crit, 2);
        assert_eq!(e.melee_damage, 0.051);
        assert_eq!(e.melee_speed, 0.051);
        assert_eq!(e.stat_defense, 3);
        assert_eq!(e.move_speed, 0.05);
        assert!(!e.delete_buff);
    }

    #[test]
    fn s1_e_7e_werewolf_dies_by_day_charmless_or_merman() {
        // `:11980-11984`: each gate failure → DelBuff + the j-- rescan.
        let owned = vec![0i32; 1000];
        let mut c = ctx(&owned, &NO_SOLID);
        c.day_time = true;
        let e = run(28, &c);
        assert!(e.delete_buff && e.rescan_slot);
        assert!(!e.were_wolf);
        let mut c = ctx(&owned, &NO_SOLID);
        c.wolf_acc = false;
        assert!(run(28, &c).delete_buff);
        let mut c = ctx(&owned, &NO_SOLID);
        c.merman = true;
        assert!(run(28, &c).delete_buff);
    }

    #[test]
    fn s1_e_7e_hungry_subtracts_the_tier_one_block() {
        // `Player.cs:12054-12068` — no moveSpeed line in the C# arm.
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let e = run(333, &c);
        assert!(e.hungry && !e.starving);
        assert_eq!(e.stat_defense, -2);
        assert_eq!(e.melee_crit, -2);
        assert_eq!(e.magic_crit, -2);
        assert_eq!(e.ranged_crit, -2);
        assert_eq!(e.melee_damage, -0.05);
        assert_eq!(e.melee_speed, -0.05);
        assert_eq!(e.magic_damage, -0.05);
        assert_eq!(e.ranged_damage, -0.05);
        assert_eq!(e.minion_damage, -0.05);
        assert_eq!(e.minion_kb, -0.5);
        assert_eq!(e.pick_speed, 0.05); // ADDS — mines slower
        assert_eq!(e.move_speed, 0.0);
    }

    #[test]
    fn s1_e_7e_starving_subtracts_the_tier_two_block() {
        // `Player.cs:12069-12083`.
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let e = run(334, &c);
        assert!(e.starving && !e.hungry);
        assert_eq!(e.stat_defense, -4);
        assert_eq!(e.melee_crit, -4);
        assert_eq!(e.melee_damage, -0.1);
        assert_eq!(e.melee_speed, -0.1);
        assert_eq!(e.minion_kb, -1.0);
        assert_eq!(e.pick_speed, 0.15);
        assert_eq!(e.move_speed, 0.0);
    }

    #[test]
    fn s1_e_7e_two_hunger_slots_stack_like_the_chain() {
        // The C# `for j` runs the arm per slot — sequential adds. (Raw
        // slots: `AddBuff`'s IsFedState cleanup would evict the first.)
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let mut slots = BuffSlots::default();
        slots.buff_type[0] = 333;
        slots.buff_time[0] = 600;
        slots.buff_type[1] = 333;
        slots.buff_time[1] = 600;
        let out = run_status_buff_chain(&mut slots, &c);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].stat_defense, -2);
        assert_eq!(out[1].stat_defense, -2);
        let mut sum = StatusEffects::default();
        for e in &out {
            sum.stat_defense += e.stat_defense;
            sum.melee_damage += e.melee_damage;
            sum.pick_speed += e.pick_speed;
        }
        assert_eq!(sum.stat_defense, -4);
        assert_eq!(sum.melee_damage, -(0.05f32 + 0.05f32));
        assert_eq!(sum.pick_speed, 0.05f32 + 0.05f32);
    }

    #[test]
    fn s1_e_7e_ids_outside_the_block_return_false() {
        // The neighbours stay with their owners: wave A (1/3/104), wave B
        // (46/144), c17 (94/396), c18 (62/49), live tail (205/149/29/33/
        // 25/26/206/207), the DoT flags (70/20/24/103), the imbues (71).
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        for id in [
            1, 3, 104, 46, 144, 94, 396, 62, 49, 205, 149, 29, 33, 25, 26, 206, 207, 70, 20,
            24, 103, 71, 0, -1, 401,
        ] {
            let mut e = StatusEffects::default();
            assert!(!apply_status_effect_arm(&mut e, &c, id, 600), "id {id}");
            assert_eq!(e, StatusEffects::default(), "id {id} wrote");
        }
    }

    #[test]
    fn s1_e_7e_the_driver_runs_slots_in_order_and_pins_pet_times() {
        // Raw slots: `AddBuff` would evict the earlier vanity pet.
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let mut slots = BuffSlots::default();
        for (j, (id, t)) in [(80, 300), (84, 7), (136, 9)].into_iter().enumerate() {
            slots.buff_type[j] = id;
            slots.buff_time[j] = t;
        }
        let out = run_status_buff_chain(&mut slots, &c);
        assert_eq!(out.len(), 3);
        assert!(out[0].blackout);
        assert_eq!(out[1].pet_flags, vec!["blackCat"]);
        assert_eq!(out[2].pet_flags, vec!["miniMinotaur"]);
        // The 18000 pin landed on the live slots (`:11483`/`:11770`).
        assert_eq!(slots.buff_time[1], 18000);
        assert_eq!(slots.buff_time[2], 18000);
        // Blackout's timer is untouched (no assignment in its arm).
        assert_eq!(slots.buff_time[0], 300);
    }

    #[test]
    fn s1_e_7e_werewolf_delete_rescans_the_compacted_slot() {
        // `:11982-11983`: DelBuff(j); j-- — the buff compacted into the
        // slot RUNS this pass (day-time Werewolf ahead of Blackout).
        let owned = vec![0i32; 1000];
        let mut c = ctx(&owned, &NO_SOLID);
        c.day_time = true;
        let mut slots = BuffSlots::default();
        slots.add_buff(28, 300);
        slots.add_buff(80, 300);
        let out = run_status_buff_chain(&mut slots, &c);
        assert_eq!(out.len(), 2);
        assert!(out[0].delete_buff && out[0].rescan_slot);
        assert!(out[1].blackout); // the compacted buff was NOT skipped
        assert!(slots.find_buff_index(28).is_none());
        assert!(slots.find_buff_index(80).is_some());
    }

    #[test]
    fn s1_e_7e_shimmering_delete_does_not_rescan() {
        // `:11898` DelBuff WITHOUT j-- then `continue`: the compacted
        // buff is SKIPPED this pass (the C# loop's j++ moves past it).
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID); // no solid tiles → the buff dies
        let mut slots = BuffSlots::default();
        slots.add_buff(353, 300);
        slots.add_buff(80, 300);
        let out = run_status_buff_chain(&mut slots, &c);
        assert_eq!(out.len(), 1); // Blackout compacted into slot 0, skipped
        assert!(out[0].delete_buff && !out[0].rescan_slot);
        assert!(slots.find_buff_index(353).is_none());
        assert!(slots.find_buff_index(80).is_some());
    }

    #[test]
    fn s1_e_7e_the_block_draws_no_rng() {
        // RNG census witness: `apply_status_effect_arm` /
        // `run_status_buff_chain` take NO `UnifiedRandom` parameter at all — the
        // block (`Player.cs:11481-12087`) has zero direct `Main.rand` draws, so
        // the absence is structural, not a call-order accident. The pet arms
        // never spawn either: they surface the spawn as a REQUESTS list
        // (`pet_spawns` holds the projectile kinds, `:11492` etc.), and the
        // caller's pool `NewProjectile` init rolls are the only indirect draws.
        // (A mirrored two-generator stream would be vacuous — the chain cannot
        // consume either generator — so the witness is the seam itself.)
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let mut slots = BuffSlots::default();
        for (j, id) in [84, 61, 60, 80, 353, 28, 333, 334, 336]
            .into_iter()
            .enumerate()
        {
            slots.buff_type[j] = id;
            slots.buff_time[j] = 600;
        }
        let out = run_status_buff_chain(&mut slots, &c);
        // The pet arms came back as requests only — no pool parameter exists
        // through which a real spawn (and its init rolls) could fire.
        // 84 → blackCat 319, 61 → dino 236, 60 → Crystal Leaf 226.
        let spawned: Vec<u16> = out
            .iter()
            .flat_map(|e| e.pet_spawns.iter().copied())
            .collect();
        assert_eq!(spawned, vec![319, 236, 226]);
    }

    /// `Player.cs:9942-9949` — the `buffTime[j] <= 0` skip runs BEFORE the
    /// decrement, so a 1 -> 0 expiry tick still runs its arm. This driver is
    /// fed post-tick slots: `buffs::update_buffs_tick` decrements 1 -> 0 and
    /// marks a slot already dead at loop entry `-1`. So `time == 0` is the
    /// expiry tick that MUST arm (pet pin / flag / spawn), and only `< 0` is
    /// skipped.
    #[test]
    fn s1_e_7e_expiry_tick_arms_and_dead_slot_is_skipped_like_csharp() {
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let mut slots = BuffSlots::default();
        slots.buff_type[0] = 84; // pre-tick 1 -> post-tick 0: expiry tick
        slots.buff_time[0] = 1;
        slots.buff_type[1] = 80; // already dead at loop entry -> marked -1
        slots.buff_time[1] = 0;
        slots.buff_type[2] = 80;
        slots.buff_time[2] = 300;
        slots.update_buffs_tick();
        assert_eq!(slots.buff_time[0], 0, "1 -> 0 is the expiry tick");
        assert_eq!(slots.buff_time[1], -1, "pre-dead slot marked -1");
        assert_eq!(slots.buff_time[2], 299);
        let out = run_status_buff_chain(&mut slots, &c);
        assert_eq!(out.len(), 2, "the expiry tick and the live slot run");
        assert_eq!(out[0].pet_flags, vec!["blackCat"]);
        assert_eq!(out[0].pet_spawns, vec![319]);
        assert_eq!(out[0].buff_time_set, Some(18000));
        assert_eq!(slots.buff_time[0], 18000, "the expiry-tick arm pinned 18000");
        assert!(out[1].blackout);
        assert!(out[1].pet_flags.is_empty());
        assert!(out[1].pet_spawns.is_empty());
        assert_eq!(slots.buff_type[1], 80, "the dead slot is skipped, not deleted");
        assert_eq!(slots.buff_time[1], -1, "the dead slot did not arm");
        assert_eq!(slots.buff_type[2], 80);
        assert_eq!(slots.buff_time[2], 299);
    }

    #[test]
    fn a5_c0724_pet_lists_are_inline_without_heap_alloc() {
        // C0724: per-slot pet flags/spawns use fixed inline storage (no Vec
        // allocation in the hot arm) while iterating like before for the fold.
        let owned = vec![0i32; 1000];
        let c = ctx(&owned, &NO_SOLID);
        let e = run(84, &c);
        assert_eq!(e.pet_flags.as_slice(), &["blackCat"]);
        assert_eq!(e.pet_spawns.as_slice(), &[319]);
        let flags: Vec<&'static str> = (&e.pet_flags).into_iter().copied().collect();
        let spawns: Vec<u16> = (&e.pet_spawns).into_iter().copied().collect();
        assert_eq!(flags, vec!["blackCat"]);
        assert_eq!(spawns, vec![319]);

        let src = include_str!("buff_effects_status.rs");
        let head = &src[..src.find("#[cfg(test)]").expect("tests module")];
        assert!(head.contains("pub pet_flags: InlineList<&'static str, 1>"));
        assert!(head.contains("pub pet_spawns: InlineList<u16, 1>"));
        assert!(!head.contains("pub pet_flags: Vec"));
        assert!(!head.contains("pub pet_spawns: Vec"));
        // Inline storage is just the item array + length (no heap pointer).
        assert_eq!(
            std::mem::size_of::<InlineList<u16, 1>>(),
            std::mem::size_of::<[u16; 1]>().max(std::mem::size_of::<usize>()) * 2
        );
    }
}