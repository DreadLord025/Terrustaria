//! The pylon network — `GameContent/TeleportPylonsSystem.cs`,
//! `TeleportPylonInfo.cs`/`TeleportPylonType.cs` and the
//! `TELogicSensor`-style shell `TETeleportationPylon.cs`.
//!
//! Source map (line numbers into `decompiled/Terraria/`):
//! - the type enum `TeleportPylonType.cs:5-17` (11 kinds; `: byte` at `:3`
//!   makes the unchecked `(TeleportPylonType)style` cast at
//!   `TETeleportationPylon.cs:177-180` truncate to the low byte)
//! - the style → item map (`:116-132`): 0 → 4876 (the default surface
//!   purity), 1 → 4875, 2-8 → 4916-4921 + 4951, 9/10 → 5652/5653
//! - the network scan (`TeleportPylonsSystem.cs:60-85`): the TE book walk
//!   (`TETeleportationPylon` + `TryGetPylonType`)
//! - the teleport gate ladder (`HandleTeleportRequest` `:100-207`): the
//!   player-near check, the NPC-home count (2, the Victory pylon 0), the
//!   Lihzahrd wall guard, the biome gate per type, the other-usable-pylon
//!   stage ladder (1/2/0)
//! - `DoesPositionHaveEnoughNPCs` (`:224-247`): the town NPC homes inside
//!   `ZoneScanSize` and < 100 px from the pylon centre
//! - `DoesPylonAcceptTeleportation` (`:254-312`): the per-type biome gates
//!   off `SceneMetrics.EnoughTilesFor*`
//!
//! Deviations (ANALYSIS "Pylon network (M7-PYLON-1)"): the remix branches of
//! `DoesPylonAcceptTeleportation` (`:261-264`, `:286-290`, `:294-297`) are
//! ported off `World.seeds`; the NPC-home scan runs
//! over the caller-provided home list (the town NPC field `homeTileX/Y`
//! arrives with M4-TOWN); the map-click UI and the net module are P4/MP
//! scope; the teleport itself is the port's positional move (the effects =
//! M2-DEATH polish).

use crate::scene::SceneMetrics;
use crate::world::World;

/// `TeleportPylonType` (`TeleportPylonType.cs:5-17`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PylonType {
    SurfacePurity,
    Jungle,
    Hallow,
    Underground,
    Beach,
    Desert,
    Snow,
    GlowingMushroom,
    Victory,
    Underworld,
    Shimmer,
    /// `(TeleportPylonType)style` for a style whose **byte-truncated** value is
    /// outside 0..=10 (`TETeleportationPylon.cs:177-180`). The cast is
    /// unchecked over `TeleportPylonType : byte` (`TeleportPylonType.cs:3`), so
    /// the low byte survives (`267 -> 11`, `12 -> 12`): the C# keeps such a
    /// pylon in the network list, the accept switch's `default` treats it as
    /// always-accepting (`TeleportPylonsSystem.cs:309-310`), `item_id` falls
    /// to 4876, and the map layer draws the raw byte column
    /// (`TeleportPylonsMapLayer.cs:73-79`'s `(byte)info2.TypeOfPylon`).
    Unknown(u8),
}

