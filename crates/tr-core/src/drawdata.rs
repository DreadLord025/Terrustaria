//! `TileDrawing.GetTileDrawData`: per-type sprite size/top/flip/frame.
//!
//! Ported from `Terraria.GameContent.Drawing.TileDrawing.GetTileDrawData`
//! (`decompiled/Terraria/GameContent/Drawing/TileDrawing.cs:4567`, type switch
//! at 4580-6143). The function is a pure table: given the tile kind, its
//! coordinates, its framing and the animation row `tile_frame`
//! (= `Main.tileFrame[type]`, 0 until the animator is ported — exactly the
//! vanilla t=0 state), it returns every metric `DrawSingleTile` needs to build
//! the source rectangle (`TileDrawing.cs:1016`). Branches that need engine
//! state the port does not have yet (wind, liquids, biome probes, ...) keep
//! only their unconditional static part and carry a
//! deviation comment; cases without any static part fall to the 16x16 default.
//!
//! The world-probing parts C# keeps in `GetTileDrawData` / `DrawSingleTile`
//! live here too: the tree biome/variant trunk shift (case 5), the palm
//! biome row, the dye-plant frame rewrite, the cactus ground shift and the
//! cog parity shift, applied by
//! [`TileDrawData::apply_world_corrections`] (the caller owns the `World`).

use crate::tiledata::TILE_SOLID;
use crate::world::World;

/// `GetTileDrawData` metrics needed by the tile pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileDrawData {
    pub width: u16,
    pub height: u16,
    /// Vertical offset of the sprite above the cell origin (`tileTop`).
    pub top: i16,
    /// Added to the source rectangle X/Y (`addFrX`/`addFrY`).
    pub add_fr_x: i16,
    pub add_fr_y: i16,
    /// `SpriteEffects.FlipHorizontally`.
    pub flip: bool,
    /// Final value of C#'s `ref tileFrameX` when the case rewrites it
    /// (`None` = keep the tile's frame). The caller builds the source
    /// rectangle from the overridden frame (`TileDrawing.cs:1016`).
    pub frame_x_override: Option<i16>,
    /// Final value of C#'s `ref tileFrameY` when the case rewrites it.
    pub frame_y_override: Option<i16>,
    /// The `DrawSingleTile`-local `rectangle.Y` shift (case 80's biome-cactus
    /// `rectangle.Y += 54/108/162`, `TileDrawing.cs:1150-1166`). The C# builds
    /// `rectangle` once (`:1016`) and the PLAIN flat arm draws it
    /// (`DrawBasicTile`'s `normalTileRect`, `:1741`), while the half-brick,
    /// slice, slope and edge arms rebuild their own rects from
    /// `tileFrameX/Y + addFrX/addFrY` — so the renderer applies this offset to
    /// the flat draw's source rectangle only.
    pub src_y_shift: i16,
    /// `DrawSingleTile`'s local `vector.X/Y` nudges (`TileDrawing.cs:1029-1183`):
    /// the per-type sprite offsets C# applies to the draw position after it is
    /// built from `tileX * 16 - num5, tileY * 16 + tileTop + halfBrickHeight`
    /// (`:1022`). Every draw arm shares `vector`, so the renderer adds
    /// these to the cell origin before dispatching.
    pub draw_dx: i16,
    pub draw_dy: i16,
    /// The switch's early `return` arms (751/752 off their `(0, 0)` frame): C#
    /// draws nothing at all for those cells.
    pub skip_draw: bool,
    /// `case 51/697`'s `finalColor = tileLight * 0.5f` (`:1086-1089`): the
    /// renderer scales the shaded tile light (1.0 = untouched).
    pub light_scale: f32,
    /// `case 129`'s `new Color(255, 255, 255, 100)` / `Color.Transparent`
    /// (`:1101-1118`): the source alpha of the flat draw (1.0 = opaque).
    pub src_alpha: f32,
    /// `case 129` (`TileDrawing.cs:1103-1108`): the final RGB is fixed white,
    /// or black when `frameX >= 324` replaces it with `Color.Transparent`
    /// `(0, 0, 0, 0)`, independent of the cell light. `None` = shade the light
    /// normally.
    pub fixed_rgb: Option<[u8; 3]>,
    /// `case 160/692`'s `finalColor = new Color(Main.DiscoR, Main.DiscoG,
    /// Main.DiscoB, 255)` (`TileDrawing.cs:1090-1100`, W4-g80): the final
    /// colour is the disco cycle, NOT the light — an actuated cell ghosts
    /// the DISCO colour via `Tile.actColor` (`Tile.cs:272-280`, the double
    /// 0.4 truncating multiply). The renderer draws the disco bytes and
    /// skips both the light shade and the caller's `tileLight` ghost (the
    /// override replaces `GetFinalLight` wholesale).
    pub disco_override: bool,
    /// `TileID.Sets.DoNotAdjustDrawPositionBasedOnTileWidth` (711,
    /// `TileDrawing.cs:1018-1021`): the `(tileWidth - 16) / 2` centring is
    /// skipped, so the sprite hangs from the cell's left edge.
    pub no_width_adjust: bool,
    /// `DrawSingleTile` `case 83`'s texture re-pick (`TileDrawing.cs:1167-1169`
    /// → `GetTileDrawTexture(tile, x, y)` `:1470-1475`): a harvestable herb
    /// (`WorldGen.IsAlchemyPlantHarvestable(frameX / 18, tileY)`) draws from
    /// the MATURE herb sheet (`key.TileType = 84`) instead of its own.
    /// `None` = the tile's own sheet (the default for every other kind).
    pub sheet_kind_override: Option<u16>,
}

impl Default for TileDrawData {
    /// `GetTileDrawData` starts from `tileWidth = tileHeight = 16`,
    /// `tileTop = 0`, `addFrX = 0`, `SpriteEffects.None`, with
    /// `addFrY = Main.tileFrame[type] * 38` (`TileDrawing.cs:4569-4575`);
    /// `TileDrawData::default` is the neutral zero row and `draw_data` starts
    /// from that shape with `add_fr_y = tile_frame * 38` (`TileDrawing.cs:4573`).
    fn default() -> Self {
        Self {
            width: 16,
            height: 16,
            top: 0,
            add_fr_x: 0,
            add_fr_y: 0,
            flip: false,
            frame_x_override: None,
            frame_y_override: None,
            src_y_shift: 0,
            draw_dx: 0,
            draw_dy: 0,
            skip_draw: false,
            light_scale: 1.0,
            src_alpha: 1.0,
            fixed_rgb: None,
            disco_override: false,
            no_width_adjust: false,
            sheet_kind_override: None,
        }
    }
}

/// `Tile.actColor`'s `Color` overload (`Tile.cs:272-280`): an inactive
/// (actuated) tile ghosts the colour — `new Color((byte)(0.4 * (double)R),
/// (byte)(0.4 * (double)G), (byte)(0.4 * (double)B), A)` — a DOUBLE 0.4
/// multiply truncated per channel, alpha preserved (W4-g80). The `Vector3`
/// overload (`:282-288`) is the f32 `*= 0.4f` the light path already rides.
#[inline]
pub fn act_color_bytes(c: [u8; 4]) -> [u8; 4] {
    let s = |x: u8| (0.4 * x as f64) as u8;
    [s(c[0]), s(c[1]), s(c[2]), c[3]]
}

