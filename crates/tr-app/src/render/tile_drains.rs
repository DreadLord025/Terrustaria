//! W4-g31 — TileDrawing pass 4: the DEFERRED BUCKET DRAINS. C#'s `Draw`
//! classifies each cell and registers a special point instead of drawing it
//! inline (the g30 switch, `TileDrawing.cs:534-723`); `PostDrawTiles(false)`
//! (`:419-447`) then drains the eleven `TileCounterType` buckets in a fixed
//! order, each pass walking its own `_specialPositions[N]` list. This module
//! ports the MISSING drain bodies + the per-bucket drivers.
//!
//! All bare `:N` line citations in this file refer to
//! `decompiled/Terraria/GameContent/Drawing/TileDrawing.cs` (1.4.6.2)
//! unless another file is named.
//!
//! The pass family: g28 (pass 1) owns the quality-light tier rebuild
//! (`tr-render::quality_light`); g29 (pass 2) owns the `Draw` orchestration
//! structure (`render/tile_pass.rs`); g30 (pass 3) owns the classification
//! switch + the `SpecialPoints` registry (`render/special_points.rs`); g32
//! (pass 5) owns the orchestration + the `PostDrawTiles` ORDER
//! (`render/tile_draw_pass.rs`). g29's module doc assigns the deferred bucket
//! drains to "g31/g32 (passes 4-5)"; g32 took the order/structure, so THIS
//! module (g31, pass 4) owns the drain BODIES.
//!
//! UNION-EXEC (docs/UNION-CONTRACT-tilepass.md §1.4, this branch): the g29/
//! g30/g32 siblings are landed here, so the mechanical binds are IN:
//! * the `BUCKET_*` constants keep-one onto g30's `TileCounterType as
//!   usize` (single source of truth, values verified identical 0..10);
//! * the drivers take `&[Vec<(i32, i32)>; 11]` — the caller passes
//!   `&g30_reg.buckets` directly ([`DrainBuckets`] stays as the owned
//!   witness fixture);
//! * [`drain_one_pass`] is the per-pass dispatch the g29
//!   `post_draw_tiles` driver binds each of its ten nature steps through
//!   ([`drain_pass_for_post_step`] maps the 12-step `PostDrawStep` enum;
//!   `EndBatch`/`NatureAfterAllObjects`/the two TE passes map to `None` —
//!   the g32 `None`-arm fold); [`post_draw_drain_order`] is the thin
//!   frozen-order loop over it, ONE shared `_rand` in pass order;
//! * the per-cell light seam ([`DrainCellLight`]) still binds to d56's
//!   `tr-render::animated_tiles` at the d-lane merge (not on main);
//!   [`PortedBodyDrain`] binds to the on-main `foliage.rs`/`vines.rs`/
//!   `pylons.rs` passes at the tiles.rs wiring (they need the renderer).
//!
//! What is ported here (research/09 rows 10-12, the MISSING drains):
//! * [`drain_multi_tile_vines`] — `DrawMultiTileVines` (`:9016-9075`) + the
//!   per-type size table, delegating to [`multi_tile_vines_in_wind`].
//! * [`multi_tile_vines_in_wind`] — `DrawMultiTileVinesInWind`
//!   (`:9434-9807`): the platform lift, the 34/126 + 42 style tables, the
//!   per-cell wind transform, the 660 fairy-jar / 698 dead-cells-jar arms and
//!   the shared-seed flame tail.
//! * [`drain_multi_tile_grass`] — `DrawMultiTileGrass` (`:8925-8992`) + the
//!   size table + [`climb_cat_tail`] (`:8994-9014`).
//! * [`multi_tile_grass_in_wind`] — `DrawMultiTileGrassInWind`
//!   (`:9107-9223`): the sunflower glow latch + the 493 golf-flag flip.
//! * [`drain_grass`] — `DrawGrass` (`:8507-8563`).
//! * [`drain_any_directional_grass`] — `DrawAnyDirectionalGrass`
//!   (`:8565-8662`): the four-direction origin/position switch.
//! * [`drain_reverse_vines`] + [`rising_vine_strip`] — `DrawReverseVines`
//!   (`:9092-9105`) / `DrawRisingVineStrip` (`:9328-9389`).
//! * The bucket-drain drivers for the already-ported sprite bodies (Trees /
//!   Vines / Pylons / Trophies / VoidLenses): [`post_draw_drain_order`] walks
//!   the registry points in C# order and hands each to a seam (the existing
//!   `foliage.rs` / `vines.rs` / `pylons.rs` passes bind at the merge).
//!
//! UNWIRED (the S1-G-1e / `special_tiles.rs:35` pattern): the `draw_tiles`
//! seam is contested by the in-flight tile-draw siblings (g28-g32, d56-d60).
//! The drains emit pure [`DrainSprite`] plans (no GPU), so the maths is
//! unit-testable; the wiring step resolves each plan's UV through
//! `render/tiles.rs::resolve_tile_frame` and pushes it — the sheet comes from
//! [`DrainSprite::sheet_kind`] (`dd.sheet_kind_override.unwrap_or(kind)`, the
//! `tiles.rs:1680` convention, so the 83→84 blooming-herb re-pick reaches the
//! drain path). Intended call sites:
//! * `app/frame/draw.rs` after the cached tile pass — run
//!   [`post_draw_drain_order`] over the g30 registry instead of the inline
//!   grass/vine/sunflower draws (`tiles.rs:671-751`, `838-851`).
//! * The per-cell light seam binds to d56's `animated_tiles`
//!   (`DrawAnimatedTile_AdjustForVisionChangers` `:8664-8737` +
//!   `DrawTiles_GetLightOverride` `:6747-6813` + `DrawTiles_EmitParticles`).
//!
//! Deviations (docs/ANALYSIS.md "The deferred bucket drains (W4-g31 pass 4)"):
//! * The C# null-tile arm (`:9030`/`:8939` `tile != null`) has no port
//!   counterpart (the tile array is dense) — an out-of-bounds point skips.
//! * `GetTileDrawData`'s `Main.tileFrame[type]` animator row is fed 0 until
//!   the S1-G-1f animator wiring binds it (the `vines.rs` convention).
//! * The `NextNatureRenderer` LitNature shader + `SideFlags` seams are not
//!   ported (the `vines.rs` deviation) — plans draw plain.
//! * Particle/dust emission is the d60 lane: the drains CONSUME the `_rand`
//!   rolls in C# order (the stream-order rule) and record the per-cell
//!   `Next(4)==0` flag, but spawn no dust; the light seam owns the emission.
//! * `IsVisible` (`:1431-1452`) is re-ported here (the `pylons.rs` copy is
//!   private); the family merge keep-ones one.

#![allow(dead_code)] // UNWIRED — see the module doc; wiring is the pass-family merge step.

use tr_core::drawdata::{draw_data, TileDrawData};
use tr_core::tiledata as td;
use tr_core::wind::Wind;
use tr_core::{UnifiedRandom, World};

// ---------------------------------------------------------------------------
// Bucket indices — UNION keep-one (contract §1.4): the g30
// `TileCounterType` discriminants ARE the `_specialsCount`/
// `_specialPositions` indices (`TileDrawing.cs:21-35`/`:185`); the
// constants now derive from the enum (single source of truth).
// ---------------------------------------------------------------------------

use crate::render::special_points::TileCounterType;

pub(crate) const BUCKET_TREE: usize = TileCounterType::Tree as usize;
pub(crate) const BUCKET_WINDY_GRASS: usize = TileCounterType::WindyGrass as usize;
pub(crate) const BUCKET_MULTI_TILE_GRASS: usize = TileCounterType::MultiTileGrass as usize;
pub(crate) const BUCKET_MULTI_TILE_VINE: usize = TileCounterType::MultiTileVine as usize;
pub(crate) const BUCKET_VINE: usize = TileCounterType::Vine as usize;
pub(crate) const BUCKET_BIOME_GRASS: usize = TileCounterType::BiomeGrass as usize;
pub(crate) const BUCKET_VOID_LENS: usize = TileCounterType::VoidLens as usize;
pub(crate) const BUCKET_REVERSE_VINE: usize = TileCounterType::ReverseVine as usize;
pub(crate) const BUCKET_TELEPORTATION_PYLON: usize = TileCounterType::TeleportationPylon as usize;
pub(crate) const BUCKET_MASTER_TROPHY: usize = TileCounterType::MasterTrophy as usize;
pub(crate) const BUCKET_ANY_DIRECTIONAL_GRASS: usize = TileCounterType::AnyDirectionalGrass as usize;

/// The owned witness fixture for the eleven-bucket shape — UNION
/// (contract §1.4): the drivers take `&[Vec<(i32, i32)>; 11]` and the
/// wiring passes `&g30_reg.buckets` directly (identical shape, no second
/// registry). `BiomeGrass` (5) is never registered nor drained.
pub(crate) struct DrainBuckets {
    pub points: [Vec<(i32, i32)>; 11],
}

impl DrainBuckets {
    pub(crate) fn new() -> Self {
        Self {
            points: std::array::from_fn(|_| Vec::new()),
        }
    }
}

// ---------------------------------------------------------------------------
// The per-cell light seam — d56's animated_tiles binds at the merge.
// ---------------------------------------------------------------------------

/// The per-cell light chain every drain runs after `GetTileDrawData`:
/// `Lighting.GetColor` (`:8528`/`:8586`/`:9166`/`:9685`) →
/// `DrawAnimatedTile_AdjustForVisionChangers` (`:8664-8737`) →
/// `DrawTiles_GetLightOverride` (`:6747-6813`) → the gated
/// `DrawTiles_EmitParticles` (`:8531-8534`). d56 ports the byte maths into
/// `tr-render::animated_tiles` (`vision_changer_light` → `light_override`);
/// the drains seam it because d56 is not on main yet (the d-lane merge
/// binds it; gated dust emission is d60). `can_do_dust` is the per-cell
/// `_rand.Next(4)==0` flag the drain ALREADY drew (the stream-order rule —
/// the binding must NOT re-roll); `base` is `Lighting.GetColor`; `rng` is
/// the same shared `TileDrawing._rand` the per-cell `Next(4)` came from: a
/// seam that models `DrawAnimatedTile_AdjustForVisionChangers` consumes the
/// vision-changer `Next(30)`/`Next(60)`/`Next(480)` draws through it
/// (A07-0115).
#[allow(clippy::too_many_arguments)]
pub(crate) trait DrainCellLight {
    fn cell_light(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        kind: u16,
        frame_x: i16,
        frame_y: i16,
        base: [f32; 3],
        can_do_dust: bool,
        rng: &mut UnifiedRandom,
    ) -> [f32; 3];

    /// `Main.mouseTextColor` (`Main.cs:1784`, oscillating 190..=255,
    /// `:18496-18503`): the pulse that colours the 656/701 wind-grass glow
    /// (`TileDrawing.cs:6179`). It rides this seam because the drains carry no
    /// global state; the witness default is the brightest pulse (255), and
    /// the pixel binder passes `App.mouse_text_color`.
    fn mouse_text_color(&mut self) -> u8 {
        255
    }

    /// `Lighting.GlobalBrightness` (`Lighting.cs:91`, `:109-116`): the
    /// multiplier `Lighting.GetColor` applies to every channel
    /// (`Lighting.cs:230-245`). Rides this seam like `mouse_text_color`; the
    /// default is the non-blind live value (1.2), and a binder with the
    /// local player's `blind` flag passes [`LightStyle::global_brightness`]
    /// (1.0 while blind). C0954.
    fn global_brightness(&self) -> f32 {
        tr_core::lighting::GLOBAL_BRIGHTNESS
    }

    /// The live `Main.raining` / `Main.cloudAlpha` pair the 83 herb-maturity
    /// probe reads (`WorldGen.IsAlchemyPlantHarvestable`, `WorldGen.cs:66793`/
    /// `:66805`): the live weather, NOT the save snapshot. The fused pass
    /// builds `WeatherCtx { raining: params.raining, cloud_alpha:
    /// rain_cloud_alpha }` (`tiles.rs:1679-1683`); a binder with the live
    /// rain (`ShadowInputs`/the pixel merge) must override this from
    /// `params.raining` / `rain.visual_alpha()`. The default keeps the
    /// persisted snapshot (`world.raining`/`world.max_raining`), which is
    /// what the save restores into `Main.raining`/`Main.cloudAlpha`.
    fn weather_ctx(&self, world: &World) -> tr_core::growth::WeatherCtx {
        tr_core::growth::WeatherCtx {
            raining: world.raining,
            cloud_alpha: world.max_raining,
            remix_world: false,
        }
    }
}

/// A pass-through light seam for the witnesses (no vision changers, no
/// override): the drains' wind/style/transform maths is what they pin, not
/// the light-style transform (the `pylons.rs` test convention).
pub(crate) struct PlainLight;
impl DrainCellLight for PlainLight {
    fn cell_light(
        &mut self,
        _world: &World,
        _x: i32,
        _y: i32,
        _kind: u16,
        _frame_x: i16,
        _frame_y: i16,
        base: [f32; 3],
        _can_do_dust: bool,
        _rng: &mut UnifiedRandom,
    ) -> [f32; 3] {
        base
    }
}

/// The `TileDrawing` + `_perspectivePlayer` + `Main` inputs of
/// `DrawAnimatedTile_AdjustForVisionChangers` (`TileDrawing.cs:8664-8736`):
/// the three sight flags, the `_isActiveAndNotPaused` emission gate
/// (`TileDrawing.cs:474`) and the `IsTileDangerous` player/world flags.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VisionChangerCtx {
    pub danger_sense: bool,
    pub find_treasure: bool,
    pub biome_sight: bool,
    pub active_and_not_paused: bool,
    pub remix_world: bool,
    pub ice_skates: bool,
    pub fire_walk: bool,
    pub good_world: bool,
    pub dont_starve_world: bool,
}

/// `DrawAnimatedTile_AdjustForVisionChangers`'s `_rand` draws
/// (`TileDrawing.cs:8664-8736`), in C# source order, with the exact
/// short-circuit/bitwise gates:
/// * danger (`:8680`): `(_isActiveAndNotPaused & canDoDust) && Next(30) == 0`
///   — rolled only inside `dangerSense && IsTileDangerous`;
/// * spelunker (`:8699`): `_isActiveAndNotPaused && ((Next(60) == 0) &
///   canDoDust)` — rolled whenever active, EVEN if `canDoDust` is false
///   (the bitwise `&` is the RNG-consumption effect), hit only with dust;
/// * biome (`:8726`): `(_isActiveAndNotPaused & canDoDust) && Next(480) == 0`
///   — rolled only inside `biomeSight && IsTileBiomeSightable`.
/// Returns the three `== 0` hits (fed to
/// `tr_render::animated_tiles::vision_changer_light` at the pixel bind);
/// the light floors themselves are not applied here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn roll_vision_changer_dust(
    ctx: &VisionChangerCtx,
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    can_do_dust: bool,
    rng: &mut UnifiedRandom,
) -> (bool, bool, bool) {
    let mut danger_hit = false;
    let mut spelunker_hit = false;
    let mut biome_hit = false;
    let Some(tile) = world.tile(x, y) else {
        return (danger_hit, spelunker_hit, biome_hit);
    };
    // `TileDrawing.cs:8666-8688` — the Danger Sense arm.
    let danger = ctx.danger_sense
        && tr_render::animated_tiles::is_tile_dangerous(
            kind,
            frame_x,
            tile.slope(),
            tile.inactive(),
            ctx.ice_skates,
            ctx.fire_walk,
            ctx.good_world,
            ctx.dont_starve_world,
        );
    if danger && ctx.active_and_not_paused && can_do_dust {
        danger_hit = rng.next_max(tr_render::animated_tiles::DANGER_DUST_GATE) == 0;
    }
    // `TileDrawing.cs:8689-8706` — the Spelunker arm: the bitwise `&`
    // rolls `Next(60)` whenever `_isActiveAndNotPaused`, even without dust.
    if ctx.find_treasure
        && tr_render::animated_tiles::is_tile_spelunkable(kind, frame_x, frame_y)
        && ctx.active_and_not_paused
    {
        let roll = rng.next_max(tr_render::animated_tiles::SPELUNKER_DUST_GATE) == 0;
        spelunker_hit = roll && can_do_dust;
    }
    // `TileDrawing.cs:8707-8735` — the Biome Sight arm.
    if ctx.biome_sight
        && tr_render::animated_tiles::is_tile_biome_sightable(kind, ctx.remix_world).is_some()
        && ctx.active_and_not_paused
        && can_do_dust
    {
        biome_hit = rng.next_max(tr_render::animated_tiles::BIOME_DUST_GATE) == 0;
    }
    (danger_hit, spelunker_hit, biome_hit)
}

/// A light seam that consumes the C# vision-changer `_rand` draws
/// (`DrawAnimatedTile_AdjustForVisionChangers`, `TileDrawing.cs:8664-8736`)
/// while passing the cell light through (the byte floors and
/// `DrawTiles_GetLightOverride` ride `tr_render::animated_tiles` at the
/// pixel bind). The shadow attach binds this with the frame's live
/// `_perspectivePlayer` flags so its shared `_rand` reaches the later
/// drains at C#'s stream position (A07-0115).
pub(crate) struct VisionChangerSeam {
    pub ctx: VisionChangerCtx,
}

impl DrainCellLight for VisionChangerSeam {
    fn cell_light(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        kind: u16,
        frame_x: i16,
        frame_y: i16,
        base: [f32; 3],
        can_do_dust: bool,
        rng: &mut UnifiedRandom,
    ) -> [f32; 3] {
        roll_vision_changer_dust(
            &self.ctx, world, x, y, kind, frame_x, frame_y, can_do_dust, rng,
        );
        base
    }
}

// ---------------------------------------------------------------------------
// IsVisible — TileDrawing.cs:1431-1452. KEEP-ONE EXECUTED (research/136 §4
// correction): the standalone survivor is d60's shape PROMOTED to
// `tr_render::tile_visibility::is_visible` (primitive params — tr-render has
// no tr-core dep); this wrapper is the g31 rebind (world read + delegate).
// d56's gate / d60's battery rebind onto the same fn at the family merge.
// ---------------------------------------------------------------------------

/// `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1452`): an Echo-coated block
/// hides unless sight is granted; platforms on row 48 and the two invisible
/// wiring tiles (541/631) always ride the flag. Thin wrapper over the
/// promoted keep-one (`tr_render::tile_visibility`).
pub(crate) fn is_visible(world: &World, x: i32, y: i32, show_invisible: bool) -> bool {
    let Some(tile) = world.tile(x, y) else {
        return true;
    };
    tr_render::tile_visibility::is_visible(
        tile.kind,
        tile.frame_y,
        world.invisible_block(x, y),
        show_invisible,
    )
}

// ---------------------------------------------------------------------------
// The drain sprite plan — the inputs of one DrawNature / spriteBatch.Draw
// call, pure data so the drains are GPU-free (the pylons.rs SpecialSprite /
// vines.rs VineSegment convention).
// ---------------------------------------------------------------------------

/// One deferred sprite. `pos` is the XNA `position` (the rotation `origin`
/// lands here); the wiring step resolves the UV from `kind`/`frame`/`dd`
/// through `resolve_tile_frame` and pushes at `pos - origin` rotated by `rot`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrainSprite {
    /// The tile id (paint/light lookup). The atlas SHEET is
    /// [`DrainSprite::sheet_kind`] — the 83→84 blooming-herb re-pick rides `dd`.
    pub kind: u16,
    /// The cell the sprite belongs to (light/paint lookup at the wiring).
    pub x: i32,
    pub y: i32,
    pub frame_x: i16,
    pub frame_y: i16,
    /// `GetTileDrawData`'s record (`:8526`/`:9164`/`:9683`).
    pub dd: TileDrawData,
    /// `halfBrickHeight` (`TileDrawing.cs:6156-6159`): 8 on a half-brick.
    pub half: i16,
    pub pos: [f32; 2],
    pub rot: f32,
    pub origin: [f32; 2],
    /// `tileLight` after the per-cell chain (normalized 0..1).
    pub tint: [f32; 3],
    /// The XNA colour alpha (1.0 = opaque). `Color * float` scales A as well
    /// as RGB, so the 698 lid rows are translucent: 63/255 on the `+92` row
    /// (`color3 *= 0.25f`, `TileDrawing.cs:9764`) and 127/255 on the `+46`
    /// row (`hslToRgb(..., 127)`, `:9767`).
    pub alpha: f32,
    pub flip: bool,
    pub paint: u8,
    /// The glowmask follow-up (`DrawNatureGlowmask`), when the cell has one.
    pub glow: Option<DrainGlow>,
}

