//! W4-d2 — the aiStyle-17 tombstones: the Tombstone (43), the five grave
//! markers (201-205) and the five rich gravestones (527-531). `AI()`'s
//! `else if (this.aiStyle == 17)` (`Projectile.cs:25575-25625`), plus the
//! movement half (`HandleMovement`'s aiStyle-17 bounce `:19329-19339`,
//! the blocked-move prologue's cut chains `:17926-18001` and its
//! `Next(3)` `:17964`) and the death spawn (`Player.DropTombstone`
//! `Player.cs:39489-39526`, wired in `death.rs`).
//!
//! Census verdicts (the C# the port now matches):
//!
//! * **The AI head** (`:25577-25587`): the grounded X friction
//!   (`velocity.Y == 0 → velocity.X *= 0.98`), the spin
//!   (`rotation += velocity.X * 0.1`), the gravity (`velocity.Y +=
//!   0.2`), and the getGoodWorld dead-roll disarm (`|vx| + |vy| < 1 →
//!   damage = 0, knockBack = 0`).
//! * **The placement** (`:25588-25624`, LOCAL OWNER only —
//!   `owner != Main.myPlayer → return`): the probe cell
//!   `((pos.X + width/2) / 16, (pos.Y + height − 4) / 16)` — the X half
//!   is the C# INTEGER `width / 2` (`Entity.cs:22`) before the float
//!   cast; the tile-85
//!   style — 201-205 → type−200, 527-531 → type−527+6, every other kind
//!   (the plain 43) keeps style 0; `TileObject.CanPlace(x, y, 85,
//!   style, direction)` + `TileObject.Place` directly through the
//!   tileobject seam — NO `SquareTileFrame`/`CheckTorch` sweep (the AI arm
//!   has none; `Projectile.cs:25609-25612`); the cut-tile `KillTile`
//!   drop records (`TileObject.cs:79-93`, `noItem: false`) are parked on
//!   the slot's `wants_cut_kill_drops` and resolved by the pool's
//!   `pending_cut_kills` drain (`resolve_projectile_cut_kills`, c18759-
//!   c18763); then the Dig thud
//!   (`PlaySound(0, x*16, y*16)`), the sign read
//!   (`Sign.ReadSign` — the tombstone tile 85 IS a `tileSign` kind, so
//!   the epitaph lands through `Sign.TextSign(miscText)`) and `Kill()`.
//!   The `Kill()` has NO `return` in the C# (unlike the two owner/tile
//!   guards above): `Update` still runs `HandleMovement` on the dead
//!   slot once (`:17023-17025`), then the direction flip (`:17026-17036`),
//!   and only then the `!active` return (`:17037`). The movement half
//!   below is that last step.
//!   The `NetMessage` sends are the single-player no-ops.
//! * **The movement** (`HandleMovement`): the blocked-move prologue
//!   runs the two tile-cut chains FIRST — the 484 pass (`:17926-17963`)
//!   then the `Next(3)` (`:17964` — the FIRST operand, rolled even when
//!   the cut gates fail; the light-items precedent) and the cracked-brick
//!   481-483 pass on the `== 0` roll (`:17964-18001`), both through the
//!   shared `projectile_ai_falling::cut_tiles_in_flight_box` walk. The
//!   tombstone gates fold to `damage > 0`: the FTW spawn damage 70 and the
//!   `friendly = hostile = true` flip are set by the same For-the-Worthy
//!   arm (`:1295-1299`, `Player.cs:39510-39513`). The aiStyle-17 bounce
//!   (`:19329-19339`):
//!   the changed X axis reverses at ×−0.75, the changed Y axis at
//!   ×−0.7 ONLY when `lastVelocity.Y > 1.5`; the post-bounce velocity
//!   integrates (`UpdatePosition` `:20454-20467`). The world-edge flag is
//!   aiStyle-3-ONLY (`:17916-17919`) — the tombstones bounce off tiles, not
//!   the world edge. `AutomaticallyChangesDirection` (`:17292-17299`) does
//!   NOT exclude 17 — the direction follows the X sign after the move.
//!   The probe is the faithful `HandleMovement` seam — `Collision.
//!   TileCollision` (`flag6 = true`) + `SlopeCollision` with the
//!   `Clamp(Min(w,h), 3, 16)` sub-step loop, the wet drag arm
//!   (`:17626-17713`), `UpdatePosition`'s wet/dry integrate
//!   (`:20454-20467`) and the tail `SwitchTiles(..., 4)` window
//!   (`:19879-19884`, parked on `wants_boulder_switches`).
//! * **The wind tail** (`ShouldUseWindPhysics` `:22224` lists 17): the
//!   dispatch's `uses_wind_physics` gains 17 (the tombstones are the
//!   first wind-eligible kind of this slice).
//! * **The spawn** (`Player.DropTombstone` `Player.cs:39489-39526`): the
//!   kind roll (`roll_tombstone`, already ported) then the launch velocity —
//!   `Next(10, 30) * 0.1 * hitDirection + scatter` X and
//!   `Next(-40, -20) * 0.1` Y (getGoodWorld: ×1.5 both, damage 70 /
//!   knockback 10), the box centred on the player centre, `miscText =
//!   deathText + "\n" + date` (`Player.cs:39517-39523`). The date is the
//!   wall-clock `DateTime.Now` long-date string; `death.rs` appends it
//!   (`format!("{}\n{}", death_text, tombstone_date())`, death.rs:1408).
//!
//! RNG by construction:
//! - The AI body draws ZERO `Main.rand`.
//! - The placement's `TileObject.CanPlace` draws ZERO for tile 85
//!   (`random_style_range = 0`, no specific random styles — the
//!   `:761-793` random-style block never runs; the `place_rng` stream
//!   is taken/restored exactly like `edit::place_item_tile`).
//! - The blocked move consumes ONE `Next(3)` (`:17964`); the two cut
//!   walks (`:17926-17963`/`:17964-18001`) run `WorldGen.KillTile` on the
//!   same live stream (its cascade rolls; c18761/c18762) and park the
//!   `TileKill` records on `wants_cut_kill_drops`.
//! - The spawn's two launch draws ride the `UpdatePlayers` stream
//!   (`KillMe` runs inside `Player.Update`, `Main.cs:17754`) AFTER the
//!   kind roll — witnessed in `death.rs`.
//!
//! The witness tests at the bottom (`#[cfg(test)] mod tests`) pin the
//! C# lines cited above (head physics, placement/sign/Kill, bounce,
//! blocked-move cut order) with hand-derived expected values.
//!
//! Deliberate skips (ANALYSIS "The aiStyle-17 tombstones"): the
//! `NetMessage.SendObjectPlacement`/`SendData(47)` wires (the sign
//! text lands locally). The `DateTime.Now` date suffix is written in
//! `death.rs` (`tombstone_date`, `Player.cs:39517-39523`). The generic
//! wet block (`wet_block`) and `Shimmer()` run in the pool dispatch AFTER
//! the AI arm (`Projectile.Update` order, `:16785` -> `:17019-17025`):
//! the wet flags, the splash queue and
//! the aiStyle-17 buoyancy arm (`Projectile.cs:22641-22652`) are
//! live there; this file owns the `HandleMovement` wet drag
//! (`:17626-17713`). The tile-cut bodies (`:17926-18001`) are
//! ported now through the shared walk: the classic-world tombstone's
//! damage 0 fails the gate exactly as the C# `damage > 0` does, the
//! For-the-Worthy one (damage 70) cuts 484 first and 481-483 on the
//! `Next(3) == 0` roll — the `Next(3)` draw is still consumed on every
//! blocked move, cut gates or not.

