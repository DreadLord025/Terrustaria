//! Player-side `Dust.NewDust*` sites, the ItemCheck use-visual DUST-ONLY
//! arms (`Player.cs:45217-45518`, `ItemCheck_EmitUseVisuals`), W4-g17
//! wiring wave 2. These are the arms the gore lane's census listed as
//! "dust-only skips" — they spawn NO gore, only dust. The co-lane census
//! (g66/e3/d51/e1/f3/g15) confirmed they are UNCLAIMED (only the
//! `bug_net.rs` zero-draw comment + `buff_effects_accessory.rs`'s "not
//! ported yet" note reference them), so this lane ports them.
//!
//! WIRED: `world_sim::editing::item_use_visuals_tick` runs these arms in
//! the C# arm order on the `UpdatePlayers` stream (the ItemCheck swap,
//! `Main.cs:18034`), interleaved with the gore lane's 65/3065/enchant-7/
//! 1304 arms (`player_gore_d`). Every gate ALWAYS draws (the C# `if`s run
//! unconditionally when the item-type gate matches).
//!
//! ## Scope — the dust-only arms (source order)
//!
//! | C# site | item | arm |
//! | --- | --- | --- |
//! | `:45219-45229` | 989 | Next(5) gate, type Next(3)→15/57/58, vel×0.2 |
//! | `:45230-45236` | 2880 | Next(2) gate, SelectRandom(226,229), noGravity |
//! | `:45237-45244` | 44/45/103/104, 46 | Next(15) gate, type 14 |
//! | `:45245-45255` | 273/675 | Next(5) type-14 gate + always type-27 |
//! | `:45256-45260` | 723 | Next(2) gate, type 64, noGravity |
//! | `:45283-45292` | 190 / 213/5295 | always type-40 / type-3, noGravity |
//! | `:45293-45301` | 121 | 2× swung-path type-6 perfect dusts |
//! | `:45302-45306` | 122/217 | always type-6, noGravity |
//! | `:45307-45312` | 155 | always type-172, noGravity, vel×0.1 |
//! | `:45313-45318` | 676 | Next(3) gate, type 67, noGravity, vel×0.2 |
//! | `:45319-45325` | 3063 | always type-66, hslToRgb colour, vel/2 |
//! | `:45326-45332` | 3823 | always type-6 direct, noGravity, vel×2, fadeIn 0.9 |
//! | `:45333-45338` | 724 | Next(5) gate, type 67, noGravity, vel×0.2 |
//! | `:45339-45356` | 795-802 | 2× swung-path type-5 + Next(20) type-115 |
//! | `:45357-45373` | 367 | Next(3) type-57 + Next(4) type-43 gates |
//! | `:45387-45393` | frostBurn melee | Next(2) gate, type 135 |
//! | `:45394-45486` | meleeEnchant 1-6/8 | the non-7 enchant rows |
//! | `:45488-45494` | magmaStone melee | Next(3)!=0 gate, type 6 |
//!
//! ## RNG contract (the player tick's `Main.rand` stream)
//!
//! Every `NewDust` draws the 6 default-block internals (position X/Y
//! `Next(w-4)`/`Next(h-4)`, velocity X/Y `Next(-20,21)`, frame row
//! `Next(3)`, scale `Next(-20,21)`), plus the `Dust.cs:221-226` per-type tweak
//! (+1 `Next(-10,6)`) for types 6, 75, 135, 169, 59..=65 (incl. 64) and the
//! other ids listed there; 57/58/67/172 have NO NewDust tweak (their type
//! checks are in UpdateDust/Draw, not NewDust) — the pool owns the tweak. The
//! argument draws (the type
//! pick, the swung-path `NextFloat`) ride BEFORE the internals (C#
//! left-to-right). The post-spawn writes are arithmetic (no draws) except
//! the 3063 `hslToRgb(NextFloat())` colour and the 795-802 scale
//! `NextFloat` + the 121/795-802 swung-path `NextFloat`.
//!
//! ## Documented drops / stand-ins
//!
//! * The melee enchant/frostBurn/magmaStone gates read the C#
//!   `sItem.melee && !sItem.noMelee && !sItem.noUseGraphic` triple
//!   (`Player.cs:45387`/`:45394`/`:45488`); `noMelee`/`noUseGraphic` ARE the
//!   generated `ItemDef.no_melee`/`.no_use_graphic` columns
//!   (`itemdata.rs:205,208`) and `item::no_melee` / `item::no_use_graphic`
//!   simply read them (`item.rs:125/113`). The `:45379-45386` phase-color
//!   AddLight arm is the light lane's (skipped). The `:45499-45517`
//!   mount-62-65 AddLight + type-306 dust: the AddLight half rides
//!   `player_lights_b`'s `chillet_swing_light`; the dust half is
//!   [`chillet_mount_swing_dust`], called from
//!   `world_sim::editing::item_use_visuals_tick` after its 1304 arm (the C#
//!   order, a08-pdu01-2).
//! * The swung-path arms (121, 795-802) read `GetPointOnSwungItemPath`
//!   (`melee_swing::point_on_swung_item_path`, `Player.cs:45205-45215`)
//!   with the caller's `itemRotation`/`itemLocation`/`itemScale`; the
//!   `gravDir` is the port's normal 1f. The result passes through
//!   `RotatedRelativePoint` (`Player.cs:4214-4238`, `:45214`) via the
//!   [`SwungPathPose`] snapshot (rotation, mount offset, `gfxOffY`,
//!   sleeping/sitting offsets).
//! * `Main.hslToRgb` (`Main.cs:49221`) is `ui::color::hsl_to_rgb` (the
//!   byte-exact single banker's rounding); the 3063 colour writes the
//!   result as sRGB bytes (alpha 255 — the 3-arg C# overload defaults
//!   `a = byte.MaxValue`).

