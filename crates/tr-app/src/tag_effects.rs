//! The tag-damage system — `Player.TagEffectStack` and its per-NPC state
//! (`Terraria/GameContent/Items/TagEffectStack.cs`, `TagEffectState.cs`), the
//! tagged-hit math (`Projectile.cs:12876-12888`, `TagDamageChanges.cs`) and
//! the vanilla tag table's consumers (`ItemID.cs:1311-1419`).
//!
//! The marks ride the *player*, like the C#: a whip hit tags the NPC in the
//! player's stack, and the summon/sentry shots that hit a tagged NPC take
//! the bonus. The per-NPC arrays are index-keyed (`Main.maxNPCs`), so the
//! port sizes them to the pool's NPC index space (256, like the pool's
//! `localNPCImmunity` rows).
//!
//! Out of scope until M4-PROJ-8: the `minion`/`sentry` shot kinds the hit
//! gate admits (the gate rejects every ported shot until then - the synthetic
//! tests set the flag directly). The tag effects' projectile spawns are live
//! in `projectile.rs`'s `tag_on_hit` / `whip_on_hit` (the DarkHarvest's 916,
//! the Firecracker's 918, the Starcrash's 1037, the FlowerWhip's 1038, the
//! Constellation's 1039 fan, the Moon Lord's 1045): only the Eel's chain bolts
//! and the SwordWhip's MegaSlash RNG ride `modify_hit` (the proc arm) and
//! stay unwired; the per-slot reset (`ResetNPCSlotData`) runs from
//! `world_sim/npcs.rs`'s `update_npcs` through `sync_npc_slots`.
//! The pure math and the tables are `tr_core::whip`'s.

use tr_core::loot::DropRng;

/// `Main.maxNPCs`' index space as the pool's local immunity uses it
/// (`Projectile.cs`'s `localNPCImmunity = new int[Main.maxNPCs]`).
pub const NPC_INDEX_MAX: usize = 256;
/// `TagEffectStack.MaxEffects` (`TagEffectStack.cs:8`).
pub const MAX_EFFECTS: usize = 5;
/// `Player.maxTagEffects`'s default (`Player.cs:18618`, `ResetEffects`; the
/// accessories add in `UpdateEquips` — M3-EQUIP).
pub const MAX_TAG_EFFECTS_DEFAULT: usize = 1;
/// `Player.tagEffectDuration`'s default (`Player.cs:18619`).
pub const TAG_EFFECT_DURATION_DEFAULT: f32 = 1.0;

/// One active tag effect — `TagEffectState.cs`. The two int arrays are the
/// per-NPC mark and proc windows, both `(int)(TagDuration ·
/// tagEffectDuration)` ticks (`:64`, `:70`).
#[derive(Clone, Debug)]
struct TagEffectState {
    effect: &'static tr_core::whip::TagEffect,
    /// `TimeLeftOnNPC` — the tag mark's remaining ticks.
    time_left: [i32; NPC_INDEX_MAX],
    /// `ProcTimeLeftOnNPC` — the proc window's remaining ticks.
    proc_left: [i32; NPC_INDEX_MAX],
}

impl TagEffectState {
    fn new() -> Self {
        Self {
            // The plain base effect — a never-tagged placeholder (`Activate`
            // replaces it before any use).
            effect: tr_core::whip::tag_effect(0).unwrap_or_else(|| {
                // A synthetic empty row (the vanilla table has no id-0 entry).
                tr_core::whip::tag_effect(4672).unwrap()
            }),
            time_left: [0; NPC_INDEX_MAX],
            proc_left: [0; NPC_INDEX_MAX],
        }
    }

    fn reset_npc_slot(&mut self, npc_index: usize) {
        if npc_index < NPC_INDEX_MAX {
            self.time_left[npc_index] = 0;
            self.proc_left[npc_index] = 0;
        }
    }
}

/// `Player.TagEffectStack` (`TagEffectStack.cs`) — up to 5 active effects,
/// the newest first, capped by the player's `maxTagEffects`.
#[derive(Clone, Debug)]
pub struct TagEffectStack {
    /// `_effectStates` — the 5 slots, `_activeEffectCount` of them live.
    states: [Option<TagEffectState>; MAX_EFFECTS],
    active: usize,
    /// `Player.maxTagEffects` (`Player.cs:1190`; the default 1).
    max_tag_effects: usize,
    /// `Player.tagEffectDuration` (`Player.cs:1192`; the default 1f).
    tag_effect_duration: f32,
    /// `WhipTagEffect.OnRemovedFromPlayer` (`WhipTagEffect.cs:37-43`) buff
    /// ids of the effects `Deactivate`d by [`Self::limit_active`]
    /// (`TagEffectStack.cs:33-40` -> `TagEffectState.cs:56-60`). The local
    /// player drains these with [`Self::take_evicted_buff_ids`] and calls
    /// `player.buffs.clear_buff(id)` (`Player.ClearBuff`).
    evicted_buff_ids: Vec<i32>,
    /// The `Npc.uid` occupying each NPC slot at the last
    /// [`Self::sync_npc_slots`] pass — the port's stand-in for the C#
    /// fixed `Main.npc` slot identity (the pool compacts).
    slot_uid: [u32; NPC_INDEX_MAX],
}