use glam::Vec2;
use tr_core::loot::DropRng;
use tr_core::World;

use crate::projectile::Projectile;

/// The aiStyle-17 kinds (`Projectile.cs:1288-1300`/`:2906-2970`/
/// `:6011-6023` — the style's whole SetDefaults census).
pub(crate) const TOMB_KINDS: [u16; 11] = [43, 201, 202, 203, 204, 205, 527, 528, 529, 530, 531];

/// The tile-85 placement style (`Projectile.cs:25598-25606`): the
/// grave markers 201-205 → 1-5, the rich gravestones 527-531 → 6-10,
/// the plain Tombstone 43 keeps 0.
pub(crate) fn tomb_style(kind: u16) -> i32 {
    if (201..=205).contains(&kind) {
        (kind - 200) as i32
    } else if (527..=531).contains(&kind) {
        (kind - 527) as i32 + 6
    } else {
        0
    }
}

/// One aiStyle-17 tick (the fused test/tool entry): the AI half
/// [`tombstone_ai`] followed by the movement half [`tombstone_move`].
/// The LIVE pool dispatch splits them in the `Projectile.Update` order
/// (`AI()` `:16785` -> wind -> wet machine `:16800-17022` -> `Shimmer()`
/// `:17019-17022` -> `HandleMovement(wetVelocity)` `:17025`), so the
/// movement runs after the same-tick wet/Shimmer state (c18764/c18765).
/// `local_owner` is `Main.myPlayer`; `get_good` is `Main.getGoodWorld`
/// (the FTW seed flag, the npc_ai_style30 precedent).
pub(crate) fn tombstone_step(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    local_owner: u8,
    get_good: bool,
) {
    tombstone_ai(p, world, local_owner, get_good);
    tombstone_move(p, world, rng, local_owner);
}