impl PylonType {
    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => PylonType::SurfacePurity,
            1 => PylonType::Jungle,
            2 => PylonType::Hallow,
            3 => PylonType::Underground,
            4 => PylonType::Beach,
            5 => PylonType::Desert,
            6 => PylonType::Snow,
            7 => PylonType::GlowingMushroom,
            8 => PylonType::Victory,
            9 => PylonType::Underworld,
            10 => PylonType::Shimmer,
            _ => return None,
        })
    }

    /// `GetPylonTypeFromPylonTileStyle` (`TETeleportationPylon.cs:177-180`):
    /// the tile style IS the type (`frameX / 54`), cast unchecked to
    /// `TeleportPylonType : byte` (`TeleportPylonType.cs:3`) — the low byte
    /// survives (`(byte)257 == 1` Jungle, `(byte)266 == 10` Shimmer). `Some`
    /// only for the 11 real kinds; any other truncated byte is `None` (the
    /// network scan keeps it as [`Self::Unknown`] through
    /// [`Self::from_tile_style_raw`]).
    pub fn from_tile_style(style: i32) -> Option<Self> {
        Self::from_id(style as u8)
    }

    /// The network scan's `(TeleportPylonType)style` (`TETeleportationPylon.cs:171-180`):
    /// an unchecked byte cast (`style as u8`, C# `(byte)style`), so an
    /// out-of-range style survives as [`Self::Unknown`] carrying the low byte
    /// instead of being dropped from the pylon list
    /// (`TeleportPylonsSystem.cs:309-310`).
    pub fn from_tile_style_raw(style: i32) -> Self {
        let raw = style as u8;
        Self::from_id(raw).unwrap_or(Self::Unknown(raw))
    }

    /// The inverse of [`Self::from_tile_style`] — the `SpriteFrame` column the
    /// map layer draws (`TeleportPylonsMapLayer.cs:73-79`'s `(byte)TypeOfPylon`):
    /// [`Self::Unknown`] returns its stored low byte.
    pub fn style(self) -> u8 {
        match self {
            PylonType::SurfacePurity => 0,
            PylonType::Jungle => 1,
            PylonType::Hallow => 2,
            PylonType::Underground => 3,
            PylonType::Beach => 4,
            PylonType::Desert => 5,
            PylonType::Snow => 6,
            PylonType::GlowingMushroom => 7,
            PylonType::Victory => 8,
            PylonType::Underworld => 9,
            PylonType::Shimmer => 10,
            PylonType::Unknown(raw) => raw,
        }
    }

    /// `GetPylonItemTypeFromTileStyle` (`:116-132`): the placed item.
    pub fn item_id(self) -> u16 {
        match self {
            PylonType::SurfacePurity => 4876,
            PylonType::Jungle => 4875,
            PylonType::Hallow => 4916,
            PylonType::Underground => 4917,
            PylonType::Beach => 4918,
            PylonType::Desert => 4919,
            PylonType::Snow => 4920,
            PylonType::GlowingMushroom => 4921,
            PylonType::Victory => 4951,
            PylonType::Underworld => 5652,
            PylonType::Shimmer => 5653,
            // `GetPylonItemTypeFromTileStyle`'s `_ => 4876` (`TETeleportationPylon.cs:130`).
            PylonType::Unknown(_) => 4876,
        }
    }

    /// `GetPylonItemTypeFromTileStyle(int style)` (`TETeleportationPylon.cs:116-132`):
    /// switches on the RAW `frameX / 54` int (no byte truncation), so a
    /// style of 0, 11 or 256+ falls to `_ => 4876` instead of wrapping to a
    /// real kind.
    pub fn item_id_from_tile_style(style: i32) -> u16 {
        match style {
            1 => 4875,
            2 => 4916,
            3 => 4917,
            4 => 4918,
            5 => 4919,
            6 => 4920,
            7 => 4921,
            8 => 4951,
            9 => 5652,
            10 => 5653,
            _ => 4876,
        }
    }
}

/// `TeleportPylonInfo.cs`: the network entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PylonInfo {
    pub x: i16,
    pub y: i16,
    pub pylon_type: PylonType,
}

/// `HowManyNPCsDoesPylonNeed` (`:314-322`): 2 homes, except the Victory
/// pylon's 0.
pub fn npcs_needed(pylon_type: PylonType) -> i32 {
    if pylon_type != PylonType::Victory {
        return 2;
    }
    0
}

/// `DoesPositionHaveEnoughNPCs` (`:224-247`): the town-NPC homes inside the
/// `ZoneScanSize` rectangle centred on the pylon, each home within 100
/// **tiles** of its NPC's current centre (`Vector2.Distance(homeTile,
/// Center / 16) < 100f` — the home-and-NPC proximity, verbatim). `homes`
/// are the `((homeTileX, homeTileY), (centerX / 16, centerY / 16))` pairs
/// of the `isLikeATownNPC && !homeless` NPCs — the app supplies them
/// (M4-TOWN owns the fields). No `<= 0` guard (C# has none): with
/// `needed == 0` the decrement goes to -1 and the scan returns false — the
/// `<= 0 => true` short-circuit lives in
/// [`does_pylon_have_enough_npcs_around_it`].
pub fn does_position_have_enough_npcs(
    homes: &[((i32, i32), (f32, f32))],
    center: (i16, i16),
    needed: i32,
) -> bool {
    let (zw, zh) = crate::scene::ZONE_SCAN_SIZE;
    let (cx, cy) = (center.0 as i32, center.1 as i32);
    // `Utils.CenteredRectangle(Point, Point)` (`Utils.cs:952-955`) is
    // `Rectangle(c.X - size.X / 2, c.Y - size.Y / 2, size.X, size.Y)` and XNA
    // `Rectangle.Contains` is right/bottom-exclusive: `x >= X && x < X + Width`.
    let (x0, y0) = (cx - zw / 2, cy - zh / 2);
    let mut count = needed;
    for &((hx, hy), (ncx, ncy)) in homes {
        if hx < x0 || hx >= x0 + zw || hy < y0 || hy >= y0 + zh {
            continue;
        }
        let dx = hx as f32 - ncx;
        let dy = hy as f32 - ncy;
        if (dx * dx + dy * dy).sqrt() < 100.0 {
            count -= 1;
            if count == 0 {
                return true;
            }
        }
    }
    false
}

