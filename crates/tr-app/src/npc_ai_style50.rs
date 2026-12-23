//! The aiStyle-50 family — the spore pair (`NPC.AI()`'s
//! `else if (this.aiStyle == 50)` arm, `NPC.cs:31923-31988`). S1-D-3,
//! aiStyle-50 round, CODE-ONLY MODE (no compiler invoked; the witness
//! tests below are written, not run).
//!
//! The family has TWO vanilla members: the FungiSpore 261
//! (`NPCID.FungiSpore`, `ID/NPCID.cs:11593`, `SetDefaults` row
//! `NPC.cs:12404-12418`) and the Spore 265 (`NPCID.Spore`,
//! `ID/NPCID.cs:11601`, row `NPC.cs:12463-12477`). Both are 1-HP
//! contact hazards: noGravity + noTileCollide, knockBackResist 0,
//! npcSlots 0, NPCHit1/NPCDeath1. (The *projectile* aiStyle 50 — the
//! spore cloud's sibling in `Projectile.cs` — is a different system and
//! is NOT touched here.)
//!
//! The machine: a slow guided fall. `EncourageDespawn(5)` runs FIRST
//! (`:31925`). The FungiSpore alone flips `noTileCollide = false` and
//! dies on any tile contact — `life = 0`, `HitEffect(0, 100.0)`,
//! `checkDead()`, `return` (`:31926-31935`): the velocity/target tail is
//! SKIPPED on the death tick. The Spore keeps `noTileCollide = true`
//! (`:31939`). Then: `vy += 0.02` (`:31941`), `TargetClosest()`
//! (`:31942`), the rising-but-player-below damp `vy *= 0.95`
//! (`:31943-31946`, strict `player.Y > npc.Y + 100`), the `vy > 1` clamp
//! (`:31947-31950`), the X steering with the expert double-damp/double-
//! accel (`:31951-31982`, strict edge comparisons, no equality case),
//! the `|vx| > 5` overspeed damp `*= 0.97` (`:31983-31986`) and
//! `rotation = vx * 0.2` (`:31987`).
//!
//! ## RNG order (by construction)
//!
//! The AI arm draws NO `Main.rand` — `NPC.cs:31923-31988` contains no
//! `Next`/`NextFloat`; neither does `TargetClosest`/`TryTrackingTarget`/
//! `SetTargetTrackingValues` (`NPC.cs:78605-78737`, the `npc_target.rs`
//! port) nor `EncourageDespawn` (`NPC.cs:7283-7290`). So [`ai_style50`]
//! takes NO RNG parameter — the absence of the parameter IS the pin (the
//! vacuous witness test that compared a seeded `UnifiedRandom` with its own
//! clone was removed by the a04-s109-4 drain).
//!
//! The draws that DO exist around the arm, in C# update order:
//! 1. `UpdateNPC_CastLights` (`NPC.cs:93610`, called at `:91585`, BEFORE
//!    `AI()` at `:91657`): the 254..=261 light arm (`:93655-93671`)
//!    draws ONE `Main.rand.Next(28, 42)` (`:93657`) per tick — for the
//!    FungiSpore ONLY. The Spore 265 is outside the range and lights
//!    NOTHING. Ported as [`fungi_spore_light`], which takes the RNG and
//!    draws exactly that one `Next(28, 42)`.
//! 2. `HitEffect` on death/hit: the Spore's 15-dust loop draws
//!    `Main.rand.Next(3)` per dust (`NPC.cs:88365-88375`); the
//!    FungiSpore's dust loops (`:90249-90278`) draw only inside
//!    `Dust.NewDust` itself. The dust system is unported (S1-E-2/S1-E-3,
//!    other branches), so BOTH arms are skipped wholesale — the
//!    `npc_lights.rs` precedent: skipping an arm whole leaves the
//!    `Main.rand` stream untouched. [`spore_hit_dust_plan`] ports the
//!    branch structure and counts only (no RNG parameter, no draws);
//!    the wiring wave must draw the `Next(3)` selectors and the
//!    `Dust.NewDust` internals in C# order when the dust pass lands.
//!
//! Wiring LANDED (S1-D-3-wire-plantera-minions, census §5 W-8): the
//! kinds `NpcKind::FungiSpore`/`Spore` claim the aiStyle-50 axis
//! (`npc.rs::ai_050_spore_family` — the session-candidate seam, classic
//! difficulty, the outcome's noTileCollide split + the contact-death
//! early return). The FungiSpore light + the dust arms stay the
//! documented visual skips (the stream untouched). The original
//! deferral note follows.
//!
//! Wiring deferred (the BlazingWheel / `npc_ai_style21.rs` precedent,
//! commit 901452bd): the roster has no `NpcKind::FungiSpore`/`Spore`
//! yet, so `update_rng`'s aiStyle axis (`npc.rs:3255`) has no style-50
//! arm to claim. This module is the pure port + the minimal seams:
//! * `Npc` has no `no_tile_collide` field — the arm's per-tick write is
//!   RETURNED in [`Style50Outcome`] for the wiring caller to feed its
//!   movement step (`NPC.cs:91729-91742`: false → `UpdateCollision`,
//!   true → raw `position += velocity`).
//! * The FungiSpore's contact death sets `hp = 0` here (the C# `life =
//!   0`, `:31931`) and returns `died_on_contact`; the caller then runs
//!   the `HitEffect(0, 100.0)` + `checkDead()` pair (`:31932-31933`).
//!   `checkDead` (`NPC.cs:78996-79248`) has no 261/265-specific branch;
//!   the port's death resolution is the `world_sim/npcs.rs` retain.
//! * `FindFrame` (`NPC.cs:67548-78324`) has NO case 261/265 — the
//!   switch falls through and the post-switch tail is aiStyle-39 only
//!   (`:78245`), so the frame NEVER advances: both kinds are
//!   single-frame (`Main.npcFrameCount[261] = [265] = 1`, the 260-269
//!   row `2, 1, 8, 4, 4, 1, 8, 1, 4, 15` at `Main.cs:2075` of the
//!   `:2047` array). No frame helper is needed; the consts pin it.
//! * `EncourageDespawn` also sets `despawnEncouraged = true`
//!   (`NPC.cs:7289`); the port's `Npc::encourage_despawn`
//!   (`npc.rs:1643`) carries the timeLeft half only — the flag has no
//!   field, the established port seam.
//!
//! See docs/ANALYSIS.md "The spore pair (S1-D-3 aiStyle-50, code-only)".
#![allow(dead_code)] // the light/dust helpers await the visual passes; the AI arm is WIRED (S1-D-3-wire-plantera-minions)

