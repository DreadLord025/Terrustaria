//! The entity `Lighting.AddLight` sources (`S1-E-5`).
//!
//! C# `Lighting.AddLight` has two gate shapes. The gated
//! `Lighting.AddLight(int i, int j, float r, float g, float b)` overload
//! (`Lighting.cs:161-167`) — and the `Vector2` overloads that delegate to it
//! (`Lighting.cs:139-147`, `:155-159`) — append to the active engine's
//! per-frame list behind `!Main.gamePaused && Main.netMode != 2`
//! (`Lighting.cs:163`). The 4-arg `AddLight(int i, int j, int torchID, float
//! lightAmount)` overload (`Lighting.cs:149-153`, used by the dust sources)
//! calls `_activeEngine.AddLight` directly with NO pause / netMode gate.
//! `LightingEngine.ApplyPerFrameLights` then max-merges that list onto the
//! working light map (`LightingEngine.cs:211-238`) **in the same update it was
//! filled** — the swap runs inside that pass, at its end. [`EntityLights`] is
//! that pair of lists.
//!
//! Ported here: `WorldItem.UpdateItem_VisualEffects`'s RNG-free `AddLight`
//! arms (`WorldItem.cs:1333-1680`) and `UpdateShimmer`'s shimmered glow
//! (`WorldItem.cs:491`, W4-g20 — [`shimmer_light`]). The `Main.rand`-drawing flicker arms and
//! the `Main.essScale` fragment arms (`:1223-1323`) live in
//! [`crate::item_lights`] and feed the same list from the fixed step (their
//! draws ride the `UpdateItems` stream); the dust-gated arms (116, 501 and
//! the `% 12` halves of 75/`BossBag`) landed in [`crate::item_dust`] (W4-g15)
//! — their light halves stay here / in `item_lights`, the dust halves there.
//!
//! The NPC family (`npc_lights.rs::npc_light`, `NPC.AI`'s aiStyle-8 light
//! tail) and the Player family (`player_lights.rs::player_lights`, the
//! buff/accessory/held-item arms) feed the **same** [`EntityLights`] pair —
//! there is one list pair per engine in the C#, not one per source family.
//! All feeds run in the frame pass (`app/frame/draw.rs`) and share the
//! tile-anchor helpers below.

use glam::Vec2;
use tr_core::lighting::{DynamicLight, LightParams};
use tr_core::TILE_PX;

use crate::itemdata::ItemDef;

/// `ItemID.Sets.Torches` (`ItemID.cs:1196`).
pub(crate) const TORCHES: &[u16] = &[
    8, 427, 3004, 523, 433, 429, 974, 1333, 1245, 3114, 430, 3045, 428, 2274, 431, 432, 4383, 4384,
    4385, 4386, 4387, 4388, 5293, 5353,
];

/// `ItemID.Sets.WaterTorches` (`ItemID.cs:1198`).
pub(crate) const WATER_TORCHES: &[u16] = &[523, 1333, 4384];

/// `ItemID.Sets.BossBag` (`ItemID.cs:1213`).
pub(crate) const BOSS_BAG: &[u16] = &[
    3318, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327, 3328, 3329, 3330, 3331, 3332, 3860,
    3861, 3862, 4782, 4957, 5111,
];

/// `Item.createTile` for a torch (`TileID.Torches = 4`).
const TILE_TORCHES: u16 = 4;

/// The per-frame `AddLight` list pair (`LightingEngine.cs:35-37`,
/// `_perFrameLights` / `_oldPerFrameLights`).
///
/// [`Self::end_frame`] is the `Utils.Swap` + `Clear` + stamp that closes
/// `LightingEngine.ApplyPerFrameLights` (`LightingEngine.cs:211-238`), and it
/// runs **before** the light pass reads [`Self::visible`] — so the pass sees
/// THIS update's sources, not the previous one's. The C# normal case is the
/// same one: `_perFrameLights` is the list it applies; `_oldPerFrameLights`
/// is used when no update elapsed since the last pass (a second pass in the
/// same update, or a paused frame, `LightingEngine.cs:214-217`).
#[derive(Default)]
pub(crate) struct EntityLights {
    current: Vec<DynamicLight>,
    previous: Vec<DynamicLight>,
    /// `Main.gamePaused`, sampled once per frame before the feeds
    /// ([`Self::set_frame`]). While set, [`Self::add`] drops sources like
    /// `Lighting.AddLight`'s `!Main.gamePaused` gate (`Lighting.cs:163`) on
    /// the gated `(i,j,r,g,b)` overload family; the 4-arg torchID overload
    /// (`Lighting.cs:149-153`) has no such gate.
    paused: bool,
    /// `Main.GameUpdateCount`, sampled once per frame with [`Self::set_frame`].
    update_count: u32,
    /// `LightingEngine._perFrameLightSwapUpdateCount` (`LightingEngine.cs:33`).
    swap_update_count: u32,
    /// `CaptureManager.Instance.IsCapturing`, sampled with [`Self::set_frame`].
    capturing: bool,
    /// `false` until [`Self::set_frame`] samples the C# clock: untracked
    /// instances (unit tests, the pure feeders) keep the plain swap-every-
    /// `end_frame` behaviour and skip the `<= 8` freshness window.
    tracked: bool,
}