use glam::Vec2;
use tr_core::dust_table::lerp_color;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// The `Player.RotatedRelativePoint(pos)` (`Player.cs:4212-4239`) inputs for
/// the swung-path dust arms (`:45214`): the default `reverseRotation = false`,
/// `addGfxOffY = true`, `pushFromOriginHack = 0`. `Default` is the identity
/// (no rotation, no gfx offset, no mount/sit/sleep offset).
#[derive(Clone, Copy, Debug, Default)]
pub struct SwungPathPose {
    /// `fullRotation`, or 0 while sleeping (`:4214-4218`).
    pub rotation: f32,
    /// `Bottom` = `(x + width/2, y + height)`.
    pub bottom: [f32; 2],
    /// `Player.gfxOffY`.
    pub gfx_off_y: f32,
    /// `mount.PlayerOffset` (`num2 = PlayerOffset / 2 + 4`, `:4220`).
    pub mount_player_offset: i32,
    /// `GetSleepingOffsetInfo` / `GetSittingOffsetInfo` offset added after
    /// the rotation (`:4228-4237`), zero when neither.
    pub pose_offset: [f32; 2],
}

impl SwungPathPose {
    /// Snapshot the pose from the live player.
    pub fn from_player(p: &crate::player::Player) -> Self {
        let mut pose_offset = [0.0f32, 0.0];
        if p.sleeping {
            // `sleeping.GetSleepingOffsetInfo` (`PlayerSleepingHelper.cs:33-43`):
            // `visualOffsetOfBedBase * Directions` (X mirrored to the facing).
            let off = crate::render::player_layers::bed_visual_offset(p.sleeping_style);
            pose_offset[0] += p.facing as f32 * off[0];
            pose_offset[1] += off[1];
        }
        if p.sitting {
            // `sitting.GetSittingOffsetInfo` (`:4233-4236`).
            pose_offset[0] += p.seat_pos_offset.0;
            pose_offset[1] += p.seat_pos_offset.1 + p.seat_y_offset as f32;
        }
        Self {
            rotation: if p.sleeping { 0.0 } else { p.full_rotation },
            bottom: [p.x + p.width * 0.5, p.y + p.height],
            gfx_off_y: p.gfx_off_y,
            mount_player_offset: p.mount.player_offset(),
            pose_offset,
        }
    }

    /// `Player.RotatedRelativePoint(pos)` (`Player.cs:4212-4239`). The rotations
    /// use the C# `RotatedBy` (double cos/sin of the widened f32 angle, cast
    /// to f32 before the products — `rotate` below).
    pub(crate) fn rotated_relative_point(&self, pos: [f32; 2]) -> [f32; 2] {
        let num = self.rotation;
        // `Vector2 vector = Bottom + new Vector2(0f, gfxOffY)`.
        let pivot = Vec2::new(self.bottom[0], self.bottom[1] + self.gfx_off_y);
        // `int num2 = mount.PlayerOffset / 2 + 4` (integer division).
        let num2 = (self.mount_player_offset / 2 + 4) as f32;
        let vector2 = Vec2::new(0.0, -num2) + rotate(Vec2::new(0.0, num2), num);
        // `if (addGfxOffY) pos.Y += gfxOffY`.
        let mut p = Vec2::new(pos[0], pos[1] + self.gfx_off_y);
        p = pivot + rotate(p - pivot, num) + vector2;
        p += Vec2::new(self.pose_offset[0], self.pose_offset[1]);
        [p.x, p.y]
    }
}

/// The item-use snapshot the dust arms read — the same `itemRectangle` +
/// direction/velocity the gore lane's `ItemUseGoreState` carries, plus the
/// swung-path inputs (the 121/795-802 arms) and the melee enchant flags.
#[derive(Clone, Copy, Debug)]
pub struct ItemUseDustState {
    /// `itemRectangle` top-left + size.
    pub rect_x: f32,
    pub rect_y: f32,
    pub rect_w: i32,
    pub rect_h: i32,
    /// `base.direction` / `base.velocity`.
    pub direction: i32,
    pub vx: f32,
    pub vy: f32,
    /// The swung-path inputs (`GetPointOnSwungItemPath`): the held item's
    /// `itemRotation`, `itemLocation`, the adjusted scale, `gravDir`.
    pub item_rotation: f32,
    pub item_location: [f32; 2],
    pub item_scale: f32,
    pub grav_dir: f32,
    /// `Player.RotatedRelativePoint`'s pose inputs (`Player.cs:4212-4239`),
    /// applied to the swung-path point (`:45214`).
    pub pose: SwungPathPose,
    /// `Player.meleeEnchant` (the flask rows), `frostBurn`, `magmaStone`.
    pub melee_enchant: u8,
    pub frost_burn: bool,
    pub magma_stone: bool,
    /// `sItem.melee` (the enchant/frostBurn/magmaStone gates read it).
    pub melee: bool,
    /// `sItem.noMelee` (`Item.cs:262`): no melee contact damage — the
    /// frostBurn/meleeEnchant/magmaStone dust gates skip it.
    pub no_melee: bool,
    /// `sItem.noUseGraphic` (`Item.cs:260`): no held-item sprite — the same
    /// three gates skip it (`Item.no_use_graphic`).
    pub no_use_graphic: bool,
}

impl ItemUseDustState {
    fn top_left(&self) -> Vec2 {
        Vec2::new(self.rect_x, self.rect_y)
    }
    /// The C# melee-dust gate triple (`:45387`/`:45394`/`:45488`):
    /// `sItem.melee && !sItem.noMelee && !sItem.noUseGraphic`.
    fn melee_contact(&self) -> bool {
        self.melee && !self.no_melee && !self.no_use_graphic
    }
    /// The `base.velocity.X * 0.2 + direction*3` / `base.velocity.Y * 0.2`
    /// speed the melee dust arms pass (`:45251` etc.).
    fn melee_speed(&self) -> (f32, f32) {
        (
            self.vx * 0.2 + (self.direction * 3) as f32,
            self.vy * 0.2,
        )
    }
}

