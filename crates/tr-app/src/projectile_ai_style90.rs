//! W4-d9 aiStyle 90 — the MagicLantern 492 light pet (`AI()`'s inline arm
//! `Projectile.cs:32910-33038`). Census: aiStyles 82/83/84/85/88 were armed
//! on main; 90 was a gap (the id constant landed with the W4-d9 census).
//!
//! The lantern machine:
//! * `:32912-32919` — the owner-death kill (NO return — the C# keeps walking
//!   the arm on the dead slot) and the `magicLantern` keep-alive
//!   (`timeLeft = 2`).
//! * `:32920-32930` — the tileCollide flip: `!CanHit(owner)` drops it;
//!   `!SolidCollision && CanHitLine(owner)` restores it.
//! * `:32931-32932` — direction/spriteDirection pin to the owner's.
//! * `:32934-32958` — the 10-tick spelunker scan: the local-player distance
//!   gate (`screenWidth + 17*16`), the ±17-tile window, the per-cell
//!   `Next(4)` roll FIRST (the `&&` head — consumed for EVERY cell), the
//!   17-tile radius, the world bounds, the active + `IsTileSpelunkable`
//!   tile test, the dust 204 spark (skipped body, its six NewDust draws
//!   consumed).
//! * `:32959-32984` — the hover: the owner-centre offset (+40·direction,
//!   −40), the >1000 teleport (the stale vector/length keep driving the
//!   accel — the C# does not recompute), the >200 speed ramp +
//!   tileCollide drop, the near-brake (×0.25), the (vel·2 + aim)/3 blend.
//! * `:32985-33014` — the flying rotation (atan2 + 1.57, the ±3.14 wrap,
//!   the (rot·4 + target)/5 lerp) + the 4..7 frame cycle; the `return`
//!   exits `AI()` only — `Update` still runs HandleMovement
//!   (`Projectile.cs:16775` calls `AI()`, `:17015` the movement), so the
//!   dispatch runs `kill_step` after the arm either way.
//! * `:33016-33037` — the idle rotation decay (the >3.14 unwrap, the
//!   ±0.01 zero-snap, the ×0.9 decay) + the 0..3 frame cycle.
//!
//! `Main.IsTileSpelunkable` (`Main.cs:22197-22217`): the `tileSpelunker`
//! bitset (the `Main.Initialize` census `:9706-9753` + `:9937`, 49 ids)
//! plus the 185/186 frame exceptions. The words are built at compile time
//! from the census id list below, so the set holds exactly those 49 ids
//! (no hand-transcribed hex, no possible stray bit); the witness below
//! asserts every listed id.
//!
//! Documented deviations (W4-d9, code-only):
//! * the light (`:32933`) is skipped — the ProjLight seam owns lights;
//! * the scan's dust 204 body (`:32949-32953`) is a skipped visual (no dust
//!   layer), but its `Dust.NewDust` six-draw default block IS consumed, in C#
//!   order after the cell's explicit `Main.rand.Next(4)` roll (the style-81/86
//!   `new_dust_draws` shape);
//! * the scan gate's `Main.player[Main.myPlayer].Center` folds onto the
//!   owner snapshot: the port simulates only the local owner's slots
//!   single-player (`Projectile.cs:17210`'s owner gate), so owner ==
//!   myPlayer here;
//! * `Main.screenWidth` rides the pool's `set_screen_width` seam (the
//!   `set_disco` precedent), fed from `app.screen_size()` per fixed step.
//!
//! The `Player.magicLantern` flag (`Player.cs:2082`, grant `:11372`, reset
//! `:18485`) is the field this arm reads; the grant side (the light-pet
//! buff pass) is unported — the flag stays false until it lands (the
//! AI_026 slice-A pet-flag precedent).
//!
//! Code-only round (W4-d9): the witness tests below are WRITTEN NOT RUN.

#![allow(dead_code)] // wiring deferred (W4-d9, code-only mode)

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::tiledata::TileSet;
use tr_core::World;

use crate::projectile::{can_hit, can_hit_line, solid_collision, Projectile};