/// `DoesPylonHaveEnoughNPCsAroundIt` (`TeleportPylonsSystem.cs:214-222`):
/// the `necessaryNPCCount <= 0 => true` short-circuit (the Victory pylon's
/// 0) sits here, ahead of [`does_position_have_enough_npcs`].
pub fn does_pylon_have_enough_npcs_around_it(
    homes: &[((i32, i32), (f32, f32))],
    center: (i16, i16),
    needed: i32,
) -> bool {
    if needed <= 0 {
        return true;
    }
    does_position_have_enough_npcs(homes, center, needed)
}

/// `DoesPylonAcceptTeleportation` (`:254-312`): the per-type biome gate. The
/// inputs are the world's boundaries (plus the `Main.remixWorld` branches,
/// `:261-264`/`:286-290`/`:294-297`) and the scene metrics scanned at the
/// pylon (`SceneMetricsScanSettings` with the pylon as the centre, `:138-142`).
#[allow(clippy::too_many_arguments)]
pub fn does_pylon_accept_teleportation(
    metrics: &SceneMetrics,
    pylon_type: PylonType,
    x: i32,
    y: i32,
    world: &World,
) -> bool {
    // `Main.remixWorld` (`WorldFileData.SerializedSeedsSum` bit 32).
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    match pylon_type {
        // `:241-262`: the surface purity — above the surface, away from the
        // ocean bands, and no other biome claiming the spot. `:261-264`: the
        // remix world rewrites the height band to `rockLayer .. maxTilesY-350`.
        PylonType::SurfacePurity => {
            let surface_ok = if remix {
                (y as f64) > world.rock_layer && y < world.height - 350
            } else {
                (y as f64) <= world.world_surface
            };
            if !surface_ok || x >= world.width - 380 || x <= 380 {
                return false;
            }
            !(metrics.enough_tiles_for_jungle()
                || metrics.enough_tiles_for_snow()
                || metrics.enough_tiles_for_desert()
                || metrics.enough_tiles_for_glowing_mushroom()
                || metrics.enough_tiles_for_hallow()
                || metrics.enough_tiles_for_crimson()
                || metrics.enough_tiles_for_corruption())
        }
        PylonType::Jungle => metrics.enough_tiles_for_jungle(),
        // : the hallow gate.
        PylonType::Hallow => metrics.enough_tiles_for_hallow(),
        PylonType::Snow => metrics.enough_tiles_for_snow(),
        PylonType::Desert => metrics.enough_tiles_for_desert(),
        // `:280-290`: the ocean bands — above the surface, inside the
        // 380-tile edges. Remix (`:286-290`) also accepts the
        // `rockLayer .. maxTilesY-350` band and the inner 0.43/0.57 width.
        PylonType::Beach => {
            let mut height_ok = (y as f64) <= world.world_surface
                && (y as f64) > world.world_surface * 0.349_999_994_039_535_5;
            let mut edge_ok = x >= world.width - 380 || x <= 380;
            if remix {
                height_ok |= (y as f64) > world.rock_layer && y < world.height - 350;
                edge_ok |= (x as f64) < world.width as f64 * 0.43
                    || (x as f64) > world.width as f64 * 0.57;
            }
            edge_ok && height_ok
        }
        // `:293-298`: remix worlds refuse the mushroom pylon in the last 200
        // rows (the underworld).
        PylonType::GlowingMushroom => {
            if remix && y >= world.height - 200 {
                return false;
            }
            metrics.enough_tiles_for_glowing_mushroom()
        }
        // `:293-294`: below the surface.
        PylonType::Underground => (y as f64) >= world.world_surface,
        PylonType::Victory => true,
        // `:297-298`: the underworld depth (`Main.UnderworldLayer =
        // maxTilesY - 200`, `Main.cs:2790`).
        PylonType::Underworld => y >= world.height - 200,
        PylonType::Shimmer => metrics.enough_tiles_for_shimmer(),
        // `TeleportPylonsSystem.cs:309-310`: the unchecked-cast styles fall to
        // `default: return true`.
        PylonType::Unknown(_) => true,
    }
}

/// `IsPlayerNearAPylon` (`TeleportPylonsSystem.cs:209-212`):
/// `IsTileTypeInInteractionRange(597, TileReachCheckSettings.Pylons)`
/// (`Player.cs:36039-36058`). `Pylons` sets `OverrideXReach =
/// OverrideYReach = 60` (`TileReachCheckSettings.cs:86-90`).
///
/// The region comes from the player's BODY rect via
/// `TileReachCheckSettings.GetTileRegion` (`TileReachCheckSettings.cs:53-62`),
/// exactly like [`is_player_near_a_pylon_rect`]. Callers pass the live
/// `position`/`width`/`height` (the 20x42 player body), not a centre tile
/// (audit a20-s32-1).
pub fn is_player_near_a_pylon(
    world: &World,
    position: (f32, f32),
    width: f32,
    height: f32,
) -> bool {
    is_player_near_a_pylon_rect(world, position, width, height)
}