/// `Player.ItemCheck_EmitUseVisuals`' dust-only item arms BEFORE the gore
/// lane's 65/3065 arms (`Player.cs:45219-45260`): the 989/2880/44-46/103/
/// 104/273/675/723 arms, in the C# arm order. Every gate ALWAYS draws.
pub fn item_use_dust_pre(
    kind: u16,
    state: &ItemUseDustState,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let tl = state.top_left();
    let (w, h) = (state.rect_w, state.rect_h);
    let dir2 = (state.direction * 2) as f32;
    // `:45219-45229` — item 989 (the Enchanted Sword): Next(5) gate, type
    // Next(3)→15/57/58, speedX direction*2, alpha 150, scale 1.3, vel×0.2.
    if kind == 989 && rng.next_max(5) == 0 {
        let ty = match rng.next_max(3) {
            0 => 15,
            1 => 57,
            _ => 58,
        };
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, ty, dir2, 0.0, 150, Color::default(), 1.3);
        dust.slot_mut(idx).velocity *= 0.2;
    }
    // `:45230-45236` — item 2880: Next(2) gate, SelectRandom(226,229),
    // noGravity, vel×0.2.
    if kind == 2880 && rng.next_max(2) == 0 {
        let ty = [226i32, 229][rng.next_max(2) as usize];
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, ty, dir2, 0.0, 150, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.velocity *= 0.2;
        d.no_gravity = true;
    }
    // `:45237-45240` — items 44/45/103/104: Next(15) gate, type 14, scale 1.3.
    if matches!(kind, 44 | 45 | 103 | 104) && rng.next_max(15) == 0 {
        dust.new_dust(rng, ctx, world, tl, w, h, 14, dir2, 0.0, 150, Color::default(), 1.3);
    }
    // `:45241-45244` — item 46: Next(15) gate, type 14, scale 1.3.
    if kind == 46 && rng.next_max(15) == 0 {
        dust.new_dust(rng, ctx, world, tl, w, h, 14, dir2, 0.0, 150, Color::default(), 1.3);
    }
    // `:45245-45255` — items 273/675 (the Night's Edge / True Night's Edge):
    // the Next(5) type-14 gate (scale 1.4) THEN the always type-27 dust
    // (melee speed, alpha 100, scale 1.2, noGravity, vel/2).
    if matches!(kind, 273 | 675) {
        if rng.next_max(5) == 0 {
            dust.new_dust(rng, ctx, world, tl, w, h, 14, dir2, 0.0, 150, Color::default(), 1.4);
        }
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 27, sx, sy, 100, Color::default(), 1.2);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity.x /= 2.0;
        d.velocity.y /= 2.0;
    }
    // `:45256-45260` — item 723 (the Terra Blade): Next(2) gate, type 64,
    // alpha 150, scale 1.2, noGravity.
    if kind == 723 && rng.next_max(2) == 0 {
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 64, 0.0, 0.0, 150, Color::default(), 1.2);
        dust.slot_mut(idx).no_gravity = true;
    }
}