use glam::Vec2;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

/// The spore `SetDefaults` rows (`NPC.cs:12404-12418` / `:12463-12477`),
/// verbatim. The two rows differ ONLY in the box (12×12 vs 18×18) and
/// the damage (80 vs 70); every other field is identical.
pub struct SporeDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit1` (`ID/SoundID.cs:162`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath1` (`ID/SoundID.cs:278`).
    pub death_sound: (i32, i32),
    pub no_gravity: bool,
    pub no_tile_collide: bool,
    pub knock_back_resist: f32,
    pub npc_slots: f32,
}

/// `NPC.cs:12404-12418` — `else if (this.type == 261)`, the FungiSpore.
pub const FUNGI_SPORE: SporeDefaults = SporeDefaults {
    width: 12,
    height: 12,
    ai_style: 50,
    damage: 80,
    defense: 0,
    life_max: 1,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    no_gravity: true,
    no_tile_collide: true,
    knock_back_resist: 0.0,
    npc_slots: 0.0,
};

/// `NPC.cs:12463-12477` — `else if (this.type == 265)`, the Spore.
pub const SPORE: SporeDefaults = SporeDefaults {
    width: 18,
    height: 18,
    ai_style: 50,
    damage: 70,
    defense: 0,
    life_max: 1,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    no_gravity: true,
    no_tile_collide: true,
    knock_back_resist: 0.0,
    npc_slots: 0.0,
};

/// `Main.npcFrameCount[261]` = 1 (`Main.cs:2075`, the 260-269 row of
/// the `:2047` array). `FindFrame` has no case 261 — the single frame
/// never advances.
pub const FUNGI_SPORE_FRAME_COUNT: u32 = 1;

/// `Main.npcFrameCount[265]` = 1 (`Main.cs:2075`, same row). No
/// `FindFrame` case 265 either.
pub const SPORE_FRAME_COUNT: u32 = 1;

/// The arm's per-tick side effects beyond the NPC state — the wiring
/// seams (module docs).
pub struct Style50Outcome {
    /// The C# `this.noTileCollide` write (`:31928` false for 261,
    /// `:31939` true for 265). `Npc` has no such field; the caller's
    /// movement step reads this (`NPC.cs:91729-91742`).
    pub no_tile_collide: bool,
    /// The FungiSpore's contact death (`:31929-31934`): `hp` is already
    /// 0; the caller owes the `HitEffect(0, 100.0)` + `checkDead()`
    /// pair. The velocity/target tail did NOT run this tick.
    pub died_on_contact: bool,
}