impl DrainSprite {
    /// The sheet the wiring must sample: `GetTileDrawTexture`'s re-pick
    /// (`dd.sheet_kind_override`, the blooming-herb 83→84 swap,
    /// `TileDrawing.cs:1470-1475` / `:8535-8539`) over the cell's own kind —
    /// the live pass's `dd.sheet_kind_override.unwrap_or(tile.kind)` contract
    /// (`tiles.rs:1680`). `kind` stays the tile id (paint/light lookup); only
    /// the atlas sheet moves.
    pub(crate) fn sheet_kind(&self) -> u16 {
        self.dd.sheet_kind_override.unwrap_or(self.kind)
    }
}

/// A glowmask follow-up draw (`TileDrawing.cs:8557-8560`/`:9216-9219`/
/// `:9789-9792`): the same transform, a different source rect + colour.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrainGlow {
    /// The `TextureAssets.GlowMask[mask]` sheet (`C# glowTexture`), or the
    /// [`TILE_SHEET_GLOW`](crate::drawdata_cases_a::TILE_SHEET_GLOW) (`0`)
    /// sentinel for the tile's own sheet (the sunflower's `+74` band, 637's
    /// painted sheet). `DrainGlow` used to carry no sheet at all, so a glow
    /// that lives on `GlowMask` (592's 294, 184's 127) could not be
    /// represented.
    pub mask: u16,
    /// Source-rect Y offset added to the base rect (the sunflower's `num2`).
    pub src_y_add: i16,
    /// `glowSourceRect` omits `addFrX` where the sprite rect applies it
    /// (`TileDrawing.cs:6178` for 656/701) — the wiring builds the glow X from
    /// the raw `tileFrameX` when set, from `tileFrameX + addFrX` otherwise.
    pub omit_add_fr_x: bool,
    /// `glowSourceRect`'s height is the FULL `tileHeight`
    /// (`TileDrawing.cs:6164-6198`), not the sprite's `tileHeight -
    /// halfBrickHeight` (`:8556`): 637's glow is 16 px tall on a half-brick
    /// cell whose sprite is 8 (`:6188` vs `:8556`). `false` = the sprite
    /// height (the sunflower's `:9218` and 592's `:9702`/`:9791` rects).
    pub full_height: bool,
    pub color: [f32; 4],
}

/// The 660 fairy-jar bottom row's `Extra_260` pair (`TileDrawing.cs:9704-
/// 9721`): a white copy BEFORE the tile draw and an HSL glow (A=127) AFTER.
/// The tile draw itself is a normal [`DrainSprite`] in `out`; the wiring
/// pushes the white copy, then the tile sprite, then this glow — all on the
/// `Extra_260` sheet at the same transform. Both `Extra_260` quads are
/// UNPAINTED: C# passes the literal `Color.White` (`:9708-9709`) and the
/// `hslToRgb` colour (`:9715-9720`), never the tile paint (the tile draw is
/// the only painter, `:9711`), so no paint rides this record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrainFairyJar {
    pub x: i32,
    pub y: i32,
    pub frame_x: i16,
    pub frame_y: i16,
    pub dd: TileDrawData,
    pub half: i16,
    pub pos: [f32; 2],
    pub rot: f32,
    pub origin: [f32; 2],
    pub flip: bool,
    /// The HSL glow colour (`hslToRgb(hue, 1, 0.8)`, A=127, `:9715-9717`).
    pub glow_color: [f32; 4],
}

// ---------------------------------------------------------------------------
// ClimbCatTail — TileDrawing.cs:8994-9014
// ---------------------------------------------------------------------------

/// `ClimbCatTail` (`TileDrawing.cs:8994-9014`): the 519 campfire's height —
/// crawl UP from the anchor while the cells are active type-519, counting
/// rows; a cell with `frameX >= 180` (the flame top) counts itself and stops.
/// The loop floor is `num2 > 10` (`:8998`). Returns the row count `num`.
pub(crate) fn climb_cat_tail(world: &World, origin_x: i32, origin_y: i32) -> i32 {
    let mut num = 0;
    let mut num2 = origin_y;
    while num2 > 10 {
        let Some(tile) = world.tile(origin_x, num2) else {
            break;
        };
        if !tile.active() || tile.kind != 519 {
            break;
        }
        if tile.frame_x >= 180 {
            num += 1;
            break;
        }
        num2 -= 1;
        num += 1;
    }
    num
}

// ---------------------------------------------------------------------------
// The multi-tile size tables — DrawMultiTileVines (:9032-9071) /
// DrawMultiTileGrass (:8941-8988).
// ---------------------------------------------------------------------------

/// `DrawMultiTileVines`' per-type `(sizeX, sizeY)` (`TileDrawing.cs:9032-9071`).
/// The default is `(1, 1)` (`:9027-9028`); 698 is explicitly `(1, 1)` (`:9067`).
pub(crate) fn multi_tile_vine_size(kind: u16) -> (i32, i32) {
    match kind {
        34 => (3, 3),
        454 => (4, 3),
        42 | 270 | 271 | 572 | 581 | 660 => (1, 2),
        91 => (1, 3),
        95 | 126 | 444 => (2, 2),
        465 | 591 | 592 => (2, 3),
        698 => (1, 1),
        _ => (1, 1),
    }
}

/// `DrawMultiTileGrass`' per-type `(sizeX, sizeY)` (`TileDrawing.cs:8941-8988`).
/// The 519 campfire's height is [`climb_cat_tail`] and its anchor row shifts
/// up by `height - 1` (`:8985-8986`) — handled by the driver, not this table.
pub(crate) fn multi_tile_grass_size(world: &World, kind: u16, x: i32, y: i32) -> (i32, i32) {
    match kind {
        27 => (2, 5),
        236 | 238 | 702 => (2, 2),
        // `:8952-8955`: the 233 jungle plant is 3 wide on row 0, 2 wide below.
        233 => {
            let fy = world.tile(x, y).map(|t| t.frame_y).unwrap_or(0);
            (if fy != 0 { 2 } else { 3 }, 2)
        }
        530 | 651 | 705 => (3, 2),
        485 | 490 | 521 | 522 | 523 | 524 | 525 | 526 | 527 | 652 => (2, 2),
        489 => (2, 3),
        493 => (1, 2),
        519 => (1, climb_cat_tail(world, x, y)),
        _ => (1, 1),
    }
}

// ---------------------------------------------------------------------------
// The shared per-cell draw-data probe.
// ---------------------------------------------------------------------------

/// `GetTileDrawData` for a drain cell (`TileDrawing.cs:8526`/`:9164`/`:9683`):
/// the static table + the half-brick height. The animator row is fed 0 (the
/// `vines.rs` convention — S1-G-1f binds `Main.tileFrame[type]` at the merge).
/// `solid_above` mirrors the strip probe (`vines.rs:169-172`).
fn drain_draw_data(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    fx: i16,
    fy: i16,
    wx: &tr_core::growth::WeatherCtx,
) -> (TileDrawData, i16) {
    let solid_above = world.tile(x, y - 1).is_some_and(|t| {
        t.active() && td::TILE_SOLID.has(t.kind) && !td::TILE_SOLID_TOP.has(t.kind)
    });
    let mut dd = draw_data(kind, x, y, fx, fy, 0, solid_above);
    // The world-probing half of `GetTileDrawData` (`GetTileDrawTexture`'s
    // re-pick + the `DrawSingleTile` switch) that every C# drain also runs: it
    // holds the 83 herb-maturity sheet swap — a harvestable/blooming herb draws
    // `Tiles_84`, not the non-bloom `Tiles_83` (`TileDrawing.cs:1167-1169` /
    // `:1470-1475`, repeated by `DrawGrass` `:8535-8539` and
    // `DrawAnyDirectionalGrass` `:8593-8597`). The live tile pass calls it right
    // after `draw_data` (`tiles.rs:1456-1470`); the drains used to skip it, so
    // the WindyGrass bucket always drew the green sheet.
    //
    // `wx` is the LIVE `Main.raining` / `Main.cloudAlpha` the 83 probe reads
    // (`WorldGen.IsAlchemyPlantHarvestable`, `WorldGen.cs:66793`/`:66805`), not
    // the save snapshot (`world.raining`/`world.max_raining`). The caller builds
    // it through [`DrainCellLight::weather_ctx`] (the fused pass's
    // `tiles.rs:1679-1683` convention); `Main.remixWorld` has no port state —
    // the live pass passes false (`tiles.rs:1682`), same here.
    dd.apply_world_corrections(world, kind, x, y, fx, fy, 0, wx);
    let half = if world.tile(x, y).is_some_and(|t| t.half_brick()) {
        8
    } else {
        0
    };
    (dd, half)
}

/// `Lighting.GetColor(x, y)` as normalized bytes — the drains read the raw
/// light map (the `vines.rs` convention); the light seam applies the vision
/// changers + override on top.
fn base_light(light: &tr_core::lighting::LightMap, x: i32, y: i32) -> [f32; 3] {
    light.get(x, y)
}

/// The port's `GetTileDrawTexture(tile, x, y) == null` state: an unframed
/// cell (`frame_x/frame_y = -1`, the state `WorldGen.PlaceTile` leaves before
/// `SquareTileFrame`; see `tiles.rs::resolve_tile_frame`). The C# treats a
/// null draw texture as "draw nothing" at every deferred body
/// (`TileDrawing.cs:8553-8561`/`:8652-8660`/`:9191-9220`/`:9375-9379`/
/// `:9696-9700`); vanilla never hits it because framing runs before the draw,
/// and neither does the port once `resolve_tile_frame` sees a framed cell.
/// The sheet/atlas half of the C# guard has no plan-time input and stays at
/// the `resolve_tile_frame` binding; only this pre-atlas half is decidable
/// here.
fn has_draw_texture(tile: &tr_core::Tile) -> bool {
    tile.frame_x >= 0 && tile.frame_y >= 0
}

/// `GetTileDrawData`'s glow record for the WindyGrass bucket
/// (`TileDrawing.cs:6175-6190`): among the `SwaysInWindBasic` ids only
/// 656/701 (`GlowMask[329]`, white scaled by `Main.mouseTextColor`) and 637
/// (the tile's own sheet, `Color.Lerp(White, tileLight, 0.75f)`) set a glow;
/// every other sway id leaves `glowTexture` null and `DrawGrass` skips the
/// `DrawNatureGlowmask` call (`:8557-8560`). The glow reuses the sprite's
/// transform, but NOT always its rect: the C# `glowSourceRect` is the full
/// `tileHeight` for all three (`:6175-6190`) while the sprite is
/// `tileHeight - halfBrickHeight` (`:8556`), and 656/701 drop `addFrX`
/// (`:6178`) where 637 keeps it (`:6188`) — hence the two rect flags on
/// [`DrainGlow`]. `src_y_add = 0`: their `addFrY` is 0 (`:6175-6190`).
fn windy_grass_glow(
    kind: u16,
    base: [f32; 3],
    global_brightness: f32,
    mouse_text_color: u8,
) -> Option<DrainGlow> {
    let color = match kind {
        // `new Color(255, 255, 255, 0) * (mouseTextColor / 255f)` (`:6179`):
        // XNA scales the RGB bytes by the float (truncating) and leaves A = 0.
        656 | 701 => {
            let v = (255.0 * (mouse_text_color as f32 / 255.0)) as u8;
            [v as f32 / 255.0, v as f32 / 255.0, v as f32 / 255.0, 0.0]
        }
        // `Color.Lerp(Color.White, color, 0.75f)` (`:6189`), where `color` is
        // `GetTileDrawData`'s own `Lighting.GetColor(x, y)` (`:4579`), NOT the
        // post-vision-changer `tileLight`. `Lighting.GetColor` truncates:
        // `(int)(color.X * GlobalBrightness * 255f)` clamped to 255
        // (`Lighting.cs:230-245`), the same truncation the live tile path uses
        // (`tiles.rs:1731-1735`, `quality_light::tile_light_bytes`). The lerp
        // then truncates on the byte write, like XNA. C0954: GlobalBrightness
        // must be applied before the byte truncation.
        637 => {
            let bytes = tr_render::quality_light::tile_light_bytes(base, global_brightness);
            let lerp = |b: u8| {
                (255.0 + (b as f32 - 255.0) * 0.75) as u8 as f32 / 255.0
            };
            [lerp(bytes[0]), lerp(bytes[1]), lerp(bytes[2]), 1.0]
        }
        _ => return None,
    };
    // 637 draws `GetTileDrawTexture` (the tile's own sheet) → the
    // `TILE_SHEET_GLOW` sentinel; 656/701 draw `GlowMask[329]`.
    let mask = if kind == 637 {
        crate::drawdata_cases_a::TILE_SHEET_GLOW
    } else {
        329
    };
    Some(DrainGlow {
        mask,
        src_y_add: 0,
        // `:6178` — 656/701 read the raw `tileFrameX`; `:6188` keeps `addFrX`.
        omit_add_fr_x: kind != 637,
        // `:6164-6198` — the glow rect is the full `tileHeight`; the sprite
        // (`:8556`) drops `halfBrickHeight`.
        full_height: true,
        color,
    })
}

// ---------------------------------------------------------------------------
// DrawGrass — TileDrawing.cs:8507-8563 (bucket 1, WindyGrass)
// ---------------------------------------------------------------------------

/// `DrawGrass` (`TileDrawing.cs:8507-8563`): drain the WindyGrass bucket.
/// Per point: the active+visible gate (`:8519`), `GetTileDrawData`, the
/// `_rand.Next(4)` dust flag (`TileDrawing.cs:8527`), the light chain, then the wind
/// transform — `GetWindCycle(_grassWindCounter)` zeroed when the wall blocks
/// wind (`:8542-8545`) or the cell is not in a windy place (`:8546-8549`), plus the
/// `GetWindGridPush(20, 0.35)` grid push (`:8550`). The sprite anchors at
/// `(x*16+8, y*16+16)` (`:8540`), leans `num3` right / `|num3|` down, rotates
/// `num3*0.1` about `(tileWidth/2, 16-half-tileTop)` (`:8556`).
pub(crate) fn drain_grass(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    grass_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    points: &[(i32, i32)],
    out: &mut Vec<DrainSprite>,
) {
    for &(x, y) in points {
        // `tile == null || !tile.active() || !IsVisible(tile)` (`:8519`).
        let Some(tile) = world.tile(x, y) else { continue };
        if !tile.active() || !is_visible(world, x, y, show_invisible) {
            continue;
        }
        let kind = tile.kind;
        let wx = seam.weather_ctx(world);
        let (dd, half) = drain_draw_data(world, x, y, kind, tile.frame_x, tile.frame_y, &wx);
        // `bool flag = this._rand.Next(4) == 0` (`TileDrawing.cs:8527`) — consumed in order.
        let can_do_dust = rng.next_max(4) == 0;
        let base = base_light(light, x, y);
        let tint = seam.cell_light(world, x, y, kind, tile.frame_x, tile.frame_y, base, can_do_dust, rng);
        // `position = (x*16+8, y*16+16)` (`:8540`).
        let mut pos = [x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 16.0];
        // `num3 = GetWindCycle(x, y, _grassWindCounter)` (`:8541`).
        let mut num3 = wind.cycle(x, y, grass_counter);
        if !tr_core::wind::wall_allows_wind(tile.wall) {
            num3 = 0.0; // `:8542-8545`.
        }
        if !wind.in_a_place_with_wind(world, x, y, 1, 1) {
            num3 = 0.0; // `:8546-8549`.
        }
        num3 += wind.get_wind_grid_push(x, y, 20, 0.35); // `:8550`.
        pos[0] += num3; // `position.X += num3 * 1f` (`:8551`).
        pos[1] += num3.abs(); // `position.Y += Math.Abs(num3) * 1f` (`:8552`).
        let w = dd.width as f32;
        let origin = [w * 0.5, (16 - half - dd.top) as f32]; // `:8556`.
        // `GetTileDrawData`'s glow record (`:6175-6190`) — the 656/701/637
        // wind-grass kinds; every other sway id leaves it None (`:8557`).
        let glow = if matches!(kind, 637 | 656 | 701) {
            let brightness = seam.global_brightness();
            windy_grass_glow(kind, base, brightness, seam.mouse_text_color())
        } else {
            None
        };
        // `GetTileDrawTexture(...) != null` (`:8553-8561`): an unframed cell
        // draws neither the sprite nor its glow (the RNG roll + light chain
        // above already ran).
        if !has_draw_texture(tile) {
            continue;
        }
        out.push(DrainSprite {
            kind,
            x,
            y,
            frame_x: tile.frame_x,
            frame_y: tile.frame_y,
            dd,
            half,
            pos,
            rot: num3 * 0.1,
            origin,
            tint,
            alpha: 1.0,
            flip: dd.flip,
            paint: tile.paint(),
            // The glowmask follow-up (`DrawNatureGlowmask`, `:8557-8560`);
            // 184 is not a WindyGrass kind (it rides the any-directional
            // bucket below).
            glow,
        });
    }
}