/// Per-type overrides of `TileDrawing.GetTileDrawData`.
///
/// `kind` is `Tile.type`, `x`/`y` the tile coordinates (`x` drives the
/// `x % 2 == 0` sprite flip, both feed case 751/207 arithmetic), `frame_x`/
/// `frame_y` the tile's framing, `tile_frame` the animation row
/// `Main.tileFrame[kind]` (0 until the animator is ported — the vanilla t=0
/// state), and `solid_above` is the caller's `WorldGen.SolidTile(x, y - 1)`
/// probe (`WorldGen.cs:70872-70893`): the tile at `(x, y - 1)` is active, in
/// `TILE_SOLID`, not in `TILE_SOLID_TOP`, not half-brick, slope 0 and not
/// actuated-inactive (a null tile is `true`). Fed from
/// `drawdata_cases_a::solid_tile` (`render/tiles.rs`); the C# analogue is
/// case 4's probe, TileDrawing.cs:4729-4736. World/engine-dependent
/// sub-branches keep their unconditional static part; everything else is a
/// documented deviation.
pub fn draw_data(
    kind: u16,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
    tile_frame: i32,
    solid_above: bool,
) -> TileDrawData {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    let mut data = TileDrawData {
        // `addFrY = Main.tileFrame[typeCache] * 38` (TileDrawing.cs:4573).
        add_fr_y: (tile_frame * 38) as i16,
        ..TileDrawData::default()
    };
    // C#: `if (x % 2 == 0) tileSpriteEffect = SpriteEffects.FlipHorizontally;`
    // (per-case below, never global).
    let flip_x = x % 2 == 0;

    match kind {
        // `case 752` — PalworldChilletEgg: 36x38, top 2
        // (TileDrawing.cs:4582-4586).
        752 => {
            data.height = 38;
            data.width = 36;
            data.top = 2;
        }
        // `case 751` — PalworldDigtoiseSleeping: 56x46, the sleeping-cycle row
        // is `tileFrameY += (x + y * 2) % 7 * 46` (TileDrawing.cs:4587-4594).
        751 => {
            data.height = 46;
            data.width = 56;
            data.frame_y_override = Some((fy + (x + y * 2) % 7 * 46) as i16);
        }
        // `case 739 / 748` — JellyfishBlock / WaterBlock:
        // `addFrY = Main.tileFrame * 90` (TileDrawing.cs:4595-4601).
        739 | 748 => {
            data.add_fr_y = (tile_frame * 90) as i16;
        }
        // `case 726` — Tattered Cloth dummy / target dummy: resets the frame
        // to the sheet origin, 20x20 (TileDrawing.cs:4602-4607).
        726 => {
            data.frame_x_override = Some(0);
            data.frame_y_override = Some(0);
            data.width = 20;
            data.height = 20;
        }
        // `case 719` (RainbowCloud) needs `Main.GlobalTimeWrappedHourly`
        // (4608-4616): no static part in the port — default 16x16 (documented
        // deviation).
        // `case 443` — GeyserTrap: `tileTop` by the frame column
        // (TileDrawing.cs:4617-4626).
        443 => {
            if fx / 36 >= 2 {
                data.top = -2;
            } else {
                data.top = 2;
            }
        }
        // `case 571` — Bamboo: flip on even columns, top 2
        // (TileDrawing.cs:4627-4633).
        571 => {
            data.flip = flip_x;
            data.top = 2;
        }
        // `case 698` — DeadCellsDisplayJar: 36x44 and the frame X column is
        // remapped through `/18*38` (TileDrawing.cs:4634-4641).
        698 => {
            data.width = 36;
            data.frame_x_override = Some((fx / 18 * 38) as i16);
            data.height = 44;
        }
        // `case 136` — Switches: top 2 on the first frame column
        // (TileDrawing.cs:4642-4647).
        136 => {
            if fx == 0 {
                data.top = 2;
            }
        }
        // `case 561` — MarbleColumn: raised 2 px, 20 px tall,
        // `addFrY = tileFrameY / 18 * 4` (TileDrawing.cs:4648-4652).
        561 => {
            data.top -= 2;
            data.height = 20;
            data.add_fr_y = (fy / 18 * 4) as i16;
        }
        // `case 518` (LilyPad) needs `tile.liquid` + the block below
        // (4653-4680): no static part — default 16x16 (documented deviation).
        // `case 330..333` — candy cane blocks: top 2 (TileDrawing.cs:4681-4686).
        330..=333 => {
            data.top += 2;
        }
        // `case 129` — Crystals (Life Crystals): kills the default animation
        // row and walks the small-crystal variants by frame column
        // (TileDrawing.cs:4687-4695).
        129 => {
            data.add_fr_y = 0;
            if fx >= 324 {
                let n40 = (fx - 324) / 18;
                data.add_fr_x = (((n40 + tile_frame) % 6 - n40) * 18) as i16;
            }
        }
        // `case 5` — trees: 20x20; C# shifts the sheet section with
        // `tileFrameX += 176 * (GetTreeBiome(x, y, fx, fy) + 1)`
        // (TileDrawing.cs:4696-4703) — applied by `apply_world_corrections`
        // (the probe needs the world). The app routes kind 5 through the
        // dedicated tree path (`tree::trunk_sheet_offset_at`) before
        // `draw_data`, so this arm is the table's faithful static part.
        5 => {
            data.width = 20;
            data.height = 20;
        }
        // `case 583..589 / 596 / 616 / 634` — tree variants: 20x20 sprites,
        // no biome shift — each variant kind has its own trunk sheet
        // (TileDrawing.cs:4704-4716). Dead in the app for the same reason;
        // the metrics themselves are complete.
        583..=589 | 596 | 616 | 634 => {
            data.width = 20;
            data.height = 20;
        }
        // `case 476` — GolfHole: 20x18 (TileDrawing.cs:4717-4720).
        476 => {
            data.width = 20;
            data.height = 18;
        }
        // `case 323` — palm tree: 20x20; C# replaces the frame row with
        // `tileFrameY = 22 * GetPalmTreeBiome(x, y)` (4726) — applied by
        // `apply_world_corrections` (the probe needs the world).
        323 => {
            data.width = 20;
            data.height = 20;
        }
        // `case 4` — torches: 20x20, tileTop 4 when the tile above is solid
        // (TileDrawing.cs:4729-4736).
        4 => {
            data.width = 20;
            data.height = 20;
            if solid_above {
                data.top = 4;
            }
        }
        // `case 78`-group — ClayPot / Tombstones / forges / anvils / candelabra
        // / LandMine / PlantDetritus / Pumpkins / HeavyWorkBench / TargetDummy
        // / PartyPresent / ElderCrystalStand / FoodPlatter / detritus echoes:
        // top 2 (TileDrawing.cs:4737-4753).
        78 | 85 | 133 | 134 | 173 | 210 | 233 | 254 | 283 | 378 | 457 | 466 | 520 | 651 | 652 => {
            data.top = 2;
        }
        // `case 100` — Candelabras: top 2 and the 2016 style stride is
        // unwound into addFrX/addFrY (TileDrawing.cs:4754-4761).
        100 => {
            data.top = 2;
            let n41 = fy / 2016;
            data.add_fr_y = (tile_frame * 38 - 2016 * n41) as i16;
            data.add_fr_x = (72 * n41) as i16;
        }
        // `case 530` — OasisPlants: top 2; the `addFrY += 36 * <biome pick>`
        // rewrite needs `WorldGen.GetBiomeInfluence` (TileDrawing.cs:4762-4781)
        // — documented deviation.
        530 => {
            data.top = 2;
        }
        // `case 705` — OasisPlantsEcho: top 2 (TileDrawing.cs:4782-4784).
        705 => {
            data.top = 2;
        }
        // `case 485` — AntlionLarva: top 2; the addFrY animation
        // `(Main.tileFrameCounter / 5 + ...) % 4 * 36` is a documented
        // deviation (TileDrawing.cs:4785-4796).
        485 => {
            data.top = 2;
        }
        // `case 489` — PinWheel: top 2; the addFrY animation runs only inside
        // `InAPlaceWithWind` and needs `Main.tileFrameCounter`
        // (TileDrawing.cs:4797-4811) — documented deviation.
        489 => {
            data.top = 2;
        }
        // `case 490` — WeatherVane: top 2 and the outside-wind addFrY 0.
        // C# unconditionally overwrites `addFrY = num20 * 36` with
        // `num20 = 0` when the vane is not in wind (TileDrawing.cs:4812-4891);
        // the drawn bob (`InAPlaceWithWind` + `Main.WindForVisuals` +
        // `Main.weatherVaneBobframe`) is implemented by
        // `drawdata_cases_b`'s case-490 arm (slice B), which overwrites this
        // placeholder in production. The static table alone carries the calm
        // value for every tile_frame.
        490 => {
            data.top = 2;
            data.add_fr_y = 0;
        }
        // `case 33`-group — candles: 20 px tall, raised 4 px
        // (TileDrawing.cs:4892-4899).
        33 | 49 | 174 | 372 | 646 => {
            data.height = 20;
            data.top = -4;
        }
        // `case 529` — SeaOats: 32 px tall, raised 14 px, flip on even
        // columns; the `addFrY += 34 * <biome/beach pick> - tileFrameY`
        // rewrite needs `WorldGen.GetBiomeInfluence` and the beach band
        // (TileDrawing.cs:4900-4934) — documented deviation.
        529 => {
            data.height = 32;
            data.top = -14;
            data.flip = flip_x;
        }
        // `case 3`-group — plants: 20 px tall, flip on even columns
        // (TileDrawing.cs:4935-4948).
        3 | 24 | 61 | 71 | 110 | 201 | 637 | 703 => {
            data.height = 20;
            data.flip = flip_x;
        }
        // `case 20 / 590 / 595 / 615` — saplings: 18 px tall, flip on even
        // columns (TileDrawing.cs:4949-4964).
        20 | 590 | 595 | 615 => {
            data.height = 18;
            data.flip = flip_x;
        }
        // Anvils / Furnaces / DemonAltar / thorns / MushroomTrees / Hellforge
        // / WoodenBeam / Traps / Boulder / DjinnLamp / PicnicTable /
        // FallenLog / beams / BouncyBoulder / altars / boulders: 18 px tall
        // (TileDrawing.cs:4965-4993).
        16
        | 17
        | 26
        | 32
        | 69
        | 72
        | 77
        | 124
        | 137
        | 138
        | 352
        | 462
        | 487
        | 488
        | 574..=578
        | 664
        | 695
        | 704
        | 712..=716 => {
            data.height = 18;
        }
        // `case 79` — beds: 18 px tall; the 2016 style stride unwinds into
        // addFrX/addFrY (TileDrawing.cs:4994-5001).
        79 => {
            data.height = 18;
            let n23 = fy / 2016;
            data.add_fr_y = (tile_frame * 38 - 2016 * n23) as i16;
            data.add_fr_x = (144 * n23) as i16;
        }
        // `case 90` — Bathtubs: 2016 style stride only
        // (TileDrawing.cs:5002-5008).
        90 => {
            let n22 = fy / 2016;
            data.add_fr_y = (tile_frame * 38 - 2016 * n22) as i16;
            data.add_fr_x = (144 * n22) as i16;
        }
        // `case 18` — WorkBenches: the 2016 style stride lives in frame X
        // here (TileDrawing.cs:5009-5015).
        18 => {
            let n21 = fx / 2016;
            data.add_fr_x = (-2016 * n21) as i16;
            data.add_fr_y = (tile_frame * 38 + 20 * n21) as i16;
        }
        // `case 711` — RainbowBoulder: 18 wide on later frame columns, 20 px
        // tall (TileDrawing.cs:5016-5024). The first-switch glow record
        // (:5022-5023) rides `drawdata_cases_a::glow_switch`'s 711 arm
        // (TILE_SHEET_GLOW); binding it is TILE-DRAW-2 (W4-d62).
        711 => {
            if fx > 0 {
                data.width = 18;
            }
            data.height = 20;
        }
        // `case 654` — TNTBarrel: top 2 (TileDrawing.cs:5025-5027).
        654 => {
            data.top += 2;
        }
        // `case 14`-group — Tables / Chests / Detonator / Containers2 /
        // Tables2: 18 px tall only on the `tileFrameY == 18` row
        // (TileDrawing.cs:5028-5037).
        14 | 21 | 411 | 467 | 469 => {
            if fy == 18 {
                data.height = 18;
            }
        }
        // `case 15`-group — chairs/toilets: 18 px tall when
        // `tileFrameY % 40 == 18` (TileDrawing.cs:5038-5044).
        15 | 497 => {
            if fy % 40 == 18 {
                data.height = 18;
            }
        }
        // `case 172 / 376` — Sinks / FishingCrate: 18 px tall when
        // `tileFrameY % 38 == 18` (TileDrawing.cs:5045-5051).
        172 | 376 => {
            if fy % 38 == 18 {
                data.height = 18;
            }
        }
        // `case 27` — Sunflower: 18 px tall when `tileFrameY % 74 == 54`
        // (TileDrawing.cs:5052-5057).
        27 => {
            if fy % 74 == 54 {
                data.height = 18;
            }
        }
        // `case 132 / 135` — Lever / PressurePlates: top 2, 18 px tall
        // (TileDrawing.cs:5058-5062).
        132 | 135 => {
            data.top = 2;
            data.height = 18;
        }
        // `case 82-84` — herbs: 20 px tall, raised 2 px, flip on even columns
        // (TileDrawing.cs:5063-5072).
        82 | 83 | 84 => {
            data.height = 20;
            data.top = -2;
            data.flip = flip_x;
        }
        // `case 324` — BeachPiles: 20x20, raised 2 px, flip on even columns
        // (TileDrawing.cs:5073-5081).
        324 => {
            data.width = 20;
            data.height = 20;
            data.top = -2;
            data.flip = flip_x;
        }
        // `case 494` — GolfTee: top 2 (TileDrawing.cs:5082-5084).
        494 => {
            data.top = 2;
        }
        // Vine family: raised 2 px, flip on even columns
        // (TileDrawing.cs:5085-5098).
        52 | 62 | 115 | 205 | 382 | 528 | 636 | 638 => {
            data.top = -2;
            data.flip = flip_x;
        }
        // `case 80 / 142 / 143` — cacti and pumps: top 2
        // (TileDrawing.cs:5099-5103). `DrawSingleTile` adds 54/108/162 to the
        // source Y for the corrupt / hallowed / crimson grounds — `case 80:`
        // only (TileDrawing.cs:1150-1166), applied by
        // `apply_world_corrections`.
        80 | 142 | 143 => {
            data.top = 2;
        }
        // `case 139` — MusicBoxes: top 2, 2016 stride unwound
        // (TileDrawing.cs:5104-5111).
        139 => {
            data.top = 2;
            let n3 = fy / 2016;
            data.add_fr_y = (tile_frame * 38 - 2016 * n3) as i16;
            data.add_fr_x = (72 * n3) as i16;
        }
        // `case 73 / 74 / 113` — jungle plants: 32 px tall, raised 12 px,
        // flip on even columns (TileDrawing.cs:5112-5121).
        73 | 74 | 113 => {
            data.top = -12;
            data.height = 32;
            data.flip = flip_x;
        }
        // `case 388 / 389` — TallGates: 18 px tall on the seam rows, top -2
        // except on the two lower rows (TileDrawing.cs:5122-5136).
        388 | 389 => {
            const N42: i32 = 94;
            data.top = -2;
            if fy == N42 - 20 || fy == N42 * 2 - 20 || fy == 0 || fy == N42 {
                data.height = 18;
            }
            if fy != 0 && fy != N42 {
                data.top = 0;
            }
        }
        // `case 227` — dye plants: 32x38; top -6 on the planted column
        // (`tileFrameX == 238`) else -20 (5137-5147); `tileFrameX == 204`
        // rewrites the frame per `WorldGen.GetCactusType` (5148-5163) —
        // applied by `apply_world_corrections`; flip on even columns
        // (5164-5168).
        227 => {
            data.width = 32;
            data.height = 38;
            data.top = if fx == 238 { -6 } else { -20 };
            data.flip = flip_x;
        }
        // `case 624 / 700` — AbigailsFlower family: 20x16, top 2, flip on
        // even columns (TileDrawing.cs:5169-5178).
        624 | 700 => {
            data.width = 20;
            data.height = 16;
            data.top += 2;
            data.flip = flip_x;
        }
        // `case 656 / 701` — GlowTulip family: 24x34, raised 16 px, flip on
        // even columns (TileDrawing.cs:5179-5188).
        656 | 701 => {
            data.width = 24;
            data.height = 34;
            data.top -= 16;
            data.flip = flip_x;
        }
        // `case 579` (RockGolemHead) `TileDrawing.cs:5189-5215`: the
        // unconditional part is `tileWidth = 20`, `tileHeight = 20`,
        // `tileTop -= 2` (`:5191-5193`); only the eye-row `addFrY` reads
        // `Main.LocalPlayer.Center.X` (`:5194-5213`). The port currently
        // carries both halves in `drawdata_cases_b.rs`'s `case_draw_data`
        // arm (`:327-340`); the static arm is not added here yet because that
        // arm's `data.top -= 2` must become `data.top = -2` in the same
        // change or the split subtracts 2 twice (c2975, cross-file — the
        // default 16x16 here is the documented deviation).
        // `case 567` — GardenGnome: 26x18, top -2 on the first row, flip on
        // even columns (TileDrawing.cs:5216-5227).
        567 => {
            data.width = 26;
            data.height = 18;
            if fy == 0 {
                data.top = -2;
            }
            data.flip = flip_x;
        }
        // `case 185-187` — SmallPiles / LargePiles / LargePiles2: top 2; the
        // `Main.tileShine2` writes are not ported (shine system); the
        // 185/187 strides unwind into addFrX/addFrY (TileDrawing.cs:5228-5268).
        185 | 186 | 187 => {
            data.top = 2;
            match kind {
                185 => {
                    if fy == 18 {
                        let n18 = fx / 1908;
                        data.add_fr_x = (-1908 * n18) as i16;
                        data.add_fr_y = (tile_frame * 38 + 18 * n18) as i16;
                    }
                }
                187 => {
                    let n17 = fx / 1890;
                    data.add_fr_x = (-1890 * n17) as i16;
                    data.add_fr_y = (tile_frame * 38 + 36 * n17) as i16;
                }
                _ => {}
            }
        }
        // `case 650` — top 2 (TileDrawing.cs:5269-5271).
        650 => {
            data.top = 2;
        }
        // `case 649` — SmallPiles2x1Echo: top 2, 1908 stride unwound
        // (TileDrawing.cs:5272-5279).
        649 => {
            data.top = 2;
            let n16 = fx / 1908;
            data.add_fr_x = (-1908 * n16) as i16;
            data.add_fr_y = (tile_frame * 38 + 18 * n16) as i16;
        }
        // `case 647 / 706` — LargePilesEcho / TerragrimShrineEcho: top 2
        // (TileDrawing.cs:5280-5283).
        647 | 706 => {
            data.top = 2;
        }
        // `case 648` — LargePiles2Echo: top 2, 1890 stride unwound
        // (TileDrawing.cs:5284-5291).
        648 => {
            data.top = 2;
            let n15 = fx / 1890;
            data.add_fr_x = (-1890 * n15) as i16;
            data.add_fr_y = (tile_frame * 38 + 36 * n15) as i16;
        }
        // `case 178` — ExposedGems: top 2 on the upper rows
        // (TileDrawing.cs:5292-5297).
        178 => {
            if fy <= 36 {
                data.top = 2;
            }
        }
        // `case 184` — LongMoss: 20 wide; top 2 upper rows, -2 mid rows
        // (TileDrawing.cs:5298-5308).
        184 => {
            data.width = 20;
            if fy <= 36 {
                data.top = 2;
            } else if fy <= 108 {
                data.top = -2;
            }
        }
        // `case 519` — Cattail: top 2, flip on even columns
        // (TileDrawing.cs:5309-5315).
        519 => {
            data.top = 2;
            data.flip = flip_x;
        }
        // `case 493` — GolfCupFlag: top 2; the addFrY animation needs
        // `Main.tileFrameCounter` + wind (5316-5348) — documented deviation.
        493 => {
            data.top = 2;
        }
        // `case 28`-group — Pots / Statues / DisplayDoll / HatRack / CatBast
        // and friends: top 2 (TileDrawing.cs:5349-5366).
        28 | 105 | 470 | 475 | 506 | 547 | 548 | 552 | 560 | 597 | 613 | 621 | 622 | 623 | 653
        | 699 => {
            data.top = 2;
        }
        // `case 617` — MasterTrophyBase: top 2, frames fold into the 54x144
        // block (TileDrawing.cs:5367-5371).
        617 => {
            data.top = 2;
            data.frame_y_override = Some((fy % 144) as i16);
            data.frame_x_override = Some((fx % 54) as i16);
        }
        // `case 614` — PottedLavaPlantTendrils: the animation row is addFrX
        // here, addFrY is cleared (TileDrawing.cs:5372-5376).
        614 => {
            data.add_fr_x = (tile_frame * 54) as i16;
            data.add_fr_y = 0;
            data.top = 2;
        }
        // `case 81` — Coral: 24x26, raised 8 px, flip on even columns
        // (TileDrawing.cs:5377-5385).
        81 => {
            data.top -= 8;
            data.height = 26;
            data.width = 24;
            data.flip = flip_x;
        }
        // `case 272` — Cog: clears the animation row; `DrawSingleTile` adds
        // the parity shift `*90` on top (TileDrawing.cs:5386-5388 and
        // 1137-1149) — applied by `apply_world_corrections`.
        272 => {
            data.add_fr_y = 0;
        }
        // `case 106` — Sawmill: animation row * 54 (TileDrawing.cs:5389-5391).
        106 => {
            data.add_fr_y = (tile_frame * 54) as i16;
        }
        // `case 300-308 / 354 / 355 / 499` — crafting stations (BoneWelder …
        // HoneyDispenser) / BewitchingTable / AlchemyTable / LesionStation:
        // animation row * 54, top 2 (TileDrawing.cs:5392-5406).
        300..=308 | 354 | 355 | 499 => {
            data.add_fr_y = (tile_frame * 54) as i16;
            data.top = 2;
        }
        // `case 377` — SharpeningStation: animation row * 38, top 2
        // (TileDrawing.cs:5407-5410).
        377 => {
            data.add_fr_y = (tile_frame * 38) as i16;
            data.top = 2;
        }
        // `case 463 / 464` — DefendersForge family: animation row * 72, top 2
        // (TileDrawing.cs:5411-5415).
        463 | 464 => {
            data.add_fr_y = (tile_frame * 72) as i16;
            data.top = 2;
        }
        // `case 491` — VoidVault: top 2, addFrX 54 (TileDrawing.cs:5416-5419).
        491 => {
            data.top = 2;
            data.add_fr_x = 54;
        }
        // `case 379` — Bubble: animation row * 90 (TileDrawing.cs:5420-5422).
        379 => {
            data.add_fr_y = (tile_frame * 90) as i16;
        }
        // `case 349` — MushroomStatue: top 2; the `tileFrameX` rewrite
        // (`Animation.GetTemporaryFrame`, 5423-5433) is applied live by
        // `drawdata_cases_b` through the ticked `App::temporary_animations`.
        349 => {
            data.top = 2;
        }
        // `case 441 / 468` — FakeContainers: 18 px tall on the
        // `tileFrameY == 18` row; the `tileFrameY` rewrite
        // (`Animation.GetTemporaryFrame`, 5434-5448) is applied live by
        // `drawdata_cases_b` (W4-g34, d63/d64 R13) through the ticked
        // `App::temporary_animations` registry.
        441 | 468 => {
            if fy == 18 {
                data.height = 18;
            }
        }
        // `case 390` — LavaLamp: animation row * 36 (TileDrawing.cs:5449-5451).
        390 => {
            data.add_fr_y = (tile_frame * 36) as i16;
        }
        // `case 412` — LunarCraftingStation: clears the animation row, top 2
        // (TileDrawing.cs:5452-5455).
        412 => {
            data.add_fr_y = 0;
            data.top = 2;
        }
        // `case 36` — Presents: top 2 (TileDrawing.cs:5456-5458).
        36 => {
            data.top = 2;
        }
        // `case 406` — Chimney: 18 px tall on the lower frame rows; the
        // animation row folds per frame band (TileDrawing.cs:5459-5478).
        406 => {
            data.height = 16;
            if fy % 54 >= 36 {
                data.height = 18;
            }
            let mut n39 = tile_frame;
            if fy >= 108 {
                n39 = 6 - fy / 54;
            } else if fy >= 54 {
                n39 = tile_frame - 1;
            }
            data.add_fr_y = (n39 * 56 + fy / 54 * 2) as i16;
        }
        // `case 452` — SillyBalloonMachine: animation row * 54, dropped on
        // later frame columns (TileDrawing.cs:5479-5488).
        452 => {
            let mut n34 = tile_frame;
            if fx >= 54 {
                n34 = 0;
            }
            data.add_fr_y = (n34 * 54) as i16;
        }
        // `case 455` — PartyMonolith: addFrY 0, top 2; the extra row applies
        // only while `BirthdayParty.PartyIsUp` (5489-5500). The static table
        // carries the party-down state; the live `drawdata_cases_b` arm feeds
        // the real flag (W4-g34 doc-sweep: the old "always false" comment
        // described the pre-wiring behaviour).
        455 => {
            data.add_fr_y = 0;
            data.top = 2;
        }
        // `case 454` — Pigronata: animation row * 54 (TileDrawing.cs:5501-5503).
        454 => {
            data.add_fr_y = (tile_frame * 54) as i16;
        }
        // `case 453 / 456` (SillyBalloonTile / PartyBundleOfBalloonTile) drive
        // off `Main.tileFrameCounter` (5504-5524): no static part — default
        // 16x16 (documented deviations).
        // `case 405` — Fireplace: 16 px tall default, 18 on framed rows; the
        // animation row drops on later frame columns
        // (TileDrawing.cs:5525-5539).
        405 => {
            data.height = 16;
            if fy > 0 {
                data.height = 18;
            }
            let mut n27 = tile_frame;
            if fx >= 54 {
                n27 = 0;
            }
            data.add_fr_y = (n27 * 38) as i16;
        }
        // `case 12`-group — Heart / ShadowOrbs / CookingPots / ManaCrystal /
        // LifeCrystalBoulder / ShadowOrbsReplica: animation row * 36
        // (TileDrawing.cs:5540-5547).
        12 | 31 | 96 | 639 | 665 | 696 => {
            data.add_fr_y = (tile_frame * 36) as i16;
        }
        // `case 238` — Plantera bulb: top 2, animation row * 36
        // (TileDrawing.cs:5548-5551).
        238 => {
            data.top = 2;
            data.add_fr_y = (tile_frame * 36) as i16;
        }
        // `case 593` — VolcanoSmall: addFrX -18 on later columns, top 2; the
        // animated addFrY needs `Animation.GetTemporaryFrame` (applied live
        // by `drawdata_cases_b`), the static fallback is `tileFrame * 18`
        // below 18 and 0 otherwise (5552-5572).
        593 => {
            if fx >= 18 {
                data.add_fr_x = -18;
            }
            data.top = 2;
            data.add_fr_y = if fx < 18 { (tile_frame * 18) as i16 } else { 0 };
        }
        // `case 594` — VolcanoLarge: addFrX -36 on later columns, top 2; same
        // fallback shape with 36 (5573-5595).
        594 => {
            if fx >= 36 {
                data.add_fr_x = -36;
            }
            data.top = 2;
            data.add_fr_y = if fx < 36 { (tile_frame * 36) as i16 } else { 0 };
        }
        // `case 592` — BrazierSuspended: animation row * 54
        // (TileDrawing.cs:5596-5598).
        592 => {
            data.add_fr_y = (tile_frame * 54) as i16;
        }
        // `case 228 / 231 / 243 / 247` — DyeVat / Larva / ImbuingStation /
        // Autohammer: top 2, animation row * 54 (TileDrawing.cs:5599-5605).
        228 | 231 | 243 | 247 => {
            data.top = 2;
            data.add_fr_y = (tile_frame * 54) as i16;
        }
        // `case 244` — BubbleMachine: top 2, animation row * 36 only on the
        // first frame column (TileDrawing.cs:5606-5616).
        244 => {
            data.top = 2;
            data.add_fr_y = if fx < 54 { (tile_frame * 36) as i16 } else { 0 };
        }
        // `case 565` — FogMachine: top 2, animation row * 36 only on the
        // first frame column (TileDrawing.cs:5617-5627).
        565 => {
            data.top = 2;
            data.add_fr_y = if fx < 36 { (tile_frame * 36) as i16 } else { 0 };
        }
        // `case 235` — Teleporter: animation row * 18 (TileDrawing.cs:5628-5630).
        235 => {
            data.add_fr_y = (tile_frame * 18) as i16;
        }
        // `case 217 / 218` — Blendometer / MeatGrinder: animation row * 36,
        // top 2 (TileDrawing.cs:5631-5636).
        217 | 218 => {
            data.add_fr_y = (tile_frame * 36) as i16;
            data.top = 2;
        }
        // `case 564` — PlasmaLamp: shares the 217/218 arm in C# (5631-5636):
        // `addFrY = tileFrame * 36`, top 2. The glow switch's unconditional
        // `addFrY = 0` (6223) is applied by `drawdata_cases_a` AFTER it reads
        // the pre-clear row for the glow rect (6220) — W4-g34 deviation fix
        // (d63 batch 4 / d64 R15): the clear must not ride here, or the rect
        // loses the animation row.
        564 => {
            data.add_fr_y = (tile_frame * 36) as i16;
            data.top = 2;
        }
        // `case 219 / 220 / 642` — Extractinator family: animation row * 54,
        // top 2 (TileDrawing.cs:5637-5642).
        219 | 220 | 642 => {
            data.add_fr_y = (tile_frame * 54) as i16;
            data.top = 2;
        }
        // `case 270 / 271 / 581` — Firefly / Lavafly-in-a-Bottle and friends:
        // parity chains mod 6 give the frame column, addFrY cleared, flip on
        // even columns (TileDrawing.cs:5643-5671).
        270 | 271 | 581 => {
            let mut n14 = tile_frame + x % 6;
            if x % 2 == 0 {
                n14 += 3;
            }
            if x % 3 == 0 {
                n14 += 3;
            }
            if x % 4 == 0 {
                n14 += 3;
            }
            while n14 > 5 {
                n14 -= 6;
            }
            data.add_fr_x = (n14 * 18) as i16;
            data.add_fr_y = 0;
            data.flip = flip_x;
        }
        // `case 660` — ShimmerflyinaBottle: parity chain mod 5
        // (TileDrawing.cs:5672-5698).
        660 => {
            let mut n11 = tile_frame + x % 5;
            if x % 2 == 0 {
                n11 += 3;
            }
            if x % 3 == 0 {
                n11 += 3;
            }
            if x % 4 == 0 {
                n11 += 3;
            }
            while n11 > 4 {
                n11 -= 5;
            }
            data.add_fr_x = (n11 * 18) as i16;
            data.add_fr_y = 0;
            data.flip = flip_x;
        }
        // `case 572` — SoulBottles: parity chain mod 4
        // (TileDrawing.cs:5699-5712).
        572 => {
            let mut n10 = tile_frame + x % 4;
            while n10 > 3 {
                n10 -= 4;
            }
            data.add_fr_x = (n10 * 18) as i16;
            data.add_fr_y = 0;
            data.flip = flip_x;
        }
        // `case 428` — WeightedPressurePlate: top 4;
        // `PressurePlateHelper.PressurePlatesPressed` adds addFrX 18 — the
        // static table carries the not-pressed state; the live
        // `drawdata_cases_b` arm feeds the real pressed flag
        // (TileDrawing.cs:5713-5719; W4-g34 doc-sweep: the old "not pressed"
        // comment described the pre-wiring behaviour).
        428 => {
            data.top += 4;
        }
        // `case 442` — ProjectilePressurePad: 20x20 (24 wide on the second
        // variant), top by frame column / 22 (TileDrawing.cs:5720-5736).
        442 => {
            data.width = 20;
            data.height = 20;
            match fx / 22 {
                1 => data.top = -4,
                2 => {
                    data.top = -2;
                    data.width = 24;
                }
                3 => data.top = -2,
                _ => {}
            }
        }
        // Big-animal cage group: top 2. The live rewrite
        // (`addFrY = Main.<critter>CageFrame[...] * 54`, TileDrawing.cs:5737-5863)
        // is served by `drawdata_furniture::cage_draw_data` (the
        // `critter_cage_anim` tables, called from `render/tiles.rs`); this
        // arm only carries the static `top = 2`.
        275..=281
        | 296
        | 297
        | 309
        | 358
        | 359
        | 413
        | 414
        | 542
        | 550
        | 551
        | 553
        | 554
        | 558
        | 559
        | 599..=612
        | 632
        | 640
        | 643..=645
        | 710 => {
            data.top = 2;
        }
        // Small-animal cage group: top 2; the live cage rewrite
        // (`Main.*CageFrame[...]`, TileDrawing.cs:5864-5940) comes from
        // `drawdata_furniture::cage_draw_data`.
        285
        | 286
        | 298
        | 299
        | 310
        | 339
        | 361..=364
        | 391..=394
        | 532
        | 533
        | 538
        | 544
        | 555
        | 556
        | 582
        | 619
        | 629 => {
            data.top = 2;
        }
        // Water-animal cage group (fish bowls, fairy jars, butterfly jars,
        // dragonfly jars): top 2; the live cage rewrite (`Main.*Frame[...]`,
        // TileDrawing.cs:5941-6006) comes from
        // `drawdata_furniture::cage_draw_data`.
        282 | 505 | 543 | 598 | 568..=570 | 288..=295 | 360 | 580 | 620 | 521..=527 => {
            data.top = 2;
        }
        // Jellyfish cage group: top 2; the live cage rewrite
        // (`Main.jellyfishCageFrame`, TileDrawing.cs:6007-6017) comes from
        // `drawdata_furniture::cage_draw_data`.
        316 | 317 | 318 => {
            data.top = 2;
        }
        // `case 207` — WaterFountain: top 2; above frame row 72 the
        // animation folds with the column parity, below it is 0
        // (TileDrawing.cs:6018-6039).
        207 => {
            data.top = 2;
            if fy >= 72 {
                let mut n = tile_frame;
                let mut n2 = x;
                if fx % 36 != 0 {
                    n2 -= 1;
                }
                n += n2 % 6;
                if n >= 6 {
                    n -= 6;
                }
                data.add_fr_y = (n * 72) as i16;
            } else {
                data.add_fr_y = 0;
            }
        }
        // `case 410` — LunarMonolith: 18 px tall on frame row 36; the
        // animation row * 56 applies only from row 56 (TileDrawing.cs:6040-6054).
        410 => {
            if fy == 36 {
                data.height = 18;
            }
            if fy >= 56 {
                data.add_fr_y = (tile_frame * 56) as i16;
            } else {
                data.add_fr_y = 0;
            }
        }
        // `case 480`-group — BloodMoon / Void / Echo / CRT / Retro / Noir
        // Monoliths: top 2; animation row * 54 only from row 54
        // (TileDrawing.cs:6055-6071).
        480 | 509 | 657 | 720 | 721 | 725 => {
            data.top = 2;
            if fy >= 54 {
                data.add_fr_y = (tile_frame * 54) as i16;
            } else {
                data.add_fr_y = 0;
            }
        }
        // `case 658` — ShimmerMonolith: top 2; the animation row * 54 plus a
        // per-band constant by `tileFrameY / 54` (TileDrawing.cs:6072-6091).
        658 => {
            data.top = 2;
            data.add_fr_y = match fy / 54 {
                1 => (tile_frame * 54 + 486) as i16,
                2 => (tile_frame * 54 + 972) as i16,
                _ => (tile_frame * 54) as i16,
            };
        }
        // `case 733` — RadioThingMonolith: top 2; addFrX 54 below row 54,
        // frames fold into the 54x54 block afterwards
        // (TileDrawing.cs:6092-6100).
        733 => {
            data.top = 2;
            if fy < 54 {
                data.add_fr_x += 54;
            }
            data.frame_x_override = Some((fx % 54) as i16);
            data.frame_y_override = Some((fy % 54) as i16);
        }
        // `case 326`-group — fall blocks (Waterfall / Sandfall / Snowfall /
        // Honeyfall / ChimneySmoke / Shimmerfall) and conveyor belts:
        // animation row * 90 (TileDrawing.cs:6101-6113).
        326 | 327 | 328 | 329 | 345 | 351 | 421 | 422 | 458 | 459 | 708 => {
            data.add_fr_y = (tile_frame * 90) as i16;
        }
        // `case 541` (EchoBlock, invisible blocks, 6114-6116) and
        // `case 507 / 508` (StarryGlassBlocks, tileFrameCounter, 6117-6124):
        // no static part here. The live behaviour lives in the render unit
        // (`crates/tr-app/src/drawdata_cases_b.rs`: 507/508 twinkle
        // `add_fr_y`, 541 the `90/0` `show_invisible_blocks` pair). B1-8.
        // `case 336`-group — LivingFire family: animation row * 90, top 2
        // (TileDrawing.cs:6125-6133).
        336 | 340 | 341 | 342 | 343 | 344 => {
            data.add_fr_y = (tile_frame * 90) as i16;
            data.top = 2;
        }
        // `case 89 / 102 / 753` — Benches / Thrones / GiantTiki: top 2
        // (TileDrawing.cs:6134-6142).
        89 | 102 | 753 => {
            data.top = 2;
        }
        // 19 (platforms), 25, 40, 50, 51, 75 and 76 have no branch in
        // GetTileDrawData and use the generic 16x16 block metrics.
        _ => {}
    }

    // Campfire epilogue: `TileID.Sets.Campfires = CreateBoolSet(215)`
    // (TileID.cs:407) — runs after the switch, overriding the animation row
    // (TileDrawing.cs:6144-6155).
    if kind == 215 {
        data.add_fr_y = if frame_y < 36 {
            (tile_frame * 36) as i16
        } else {
            252
        };
        data.top = 2;
    }
    // The halfBrick epilogue (TileDrawing.cs:6156-6159) and the glow switch
    // (6160-, including 564's addFrY reset, which rides drawdata_cases_a's
    // delta after the rect reads the pre-clear row — W4-g34) live in the tile
    // pass / TILE-DRAW-2 respectively.

    data
}

