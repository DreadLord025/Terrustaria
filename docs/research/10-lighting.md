# 10 — Lighting

> Wave 1 · researched 2026-11-12 · sources: decompiled + crates + ROADMAP/ANALYSIS/PORT_MAP

## Scope

Lighting is the per-tile light simulation and its consumption by the tile renderer.

C#: `decompiled/Terraria/Lighting.cs` (586 lines — the *mode selector*, owns
`Lighting.Mode`, `AddLight`, `GetColor*`, `Get*Slice`, `GetCornerColors`),
`decompiled/Terraria/Graphics/Light/LightingEngine.cs` (281 — the new RGB engine, `ProcessArea`
split into 4 rotating engine states), `Graphics/Light/LightMap.cs` (267 — buffer layout + the
directional blur + per-medium decay), `Graphics/Light/TileLightScanner.cs` (3318 — the per-tile
seed light: `ApplyTileLight` is ~2800 lines of per-type dispatch), `Graphics/Light/LegacyLighting.cs`
(1442 — the White/Retro/Trippy legacy engine), `Graphics/Light/ILightingEngine.cs`, `LightMode.cs`,
`LightMaskMode.cs`. Config load/write of the mode lives in `Main.cs:4398-4403` (read) /
`Main.cs:4133` (write).

Rust: `crates/tr-core/src/lighting/` — `mod.rs` (842: `LightEngine` trait ≈ `ILightingEngine`,
`LightMap`, seeding, slice/corner helpers, cache), `params.rs` (312: `LightMode`, `LightStyle`,
`LightParams`), `blur.rs` (209: the two blur passes + `Mask` medium decay); `crates/tr-core/src/
tile_light/` — `mod.rs` (310: wall/surface/hell seeds, `light_blocked`), `scanner.rs` (1255:
`apply_tile_light` dispatch), `palette.rs` (327: `FastRandom`, torch/paint colour tables).
Renderer consumption: `crates/tr-app/src/render/tiles.rs` (1769: `push_lit`, `push_sliced`,
quality thresholds, light stats).

## Key entities

- `Terraria::Lighting.Mode` setter (`Lighting.cs:29-61`) — the mode selector: `Color` → `NewEngine`
  (and `LegacyEngine.Mode = 0`, `OffScreenTiles = 35`); `White`/`Retro`/`Trippy` → `LegacyEngine`
  with `Mode = 1/2/3`. Also `Lighting.cs:63-87` (`NotRetro`, `UsingNewLighting`,
  `UpdateEveryFrame`), `:89-98` `Initialize`, `:100-107` `LightTiles`, `:109-116`
  `UpdateGlobalBrightness` (1.2 default, 1.0 when `blind`), `:124-133` `GetSubLight`,
  `:165-173` `NextLightMode` (wraps to `White`).
- `Terraria.Graphics.Light.LightingEngine` (`LightingEngine.cs:76-108`) — 4-phase rotation
  (`MinimapUpdate` → `ExportMetrics` → `Scan` → `Blur`, `:110-113`), `AREA_PADDING = 28` (`:29`),
  `NON_VISIBLE_PADDING = 18` (`:31`), `ProcessScan` `area.Inflate(28,28)` + scanner `ExportTo`
  (`:115-126`), `UpdateLightDecay` (`:141-206`), `ApplyPerFrameLights` (`:208-235`, one-frame
  swap of the `AddLight` list), `ExportToMiniMap` byte = `max(r,g,b)*255` (`:246-270`).
- `Terraria.Graphics.Light.LightMap` (`LightMap.cs`) — `_colors: Vector3[]` + `_mask:
  LightMaskMode[]`, `IndexOf(x,y) = x*Height + y` (`:252-255`, **column-major**), `Blur()` =
  two `BlurPass` + `_random.NextSeed()` (`:86-91`), `BlurPass` = 4 line sweeps per axis
  (`:93-111`), `BlurLine` carries the per-channel max with the `0.0185` cutoff and a mask switch
  (`:113-250`); the `Water` mask multiplies by `_random.WithModifier((ulong)i).Next(98,100)/100f`
  (`:219`).
- `Terraria.Graphics.Light.TileLightScanner` — `ExportTo` (`:17-41`), `GetTileLight`
  (`:87-106`: surface light if `y <= Main.worldSurface`, else hell light if
  `y > Main.UnderworldLayer`, then wall, then active-tile, then liquid), `ApplyWallLight`
  (`:164-337`), `ApplyTileLight` (`:339-3129`), `ApplySurfaceLight` (`:3131-3238`),
  `ApplyHellLight` (`:3240-3317`), `LightIsBlocked` (`:151-162`), `GetTileMask` (`:66-85`).