/// `Player.ItemCheck_EmitUseVisuals`' dust-only item arms AFTER the gore
/// lane's 65/3065 arms and BEFORE its enchant-7/1304 arms (`Player.cs:
/// 45283-45456`): the 190/213/5295/121/122/217/155/676/3063/3823/724/
/// 795-802/367 arms + frostBurn + the meleeEnchant 1-6 rows. Every gate
/// ALWAYS draws.
pub fn item_use_dust_post(
    kind: u16,
    state: &ItemUseDustState,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let tl = state.top_left();
    let (w, h) = (state.rect_w, state.rect_h);
    // `:45283-45292` — item 190 (the Blade of Grass) / 213/5295 (the Staff
    // of Regrowth / Acorn Axe): always type-40 / type-3, melee speed,
    // alpha 0, scale 1.2, noGravity. The else-if: 190 first, then 213/5295.
    if kind == 190 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 40, sx, sy, 0, Color::default(), 1.2);
        dust.slot_mut(idx).no_gravity = true;
    } else if matches!(kind, 213 | 5295) {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 3, sx, sy, 0, Color::default(), 1.2);
        dust.slot_mut(idx).no_gravity = true;
    }
    // `:45293-45301` — item 121 (the Muramasa): 2× swung-path type-6 perfect
    // dusts, the outward direction rotated PI/2*direction*gravDir ×4,
    // alpha 100, scale 2.5, noGravity.
    if kind == 121 {
        for _ in 0..2 {
            let t = 0.2 + 0.8 * rng.next_float();
            let (loc, outward) = crate::melee_swing::point_on_swung_item_path(
                70.0, 70.0, t, state.item_scale, state.item_rotation,
                state.item_location, state.direction, state.grav_dir, 0.0,
            );
            // `GetPointOnSwungItemPath` ends with `RotatedRelativePoint`
            // (`Player.cs:45214`, `:4212-4239`): the pose adds `gfxOffY`,
            // fullRotation, the mount offset and the sleep/sit offsets.
            let loc = state.pose.rotated_relative_point(loc);
            let angle = std::f32::consts::FRAC_PI_2 * state.direction as f32 * state.grav_dir;
            let vel = rotate(Vec2::new(outward[0], outward[1]), angle) * 4.0;
            let idx = dust.new_dust_perfect(
                rng, ctx, world, Vec2::new(loc[0], loc[1]), 6, Some(vel), 100, Color::default(), 2.5,
            );
            dust.slot_mut(idx).no_gravity = true;
        }
    }
    // `:45302-45306` — items 122/217 (the Fiery Greatsword / Volcano): always
    // type-6, melee speed, alpha 100, scale 1.9, noGravity.
    if matches!(kind, 122 | 217) {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 6, sx, sy, 100, Color::default(), 1.9);
        dust.slot_mut(idx).no_gravity = true;
    }
    // `:45307-45312` — item 155 (the Light's Bane): always type-172, melee
    // speed, alpha 100, scale 0.9, noGravity, vel×0.1.
    if kind == 155 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 172, sx, sy, 100, Color::default(), 0.9);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.1;
    }
    // `:45313-45318` — item 676 (the True Excalibur): Next(3) gate, type 67,
    // melee speed, alpha 90, scale 1.5, noGravity, vel×0.2.
    if kind == 676 && rng.next_max(3) == 0 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 67, sx, sy, 90, Color::default(), 1.5);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.2;
    }
    // `:45319-45325` — item 3063: always type-66, alpha 150,
    // Color.Transparent, scale 0.85, then the hslToRgb(NextFloat(),1,0.5)
    // colour, noGravity, vel/2.
    if kind == 3063 {
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 66, 0.0, 0.0, 150, Color::TRANSPARENT, 0.85);
        let hue = rng.next_float();
        // `Main.hslToRgb(NextFloat(), 1, 0.5)` — the byte-exact UI helper
        // (single banker's rounding, `ui/color.rs:85`), alpha 255 (the
        // 3-arg C# overload defaults `a = byte.MaxValue`).
        let rgb = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
        let d = dust.slot_mut(idx);
        d.color = Color::new(rgb[0], rgb[1], rgb[2], rgb[3]);
        d.no_gravity = true;
        d.velocity /= 2.0;
    }
    // `:45326-45332` — item 3823: always type-6 DIRECT, melee speed, alpha
    // 100, Color.Transparent, scale 0.7, noGravity, vel×2, fadeIn 0.9.
    if kind == 3823 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust_direct(rng, ctx, world, tl, w, h, 6, sx, sy, 100, Color::TRANSPARENT, 0.7);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 2.0;
        d.fade_in = 0.9;
    }
    // `:45333-45338` — item 724 (the Ice Blade): Next(5) gate, type 67,
    // melee speed, alpha 90, scale 1.5, noGravity, vel×0.2.
    if kind == 724 && rng.next_max(5) == 0 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 67, sx, sy, 90, Color::default(), 1.5);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.2;
    }
    // `:45339-45356` — items 795-802: 2× swung-path type-5 perfect dusts
    // (scale 0.7+NextFloat*0.6) + the Next(20) type-115 gate (melee speed,
    // alpha 140, scale 0.7, position overwritten to the path point, fadeIn
    // 1.2, noGravity, vel×0.25 + vector*5).
    if (795..=802).contains(&kind) {
        for _ in 0..2 {
            let t = 0.2 + 0.8 * rng.next_float();
            let (loc, outward) = crate::melee_swing::point_on_swung_item_path(
                60.0, 60.0, t, state.item_scale, state.item_rotation,
                state.item_location, state.direction, state.grav_dir, 0.0,
            );
            // `GetPointOnSwungItemPath` ends with `RotatedRelativePoint`
            // (`Player.cs:45214`, `:4212-4239`).
            let loc = state.pose.rotated_relative_point(loc);
            let angle = std::f32::consts::FRAC_PI_2 * state.direction as f32 * state.grav_dir;
            let vector = rotate(Vec2::new(outward[0], outward[1]), angle);
            let scale = 0.7 + rng.next_float() * 0.6;
            dust.new_dust_perfect(
                rng, ctx, world, Vec2::new(loc[0], loc[1]), 5, Some(vector * 2.0), 100, Color::default(), scale,
            );
            if rng.next_max(20) == 0 {
                let (sx, sy) = state.melee_speed();
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 115, sx, sy, 140, Color::default(), 0.7);
                let d = dust.slot_mut(idx);
                d.position = Vec2::new(loc[0], loc[1]);
                d.fade_in = 1.2;
                d.no_gravity = true;
                d.velocity *= 0.25;
                d.velocity += vector * 5.0;
            }
        }
    }
    // `:45357-45373` — item 367: the Next(3) type-57 gate (melee speed,
    // alpha 100, scale 1.1, noGravity, vel/2, +direction*2 X) THEN the
    // Next(4) type-43 gate (alpha 254, scale 0.3, vel×0). The `else if
    // (type != 368)` is a no-op (the decompiler's dead `_ = sItem.type`).
    if kind == 367 {
        if rng.next_max(3) == 0 {
            let (sx, sy) = state.melee_speed();
            let idx = dust.new_dust(rng, ctx, world, tl, w, h, 57, sx, sy, 100, Color::default(), 1.1);
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x /= 2.0;
            d.velocity.y /= 2.0;
            d.velocity.x += (state.direction * 2) as f32;
        }
        if rng.next_max(4) == 0 {
            let idx = dust.new_dust(rng, ctx, world, tl, w, h, 43, 0.0, 0.0, 254, Color::default(), 0.3);
            dust.slot_mut(idx).velocity *= 0.0;
        }
    }
    // (The `:45379-45386` phase-color AddLight arm is the light lane's.)
    // `:45387-45393` — frostBurn melee: Next(2) gate, type 135, melee speed,
    // alpha 100, scale 2.5, noGravity, vel×0.7, vel.Y -= 0.5.
    if state.frost_burn && state.melee_contact() && rng.next_max(2) == 0 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 135, sx, sy, 100, Color::default(), 2.5);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.7;
        d.velocity.y -= 0.5;
    }
    // `:45394-45456` — the meleeEnchant ladder's 1-6 rows (the gore lane
    // owns 7, which runs after this in the caller; 8 runs in the tail).
    if state.melee_contact() && state.melee_enchant > 0 && state.melee_enchant <= 6 {
        enchant_dust_rows(state, dust, ctx, rng, world);
    }
}