impl EntityLights {
    /// Sample the per-frame inputs of `AddLight` / `ApplyPerFrameLights`:
    /// `Main.gamePaused`, `Main.GameUpdateCount` and
    /// `CaptureManager.Instance.IsCapturing`. The port has no server-side
    /// draw, so `Lighting.cs:163`'s `netMode == 2` half needs no arm (and note
    /// it gates only the `(i,j,r,g,b)` overload plus the `Vector2` forms that
    /// delegate to it; the 4-arg `(i,j,torchID,lightAmount)` overload at
    /// `Lighting.cs:149-153` calls the engine directly with no gate).
    pub(crate) fn set_frame(&mut self, paused: bool, update_count: u32, capturing: bool) {
        self.paused = paused;
        self.update_count = update_count;
        self.capturing = capturing;
        self.tracked = true;
    }

    /// `ILightingEngine.AddLight` (`LightingEngine.cs:51-57`): append one
    /// source. `Lighting.AddLight`'s `!Main.gamePaused` gate (`Lighting.cs:163`)
    /// is applied here through [`Self::set_frame`]; the `netMode == 2` half
    /// has no port analogue (no server-side draw). Only the gated
    /// `(i,j,r,g,b)` overload family (`Lighting.cs:161-167`, plus the
    /// `Vector2` overloads that call it) is modelled — the 4-arg
    /// `(i,j,torchID,lightAmount)` overload (`Lighting.cs:149-153`, the dust
    /// sources) bypasses the pause gate in C#. Once [`Self::set_frame`]
    /// supplies the clock, the C# freshness window (`Main.GameUpdateCount -
    /// _perFrameLightSwapUpdateCount <= 8`, `LightingEngine.cs:53`) drops
    /// late sources too.
    pub(crate) fn add(&mut self, x: i32, y: i32, rgb: [f32; 3]) {
        if self.paused {
            return;
        }
        if self.tracked && self.update_count.wrapping_sub(self.swap_update_count) > 8 {
            return;
        }
        self.current.push(DynamicLight { x, y, rgb });
    }

    /// The list the light pass consumes: C# `_perFrameLights` normally
    /// (`LightingEngine.cs:213`), `_oldPerFrameLights` (`previous`) when no
    /// update elapsed since the last pass (`:214-217`), and `_perFrameLights`
    /// again while a capture holds the swap back (`:229-237`).
    pub(crate) fn visible(&self) -> &[DynamicLight] {
        if self.tracked && self.capturing && self.update_count != self.swap_update_count {
            &self.current
        } else {
            &self.previous
        }
    }

    /// `LightingEngine.Clear`'s per-frame list clear (`LightingEngine.cs:59-66`,
    /// the `Lighting.Clear` arm `BlackFadeCameraTeleport` runs, `Main.cs:64269`),
    /// including the zeroed `_perFrameLightSwapUpdateCount` stamp.
    pub(crate) fn clear(&mut self) {
        self.current.clear();
        self.previous.clear();
        self.swap_update_count = 0;
    }

    /// `ApplyPerFrameLights`' tail (`LightingEngine.cs:229-237`): the
    /// `Utils.Swap` + `Clear` + `_perFrameLightSwapUpdateCount` stamp.
    /// While `Main.gamePaused` the frozen `GameUpdateCount` keeps the C# on
    /// the `_oldPerFrameLights` arm (`:214-217`) — no swap, no stamp — so the
    /// last unpaused list stays visible. While `CaptureManager.Instance
    /// .IsCapturing` (`:229-237`) the C# skips the whole tail (no swap, no
    /// clear, no stamp).
    pub(crate) fn end_frame(&mut self) {
        if self.paused {
            self.current.clear();
            return;
        }
        if self.tracked && self.capturing {
            return;
        }
        if self.tracked && self.update_count == self.swap_update_count {
            // `list = _oldPerFrameLights` (`:214-217`), then only
            // `_perFrameLights.Clear()` (`:235`) — the stamp is unchanged.
            self.current.clear();
            return;
        }
        std::mem::swap(&mut self.current, &mut self.previous);
        self.current.clear();
        if self.tracked {
            self.swap_update_count = self.update_count;
        }
    }

    /// The `lights` half of the light-map cache key (`LightKey::lights`): every
    /// cell and colour of the list the pass will read. Two frames with the same
    /// key produce the same map.
    pub(crate) fn key(&self) -> u64 {
        lights_key(self.visible())
    }
}