/// The body-rect form of [`is_player_near_a_pylon`]: `GetTileRegion`
/// (`TileReachCheckSettings.cs:53-62`: `LX = floor(position.X/16) - 60`,
/// `HX = ceil((position.X + width)/16) - 1 + 60`, likewise Y), the
/// `Utils.Clamp` to the world (`Player.cs:36043-36046`), then the inclusive
/// `LX..=HX` × `LY..=HY` tile scan (`:36047-36057`).
pub fn is_player_near_a_pylon_rect(
    world: &World,
    position: (f32, f32),
    width: f32,
    height: f32,
) -> bool {
    let reach = 60;
    let lx = ((position.0 / 16.0) as i32 - reach).clamp(0, world.width - 1);
    let hx = (((position.0 + width) / 16.0).ceil() as i32 - 1 + reach).clamp(0, world.width - 1);
    let ly = ((position.1 / 16.0) as i32 - reach).clamp(0, world.height - 1);
    let hy =
        (((position.1 + height) / 16.0).ceil() as i32 - 1 + reach).clamp(0, world.height - 1);
    for x in lx..=hx {
        for y in ly..=hy {
            if let Some(t) = world.tile(x, y) {
                if t.active() && t.kind == 597 {
                    return true;
                }
            }
        }
    }
    false
}

/// The teleport outcome (`HandleTeleportRequest`'s key ladder, `:100-207`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeleportOutcome {
    /// The gates passed — the player moves to the pylon.
    Teleported,
    /// `Net.CannotTeleportToPylonBecausePlayerIsNotNearAPylon`.
    NotNear,
    /// `...BecauseNotEnoughNPCs` at the destination.
    NotEnoughNPCs,
    /// `...BecauseAccessingLihzahrdTempleEarly`.
    Temple,
    /// `...BecauseNotMeetingBiomeRequirements`.
    Biome,
    /// The stage ladder (`:156-187`): 1 = no NPCs at the current pylon,
    /// 2 = no biome, else not-near.
    NoUsablePylon(u8),
}

/// `HandleTeleportRequest` (`:100-207`) minus the net/chat sides: the gate
/// ladder. `homes` feed the NPC-home checks; `metrics` must be pre-scanned
/// at the DESTINATION pylon; `usable_metrics` is the callback scanning each
/// candidate pylon (the port's SceneMetrics is expensive, so the scan stays
/// the caller's). `player_rect` is the live `(x, y, width, height)` body —
/// the reach comes from it, not from a centre tile (a20-s32-2).
#[allow(clippy::too_many_arguments)]
pub fn handle_teleport_request<F>(
    world: &World,
    pylons: &[PylonInfo],
    info: PylonInfo,
    player_near_pylon: bool,
    player_rect: (f32, f32, f32, f32),
    homes: &[((i32, i32), (f32, f32))],
    downed_plant_boss: bool,
    metrics: &SceneMetrics,
    mut scan: F,
) -> TeleportOutcome
where
    F: FnMut((i16, i16)) -> SceneMetrics,
{
    // The `flag` chain (`:104-188`): the first failed gate wins the message.
    // `:105-112`: the player stands near a pylon.
    if !player_near_pylon {
        return TeleportOutcome::NotNear;
    }
    // `:113-121`: the destination's NPC homes.
    let needed = npcs_needed(info.pylon_type);
    if !does_pylon_have_enough_npcs_around_it(homes, (info.x, info.y), needed) {
        return TeleportOutcome::NotEnoughNPCs;
    }
    // `:122-132`: the temple wall guard — the pre-Golem Lihzahrd wall.
    if !downed_plant_boss
        && info.y as f64 > world.world_surface
        && world
            .tile(info.x as i32, info.y as i32)
            .is_some_and(|t| t.wall == 87)
    {
        return TeleportOutcome::Temple;
    }
    // `:133-144`: the destination's biome gate.
    if !does_pylon_accept_teleportation(metrics, info.pylon_type, info.x as i32, info.y as i32, world) {
        return TeleportOutcome::Biome;
    }
    // `:145-188`: at least one OTHER pylon reachable from here must pass its
    // own gates; the failure stage picks the error key.
    let mut stage = 0u8;
    for p in pylons {
        if !pylon_in_interaction_range_rect(
            (player_rect.0, player_rect.1),
            player_rect.2,
            player_rect.3,
            (p.x as i32, p.y as i32),
        ) {
            continue;
        }
        if stage < 1 {
            stage = 1;
        }
        if does_pylon_have_enough_npcs_around_it(homes, (p.x, p.y), npcs_needed(p.pylon_type)) {
            // `TeleportPylonsSystem.cs:160-166`: the NPC gate passing raises
            // the failure stage to 2 *before* the biome test.
            if stage < 2 {
                stage = 2;
            }
            let m = scan((p.x, p.y));
            if does_pylon_accept_teleportation(&m, p.pylon_type, p.x as i32, p.y as i32, world) {
                return TeleportOutcome::Teleported;
            }
        }
    }
    TeleportOutcome::NoUsablePylon(stage)
}