/// `GetTileDrawData` case 184's glow-mask colour (`TileDrawing.cs:6227-6261`):
/// the five long-moss frame columns (`frameX` 110/132/154/176/198) each pick
/// one of `TileDrawing`'s `_*MossGlow` colours, and the disco-moss column 220
/// picks `new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB)` (`:6256-6261`),
/// all on `GlowMask[127]`. The five bytes come from the same table f15's
/// `drawdata_cases_a` pass uses, so the two consumers cannot drift.
fn moss_glow_color(frame_x: i16, disco: [u8; 3]) -> Option<[u8; 4]> {
    use crate::drawdata_cases_a::{
        ARGON_MOSS_GLOW, KRYPTON_MOSS_GLOW, LAVA_MOSS_GLOW, VIOLET_MOSS_GLOW, XENON_MOSS_GLOW,
    };
    match frame_x {
        110 => Some(LAVA_MOSS_GLOW),
        132 => Some(KRYPTON_MOSS_GLOW),
        154 => Some(XENON_MOSS_GLOW),
        176 => Some(ARGON_MOSS_GLOW),
        198 => Some(VIOLET_MOSS_GLOW),
        // `TileDrawing.cs:6256-6261`: `new Color(Main.DiscoR, Main.DiscoG,
        // Main.DiscoB)` — the byte ctor's alpha is 255.
        220 => Some([disco[0], disco[1], disco[2], 255]),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// DrawAnyDirectionalGrass — TileDrawing.cs:8565-8662 (bucket 10)
// ---------------------------------------------------------------------------

/// `DrawAnyDirectionalGrass` (`TileDrawing.cs:8565-8662`): drain the
/// AnyDirectionalGrass bucket (tile 184). The four-direction switch on
/// `tileFrameY / 54` (`:8612-8650`) picks the origin + the position nudges +
/// the sign of the wind lean; the grid push is the 2-axis variant
/// (`GetWindGridPush2Axis(20, 0.35)`, `:8608`) projected onto the direction
/// `(num4, num5)` (`:8651`).
pub(crate) fn drain_any_directional_grass(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    grass_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    points: &[(i32, i32)],
    disco: [u8; 3],
    out: &mut Vec<DrainSprite>,
) {
    for &(x, y) in points {
        let Some(tile) = world.tile(x, y) else { continue };
        if !tile.active() || !is_visible(world, x, y, show_invisible) {
            continue; // `:8577`.
        }
        let kind = tile.kind;
        let wx = seam.weather_ctx(world);
        let (dd, half) = drain_draw_data(world, x, y, kind, tile.frame_x, tile.frame_y, &wx);
        let can_do_dust = rng.next_max(4) == 0; // `TileDrawing.cs:8585`.
        let base = base_light(light, x, y);
        let tint = seam.cell_light(world, x, y, kind, tile.frame_x, tile.frame_y, base, can_do_dust, rng);
        // `position = (x*16, y*16)` (`:8598`).
        let mut pos = [x as f32 * 16.0, y as f32 * 16.0];
        let mut num3 = wind.cycle(x, y, grass_counter); // `:8599`.
        if !tr_core::wind::wall_allows_wind(tile.wall) {
            num3 = 0.0; // `:8600-8603`.
        }
        if !wind.in_a_place_with_wind(world, x, y, 1, 1) {
            num3 = 0.0; // `:8604-8607`.
        }
        let (push_x, push_y) = wind.get_wind_grid_push_2axis(x, y, 20, 0.35); // `:8608`.
        // The direction switch (`:8612-8650`): `(num4, num5)` is the unit
        // direction, `origin` the rotation pivot.
        let (num4, num5, origin) = match tile.frame_y / 54 {
            0 => {
                pos[0] += 8.0;
                pos[1] += 16.0;
                pos[0] += num3;
                pos[1] += num3.abs();
                (1, 0, [dd.width as f32 * 0.5, (16 - half - dd.top) as f32])
            }
            1 => {
                num3 *= -1.0;
                pos[0] += 8.0;
                pos[0] -= num3;
                pos[1] -= num3.abs();
                (-1, 0, [dd.width as f32 * 0.5, (-dd.top) as f32])
            }
            2 => {
                pos[1] += 8.0;
                pos[1] += num3;
                pos[0] -= num3.abs();
                (0, 1, [2.0, (16 - half - dd.top) as f32 * 0.5])
            }
            3 => {
                num3 *= -1.0;
                pos[0] += 16.0;
                pos[1] += 8.0;
                pos[1] -= num3;
                pos[0] += num3.abs();
                (0, -1, [14.0, (16 - half - dd.top) as f32 * 0.5])
            }
            _ => (1, 0, [dd.width as f32 * 0.5, (16 - half - dd.top) as f32]),
        };
        // `num3 += pushX * num4 + pushY * num5` (`:8651`).
        num3 += push_x * num4 as f32 + push_y * num5 as f32;
        // `GetTileDrawData` case 184's glow (`TileDrawing.cs:6227-6261`): the
        // five long-moss columns and the disco-moss column 220 set
        // `glowTexture = GlowMask[127]` + the moss/disco colour, drawn with
        // the SAME tile rect/origin/rotation as the sprite (`:8656-8659`).
        let glow = if kind == 184 {
            moss_glow_color(tile.frame_x, disco).map(|c| DrainGlow {
                mask: 127,
                src_y_add: 0,
                // `DrawAnyDirectionalGrass` draws the glow from the SPRITE
                // rect (`:8658` — `tileFrameX + addFrX`, `tileHeight -
                // halfBrickHeight`), not the `GetTileDrawData` record.
                omit_add_fr_x: false,
                full_height: false,
                color: [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ],
            })
        } else {
            None
        };
        // `GetTileDrawTexture(...) != null` (`:8652-8660`): an unframed cell
        // draws neither the sprite nor its glow.
        if !has_draw_texture(tile) {
            continue;
        }
        out.push(DrainSprite {
            kind,
            x,
            y,
            frame_x: tile.frame_x,
            frame_y: tile.frame_y,
            dd,
            half,
            pos,
            rot: num3 * 0.1, // `:8655`.
            origin,
            tint,
            alpha: 1.0,
            flip: dd.flip,
            paint: tile.paint(),
            glow,
        });
    }
}

// ---------------------------------------------------------------------------
// DrawRisingVineStrip — TileDrawing.cs:9328-9389 (bucket 7, ReverseVine)
// ---------------------------------------------------------------------------

/// One rising-vine segment (the reverse of `vines.rs::VineSegment`): the
/// strip walks UP from the root, the anchor advances along `(rot - PI/2)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RisingVineSegment {
    pub kind: u16,
    pub x: i32,
    pub y: i32,
    pub frame_x: i16,
    pub frame_y: i16,
    pub dd: TileDrawData,
    pub half: i16,
    pub anchor: [f32; 2],
    pub rot: f32,
    pub visible: bool,
    pub fullbright: bool,
    pub paint: u8,
    /// `seams: SideFlags.Top` when the cell ABOVE is a reverse-vine thread
    /// (`:9382-9384`) — consumed only by the unported LitNature shader.
    pub seam_top: bool,
}

/// `DrawRisingVineStrip` (`TileDrawing.cs:9328-9389`), maths only: walk UP
/// from the root while the cells are active `ReverseVineThreads`, accumulate
/// the sway + grid push, advance the anchor 16 px along `(rot - PI/2)`. The
/// mirror of `vines.rs::vine_strip_segments` with three differences: the
/// anchor starts at `(x*16+8, startY*16+16+2)` (`:9332`), the loop runs
/// `num6 > 10` downward (`:9339`), the grid push is `(40, -0.004)` (`:9362`)
/// and the rotation is `num2 * (0 - num4) * windCycle + num5` (`:9374`).
pub(crate) fn rising_vine_strip(
    world: &World,
    wind: &Wind,
    vine_counter: f64,
    x: i32,
    start_y: i32,
    show_invisible: bool,
) -> Vec<RisingVineSegment> {
    let mut out = Vec::new();
    // `vector = (x*16+8, startY*16+16+2)` (`:9332`).
    let mut anchor = [x as f32 * 16.0 + 8.0, start_y as f32 * 16.0 + 18.0];
    // `num3 = Lerp(0.2, 1, |WindForVisuals|/1.2)` (`:9333-9334`) — no clamp.
    let num3 = 0.2 + (1.0 - 0.2) * (wind.speed_current.abs() / 1.2);
    let mut num4 = -0.08 * num3; // `:9335`.
    let wind_cycle = wind.cycle(x, start_y, vine_counter); // `:9336`.
    let mut num5 = 0.0f32;
    let mut num6 = 0.0f32;
    let mut num2 = 0i32;
    // `for (int num6 = startY; num6 > 10; num6--)` (`:9339`).
    let mut num7 = start_y;
    while num7 > 10 {
        let Some(tile) = world.tile(x, num7) else { break };
        // `!tile.active() || !TileID.Sets.ReverseVineThreads[type]` (`:9345`).
        if !tile.active() || !td::SET_REVERSE_VINE_THREADS.has(tile.kind) {
            break;
        }
        if num2 >= 5 {
            num4 += 0.0075 * num3; // `:9350-9353`.
        }
        if num2 >= 2 {
            num4 += 0.0025; // `:9354-9357`.
        }
        // `WallID.Sets.AllowsWind[wall] && num6 < worldSurface` (`:9358`).
        // The reverse strip has NO remix arm (unlike the forward strip).
        if tr_core::wind::wall_allows_wind(tile.wall) && (num7 as f64) < wind.world_surface {
            num2 += 1;
        }
        // `GetWindGridPush(x, num6, 40, -0.004f)` (`:9362`).
        let push = wind.get_wind_grid_push(x, num7, 40, -0.004);
        num5 = if push != 0.0 || num6 == 0.0 {
            num5 - push
        } else {
            num5 * -0.78
        }; // `:9363-9364`.
        num6 = push;
        // `DrawRisingVineStrip` has no light seam and its cells are only
        // `ReverseVineThreads` (never 83), so the 83 weather probe is not
        // consulted; keep the persisted-snapshot fallback.
        let wx = tr_core::growth::WeatherCtx {
            raining: world.raining,
            cloud_alpha: world.max_raining,
            remix_world: false,
        };
        let (dd, half) = drain_draw_data(world, x, num7, tile.kind, tile.frame_x, tile.frame_y, &wx);
        // `num7 = num2 * (0 - num4) * windCycle + num5` (`:9374`).
        let rot = num2 as f32 * (0.0 - num4) * wind_cycle + num5;
        // `GetTileDrawTexture(...) == null -> break` (`:9375-9379`): an
        // unframed cell stops the strip (no draw, no anchor advance).
        if !has_draw_texture(tile) {
            break;
        }
        let above = world.tile(x, num7 - 1);
        out.push(RisingVineSegment {
            kind: tile.kind,
            x,
            y: num7,
            frame_x: tile.frame_x,
            frame_y: tile.frame_y,
            dd,
            half,
            anchor,
            rot,
            visible: is_visible(world, x, num7, show_invisible),
            fullbright: tile.fullbright_block(),
            paint: tile.paint(),
            seam_top: above
                .is_some_and(|t| t.active() && td::SET_REVERSE_VINE_THREADS.has(t.kind)),
        });
        // `vector += (num7 - PI/2).ToRotationVector2() * 16f` (`:9386`).
        let (s, c) = (rot - std::f32::consts::FRAC_PI_2).sin_cos();
        anchor = [anchor[0] + c * 16.0, anchor[1] + s * 16.0];
        num7 -= 1;
    }
    out
}

/// `DrawReverseVines` (`TileDrawing.cs:9092-9105`): drain bucket 7, one
/// [`rising_vine_strip`] per registered root.
pub(crate) fn drain_reverse_vines(
    world: &World,
    wind: &Wind,
    vine_counter: f64,
    show_invisible: bool,
    points: &[(i32, i32)],
    out: &mut Vec<RisingVineSegment>,
) {
    for &(x, y) in points {
        out.extend(rising_vine_strip(world, wind, vine_counter, x, y, show_invisible));
    }
}

// ---------------------------------------------------------------------------
// DrawMultiTileGrassInWind — TileDrawing.cs:9107-9223 (bucket 2 body)
// ---------------------------------------------------------------------------

/// The 27 sunflower's glow latch (`TileDrawing.cs:9120-9124`): `color =
/// White`, `flag2 = true`, `num2 = 74` — the glowmask draws the sheet's
/// second 74-px band (`Tiles_27` is 108x148: 74 px of styles + 74 px of glow
/// art, the `tiles.rs:952-956` note). The glow rect is the cell rect shifted
/// `+74` in Y (`:9218`'s `addFrY + num2`).
const SUNFLOWER_GLOW_Y: i16 = 74;

/// `DrawMultiTileGrassInWind` (`TileDrawing.cs:9107-9223`): the multi-tile
/// grass body. The anchor `vector` sits at the object's bottom-centre
/// (`:9110`); each cell rotates about `vector - vector2` (its own top-left
/// offset) by `windCycle * num * num3`, where `num3` is the per-row height
/// fraction (`:9155-9163`) and `num` the type's sway multiplier (`:9111`,
/// `:9129`, `:9138`). The 493 golf flag flips on the wind sign and shifts
/// ±6 px (`:9174-9188`). The 521-527 crystal shards freeze (`num = 0`,
/// `flag = false`, `:9131-9140`).
pub(crate) fn multi_tile_grass_in_wind(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    sunflower_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    top_left_x: i32,
    top_left_y: i32,
    size_x: i32,
    size_y: i32,
    out: &mut Vec<DrainSprite>,
) {
    let wind_cycle = wind.cycle(top_left_x, top_left_y, sunflower_counter); // `:9109`.
    // `vector = (topLeftX*16 + sizeX*16*0.5, topLeftY*16 + 16*sizeY)` (`:9110`).
    let vector = [
        top_left_x as f32 * 16.0 + size_x as f32 * 16.0 * 0.5,
        top_left_y as f32 * 16.0 + 16.0 * size_y as f32,
    ];
    let Some(anchor_tile) = world.tile(top_left_x, top_left_y) else {
        return;
    };
    let kind = anchor_tile.kind;
    // The type switch (`:9118-9141`): `num` the sway multiplier, `flag` the
    // wind-place gate, `flag2`/`num2` the sunflower glow latch.
    let mut num = 0.07f32;
    let mut flag = wind.in_a_place_with_wind(world, top_left_x, top_left_y, size_x, size_y);
    let mut flag2 = false;
    let mut num2 = 0i16;
    match kind {
        27 => {
            flag2 = true;
            num2 = SUNFLOWER_GLOW_Y;
        }
        519 => {
            flag = wind.in_a_place_with_wind(world, top_left_x, top_left_y, size_x, 1);
        }
        521 | 522 | 523 | 524 | 525 | 526 | 527 => {
            num = 0.0;
            flag = false;
        }
        _ => {
            num = 0.15;
        }
    }
    // The cell walk (`:9142-9222`): row-major, x outer / y inner.
    for i in top_left_x..top_left_x + size_x {
        for j in top_left_y..top_left_y + size_y {
            let Some(tile) = world.tile(i, j) else { continue };
            // `type2 != type || !IsVisible(tile)` (`:9148`).
            if tile.kind != kind || !is_visible(world, i, j, show_invisible) {
                continue;
            }
            let wx = seam.weather_ctx(world);
            let (dd, half) = drain_draw_data(world, i, j, tile.kind, tile.frame_x, tile.frame_y, &wx);
            // `num3 = 1 - (j - topLeftY + 1) / sizeY`, the 0 -> 0.1 guard
            // (`:9155-9159`), then `!flag -> 0` (`:9160-9163`).
            let mut num3 = 1.0 - (j - top_left_y + 1) as f32 / size_y as f32;
            if num3 == 0.0 {
                num3 = 0.1;
            }
            if !flag {
                num3 = 0.0;
            }
            let can_do_dust = rng.next_max(4) == 0; // `:9165`.
            let base = base_light(light, i, j);
            let tint = seam.cell_light(
                world, i, j, tile.kind, tile.frame_x, tile.frame_y, base, can_do_dust, rng,
            );
            // `vector2 = (i*16, j*16 + tileTop)` (`:9173`).
            let mut vector2 = [i as f32 * 16.0, j as f32 * 16.0 + dd.top as f32];
            let mut flip = dd.flip;
            // The 493 golf-flag arm (`:9174-9188`).
            if tile.kind == 493 && tile.frame_y == 0 {
                if wind.speed_current >= 0.0 {
                    flip = !flip; // `tileSpriteEffect ^= FlipHorizontally`.
                }
                if !flip {
                    vector2[0] -= 6.0;
                } else {
                    vector2[0] += 6.0;
                }
            }
            // `vector3 = (windCycle, |windCycle| * 2 * num3)` (`:9189`);
            // `origin = vector - vector2` (`:9190`).
            let vector3_y = wind_cycle.abs() * 2.0 * num3;
            let origin = [vector[0] - vector2[0], vector[1] - vector2[1]];
            let pos = [vector[0], vector[1] + vector3_y]; // `:9215`.
            let glow = if flag2 {
                Some(DrainGlow {
                    // `Tiles_27`'s own second band: `Texture2D texture2D` keeps
                    // the tile sheet (`:9120-9124`), so the sentinel.
                    mask: crate::drawdata_cases_a::TILE_SHEET_GLOW,
                    src_y_add: num2,
                    // `:9218` — the sunflower glow reuses the sprite rect
                    // (`tileFrameX + addFrX`, `tileHeight - halfBrickHeight`)
                    // plus the 74/28-px `num2` band.
                    omit_add_fr_x: false,
                    full_height: false,
                    color: [1.0, 1.0, 1.0, 1.0], // `color = White` (`:9121`).
                })
            } else {
                None
            };
            // `GetTileDrawTexture(...) != null` (`:9191-9220`): an unframed
            // cell draws neither the sprite nor the sunflower glow (the RNG
            // roll + light chain above already ran).
            if !has_draw_texture(tile) {
                continue;
            }
            out.push(DrainSprite {
                kind: tile.kind,
                x: i,
                y: j,
                frame_x: tile.frame_x,
                frame_y: tile.frame_y,
                dd,
                half,
                pos,
                rot: wind_cycle * num * num3, // `:9215`.
                origin,
                tint,
                alpha: 1.0,
                flip,
                paint: tile.paint(),
                glow,
            });
        }
    }
}

/// `DrawMultiTileGrass` (`TileDrawing.cs:8925-8992`): drain bucket 2. Per
/// point: the active gate (`:8939`), the per-type size table, the 519 anchor
/// shift (`num3 -= num4 - 1`, `:8986`), then [`multi_tile_grass_in_wind`].
pub(crate) fn drain_multi_tile_grass(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    sunflower_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    points: &[(i32, i32)],
    out: &mut Vec<DrainSprite>,
) {
    for &(x, y) in points {
        let Some(tile) = world.tile(x, y) else { continue };
        if !tile.active() {
            continue; // `:8939`.
        }
        let (size_x, mut size_y) = multi_tile_grass_size(world, tile.kind, x, y);
        let mut top_y = y;
        if tile.kind == 519 {
            // `num4 = ClimbCatTail(x, num3); num3 -= num4 - 1` (`:8985-8986`).
            size_y = climb_cat_tail(world, x, y);
            top_y -= size_y - 1;
        }
        multi_tile_grass_in_wind(
            world,
            wind,
            light,
            sunflower_counter,
            rng,
            seam,
            show_invisible,
            x,
            top_y,
            size_x,
            size_y,
            out,
        );
    }
}

// ---------------------------------------------------------------------------
// DrawMultiTileVinesInWind — TileDrawing.cs:9434-9807 (bucket 3 body)
// ---------------------------------------------------------------------------

/// `WorldGen.IsBelowANonHammeredPlatform` (`WorldGen.cs:38724-38736`): the
/// cell above is an active, un-hammered (no half-brick, no slope) platform.
fn is_below_a_non_hammered_platform(world: &World, x: i32, y: i32) -> bool {
    if y < 1 {
        return false;
    }
    let Some(tile) = world.tile(x, y - 1) else {
        return false;
    };
    tile.active() && td::SET_PLATFORMS.has(tile.kind) && !tile.half_brick() && tile.slope() == 0
}

/// The 34/126 hanging-planter style override (`TileDrawing.cs:9462-9549`):
/// `tile.frameY / 54 + tile.frameX / 108 * 37` selects a `(num3, num5, flag2,
/// num2-mult)` tuple. `num3 = None` means the per-row height fraction is
/// replaced by `num5`'s constant; the return is `(Option<f32>, f32, bool,
/// f32)` = `(num3, num5, flag2, num2_scale)`.
fn planter_style(frame_x: i16, frame_y: i16) -> (Option<f32>, f32, bool, f32) {
    let style = frame_y as i32 / 54 + frame_x as i32 / 108 * 37;
    match style {
        9 => (None, -1.0, true, 0.3),
        11 => (Some(1.0), 0.0, false, 0.5),
        12 | 18 | 21 => (None, -1.0, false, 1.0),
        23 => (Some(0.0), 0.0, false, 1.0),
        25 => (None, -1.0, true, 1.0),
        32 | 33 => (Some(1.0), 0.0, false, 0.5),
        35 => (Some(0.0), 0.0, false, 1.0),
        36 => (None, -1.0, true, 1.0),
        37 => (None, -1.0, true, 0.5),
        39 => (None, -1.0, true, 1.0),
        40 | 41 | 42 | 43 => (None, -2.0, true, 0.5),
        44 => (None, -3.0, false, 1.0),
        54 | 55 | 60 | 65 | 68 | 70 => (Some(0.0), 0.0, false, 1.0),
        67 => (Some(1.0), 0.0, false, 1.0),
        _ => (Some(1.0), 0.0, false, 1.0),
    }
}

/// The 42 hanging-bottle style override (`TileDrawing.cs:9550-9617`):
/// `tile.frameY / 36` selects the tuple (same shape as [`planter_style`]).
fn bottle_style(frame_y: i16) -> (Option<f32>, f32, bool, f32) {
    match frame_y as i32 / 36 {
        0 => (None, -1.0, false, 1.0),
        9 => (Some(0.0), 0.0, false, 1.0),
        12 | 14 | 28 => (None, -1.0, false, 1.0),
        30 | 32 | 33 => (Some(0.0), 0.0, false, 1.0),
        34 => (None, -1.0, false, 1.0),
        35 => (Some(0.0), 0.0, false, 1.0),
        38 => (None, -1.0, false, 1.0),
        39 => (None, -1.0, true, 1.0),
        // `:9599-9607`: `num3 = 0f; num3 = null;` — the second write wins.
        40 | 41 | 42 | 43 => (None, -1.0, true, 1.0),
        54 | 55 | 60 | 65 | 67 | 70 => (Some(0.0), 0.0, false, 1.0),
        _ => (Some(1.0), 0.0, false, 1.0),
    }
}

/// The 698 dead-cells-jar item-icon plan (`TileDrawing.cs:9770-9785`): the
/// icon draws at `vector5 + (-2, 24+num11[+4/+6]).RotatedBy(num8) + (2, 0)`,
/// environment `Lerp(tileLight, White, 0.5)`, `sizeLimit = num10`. The
/// `ItemSlot.DrawItemIcon` colour chain is d57's ported machinery — the plan
/// carries the C# inputs and the wiring binds the icon draw.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrainJarItem {
    pub item_kind: u16,
    pub center: [f32; 2],
    pub env_light: [f32; 3],
    pub size_limit: f32,
    pub rot: f32,
    /// `item.scale` (`TileDrawing.cs:9784`'s `scale:` argument): the prefixed
    /// instance scale (`Item.cs:582` — `Item.Prefix` multiplies `scale` by
    /// the prefix's size multiplier), NOT the bare `ItemDef` scale.
    pub scale: f32,
    /// The C# `ItemSlot.DrawItemIcon` `context:` argument (40, `:9784`). No
    /// port `DrawItemIcon` branch keys on it (C# special-cases only 13/31/37,
    /// `ItemSlot.cs:2866-2896`), so it is carried for the exact argument set.
    pub context: i32,
}