impl Default for TagEffectStack {
    fn default() -> Self {
        Self {
            states: Default::default(),
            active: 0,
            max_tag_effects: MAX_TAG_EFFECTS_DEFAULT,
            tag_effect_duration: TAG_EFFECT_DURATION_DEFAULT,
            evicted_buff_ids: Vec::new(),
            slot_uid: [0; NPC_INDEX_MAX],
        }
    }
}

impl TagEffectStack {
    /// `Player.maxTagEffects` / `Player.tagEffectDuration` (`Player.cs:1190`/
    /// `:1192`) — the stack reads them off its owner every `Update`/`TrySet…`;
    /// the port folds them in through this seam (the `ResetEffects` base
    /// 1/1f and the accessory adds, `Player.cs:13059-13069`).
    pub fn set_player_caps(&mut self, max_tag_effects: usize, tag_effect_duration: f32) {
        self.max_tag_effects = max_tag_effects;
        self.tag_effect_duration = tag_effect_duration;
    }

    /// `Player.ResetEffects`' `maxTagEffects = 1` / `tagEffectDuration = 1f`
    /// (`Player.cs:18618-18619`): the C# stack reads the PLAYER's fields
    /// live (`TagEffectStack.cs:47`, `:133`, `TagEffectState.cs:64`); the
    /// port keeps copies on the stack, so the reset syncs them here
    /// (S1-P-i27 — same seam as i24's `set_player_caps`, kept for the i27
    /// call sites).
    pub fn reset_player_scalars(&mut self, max_tag_effects: usize, tag_effect_duration: f32) {
        self.set_player_caps(max_tag_effects, tag_effect_duration);
    }

    /// The `UpdateEquips` fold's per-accessory adds (`Player.cs:13060`,
    /// `:13064`, `:13069` `maxTagEffects++`; `:13059` `tagEffectDuration
    /// += 2f`). Uncapped like the C# `int` — the stack's `limit_active`
    /// clamps at `MaxEffects` (5) on use (`TagEffectStack.cs:35`).
    /// Gate-merge note: the live fold rides i24's local-sum +
    /// `set_player_caps` (one application per tick); this seam backs the
    /// i27 witnesses.
    pub fn add_player_scalars(&mut self, max_tag_effects_add: usize, tag_duration_add: f32) {
        self.max_tag_effects += max_tag_effects_add;
        self.tag_effect_duration += tag_duration_add;
    }

    /// `Player.maxTagEffects`'s live value (the tests' read seam).
    pub fn max_tag_effects(&self) -> usize {
        self.max_tag_effects
    }

    /// `Player.tagEffectDuration`'s live value (the tests' read seam).
    pub fn tag_effect_duration(&self) -> f32 {
        self.tag_effect_duration
    }


    /// The index of `tag_type` in the active stack, or −1 (`IndexOf`).
    fn index_of(&self, tag_type: u16) -> Option<usize> {
        (0..self.active).find(|&i| {
            self.states[i]
                .as_ref()
                .is_some_and(|s| s.effect.item_id == tag_type)
        })
    }

    /// `LimitActiveEffects` (`:33-40`): the tail (oldest) effects deactivate
    /// until `active <= limit`. `Deactivate()` (`TagEffectState.cs:56-60`)
    /// runs `_effect.OnRemovedFromPlayer(_owner)` — the base
    /// `WhipTagEffect.OnRemovedFromPlayer` (`WhipTagEffect.cs:37-43`) calls
    /// `player.ClearBuff(PlayerBuffId)` under `player == Main.LocalPlayer` —
    /// so the evicted `player_buff_id`s queue in `evicted_buff_ids`.
    fn limit_active(&mut self, limit: usize) {
        let limit = limit.min(MAX_EFFECTS);
        while self.active > limit {
            self.active -= 1;
            if let Some(state) = self.states[self.active].take() {
                let buff_id = state.effect.player_buff_id;
                if buff_id > 0 {
                    self.evicted_buff_ids.push(buff_id);
                }
            }
        }
    }