/// One fixed step of the aiStyle-50 arm (`NPC.cs:31923-31988`), in C#
/// order. NO RNG parameter — the arm draws nothing (module docs).
///
/// `npc_type` is the vanilla id (261/265) until the roster kinds land;
/// `expert` is `Main.expertMode` (the port is single-difficulty normal,
/// `world.rs:727`, so the wiring caller passes false today — the flag
/// is a parameter so the expert maths stay pinned); `players`/`ticker`
/// feed `TargetClosest()` (`:31942`, faceTarget true) through the
/// shared `npc_target.rs` port (`NPC.cs:78605-78737`). `players` is
/// slot-indexed and may be shorter than 255 (or empty in a test tick):
/// the target read below falls back to `npc_target::NO_TARGET`, the C#
/// inactive `Main.player[255]` shape.
pub fn ai_style50(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    npc_type: i32,
    expert: bool,
    ticker: u64,
) -> Style50Outcome {
    // `:31925` — EncourageDespawn(5) FIRST, before any branch.
    npc.encourage_despawn(5);
    let no_tile_collide;
    // `:31926-31940` — the type split.
    if npc_type == 261 {
        // `:31928` — the FungiSpore opts INTO tile collision.
        no_tile_collide = false;
        // `:31929-31935` — any contact kills it and RETURNS: no
        // velocity/target/rotation writes this tick.
        if npc.collide_x || npc.collide_y {
            npc.hp = 0; // `:31931` — this.life = 0.
            // `:31932-31933` — HitEffect(0, 100.0) + checkDead(): the
            // caller's seam (dust plan below; checkDead has no
            // 261/265 branch, NPC.cs:78996-79248).
            return Style50Outcome {
                no_tile_collide,
                died_on_contact: true,
            };
        }
    } else {
        // `:31939` — the Spore flies through tiles.
        no_tile_collide = true;
    }
    // `:31941` — the float gravity.
    npc.vy += 0.02;
    // `:31942` — TargetClosest() (faceTarget defaults true).
    target_closest(npc, world, players, true, 50, ticker);
    // `:78685-78689` — the C# `Main.player` is a fixed 256-slot array, so
    // the `Main.player[this.target]` read cannot miss; the port's slice is
    // slot-indexed and may be empty/shorter, so fall back to the C# inactive
    // dummy slot (the `npc_target.rs` convention) instead of indexing.
    let p = players.get(npc.target as usize).unwrap_or(&NO_TARGET);
    // `:31943-31946` — rising while the player is >100px BELOW: damp.
    // Strict `>`; the position read is the post-TargetClosest target.
    if npc.vy < 0.0 && p.y > npc.y + 100.0 {
        npc.vy *= 0.95;
    }
    // `:31947-31950` — the fall-speed clamp (AFTER the damp).
    if npc.vy > 1.0 {
        npc.vy = 1.0;
    }
    let (w, _) = npc.size();
    // `:31951-31966` — the player is strictly right of our right edge.
    if npc.x + w < p.x {
        // `:31953-31956` — moving away: damp once ...
        if npc.vx < 0.0 {
            npc.vx *= 0.98;
        }
        // `:31957-31960` — ... and AGAIN in expert (two separate
        // multiplies, not one 0.9604).
        if expert && npc.vx < 0.0 {
            npc.vx *= 0.98;
        }
        // `:31961-31965` — accelerate, doubled in expert.
        npc.vx += 0.1;
        if expert {
            npc.vx += 0.1;
        }
    }
    // `:31967-31982` — the mirror: strictly left of the player's right
    // edge. No equality case — overlapping/touching boxes steer not.
    else if npc.x > p.x + p.width as f32 {
        if npc.vx > 0.0 {
            npc.vx *= 0.98;
        }
        if expert && npc.vx > 0.0 {
            npc.vx *= 0.98;
        }
        npc.vx -= 0.1;
        if expert {
            npc.vx -= 0.1;
        }
    }
    // `:31983-31986` — the overspeed damp (strict |vx| > 5).
    if npc.vx > 5.0 || npc.vx < -5.0 {
        npc.vx *= 0.97;
    }
    // `:31987` — the tilt rides the final velocity.
    npc.rotation = npc.vx * 0.2;
    // `:91712-91715` — the shared post-AI X dead-band (double f64
    // compare) that `NPC.UpdateNPC` applies to every style after `AI()`:
    // a sub-0.005 vx snaps to an exact stop. `rotation` above still
    // rides the pre-snap velocity, exactly as the C# sets it at `:31987`
    // inside `AI()` and snaps at `:91712` after the arm.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    Style50Outcome {
        no_tile_collide,
        died_on_contact: false,
    }
}