/// `Player.ItemCheck_EmitUseVisuals`' dust-only TAIL after the gore lane's
/// enchant-7 arm and BEFORE its 1304 arm (`Player.cs:45480-45494`): the
/// meleeEnchant-8 row + the magmaStone arm. Every gate ALWAYS draws.
pub fn item_use_dust_tail(
    state: &ItemUseDustState,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let tl = state.top_left();
    let (w, h) = (state.rect_w, state.rect_h);
    // `:45480-45486` — enchant 8 (the type-46 row): Next(4) gate, type 46,
    // alpha 100, noGravity, fadeIn 1.5, vel×0.25.
    if state.melee_contact() && state.melee_enchant == 8 && rng.next_max(4) == 0 {
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 46, 0.0, 0.0, 100, Color::default(), 1.0);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.fade_in = 1.5;
        d.velocity *= 0.25;
    }
    // `:45488-45494` — magmaStone melee: Next(3)!=0 gate, type 6, melee
    // speed, alpha 100, scale 2.5, noGravity, vel.X×2, vel.Y×2.
    if state.magma_stone && state.melee_contact() && rng.next_max(3) != 0 {
        let (sx, sy) = state.melee_speed();
        let idx = dust.new_dust(rng, ctx, world, tl, w, h, 6, sx, sy, 100, Color::default(), 2.5);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity.x *= 2.0;
        d.velocity.y *= 2.0;
    }
    // `:45499-45517` — the mount-62-65 AddLight + type-306 dust: the light
    // half is `player_lights_b::chillet_swing_light`, the dust half is
    // [`chillet_mount_swing_dust`] (called by the same caller, after its 1304
    // arm).
}

/// `Player.ItemCheck_EmitUseVisuals`' mount arm (`Player.cs:45499-45517`):
/// the Chillet-style mounts 62-65 swing dust. The C# gate is
/// `!mount.Active || (mount.Type != 62 && ... != 65) || !sItem.melee ||
/// sItem.noMelee || sItem.noUseGraphic` → return; then the `Next(3) != 0`
/// spawn of a type-306 `NewDust` at the item rectangle with the melee speed,
/// `noGravity`, `velocity *= 0.2`, and a `NextFloat()^3` white lerp from the
/// mount's base colour (63/65 take the warm `(1, 0.7, 0.5)`). The AddLight
/// half already rides `player_lights_b::chillet_swing_light`; the caller is
/// `world_sim::editing::item_use_visuals_tick` (after its 1304 arm, the C#
/// order — `:45495-45499`), wired in a08-pdu01-2.
pub fn chillet_mount_swing_dust(
    mount_active: bool,
    mount_kind: i32,
    state: &ItemUseDustState,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    // `:45499-45502` — the mount/melee gate (the C# early return).
    if !mount_active || !(62..=65).contains(&mount_kind) || !state.melee_contact() {
        return;
    }
    // `:45505` — `if (Main.rand.Next(3) != 0)` SPAWNS: the non-zero roll
    // opens the gate and the two zero rolls return. The draw happens only
    // past the mount gate, so a non-Chillet use must not roll it.
    if rng.next_max(3) == 0 {
        return;
    }
    // `:45507` — `Dust.NewDust(itemRectangle, 306, velocity.X*0.2f +
    // direction*3, velocity.Y*0.2f, 100, default, 1.25f)`; the rect and
    // velocity ride the shared state (the same `:45251` melee speed).
    let (sx, sy) = state.melee_speed();
    let tl = state.top_left();
    let idx = dust.new_dust(
        rng,
        ctx,
        world,
        tl,
        state.rect_w,
        state.rect_h,
        306,
        sx,
        sy,
        100,
        Color::default(),
        1.25,
    );
    // `:45508-45510` — noGravity, then `velocity *= 0.2f` on both axes.
    let d = dust.slot_mut(idx);
    d.no_gravity = true;
    d.velocity *= 0.2;
    // `:45511-45516` — `num29 = NextFloat()`; the colour lerps white by
    // `num29^3` from the mount's base (`63`/`65` warm, else violet). The
    // base is `new Color(0.9f, 0.7f, 1f)` / `(1f, 0.7f, 0.5f)` — the
    // ctor's truncating `*255` → (229, 178, 255) / (255, 178, 127).
    let num29 = rng.next_float();
    let t = num29 * num29 * num29;
    let base = if mount_kind == 63 || mount_kind == 65 {
        Color::new(255, 178, 127, 255)
    } else {
        Color::new(229, 178, 255, 255)
    };
    d.color = lerp_color(base, Color::WHITE, t);
}

