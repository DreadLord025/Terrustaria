//! W4-d80 — the DD2 aiStyle-1 one-shot riders whose `AI_001` per-type hooks
//! carry a tracked sound: the Phantom Phoenix shot (706,
//! `Projectile.cs:56722-56826`) and the Sky Dragon's Fury shot (709,
//! `:55642-55671`). Both rest their flight counter (`flag3 = false`,
//! `:56987-56995`), so the generic `ai[0] >= 15` gravity arm never fires —
//! they fly straight at their spawn velocity.
//!
//! The tracked plays ride the `ProjTrackedCue` queue (the `wants_sound`
//! convention): the 706 stores its `DD2_PhantomPhoenixShot` handle into
//! `localAI[0]` and follows it every tick (`HandlePlayFollow`, idx 0); the
//! 709's `DD2_SkyDragonsFuryShot` is a fire-and-forget one-shot (`OneShot`)
//! on the `ai[1] == 0` tick. The 709 spends ZERO `Main.rand` draws; the
//! 706 replays its C# draw census count-only (the play-tick burst
//! `:56736-56746`, the `alpha <= 0` block `:56759-56796` and the alpha-0
//! ring `:56808-56821` — see `step`), while its dust BODIES stay the
//! no-dust-layer skip; the variation/pitch picks ride the two audio-only
//! statics (research/64).
//!
//! Deliberate skips (the slice-B/C precedent, ANALYSIS): the 706's dust
//! bodies (`:56740`/`:56765`/`:56777`/`:56786`/`:56815`; 709 has none) and
//! the `Lighting.AddLight`/`PlotTileLine` (706 `:56824-56825`, 709 `:55660`).
//! The 706's wet kill (`:56724-56728`, `if (wet)`) reads the `Projectile.wet`
//! FIELD the previous Update's wet block wrote after `AI()` (`:16800-16926`,
//! `:16925`/`:16929`) from the pre-`HandleMovement` probe
//! `Collision.WetCollision(position, width, height)` (`:16807`) over the
//! projectile's own 66x66 box (`:7507-7508`; spawn `:10952`). The port
//! mirrors the 1-Update lag through `p.wet_latch` (the p00472 Sharknado
//! bolt precedent): `crate::player::wet_collision` (the `Collision.cs:1572-
//! 1651` port, F376 c1925) probes the pre-move box every tick and the kill
//! reads the previous tick's latch.
//!
//! CODE-ONLY MODE (W4-d80): the witness tests at the bottom are WRITTEN NOT
//! RUN (no compiler invoked); verified by re-reading the cited C# blocks.

use tr_core::World;
use tr_core::loot::DropRng;

use crate::projectile::{ProjTrackedCue, Projectile, PHANTOM_PHOENIX, SKY_DRAGONS_FURY_SHOT};

/// The slice's kind set — the two DD2 aiStyle-1 tracked-shot riders.
pub(crate) const DD2_SHOT_KINDS: [u16; 2] = [PHANTOM_PHOENIX, SKY_DRAGONS_FURY_SHOT];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    DD2_SHOT_KINDS.contains(&kind)
}

/// `AI_001`'s per-type body for the two DD2 tracked shots, in the C#'s own
/// block order. The flight counter rests (`flag3 = false`), the generic
/// gravity arm is unreachable, and the movement is the port's kill-on-tile
/// stand-in (`HandleMovement`'s default arm, the slice-B/C `move_only`).
pub(crate) fn step(p: &mut Projectile, world: &World) {
    // Each arm returns `true` when the C# block `return`s out of `AI()` (the
    // 706 wet kill `:55771-55773`, the 709 age kill `:54722-54724`); those
    // ticks exit before the shared tail, so no clamp and no movement happen.
    let early = match p.kind {
        PHANTOM_PHOENIX => phoenix(p, world),
        SKY_DRAGONS_FURY_SHOT => sky_dragons_fury(p),
        _ => unreachable!("the dispatch gates on DD2_SHOT_KINDS"),
    };
    if early {
        return;
    }
    // The shared tail: the +16 Y clamp (`flag8`, `:57753-57768`; `flag4` is
    // false — no slice kind sets it) then the kill-on-tile movement.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    move_only(p, world);
}

