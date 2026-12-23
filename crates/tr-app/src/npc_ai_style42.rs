//! S1-D-3 (aiStyle-42) — the Lost Girl's machine: `NPC.AI()`'s
//! `else if (this.aiStyle == 42)` arm (`NPC.cs:30386-30416`), the ONLY
//! user of the style in the C# (`SetDefaults` case 195, `NPC.cs:11536`;
//! `NPCID.LostGirl = 195`, `NPCID.cs:11461`). The girl stands still until
//! a player comes within 200 px with a clear sight line, or until she is
//! disturbed (any X velocity, rising/fast-falling Y velocity, or any
//! damage taken); then `ai[0]` counts 1 → 21 and `Transform(196)` turns
//! her into the Nymph (`NPCID.Nymph = 196`, `NPCID.cs:11463`, aiStyle 3,
//! `NPC.cs:11550`).
//!
//! **WIRED.** `NpcKind::LostGirl` carries `ai_style() == 42` (the
//! `npc/data.rs` rows) and `update_rng`'s `42 =>` arm (`npc.rs:9886-9892`)
//! runs [`lost_girl_ai`] every tick (`npc.rs:9890`); on the transform tick
//! the arm swaps the kind via `Npc::transform_to_kind(NpcKind::Nymph)`
//! (`npc.rs:9891`), which also resets `frame_counter` (`npc.rs:16321`,
//! inside `fn transform_to_kind` at `npc.rs:16267`). [`transform_to`]
//! with [`NYMPH`] applies the `Transform(196)` maths (`NPC.cs:30413`)
//! inside the lost-girl step.
//!
//! RNG by construction: the whole path is draw-free. The arm
//! (`NPC.cs:30386-30416`) contains no `Main.rand` call; `TargetClosest`
//! (`NPC.cs:78605-78737`) is a deterministic scan; `Transform(196)`
//! (`NPC.cs:82064-82125`) draws nothing on the 195→196 path —
//! `SetDefaults` case 196 (`NPC.cs:11546-11559`) has no rand row,
//! `TransformVisuals` (`NPC.cs:81943-82013`) has NO (195,196) arm (its
//! rand-drawing arms are 478→479, 406→405, 428→427, 427→426 only), and
//! `GiveTownUniqueDataToNPCsThatNeedIt` (`:81818`) is town-only (196 is
//! not a town NPC). The functions therefore take no RNG parameter at
//! all — a draw is impossible by signature; the witness test pins the
//! untouched stream across 600 ticks.
//!
//! Deliberate stand-ins (recorded in docs/ANALYSIS.md "The Lost Girl's
//! aiStyle-42 machine"):
//! * The C# `Main.netMode != 1` gate (`NPC.cs:82066`) folds to the host
//!   path (the port is single-player/host); the `netMode == 2` SendData
//!   pair (`:82111-82115`) is unported wire work.
//! * `TransformVisuals`' `position += netOffset` / `-= netOffset` pair
//!   (`:81945`, `:82012`) is a no-op in single-player (`net_offset` is
//!   zero on the host, `npc.rs`'s field doc) and there is no (195,196)
//!   visual arm — dropped whole.
//! * `altTexture = 0` (`NPC.cs:82123`) has no port field (no altTexture
//!   system yet) — dropped.
//! * `frameCounter = 0.0` (`SetDefaults`, `NPC.cs:8569`) is written by
//!   [`transform_to`] into the public `Npc::frame_counter` beside the
//!   `frame` reset (the `transform_to_kind` / `update_stardust_cell`
//!   convention, `npc.rs:16321`).
//! * The stat swap (damage 10→35, defense 30→16, kb 0.5→0.4, rarity 2,
//!   value 2 gold both) rides the kind tables — [`LOST_GIRL`]/[`NYMPH`]
//!   carry the cited rows for the wiring step; only `lifeMax` (the
//!   Transform life-share input, `NPC.cs:82086`) and the hitbox height
//!   (the reposition, `:82074`/`:82079`) are applied here.
#![allow(dead_code)] // the stat/rarity/value columns are the `npc/data.rs` kind-table witnesses; only the Transform inputs are read here.

use crate::npc::Npc;
use crate::player::Player;
use tr_core::World;