/// `ItemCheck_ApplyUseStyle`'s useStyle-12 Sparkle Guitar tail
/// (`Player.cs:52037-52068`): item 4715 (the Stellar Tune) at the
/// `CompositeArmStretchAmount.ThreeQuarters` stretch (`num35` in
/// `(0.25, 0.5]` or `(1.5, 1.75]`, `:52009-52028`) spawns one type-228
/// `NewDustPerfect` with a `NextVector2CircularEdge(1, 1)` velocity, then two
/// 2-step loops each gated on `Main.rand.Next(3) == 0` spawning type 278
/// (alpha 150, scale 0.45) — the first HotPink, the second Gold.
#[allow(clippy::too_many_arguments)]
pub fn stellar_tune_use_dust(
    kind: u16,
    use_style: u8,
    anim: i32,
    anim_max: i32,
    direction: i32,
    item_location: [f32; 2],
    frame_w: f32,
    frame_h: f32,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    // `:52037` — the live player only: `!isDisplayDollOrInanimate &&
    // sItem.type == 4715 && compositeArmStretchAmount3 == ThreeQuarters`.
    if kind != 4715 || use_style != 12 || anim_max <= 0 {
        return;
    }
    let num35 = (1.0 - anim as f32 / anim_max as f32) * 2.0;
    let three_quarters = (num35 > 0.25 && num35 <= 0.5) || (num35 > 1.5 && num35 <= 1.75);
    if !three_quarters {
        return;
    }
    // `:52041` — `itemLocation + new Vector2(heldItemFrame.Width,
    // -heldItemFrame.Height) * new Vector2(direction, gravDir) * 0.3f`.
    let vector10 = Vec2::new(item_location[0], item_location[1])
        + Vec2::new(frame_w, -frame_h) * Vec2::new(direction as f32, 1.0) * 0.3;
    // `:52042-52045` — `Dust.NewDustPerfect(vector10, 228,
    // Main.rand.NextVector2CircularEdge(1f, 1f))`; the velocity argument draws
    // BEFORE the NewDust internals (C# argument evaluation order).
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    let edge = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    let idx = dust.new_dust_perfect(rng, ctx, world, vector10, 228, Some(edge), 0, Color::default(), 1.0);
    let d = dust.slot_mut(idx);
    d.no_gravity = true;
    d.no_light = true;
    d.velocity *= 2.0;
    let num37 = 0.5f32;
    let half_pi = std::f32::consts::FRAC_PI_2;
    let full = std::f32::consts::PI * 2.0;
    // `:52047-52057` — the HotPink ring (`num38` = 0, 0.5).
    for step in 0..2 {
        if rng.next_max(3) != 0 {
            continue;
        }
        let num38 = step as f32 * 0.5;
        let ang = num38 * full + rng.next_float() * num37 - num37 * 0.5 + half_pi;
        let speed = 2.0 + rng.next_float() * 1.0;
        let vel = rotate(Vec2::new(0.0, 1.0), ang) * speed;
        let color = lerp_color(
            Color::WHITE,
            Color::new(255, 105, 180, 255),
            rng.next_float() * 0.5 + 0.5,
        );
        let idx = dust.new_dust_perfect(rng, ctx, world, vector10, 278, Some(vel), 150, color, 0.45);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.5;
        d.position += d.velocity * 6.0;
    }
    // `:52058-52068` — the Gold ring (`num39` = 0, 0.5).
    for step in 0..2 {
        if rng.next_max(3) != 0 {
            continue;
        }
        let num39 = step as f32 * 0.5;
        let ang = num39 * full + rng.next_float() * num37 - num37 * 0.5 + half_pi;
        let speed = 0.5 + rng.next_float() * 1.0;
        let vel = rotate(Vec2::new(0.0, 1.0), ang) * speed;
        let color = lerp_color(
            Color::WHITE,
            Color::new(255, 215, 0, 255),
            rng.next_float() * 0.5 + 0.5,
        );
        let idx = dust.new_dust_perfect(rng, ctx, world, vector10, 278, Some(vel), 150, color, 0.45);
        let d = dust.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 0.5;
        d.position += d.velocity * 6.0;
    }
}

/// The meleeEnchant ladder's dust-only rows (`Player.cs:45396-45486`),
/// excluding 7 (the gore lane's `enchant7_use_gore`). Each row's gate
/// ALWAYS draws when the enchant value matches.
fn enchant_dust_rows(
    state: &ItemUseDustState,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let tl = state.top_left();
    let (w, h) = (state.rect_w, state.rect_h);
    let (sx, sy) = state.melee_speed();
    match state.melee_enchant {
        // `:45396-45405` — enchant 1 (Venom): Next(3) gate, type 171, alpha
        // 100, noGravity, fadeIn 1.5, vel×0.25.
        1 => {
            if rng.next_max(3) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 171, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.fade_in = 1.5;
                d.velocity *= 0.25;
            }
        }
        // `:45406-45415` — enchant 2 (Cursed Flames): Next(2) gate, type 75,
        // melee speed, alpha 100, scale 2.5, noGravity, vel×0.7, vel.Y-=0.5.
        2 => {
            if rng.next_max(2) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 75, sx, sy, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.7;
                d.velocity.y -= 0.5;
            }
        }
        // `:45416-45425` — enchant 3 (Fire): Next(2) gate, type 6, melee
        // speed, alpha 100, scale 2.5, noGravity, vel×0.7, vel.Y-=0.5.
        3 => {
            if rng.next_max(2) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 6, sx, sy, 100, Color::default(), 2.5);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.7;
                d.velocity.y -= 0.5;
            }
        }
        // `:45426-45436` — enchant 4 (Frost): Next(2) gate, type 57, melee
        // speed, alpha 100, scale 1.1, noGravity, vel/2.
        4 => {
            if rng.next_max(2) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 57, sx, sy, 100, Color::default(), 1.1);
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity.x /= 2.0;
                d.velocity.y /= 2.0;
            }
        }
        // `:45437-45446` — enchant 5 (Confetti? no — the type-169 row):
        // Next(2) gate, type 169, alpha 100, vel.X+=direction, vel.Y+=0.2,
        // noGravity.
        5 => {
            if rng.next_max(2) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 169, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity.x += state.direction as f32;
                d.velocity.y += 0.2;
                d.no_gravity = true;
            }
        }
        // `:45447-45456` — enchant 6 (the type-135 row): Next(2) gate, type
        // 135, alpha 100, vel.X+=direction, vel.Y+=0.2, noGravity.
        6 => {
            if rng.next_max(2) == 0 {
                let idx = dust.new_dust(rng, ctx, world, tl, w, h, 135, 0.0, 0.0, 100, Color::default(), 1.0);
                let d = dust.slot_mut(idx);
                d.velocity.x += state.direction as f32;
                d.velocity.y += 0.2;
                d.no_gravity = true;
            }
        }
        // 7 is the gore lane's (enchant7_use_gore) — skipped here.
        // 8 runs in the tail (item_use_dust_tail), after the gore lane's
        // enchant-7 arm and before its 1304 arm — the C# order.
        _ => {}
    }
}