/// `Main.tileSpelunker` (`Main.cs:9706-9753` + `:9937`): the 49 ids in
/// source order, one row per `Main.tileSpelunker[id] = true;`.
const TILE_SPELUNKER_IDS: [u16; 49] = [
    6, 7, 8, 9, 12, 21, 467, 441, 468, 28, 107, 108, 111, 63, 64, 65, 66, 67, 68, 566, 166, 167,
    168, 169, 178, 211, 221, 222, 223, 236, 702, 37, 407, 227, 84, 83, 404, 242, 240, 246, 245,
    105, 349, 337, 531, 506, 751, 752, 639,
];

/// Builds the `TileSet` words from [`TILE_SPELUNKER_IDS`] at compile time:
/// only a listed id can set a bit, so a stray bit is impossible.
const fn spelunker_words(ids: &[u16]) -> [u64; 12] {
    let mut words = [0u64; 12];
    let mut i = 0;
    while i < ids.len() {
        let id = ids[i] as usize;
        words[id >> 6] |= 1u64 << (id & 63);
        i += 1;
    }
    words
}

static TILE_SPELUNKER_WORDS: [u64; 12] = spelunker_words(&TILE_SPELUNKER_IDS);

/// `Main.tileSpelunker` as a bitset (the `is_tile_spelunkable` lookup).
pub static TILE_SPELUNKER: TileSet = TileSet::from_words(&TILE_SPELUNKER_WORDS);

/// `Main.IsTileSpelunkable(typeCache, tileFrameX, tileFrameY)`
/// (`Main.cs:22197-22217`): the bitset, then the 185/186 frame exceptions.
pub fn is_tile_spelunkable(kind: u16, frame_x: i16, frame_y: i16) -> bool {
    if TILE_SPELUNKER.has(kind) {
        return true;
    }
    // `:22208-22211` — the 185 statue frames (frameY 18, frameX 576..=882).
    if kind == 185 && frame_y == 18 && (576..=882).contains(&frame_x) {
        return true;
    }
    // `:22212-22215` — the 186 pile frames (frameX 864..=1170).
    if kind == 186 && (864..=1170).contains(&frame_x) {
        return true;
    }
    false
}

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `Entity.Center` for the pool's slots (`pos + size/2`).
fn center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// `Dust.NewDust(new Vector2(num754 * 16, num755 * 16), 16, 16, 204, 0f, 0f,
/// 150, default, 0.3f)` (`Projectile.cs:32949`) — its six default-block draws
/// (`Dust.cs:177-180`, `:182`, `:197`) for the 16×16 box (dimensions clamped to ≥ 5,
/// `:160-169`). The dust-204 body is a skipped visual and draws nothing
/// itself: `fadeIn`, `velocity *= 0.1f` and `noLight` (`:32950-32953`) are
/// plain writes; `ChildSafety.Disabled` is true (`ChildSafety.cs:33`), so the
/// dangerous-dust re-roll is skipped; type 204 hits none of the later
/// per-type draw branches (`Dust.cs:221-259`). The pool-pressure band rolls
/// (`Dust.cs:114-152`) depend on unmodelled `Main.dust` occupancy and stay
/// with the dust layer (the style-81/86 assumption).
fn style90_lantern_spark_492(rng: &mut dyn DropRng) {
    let _ = rng.next_max(12); // `:177` position.X (`Next(16 - 4)`)
    let _ = rng.next_max(12); // `:178` position.Y (`Next(16 - 4)`)
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
}

/// The arm's `Main.player[owner]` snapshot (the `SpearOwner` seam shape):
/// the centre, the direction, the death flag and the `magicLantern`
/// keep-alive (`Player.cs:2082`). The scan gate's `Main.myPlayer` centre
/// folds onto this snapshot (single-player, the module doc).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LanternOwner {
    pub center: Vec2,
    pub direction: i32,
    pub dead: bool,
    pub magic_lantern: bool,
}