/// The AI half of the aiStyle-17 tick — `AI()`'s `aiStyle == 17` arm
/// (`Projectile.cs:25575-25625`): the grounded X friction, the spin, the
/// gravity, the getGoodWorld dead-roll disarm, and the local-owner tile-85
/// placement (`TileObject.CanPlace`/`Place`, the Sign epitaph, the Dig thud,
/// `Kill()`). The `HandleMovement` half ([`tombstone_move`]) is NOT run here:
/// the pool runs it after the wet machine and `Shimmer()` exactly as
/// `Projectile.Update` does (`:16785` -> `:17019-17025`).
pub(crate) fn tombstone_ai(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    get_good: bool,
) {
    // `:25577-25580` — the grounded X friction.
    if p.vel.y == 0.0 {
        p.vel.x *= 0.98;
    }
    // `:25581` — the spin.
    p.rot += p.vel.x * 0.1;
    // `:25582` — the gravity.
    p.vel.y += 0.2;
    // `:25583-25587` — the getGoodWorld dead-roll disarm.
    if get_good && p.vel.x.abs() + p.vel.y.abs() < 1.0 {
        p.damage = 0;
        p.knock_back = 0.0;
    }
    // `:25588-25591` — the placement is LOCAL-OWNER only.
    if p.owner == local_owner {
        // `:25592-25593` — the probe cell (the C# `(int)` truncation).
        // `base.width / 2` is INTEGER halving before the float cast
        // (`Entity.cs:22` — `width` is `int`), so the half-size is 12
        // for the 24-wide rows rather than a float 12.0.
        let half_w = (p.w as i32) / 2;
        let tx = ((p.pos.x + half_w as f32) / 16.0) as i32;
        let ty = ((p.pos.y + p.h - 4.0) / 16.0) as i32;
        // `:25594-25597` — `Main.tile[x, y] == null → return` (the
        // out-of-world cell; the port's `tile()` None).
        if world.tile(tx, ty).is_some() {
            let style = tomb_style(p.kind);
            // `:25607-25612` — `TileObject.CanPlace(num147, num148, 85,
            // style, direction, out objectData)` then `flag7 =
            // TileObject.Place(objectData)` directly: the AI arm runs NO
            // `SquareTileFrame`/`CheckTorch` sweep (unlike the item-use route
            // `Player.cs:40517-40518`), so it must NOT ride the
            // `edit::place_item_tile` item seam (which appends a framing pass
            // whose `check_torch` side effects the C# never runs here).
            // Tile 85 is the `TileObjectData` 2×2 `Style2x2` with origin (0,1)
            // (`TileObjectData.cs:3942-3947`), so the anchor cell `ty` lands
            // the object's bottom row on the ground and the tile is written
            // with `frameX = 36·style + 18·col`, `frameY = 18·row` — the exact
            // frames the tile pass already draws for item-placed graves
            // (`TileObject.cs:60-109`). The CanPlace call draws ZERO
            // `place_rng` (tile 85 carries no random styles).
            // `TileObject.Place`'s cut/breakable-cell loop (`TileObject.cs:79-
            // 93`) runs the full `WorldGen.KillTile(..., noItem=false)`, whose
            // drops spawn inline in the C#. The records are parked on
            // `wants_cut_kill_drops` (forwarded to the pool's
            // `pending_cut_kills`, resolved by `resolve_projectile_cut_kills`
            // on the `UpdateProjectiles` stream — c18759-c18763); the
            // framing sweep itself is gone.
            let mut placed = false;
            if let Some(def) = tr_core::tileobject::def_for_tile(85) {
                let mut rand = std::mem::take(&mut world.place_rng);
                let instance = tr_core::tileobject::can_place(
                    world,
                    tx,
                    ty,
                    def,
                    style,
                    p.direction,
                    None,
                    &mut rand,
                    world.tile_object_random_cache,
                );
                if let Some(instance) = instance {
                    let mut kills: Vec<tr_core::edit::TileKill> = Vec::new();
                    placed = tr_core::tileobject::place_collect(
                        world,
                        &instance,
                        &mut kills,
                        &mut rand,
                    );
                    // c18759-c18763 — the `TileObject.Place` cut/breakable-cell
                    // `KillTile` records (`TileObject.cs:79-93`, `noItem: false`)
                    // spawn their drops inline in C#; park them on the slot's
                    // cut-kill queue (the pool forwards them to
                    // `pending_cut_kills` -> `resolve_projectile_cut_kills` on
                    // the `UpdateProjectiles` stream) instead of discarding.
                    p.wants_cut_kill_drops.extend(kills);
                }
                world.place_rng = rand;
            }
            if placed {
                // `:25615-25616` — the SendObjectPlacement wire is the
                // SP no-op; the Dig thud plays at the TILE corner.
                p.wants_sound = Some((0, 0, (tx * 16) as f32, (ty * 16) as f32, 0.0, 1.0));
                // `:25617-25622` — Sign.ReadSign + TextSign(miscText):
                // the tombstone tile 85 is a `tileSign` kind, so the
                // origin decode resolves and the record is created
                // when missing (the SendData(47) wire is the SP no-op).
                if let Some((ox, oy)) = crate::signs::origin(world, tx, ty) {
                    if let Some(idx) =
                        crate::signs::find_or_create(&mut world.signs, ox, oy)
                    {
                        crate::signs::text_sign(world, idx, ox, oy, p.misc_text.clone());
                    }
                }
                // `:25623` — Kill(). The C# has NO `return` here: this
                // arm exits `AI()`, and `Update` then still runs the
                // `oldPosition`/`oldDirection` latch, `HandleMovement`
                // (`:17023-17025`), `AutomaticallyChangesDirection`
                // (`:17026-17036`) and only THEN the `!active` return
                // (`:17037-17040`). The dead slot therefore takes one
                // last movement/integration step this tick — falling
                // through to the movement half below, which is exactly
                // that step.
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
            }
        }
    }
}