/// One `SetDefaults` row as `Transform` reads it (`NPC.cs:82064-82125`):
/// the hitbox (the `withReposition` shift, `:82074`/`:82079`), `lifeMax`
/// (the life share, `:82086`) and the identity/stat constants the
/// wiring step folds into the kind tables.
#[derive(Clone, Copy, Debug)]
pub struct KindDefaults {
    pub width: f32,
    pub height: f32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    pub knock_back_resist: f32,
    /// `NPC.value` in copper — `Item.buyPrice(0, 2)` = 2 gold = 20000
    /// (`Item.cs:49417-49420`).
    pub value: f32,
    pub rarity: i32,
}

/// `SetDefaults` case 195 (`NPC.cs:11532-11545`): 18x40, aiStyle 42,
/// dmg 10, def 30, 250 HP, kb 0.5, rarity 2, value 2 gold;
/// HitSound NPCHit1 / DeathSound NPCDeath1 (`:11540-11541`).
pub const LOST_GIRL: KindDefaults = KindDefaults {
    width: 18.0,
    height: 40.0,
    ai_style: 42,
    damage: 10,
    defense: 30,
    life_max: 250,
    knock_back_resist: 0.5,
    value: 20000.0,
    rarity: 2,
};

/// `SetDefaults` case 196 (`NPC.cs:11546-11559`): 18x40, aiStyle 3,
/// dmg 35, def 16, 300 HP, kb 0.4, rarity 2, value 2 gold;
/// HitSound NPCHit1 / DeathSound NPCDeath2 (`:11554-11555`).
pub const NYMPH: KindDefaults = KindDefaults {
    width: 18.0,
    height: 40.0,
    ai_style: 3,
    damage: 35,
    defense: 16,
    life_max: 300,
    knock_back_resist: 0.4,
    value: 20000.0,
    rarity: 2,
};

/// `NPC.TargetClosest()` (`NPC.cs:30388`, the arm's head) through the
/// shared selection (`npc_target.rs`, `NPC.cs:78605-78737`) — the single
/// session player as slot 0, the stock aggro/no-aggro/tank values (the
/// S1-D-3p convention). RNG-free (`:78605-78737` has no `Next`).
///
/// `ai_style` is `this.aiStyle` at the moment of the call: 42 on the
/// arm's own ticks, but the NEW kind's 3 after `SetDefaults(196)`
/// (`NPC.cs:11550`, run before `TargetClosest`, `:82076`/`:82081`) —
/// `SetTargetTrackingValues` keys its bottom-edge facing arm on
/// `aiStyle == 3` (`:78717-78723`).
fn target_closest(npc: &mut Npc, world: &World, player: &Player, ai_style: i32) {
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    // The `EverLastingTicker` stamp's only reader is the unported
    // target-line fade — 0 until the caller migration (S1-D-3p).
    crate::npc_target::target_closest(npc, world, &[cand], true, ai_style, 0);
}

