//! The world-rendering passes, split out of `main.rs` (plan stage A3): the sky
//! and biome background ([`sky`]/[`bg`]), the wall-to-wall tile and liquid
//! passes ([`tiles`]/[`liquids`]), entities ([`entities`]), tree canopies
//! ([`foliage`]) and the debug overlay ([`debug`]). Every pass is a free
//! `pub(crate)` function driven by `App::frame`, which owns the renderer, the
//! light map and the per-frame caches.

pub(crate) mod bg;
// W4-g72 lane 3: the background-target CAPTURE/CONSUME seams for the cavern +
// underworld styles — WIRED in the live frame path since W4-g72 final:
// `render/bg.rs::ug_old_sheet_tint` calls `bg_target::ug_crossfade_tint`
// (`bg.rs:279`) for the old-style cross-fade overlay, and `render/sky.rs:753`
// calls `bg_target::push_underworld_layer` for the hell parallax stack.
pub(crate) mod bg_target;
// W4-g72 lane 3: the cavern background STYLE machine (pick + sheet tables +
// cross-fade) — WIRED in the live frame path since W4-g72 final:
// `render/bg.rs::draw_background` feeds `bg_styles::bg_style_pick_input` into
// `bg_styles::pick_underground_background_style`, steps `bg_styles::ug_back_step`
// (`bg.rs:1069-1078`) and resolves the sheets through
// `bg_styles::background_style_sheets` (`bg.rs:752`). A non-classic pick
// degrades to its classic role analogue until the d35 atlas repack supplies
// the per-biome sheets.
pub(crate) mod bg_styles;
pub(crate) mod debug;
pub(crate) mod entities;
pub(crate) mod empress_draw;
pub(crate) mod foliage;
pub(crate) mod gore;
pub(crate) mod lantern_sky;
pub(crate) mod liquids;
pub(crate) mod multi_tile_grass;
pub(crate) mod multi_tile_vines;
// W4-g85: the shadow orb / crimson heart draw slice — the ambient
// TileDrawing.cs:7335-7347 arm + the shine colours are WIRED at the
// DrawSingleTile emit slot (`render/tiles.rs:2043-2044`,
// `orb_draw::emit_entry_gate`); the hammer-break stage bursts are WIRED too:
// the fail half runs through `orb_draw::orb_break_burst(..., true)` inside
// `world_sim/editing.rs::orb_hammer_fail_dust` (`editing.rs:1677`, called at
// `:1888`), and the break half rides `break_tile_inner`'s
// `world_dust_tile::tile_break_burst(..., false)` (`editing.rs:10391`) with
// the orb stage dust types (`collision::tile_dust_amount` /
// `kill_tile_make_tile_dust`).
pub(crate) mod orb_draw;
pub(crate) mod player_layers;
pub(crate) mod pylons;
pub(crate) mod ropes;
// W4-c40: the SandstormSky tint quad (`GameContent/Skies/SandstormSky.cs`)
// — the SkyManager "Sandstorm" sky's full-screen tint, drawn at the
// sky-depth ladder's DrawToDepth(1f) boundary.
pub(crate) mod sandstorm_sky;
pub(crate) mod screen_fx;
pub(crate) mod sky;
// W4-g30 pass 3: Draw classification switch + special-point registry
// (TileDrawing.cs:534-723/:183-195/:388-402/:764-782/:7702-7717) — WIRED in
// the fused draw loop: `render/tiles.rs:1512` calls
// `special_points::legacy_point` per cell.
pub(crate) mod special_points;
// S1-G-1e: special-tile slice (DrawSpecialTilesLegacy + chest frames
// + platform slope side-fills) — WIRED in the fused draw loop:
// `render/tiles.rs:3375` calls `special_tiles::draw_legacy_specials`, and the
// platform slope side-fills run through `special_tiles::platform_side_fill` /
// `push_platform_side_fill` (`tiles.rs:2911`, `:4930-4974`).
pub(crate) mod special_tiles;
// W4-g31 attach phase: the TileDrawing static-ctor DRAW residual
// (TileDrawing.cs:789-862 — noise[256] via System.Random(0), LinearNoise,
// the hash mixers, DistToWanderingCircle, LavaLightA for the 717 glowmask
// arm :1193-1197). The layer constants/_zero/registry halves of the ctor
// are covered by tile_pass/special_points; this closes the last draw.
pub(crate) mod tile_ctor;
// W4-g31 attach phase: the TR_TILEPASS shadow attach (default OFF) — the
// g29 draw_layer/post_draw_tiles drivers + the g30 registry + the g31
// drains run PLAN-ONLY at the C# PostDrawTiles position in tiles.rs
// (UNION-CONTRACT-tilepass §8); the pixel-binding merge is §8's script.
pub(crate) mod tile_attach;
// W4-d57/J9-2: WIRED TE-furniture draw (the 395/520/471 legacy arms, the
// display-doll/hat-rack player draws, the Part1 anchor collection + the
// ItemSlot icon colour chain) — `app/frame/draw.rs` calls `te_furniture::draw`
// right after the tile pass every frame.
pub(crate) mod te_furniture;
pub(crate) mod tile_cracks;
// W4-g29 pass 2: UNWIRED Draw orchestration (prologue/loop bounds/black
// strips/epilogue/PostDrawTiles order) — the draw_tiles seam is contested
// by the in-flight pass siblings (g28/g30/g31/g32, f15); wiring is the
// pass-family merge step.
// W4-g31 pass 4: UNWIRED deferred bucket drains (TileDrawing.cs PostDrawTiles
// :414-442 bodies — DrawMultiTileVines(InWind)/DrawMultiTileGrass(InWind)/
// DrawGrass/DrawAnyDirectionalGrass/DrawReverseVines + ClimbCatTail). The
// draw_tiles seam is contested by the in-flight pass siblings (g28-g32,
// d56-d60); wiring is the family's merge step (the module doc lists the
// intended call sites + the DrainBuckets/DrainCellLight/PortedBodyDrain seams).
pub(crate) mod tile_drains;
// W4-g32 pass 5 (union-reduced): the Draw head/tail step witnesses + the
// g32-only pieces (EnsureWindGridSize, the layer pick, LegacyCaches, the
// tile-phase orders) — TileDrawing.cs:465-533/:728-741/:7773-7777/:877-887/
// :6606-6622, Main.cs:56949-56988. The duplicated area/black-helper/post
// orders keep-one onto tile_pass.rs (UNION-CONTRACT-tilepass §1.3).
pub(crate) mod tile_draw_pass;
// pass-family merge step. The g28 pass-1 head folds in here (its stand-in
// registry dropped onto g30's; its payload is tr_render::quality_light).
pub(crate) mod tile_pass;
// TILE-DRAW-2 (W4-f15): the DrawSingleTile glow bind (:1343-1403) — the
// second GetTileDrawData switch's record drawn after the cell sprite.
pub(crate) mod tile_glow;
pub(crate) mod tile_glow_mask;
// W4-g86: the smart-cursor tile-outline overlay (GetTileOutlineInfo,
// TileDrawing.cs:4478-4489) — WIRED: the SmartInteractTileCoords feed
// (world_sim/smart_interact.rs) + the HighlightMask atlas pack (assets.rs);
// the altar 26 is the motivating HasOutlines tile. See the module's census
// header.
pub(crate) mod tile_outlines;
pub(crate) mod tiles;
// W4-g72 lane 3: the hell parallax stack geometry (DrawUnderworldBackground /
// DrawUnderworldBackgroundLayer) — WIRED in the live frame path:
// `render/sky.rs::draw_underworld_background` runs
// `underworld_bg::underworld_pass_visible` / `underworld_push_up` /
// `underworld_bg_set` / `underworld_layer_plan` (`sky.rs:713-753`) right
// after `draw_surface_bg`, matching the `DrawBG` order.
pub(crate) mod underworld_bg;
pub(crate) mod vines;
pub(crate) mod wire_kite;
pub(crate) mod wires;
// W4-d127: `Main.DrawWoF` (`Main.cs:38377-38525`) — the wall's body sweep,
// the Hungry rope leashes and the tongue chains; the seam sits between the
// wall pass and the behind-tiles NPC pass (`tiles.rs`).
pub(crate) mod wof;

/// A decoded sprite rect on the atlas: pixel size plus the normalised UV quad.
/// Shared by every render module (the `Background_*`/`Player_*`/`NPC_*` sheet
/// handles of the original's draw paths).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct BgTex {
    pub(crate) uv: [f32; 4],
    pub(crate) w: f32,
    pub(crate) h: f32,
}