/// The movement half of the aiStyle-17 tick — `HandleMovement`
/// (`Projectile.cs:17483-19885`) + `UpdatePosition` (`:20454-20467`) for
/// aiStyle 17. The pool runs it AFTER the wet machine and `Shimmer()`
/// (`:16785` -> `:17019-17025`), so the wet branch reads the same-tick
/// `wet`/`honeyWet`/`shimmerWet` flags and the aiStyle-17 Shimmer buoyancy
/// (`:22641-22652`) is already in `p.vel`. The pre-AI `wetVelocity` latch
/// (`:16775`) only feeds the `!tileCollide` wet `UpdatePosition`; every
/// aiStyle-17 row keeps `tileCollide = true` (`:1288-1300`/`:2906-2970`/
/// `:6011-6023`) and the wet arm recomputes `wetVelocity` anyway.
pub(crate) fn tombstone_move(
    p: &mut Projectile,
    world: &mut World,
    rng: &mut dyn DropRng,
    local_owner: u8,
) {
    // `HandleMovement` (`Projectile.cs:17483-19885`)
    // for aiStyle 17: `lastVelocity` + the default `GetCollisionParams`
    // box (`vector = position`, anchor 0.5/0.5), the wet arm
    // (`:17626-17713`), the dry `TileCollision`/`SlopeCollision` seam with
    // the `Clamp(Min(w,h), 3, 16)` = 16 px sub-step loop (`:17716-17910`),
    // the `flag` accumulator (`:17485`/`:17912-17915`), the blocked-move
    // tile-cut prologue (`:17926-18001`), the aiStyle-17 bounce
    // (`:19329-19339`), `UpdatePosition`'s wet/dry integrate
    // (`:20454-20467`) and the tail `SwitchTiles(..., 4)` window
    // (`:19879-19884`). `flag6` (`:17492-17600`) is true: aiStyle 17 is
    // not a pet, not in the `:17554` list and `decidesManualFallThrough`
    // is false — both `fallThrough` and `fall2` get `true`.
    let last = p.vel;
    let old_pos = p.pos;
    let col_w = p.w;
    let col_h = p.h;
    let mut vector = p.pos;
    let mut velocity = p.vel;
    let mut wet_vel = velocity;
    let mut blocked = false;
    let mut flag2 = false;
    if p.tile_collide {
        let fall = true;
        if p.wet {
            // `:17626-17713` — the wet arm: one `TileCollision` pass, the
            // `wetVelocity` factor (shimmer ×0.375 / honey ×0.25 / else
            // ×0.5) with the changed-axis restore, then the slope post-pass.
            let before = velocity;
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                col_w,
                col_h,
                fall,
                fall,
            );
            velocity = Vec2::new(tc.vel[0], tc.vel[1]);
            let f = if p.shimmer_wet {
                0.375
            } else if p.honey_wet {
                0.25
            } else {
                0.5
            };
            wet_vel = velocity * f;
            if velocity.x != before.x {
                wet_vel.x = velocity.x;
            }
            if velocity.y != before.y {
                wet_vel.y = velocity.y;
            }
            // `:17670-17712` — `!correctSlopeCollision` (aiStyle 17 is
            // neither a pet nor 1098/1105/1123), both axes (`aiStyle != 137`).
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                col_w,
                col_h,
                true,
            );
            if vector.x != sc.pos[0] {
                blocked = true;
            }
            if vector.y != sc.pos[1] {
                blocked = true;
            }
            if velocity.x != sc.vel[0] {
                blocked = true;
            }
            if velocity.y != sc.vel[1] {
                blocked = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            velocity = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17716-17910` — the dry arm.
            let num2 = (col_w.min(col_h) as i32).clamp(3, 16) as f32;
            if velocity.length() > num2 {
                // `:17725-17862` — the hoik sub-step loop: each chunk
                // resolves <= num2 px through `TileCollision` + the slope
                // pass; the per-step `SwitchTiles` compares the box
                // (`vector` vs `vector9`).
                let probe = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    col_w,
                    col_h,
                    fall,
                    fall,
                );
                let mut num3 = velocity.length();
                let mut dir = crate::projectile::safe_normalize(velocity);
                if probe.vel[1] == 0.0 {
                    dir.y = 0.0;
                }
                let mut zero = Vec2::ZERO;
                let mut steps = 0;
                while num3 > 0.0 {
                    steps += 1;
                    if steps > 300 {
                        break;
                    }
                    let vector9 = vector;
                    let num6 = num3.min(num2);
                    num3 -= num6;
                    let chunk = dir * num6;
                    let tc = crate::collision::tile_collision(
                        world,
                        [vector.x, vector.y],
                        [chunk.x, chunk.y],
                        col_w,
                        col_h,
                        fall,
                        fall,
                    );
                    vector += Vec2::new(tc.vel[0], tc.vel[1]);
                    velocity = Vec2::new(tc.vel[0], tc.vel[1]);
                    // `:17761-17801` — the per-step slope pass.
                    let sc = crate::collision::slope_collision(
                        world,
                        [vector.x, vector.y],
                        [velocity.x, velocity.y],
                        col_w,
                        col_h,
                        true,
                    );
                    if vector.x != sc.pos[0] {
                        blocked = true;
                    }
                    if vector.y != sc.pos[1] {
                        blocked = true;
                    }
                    if velocity.x != sc.vel[0] {
                        blocked = true;
                    }
                    if velocity.y != sc.vel[1] {
                        blocked = true;
                    }
                    let delta = p.pos - vector;
                    vector = Vec2::new(sc.pos[0], sc.pos[1]);
                    p.pos = vector + delta;
                    velocity = Vec2::new(sc.vel[0], sc.vel[1]);
                    // `:17803-17806` — the per-step `SwitchTiles(..., 4)`.
                    if p.owner == local_owner && vector != vector9 {
                        p.wants_boulder_switches.push((
                            vector.x,
                            vector.y,
                            vector9.x,
                            vector9.y,
                            col_w as i32,
                            col_h as i32,
                            4,
                        ));
                    }
                    flag2 = true;
                    zero += velocity;
                }
                velocity = zero;
                // `:17811-17818` — the near-equal snap back to last.
                if (velocity.x - last.x).abs() < 0.0001 {
                    velocity.x = last.x;
                }
                if (velocity.y - last.y).abs() < 0.0001 {
                    velocity.y = last.y;
                }
                // `:17819-17861` — the post-loop slope pass.
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    col_w,
                    col_h,
                    true,
                );
                if vector.x != sc.pos[0] {
                    blocked = true;
                }
                if vector.y != sc.pos[1] {
                    blocked = true;
                }
                if velocity.x != sc.vel[0] {
                    blocked = true;
                }
                if velocity.y != sc.vel[1] {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                velocity = Vec2::new(sc.vel[0], sc.vel[1]);
            } else {
                // `:17865-17909` — the single collision + slope pass.
                let tc = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    col_w,
                    col_h,
                    fall,
                    fall,
                );
                velocity = Vec2::new(tc.vel[0], tc.vel[1]);
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    col_w,
                    col_h,
                    true,
                );
                if vector.x != sc.pos[0] {
                    blocked = true;
                }
                if vector.y != sc.pos[1] {
                    blocked = true;
                }
                if velocity.x != sc.vel[0] {
                    blocked = true;
                }
                if velocity.y != sc.vel[1] {
                    blocked = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                velocity = Vec2::new(sc.vel[0], sc.vel[1]);
            }
        }
    }
    // `:17912-17915` — `lastVelocity != velocity` marks the move blocked.
    if last != velocity {
        blocked = true;
    }
    p.vel = velocity;
    if blocked {
        // `:17926-17963` — the 484 cut runs on EVERY blocked move
        // FIRST (no call-site rand), through the shared walk. Its
        // gate is `owner == Main.myPlayer` + `CanCutTiles()` (passes:
        // aiStyle 17 is not on the style refusal list and no tomb
        // kind is on the type list) + `(friendly || hostile)` + `damage > 0`
        // (`:17926`; the shared walk reads the flags directly). The
        // For-the-Worthy spawn sets both flags + damage 70
        // (`:1295-1299`/`:2913-2917`/`:6018-6022`, `Player.cs:39510-39513`).
        crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, false);
        // `:17964` — the prologue's Next(3) is the FIRST operand: it
        // fires on EVERY blocked move even when the cut gates fail;
        // the cracked-brick pass (`:17964-18001`, `TileID.Sets.
        // CrackedBricks` = 481-483) runs on the `== 0` roll, AFTER
        // the 484 block (the C#'s own order).
        let cut_roll = rng.next_range(0, 3);
        if cut_roll == 0 {
            crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, true);
        }
        // `:19329-19339` — the aiStyle-17 bounce: the changed X
        // reverses ×−0.75; the changed Y ×−0.7 only when the LAST
        // Y cleared 1.5.
        if p.vel.x != last.x {
            p.vel.x = last.x * -0.75;
        }
        if p.vel.y != last.y && last.y > 1.5 {
            p.vel.y = last.y * -0.7;
        }
    }
    // `UpdatePosition` (`:20454-20467`): the wet arm integrates the scaled
    // `wetVelocity`, the dry arm the post-bounce velocity.
    if p.wet {
        p.pos += wet_vel;
    } else {
        p.pos += p.vel;
    }
    // `:19879-19884` — the tail `SwitchTiles(..., 4)`: `!flag2` (the hoik
    // loop already handled its steps), `flag4`/`flag5` false (no tombstone
    // kind is in `ProjectileID.Sets.ForcePlateDetection`,
    // `ProjectileID.cs:434-520`), the local owner, `tileCollide`, and a
    // moved box. Parked for the world-sim drain (the boulder precedent).
    if !flag2 && p.owner == local_owner && p.tile_collide && p.pos != old_pos {
        // `:19882` — `Size/2 - (colW, colH) * anchor` (zero for the
        // default 0.5/0.5 anchor of the tombstone rows).
        let v25 = Vec2::new(p.w * 0.5 - col_w * 0.5, p.h * 0.5 - col_h * 0.5);
        p.wants_boulder_switches.push((
            p.pos.x + v25.x,
            p.pos.y + v25.y,
            old_pos.x + v25.x,
            old_pos.y + v25.y,
            col_w as i32,
            col_h as i32,
            4,
        ));
    }
    // `AutomaticallyChangesDirection` (`:17292-17299` — 17 not excluded).
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