/// One flame quad of the multi-tile vine tail (`TileDrawing.cs:9799-9804`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrainFlame {
    /// The flame sheet: `Flames(n)` or one of the three jar textures.
    pub sheet: DrainFlameSheet,
    /// The tile source rect C# reuses for every flame quad (`TileDrawing.cs:
    /// 9702` built `rectangle`, `:9803` draws the flame with it):
    /// `(frameX + addFrX, frameY + addFrY, width, height - halfBrickHeight)`.
    /// The flame lives on a DIFFERENT sheet from the tile, so the cell's rect
    /// has to ride the plan or the flame samples the wrong frame.
    pub src: [i16; 4],
    /// `tileSpriteEffect` (`SpriteEffects.FlipHorizontally`, `:9803`).
    pub flip: bool,
    pub pos: [f32; 2],
    pub rot: f32,
    pub origin: [f32; 2],
    pub color: [f32; 4],
}

/// The flame texture selector (`GetTileFlameData`, `TileDrawing.cs:1870`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrainFlameSheet {
    Flames(usize),
    FireflyJar,
    LightningBugJar,
    Glow291,
}

/// The 698 jar's rarity colour (`TileDrawing.cs:9745-9759` +
/// `Item.GetPopupRarityColor`, `Item.cs:647-702`). `expert` maps rare to -12
/// (the disco colour); -13 is the master colour. Returns the raw RGB bytes.
fn jar_rarity_color(rare: i32, expert: bool, disco: [u8; 3], master_color: f32) -> [u8; 3] {
    let num12 = if expert { -12 } else { rare };
    match num12 {
        -12 => disco,
        -13 => [255, (master_color * 200.0) as u8, 0],
        1 => [150, 150, 255],
        2 => [150, 255, 150],
        3 => [255, 200, 150],
        4 => [255, 150, 150],
        5 => [255, 150, 255],
        -11 => [255, 175, 0],
        -1 => [130, 130, 130],
        6 => [210, 160, 255],
        7 => [150, 255, 10],
        8 => [255, 255, 10],
        9 => [5, 200, 255],
        10 => [255, 40, 100],
        r if r >= 11 => [180, 40, 255],
        _ => [255, 255, 255],
    }
}

/// `Main.rgbToHsl` (`Main.cs:49280-49318`): the byte colour → `(h, s, l)`.
fn rgb_to_hsl(c: [u8; 3]) -> [f32; 3] {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    [h, s, l]
}

/// `DrawMultiTileVinesInWind` (`TileDrawing.cs:9434-9807`): the multi-tile
/// hanging-vine body. The anchor `vector` sits at the object's top-centre
/// minus 2 (`:9442-9447`), lifted 8 px under a non-hammered platform
/// (`:9449-9453`); the wind cycle adds the highest complex grid push
/// (`:9441`). Each cell rotates about `vector - vector3` by
/// `windCycle * num2 * num7` (`:9703`), `num7` the per-row fraction or the
/// style constant. The 660 fairy jar draws an `Extra_260` white + HSL glow
/// pair on its bottom row (`:9704-9721`); the 698 dead-cells jar draws its
/// two lid rows + the item icon (`:9722-9788`); every cell runs the shared-
/// seed flame tail (`:9789-9804`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn multi_tile_vines_in_wind(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    sunflower_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    top_left_x: i32,
    top_left_y: i32,
    size_x: i32,
    size_y: i32,
    disco: [u8; 3],
    master_color: f32,
    tile_frame_seed: u64,
    global_time: f32,
    // `Main.timeForVisualEffects` (`Main.cs:1280`): the exact per-update
    // `f64` tick counter (wraps at 216000), used by the 660 fairy-jar hue
    // (`TileDrawing.cs:9715`). `global_time` is the seconds clock and stays
    // the `GetTileFlameData` input (A07-0246).
    time_for_visuals: f64,
    out: &mut Vec<DrainSprite>,
    fairy_jars: &mut Vec<DrainFairyJar>,
    jar_items: &mut Vec<DrainJarItem>,
    flames: &mut Vec<DrainFlame>,
) {
    let mut wind_cycle = wind.cycle(top_left_x, top_left_y, sunflower_counter); // `:9436`.
    let num = wind_cycle; // `:9437`.
    wind_cycle += wind.get_highest_wind_grid_push_complex(
        top_left_x, top_left_y, size_x, size_y, 60, 1.26, 3, true,
    ); // `:9441`.
    let mut vector = [
        top_left_x as f32 * 16.0 + size_x as f32 * 16.0 * 0.5,
        top_left_y as f32 * 16.0,
    ]; // `:9442`.
    let Some(anchor_tile) = world.tile(top_left_x, top_left_y) else {
        return;
    };
    let kind = anchor_tile.kind;
    let mut vector2 = [0.0f32, -2.0]; // `:9446`.
    vector[0] += vector2[0];
    vector[1] += vector2[1]; // `:9447`.
    // The platform lift (`:9449-9453`): the 465/591/592 family checks BOTH
    // columns, the rest only when 1-wide.
    let wide_family = kind == 465 || kind == 591 || kind == 592;
    let lifted = if !wide_family {
        size_x == 1 && is_below_a_non_hammered_platform(world, top_left_x, top_left_y)
    } else {
        is_below_a_non_hammered_platform(world, top_left_x, top_left_y)
            && is_below_a_non_hammered_platform(world, top_left_x + 1, top_left_y)
    };
    if lifted {
        vector[1] -= 8.0;
        vector2[1] -= 8.0;
    }
    // The style state (`:9456-9461`): `num3` the optional height override,
    // `num5` the Y sway scale, `num2` the rotation
    // multiplier (negated at `:9650`), `flag2` the +16 anchor lift, `flag3`
    // the 698 wind-cancel.
    let mut num3: Option<f32> = None;
    let mut num5 = -4.0f32;
    let mut flag2 = false;
    let mut flag3 = false;
    let mut num2 = 0.15f32;
    // `offSet` (`:9642`): the 698 `offSet.X -= 10f` shifts the cell anchor
    // (`vector3`), not the draw position (`vector`).
    let mut off_set_x = 0.0f32;
    // The 592 glowmask (`:9633-9638`): `Glow_294`, white-alpha-0.
    let mut glow_592 = false;
    match kind {
        34 | 126 => {
            let (n3, n5, f2, scale) = planter_style(anchor_tile.frame_x, anchor_tile.frame_y);
            num3 = n3;
            num5 = n5;
            flag2 = f2;
            num2 *= scale;
        }
        42 => {
            let (n3, n5, f2, scale) = bottle_style(anchor_tile.frame_y);
            num3 = n3;
            num5 = n5;
            flag2 = f2;
            num2 *= scale;
        }
        95 | 270 | 271 | 444 | 454 | 572 | 581 | 660 => {
            num3 = Some(1.0);
            num5 = 0.0;
        }
        591 => {
            num5 = -2.0;
        }
        592 => {
            num5 = -2.0;
            glow_592 = true;
        }
        698 => {
            num5 = -1.0;
            // `offSet.X -= 10f` (`:9642`) — applied to `vector3` below, like
            // the C# offSet (an anchor shift, not the draw position).
            off_set_x = -10.0;
            flag3 = true;
        }
        _ => {}
    }
    if flag2 {
        vector[1] += 16.0; // `:9646-9649`.
    }
    num2 *= -1.0; // `:9650`.
    let flag4 = wind.in_a_place_with_wind(world, top_left_x, top_left_y, size_x, size_y);
    if flag3 || !flag4 {
        wind_cycle -= num; // `:9652-9655`.
    }
    // The shared flame seed (`:9656`, `:9794-9798`): the first non-zero
    // `flameSeed` across the object's cells wins and is reused for all.
    let mut shared_seed = 0u64;
    for i in top_left_x..top_left_x + size_x {
        for j in top_left_y..top_left_y + size_y {
            let Some(tile) = world.tile(i, j) else { continue };
            if tile.kind != kind || !is_visible(world, i, j, show_invisible) {
                continue; // `:9663`.
            }
            let wx = seam.weather_ctx(world);
            let (dd, half) = drain_draw_data(world, i, j, tile.kind, tile.frame_x, tile.frame_y, &wx);
            // `num7 = (j - topLeftY + 1) / sizeY`, 0 -> 0.1 (`:9670-9674`),
            // then the style override (`:9675-9678`) and the flag2 top-row
            // zero (`:9679-9682`).
            let mut num7 = (j - top_left_y + 1) as f32 / size_y as f32;
            if num7 == 0.0 {
                num7 = 0.1;
            }
            if let Some(n3) = num3 {
                num7 = n3;
            }
            if flag2 && j == top_left_y {
                num7 = 0.0;
            }
            let can_do_dust = rng.next_max(4) == 0; // `:9684`.
            let base = base_light(light, i, j);
            let tint = seam.cell_light(
                world, i, j, tile.kind, tile.frame_x, tile.frame_y, base, can_do_dust, rng,
            );
            // `vector3 = (i*16, j*16 + tileTop) + offSet + vector2`
            // (`:9692-9693`) — the 698 offSet lands here, on the anchor.
            let vector3 = [
                i as f32 * 16.0 + vector2[0] + off_set_x,
                j as f32 * 16.0 + dd.top as f32 + vector2[1],
            ];
            // `vector4 = (windCycle*num4, |windCycle|*num5*num7)` (`:9694`).
            let vector4_y = wind_cycle.abs() * num5 * num7;
            let origin = [vector[0] - vector3[0], vector[1] - vector3[1]]; // `:9695`.
            let vector5 = [vector[0], vector[1] + vector4_y]; // `:9701`.
            let num8 = wind_cycle * num2 * num7; // `:9703`.
            // `GetTileDrawTexture(...) == null -> continue` (`:9696-9700`):
            // an unframed cell skips the 660 pair, the tile draw, the 698
            // lids/icon, the flame tail AND the shared-seed latch below — the
            // dust roll + light chain above already ran (`:9684-9691`).
            if !has_draw_texture(tile) {
                continue;
            }
            // The 660 fairy-jar bottom row (`:9704-9721`): THREE draws — an
            // `Extra_260` white copy BEFORE the tile draw (`:9709`), the tile
            // draw itself (`:9711`, always), then the `Extra_260` HSL glow
            // (A=127) AFTER (`:9720`). The discarded `% 1f` computation at
            // `:9707` is dead — the glow re-derives it at `:9715`.
            if tile.kind == 660 && j == top_left_y + size_y - 1 {
                // `:9715` — `hslToRgb(((float)((i + j) % 200) * 0.11f +
                // (float)Main.timeForVisualEffects / 360f) % 1f, 1f, 0.8f)`.
                // The C# clock is the exact `f64` tick counter
                // `Main.timeForVisualEffects` (`Main.cs:1280`, 216000-tick
                // wrap), NOT `anim_time * 60` (A07-0246); the live renderer
                // uses the same clock (`multi_tile_vines.rs:469-471`).
                let hue =
                    (((i + j) % 200) as f32 * 0.11 + time_for_visuals as f32 / 360.0) % 1.0;
                let hsl = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.8);
                fairy_jars.push(DrainFairyJar {
                    x: i,
                    y: j,
                    frame_x: tile.frame_x,
                    frame_y: tile.frame_y,
                    dd,
                    half,
                    pos: vector5,
                    rot: num8,
                    origin,
                    flip: dd.flip,
                    glow_color: [hsl[0], hsl[1], hsl[2], 127.0 / 255.0],
                });
            }
            // The tile draw (`:9711`) runs for EVERY cell, the 660 bottom row
            // included (it sits between the two Extra_260 copies).
            {
                let glow = if glow_592 {
                    Some(DrainGlow {
                        // `:9633-9638`: `texture2D = GlowMask[294]`,
                        // `color = new Color(255, 255, 255, 0)`.
                        mask: 294,
                        src_y_add: 0,
                        // `:9702`/`:9791` — the 592 glow draws the sprite
                        // `rectangle` unchanged.
                        omit_add_fr_x: false,
                        full_height: false,
                        color: [1.0, 1.0, 1.0, 0.0],
                    })
                } else {
                    None
                };
                out.push(DrainSprite {
                    kind: tile.kind,
                    x: i,
                    y: j,
                    frame_x: tile.frame_x,
                    frame_y: tile.frame_y,
                    dd,
                    half,
                    pos: vector5,
                    rot: num8,
                    origin,
                    tint,
                    alpha: 1.0,
                    flip: dd.flip,
                    paint: tile.paint(),
                    glow,
                });
            }
            // The 698 dead-cells jar (`:9722-9788`): the two lid rows + the
            // item icon. The TE lookup is at the ANCHOR (`:9722`).
            if tile.kind == 698 {
                drain_dead_cells_jar(
                    world, top_left_x, top_left_y, i, j, tile.frame_x, tile.frame_y,
                    tile.paint(), dd, half, vector5, num8, origin, tint, disco,
                    master_color, jar_items, out,
                );
            }
            // The flame tail (`:9789-9804`).
            let fd = tr_core::flame::tile_flame_data(
                i, j, tile.kind, tile.frame_x, tile.frame_y, tile_frame_seed, global_time, disco,
            );
            // `:9794-9797` — the latch runs for EVERY cell, even when
            // `flameCount == 0`, so a count-0 top cell still seeds the tail.
            if shared_seed == 0 {
                shared_seed = fd.seed;
            }
            if fd.count > 0 {
                let mut seed = shared_seed;
                let sheet = match tile.kind {
                    270 => DrainFlameSheet::FireflyJar,
                    271 => DrainFlameSheet::LightningBugJar,
                    581 => DrainFlameSheet::Glow291,
                    _ => DrainFlameSheet::Flames(fd.sheet),
                };
                // `rectangle` (`:9702`): `(tileFrameX + addFrX, tileFrameY +
                // addFrY, tileWidth, tileHeight - halfBrickHeight)`, where the
                // frame locals are the `GetTileDrawData`-mutated ones.
                let src = [
                    dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x,
                    dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y,
                    dd.width as i16,
                    dd.height as i16 - half,
                ];
                for _ in 0..fd.count {
                    let x2 = tr_core::flame::random_int(&mut seed, fd.rx.0, fd.rx.1) as f32 * fd.mx;
                    let y2 = tr_core::flame::random_int(&mut seed, fd.ry.0, fd.ry.1) as f32 * fd.my;
                    flames.push(DrainFlame {
                        sheet,
                        src,
                        flip: dd.flip,
                        pos: [vector5[0] + x2, vector5[1] + y2],
                        rot: num8,
                        origin,
                        color: fd.color,
                    });
                }
            }
        }
    }
}

/// The 698 jar's lid rows + item icon (`TileDrawing.cs:9722-9788`). The jar
/// texture draws three stacked rects (base, +46, +92); the bottom two carry
/// the rarity-derived colours. The item icon's centre is the rotated
/// `(-2, 24+num11)` offset. `num9 = tileFrameX / 38` on the `/18*38`-remapped
/// local (`:4638`) picks the lid style.
/// The TE lookup is at the ANCHOR `(top_left_x, top_left_y)` (`:9722`).
#[allow(clippy::too_many_arguments)]
fn drain_dead_cells_jar(
    world: &World,
    top_left_x: i32,
    top_left_y: i32,
    i: i32,
    j: i32,
    frame_x: i16,
    frame_y: i16,
    paint: u8,
    dd: TileDrawData,
    half: i16,
    vector5: [f32; 2],
    num8: f32,
    origin: [f32; 2],
    tint: [f32; 3],
    disco: [u8; 3],
    master_color: f32,
    jar_items: &mut Vec<DrainJarItem>,
    out: &mut Vec<DrainSprite>,
) {
    // The whole three-draw block is gated on
    // `TileEntity.TryGetAt<TEDeadCellsDisplayJar>(topLeftX, topLeftY)`
    // (`:9722`, the ANCHOR — not the per-cell position): without that TE the
    // jar draws only its body (`:9711`), never the lid rows. An empty jar
    // keeps the default `(150,150,255)` lid (`num12 = 1`).
    let Some(entity) = world
        .tile_entities
        .get_at(top_left_x as i16, top_left_y as i16)
    else {
        return;
    };
    if entity.kind != tr_core::tile_entities::TeKind::DeadCellsDisplayJar {
        return;
    }
    let item = match &entity.data {
        tr_core::tile_entities::TeData::Item(Some(it)) if !it.is_air() => Some(*it),
        _ => None,
    };
    // C# remaps the local first — `tileFrameX = (short)(tileFrameX / 18 * 38)`
    // (`:4638`) — and only then does `num9 = tileFrameX / 38` (`:9725`), so
    // `num9` is the frame COLUMN (`rawFrameX / 18`), not `rawFrameX / 38`.
    let remapped_fx = dd.frame_x_override.unwrap_or(frame_x);
    let num9 = remapped_fx as i32 / 38; // `:9725`.
    let (num10, num11) = match num9 {
        1 => (18.0f32, 0i32),
        2 => (20.0, 0),
        _ => (22.0, -1),
    }; // `:9726-9740`.
    // The rarity colour (`TileDrawing.cs:9745-9759`): `num12 = item.rare`,
    // forced to -12 when `item.expert` (`:9750-9753`). The TE stores a
    // PREFIXED item (`TEDeadCellsDisplayJar.TryPlacing`/`ReadExtraData` call
    // `Item.Prefix`, `TEDeadCellsDisplayJar.cs:82-83`/`:50-51`), whose
    // `Item.Prefix` shifts the rarity by +-1/+-2 with the [-1, 11] clamp
    // (`Item.cs:582-597`); `prefixed_stats` reproduces that shift, so the
    // base registry `rare` is only the fallback. The `expert` flag stays a
    // per-type `Item.SetDefaults` registry property.
    let (rare, expert) = match item {
        Some(it) => crate::registry::get(it.kind).map_or((0, false), |d| {
            let rare = crate::prefix::prefixed_stats(it.kind, it.prefix as u16)
                .map_or(d.rare, |s| s.rare);
            (rare, d.expert)
        }),
        None => (1, false),
    };
    // `int num12 = item.rare; if (item.expert) num12 = -12;` (`:9749-9753`):
    // the fold gates BOTH the HSL recolour and the +46 alpha below.
    let num12 = if expert { -12 } else { rare };
    let color3 = jar_rarity_color(rare, expert, disco, master_color);
    let hsl = rgb_to_hsl(color3);
    let mut color4 = color3;
    // `color3 *= 0.25f` (`TileDrawing.cs:9764`) — the XNA byte scale.
    let c3 = [
        (color3[0] as f32 * 0.25) as u8,
        (color3[1] as f32 * 0.25) as u8,
        (color3[2] as f32 * 0.25) as u8,
    ];
    // `if (num12 != -1) color4 = hslToRgb(h, clamp(s+0.5), clamp(l), 127)`
    // (`TileDrawing.cs:9765-9768`).
    if num12 != -1 {
        let s = (hsl[1] + 0.5).clamp(0.0, 1.0);
        let l = hsl[2].clamp(0.0, 1.0);
        let rgb = tr_core::tile_light::hsl_to_rgb(hsl[0], s, l);
        color4 = [
            (rgb[0] * 255.0) as u8,
            (rgb[1] * 255.0) as u8,
            (rgb[2] * 255.0) as u8,
        ];
    }
    // The +92 row (`value3`, `TileDrawing.cs:9769`): tinted `color3 * 0.25`.
    // `Color * float` scales alpha too (`(int)(255 * 0.25)` = 63), so this row
    // is translucent — the plan used to drop that because `tint` was RGB-only.
    let alpha92 = (255.0f32 * 0.25) as u8 as f32 / 255.0;
    let mut dd_bottom = dd;
    dd_bottom.add_fr_y += 92;
    out.push(DrainSprite {
        kind: 698, x: i, y: j, frame_x, frame_y, dd: dd_bottom, half,
        pos: vector5, rot: num8, origin,
        tint: [c3[0] as f32 / 255.0, c3[1] as f32 / 255.0, c3[2] as f32 / 255.0],
        alpha: alpha92,
        flip: dd.flip, paint, glow: None,
    });
    // The item icon (`:9782-9784`).
    if let Some(it) = item {
        let mut spin_y = 24.0 + num11 as f32;
        match num9 {
            1 => spin_y += 4.0,
            2 => spin_y += 6.0,
            _ => {}
        }
        let (s, c) = num8.sin_cos();
        let spin = [-2.0, spin_y];
        let rotated = [spin[0] * c - spin[1] * s, spin[0] * s + spin[1] * c];
        let center = [vector5[0] + rotated[0] + 2.0, vector5[1] + rotated[1]];
        let env = [
            tint[0] + (1.0 - tint[0]) * 0.5,
            tint[1] + (1.0 - tint[1]) * 0.5,
            tint[2] + (1.0 - tint[2]) * 0.5,
        ];
        jar_items.push(DrainJarItem {
            item_kind: it.kind,
            center,
            env_light: env,
            size_limit: num10,
            rot: num8,
            // `scale: item.scale` (`:9784`) — the prefixed instance scale
            // (`Item.cs:582`); the registry row alone misses the prefix's
            // size multiplier.
            scale: crate::prefix::prefixed_stats(it.kind, it.prefix as u16)
                .map_or(1.0, |s| s.scale),
            context: 40, // `:9784`'s `context:` argument.
        });
    }
    // The +46 row (`rectangle2`, `TileDrawing.cs:9741`/`:9787`): tinted `color4`.
    // A = 127 from `hslToRgb(..., 127)` (`:9767`); the `num12 == -1` arm keeps
    // `color4 = color3`, i.e. the original opaque alpha (`:9763`).
    let alpha46 = if num12 != -1 { 127.0 / 255.0 } else { 1.0 };
    let mut dd_mid = dd;
    dd_mid.add_fr_y += 46;
    out.push(DrainSprite {
        kind: 698, x: i, y: j, frame_x, frame_y, dd: dd_mid, half,
        pos: vector5, rot: num8, origin,
        tint: [color4[0] as f32 / 255.0, color4[1] as f32 / 255.0, color4[2] as f32 / 255.0],
        alpha: alpha46,
        flip: dd.flip, paint, glow: None,
    });
}