/// The FungiSpore's per-tick light — `UpdateNPC_CastLights`'s
/// 254..=261 arm (`NPC.cs:93655-93671`), called BEFORE `AI()` in
/// `UpdateNPC` (`:91585` vs `:91657`). The Spore 265 is OUTSIDE the
/// range: it contributes no light anywhere.
///
/// Draws exactly ONE `Main.rand.Next(28, 42)` (`:93657`) — the only
/// RNG touch in the family's per-tick path. Returns
/// `(tileX, tileY, [r, g, b])` for the caller's `EntityLights` feed;
/// the anchor is `(int)Center.X / 16` (`:93670`) — the float-half
/// centre truncated per axis, the `CenterTruncated` form of
/// `entity_lights.rs`.
pub fn fungi_spore_light(
    x: f32,
    y: f32,
    size: (f32, f32),
    mouse_text_color: u8,
    rng: &mut UnifiedRandom,
) -> (i32, i32, [f32; 3]) {
    // `:93657` — num9 = (float)Next(28, 42) * 0.005f
    //          + (float)(270 - Main.mouseTextColor) / 500f.
    let num9 =
        rng.next_range(28, 42) as f32 * 0.005 + (270 - mouse_text_color as i32) as f32 / 500.0;
    // `:93659-93662` — num10 = 0.1, num11 = 0.3 + num9/2,
    // num12 = 0.6 + num9, num13 = 0.35 (the 0.65 override is type 634
    // only, `:93663-93666` — not a spore).
    let r = 0.1 * 0.35;
    let g = (0.3 + num9 / 2.0) * 0.35;
    let b = (0.6 + num9) * 0.35;
    let pos = Vec2::new(x, y);
    (
        tile_x(pos, size.0, XAnchor::CenterTruncated),
        tile_y(pos, size.1, XAnchor::CenterTruncated),
        [r, g, b],
    )
}

/// The `HitEffect` dust arms' branch structure — counts and kinds only,
/// the documented visual skip (module docs): no dust is spawned and NO
/// RNG is drawn (the Spore's `Next(3)` selectors and every
/// `Dust.NewDust` internal draw are skipped wholesale, the
/// `npc_lights.rs` precedent — the stream stays untouched).
///
/// The generic `HitEffect` prologue (`NPC.cs:82647-82875`) is inert for
/// the spores: the `!active` gate is the caller's, the party-hat block
/// needs `townNPC` (`:82656`), daybreak needs the unported buff
/// (`:82726`), and the 686/690/594/661 type checks (`:82751`/`:82785`/
/// `:82792`/`:82821`) are all false.
pub enum SporeHitDust {
    /// No dust: the Spore's `life >= 0` early return (`NPC.cs:88361-`
    /// `88364` — note `>=`, so even a just-zeroed life draws nothing).
    None,
    /// The FungiSpore arm (`NPC.cs:90247-90279`, the 254-261 group):
    /// `count` dusts of type 165, alpha 50, scale 1.5, velocity ×2,
    /// noGravity. Hit (`life > 0`): `count` rides the
    /// `dmg / lifeMax * 50.0` loop bound (`:90251`) and RETURNS
    /// (`:90258`); death: a flat 20 (`:90260`). NO gore either way —
    /// the `type != 261` gate (`:90267`) excludes the FungiSpore from
    /// the 375/376/377 trio.
    FungiSpore { count: u32 },
    /// The Spore death arm (`NPC.cs:88365-88375`): 15 dusts, each
    /// `Main.rand.Next(3) != 0` → type 166 else 167, speedX =
    /// hitDirection, speedY = -1. The per-dust selector is the wiring
    /// wave's draw (skipped here with the whole arm).
    Spore { count: u32 },
}