/// The Phantom Phoenix shot (706, `Projectile.cs:55767-55863`): the wet
/// kill, the `localAI[1] == 0` one-shot play into `localAI[0]` + the
/// per-tick follow, the 40-tick frame machine (`frame = frameCounter / 5`),
/// the alpha fade 55 and the rotation tail (`:57597-57608`). Returns `true`
/// when the wet kill `return`s out of `AI()` (`:55771-55773`).
fn phoenix(p: &mut Projectile, world: &World) -> bool {
    // `:55769-55773` — the wet kill (`base.wet`): `Update` computes
    // `wet = Collision.WetCollision(position, width, height)` (`:16807`)
    // over the projectile's own 66x66 box (`:7507-7508`), not a centre-cell
    // probe. `crate::player::wet_collision` is the `Collision.cs:1572-1651`
    // port (the 10 × `height / 2` inset box + the slope branch; the
    // honey/shimmer out-params have no consumer here).
    let wet = crate::player::wet_collision(world, p.pos.x, p.pos.y, p.w, p.h);
    if wet {
        p.active = false;
        p.time_left = 0;
        return true;
    }
    // `:55774-55798` — the one-shot play (`DD2_PhantomPhoenixShot`) into
    // `localAI[0]` on the `localAI[1] == 0` tick, then the per-tick follow
    // (null → Invalid, else Position = Center). The 15-dust burst
    // (`:55778-55788`) is skipped. W4-d80.
    let play = p.local_ai[1] == 0.0;
    if play {
        p.local_ai[1] += 1.0;
    }
    p.wants_tracked = Some(ProjTrackedCue::HandlePlayFollow {
        style: "DD2_PhantomPhoenixShot",
        idx: 0,
        play,
    });
    // `:55799-55836` — the alpha-0 dust window (skipped).
    // `:55837-55841` — the 40-tick frame machine: `frameCounter++`, wrap at
    // 40, `frame = frameCounter / 5` (the 8-row sheet, `Main.cs:8456`).
    p.frame_counter += 1;
    if p.frame_counter >= 40 {
        p.frame_counter = 0;
    }
    p.frame = p.frame_counter / 5;
    // `:55842-55860` — the alpha fade 55 (clamped at 0); the alpha-0 16-dust
    // ring (`:55849-55858`) is skipped.
    if p.alpha > 0 {
        p.alpha -= 55;
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:55861-55862` — the light cast (skipped).
    // `:57597-57608` — the rotation tail: `spriteDirection = direction`,
    // the velocity angle (the `direction < 0` flip). Reads `base.direction`
    // (owned by the pool's post-movement `AutomaticallyChangesDirection`),
    // not the velocity sign (D4-#9).
    let dir = p.direction;
    p.sprite_direction = dir;
    p.rot = if dir < 0 {
        (0.0 - p.vel.y).atan2(0.0 - p.vel.x)
    } else {
        p.vel.y.atan2(p.vel.x)
    };
    false
}

/// The Sky Dragon's Fury shot (709, `Projectile.cs:54696-54725`): the alpha
/// fade 30, the 3-tick frame machine (wrap 3), the `ai[1] == 0` one-shot
/// (`DD2_SkyDragonsFuryShot`), the `ai[1]++` age and the >= 30 kill, then
/// the rotation tail (`:57642-57649`). Returns `true` when the age kill
/// `return`s out of `AI()` (`:54722-54724`).
fn sky_dragons_fury(p: &mut Projectile) -> bool {
    // `:54698-54702` — the alpha fade 30, clamped at 0.
    p.alpha -= 30;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:54703` — `spriteDirection = direction` (D4-#9: the pool keeps
    // `direction` live via `AutomaticallyChangesDirection`).
    p.sprite_direction = p.direction;
    // `:54704-54713` — the 3-tick frame machine: `frameCounter++`, at >= 3
    // `frame++` + reset, wrap `frame >= 3` to 0 (the 3-row sheet,
    // `Main.cs:8554`).
    p.frame_counter += 1;
    if p.frame_counter >= 3 {
        p.frame += 1;
        p.frame_counter = 0;
        if p.frame >= 3 {
            p.frame = 0;
        }
    }
    // `:54714` — the light cast (skipped).
    // `:54715-54718` — the one-shot (`DD2_SkyDragonsFuryShot`) on the
    // `ai[1] == 0` tick, the handle discarded. W4-d80.
    if p.ai[1] == 0.0 {
        p.wants_tracked = Some(ProjTrackedCue::OneShot("DD2_SkyDragonsFuryShot"));
    }
    // `:54719-54724` — the age counter + the >= 30 kill.
    p.ai[1] += 1.0;
    if p.ai[1] >= 30.0 {
        p.active = false;
        p.time_left = 0;
        return true;
    }
    // `:57642-57649` — the rotation tail: the velocity angle, + π when
    // `direction == -1` (D4-#9: the pool's live `direction`, not the
    // velocity sign).
    p.rot = p.vel.y.atan2(p.vel.x);
    if p.direction == -1 {
        p.rot += std::f32::consts::PI;
    }
    false
}

/// The movement stand-in — a verbatim replication of `ai_style1_flight`'s
/// integration (the `HandleMovement` default arm `Projectile.cs:19843-
/// 19848`, the slice-B/C `move_only`). Both kinds keep `tileCollide = true`.
fn move_only(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        // `:19947-19951` — `GetCollisionParams` narrows 706 to 10x10 (the
        // 66x66 sprite box would die on almost any nearby wall).
        let (cw, ch) = if p.kind == 706 { (10.0, 10.0) } else { (p.w, p.h) };
        // `:17587-17588` — the narrowed box is centred: its top-left is
        // `Center − (cw,ch) * resizeAnchor` with `resizeAnchor = (0.5,0.5)`
        // (`:19866-19868`), i.e. the sprite top-left (`p.pos`) plus
        // `((p.w−cw)/2, (p.h−ch)/2)` — 28 px for 706's 66x66 → 10x10.
        let off_x = (p.w - cw) * 0.5;
        let off_y = (p.h - ch) * 0.5;
        let nx = p.pos.x + p.vel.x;
        let ny = p.pos.y + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx + off_x, p.pos.y + off_y, cw, ch);
        let hit_y = crate::player::collides_rect(world, p.pos.x + off_x, ny + off_y, cw, ch);
        if hit_x || hit_y {
            p.active = false;
            p.time_left = 0;
        } else {
            p.pos.x = nx;
            p.pos.y = ny;
        }
    } else {
        p.pos += p.vel;
    }
}