/// `WorldGen.beachDistance` (WorldGen.cs:4058) — set once in the static
/// constructor, constant for every world size.
const BEACH_DISTANCE: i32 = 380;

/// `TileDrawing.GetPalmTreeBiome` (TileDrawing.cs:1746-1753): walks down the
/// palm trunk (kind 323) to the first non-palm tile, then classifies it.
/// INTENTIONAL DEVIATION (docs/ANALYSIS.md): the C# loop indexes
/// `Main.tile[tileX, i]` directly with no bounds check (out-of-world reads
/// throw IndexOutOfRangeException there); the port's `world.tile` returns
/// `None` and the walk stops, so out-of-world probes stay panic-free (the
/// tests label those assertions safety-only, not C# parity).
pub fn palm_tree_biome(world: &World, x: i32, y: i32) -> i32 {
    let mut i = y;
    while let Some(t) = world.tile(x, i) {
        if !(t.active() && t.kind == 323) {
            break;
        }
        i += 1;
    }
    palm_tree_variant(world, x, i)
}

/// `TileDrawing.GetPalmTreeVariant` (TileDrawing.cs:3516-3540): the ground
/// under the palm picks the style — 0 sand, 1 crimsand, 2 pearlsand,
/// 3 ebonsand, -1 anything else (the C# frame row then becomes -22).
/// `WorldGen.IsPalmOasisTree` (WorldGen.cs:27483-27490) adds 4 for the
/// interior band `x >= 380 && x <= world.width - 380` (i.e. away from both
/// beaches).
fn palm_tree_variant(world: &World, x: i32, y: i32) -> i32 {
    let mut variant = -1;
    if let Some(t) = world.tile(x, y) {
        if t.active() {
            if t.kind == 53 {
                variant = 0;
            }
            if t.kind == 234 {
                variant = 1;
            }
            if t.kind == 116 {
                variant = 2;
            }
            if t.kind == 112 {
                variant = 3;
            }
        }
    }
    if x >= BEACH_DISTANCE && x <= world.width - BEACH_DISTANCE {
        variant += 4;
    }
    variant
}

/// The palm frame row: `tileFrameY = 22 * GetPalmTreeBiome(x, y)`
/// (TileDrawing.cs:4726).
pub fn palm_frame_y(biome: i32) -> i32 {
    22 * biome
}

/// `TileDrawing.GetTreeVariant` (TileDrawing.cs:1798-1828): the ground tile
/// under the trunk names the biome variant — 0 corruption (23/661), 1 surface
/// jungle (60), 5 UNDERGROUND jungle (60 below `Main.worldSurface`), 6
/// mushroom (70), 2 hallow (109/492), 3 snow (147), 4 crimson (199/662),
/// -1 forest / anything else. A null or inactive ground tile returns -1.
pub fn tree_variant(world: &World, x: i32, y: i32) -> i32 {
    let Some(t) = world.tile(x, y) else {
        return -1;
    };
    if !t.active() {
        return -1;
    }
    match t.kind {
        23 | 661 => 0,
        // `if (!((double)y > Main.worldSurface)) return 1; return 5;`
        // (TileDrawing.cs:1810-1814).
        60 => {
            if !(y as f64 > world.world_surface) {
                1
            } else {
                5
            }
        }
        70 => 6,
        109 | 492 => 2,
        147 => 3,
        199 | 662 => 4,
        _ => -1,
    }
}

/// `TileDrawing.GetTreeBiome` (TileDrawing.cs:1755-1796): shifts the probe
/// column by the trunk/branch marker frame, walks down while the cells stay
/// active with the START cell's type (read before the column shift), then
/// classifies the ground with [`tree_variant`]. The C# walk has no bounds
/// check; a tile outside the world behaves like an empty (inactive) one,
/// which stops the walk (the palm-probe convention above).
pub fn tree_biome(world: &World, x: i32, y: i32, frame_x: i16, frame_y: i16) -> i32 {
    let mut num = x;
    let mut i = y;
    // `int type = Main.tile[num, i].type;` (TileDrawing.cs:1759) — read
    // before the shifts, regardless of `active()`. Out of world there is no
    // type; kind 0 walks nothing and classifies -1.
    let kind = world.tile(num, i).map(|t| t.kind).unwrap_or(0);
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    if fx == 66 && fy <= 45 {
        num += 1;
    }
    if fx == 88 && fy >= 66 && fy <= 110 {
        num -= 1;
    }
    if fy >= 198 {
        match fx {
            66 => num -= 1,
            44 => num += 1,
            _ => {}
        }
    } else if fy >= 132 {
        match fx {
            22 => num -= 1,
            44 => num += 1,
            _ => {}
        }
    }
    while let Some(t) = world.tile(num, i) {
        if !(t.active() && t.kind == kind) {
            break;
        }
        i += 1;
    }
    tree_variant(world, num, i)
}

/// The trunk sheet section: `tileFrameX += 176 * (GetTreeBiome(...) + 1)`
/// (`GetTileDrawData` case 5, TileDrawing.cs:4701). Forest (-1) keeps offset
/// 0. Only kind 5 shifts — the variant trunks 583-589/596/616/634 have their
/// own sheets and no biome shift (TileDrawing.cs:4704-4716).
pub fn tree_frame_x_offset(world: &World, x: i32, y: i32, frame_x: i16, frame_y: i16) -> i32 {
    176 * (tree_biome(world, x, y, frame_x, frame_y) + 1)
}

/// `WorldGen.GetCactusType` (WorldGen.cs:48153-48214): walks down the cactus
/// column to the ground and reports which sand family it grows from —
/// (evil, good, crimson) for ebonsand 112 / pearlsand 116 / crimsand 234.
/// `frame_x`/`frame_y` select the probe column for the cactus sprite's side
/// arms. Tiles outside the world behave like empties; the 20-row walk limit
/// and the `InWorld` fluff of 2 are transcribed exactly.
pub fn cactus_type(
    world: &World,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
) -> (bool, bool, bool) {
    let mut evil = false;
    let mut good = false;
    let mut crimson = false;
    // Side arms of the cactus sprite shift the probe column
    // (WorldGen.cs:48159-48170).
    let mut px = x;
    if frame_x == 36 {
        px -= 1;
    }
    if frame_x == 54 {
        px += 1;
    }
    if frame_x == 108 {
        px = if frame_y != 18 { px + 1 } else { px - 1 };
    }
    // `WorldGen.InWorld(x, y, fluff: 2)` (WorldGen.cs:9640-9647).
    let in_world =
        |px: i32, py: i32| px >= 2 && px < world.width - 2 && py >= 2 && py < world.height - 2;
    let mut py = y;
    if !in_world(px, py) {
        return (evil, good, crimson);
    }
    let mut seen_cactus = false;
    // C# reads the start tile after the InWorld check and bails on null
    // (WorldGen.cs:48177-48181); `world.tile` is `None` only out of bounds.
    let mut tile = match world.tile(px, py) {
        Some(t) => *t,
        None => return (evil, good, crimson),
    };
    if tile.kind == 80 && tile.active() {
        seen_cactus = true;
    }
    // The walk continues while the tile is not (active AND solid AND a cactus
    // was seen). `Main.tileSolid[80]` is false, so cactus segments never stop
    // it. The flag update, the increment and the break check keep the C#
    // order — the final check below sees exactly the tile the walk stopped
    // on.
    while !tile.active() || !TILE_SOLID.has(tile.kind) || !seen_cactus {
        if tile.kind == 80 && tile.active() {
            seen_cactus = true;
        }
        py += 1;
        if py > y + 20 || !in_world(px, py) {
            break;
        }
        match world.tile(px, py) {
            Some(t) => tile = *t,
            // C# `tile == null` exits the loop with no classification.
            None => break,
        }
    }
    if tile.active() {
        if tile.kind == 112 {
            evil = true;
        }
        if tile.kind == 116 {
            good = true;
        }
        if tile.kind == 234 {
            crimson = true;
        }
    }
    (evil, good, crimson)
}

/// Dye-plant frame rewrite: `tileFrameX += 238 (good) / +204 (evil) / +272
/// (crimson)` (TileDrawing.cs:5148-5163). Three independent `if`s — the flags
/// are mutually exclusive by construction, the sum is the literal form.
pub fn dye_frame_x_offset(evil: bool, good: bool, crimson: bool) -> i32 {
    204 * evil as i32 + 238 * good as i32 + 272 * crimson as i32
}

/// `DrawSingleTile` cactus shift: `rectangle.Y += 54 (evil) / +108 (good) /
/// +162 (crimson)` (TileDrawing.cs:1150-1166). The switch case is `80:` only —
/// 142/143 are pumps sharing just the `tileTop = 2` arm.
pub fn cactus_source_y_offset(evil: bool, good: bool, crimson: bool) -> i32 {
    54 * evil as i32 + 108 * good as i32 + 162 * crimson as i32
}

/// `DrawSingleTile` cog parity: `(Main.tileFrame[type] + x%2 + y%2 + x%3 +
/// y%3) % 2 * 90` (TileDrawing.cs:1137-1149).
pub fn cog_source_y_offset(x: i32, y: i32, tile_frame: i32) -> i32 {
    (tile_frame + x % 2 + y % 2 + x % 3 + y % 3) % 2 * 90
}

/// `Main.ConvertPaintIdToTileShaderIndex` (`Main.cs:60311-60330`): the paint
/// id → `Main.tileShader` pass index every baked paint render target selects
/// (`TilePaintSystemV2.cs:78`, the wall settings carry
/// `UseWallShaderHacks = true`, `TreePaintSystemData.cs:10-14`; the player
/// display dolls call it with both flags false, `PlayerDrawHelper.cs:55`).
/// Illuminant (31) is pass 0 — drawn UNPAINTED, its glow rides the light
/// path; negative (30) takes pass 43 on WALLS but pass 42 on tiles (the
/// C#'s `&` is non-short-circuit, side-effect-free — same result as `&&`);
/// ids ≥ 28 shift by +12; the grass special-group arm remaps the twelve
/// basic hues 1..12 to 28..39 (the deep paints 13..24 keep their own pass).
/// The passes themselves are compiled HLSL absent from the decompile — the
/// port's `sprite.wgsl::paint_recolor` reconstruction stays the documented
/// deviation (ANALYSIS "Paint and coatings"); this pins the pass SELECTION.
pub fn convert_paint_id_to_tile_shader_index(
    paint_index_on_tile: i32,
    is_used_for_painting_grass: bool,
    use_wall_shader_hacks: bool,
) -> i32 {
    if paint_index_on_tile == 31 {
        return 0;
    }
    if (paint_index_on_tile == 30) & use_wall_shader_hacks {
        return 43;
    }
    if paint_index_on_tile >= 28 {
        return paint_index_on_tile + 12;
    }
    if is_used_for_painting_grass && (1..=12).contains(&paint_index_on_tile) {
        return paint_index_on_tile + 27;
    }
    paint_index_on_tile
}