/// The dust plan for one `HitEffect(hitDirection, dmg)` call on a
/// spore. `life` is the C# `this.life` AT THE CALL (the contact death
/// passes 0 after `life = 0`; a strike may pass a negative life).
pub fn spore_hit_dust_plan(npc_type: i32, life: i32, dmg: f64, life_max: i32) -> SporeHitDust {
    if npc_type == 265 {
        // `:88361-88364` — the >= gate.
        if life >= 0 {
            return SporeHitDust::None;
        }
        // `:88365` — the flat 15-iteration loop.
        return SporeHitDust::Spore { count: 15 };
    }
    // `:90249-90259` — the hit half: the double-precision loop bound,
    // counted exactly as the C# `for` runs it.
    if life > 0 {
        let bound = dmg / life_max as f64 * 50.0;
        let mut count = 0u32;
        while (count as f64) < bound {
            count += 1;
        }
        return SporeHitDust::FungiSpore { count };
    }
    // `:90260-90278` — the death half: 20 dusts, no gore for 261.
    SporeHitDust::FungiSpore { count: 20 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn cand(x: f32, y: f32) -> TargetCandidate {
        TargetCandidate {
            active: true,
            dead: false,
            ghost: false,
            x,
            y,
            width: 20,
            height: 42,
            aggro: 0,
            item_animation: 0,
            npc_type_no_aggro: false,
            tank_pet: None,
        }
    }

    /// A spore-shaped NPC: the roster has no FungiSpore/Spore kind yet,
    /// so the fixture rides a placeholder kind with the C# box through
    /// `size_override` and the 1-HP life.
    fn spore(npc_type: i32, x: f32, y: f32) -> Npc {
        let d = if npc_type == 261 { &FUNGI_SPORE } else { &SPORE };
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n
    }

    fn air() -> World {
        World::new("t".into(), 64, 64)
    }

    /// `NPC.cs:12404-12418` / `:12463-12477` — both SetDefaults rows,
    /// field by field; the only differences are the box and damage.
    #[test]
    fn the_defaults_rows_match_the_csharp() {
        let f = &FUNGI_SPORE;
        assert_eq!((f.width, f.height), (12, 12));
        assert_eq!(f.ai_style, 50);
        assert_eq!(f.damage, 80);
        assert_eq!(f.defense, 0);
        assert_eq!(f.life_max, 1);
        assert_eq!(f.hit_sound, (3, 1), "SoundID.NPCHit1");
        assert_eq!(f.death_sound, (4, 1), "SoundID.NPCDeath1");
        assert!(f.no_gravity);
        assert!(f.no_tile_collide);
        assert_eq!(f.knock_back_resist, 0.0);
        assert_eq!(f.npc_slots, 0.0);
        let s = &SPORE;
        assert_eq!((s.width, s.height), (18, 18));
        assert_eq!(s.damage, 70);
        assert_eq!(s.ai_style, 50);
        assert_eq!(s.life_max, 1);
        assert_eq!(s.defense, 0);
        assert!(s.no_gravity && s.no_tile_collide);
        assert_eq!(s.knock_back_resist, 0.0);
        assert_eq!(s.npc_slots, 0.0);
        // Main.cs:2075 — the 260-269 row `2,1,8,4,4,1,8,1,4,15`.
        assert_eq!(FUNGI_SPORE_FRAME_COUNT, 1);
        assert_eq!(SPORE_FRAME_COUNT, 1);
    }

    /// `NPC.cs:31925` — EncourageDespawn(5) runs FIRST and only lowers
    /// the window (`NPC.cs:7283-7290` via `npc.rs:1643`).
    #[test]
    fn the_despawn_window_is_encouraged_to_five_first() {
        let w = air();
        let mut n = spore(265, 1000.0, 1000.0);
        n.despawn_timer = 120;
        let _ = ai_style50(&mut n, &w, &[cand(1000.0, 1000.0)], 265, false, 0);
        assert_eq!(n.despawn_timer, 5);
        // A tighter window is never extended.
        n.despawn_timer = 3;
        let _ = ai_style50(&mut n, &w, &[cand(1000.0, 1000.0)], 265, false, 0);
        assert_eq!(n.despawn_timer, 3);
        // Even the death tick encourages first (:31925 precedes :31929).
        let mut m = spore(261, 1000.0, 1000.0);
        m.despawn_timer = 120;
        m.collide_x = true;
        let out = ai_style50(&mut m, &w, &[cand(1000.0, 1000.0)], 261, false, 0);
        assert!(out.died_on_contact);
        assert_eq!(m.despawn_timer, 5);
    }

    /// `NPC.cs:31926-31935` — the FungiSpore's contact death: hp = 0,
    /// the outcome flags, and the EARLY RETURN — no gravity, no
    /// TargetClosest, no rotation this tick. collideY alone suffices.
    #[test]
    fn the_fungi_spore_dies_on_contact_and_skips_the_tail() {
        let w = air();
        for (cx, cy) in [(true, false), (false, true), (true, true)] {
            let mut n = spore(261, 1000.0, 1000.0);
            n.collide_x = cx;
            n.collide_y = cy;
            n.vx = 2.0;
            n.vy = -0.5;
            let out = ai_style50(&mut n, &w, &[cand(1200.0, 1200.0)], 261, false, 7);
            assert!(out.died_on_contact, "collide ({cx},{cy})");
            assert!(!out.no_tile_collide, ":31928 wrote false first");
            assert_eq!(n.hp, 0, ":31931");
            assert_eq!(n.vy, -0.5, "the +0.02 (:31941) never ran");
            assert_eq!(n.vx, 2.0, "no steering on the death tick");
            assert_eq!(n.rotation, 0.0, ":31987 never ran");
            assert_eq!(n.target_set_frame, 0, "TargetClosest never ran");
        }
    }

    /// `NPC.cs:31928`/`:31939` — the flag split: 261 returns false
    /// (opts into UpdateCollision), 265 returns true even with the
    /// collide flags set (it never dies on contact).
    #[test]
    fn the_no_tile_collide_split_follows_the_type() {
        let w = air();
        let mut f = spore(261, 1000.0, 1000.0);
        let out = ai_style50(&mut f, &w, &[cand(1000.0, 1000.0)], 261, false, 0);
        assert!(!out.no_tile_collide);
        assert!(!out.died_on_contact);
        assert_eq!(f.hp, 1, "no contact, no death");
        let mut s = spore(265, 1000.0, 1000.0);
        s.collide_x = true;
        s.collide_y = true;
        let out = ai_style50(&mut s, &w, &[cand(1000.0, 1000.0)], 265, false, 0);
        assert!(out.no_tile_collide);
        assert!(!out.died_on_contact);
        assert_eq!(s.hp, 1, "the Spore ignores the collide flags");
    }

    /// `NPC.cs:31941-31950` — the gravity/damp/clamp ORDER: +0.02 runs
    /// before the damp test (a -0.02 rise becomes 0 and is NOT damp-
    /// eligible), the damp is ×0.95, the clamp to 1 runs after.
    #[test]
    fn the_vertical_order_is_gravity_then_damp_then_clamp() {
        let w = air();
        // Rising, player far below: (-1 + 0.02) * 0.95.
        let mut n = spore(265, 1000.0, 1000.0);
        n.vy = -1.0;
        let _ = ai_style50(&mut n, &w, &[cand(1000.0, 1200.0)], 265, false, 0);
        assert!((n.vy - (-0.98 * 0.95)).abs() < 1e-6);
        // The +0.02 flips -0.02 to 0: not < 0, so no damp even though
        // the player is below.
        let mut m = spore(265, 1000.0, 1000.0);
        m.vy = -0.02;
        let _ = ai_style50(&mut m, &w, &[cand(1000.0, 1200.0)], 265, false, 0);
        assert!((m.vy - 0.0).abs() < 1e-6, "0 is not < 0");
        // Falling fast: +0.02 then the clamp to exactly 1.
        let mut k = spore(265, 1000.0, 1000.0);
        k.vy = 2.0;
        let _ = ai_style50(&mut k, &w, &[cand(1000.0, 1200.0)], 265, false, 0);
        assert_eq!(k.vy, 1.0);
    }

    /// `NPC.cs:31943` — the damp's strict `>`: a player exactly 100px
    /// below does NOT damp; 100.5 does. A rising spore with the player
    /// above never damps.
    #[test]
    fn the_damp_boundary_is_strict_and_directional() {
        let w = air();
        let mut n = spore(265, 1000.0, 1000.0);
        n.vy = -1.0;
        let _ = ai_style50(&mut n, &w, &[cand(1000.0, 1100.0)], 265, false, 0);
        assert!((n.vy - (-0.98)).abs() < 1e-6, "y == npc.y + 100: no damp");
        let mut m = spore(265, 1000.0, 1000.0);
        m.vy = -1.0;
        let _ = ai_style50(&mut m, &w, &[cand(1000.0, 1100.5)], 265, false, 0);
        assert!((m.vy - (-0.98 * 0.95)).abs() < 1e-6, "100.5 > 100: damp");
        // Player above: no damp while rising.
        let mut k = spore(265, 1000.0, 1000.0);
        k.vy = -1.0;
        let _ = ai_style50(&mut k, &w, &[cand(1000.0, 800.0)], 265, false, 0);
        assert!((k.vy - (-0.98)).abs() < 1e-6);
    }

    /// `NPC.cs:31951-31966` — steering right: the away-damp ×0.98 then
    /// +0.1; expert doubles BOTH (two separate ×0.98 multiplies, two
    /// separate +0.1 adds). A spore already moving right only accelers.
    #[test]
    fn the_right_steering_damps_and_accelerates_with_the_expert_double() {
        let w = air();
        // 12-wide FungiSpore at 1000: right edge 1012 < player 1200.
        let mut n = spore(261, 1000.0, 1000.0);
        n.vx = -2.0;
        let _ = ai_style50(&mut n, &w, &[cand(1200.0, 1000.0)], 261, false, 0);
        assert!((n.vx - (-2.0 * 0.98 + 0.1)).abs() < 1e-6);
        let mut e = spore(261, 1000.0, 1000.0);
        e.vx = -2.0;
        let _ = ai_style50(&mut e, &w, &[cand(1200.0, 1000.0)], 261, true, 0);
        assert!(
            (e.vx - (-2.0 * 0.98 * 0.98 + 0.1 + 0.1)).abs() < 1e-6,
            "expert: double damp + double accel"
        );
        // Already moving toward the player: no damp, just the accel.
        let mut t = spore(261, 1000.0, 1000.0);
        t.vx = 2.0;
        let _ = ai_style50(&mut t, &w, &[cand(1200.0, 1000.0)], 261, false, 0);
        assert!((t.vx - 2.1).abs() < 1e-6);
    }

    /// `NPC.cs:31967-31982` — the left mirror: ×0.98 (×2 expert) then
    /// −0.1 (−0.2 expert), keyed on the player's RIGHT edge.
    #[test]
    fn the_left_steering_mirrors_the_right() {
        let w = air();
        // Player at 800, width 20: right edge 820 < spore x 1000.
        let mut n = spore(265, 1000.0, 1000.0);
        n.vx = 2.0;
        let _ = ai_style50(&mut n, &w, &[cand(800.0, 1000.0)], 265, false, 0);
        assert!((n.vx - (2.0 * 0.98 - 0.1)).abs() < 1e-6);
        let mut e = spore(265, 1000.0, 1000.0);
        e.vx = 2.0;
        let _ = ai_style50(&mut e, &w, &[cand(800.0, 1000.0)], 265, true, 0);
        assert!((e.vx - (2.0 * 0.98 * 0.98 - 0.1 - 0.1)).abs() < 1e-6);
    }

    /// `NPC.cs:31951`/`:31967` — the strict edge comparisons: touching
    /// (right edge == player.x) or overlapping boxes steer NOTHING.
    #[test]
    fn the_steering_bounds_are_strict_with_no_equality_case() {
        let w = air();
        // 18-wide Spore at 1000: right edge 1018 == player.x 1018.
        let mut n = spore(265, 1000.0, 1000.0);
        n.vx = -2.0;
        let _ = ai_style50(&mut n, &w, &[cand(1018.0, 1000.0)], 265, false, 0);
        assert_eq!(n.vx, -2.0, "edge == player.x: neither branch");
        // Overlap: spore x inside the player box.
        let mut m = spore(265, 1000.0, 1000.0);
        m.vx = 2.0;
        let _ = ai_style50(&mut m, &w, &[cand(990.0, 1000.0)], 265, false, 0);
        assert_eq!(m.vx, 2.0);
        // The left bound's equality: spore.x == player right edge.
        let mut k = spore(265, 1000.0, 1000.0);
        k.vx = 2.0;
        let _ = ai_style50(&mut k, &w, &[cand(980.0, 1000.0)], 265, false, 0);
        assert_eq!(k.vx, 2.0, "x == player.x + width: neither branch");
    }

    /// `NPC.cs:31983-31987` — the overspeed damp is strict (|vx| == 5
    /// untouched, > 5 ×0.97) and runs AFTER the steering; the rotation
    /// rides the FINAL velocity.
    #[test]
    fn the_overspeed_damp_and_rotation_ride_the_final_velocity() {
        let w = air();
        // Exactly 5, overlapping (no steering): no damp.
        let mut n = spore(265, 1000.0, 1000.0);
        n.vx = 5.0;
        let _ = ai_style50(&mut n, &w, &[cand(990.0, 1000.0)], 265, false, 0);
        assert_eq!(n.vx, 5.0);
        assert!((n.rotation - 1.0).abs() < 1e-6, "rotation = vx * 0.2");
        // Over 5: damp then rotate on the damped value.
        let mut m = spore(265, 1000.0, 1000.0);
        m.vx = -6.0;
        let _ = ai_style50(&mut m, &w, &[cand(990.0, 1000.0)], 265, false, 0);
        assert!((m.vx - (-6.0 * 0.97)).abs() < 1e-6);
        assert!((m.rotation - (-6.0 * 0.97 * 0.2)).abs() < 1e-6);
        // The damp applies to the STEERED value: 5.05 + 0.1 = 5.15 → ×0.97.
        let mut k = spore(265, 1000.0, 1000.0);
        k.vx = 5.05;
        let _ = ai_style50(&mut k, &w, &[cand(1200.0, 1000.0)], 265, false, 0);
        assert!((k.vx - (5.15 * 0.97)).abs() < 1e-6);
    }

    /// `NPC.cs:31942` — TargetClosest runs EVERY tick (unlike the
    /// BlazingWheel's one-shot): the ticker stamp advances and the
    /// facing follows the pick.
    #[test]
    fn target_closest_runs_every_tick() {
        let w = air();
        let mut n = spore(265, 1000.0, 1000.0);
        let _ = ai_style50(&mut n, &w, &[cand(1200.0, 1000.0)], 265, false, 7);
        assert_eq!(n.target, 0);
        assert_eq!(n.target_set_frame, 7);
        assert_eq!(n.facing, 1, "the player is to the right");
        let _ = ai_style50(&mut n, &w, &[cand(800.0, 1000.0)], 265, false, 9);
        assert_eq!(n.target_set_frame, 9, "re-targeted on the next tick");
        assert_eq!(n.facing, -1);
    }

    /// `NPC.cs:78685-78689` — the C# read indexes the fixed 256-slot
    /// `Main.player` array and cannot miss; the port's `players` is a
    /// slot-indexed slice that may be shorter (or empty in a test tick), so
    /// a stale `target` falls back to the inactive dummy slot instead of
    /// panicking.
    #[test]
    fn the_target_read_falls_back_to_the_inactive_slot() {
        let w = air();
        let empty: [TargetCandidate; 0] = [];
        let mut n = spore(265, 1000.0, 1000.0);
        n.target = 3;
        let out = ai_style50(&mut n, &w, &empty, 265, false, 0);
        assert!(!out.died_on_contact);
        assert_eq!(n.hp, 1, "no target slot, no crash");
        // NO_TARGET is the (0, 0) 20x42 dummy: strictly left, so the mirror
        // branch applies its single -0.1 accel (no damp, vx starts at 0).
        assert!((n.vx - -0.1).abs() < 1e-6);
        assert!((n.vy - 0.02).abs() < 1e-6, "+0.02, no damp (vy >= 0)");
    }

    /// `NPC.cs:93655-93671` — the FungiSpore light: ONE Next(28, 42)
    /// draw, the mouseTextColor pulse term, the 0.35 scale, the
    /// truncated centre tile. The RNG state after the call equals a
    /// clone that drew exactly that one range.
    #[test]
    fn the_fungi_spore_light_draws_one_range_and_pulses() {
        let mut rng = UnifiedRandom::new(12345);
        let mut witness = rng.clone();
        let draw = witness.next_range(28, 42);
        // 12×12 at (160, 176): centre (166, 182) → tiles (10, 11).
        let (i, j, rgb) = fungi_spore_light(160.0, 176.0, (12.0, 12.0), 225, &mut rng);
        assert_eq!(rng, witness, "exactly one Next(28, 42), nothing else");
        assert_eq!((i, j), (10, 11));
        let num9 = draw as f32 * 0.005 + (270 - 225) as f32 / 500.0;
        assert!((rgb[0] - 0.1 * 0.35).abs() < 1e-6);
        assert!((rgb[1] - (0.3 + num9 / 2.0) * 0.35).abs() < 1e-6);
        assert!((rgb[2] - (0.6 + num9) * 0.35).abs() < 1e-6);
    }

    /// `NPC.cs:88361-88375` / `:90247-90279` — the dust plans: the
    /// Spore's `>=` gate (life 0 draws NOTHING), its flat 15 on death;
    /// the FungiSpore's dmg-scaled hit count and flat-20 death, no gore.
    #[test]
    fn the_dust_plans_match_the_hit_effect_arms() {
        // The Spore: >= 0 returns early — even life == 0.
        assert!(matches!(spore_hit_dust_plan(265, 1, 100.0, 1), SporeHitDust::None));
        assert!(matches!(spore_hit_dust_plan(265, 0, 100.0, 1), SporeHitDust::None));
        match spore_hit_dust_plan(265, -1, 100.0, 1) {
            SporeHitDust::Spore { count } => assert_eq!(count, 15),
            _ => panic!("the death arm is the 15-dust loop"),
        }
        // The FungiSpore hit: dmg/lifeMax*50 = 100/1*50 = 5000.
        match spore_hit_dust_plan(261, 1, 100.0, 1) {
            SporeHitDust::FungiSpore { count } => assert_eq!(count, 5000),
            _ => panic!("the hit arm counts the dmg loop"),
        }
        // A fractional bound counts like the C# for-loop: 0.5/1*50 = 25.
        match spore_hit_dust_plan(261, 1, 0.5, 1) {
            SporeHitDust::FungiSpore { count } => assert_eq!(count, 25),
            _ => panic!(),
        }
        // The contact death (life 0, dmg 100): the flat 20, no gore.
        match spore_hit_dust_plan(261, 0, 100.0, 1) {
            SporeHitDust::FungiSpore { count } => assert_eq!(count, 20),
            _ => panic!("the death arm is the flat 20"),
        }
    }
}