/// `DrawMultiTileVines` (`TileDrawing.cs:9016-9075`): drain bucket 3. Per
/// point: the active gate (`:9030`), the per-type size table, then
/// [`multi_tile_vines_in_wind`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn drain_multi_tile_vines(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    sunflower_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    show_invisible: bool,
    disco: [u8; 3],
    master_color: f32,
    tile_frame_seed: u64,
    global_time: f32,
    time_for_visuals: f64,
    points: &[(i32, i32)],
    out: &mut Vec<DrainSprite>,
    fairy_jars: &mut Vec<DrainFairyJar>,
    jar_items: &mut Vec<DrainJarItem>,
    flames: &mut Vec<DrainFlame>,
) {
    for &(x, y) in points {
        let Some(tile) = world.tile(x, y) else { continue };
        if !tile.active() {
            continue; // `:9030`.
        }
        let (size_x, size_y) = multi_tile_vine_size(tile.kind);
        multi_tile_vines_in_wind(
            world, wind, light, sunflower_counter, rng, seam, show_invisible,
            x, y, size_x, size_y, disco, master_color, tile_frame_seed, global_time,
            time_for_visuals, out, fairy_jars, jar_items, flames,
        );
    }
}

// ---------------------------------------------------------------------------
// The PostDrawTiles drain order — TileDrawing.cs:419-447
// ---------------------------------------------------------------------------

/// One `PostDrawTiles(false)` pass (`TileDrawing.cs:426-435`), in C# call
/// order. UNION keep-one (contract §2.3): the g32 `PostPass` copy dropped;
/// this enum drives the DRAIN bodies and the g29 outer `PostDrawStep`
/// order maps onto it via [`drain_pass_for_post_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrainPass {
    MultiTileVines,
    MultiTileGrass,
    VoidLenses,
    TeleportationPylons,
    MasterTrophies,
    Grass,
    AnyDirectionalGrass,
    Trees,
    Vines,
    ReverseVines,
}

/// `PostDrawTiles(false)`'s ten-pass order (`TileDrawing.cs:426-435`). The
/// `EndBatch` + `NatureAfterAllObjects` tail (`:436-438`) is the g29/g32
/// orchestration's concern — the drains stop at `DrawReverseVines`.
pub(crate) const POST_DRAW_DRAIN_ORDER: [DrainPass; 10] = [
    DrainPass::MultiTileVines,
    DrainPass::MultiTileGrass,
    DrainPass::VoidLenses,
    DrainPass::TeleportationPylons,
    DrainPass::MasterTrophies,
    DrainPass::Grass,
    DrainPass::AnyDirectionalGrass,
    DrainPass::Trees,
    DrainPass::Vines,
    DrainPass::ReverseVines,
];

/// The registry bucket each drain pass walks — the `int num = N` head of
/// each C# pass (`:9020`/`:8929`/`:8899`/`:8829`/`:8785`/`:8511`/`:8569`/
/// `:8215`/`:9081`/`:9096`). `BiomeGrass` (5) is never drained.
pub(crate) fn drain_pass_bucket(pass: DrainPass) -> usize {
    match pass {
        DrainPass::MultiTileVines => BUCKET_MULTI_TILE_VINE,
        DrainPass::MultiTileGrass => BUCKET_MULTI_TILE_GRASS,
        DrainPass::VoidLenses => BUCKET_VOID_LENS,
        DrainPass::TeleportationPylons => BUCKET_TELEPORTATION_PYLON,
        DrainPass::MasterTrophies => BUCKET_MASTER_TROPHY,
        DrainPass::Grass => BUCKET_WINDY_GRASS,
        DrainPass::AnyDirectionalGrass => BUCKET_ANY_DIRECTIONAL_GRASS,
        DrainPass::Trees => BUCKET_TREE,
        DrainPass::Vines => BUCKET_VINE,
        DrainPass::ReverseVines => BUCKET_REVERSE_VINE,
    }
}

/// The seam for the already-ported sprite bodies (Trees / Vines / Pylons /
/// Trophies / VoidLenses): the drain driver walks the bucket points in C#
/// order and hands each to the existing pass (`foliage.rs::draw_tree_foliage`
/// per-marker, `vines.rs::draw_vines` per-root, `pylons.rs::*_sprites`
/// per-anchor). The merge binds these to the real passes; the driver itself
/// owns only the order + the per-point active gate.
pub(crate) trait PortedBodyDrain {
    /// `DrawTrees` (`:8211-8486`): one Tree-bucket point. The C# gates on
    /// `tile == null || !tile.active()` (`:8225`) then the type switch; the
    /// ported `foliage.rs` body owns the canopy/branch maths.
    fn tree_point(&mut self, world: &World, x: i32, y: i32);
    /// `DrawVines` (`:9077-9090`): one Vine-bucket root → `DrawVineStrip`.
    fn vine_root(&mut self, world: &World, x: i32, y: i32);
    /// `DrawVoidLenses` (`:8895-8923`): one VoidLens-bucket point.
    fn void_lens_point(&mut self, world: &World, x: i32, y: i32);
    /// `DrawTeleportationPylons` (`:8825-8894`): one pylon anchor.
    fn pylon_point(&mut self, world: &World, x: i32, y: i32);
    /// `DrawMasterTrophies` (`:8781-8824`): one trophy anchor.
    fn trophy_point(&mut self, world: &World, x: i32, y: i32);
    /// The `_rand`-carrying entry the driver calls for the passes whose C#
    /// body draws from the ONE shared `TileDrawing._rand` (`:104`/`:191`):
    /// `DrawTrees` (`Next(28, 42)` for a style-14 tree, `:8283`/`:8335`/
    /// `:8390`), `DrawTeleportationPylons` (`Next(4)` + the gated `Next(10)`,
    /// `:8855-8856`) and `DrawVines` (`Next(480)`, `:9298`).
    ///
    /// REQUIRED (A07-0116): the old default bodies forwarded to the
    /// rng-free methods and silently dropped `_rng`, so a binder that did
    /// not override them left the shared stream offset from C#'s
    /// `TileDrawing._rand`. Every binder must consume the C# rolls in pass
    /// order (or explicitly document why the pass draws nothing).
    fn tree_point_with_rng(&mut self, world: &World, x: i32, y: i32, rng: &mut UnifiedRandom);
    /// See [`PortedBodyDrain::tree_point_with_rng`].
    fn vine_root_with_rng(&mut self, world: &World, x: i32, y: i32, rng: &mut UnifiedRandom);
    /// See [`PortedBodyDrain::tree_point_with_rng`].
    fn pylon_point_with_rng(&mut self, world: &World, x: i32, y: i32, rng: &mut UnifiedRandom);
}

/// UNION (contract §2.3): the g29 `PostDrawStep` → drain-pass map — the
/// ten nature steps bind to [`drain_one_pass`]; `EndBatch`/
/// `NatureAfterAllObjects` are the batch/nature seam, the two TE passes
/// are d57's doll/hat-rack passes — all four map to `None` here (the g32
/// `post_pass_bucket` `None`-arm fold, its literal-usize copy dropped).
pub(crate) fn drain_pass_for_post_step(
    step: crate::render::tile_pass::PostDrawStep,
) -> Option<DrainPass> {
    use crate::render::tile_pass::PostDrawStep as S;
    match step {
        S::DrawMultiTileVines => Some(DrainPass::MultiTileVines),
        S::DrawMultiTileGrass => Some(DrainPass::MultiTileGrass),
        S::DrawVoidLenses => Some(DrainPass::VoidLenses),
        S::DrawTeleportationPylons => Some(DrainPass::TeleportationPylons),
        S::DrawMasterTrophies => Some(DrainPass::MasterTrophies),
        S::DrawGrass => Some(DrainPass::Grass),
        S::DrawAnyDirectionalGrass => Some(DrainPass::AnyDirectionalGrass),
        S::DrawTrees => Some(DrainPass::Trees),
        S::DrawVines => Some(DrainPass::Vines),
        S::DrawReverseVines => Some(DrainPass::ReverseVines),
        S::EndBatch
        | S::NatureAfterAllObjects
        | S::DrawEntitiesHatRacks
        | S::DrawEntitiesDisplayDolls => None,
    }
}

/// `PostDrawTiles(false)` (`TileDrawing.cs:419-447`): drain all ten buckets
/// in C# order. UNION fold (contract §1.4): a thin loop over
/// [`drain_one_pass`] — the g29 `post_draw_tiles` driver binds each of its
/// ten nature steps through the per-pass dispatch individually (via
/// [`drain_pass_for_post_step`]); this block-order driver stays as the
/// frozen witness path. The `_rand` stream is shared across the grass/vine
/// drains in pass order (the C# `_rand` is one `UnifiedRandom` per
/// `TileDrawing`, `:104`/`:191`) — the sharing survives the fold because
/// the caller threads ONE `&mut UnifiedRandom` through every dispatch.
#[allow(clippy::too_many_arguments)]
pub(crate) fn post_draw_drain_order(
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    grass_counter: f64,
    sunflower_counter: f64,
    vine_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    ported: &mut impl PortedBodyDrain,
    show_invisible: bool,
    disco: [u8; 3],
    master_color: f32,
    tile_frame_seed: u64,
    global_time: f32,
    time_for_visuals: f64,
    buckets: &[Vec<(i32, i32)>; 11],
    sprites: &mut Vec<DrainSprite>,
    fairy_jars: &mut Vec<DrainFairyJar>,
    rising: &mut Vec<RisingVineSegment>,
    jar_items: &mut Vec<DrainJarItem>,
    flames: &mut Vec<DrainFlame>,
) {
    for pass in POST_DRAW_DRAIN_ORDER {
        drain_one_pass(
            pass, world, wind, light, grass_counter, sunflower_counter,
            vine_counter, rng, seam, ported, show_invisible, disco,
            master_color, tile_frame_seed, global_time, time_for_visuals,
            buckets, sprites, fairy_jars, rising, jar_items, flames,
        );
    }
}

