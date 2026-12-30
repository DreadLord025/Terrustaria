//! W4-d13 — `AI()`'s `else if (this.aiStyle == 127)` arm
//! (`Projectile.cs:36603-36690`): the sandnado column — the Sand Elemental's
//! friendly Sandnado (656, `ProjectileID.SandnadoFriendly`,
//! `ProjectileID.cs:1764`) and the hostile Sandnado (657,
//! `ProjectileID.SandnadoHostile`, `:1766`). The `SetDefaults` rows are
//! `:7090-7102` (656: friendly, magic, the LOCAL immunity pair 8,
//! timeLeft 1200) and `:7103-7112` (657: hostile, no pair, timeLeft 1200).
//! Both: 10x10, tileCollide false, penetrate -1.
//!
//! **RNG census (by construction).** The ONLY arm-level draw is the tail
//! dust's (`:36669-36689`, one iteration): `NextFloat` (`:36673`, the lerp
//! amount), `NextFloat` (`:36674`, the X lerp), then — only when
//! `vector160.X > -1.2` — `NextFloat` (`:36686`, the velocity X), then
//! `NextFloat` (`:36688`, the velocity Y). The `Dust.NewDust` internal rolls
//! belong to the dust pool and are SKIPPED (the S1-D-4b-7 precedent); the
//! dust body is skipped (no dust layer). The tail runs only while
//! `ai[0] < num956 - 120` (`:36665`'s early return).
//!
//! Deviations (the standing pool precedents, ANALYSIS): the
//! `SoundID.Item82` cue (`:36613`) rides `wants_sound`; the
//! `Collision.ExpandVertically` probe is a local verbatim port (the
//! `tr-core/stray.rs` copy is private); the `Collision.CanHitLine` sight
//! tests ride the pool's `can_hit_line`; `player.Top` folds to the body's
//! top-centre (no mount offsets, the `mounted_top` precedent). The 656's
//! `localAI[0]++` on-hit counter is `Damage_PVE_Inner`'s type-656 arm
//! (`Projectile.cs:14173-14176`) — wired in the damage walk, NOT here.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::player::Player;
use crate::projectile::{SANDNADO_FRIENDLY, SANDNADO_HOSTILE, Projectile, can_hit_line};

/// `MathHelper.Lerp(value1, value2, amount)` (XNA): `value1 + (value2 -
/// value1) * amount` — NOT `Utils.GetLerpValue` (the port's
/// `get_lerp_value` is the inverse ramp).
fn math_helper_lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// XNA `Vector2.Lerp(a, b, t)` = `a + (b - a) * t` per component (not
/// glam's `a * (1 - t) + b * t`, which can differ by 1 ULP).
fn xna_vec2_lerp(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    Vec2::new(math_helper_lerp(a.x, b.x, t), math_helper_lerp(a.y, b.y, t))
}