/// `NPC.Transform(int newType, ...)` (`NPC.cs:82064-82125`) with the
/// default arguments the arm passes (`Transform(196)`: ai0..3 = 0,
/// `withReposition = true`), on the host path (`Main.netMode != 1`,
/// `:82066`). The kind/stat-table swap is `Npc::transform_to_kind`
/// (`npc.rs:9891`, the arm's caller); this applies the generic Transform
/// maths the C# runs around `SetDefaults`.
pub fn transform_to(npc: &mut Npc, world: &World, player: &Player, new: &KindDefaults) {
    // `:82068-82071` — the value-zero flag and the life share inputs.
    // `value` rides the kind table (both 195 and 196 carry 20000, so
    // `flag` is false for this pair — the `:82082-82085` reset is a
    // no-op here); `num`/`num2` are the PRE-defaults life pair.
    let num = npc.hp;
    let num2 = npc.max_hp;
    // `:82072-82075` — `withReposition`: the bottom edge is held across
    // the defaults swap (`position.Y += height` BEFORE, `-= height`
    // AFTER, `:82077-82080`). Both rows are 18x40, so the net shift is
    // zero — the maths is kept verbatim for a future unequal pair.
    let (_, old_h) = npc.size();
    npc.y += old_h;
    // `SetDefaults(newType)` (`:82076`) — the fields this module owns:
    // the hitbox (`size_override`, the King Slime convention), lifeMax,
    // the `SetDefaults` head's scale 1 / alpha 0 / netUpdate true
    // (`NPC.cs:8565`/`:8570`/`:8576`), the ai/localAI zero loops
    // (`:8604-8611`), `ClearTarget()`'s 255 + `oldTarget` latch
    // (`:8579-8580`), the frameCounter reset (`:8569`) and `frame = 0`
    // (`:17826-17831` SetDefaults tail: `frame = new Rectangle(0, 0, ...)`,
    // i.e. row 0).
    //
    // The rest of the `SetDefaults` head must run too, or the Nymph
    // inherits the Lost Girl's state: `timeLeft = activeTime`
    // (`NPC.cs:8582` — otherwise a nearly-expired despawn countdown
    // carries over), `rotation = 0f` (`:8563`), the collision latches
    // (`:8567-8568`), `dontTakeDamage = false` (`:8547`), `justHit = false`
    // (`:8546`), `lifeRegenCount = 0` (`:8516`), the debuff flag latches
    // (`:8521-8545`: `soulDrain`/`confused` are the port's stored ones —
    // the per-tick buff flags are re-derived from `buffType`), `wetCount = 0`
    // (`:8552`), `color = default` (`:8566`) and `GivenName = ""` (`:8574`).
    npc.size_override = Some((new.width, new.height));
    npc.max_hp = new.life_max;
    npc.scale = 1.0;
    npc.alpha = 0;
    npc.net_update = true;
    npc.despawn_timer = Npc::ACTIVE_TIME;
    npc.rotation = 0.0;
    npc.collide_x = false;
    npc.collide_y = false;
    npc.dont_take_damage = false;
    npc.just_hit = false;
    npc.soul_drain = false;
    npc.confused = false;
    npc.buffs.life_regen_count = 0;
    npc.wet_count = 0;
    npc.color = [0; 4];
    npc.given_name.clear();
    npc.ai = [0.0; 4];
    npc.local_ai = [0.0; 4];
    npc.target = 255;
    npc.old_target = 255;
    npc.target_rect = (0, 0, 0, 0);
    npc.frame = 0;
    // `frameCounter = 0.0` (`SetDefaults`, `NPC.cs:8569`) — the public
    // field (`npc.rs:4227`), the shared `transform_to_kind` reset.
    npc.frame_counter = 0.0;
    npc.y -= new.height;
    // `:82081` — Transform re-picks the target after the defaults. The
    // style is the NEW kind's (`SetDefaults(196)` → aiStyle 3,
    // `NPC.cs:11550`), not the arm's 42: the bottom-edge facing arm keys
    // on `aiStyle == 3` (`:78717-78723`).
    target_closest(npc, world, player, new.ai_style);
    // `:82086-82090` — the life share: INTEGER `num * lifeMax / num2`
    // (C# int multiply then truncate-toward-zero divide), floored at 1.
    npc.hp = num * npc.max_hp / num2;
    if npc.hp <= 0 {
        npc.hp = 1;
    }
    // `:82091-82094` — the ai0..3 arguments (all 0 for `Transform(196)`;
    // the SetDefaults zero loop already wrote them — kept explicit).
    npc.ai = [0.0; 4];
    // `:82095-82110` — the newType switch: 196 is NOT in the town list
    // (107/108/124/353/369/550/588/679/680/683/684), no home-tile write.
    // `:82111-82115` — the netMode==2 SendData pair: unported wire work.
    // `:82116` — TransformVisuals(195, 196): no arm matches (see the
    // module doc); the netOffset pair is a single-player no-op.
    // `:82117-82122` — town-only data + homeless/achievement: 196 is
    // not a town NPC. `:82123` altTexture: no port field.
}