impl TileDrawData {
    /// Applies the world-probing corrections C# makes for the palm biome row
    /// (323), the dye-plant frame rewrite (227, `tileFrameX == 204`), the
    /// cactus ground shift (80) and the cog parity shift (272). Must run right
    /// after [`draw_data`] — the caller builds the source rectangle from the
    /// resulting overrides and `add_fr_*` fields. `wx` is the live weather
    /// state the 83 herb-maturity probe reads (`WorldGen.
    /// IsAlchemyPlantHarvestable`); pass `WeatherCtx::default()` where the
    /// weather is unavailable (the dry/no-cloud stand-in).
    pub fn apply_world_corrections(
        &mut self,
        world: &World,
        kind: u16,
        x: i32,
        y: i32,
        frame_x: i16,
        frame_y: i16,
        tile_frame: i32,
        wx: &crate::growth::WeatherCtx,
    ) {
        match kind {
            // `case 5`: `tileFrameX += 176 * (GetTreeBiome(x, y, fx, fy) + 1)`
            // — the trunk's biome sheet section (TileDrawing.cs:4696-4703).
            5 => {
                self.frame_x_override =
                    Some((frame_x as i32 + tree_frame_x_offset(world, x, y, frame_x, frame_y)) as i16);
            }
            // `case 323`: `tileFrameY = 22 * GetPalmTreeBiome(x, y)` — a
            // replacement of the stored frame row (TileDrawing.cs:4726).
            323 => {
                self.frame_y_override = Some(palm_frame_y(palm_tree_biome(world, x, y)) as i16);
            }
            // `case 227`: only the `tileFrameX == 204` column is rewritten per
            // `GetCactusType`; every other column keeps the stored frame
            // (TileDrawing.cs:5148-5163).
            227 if frame_x == 204 => {
                let (evil, good, crimson) = cactus_type(world, x, y, frame_x, frame_y);
                self.frame_x_override =
                    Some((frame_x as i32 + dye_frame_x_offset(evil, good, crimson)) as i16);
            }
            // `DrawSingleTile` `case 80`: source-Y shift by the ground sand
            // (TileDrawing.cs:1150-1166). Only kind 80 — 142/143 are pumps.
            // The shift lands on the C#'s local `rectangle` (`:1016`), which
            // only the plain flat arm draws (`DrawBasicTile`'s
            // `normalTileRect`, `:1741`) — the port keeps it off `add_fr_y`
            // (whose consumers rebuild their rects like the C# does) and the
            // renderer folds it into the flat draw's source rect.
            80 => {
                let (evil, good, crimson) = cactus_type(world, x, y, frame_x, frame_y);
                self.src_y_shift += cactus_source_y_offset(evil, good, crimson) as i16;
            }
            // `DrawSingleTile` `case 272`: parity shift; C# adds it to both
            // `addFrY` and the built rectangle, the port's source rectangle is
            // `frameY + add_fr_y`, so one addition lands the same pixels
            // (TileDrawing.cs:1137-1149).
            272 => {
                self.add_fr_y += cog_source_y_offset(x, y, tile_frame) as i16;
            }
            // `DrawSingleTile` `case 83` (TileDrawing.cs:1167-1169): the draw
            // texture is re-picked through `GetTileDrawTexture(tile, x, y)`
            // (:1454-1478), whose `case 83` arm (:1470-1475) swaps
            // `key.TileType` to 84 while `WorldGen.IsAlchemyPlantHarvestable
            // (tile.frameX / 18, tileY)` holds — the mature (blooming) herb
            // sprite. The frame itself is untouched: only the sheet moves.
            83 => {
                if crate::growth::is_alchemy_plant_harvestable(
                    world,
                    frame_x as i32 / 18,
                    y,
                    wx,
                ) {
                    self.sheet_kind_override = Some(84);
                }
            }
            _ => {}
        }
        // The `DrawSingleTile` switch (`TileDrawing.cs:1029-1183`) — C# revises
        // the draw-local `vector`, the source rectangle's height and the final
        // colour per type. Every arm below is ported verbatim; the disco arms
        // (160/692, W4-g80 — the `disco_override` flag, the renderer feeds the
        // `Main.DiscoR/G/B` triple) and the 83 herb-maturity sheet swap
        // (`sheet_kind_override`, the `GetTileDrawTexture` re-pick) landed.
        let block_type = |world: &World, x: i32, y: i32| -> i16 {
            let Some(t) = world.tile(x, y) else {
                return 0;
            };
            if t.half_brick() {
                1
            } else {
                let slope = t.slope() as i16;
                if slope > 0 { slope + 1 } else { 0 }
            }
        };
        match kind {
            // `case 751`/`case 752`: only the (0, 0) frame draws; the sleeping
            // digtoise is nudged (+11, -8), the egg +8 right
            // (`TileDrawing.cs:1031-1045`).
            751 => {
                if frame_x != 0 || frame_y != 0 {
                    self.skip_draw = true;
                } else {
                    self.draw_dx += 11;
                    self.draw_dy -= 8;
                }
            }
            752 => {
                if frame_x != 0 || frame_y != 0 {
                    self.skip_draw = true;
                } else {
                    self.draw_dx += 8;
                }
            }
            // `case 136` (`:1046-1056`): the frame column shifts the sprite.
            136 => match frame_x / 18 {
                1 => self.draw_dx -= 2,
                2 => self.draw_dx += 2,
                _ => {}
            },
            // `case 442` (`:1057-1065`): the third 22-px column sits 2 px right.
            442 if frame_x / 22 == 3 => self.draw_dx += 2,
            // `case 726` — CannonBall (`:1066-1085`): -2 left, then the
            // half-brick/slope arm adds 6 to the side the block leans to and 2
            // down except for the flat halves.
            726 => {
                self.draw_dx -= 2;
                match block_type(world, x, y) {
                    3 => {
                        self.draw_dx -= 6;
                        self.draw_dy += 2;
                    }
                    2 => {
                        self.draw_dx += 6;
                        self.draw_dy += 2;
                    }
                    5 => self.draw_dx -= 6,
                    4 => self.draw_dx += 6,
                    _ => {}
                }
            }
            // `case 51`/`case 697` — cobwebs (`:1086-1089`): half light.
            51 | 697 => {
                self.light_scale = 0.5;
            }
            // `case 160`/`case 692` — RainbowBrick/RainbowMossBlock
            // (`:1090-1100`, W4-g80): the final colour becomes the
            // `Main.DiscoR/G/B` cycle (alpha 255), NOT the light; an
            // actuated cell ghosts that colour through `Tile.actColor`
            // (the `Color` overload, `Tile.cs:272-280` — a **double** 0.4
            // multiply truncated per channel, alpha preserved). The
            // override replaces `GetFinalLight`'s light entirely, so the
            // ×0.4 ghost of `tileLight` must NOT ride on top: the caller
            // passes the RAW light and this arm owns the whole tint.
            // `light_scale`/`src_alpha` are neutral here (no other
            // positional arm touches 160/692).
            160 | 692 => {
                self.disco_override = true;
            }
            // `case 129` — crystal shards (`:1101-1118`): 100/255 alpha, none
            // for the `frameX >= 324` columns (the big shards), and the 2 px
            // nudge away from the shard's cell.
            129 => {
                self.src_alpha = if frame_x >= 324 { 0.0 } else { 100.0 / 255.0 };
                // `finalColor = new Color(255, 255, 255, 100)`; the
                // `frameX >= 324` arm replaces the whole colour with
                // `Color.Transparent` = `new Color(0)` = (0, 0, 0, 0), NOT
                // white with A=0 (A07-0127 / TileDrawing.cs:1101-1108; white
                // + A=0 under premultiplied blending is an additive
                // silhouette).
                self.fixed_rgb =
                    Some(if frame_x >= 324 { [0, 0, 0] } else { [255, 255, 255] });
                let num6 = 2;
                if frame_y < 36 {
                    self.draw_dy += if frame_y == 0 { num6 } else { -num6 };
                } else {
                    self.draw_dx += if frame_y == 36 { num6 } else { -num6 };
                }
            }
            // `case 723`/`case 724` — the kite/critter anchors (`:1119-1136`):
            // the frame column picks the 2 px nudge per side.
            723 | 724 => match frame_x / 18 {
                0 => self.draw_dy += 2,
                1 => self.draw_dy -= 2,
                2 => self.draw_dx -= 2,
                3 => self.draw_dx += 2,
                _ => {}
            },
            // `case 323` — the palm (`:1170-1176`): the frond columns 88..=132
            // `return` (the canopy comes from the tree pass,
            // `TileDrawing.cs:8434-8479`); every other row shifts right by its
            // own `frameY`.
            323 => {
                if (88..=132).contains(&frame_x) {
                    self.skip_draw = true;
                } else {
                    self.draw_dx += frame_y;
                }
            }
            // `case 114` (`:1177-1182`): the source rectangle grows 2 px when
            // the tile is not on its first row.
            114 => {
                if frame_y > 0 {
                    self.height += 2;
                }
            }
            // `TileID.Sets.DoNotAdjustDrawPositionBasedOnTileWidth` — the
            // rainbow boulder hangs from the cell's left edge
            // (`TileDrawing.cs:1018-1021`).
            711 => {
                self.no_width_adjust = true;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: TileDrawData = TileDrawData {
        width: 16,
        height: 16,
        top: 0,
        add_fr_x: 0,
        add_fr_y: 0,
        flip: false,
        frame_x_override: None,
        frame_y_override: None,
        src_y_shift: 0,
        draw_dx: 0,
        draw_dy: 0,
        skip_draw: false,
        light_scale: 1.0,
        src_alpha: 1.0,
        fixed_rgb: None,
        disco_override: false,
        no_width_adjust: false,
        sheet_kind_override: None,
    };

    fn dd(kind: u16, x: i32, y: i32, fx: i16, fy: i16, tile_frame: i32) -> TileDrawData {
        draw_data(kind, x, y, fx, fy, tile_frame, false)
    }

    #[test]
    fn default_block_is_16x16() {
        assert_eq!(TileDrawData::default(), DEFAULT);
        // Generic blocks and the types with no switch case. The global
        // `addFrY = tileFrame * 38` default is the only field that moves with
        // `tile_frame` (TileDrawing.cs:4573).
        for kind in [0, 1, 19, 25, 40, 50, 75, 76, 255, u16::MAX] {
            assert_eq!(draw_data(kind, 0, 0, 0, 0, 0, true), DEFAULT, "kind {kind}");
            assert_eq!(
                draw_data(kind, 7, 9, 90, 18, 0, false),
                DEFAULT,
                "kind {kind}"
            );
            let animated = draw_data(kind, 0, 0, 0, 0, 3, false);
            assert_eq!(
                animated,
                TileDrawData {
                    add_fr_y: 114,
                    ..DEFAULT
                },
                "kind {kind}"
            );
        }
    }

    #[test]
    fn torch_uses_solid_above() {
        let hanging = draw_data(4, 10, 0, 0, 0, 0, true);
        assert_eq!(
            hanging,
            TileDrawData {
                width: 20,
                height: 20,
                top: 4,
                ..DEFAULT
            }
        );
        let standing = draw_data(4, 10, 0, 0, 0, 0, false);
        assert_eq!(
            standing,
            TileDrawData {
                width: 20,
                height: 20,
                top: 0,
                ..DEFAULT
            }
        );
        // Torches do not care about column parity.
        assert_eq!(draw_data(4, 11, 0, 0, 0, 0, true), hanging);
        assert_eq!(draw_data(4, 11, 0, 0, 0, 0, false), standing);
    }

    #[test]
    fn plants_flip_on_even_columns() {
        for kind in [3, 24, 61, 71, 110, 201, 637, 703] {
            let even = dd(kind, 2, 0, 0, 0, 0);
            assert_eq!(
                (even.height, even.top, even.flip),
                (20, 0, true),
                "kind {kind}"
            );
            let odd = dd(kind, 3, 0, 0, 0, 0);
            assert_eq!(
                (odd.height, odd.top, odd.flip),
                (20, 0, false),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn tall_plants_are_raised_and_flipped() {
        for kind in [73, 74, 113] {
            let even = dd(kind, 42, 0, 0, 0, 0);
            assert_eq!(
                (even.width, even.height, even.top, even.flip),
                (16, 32, -12, true),
                "kind {kind}"
            );
            let odd = dd(kind, 43, 0, 0, 0, 0);
            assert_eq!(
                (odd.width, odd.height, odd.top, odd.flip),
                (16, 32, -12, false),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn herbs_are_raised_and_flipped() {
        for kind in [82, 83, 84] {
            let even = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!(
                (even.height, even.top, even.flip),
                (20, -2, true),
                "kind {kind}"
            );
            let odd = dd(kind, 1, 0, 0, 0, 0);
            assert_eq!(
                (odd.height, odd.top, odd.flip),
                (20, -2, false),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn candles_are_20px_high_and_raised() {
        for kind in [33, 49, 174, 372, 646] {
            let data = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!(
                (data.width, data.height, data.top, data.flip),
                (16, 20, -4, false),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn vines_family_is_raised_and_flipped() {
        for kind in [52, 62, 115, 205, 382, 528, 636, 638] {
            let even = dd(kind, 4, 0, 0, 0, 0);
            assert_eq!(
                (even.height, even.top, even.flip),
                (16, -2, true),
                "kind {kind}"
            );
            assert_eq!(dd(kind, 5, 0, 0, 0, 0).flip, false, "kind {kind}");
        }
    }

    #[test]
    fn thorns_beds_and_palms_use_their_extra_size() {
        for kind in [32, 77] {
            assert_eq!(
                (
                    dd(kind, 0, 0, 0, 0, 0).width,
                    dd(kind, 0, 0, 0, 0, 0).height
                ),
                (16, 18),
                "kind {kind}"
            );
        }
        let bed = dd(79, 0, 0, 0, 0, 0);
        assert_eq!(
            (bed.width, bed.height, bed.top, bed.flip),
            (16, 18, 0, false)
        );
    }

    #[test]
    fn cactus_family_and_plantera_bulb_sit_low() {
        for kind in [80, 142, 143] {
            let data = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!(
                (data.width, data.height, data.top, data.flip),
                (16, 16, 2, false),
                "kind {kind}"
            );
        }
        let bulb = dd(238, 0, 0, 0, 0, 0);
        assert_eq!(
            (bulb.width, bulb.height, bulb.top, bulb.add_fr_y),
            (16, 16, 2, 0)
        );
    }

    /// W4-g84: the bulb's animation rows — case 238 replaces the generic
    /// `tileFrame * 38` default with `tileFrame * 36`
    /// (`TileDrawing.cs:5548-5551`), top 2 on every row; the four rows of
    /// the `Main.cs:18989-18996` animator map to sheet Y 0/36/72/108.
    #[test]
    fn w4_g84_plantera_bulb_animation_rows() {
        for row in 0..4 {
            let d = dd(238, 0, 0, 0, 0, row);
            assert_eq!(d.add_fr_y, (row * 36) as i16, "row {row}");
            assert_eq!(d.top, 2);
            assert_eq!((d.width, d.height), (16, 16));
            assert_eq!(d.add_fr_x, 0);
            assert!(!d.flip);
        }
        // The frame columns (style/col grid) pass through untouched.
        let d = dd(238, 4, 0, 90, 18, 2);
        assert_eq!((d.frame_x_override, d.frame_y_override), (None, None));
        assert_eq!(d.add_fr_y, 72);
    }

    #[test]
    fn dye_plants_are_32x38_and_flip() {
        // top -20 except the planted column (tileFrameX == 238 -> -6)
        let even = dd(227, 6, 0, 0, 0, 0);
        assert_eq!(
            (even.width, even.height, even.top, even.flip),
            (32, 38, -20, true)
        );
        assert_eq!(dd(227, 7, 0, 0, 0, 0).flip, false);
        assert_eq!(dd(227, 6, 0, 238, 0, 0).top, -6);
        // the frameX == 204 biome rewrite is a next-phase item
        assert_eq!(dd(227, 6, 0, 204, 0, 0).frame_x_override, None);
    }

    #[test]
    fn test_DW_1_4_conditional_heights() {
        // Tables / Chests / Detonator / Containers2 / Tables2: 18 px only on
        // the `tileFrameY == 18` row (TileDrawing.cs:5028-5037).
        for kind in [14, 21, 411, 467, 469] {
            assert_eq!(dd(kind, 0, 0, 0, 18, 0).height, 18, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 0, 0).height, 16, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 36, 0).height, 16, "kind {kind}");
        }
        // Chairs / toilets: `tileFrameY % 40 == 18` (TileDrawing.cs:5038-5044).
        for kind in [15, 497] {
            assert_eq!(dd(kind, 0, 0, 0, 18, 0).height, 18, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 58, 0).height, 18, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 40, 0).height, 16, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 0, 0).height, 16, "kind {kind}");
        }
        // Sinks / FishingCrate: `tileFrameY % 38 == 18` (TileDrawing.cs:5045-5051).
        for kind in [172, 376] {
            assert_eq!(dd(kind, 0, 0, 0, 56, 0).height, 18, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 18, 0).height, 18, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 38, 0).height, 16, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 0, 0).height, 16, "kind {kind}");
        }
        // Sunflower: `tileFrameY % 74 == 54` (TileDrawing.cs:5052-5057).
        assert_eq!(dd(27, 0, 0, 0, 128, 0).height, 18);
        assert_eq!(dd(27, 0, 0, 0, 54, 0).height, 18);
        assert_eq!(dd(27, 0, 0, 0, 74, 0).height, 16);
        assert_eq!(dd(27, 0, 0, 0, 0, 0).height, 16);
    }

    #[test]
    fn test_DW_1_4_stride_2016() {
        // 79 beds: addFrY -= 2016*n, addFrX += 144*n (TileDrawing.cs:4994-5001)
        let bed0 = dd(79, 0, 0, 0, 0, 0);
        assert_eq!((bed0.height, bed0.add_fr_x, bed0.add_fr_y), (18, 0, 0));
        let bed1 = dd(79, 0, 0, 0, 2016, 0);
        assert_eq!(
            (bed1.height, bed1.add_fr_x, bed1.add_fr_y),
            (18, 144, -2016)
        );
        let bed2 = dd(79, 0, 0, 0, 4032, 0);
        assert_eq!(
            (bed2.height, bed2.add_fr_x, bed2.add_fr_y),
            (18, 288, -4032)
        );
        // 100 candelabras: 144 -> 72 (TileDrawing.cs:4754-4761)
        let cand = dd(100, 0, 0, 0, 2016, 0);
        assert_eq!((cand.top, cand.add_fr_x, cand.add_fr_y), (2, 72, -2016));
        // 90 bathtubs: stride only, height stays 16 (TileDrawing.cs:5002-5008)
        let bath = dd(90, 0, 0, 0, 2016, 0);
        assert_eq!(
            (bath.height, bath.add_fr_x, bath.add_fr_y),
            (16, 144, -2016)
        );
        // 18 work benches: the stride lives in frame X (TileDrawing.cs:5009-5015)
        let bench1 = dd(18, 0, 0, 2016, 0, 0);
        assert_eq!((bench1.add_fr_x, bench1.add_fr_y), (-2016, 20));
        let bench2 = dd(18, 0, 0, 4032, 0, 0);
        assert_eq!((bench2.add_fr_x, bench2.add_fr_y), (-4032, 40));
        assert_eq!(bench2.height, 16);
        // 139 music boxes (TileDrawing.cs:5104-5111)
        let music = dd(139, 0, 0, 0, 2016, 0);
        assert_eq!((music.top, music.add_fr_x, music.add_fr_y), (2, 72, -2016));
        // pile echoes: 1908 / 1890 strides
        let piles1 = dd(649, 0, 0, 1908, 0, 0);
        assert_eq!(
            (piles1.top, piles1.add_fr_x, piles1.add_fr_y),
            (2, -1908, 18)
        );
        let piles2 = dd(648, 0, 0, 1890, 0, 0);
        assert_eq!(
            (piles2.top, piles2.add_fr_x, piles2.add_fr_y),
            (2, -1890, 36)
        );
        let small = dd(185, 0, 0, 1908, 18, 0);
        assert_eq!((small.top, small.add_fr_x, small.add_fr_y), (2, -1908, 18));
        let large = dd(187, 0, 0, 1890, 0, 0);
        assert_eq!((large.top, large.add_fr_x, large.add_fr_y), (2, -1890, 36));
        // 185 only strides on the `tileFrameY == 18` row (TileDrawing.cs:5243-5248)
        let no_stride = dd(185, 0, 0, 1908, 0, 0);
        assert_eq!((no_stride.add_fr_x, no_stride.add_fr_y), (0, 0));
        // 186 is top-2 only (the rest is tileShine2, not ported)
        assert_eq!(dd(186, 0, 0, 972, 0, 0), TileDrawData { top: 2, ..DEFAULT });
    }

    #[test]
    fn test_DW_1_4_banner_parity() {
        // Firefly-in-a-bottle family: chain mod 6 (TileDrawing.cs:5643-5671)
        let expect270 = [18, 90, 0, 72, 90, 0, 18, 36]; // x = 1..=8, tf 0
        for kind in [270, 271, 581] {
            for x in 1..=8i32 {
                let d = dd(kind, x, 0, 0, 0, 0);
                assert_eq!(d.add_fr_x, expect270[(x - 1) as usize], "kind {kind} x {x}");
                assert_eq!(d.add_fr_y, 0, "kind {kind} x {x}");
                assert_eq!(d.flip, x % 2 == 0, "kind {kind} x {x}");
                // the while-chain is periodic in tile_frame mod 6
                let d6 = dd(kind, x, 0, 0, 0, 6);
                assert_eq!(d6.add_fr_x, d.add_fr_x, "kind {kind} x {x} tf 6");
            }
        }
        // Shimmerfly-in-a-bottle: chain mod 5 (TileDrawing.cs:5672-5698)
        let expect660 = [18, 0, 18, 0, 0]; // x = 1..=5
        for x in 1..=5i32 {
            let d = dd(660, x, 0, 0, 0, 0);
            assert_eq!(d.add_fr_x, expect660[(x - 1) as usize], "x {x}");
            assert_eq!(d.add_fr_y, 0);
            assert_eq!(dd(660, x, 0, 0, 0, 5).add_fr_x, d.add_fr_x, "x {x} tf 5");
        }
        // SoulBottles: chain mod 4 (TileDrawing.cs:5699-5712)
        let expect572 = [18, 36, 54, 0]; // x = 1..=4
        for x in 1..=4i32 {
            let d = dd(572, x, 0, 0, 0, 0);
            assert_eq!(d.add_fr_x, expect572[(x - 1) as usize], "x {x}");
            assert_eq!(d.add_fr_y, 0);
            assert_eq!(d.flip, x % 2 == 0, "x {x}");
            assert_eq!(dd(572, x, 0, 0, 0, 4).add_fr_x, d.add_fr_x, "x {x} tf 4");
        }
    }

    #[test]
    fn test_DW_1_4_frame_overrides() {
        // 751: `tileFrameY += (x + y * 2) % 7 * 46` (TileDrawing.cs:4587-4594)
        let a = dd(751, 3, 2, 0, 100, 0);
        assert_eq!(a.frame_y_override, Some(100)); // (3 + 4) % 7 == 0
        assert_eq!((a.width, a.height), (56, 46));
        assert_eq!(dd(751, 5, 2, 0, 100, 0).frame_y_override, Some(192)); // (5+4)%7 == 2
        assert_eq!(dd(751, 6, 3, 0, 0, 0).frame_y_override, Some(230)); // 12 % 7 == 5
        assert_eq!(dd(751, 3, 2, 0, 100, 0).frame_x_override, None);
        // 726: both frames pinned to the sheet origin (TileDrawing.cs:4602-4607)
        let dummy = dd(726, 0, 0, 48, 36, 0);
        assert_eq!(
            (dummy.frame_x_override, dummy.frame_y_override),
            (Some(0), Some(0))
        );
        assert_eq!((dummy.width, dummy.height), (20, 20));
        // 698: frame X remapped through /18*38 (TileDrawing.cs:4634-4641)
        assert_eq!(dd(698, 0, 0, 0, 0, 0).frame_x_override, Some(0));
        assert_eq!(dd(698, 0, 0, 18, 0, 0).frame_x_override, Some(38));
        assert_eq!(dd(698, 0, 0, 36, 0, 0).frame_x_override, Some(76));
        let jar = dd(698, 0, 0, 18, 0, 0);
        assert_eq!((jar.width, jar.height), (36, 44));
        assert_eq!(jar.frame_y_override, None);
        // 617: frames fold into the 54x144 block (TileDrawing.cs:5367-5371)
        let trophy = dd(617, 0, 0, 60, 150, 0);
        assert_eq!(
            (trophy.frame_x_override, trophy.frame_y_override, trophy.top),
            (Some(6), Some(6), 2)
        );
        assert_eq!(dd(617, 0, 0, 18, 144, 0).frame_y_override, Some(0));
        // 733: addFrX 54 below row 54, checked BEFORE the fold
        // (TileDrawing.cs:6092-6100)
        let mon1 = dd(733, 0, 0, 72, 36, 0);
        assert_eq!(
            (
                mon1.add_fr_x,
                mon1.frame_x_override,
                mon1.frame_y_override,
                mon1.top
            ),
            (54, Some(18), Some(36), 2)
        );
        let mon2 = dd(733, 0, 0, 18, 54, 0);
        assert_eq!(
            (
                mon2.add_fr_x,
                mon2.frame_x_override,
                mon2.frame_y_override,
                mon2.top
            ),
            (0, Some(18), Some(0), 2)
        );
    }

    #[test]
    fn test_DW_1_2_campfire_epilogue() {
        // Campfires = {215} (ID/TileID.cs:407); the epilogue overrides the
        // animation row after the switch (TileDrawing.cs:6144-6155).
        let lit = dd(215, 0, 0, 0, 0, 0);
        assert_eq!(
            (lit.width, lit.height, lit.top, lit.add_fr_y),
            (16, 16, 2, 0)
        );
        // frameY >= 36 pins addFrY to the extinguished row, tileFrame or not.
        let off = dd(215, 0, 0, 0, 36, 3);
        assert_eq!((off.top, off.add_fr_y), (2, 252));
        // frameY < 36 animates: addFrY = tileFrame * 36.
        let anim = dd(215, 0, 0, 0, 18, 2);
        assert_eq!((anim.top, anim.add_fr_y), (2, 72));
        // Dirty: 216 is not in the Campfires set and keeps the global default.
        let not_campfire = dd(216, 0, 0, 0, 36, 3);
        assert_eq!((not_campfire.top, not_campfire.add_fr_y), (0, 114));
    }

    #[test]
    fn test_DW_1_4_tile_frame_passthrough() {
        // The animation-row formulas are ported verbatim over `tile_frame`
        // (= Main.tileFrame[kind]); 0 today, live when the animator lands.
        assert_eq!(dd(106, 0, 0, 0, 0, 2).add_fr_y, 108); // * 54
        assert_eq!(dd(106, 0, 0, 0, 0, 5).add_fr_y, 270);
        for kind in [12, 31, 96, 639, 665, 696] {
            // * 36
            assert_eq!(dd(kind, 0, 0, 0, 0, 3).add_fr_y, 108, "kind {kind}");
        }
        let bulb = dd(238, 0, 0, 0, 0, 5); // top 2, * 36
        assert_eq!((bulb.top, bulb.add_fr_y), (2, 180));
        let extr = dd(219, 0, 0, 0, 0, 4); // top 2, * 54
        assert_eq!((extr.top, extr.add_fr_y), (2, 216));
        // Kinds outside the switch keep the global default * 38.
        assert_eq!(dd(1, 0, 0, 0, 0, 3).add_fr_y, 114);
        // W4-g34: 564 shares the 217/218 first-switch arm (tileFrame * 36);
        // the glow-switch reset (TileDrawing.cs:6216-6224) now rides
        // drawdata_cases_a's delta AFTER the rect reads the pre-clear row, so
        // the static table keeps the row here (the old port folded the clear
        // in and the glow rect lost it — d63 batch 4 / d64 R15).
        assert_eq!(dd(564, 0, 0, 0, 0, 3).add_fr_y, 108);
        assert_eq!(dd(564, 0, 0, 0, 0, 3).top, 2);
        assert_eq!(dd(217, 0, 0, 0, 0, 3).add_fr_y, 108);
        assert_eq!(dd(218, 0, 0, 0, 0, 3).add_fr_y, 108);
    }

    #[test]
    fn test_DW_1_1_group_lists_complete() {
        // `case 78`-group: top 2 (TileDrawing.cs:4737-4752)
        for kind in [
            78, 85, 133, 134, 173, 210, 233, 254, 283, 378, 457, 466, 520, 651, 652,
        ] {
            let d = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!(
                (d.width, d.height, d.top, d.flip),
                (16, 16, 2, false),
                "kind {kind}"
            );
        }
        // 18 px group (TileDrawing.cs:4965-4993)
        for kind in [
            16, 17, 26, 32, 69, 72, 77, 124, 137, 138, 352, 462, 487, 488, 574, 575, 576, 577, 578,
            664, 695, 704, 712, 713, 714, 715, 716,
        ] {
            let d = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!((d.width, d.height, d.top), (16, 18, 0), "kind {kind}");
        }
        // Vine family (TileDrawing.cs:5085-5098) - covered in
        // vines_family_is_raised_and_flipped; here just the count parity.
        // `case 28`-group: top 2 (TileDrawing.cs:5349-5366)
        for kind in [
            28, 105, 470, 475, 506, 547, 548, 552, 560, 597, 613, 621, 622, 623, 653, 699,
        ] {
            let d = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!((d.width, d.height, d.top), (16, 16, 2), "kind {kind}");
        }
        // Cage groups: static arms carry only top 2; the live cage rewrite
        // (`Main.*CageFrame`) is `drawdata_furniture::cage_draw_data`
        // (TileDrawing.cs:5737-6017).
        const CAGES: &[u16] = &[
            275, 276, 277, 278, 279, 280, 281, 296, 297, 309, 358, 359, 413, 414, 542, 550, 551,
            553, 554, 558, 559, 599, 600, 601, 602, 603, 604, 605, 606, 607, 608, 609, 610, 611,
            612, 632, 640, 643, 644, 645, 710, 285, 286, 298, 299, 310, 339, 361, 362, 363, 364,
            391, 392, 393, 394, 532, 533, 538, 544, 555, 556, 582, 619, 629, 282, 505, 543, 598,
            568, 569, 570, 288, 289, 290, 291, 292, 293, 294, 295, 360, 580, 620, 521, 522, 523,
            524, 525, 526, 527, 316, 317, 318,
        ];
        assert_eq!(CAGES.len(), 92);
        for kind in CAGES.iter().copied() {
            let d = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!(
                (d.width, d.height, d.top, d.add_fr_y),
                (16, 16, 2, 0),
                "kind {kind}"
            );
        }
        // Dirty: ids of neighbouring arms do not give the other arm's metric.
        assert_eq!(dd(79, 0, 0, 0, 0, 0).top, 0); // beds != 78-group
        assert_eq!(dd(53, 0, 0, 0, 0, 0), DEFAULT); // outside the switch
        assert_eq!(dd(27, 0, 0, 0, 0, 0).top, 0); // sunflower != 28-group
        assert_eq!(dd(269, 0, 0, 0, 0, 0), DEFAULT); // != 270 parity chain
        assert_eq!(
            (dd(753, 0, 0, 0, 0, 0).width, dd(753, 0, 0, 0, 0, 0).top),
            (16, 2)
        );
    }

    #[test]
    fn test_DW_1_1_starred_static_skeletons() {
        // 349 MushroomStatue: top 2 only; the GetTemporaryFrame frame rewrite
        // is a documented deviation (TileDrawing.cs:5423-5433)
        let statue = dd(349, 0, 0, 18, 0, 0);
        assert_eq!((statue.top, statue.width, statue.height), (2, 16, 16));
        assert_eq!(statue.frame_x_override, None);
        // 441/468 FakeContainers: height on frameY == 18; the frameY rewrite
        // is a documented deviation (TileDrawing.cs:5434-5448)
        assert_eq!(dd(441, 0, 0, 0, 18, 0).height, 18);
        assert_eq!(dd(441, 0, 0, 0, 0, 0).height, 16);
        assert_eq!(dd(468, 0, 0, 0, 18, 0).height, 18);
        assert_eq!(dd(468, 0, 0, 0, 0, 0).frame_y_override, None);
        // 593 VolcanoSmall: addFrX -18 on later columns; static addFrY
        // fallback `tileFrame * 18` below 18 else 0 (TileDrawing.cs:5552-5572)
        let v1 = dd(593, 0, 0, 18, 0, 0);
        assert_eq!((v1.add_fr_x, v1.add_fr_y, v1.top), (-18, 0, 2));
        let v2 = dd(593, 0, 0, 0, 0, 2);
        assert_eq!((v2.add_fr_x, v2.add_fr_y, v2.top), (0, 36, 2));
        // 594 VolcanoLarge: same shape with 36 (TileDrawing.cs:5573-5595)
        let v3 = dd(594, 0, 0, 36, 0, 0);
        assert_eq!((v3.add_fr_x, v3.add_fr_y, v3.top), (-36, 0, 2));
        let v4 = dd(594, 0, 0, 0, 0, 2);
        assert_eq!((v4.add_fr_x, v4.add_fr_y, v4.top), (0, 72, 2));
        // 493 GolfCupFlag: top 2 only; the wind animation is a deviation
        // (TileDrawing.cs:5316-5348)
        let flag = dd(493, 0, 0, 0, 0, 0);
        assert_eq!((flag.top, flag.height), (2, 16));
        // 711 RainbowBoulder: 18 wide on later columns, 20 px tall; the glow
        // out-params are TILE-DRAW-2 (TileDrawing.cs:5016-5024)
        let rainbow = dd(711, 0, 0, 18, 0, 0);
        assert_eq!((rainbow.width, rainbow.height), (18, 20));
        let plain = dd(711, 0, 0, 0, 0, 0);
        assert_eq!((plain.width, plain.height), (16, 20));
        // 323 palm: 20x20 static part; the biome frame row lands next phase
        // (TileDrawing.cs:4721-4728)
        let palm = dd(323, 0, 0, 0, 0, 0);
        assert_eq!(
            (palm.width, palm.height, palm.top, palm.frame_y_override),
            (20, 20, 0, None)
        );
    }

    #[test]
    fn test_DW_1_1_static_switch_sweep() {
        let t = |kind: u16, fx: i16, fy: i16| dd(kind, 0, 0, fx, fy, 0);
        // Sizes / tops of the single-kind cases.
        let clock = t(752, 0, 0);
        assert_eq!((clock.width, clock.height, clock.top), (36, 38, 2));
        let hole = t(476, 0, 0);
        assert_eq!((hole.width, hole.height), (20, 18));
        assert_eq!(t(443, 0, 0).top, 2);
        assert_eq!(t(443, 36, 0).top, 2);
        assert_eq!(t(443, 72, 0).top, -2);
        let bamboo = t(571, 0, 0);
        assert_eq!((bamboo.top, bamboo.flip), (2, true));
        assert_eq!(t(136, 0, 0).top, 2);
        assert_eq!(t(136, 18, 0).top, 0);
        let column = t(561, 0, 18);
        assert_eq!((column.top, column.height, column.add_fr_y), (-2, 20, 4));
        assert_eq!(t(561, 0, 54).add_fr_y, 12);
        assert_eq!(t(561, 0, 0).add_fr_y, 0);
        for kind in [330, 331, 332, 333] {
            assert_eq!(t(kind, 0, 0).top, 2, "kind {kind}");
        }
        // 129 crystals: addFrY cleared; the giant-crystal chain
        // (TileDrawing.cs:4687-4695)
        assert_eq!(t(129, 0, 0).add_fr_y, 0);
        assert_eq!(t(129, 324, 0).add_fr_x, 0);
        assert_eq!(t(129, 342, 0).add_fr_x, 0);
        assert_eq!(t(129, 450, 0).add_fr_x, -108);
        // Tree variants: 20x20 (dead in the app, ported for completeness)
        for kind in [583, 596, 616, 634] {
            let d = t(kind, 0, 0);
            assert_eq!((d.width, d.height), (20, 20), "kind {kind}");
        }
        // Top-2 singles.
        for kind in [705, 494, 650, 647, 706, 89, 102, 753, 36] {
            assert_eq!(t(kind, 0, 0).top, 2, "kind {kind}");
            assert_eq!(t(kind, 0, 0).height, 16, "kind {kind}");
        }
        for kind in [132, 135] {
            let d = t(kind, 0, 0);
            assert_eq!((d.top, d.height), (2, 18), "kind {kind}");
        }
        // 388/389 tall gates: seam rows and tops (TileDrawing.cs:5122-5136)
        assert_eq!((t(388, 0, 0).height, t(388, 0, 0).top), (18, -2));
        assert_eq!((t(388, 0, 74).height, t(388, 0, 74).top), (18, 0));
        assert_eq!((t(388, 0, 94).height, t(388, 0, 94).top), (18, -2));
        assert_eq!((t(389, 0, 168).height, t(389, 0, 168).top), (18, 0));
        assert_eq!((t(389, 0, 40).height, t(389, 0, 40).top), (16, 0));
        // 624/700, 656/701, 567, 519
        let abigail = t(624, 0, 0);
        assert_eq!(
            (abigail.width, abigail.height, abigail.top, abigail.flip),
            (20, 16, 2, true)
        );
        let tulip = t(656, 0, 0);
        assert_eq!(
            (tulip.width, tulip.height, tulip.top, tulip.flip),
            (24, 34, -16, true)
        );
        let gnome = t(567, 0, 0);
        assert_eq!(
            (gnome.width, gnome.height, gnome.top, gnome.flip),
            (26, 18, -2, true)
        );
        assert_eq!(t(567, 0, 18).top, 0);
        assert_eq!((t(519, 0, 0).top, t(519, 0, 0).flip), (2, true));
        // 178 / 184
        assert_eq!(t(178, 0, 36).top, 2);
        assert_eq!(t(178, 0, 54).top, 0);
        assert_eq!(t(184, 0, 0).width, 20);
        assert_eq!(t(184, 0, 36).top, 2);
        assert_eq!(t(184, 0, 54).top, -2);
        assert_eq!(t(184, 0, 108).top, -2);
        assert_eq!(t(184, 0, 144).top, 0);
        // 81 coral
        let coral = t(81, 0, 0);
        assert_eq!(
            (coral.width, coral.height, coral.top, coral.flip),
            (24, 26, -8, true)
        );
        // 442 projectile pad variants by frameX / 22 (TileDrawing.cs:5720-5736)
        assert_eq!(
            (t(442, 0, 0).width, t(442, 0, 0).height, t(442, 0, 0).top),
            (20, 20, 0)
        );
        assert_eq!(t(442, 22, 0).top, -4);
        let pad2 = t(442, 44, 0);
        assert_eq!((pad2.width, pad2.top), (24, -2));
        assert_eq!(t(442, 66, 0).top, -2);
        assert_eq!(t(442, 88, 0).top, 0);
        // 428 weighted plate: top 4, never pressed in the port
        assert_eq!(t(428, 0, 0).top, 4);
        // 272 cog: explicit zero even when the animator runs
        assert_eq!(dd(272, 0, 0, 0, 0, 2).add_fr_y, 0);
        // 614 tendrils: animation row lives in addFrX
        let tendril = dd(614, 0, 0, 0, 0, 2);
        assert_eq!(
            (tendril.add_fr_x, tendril.add_fr_y, tendril.top),
            (108, 0, 2)
        );
        // Animation-row groups at tile_frame = 2.
        for kind in [
            326, 327, 328, 329, 345, 351, 421, 422, 458, 459, 708, 379, 739, 748,
        ] {
            assert_eq!(dd(kind, 0, 0, 0, 0, 2).add_fr_y, 180, "kind {kind}");
        }
        for kind in [336, 340, 341, 342, 343, 344] {
            let d = dd(kind, 0, 0, 0, 0, 2);
            assert_eq!((d.add_fr_y, d.top), (180, 2), "kind {kind}");
        }
        for kind in [300, 304, 308, 354, 355, 499] {
            let d = dd(kind, 0, 0, 0, 0, 2);
            assert_eq!((d.add_fr_y, d.top), (108, 2), "kind {kind}");
        }
        for kind in [463, 464] {
            let d = dd(kind, 0, 0, 0, 0, 2);
            assert_eq!((d.add_fr_y, d.top), (144, 2), "kind {kind}");
        }
        let sharp = dd(377, 0, 0, 0, 0, 2);
        assert_eq!((sharp.add_fr_y, sharp.top), (76, 2));
        for kind in [228, 231, 243, 247] {
            let d = dd(kind, 0, 0, 0, 0, 2);
            assert_eq!((d.add_fr_y, d.top), (108, 2), "kind {kind}");
        }
        assert_eq!(dd(592, 0, 0, 0, 0, 2).add_fr_y, 108);
        assert_eq!(dd(454, 0, 0, 0, 0, 2).add_fr_y, 108);
        assert_eq!(dd(390, 0, 0, 0, 0, 2).add_fr_y, 72);
        assert_eq!(dd(235, 0, 0, 0, 0, 2).add_fr_y, 36);
        // 244 / 565: only the first frame column animates
        assert_eq!(dd(244, 0, 0, 0, 0, 2).add_fr_y, 72);
        assert_eq!(dd(244, 0, 0, 54, 0, 2).add_fr_y, 0);
        assert_eq!(dd(565, 0, 0, 0, 0, 2).add_fr_y, 72);
        assert_eq!(dd(565, 0, 0, 36, 0, 2).add_fr_y, 0);
        // 452 / 405 / 455: frameX interplay
        assert_eq!(dd(452, 0, 0, 0, 0, 2).add_fr_y, 108);
        assert_eq!(dd(452, 0, 0, 54, 0, 2).add_fr_y, 0);
        let fireplace = dd(405, 0, 0, 0, 0, 2);
        assert_eq!((fireplace.height, fireplace.add_fr_y), (16, 76));
        assert_eq!(dd(405, 0, 0, 0, 18, 2).height, 18);
        assert_eq!(dd(405, 0, 0, 54, 0, 2).add_fr_y, 0);
        let party = dd(455, 0, 0, 0, 0, 2);
        assert_eq!((party.top, party.add_fr_y), (2, 0));
        // 406 chimney bands (TileDrawing.cs:5459-5478)
        let ch0 = dd(406, 0, 0, 0, 0, 0);
        assert_eq!((ch0.height, ch0.add_fr_y), (16, 0));
        let ch1 = dd(406, 0, 0, 0, 36, 0);
        assert_eq!((ch1.height, ch1.add_fr_y), (18, 0));
        let ch2 = dd(406, 0, 0, 0, 54, 0);
        assert_eq!((ch2.height, ch2.add_fr_y), (16, -54));
        let ch3 = dd(406, 0, 0, 0, 90, 0);
        assert_eq!((ch3.height, ch3.add_fr_y), (18, -54));
        let ch4 = dd(406, 0, 0, 0, 108, 0);
        assert_eq!((ch4.height, ch4.add_fr_y), (16, 228));
        // 410 lunar monolith
        assert_eq!(dd(410, 0, 0, 0, 36, 0).height, 18);
        assert_eq!(dd(410, 0, 0, 0, 0, 0).add_fr_y, 0);
        assert_eq!(dd(410, 0, 0, 0, 56, 2).add_fr_y, 112);
        assert_eq!(dd(410, 0, 0, 0, 36, 2).add_fr_y, 0);
        // 480-group monoliths: row * 54 only from frameY >= 54
        for kind in [480, 509, 657, 720, 721, 725] {
            let d0 = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!((d0.top, d0.add_fr_y), (2, 0), "kind {kind}");
            let d1 = dd(kind, 0, 0, 0, 54, 2);
            assert_eq!((d1.top, d1.add_fr_y), (2, 108), "kind {kind}");
        }
        // 658 shimmer monolith bands (TileDrawing.cs:6072-6091)
        assert_eq!(dd(658, 0, 0, 0, 0, 1).add_fr_y, 54);
        assert_eq!(dd(658, 0, 0, 0, 54, 1).add_fr_y, 540);
        assert_eq!(dd(658, 0, 0, 0, 108, 1).add_fr_y, 1026);
        assert_eq!(dd(658, 0, 0, 0, 162, 1).add_fr_y, 54);
        // 207 water fountain (TileDrawing.cs:6018-6039)
        assert_eq!(dd(207, 0, 0, 0, 36, 0).add_fr_y, 0);
        assert_eq!(dd(207, 5, 0, 0, 72, 0).add_fr_y, 360);
        assert_eq!(dd(207, 6, 0, 0, 72, 0).add_fr_y, 0);
        assert_eq!(dd(207, 7, 0, 18, 72, 0).add_fr_y, 0); // fx%36!=0 shifts x
        assert_eq!(dd(207, 5, 0, 0, 72, 1).add_fr_y, 0); // 1+5 -> >= 6 -> 0
        assert_eq!(dd(207, 4, 0, 0, 72, 1).add_fr_y, 360); // 1+4 == 5
                                                           // 129 at tile_frame 1: (n40 + tf) % 6 walks the variants
        assert_eq!(dd(129, 0, 0, 324, 0, 1).add_fr_x, 18);
        assert_eq!(dd(129, 0, 0, 450, 0, 1).add_fr_x, -90); // (7+1)%6=2 -> 2-7=-5*18=-90
    }

    #[test]
    fn test_DW_1_1_deviation_kinds_stay_default() {
        // §3B kinds without an unconditional static part keep the 16x16
        // default at t=0 (documented deviations; every one cites its C#
        // branch in drawdata.rs). 529/530/485/489/490 moved to static-part
        // arms in Phase 4 — covered by test_DW_4_1_s3b_static_parts.
        for kind in [453, 456, 507, 508, 518, 719, 541, 579] {
            assert_eq!(dd(kind, 3, 7, 90, 144, 0), DEFAULT, "kind {kind}");
        }
        // Kind 5 left this list in S1-F-9 wave A: its static part is 20x20
        // (TileDrawing.cs:4696-4703); the biome shift lands in
        // apply_world_corrections (test_DW_F9_tree_case).
    }

    #[test]
    fn i16_domain_extremes_do_not_panic() {
        // fx/fy at the i16 extremes: arithmetic stays in i32, the final cast
        // wraps exactly like C#'s (short) cast.
        for kind in [
            79, 18, 100, 90, 139, 406, 452, 129, 207, 751, 617, 733, 698, 726, 270, 660, 572, 215,
            442, 658,
        ] {
            let d = dd(kind, 5, 3, 32767, 32767, 3);
            let _ = d;
        }
        // The wrap matches C#'s (short) cast for the additive 751.
        let wrapped = dd(751, 5, 2, 0, 32767, 0);
        assert_eq!(wrapped.frame_y_override, Some((32767i32 + 92) as i16));
        // Extreme strides stay inside i16 (32767 / 2016 == 16).
        let bed = dd(79, 0, 0, 0, 32767, 0);
        assert_eq!(bed.add_fr_y, -32256);
        let bench = dd(18, 0, 0, 32767, 0, 0);
        assert_eq!(bench.add_fr_x, -32256);
        // Zero frames everywhere: plain defaults.
        for kind in [79u16, 100, 90, 18, 139, 649, 648, 185, 187] {
            let d = dd(kind, 0, 0, 0, 0, 0);
            assert_eq!((d.add_fr_x, d.add_fr_y), (0, 0), "kind {kind}");
        }
    }

    // ---- Phase 2: biome helpers and world corrections ----

    use crate::tile::FLAG_ACTIVE;

    /// Places an active tile of `kind` (the `torch.rs` test pattern).
    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        let mut t = crate::tile::Tile::default();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        w.tiles[i] = t;
    }

    #[test]
    fn test_DW_2_1_palm_biome() {
        // `GetPalmTreeVariant` (TileDrawing.cs:3516-3540): the ground under the
        // trunk picks the style — 53 sand → 0, 234 crimsand → 1, 116 pearlsand
        // → 2, 112 ebonsand → 3.
        for (ground, expect) in [(53u16, 0i32), (234, 1), (116, 2), (112, 3)] {
            let mut w = World::new("t".into(), 64, 64);
            for y in 30..34 {
                put(&mut w, 20, y, 323);
            }
            put(&mut w, 20, 34, ground);
            // The walk starts on any trunk cell and stops on the first
            // non-palm tile (TileDrawing.cs:1746-1753).
            assert_eq!(palm_tree_biome(&w, 20, 30), expect, "ground {ground} top");
            assert_eq!(palm_tree_biome(&w, 20, 33), expect, "ground {ground} base");
        }
        // Non-sand ground: variant -1 (the C# frame row would be -22).
        let mut w = World::new("t".into(), 64, 64);
        for y in 30..34 {
            put(&mut w, 20, y, 323);
        }
        put(&mut w, 20, 34, 2);
        assert_eq!(palm_tree_biome(&w, 20, 30), -1);
        // Regular sand far from the beaches: biome 0 (no oasis bonus).
        put(&mut w, 20, 34, 53);
        assert_eq!(palm_tree_biome(&w, 20, 30), 0);
        // An inactive tile stops the walk like a non-palm tile would.
        w.tile_mut(20, 32).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(palm_tree_biome(&w, 20, 30), -1);
    }

    #[test]
    fn test_DW_2_1_palm_oasis_offset() {
        // `WorldGen.IsPalmOasisTree` (WorldGen.cs:27483-27490) adds 4 for the
        // interior band `x >= 380 && x <= width - 380` (`beachDistance = 380`,
        // WorldGen.cs:4058).
        let mut w = World::new("t".into(), 1000, 40);
        for y in 10..14 {
            put(&mut w, 500, y, 323);
        }
        put(&mut w, 500, 14, 53);
        assert_eq!(palm_tree_biome(&w, 500, 10), 4, "oasis center");
        // Exact band edges are inside.
        for x in [380i32, 620i32] {
            for y in 10..14 {
                put(&mut w, x, y, 323);
            }
            put(&mut w, x, 14, 53);
            assert_eq!(palm_tree_biome(&w, x, 10), 4, "x {x}");
        }
        // Left of the band and one past the right edge: no bonus.
        for x in [200i32, 621i32] {
            for y in 10..14 {
                put(&mut w, x, y, 323);
            }
            put(&mut w, x, 14, 53);
            assert_eq!(palm_tree_biome(&w, x, 10), 0, "x {x}");
        }
        // The bonus also applies to the -1 ground variant (faithful C# `num += 4`).
        let mut w2 = World::new("t".into(), 1000, 40);
        for y in 10..14 {
            put(&mut w2, 500, y, 323);
        }
        put(&mut w2, 500, 14, 2);
        assert_eq!(palm_tree_biome(&w2, 500, 10), 3);
    }

    // ---- S1-F-9 wave A: the tree-biome/variant probes (case 5) ----

    #[test]
    fn test_DW_F9_tree_variant_table() {
        // `GetTreeVariant` (TileDrawing.cs:1798-1828): the ground kind picks
        // the variant; the jungle splits on `y > Main.worldSurface`.
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 16.0;
        for (ground, expect) in [
            (23u16, 0i32),
            (661, 0),
            (70, 6),
            (109, 2),
            (492, 2),
            (147, 3),
            (199, 4),
            (662, 4),
            (2, -1), // dirt: forest
            (53, -1),
        ] {
            put(&mut w, 20, 10, ground);
            assert_eq!(tree_variant(&w, 20, 10), expect, "ground {ground}");
        }
        // Jungle: `!((double)y > worldSurface)` → 1, else 5
        // (TileDrawing.cs:1810-1814). The boundary row itself is surface.
        put(&mut w, 20, 16, 60);
        assert_eq!(tree_variant(&w, 20, 16), 1, "y == surface");
        put(&mut w, 20, 15, 60);
        assert_eq!(tree_variant(&w, 20, 15), 1, "above surface");
        put(&mut w, 20, 17, 60);
        assert_eq!(tree_variant(&w, 20, 17), 5, "below surface");
        // Inactive ground → -1 (C# `Main.tile[x, y] == null || !active()` at
        // TileDrawing.cs:1800-1803). Out of world → -1 is a Rust defensive
        // no-panic guard only: C# `Main.tile[x, y]` is a raw array index and
        // throws IndexOutOfRangeException there (see docs/ANALYSIS.md).
        w.tile_mut(20, 17).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(tree_variant(&w, 20, 17), -1);
        assert_eq!(tree_variant(&w, 1000, 10), -1, "safety only: OOB x");
    }

    #[test]
    fn test_DW_F9_tree_biome_probe_reads_type_before_shift() {
        // `int type = Main.tile[num, i].type` runs BEFORE the column shift
        // and regardless of active() (TileDrawing.cs:1755-1796, type read at
        // :1759): an inactive start cell of kind 5 still walks kind-5 cells in
        // the shifted column.
        let mut w = World::new("t".into(), 64, 64);
        let mut t = crate::tile::Tile::default();
        t.kind = 5; // inactive start cell
        let i = w.index(20, 10);
        w.tiles[i] = t;
        for y in 10..13 {
            put(&mut w, 21, y, 5);
        }
        put(&mut w, 21, 13, 147);
        // Marker (66, fy <= 45) shifts to x+1 (TileDrawing.cs:1760-1763).
        assert_eq!(tree_biome(&w, 20, 10, 66, 0), 3);
        assert_eq!(tree_frame_x_offset(&w, 20, 10, 66, 0), 176 * 4);
        // Without the shift the inactive start cell stops the walk at once
        // and classifies itself: inactive → -1 → offset 0.
        assert_eq!(tree_biome(&w, 20, 10, 0, 0), -1);
        assert_eq!(tree_frame_x_offset(&w, 20, 10, 0, 0), 0);
        // The walk stops at the first cell whose kind differs from the
        // START kind — a foreign active tile is the ground
        // (TileDrawing.cs:1792-1794).
        let mut w = World::new("t".into(), 64, 64);
        w.world_surface = 30.0;
        put(&mut w, 20, 10, 5);
        put(&mut w, 20, 11, 60);
        put(&mut w, 20, 12, 5);
        put(&mut w, 20, 13, 23);
        assert_eq!(tree_biome(&w, 20, 10, 0, 0), 1);
    }

    #[test]
    fn test_DW_F9_tree_case() {
        // `case 5` static part: 20x20, no frame rewrite without the world
        // (TileDrawing.cs:4696-4703).
        let d = dd(5, 3, 7, 0, 0, 0);
        assert_eq!((d.width, d.height, d.top), (20, 20, 0));
        assert_eq!(d.frame_x_override, None);
        // The correction adds `176 * (GetTreeBiome + 1)` to the stored frame.
        let mut w = World::new("t".into(), 64, 64);
        for y in 10..14 {
            put(&mut w, 20, y, 5);
        }
        put(&mut w, 20, 14, 109); // hallow → variant 2 → +528
        let mut d = dd(5, 20, 10, 22, 198, 0);
        d.apply_world_corrections(&w, 5, 20, 10, 22, 198, 0, &Default::default());
        assert_eq!(d.frame_x_override, Some(22 + 176 * 3));
        // Forest ground (dirt): variant -1 → the frame is untouched.
        put(&mut w, 20, 14, 2);
        let mut d = dd(5, 20, 10, 22, 198, 0);
        d.apply_world_corrections(&w, 5, 20, 10, 22, 198, 0, &Default::default());
        assert_eq!(d.frame_x_override, Some(22));
        // i16 wrap: C#'s `(short)` cast wraps, the port's `as i16` too.
        put(&mut w, 20, 14, 23); // variant 0 → +176
        let mut d = dd(5, 20, 10, 32700, 0, 0);
        d.apply_world_corrections(&w, 5, 20, 10, 32700, 0, 0, &Default::default());
        assert_eq!(d.frame_x_override, Some(((32700 + 176) as i32) as i16));
        // The variant trunks never shift (TileDrawing.cs:4704-4716).
        for kind in [583u16, 589, 596, 616, 634] {
            let mut d = dd(kind, 20, 10, 22, 198, 0);
            d.apply_world_corrections(&w, kind, 20, 10, 22, 198, 0, &Default::default());
            assert_eq!(d.frame_x_override, None, "kind {kind}");
        }
    }

    #[test]
    fn the_positional_switch_nudges_and_hides_the_sprites() {
        // `DrawSingleTile`'s switch (`TileDrawing.cs:1029-1183`): the per-type
        // `vector` nudges, the early `return` arms and the `finalColor`
        // revisions, all driven off `apply_world_corrections`.
        let w = World::new("t".into(), 60, 40);

        // 751/752 only draw on their (0, 0) frame (`:1031-1045`).
        let mut a = TileDrawData::default();
        a.apply_world_corrections(&w, 751, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!((a.draw_dx, a.draw_dy, a.skip_draw), (11, -8, false));
        let mut b = TileDrawData::default();
        b.apply_world_corrections(&w, 751, 20, 20, 18, 0, 0, &Default::default());
        assert!(b.skip_draw, "751 off the (0,0) frame draws nothing");
        let mut c = TileDrawData::default();
        c.apply_world_corrections(&w, 752, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!((c.draw_dx, c.draw_dy, c.skip_draw), (8, 0, false));
        let mut d = TileDrawData::default();
        d.apply_world_corrections(&w, 752, 20, 20, 0, 18, 0, &Default::default());
        assert!(d.skip_draw, "752 off the (0,0) frame draws nothing");

        // 136 by its frame column (`:1046-1056`).
        for (fx, dx) in [(0i16, 0i16), (18, -2), (36, 2), (54, 0)] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 136, 20, 20, fx, 0, 0, &Default::default());
            assert_eq!(t.draw_dx, dx, "136 frameX {fx}");
            assert_eq!(t.draw_dy, 0);
        }
        // 442's third 22-px column (`:1057-1065`).
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 442, 20, 20, 66, 0, 0, &Default::default());
        assert_eq!(t.draw_dx, 2);
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 442, 20, 20, 44, 0, 0, &Default::default());
        assert_eq!(t.draw_dx, 0);

        // 723/724 anchors (`:1119-1136`).
        for (fx, (dx, dy)) in [
            (0i16, (0i16, 2i16)),
            (18, (0, -2)),
            (36, (-2, 0)),
            (54, (2, 0)),
            (72, (0, 0)),
        ] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 723, 20, 20, fx, 0, 0, &Default::default());
            assert_eq!((t.draw_dx, t.draw_dy), (dx, dy), "723 frameX {fx}");
            let mut u = TileDrawData::default();
            u.apply_world_corrections(&w, 724, 20, 20, fx, 0, 0, &Default::default());
            assert_eq!((u.draw_dx, u.draw_dy), (dx, dy), "724 frameX {fx}");
        }

        // 726 — CannonBall: -2, plus the half-brick/slope ledge +-6 / +2
        // (`:1066-1085`); `Tile.blockType()` is 1 for the half brick and
        // `slope + 1` otherwise (`Tile.cs:202-214`).
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 726, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!((t.draw_dx, t.draw_dy), (-2, 0), "flat");
        let mut half = World::new("t".into(), 60, 40);
        let i = half.index(20, 20);
        half.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&half, 726, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!((t.draw_dx, t.draw_dy), (-2, 0), "half brick keeps the -2");
        // `Tile.blockType()` = `slope + 1` for every slope (`Tile.cs:208-213`),
        // so slopes 1/3 take the +6 arms (blockType 2/4) and slopes 2/4 the -6
        // ones (blockType 3/5).
        for (slope, dx, dy) in [(1u8, 4i16, 2i16), (2, -8, 2), (3, 4, 0), (4, -8, 0)] {
            let mut sl = World::new("t".into(), 60, 40);
            let i = sl.index(20, 20);
            sl.tiles[i].set_slope(slope);
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&sl, 726, 20, 20, 0, 0, 0, &Default::default());
            assert_eq!((t.draw_dx, t.draw_dy), (dx, dy), "slope {slope}");
        }

        // 51/697 draw at half light (`:1086-1089`).
        for kind in [51u16, 697] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, kind, 20, 20, 0, 0, 0, &Default::default());
            assert_eq!(t.light_scale, 0.5, "kind {kind}");
        }
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 0, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!(t.light_scale, 1.0);