// =====================================================================
// Witness tests — pinned to the C# 1.4.6.2 lines cited above.
// Every expected value is hand-derived from the cited C# lines.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::UnifiedRandom;

    /// A recording stream: every draw lands in `draws` in order.
    struct Recorder {
        draws: Vec<(i32, i32)>,
        next: i32,
    }
    impl DropRng for Recorder {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            self.next
        }
        fn next_float(&mut self) -> f32 {
            panic!("the tombstone AI draws no floats");
        }
    }

    fn tomb(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the tombstone row");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(320.0, 320.0);
        p.w = d.w;
        p.h = d.h;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.knock_back = 12.0;
        p
    }

    fn air_world() -> World {
        World::new("t".into(), 512, 256)
    }

    /// A floor world: solid stone rows 30+ (the placement anchor).
    fn floor_world() -> World {
        let mut w = World::new("t".into(), 512, 256);
        for x in 0..w.width {
            for y in 30..w.height {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    #[test]
    fn the_tombstone_rows_match_set_defaults() {
        // `Projectile.cs:1288-1300` (43) / `:2906-2970` (201-205) /
        // `:6011-6023` (527-531): 24x24, aiStyle 17, penetrate −1,
        // knockBack 12 (the spawner's input — the row carries the
        // stock), the stock tileCollide/timeLeft; the classic-world
        // row sets NO friendly (the stock false — the getGoodWorld
        // arm flips both flags, the spawn seam's FTW gate).
        for k in TOMB_KINDS {
            let d = proj_data(k).unwrap();
            assert_eq!((d.w, d.h), (24.0, 24.0), "kind {k}");
            assert_eq!(d.ai_style, 17, "kind {k}");
            assert_eq!(d.penetrate, -1, "kind {k}");
            assert_eq!(d.time_left, 3600, "kind {k}");
            assert!(d.tile_collide, "kind {k}");
        }
    }

    #[test]
    fn the_style_ladder_matches_the_type_ranges() {
        // `:25598-25606`.
        assert_eq!(tomb_style(43), 0);
        for k in 201..=205u16 {
            assert_eq!(tomb_style(k), (k - 200) as i32);
        }
        for k in 527..=531u16 {
            assert_eq!(tomb_style(k), (k - 527) as i32 + 6);
        }
    }

    #[test]
    fn the_head_friction_spin_and_gravity() {
        // `:25577-25582` — grounded X ×0.98, rotation += vx·0.1 (the
        // POST-friction X), vy += 0.2.
        let mut p = tomb(43);
        let mut w = air_world();
        p.vel = Vec2::new(4.0, 0.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!((p.vel.x - 3.92).abs() < 1e-5, "4 × 0.98");
        assert!((p.rot - 0.392).abs() < 1e-5, "the post-friction spin");
        assert!((p.vel.y - 0.2).abs() < 1e-6);
        // Airborne: no friction.
        let mut q = tomb(201);
        q.vel = Vec2::new(4.0, 3.0);
        tombstone_step(&mut q, &mut w, &mut rng, 0, false);
        assert!((q.vel.x - 4.0).abs() < 1e-6, "the airborne X holds");
        assert!(rng.draws.is_empty(), "the free flight draws nothing");
    }

    #[test]
    fn the_ftw_dead_roll_disarms() {
        // `:25583-25587` — getGoodWorld && |vx|+|vy| < 1 → damage 0,
        // knockBack 0.
        let mut p = tomb(43);
        let mut w = air_world();
        p.damage = 70;
        p.vel = Vec2::new(0.3, 0.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, true);
        // After the head: vx 0.294, vy 0.2 → sum 0.494 < 1.
        assert_eq!(p.damage, 0);
        assert_eq!(p.knock_back, 0.0);
        // The classic world keeps the damage.
        let mut q = tomb(43);
        q.damage = 70;
        q.vel = Vec2::new(0.3, 0.0);
        tombstone_step(&mut q, &mut w, &mut rng, 0, false);
        assert_eq!(q.damage, 70);
    }

    #[test]
    fn the_blocked_move_bounces_and_draws_one_next3() {
        // `:19329-19339` + `:17964` — the changed X ×−0.75, the
        // changed Y ×−0.7 only when last.Y > 1.5; ONE Next(3) per
        // blocked move.
        let mut w = floor_world();
        let mut p = tomb(43);
        // A foreign owner skips the placement arm (`:25588-25591`), so the
        // movement/bounce half is reachable (a local owner would place the
        // tombstone on the empty cell above the floor and Kill instead).
        p.owner = 1;
        // Fall onto the floor (row 30 = px 480): the box bottom
        // 320+24+vy crosses 480 only when vy is large — park just
        // above with a fast fall.
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::new(4.0, 8.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // The head adds 0.2 → vy 8.2; the Y probe blocks (450+24+8.2
        // = 482.2 > 480), the X probe is clear.
        assert_eq!(rng.draws, vec![(0, 3)], "exactly one Next(3)");
        assert!((p.vel.x - 4.0).abs() < 1e-6, "the clear X holds");
        assert!((p.vel.y - (8.2 * -0.7)).abs() < 1e-4, "the Y bounce ×−0.7");
        assert!(p.active, "the bounce does not kill");
        // A slow fall (last.Y ≤ 1.5) keeps the clipped velocity, no bounce.
        // C# `Collision.TileCollision` (`Collision.cs:2401/2418/2438` via
        // `Projectile.cs:17865`) returns the residual clip (bottom 479 →
        // floor 480 = vy 1.0), `:17912-17915` flags it, and the aiStyle-17
        // arm (`:19329-19339`) changes Y only when `lastVelocity.Y > 1.5`
        // (`1.2` fails) — so the clip stands (not zero).
        let mut q = tomb(201);
        q.owner = 1; // the foreign-owner placement skip (above)
        q.pos = Vec2::new(320.0, 455.0);
        q.vel = Vec2::new(0.0, 1.0);
        let mut rng2 = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut q, &mut w, &mut rng2, 0, false);
        assert_eq!(rng2.draws, vec![(0, 3)]);
        assert_eq!(q.vel.y, 1.0, "the clip stands: 480 − (455 + 24) = 1.0");
        assert!((q.pos.y - 456.0).abs() < 1e-5, "UpdatePosition adds the clip");
    }

    /// c1999 — the `Collision.TileCollision` clip-to-contact + slope pass
    /// (`Projectile.cs:17865-17909`, `Collision.cs:2401/2418/2438`): a
    /// slope-1 ramp at (20, 28) (px 320, 448) pulls the 24×24 box's feet
    /// from 449 up to the ramp line 448 (pos.y 425 → 424) and the slope
    /// shift alone flags the move (`:17485`/`:17886-17900`) — one Next(3),
    /// the aiStyle-17 arm only touches CHANGED axes (`:19329-19339`).
    #[test]
    fn the_slope_pass_pulls_to_the_ramp_and_flags_the_move() {
        let mut w = air_world();
        let i = w.index(20, 28);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        let mut p = tomb(43);
        p.owner = 1;
        p.pos = Vec2::new(320.0, 425.0);
        p.vel = Vec2::ZERO;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // Head: vy 0 → gravity 0.2 (last). TileCollision lets the slope
        // through (flag3), SlopeCollision lifts the box 1 px and zeroes vy.
        assert_eq!(rng.draws, vec![(0, 3)], "the slope shift flags the move");
        assert_eq!(p.pos, Vec2::new(320.0, 424.0), "pulled onto the ramp");
        assert_eq!(p.vel, Vec2::ZERO, "the ramp zeroes the fall");
    }

    /// c1999 — the wet arm (`Projectile.cs:17626-17713` + `:20454-20467`):
    /// with `wet` set the `TileCollision` result is scaled (shimmer ×0.375,
    /// honey ×0.25, else ×0.5) with the changed-axis restore, and
    /// `UpdatePosition` integrates `wetVelocity` while `velocity` stays the
    /// post-collision value.
    #[test]
    fn the_wet_arm_scales_the_integrate_by_the_liquid_factor() {
        let mut w = air_world();
        let mut p = tomb(43);
        p.pos = Vec2::new(320.0, 320.0);
        p.vel = Vec2::new(4.0, 2.0);
        p.wet = true; // water: ×0.5
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // Head: vy 2 → 2.2 (last/velocity); wv = (2.0, 1.1); no block.
        assert!((p.vel.y - 2.2).abs() < 1e-5, "velocity keeps the full value");
        assert!((p.pos.x - 322.0).abs() < 1e-5, "4 × 0.5 = 2.0");
        assert!((p.pos.y - 321.1).abs() < 1e-5, "2.2 × 0.5 = 1.1");
        assert!(rng.draws.is_empty(), "a free wet move is not flagged");
        // Honey: ×0.25.
        let mut q = tomb(43);
        q.pos = Vec2::new(320.0, 320.0);
        q.vel = Vec2::new(4.0, 2.0);
        q.wet = true;
        q.honey_wet = true;
        tombstone_step(&mut q, &mut w, &mut rng, 0, false);
        assert!((q.pos.x - 321.0).abs() < 1e-5, "4 × 0.25 = 1.0");
        assert!((q.pos.y - 320.55).abs() < 1e-5, "2.2 × 0.25 = 0.55");
        // Shimmer: ×0.375.
        let mut s = tomb(43);
        s.pos = Vec2::new(320.0, 320.0);
        s.vel = Vec2::new(4.0, 2.0);
        s.wet = true;
        s.shimmer_wet = true;
        tombstone_step(&mut s, &mut w, &mut rng, 0, false);
        assert!((s.pos.x - 321.5).abs() < 1e-5, "4 × 0.375 = 1.5");
        assert!((s.pos.y - 320.825).abs() < 1e-5, "2.2 × 0.375 = 0.825");
    }

    /// c1999 — the dry sub-step loop (`Projectile.cs:17725-17810`): a
    /// 16×16-clamped chunked move into a wall clips via the chunks (vector
    /// advances 8 + 0 px to the wall face), flags the velocity change
    /// (`:17912-17915`), bounces ×−0.75 (`:19329-19339`) and integrates the
    /// post-bounce velocity from the pre-move position.
    #[test]
    fn the_fast_move_runs_the_16px_substep_loop_to_the_wall() {
        let mut w = air_world();
        for y in 18..24 {
            let i = w.index(22, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = tomb(43);
        p.owner = 1; // skip placement; the tail pad scan stays local-only
        p.pos = Vec2::new(320.0, 320.0); // gap to the wall at 352 is 8 px
        p.vel = Vec2::new(20.0, 0.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // Head: grounded X ×0.98 → 19.6, vy 0.2; |v| 19.6 > 16 → two
        // chunks (16 + 3.6): chunk 1 clips to the wall face (8 px), chunk 2
        // is already flush (0 px), so the loop velocity is (8.0, 0.2) ≠
        // last (19.6, 0.2) → flag (`:17912-17915`) → aiStyle-17 bounce
        // −0.75 × 19.6 = −14.7; UpdatePosition adds the post-bounce
        // velocity (the box position only advances by the Entering integrate,
        // not by the chunk offsets — the C# `position = vector + vector13`).
        assert_eq!(rng.draws, vec![(0, 3)], "one Next(3) on the flagged move");
        assert!(
            (p.vel.x - (19.6 * -0.75)).abs() < 1e-4,
            "the aiStyle-17 X bounce on last: {}",
            p.vel.x
        );
        assert!(
            (p.pos.x - (320.0 + 19.6 * -0.75)).abs() < 0.01,
            "UpdatePosition adds the post-bounce velocity: {}",
            p.pos.x
        );
        assert!((p.pos.y - 320.2).abs() < 0.01, "the 0.2 gravity rides along");
    }

    /// c1999 — the tail `SwitchTiles(..., 4)` (`Projectile.cs:19879-19884`):
    /// a moved local-owner tileCollide box parks `(new, old, w, h, 4)` on
    /// `wants_boulder_switches`; a foreign owner parks nothing.
    #[test]
    fn the_tail_switch_tiles_parks_the_local_move() {
        let mut w = air_world();
        let mut p = tomb(43);
        p.pos = Vec2::new(320.0, 320.0);
        p.vel = Vec2::new(3.0, 1.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // Head: vy 1 → 1.2; free move to (323, 321.2).
        assert!(rng.draws.is_empty(), "the free move is not flagged");
        assert_eq!(
            p.wants_boulder_switches,
            vec![(323.0, 321.2, 320.0, 320.0, 24, 24, 4)],
            "position + Size/2 − (colW,colH)·anchor = position (anchor 0.5)"
        );
        let mut q = tomb(43);
        q.owner = 1; // foreign: no pad scan
        q.pos = Vec2::new(320.0, 320.0);
        q.vel = Vec2::new(3.0, 1.0);
        tombstone_step(&mut q, &mut w, &mut rng, 0, false);
        assert!(q.wants_boulder_switches.is_empty(), "foreign owner parks nothing");
    }

    #[test]
    fn the_x_bounce_reverses_at_075() {
        // `:19329-19339` — a wall blocks X: ×−0.75 of the last X.
        let mut w = air_world();
        for y in 18..24 {
            let i = w.index(22, y);
            w.tiles[i] = Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut p = tomb(43);
        p.pos = Vec2::new(326.0, 320.0); // the box steps into 352..368
        p.vel = Vec2::new(8.0, 0.5);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        // The head: grounded? vy 0.5 ≠ 0 — no friction; vy → 0.7.
        // The X probe blocks (326+24+8 = 358 > 352).
        assert!((p.vel.x - (8.0 * -0.75)).abs() < 1e-5, "×−0.75");
        assert_eq!(p.direction, -1, "the post-bounce X sign flips");
    }

    #[test]
    fn the_ftw_blocked_move_cuts_484_then_the_roll_cracked_bricks() {
        // `:17926-17963` + `:17964-18001` — the shared cut walk in the
        // C#'s own order: the 484 pass on EVERY blocked move, the
        // `TileID.Sets.CrackedBricks` (481-483) pass on the `Next(3) == 0`
        // roll. The C# gate is `owner == Main.myPlayer && CanCutTiles() &&
        // (friendly || hostile) && damage > 0` (`:17926`/`:17964`); the
        // DropTombstone FTW arm sets friendly/hostile + damage 70
        // (`:1295-1299`, `Player.cs:39510-39513`), so the classic-world
        // tombstone (damage 0, both flags false) cuts nothing.
        fn wall_world() -> World {
            let mut w = air_world();
            for y in 18..24 {
                let i = w.index(22, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w
        }
        fn put(w: &mut World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }

        // The classic world: damage 0 fails the gate — nothing cut.
        let mut w = wall_world();
        put(&mut w, 21, 19, 484);
        let mut p = tomb(43);
        p.pos = Vec2::new(326.0, 320.0);
        p.vel = Vec2::new(8.0, 0.5);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(w.tile(21, 19).is_some_and(|t| t.active()), "damage 0 cuts nothing");
        assert_eq!(rng.draws, vec![(0, 3)], "still exactly one Next(3)");

        // The C# gate also requires `(friendly || hostile)` (`:17926`):
        // damage 70 with neither flag set (a state DropTombstone never
        // produces) cuts nothing.
        let mut w = wall_world();
        put(&mut w, 21, 19, 484);
        let mut p = tomb(43);
        p.damage = 70;
        p.friendly = false;
        p.hostile = false;
        p.pos = Vec2::new(326.0, 320.0);
        p.vel = Vec2::new(8.0, 0.5);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(w.tile(21, 19).is_some_and(|t| t.active()),
            "damage 70 without friendly||hostile cuts nothing");

        // The FTW world: friendly + hostile + damage 70 (`:1295-1299`) →
        // the 484 pass cuts; the roll is 1, so the cracked-brick pass
        // never runs.
        let mut w = wall_world();
        put(&mut w, 21, 19, 484);
        put(&mut w, 20, 20, 481);
        let mut p = tomb(43);
        p.damage = 70;
        p.friendly = true;
        p.hostile = true;
        p.pos = Vec2::new(326.0, 320.0);
        p.vel = Vec2::new(8.0, 0.5);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, true);
        assert!(w.tile(21, 19).is_some_and(|t| !t.active()), "the 484 cut lands");
        assert!(w.tile(20, 20).is_some_and(|t| t.active()), "roll 1 keeps the cracked brick");
        // c18761/c18762 — the cut's `TileKill` record is parked on the slot
        // (`wants_cut_kill_drops` -> `pending_cut_kills`), not discarded.
        assert!(
            p.wants_cut_kill_drops.iter().any(|k| k.kind == 484),
            "the 484 KillTile record is forwarded, not dropped"
        );

        // Roll 0: the cracked-brick pass runs too (`:17964-18001`).
        let mut w = wall_world();
        put(&mut w, 21, 19, 484);
        put(&mut w, 20, 20, 481);
        let mut p = tomb(43);
        p.damage = 70;
        p.friendly = true;
        p.hostile = true;
        p.pos = Vec2::new(326.0, 320.0);
        p.vel = Vec2::new(8.0, 0.5);
        let mut rng = Recorder { draws: Vec::new(), next: 0 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, true);
        assert!(w.tile(21, 19).is_some_and(|t| !t.active()));
        assert!(w.tile(20, 20).is_some_and(|t| !t.active()), "roll 0 cuts the cracked brick");
    }

    #[test]
    fn the_placement_lands_the_tile_the_sign_and_the_kill() {
        // `:25592-25625` — the probe cell resolves, CanPlace/Place
        // write tile 85, the epitaph lands as a sign record, the Dig
        // thud queues at the TILE corner, Kill() ends the slot.
        let mut w = floor_world();
        let mut p = tomb(203); // style 3
        p.misc_text = "Tester was slain...".into();
        // The probe cell: ((x+12)/16, (y+24−4)/16) = (20, 29) — the
        // AIR cell just above the floor row 30. Park so the probe lands
        // there: x+12 ∈ [320,336) → x = 320; y+20 ∈ [464,480) → y = 450
        // (470/16 = 29). The 2x2 object spans rows 28-29 (origin (0,1)),
        // its bottom anchor row 30 = the solid floor.
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::ZERO;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        let rng_before = w.place_rng.clone();
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(!p.active && p.time_left == 0, "the placement kills");
        // The 2x2 object at (20, 28)-(21, 29) (origin (0,1)).
        let t = w.tile(20, 29).unwrap();
        assert!(t.active() && t.kind == 85, "the tombstone tile landed");
        // The sign record carries the epitaph at the origin.
        assert!(w.signs.iter().flatten().any(|s| s.text == "Tester was slain..."),
            "the epitaph landed through Sign.TextSign");
        // The Dig thud at the probe corner (20*16, 29*16).
        assert_eq!(p.wants_sound, Some((0, 0, 320.0, 464.0, 0.0, 1.0)));
        // CanPlace drew NOTHING for tile 85 (no random styles).
        assert_eq!(w.place_rng.peek(), rng_before.peek(),
            "the place_rng stream is untouched");
        assert!(rng.draws.is_empty(), "the placement tick drew no Next(3) — the probe cell is air");
    }

    #[test]
    fn the_placement_forwards_the_cut_tile_kill_record() {
        // c18759-c18763 — `TileObject.Place`'s cut/breakable-cell loop
        // (`TileObject.cs:79-93`, `WorldGen.KillTile(..., noItem=false)`)
        // kills a `tileCut` plant under the 2x2 footprint and its drops
        // spawn inline in C#; the port parks the `TileKill` record on the
        // slot's `wants_cut_kill_drops` (forwarded to `pending_cut_kills`).
        let mut w = floor_world();
        let i = w.index(21, 29);
        w.tiles[i] = Tile { kind: 3, ..Default::default() }; // a `tileCut` plant
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut p = tomb(203);
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::ZERO;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(!p.active, "the placement kills");
        assert!(w.tile(20, 29).is_some_and(|t| t.active() && t.kind == 85));
        assert!(
            p.wants_cut_kill_drops.iter().any(|k| k.kind == 3),
            "the cut tile's TileKill record is parked, not discarded"
        );
    }

    /// c1998 — the AI arm's `TileObject.CanPlace`/`Place` pair
    /// (`Projectile.cs:25609-25612`) runs NO `SquareTileFrame`/`CheckTorch`
    /// sweep: an inactive neighbour's stale paint survives the placement
    /// (the old `edit::place_item_tile` seam's reframe pass would have
    /// wiped it through `clear_inactive_tile_frame`).
    #[test]
    fn the_placement_runs_no_reframe_or_check_torch_sweep() {
        let mut w = floor_world();
        let i = w.index(19, 29);
        w.tiles[i] = Tile::default();
        w.tiles[i].set_paint(7);
        let mut p = tomb(203);
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::ZERO;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(!p.active, "the placement kills");
        assert!(w.tile(20, 29).is_some_and(|t| t.active() && t.kind == 85));
        let n = w.tile(19, 29).unwrap();
        assert!(!n.active());
        assert_eq!(n.paint(), 7, "no reframe sweep clears the neighbour");
    }

    #[test]
    fn the_foreign_owner_skips_the_placement() {
        // `:25588-25591` — owner != myPlayer → the placement never
        // runs (the flight continues).
        let mut w = floor_world();
        let mut p = tomb(43);
        p.owner = 1; // foreign
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::ZERO;
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(p.active, "the foreign tombstone keeps flying");
        assert!(w.tile(20, 29).is_some_and(|t| !t.active()),
            "no tile placed for the foreign owner");
    }

    #[test]
    fn the_refused_placement_keeps_flying() {
        // CanPlace refuses (no floor under the probe) — the slot
        // survives and the movement runs.
        let mut w = air_world();
        let mut p = tomb(43);
        p.pos = Vec2::new(320.0, 320.0);
        p.vel = Vec2::new(2.0, 1.0);
        let mut rng = Recorder { draws: Vec::new(), next: 1 };
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        assert!(p.active);
        assert!(rng.draws.is_empty(), "the free move draws nothing");
    }

    #[test]
    fn the_bounce_next3_mirrors_the_unified_stream() {
        // `:17964` — the blocked-move Next(3) is the ONLY draw of the tick:
        // driving tombstone_step on the floor fixture with a fixed-seed
        // UnifiedRandom leaves the stream exactly one next_range(0, 3) ahead
        // of an untouched same-seed mirror.
        let mut w = floor_world();
        let mut p = tomb(43);
        p.owner = 1; // foreign owner: skip placement, reach the movement half
        p.pos = Vec2::new(320.0, 450.0);
        p.vel = Vec2::new(4.0, 8.0);
        let mut rng = UnifiedRandom::new(99);
        tombstone_step(&mut p, &mut w, &mut rng, 0, false);
        let mut mirror = UnifiedRandom::new(99);
        let _ = mirror.next_range(0, 3);
        assert_eq!(rng.peek(), mirror.peek(), "one Next(3), no other draws");
    }
}