/// `Kill()` (`Projectile.cs:71767-71785`) — the sibling-module deactivation
/// (the `projectile_ai_spear` precedent; `Projectile::kill` is private).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `WorldGen.SolidTile3(int, int)` (`WorldGen.cs:71226-71246`): the LOOSEST
/// solid test — `nactive() && tileSolid[type] && !tileSolidTop[type]`, no
/// slope/half-brick term (the `tr-core/stray.rs` copy, verbatim).
fn solid_tile3(world: &World, x: i32, y: i32) -> bool {
    if x < 1 || x >= world.width - 1 || y < 1 || y >= world.height - 1 {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && !t.inactive()
        && tr_core::tiledata::TILE_SOLID.has(t.kind)
        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
}

/// `Collision.ExpandVertically` (`Collision.cs:4403-4451`): expand the
/// column up/down from `(start_x, start_y)` until a `SolidTile3` cell or a
/// bound. Returns `(topY, bottomY)` — both INCLUSIVE of the blocking cell
/// (the caller does `topY++`/`bottomY--` for the free span). The
/// `InWorld(x, y, 10)` gate (`:4407`) returns the unchanged start pair.
/// The `tr-core/stray.rs` copy is private; this local mirror keeps the
/// guards verbatim.
fn expand_vertically(
    world: &World,
    start_x: i32,
    start_y: i32,
    max_expand_up: i32,
    max_expand_down: i32,
) -> (i32, i32) {
    let mut top_y = start_y;
    let mut bottom_y = start_y;
    if start_x < 10
        || start_x >= world.width - 10
        || start_y < 10
        || start_y >= world.height - 10
    {
        return (top_y, bottom_y);
    }
    for _ in 0..max_expand_up {
        if top_y < 10 || world.tile(start_x, top_y).is_none() {
            break;
        }
        if solid_tile3(world, start_x, top_y) {
            break;
        }
        top_y -= 1;
    }
    for _ in 0..max_expand_down {
        if bottom_y >= world.height - 10 || world.tile(start_x, bottom_y).is_none() {
            break;
        }
        if solid_tile3(world, start_x, bottom_y) {
            break;
        }
        bottom_y += 1;
    }
    (top_y, bottom_y)
}

impl Projectile {
    /// `AI()`'s aiStyle-127 arm (`Projectile.cs:36603-36690`). `player` is
    /// the owner link (the 656's sight test reads `Main.player[owner]`);
    /// `local_owner` gates that test (`owner == Main.myPlayer`). The
    /// movement is the dispatch's free integrate (`tileCollide = false`,
    /// `UpdatePosition` generic `position += velocity` `:20466`); the arm sets the box + Centre itself.
    pub(crate) fn ai_sandnado_dust(
        &mut self,
        world: &World,
        player: Option<&Player>,
        rng: &mut dyn DropRng,
        local_owner: u8,
        dust: &mut tr_core::particles::DustPool,
        dust_ctx: &tr_core::particles::SpawnCtx,
    ) {
        // `:36605-36609` — the life cap: 900, the hostile 657's 300.
        let num956 = if self.kind == SANDNADO_HOSTILE { 300.0f32 } else { 900.0 };
        // `:36610-36614` — the one-shot Item82 cue at the Centre.
        if self.sound_delay == 0 {
            self.sound_delay = -1;
            let (cx, cy) = self.center();
            self.wants_sound = Some((2, 82, cx, cy, 0.0, 1.0));
        }
        // `:36615-36619` — the age tick + the cap kill.
        self.ai[0] += 1.0;
        if self.ai[0] >= num956 {
            kill(self);
        }
        // `:36620-36629` — the friendly 656's 30-hit fade: damage 0 and the
        // age jumps into the last-120 window (the modulo keeps the phase).
        if self.kind == SANDNADO_FRIENDLY && self.local_ai[0] >= 30.0 {
            self.damage = 0;
            if self.ai[0] < num956 - 120.0 {
                let num957 = self.ai[0] % 60.0;
                self.ai[0] = num956 - 120.0 + num957;
                self.net_update = true;
            }
        }
        // `:36630-36643` — the column box from the vertical expand.
        let num958 = 15.0f32;
        let num959 = 15.0f32;
        let center = Vec2::new(self.pos.x + self.w * 0.5, self.pos.y + self.h * 0.5);
        // `base.Center.ToTileCoordinates()` (`Projectile.cs:36632`; `Utils.cs:1891-1894`):
        // `(int)X >> 4` — the arithmetic shift floors negatives (NOT `/ 16`,
        // which truncates toward zero and maps `(-16,0)` to tile 0 instead of -1).
        let point8_x = (center.x as i32) >> 4;
        let point8_y = (center.y as i32) >> 4;
        let (mut top_y, mut bottom_y) =
            expand_vertically(world, point8_x, point8_y, num958 as i32, num959 as i32);
        top_y += 1;
        bottom_y -= 1;
        let value11 = Vec2::new(point8_x as f32, top_y as f32) * 16.0 + Vec2::splat(8.0);
        let value12 = Vec2::new(point8_x as f32, bottom_y as f32) * 16.0 + Vec2::splat(8.0);
        let vector158 = xna_vec2_lerp(value11, value12, 0.5);
        let mut vector159 = Vec2::new(0.0, value12.y - value11.y);
        vector159.x = vector159.y * 0.2;
        self.w = (vector159.x * 0.65) as i32 as f32;
        self.h = vector159.y as i32 as f32;
        self.pos = vector158 - Vec2::new(self.w * 0.5, self.h * 0.5);
        // `:36644-36664` — the friendly 656's owner sight test: if NO point
        // along the column sees the owner's Centre or Top, jump the age into
        // the last-120 window.
        if self.kind == SANDNADO_FRIENDLY && self.owner == local_owner {
            if let Some(pl) = player {
                let (pcx, pcy) = pl.center();
                let center20 = Vec2::new(pcx, pcy);
                // `player.Top` — the body's top-centre (no mount offsets).
                let top = Vec2::new(pl.x + pl.width * 0.5, pl.y);
                let mut flag71 = false;
                // `:36649` — the f32 accumulation loop (0 → 1 by 0.05).
                let mut num960 = 0.0f32;
                while num960 < 1.0 {
                    let position = xna_vec2_lerp(value11, value12, num960);
                    if can_hit_line(world, position.x, position.y, 0.0, 0.0, center20.x, center20.y, 0.0, 0.0)
                        || can_hit_line(world, position.x, position.y, 0.0, 0.0, top.x, top.y, 0.0, 0.0)
                    {
                        flag71 = true;
                        break;
                    }
                    num960 += 0.05;
                }
                if !flag71 && self.ai[0] < num956 - 120.0 {
                    let num961 = self.ai[0] % 60.0;
                    self.ai[0] = num956 - 120.0 + num961;
                    self.net_update = true;
                }
            }
        }
        // `:36665-36668` — the tail dust only runs in the active window.
        if !(self.ai[0] < num956 - 120.0) {
            return;
        }
        // `:36669-36689` — the single tail dust re-armed on the live pool
        // (F8-1): the emitters own the amount-first / conditional-X /
        // unconditional-Y draw order.
        crate::proj_trail_dust::trail_656(vector158, vector159, rng, dust, dust_ctx, world);
    }

    /// Dust-free test wrapper (the pre-wiring 4-arg signature).
    #[cfg(test)]
    pub(crate) fn ai_sandnado(
        &mut self,
        world: &World,
        player: Option<&Player>,
        rng: &mut dyn DropRng,
        local_owner: u8,
    ) {
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(world.width as f32 * 16.0, world.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        };
        self.ai_sandnado_dust(world, player, rng, local_owner, &mut dust, &ctx);
    }
}

#[cfg(test)]
mod w4_d13_style127_tests {
    use super::*;
    use crate::projectile::proj_data;

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn nado(kind: u16, pos: Vec2) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.w = 10.0;
        p.h = 10.0;
        p.pos = pos;
        p.tile_collide = false;
        p
    }

    struct CensusRng {
        ranges: Vec<(i32, i32)>,
        floats: usize,
    }

    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.0
        }
    }

    /// The two rows' `SetDefaults` slice (`Projectile.cs:7090-7112`).
    #[test]
    fn w4_d13_the_two_rows_carry_the_csharp_set_defaults() {
        for kind in [SANDNADO_FRIENDLY, SANDNADO_HOSTILE] {
            let d = proj_data(kind).unwrap_or_else(|| panic!("kind {kind} rowed"));
            assert_eq!((d.w, d.h), (10.0, 10.0), "kind {kind}");
            assert_eq!(d.ai_style, 127, "kind {kind}");
            assert_eq!(d.penetrate, -1, "kind {kind}");
            assert_eq!(d.time_left, 1200, "kind {kind}");
            assert!(!d.tile_collide, "kind {kind}");
        }
        let f = proj_data(SANDNADO_FRIENDLY).unwrap();
        assert!(f.uses_local_immunity, "the 656's local pair");
        assert_eq!(f.local_hit_cooldown, 8, "`:7100`");
        assert!(f.magic, "`:7096`");
        let h = proj_data(SANDNADO_HOSTILE).unwrap();
        assert!(!h.uses_local_immunity, "the 657 has no pair");
    }

    /// `:36610-36619` — the one-shot Item82 cue and the age tick; the cap
    /// kill at the life boundary.
    #[test]
    fn w4_d13_the_cue_latches_and_the_age_ticks() {
        let w = world();
        let mut p = nado(SANDNADO_HOSTILE, Vec2::new(300.0, 300.0));
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        p.ai_sandnado(&w, None, &mut rng, 0);
        assert_eq!(p.sound_delay, -1, "the latch");
        assert_eq!(p.wants_sound.map(|r| (r.0, r.1)), Some((2, 82)));
        assert_eq!(p.ai[0], 1.0, "the age tick");
        // The cap kill: ai[0] at 299 → 300 >= 300.
        p.ai[0] = 299.0;
        p.sound_delay = -1;
        p.ai_sandnado(&w, None, &mut rng, 0);
        assert!(!p.active, "the 657's 300 cap");
    }

    /// `:36620-36629` — the friendly 656's 30-hit fade: damage 0 and the
    /// age jumps into the last-120 window with the modulo phase.
    #[test]
    fn w4_d13_the_656_fade_jumps_the_age() {
        let w = world();
        let mut p = nado(SANDNADO_FRIENDLY, Vec2::new(300.0, 300.0));
        p.damage = 40;
        p.local_ai[0] = 30.0;
        p.ai[0] = 99.0; // ++ → 100; 100 % 60 = 40; 900-120+40 = 820
        p.sound_delay = -1;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        p.ai_sandnado(&w, None, &mut rng, 0);
        assert_eq!(p.damage, 0, "the fade zeroes damage");
        assert_eq!(p.ai[0], 820.0, "the modulo age jump");
        assert!(p.net_update);
        // 820 >= 780 (900-120): the tail dust does NOT run.
        assert_eq!(rng.floats, 0, "no tail draws past the window");
    }

    /// `:36669-36689` — the tail dust census in the active window: the two
    /// lerp NextFloats, then the conditional velocity X (amount3 = 0 →
    /// vector160.X = -0.22 > -1.2, so it draws) and the velocity Y.
    #[test]
    fn w4_d13_the_tail_dust_draws_four_floats() {
        let w = world();
        let mut p = nado(SANDNADO_HOSTILE, Vec2::new(300.0, 300.0));
        p.ai[0] = 0.0; // ++ → 1 < 180 (300-120): the tail runs
        p.sound_delay = -1;
        let mut rng = CensusRng { ranges: Vec::new(), floats: 0 };
        p.ai_sandnado(&w, None, &mut rng, 0);
        // amount3 = 0 → X = lerp(0.1,1,0)=0.1 × lerp(2.2,0.6,0)=2.2 × -1
        // = -0.22 > -1.2 → the velocity-X draw fires. 4 floats total.
        assert_eq!(rng.floats, 4, "the two lerps + velocity X + velocity Y");
        // F8-1: the type-269 dust now spawns on the live pool, so its
        // `Dust.NewDust` internals ride the same stream (6 range draws) plus
        // the type-269 per-type tweak's `Next(-10, 6)` (7 total).
        assert_eq!(rng.ranges.len(), 7, "the pool internals + the 269 tweak");
    }

    /// C0905 — `Vector2.Lerp` is `a + (b - a) * t` (XNA), not glam's
    /// `a * (1 - t) + b * t` (1 ULP off for `t = 0.01`).
    #[test]
    fn a5_c0905_vec2_lerp_uses_xna_rounding() {
        let a = Vec2::new(-2.0, -2.0);
        let b = Vec2::new(-1.9, -1.9);
        let l = xna_vec2_lerp(a, b, 0.01);
        assert_eq!(l.x.to_bits(), 0xbfff_df3b);
        assert_eq!(l.y.to_bits(), 0xbfff_df3b);
        let glam = a * (1.0 - 0.01) + b * 0.01;
        assert_ne!(glam.x.to_bits(), l.x.to_bits(), "XNA order != glam lerp");
    }
}