/// `InTileEntityInteractionRange(x, y, 3, 4, TileReachCheckSettings.Pylons)`
/// (`Player.cs:32310-32317`): the 3×4 pylon body rect is inflated by -1 px
/// (`:32312-32313`), the player's centre is clamped into it
/// (`Utils.ClosestPointInRect`, `Utils.cs:1645-1665`) and floored to a tile
/// (`Utils.cs:1891-1894`), and that tile is tested against the body-derived
/// 60-tile reach (`IsInTileInteractionRange` `Player.cs:32320-32324` ->
/// `TileReachCheckSettings.GetTileRegion` `TileReachCheckSettings.cs:53-62`
/// -> `Collision.InTileBounds` `Collision.cs:3792-3797`). In tile space the
/// body spans `x..=x+2` × `y..=y+3`.
///
/// [`pylon_in_interaction_range_rect`] is the exact shape; this tile-only
/// entry point derives a 16x16 body from the centre tile (the C# player body
/// is 20x42, so the reach can be up to two tiles narrower on the right/bottom
/// edge). Kept for the callers that only hold a tile; the teleport ladder
/// passes the live rect (`handle_teleport_request`'s `player_rect`,
/// `app/clicks.rs::request_pylon_teleport`, a20-s32-2).
pub fn pylon_in_interaction_range(player_tile: (i32, i32), pylon: (i32, i32)) -> bool {
    pylon_in_interaction_range_rect(
        ((player_tile.0 * 16) as f32, (player_tile.1 * 16) as f32),
        16.0,
        16.0,
        pylon,
    )
}

/// The body-rect form of [`pylon_in_interaction_range`] — the C# sequence
/// verbatim: nearest tile from the inflated pylon rect, then membership in the
/// `GetTileRegion` box (inclusive at both ends).
pub fn pylon_in_interaction_range_rect(
    position: (f32, f32),
    width: f32,
    height: f32,
    pylon: (i32, i32),
) -> bool {
    let reach = 60;
    // `Player.cs:32312-32313`: `Rectangle(x*16, y*16, 48, 64).Inflate(-1, -1)`.
    let (x0, x1) = (pylon.0 * 16 + 1, pylon.0 * 16 + 47);
    let (y0, y1) = (pylon.1 * 16 + 1, pylon.1 * 16 + 63);
    // `Utils.ClosestPointInRect` then `ToTileCoordinates` (`(int)v.X >> 4`).
    let nx = ((position.0 + width / 2.0).clamp(x0 as f32, x1 as f32) as i32) >> 4;
    let ny = ((position.1 + height / 2.0).clamp(y0 as f32, y1 as f32) as i32) >> 4;
    // `TileReachCheckSettings.GetTileRegion` (`TileReachCheckSettings.cs:53-62`).
    let lx = (position.0 / 16.0) as i32 - reach;
    let hx = ((position.0 + width) / 16.0).ceil() as i32 - 1 + reach;
    let ly = (position.1 / 16.0) as i32 - reach;
    let hy = ((position.1 + height) / 16.0).ceil() as i32 - 1 + reach;
    // `Collision.InTileBounds` (`Collision.cs:3792-3797`), both ends inclusive.
    nx >= lx && nx <= hx && ny >= ly && ny <= hy
}