- `Terraria.Graphics.Light.LegacyLighting` (`LegacyLighting.cs`) — `Mode` (`:202`),
  `UpdateLightToSkyColor` sun/moon seeding to `Main.worldSurface` (`:435-471`), `DoColors`
  (`:851`) with the four mode swipes `doColors_Mode0..3_Swipe` (`:1087/1192/1273/1331`),
  `negLight = 0.91`, `negLight2 = 0.56` (`:868-869`).
- `Terraria::Lighting.GetColor9Slice` (both overloads `:244-272` Color, `:274-285` Vector3),
  `GetColor4Slice` (`:366`, `:530-586`), `GetCornerColors` (`:287-365`), `GetColor`/`GetColorClamped`.
- Rust: `tr_core::lighting::LightEngine` (`lighting/mod.rs:48-62`), `LightMap`
  (`:79-425`: `get` `:131`, `slice9` `:150`, `corner4` `:171`, `quad4` `:199`,
  `compute_into` `:252`, `compute_into_with_lights` `:270`, `compute_into_impl` `:300-424`),
  `DynamicLight` (`:432`), `seed` (`:469-501`), `liquid_light` (`:507-540`);
  `lighting::params::{LightMode, LightStyle, LightParams, GLOBAL_BRIGHTNESS}` (`params.rs:12-260`);
  `blur::{blur, blur_line_v, blur_line_h, surface_cutoff, mask_of}` (`blur.rs:42-209`);
  `tile_light::{apply_wall_light, apply_surface_light, apply_hell_light, light_blocked,
  wall_is_light}` (`tile_light/mod.rs:28-276`), `tile_light::scanner::apply_tile_light`
  (`scanner.rs:36`), `tile_light::palette::FastRandom` (`palette.rs:19-100`).
- Renderer: `render/tiles.rs::push_lit` (`:1219-1332`), `push_sliced` (`:1340-1391`),
  quality thresholds `HIGH_LIGHT = 142/255` / `MEDIUM_LIGHT = 26/255` (`:363-366`),
  `waterfall_lights` previous-frame `AddLight` list (`:51-55`, `:320-334`).

## Dependencies

- Calls into: `tiledata` sets (`TILE_BLOCK_LIGHT`, `TILE_NO_SUN_LIGHT`, `WALL_LIGHT`,
  `SET_CRACKED_BRICKS`, `SET_ALLOW_LIGHT_IN_WATER`, `WALL_COUNT`), `tile_light::FastRandom`,
  `world::{column_surface, world_surface, world.height, wall_paint, invisible_block/wall}`,
  `rayon` (parallel seeding + horizontal sweeps), `LightParams` (the `Main` snapshot).
- Called by: `tr-app/render/tiles.rs` (`build_world_range`: light compute → `push_lit` /
  `push_sliced` / `push_lit_wall`), `menu` debug overlay (`env::light_at`, `light_ms`,
  `lit_tiles` stats), `tr-core::waterfall` (`DynamicLight` feed).
- Shared data structures: `LightParams`/`LightStyle` (params), `LightKey` (bit-exact cache
  identity), `DynamicLight` (≈ `Lighting.AddLight` seeds), `InvisibleBits` (Echo bits from
  `world.extras`), `LightMap` (≈ `LightMap` + `LightingEngine._activeLightMap`).

## Port status