    /// Drains the `PlayerBuffId`s of the effects deactivated since the last
    /// call (`WhipTagEffect.OnRemovedFromPlayer`, `WhipTagEffect.cs:37-43`).
    /// The owning local player clears each with
    /// `player.buffs.clear_buff(id)` (`Player.ClearBuff`, `Player.cs:5467`)
    /// right after `try_apply_tag_to_npc` (`projectile.rs` / `editing.rs`)
    /// and after `update_tick` (`player.rs`).
    pub fn take_evicted_buff_ids(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.evicted_buff_ids)
    }

    /// `TrySetActiveEffect` (`:42-58`): a known effect moves to the front; a
    /// new one evicts the oldest when the player's cap is reached and takes
    /// the front slot.
    pub fn try_set_active(&mut self, tag_type: u16) {
        let Some(effect) = tr_core::whip::tag_effect(tag_type) else {
            return;
        };
        let existing = self.index_of(tag_type);
        let num = match existing {
            Some(i) => i,
            None => {
                self.limit_active(self.max_tag_effects.saturating_sub(1));
                let num = self.active;
                let mut state = TagEffectState::new();
                state.effect = effect;
                self.states[num] = Some(state);
                self.active += 1;
                num
            }
        };
        // The swap loop moves the effect to the front (`:54-57`).
        let mut num = num;
        while num > 0 {
            self.states.swap(num, num - 1);
            num -= 1;
        }
    }

    /// `ApplyTagToNPC` — the mark's duration (`TagEffectState.cs:62-66`).
    fn mark_duration(&self) -> i32 {
        (self.duration_of_front() as f32 * self.tag_effect_duration) as i32
    }

    /// The front effect's `TagDuration` (`WhipTagEffect.cs:17-21`'s field,
    /// overridden by the Constellation's 480).
    fn duration_of_front(&self) -> i32 {
        self.states[0]
            .as_ref()
            .map(|s| s.effect.tag_duration)
            .unwrap_or(tr_core::whip::TAG_DURATION_GENERIC)
    }

    /// `TryApplyTagToNPC` (`:80-87`): the whip-immunity gate, the activation
    /// and the mark write.
    pub fn try_apply_tag_to_npc(
        &mut self,
        tag_type: u16,
        npc_index: usize,
        npc_kind: crate::npc::NpcKind,
    ) {
        if tr_core::whip::tag_effect(tag_type).is_none() {
            return;
        }
        // `NPCDebuffImmunityData`'s `ImmuneToWhips` rows
        // (`GameContent/Items/WhipTagEffect.cs:24-35`, `NPCID.cs`).
        if crate::npc_buffs::whip_immune(npc_kind) {
            return;
        }
        self.try_set_active(tag_type);
        self.time_left_write(0, npc_index, self.mark_duration());
    }

    /// `IsNPCTagged` (`TagEffectState.cs:23-26` via `TagEffectStack.cs:60-68`).
    pub fn is_npc_tagged(&self, tag_type: u16, npc_index: usize) -> bool {
        match self.index_of(tag_type) {
            Some(i) => self.states[i]
                .as_ref()
                .is_some_and(|s| npc_index < NPC_INDEX_MAX && s.time_left[npc_index] > 0),
            None => false,
        }
    }

    /// `CanProcOnNPC` (`:70-78`).
    pub fn can_proc(&self, tag_type: u16, npc_index: usize) -> bool {
        match self.index_of(tag_type) {
            Some(i) => self.states[i]
                .as_ref()
                .is_some_and(|s| npc_index < NPC_INDEX_MAX && s.proc_left[npc_index] > 0),
            None => false,
        }
    }

    /// `TryEnableProcOnNPC` (`:89-96` → `TagEffectState.EnableProcOnNPC`
    /// `:68-71`): the window runs the STATE's own `TagDuration` — not the
    /// front effect's (the state may sit behind the front after a newer tag
    /// activated; the Constellation's 480 must not leak into a plain whip's
    /// proc window, nor vice versa).
    pub fn try_enable_proc(&mut self, tag_type: u16, npc_index: usize) {
        if let Some(i) = self.index_of(tag_type) {
            let duration = self.states[i]
                .as_ref()
                .map(|s| s.effect.tag_duration)
                .unwrap_or(tr_core::whip::TAG_DURATION_GENERIC);
            self.proc_left_write(
                i,
                npc_index,
                (duration as f32 * self.tag_effect_duration) as i32,
            );
        }
    }

    /// `RemoveAllProcs` (`:98-105`).
    pub fn remove_all_procs(&mut self, tag_type: u16) {
        if let Some(i) = self.index_of(tag_type) {
            if let Some(s) = self.states[i].as_mut() {
                s.proc_left = [0; NPC_INDEX_MAX];
            }
        }
    }

    /// `TagEffectStack.ResetNPCSlotData` (`TagEffectStack.cs:123-129`) via
    /// `Player.ResetNPCSlotData` (`Player.cs:44641-44648`) — the spawn-time
    /// clear.
    pub fn reset_npc_slot(&mut self, npc_index: usize) {
        for s in self.states[..self.active].iter_mut().flatten() {
            s.reset_npc_slot(npc_index);
        }
    }

    /// `NPC.ResetNPCSlotData` (`NPC.cs:81725` `NewNPCInstanceInSlot`, `:8405`
    /// `ClearAll`) → `Player.ResetNPCSlotData` (`Player.cs:44641-44648`) →
    /// `TagEffectStack.ResetNPCSlotData` (`TagEffectStack.cs:123-129`): a new
    /// NPC in a slot starts with no tag mark / proc window. `npc_uids` is the
    /// live pool's `Npc.uid` per slot (from `world_sim/npcs.rs::update_npcs`);
    /// the pool's `Vec` compacts, so the per-slot rows follow the occupant's
    /// stable uid: a moved NPC carries its row to its new index, a new
    /// occupant of an old index starts clean, and a freed slot is zeroed.
    pub fn sync_npc_slots(&mut self, npc_uids: &[u32]) {
        let len = npc_uids.len().min(NPC_INDEX_MAX);
        // `src[i]` = the old slot index whose row moves to `i` (`usize::MAX`
        // = start clean: a newly spawned occupant or a freed slot).
        let mut src = [usize::MAX; NPC_INDEX_MAX];
        for (i, &uid) in npc_uids.iter().take(len).enumerate() {
            if uid == 0 {
                continue;
            }
            if self.slot_uid[i] == uid {
                src[i] = i;
            } else if let Some(j) = self.slot_uid.iter().position(|&u| u == uid) {
                src[i] = j;
            }
        }
        let mut changed = false;
        for i in 0..NPC_INDEX_MAX {
            let want = if i < len { npc_uids[i] } else { 0 };
            if self.slot_uid[i] != want {
                changed = true;
            }
            self.slot_uid[i] = want;
        }
        if !changed {
            return;
        }
        for s in self.states[..self.active].iter_mut().flatten() {
            let old_time_left = s.time_left;
            let old_proc_left = s.proc_left;
            let mut time_left = [0i32; NPC_INDEX_MAX];
            let mut proc_left = [0i32; NPC_INDEX_MAX];
            for i in 0..NPC_INDEX_MAX {
                let j = src[i];
                if j != usize::MAX {
                    time_left[i] = old_time_left[j];
                    proc_left[i] = old_proc_left[j];
                }
            }
            s.time_left = time_left;
            s.proc_left = proc_left;
        }
    }

    /// `TagEffectStack.Update` (`:131-138`): the cap and every state's
    /// per-NPC timers decay once per player tick.
    pub fn update_tick(&mut self) {
        self.limit_active(self.max_tag_effects);
        for s in self.states[..self.active].iter_mut().flatten() {
            for v in s.time_left.iter_mut() {
                if *v > 0 {
                    *v -= 1;
                }
            }
            for v in s.proc_left.iter_mut() {
                if *v > 0 {
                    *v -= 1;
                }
            }
        }
    }

    /// `TagEffectStack.ModifyHit` (`:107-113` → `TagEffectState.cs:97-107`):
    /// the tagged-hit arm and, while the proc window stands, the proc arm.
    /// Only summon/sentry shots pass `can_run_hit_effects`
    /// (`GameContent/Items/WhipTagEffect.cs:72-83`) — the caller checks it.
    ///
    /// The proc arm is the C# `_effect.ModifyProcHit(_owner, optionalProjectile,
    /// npcHit, ref changes)` (`TagEffectState.cs:104`): `hit` is the struck NPC
    /// (`whoAmI`/`Hitbox`/`Center`/`realLife`), `chain` the live pool snapshot
    /// in slot order (`electric_eel_lightning_blast`'s scan). `on_bolt` receives
    /// each `owner.TryHittingNPC(nPC, 20, 0f, null, 5478, 0, 0)` request with the
    /// shared rng. The SwordWhip routes through `sword_whip_mega_slash` (its
    /// `Main.rand.NextVector2FromRectangle` draw + 30 flat), the ElectricEel
    /// through `electric_eel_lightning_blast` (2+2 draws per target, up to 5
    /// chain bolts, `50 + 50·n` flat); the remaining classes keep the RNG-free
    /// `modify_proc_hit` (Firecracker ×2.75).
    #[allow(clippy::too_many_arguments)]
    pub fn modify_hit(
        &self,
        npc_index: usize,
        tag_type: u16,
        changes: &mut tr_core::whip::TagDamageChanges,
        rng: &mut dyn DropRng,
        hit: &tr_core::whip::ProcHitNpc,
        chain: &[tr_core::whip::ProcChainNpc],
        on_bolt: &mut dyn FnMut(&tr_core::whip::ProcChainNpc, glam::Vec2, glam::Vec2, i32, &mut dyn DropRng),
    ) -> tr_core::whip::ProcHitIntent {
        let Some(i) = self.index_of(tag_type) else {
            return tr_core::whip::ProcHitIntent::None;
        };
        let Some(state) = self.states[i].as_ref() else {
            return tr_core::whip::ProcHitIntent::None;
        };
        let tagged = npc_index < NPC_INDEX_MAX && state.time_left[npc_index] > 0;
        let proc_armed = npc_index < NPC_INDEX_MAX && state.proc_left[npc_index] > 0;
        if tagged {
            tr_core::whip::modify_tagged_hit(state.effect, changes, rng);
        }
        if tagged && proc_armed {
            return match state.effect.class {
                tr_core::whip::TagEffectClass::SwordWhip => {
                    tr_core::whip::ProcHitIntent::SwordSlash(tr_core::whip::sword_whip_mega_slash(
                        rng, hit, changes,
                    ))
                }
                tr_core::whip::TagEffectClass::ElectricEel => {
                    tr_core::whip::electric_eel_lightning_blast(
                        rng,
                        hit,
                        chain,
                        |npc, v, v2, dmg, r| on_bolt(npc, v, v2, dmg, &mut *r),
                        changes,
                    );
                    tr_core::whip::ProcHitIntent::EelBlast
                }
                _ => {
                    tr_core::whip::modify_proc_hit(state.effect, changes, 0);
                    tr_core::whip::ProcHitIntent::None
                }
            };
        }
        tr_core::whip::ProcHitIntent::None
    }

    /// `TagEffectStack.OnHit` (`:115-121` → `TagEffectState.cs:109-119`):
    /// the `OnTaggedHit` bodies are the deferred spawns; the proc arm's
    /// consume decision lands here (`ClearProcOnNPC` `:116`).
    pub fn on_hit(&mut self, npc_index: usize, tag_type: u16, proj_kind: u16) {
        let Some(i) = self.index_of(tag_type) else {
            return;
        };
        let Some(state) = self.states[i].as_ref() else {
            return;
        };
        let tagged = npc_index < NPC_INDEX_MAX && state.time_left[npc_index] > 0;
        let proc_armed = npc_index < NPC_INDEX_MAX && state.proc_left[npc_index] > 0;
        if tagged && proc_armed && tr_core::whip::proc_hit_consumes(state.effect, proj_kind) {
            if let Some(s) = self.states[i].as_mut() {
                s.proc_left[npc_index] = 0;
            }
        }
    }

    /// The active (front-first) tag types, for the debug panel.
    pub fn active_types(&self) -> Vec<u16> {
        self.states[..self.active]
            .iter()
            .flatten()
            .map(|s| s.effect.item_id)
            .collect()
    }

    // --- the array write helpers (the front-slot borrow ends first) ---------

    fn time_left_write(&mut self, state: usize, npc_index: usize, value: i32) {
        if let Some(s) = self.states[state].as_mut() {
            if npc_index < NPC_INDEX_MAX {
                s.time_left[npc_index] = value;
            }
        }
    }

    fn proc_left_write(&mut self, state: usize, npc_index: usize, value: i32) {
        if let Some(s) = self.states[state].as_mut() {
            if npc_index < NPC_INDEX_MAX {
                s.proc_left[npc_index] = value;
            }
        }
    }
}