/// XNA `Vector2.RotatedBy` (`Utils.cs:1744-1753`): the rotation matrix
/// with the C# `(float)Math.Cos(radians)` / `(float)Math.Sin(radians)`
/// casts — cos/sin computed in double of the widened f32 angle, then cast
/// to f32 before the products/sums (all in f32). The swung-path arms
/// rotate the outward direction by `PI/2 * direction * gravDir`.
fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = (angle as f64).sin_cos();
    let (s, c) = (s as f32, c as f32);
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(melee: bool, no_melee: bool, no_use_graphic: bool) -> ItemUseDustState {
        ItemUseDustState {
            rect_x: 0.0,
            rect_y: 0.0,
            rect_w: 20,
            rect_h: 20,
            direction: 1,
            vx: 0.0,
            vy: 0.0,
            item_rotation: 0.0,
            item_location: [0.0, 0.0],
            item_scale: 1.0,
            grav_dir: 1.0,
            pose: SwungPathPose::default(),
            melee_enchant: 0,
            frost_burn: false,
            magma_stone: false,
            melee,
            no_melee,
            no_use_graphic,
        }
    }

    /// F8-5 — the three melee dust arms read the C# triple
    /// `sItem.melee && !sItem.noMelee && !sItem.noUseGraphic`
    /// (`Player.cs:45387`/`:45394`/`:45488`).
    #[test]
    fn f8_5_the_melee_dust_gate_requires_contact() {
        assert!(state(true, false, false).melee_contact());
        assert!(!state(false, false, false).melee_contact(), "non-melee");
        assert!(!state(true, true, false).melee_contact(), "noMelee");
        assert!(!state(true, false, true).melee_contact(), "noUseGraphic");
        assert!(!state(true, true, true).melee_contact());
    }

    /// F8-5 — the censuses behind the gate: Night's Edge 273 is a melee item
    /// with `noMelee = true` (`Item.cs:4053`, the 972 sword projectile owns
    /// the contact), the Iron Shortsword 6 has `noUseGraphic = true`
    /// (`:1453`), and the Iron Broadsword 4 is a plain contact sword.
    #[test]
    fn f8_5_the_no_melee_and_no_use_graphic_censuses_match_the_source() {
        assert!(crate::item::no_melee(273));
        assert!(!crate::item::no_melee(4));
        assert!(crate::item::no_use_graphic(6));
        assert!(!crate::item::no_use_graphic(4));
    }

    /// a08-pdu01-2 — the mount-62-65 swing dust (`Player.cs:45499-45517`):
    /// the mount/melee gate draws nothing, the `Next(3)` spawn gate, the
    /// type-306 payload (rect position, melee speed ×0.2, alpha 100), the
    /// `noGravity`, the `1 + Next(-20,21)*0.01` scale ×1.25, and the
    /// `NextFloat()^3` white lerp from the mount's base colour.
    #[test]
    fn a08_pdu01_2_the_chillet_mount_swing_dust_spawns_type_306() {
        let w = World::new("t".into(), 400, 240);
        let ctx = SpawnCtx {
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let st = ItemUseDustState {
            vx: 7.5,
            ..state(true, false, false)
        };
        let mut dust = DustPool::new();
        // `:45499-45502` — the mount / melee gate returns before any draw.
        let mut rng = UnifiedRandom::new(1);
        let mut control = UnifiedRandom::new(1);
        chillet_mount_swing_dust(false, 62, &st, &mut dust, &ctx, &mut rng, &w);
        chillet_mount_swing_dust(true, 61, &st, &mut dust, &ctx, &mut rng, &w);
        chillet_mount_swing_dust(true, 62, &state(false, false, false), &mut dust, &ctx, &mut rng, &w);
        chillet_mount_swing_dust(true, 62, &state(true, true, false), &mut dust, &ctx, &mut rng, &w);
        chillet_mount_swing_dust(true, 65, &state(true, false, true), &mut dust, &ctx, &mut rng, &w);
        assert!(dust.slots().iter().all(|d| !d.active), "the gate spawns nothing");
        assert_eq!(rng.next(), control.next(), "the gate draws nothing");
        // A seed whose `Next(3) != 0` opens the spawn gate (`:45505`).
        let mut seed = 2;
        while UnifiedRandom::new(seed).next_max(3) == 0 {
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut witness = UnifiedRandom::new(seed);
        witness.next_max(3); // the spawn gate.
        chillet_mount_swing_dust(true, 62, &st, &mut dust, &ctx, &mut rng, &w);
        let i = dust
            .slots()
            .iter()
            .position(|d| d.active)
            .expect("the arm spawned one dust");
        let d = *dust.slot(i);
        assert_eq!(d.dust_type, 306);
        assert_eq!(d.alpha, 100);
        assert!(d.no_gravity, "the C# sets noGravity (`:45508`)");
        // The default block's six draws, then the colour's NextFloat.
        let px = st.rect_x + witness.next_max(st.rect_w - 4) as f32 + 4.0;
        let py = st.rect_y + witness.next_max(st.rect_h - 4) as f32 + 4.0;
        let (sx, sy) = st.melee_speed();
        let vx = (witness.next_range(-20, 21) as f32 * 0.1 + sx) * 0.2;
        let vy = (witness.next_range(-20, 21) as f32 * 0.1 + sy) * 0.2;
        witness.next_max(3); // the frame row.
        let scale = (1.0 + witness.next_range(-20, 21) as f32 * 0.01) * 1.25;
        let num29 = witness.next_float();
        let t = num29 * num29 * num29;
        assert_eq!(d.position, Vec2::new(px, py));
        assert!((d.velocity.x - vx).abs() < 1e-6, "vx {} != {vx}", d.velocity.x);
        assert!((d.velocity.y - vy).abs() < 1e-6, "vy {} != {vy}", d.velocity.y);
        assert!((d.scale - scale).abs() < 1e-6, "scale {} != {scale}", d.scale);
        assert_eq!(
            d.color,
            lerp_color(Color::new(229, 178, 255, 255), Color::WHITE, t),
            "the 62/64 violet base lerps white by NextFloat^3"
        );
        // `:45513-45516` — mounts 63/65 take the warm base (same t).
        let mut warm = DustPool::new();
        let mut rng = UnifiedRandom::new(seed);
        chillet_mount_swing_dust(true, 63, &st, &mut warm, &ctx, &mut rng, &w);
        let wi = warm
            .slots()
            .iter()
            .position(|d| d.active)
            .expect("the warm arm spawned one dust");
        assert_eq!(
            warm.slot(wi).color,
            lerp_color(Color::new(255, 178, 127, 255), Color::WHITE, t),
            "the 63/65 warm base lerps white by NextFloat^3"
        );
    }

    /// c13875/c13876 — `GetPointOnSwungItemPath` passes its point through
    /// `RotatedRelativePoint` (`Player.cs:45214`, `:4212-4239`): the pose adds
    /// `gfxOffY` (`:4223-4226`) and rotates about `Bottom + (0, gfxOffY)` by
    /// `fullRotation` (`:4227`); the mount offset and the sleeping/sitting
    /// offsets follow.
    #[test]
    fn c13876_swung_path_pose_applies_gfx_off_y_and_rotation() {
        // No rotation: pure gfxOffY translation (at rest vector2 == 0).
        let rest = SwungPathPose {
            bottom: [110.0, 242.0],
            gfx_off_y: 6.0,
            ..SwungPathPose::default()
        };
        let p = rest.rotated_relative_point([120.0, 230.0]);
        assert_eq!(p, [120.0, 236.0], "gfxOffY adds to Y (`:4225`)");

        // Quarter turn about Bottom + (0, gfxOffY): the rotated delta is
        // (10,-12) -> (12,10), and `vector2 = (0,-num2) + (0,num2).RotatedBy(num)`
        // with the unmounted `mount.PlayerOffset == 0` (num2 = 0/2 + 4 = 4,
        // `:4220-4222`) adds (-4,-4): 110+12-4 = 118, 242+10-4 = 248.
        let turned = SwungPathPose {
            rotation: std::f32::consts::FRAC_PI_2,
            bottom: [110.0, 242.0],
            gfx_off_y: 0.0,
            ..SwungPathPose::default()
        };
        let q = turned.rotated_relative_point([120.0, 230.0]);
        // C# RotatedBy uses the f32-rounded PI/2 cos (~-4.37e-8), not exact 0.
        assert!((q[0] - 118.0).abs() < 1e-4, "x {q:?}");
        assert!((q[1] - 248.0).abs() < 1e-4, "y {q:?}");
        // A mount shifts num2 (`mount.PlayerOffset / 2 + 4`, integer div):
        // PlayerOffset = 8 -> num2 = 8 -> vector2 = (-8,-8) -> (114, 244).
        let mounted = SwungPathPose {
            mount_player_offset: 8,
            ..turned
        };
        let m = mounted.rotated_relative_point([120.0, 230.0]);
        assert!((m[0] - 114.0).abs() < 1e-4, "x {m:?}");
        assert!((m[1] - 244.0).abs() < 1e-4, "y {m:?}");

        // Sleeping: fullRotation is forced to 0 (`:4215-4218`), pose offset adds.
        let asleep = SwungPathPose {
            rotation: 0.0,
            bottom: [110.0, 242.0],
            pose_offset: [-11.0, 1.0],
            ..SwungPathPose::default()
        };
        assert_eq!(asleep.rotated_relative_point([120.0, 230.0]), [109.0, 231.0]);
    }

    /// c1444 — `Utils.cs:1744-1753` `RotatedBy`: the C# casts the double
    /// cos/sin to float (`float num = (float)Math.Cos(radians); float num2 =
    /// (float)Math.Sin(radians);`) before the f32 products/sums, so the
    /// matrix keeps the f32-rounded residual cosine of the widened f32
    /// `PI/2` (~-4.371139e-8: the f32 `FRAC_PI_2` 1.5707964 is slightly
    /// above the true pi/2, so its cosine is negative), not the f64
    /// 6.123e-17.
    #[test]
    fn c1444_rotate_casts_cos_sin_to_f32_before_the_products() {
        let angle = std::f32::consts::FRAC_PI_2;
        let s32 = (angle as f64).sin() as f32;
        let c32 = (angle as f64).cos() as f32;
        assert_eq!(s32, 1.0, "the widened f32 PI/2 sine rounds to 1.0f");
        assert!(
            (c32 + 4.371139e-8).abs() < 1e-13,
            "the widened f32 PI/2 cosine is ~-4.371139e-8, got {c32}"
        );
        let v = Vec2::new(0.7f32, -0.3f32);
        let want = Vec2::new(v.x * c32 - v.y * s32, v.x * s32 + v.y * c32);
        assert_eq!(rotate(v, angle), want, "f32 matrix after the cast");
        // The swung arms' angle for direction/gravDir ±1 is ±PI/2.
        let r = rotate(Vec2::new(1.0, 0.0), angle);
        assert_eq!(r, Vec2::new(c32, s32));
        let neg = rotate(Vec2::new(1.0, 0.0), -angle);
        assert_eq!(neg, Vec2::new(c32, -s32));
    }
}