| C# subsystem | Status | Rust location | Evidence / notes |
| --- | --- | --- | --- |
| Mode selector (Classic/RGB/White/Color) | PORTED | `lighting/params.rs::LightMode` + `LightStyle` (`:12-112`) | 4 modes with labels + `next()` ≈ `Lighting.Mode` setter (`Lighting.cs:29-61`) and `NextLightMode` (`:165-173`). Settings load (`Main.cs:4398-4403`) maps to `settings.rs`/`menu` (11 hits). |
| Legacy engine (White/Retro/Trippy) | PORTED (waves A + E-19b shots + E-19c minimap + E-19d WoF gross) | \lighting/legacy.rs::LegacyLighting\ + the \pp/frame/draw.rs\ driver | S1-E-19 wave A (2026-11-18): \ProcessArea\s renderCount cycle, \PreRenderPhase\s scanner export, \DoColors\ factors and the Mode 1/2/3 swipes (\LegacyLighting.cs:302-1435\) ported with citations; the swipe RNG order is exact. The old \LightStyle::shade\ transforms are bypassed in the legacy modes (the engine produces the light). S1-E-19b (2026-11-18): 8 per-mode screenshot baselines (\docs/screenshots/s1-e-19b-*\), twin-run SHA256-equal; the modes render distinctly (Retro subtractive reach, White grey no-bleed, Trippy RGB fringe); the \TR_LIGHT_MODE\ boot-clobber harness defect fixed in \settings_ui.rs\ (ANALYSIS Wave B: the per-mode screenshots). S1-E-19c (2026-11-18, code-only mode): the minimap light export (\TryUpdatingMapWithLight\ \:371-433\) + the \ProcessArea\ gate block (\:341-358\) through the \MapLightExport\ seam; the export draws no RNG. S1-E-19d (2026-11-20, code-only mode): the WoF gross block (\:678-717\) ported verbatim (\wof_gross_light\ + the \LegacyInputs.wof_gross\ gate, the driver resolves \wof_npc_index\ + \player.gross\); the try/catch is an abort-on-OOB early return, the block draws no RNG; 7 witnesses written not run, see ANALYSIS "The WoF gross light block (S1-E-19d)". |
| `LightingEngine` state machine | PARTIAL | `lighting/mod.rs::LightEngine::compute` (`:48-62`, `:300-424`) | Scan+Blur+Present semantics ported (seed → dynamic-light max → 2 blurs), but the 4-phase rotation (minimap export / scene metrics split over frames) is absent; the whole computation is one call. `Rebuild`/`AddLight`/`Clear` have no counterpart (documented `mod.rs:46-47`). |
| `LightMap` buffer + blur | PORTED | `lighting/blur.rs::blur/blur_line_v/blur_line_h` (`:42-163`) | Two passes × 4 sweeps, column-then-row order, `0.0185` cutoff, per-channel `done` flags, carried-max update — matches `LightMap.cs:86-250`. Row-major storage vs C# `x*Height+y` (`:252-255`) with serial vertical sweeps (`blur.rs:41`). |
| `LightMap` decay per medium | PARTIAL | `blur.rs::Mask::decay` (`:26-37`) | Air 0.91 / Solid 0.56 / CrackedBricks 0.8 / Honey / Water-hardcoded-to-style-0. C# `LightingEngine.UpdateLightDecay` (`:147-182`) varies water decay per `Main.waterStyle` (13 arm values); nightVision ×1.03 / blind ×0.95 / blackout+headcovered ×0.85 (`:184-203`) and `airLightDecay`/`solidLightDecay` (`:204-205`) are not in `LightParams` — missing. |
| `TileLightScanner` seeds | PORTED (W4-d66 residual census 2026-11-20: 147/147 arms; 9 in-body/gate residuals fixed + re-census residual 10 solid_tile3 border gate — see the W4-d66 section below) | `tile_light/{mod,scanner,palette}.rs` | Wall table (357/182/33/174/175/176/137/44/154-166/153/341-346 + paint), surface (wall gate 88-93/241 gem themes + `shimmerDarken`), hell glow `0.55 + sin(2t)*0.08`, liquid lava/shimmer, `light_blocked` echo rule — all match `TileLightScanner.cs:87-3317` incl. the invisible-wall/block gates (`:3142/3149/3246`). |
| Per-tile `FastRandom` palette | PORTED | `tile_light/palette.rs::FastRandom` (`:19-100`) | `25214903917/11/281474976710655`, `next_bits` 48-shift, `WithModifier(x,y)` (`:44-50`), `with_modifier_u64` = `next_seed ^ seed` (`:56-60`); test `fast_random_matches_the_original_stream` pins the stream. |
| `GetColor9Slice` / `GetColor4Slice` / `GetCornerColors` | PORTED | `LightMap::slice9`/`quad4`/`corner4` (`mod.rs:150-221`) | Slice index mapping `(dx+1)+3*(dy+1)` = C# num-stride pattern (`Lighting.cs:244-272`); darker-neighbour rule in `quad4` per `:530-586`; `corner4` ≈ `GetCornerColors` 4-way average (`:299-301`, `*63.75`). |
| Draw-path blending (LightMap → tints) | PARTIAL | `render/tiles.rs::push_lit` (`:1219`), `push_sliced` (`:1340`) | Thresholds match `_highQualityLightingRequirement`/`_mediumQualityLightingRequirement` (`:363-366` ≈ `TileDrawing.cs:3524/3605`); `SLICE_POS` 4/8/4 grid == C# `sourceRectangle` switch (`:3534-3577`). C# per-slice `tileLight = (slice+own)*0.5` (`:3578-3580`) — Rust pre-averages inside `slice9` (`mod.rs:157-161`), algebraically equal, **but** C# then runs `GetFinalLight` per slice (`:3581`) and the Rust slice path does not re-apply the actuated ×0.4 / `light_scale` (only `push_lit` does, `tiles.rs:525-531`). |
| `AddLight` point lights (NPC/projectile/dust) | MISSING | `DynamicLight` fed only by waterfalls (`render/tiles.rs:51-55`) | C# call sites: Projectile 107, Dust 94, NPC 80, WorldItem 69, Player 46, Mount 14, WaterfallManager 11… (`Lighting.cs:145-163`). Only the waterfall feed exists; entity/particle glows are not seeded. |
| Per-frame light swap (one-frame delay) | PORTED | `tiles.rs:320-334` | `waterfall_lights` is the previous frame's list, mirroring `ApplyPerFrameLights` (`LightingEngine.cs:208-235`), incl. the capture exception. |
| `subLight` bilinear sample | MISSING | — | `Lighting.GetSubLight` (`Lighting.cs:124-133`) not found in `render/` (nearest-tile `LightMap::get_px` only). |