/// `AI()`'s aiStyle-90 arm (`Projectile.cs:32910-33038`). `screen_width` is
/// `Main.screenWidth` (the pool's `set_screen_width` seam), `rng` the
/// `UpdateProjectiles` stream.
pub(crate) fn ai_magic_lantern(
    p: &mut Projectile,
    world: &World,
    owner: LanternOwner,
    screen_width: i32,
    rng: &mut dyn DropRng,
) {
    // `:32912-32915` — the owner-death kill. NO return: the C# keeps
    // walking the arm on the dead slot (the writes are harmless).
    if owner.dead {
        kill(p);
    }
    // `:32916-32919` — the magicLantern keep-alive.
    if owner.magic_lantern {
        p.time_left = 2;
    }
    // `:32920-32930` — the tileCollide flip against the owner's 1x1 centre.
    if p.tile_collide {
        if !can_hit(
            world, p.pos.x, p.pos.y, p.w, p.h, owner.center.x, owner.center.y, 1.0, 1.0,
        ) {
            p.tile_collide = false;
        } else if !solid_collision(world, p.pos, p.w, p.h)
            && can_hit_line(
                world, p.pos.x, p.pos.y, p.w, p.h, owner.center.x, owner.center.y, 1.0, 1.0,
            )
        {
            p.tile_collide = true;
        }
    }
    // `:32931-32932` — the direction pin.
    p.direction = owner.direction;
    p.sprite_direction = p.direction;
    // `:32933` — the light (skipped: the ProjLight seam owns lights).
    // `:32934-32958` — the 10-tick spelunker scan.
    p.local_ai[0] += 1.0;
    if p.local_ai[0] >= 10.0 {
        p.local_ai[0] = 0.0;
        let num751 = 17;
        let c = center(p);
        // `:32939` — the local-player distance gate (the owner snapshot
        // stands in for Main.myPlayer, the module doc).
        if (c - owner.center).length() < (screen_width + num751 * 16) as f32 {
            let num752 = c.x as i32 / 16;
            let num753 = c.y as i32 / 16;
            for num754 in (num752 - num751)..=(num752 + num751) {
                for num755 in (num753 - num751)..=(num753 + num751) {
                    // `:32947` — the Next(4) roll is the && HEAD: consumed
                    // for EVERY cell, before the radius/bounds/tile tests.
                    let roll = rng.next_range(0, 4);
                    let radius =
                        Vec2::new((num752 - num754) as f32, (num753 - num755) as f32).length();
                    if roll == 0
                        && radius < num751 as f32
                        && num754 > 0
                        && num754 < world.width - 1
                        && num755 > 0
                        && num755 < world.height - 1
                    {
                        if let Some(t) = world.tile(num754, num755) {
                            if t.active() && is_tile_spelunkable(t.kind, t.frame_x, t.frame_y) {
                                // `:32949-32953` — the dust 204 spark. The
                                // body is a skipped visual; the six NewDust
                                // draws ride the stream after the cell roll.
                                style90_lantern_spark_492(rng);
                            }
                        }
                    }
                }
            }
        }
    }
    // `:32959-32966` — the hover offset + the >1000 teleport. The C# keeps
    // the STALE vector/length driving the accel below (no recompute).
    let mut vector103 = owner.center - center(p);
    vector103.x += 40.0 * p.direction as f32;
    vector103.y -= 40.0;
    let num757 = vector103.length();
    if num757 > 1000.0 {
        // `base.Center = owner.Center` — the top-left re-centres.
        p.pos = owner.center - Vec2::new(p.w * 0.5, p.h * 0.5);
    }
    // `:32967-32983` — the speed ramp / near-brake / aim scale.
    let num758 = 3.0f32;
    let mut num759 = 4.0f32;
    if num757 > 200.0 {
        num759 += (num757 - 200.0) * 0.1;
        p.tile_collide = false;
    }
    if num757 < num759 {
        p.vel *= 0.25;
        num759 = num757;
    }
    if vector103.x != 0.0 || vector103.y != 0.0 {
        vector103 = vector103.normalize();
        vector103 *= num759;
    }
    // `:32984` — the (vel·(3−1) + aim)/3 blend.
    p.vel = (p.vel * (num758 - 1.0) + vector103) / num758;
    // `:32985-33014` — the flying rotation + frame cycle. The C# literals
    // are the truncated 1.57/3.14/6.28 floats, NOT PI/TAU.
    if p.vel.length() > 6.0 {
        let num760 = p.vel.y.atan2(p.vel.x) + 1.57;
        if (p.rot - num760).abs() >= 3.14 {
            if num760 < p.rot {
                p.rot -= 6.28;
            } else {
                p.rot += 6.28;
            }
        }
        p.rot = (p.rot * 4.0 + num760) / 5.0;
        p.frame_counter += 1;
        if p.frame_counter > 4 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame > 7 {
                p.frame = 4;
            }
        }
        if p.frame < 4 {
            p.frame = 7;
        }
        // `:33014`'s return exits AI() only — Update still moves the slot
        // (the dispatch runs kill_step after the arm either way).
        return;
    }
    // `:33016-33027` — the idle rotation decay. C# compares
    // `(double)rotation` against the double literals 3.14 / ±0.01, so the
    // f32 rotation is widened for the gates (3.14f32 > 3.14 fires the
    // unwrap; 0.01f32 < 0.01 and -0.01f32 > -0.01 snap).
    if (p.rot as f64) > 3.14 {
        p.rot -= 6.28;
    }
    if (p.rot as f64) > -0.01 && (p.rot as f64) < 0.01 {
        p.rot = 0.0;
    } else {
        p.rot *= 0.9;
    }
    // `:33028-33037` — the idle frame cycle.
    p.frame_counter += 1;
    if p.frame_counter > 6 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame > 3 {
            p.frame = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::{proj_data, MAGIC_LANTERN};
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::TILE_PX;

    struct Recorder {
        draws: Vec<(i32, i32)>,
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            1 // never 0 — the dust gate stays shut, the draws still count
        }
        fn next_float(&mut self) -> f32 {
            0.5
        }
    }

    fn proj() -> Projectile {
        let d = proj_data(MAGIC_LANTERN).expect("the 492 row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = MAGIC_LANTERN;
        p.owner = 0;
        p.friendly = true;
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::ZERO;
        p.w = d.w;
        p.h = d.h;
        p.damage = 0;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.tile_collide = d.tile_collide;
        p.net_important = d.net_important;
        p
    }

    fn owner_at(x: f32, y: f32) -> LanternOwner {
        LanternOwner { center: Vec2::new(x, y), direction: 1, dead: false, magic_lantern: false }
    }

    fn empty_world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// The row matches `SetDefaults` verbatim (`Projectile.cs:5683-5692`).
    #[test]
    fn w4_d9_the_lantern_row_matches_set_defaults() {
        let d = proj_data(MAGIC_LANTERN).unwrap();
        assert_eq!((d.w, d.h), (18.0, 32.0));
        assert_eq!(d.ai_style, 90);
        assert_eq!(d.penetrate, -1);
        assert_eq!(d.time_left, 3600 * 5, "the timeLeft *= 5 (:5691)");
        assert!(d.net_important);
        assert!(d.tile_collide, "the stock tileCollide true (:790) stands");
    }

    /// The hand-transcribed bitset carries every census id, and the
    /// 185/186 frame exceptions match `Main.cs:22208-22215`.
    #[test]
    fn w4_d9_the_spelunker_set_and_frame_exceptions() {
        for id in [
            6, 7, 8, 9, 12, 21, 467, 441, 468, 28, 107, 108, 111, 63, 64, 65, 66, 67, 68,
            566, 166, 167, 168, 169, 178, 211, 221, 222, 223, 236, 702, 37, 407, 227, 84,
            83, 404, 242, 240, 246, 245, 105, 349, 337, 531, 506, 751, 752, 639,
        ] {
            assert!(is_tile_spelunkable(id, 0, 0), "the census id {id}");
        }
        for id in [0, 1, 2, 185, 186, 753] {
            assert!(!is_tile_spelunkable(id, 0, 0), "the non-member {id}");
        }
        // The 185 statue frames: frameY 18, frameX 576..=882.
        assert!(is_tile_spelunkable(185, 576, 18));
        assert!(is_tile_spelunkable(185, 882, 18));
        assert!(!is_tile_spelunkable(185, 574, 18));
        assert!(!is_tile_spelunkable(185, 884, 18));
        assert!(!is_tile_spelunkable(185, 600, 0));
        // The 186 pile frames: frameX 864..=1170 (any frameY).
        assert!(is_tile_spelunkable(186, 864, 0));
        assert!(is_tile_spelunkable(186, 1170, 36));
        assert!(!is_tile_spelunkable(186, 862, 0));
        assert!(!is_tile_spelunkable(186, 1172, 0));
    }

    /// The owner-death kill (`:32912-32915`).
    #[test]
    fn w4_d9_the_lantern_dies_with_its_owner() {
        let mut p = proj();
        let w = empty_world();
        let mut o = owner_at(p.pos.x + 9.0, p.pos.y + 16.0);
        o.dead = true;
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert!(!p.active, "the dead owner kills the lantern");
    }

    /// The magicLantern keep-alive pins timeLeft = 2 (`:32916-32919`).
    #[test]
    fn w4_d9_the_lantern_keep_alive_pins_time_left() {
        let mut p = proj();
        let w = empty_world();
        let mut o = owner_at(p.pos.x + 9.0, p.pos.y + 16.0);
        o.magic_lantern = true;
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.time_left, 2);
        assert!(p.active);
    }

    /// The >1000 teleport re-centres on the owner (`:32963-32966`) and the
    /// >200 ramp drops tileCollide (`:32969-32973`).
    #[test]
    fn w4_d9_the_lantern_teleports_when_far() {
        let mut p = proj();
        let w = empty_world();
        let o = owner_at(p.pos.x + 9.0 + 2000.0, p.pos.y + 16.0);
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(
            p.pos,
            o.center - Vec2::new(9.0, 16.0),
            "the Centre pin re-centres the top-left"
        );
        assert!(!p.tile_collide, "the >200 ramp drops tileCollide");
    }

    /// The 10-tick scan consumes one Next(4) per cell of the ±17 window
    /// (35×35 = 1225 draws), in row-major order (`:32943-32947`).
    #[test]
    fn w4_d9_the_lantern_scan_consumes_every_cell_roll() {
        let mut p = proj();
        // Centre on tile (32, 32): the whole ±17 window is in bounds.
        p.pos = Vec2::new(32.0 * TILE_PX - 9.0, 32.0 * TILE_PX - 16.0);
        p.local_ai[0] = 9.0; // the next tick is the scan tick
        let w = empty_world();
        let o = owner_at(32.0 * TILE_PX, 32.0 * TILE_PX);
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.local_ai[0], 0.0, "the counter resets");
        assert_eq!(rng.draws.len(), 35 * 35, "one roll per window cell");
        assert!(rng.draws.iter().all(|&d| d == (0, 4)), "every draw is Next(4)");
    }

    /// A qualifying cell's dust 204 then consumes its six `Dust.NewDust`
    /// default-block draws (`Projectile.cs:32949`; `Dust.cs:177-180`, `:182`, `:197`)
    /// for the 16×16 box — `Next(16-4)` twice, the `Next(-20, 21)` velocity
    /// pair, `Next(3)`, then the scale `Next(-20, 21)`. The block is emitted
    /// immediately after that cell's `Next(4)`, so it sits MID-STREAM in the
    /// 35×35 roll sequence (the scan keeps rolling the remaining cells).
    #[test]
    fn w4_d9_the_lantern_spark_consumes_new_dust_draws() {
        struct Zeroing {
            draws: Vec<(i32, i32)>,
        }
        impl DropRng for Zeroing {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.draws.push((min, max));
                0 // every cell roll opens the dust gate
            }
            fn next_float(&mut self) -> f32 {
                0.5
            }
        }

        let mut p = proj();
        p.pos = Vec2::new(32.0 * TILE_PX - 9.0, 32.0 * TILE_PX - 16.0);
        p.local_ai[0] = 9.0; // the next tick is the scan tick
        let mut w = empty_world();
        // The only spelunkable tile in the window: the lantern's centre cell.
        let i = w.index(32, 32);
        w.tiles[i] = Tile { kind: 6, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let o = owner_at(32.0 * TILE_PX, 32.0 * TILE_PX);
        let mut rng = Zeroing { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(rng.draws.len(), 35 * 35 + 6, "the cell rolls + one spark");
        // The spark's six draws land MID-STREAM, not after the last cell: the
        // centre cell (32, 32) has the 0-based roll index
        // (32-15)*35 + (32-15) = 612 (row-major, x outer), so its NewDust
        // block occupies 613..619 and the remaining 612 cell rolls follow it.
        assert_eq!(
            &rng.draws[613..619],
            &[(0, 12), (0, 12), (-20, 21), (-20, 21), (0, 3), (-20, 21)],
            "the NewDust block for Width/Height 16"
        );
    }

    /// The tileCollide flip: a solid wall between the lantern and the
    /// owner fails CanHit (`:32922-32925`); open air keeps it true
    /// (`:32926-32929`).
    #[test]
    fn w4_d9_the_lantern_tile_collide_flips_on_the_wall() {
        let mut w = empty_world();
        // A full solid column at x = 20 (the can_hit walk clamps to
        // height − 40 = 24, so 0..24 seals it).
        for y in 0..24 {
            let i = w.index(20, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = proj();
        p.pos = Vec2::new(280.0 - 9.0, 160.0 - 16.0); // centre (280, 160)
        let o = owner_at(380.0, 160.0); // 100 px away, across the wall
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert!(!p.tile_collide, "the wall fails CanHit");

        let mut p2 = proj();
        p2.pos = Vec2::new(280.0 - 9.0, 160.0 - 16.0);
        let w2 = empty_world();
        let mut rng2 = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p2, &w2, o, 1280, &mut rng2);
        assert!(p2.tile_collide, "open air keeps tileCollide");
    }

    /// The idle rotation decay: the ±0.01 zero-snap and the ×0.9 decay
    /// (`:33016-33027`), plus the 0..3 frame cycle (`:33028-33037`).
    #[test]
    fn w4_d9_the_lantern_idle_rotation_and_frames() {
        let mut p = proj();
        let w = empty_world();
        // The owner exactly at the hover point: vector103 = (40, -40)
        // minus itself → zero aim, the near-brake keeps the speed under 6.
        let c = center(&p);
        let o = owner_at(c.x - 40.0, c.y + 40.0);
        p.rot = 0.005;
        let mut rng = Recorder { draws: Vec::new() };
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.rot, 0.0, "the ±0.01 snap");
        p.rot = 1.0;
        p.frame_counter = 0; // isolate the 7-tick cycle from the snap call
        for _ in 0..7 {
            ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        }
        assert!((p.rot - 1.0 * 0.9f32.powi(7)).abs() < 1e-6, "the ×0.9 decay");
        assert_eq!(p.frame, 1, "the 7th idle tick rolls the frame");
        assert_eq!(p.frame_counter, 0);
    }

    /// c1984 — `Projectile.cs:33016`/`:33020`: the idle gates compare
    /// `(double)rotation` against the double literals 3.14 / ±0.01, so the
    /// exact f32 boundary values fire the unwrap and the zero-snap.
    #[test]
    fn c1984_the_lantern_idle_double_gates_fire_at_f32_boundaries() {
        let mut p = proj();
        let w = empty_world();
        let c = center(&p);
        let o = owner_at(c.x - 40.0, c.y + 40.0);
        let mut rng = Recorder { draws: Vec::new() };
        // 3.14f32 > 3.14 (double): unwrap, then decay (not in ±0.01).
        p.rot = 3.14f32;
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.rot, (3.14f32 - 6.28f32) * 0.9f32, "the f32 3.14 unwraps");
        // 0.01f32 < 0.01 (double): the zero-snap fires.
        p.rot = 0.01f32;
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.rot, 0.0, "the f32 0.01 snaps");
        // -0.01f32 > -0.01 (double): the zero-snap fires.
        p.rot = -0.01f32;
        ai_magic_lantern(&mut p, &w, o, 1280, &mut rng);
        assert_eq!(p.rot, 0.0, "the f32 -0.01 snaps");
    }
}