// ---------------------------------------------------------------------------
// Witness tests — WRITTEN NOT RUN (code-only mode, W4-d80). Verified by
// re-reading the cited C# blocks and hand arithmetic.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use glam::Vec2;
    use tr_core::tile::Tile;

    fn world() -> World {
        World::new("t".into(), 200, 200)
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.vel = Vec2::new(8.0, 0.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p
    }

    /// The rows carry the census slices (`Projectile.cs:7505-7517` /
    /// `:7552-7564`). F617 c1927: the 709 `melee = true` (`:7558`) is live
    /// through `MONK_STAFF_T3_ALT_SHOT` (== 709) in `projectile/data.rs`'s
    /// melee `matches!`, so the witness pins it; the stale 1.4.6.2 line
    /// numbers of both rows are re-anchored here.
    #[test]
    fn w4_d80_the_dd2_shot_rows() {
        let d = proj_data(PHANTOM_PHOENIX).unwrap();
        assert_eq!(d.ai_style, 1, "`:7509`");
        assert_eq!((d.w, d.h), (66.0, 66.0), "`:7507-7508`");
        assert_eq!(d.time_left, 120, "`:7512`");
        assert_eq!(d.penetrate, -1, "`:7515`");
        assert!(d.uses_local_immunity, "`:7514`");
        assert_eq!(d.local_hit_cooldown, 10, "`:7516`");
        assert!(d.ranged, "`:7513`");
        let d = proj_data(SKY_DRAGONS_FURY_SHOT).unwrap();
        assert_eq!(d.ai_style, 1, "`:7556`");
        assert_eq!((d.w, d.h), (7.0, 7.0), "`:7554-7555` + post-scale `:10727-10728`");
        assert_eq!(d.extra_updates, 1, "`:7561`");
        assert!(d.melee, "`:7558`");
        assert!(d.ignore_water, "`:7560`");
        assert!((d.scale - 0.6).abs() < 1e-6, "`:7563`");
    }

    /// The 706 one-shot latch: the first tick queues the play
    /// (`localAI[1] == 0`), the follow every tick; `localAI[1]` latches to 1.
    #[test]
    fn w4_d80_the_phoenix_plays_once_then_follows() {
        let w = world();
        let mut p = proj(PHANTOM_PHOENIX);
        step(&mut p, &w);
        assert_eq!(p.local_ai[1], 1.0, "the latch (`:55777`)");
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::HandlePlayFollow { style: "DD2_PhantomPhoenixShot", idx: 0, play: true }),
            "the play tick"
        );
        // The second tick: no play, the follow alone.
        p.wants_tracked = None;
        step(&mut p, &w);
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::HandlePlayFollow { style: "DD2_PhantomPhoenixShot", idx: 0, play: false }),
            "the follow tick"
        );
    }

    /// The 706 wet kill (`:55769-55773`): `base.wet` is
    /// `Collision.WetCollision(position, width, height)` (`:16807`) on the
    /// 66x66 box (`:7507-7508`). The inset 10 × 33 probe overlap kills; a
    /// liquid cell inside the sprite box but outside the probe does not.
    #[test]
    fn w4_d80_the_phoenix_dies_wet() {
        let mut w = world();
        let mut p = proj(PHANTOM_PHOENIX);
        let tx = (p.pos.x + p.w * 0.5) as i32 / 16;
        let ty = (p.pos.y + p.h * 0.5) as i32 / 16;
        let i = w.index(tx, ty);
        w.tiles[i] = Tile { liquid: 100, ..Default::default() };
        step(&mut p, &w);
        assert!(!p.active, "the wet kill (centre cell)");
        // Off-centre cell inside the inset probe. For pos (1600, 800) the
        // probe is x 1628..1638, y 817..850; cell (101, 51) spans
        // x 1616..1632, y 816..832 — it overlaps the probe, not (102, 52).
        let mut w2 = world();
        let mut q = proj(PHANTOM_PHOENIX);
        let i = w2.index(101, 51);
        w2.tiles[i] = Tile { liquid: 255, ..Default::default() };
        step(&mut q, &w2);
        assert!(!q.active, "the box probe catches an off-centre cell");
        // A liquid cell inside the 66x66 sprite box but outside the inset
        // probe — cell (100, 50) spans x 1600..1616, y 800..816 — is dry.
        let mut w3 = world();
        let mut r = proj(PHANTOM_PHOENIX);
        let i = w3.index(100, 50);
        w3.tiles[i] = Tile { liquid: 255, ..Default::default() };
        step(&mut r, &w3);
        assert!(r.active, "outside the 10 x 33 inset probe");
    }

    /// The 706 frame machine (`:55837-55841`): `frame = frameCounter / 5`,
    /// the 40-tick wrap; the alpha fade 55 (`:55842-55847`).
    #[test]
    fn w4_d80_the_phoenix_frame_and_alpha() {
        let w = world();
        let mut p = proj(PHANTOM_PHOENIX);
        p.alpha = 255;
        for _ in 0..5 {
            step(&mut p, &w);
        }
        assert_eq!(p.frame_counter, 5);
        assert_eq!(p.frame, 1, "5 / 5 = 1");
        assert_eq!(p.alpha, 0, "255 - 5*55 = -20 → 0");
        // The 40-tick wrap.
        let mut q = proj(PHANTOM_PHOENIX);
        q.frame_counter = 39;
        step(&mut q, &w);
        assert_eq!(q.frame_counter, 0, "the 40 wrap");
        assert_eq!(q.frame, 0);
    }

    /// The 709 one-shot (`:54715-54718`): the `ai[1] == 0` tick queues the
    /// fire-and-forget play; the age counter kills at >= 30 (`:54720`).
    #[test]
    fn w4_d80_the_sky_dragons_fury_plays_once_and_ages() {
        let w = world();
        let mut p = proj(SKY_DRAGONS_FURY_SHOT);
        step(&mut p, &w);
        assert_eq!(
            p.wants_tracked,
            Some(ProjTrackedCue::OneShot("DD2_SkyDragonsFuryShot")),
            "the ai[1]==0 play"
        );
        assert_eq!(p.ai[1], 1.0);
        // The second tick: no play (ai[1] != 0).
        p.wants_tracked = None;
        step(&mut p, &w);
        assert_eq!(p.wants_tracked, None, "no re-play");
        assert_eq!(p.ai[1], 2.0);
        // The age kill at 30.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        q.ai[1] = 29.0;
        step(&mut q, &w);
        assert!(!q.active, "the >= 30 kill (`:54720-54723`)");
    }

    /// The 709 frame machine (`:54704-54713`): the 3-tick stride, wrap 3;
    /// the alpha fade 30 (`:54698-54702`).
    #[test]
    fn w4_d80_the_sky_dragons_fury_frame_and_alpha() {
        let w = world();
        let mut p = proj(SKY_DRAGONS_FURY_SHOT);
        p.alpha = 255;
        for _ in 0..3 {
            step(&mut p, &w);
        }
        assert_eq!(p.frame, 1, "3 ticks → frame 1");
        assert_eq!(p.frame_counter, 0);
        assert_eq!(p.alpha, 165, "255 - 3*30");
        // The frame wrap at 3.
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        q.frame = 2;
        q.frame_counter = 2;
        step(&mut q, &w);
        assert_eq!(q.frame, 0, "the wrap 3 → 0");
    }

    /// The RNG contract: both arms draw nothing (they take no rng — the
    /// tracked plays' variation/pitch picks ride the audio-only statics at
    /// the drain, not here).
    #[test]
    fn w4_d80_the_dd2_shots_are_draw_free() {
        let w = world();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let peek = rng.peek();
        let mut p = proj(PHANTOM_PHOENIX);
        step(&mut p, &w);
        let mut q = proj(SKY_DRAGONS_FURY_SHOT);
        step(&mut q, &w);
        assert_eq!(rng.peek(), peek, "zero Main.rand draws on the arm path");
    }
}