        // 129 crystal shards (`:1101-1118`): 100/255 alpha (none for the big
        // `frameX >= 324` columns) and the 2 px nudge away from the shard's
        // own cell.
        for (fx, fy, (dx, dy), alpha) in [
            (0i16, 0i16, (0i16, 2i16), 100.0 / 255.0),
            (0, 18, (0, -2), 100.0 / 255.0),
            (0, 36, (2, 0), 100.0 / 255.0),
            (0, 54, (-2, 0), 100.0 / 255.0),
            (324, 0, (0, 2), 0.0),
        ] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 129, 20, 20, fx, fy, 0, &Default::default());
            assert_eq!((t.draw_dx, t.draw_dy), (dx, dy), "129 ({fx},{fy})");
            assert!((t.src_alpha - alpha).abs() < 1e-6, "129 ({fx},{fy}) alpha");
        }

        // 323 palm (`:1170-1176`): the trunk shifts right by its own `frameY`;
        // the frond columns 88..=132 `return` there (the canopy is drawn by the
        // tree pass) and so are skipped here.
        for fy in [0i16, 22, 44] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 323, 20, 20, 0, fy, 0, &Default::default());
            assert_eq!((t.draw_dx, t.skip_draw), (fy, false), "323 frameY {fy}");
        }
        for fx in [88i16, 110, 132] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 323, 20, 20, fx, 22, 0, &Default::default());
            assert!(t.skip_draw, "323 frameX {fx} must be skipped");
            assert_eq!(t.draw_dx, 0, "323 frameX {fx} leaves the position alone");
        }
        // The bounds are inclusive; column 66/154 is ordinary trunk.
        for fx in [66i16, 154] {
            let mut t = TileDrawData::default();
            t.apply_world_corrections(&w, 323, 20, 20, fx, 22, 0, &Default::default());
            assert!(!t.skip_draw, "323 frameX {fx} draws");
            assert_eq!(t.draw_dx, 22, "323 frameX {fx} shifts");
        }

        // 114 (`:1177-1182`): the source rectangle grows 2 px below row 0.
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 114, 20, 20, 0, 18, 0, &Default::default());
        assert_eq!(t.height, 18);
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 114, 20, 20, 0, 0, 0, &Default::default());
        assert_eq!(t.height, 16);

        // 711 — the rainbow boulder keeps the cell's left edge (`num5 = 0`).
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 711, 20, 20, 0, 0, 0, &Default::default());
        assert!(t.no_width_adjust);
        let mut t = TileDrawData::default();
        t.apply_world_corrections(&w, 0, 20, 20, 0, 0, 0, &Default::default());
        assert!(!t.no_width_adjust);
    }

    /// W4-g80 DOC-SWEEP: `DrawSingleTile` case 83's texture re-pick
    /// (`TileDrawing.cs:1167-1169` → `GetTileDrawTexture` `:1454-1478`): a
    /// harvestable herb draws from the mature sheet 84, the frame untouched;
    /// an unharvestable one keeps its own sheet. The style matrix rides
    /// `WorldGen.IsAlchemyPlantHarvestable` (`WorldGen.cs:66779-66811`).
    #[test]
    fn w4_g80_the_harvestable_herb_swaps_to_the_mature_sheet() {
        let mut w = World::new("t".into(), 60, 40);
        w.world_surface = 30.0;
        let dry = crate::growth::WeatherCtx::default();
        let rainy = crate::growth::WeatherCtx { raining: true, ..dry };
        let cloudy = crate::growth::WeatherCtx { cloud_alpha: 0.1, ..dry };
        // Daybloom (style 0, frameX 0): day → mature, night → own sheet.
        w.day_time = true;
        let mut d = dd(83, 20, 20, 0, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 0, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, Some(84), "daybloom by day blooms");
        w.day_time = false;
        let mut d = dd(83, 20, 20, 0, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 0, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, None, "daybloom by night stays green");
        // Moonglow (style 1, frameX 18): night → mature.
        let mut d = dd(83, 20, 20, 18, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 18, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, Some(84));
        // Deathweed (style 3, frameX 54): night + full moon (phase 0).
        w.moon_phase = 0;
        let mut d = dd(83, 20, 20, 54, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 54, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, Some(84));
        w.moon_phase = 4;
        let mut d = dd(83, 20, 20, 54, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 54, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, None, "no moon, no bloom");
        w.blood_moon = true;
        let mut d = dd(83, 20, 20, 54, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 54, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, Some(84), "the blood moon blooms it");
        w.blood_moon = false;
        // Waterleaf (style 4, frameX 72): rain or any cloud.
        let mut d = dd(83, 20, 20, 72, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 72, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, None);
        let mut d = dd(83, 20, 20, 72, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 72, 0, 0, &rainy);
        assert_eq!(d.sheet_kind_override, Some(84));
        let mut d = dd(83, 20, 20, 72, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 72, 0, 0, &cloudy);
        assert_eq!(d.sheet_kind_override, Some(84));
        // Fireblossom (style 5, frameX 90): time > 40500 and not raining.
        w.time = 40501.0;
        let mut d = dd(83, 20, 20, 90, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 90, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, Some(84));
        w.time = 40500.0;
        let mut d = dd(83, 20, 20, 90, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 90, 0, 0, &dry);
        assert_eq!(d.sheet_kind_override, None, "the > 40500 gate is strict");
        // The swap moves ONLY the sheet: the frame, the 20 px herb metrics
        // and the flip all stay (the static case 82-84 arm owns them).
        w.day_time = true;
        let mut d = dd(83, 20, 20, 0, 0, 0);
        d.apply_world_corrections(&w, 83, 20, 20, 0, 0, 0, &dry);
        assert_eq!(d.frame_x_override, None);
        assert_eq!(d.frame_y_override, None);
        assert_eq!((d.width, d.height, d.top), (16, 20, -2));
        // The neighbours never swap: 82 (the plain herb) and 84 (already
        // mature) have no case-83 arm.
        for kind in [82u16, 84] {
            let mut d = dd(kind, 20, 20, 0, 0, 0);
            d.apply_world_corrections(&w, kind, 20, 20, 0, 0, 0, &dry);
            assert_eq!(d.sheet_kind_override, None, "kind {kind}");
        }
    }

    #[test]
    fn bug19_the_cactus_shift_lands_on_the_flat_draw_rect() {
        // Bug 19: `DrawSingleTile` case 80 (`TileDrawing.cs:1150-1166`) shifts the
        // local `rectangle` (`:1016`). The plain flat arm draws that rect
        // (`DrawBasicTile`'s `normalTileRect`, `:1527-1543`) — Bug 19b: the port had
        // folded it into a "half-brick only" field, so a standard cactus
        // dropped its biome row. The port's `src_y_shift` carries the offset
        // and `add_fr_y` stays clean.
        let mut w = World::new("t".into(), 60, 40);
        // The cactus column: a segment above the ground, the ebonstone sand
        // 112 below it (the walk needs the segment under the probe).
        put(&mut w, 30, 29, 80);
        put(&mut w, 30, 30, 112);
        let mut dd = TileDrawData::default();
        dd.apply_world_corrections(&w, 80, 30, 29, 0, 0, 0, &Default::default());
        assert_eq!(dd.src_y_shift, 54, "evil shifts the flat rect");
        assert_eq!(dd.add_fr_y, 0, "addFrY stays clean");
        // The hallow ground 116 → 108; the crimson 234 → 162.
        let mut w2 = World::new("t".into(), 60, 40);
        put(&mut w2, 30, 29, 80);
        put(&mut w2, 30, 30, 116);
        let mut dd2 = TileDrawData::default();
        dd2.apply_world_corrections(&w2, 80, 30, 29, 0, 0, 0, &Default::default());
        assert_eq!(dd2.src_y_shift, 108);
        assert_eq!(dd2.add_fr_y, 0);
        let mut w3 = World::new("t".into(), 60, 40);
        put(&mut w3, 30, 29, 80);
        put(&mut w3, 30, 30, 234);
        let mut dd3 = TileDrawData::default();
        dd3.apply_world_corrections(&w3, 80, 30, 29, 0, 0, 0, &Default::default());
        assert_eq!(dd3.src_y_shift, 162);
        assert_eq!(dd3.add_fr_y, 0);
        // A normal-sand cactus (53) shifts nothing.
        let mut w4 = World::new("t".into(), 60, 40);
        put(&mut w4, 30, 29, 80);
        put(&mut w4, 30, 30, 53);
        let mut dd4 = TileDrawData::default();
        dd4.apply_world_corrections(&w4, 80, 30, 29, 0, 0, 0, &Default::default());
        assert_eq!(dd4.src_y_shift, 0);
        assert_eq!(dd4.add_fr_y, 0);
    }

    #[test]
    fn test_DW_2_2_cactus_type() {
        // The walk goes through the non-solid cactus (Main.tileSolid[80] is
        // false) to the ground; the sand family sets exactly one flag
        // (WorldGen.cs:48199-48213).
        for (ground, expect) in [
            (53u16, (false, false, false)),
            (112, (true, false, false)),
            (116, (false, true, false)),
            (234, (false, false, true)),
        ] {
            let mut w = World::new("t".into(), 64, 64);
            for y in 30..33 {
                put(&mut w, 30, y, 80);
            }
            put(&mut w, 30, 33, ground);
            assert_eq!(
                cactus_type(&w, 30, 32, 0, 0),
                expect,
                "ground {ground} base"
            );
            assert_eq!(cactus_type(&w, 30, 30, 0, 0), expect, "ground {ground} top");
        }
        // A dye plant (227) probing through the cactus below it: the flag is
        // only set once the walk reaches the cactus segment.
        let mut w = World::new("t".into(), 64, 64);
        put(&mut w, 30, 30, 227);
        put(&mut w, 30, 31, 80);
        put(&mut w, 30, 32, 234);
        assert_eq!(cactus_type(&w, 30, 30, 204, 0), (false, false, true));
    }

    #[test]
    fn test_DW_2_2_cactus_frame_columns() {
        // Side arms shift the probe column (WorldGen.cs:48159-48170):
        // frameX 36 → x-1, 54 → x+1, 108 → x+1 (frameY != 18) / x-1 (18).
        let mut w = World::new("t".into(), 64, 64);
        for x in 0..64 {
            put(&mut w, x, 40, 53);
        }
        put(&mut w, 30, 40, 112); // the only corrupt column
        put(&mut w, 30, 39, 80);
        assert_eq!(cactus_type(&w, 30, 39, 0, 0), (true, false, false));
        assert_eq!(
            cactus_type(&w, 31, 39, 36, 0),
            (true, false, false),
            "36 → x-1"
        );
        assert_eq!(
            cactus_type(&w, 29, 39, 54, 0),
            (true, false, false),
            "54 → x+1"
        );
        assert_eq!(
            cactus_type(&w, 29, 39, 108, 0),
            (true, false, false),
            "108, frameY != 18 → x+1"
        );
        assert_eq!(
            cactus_type(&w, 31, 39, 108, 18),
            (true, false, false),
            "108, frameY == 18 → x-1"
        );
        // Dirty: columns that do not resolve to 30 stay on plain sand.
        assert_eq!(cactus_type(&w, 28, 39, 0, 0), (false, false, false));
        assert_eq!(cactus_type(&w, 32, 39, 54, 0), (false, false, false));
        assert_eq!(cactus_type(&w, 29, 39, 108, 18), (false, false, false));
    }

    #[test]
    fn test_DW_2_2_cactus_walk_limit() {
        // The walk gives up 20 rows below the start (WorldGen.cs:48193).
        let mut w = World::new("t".into(), 64, 80);
        put(&mut w, 30, 10, 80);
        put(&mut w, 30, 30, 112); // exactly y + 20: still reached
        assert_eq!(cactus_type(&w, 30, 10, 0, 0), (true, false, false));
        let mut w2 = World::new("t".into(), 64, 80);
        put(&mut w2, 30, 10, 80);
        put(&mut w2, 30, 31, 112); // y + 21: the walk broke earlier
        assert_eq!(cactus_type(&w2, 30, 10, 0, 0), (false, false, false));
        // Vanilla quirk: the final check runs on the tile where the walk
        // broke, even when no cactus was ever seen — the corrupt sand at
        // y + 20 still reports evil.
        let mut w3 = World::new("t".into(), 64, 80);
        put(&mut w3, 30, 30, 112);
        assert_eq!(cactus_type(&w3, 30, 10, 0, 0), (true, false, false));
    }

    #[test]
    fn test_DW_2_3_wiring_arithmetic() {
        // Palm rows (TileDrawing.cs:4726): frame_y = 22 * biome.
        assert_eq!(palm_frame_y(0), 0);
        assert_eq!(palm_frame_y(1), 22);
        assert_eq!(palm_frame_y(2), 44);
        assert_eq!(palm_frame_y(3), 66);
        // Dye plants (TileDrawing.cs:5137-5165).
        assert_eq!(dye_frame_x_offset(false, true, false), 238);
        assert_eq!(dye_frame_x_offset(true, false, false), 204);
        assert_eq!(dye_frame_x_offset(false, false, true), 272);
        assert_eq!(dye_frame_x_offset(false, false, false), 0);
        // Cactus source-Y (TileDrawing.cs:1150-1166).
        assert_eq!(cactus_source_y_offset(true, false, false), 54);
        assert_eq!(cactus_source_y_offset(false, true, false), 108);
        assert_eq!(cactus_source_y_offset(false, false, true), 162);
        assert_eq!(cactus_source_y_offset(false, false, false), 0);
        // Cog parity (TileDrawing.cs:1137-1148) at t=0:
        // (x%2 + y%2 + x%3 + y%3) % 2 * 90.
        assert_eq!(cog_source_y_offset(0, 0, 0), 0);
        assert_eq!(cog_source_y_offset(1, 1, 0), 0); // 1+1+1+1
        assert_eq!(cog_source_y_offset(2, 2, 0), 0); // 0+0+2+2
        assert_eq!(cog_source_y_offset(3, 0, 0), 90); // 1+0+0+0
        assert_eq!(cog_source_y_offset(0, 3, 0), 90);
        assert_eq!(cog_source_y_offset(5, 0, 0), 90); // 1+0+2+0
                                                      // The animation row participates when the animator runs.
        assert_eq!(cog_source_y_offset(0, 0, 1), 90);
        assert_eq!(cog_source_y_offset(1, 1, 2), 0);
    }

    #[test]
    fn test_DW_2_3_apply_world_corrections() {
        // 323: the stored frame row is replaced by 22 * biome
        // (TileDrawing.cs:4726).
        let mut w = World::new("t".into(), 64, 64);
        for y in 30..34 {
            put(&mut w, 20, y, 323);
        }
        put(&mut w, 20, 34, 112);
        let mut palm = dd(323, 20, 30, 18, 0, 0);
        palm.apply_world_corrections(&w, 323, 20, 30, 18, 0, 0, &Default::default());
        assert_eq!(palm.frame_y_override, Some(66), "ebonsand → row 66");
        assert_eq!(palm.frame_x_override, None);
        // 227 with frameX 204: rewritten by the ground sand (5148-5163).
        let mut w2 = World::new("t".into(), 64, 64);
        put(&mut w2, 30, 30, 227);
        put(&mut w2, 30, 31, 80);
        put(&mut w2, 30, 32, 234);
        let mut dye = dd(227, 30, 30, 204, 0, 0);
        dye.apply_world_corrections(&w2, 227, 30, 30, 204, 0, 0, &Default::default());
        assert_eq!(dye.frame_x_override, Some(204 + 272), "crimson → +272");
        // 227 with frameX != 204: no frame mutation (plan edge case).
        for fx in [0i16, 238] {
            let mut dye = dd(227, 30, 30, fx, 0, 0);
            dye.apply_world_corrections(&w2, 227, 30, 30, fx, 0, 0, &Default::default());
            assert_eq!(dye.frame_x_override, None, "frameX {fx}");
        }
        // 80: source-Y shift on the flat draw's rect (bug 19/19b) — the C#'
        // `rectangle` shift lands on `src_y_shift`, `add_fr_y` stays clean
        // (TileDrawing.cs:1150-1166 / :1016 / :1527-1543).
        let mut w3 = World::new("t".into(), 64, 64);
        put(&mut w3, 30, 30, 80);
        put(&mut w3, 30, 31, 116);
        let mut cac = dd(80, 30, 30, 0, 0, 0);
        cac.apply_world_corrections(&w3, 80, 30, 30, 0, 0, 0, &Default::default());
        assert_eq!(cac.src_y_shift, 108, "pearlsand → +108");
        assert_eq!(cac.add_fr_y, 0, "the flat path stays unshifted");
        assert_eq!(cac.top, 2);
        // Dirty: 142/143 are pumps sharing only the top-2 arm — the
        // `DrawSingleTile` correction is `case 80:` only.
        for kind in [142u16, 143] {
            let mut pump = dd(kind, 30, 30, 0, 0, 0);
            pump.apply_world_corrections(&w3, kind, 30, 30, 0, 0, 0, &Default::default());
            assert_eq!(pump.add_fr_y, 0, "kind {kind}");
            assert_eq!(pump.top, 2, "kind {kind}");
        }
        // 272: the parity shift lands on add_fr_y (the arm cleared it).
        let mut cog = dd(272, 3, 0, 0, 0, 0);
        cog.apply_world_corrections(&w3, 272, 3, 0, 0, 0, 0, &Default::default());
        assert_eq!(cog.add_fr_y, 90);
        // Kinds outside the correction set are untouched.
        let mut sand = dd(53, 30, 30, 0, 0, 0);
        let before = sand;
        sand.apply_world_corrections(&w3, 53, 30, 30, 0, 0, 0, &Default::default());
        assert_eq!(sand, before);
    }

    #[test]
    fn test_DW_2_4_world_boundaries() {
        // `InWorld` fluff of 2 (WorldGen.cs:9640-9647): probes in the 2-tile
        // rim are rejected up front — neutral (false, false, false), no panic.
        let mut w = World::new("t".into(), 64, 64);
        for x in 0..64 {
            put(&mut w, x, 40, 112);
        }
        for x in [0i32, 1, 62, 63] {
            put(&mut w, x, 39, 80);
            assert_eq!(cactus_type(&w, x, 39, 0, 0), (false, false, false), "x {x}");
        }
        // Probes at the world bottom rim (y >= height-2): same neutral exit.
        put(&mut w, 30, 61, 80);
        assert_eq!(cactus_type(&w, 30, 61, 0, 0), (false, false, false));
        put(&mut w, 30, 63, 80);
        assert_eq!(cactus_type(&w, 30, 63, 0, 0), (false, false, false));
        // Deliberate Rust deviation (docs/ANALYSIS.md): the C# `GetPalmTreeBiome`
        // indexes `Main.tile[tileX, i]` with no bounds check and throws
        // IndexOutOfRangeException past the bottom / outside the array, it never
        // returns -1. Rust's `world.tile` None check is a defensive no-panic
        // guard only (safety test, NOT a C# parity contract):
        let mut w2 = World::new("t".into(), 64, 64);
        for y in 60..64 {
            put(&mut w2, 20, y, 323);
        }
        assert_eq!(palm_tree_biome(&w2, 20, 60), -1, "safety only: walk past the bottom");
        // In-world x = 0 / x = W-1 probes: C# parity (trunk at the world edge).
        let mut w3 = World::new("t".into(), 64, 64);
        for y in 60..63 {
            put(&mut w3, 0, y, 323);
        }
        put(&mut w3, 0, 63, 53);
        assert_eq!(palm_tree_biome(&w3, 0, 60), 0, "palm at x = 0");
        let mut w4 = World::new("t".into(), 64, 64);
        for y in 60..63 {
            put(&mut w4, 63, y, 323);
        }
        put(&mut w4, 63, 63, 53);
        assert_eq!(palm_tree_biome(&w4, 63, 60), 0, "palm at x = W-1");
        // Palm walk stopping on the last in-world row (ground at y = H-1).
        let mut w5 = World::new("t".into(), 64, 64);
        for y in 60..63 {
            put(&mut w5, 30, y, 323);
        }
        put(&mut w5, 30, 63, 234);
        assert_eq!(palm_tree_biome(&w5, 30, 60), 1, "crimsand at the last row");
    }

    #[test]
    fn test_DW_2_4_cactus_no_ground() {
        // No solid tile within 20 rows: (false, false, false) → no shift.
        let mut w = World::new("t".into(), 64, 80);
        put(&mut w, 30, 10, 80);
        assert_eq!(cactus_type(&w, 30, 10, 0, 0), (false, false, false));
        // An entirely empty column too (the walk runs out of rows).
        assert_eq!(cactus_type(&w, 40, 10, 0, 0), (false, false, false));
        // Only inactive (actuated-off style) tiles below: same.
        let i = w.index(50, 30);
        w.tiles[i].kind = 112;
        assert_eq!(cactus_type(&w, 50, 10, 0, 0), (false, false, false));
    }

    #[test]
    fn corrections_i16_extremes_do_not_panic() {
        // Frame extremes flow through the corrections in the i32 domain.
        let mut w = World::new("t".into(), 64, 64);
        put(&mut w, 30, 39, 80);
        put(&mut w, 30, 40, 53);
        for fx in [0i16, 36, 54, 108, 204, 32767, -32768] {
            let mut cac = dd(80, 30, 39, fx, 32767, 0);
            cac.apply_world_corrections(&w, 80, 30, 39, fx, 32767, 0, &Default::default());
            let mut dye = dd(227, 30, 39, fx, 32767, 0);
            dye.apply_world_corrections(&w, 227, 30, 39, fx, 32767, 0, &Default::default());
        }
        // A palm trunk over corrupt sand: the biome row stays inside i16.
        for y in 20..24 {
            put(&mut w, 40, y, 323);
        }
        put(&mut w, 40, 24, 112);
        let mut palm = dd(323, 40, 20, 32767, 32767, 0);
        palm.apply_world_corrections(&w, 323, 40, 20, 32767, 32767, 0, &Default::default());
        assert_eq!(palm.frame_y_override, Some(66));
        // Defensive no-panic guard (docs/ANALYSIS.md), NOT C# parity: an
        // out-of-world probe column yields -1 → row -22. C# `GetPalmTreeBiome`
        // indexes `Main.tile[9999, ...]` directly and throws
        // IndexOutOfRangeException instead.
        let mut palm2 = dd(323, 9999, 20, 0, 0, 0);
        palm2.apply_world_corrections(&w, 323, 9999, 20, 0, 0, 0, &Default::default());
        assert_eq!(palm2.frame_y_override, Some(-22), "safety only: OOB x");
    }

    // ---- Phase 4: static parts of the §3B cases and doc fixes ----

    #[test]
    fn test_DW_4_1_s3b_static_parts() {
        // Static sub-stage only: these assertions cover the fields `draw_data`
        // itself owns. The C# GetTileDrawData result ALSO applies the
        // world/engine rewrites below; the composed result is tested against
        // the slice A/B pipeline (drawdata_cases_a::apply_cases_a /
        // drawdata_cases_b::case_draw_data), not here.
        // 529 SeaOats: 32 px tall, raised 14 px, flip on even columns
        // (TileDrawing.cs:4900-4934; metrics at 4927-4932). The addFrY
        // rewrite `+= 34 * num39 - tileFrameY` (4926) lives in
        // drawdata_cases_a::sea_oats_add_fr_y.
        let even = dd(529, 4, 7, 0, 0, 0);
        assert_eq!(
            (even.width, even.height, even.top, even.flip),
            (16, 32, -14, true)
        );
        assert_eq!(dd(529, 5, 7, 0, 0, 0).flip, false);
        // Static part: the global default row passes through, overrides stay
        // unset; the beach/biome addFrY is slice A's sea_oats_add_fr_y delta.
        assert_eq!(dd(529, 4, 7, 90, 144, 0).add_fr_y, 0);
        assert_eq!(dd(529, 4, 7, 0, 0, 2).add_fr_y, 76);
        let oats = dd(529, 4, 7, 90, 144, 0);
        assert_eq!((oats.frame_x_override, oats.frame_y_override), (None, None));
        // 530 OasisPlants: top 2 (TileDrawing.cs:4762-4781); the
        // `addFrY += 36 * num53` rewrite (4778) lives in
        // drawdata_cases_a::oasis_plants_add_fr_y, the default row passes
        // through the static stage here.
        let oasis = dd(530, 3, 7, 18, 36, 0);
        assert_eq!(oasis, TileDrawData { top: 2, ..DEFAULT });
        assert_eq!(dd(530, 0, 0, 0, 0, 2).add_fr_y, 76);
        assert_eq!(dd(530, 4, 7, 0, 0, 0).flip, false);
        // 485 AntlionLarva / 489 PinWheel: top 2 only in the static stage; the
        // tileFrameCounter / wind rewrites (TileDrawing.cs:4785-4796 /
        // 4797-4811) live in drawdata_cases_b::case_draw_data's 485 and 489
        // arms.
        for kind in [485u16, 489] {
            let d = dd(kind, 3, 7, 18, 36, 0);
            assert_eq!(d, TileDrawData { top: 2, ..DEFAULT }, "kind {kind}");
            assert_eq!(dd(kind, 0, 0, 0, 0, 2).add_fr_y, 76, "kind {kind}");
        }
        // 490 WeatherVane: top 2 and the static `addFrY = 0`; C# unconditionally
        // overwrites `addFrY = num20 * 36` (TileDrawing.cs:4818/4889), and the
        // live bob/in-wind rows are drawdata_cases_b's 490 arm (4812-4891).
        let vane = dd(490, 3, 7, 18, 36, 2);
        assert_eq!(vane, TileDrawData { top: 2, add_fr_y: 0, ..DEFAULT });
    }

    #[test]
    fn test_DW_4_2_solid_above_scope() {
        // The doc on `draw_data` must describe the caller's actual predicate
        // (W4-g34: the full WorldGen.SolidTile, fed from
        // drawdata_cases_a::solid_tile), naming the solid/solid-top sets and
        // the active flag.
        let src = include_str!("drawdata.rs");
        let doc = &src
            [src.find("/// `kind` is `Tile.type`").unwrap()..src.find("pub fn draw_data").unwrap()];
        assert!(doc.contains("active"), "doc must state the active flag");
        assert!(doc.contains("TILE_SOLID"), "doc must state the solid set");
        assert!(
            doc.contains("TILE_SOLID_TOP"),
            "doc must state the solid-top exclusion"
        );
        assert!(
            doc.contains("WorldGen.SolidTile"),
            "doc must name the full C# predicate (W4-g34 deviation fix)"
        );
        // And the parameter is consumed only by the torch arm: flipping
        // solid_above changes nothing anywhere else
        // (TileDrawing.cs:4729-4736).
        for kind in 0..=u16::MAX {
            let plain = draw_data(kind, 3, 7, 90, 144, 0, false);
            let under = draw_data(kind, 3, 7, 90, 144, 0, true);
            if kind == 4 {
                assert_eq!(under.top, 4, "torch under a solid tile");
                assert_eq!(plain.top, 0, "torch with air above");
            } else {
                assert_eq!(plain, under, "kind {kind}");
            }
        }
    }

    #[test]
    fn test_DW_4_3_direct_asserts() {
        // Saplings / GemSaplings / vanity saplings: 18 px tall, flip on even
        // columns (TileDrawing.cs:4949-4964).
        for kind in [20u16, 590, 595, 615] {
            let even = dd(kind, 6, 0, 0, 0, 0);
            assert_eq!(
                (even.width, even.height, even.top, even.flip),
                (16, 18, 0, true),
                "kind {kind}"
            );
            let odd = dd(kind, 7, 0, 0, 0, 0);
            assert_eq!((odd.width, odd.height, odd.flip), (16, 18, false));
        }
        // BeachPiles: 20x20, raised 2 px, flip on even columns
        // (TileDrawing.cs:5073-5081).
        let piles = dd(324, 8, 0, 0, 0, 0);
        assert_eq!(
            (piles.width, piles.height, piles.top, piles.flip),
            (20, 20, -2, true)
        );
        assert_eq!(dd(324, 9, 0, 0, 0, 0).flip, false);
        // TNTBarrel: top 2 (TileDrawing.cs:5025-5027).
        let barrel = dd(654, 0, 0, 0, 0, 0);
        assert_eq!(barrel, TileDrawData { top: 2, ..DEFAULT });
        // Dirty: neighbouring ids keep their own arms or the default — none
        // pick up the tested metrics.
        assert_eq!(dd(19, 6, 0, 0, 0, 0), DEFAULT); // platforms: no case
        let chest = dd(21, 6, 0, 0, 0, 0); // 14-group: no flip, 18 only on fy == 18
        assert_eq!((chest.height, chest.flip), (16, false));
        assert_eq!(dd(21, 6, 0, 0, 18, 0).height, 18);
        assert_eq!(dd(484, 0, 0, 0, 0, 0), DEFAULT); // RollingCactus: no case
        assert_eq!(dd(486, 0, 0, 0, 0, 0), DEFAULT); // DrumSet: no case
        assert_eq!(dd(487, 0, 0, 0, 0, 0).height, 18); // 18 px group
        assert_eq!(dd(488, 0, 0, 0, 0, 0).top, 0); // 18 px group, not top 2
        let vault = dd(491, 0, 0, 0, 0, 0); // VoidVault, not the 490 arm
        assert_eq!((vault.top, vault.add_fr_x), (2, 54));
        assert_eq!(dd(528, 0, 0, 0, 0, 0).top, -2); // vine, not 529
        assert_eq!(dd(531, 0, 0, 0, 0, 0), DEFAULT); // no case
        assert_eq!(
            (dd(589, 0, 0, 0, 0, 0).width, dd(589, 0, 0, 0, 0, 0).height),
            (20, 20) // tree variant, not the 590 sapling
        );
        assert_eq!(dd(591, 0, 0, 0, 0, 0), DEFAULT); // no case
        assert_eq!(dd(594, 0, 0, 0, 0, 0).top, 2); // VolcanoLarge, not 595
        assert_eq!(
            (dd(596, 0, 0, 0, 0, 0).width, dd(596, 0, 0, 0, 0, 0).height),
            (20, 20) // tree variant, not the 615 sapling
        );
        let tendril = dd(614, 0, 0, 0, 0, 0); // not the 615 sapling
        assert_eq!((tendril.top, tendril.height), (2, 16));
        assert_eq!(
            (dd(616, 0, 0, 0, 0, 0).width, dd(616, 0, 0, 0, 0, 0).height),
            (20, 20) // tree variant, not the 615 sapling
        );
        let palm = dd(323, 8, 0, 0, 0, 0); // not the 324 arm: top 0, no flip
        assert_eq!(
            (palm.width, palm.height, palm.top, palm.flip),
            (20, 20, 0, false)
        );
        assert_eq!(dd(325, 0, 0, 0, 0, 0), DEFAULT); // no case
        assert_eq!(dd(655, 0, 0, 0, 0, 0), DEFAULT); // no case, not the 654 arm
    }

    #[test]
    fn w4_g79_the_paint_shader_pass_selection_is_verbatim() {
        // `Main.cs:60311-60330`, tile flags (false, false) — the
        // `PlayerDrawHelper.cs:55` call shape.
        let tile = |p| convert_paint_id_to_tile_shader_index(p, false, false);
        // Illuminant 31 is pass 0 regardless of the flags (`:60313-60316`).
        assert_eq!(tile(31), 0);
        assert_eq!(convert_paint_id_to_tile_shader_index(31, true, true), 0);
        // Negative 30: pass 42 on tiles (`>= 28` arm), pass 43 on walls
        // (`:60317-60320`).
        assert_eq!(tile(30), 42);
        assert_eq!(convert_paint_id_to_tile_shader_index(30, false, true), 43);
        assert_eq!(convert_paint_id_to_tile_shader_index(30, true, true), 43);
        // Brown 28 / shadow 29 shift by +12 (`:60321-60324`).
        assert_eq!(tile(28), 40);
        assert_eq!(tile(29), 41);
        assert_eq!(convert_paint_id_to_tile_shader_index(29, true, true), 41);
        // The basic + deep hues keep their own ids without the grass flag.
        for p in 0..=27 {
            assert_eq!(tile(p), p, "tile pass {p}");
        }
        // The grass arm remaps ONLY 1..12 (`:60325-60328`) — deep 13..24
        // keep their ids, 0/25..27 stay.
        let grass = |p| convert_paint_id_to_tile_shader_index(p, true, false);
        for p in 1..=12 {
            assert_eq!(grass(p), p + 27, "grass pass {p}");
        }
        for p in [0, 13, 20, 24, 25, 26, 27] {
            assert_eq!(grass(p), p, "grass keeps {p}");
        }
        // The wall settings (`TreePaintSystemData.cs:220-224`) never use
        // special groups: every non-30/31 id passes through the same ladder.
        let wall = |p| convert_paint_id_to_tile_shader_index(p, false, true);
        for p in 0..=29 {
            assert_eq!(wall(p), tile(p), "wall pass {p}");
        }
    }

    // ---- W4-g80: the actuated draw lane — the disco arm + actColor ----

    /// W4-g80 census witness 1 — `Tile.actColor`'s `Color` overload
    /// (`Tile.cs:272-280`): the double 0.4 multiply truncates per channel
    /// and preserves alpha. 255 → 102 (NOT 101: 0.4*255 = 102.0 exact in
    /// f64), 100 → 40, 1 → 0 (0.4 truncates to 0), 3 → 1 (1.2 → 1).
    #[test]
    fn w4_g80_act_color_bytes_truncates_the_double_multiply() {
        assert_eq!(act_color_bytes([255, 255, 255, 255]), [102, 102, 102, 255]);
        assert_eq!(act_color_bytes([100, 50, 25, 77]), [40, 20, 10, 77]);
        assert_eq!(act_color_bytes([1, 2, 3, 0]), [0, 0, 1, 0]);
        // An ACTIVE tile passes through untouched (the `!inActive()` early
        // return, `:274-277`) — the caller gates; the fn itself always
        // ghosts, matching the overload's body past the guard.
        assert_eq!(act_color_bytes([0, 0, 0, 255]), [0, 0, 0, 255]);
    }

    /// W4-g80 census witness 2 — the positional-switch disco arm
    /// (`TileDrawing.cs:1078-1088`) marks EXACTLY the 160/692 pair
    /// (RainbowBrick/RainbowMossBlock); the cobweb 51/697 arm keeps its
    /// `light_scale = 0.5` and no disco flag; nothing else moves.
    #[test]
    fn w4_g80_the_disco_arm_marks_exactly_160_and_692() {
        let w = World::new("g80".into(), 40, 40);
        for kind in [160u16, 692] {
            let mut d = draw_data(kind, 3, 4, 0, 0, 0, true);
            d.apply_world_corrections(&w, kind, 3, 4, 0, 0, 0, &Default::default());
            assert!(d.disco_override, "kind {kind}");
            // No other field moves: the arm only replaces finalColor.
            assert_eq!(
                d,
                TileDrawData { disco_override: true, ..Default::default() },
                "kind {kind} keeps the default shape"
            );
        }
        for kind in [0u16, 1, 51, 697, 129, 159, 161, 627, 628, 691, 693] {
            let mut d = draw_data(kind, 3, 4, 0, 0, 0, true);
            d.apply_world_corrections(&w, kind, 3, 4, 0, 0, 0, &Default::default());
            assert!(!d.disco_override, "kind {kind} must not disco");
        }
        // The cobweb pair keeps its half-light arm, no disco flag.
        for kind in [51u16, 697] {
            let mut d = draw_data(kind, 3, 4, 0, 0, 0, true);
            d.apply_world_corrections(&w, kind, 3, 4, 0, 0, 0, &Default::default());
            assert_eq!(d.light_scale, 0.5);
        }
    }

    /// A07-0127 (`TileDrawing.cs:1101-1108`): tile 129 (crystal shards).
    /// `frameX < 324` draws `new Color(255, 255, 255, 100)`; `frameX >= 324`
    /// replaces the whole colour with `Color.Transparent` = `new Color(0)`
    /// = (0, 0, 0, 0) — the RGB must be black too, not white with A=0
    /// (premultiplied blending turns white+A0 into an additive silhouette).
    #[test]
    fn a07_0127_case_129_transparent_is_black_not_white() {
        let w = World::new("a07-0127".into(), 60, 40);
        for (fx, rgb, alpha) in [
            (0i16, [255u8, 255, 255], 100.0 / 255.0),
            (306, [255, 255, 255], 100.0 / 255.0),
            (324, [0, 0, 0], 0.0),
            (342, [0, 0, 0], 0.0),
            (450, [0, 0, 0], 0.0),
        ] {
            let mut d = TileDrawData::default();
            d.apply_world_corrections(&w, 129, 20, 20, fx, 18, 0, &Default::default());
            assert_eq!(d.fixed_rgb, Some(rgb), "129 frameX {fx} final RGB");
            assert!((d.src_alpha - alpha).abs() < 1e-6, "129 frameX {fx} alpha");
        }
    }
}