/// FNV-1a over every `(x, y, rgb)` of a `Lighting.AddLight` source list — the
/// shared cache key for the engine's per-frame lists ([`EntityLights`] and the
/// tree-canopy `DrawTrees` sources, `TileDrawing.cs:8287-8402`, the loop inside
/// `DrawTrees` at `:8211`).
pub(crate) fn lights_key(lights: &[DynamicLight]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for l in lights {
        for v in [l.x as u32, l.y as u32, l.rgb[0].to_bits(), l.rgb[1].to_bits(), l.rgb[2].to_bits()] {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}

/// Where the C# reads the light's tile x from. The forms are **not**
/// interchangeable for negative coordinates (`(int)(v/16)` truncates the
/// quotient, `(int)v / 16` truncates first). Shared with the NPC family
/// (`npc_lights.rs`) — one anchor vocabulary for every `AddLight` source.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum XAnchor {
    /// `(int)((position.X + width / 2f) / 16f)` — the common arm.
    Center,
    /// `(int)((position.X + width) / 16f)` — the right edge.
    Right,
    /// `(int)Center.X / 16` — truncate before dividing.
    CenterTruncated,
    /// `base.Top` (`Entity.cs:86-91`): `(position.X + width / 2f,
    /// position.Y)`, then the `Lighting.AddLight(Vector2, ...)` overload's
    /// `(int)(v / 16f)` per axis (`Lighting.cs:144-147`) — centre x, top y,
    /// truncate the quotient.
    Top,
}

#[inline]
pub(crate) fn tile_x(pos: Vec2, size: f32, anchor: XAnchor) -> i32 {
    match anchor {
        XAnchor::Center | XAnchor::Top => ((pos.x + size / 2.0) / TILE_PX) as i32,
        XAnchor::Right => ((pos.x + size) / TILE_PX) as i32,
        XAnchor::CenterTruncated => (pos.x + size / 2.0) as i32 / 16,
    }
}

#[inline]
pub(crate) fn tile_y(pos: Vec2, size: f32, anchor: XAnchor) -> i32 {
    match anchor {
        XAnchor::CenterTruncated => (pos.y + size / 2.0) as i32 / 16,
        XAnchor::Top => (pos.y / TILE_PX) as i32,
        _ => ((pos.y + size / 2.0) / TILE_PX) as i32,
    }
}

/// `Player.UpdateBuffs`' Shine arm (`Player.cs:10068-10071`, S1-E-7 wave A):
/// `Lighting.AddLight((int)(position.X + width / 2) / 16, (int)(position.Y +
/// height / 2) / 16, 0.8f, 0.95f, 1f)` while buff 11 is held. The C# truncates
/// the centre coordinate to int BEFORE the /16 (`XAnchor::CenterTruncated`);
/// `Player.Center` is `position + size/2` per axis.
///
/// The slot lookup includes the expiry tick: `UpdateBuffs` skips only slots
/// whose `buffTime <= 0` BEFORE the decrement (`Player.cs:9940-9949`), so the
/// 1 → 0 tick still runs the Shine arm (`find_buff_index` requires
/// `buff_time >= 1` and drops it). A live slot with `buff_type <= 0` — or a
/// stale slot already marked `-1` by `update_buffs_tick` — is still rejected
/// (c0622). The fixed `Player::update` samples this right after
/// `update_buffs_tick` (before `remove_expired_buffs` and the movement block,
/// at the pre-movement centre) into `Player::shine_light`, which the frame
/// feed replays.
pub(crate) fn shine_light(p: &crate::player::Player) -> Option<(i32, i32, [f32; 3])> {
    let slot = p.buffs.find_buff_slot_including_expired(11)?;
    if p.buffs.buff_type[slot] <= 0 || p.buffs.buff_time[slot] < 0 {
        return None;
    }
    let (cx, cy) = p.center();
    Some((cx as i32 / 16, cy as i32 / 16, [0.8, 0.95, 1.0]))
}

/// `WorldItem.UpdateShimmer`'s shimmered glow (`WorldItem.cs:491`, W4-g20):
/// `Lighting.AddLight(base.Center, (1f - shimmerTime) * 0.8f, …)` — a white
/// light that fades as the transformed drop's ramp dries back to 0. The C#
/// reads `shimmerTime` BEFORE the `:527-554` ramp update and adds the light
/// inside `UpdateShimmer` (the fixed step, before `MoveInWorld`); the items
/// pass feeds it from that step with the pre-ramp snapshot of `shimmered`,
/// `shimmerTime` and the position (`world_sim/items.rs`). The
/// `AddLight(Vector2, …)` overload truncates the quotient per axis
/// (`Lighting.cs:144-147`, `XAnchor::Center`). RNG-free *here*: the `Next(30)`
/// dust branch ahead of it (`:468-490`) rides the fixed step as
/// [`crate::item_dust::shimmered_sparkle`] (`world_sim/items.rs:931-939`,
/// inside the `!was_grabbed && shimmered` arm), so this light half feeds from
/// the same fixed step (the `UpdateItems` stream, right after
/// `shimmer_phase`) with the pre-ramp snapshot, before `item_light` on the
/// frame pass.
pub(crate) fn shimmer_light(
    shimmered: bool,
    shimmer_time: f32,
    pos: Vec2,
    size: f32,
) -> Option<(i32, i32, [f32; 3])> {
    if !shimmered {
        return None;
    }
    let v = (1.0 - shimmer_time) * 0.8;
    Some((
        tile_x(pos, size, XAnchor::Center),
        tile_y(pos, size, XAnchor::Center),
        [v, v, v],
    ))
}

/// `WorldItem.UpdateItem_VisualEffects` (`WorldItem.cs:1221-1681`): the
/// `AddLight` source this drop contributes this tick, or `None`.
///
/// `pos` is the drop's top-left and `size` its box side (the port's items are
/// uniformly `SIZE`×`SIZE`, `item.rs:151`; C# reads `width`/`height`, equal for
/// a dropped item). `wet` is `base.wet` (`WorldItem.cs:882-893`).
pub(crate) fn item_light(
    def: &ItemDef,
    pos: Vec2,
    size: f32,
    wet: bool,
    p: &LightParams,
) -> Option<(i32, i32, [f32; 3])> {
    let kind = def.id;
    let mut x = XAnchor::Center;
    let mut y = XAnchor::Center;
    let rgb: [f32; 3];

    // The arm order is `WorldItem.cs:1333-1680`, verbatim; the rand/essScale
    // head (`:1223-1331`) is `crate::item_lights::rand_light`, fed from the
    // fixed step so its draws ride the `UpdateItems` stream.
    if kind == 3822 {
        // `:1335` — `AddLight(base.Center, 0.1f, 0.3f, 0.1f)`.
        rgb = [0.1, 0.3, 0.1];
    } else if kind == 1970 {
        rgb = [0.75, 0.0, 0.75]; // `:1339`
    } else if kind == 1972 {
        rgb = [0.0, 0.0, 0.75]; // `:1343`
    } else if kind == 1971 {
        rgb = [0.75, 0.75, 0.0]; // `:1347`
    } else if kind == 1973 {
        rgb = [0.0, 0.75, 0.0]; // `:1351`
    } else if kind == 1974 {
        rgb = [0.75, 0.0, 0.0]; // `:1355`
    } else if kind == 1975 {
        rgb = [0.75, 0.75, 0.75]; // `:1359`
    } else if kind == 1976 {
        rgb = [0.75, 0.375, 0.0]; // `:1363`
    } else if kind == 2679 {
        rgb = [0.6, 0.0, 0.6]; // `:1367`
    } else if kind == 2687 {
        rgb = [0.0, 0.0, 0.6]; // `:1371`
    } else if kind == 2689 {
        rgb = [0.6, 0.6, 0.0]; // `:1375`
    } else if kind == 2683 {
        rgb = [0.0, 0.6, 0.0]; // `:1379`
    } else if kind == 2685 {
        rgb = [0.6, 0.0, 0.0]; // `:1383`
    } else if kind == 2681 {
        rgb = [0.6, 0.6, 0.6]; // `:1387`
    } else if kind == 2677 {
        rgb = [0.6, 0.375, 0.0]; // `:1391`
    } else if kind == 105 {
        // `:1393-1399` — the plain torch, only while dry.
        if wet {
            return None;
        }
        rgb = [1.0, 0.95, 0.8];
    } else if kind == 2701 {
        rgb = [0.7, 0.65, 0.55]; // `:1402`
    } else if def.tile == Some(TILE_TORCHES) {
        // `:1404-1411` — `(!wet && Torches[type]) || WaterTorches[type]`,
        // coloured by `Lighting.AddLight(base.Center, placeStyle)`
        // (`Lighting.cs:155-158`): `TorchID.TorchColor(placeStyle)` at full
        // amount, positioned by `(int)Center.X / 16` — truncate, then divide.
        let torch = TORCHES.contains(&kind);
        let water = WATER_TORCHES.contains(&kind);
        if !((!wet && torch) || water) {
            return None;
        }
        x = XAnchor::CenterTruncated;
        y = XAnchor::CenterTruncated;
        rgb = tr_core::tile_light::torch_color(def.place_style, p);
    } else if kind == 3114 {
        if wet {
            return None; // `:1412-1418`
        }
        rgb = [1.0, 0.0, 1.0];
    } else if kind == 1245 {
        if wet {
            return None; // `:1419-1425`
        }
        rgb = [1.0, 0.5, 0.0];
    } else if kind == 433 {
        if wet {
            return None; // `:1426-1432`
        }
        // `0.5*demonTorch + 1*(1-demonTorch)`, `0.3`,
        // `1*demonTorch + 0.5*(1-demonTorch)`.
        let d = p.demon_torch;
        rgb = [0.5 * d + (1.0 - d), 0.3, d + 0.5 * (1.0 - d)];
    } else if kind == 523 {
        rgb = [0.85, 1.2, 0.7]; // `:1435`
    } else if kind == 974 {
        if wet {
            return None; // `:1437-1443`
        }
        rgb = [0.75, 0.85, 1.4];
    } else if kind == 1333 {
        rgb = [1.25, 1.25, 0.7]; // `:1446`
    } else if kind == 4383 {
        if wet {
            return None; // `:1448-1454`
        }
        rgb = [1.4, 0.85, 0.55];
    } else if kind == 5293 {
        if wet {
            return None; // `:1455-1461`
        }
        rgb = [0.25, 0.65, 1.0];
    } else if kind == 5353 {
        if wet {
            return None; // `:1462-1468`
        }
        rgb = [0.81, 0.72, 1.0];
    } else if kind == 4384 {
        rgb = [0.25, 1.3, 0.8]; // `:1471`
    } else if kind == 3045 {
        // `:1475` — the disco torch.
        rgb = [
            p.disco[0] as f32 / 255.0,
            p.disco[1] as f32 / 255.0,
            p.disco[2] as f32 / 255.0,
        ];
    } else if kind == 3004 {
        rgb = [0.95, 0.65, 1.3]; // `:1479`
    } else if kind == 2274 {
        if wet {
            return None; // `:1481-1490`
        }
        rgb = [0.75, 1.3499999, 1.5];
    } else if (427..=432).contains(&kind) {
        if wet {
            return None; // `:1491-1537`
        }
        // `num16 = type - 426`, then the six fixed rows.
        rgb = match kind - 426 {
            1 => [0.1, 0.2, 1.1],
            2 => [1.0, 0.1, 0.1],
            3 => [0.0, 1.0, 0.1],
            4 => [0.9, 0.0, 0.9],
            5 => [1.3, 1.3, 1.3],
            6 => [0.9, 0.9, 0.0],
            _ => return None,
        };
    } else if [2777, 2778, 2779, 2780, 2781, 2760, 2761, 2762, 3524].contains(&kind) {
        rgb = [0.4, 0.16, 0.36]; // `:1540`
    } else if [2772, 2773, 2774, 2775, 2776, 2757, 2758, 2759, 3523].contains(&kind) {
        rgb = [0.0, 0.36, 0.4]; // `:1544`
    } else if [2782, 2783, 2784, 2785, 2786, 2763, 2764, 2765, 3522].contains(&kind) {
        rgb = [0.5, 0.25, 0.05]; // `:1548`
    } else if [3462, 3463, 3464, 3465, 3466, 3381, 3382, 3383, 3525].contains(&kind) {
        rgb = [0.3, 0.3, 0.2]; // `:1552`
    } else if kind == 41 {
        if wet {
            return None; // `:1554-1560`
        }
        x = XAnchor::Right;
        rgb = [1.0, 0.75, 0.55];
    } else if kind == 988 {
        if wet {
            return None; // `:1561-1567`
        }
        x = XAnchor::Right;
        rgb = [0.35, 0.65, 1.0];
    } else if kind == 1326 {
        x = XAnchor::CenterTruncated; // `:1570` — `(int)Center.X / 16`
        y = XAnchor::CenterTruncated;
        rgb = [1.0, 0.1, 0.8];
    } else if kind == 5335 {
        x = XAnchor::CenterTruncated; // `:1574`
        y = XAnchor::CenterTruncated;
        rgb = [0.85, 0.1, 0.8];
    } else if (5140..=5146).contains(&kind) {
        // `:1576-1620` — the seven biome-torch multipliers on a white base.
        let (mut r, mut g, mut b) = (1.0f32, 1.0f32, 1.0f32);
        match kind {
            5140 => {
                r *= 0.9;
                g *= 0.8;
                b *= 0.1;
            }
            5141 => {
                r *= 0.25;
                g *= 0.1;
                b *= 0.0;
            }
            5142 => {
                r *= 0.0;
                g *= 0.25;
                b *= 0.0;
            }
            5143 => {
                r *= 0.0;
                g *= 0.16;
                b *= 0.34;
            }
            5144 => {
                r *= 0.3;
                g *= 0.0;
                b *= 0.17;
            }
            5145 => {
                r *= 0.3;
                g *= 0.0;
                b *= 0.35;
            }
            _ => {
                r *= p.disco[0] as f32 / 255.0;
                g *= p.disco[1] as f32 / 255.0;
                b *= p.disco[2] as f32 / 255.0;
            }
        }
        x = XAnchor::Right;
        rgb = [r, g, b];
    } else if kind == 282 {
        x = XAnchor::Right;
        rgb = [0.7, 1.0, 0.8]; // `:1623`
    } else if kind == 286 {
        x = XAnchor::Right;
        rgb = [0.7, 0.8, 1.0]; // `:1627`
    } else if kind == 3112 {
        x = XAnchor::Right;
        rgb = [1.0, 0.6, 0.85]; // `:1631`
    } else if kind == 4776 {
        x = XAnchor::Right;
        rgb = [0.7, 0.0, 1.0]; // `:1635`
    } else if kind == 3002 {
        x = XAnchor::Right;
        rgb = [1.05, 0.95, 0.55]; // `:1639`
    } else if kind == 5643 {
        x = XAnchor::Right;
        rgb = [
            p.disco[0] as f32 / 255.0, // `:1646`
            p.disco[1] as f32 / 255.0,
            p.disco[2] as f32 / 255.0,
        ];
    } else if kind == 331 {
        x = XAnchor::Right;
        rgb = [0.55, 0.75, 0.6]; // `:1650`
    } else if kind == 183 {
        x = XAnchor::Right;
        rgb = [0.15, 0.45, 0.9]; // `:1654`
    } else if kind == 75 {
        // `:1658` — the light half; the `timeSinceItemSpawned % 12` dust half
        // rides `item_dust::fallen_star_sparkle` (W4-g15).
        x = XAnchor::Right;
        rgb = [0.8, 0.7, 0.1];
    } else if BOSS_BAG.contains(&kind) {
        // `:1668-1670` — the light half; the dust half rides
        // `item_dust::boss_bag_sparkle` (W4-g15).
        x = XAnchor::Right;
        rgb = [0.4, 0.4, 0.4];
    } else {
        return None;
    }

    Some((tile_x(pos, size, x), tile_y(pos, size, y), rgb))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real generated row for `id` — the test must run against the shipped
    /// `createTile`/`placeStyle` values, not a hand-built stand-in.
    fn def(id: u16) -> ItemDef {
        *crate::registry::get(id).expect("id is in the item table")
    }

    fn params() -> LightParams {
        let mut p = LightParams::default();
        p.demon_torch = 1.0;
        p.disco = [255, 0, 0];
        p
    }

    #[test]
    fn s1_e_7a_shine_lights_the_players_center_tile() {
        // `Player.cs:10068-10071`: the truncating `/16` anchor — centre
        // (170.9, 661.0) → (170/16, 661/16) = (10, 41), NOT (10, 41) via the
        // quotient form (170.9/16 = 10.68 → 10 the same, but 661/16 = 41.3 →
        // 41 vs (int)661/16 = 41 — the negative/edge case differs; the
        // truncation is pinned by construction).
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        assert!(shine_light(&p).is_none(), "no buff, no light");
        p.buffs.add_buff(11, 600);
        p.x = 160.9;
        p.y = 640.0;
        let (x, y, rgb) = shine_light(&p).expect("Shine emits");
        let (cx, cy) = p.center();
        assert_eq!((x, y), (cx as i32 / 16, cy as i32 / 16));
        assert_eq!(rgb, [0.8, 0.95, 1.0]);
    }

    #[test]
    fn shine_keeps_the_expiry_tick_slot() {
        // `Player.cs:9942-9949`: the `buffTime <= 0` skip runs BEFORE the
        // decrement, so the 1 → 0 tick still holds the slot and runs the
        // Shine arm (`:10068-10071`). `find_buff_index` (time >= 1) drops
        // that tick; the slot-including-expired lookup keeps it (c0622).
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.buffs.add_buff(11, 1);
        p.buffs.update_buffs_tick();
        assert_eq!(p.buffs.buff_type[0], 11);
        assert_eq!(p.buffs.buff_time[0], 0);
        assert!(p.buffs.find_buff_index(11).is_none());
        let (x, y, rgb) = shine_light(&p).expect("the expiry tick still emits");
        let (cx, cy) = p.center();
        assert_eq!((x, y), (cx as i32 / 16, cy as i32 / 16));
        assert_eq!(rgb, [0.8, 0.95, 1.0]);
        // A cleared slot (type 0) still emits nothing.
        p.buffs.del_buff(0);
        assert!(shine_light(&p).is_none());
    }

    #[test]
    fn shine_lights_through_the_production_update_on_the_expiry_tick() {
        // c5453/c5454 — `Player.Update` runs `UpdateBuffs` (`Player.cs:25747`,
        // Shine arm `:10068-10071`) before the expired-buff purge
        // (`:25791-25797`), so the 1 → 0 tick still emits; the next tick is
        // dark. The fixed tick stores the source in `Player::shine_light`.
        let w = tr_core::World::new("t".into(), 64, 800);
        let mut p = crate::player::Player::spawn(&w);
        p.buffs.add_buff(11, 1);
        p.update(&w, crate::player::PlayerInput::default());
        let (x, y, rgb) = p.shine_light.expect("the expiry tick still emits");
        let (cx, cy) = p.center();
        assert_eq!((x, y), (cx as i32 / 16, cy as i32 / 16));
        assert_eq!(rgb, [0.8, 0.95, 1.0]);
        p.update(&w, crate::player::PlayerInput::default());
        assert!(p.shine_light.is_none(), "the purged buff no longer emits");
    }

    #[test]
    fn a_dry_torch_item_lights_its_center_tile() {
        // Id 1970 at world (160, 176) with the 16 px box: center x = 168,
        // 168 / 16 = 10.5 -> tile 10; center y = 184, / 16 = 11.5 -> tile 11.
        let (x, y, rgb) = item_light(&def(1970), Vec2::new(160.0, 176.0), 16.0, false, &params())
            .expect("a dry 1970 emits light");
        assert_eq!((x, y), (10, 11));
        assert_eq!(rgb, [0.75, 0.0, 0.75]);
    }

    #[test]
    fn a_wet_torch_item_goes_dark_while_a_water_torch_stays_lit() {
        let p = params();
        // 105 is gated on `!base.wet` (`WorldItem.cs:1395`).
        assert!(item_light(&def(105), Vec2::ZERO, 16.0, true, &p).is_none());

        // 523 (Cursed Torch) also has a `type == 523` arm at `:1433`, but it is
        // **unreachable**: `createTile == 4` matches first at `:1404`, so the
        // item takes the torch-colour path. `WaterTorches` (`ItemID.cs:1198`)
        // skips the wet gate there, so a wet 523 still lights.
        let water = def(523);
        assert_eq!(water.tile, Some(TILE_TORCHES));
        let lit = item_light(&water, Vec2::ZERO, 16.0, true, &p).expect("water torch stays lit");
        // `placeStyle` 8 -> `TORCH_LIGHT[8]` = `[1.0, 1.6, 0.5]`.
        assert_eq!(lit.2, [1.0, 1.6, 0.5]);
    }

    #[test]
    fn a_plain_torch_in_water_goes_dark() {
        // 8 is a `Torches` row but not a `WaterTorches` one, so `:1407`'s
        // `(!wet && Torches) || WaterTorches` fails under water.
        assert_eq!(def(8).tile, Some(TILE_TORCHES));
        assert!(item_light(&def(8), Vec2::ZERO, 16.0, true, &params()).is_none());
    }

    #[test]
    fn the_demon_torch_ramp_blends_both_ends() {
        // 433 has its own `type == 433` arm at `:1426-1432`, but it is
        // **shadowed** by the `createTile == 4` arm at `:1404` — the item lights
        // through `TorchID.TorchColor(placeStyle 7)`. The two formulas are the
        // same expression (`TorchID.cs:144`'s demon row), so the ramp shows
        // either way; this pins the value.
        let mut p = params();
        p.demon_torch = 1.0;
        assert_eq!(
            item_light(&def(433), Vec2::ZERO, 16.0, false, &p).unwrap().2,
            [0.5, 0.3, 1.0]
        );
        p.demon_torch = 0.0;
        assert_eq!(
            item_light(&def(433), Vec2::ZERO, 16.0, false, &p).unwrap().2,
            [1.0, 0.3, 0.5]
        );
    }

    #[test]
    fn a_placeable_torch_takes_the_torch_arm_not_its_own_id_arm() {
        // Every placeable torch (`createTile == 4`) is caught by `:1404` before
        // its own `type == N` arm, so the `427..=432` colours at `:1491-1537`
        // never run for them. 427 (Blue Torch) pins the difference: its own arm
        // would give `[0.1, 0.2, 1.1]`, the torch arm gives
        // `TORCH_LIGHT[placeStyle 1]` = `[0.0, 0.1, 1.3]`.
        let blue = def(427);
        assert_eq!(blue.tile, Some(TILE_TORCHES));
        let got = item_light(&blue, Vec2::ZERO, 16.0, false, &params()).unwrap().2;
        assert_eq!(got, tr_core::tile_light::TORCH_LIGHT[1]);
        assert_ne!(got, [0.1, 0.2, 1.1], "not the shadowed 427..=432 arm");
    }

    #[test]
    fn the_torch_colour_table_scales_by_place_style() {
        // `WorldItem.cs:1409` calls `Lighting.AddLight(Center, placeStyle)`
        // (`TorchColor`); style 0 is the plain 1/0.95/0.8 torch.
        let mut torch = def(8);
        torch.tile = Some(TILE_TORCHES);
        let got = item_light(&torch, Vec2::ZERO, 16.0, false, &params()).unwrap().2;
        assert_eq!(got, [1.0, 0.95, 0.8]);
        // Vanilla has no `createTile == 4` item outside `ItemID.Sets.Torches`
        // (`ItemID.cs:1196`; item 784 is Red Solution, `tile: None`), so a
        // synthetic tile-4 non-torch item exercises the gate at
        // `WorldItem.cs:1404-1411`: absent from both Torches sets -> dark,
        // dry or wet.
        let mut non_torch = def(8);
        non_torch.id = 9999;
        assert_eq!(non_torch.tile, Some(TILE_TORCHES));
        assert!(!TORCHES.contains(&non_torch.id) && !WATER_TORCHES.contains(&non_torch.id));
        assert!(item_light(&non_torch, Vec2::ZERO, 16.0, false, &params()).is_none());
        assert!(item_light(&non_torch, Vec2::ZERO, 16.0, true, &params()).is_none());
    }

    #[test]
    fn the_center_truncated_anchor_truncates_before_dividing() {
        // `:1570` uses `(int)Center.X / 16` — truncate the coordinate, then
        // divide.
        let (x, _, _) = item_light(&def(1326), Vec2::new(-20.0, -20.0), 16.0, false, &params())
            .expect("1326 lights");
        // center = -12.0; `(int)-12 / 16` = -12 / 16 = 0 in Rust (truncating).
        assert_eq!(x, 0);
        // `(int)(v / 16f)` also truncates toward zero (`(int)(-0.75f) == 0`), so
        // the quotient form matches `(int)v / 16` here; only a pre-truncated
        // coordinate can differ.
        let (x2, _, _) = item_light(&def(1970), Vec2::new(-20.0, -20.0), 16.0, false, &params())
            .expect("1970 lights");
        assert_eq!(x2, 0);
        // A real `XAnchor::Right` (no pre-truncation) negative witness: item
        // 41's right edge is -40 + 16 = -24 → -24 / 16f = -1.5 → (int) = -1.
        let (xr, _, _) = item_light(&def(41), Vec2::new(-40.0, -40.0), 16.0, false, &params())
            .expect("41 lights");
        assert_eq!(xr, -1);
    }

    /// W4-g20 — `WorldItem.UpdateShimmer`'s `:491` glow: only a shimmered
    /// drop emits, the white amount is `(1 - shimmerTime) * 0.8` and the
    /// anchor is the `AddLight(Vector2, …)` quotient truncation.
    #[test]
    fn w4_g20_the_shimmered_glow_fades_with_the_ramp() {
        // Not shimmered → no light, whatever the ramp says.
        assert!(shimmer_light(false, 0.5, Vec2::ZERO, 14.0).is_none());
        // Fresh transform (`shimmerTime = 1`, `:1869`; `SpawnShimmeredItem`
        // `:643`) → fully dark.
        let (x, y, rgb) = shimmer_light(true, 1.0, Vec2::new(160.0, 176.0), 14.0)
            .expect("a shimmered drop always emits");
        assert_eq!((x, y), (10, 11)); // center (167, 183), `(int)(v/16f)`
        assert_eq!(rgb, [0.0, 0.0, 0.0]);
        // Dried back to 0 → the full 0.8 white.
        let rgb = shimmer_light(true, 0.0, Vec2::ZERO, 14.0).unwrap().2;
        assert_eq!(rgb, [0.8, 0.8, 0.8]);
        // Mid-ramp → the linear fade, all three channels equal.
        let rgb = shimmer_light(true, 0.5, Vec2::ZERO, 14.0).unwrap().2;
        assert_eq!(rgb, [(1.0 - 0.5f32) * 0.8; 3]);
    }

    /// W4-g20 — the glow's anchor truncates the QUOTIENT (`Lighting.cs:146`),
    /// not the coordinate: a negative centre floors, unlike the torch arm's
    /// `(int)Center.X / 16` (`:158`).
    #[test]
    fn w4_g20_the_shimmered_glow_floors_negative_centres() {
        // pos -20 + 7 = centre -13; `(int)(-13/16f)` = 0 (trunc toward zero).
        let (x, y, _) = shimmer_light(true, 0.0, Vec2::new(-20.0, -20.0), 14.0).unwrap();
        assert_eq!((x, y), (0, 0));
        // centre -17 → -17/16f = -1.0625 → (int) = -1 (not -2, not 0).
        let (x, y, _) = shimmer_light(true, 0.0, Vec2::new(-24.0, -24.0), 14.0).unwrap();
        assert_eq!((x, y), (-1, -1));
    }

    #[test]
    fn the_per_frame_list_reads_the_current_frame() {
        let mut lights = EntityLights::default();
        lights.add(1, 2, [0.5, 0.5, 0.5]);
        // The pass reads the list after `end_frame` swapped the frame's
        // sources in (`LightingEngine.cs:213-217`), so before the swap the
        // visible list is still empty.
        assert!(lights.visible().is_empty(), "the swap has not run yet");
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
        assert_eq!(lights.visible()[0].x, 1);
        lights.add(3, 4, [0.1, 0.2, 0.3]);
        assert_eq!(
            lights.visible().len(),
            1,
            "the source enters on the swap, in the update it was added"
        );
        let before = lights.key();
        lights.end_frame();
        // `end_frame` swaps then clears `current` (`LightingEngine.cs:229-236`),
        // so `previous` now holds exactly the one source added during the frame
        // just ended — the earlier source is gone, not accumulated.
        assert_eq!(lights.visible().len(), 1);
        assert_eq!(lights.visible()[0].x, 3);
        assert_ne!(lights.key(), before, "the key follows the visible list");
    }

    #[test]
    fn paused_capture_and_clock_reproduce_apply_per_frame_lights() {
        // c5451/c5452 — `ApplyPerFrameLights` (`LightingEngine.cs:211-238`) and
        // `ILightingEngine.AddLight`'s `<= 8` freshness window (`:51-57`).
        let mut lights = EntityLights::default();
        lights.set_frame(false, 1, false);
        lights.add(1, 1, [0.1, 0.1, 0.1]);
        lights.end_frame(); // count 1 != stamp 0: swap in, stamp 1
        assert_eq!(lights.visible().len(), 1);
        // Paused: add drops (`Lighting.cs:163`) and `end_frame` keeps the last
        // unpaused list (the `_oldPerFrameLights` arm, :214-217).
        lights.set_frame(true, 1, false);
        lights.add(2, 2, [0.2, 0.2, 0.2]);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
        assert_eq!(lights.visible()[0].x, 1);
        // New update (count != stamp): swap, clear, stamp.
        lights.set_frame(false, 2, false);
        lights.add(3, 3, [0.3, 0.3, 0.3]);
        lights.end_frame();
        assert_eq!(lights.visible()[0].x, 3);
        // Same update (count == stamp): applies `_oldPerFrameLights` (previous)
        // and only clears `_perFrameLights` (`:214-217`, `:235`).
        lights.set_frame(false, 2, false);
        lights.add(4, 4, [0.4, 0.4, 0.4]);
        lights.end_frame();
        assert_eq!(lights.visible().len(), 1);
        assert_eq!(lights.visible()[0].x, 3);
        // Freshness window: more than 8 updates after the stamp drops the add
        // (`LightingEngine.cs:53`).
        lights.set_frame(false, 12, false);
        lights.add(5, 5, [0.5, 0.5, 0.5]);
        lights.end_frame(); // count 12 != stamp 2: swaps the empty current in
        assert!(lights.visible().is_empty(), "late source dropped (> 8)");
        // Capture: no swap / clear / stamp (`:229-237`); with count != stamp
        // the applied list is `_perFrameLights` (current).
        lights.set_frame(false, 13, true);
        lights.add(6, 6, [0.6, 0.6, 0.6]);
        lights.end_frame();
        assert_eq!(lights.visible()[0].x, 6);
        lights.set_frame(false, 13, true);
        lights.add(7, 7, [0.7, 0.7, 0.7]);
        lights.end_frame();
        assert_eq!(lights.visible().last().unwrap().x, 7);
        // Capture ends: the next pass swaps the accumulated list and stamps.
        lights.set_frame(false, 13, false);
        lights.end_frame(); // count 13 != stamp 12
        assert_eq!(lights.visible().len(), 2);
        assert_eq!(lights.visible()[0].x, 6);
    }
}