## W4-d66 — TileLightScanner residual census (2026-11-20, code-only mode)

Full arm-by-arm census of `ApplyTileLight` (`TileLightScanner.cs:339-3129`) vs
`tile_light/scanner.rs`, plus the wall/surface/hell/liquid passes and their gates.
Method: scripted extraction of all 147 top-level case labels (110 bodies) on both
sides, inner frame-switch label census for the five lamp arms (93: 57 labels,
33: 55, 100/173: 57, 34: 57, 42: 61 — all present, order kept), f32-exact constant
comparison (C# float division emulated), then paired-body reads. **Arm coverage:
147/147 kinds, zero missing, zero extra.** The residuals were inside bodies/gates:

| # | Residual | C# cite (verbatim) | Rust fix | Witness |
| --- | --- | --- | --- | --- |
| 1 | Lantern 42 frames 7/9 fed through `torch_color(7)` | `:2610-2613` `float num13 = Main.demonTorch * 0.2f; R = 0.9f - num13; G = 0.9f - num13; B = 0.7f + num13;` and `:2622-2626` `R = 1f; G = 0.3f; B = 0.5f + Main.demonTorch * 0.2f; R -= Main.demonTorch * 0.1f; G -= Main.demonTorch * 0.2f;` | `scanner.rs` own shift arms (C# B/R/G order kept) | `lantern_frames_7_and_9_use_their_own_demon_shifts` |
| 2 | Wall-paint /765 override applied to EVERY glowing wall (`l != 0` proxy) | `:318` `if (flag && tile.wallColor() != 0)` — `flag` set only at `:178` (wall 357) and `:214` (painted wall 175); wall 175's painted arm sets NO base colour | `apply_wall_light` carries the C# `flag`; 175 painted defers | `wall_paint_only_overrides_the_flag_arms` |
| 3 | Modern blur mask dropped `!tile.inActive()` | `:68` `if (this.LightIsBlocked(tile) && tile.type != 131 && !tile.inActive() && tile.slope() == 0)` | `blur.rs::mask_of` regains the conjunct (legacy_mask already had it) | `actuated_block_is_air_to_the_modern_mask` |
| 4 | Gemspark 262-268 muted by the `tileLighted` gate | `Main.cs:10334-10342` `for (int num3 = 255; num3 <= 268; num3++) { ... if (num3 > 261) { Main.tileLighted[num3] = true; ...` — a LOOP write the generator's literal-index regex missed; gate `TileLightScanner.cs:345` `if (Main.tileLighted[tile.type])` | `tools/GenTileData` replays the loop for tileLighted ONLY; `sets.rs` regenerated (`--check` green) | `gemspark_blocks_pass_the_lighted_gate` (+ dead `case 235` pin: no `tileLighted[235]` write exists, `:1010` is dead in vanilla too) |
| 5 | Hell glow pinned to the static 0.55 base | `:3245` `float num4 = 0.55f + (float)Math.Sin(Main.GlobalTimeWrappedHourly * 2f) * 0.08f;` | driver `frame/draw.rs` computes the pulse (double sin → f32 narrow) | driver-level; `hell_glow` rides `LightKey` already |
| 6 | Modern engine dropped the border-null gate | `:26-30` `if (this.IsTileNullOrTouchingNull(i, j)) { outputMap.SetMaskAt(..., LightMaskMode.None); outputMap[...] = Vector3.Zero; }` + `:45` `WorldGen.InWorld(x, y, 1)` | `seed_row_range` zeroes the 1-tile border (legacy kept it) | `world_border_seeds_zero_like_the_null_gate` |
| 7 | Shimmer wave all-f32 | `LiquidRenderer.cs:756` `(float)Math.Sin(((double)((worldPositionX + worldPositionY / 6f) / 10f) - Main.timeForVisualEffects / 360.0) * 6.2831854820251465)` — phase subtraction + sin in DOUBLE | `palette.rs::shimmer_wave` f32 pos, f64 phase/sin; endpoint `14f/15f` stays f32 (`:796`) | `shimmer_wave_sins_in_double_like_the_original` |
| 8 | Shimmer liquid n3 folded | `:135` `num3 += (float)(270 - Main.mouseTextColor) / 125f;` — a second division, not `delta * (900/125)` | `lighting/mod.rs::liquid_light` | f32-exact by construction |
| 9 | f32-ULP literal folds | `:1095` `G = 1.2824999f` (campfire 215 frame 6); `TorchID.cs:150` `new ConstantTorchLight(0.75f, 1.3499999f, 1.5f)`; `:186` `num3 = 0.089999996f` / `:192-193` (walls 182/33); `:1415` `G = 128f / 255f` = 0.50196081 (5 lamp arms had 0.50196078); `:3010-3013` `num3 = 0.9f; ... G = num3 * 0.8f; B = num3 * 0.2f` (sundial 84 frame 5 — folded 0.72/0.18 are 1 ULP off) | literals restored / products kept | `ultra_bright_torch_green_keeps_the_ulp` + scripted f32 census |
| 10 | Scanner `solid_tile3` dropped the border gate | `WorldGen.cs:70467` `if (!WorldGen.InWorld(i, j, 1)) { return false; }` inside `SolidTile3(int, int)` (`:70465-70472`), `InWorld` `:9688-9695` | `scanner.rs::solid_tile3` refuses the 1-tile border before the tile read (the 718 night-glow gate `:855` was reading border tiles) | `solid_tile3_refuses_the_world_border` |

### W4-d66 re-census (2026-11-20, second pass, code-only)

Independent scripted re-extraction (fresh parser, not the first pass's):
147/147 top-level kinds again, zero missing/extra; inner frame-switch label
sets AND per-label R/G/B values compared f32-exact for all 14 table arms
(33/34/42/93/100/173/215/405/572/597/658/719/171/129/149/84) — zero value
diffs; RNG draw sequences (method + bounds + order) per kind — zero diffs;
paint-`flag` counts per kind — zero diffs; `TILE_LIGHTED` re-derived from
every `Main.cs` literal write + the 10334-10342 loop: 153/153 ids exact vs
`sets.rs`; wall/surface/hell/liquid passes and gates (`:164-337`,
`:3131-3317`, `:108-149`, `:66-85`) re-paired verbatim. Residual 10 above
was the only find. The `/765` wall-paint path (`paint_color(w)/3` vs C#
`byte/765f`) verified f32-equal for ALL 256 bytes; the 620 `MultiplyRGBA`
byte roundtrip re-verified exhaustively.

New witnesses (written-not-run, code-only mode) pinning the faithful core:
`scanner.rs`: `sundial_frames_keep_the_f32_products`,
`campfire_frame_6_green_keeps_the_ulp`, `lamp_green_keeps_the_128_over_255_ulp`,
`portal_hues_are_the_single_player_pair`, `rainbow_brick_walks_the_14_step_wheel`,
`disco_quarter_arms_share_the_recipe`, `jellyfish_cages_follow_the_cage_mode`,
`gem_torch_reads_the_parent_frame_bits`, `cosine_pulse_350_gates_on_the_third`,
`geyser_125_writes_the_accumulator_directly`,
`tile_238_raises_only_the_dark_channels`,
`fixture_658_scales_the_shimmer_torch_by_row`,
`mushroom_paint_gates_follow_the_csharp_arms`,
`solid_tile3_refuses_the_world_border`; `tile_light/mod.rs`:
`glowing_wall_bases_keep_the_ulp_literals`, `surface_gem_wall_themes_match_the_switch`,
`hell_gem_wall_themes_scale_the_glow`; `lighting/mod.rs`:
`liquid_seeds_keep_the_second_division_and_scaled_stores` (shimmer n3 second
division is 1 ULP off at mouseTextColor 192; lava's compare-base/store-scaled
quirk lowers a green between n*0.6 and n).

Verified CLEAN (verbatim-paired): all other 100+ bodies incl. the RNG draw order
(`localRandom` per-tile `WithModifier(x,y)`), the 209 portal hues
(`PortalHelper.cs:383`, netMode 0 arm — netplay hue rotation unported, noted),
the 620 `MultiplyRGBA` byte path (roundtrip checked exhaustively for all 256
bytes), 171 gem-torch parent-frame bits (`& 0x3C00 >> 10`), 125's direct
`lightColor.Y/Z` writes, 238/235 direct-colour arms, 350's `(int)(num9/6.283)%3`
cosine pulse, the surface/hell gem-wall themes and Echo gates (`:3142/3149/3246`),
`solid_tile3` (`WorldGen.cs:70474-70485`), `CAGE_FRAMES = 25` (`Main.cs:66901`).

**Generator loop writes — landed (b2-tiledata-p1):** the literal-regex gap is
closed by `ApplyLoopAssignments` (`tools/GenTileData/Program.cs`), covering
`tileSolid`/`tileBlockLight` 727-732 (`Main.cs:9970-9974`), 435-439's
`tileSolidTop/tileSolid/tileLavaDeath` (`:9986-9995`), 255-268's `tileSolid`
(`:10336`) and the `tileLighted` guard. The `tileNoSunLight` relation is split:
`TILE_NO_SUN_LIGHT` stays the explicit override lines and
`TILE_NO_SUN_SWEEP_SOLID` is the generated sweep-time `tileSolid` base
(`:8387-8395`, file-order replay), so the legacy `sun_blocked` predicate can
use the effective no-sun answer instead of the final `TILE_SOLID` (E1-7:
427/255-268/435-439/727-732 stay sun-transparent). `--check` is clean and the
full `tr-core` suite is green.

## Tests

`crates/tr-core/src/lighting/mod.rs`: `open_sky_is_lit`, `solid_ground_shadows_below`,
`torch_lights_the_room`, `parallel_light_is_bit_identical_to_sequential` (bit-identical
seeding/blur on Rayon), `lava_glows_and_hell_is_warm`,
`invisible_block_is_transparent_when_hidden`, `hidden_invisible_block_still_receives_sun`,
`hidden_invisible_wall_admits_sun`, `nine_slice_averages_with_neighbours`,
`panning_within_the_margin_reuses_the_cache`, `light_engine_seam_matches_the_map`.
`lighting/params.rs`: `light_styles_transform_samples` (White collapse, Retro quantise).
`tile_light/mod.rs`: `shimmer_and_crystal_walls_flicker_with_mouse_text_color`.
`tile_light/palette.rs`: `fast_random_matches_the_original_stream`,
`hsl_to_rgb_matches_primary_colours`, `fast_random_next_n_matches_the_next_zero_min_range`.
`tile_light/scanner.rs`: `torch_variants_use_the_frame_row`,
`demon_and_disco_torches_are_animated`, `candles_and_lamps_follow_their_frame_tables`,
`gemspark_encodes_colour_in_the_frame_column`, `lantern_frame_sets_the_colour`,
`campfire_only_lights_its_lit_frames`, `dw_1_5_dial_light_needs_zero_cooldown`,
plus W4-d66 (2026-11-20, written-not-run — code-only mode):
`lantern_frames_7_and_9_use_their_own_demon_shifts`,
`gemspark_blocks_pass_the_lighted_gate`; `tile_light/mod.rs`:
`wall_paint_only_overrides_the_flag_arms`; `tile_light/palette.rs`:
`ultra_bright_torch_green_keeps_the_ulp`,
`shimmer_wave_sins_in_double_like_the_original`; `lighting/mod.rs`:
`actuated_block_is_air_to_the_modern_mask`,
`world_border_seeds_zero_like_the_null_gate`.
W4-d66 re-census (2026-11-20, second pass, written-not-run): `scanner.rs`:
`sundial_frames_keep_the_f32_products`, `campfire_frame_6_green_keeps_the_ulp`,
`lamp_green_keeps_the_128_over_255_ulp`, `portal_hues_are_the_single_player_pair`,
`rainbow_brick_walks_the_14_step_wheel`, `disco_quarter_arms_share_the_recipe`,
`jellyfish_cages_follow_the_cage_mode`, `gem_torch_reads_the_parent_frame_bits`,
`cosine_pulse_350_gates_on_the_third`, `geyser_125_writes_the_accumulator_directly`,
`tile_238_raises_only_the_dark_channels`, `fixture_658_scales_the_shimmer_torch_by_row`,
`mushroom_paint_gates_follow_the_csharp_arms`, `solid_tile3_refuses_the_world_border`;
`tile_light/mod.rs`: `glowing_wall_bases_keep_the_ulp_literals`,
`surface_gem_wall_themes_match_the_switch`, `hell_gem_wall_themes_scale_the_glow`;
`lighting/mod.rs`: `liquid_seeds_keep_the_second_division_and_scaled_stores`.
No `render/tiles.rs` test targets the sliced/flat light paths or the 9-slice geometry.

## Deviations & risks

1. **Entity `AddLight` sources missing** (behavioural, high) — 300+ C# call sites project light
   from NPCs, projectiles, dust, items; the Rust map only accepts waterfall lights. Glowing
   entities/explosions are dark at night. Not admitted in ROADMAP §4.
2. **Water decay is style-0 only** (pixel, medium) — `blur.rs:33` hardcodes
   `(0.88,0.96,1.015)*0.91`; C# `LightingEngine.cs:147-182` has 13 arms (blue/red water styles
   etc.). Any non-default `waterStyle` diverges. Not admitted.
3. **Debuff/buff decay multipliers absent** (behavioural, medium) — nightVision ×1.03, blind
   ×0.95, blackout/headcovered ×0.85, `airLightDecay`/`solidLightDecay`
   (`LightingEngine.cs:184-205`) are not in `LightParams`/`LightKey`. ROADMAP "Hidden" row
   (`:210-211`) admits the *legacy-engine* half (`LegacyLighting.cs:944-958`) but not the new
   engine's.
4. **Water jitter is an approximation** (pixel, medium) — C#
   `_random.WithModifier((ulong)i).Next(98,100)/100` ∈ {0.98, 0.99} (`LightMap.cs:219`); Rust
   uses `(i*2654435761)%15 → 0.985..0.999` (`blur.rs:95-98`, `:136-139`). (Note C#'s
   `_random` is `CreateWithRandomSeed()` so vanilla's jitter is session-nondeterministic;
   Rust's is deterministic — arguably better, still a divergence.)
5. **`NON_VISIBLE_PADDING` clamped** (pixel, low) — `blur.rs:43` uses
   `min(18, min(w,h)/3)`; C# is a fixed 18 (`LightMap.cs:31`, `:99-108`). Only tiny light
   rects differ.
6. **Per-column surface cutoff instead of global `Main.worldSurface`** (behavioural, medium) —
   `lighting/mod.rs:490-494` seeds sunlight up to each column's own surface/SDF cutoff; C#
   `TileLightScanner.cs:92` uses the single global `Main.worldSurface`. Comment admits the
   intent (hills/valleys), but it *is* a pixel change; needs a deterministic A/B.
7. **~~Sliced path misses per-slice `GetFinalLight`~~** (pixel, medium) — **CLOSED
   2026-11-16** (`S1-G-9-sliced-final-light`): `push_sliced` runs the full chain — the
   slice averages `GetColor9Slice`/`GetColor4Slice` with the tile's own **raw** light
   (`TileDrawing.cs:3578-3581`, `:3634-3637`; `:3528`'s `vector` is unghosted because
   `GetFinalLight`'s `Color` overload at `:4358` takes `tileLight` by value), then
   `GetFinalLight` (`:4391-4402`) applies the tint and the actuated ×0.4 to that average,
   and a Glow-coated block swaps in the all-`One` `_glowPaintColorSlices`
   (`:3530-3533` / `:3611-3614`). The 2026-11-13 landing had the ghost on both the
   caller's own light *and* the slice (0.16, not 0.4) and skipped the Glow slices.
   Still open, and not this row: `GetFinalLight`'s shine arm (`Main.shine`,
   `Main.tileShine2` unported) and the minecart-only non-White `colorTint` (`:3788`).
8. **~~White/Retro/Trippy are shader approximations~~** (behavioural, medium) — **CLOSED
   2026-11-18** (S1-E-19 wave A): the 1442-line `LegacyLighting` engine is ported in
   `lighting/legacy.rs` (sky-colour reseed, the renderCount cycle, `doColors_Mode1/2/3`
   swipes); the legacy modes select it through the lighting-mode setting and the
   `LightStyle::shade` transforms are bypassed there. The minimap light export landed
   in wave B (2026-11-18, code-only mode — tests-as-code, not run); the WoF `gross`
   block remains gated/unported (ANALYSIS "The legacy lighting engine").
9. **4-phase engine split collapsed** (behavioural, low) — minimap light export and scene
   metrics run in separate phases in C# (`LightingEngine.cs:76-108`); Rust computes light on
   demand per drawn rect, so minimap lighting export ordering differs.
10. **`GetSubLight` (bilinear sub-tile sample) missing** (cosmetic, low) — used by a few
    per-pixel consumers in C# (`Lighting.cs:124-133`); not found in the renderer.
11. **Shimmer-water sun boost draws the wrong stream** (behavioural, low — dormant) —
    C# `TileLightScanner.cs:3166` reads `Main.rand.NextFloat()` (the GLOBAL
    UnifiedRandom, lazily created `:3162-3165`), not the scanner's `localRandom`;
    `tile_light/mod.rs::apply_surface_light` draws its per-tile `rng`. Dormant while
    the driver pins `shimmer_alpha: 0.0` (`frame/draw.rs`), but wiring shimmer must
    route this draw to the global stream or it will desync every `Main.rand`
    consumer. Found in the W4-d66 census; NOT fixed (needs the global-rand seam).

## Task seeds

- **[M] Feed entity/projectile/item `AddLight` sources** — port the hot C# sites
  (Projectile 107 / NPC 80 / Dust 94 / Player 46 / WorldItem 69) into a per-frame
  `Vec<DynamicLight>` and call `compute_into_with_lights` (depends on the fixed-step ordering
  in `world_sim/step.rs`; keep the one-frame-delay semantics of `LightingEngine.cs:208-235`).
  Highest-impact lighting gap.
- **[M] Water-style decay + buff/debuff decay in `LightParams`** — add `water_style`, the
  nightVision/blind/blackout/headcovered multipliers and `airLightDecay`/`solidLightDecay`
  to `params.rs` + `LightKey`, thread into `blur::Mask::decay`; unit-test style 2/6/9 arms.
- **[M] ~~Legacy-engine golden test for White/Retro/Trippy~~** — done (S1-E-19 wave A,
  2026-11-18): the legacy blit path IS ported (`lighting/legacy.rs`); 12 goldens pin the
  Retro falloff table, White's no-bleed/cutoff, per-mode engine output on a fixed world,
  mode-switch no-leak and the modern-recompute byte-equality.
- **[S] Exact water jitter** — replace the multiplicative hash with
  `FastRandom::new(seed).with_modifier(index).next_range(98, 100)/100` semantics in
  `blur_line_*`; precedent: `palette.rs` stream test.
- **[S] ~~`slotGetFinalLight` in the sliced path~~** — done (S1-G-9, 2026-11-16): the
  per-slice `GetFinalLight` (tint + actuation ×0.4) and the Glow `_glowPaintColorSlices`
  replacement are in `push_sliced` (`tiles.rs`), matching `TileDrawing.cs:3578-3601`,
  `:3611-3614`, `:4391-4402`. `light_scale` stays out: it is not a `TileDrawing` term —
  `finalColor = tileLight * 0.5f` (`:1076`) is set per case in `DrawSingleTile` and never
  reaches the sliced arm.
- **[S] `NON_VISIBLE_PADDING` fixed 18** — done (S1-G-10, 2026-11-13): `blur_pass` uses the fixed 18 pad, matching `LightMap.cs:99-108`.
- **[M] Per-column vs global surface cutoff A/B** — `TR_SHOT` pair with `world_surface`
  fallback; record the result in ANALYSIS.md; keep `surface_cutoff` only if the diff is
  intentional and documented.
- **[S] Sliced-path render test** — unit-test `push_sliced` quad count/geometry against the
  C# `sourceRectangle` table (4/8/4 grid) for both the high and medium quality arms.
- **[S] GenTileData loop-write replay for the remaining tables** (W4-d66 escalation) —
  **DONE (b2-tiledata-p1)**: `Main.cs:9970-9974` (tileSolid/tileBlockLight 727-732),
  `:9986-9995` (435-439 solidTop/solid/lavaDeath) and `:10336` (tileSolid 255-268)
  now ride `ApplyLoopAssignments`; the `:8387-8395` tileNoSunLight sweep is emitted
  as `TILE_NO_SUN_SWEEP_SOLID` (file-order base) with `TILE_NO_SUN_LIGHT` keeping the
  explicit overrides, and the legacy `sun_blocked` uses both. Generated tables re-checked
  (`--check` clean); worldgen/collision/framing inputs re-validated by the full
  `tr-core` suite.
- **[S] Shimmer sun-boost `Main.rand` seam** — route `apply_surface_light`'s
  `liquidAlpha[13]` draw (`TileLightScanner.cs:3166`) to the global UnifiedRandom
  when shimmer wiring lands (deviation 11).