/// The network scan (`UpdatePylonsListAndBroadcastChanges`, `:60-85`): the
/// pylon entities off the TE book, the type from the anchor tile's frame.
pub fn scan_pylons(world: &World) -> Vec<PylonInfo> {
    let mut out = Vec::new();
    for e in world.tile_entities.entities() {
        if e.kind != crate::tile_entities::TeKind::TeleportationPylon {
            continue;
        }
        let Some(t) = world.tile(e.x as i32, e.y as i32) else {
            continue;
        };
        if !t.active() || t.kind != 597 {
            continue;
        }
        // `GetPylonStyleFromTile` (`:111-114`): `frameX / 54`, then the
        // unchecked `(TeleportPylonType)style` byte cast (`TETeleportationPylon.cs:177-180`).
        // The low byte survives; real kinds map to their variant and any
        // other byte is stored as `Unknown(raw)` (the C# keeps them in the
        // list and the map layer draws the raw column).
        let pylon_type = PylonType::from_tile_style_raw(t.frame_x as i32 / 54);
        out.push(PylonInfo {
            x: e.x,
            y: e.y,
            pylon_type,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 800, 400)
    }

    fn put_pylon(world: &mut World, x: i32, y: i32, style: i32) {
        let i = world.index(x, y);
        world.tiles[i] = Tile {
            kind: 597,
            frame_x: (style * 54) as i16,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_type_map_and_items_are_verbatim() {
        // `TeleportPylonType.cs:5-17` + `TETeleportationPylon.cs:116-132`:
        // the style IS the type; the items 4876/4875/4916-4921/4951/
        // 5652-5653.
        assert_eq!(PylonType::from_tile_style(0), Some(PylonType::SurfacePurity));
        assert_eq!(PylonType::from_tile_style(7), Some(PylonType::GlowingMushroom));
        assert_eq!(PylonType::from_tile_style(11), None);
        assert_eq!(PylonType::SurfacePurity.item_id(), 4876);
        assert_eq!(PylonType::Jungle.item_id(), 4875);
        assert_eq!(PylonType::GlowingMushroom.item_id(), 4921);
        assert_eq!(PylonType::Shimmer.item_id(), 5653);
        // `GetPylonItemTypeFromTileStyle` switches on the RAW style int
        // (`TETeleportationPylon.cs:116-132`): 256+ and 11 wrap to nothing,
        // they fall to 4876 instead of a byte-truncated real kind.
        assert_eq!(PylonType::item_id_from_tile_style(0), 4876);
        assert_eq!(PylonType::item_id_from_tile_style(1), 4875);
        assert_eq!(PylonType::item_id_from_tile_style(8), 4951);
        assert_eq!(PylonType::item_id_from_tile_style(10), 5653);
        assert_eq!(PylonType::item_id_from_tile_style(11), 4876);
        assert_eq!(PylonType::item_id_from_tile_style(257), 4876);
        assert_eq!(PylonType::item_id_from_tile_style(266), 4876);
    }

    /// c3116 / c3166 / F504 c0736 — `TeleportPylonType : byte`
    /// (`TeleportPylonType.cs:3`) makes the unchecked `(TeleportPylonType)style`
    /// cast (`TETeleportationPylon.cs:177-180`) truncate to the low byte:
    /// `(byte)256 == 0`, `(byte)257 == 1` (Jungle), `(byte)266 == 10`
    /// (Shimmer), `(byte)267 == 11` (an unknown byte kept raw). The network
    /// scan stores the truncated type for real kinds and `Unknown(raw)` for
    /// every other byte (map column, item 4876, default accept).
    #[test]
    fn c3116_pylon_style_cast_truncates_and_unknown_keeps_the_raw_byte() {
        // `from_tile_style` mirrors the byte cast + the 11 real kinds.
        assert_eq!(PylonType::from_tile_style(256), Some(PylonType::SurfacePurity));
        assert_eq!(PylonType::from_tile_style(257), Some(PylonType::Jungle));
        assert_eq!(PylonType::from_tile_style(266), Some(PylonType::Shimmer));
        assert_eq!(PylonType::from_tile_style(267), None, "11 is not a real kind");
        assert_eq!(PylonType::from_tile_style(12), None);
        // `from_tile_style_raw` keeps the low byte on `Unknown`.
        assert_eq!(PylonType::from_tile_style_raw(256), PylonType::SurfacePurity);
        assert_eq!(PylonType::from_tile_style_raw(257), PylonType::Jungle);
        assert_eq!(PylonType::from_tile_style_raw(266), PylonType::Shimmer);
        assert_eq!(PylonType::from_tile_style_raw(267), PylonType::Unknown(11));
        assert_eq!(PylonType::from_tile_style_raw(12), PylonType::Unknown(12));
        assert_eq!(PylonType::from_tile_style_raw(-245), PylonType::Unknown(11));
        // The stored raw byte is what the map layer draws and what
        // `item_id` / `npcs_needed` / the accept switch read.
        assert_eq!(PylonType::Unknown(12).style(), 12);
        assert_eq!(PylonType::Unknown(11).style(), 11);
        assert_eq!(PylonType::Unknown(12).item_id(), 4876);
        assert_eq!(npcs_needed(PylonType::Unknown(12)), 2);
        let metrics = SceneMetrics::new();
        let w = world();
        assert!(does_pylon_accept_teleportation(
            &metrics,
            PylonType::Unknown(12),
            400,
            100,
            &w
        ));
        // The network scan reads `frameX / 54` through the byte cast:
        // 257 -> Jungle (the biome gate applies), 266 -> Shimmer,
        // 12 -> Unknown(12) (map column 12, not the old collapsed 11).
        let mut w2 = world();
        put_pylon(&mut w2, 400, 100, 257);
        put_pylon(&mut w2, 500, 100, 266);
        put_pylon(&mut w2, 600, 100, 12);
        for (x, y) in [(400, 100), (500, 100), (600, 100)] {
            w2.tile_entities
                .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, x, y);
        }
        let pylons = scan_pylons(&w2);
        assert_eq!(pylons.len(), 3);
        let at = |x: i16| pylons.iter().find(|p| p.x == x).unwrap();
        assert_eq!(at(400).pylon_type, PylonType::Jungle);
        assert_eq!(at(500).pylon_type, PylonType::Shimmer);
        assert_eq!(at(600).pylon_type, PylonType::Unknown(12));
        assert_eq!(at(600).pylon_type.style(), 12);
        // Truncated style 257 is Jungle, so the biome gate reads the jungle
        // metric instead of accepting as Unknown.
        let mut jungle = SceneMetrics::new();
        jungle.jungle_tile_count = 140;
        assert!(!does_pylon_accept_teleportation(
            &metrics,
            at(400).pylon_type,
            400,
            100,
            &w2
        ));
        assert!(does_pylon_accept_teleportation(
            &jungle,
            at(400).pylon_type,
            400,
            100,
            &w2
        ));
    }

    #[test]
    fn the_npc_home_check_uses_the_zone_and_100px() {
        // `:224-247`: the homes inside `ZoneScanSize` and < 100 px from the
        // pylon.
        let center = (400i16, 100i16);
        // Two homes within 100 tiles of their NPCs.
        let homes = [
            ((399, 99), (399.5, 99.5)),
            ((402, 103), (402.5, 103.5)),
        ];
        assert!(does_position_have_enough_npcs(&homes, center, 2));
        // An NPC 150 tiles from its home counts out.
        let homes = [
            ((399, 99), (399.5, 99.5)),
            ((402, 103), (552.5, 103.5)),
        ];
        assert!(!does_position_have_enough_npcs(&homes, center, 2));
        // A home outside the ZoneScanSize rect counts out.
        let homes = [
            ((399, 99), (399.5, 99.5)),
            ((490, 100), (490.5, 100.5)),
        ];
        assert!(!does_position_have_enough_npcs(&homes, center, 2));
        // `DoesPositionHaveEnoughNPCs` has no guard: `needed == 0` decrements
        // to -1 and never hits `num == 0` → false (as in C#); the Victory
        // pylon's `<= 0 => true` lives in the wrapper
        // (`DoesPylonHaveEnoughNPCsAroundIt`, `TeleportPylonsSystem.cs:214-222`).
        assert!(!does_position_have_enough_npcs(&[], center, 0));
        assert!(!does_position_have_enough_npcs(&[], center, -1));
        assert!(does_pylon_have_enough_npcs_around_it(&[], center, 0));
        assert!(does_pylon_have_enough_npcs_around_it(&homes, center, 0));
    }

    #[test]
    fn the_biome_gates_match_the_types() {
        let mut metrics = SceneMetrics::new();
        let w = world();
        // The pure surface: the purity pylon works above the surface away
        // from the edges.
        metrics.snow_tile_count = 0;
        assert!(does_pylon_accept_teleportation(
            &metrics, PylonType::SurfacePurity, 400, 100, &w
        ));
        // The snow gate: 1500 snow tiles.
        metrics.snow_tile_count = 1500;
        assert!(does_pylon_accept_teleportation(&metrics, PylonType::Snow, 400, 100, &w));
        assert!(
            !does_pylon_accept_teleportation(&metrics, PylonType::SurfacePurity, 400, 100, &w),
            "a biome at the spot claims the purity pylon"
        );
        // The jungle gate: 140 tiles.
        metrics.snow_tile_count = 0;
        metrics.jungle_tile_count = 140;
        assert!(does_pylon_accept_teleportation(&metrics, PylonType::Jungle, 400, 100, &w));
        assert!(!does_pylon_accept_teleportation(&metrics, PylonType::Snow, 400, 100, &w));
        // The beach edges: inside the 380-tile bands above the surface.
        metrics.jungle_tile_count = 0;
        assert!(does_pylon_accept_teleportation(&metrics, PylonType::Beach, 300, 100, &w));
        assert!(!does_pylon_accept_teleportation(&metrics, PylonType::Beach, 400, 100, &w));
        // The underworld depth.
        assert!(does_pylon_accept_teleportation(
            &metrics, PylonType::Underworld, 400, 250, &w
        ));
        assert!(!does_pylon_accept_teleportation(
            &metrics, PylonType::Underworld, 400, 100, &w
        ));
    }

    #[test]
    fn the_teleport_ladder_walks_the_gates() {
        let mut w = world();
        // Two pylons: the snow one far away, the purity one near the player.
        put_pylon(&mut w, 400, 100, 6); // snow
        put_pylon(&mut w, 500, 100, 0); // purity
        w.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 400, 100);
        w.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 500, 100);
        let pylons = scan_pylons(&w);
        assert_eq!(pylons.len(), 2);
        // The destination snow pylon without snow tiles → Biome (the NPC
        // gate passes on two at-home townsfolk).
        let metrics = SceneMetrics::new();
        let homes = [
            ((400, 102), (400.5, 102.5)),
            ((401, 102), (401.5, 102.5)),
        ];
        let outcome = handle_teleport_request(
            &w,
            &pylons,
            pylons[0],
            true,
            (8000.0, 1600.0, 20.0, 42.0),
            &homes,
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::Biome);
        // The empty home list → NotEnoughNPCs first (the C# gate order).
        let outcome = handle_teleport_request(
            &w,
            &pylons,
            pylons[0],
            true,
            (8000.0, 1600.0, 20.0, 42.0),
            &[],
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::NotEnoughNPCs);
        // Not near a pylon at all → NotNear (the first gate wins before
        // the NPC check — the C#'s  chain).
        let outcome = handle_teleport_request(
            &w,
            &pylons,
            pylons[0],
            false,
            (8000.0, 1600.0, 20.0, 42.0),
            &[],
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::NotNear);
        // The success path (`:145-188`): the destination purity pylon passes
        // its gates and sits in range with two at-home NPCs, no biome tiles →
        // Teleported (the break out of the stage loop).
        let mut w3 = world();
        put_pylon(&mut w3, 400, 100, 0); // purity
        w3.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 400, 100);
        let pylons3 = scan_pylons(&w3);
        assert_eq!(pylons3.len(), 1);
        let homes3 = [
            ((399, 102), (399.5, 102.5)),
            ((401, 102), (401.5, 102.5)),
        ];
        let outcome = handle_teleport_request(
            &w3,
            &pylons3,
            pylons3[0],
            true,
            (6400.0, 1600.0, 20.0, 42.0),
            &homes3,
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::Teleported);
        // Stage 1 (`:181-186`): the only in-range pylon has no NPC homes (the
        // Victory destination needs none, so the pre-loop gates pass) →
        // NoUsablePylon(1).
        let mut w4 = world();
        put_pylon(&mut w4, 700, 100, 8); // victory destination, out of range
        put_pylon(&mut w4, 400, 100, 6); // snow in range, no homes
        w4.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 700, 100);
        w4.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 400, 100);
        let pylons4 = scan_pylons(&w4);
        assert_eq!(pylons4.len(), 2);
        let victory4 = *pylons4
            .iter()
            .find(|p| p.x == 700)
            .expect("the victory destination");
        let outcome = handle_teleport_request(
            &w4,
            &pylons4,
            victory4,
            true,
            (6400.0, 1600.0, 20.0, 42.0),
            &[],
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::NoUsablePylon(1));
        // Stage 2 (`:160-176`): the in-range snow pylon has its two homes but
        // fails its biome gate → NoUsablePylon(2).
        let homes4 = [
            ((399, 102), (399.5, 102.5)),
            ((401, 102), (401.5, 102.5)),
        ];
        let outcome = handle_teleport_request(
            &w4,
            &pylons4,
            victory4,
            true,
            (6400.0, 1600.0, 20.0, 42.0),
            &homes4,
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::NoUsablePylon(2));
        // The temple wall below the surface → Temple.
        let mut w2 = world();
        put_pylon(&mut w2, 400, 300, 0);
        let i = w2.index(400, 300);
        w2.tiles[i].wall = 87;
        w2.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 400, 300);
        let pylons2 = scan_pylons(&w2);
        assert_eq!(pylons2.len(), 1);
        let homes = [
            ((400, 302), (400.5, 302.5)),
            ((401, 302), (401.5, 302.5)),
        ];
        let outcome = handle_teleport_request(
            &w2,
            &pylons2,
            pylons2[0],
            true,
            (8000.0, 1600.0, 20.0, 42.0),
            &homes,
            false,
            &metrics,
            |_| SceneMetrics::new(),
        );
        assert_eq!(outcome, TeleportOutcome::Temple);
    }

    #[test]
    fn the_network_scan_reads_the_styles() {
        let mut w = world();
        put_pylon(&mut w, 400, 100, 1); // jungle
        put_pylon(&mut w, 500, 100, 8); // victory
        w.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 400, 100);
        w.tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 500, 100);
        let pylons = scan_pylons(&w);
        assert_eq!(pylons.len(), 2);
        assert_eq!(pylons[0].pylon_type, PylonType::Jungle);
        assert_eq!(pylons[1].pylon_type, PylonType::Victory);
        assert_eq!((pylons[0].x, pylons[0].y), (400, 100));
    }

    #[test]
    fn the_near_a_pylon_region_follows_the_body_rect() {
        // `TileReachCheckSettings.GetTileRegion` (`TileReachCheckSettings.cs:53-62`):
        // a 20x42 body at (100, 100) reaches `ceil((100+20)/16)-1+60 = 67` in X
        // and `ceil((100+42)/16)-1+60 = 68` in Y; the centre tile (6, 6) alone
        // only reaches 66 on both axes.
        let mut w = world();
        put_pylon(&mut w, 67, 68, 0);
        assert!(is_player_near_a_pylon(&w, (100.0, 100.0), 20.0, 42.0));
        assert!(is_player_near_a_pylon_rect(&w, (100.0, 100.0), 20.0, 42.0));
        // One tile past the body-derived window still misses.
        let mut w2 = world();
        put_pylon(&mut w2, 68, 68, 0);
        assert!(!is_player_near_a_pylon(&w2, (100.0, 100.0), 20.0, 42.0));
        assert!(!is_player_near_a_pylon_rect(&w2, (100.0, 100.0), 20.0, 42.0));
    }
}