/// One fixed step of the aiStyle-42 arm (`NPC.cs:30386-30416`). Returns
/// `true` on the tick `Transform(196)` fires (`:30413`) — the transform
/// maths is applied via [`transform_to`] with [`NYMPH`]; the arm's caller
/// (`npc.rs:9890-9892`) then swaps `npc.kind` via
/// `Npc::transform_to_kind(NpcKind::Nymph)`. No RNG parameter: the arm is
/// draw-free by construction (see the module doc).
pub fn lost_girl_ai(npc: &mut Npc, world: &World, player: &Player) -> bool {
    // `:30388` — TargetClosest runs EVERY tick, before the state split.
    target_closest(npc, world, player, LOST_GIRL.ai_style);
    if npc.ai[0] == 0.0 {
        // `:30391-30400` — the calm-state trigger: a picked target
        // within 200 px of the NPC's centre with a clear sight line.
        if npc.target >= 0 {
            let (w, h) = npc.size();
            // `:30393` — vector74 = position + size * 0.5f.
            let cx = npc.x + w * 0.5;
            let cy = npc.y + h * 0.5;
            // `:30394-30395` — num616 aims at the player's centre X,
            // num617 at the player's TOP edge (`position.Y`, NOT the
            // centre — the C# asymmetry is kept verbatim).
            let dx = player.x + player.width * 0.5 - cx;
            let dy = player.y - cy;
            // The C# `Collision.CanHit` target box is the LIVE instance
            // `Main.player[target].width/height` (`:30397`); the stock
            // constants are wrong for mounts (`npc_target.rs:107-108`).
            // `:30397` — `(float)Math.Sqrt(dx*dx + dy*dy) < 200f` AND
            // `Collision.CanHit(position, width, height, player.position,
            // player.width, player.height)` (`Collision.cs:381-479`,
            // the port's Manhattan walk in `projectile::can_hit`).
            if (dx * dx + dy * dy).sqrt() < 200.0
                && crate::projectile::can_hit(
                    world,
                    npc.x,
                    npc.y,
                    w,
                    h,
                    player.x,
                    player.y,
                    player.width,
                    player.height,
                )
            {
                npc.ai[0] = 1.0;
            }
        }
        // `:30402-30405` — the disturbance trigger: ANY X velocity, a
        // rising or faster-than-2 falling Y velocity, or damage taken.
        // (Runs even when the sight trigger above already fired — the
        // C# has no else; the write is idempotent.)
        if npc.vx != 0.0 || npc.vy < 0.0 || npc.vy > 2.0 || npc.hp != npc.max_hp {
            npc.ai[0] = 1.0;
        }
    } else {
        // `:30408-30414` — the count-up: 1 → 21, clamped at 21, then
        // `Transform(196)` (which zeroes ai[0] again, `:82091`).
        npc.ai[0] += 1.0;
        if npc.ai[0] >= 21.0 {
            npc.ai[0] = 21.0;
            transform_to(npc, world, player, &NYMPH);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::{UnifiedRandom, TILE_PX};

    // The kind-table rows are the wiring step; the tests ride a stand-in
    // kind with the Lost Girl's 18x40 hitbox (the Zombie row) and pin
    // the machine's own fields. `size_override` carries the cited box.
    fn girl(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((LOST_GIRL.width, LOST_GIRL.height));
        n.max_hp = LOST_GIRL.life_max;
        n.hp = n.max_hp;
        n
    }

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn player_at(x: f32, y: f32) -> Player {
        let w = air();
        let mut p = Player::spawn(&w);
        p.x = x;
        p.y = y;
        p
    }

    /// `NPC.cs:30389-30405` — the calm state holds: no player in range,
    /// zero X velocity, Y velocity inside [0, 2], full life.
    #[test]
    fn s1_d_3_s42_the_calm_state_holds_while_undisturbed() {
        let w = air();
        let p = player_at(100.0 * TILE_PX + 500.0, 40.0 * TILE_PX);
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        n.vy = 2.0; // the `> 2f` bound is strict (`:30402`)
        for _ in 0..10 {
            assert!(!lost_girl_ai(&mut n, &w, &p));
            assert_eq!(n.ai[0], 0.0);
        }
    }

    /// `NPC.cs:30393-30399` — a player within 200 px with a clear sight
    /// line flips ai[0] to 1. num617 aims at the player's TOP edge: with
    /// equal y the offset is -20 (the NPC's half-height), not 0.
    #[test]
    fn s1_d_3_s42_the_close_visible_player_triggers_the_count() {
        let w = air();
        // dx = 151, dy = -20 → sqrt(151² + 20²) ≈ 152.3 < 200.
        let p = player_at(100.0 * TILE_PX + 150.0, 40.0 * TILE_PX);
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        assert!(!lost_girl_ai(&mut n, &w, &p));
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.target, 0, "TargetClosest picked the session player");
    }

    /// `NPC.cs:30397` — the range test is STRICT `< 200f`: at exactly
    /// 200 px (dy = 0 via the player's top edge) the girl stays calm;
    /// one pixel closer triggers.
    #[test]
    fn s1_d_3_s42_the_range_bound_is_strict() {
        let w = air();
        let gx = 100.0 * TILE_PX;
        let gy = 40.0 * TILE_PX;
        // dy = player.y - (gy + 20) = 0 → player.y = gy + 20.
        // dx = player.x + 10 - (gx + 9) = 200 → player.x = gx + 199.
        let p = player_at(gx + 199.0, gy + 20.0);
        let mut n = girl(gx, gy);
        lost_girl_ai(&mut n, &w, &p);
        assert_eq!(n.ai[0], 0.0, "exactly 200 is not < 200");
        let p2 = player_at(gx + 198.0, gy + 20.0);
        let mut n2 = girl(gx, gy);
        lost_girl_ai(&mut n2, &w, &p2);
        assert_eq!(n2.ai[0], 1.0, "199 px triggers");
    }

    /// `NPC.cs:30393-30397` — the calm-state trigger reads the LIVE
    /// player hitbox (`Main.player[target].width/height`), not the stock
    /// 20x42 constants: `width * 0.5` enters `dx`, and CanHit's target
    /// box centre Y rides `height * 0.5`.
    #[test]
    fn s1_d_3_s42_the_trigger_uses_the_live_player_hitbox() {
        let w = air();
        let gx = 100.0 * TILE_PX;
        let gy = 40.0 * TILE_PX;
        // Width: a 60-wide player at gx+180 has dx = 180 + 30 - 9 = 201
        // (stock width 20 would give 181 < 200); 2 px closer hits 199.
        let mut p = player_at(gx + 180.0, gy + 20.0);
        p.width = 60.0;
        let mut n = girl(gx, gy);
        lost_girl_ai(&mut n, &w, &p);
        assert_eq!(n.ai[0], 0.0, "dx 201 with the live width 60");
        let mut p2 = player_at(gx + 178.0, gy + 20.0);
        p2.width = 60.0;
        let mut n2 = girl(gx, gy);
        lost_girl_ai(&mut n2, &w, &p2);
        assert_eq!(n2.ai[0], 1.0, "dx 199 triggers");
        // Height: CanHit computes the target box centre Y as
        // `player.y + height/2`. A solid row at tile y = 43 lies on the
        // walk only for a tall player (height 80 -> centre tile 43;
        // stock 42 -> centre tile 42, clear).
        let mut w2 = air();
        for x in 90..120 {
            let i = w2.index(x, 43);
            w2.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w2.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut tall = player_at(gx + 180.0, gy + 20.0);
        tall.height = 80.0;
        let mut n3 = girl(gx, gy);
        lost_girl_ai(&mut n3, &w2, &tall);
        assert_eq!(n3.ai[0], 0.0, "the live height drags the box onto row 43");
        let mut stock = player_at(gx + 180.0, gy + 20.0);
        stock.height = 42.0;
        let mut n4 = girl(gx, gy);
        lost_girl_ai(&mut n4, &w2, &stock);
        assert_eq!(n4.ai[0], 1.0, "stock height 42 ends on row 42, clear");
    }

    /// `NPC.cs:30397` — `Collision.CanHit` gates the trigger: a solid
    /// wall column between the two boxes blocks the sight line even
    /// inside 200 px (the Manhattan walk, `Collision.cs:381-479`).
    #[test]
    fn s1_d_3_s42_the_wall_blocks_the_sight_trigger() {
        let mut w = air();
        for y in 30..50 {
            let i = w.index(105, y);
            w.tiles[i] = tr_core::tile::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let p = player_at(100.0 * TILE_PX + 150.0, 40.0 * TILE_PX);
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        lost_girl_ai(&mut n, &w, &p);
        assert_eq!(n.ai[0], 0.0, "the wall blocks CanHit");
        // The disturbance trigger still fires through the wall.
        n.hp -= 1;
        lost_girl_ai(&mut n, &w, &p);
        assert_eq!(n.ai[0], 1.0, "damage bypasses the sight gate (:30402)");
    }

    /// `NPC.cs:30402-30405` — each disturbance term alone flips the
    /// state: vx != 0, vy < 0, vy > 2, life != lifeMax. The vy == 2
    /// boundary stays calm.
    #[test]
    fn s1_d_3_s42_every_disturbance_term_triggers() {
        let w = air();
        let p = player_at(100.0 * TILE_PX + 500.0, 40.0 * TILE_PX);
        for (vx, vy, hurt) in [(0.5, 0.0, false), (-0.5, 0.0, false), (0.0, -0.1, false), (0.0, 2.1, false), (0.0, 0.0, true)] {
            let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
            n.vx = vx;
            n.vy = vy;
            if hurt {
                n.hp -= 1;
            }
            lost_girl_ai(&mut n, &w, &p);
            assert_eq!(n.ai[0], 1.0, "vx {vx} vy {vy} hurt {hurt}");
        }
    }

    /// `NPC.cs:30408-30414` — the count climbs 1 per tick and the
    /// transform fires on the tick ai[0] reaches 21 (20 ticks after the
    /// trigger). Transform zeroes ai[0] (`:82091`).
    #[test]
    fn s1_d_3_s42_the_count_reaches_21_and_transforms() {
        let w = air();
        let p = player_at(100.0 * TILE_PX + 500.0, 40.0 * TILE_PX);
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        n.ai[0] = 1.0;
        for tick in 2..=20 {
            assert!(!lost_girl_ai(&mut n, &w, &p));
            assert_eq!(n.ai[0], tick as f32);
        }
        assert!(lost_girl_ai(&mut n, &w, &p), "the 21st tick transforms");
        assert_eq!(n.ai[0], 0.0, "Transform(196) zeroes ai (:82091)");
        assert_eq!(n.max_hp, NYMPH.life_max, "the Nymph's 300 HP row");
    }

    /// `NPC.cs:82072-82090` — the Transform maths: the bottom-edge
    /// reposition nets zero for the equal 18x40 boxes, the life share is
    /// the INTEGER `num * 300 / 250` (125 → 150), floored at 1 (1 → 1),
    /// and TargetClosest re-runs after the defaults (`:82081`).
    #[test]
    fn s1_d_3_s42_the_transform_shares_life_and_holds_the_bottom() {
        let w = air();
        let p = player_at(100.0 * TILE_PX + 500.0, 40.0 * TILE_PX);
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        let y0 = n.y;
        n.hp = 125;
        n.ai = [21.0, 3.0, 4.0, 5.0];
        // The pre-transform Lost Girl state the SetDefaults head must clear
        // (`NPC.cs:8546`/`8516`/`8526`/`8539`/`8552`/`8566`/`8574`).
        n.just_hit = true;
        n.soul_drain = true;
        n.confused = true;
        n.wet_count = 5;
        n.color = [1, 2, 3, 4];
        n.given_name = "Girl".to_string();
        n.buffs.life_regen_count = 7;
        transform_to(&mut n, &w, &p, &NYMPH);
        assert_eq!(n.y, y0, "18x40 → 18x40: the reposition nets zero");
        assert_eq!(n.hp, 150, "125 * 300 / 250 = 150 (int maths)");
        assert_eq!(n.ai, [0.0; 4]);
        assert_eq!(n.local_ai, [0.0; 4]);
        assert_eq!(n.target, 0, "the post-defaults TargetClosest (:82081)");
        assert!(n.net_update, "SetDefaults arms netUpdate (:8570)");
        assert!(!n.just_hit, "SetDefaults clears justHit (:8546)");
        assert!(!n.soul_drain && !n.confused, "debuff flag latches clear (:8526/:8539)");
        assert_eq!(n.buffs.life_regen_count, 0, "lifeRegenCount = 0 (:8516)");
        assert_eq!(n.wet_count, 0, "wetCount = 0 (:8552)");
        assert_eq!(n.color, [0; 4], "color = default (:8566)");
        assert!(n.given_name.is_empty(), "GivenName = \"\" (:8574)");
        assert_eq!(n.frame_counter, 0.0, "frameCounter = 0.0 (:8569)");
        // The floor: 1 * 300 / 250 = 1 (already >= 1); a 0-life input
        // would floor to 1 (`:82087-82090`).
        let mut n2 = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        n2.hp = 1;
        transform_to(&mut n2, &w, &p, &NYMPH);
        assert_eq!(n2.hp, 1);
    }

    /// `NPC.cs:30388` — TargetClosest runs every tick, including the
    /// counting ticks: the facing tracks the player while ai[0] climbs.
    #[test]
    fn s1_d_3_s42_the_target_tracks_while_counting() {
        let w = air();
        let mut n = girl(100.0 * TILE_PX, 40.0 * TILE_PX);
        n.ai[0] = 5.0;
        let left = player_at(100.0 * TILE_PX - 300.0, 40.0 * TILE_PX);
        lost_girl_ai(&mut n, &w, &left);
        assert_eq!(n.facing, -1, "the player is left");
        assert_eq!(n.ai[0], 6.0);
        let right = player_at(100.0 * TILE_PX + 300.0, 40.0 * TILE_PX);
        lost_girl_ai(&mut n, &w, &right);
        assert_eq!(n.facing, 1, "the facing follows on the next tick");
        assert_eq!(n.ai[0], 7.0);
    }

    /// RNG witness: the arm (`NPC.cs:30386-30416`), `TargetClosest`
    /// (`:78605-78737`) and the 195→196 `Transform` path (`:82064-82125`,
    /// no TransformVisuals arm, no rand in `SetDefaults` case 196
    /// `:11546-11559`) contain no `Main.rand.Next`. Witnessed at the real
    /// dispatch seam: 600 live `Npc::update_rng` ticks of a `LostGirl`
    /// (the `42 =>` arm, the `UpdateNPC` preamble/tails and `FindFrame`)
    /// on the caller's stream must leave the `UnifiedRandom` state
    /// untouched (it derives `PartialEq` over its whole 56-word state).
    #[test]
    fn s1_d_3_s42_the_machine_never_draws_from_the_stream() {
        let w = air();
        let mut p = player_at(100.0 * TILE_PX + 500.0, 40.0 * TILE_PX);
        let mut rng = UnifiedRandom::new(123);
        let before = rng.clone();
        let mut n = Npc::new(NpcKind::LostGirl, 100.0 * TILE_PX, 40.0 * TILE_PX, 1, 0.0);
        n.size_override = Some((LOST_GIRL.width, LOST_GIRL.height));
        n.hp = n.max_hp;
        for tick in 0..600 {
            // Hold the calm arm (the post-AI gravity tail would otherwise
            // trip the vy > 2 disturbance and the transform at tick 21).
            n.vx = 0.0;
            n.vy = 0.0;
            n.ai[0] = 0.0;
            n.hp = n.max_hp;
            n.update_rng(&w, &mut p, 1.0 / 60.0, &mut rng);
            assert_eq!(n.ai[0], 0.0, "tick {tick}: the 42 arm stayed calm");
            assert_eq!(n.kind, NpcKind::LostGirl);
        }
        assert_eq!(rng, before, "the aiStyle-42 dispatch seam consumed Main.rand");
    }

    /// The cited `SetDefaults` rows (`NPC.cs:11532-11559`) — the wiring
    /// step's kind-table pin: the pair shares the 18x40 box and the
    /// 2-gold value; the Nymph swaps aiStyle 42 → 3, 250 → 300 HP,
    /// 10 → 35 dmg, 30 → 16 def, 0.5 → 0.4 kb.
    #[test]
    fn s1_d_3_s42_the_defaults_rows_match_the_csharp_table() {
        assert_eq!((LOST_GIRL.width, LOST_GIRL.height), (18.0, 40.0));
        assert_eq!((NYMPH.width, NYMPH.height), (18.0, 40.0));
        assert_eq!(LOST_GIRL.ai_style, 42);
        assert_eq!(NYMPH.ai_style, 3);
        assert_eq!(LOST_GIRL.life_max, 250);
        assert_eq!(NYMPH.life_max, 300);
        assert_eq!(LOST_GIRL.damage, 10);
        assert_eq!(NYMPH.damage, 35);
        assert_eq!(LOST_GIRL.defense, 30);
        assert_eq!(NYMPH.defense, 16);
        assert_eq!(LOST_GIRL.knock_back_resist, 0.5);
        assert_eq!(NYMPH.knock_back_resist, 0.4);
        assert_eq!(LOST_GIRL.value, 20000.0, "Item.buyPrice(0, 2)");
        assert_eq!(NYMPH.value, 20000.0);
        assert_eq!(LOST_GIRL.rarity, 2);
        assert_eq!(NYMPH.rarity, 2);
    }
}