/// One `PostDrawTiles(false)` nature pass — the per-pass dispatch the g29
/// `TilePassSeams::post_draw_pass(step)` seam binds to (contract §1.4/
/// §2.3). The five MISSING bodies (MultiTileVines / MultiTileGrass /
/// Grass / AnyDirectionalGrass / ReverseVines) run through this module's
/// drains; the five ported bodies (VoidLenses / Pylons / Trophies / Trees /
/// Vines) run through the [`PortedBodyDrain`] seam. `buckets` is the g30
/// `SpecialPoints.buckets` array passed by reference (no second registry).
#[allow(clippy::too_many_arguments)]
pub(crate) fn drain_one_pass(
    pass: DrainPass,
    world: &World,
    wind: &Wind,
    light: &tr_core::lighting::LightMap,
    grass_counter: f64,
    sunflower_counter: f64,
    vine_counter: f64,
    rng: &mut UnifiedRandom,
    seam: &mut impl DrainCellLight,
    ported: &mut impl PortedBodyDrain,
    show_invisible: bool,
    disco: [u8; 3],
    master_color: f32,
    tile_frame_seed: u64,
    global_time: f32,
    time_for_visuals: f64,
    buckets: &[Vec<(i32, i32)>; 11],
    sprites: &mut Vec<DrainSprite>,
    fairy_jars: &mut Vec<DrainFairyJar>,
    rising: &mut Vec<RisingVineSegment>,
    jar_items: &mut Vec<DrainJarItem>,
    flames: &mut Vec<DrainFlame>,
) {
    let points = &buckets[drain_pass_bucket(pass)];
    match pass {
        DrainPass::MultiTileVines => drain_multi_tile_vines(
            world, wind, light, sunflower_counter, rng, seam, show_invisible,
            disco, master_color, tile_frame_seed, global_time, time_for_visuals,
            points, sprites, fairy_jars, jar_items, flames,
        ),
        DrainPass::MultiTileGrass => drain_multi_tile_grass(
            world, wind, light, sunflower_counter, rng, seam, show_invisible,
            points, sprites,
        ),
        DrainPass::Grass => drain_grass(
            world, wind, light, grass_counter, rng, seam, show_invisible,
            points, sprites,
        ),
        DrainPass::AnyDirectionalGrass => drain_any_directional_grass(
            world, wind, light, grass_counter, rng, seam, show_invisible,
            points, disco, sprites,
        ),
        DrainPass::ReverseVines => {
            drain_reverse_vines(world, wind, vine_counter, show_invisible, points, rising)
        }
        DrainPass::Trees => {
            for &(x, y) in points {
                // `tile == null || !tile.active()` (`:8225`).
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    ported.tree_point_with_rng(world, x, y, rng);
                }
            }
        }
        DrainPass::Vines => {
            for &(x, y) in points {
                ported.vine_root_with_rng(world, x, y, rng);
            }
        }
        DrainPass::VoidLenses => {
            for &(x, y) in points {
                ported.void_lens_point(world, x, y);
            }
        }
        DrainPass::TeleportationPylons => {
            for &(x, y) in points {
                // `tile == null || !tile.active()` (`:8833`).
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    ported.pylon_point_with_rng(world, x, y, rng);
                }
            }
        }
        DrainPass::MasterTrophies => {
            for &(x, y) in points {
                // `tile != null && tile.active() && IsVisible` (`:8794`).
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    ported.trophy_point(world, x, y);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests-as-code (written, NOT run — code-only mode)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;
    use tr_core::lighting::LightMap;

    fn world(w: i32, h: i32) -> World {
        let mut world = World::new("t".into(), w, h);
        world.compute_column_surface();
        world.compute_chunks();
        world
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags = FLAG_ACTIVE;
        w.tiles[i].frame_x = fx;
        w.tiles[i].frame_y = fy;
    }

    fn calm_wind() -> Wind {
        let mut wind = Wind::new(7);
        wind.speed_current = 0.0;
        wind.world_surface = f64::INFINITY;
        wind
    }

    fn windy() -> Wind {
        let mut wind = Wind::new(7);
        wind.speed_current = 0.5;
        wind.world_surface = f64::INFINITY;
        wind
    }

    /// A counting seam: records the per-cell `Next(4)` flags the drains drew,
    /// proving the `_rand` consumption order (the stream-order rule).
    struct CountingLight {
        flags: Vec<bool>,
    }
    impl DrainCellLight for CountingLight {
        fn cell_light(
            &mut self,
            _world: &World,
            _x: i32,
            _y: i32,
            _kind: u16,
            _frame_x: i16,
            _frame_y: i16,
            base: [f32; 3],
            can_do_dust: bool,
            _rng: &mut UnifiedRandom,
        ) -> [f32; 3] {
            self.flags.push(can_do_dust);
            base
        }
    }

    /// A recording ported-body seam: logs the (pass, x, y) order.
    #[derive(Default)]
    struct RecordingBodies {
        calls: Vec<(&'static str, i32, i32)>,
    }
    impl PortedBodyDrain for RecordingBodies {
        fn tree_point(&mut self, _w: &World, x: i32, y: i32) {
            self.calls.push(("tree", x, y));
        }
        fn vine_root(&mut self, _w: &World, x: i32, y: i32) {
            self.calls.push(("vine", x, y));
        }
        fn void_lens_point(&mut self, _w: &World, x: i32, y: i32) {
            self.calls.push(("lens", x, y));
        }
        fn pylon_point(&mut self, _w: &World, x: i32, y: i32) {
            self.calls.push(("pylon", x, y));
        }
        fn trophy_point(&mut self, _w: &World, x: i32, y: i32) {
            self.calls.push(("trophy", x, y));
        }
        // A07-0116: the rng-carrying methods are required; this witness
        // seam logs the order and consumes no rolls.
        fn tree_point_with_rng(&mut self, w: &World, x: i32, y: i32, _rng: &mut UnifiedRandom) {
            self.tree_point(w, x, y);
        }
        fn vine_root_with_rng(&mut self, w: &World, x: i32, y: i32, _rng: &mut UnifiedRandom) {
            self.vine_root(w, x, y);
        }
        fn pylon_point_with_rng(&mut self, w: &World, x: i32, y: i32, _rng: &mut UnifiedRandom) {
            self.pylon_point(w, x, y);
        }
    }

    // -- ClimbCatTail --------------------------------------------------------

    /// Witness: `ClimbCatTail` (`TileDrawing.cs:8994-9014`) counts the rows
    /// up to (and including) the `frameX >= 180` flame top; a non-519 cell
    /// stops the walk without counting.
    #[test]
    fn w4_g31_climb_cat_tail_counts_to_the_flame_top() {
        let mut w = world(20, 40);
        // A 3-tall campfire: rows 22/21 body (frameX 0), row 20 flame top.
        put(&mut w, 5, 22, 519, 0, 36);
        put(&mut w, 5, 21, 519, 0, 18);
        put(&mut w, 5, 20, 519, 180, 0);
        assert_eq!(climb_cat_tail(&w, 5, 22), 3);
        // No flame top: the walk counts every 519 row until a non-519 cell.
        let mut w2 = world(20, 40);
        put(&mut w2, 5, 22, 519, 0, 36);
        put(&mut w2, 5, 21, 519, 0, 18);
        // row 20 is air -> stops, count 2.
        assert_eq!(climb_cat_tail(&w2, 5, 22), 2);
    }

    /// Witness: the `num2 > 10` floor (`:8998`) — a campfire at row 10 or
    /// below counts nothing.
    #[test]
    fn w4_g31_climb_cat_tail_stops_at_row_ten() {
        let mut w = world(20, 40);
        put(&mut w, 5, 10, 519, 0, 0);
        assert_eq!(climb_cat_tail(&w, 5, 10), 0);
    }

    // -- The size tables -----------------------------------------------------

    /// Witness: `DrawMultiTileVines`' size table (`TileDrawing.cs:9032-9071`).
    #[test]
    fn w4_g31_multi_tile_vine_size_table() {
        assert_eq!(multi_tile_vine_size(34), (3, 3));
        assert_eq!(multi_tile_vine_size(454), (4, 3));
        assert_eq!(multi_tile_vine_size(42), (1, 2));
        assert_eq!(multi_tile_vine_size(660), (1, 2));
        assert_eq!(multi_tile_vine_size(91), (1, 3));
        assert_eq!(multi_tile_vine_size(95), (2, 2));
        assert_eq!(multi_tile_vine_size(465), (2, 3));
        assert_eq!(multi_tile_vine_size(592), (2, 3));
        assert_eq!(multi_tile_vine_size(698), (1, 1));
        assert_eq!(multi_tile_vine_size(999), (1, 1));
    }

    /// Witness: `DrawMultiTileGrass`' size table (`TileDrawing.cs:8941-8988`),
    /// incl. the 233 row-0 width split (`:8953`).
    #[test]
    fn w4_g31_multi_tile_grass_size_table() {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 233, 0, 0);
        put(&mut w, 8, 20, 233, 0, 36);
        assert_eq!(multi_tile_grass_size(&w, 27, 5, 20), (2, 5));
        assert_eq!(multi_tile_grass_size(&w, 236, 5, 20), (2, 2));
        assert_eq!(multi_tile_grass_size(&w, 233, 5, 20), (3, 2)); // row 0
        assert_eq!(multi_tile_grass_size(&w, 233, 8, 20), (2, 2)); // row 36
        assert_eq!(multi_tile_grass_size(&w, 530, 5, 20), (3, 2));
        assert_eq!(multi_tile_grass_size(&w, 489, 5, 20), (2, 3));
        assert_eq!(multi_tile_grass_size(&w, 493, 5, 20), (1, 2));
        assert_eq!(multi_tile_grass_size(&w, 521, 5, 20), (2, 2));
    }

    // -- The style tables ----------------------------------------------------

    /// Witness: the 34/126 planter style table (`TileDrawing.cs:9462-9549`)
    /// — the `frameY/54 + frameX/108*37` index and the per-style tuples.
    #[test]
    fn w4_g31_planter_style_table() {
        // style 9: frameY 486 (486/54=9), frameX 0.
        assert_eq!(planter_style(0, 486), (None, -1.0, true, 0.3));
        // style 11: frameY 594.
        assert_eq!(planter_style(0, 594), (Some(1.0), 0.0, false, 0.5));
        // style 23: frameY 1242.
        assert_eq!(planter_style(0, 1242), (Some(0.0), 0.0, false, 1.0));
        // style 40: frameY 2160 -> num5 -2, flag2, half.
        assert_eq!(planter_style(0, 2160), (None, -2.0, true, 0.5));
        // style 44: frameY 2376 -> num5 -3.
        assert_eq!(planter_style(0, 2376), (None, -3.0, false, 1.0));
        // style 67: frameY 3618 -> num3 1.
        assert_eq!(planter_style(0, 3618), (Some(1.0), 0.0, false, 1.0));
        // The frameX column shift: frameX 108 adds 37 to the index.
        // frameY 0 + frameX 108 -> style 37 (None, -1, true, 0.5).
        assert_eq!(planter_style(108, 0), (None, -1.0, true, 0.5));
    }

    /// Witness: the 42 bottle style table (`TileDrawing.cs:9550-9617`) —
    /// incl. the `:9603-9604` dead-write (`num3 = 0f; num3 = null;` — the
    /// second write wins, so styles 40-43 are `(None, -1, true, 1)`).
    #[test]
    fn w4_g31_bottle_style_table_and_dead_write() {
        assert_eq!(bottle_style(0), (None, -1.0, false, 1.0)); // style 0
        assert_eq!(bottle_style(324), (Some(0.0), 0.0, false, 1.0)); // style 9
        assert_eq!(bottle_style(1404), (None, -1.0, true, 1.0)); // style 39
        // styles 40-43: the dead `num3 = 0f` is overwritten by `num3 = null`.
        assert_eq!(bottle_style(1440), (None, -1.0, true, 1.0)); // style 40
        assert_eq!(bottle_style(1548), (None, -1.0, true, 1.0)); // style 43
        assert_eq!(bottle_style(1944), (Some(0.0), 0.0, false, 1.0)); // style 54
    }

    // -- DrawGrass -----------------------------------------------------------

    /// Witness: `DrawGrass` (`TileDrawing.cs:8507-8563`) — the calm-wind
    /// sprite anchors at `(x*16+8, y*16+16)`, origin `(w/2, 16-half-top)`,
    /// rotation 0; the `_rand.Next(4)` flag is consumed once per cell.
    #[test]
    fn w4_g31_drain_grass_calm_anchor_and_origin() {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 3, 0, 0); // a grass cell (type 3)
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = CountingLight { flags: Vec::new() };
        let mut out = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        assert_eq!(out.len(), 1);
        let s = &out[0];
        assert_eq!(s.pos, [5.0 * 16.0 + 8.0, 20.0 * 16.0 + 16.0]);
        assert_eq!(s.rot, 0.0);
        assert_eq!(s.origin, [s.dd.width as f32 * 0.5, (16 - s.half - s.dd.top) as f32]);
        assert_eq!(seam.flags.len(), 1); // one Next(4) per cell
    }

    /// Witness: the wind gates (`:8542-8549`) — a wind-blocking wall zeroes
    /// the cycle even in a windy place; the grid push still adds.
    #[test]
    fn w4_g31_drain_grass_wall_blocks_wind() {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 3, 0, 0);
        let i = w.index(5, 20);
        w.tiles[i].wall = 1; // a non-AllowsWind wall
        let wind = windy();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        // The cycle is zeroed (wall), the grid push is 0 (no stamps), so the
        // sprite stays at the base anchor.
        assert_eq!(out[0].pos, [5.0 * 16.0 + 8.0, 20.0 * 16.0 + 16.0]);
        assert_eq!(out[0].rot, 0.0);
    }

    /// Witness: the active+visible gate (`:8519`) — an inactive cell and an
    /// Echo-coated cell (without sight) draw nothing, but the inactive cell
    /// consumes NO rand (the gate precedes the roll).
    #[test]
    fn w4_g31_drain_grass_gates_skip_before_the_roll() {
        let mut w = world(20, 40);
        // inactive cell
        let i = w.index(5, 20);
        w.tiles[i].kind = 3;
        w.tiles[i].flags = 0; // not active
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = CountingLight { flags: Vec::new() };
        let mut out = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        assert!(out.is_empty());
        assert!(seam.flags.is_empty()); // no roll for a gated cell
        // Echo-coated active cell: `IsVisible(tile)` is false without sight
        // (`TileDrawing.cs:1431-1452`), so the gate skips before the roll.
        let mut w_echo = world(20, 40);
        put(&mut w_echo, 5, 20, 3, 0, 0);
        w_echo.set_invisible_block(5, 20, true);
        let mut seam_echo = CountingLight { flags: Vec::new() };
        let mut out_echo = Vec::new();
        drain_grass(
            &w_echo, &wind, &light, 0.4, &mut rng, &mut seam_echo, false, &[(5, 20)],
            &mut out_echo,
        );
        assert!(out_echo.is_empty());
        assert!(seam_echo.flags.is_empty());
        // With sight (`show_invisible == true`) the Echo-coated cell draws and
        // takes its one `Next(4)` roll.
        let mut seam_sight = CountingLight { flags: Vec::new() };
        let mut out_sight = Vec::new();
        drain_grass(
            &w_echo, &wind, &light, 0.0, &mut rng, &mut seam_sight, true, &[(5, 20)],
            &mut out_sight,
        );
        assert_eq!(out_sight.len(), 1);
        assert_eq!(seam_sight.flags.len(), 1);
    }

    /// Witness: the drain path runs the `GetTileDrawData` world corrections —
    /// a Daybloom (83, style 0 = `frameX / 18`) blooms by day
    /// (`WorldGen.IsAlchemyPlantHarvestable`, `WorldGen.cs:66779-66811`) and
    /// the draw texture re-picks sheet 84 (`TileDrawing.cs:1167-1169` /
    /// `:1470-1475`, the `DrawGrass` repeat at `:8535-8539`). Before the fix
    /// the drain left `sheet_kind_override` at `None` and drew `Tiles_83`.
    #[test]
    fn w4_g31_drain_grass_blooming_herb_picks_sheet_84() {
        let mut w = world(20, 40);
        w.day_time = true;
        put(&mut w, 5, 20, 83, 0, 0); // style 0 = daybloom
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].dd.sheet_kind_override, Some(84));
        assert_eq!(out[0].sheet_kind(), 84);
        assert_eq!(out[0].kind, 83, "the tile id itself stays 83");
    }

    /// Witness: the weather seam hook — `WorldGen.IsAlchemyPlantHarvestable`
    /// reads the LIVE `Main.raining` / `Main.cloudAlpha` (`WorldGen.cs:66793`/
    /// `:66805`), not the save snapshot; a waterleaf (83, style 4 =
    /// `frameX / 18 == 4`) on a dry world draws sheet 84 when the seam reports
    /// live rain or any cloud, and stays 83 under the dry default.
    #[test]
    fn w4_g31_drain_grass_weather_hook_picks_sheet_84() {
        struct LiveRain {
            raining: bool,
            cloud_alpha: f32,
        }
        impl DrainCellLight for LiveRain {
            fn cell_light(
                &mut self,
                _world: &World,
                _x: i32,
                _y: i32,
                _kind: u16,
                _frame_x: i16,
                _frame_y: i16,
                base: [f32; 3],
                _can_do_dust: bool,
                _rng: &mut UnifiedRandom,
            ) -> [f32; 3] {
                base
            }
            fn weather_ctx(&self, _world: &World) -> tr_core::growth::WeatherCtx {
                tr_core::growth::WeatherCtx {
                    raining: self.raining,
                    cloud_alpha: self.cloud_alpha,
                    remix_world: false,
                }
            }
        }
        let mut w = world(20, 40);
        w.raining = false;
        w.max_raining = 0.0;
        put(&mut w, 5, 20, 83, 72, 0); // style 4 = waterleaf (`frameX / 18 == 4`)
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        // The dry world snapshot + default seam -> the green 83 sheet.
        let mut seam = PlainLight;
        let mut out = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        assert_eq!(out[0].dd.sheet_kind_override, None);
        assert_eq!(out[0].sheet_kind(), 83);
        // Live rain from the seam -> sheet 84.
        let mut seam_rain = LiveRain { raining: true, cloud_alpha: 0.0 };
        let mut out_rain = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam_rain, false, &[(5, 20)], &mut out_rain);
        assert_eq!(out_rain[0].dd.sheet_kind_override, Some(84));
        assert_eq!(out_rain[0].sheet_kind(), 84);
        // `Main.cloudAlpha > 0f` alone (`WorldGen.cs:66793`) matures it too.
        let mut seam_cloud = LiveRain { raining: false, cloud_alpha: 0.25 };
        let mut out_cloud = Vec::new();
        drain_grass(&w, &wind, &light, 0.0, &mut rng, &mut seam_cloud, false, &[(5, 20)], &mut out_cloud);
        assert_eq!(out_cloud[0].dd.sheet_kind_override, Some(84));
    }

    // -- DrawAnyDirectionalGrass --------------------------------------------

    /// Witness: the four-direction switch (`TileDrawing.cs:8612-8650`) —
    /// each `frameY/54` row picks its origin + position nudges. Calm wind
    /// isolates the switch geometry (num3 = 0).
    #[test]
    fn w4_g31_any_directional_grass_four_directions() {
        let mut w = world(20, 60);
        let wind = calm_wind();
        let light = LightMap::new();
        for (row, fy) in [(0, 0i16), (1, 54), (2, 108), (3, 162)] {
            let y = 20 + row * 2;
            put(&mut w, 5, y, 184, 0, fy);
            let mut rng = UnifiedRandom::new(1);
            let mut seam = PlainLight;
            let mut out = Vec::new();
            drain_any_directional_grass(
                &w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, y)],
                [255, 128, 0], &mut out,
            );
            assert_eq!(out.len(), 1);
            let s = &out[0];
            let base_x = 5.0 * 16.0;
            let base_y = y as f32 * 16.0;
            match row {
                0 => {
                    assert_eq!(s.pos, [base_x + 8.0, base_y + 16.0]);
                    assert_eq!(s.origin[0], s.dd.width as f32 * 0.5);
                }
                1 => {
                    assert_eq!(s.pos, [base_x + 8.0, base_y]);
                    assert_eq!(s.origin, [s.dd.width as f32 * 0.5, (-s.dd.top) as f32]);
                }
                2 => {
                    assert_eq!(s.pos, [base_x, base_y + 8.0]);
                    assert_eq!(s.origin[0], 2.0);
                }
                3 => {
                    assert_eq!(s.pos, [base_x + 16.0, base_y + 8.0]);
                    assert_eq!(s.origin[0], 14.0);
                }
                _ => unreachable!(),
            }
        }
    }

    /// F609 c2220 — `GetTileDrawData` case 184 (`TileDrawing.cs:6256-6261`)
    /// sets `glowTexture = GlowMask[127]` and
    /// `glowColor = new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB)` for the
    /// disco-moss column `frameX == 220`, and `DrawAnyDirectionalGrass` draws
    /// it with the sprite rect/origin (`:8656-8659`). The slow-moss columns
    /// keep their fixed colours; other columns stay glow-less.
    #[test]
    fn c2220_disco_moss_glow_rides_the_any_directional_drain() {
        let mut w = world(20, 60);
        put(&mut w, 5, 20, 184, 220, 0);
        let wind = calm_wind();
        let light = LightMap::new();
        let disco = [12u8, 34, 56];
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        drain_any_directional_grass(
            &w, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)],
            disco, &mut out,
        );
        assert_eq!(out.len(), 1);
        let g = out[0]
            .glow
            .expect("frameX 220 carries GlowMask[127] + the disco colour");
        assert_eq!(g.mask, 127);
        assert_eq!(
            g.color,
            [
                disco[0] as f32 / 255.0,
                disco[1] as f32 / 255.0,
                disco[2] as f32 / 255.0,
                1.0
            ]
        );
        assert!(!g.omit_add_fr_x, "the sprite rect keeps addFrX (:8658)");
        assert!(!g.full_height, "the sprite rect keeps tileHeight - halfBrick (:8658)");
        // The drain_one_pass seam forwards `disco` to bucket 10 too.
        let mut buckets = DrainBuckets::new();
        buckets.points[BUCKET_ANY_DIRECTIONAL_GRASS] = vec![(5, 20)];
        let mut rng2 = UnifiedRandom::new(1);
        let mut seam2 = PlainLight;
        let mut ported = RecordingBodies::default();
        let mut sprites = Vec::new();
        let mut fairy = Vec::new();
        let mut rising = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        drain_one_pass(
            DrainPass::AnyDirectionalGrass, &w, &wind, &light, 0.0, 0.0, 0.0,
            &mut rng2, &mut seam2, &mut ported, false, disco, 0.0, 0, 0.0, 0.0,
            &buckets.points, &mut sprites, &mut fairy, &mut rising, &mut jars,
            &mut flames,
        );
        assert_eq!(sprites.len(), 1);
        assert_eq!(
            sprites[0].glow.expect("drain_one_pass threads disco").color,
            g.color
        );
        // A non-moss column has no glow; the slow-moss column keeps its table
        // colour (`:6227-6254`).
        let mut w0 = world(20, 60);
        put(&mut w0, 5, 20, 184, 0, 0);
        let mut out0 = Vec::new();
        drain_any_directional_grass(
            &w0, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)],
            disco, &mut out0,
        );
        assert!(out0[0].glow.is_none(), "frameX 0 is not a moss column");
        let mut w1 = world(20, 60);
        put(&mut w1, 5, 20, 184, 110, 0);
        let mut out1 = Vec::new();
        drain_any_directional_grass(
            &w1, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)],
            disco, &mut out1,
        );
        let g1 = out1[0].glow.expect("frameX 110 is the lava-moss glow");
        // `TileDrawing.cs:132`: `_lavaMossGlow = new Color(150, 100, 50, 0)`.
        assert_eq!(g1.color[3], 0.0);
        assert_ne!(
            [g1.color[0], g1.color[1], g1.color[2]],
            [
                disco[0] as f32 / 255.0,
                disco[1] as f32 / 255.0,
                disco[2] as f32 / 255.0
            ]
        );
    }

    // -- DrawRisingVineStrip -------------------------------------------------

    /// Witness: `DrawRisingVineStrip` (`TileDrawing.cs:9328-9389`) — the UP
    /// walk from the root, the anchor start `(x*16+8, startY*16+18)`, the
    /// `(rot - PI/2)` advance, and the `num6 > 10` floor.
    #[test]
    fn w4_g31_rising_vine_strip_walks_up() {
        let mut w = world(20, 60);
        // A reverse-vine (549) strip rooted at row 30, growing up to row 28.
        for y in 28..=30 {
            put(&mut w, 5, y, 549, 0, 0);
        }
        let wind = calm_wind();
        let segs = rising_vine_strip(&w, &wind, 0.0, 5, 30, false);
        assert_eq!(segs.len(), 3);
        // The first segment anchors at the root.
        assert_eq!(segs[0].anchor, [5.0 * 16.0 + 8.0, 30.0 * 16.0 + 18.0]);
        assert_eq!(segs[0].y, 30);
        assert_eq!(segs[1].y, 29);
        assert_eq!(segs[2].y, 28);
        // Calm wind: rot 0, so the advance is (cos(-PI/2), sin(-PI/2))*16 =
        // (0, -16) — each segment sits 16 px above the previous.
        assert!((segs[1].anchor[1] - (segs[0].anchor[1] - 16.0)).abs() < 1e-3);
        assert!((segs[1].anchor[0] - segs[0].anchor[0]).abs() < 1e-3);
    }

    /// Witness: the strip breaks on a non-ReverseVineThreads cell (`:9345`).
    #[test]
    fn w4_g31_rising_vine_strip_breaks_on_non_thread() {
        let mut w = world(20, 60);
        put(&mut w, 5, 30, 549, 0, 0);
        put(&mut w, 5, 29, 0, 0, 0); // dirt — not a reverse vine
        put(&mut w, 5, 28, 549, 0, 0);
        let wind = calm_wind();
        let segs = rising_vine_strip(&w, &wind, 0.0, 5, 30, false);
        assert_eq!(segs.len(), 1); // stops at the dirt
    }

    // -- DrawMultiTileGrassInWind -------------------------------------------

    /// Witness: the sunflower glow latch (`TileDrawing.cs:9120-9124` type-27
    /// switch, `:9216-9219` glow draw) — a 27
    /// anchor sets the +74 glow on every drawn cell; the 521-527 shards
    /// freeze (rot 0) and carry no glow.
    #[test]
    fn w4_g31_multi_tile_grass_sunflower_glow_and_shard_freeze() {
        let mut w = world(20, 40);
        // A 2x5 sunflower at (5, 20).
        for dx in 0..2 {
            for dy in 0..5 {
                put(&mut w, 5 + dx, 20 + dy, 27, dx as i16 * 18, dy as i16 * 18);
            }
        }
        let wind = windy();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        multi_tile_grass_in_wind(
            &w, &wind, &light, 0.0, &mut rng, &mut seam, false, 5, 20, 2, 5, &mut out,
        );
        assert_eq!(out.len(), 10);
        for s in &out {
            assert!(s.glow.is_some());
            assert_eq!(s.glow.unwrap().src_y_add, 74);
        }
        // A 521 crystal shard: frozen (num = 0 -> rot 0), no glow.
        let mut w2 = world(20, 40);
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w2, 5 + dx, 20 + dy, 521, dx as i16 * 18, dy as i16 * 18);
            }
        }
        let mut out2 = Vec::new();
        let mut rng2 = UnifiedRandom::new(1);
        multi_tile_grass_in_wind(
            &w2, &wind, &light, 0.0, &mut rng2, &mut seam, false, 5, 20, 2, 2, &mut out2,
        );
        for s in &out2 {
            assert_eq!(s.rot, 0.0);
            assert!(s.glow.is_none());
        }
    }

    /// Witness: the glow source rect is NOT always the sprite rect
    /// (`TileDrawing.cs:6164-6198` vs `:8556`) — 637/656/701 all use the full
    /// `tileHeight`, and 656/701 drop `addFrX` (`:6178`) while 637 keeps it
    /// (`:6188`). The plan carries the overrides (`a16-d02-3`).
    #[test]
    fn w4_g31_windy_grass_glow_source_rect() {
        let g637 = windy_grass_glow(637, [0.0, 0.0, 0.0], 1.0, 255).unwrap();
        assert_eq!(g637.mask, crate::drawdata_cases_a::TILE_SHEET_GLOW);
        assert!(g637.full_height, "637's glowSourceRect is the full tileHeight");
        assert!(!g637.omit_add_fr_x, "637 keeps addFrX (:6188)");
        for kind in [656, 701] {
            let g = windy_grass_glow(kind, [0.0, 0.0, 0.0], 1.0, 255).unwrap();
            assert_eq!(g.mask, 329);
            assert!(g.full_height, "{kind}'s glowSourceRect is the full tileHeight");
            assert!(g.omit_add_fr_x, "{kind} reads the raw tileFrameX (:6178)");
            assert_eq!(g.src_y_add, 0);
        }
        // Only the three sway ids glow (`:6175-6190`).
        assert!(windy_grass_glow(2, [0.0, 0.0, 0.0], 1.0, 255).is_none());
    }

    /// Witness: `Lighting.GetColor` truncates `(int)(color.X * 255f)` and
    /// clamps at 255 (`Lighting.cs:230-245`); the 637 glow lerp
    /// (`Color.Lerp(White, color, 0.75f)`, `TileDrawing.cs:6189`) must
    /// TRUNCATE the light float to a byte, not round it: 0.41 * 255 = 104.55
    /// -> 104 (`round` gave 105), lerp = 141.75 -> 141 (not 142).
    #[test]
    fn w4_g31_windy_grass_glow_637_truncates_the_light_byte() {
        let g = windy_grass_glow(637, [0.41, 0.41, 0.41], 1.0, 255).unwrap();
        let expected = 141.0f32 / 255.0;
        for ch in 0..3 {
            assert!(
                (g.color[ch] - expected).abs() < 1e-5,
                "channel {ch}: expected {expected} (byte 141), got {}",
                g.color[ch]
            );
        }
        // The clamp: a float above 1 clamps to 255 before the lerp -> white.
        let g_hi = windy_grass_glow(637, [1.25, 1.25, 1.25], 1.0, 255).unwrap();
        assert!((g_hi.color[0] - 1.0).abs() < 1e-5);
    }

    /// C0954 / `TileDrawing.cs:6189`, `Lighting.cs:230`: the 637 glow colour
    /// is `Lerp(White, Lighting.GetColor(x,y), 0.75)`, whose bytes include
    /// GlobalBrightness — the drain seam's `global_brightness` must feed
    /// `tile_light_bytes` before the lerp (a raw 0.8 at brightness 0.8 is
    /// byte 163 -> 186, not 204).
    #[test]
    fn a5_c0954_windy_grass_glow_applies_global_brightness() {
        let g = windy_grass_glow(637, [0.8, 0.8, 0.8], 0.8, 255).unwrap();
        let expected = 186.0f32 / 255.0;
        for ch in 0..3 {
            assert!(
                (g.color[ch] - expected).abs() < 1e-5,
                "channel {ch}: expected {expected} (byte 186), got {}",
                g.color[ch]
            );
        }
        // Default GlobalBrightness 1.2: (int)(0.5 * 1.2 * 255) = 153,
        // Lerp(255, 153, 0.75) = 178.5 -> 178.
        let g12 = windy_grass_glow(637, [0.5, 0.5, 0.5], 1.2, 255).unwrap();
        let expected12 = 178.0f32 / 255.0;
        for ch in 0..3 {
            assert!(
                (g12.color[ch] - expected12).abs() < 1e-5,
                "channel {ch}: expected {expected12} (byte 178), got {}",
                g12.color[ch]
            );
        }
        // The seam default is the live 1.2 and drain_grass threads it in.
        let src = include_str!("tile_drains.rs");
        let src = src.replace("\r\n", "\n");
        let grass = &src[src.find("pub(crate) fn drain_grass(").unwrap()..];
        let grass = &grass[..grass.find("fn moss_glow_color(").unwrap()];
        assert!(
            grass.contains("seam.global_brightness()")
                && grass.contains("windy_grass_glow(kind, base, brightness, seam.mouse_text_color())"),
            "drain_grass must pass the seam's GlobalBrightness into the 637 glow"
        );
        let plain = PlainLight;
        assert_eq!(
            plain.global_brightness(),
            tr_core::lighting::GLOBAL_BRIGHTNESS,
            "default seam brightness is the live GlobalBrightness (1.2)"
        );
    }

    /// Witness: the 493 golf-flag flip (`TileDrawing.cs:9174-9188`) — the
    /// wind sign flips the sprite and moves the pivot ±6 px (`vector2.X`),
    /// gated on `frameY == 0`.
    #[test]
    fn w4_g31_multi_tile_grass_golf_flag_wind_flip() {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 493, 0, 0);
        put(&mut w, 5, 21, 493, 0, 18);
        let light = LightMap::new();
        let mut seam = PlainLight;
        // Positive wind: flip toggles from dd.flip.
        let mut wind_pos = windy();
        wind_pos.speed_current = 0.5;
        let mut out_pos = Vec::new();
        let mut rng = UnifiedRandom::new(1);
        multi_tile_grass_in_wind(
            &w, &wind_pos, &light, 0.0, &mut rng, &mut seam, false, 5, 20, 1, 2, &mut out_pos,
        );
        // Negative wind: no toggle.
        let mut wind_neg = windy();
        wind_neg.speed_current = -0.5;
        let mut out_neg = Vec::new();
        let mut rng2 = UnifiedRandom::new(1);
        multi_tile_grass_in_wind(
            &w, &wind_neg, &light, 0.0, &mut rng2, &mut seam, false, 5, 20, 1, 2, &mut out_neg,
        );
        // The top-row (frameY 0) cells flip differently on the wind sign.
        let top_pos = out_pos.iter().find(|s| s.y == 20).unwrap();
        let top_neg = out_neg.iter().find(|s| s.y == 20).unwrap();
        assert_ne!(top_pos.flip, top_neg.flip);
        // The ±6 px shift lands on `vector2.X` (`:9174-9188`), i.e. on the
        // ORIGIN (`:9190`): the two wind signs take opposite branches, 12 px
        // apart. `abs() - 12` alone would pass at 0, so require |Δ| == 12.
        let shift = (top_pos.origin[0] - top_neg.origin[0]).abs();
        assert!(
            (shift - 12.0).abs() < 1e-3,
            "the ±6 px shift must land on the origin (got a {shift} px gap)"
        );
        // The `frameY == 0` gate: the (5, 21) cell (frameY 18) is NOT shifted
        // by either wind sign, so its origin stays `vector.X - i*16` = 8
        // (`:9107-9190`).
        let lower_pos = out_pos.iter().find(|s| s.y == 21).unwrap();
        let lower_neg = out_neg.iter().find(|s| s.y == 21).unwrap();
        assert_eq!(lower_pos.origin[0], lower_neg.origin[0]);
        assert!(
            (lower_pos.origin[0] - 8.0).abs() < 1e-3,
            "a frameY != 0 cell must not take the ±6 shift (got {})",
            lower_pos.origin[0]
        );
    }

    // -- DrawMultiTileVinesInWind -------------------------------------------

    /// Witness: the platform lift (`TileDrawing.cs:9449-9453`) — a 1-wide
    /// hanging object under a non-hammered platform lifts its anchor 8 px.
    #[test]
    fn w4_g31_multi_tile_vine_platform_lift() {
        let mut w = world(20, 40);
        // A platform at (5, 19), a 1-wide 91 bottle hanging at (5, 20).
        put(&mut w, 5, 19, 19, 0, 0); // platform
        for dy in 0..3 {
            put(&mut w, 5, 20 + dy, 91, 0, dy as i16 * 18);
        }
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        let mut fairy = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        multi_tile_vines_in_wind(
            &w, &wind, &light, 0.0, &mut rng, &mut seam, false, 5, 20, 1, 3,
            [0, 0, 0], 0.0, 0, 0.0, 0.0, &mut out, &mut fairy, &mut jars, &mut flames,
        );
        assert!(!out.is_empty());
        // The anchor vector is lifted: vector.y = 20*16 - 2 - 8 = 310 and
        // vector2.y = -10. The origin is invariant under the lift
        // (vector - vector3 shifts both terms), so origin.y == 0 is only a
        // secondary check; the LIFT witness is the moved draw position: with
        // calm wind (`wind_cycle == 0` -> `vector4_y == 0`) the top cell's
        // `pos.y` is 310 lifted vs 318 without (`a16-d05-1`).
        let top = out.iter().find(|s| s.y == 20).unwrap();
        assert!((top.origin[1] - 0.0).abs() < 1e-3);
        assert!(
            (top.pos[1] - 310.0).abs() < 1e-3,
            "the platform lift moves the draw position by 8 px (got {})",
            top.pos[1]
        );
    }

    /// Witness: the 660 fairy-jar bottom row (`TileDrawing.cs:9704-9721`) —
    /// the bottom-row cell gets an `Extra_260` white+HSL pair (A=127 glow),
    /// the upper cell does not; BOTH cells still draw their tile sprite. Both
    /// `Extra_260` quads are unpainted (`Color.White` at `:9708-9709`, the
    /// `hslToRgb` colour at `:9715-9720`), so `DrainFairyJar` carries no paint.
    #[test]
    fn w4_g31_multi_tile_vine_fairy_jar_bottom_glow() {
        let mut w = world(20, 40);
        // A 1x2 660 fairy jar at (5, 20).
        put(&mut w, 5, 20, 660, 0, 0);
        put(&mut w, 5, 21, 660, 0, 18);
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        let mut fairy = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        multi_tile_vines_in_wind(
            &w, &wind, &light, 0.0, &mut rng, &mut seam, false, 5, 20, 1, 2,
            [0, 0, 0], 0.0, 0, 0.0, 0.0, &mut out, &mut fairy, &mut jars, &mut flames,
        );
        // Both tile sprites draw (`:9711` runs for every cell).
        assert_eq!(out.len(), 2);
        // Only the bottom row gets the Extra_260 pair.
        assert_eq!(fairy.len(), 1);
        assert_eq!(fairy[0].y, 21);
        assert!((fairy[0].glow_color[3] - 127.0 / 255.0).abs() < 1e-3);
    }

    /// Witness: the shared flame seed (`TileDrawing.cs:9794-9798`) — the
    /// first non-zero `flameSeed` across the object's cells is reused for
    /// every flame quad. The 270 firefly jar's `GetTileFlameData` returns
    /// count 1 with a ZERO seed (`:1874-1880`), so it does NOT latch the
    /// shared seed; the 42 candle (sheet 13, frameY/36 == 1) returns count 7
    /// with a real per-cell seed — the first cell's seed wins for both.
    #[test]
    fn w4_g31_multi_tile_vine_shared_flame_seed() {
        let mut w = world(20, 40);
        // A 1x2 42 hanging candle, frameY 36 (style 1 -> count 7) and 72
        // (style 2 -> count 7). Both cells flame.
        put(&mut w, 5, 20, 42, 0, 36);
        put(&mut w, 5, 21, 42, 0, 72);
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut out = Vec::new();
        let mut fairy = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        multi_tile_vines_in_wind(
            &w, &wind, &light, 0.0, &mut rng, &mut seam, false, 5, 20, 1, 2,
            [0, 0, 0], 0.0, 12345, 0.0, 0.0, &mut out, &mut fairy, &mut jars, &mut flames,
        );
        // 7 flames per cell, 14 total; all derive from the FIRST cell's seed.
        assert_eq!(flames.len(), 14);
        // Replay the first cell's seed independently. The quad position is
        // `vector6 + (x2, y2)` (`:9701`/`:9794-9803`), where
        // `vector6 = (5*16 + 1*16/2, 20*16 - 2) = (88, 318)` (calm wind ->
        // `vector4_y == 0`; the 42 style's `num5 = 0` pins Y too). Pinning the
        // ABSOLUTE position — not `pos - x2` re-added — is what catches a
        // wrong `x2`/`y2` or a wrong anchor.
        let seed0 = tr_core::flame::frame_seed_for(12345, 5, 20);
        let mut s = seed0;
        let fd = tr_core::flame::tile_flame_data(5, 20, 42, 0, 36, 12345, 0.0, [0, 0, 0]);
        assert_eq!(fd.count, 7);
        for k in 0..7 {
            let x2 = tr_core::flame::random_int(&mut s, fd.rx.0, fd.rx.1) as f32 * fd.mx;
            let y2 = tr_core::flame::random_int(&mut s, fd.ry.0, fd.ry.1) as f32 * fd.my;
            assert!(
                (flames[k].pos[0] - (88.0 + x2)).abs() < 1e-3,
                "quad {k} X must be the shared anchor 88 + the seeded offset"
            );
            assert!(
                (flames[k].pos[1] - (318.0 + y2)).abs() < 1e-3,
                "quad {k} Y must be the shared anchor 318 + the seeded offset"
            );
        }
        // The second cell's flames reuse seed0 -> identical X offsets to the
        // first cell's (a fresh per-cell seed would diverge).
        for k in 0..7 {
            assert!((flames[k].pos[0] - flames[k + 7].pos[0]).abs() < 1e-3);
        }
    }

    // -- The drain order + bucket indices -----------------------------------

    /// Witness: `PostDrawTiles(false)`'s ten-pass order
    /// (`TileDrawing.cs:426-435`) and each pass's bucket index.
    #[test]
    fn w4_g31_post_draw_drain_order_and_buckets() {
        assert_eq!(
            POST_DRAW_DRAIN_ORDER,
            [
                DrainPass::MultiTileVines,
                DrainPass::MultiTileGrass,
                DrainPass::VoidLenses,
                DrainPass::TeleportationPylons,
                DrainPass::MasterTrophies,
                DrainPass::Grass,
                DrainPass::AnyDirectionalGrass,
                DrainPass::Trees,
                DrainPass::Vines,
                DrainPass::ReverseVines,
            ]
        );
        assert_eq!(drain_pass_bucket(DrainPass::Trees), 0);
        assert_eq!(drain_pass_bucket(DrainPass::Grass), 1);
        assert_eq!(drain_pass_bucket(DrainPass::MultiTileGrass), 2);
        assert_eq!(drain_pass_bucket(DrainPass::MultiTileVines), 3);
        assert_eq!(drain_pass_bucket(DrainPass::Vines), 4);
        assert_eq!(drain_pass_bucket(DrainPass::VoidLenses), 6);
        assert_eq!(drain_pass_bucket(DrainPass::ReverseVines), 7);
        assert_eq!(drain_pass_bucket(DrainPass::TeleportationPylons), 8);
        assert_eq!(drain_pass_bucket(DrainPass::MasterTrophies), 9);
        assert_eq!(drain_pass_bucket(DrainPass::AnyDirectionalGrass), 10);
        // BiomeGrass (5) is never drained.
        for p in POST_DRAW_DRAIN_ORDER {
            assert_ne!(drain_pass_bucket(p), 5);
        }
        // The g32 `the_post_pass_bucket_indices` None-arm fold (contract
        // §2.3): the nature flush + the two TE passes drain NO bucket,
        // and neither does the EndBatch step; every nature step of the
        // g29 12-step order maps to exactly the frozen drain order.
        use crate::render::tile_pass::{PostDrawStep, POST_DRAW_NON_SOLID, POST_DRAW_SOLID};
        assert_eq!(drain_pass_for_post_step(PostDrawStep::EndBatch), None);
        assert_eq!(drain_pass_for_post_step(PostDrawStep::NatureAfterAllObjects), None);
        assert_eq!(drain_pass_for_post_step(PostDrawStep::DrawEntitiesHatRacks), None);
        assert_eq!(drain_pass_for_post_step(PostDrawStep::DrawEntitiesDisplayDolls), None);
        for step in POST_DRAW_SOLID {
            assert_eq!(drain_pass_for_post_step(step), None);
        }
        let mapped: Vec<DrainPass> = POST_DRAW_NON_SOLID
            .iter()
            .filter_map(|s| drain_pass_for_post_step(*s))
            .collect();
        assert_eq!(mapped, POST_DRAW_DRAIN_ORDER);
        // The g28 frozen bucket order fold (`the_layers_and_post_draw_
        // order_are_frozen`): the drain order's bucket sequence is
        // 3,2,6,8,9,1,10,0,4,7 — reordering changes the composite.
        assert_eq!(
            POST_DRAW_DRAIN_ORDER.map(drain_pass_bucket),
            [3, 2, 6, 8, 9, 1, 10, 0, 4, 7]
        );
        // The g30 registry feeds the dispatch directly (contract §1.4):
        // the drivers take the buckets array by reference — no second
        // registry. (Shape bind: SpecialPoints.buckets is the same type.)
        let reg = crate::render::special_points::SpecialPoints::new();
        let _view: &[Vec<(i32, i32)>; 11] = &reg.buckets;
    }

    /// Witness: the driver walks the ported bodies in C# pass order — Trees
    /// (bucket 0) before Vines (bucket 4), and the pylon/trophy/lens passes
    /// run before Grass. The active gate skips an inactive tree point.
    /// UNION (contract §1.4): re-run against the per-pass fold — the
    /// block driver IS the `drain_one_pass` loop now, same order.
    #[test]
    fn w4_g31_driver_walks_ported_bodies_in_order() {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 5, 22, 198); // a tree marker (active)
        put(&mut w, 6, 20, 5, 22, 198); // another tree marker
        let i = w.index(7, 20);
        w.tiles[i].kind = 5;
        w.tiles[i].flags = 0; // inactive tree point — gated
        let mut buckets = DrainBuckets::new();
        buckets.points[BUCKET_TREE] = vec![(5, 20), (6, 20), (7, 20)];
        buckets.points[BUCKET_VINE] = vec![(8, 20)];
        buckets.points[BUCKET_TELEPORTATION_PYLON] = vec![(9, 20)];
        put(&mut w, 9, 20, 597, 0, 0); // active pylon anchor
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut ported = RecordingBodies::default();
        let mut sprites = Vec::new();
        let mut fairy = Vec::new();
        let mut rising = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        post_draw_drain_order(
            &w, &wind, &light, 0.0, 0.0, 0.0, &mut rng, &mut seam, &mut ported,
            false, [0, 0, 0], 0.0, 0, 0.0, 0.0, &buckets.points, &mut sprites, &mut fairy,
            &mut rising, &mut jars, &mut flames,
        );
        // The pylon (pass 4) runs before the trees (pass 8) before the vines
        // (pass 9); the inactive tree point (7,20) is gated out.
        assert_eq!(
            ported.calls,
            vec![("pylon", 9, 20), ("tree", 5, 20), ("tree", 6, 20), ("vine", 8, 20)]
        );
    }

    /// Witness: the `_rand` stream is shared across the grass drains in pass
    /// order — MultiTileGrass (pass 2) consumes its per-cell rolls before
    /// Grass (pass 6). The oracle is the literal cell sequence plus the rolls
    /// a fresh `UnifiedRandom(1)` deals, and a hand-ordered arm (Grass first)
    /// proves `POST_DRAW_DRAIN_ORDER` decides which cell rolls first.
    #[test]
    fn w4_g31_rand_stream_shared_across_drains_in_order() {
        /// Records `(x, y, Next(4)==0)` per drained cell: the pass order and
        /// the roll attribution in one value (a self-comparison cannot see
        /// either).
        struct CellRecorder {
            cells: Vec<(i32, i32, bool)>,
        }
        impl DrainCellLight for CellRecorder {
            fn cell_light(
                &mut self,
                _world: &World,
                x: i32,
                y: i32,
                _kind: u16,
                _frame_x: i16,
                _frame_y: i16,
                base: [f32; 3],
                can_do_dust: bool,
                _rng: &mut UnifiedRandom,
            ) -> [f32; 3] {
                self.cells.push((x, y, can_do_dust));
                base
            }
        }
        let mut w = world(20, 40);
        // A 2x2 multi-tile grass (236) at (5,20) + a windy-grass cell at (9,20).
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w, 5 + dx, 20 + dy, 236, dx as i16 * 18, dy as i16 * 18);
            }
        }
        put(&mut w, 9, 20, 3, 0, 0);
        let mut buckets = DrainBuckets::new();
        buckets.points[BUCKET_MULTI_TILE_GRASS] = vec![(5, 20)];
        buckets.points[BUCKET_WINDY_GRASS] = vec![(9, 20)];
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(1);
        let mut seam = CellRecorder { cells: Vec::new() };
        let mut ported = RecordingBodies::default();
        let mut sprites = Vec::new();
        let mut fairy = Vec::new();
        let mut rising = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        post_draw_drain_order(
            &w, &wind, &light, 0.0, 0.0, 0.0, &mut rng, &mut seam, &mut ported,
            false, [0, 0, 0], 0.0, 0, 0.0, 0.0, &buckets.points, &mut sprites, &mut fairy,
            &mut rising, &mut jars, &mut flames,
        );
        // 4 multi-tile cells (pass 2, x outer / y inner: `TileDrawing.cs:9142-9145`)
        // then the grass cell (pass 6) — the shared stream is drained in that order.
        let order: Vec<(i32, i32)> = seam.cells.iter().map(|c| (c.0, c.1)).collect();
        assert_eq!(
            order,
            vec![(5, 20), (5, 21), (6, 20), (6, 21), (9, 20)],
            "the per-cell rolls must follow POST_DRAW_DRAIN_ORDER"
        );
        // The flags are the 5 `Next(4)` draws of one stream: the 4
        // MultiTileGrassInWind cells at `TileDrawing.cs:9165` then DrawGrass at
        // `:8527` (the AnyDirectionalGrass twin is `:8585`).
        let mut replay = UnifiedRandom::new(1);
        let expected: Vec<bool> = (0..5).map(|_| replay.next_max(4) == 0).collect();
        let flags: Vec<bool> = seam.cells.iter().map(|c| c.2).collect();
        assert_eq!(flags, expected, "the per-cell flags are the shared stream");
        // The order IS load-bearing: with Grass first, draw 0 belongs to
        // (9, 20) and the multi-tile anchor takes draw 1.
        let mut rev = CellRecorder { cells: Vec::new() };
        let mut rng_rev = UnifiedRandom::new(1);
        for pass in [DrainPass::Grass, DrainPass::MultiTileGrass] {
            drain_one_pass(
                pass, &w, &wind, &light, 0.0, 0.0, 0.0, &mut rng_rev, &mut rev,
                &mut ported, false, [0, 0, 0], 0.0, 0, 0.0, 0.0, &buckets.points,
                &mut sprites, &mut fairy, &mut rising, &mut jars, &mut flames,
            );
        }
        assert_eq!(rev.cells.len(), 5, "the hand-ordered run drains the same 5 cells");
        assert_eq!(rev.cells[0], (9, 20, expected[0]));
        assert_eq!(rev.cells[1], (5, 20, expected[1]));
    }

    // -- The rarity colour + rgbToHsl ---------------------------------------

    /// Witness: `jar_rarity_color` (`TileDrawing.cs:9745-9759` +
    /// `Item.GetPopupRarityColor`, `Item.cs:647-702`).
    #[test]
    fn w4_g31_jar_rarity_color_table() {
        assert_eq!(jar_rarity_color(1, false, [0, 0, 0], 0.0), [150, 150, 255]);
        assert_eq!(jar_rarity_color(-1, false, [0, 0, 0], 0.0), [130, 130, 130]);
        assert_eq!(jar_rarity_color(11, false, [0, 0, 0], 0.0), [180, 40, 255]);
        // expert -> -12 -> the disco colour.
        assert_eq!(jar_rarity_color(5, true, [10, 20, 30], 0.0), [10, 20, 30]);
        // -13 -> the master colour.
        assert_eq!(jar_rarity_color(-13, false, [0, 0, 0], 0.5), [255, 100, 0]);
        // unknown rarity -> White.
        assert_eq!(jar_rarity_color(0, false, [0, 0, 0], 0.0), [255, 255, 255]);
    }

    /// Witness: `Main.rgbToHsl` (`Main.cs:49280-49318`) — pure red is hue 0,
    /// the grey axis has saturation 0.
    #[test]
    fn w4_g31_rgb_to_hsl_red_and_grey() {
        let red = rgb_to_hsl([255, 0, 0]);
        assert!((red[0] - 0.0).abs() < 1e-3);
        assert!((red[1] - 1.0).abs() < 1e-3);
        assert!((red[2] - 0.5).abs() < 1e-3);
        let grey = rgb_to_hsl([128, 128, 128]);
        assert_eq!(grey[0], 0.0);
        assert_eq!(grey[1], 0.0);
    }

    // -- The 698 dead-cells jar lid rarity ----------------------------------

    /// Builds a 698 anchor world with a `TEDeadCellsDisplayJar` TE holding
    /// `item` (`TileEntity.TryGetAt<TEDeadCellsDisplayJar>(topLeftX, topLeftY)`,
    /// `TileDrawing.cs:9722`).
    fn dead_cells_world(item: tr_core::tile_entities::TeItem) -> World {
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 698, 0, 0);
        let id = w
            .tile_entities
            .place_unchecked(tr_core::tile_entities::TeKind::DeadCellsDisplayJar, 5, 20);
        if let Some(e) = w.tile_entities.by_id_mut(id) {
            e.data = tr_core::tile_entities::TeData::Item(Some(item));
        }
        w
    }

    /// Runs [`drain_dead_cells_jar`] for the anchor at (5, 20): `sprites[0]`
    /// is the `+92` row and `sprites[1]` the `+46` rarity row
    /// (`TileDrawing.cs:9769` / `:9787`).
    fn run_dead_cells_jar(w: &World, disco: [u8; 3]) -> (Vec<DrainSprite>, Vec<DrainJarItem>) {
        let mut out = Vec::new();
        let mut items = Vec::new();
        let dd = draw_data(698, 5, 20, 0, 0, 0, false);
        drain_dead_cells_jar(
            w, 5, 20, 5, 20, 0, 0, 0, dd, 0, [0.0, 0.0], 0.0, [0.0, 0.0],
            [1.0, 1.0, 1.0], disco, 1.0, &mut items, &mut out,
        );
        (out, items)
    }

    /// Witness: the 698 jar lid rarity is the PREFIX-shifted `item.rare`
    /// (`Item.Prefix`, `Item.cs:582-597`; `TEDeadCellsDisplayJar.TryPlacing`/
    /// `ReadExtraData` apply it at `TEDeadCellsDisplayJar.cs:82-83`/`:50-51`),
    /// not the base type's registry rare (`TileDrawing.cs:9749`). Iron Pickaxe
    /// (kind 1, rare 0) + prefix 4 "Massive" shifts rare to 2 (green lid).
    #[test]
    fn w4_g31_dead_cells_jar_lid_uses_the_prefixed_rare() {
        use tr_core::tile_entities::TeItem;
        let base = crate::registry::get(1).expect("item 1 row");
        assert_eq!(base.rare, 0);
        let shifted = crate::prefix::prefixed_stats(1, 4).expect("item 1 row");
        assert_eq!(shifted.rare, 2, "prefix 4 shifts rare 0 -> 2 (Item.cs:582-585)");
        let (plain, _) = run_dead_cells_jar(
            &dead_cells_world(TeItem { kind: 1, prefix: 0, stack: 1 }),
            [0, 0, 0],
        );
        let (prefixed, _) = run_dead_cells_jar(
            &dead_cells_world(TeItem { kind: 1, prefix: 4, stack: 1 }),
            [0, 0, 0],
        );
        assert_eq!(plain.len(), 2);
        assert_eq!(prefixed.len(), 2);
        // The +46 row is `hslToRgb(hsl(color3), clamp(s+0.5), clamp(l))`
        // (`TileDrawing.cs:9761-9768`) of the rare-2 green popup colour.
        let color3 = jar_rarity_color(2, false, [0, 0, 0], 0.0);
        let hsl = rgb_to_hsl(color3);
        let rgb = tr_core::tile_light::hsl_to_rgb(
            hsl[0],
            (hsl[1] + 0.5).clamp(0.0, 1.0),
            hsl[2].clamp(0.0, 1.0),
        );
        for ch in 0..3 {
            let expected = (rgb[ch] * 255.0) as u8 as f32 / 255.0;
            assert!(
                (prefixed[1].tint[ch] - expected).abs() < 1e-3,
                "channel {ch}: expected {expected}, got {}",
                prefixed[1].tint[ch]
            );
        }
        assert_ne!(prefixed[1].tint, plain[1].tint, "prefix 4 must recolour the lid");
        assert!((prefixed[1].alpha - 127.0 / 255.0).abs() < 1e-6);
    }

    /// Witness: `num12 != -1` gates the HSL recolour + A=127 (`TileDrawing.cs:
    /// 9765-9768`), where `num12 = item.rare` then forced to -12 when
    /// `item.expert` (`:9749-9753`). Item 3097 (EoC Shield, expert, rare 1)
    /// with prefix 8 shifts its rare to -1 (`Item.cs:590-597`), so the raw
    /// rare is -1 but `num12` is -12: the +46 row must still recolour and
    /// carry A=127.
    #[test]
    fn w4_g31_dead_cells_jar_expert_gate_uses_num12() {
        use tr_core::tile_entities::TeItem;
        let def = crate::registry::get(3097).expect("item 3097 row");
        assert!(def.expert, "3097 is an expert row");
        let shifted = crate::prefix::prefixed_stats(3097, 8).expect("item 3097 row");
        assert_eq!(shifted.rare, -1, "prefix 8 shifts rare 1 -> -1 (Item.cs:590-597)");
        let (out, _) = run_dead_cells_jar(
            &dead_cells_world(TeItem { kind: 3097, prefix: 8, stack: 1 }),
            [10, 20, 30],
        );
        assert_eq!(out.len(), 2);
        // expert -> num12 = -12 -> disco `color3` (`TileDrawing.cs:9750-9756`).
        let hsl = rgb_to_hsl([10, 20, 30]);
        let rgb = tr_core::tile_light::hsl_to_rgb(
            hsl[0],
            (hsl[1] + 0.5).clamp(0.0, 1.0),
            hsl[2].clamp(0.0, 1.0),
        );
        for ch in 0..3 {
            let expected = (rgb[ch] * 255.0) as u8 as f32 / 255.0;
            assert!(
                (out[1].tint[ch] - expected).abs() < 1e-3,
                "channel {ch}: expected {expected}, got {}",
                out[1].tint[ch]
            );
        }
        assert!(
            (out[1].alpha - 127.0 / 255.0).abs() < 1e-6,
            "num12 = -12 != -1 must give the A=127 row (raw rare was -1)"
        );
    }

    /// Witness: both 698 lid rows keep the cell's `frameY` and tile paint
    /// (`TileDrawing.cs:9668-9669`, `:9769`, `:9787`), matching the base tile
    /// sprite at `:9711` — C# draws them with the painted tile texture and the
    /// `GetTileDrawData`-mutated `tileFrameY` (case 698 only rewrites X).
    #[test]
    fn w4_g31_dead_cells_jar_lid_rows_keep_frame_y_and_paint() {
        use tr_core::tile_entities::TeItem;
        let mut w = dead_cells_world(TeItem { kind: 1, prefix: 0, stack: 1 });
        let idx = w.index(5, 20);
        w.tiles[idx].frame_y = 54;
        w.tiles[idx].set_paint(7);
        let mut out = Vec::new();
        let mut items = Vec::new();
        let dd = draw_data(698, 5, 20, 0, 54, 0, false);
        drain_dead_cells_jar(
            &w, 5, 20, 5, 20, 0, 54, 7, dd, 0, [0.0, 0.0], 0.0, [0.0, 0.0],
            [1.0, 1.0, 1.0], [0, 0, 0], 1.0, &mut items, &mut out,
        );
        assert_eq!(out.len(), 2);
        for s in &out {
            assert_eq!(s.frame_y, 54);
            assert_eq!(s.paint, 7);
        }
    }

    // -- A07-0115 / A07-0116 / A07-0246 (M341) --------------------------------

    /// A07-0115 / `TileDrawing.cs:8664-8736`: the vision-changer `_rand`
    /// draws are consumed by the light seam in C# order with the exact gates:
    /// danger `Next(30)` only inside `active && canDoDust`; spelunker
    /// `Next(60)` whenever active EVEN when `canDoDust` is false (the bitwise
    /// `&`); biome `Next(480)` only inside `active && canDoDust`.
    #[test]
    fn a07_0115_vision_changer_dust_rolls_match_cs_order_and_gates() {
        use tr_render::animated_tiles::{BIOME_DUST_GATE, DANGER_DUST_GATE, SPELUNKER_DUST_GATE};
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 37, 0, 0); // hot (danger) + spelunkable
        put(&mut w, 6, 20, 32, 0, 0); // touch damage (danger) + corrupt biome sight
        put(&mut w, 7, 20, 3, 0, 0); // plain grass: no vision arm
        let base = [0.25f32, 0.5, 0.75];
        let all_on = VisionChangerCtx {
            danger_sense: true,
            find_treasure: true,
            biome_sight: true,
            active_and_not_paused: true,
            ..VisionChangerCtx::default()
        };
        let run = |ctx: VisionChangerCtx, x: i32, y: i32, can: bool, rng: &mut UnifiedRandom| {
            let mut seam = VisionChangerSeam { ctx };
            let tile = *w.tile(x, y).unwrap();
            seam.cell_light(&w, x, y, tile.kind, tile.frame_x, tile.frame_y, base, can, rng)
        };
        // No sight flags: no rolls, rng untouched.
        let mut rng = UnifiedRandom::new(77);
        let mut expect = UnifiedRandom::new(77);
        assert_eq!(run(VisionChangerCtx::default(), 5, 20, true, &mut rng), base);
        assert_eq!(rng.next(), expect.next());
        // Spelunker arm: active + can_do_dust = false STILL rolls Next(60).
        let mut rng = UnifiedRandom::new(11);
        let mut expect = UnifiedRandom::new(11);
        let ctx = VisionChangerCtx {
            find_treasure: true,
            active_and_not_paused: true,
            ..VisionChangerCtx::default()
        };
        run(ctx, 5, 20, false, &mut rng);
        expect.next_max(SPELUNKER_DUST_GATE);
        assert_eq!(rng.next(), expect.next(), "Next(60) consumed with can_do_dust=false");
        // Inactive: the spelunker arm does not roll at all.
        let mut rng = UnifiedRandom::new(11);
        let mut expect = UnifiedRandom::new(11);
        run(
            VisionChangerCtx { find_treasure: true, ..VisionChangerCtx::default() },
            5,
            20,
            true,
            &mut rng,
        );
        assert_eq!(rng.next(), expect.next(), "inactive rolls nothing");
        // Danger arm: only with can_do_dust. 37: Next(30) then Next(60);
        // 32: Next(30) then Next(480).
        let mut rng = UnifiedRandom::new(5);
        let mut expect = UnifiedRandom::new(5);
        run(all_on, 5, 20, false, &mut rng);
        expect.next_max(SPELUNKER_DUST_GATE);
        assert_eq!(rng.next(), expect.next(), "danger skipped without dust; spelunker rolls");
        let mut rng = UnifiedRandom::new(5);
        let mut expect = UnifiedRandom::new(5);
        run(all_on, 5, 20, true, &mut rng);
        expect.next_max(DANGER_DUST_GATE);
        expect.next_max(SPELUNKER_DUST_GATE);
        assert_eq!(rng.next(), expect.next(), "37: Next(30) then Next(60)");
        let mut rng = UnifiedRandom::new(5);
        let mut expect = UnifiedRandom::new(5);
        run(all_on, 6, 20, true, &mut rng);
        expect.next_max(DANGER_DUST_GATE);
        expect.next_max(BIOME_DUST_GATE);
        assert_eq!(rng.next(), expect.next(), "32: Next(30) then Next(480)");
        // Plain cell: all flags on, no predicate hit -> zero rolls.
        let mut rng = UnifiedRandom::new(5);
        let mut expect = UnifiedRandom::new(5);
        run(all_on, 7, 20, true, &mut rng);
        assert_eq!(rng.next(), expect.next(), "3: no vision arm");
        // Direct helper hits: pick a seed whose Next(60) == 0; the roll is
        // kept without dust but the hit is gated by can_do_dust.
        let mut seed = 1;
        let hit_seed = loop {
            let mut r = UnifiedRandom::new(seed);
            if r.next_max(SPELUNKER_DUST_GATE) == 0 {
                break seed;
            }
            seed += 1;
        };
        let mut r = UnifiedRandom::new(hit_seed);
        let hits = roll_vision_changer_dust(&ctx, &w, 5, 20, 37, 0, 0, false, &mut r);
        assert_eq!(hits, (false, false, false), "roll==0 without dust is not a hit");
        let mut r = UnifiedRandom::new(hit_seed);
        let hits = roll_vision_changer_dust(&ctx, &w, 5, 20, 37, 0, 0, true, &mut r);
        assert_eq!(hits, (false, true, false), "roll==0 with dust is a hit");
        // Integration: drain_grass consumes Next(4) then Next(60) per cell
        // through the seam.
        let mut wg = world(20, 40);
        put(&mut wg, 5, 20, 83, 0, 0); // daybloom: grass + spelunkable
        let wind = calm_wind();
        let light = LightMap::new();
        let mut rng = UnifiedRandom::new(9);
        let mut seam = VisionChangerSeam { ctx };
        let mut out = Vec::new();
        drain_grass(&wg, &wind, &light, 0.0, &mut rng, &mut seam, false, &[(5, 20)], &mut out);
        let mut expect = UnifiedRandom::new(9);
        expect.next_max(4);
        expect.next_max(SPELUNKER_DUST_GATE);
        assert_eq!(rng.next(), expect.next(), "drain_grass: Next(4) then Next(60)");
    }

    /// A07-0116: the rng-carrying body-drain hooks are REQUIRED (no default
    /// that silently drops `_rng`) and the wired `CountingPorted` binder
    /// overrides all three with the C# `_rand` draws (`DrawTrees`
    /// `Next(28, 42)`, `DrawTeleportationPylons` `Next(4)` + gated
    /// `Next(10)`, `DrawVines` `Next(480)`).
    #[test]
    fn a07_0116_ported_body_rng_hooks_are_required_and_bound() {
        let src = include_str!("tile_drains.rs").replace("\r\n", "\n");
        let start = src.find("pub(crate) trait PortedBodyDrain").expect("trait");
        let end = src[start..].find("\n}\n").expect("trait end") + start;
        let trait_src = &src[start..end];
        for name in ["tree_point_with_rng", "vine_root_with_rng", "pylon_point_with_rng"] {
            let sig = format!(
                "fn {name}(&mut self, world: &World, x: i32, y: i32, rng: &mut UnifiedRandom);"
            );
            assert!(trait_src.contains(&sig), "{name} must be a required rng method");
        }
        assert!(
            !trait_src.contains("_rng: &mut UnifiedRandom"),
            "no default body may silently drop the shared rng"
        );
        let attach = include_str!("tile_attach.rs");
        for name in ["fn tree_point_with_rng", "fn vine_root_with_rng", "fn pylon_point_with_rng"] {
            assert!(
                attach.contains(name),
                "the shadow binder CountingPorted must override {name}"
            );
        }
    }

    /// A07-0246 / `TileDrawing.cs:9715`: the 660 fairy-jar glow hue reads
    /// the exact `Main.timeForVisualEffects` tick counter (`f64`, wraps at
    /// 216000), not `anim_time * 60`.
    #[test]
    fn a07_0246_fairy_jar_hue_uses_time_for_visuals_ticks() {
        use tr_core::tile_light::hsl_to_rgb;
        let mut w = world(20, 40);
        put(&mut w, 5, 20, 660, 0, 0);
        put(&mut w, 5, 21, 660, 0, 18);
        let wind = calm_wind();
        let light = LightMap::new();
        let mut buckets = DrainBuckets::new();
        buckets.points[BUCKET_MULTI_TILE_VINE] = vec![(5, 20)];
        let global_time = 123.45f32; // seconds clock, deliberately far from tve
        let tve = 215999.0f64; // last tick before Main.cs:17437 wraps
        let mut rng = UnifiedRandom::new(1);
        let mut seam = PlainLight;
        let mut ported = RecordingBodies::default();
        let mut sprites = Vec::new();
        let mut fairy = Vec::new();
        let mut rising = Vec::new();
        let mut jars = Vec::new();
        let mut flames = Vec::new();
        drain_one_pass(
            DrainPass::MultiTileVines, &w, &wind, &light, 0.0, 0.0, 0.0,
            &mut rng, &mut seam, &mut ported, false, [0, 0, 0], 0.0, 0,
            global_time, tve, &buckets.points, &mut sprites, &mut fairy,
            &mut rising, &mut jars, &mut flames,
        );
        assert_eq!(fairy.len(), 1);
        let hue = (((5 + 21) % 200) as f32 * 0.11 + tve as f32 / 360.0) % 1.0;
        let expected = hsl_to_rgb(hue, 1.0, 0.8);
        for ch in 0..3 {
            assert!(
                (fairy[0].glow_color[ch] - expected[ch]).abs() < 1e-6,
                "channel {ch}: expected {}, got {}",
                expected[ch],
                fairy[0].glow_color[ch]
            );
        }
        // The old `(global_time * 60) / 360` phase is a different hue here.
        let old_hue = (((5 + 21) % 200) as f32 * 0.11 + (global_time * 60.0) / 360.0) % 1.0;
        assert!((old_hue - hue).abs() > 1e-3, "the two clocks must differ here");
        let old = hsl_to_rgb(old_hue, 1.0, 0.8);
        assert!(
            (0..3).any(|ch| (fairy[0].glow_color[ch] - old[ch]).abs() > 1e-4),
            "the drain hue must come from time_for_visuals, not global_time"
        );
        assert!((fairy[0].glow_color[3] - 127.0 / 255.0).abs() < 1e-6);
    }
}