/// The `Projectile.cs:12881-12883` lines, applied to one hit: the tag's base
/// add (with `bonusTagDamage`) through the type's `SummonTagDamageMultiplier`
/// truncated to int, the extra flat, then the total multiplier cast to int.
/// Damage only: the `changes.crit` override (`Projectile.cs:12884-12887`,
/// the `WhipTagEffect.cs:62-70` roll) is applied by the caller inside the same
/// `AddProjectileTagDamage` gate.
pub fn apply_tag_damage(
    base: i32,
    changes: &tr_core::whip::TagDamageChanges,
    bonus_tag_damage: i32,
    proj_kind: u16,
) -> i32 {
    if !changes.add_projectile_tag_damage {
        return base;
    }
    // `Projectile.cs:12881-12883`:
    //   num15 += (int)((float)(changes.AddedBaseDamage + bonusTagDamage)
    //       * ProjectileID.Sets.SummonTagDamageMultiplier[type]);
    //   num15 += changes.AddedFlatDamage;
    //   num15 = (int)((float)num15 * changes.TotalDamageMultiplier);
    let tag_add = ((changes.added_base_damage + bonus_tag_damage) as f32
        * tr_core::whip::summon_tag_damage_multiplier(proj_kind)) as i32;
    let num15 = base + tag_add + changes.added_flat_damage;
    (num15 as f32 * changes.total_damage_multiplier) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn stack() -> TagEffectStack {
        TagEffectStack::default()
    }

    #[test]
    fn the_tag_mark_runs_the_general_240_and_expires() {
        let mut s = stack();
        s.try_apply_tag_to_npc(4672, 3, NpcKind::Zombie);
        assert!(s.is_npc_tagged(4672, 3), "the mark lands");
        // 240 ticks at the 1.0 default duration.
        for _ in 0..239 {
            s.update_tick();
            assert!(s.is_npc_tagged(4672, 3), "still marked at {:?}", 239);
        }
        s.update_tick();
        assert!(!s.is_npc_tagged(4672, 3), "the mark expires at 240");
    }

    #[test]
    fn the_constellation_row_runs_480() {
        let mut s = stack();
        s.try_apply_tag_to_npc(5479, 0, NpcKind::Zombie);
        for _ in 0..479 {
            s.update_tick();
        }
        assert!(s.is_npc_tagged(5479, 0), "the 480 mark holds");
        s.update_tick();
        assert!(!s.is_npc_tagged(5479, 0), "and expires at 480");
    }

    #[test]
    fn the_eviction_keeps_the_newest_and_caps_at_five() {
        let mut s = stack();
        // The default `maxTagEffects` is 1: each new tag evicts the previous.
        s.try_apply_tag_to_npc(4672, 0, NpcKind::Zombie);
        s.try_apply_tag_to_npc(5074, 0, NpcKind::Zombie);
        assert_eq!(s.active_types(), vec![5074], "the newest is front");
        // Raise the cap (the accessory arm, M3-EQUIP) to see the 5-slot cap.
        s.max_tag_effects = MAX_EFFECTS;
        for item in [5688u16, 5473, 5474, 5475, 5476, 4913, 5074] {
            s.try_apply_tag_to_npc(item, 0, NpcKind::Zombie);
        }
        assert_eq!(s.active_types().len(), MAX_EFFECTS, "the 5-slot cap");
        // The newest stays front.
        assert_eq!(s.active_types()[0], 5074);
    }

    #[test]
    fn the_whip_immune_kinds_refuse_the_tag() {
        let mut s = stack();
        // `NPCID.cs`'s 11 `ImmuneToWhips` rows; the ported roster has 392/491.
        s.try_apply_tag_to_npc(4672, 0, NpcKind::MartianSaucer);
        assert!(!s.is_npc_tagged(4672, 0), "the saucer is whip-immune");
        s.try_apply_tag_to_npc(4672, 1, NpcKind::FlyingDutchman);
        assert!(!s.is_npc_tagged(4672, 1), "the pirate ship too");
        s.try_apply_tag_to_npc(4672, 2, NpcKind::Zombie);
        assert!(s.is_npc_tagged(4672, 2), "the rest take the tag");
        // W4-g4 P9 — the wheel 72 + the lane portal 549 join the roster
        // (`NPCID.cs:6528`/`:9194`, ImmuneToWhips).
        s.try_apply_tag_to_npc(4672, 3, NpcKind::BlazingWheel);
        assert!(!s.is_npc_tagged(4672, 3), "the wheel is whip-immune");
        s.try_apply_tag_to_npc(4672, 4, NpcKind::DD2LanePortal);
        assert!(!s.is_npc_tagged(4672, 4), "the lane portal too");
    }

    #[test]
    fn the_spawn_reset_clears_the_marks() {
        let mut s = stack();
        s.try_apply_tag_to_npc(4672, 5, NpcKind::Zombie);
        s.try_enable_proc(4672, 5);
        assert!(s.can_proc(4672, 5));
        // `Player.ResetNPCSlotData` — an NPC respawned into index 5.
        s.reset_npc_slot(5);
        assert!(!s.is_npc_tagged(4672, 5));
        assert!(!s.can_proc(4672, 5));
    }

    #[test]
    fn the_proc_window_runs_the_states_own_duration_not_the_fronts() {
        // `TagEffectState.EnableProcOnNPC` (`:68-71`) reads the STATE's own
        // `_effect.TagDuration`, not the front effect's. With the cap raised
        // to 2, tag the Constellation (480) then the BlandWhip (240): the
        // BlandWhip is front, the Constellation sits behind. Arming the
        // Constellation's proc must run 480 ticks, not the front's 240.
        let mut s = stack();
        s.set_player_caps(2, 1.0);
        s.try_apply_tag_to_npc(5479, 0, NpcKind::Zombie); // Constellation, 480
        s.try_apply_tag_to_npc(4672, 0, NpcKind::Zombie); // BlandWhip, 240 (front)
        assert_eq!(s.active_types(), vec![4672, 5479]);
        s.try_enable_proc(5479, 0);
        assert!(s.can_proc(5479, 0));
        // 240 ticks would expire a front-duration window; the Constellation's
        // own 480 holds.
        for _ in 0..240 {
            s.update_tick();
        }
        assert!(s.can_proc(5479, 0), "the 480 proc outlives the front's 240");
        for _ in 0..239 {
            s.update_tick();
        }
        assert!(s.can_proc(5479, 0), "still armed at 479");
        s.update_tick();
        assert!(!s.can_proc(5479, 0), "the proc expires at 480");
    }

    #[test]
    fn the_tagged_shot_takes_the_bonus_and_the_proc_arms() {
        let hit = tr_core::whip::ProcHitNpc {
            who_am_i: 7,
            hitbox: tr_core::whip::Rect::new(0, 0, 20, 20),
            center: glam::Vec2::new(10.0, 10.0),
            real_life: -1,
        };
        let mut no_bolt = |_: &tr_core::whip::ProcChainNpc,
                           _: glam::Vec2,
                           _: glam::Vec2,
                           _: i32,
                           _: &mut dyn DropRng| {};
        let mut s = stack();
        s.try_apply_tag_to_npc(4672, 7, NpcKind::Zombie);
        let mut changes = tr_core::whip::TagDamageChanges::none();
        s.modify_hit(7, 4672, &mut changes, &mut FixedRoll(50), &hit, &[], &mut no_bolt);
        // The BlandWhip's TagDamage 4, no crit at 50.
        assert!(changes.add_projectile_tag_damage);
        assert_eq!(changes.added_base_damage, 4);
        assert_eq!(apply_tag_damage(100, &changes, 0, 1), 104);
        // An untagged NPC takes nothing.
        let mut none = tr_core::whip::TagDamageChanges::none();
        s.modify_hit(8, 4672, &mut none, &mut FixedRoll(50), &hit, &[], &mut no_bolt);
        assert!(!none.add_projectile_tag_damage);
        assert_eq!(apply_tag_damage(100, &none, 0, 1), 100);
        // The proc window: the first-hit latches (`:13904`), the proc arm
        // adds on top, and the consuming classes clear the window.
        s.try_enable_proc(4672, 7);
        assert!(s.can_proc(4672, 7));
        s.on_hit(7, 4672, 1);
        // The plain whips' `OnProcHit` returns false — the window stands.
        assert!(s.can_proc(4672, 7), "the plain whip keeps the window");
        // The Firecracker's proc consumes.
        let mut fc = stack();
        fc.try_apply_tag_to_npc(4912, 7, NpcKind::Zombie);
        fc.try_enable_proc(4912, 7);
        let mut fc_changes = tr_core::whip::TagDamageChanges::none();
        fc.modify_hit(7, 4912, &mut fc_changes, &mut FixedRoll(50), &hit, &[], &mut no_bolt);
        assert_eq!(fc_changes.total_damage_multiplier, 2.75);
        fc.on_hit(7, 4912, 1);
        assert!(!fc.can_proc(4912, 7), "the Firecracker consumes");
    }

    /// Counts the `NextFloat` draws like `whip.rs`'s `ProcRng`.
    struct CountFloats(usize);
    impl DropRng for CountFloats {
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn next_float(&mut self) -> f32 {
            self.0 += 1;
            if self.0 == 1 {
                0.9
            } else {
                0.1
            }
        }
    }

    /// c21720/c21724 — the production proc arm runs the C# bodies
    /// (`WhipTagEffect_SwordWhip.cs:18-27`, `WhipTagEffect_ElectricEel.cs:20-53`):
    /// SwordWhip draws one `NextVector2FromRectangle` (2 `NextFloat`) + 30 flat;
    /// ElectricEel scans the chain (up to 5 targets), draws 2+2 `NextFloat` per
    /// bolt, queues a 20-damage bolt per target and adds `50 + 50·n`.
    #[test]
    fn the_proc_arm_draws_and_chains_like_the_csharp() {
        // SwordWhip 4678: 2 draws on the tag crit roll? The crit roll is
        // `Next(1, 101)` (next_range, not next_float), so the only floats are
        // MegaSlash's two.
        let mut s = stack();
        s.try_apply_tag_to_npc(4678, 3, NpcKind::Zombie);
        s.try_enable_proc(4678, 3);
        let hit = tr_core::whip::ProcHitNpc {
            who_am_i: 3,
            hitbox: tr_core::whip::Rect::new(100, 200, 40, 60),
            center: glam::Vec2::new(120.0, 230.0),
            real_life: -1,
        };
        let mut r = CountFloats(0);
        let mut changes = tr_core::whip::TagDamageChanges::none();
        let mut no_bolt = |_: &tr_core::whip::ProcChainNpc,
                           _: glam::Vec2,
                           _: glam::Vec2,
                           _: i32,
                           _: &mut dyn DropRng| {};
        let sword_intent = s.modify_hit(3, 4678, &mut changes, &mut r, &hit, &[], &mut no_bolt);
        assert_eq!(r.0, 2, "MegaSlash: 2 NextFloat");
        assert_eq!(changes.added_flat_damage, 30, "+30 flat");
        assert!(
            matches!(sword_intent, tr_core::whip::ProcHitIntent::SwordSlash(_)),
            "the TrueExcalibur particle intent carries MegaSlash's point"
        );
        // ElectricEel 5478 with two eligible nearby targets.
        let mut ee = stack();
        ee.try_apply_tag_to_npc(5478, 3, NpcKind::Zombie);
        ee.try_enable_proc(5478, 3);
        let near = tr_core::whip::Rect::new(130, 220, 20, 20);
        let chain = [
            tr_core::whip::ProcChainNpc {
                who_am_i: 0,
                can_be_chased: true,
                hitbox: near,
                real_life: -1,
            },
            tr_core::whip::ProcChainNpc {
                who_am_i: 1,
                can_be_chased: false,
                hitbox: near,
                real_life: -1,
            },
            tr_core::whip::ProcChainNpc {
                who_am_i: 2,
                can_be_chased: true,
                hitbox: near,
                real_life: -1,
            },
            // A third in range stays out: the scan caps at 5 but only 2 are
            // chaseable here (slots 0 and 2).
        ];
        let mut r = CountFloats(0);
        let mut bolts: Vec<(usize, i32)> = Vec::new();
        let mut on_bolt = |npc: &tr_core::whip::ProcChainNpc,
                           _v: glam::Vec2,
                           _v2: glam::Vec2,
                           dmg: i32,
                           _r: &mut dyn DropRng| {
            bolts.push((npc.who_am_i, dmg));
        };
        let mut ee_changes = tr_core::whip::TagDamageChanges::none();
        let eel_intent = ee.modify_hit(3, 5478, &mut ee_changes, &mut r, &hit, &chain, &mut on_bolt);
        assert_eq!(r.0, 8, "2 bolts x (2 + 2) NextFloat");
        assert_eq!(bolts, vec![(0, 20), (2, 20)], "TryHittingNPC 20 damage each");
        assert_eq!(ee_changes.added_flat_damage, 150, "50 + 50 * 2");
        assert_eq!(
            eel_intent,
            tr_core::whip::ProcHitIntent::EelBlast,
            "the NPCHit34 sound intent fires unconditionally"
        );
    }

    /// c21711-c21717 — `NPC.ResetNPCSlotData` (`NPC.cs:81725`) via
    /// `sync_npc_slots`: a new NPC in a reused slot starts clean, while a
    /// compacted NPC carries its mark to its new index.
    #[test]
    fn sync_npc_slots_resets_reused_slots_and_follows_moved_npcs() {
        let mut s = stack();
        // Slots 0..12 hold uids 100..111.
        let mut uids: Vec<u32> = (0..12u32).map(|i| 100 + i).collect();
        s.sync_npc_slots(&uids);
        s.try_apply_tag_to_npc(4672, 5, NpcKind::Zombie);
        s.try_enable_proc(4672, 5);
        s.try_apply_tag_to_npc(4672, 9, NpcKind::Zombie);
        s.sync_npc_slots(&uids);
        assert!(s.is_npc_tagged(4672, 5));
        assert!(s.can_proc(4672, 5));
        // NPC 5 dies: the pool compacts, the old slot 6 moves into index 5.
        uids.remove(5);
        s.sync_npc_slots(&uids);
        assert!(!s.is_npc_tagged(4672, 5), "new occupant of slot 5 starts clean");
        assert!(!s.can_proc(4672, 5));
        assert!(s.is_npc_tagged(4672, 8), "the old slot 9 NPC moved to index 8");
        // NPC 9 (now at 8) dies too: the tag row is cleared.
        uids.remove(8);
        s.sync_npc_slots(&uids);
        assert!(!s.is_npc_tagged(4672, 8), "freed slot cleared");
    }

    /// `Projectile.cs:12881-12883` — the tag add goes through
    /// `SummonTagDamageMultiplier[type]` (truncated to int), the flat add
    /// lands raw, then the total multiplier scales as int.
    #[test]
    fn the_tag_damage_math_matches_the_projectile_cs_order() {
        let mut changes = tr_core::whip::TagDamageChanges::none();
        changes.add_projectile_tag_damage = true;
        changes.added_base_damage = 10;
        changes.added_flat_damage = 20;
        changes.total_damage_multiplier = 2.0;
        // (int)((10 + 0) * 1.0) = 10; 100 + 10 + 20 = 130; 130 * 2.0 = 260.
        assert_eq!(apply_tag_damage(100, &changes, 0, 1), 260);
        // bonusTagDamage rides the multiplier too: 10 + 5 = 15.
        assert_eq!(apply_tag_damage(100, &changes, 5, 1), 270);
        // Smolstar (864): 0.669f; (int)(10 * 0.669) = 6; 126 * 2.0 = 252.
        assert_eq!(apply_tag_damage(100, &changes, 0, 864), 252);
    }

    /// c2351 — `TagEffectStack.LimitActiveEffects` (`TagEffectStack.cs:33-40`)
    /// calls `Deactivate()` on the evicted state and
    /// `TagEffectState.Deactivate` (`TagEffectState.cs:56-60`) calls
    /// `_effect.OnRemovedFromPlayer(_owner)`; the base
    /// `WhipTagEffect.OnRemovedFromPlayer` (`WhipTagEffect.cs:37-43`) does
    /// `player.ClearBuff(PlayerBuffId)`. The evicted buff ids queue for the
    /// local player to clear; a buff-less effect (4672, `PlayerBuffId = 0`)
    /// queues nothing and a same-tag re-apply is not an eviction.
    #[test]
    fn the_eviction_collects_the_removed_effects_buff_id() {
        let mut s = stack();
        // SwordWhip 4678: PlayerBuffId 308 (`ItemID.cs:1311-1400`).
        s.try_apply_tag_to_npc(4678, 0, NpcKind::Zombie);
        assert!(s.take_evicted_buff_ids().is_empty(), "nothing evicted yet");
        // The default cap is 1: ThornWhip 4913 (PlayerBuffId 314) evicts it.
        s.try_apply_tag_to_npc(4913, 0, NpcKind::Zombie);
        assert_eq!(s.active_types(), vec![4913]);
        assert_eq!(s.take_evicted_buff_ids(), vec![308], "Deactivate -> ClearBuff(308)");
        assert!(s.take_evicted_buff_ids().is_empty(), "the drain empties the queue");

        // Re-applying the active tag is not an eviction.
        s.try_apply_tag_to_npc(4913, 0, NpcKind::Zombie);
        assert!(s.take_evicted_buff_ids().is_empty());

        // `Update`'s `LimitActiveEffects(_owner.maxTagEffects)` path
        // (`TagEffectStack.cs:131-138`) when the cap drops to 0.
        s.set_player_caps(0, 1.0);
        s.update_tick();
        assert!(s.active_types().is_empty(), "cap 0 deactivates the state");
        assert_eq!(s.take_evicted_buff_ids(), vec![314]);

        // A PlayerBuffId-0 effect (BlandWhip 4672) queues nothing.
        let mut zero = stack();
        zero.try_apply_tag_to_npc(4672, 0, NpcKind::Zombie);
        zero.try_apply_tag_to_npc(4678, 0, NpcKind::Zombie);
        assert!(zero.take_evicted_buff_ids().is_empty());
    }

    struct FixedRoll(i32);
    impl DropRng for FixedRoll {
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            self.0
        }
        fn next_float(&mut self) -> f32 {
            0.5
        }
    }
}
