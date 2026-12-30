//! The NPC `Lighting.AddLight` sources, SECOND half (W4-e7, S1-E-5 wave 4).
//!
//! `NPC.cs` carries exactly 80 `Lighting.AddLight` call sites. The first 40
//! (`:21399`–`:49225`) ride `task/W4-c20-addlight-npcs-tiles`; this module
//! ports the SECOND 40 (`:50518`–`:93691`), verbatim, draw-side, feeding the
//! SAME [`crate::entity_lights::EntityLights`] pair as the aiStyle-8 tail
//! (`npc_lights.rs`) and every other family (one list pair per engine,
//! `LightingEngine.cs:35-37`, max-merged one frame late `:211-238`).
//!
//! ## The 40 sites, in C# source order
//!
//! | # | site | arm | port |
//! |---|------|-----|------|
//! | 41 | `:50518` | Destroyer family airborne light | [`destroyer_light`] |
//! | 42 | `:51232` | Probe 139 tile-light probe | [`probe_light`] |
//! | 43 | `:53039` | The Hungry II 116 | computed in `npc_ai_eye`, fed by `Npc::ai_002_eye_family` into `wants_ai_light` |
//! | 44 | `:53845` | town shimmer state 25 | sim-side (`npc_ai_town::town_shimmer_step` -> `entity_lights`); not draw-fed here |
//! | 45 | `:55617` | town magic-attack aura | sim-side (`npc_ai_town::town_attack_magic` -> `Npc::wants_ai_light`); not draw-fed here |
//! | 46 | `:55765` | town shimmer-arrival pose | sim-side (`npc_ai_town`'s `ai[0] == 24` arm -> `Npc::wants_ai_light`); not draw-fed here |
//! | 47 | `:56191` | TownSlimeRainbow 681 | [`town_slime_light`] |
//! | 48 | `:56196` | TownSlimeYellow 683/687 | [`town_slime_light`] |
//! | 49 | `:57066` | Medusa 480 charge-up | [`medusa_light`] |
//! | 50 | `:57073` | Medusa 480 charge hold | [`medusa_light`] |
//! | 51 | `:57601` | TorchZombie 590 (left) | [`torch_zombie_light`] |
//! | 52 | `:57615` | TorchZombie 590 (right) | [`torch_zombie_light`] |
//! | 53 | `:57631` | ArmedTorchZombie 591 (left) | [`armed_torch_zombie_light`] |
//! | 54 | `:57639` | ArmedTorchZombie 591 (right) | [`armed_torch_zombie_light`] |
//! | 55 | `:59085` | hell Armored Bones 277-280 | [`fighter_tail_light`] |
//! | 56 | `:59089` | MartianWalker 520 | [`fighter_tail_light`] |
//! | 57 | `:59094` | DesertGhoulCorruption 525 | [`fighter_tail_light`] |
//! | 58 | `:59099` | DesertGhoulCrimson 526 | [`fighter_tail_light`] |
//! | 59 | `:59104` | DesertGhoulHallow 527 | [`fighter_tail_light`] |
//! | 60 | `:61041` | slime 1 lantern content 75 | sim-side (`npc_ai_slime::ai_001_slimes` -> `wants_ai_light`); not draw-fed here |
//! | 61 | `:61455` | ore-slime content tint | sim-side (`npc_ai_slime::ai_001_slimes` -> `wants_ai_light`, `NPC.color`) |
//! | 62 | `:61592` | slime herb content 314 | sim-side (`npc_ai_slime::ai_001_slimes` -> `wants_ai_light`) |
//! | 63 | `:61759` | RainbowSlime 244 disco | [`slime_lights`] |
//! | 64 | `:61814` | GoldenSlime 667 | [`slime_lights`] |
//! | 65 | `:61832` | ShimmerSlime 676 torch 23 | `npc_lights::shimmer_slime_light` (draw feed; not [`slime_lights`]) |
//! | 66 | `:62171` | LavaSlime 59 | sim-side (`npc_ai_slime::ai_001_slimes` -> `wants_ai_light`); not draw-fed here |
//! | 67 | `:63168` | HeadlessHorseman gallop | landed W-10 (`npc_ai_unicorn_b::horseman_light`) — no double-feed |
//! | 68 | `:92097` | trail mode 4 (120/137/138) | [`trail_light`] (draw feed; `Npc::update_trails` queues no light) |
//! | 69 | `:92507` | OnFire! 24 | [`buff_vfx_lights`] (`Npc::last_buff_flags`, pre-AI snapshot) |
//! | 70 | `:92524` | Hellfire 323 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 71 | `:92540` | Daybreak 189 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 72 | `:92555` | Betsy's Curse 203 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 73 | `:92740` | Frostburn 44 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 74 | `:92756` | Frostfire 324 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 75 | `:92772` | Cursed Inferno 39 | [`buff_vfx_lights`] (`Npc::last_buff_flags`) |
//! | 76 | `:93653` | Truffle 160 cast light | [`cast_flicker_light`] via `Npc::cast_flicker_lights` (sim-side) |
//! | 77 | `:93670` | mushroom towns 254-261/634/635 | [`cast_flicker_light`] (254-261 routed via key 635 in `Npc::cast_flicker_lights`, sim-side) |
//! | 78 | `:93683` | Cyborg 209 cast light | [`cast_flicker_light`] via `Npc::cast_flicker_lights` (sim-side) |
//! | 79 | `:93686` | Cyborg 209 rocket pose | [`cast_lights`] (`Npc::pre_ai_ai0`, pre-AI snapshot) |
//! | 80 | `:93691` | UndeadMiner 44 helmet lamp | [`cast_lights`] (raw position, pre-AI) |
//!
//! ## RNG census — why the feed is draw-side
//!
//! Every ported arm's `AddLight` line is itself RNG-free. The rand-bearing
//! halves are skipped WHOLESALE (the `npc_lights.rs` precedent): the
//! shimmer-state dust (`:53844`/`:53846`/`:53848`), Medusa's charge dust
//! (`:57051-57065`, `:57087-57103`), the torch zombies' `Next(30)` dust
//! (`:57602`/`:57616`/`:57632`/`:57640`) and the slime dust gates
//! (`:61042`, `:61588`, `:61815`, `:61833`, `:62172`), and every
//! `UpdateNPC_BuffApplyVFX` dust arm (`:92410-92772`). Skipping an arm
//! wholesale leaves the `Main.rand` stream untouched, so the fixed-step
//! order stays exact. The three `UpdateNPC_CastLights` flicker arms
//! (160/254-261+634/635/209) draw `Main.rand.Next(28, 42)` UNCONDITIONALLY
//! every tick; [`cast_flicker_light`] consumes it at the C#'s
//! `UpdateNPC_CastLights` position (called from `Npc::update_style_axis`'s
//! head for the ported 160/209/634/635 kinds; the 254-261 mushroom kinds
//! (FungiSpore 261 included) route through it too via key 635 in
//! `Npc::cast_flicker_lights` in `npc.rs`, one `Next(28, 42)` each at the
//! UpdateNPC head before the preamble/DoT and the `life <= 0` return). The
//! `npc_ai_style50::fungi_spore_light` helper is no longer called from
//! `ai_050_spore_family`. The
//! gold-critter sparkle (`:93612-93635`) has no `AddLight`.
//!
//! ## netOffset conventions (verbatim per site)
//!
//! The C# adds `netOffset` only inside the arms that say so — Medusa
//! (`:57032`/`:57067`, `:57072`/`:57103`), the torch zombies
//! (`:57592`/`:57622`, `:57626`/`:57646`) and the LavaSlime 59
//! (`:62170`/`:62174`). The Destroyer (`AI_037` has ZERO netOffset
//! writes), the Probe's `:51232` (the arm's wraps are at
//! `:51291`/`:51613`, elsewhere), the Hungry II, the town arms (`AI_007`
//! has ZERO), the fighter tail (`:59083-59105` unwrapped) and the slime
//! arms except 59 read the RAW position.
//! * `UpdateNPC_BuffApplyVFX` adds it once at the head (`:92409`).
//! * `UpdateNPC_CastLights`' gold block adds/removes it around itself
//!   only (`:93614`/`:93634`) — the 209/44 arms read the RAW position.
//! * `UpdateNPC_UpdateTrails`' mode-4 light reads the RAW position
//!   (`:92097` — only `oldPos[0]` gets the offset, `:92099`).
//!
//! ## Folds and cited skips (ANALYSIS "The NPC lights, second half")
//!
//! * The Hungry II 116 (`NPC.cs:53036-53039`; the `npc_ai_eye.rs` census
//!   cites the old `:52425-52428` numbering): the roster's `Hungry` is
//!   TheHungry 115 (aiStyle 29, 30×30/240 HP/kb 1.1, `NPC.cs:10418-
//!   10432`), and 116 is the SEPARATE `TheHungryII` kind (30×32/80 HP,
//!   aiStyle 2, `NPC.cs:10433-10444`; `NpcKind::TheHungryII`, cs_id 116
//!   at `npc/data.rs:8540`, spawned on every Hungry 115 death by the
//!   `out.hungry_spawn` arm, `world_sim/npcs.rs:2909-2922`). The light
//!   is computed at the UPDATE site — `npc_ai_eye::hungry_ii` writes
//!   `out.light = Some((lx, ly, [0.3, 0.2, 0.1]))`, pinned by
//!   `npc_ai_eye.rs`'s `s1_d_3_eye_the_hungry_ii_light_gates_and_single_draw`
//!   — and `Npc::ai_002_eye_family` now feeds it into `wants_ai_light` (the
//!   sim drains that into `entity_lights`, `world_sim/npcs.rs`); a draw-side
//!   copy here would add a SECOND entry to the C#'s
//!   one-per-tick list (the 676 double-feed precedent). `cs_type` needs
//!   NO row: the fallback `kind.cs_id()` already yields 116.
//! * The town shimmer state 25 (`NPC.cs:53800-53890`) hue light (`:53845`)
//!   is fed SIM-SIDE, in-tick: `npc_ai_town::town_shimmer_step` ->
//!   `town_shimmer_state25` records `ShimmerFx::Light` (`npc_ai_town.rs`)
//!   and drains it onto `entity_lights` (`world_sim/npcs.rs:11701`) at the
//!   C# AddLight point, before the completion reset. The draw-side copy was
//!   removed (audit 4 c12629): it gated on the POST-tick
//!   `ai[0]`/`ai[1]`/`ai[2]` (one tick late and a double feed on every
//!   held state-25 tick). The `AddLight` line fires for
//!   EVERY state-25 tick that reaches it — the `ai[2] > 0` countdown
//!   returns first (`:53819-53827`), and below `ai[1] == 30` the
//!   `Utils.Remap` clamps to 0 (a zero-amount source still enters the
//!   C#'s per-frame list).
//! * The town magic-attack (14, AddLight `:55617`) and shimmer-arrival
//!   (24, AddLight `:55765`) aura lights are fed SIM-SIDE, in-tick too:
//!   `npc_ai_town.rs::town_attack_magic` and the `ai[0] == 24` arm push
//!   [`magic_aura_color`] onto `Npc::wants_ai_light` at the C# AddLight
//!   point, BEFORE the `ai[1] <= 0` state reset — the post-tick draw feed
//!   no longer reads `ai[0]` (audit 4 c12629). The arms are gated on
//!   the aiStyle-7 dispatch (`NPC.cs:20882-20886`): `ai[0]` states are
//!   per-machine, so a non-town machine's state 14 must never light.
//!   Only the five `MagicAuraColor` rows (54/108/160/20/663) carry a
//!   colour; every other type's aura is the set's `Color.White` default
//!   (`NPCID.cs:4859`), but only those five reach the attack arms
//!   (`NPCID.Sets.AttackType == 2`, `:4855`) and only the Dryad 20 the
//!   arrival pose (`HaveDryadDoStardewAnimation`). The
//!   `None` fold for unrowed types is unreachable, recorded here.
//! * The slime content lights 75/ore/314 (`:61041`/`:61455`/`:61592`)
//!   are fed SIM-SIDE: `npc_ai_slime::ai_001_slimes` pushes the 75-lantern
//!   light (`:61038-61041`), the ore-slime `this.color` light (`:61455`)
//!   and the herb-314 light (`:61592`) onto `Npc::wants_ai_light` at their
//!   C# AddLight points (`init_slime_item` is ported and `NPC.color` is
//!   `Npc::color`), and the 59 LavaSlime light (`:62171`) rides the same
//!   seam. This module therefore no longer emits the 75 or 59 arms
//!   draw-side — both double-fed the sim-side push (audit 4 c12625). The
//!   244/667 lights stay draw-side in [`slime_lights`].
//! * `canDisplayBuffs` (`NPC.cs:6213`) is cleared ONLY by the Golem
//!   245/246/247/248 rows inside `getGoodAdjustments` (`:18052`/`:18057`/
//!   `:18062`, `canDisplayBuffs = false` at `:18054`/`:18059`/`:18064`),
//!   which runs only under `Main.getGoodWorld` (`:17887`). The shared
//!   `Npc::can_display_buffs(get_good_world)` helper applies that gate at
//!   `:92405` (the BuffApplyVFX early return) in `buff_apply_vfx`,
//!   [`buff_vfx_lights_world`] and the hunter-tint fold (audit 4 c12652).
//! * TrailingMode 4's nine duplicate lights per tick (`:92094-92098`
//!   loops `oldPos.Length - 1 = 9` times over the SAME raw-position
//!   tile) are kept verbatim — the list is max-merged, but the count is
//!   part of the C#'s per-frame list.

use tr_core::lighting::LightParams;
use tr_core::tile_light::hsl_to_rgb;
use tr_core::world::World;

use crate::entity_lights::{tile_x, tile_y, XAnchor};
use crate::npc::{Npc, NpcKind};

/// One `AddLight` source: tile x, tile y, RGB (the `EntityLights::add`
/// triple).
pub(crate) type Light = (i32, i32, [f32; 3]);

/// C0837 — inline, heap-free light sink for [`npc_lights_b`]. C#
/// `UpdateNPC_CastLights` / `BuffApplyVFX` / `AI` call `Lighting.AddLight`
/// directly with no per-NPC lists; the draw feed used to allocate 2-5
/// short-lived `Vec`s per light-emitting NPC per frame. The maximum
/// emitted per NPC is 7 buff lights + 9 trail lights = 16 (all other
/// arms are mutually exclusive by type), so 24 slots is a safe fixed bound.
pub(crate) struct Lights {
    buf: [Light; 24],
    len: usize,
}

impl Lights {
    fn new() -> Self {
        Self { buf: [(0, 0, [0.0; 3]); 24], len: 0 }
    }

    fn push(&mut self, l: Light) {
        if self.len < self.buf.len() {
            self.buf[self.len] = l;
            self.len += 1;
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn iter(&self) -> std::slice::Iter<'_, Light> {
        self.buf[..self.len].iter()
    }
}

impl std::ops::Index<usize> for Lights {
    type Output = Light;
    fn index(&self, i: usize) -> &Light {
        &self.buf[i]
    }
}

impl IntoIterator for Lights {
    type Item = Light;
    type IntoIter = std::iter::Take<std::array::IntoIter<Light, 24>>;
    fn into_iter(self) -> Self::IntoIter {
        self.buf.into_iter().take(self.len)
    }
}

/// The C# `this.type` for the light arms: the hand table (`cs_id`) plus
/// the folded-se bestiary ids the light sites read — the Probe 139
/// (`NPCID.cs:11349`; the bestiary folds it onto the Destroyer head,
/// `npc_ai_style37.rs`'s `family_type` precedent), the Golem parts
/// 246/247/248 (`NPCID.cs`' GolemHead/Fists; the bestiary folds them onto
/// 245). No Hungry row: `TheHungryII` 116 is a real kind whose `cs_id()`
/// already yields 116, and its light is fed sim-side (module docs).
fn cs_type(n: &Npc) -> i32 {
    match n.kind {
        NpcKind::Probe => 139,
        NpcKind::GolemHead => 246,
        NpcKind::GolemFistLeft => 247,
        NpcKind::GolemFistRight => 248,
        NpcKind::GolemHeadFree => 249,
        NpcKind::TheDestroyerBody => 135,
        NpcKind::TheDestroyerTail => 136,
        _ => n.kind.cs_id() as i32,
    }
}

/// `WorldGen.InWorld(x, y)` (`WorldGen.cs:9688-9695`, fluff 0).
fn in_world(world: &World, x: i32, y: i32) -> bool {
    x >= 0 && x < world.width && y >= 0 && y < world.height
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70111-70132`): active, solid,
/// not top-only, no half-brick, no slope, not inactive. Out of world the
/// C# array read throws into the catch → false (`:70128-70131`); the
/// null-tile arm (`:70115-70118`, true) is unreachable in the port
/// (`World::tile` yields a default inactive tile in bounds — the
/// `grapple.rs` precedent).
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tr_core::tiledata::TILE_SOLID.has(t.kind)
        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// Site 41 — `NPC.AI_037_Destroyer`'s airborne light (`NPC.cs:50514-50518`):
/// while the family segment overlaps NO solid/liquid tile (`flag2`, the
/// `:50473-50513` scan), every type except a body in its `ai[2] == 1`
/// state lights the quotient-truncated centre (0.3, 0.1, 0.05). RAW
/// position — `AI_037` never adds `netOffset`. The draw-side scan below
/// is the verbatim twin of `npc_ai_style37.rs::overlaps_solid_or_liquid`
/// (kept here so the feed does not reach into the sim module's private
/// fn).
pub(crate) fn destroyer_light(n: &Npc, world: &World) -> Option<Light> {
    let t = cs_type(n);
    if !(134..=136).contains(&t) {
        return None;
    }
    if destroyer_overlaps_solid_or_liquid(world, n) {
        return None; // `:50514` — `if (!flag2)`
    }
    if t == 135 && n.ai[2] == 1.0 {
        return None; // `:50516`
    }
    let (w, h) = n.size();
    let pos = n_pos(n);
    Some((
        tile_x_pos(pos.x, w),
        tile_y_pos(pos.y, h),
        [0.3, 0.1, 0.05],
    ))
}

/// The `:50473-50513` tile-overlap scan (`flag2`), verbatim (the
/// `npc_ai_style37.rs::overlaps_solid_or_liquid` twin).
fn destroyer_overlaps_solid_or_liquid(world: &World, n: &Npc) -> bool {
    let (w, h) = n.size();
    let pos = n_pos(n);
    let mut x0 = (pos.x / 16.0).trunc() as i32 - 1;
    let mut x1 = ((pos.x + w) / 16.0).trunc() as i32 + 2;
    let mut y0 = (pos.y / 16.0).trunc() as i32 - 1;
    let mut y1 = ((pos.y + h) / 16.0).trunc() as i32 + 2;
    if x0 < 0 {
        x0 = 0;
    }
    if x1 > world.width {
        x1 = world.width;
    }
    if y0 < 0 {
        y0 = 0;
    }
    if y1 > world.height {
        y1 = world.height;
    }
    for k in x0..x1 {
        for l in y0..y1 {
            let Some(t) = world.tile(k, l) else {
                continue;
            };
            // `:50501` — `nactive()` is `active() && !inActive()`
            // (`Tile.cs:240-247`), so an actuated solid tile is NOT a hit.
            // No 192 exclusion: `Main.tileSolid[192]` is true at the
            // post-worldgen default (`Main.cs:10258`).
            let solid = t.active()
                && !t.inactive()
                && (tr_core::tiledata::TILE_SOLID.has(t.kind)
                    || (tr_core::tiledata::TILE_SOLID_TOP.has(t.kind) && t.frame_y == 0));
            if solid || t.liquid > 64 {
                let tx = (k * 16) as f32;
                let ty = (l * 16) as f32;
                if pos.x + w > tx && pos.x < tx + 16.0 && pos.y + h > ty && pos.y < ty + 16.0 {
                    return true;
                }
            }
        }
    }
    false
}

/// Site 42 — the Probe 139's tile-light probe (`NPC.cs:51226-51233`,
/// inside `AI_005_EaterOfSouls`' type-139 arm): the SNAPPED centre
/// (`(int)position.X + width / 2`, INTEGER half — `:51226-51229`) must be
/// in-world and non-solid; the light itself uses the QUOTIENT-truncated
/// integer-half centre (`:51232`). RAW position (the arm's netOffset wraps are
/// at `:51291`/`:51613`, elsewhere).
pub(crate) fn probe_light(n: &Npc, world: &World) -> Option<Light> {
    if cs_type(n) != 139 {
        return None;
    }
    let (w, h) = n.size();
    // C0836 — a MOUNTED Probe (`ai[3] != 0`, live 134 head; the AI clears
    // `ai[3]` on every non-mount path) had its `Center` written by `AI_005`
    // (`NPC.cs:51116`) BEFORE the `:51232` `AddLight` reads `position`.
    // The draw feed runs after the `noTileCollide` raw `position +=
    // velocity` (`:91737` / `integrate_no_tile_collide`), so undo that one
    // integration step: `x - vx` is the pre-integration mount position
    // (the helper zeroes |v| < 0.005 before adding, so the subtraction is
    // exact either way). Unmounted Probes keep the pre-AI snapshot.
    let pos = if n.ai[3] != 0.0 {
        glam::Vec2::new(n.x - n.vx, n.y - n.vy)
    } else {
        n_pos(n)
    };
    let mut num12 = pos.x as i32 + w as i32 / 2;
    let mut num13 = pos.y as i32 + h as i32 / 2;
    num12 /= 16;
    num13 /= 16;
    if !(in_world(world, num12, num13) && !solid_tile(world, num12, num13)) {
        return None;
    }
    Some((tile_x_pos(pos.x, w), tile_y_pos(pos.y, h), [0.3, 0.1, 0.05]))
}

/// `NPC.GetMagicAuraColor` (`NPC.cs:53529-53545`) + the
/// `NPCID.Sets.MagicAuraColor` rows (`NPCID.cs:4859`): the per-type
/// colour bytes /255 (XNA `Color.ToVector3`), the variation-1 swaps for
/// the Truffle (BGR), the Dryad (90, 20, 210) and the Princess
/// (255, 0, 77). The set's default is `Color.White`; the princess's base
/// is `Main.hslToRgb(0.92, 1, 0.78)` (byte-quantised, alpha 127 dropped
/// by ToVector3). Only the five rowed types reach the aura arms (module
/// docs) — the unrowed default stays `None`, unreachable.
///
/// Shared with the sim: `npc_ai_town::town_attack_magic` (state 14,
/// `:55614-55618`) and the `ai[0] == 24` arm (`:55764-55765`) push it onto
/// `Npc::wants_ai_light` at the C# AddLight point, BEFORE the same tick's
/// `ai[1] <= 0` reset (`NPC.cs:55619`/`:55766`) — the post-tick draw feed
/// would read the reset state (audit 4 c12629).
pub(crate) fn magic_aura_color(t: i32, variation: i32) -> Option<[f32; 3]> {
    let base: [u8; 3] = match t {
        54 => [100, 4, 227],
        108 => [255, 80, 60],
        160 => [40, 80, 255],
        20 => [40, 255, 80],
        663 => {
            let c = hsl_to_rgb(0.92, 1.0, 0.78);
            // `hsl_to_rgb` already returns `byte / 255`: round back to the
            // exact byte rather than truncating the f32 round-trip
            // (`NPC.cs:53529-53545`).
            [
                (c[0] * 255.0).round() as u8,
                (c[1] * 255.0).round() as u8,
                (c[2] * 255.0).round() as u8,
            ]
        }
        _ => return None,
    };
    let rgb = if variation == 1 {
        match t {
            160 => [base[2], base[1], base[0]],
            20 => [90, 20, 210],
            663 => [255, 0, 77],
            _ => base,
        }
    } else {
        base
    };
    Some([
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
    ])
}

/// Sites 45/46 — the town magic-attack (state 14, AddLight `NPC.cs:55614-55618`,
/// `GetMagicAuraColor().ToVector3() * num67` where the multiplier is `num67 = 1f`
/// at `:55471`, never rewritten in the arm) and shimmer-arrival (state 24,
/// AddLight `:55764-55765`, full amount) aura lights are fed SIM-SIDE in-tick:
/// `npc_ai_town::town_attack_magic` and the `ai[0] == 24` arm push
/// [`magic_aura_color`] onto `Npc::wants_ai_light` BEFORE the `ai[1] <= 0`
/// state reset (`:55619`/`:55766`), so the gate sees the state the tick ran in
/// (audit 4 c12629). The aiStyle-7 dispatch gate is `NPC.cs:20882-20886`. RAW
/// position (no netOffset in `AI_007`).
///
/// Sites 47/48 — the town slimes' tail lights (`NPC.cs:56181-56197`,
/// `AI_007_TownEntities`' unconditional tail): 681 (TownSlimeRainbow)
/// lights `TorchID.TorchColor(23) * 0.35` (the shimmer torch, animated
/// by `mouseTextColor`); 683/687 (TownSlimeYellow + its bound form)
/// pulse `(0.25, 0.25, 0.1) * WrappedLerp(0.75, 1, timeForVisualEffects
/// % 120 / 120)`. The type gates are the C#'s own (all three types are
/// aiStyle 7, `NPC.cs:17638-17644`/`:17684-17688` — the tail only runs
/// inside `AI_007`). RAW position.
pub(crate) fn town_slime_light(n: &Npc, p: &LightParams) -> Option<Light> {
    let t = cs_type(n);
    let rgb = if t == 681 {
        let c = tr_core::tile_light::torch_color(23, p);
        [c[0] * 0.35, c[1] * 0.35, c[2] * 0.35]
    } else if t == 683 || t == 687 {
        // `Utils.WrappedLerp` (`Utils.cs:305-313`): `num = percent * 2;
        // if (num > 1) num = 2 - num; Lerp(v1, v2, num)`. C# narrows
        // `timeForVisualEffects` to f32 BEFORE the `% 120f / 120f`
        // (`NPC.cs:56195`), so the maths stays in f32 (audit 4 c12631).
        let tv = p.time_for_visuals as f32;
        let mut num = ((tv % 120.0) / 120.0) * 2.0;
        if num > 1.0 {
            num = 2.0 - num;
        }
        let num132 = 0.75 + (1.0 - 0.75) * num;
        [0.25 * num132, 0.25 * num132, 0.1 * num132]
    } else {
        return None;
    };
    let (w, h) = n.size();
    Some((
        tile_x(n_pos(n), w, XAnchor::Center),
        tile_y(n_pos(n), h, XAnchor::Center),
        rgb,
    ))
}

/// Sites 49/50 — Medusa 480's charge lights (`NPC.cs:57002-57134`,
/// `AI_003_Fighters`' type-480 arm): the wind-up start (`ai[2]` 0 ->
/// `-num23 - num25`, `:57020-57027`) adds NO light; every later tick
/// that ENTERS an `ai[2] < 0` arm lights (0.9, 0.75, 0.1) at the centre
/// — the deep wind-up (`ai[2] < -num23`, AddLight at `:57066`, after the
/// `ai[2] = num21` abort / increment) and the hold (`-num23 <= ai[2] < 0`,
/// AddLight at `:57073`, before the reset/increment) — so the end tick
/// (`ai[2]` -1 -> `num22`) and the abort tick (`-> num21`) still light.
/// `num21..num25` are 180/300/180/60/20, or 120/240/240/90/20 below a
/// third life (`:57004-57015`). The C# wraps `netOffset` around both
/// arms (`:57032`/`:57067`, `:57072`) — the feed reads the offset
/// position. The charge-up dust (`:57051-57065` and the hold loop) is
/// the wholesale skip; the `num26 == 1` sound (`:57047-57050`) is the
/// audio task's. `NpcKind::Medusa` is ported (cs_id 480), but its type-480
/// AI arm is still deferred (`npc_ai_style3.rs` header). The gate reads the
/// PRE-tick `ai[2]` snapshot (`Npc::pre_ai_ai2`, stamped before `AI()`):
/// C# adds the light inside the tick iff the `ai[2]` the branch read was
/// negative — the deep arm `:57030-57068` (:57066) and the hold arm
/// `:57070-57073` (:57073) together cover every negative value, and the
/// wind-up start `:57020-57027` (pre-tick `ai[2] == 0`) adds none — so
/// the post-tick reset/increment skew is gone (audit 4 c12634/c12637).
/// When the AI arm lands it can push onto `wants_ai_light` at :57066/
/// :57073 instead (this gate already agrees tick-for-tick).
pub(crate) fn medusa_light(n: &Npc) -> Option<Light> {
    if cs_type(n) != 480 || !(n.pre_ai_ai2 < 0.0) {
        return None;
    }
    let (w, h) = n.size();
    let pos = n_pos(n) + n.net_offset;
    Some((
        tile_x(pos, w, XAnchor::Center),
        tile_y(pos, h, XAnchor::Center),
        [0.9, 0.75, 0.1],
    ))
}

/// Sites 51/52 — TorchZombie 590's torch (`NPC.cs:57590-57623`): the
/// torch tile sits at `(int)(position.Y + 6) / 16` rows, column
/// `(int)(Center.X - 22) / 16` facing left / `(int)(Center.X + 14) / 16`
/// facing right; the light fires only when the column is in-world and
/// BOTH it and its neighbour are liquid-free. The neighbour reads
/// `Framing.GetTileSafely` (`Framing.cs:426-438`): out of world it yields
/// a FRESH `Tile` (liquid 0) — the check PASSES there. (1, 0.95, 0.8).
/// The C# adds `netOffset` (`:57592`/`:57622`). The `Next(30)` dust
/// (`:57602`/`:57616`) is the wholesale skip. `spriteDirection` is the
/// port's `sprite_dir`; `NpcKind::TorchZombie` is ported (cs_id 590).
pub(crate) fn torch_zombie_light(n: &Npc, world: &World) -> Option<Light> {
    if cs_type(n) != 590 {
        return None;
    }
    let (w, _h) = n.size();
    let pos = n_pos(n) + n.net_offset;
    let cx = pos.x + w / 2.0;
    let num52 = (pos.y + 6.0) as i32 / 16;
    let col = if n.sprite_dir < 0 {
        (cx - 22.0) as i32 / 16
    } else {
        (cx + 14.0) as i32 / 16
    };
    let neighbour = if n.sprite_dir < 0 { col + 1 } else { col - 1 };
    // `GetTileSafely`'s fresh-tile fallback: liquid 0 out of world.
    let liquid_free = |x: i32| world.tile(x, num52).map_or(true, |t| t.liquid == 0);
    if !(in_world(world, col, num52) && liquid_free(neighbour) && liquid_free(col)) {
        return None;
    }
    Some((col, num52, [1.0, 0.95, 0.8]))
}

/// Sites 53/54 — ArmedTorchZombie 591's torch (`NPC.cs:57624-57647`):
/// while DRY, the light sits at the Vector2 point `(Center.X - 36,
/// position.Y + 24)` facing left / `(Center.X + 28, position.Y + 24)`
/// facing right — the Vector2 overload truncates the quotient per axis
/// (`Lighting.cs:139-147`). (1, 0.95, 0.8). netOffset added
/// (`:57626`/`:57646`); the `ai[2] == 0 && Next(30)` dust is the
/// wholesale skip. `NpcKind::ArmedTorchZombie` is ported (cs_id 591).
pub(crate) fn armed_torch_zombie_light(n: &Npc) -> Option<Light> {
    if cs_type(n) != 591 || n.wet {
        return None;
    }
    let (w, _h) = n.size();
    let pos = n_pos(n) + n.net_offset;
    let cx = pos.x + w / 2.0;
    let (px, py) = if n.sprite_dir < 0 {
        (cx - 36.0, pos.y + 24.0)
    } else {
        (cx + 28.0, pos.y + 24.0)
    };
    Some(((px / 16.0) as i32, (py / 16.0) as i32, [1.0, 0.95, 0.8]))
}

/// Sites 55-59 — `AI_003_Fighters`' unconditional type tail
/// (`NPC.cs:59083-59105`): the hell Armored Bones 277-280 light
/// (0.2, 0.1, 0) at the TRUNCATED centre (`(int)Center.X / 16` —
/// truncate before dividing); the MartianWalker 520 lights
/// `Top + (0, 20)` with (0.3, 0.3, 0.7); the Desert Ghouls 525/526/527
/// light `Top + (0, 15)` with their (0.7, 1, 0.2)×0.5 / (1, 1, 0.5)×0.4
/// / (0.6, 0.3, 1)×0.4 colours. `Top` = `(position.X + width/2,
/// position.Y)` (`Entity.cs:86-91`), the Vector2 overload truncates the
/// quotient per axis. RAW position (the tail is unwrapped — the
/// fighter's netOffset wraps are elsewhere).
pub(crate) fn fighter_tail_light(n: &Npc) -> Option<Light> {
    let t = cs_type(n);
    let (w, h) = n.size();
    let pos = n_pos(n);
    if (277..=280).contains(&t) {
        return Some((
            tile_x(pos, w, XAnchor::CenterTruncated),
            tile_y(pos, h, XAnchor::CenterTruncated),
            [0.2, 0.1, 0.0],
        ));
    }
    let (dy, rgb) = match t {
        520 => (20.0, [0.3, 0.3, 0.7]),
        525 => (15.0, [0.7 * 0.5, 1.0 * 0.5, 0.2 * 0.5]),
        526 => (15.0, [1.0 * 0.4, 1.0 * 0.4, 0.5 * 0.4]),
        527 => (15.0, [0.6 * 0.4, 0.3 * 0.4, 1.0 * 0.4]),
        _ => return None,
    };
    let top_x = pos.x + w / 2.0;
    let top_y = pos.y + dy;
    Some(((top_x / 16.0) as i32, (top_y / 16.0) as i32, rgb))
}

/// Sites 60/63/64/65/66 — `AI_001_Slimes`' light arms, in C# order:
/// * `:61038-61041` — type 1 with the lantern content `ai[1] == 75`:
///   (0.8, 0.7, 0.1)×0.3 at the quotient-truncated centre. FED SIM-SIDE:
///   `npc_ai_slime::ai_001_slimes` pushes it onto `Npc::wants_ai_light`
///   at the C# AddLight point (`init_slime_item` is ported), so it is NOT
///   emitted here — emitting it here too double-fed the light (c12625).
/// * `:61751-61761` — RainbowSlime 244: `Main.DiscoR/G/B / 255` at the
///   quotient-truncated centre (the named-argument overload's `i`/`j`
///   are the integer-half form).
/// * `:61811-61814` — GoldenSlime 667: the fixed (204, 181, 72) bytes
///   /255 ×1.1 at the quotient-truncated centre.
/// * `:61830-61832` — ShimmerSlime 676: `AddLight(Center, 23)` — the
///   torch-id overload (`Lighting.cs:155-159`) truncates the centre
///   BEFORE dividing (`(int)position.X / 16`), full shimmer-torch colour.
///   Fed by `npc_lights::shimmer_slime_light` (the draw pass), NOT below
///   (`slime_lights`) — the two copies fed it twice per frame.
/// * `:62168-62174` — LavaSlime 59: (1, 0.3, 0.1) at the
///   quotient-truncated centre, netOffset ADDED (`:62170`/`:62174` —
///   the only slime light arm that wraps). FED SIM-SIDE
///   (`npc_ai_slime::ai_001_slimes` -> `Npc::wants_ai_light`), so it is
///   NOT emitted here (c12625 double-feed).
/// The ore-slime (`:61455`) and herb (`:61592`) content lights are
/// sim-side too (`npc_ai_slime::ai_001_slimes`); every dust gate is the
/// wholesale skip. The `ai[0] == -999` freeze return (`:61744-61750`)
/// only ever hits the type-1 balloon slimes (`:48488`) whose sole light
/// arm sits BEFORE it — the 244/667 arms below are unaffected.
pub(crate) fn slime_lights(n: &Npc, p: &LightParams) -> Vec<Light> {
    let mut tmp = Lights::new();
    push_slime_lights(n, p, &mut tmp);
    tmp.iter().copied().collect()
}

fn push_slime_lights(n: &Npc, p: &LightParams, out: &mut Lights) {
    let t = cs_type(n);
    let (w, h) = n.size();
    let raw = n_pos(n);
    if t == 244 {
        out.push((
            tile_x_pos(raw.x, w),
            tile_y_pos(raw.y, h),
            [
                p.disco[0] as f32 / 255.0,
                p.disco[1] as f32 / 255.0,
                p.disco[2] as f32 / 255.0,
            ],
        ));
    }
    if t == 667 {
        // `new Color(204, 181, 72, 255)` — `(float)(int)color.R / 255f * 1.1f`.
        out.push((
            tile_x(raw, w, XAnchor::Center),
            tile_y(raw, h, XAnchor::Center),
            [
                204.0 / 255.0 * 1.1,
                181.0 / 255.0 * 1.1,
                72.0 / 255.0 * 1.1,
            ],
        ));
    }
    // `:61830-61832` ShimmerSlime 676 is NOT fed here: the draw pass calls
    // the dedicated `npc_lights::shimmer_slime_light` (same CenterTruncated
    // + torch 23), and feeding it here too fed the light TWICE per frame
    // (audit bundle-463 B463-1).
}

/// Site 67 — the HeadlessHorseman's gallop light (`NPC.cs:63168`) is
/// ALREADY landed: `npc_ai_unicorn_b::horseman_light`, fed by the draw
/// pass (`app/frame/draw.rs`). NO double-feed here — the site is recorded
/// for the census only.

/// `NPCID.Sets.TrailingMode` (`NPCID.cs:4769`, `CreateIntSet(-1, ...)`):
/// mode 4 is exactly {120 ChaosElemental, 137 IlluminantBat, 138
/// IlluminantSlime}. Every other ported kind defaults -1 (no trail).
fn trailing_mode(t: i32) -> i32 {
    match t {
        120 | 137 | 138 => 4,
        _ => -1,
    }
}

/// Site 68 — `UpdateNPC_UpdateTrails`' mode-4 light (`NPC.cs:92090-92101`,
/// `:92097`): the shift loop adds (0.3, 0, 0.2) at the RAW-position tile
/// (`(int)position.X / 16`, `(int)position.Y / 16` — truncate before
/// dividing) NINE times per tick (`oldPos.Length - 1`, `NPC.cs:6133`:
/// `new Vector2[10]`). The duplicates are verbatim — the engine
/// max-merges, but the list count is the C#'s. All three mode-4 kinds are
/// ported (`ChaosElemental` 120, `IlluminantBat` 137, `IlluminantSlime`
/// 138). Unlike every other arm here this one reads the RAW post-step
/// `x`/`y`: `UpdateNPC_UpdateTrails` (`:91751`) runs AFTER the tick's
/// `UpdateCollision`/`position += velocity` (`:91731`/`:91737`), so the
/// post-integration position is the C# `position` (A02-0077).
pub(crate) fn trail_light(n: &Npc) -> Vec<Light> {
    let mut tmp = Lights::new();
    push_trail_lights(n, &mut tmp);
    tmp.iter().copied().collect()
}

fn push_trail_lights(n: &Npc, out: &mut Lights) {
    if trailing_mode(cs_type(n)) != 4 {
        return;
    }
    let x = n.x as i32 / 16;
    let y = n.y as i32 / 16;
    for _ in 0..9 {
        out.push((x, y, [0.3, 0.0, 0.2]));
    }
}

/// `NPC.canDisplayBuffs` (`NPC.cs:6213`, default true; reset true at
/// `:8531`): the ONLY clears are the Golem 245/246/247/248 rows inside
/// `getGoodAdjustments` (`:18052`/`:18057`/`:18062`, `canDisplayBuffs =
/// false` at `:18054`/`:18059`/`:18064`), which `SetDefaults` runs only
/// under `Main.getGoodWorld` (`:17887-17889`). The shared
/// `Npc::can_display_buffs` helper carries the world-dependent gate (audit 4
/// c12652). This one-argument form is the stock fold; the aggregate feed
/// uses [`buff_vfx_lights_world`], which applies the world's FTW flag.
fn can_display_buffs(n: &Npc) -> bool {
    n.can_display_buffs(false)
}

/// [`buff_vfx_lights`] with the world's `Main.getGoodWorld`
/// (`SeedFlags::FOR_THE_WORTHY`) applied to the `canDisplayBuffs` gate
/// (`NPC.cs:92405` — returns before every light/dust arm for the FTW Golem
/// 245-248 parts, audit 4 c12652).
pub(crate) fn buff_vfx_lights_world(n: &Npc, world: &World) -> Vec<Light> {
    let mut tmp = Lights::new();
    push_buff_vfx_lights_world(n, world, &mut tmp);
    tmp.iter().copied().collect()
}

fn push_buff_vfx_lights_world(n: &Npc, world: &World, out: &mut Lights) {
    if !n.can_display_buffs(
        world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
    ) {
        return;
    }
    push_buff_vfx_lights(n, out);
}

/// Sites 69-75 — `UpdateNPC_BuffApplyVFX`'s seven fire lights
/// (`NPC.cs:92403-92806`), in C# order: OnFire! 24 / Hellfire 323 /
/// Daybreak 189 light (1, 0.3, 0.1); Betsy's Curse 203 lights
/// (0.6, 0.1, 0.9); Frostburn 44 / Frostfire 324 light (0.1, 0.6, 1);
/// Cursed Inferno 39 lights (1, 0.3, 0.1). All at
/// `((int)(position.X / 16f), (int)(position.Y / 16f + 1f))` — the +1
/// rides INSIDE the truncation. The C# adds `netOffset` once at the
/// method head (`:92409`) and the `canDisplayBuffs` gate (`:92405`)
/// returns early (the fold above). The buff flags are this tick's
/// `UpdateNPC_BuffSetFlags` snapshot (`Npc::last_buff_flags`, stamped by
/// `Npc::update_preamble_with` from `npc_buffs.rs`'s `set_flags_tick` map,
/// `NPC.cs:93227-93412`): in C# `ApplyVFX` (`:91612`) runs AFTER
/// `BuffClearExpiredBuffs` (`:91610`), and a slot whose `buffTime` went
/// 1->0 this tick already set its flag before the decrement, so its final
/// tick still adds the light (audit 4 c12658). Live `has_buff` is NOT the
/// gate (it dropped that expiry tick). Every dust arm is the wholesale skip.
pub(crate) fn buff_vfx_lights(n: &Npc) -> Vec<Light> {
    let mut tmp = Lights::new();
    push_buff_vfx_lights(n, &mut tmp);
    tmp.iter().copied().collect()
}

fn push_buff_vfx_lights(n: &Npc, out: &mut Lights) {
    if !can_display_buffs(n) {
        return; // `:92405-92408`
    }
    let pos = n_pos(n) + n.net_offset;
    let x = (pos.x / 16.0) as i32;
    let y = (pos.y / 16.0 + 1.0) as i32;
    let b = &n.last_buff_flags;
    if b.on_fire {
        out.push((x, y, [1.0, 0.3, 0.1])); // `:92507`
    }
    if b.on_fire3 {
        out.push((x, y, [1.0, 0.3, 0.1])); // `:92524`
    }
    if b.daybreak {
        out.push((x, y, [1.0, 0.3, 0.1])); // `:92540`
    }
    if b.betsys_curse {
        out.push((x, y, [0.6, 0.1, 0.9])); // `:92555`
    }
    if b.on_frost_burn {
        out.push((x, y, [0.1, 0.6, 1.0])); // `:92740`
    }
    if b.on_frost_burn2 {
        out.push((x, y, [0.1, 0.6, 1.0])); // `:92756`
    }
    if b.on_fire2 {
        out.push((x, y, [1.0, 0.3, 0.1])); // `:92772`
    }
}

/// Sites 79/80 — `UpdateNPC_CastLights`' RNG-free arms
/// (`NPC.cs:93684-93692`): the Cyborg 209's rocket-pose light
/// (`ai[0] == 12`, `base.Top`, (0.3, 0.1, 0.1) — the Top overload
/// truncates the quotient per axis) and the UndeadMiner 44's helmet
/// lamp at `((int)(position.X + width/2) / 16, (int)(position.Y + 4) /
/// 16)` — TRUNCATED centre x, +4 y — (0.9, 0.75, 0.5). RAW position
/// (the method's only netOffset wrap is the gold-critter block's,
/// `:93614`/`:93634`). The 160/254-261/634/635/209 flicker arms draw
/// `Main.rand.Next(28, 42)` every tick — [`cast_flicker_light`] consumes it
/// at the tick head for 160/209/634/635 and the 254-261 mushroom kinds
/// (FungiSpore 261 included) via `Npc::cast_flicker_lights` in `npc.rs`.
///
/// State-gated arms read the tick's snapshots, not the post-AI state
/// (audit 4 c12662): the Cyborg 209 rocket pose (`ai[0] == 12`) checks
/// `Npc::pre_ai_ai0` (the value at `AI()` entry — C# evaluates `:93684`
/// in `UpdateNPC_CastLights` at `:91585`, before `AI()` at `:91657` writes
/// `ai[0] = 12` in the town attack ladder, `:56122`).
pub(crate) fn cast_lights(n: &Npc) -> Vec<Light> {
    let mut tmp = Lights::new();
    push_cast_lights(n, &mut tmp);
    tmp.iter().copied().collect()
}

fn push_cast_lights(n: &Npc, out: &mut Lights) {
    let t = cs_type(n);
    let (w, h) = n.size();
    let pos = n_pos(n);
    if t == 209 && n.pre_ai_ai0 == 12.0 {
        out.push((
            tile_x(pos, w, XAnchor::Top),
            tile_y(pos, h, XAnchor::Top),
            [0.3, 0.1, 0.1],
        ));
    }
    if t == 44 {
        out.push((
            (pos.x + int_half(w)) as i32 / 16,
            (pos.y + 4.0) as i32 / 16,
            [0.9, 0.75, 0.5],
        ));
    }
}

/// `NPC.UpdateNPC_CastLights`'s three RNG-bearing flicker arms
/// (`NPC.cs:93636-93683`), ONE `Next(28, 42)` each:
/// * type 160 (`:93636-93653`) — `(0.1, 0.3+n/2, 0.6+n) * 0.35`, with the
///   `townNpcVariationIndex == 1` red/blue swap;
/// * the `(type >= 254 && type <= 261) || type == 634 || type == 635` band
///   (`:93655-93670`) — the same triple, `0.65` for 634 else `0.35`
///   (covers 254-261 including the FungiSpore 261, which routes through
///   key 635 in `Npc::cast_flicker_lights`);
/// * Cyborg 209 (`:93672-93683`) — `(0.1, 0.3+n/2, 0.4+n/2) * 0.35`.
/// `n = Next(28, 42) * 0.005f + (270 - mouseTextColor) / 500f`; the anchor is
/// `(int)Center.X / 16` (`XAnchor::CenterTruncated`). The caller runs it at
/// the C#'s `UpdateNPC_CastLights` position (BEFORE `AI()`); `mouse_text_color`
/// is the live `Main.mouseTextColor` snapshot (`App::mouse_text_color`,
/// oscillating 190..255 per `Main.cs:18496-18503`; stamped onto the NPC at
/// the slot head — audit 4 c12663/c12664/c12666/c12667/c12670/c12671).
pub(crate) fn cast_flicker_light(
    t: i32,
    x: f32,
    y: f32,
    size: (f32, f32),
    variation: i32,
    mouse_text_color: u8,
    rng: &mut tr_core::UnifiedRandom,
) -> Option<Light> {
    let scale = match t {
        160 | 209 | 635 | 254..=261 => 0.35,
        634 => 0.65,
        _ => return None,
    };
    let num = rng.next_range(28, 42) as f32 * 0.005
        + (270 - mouse_text_color as i32) as f32 / 500.0;
    let mut r = 0.1f32;
    let g = 0.3 + num / 2.0;
    let mut b = if t == 209 { 0.4 + num / 2.0 } else { 0.6 + num };
    if t == 160 && variation == 1 {
        std::mem::swap(&mut r, &mut b);
    }
    let pos = glam::Vec2::new(x, y);
    Some((
        tile_x(pos, size.0, XAnchor::CenterTruncated),
        tile_y(pos, size.1, XAnchor::CenterTruncated),
        [r * scale, g * scale, b * scale],
    ))
}

/// The whole second-half feed for one NPC, in `UpdateNPC`'s call order
/// (`NPC.cs:91585` CastLights → `:91612` BuffApplyVFX → `:91657` AI →
/// `:91751` UpdateTrails). The AI arms are mutually exclusive by
/// aiStyle/type in the C#; the port evaluates each gate independently
/// (the same set fires). No arm draws RNG — the feed is draw-side safe.
/// State-gated arms that C# adds INSIDE the tick's state branch are fed
/// sim-side in-tick now (audit 4 c12629): the town states 14/24/25 push
/// onto `Npc::wants_ai_light` / `entity_lights` from `npc_ai_town`, and
/// the 75/ore/314/59 slime lights push from `npc_ai_slime` — the draw
/// side no longer reads their post-tick `ai[]`. Medusa 480's [`medusa_light`]
/// gates on the PRE-tick `ai[2]` snapshot (`Npc::pre_ai_ai2`) because the
/// type-480 AI arm is still deferred (`npc_ai_style3.rs` header); when
/// that arm lands it can instead push at `NPC.cs:57066`/`:57073` — the
/// pre-tick gate is exact tick-for-tick either way. The Cyborg 209 rocket
/// pose gates on `Npc::pre_ai_ai0` (audit 4 c12662) and the buff-VFX lights
/// read the tick's `Npc::last_buff_flags` snapshot (audit 4 c12658/c12662),
/// so no arm here reads a post-AI state transition.
///
/// A02-0077 — every arm here except [`trail_light`] is evaluated in C#
/// BEFORE the post-AI integration (`NPC.cs:91729-91737`): `CastLights`
/// (`:91585`), `BuffApplyVFX` (`:91612`) and `AI()` (`:91657`) read the
/// tick's pre-integration `position`. The feed is draw-side (after the
/// step), so it reads the AI-entry snapshot (`Npc::pre_ai_x`/`pre_ai_y`)
/// through [`n_pos`]; only `trail_light` (`:91751`, after the move) reads
/// the live `x`/`y`.
pub(crate) fn npc_lights_b(n: &Npc, world: &World, p: &LightParams) -> Lights {
    let mut out = Lights::new();
    push_cast_lights(n, &mut out);
    push_buff_vfx_lights_world(n, world, &mut out);
    if let Some(l) = destroyer_light(n, world) {
        out.push(l);
    }
    if let Some(l) = probe_light(n, world) {
        out.push(l);
    }
    if let Some(l) = town_slime_light(n, p) {
        out.push(l);
    }
    if let Some(l) = medusa_light(n) {
        out.push(l);
    }
    if let Some(l) = torch_zombie_light(n, world) {
        out.push(l);
    }
    if let Some(l) = armed_torch_zombie_light(n) {
        out.push(l);
    }
    if let Some(l) = fighter_tail_light(n) {
        out.push(l);
    }
    push_slime_lights(n, p, &mut out);
    push_trail_lights(n, &mut out);
    out
}

/// The raw top-left as a `Vec2` for the shared anchor helpers: the
/// AI-entry position snapshot (`pre_ai_x`/`pre_ai_y`, stamped right
/// before the AI dispatch), NOT the post-step `x`/`y`. C# `AddLight` /
/// `PlotTileLine` in `CastLights` (`NPC.cs:91585`), `BuffApplyVFX`
/// (`:91612`) and `AI()` (`:91657`) all run before `position += velocity`
/// (`:91737`) — A02-0077.
fn n_pos(n: &Npc) -> glam::Vec2 {
    glam::Vec2::new(n.pre_ai_x, n.pre_ai_y)
}

/// The C#'s `(float)(width / 2)` — integer division before the float cast
/// (`Entity.width` is an `int`). Odd boxes lose the 0.5; the float-half
/// `XAnchor::Center` form is a DIFFERENT anchor (`npc_lights_a::int_half`).
#[inline]
fn int_half(v: f32) -> f32 {
    (v as i32 / 2) as f32
}

/// The quotient-truncated centre tile x (`(int)((position.X +
/// (float)(width / 2)) / 16f)` — the common AI form, integer half).
fn tile_x_pos(x: f32, w: f32) -> i32 {
    ((x + int_half(w)) / 16.0) as i32
}

/// The quotient-truncated centre tile y (`(int)((position.Y +
/// (float)(height / 2)) / 16f)` — the common AI form, integer half).
fn tile_y_pos(y: f32, h: f32) -> i32 {
    ((y + int_half(h)) / 16.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn air() -> World {
        World::new("t".into(), 64, 64)
    }

    fn solid(w: &mut World, x: i32, y: i32) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn destroyer_head_lights_while_airborne_and_goes_dark_over_ground() {
        // `:50514-50518` — the head (134, 48×48) at (160, 160) in an air
        // world: centre (184, 184) → tile (11, 11), (0.3, 0.1, 0.05).
        let mut n = Npc::new(NpcKind::TheDestroyer, 160.0, 160.0, 1, 0.0);
        let w = air();
        let l = destroyer_light(&n, &w).expect("airborne head lights");
        assert_eq!(l, (11, 11, [0.3, 0.1, 0.05]));
        // A solid tile INSIDE the box flips flag2 → dark (tile (11,11)
        // spans 176..192, overlapping the 160..208 box).
        let mut w2 = air();
        solid(&mut w2, 11, 11);
        assert!(destroyer_light(&n, &w2).is_none());
        // netOffset is NOT added by AI_037 — the light stays put.
        n.net_offset = glam::Vec2::new(32.0, 0.0);
        assert_eq!(destroyer_light(&n, &w).unwrap().0, 11);
    }

    #[test]
    fn destroyer_body_ai2_one_stays_dark_but_the_tail_does_not() {
        // `:50516` — only the BODY (135) skips in its ai[2] == 1 state.
        let mut body = Npc::new(NpcKind::TheDestroyerBody, 160.0, 160.0, 1, 0.0);
        let w = air();
        body.ai[2] = 1.0;
        assert!(destroyer_light(&body, &w).is_none());
        body.ai[2] = 0.0;
        assert!(destroyer_light(&body, &w).is_some());
        let mut tail = Npc::new(NpcKind::TheDestroyerTail, 160.0, 160.0, 1, 0.0);
        tail.ai[2] = 1.0;
        assert!(destroyer_light(&tail, &w).is_some());
    }

    #[test]
    fn probe_lights_only_when_the_snapped_centre_is_open() {
        // `:51226-51232` — the Probe's 30×30 box at (160, 160). BOTH the
        // gate and the light truncate a centre computed from the raw
        // position: the gate `(int)160 + 30/2 = 175` then `/16 = 10`, the
        // light `(int)((160 + 15) / 16) = (int)10.9375 = 10` — the SAME
        // tile (there is no float-vs-int split for positive positions).
        // Open gate tile → light at (10, 10); solid gate tile → dark.
        let n = Npc::new(NpcKind::Probe, 160.0, 160.0, 1, 0.0);
        let mut w = air();
        assert_eq!(probe_light(&n, &w).unwrap(), (10, 10, [0.3, 0.1, 0.05]));
        solid(&mut w, 10, 10);
        assert!(probe_light(&n, &w).is_none());
    }

    #[test]
    fn the_hungry_115_never_lights_the_116_arm() {
        // The roster's Hungry is TheHungry 115; the `type == 116` light
        // (`NPC.cs:53036-53039`) belongs to the separate `TheHungryII`
        // kind and is fed sim-side (`npc_ai_eye::hungry_ii`'s `out.light`
        // through `wants_ai_light`) — never from `Hungry`, whose cs_type
        // resolves to 115. The 116 fallback stays a plain `cs_id()` row.
        let n = Npc::new(NpcKind::Hungry, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 115);
        let ii = Npc::new(NpcKind::TheHungryII, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&ii), 116);
    }

    #[test]
    fn town_state_lights_are_sim_side_not_draw_fed() {
        // Audit 4 c12629: the state-gated town arms (shimmer state 25
        // `NPC.cs:53845`, magic-attack state 14 `:55617`, arrival state 24
        // `:55765`) run INSIDE the tick in C#, before that tick's state
        // reset (`:53864`/`:55619`/`:55766`). They are fed sim-side in-tick
        // (`npc_ai_town`: `ShimmerFx::Light` / `magic_aura_color` ->
        // `wants_ai_light`), so the post-tick draw feed must emit NOTHING
        // for a town NPC in those states — no one-tick-late gate and no
        // double feed.
        let w = air();
        let p = LightParams::default();
        for (kind, name) in [(NpcKind::Guide, "Guide"), (NpcKind::Dryad, "Dryad")] {
            let mut n = Npc::new(kind, 160.0, 160.0, 1, 0.0);
            for state in [14.0, 24.0, 25.0] {
                n.ai[0] = state;
                n.ai[1] = 60.0;
                n.ai[2] = 0.0;
                assert!(
                    npc_lights_b(&n, &w, &p).is_empty(),
                    "{name} state {state}: the sim-side push owns the light"
                );
            }
        }
    }

    #[test]
    fn magic_aura_color_is_the_csharp_five_row_palette() {
        // `NPC.GetMagicAuraColor` (`NPC.cs:53529-53545`) + the
        // `MagicAuraColor` rows: the Dryad (20) base aura (40, 255, 80)/255;
        // variation 1 swaps to (90, 20, 210)/255 (`:53536-53539`).
        assert_eq!(
            magic_aura_color(20, 0),
            Some([40.0 / 255.0, 1.0, 80.0 / 255.0])
        );
        assert_eq!(
            magic_aura_color(20, 1),
            Some([90.0 / 255.0, 20.0 / 255.0, 210.0 / 255.0])
        );
        // Truffle 160 variation 1 swaps R<->B (`:53532-53535`); Princess
        // 663 variation 1 is (255, 0, 77)/255 (`:53540-53543`); an unrowed
        // type has no aura row.
        assert_eq!(
            magic_aura_color(160, 1),
            Some([255.0 / 255.0, 80.0 / 255.0, 40.0 / 255.0])
        );
        assert_eq!(magic_aura_color(663, 1), Some([255.0 / 255.0, 0.0, 77.0 / 255.0]));
        assert_eq!(magic_aura_color(1, 0), None);
    }

    #[test]
    fn medusa_charge_lights_the_offset_position() {
        // `NPC.cs:57066`/`:57073` — `Lighting.AddLight(Center, 0.9, 0.75,
        // 0.1)` inside the `ai[2] < 0` arms, with `position += netOffset`
        // (`:57032`/`:57072`). Medusa 480 is an 18x40 box: at (160, 160)
        // the centre (169, 180) is tile (10, 11); with offset (16, 0) the
        // centre (185, 180) is tile (11, 11). The gate reads the PRE-tick
        // `pre_ai_ai2` snapshot (the `ai[2]` the C# arm branched on).
        let mut n = Npc::new(NpcKind::Medusa, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 480);
        assert!(medusa_light(&n).is_none(), "fresh ai[2] == 0 does not light");
        n.ai[2] = -5.0;
        n.pre_ai_ai2 = -5.0;
        assert_eq!(medusa_light(&n), Some((10, 11, [0.9, 0.75, 0.1])));
        n.net_offset = glam::Vec2::new(16.0, 0.0);
        assert_eq!(medusa_light(&n), Some((11, 11, [0.9, 0.75, 0.1])));
        n.ai[2] = 0.0;
        n.pre_ai_ai2 = 0.0;
        assert!(medusa_light(&n).is_none(), "ai[2] == 0 is not charging");
        n.ai[2] = 5.0;
        n.pre_ai_ai2 = 5.0;
        assert!(medusa_light(&n).is_none(), "positive ai[2] is not charging");
        // C# `:57020-57027` wind-up start: pre-tick `ai[2] == 0` writes it
        // negative and adds NO light — the post-tick negative must not light.
        n.ai[2] = -200.0;
        n.pre_ai_ai2 = 0.0;
        assert!(medusa_light(&n).is_none(), "wind-up start tick adds no light");
        // C# `:57066`/`:57073`: the abort/end tick still lights even though
        // the post-tick `ai[2]` is `num21`/`num22` (>= 0).
        n.ai[2] = 300.0;
        n.pre_ai_ai2 = -1.0;
        assert_eq!(
            medusa_light(&n),
            Some((11, 11, [0.9, 0.75, 0.1])),
            "end/abort reset tick still lights"
        );
        // The type gate: only 480 lights.
        let mut z = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        z.pre_ai_ai2 = -5.0;
        assert!(medusa_light(&z).is_none());
    }

    #[test]
    fn torch_zombie_neighbour_passes_out_of_world() {
        // `NPC.cs:57590-57623` — type 590: `num53 = (int)(position.Y + 6)
        // / 16`; facing left the column is `(int)(Center.X - 22) / 16`
        // with neighbour `col + 1`, facing right `(int)(Center.X + 14) /
        // 16` with neighbour `col - 1`. Both tiles are read with
        // `Framing.GetTileSafely` (`:57597-57599`): out of world it is a
        // FRESH `Tile` (liquid 0), so the neighbour check PASSES; the main
        // column must be in-world. The 18x40 TorchZombie at (160, 160)
        // defaults to sprite_dir -1: num53 = (166) / 16 = 10, col =
        // (169 - 22) / 16 = 9 → light (9, 10, 1 / 0.95 / 0.8).
        let w = air();
        let mut n = Npc::new(NpcKind::TorchZombie, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 590);
        assert_eq!(
            torch_zombie_light(&n, &w),
            Some((9, 10, [1.0, 0.95, 0.8]))
        );
        // Facing right: (169 + 14) / 16 = 183 / 16 = 11.
        n.sprite_dir = 1;
        assert_eq!(
            torch_zombie_light(&n, &w),
            Some((11, 10, [1.0, 0.95, 0.8]))
        );
        // netOffset is added before the column math (`:57592`): at
        // (176, 160) Center.X = 185 → left (185 - 22) / 16 = 10, right
        // (185 + 14) / 16 = 12.
        n.sprite_dir = -1;
        n.net_offset = glam::Vec2::new(16.0, 0.0);
        assert_eq!(
            torch_zombie_light(&n, &w),
            Some((10, 10, [1.0, 0.95, 0.8]))
        );
        n.sprite_dir = 1;
        assert_eq!(
            torch_zombie_light(&n, &w),
            Some((12, 10, [1.0, 0.95, 0.8]))
        );
        // In-world liquid blocks it on EITHER the neighbour or its own
        // column (offset left-facing: col 10, neighbour 11, row 10).
        n.sprite_dir = -1;
        let mut wl = air();
        let i = wl.index(11, 10);
        wl.tiles[i].liquid = 100;
        assert!(
            torch_zombie_light(&n, &wl).is_none(),
            "liquid in the neighbour blocks"
        );
        let mut wl2 = air();
        let i = wl2.index(10, 10);
        wl2.tiles[i].liquid = 100;
        assert!(
            torch_zombie_light(&n, &wl2).is_none(),
            "liquid in the torch column blocks"
        );
        // Out-of-world neighbour passes (fresh tile is dry): facing left
        // at the last column 63 (cx = 1030 → x = 1021) the neighbour is
        // 64.
        let mut edge = Npc::new(NpcKind::TorchZombie, 1021.0, 160.0, 1, 0.0);
        assert_eq!(
            torch_zombie_light(&edge, &w),
            Some((63, 10, [1.0, 0.95, 0.8]))
        );
        // Facing right at column 0 (cx = 0 → x = -9) the neighbour is -1.
        // A02-0077: the arm reads the pre-AI snapshot, so move that one.
        edge.pre_ai_x = -9.0;
        edge.sprite_dir = 1;
        assert_eq!(
            torch_zombie_light(&edge, &w),
            Some((0, 10, [1.0, 0.95, 0.8]))
        );
        // Out-of-world MAIN column → None even though its neighbour is
        // dry.
        edge.sprite_dir = 1;
        edge.pre_ai_x = 2000.0;
        assert!(torch_zombie_light(&edge, &w).is_none());
        // A non-590 kind never lights.
        let z = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        assert!(torch_zombie_light(&z, &w).is_none());
    }

    #[test]
    fn armed_torch_zombie_lights_dry_at_its_offset() {
        // `NPC.cs:57624-57647` — type 591: while `!wet`, the Vector2 arm
        // lights (Center.X - 36, position.Y + 24) facing left / (Center.X
        // + 28, position.Y + 24) facing right, quotient-truncated per axis
        // (`Lighting.cs:139-147`), (1, 0.95, 0.8), with netOffset added
        // (`:57626`/`:57646`). Center.X = 169, position.Y + 24 = 184:
        // left (133 / 16, 184 / 16) = (8, 11).
        let mut n = Npc::new(NpcKind::ArmedTorchZombie, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 591);
        assert_eq!(
            armed_torch_zombie_light(&n),
            Some((8, 11, [1.0, 0.95, 0.8]))
        );
        // Right: (169 + 28) / 16 = 197 / 16 = 12.
        n.sprite_dir = 1;
        assert_eq!(
            armed_torch_zombie_light(&n),
            Some((12, 11, [1.0, 0.95, 0.8]))
        );
        // netOffset (16, 0): Center.X = 185 → left 149 / 16 = 9, right
        // 213 / 16 = 13.
        n.sprite_dir = -1;
        n.net_offset = glam::Vec2::new(16.0, 0.0);
        assert_eq!(
            armed_torch_zombie_light(&n),
            Some((9, 11, [1.0, 0.95, 0.8]))
        );
        n.sprite_dir = 1;
        assert_eq!(
            armed_torch_zombie_light(&n),
            Some((13, 11, [1.0, 0.95, 0.8]))
        );
        // `wet` turns the torch off (`:57627`).
        n.wet = true;
        assert!(armed_torch_zombie_light(&n).is_none());
    }

    #[test]
    fn fighter_tail_martian_walker_lights_top_plus_20() {
        // `:59089` — the Walker's 34×110 box at (160, 176): Top =
        // (160+17, 176) + (0, 20) = (177, 196) → (11, 12),
        // (0.3, 0.3, 0.7). RAW position — netOffset must not move it.
        let mut n = Npc::new(NpcKind::MartianWalker, 160.0, 176.0, 1, 0.0);
        let l = fighter_tail_light(&n).expect("walker tail lights");
        assert_eq!(l, (11, 12, [0.3, 0.3, 0.7]));
        n.net_offset = glam::Vec2::new(16.0, 0.0);
        assert_eq!(fighter_tail_light(&n).unwrap(), l);
    }

    #[test]
    fn fighter_tail_desert_ghouls_light_top_plus_15() {
        // `NPC.cs:59091-59105` — types 525/526/527 light `Top + (0, 15)`
        // with `Vector3(rgb) * scale`: (0.7, 1, 0.2)*0.5,
        // (1, 1, 0.5)*0.4, (0.6, 0.3, 1)*0.4, quotient-truncated per axis
        // (`Lighting.cs:139-147`). The ghouls' 24x44 box at (160, 176):
        // Top = (172, 176); + (0, 15) = (172, 191) → tile (10, 11).
        // RAW position (the tail is unwrapped).
        for (kind, cs, want) in [
            (NpcKind::DesertGhoulCorruption, 525, [0.35, 0.5, 0.1]),
            (NpcKind::DesertGhoulCrimson, 526, [0.4, 0.4, 0.2]),
        ] {
            let n = Npc::new(kind, 160.0, 176.0, 1, 0.0);
            assert_eq!(cs_type(&n), cs);
            assert_eq!(fighter_tail_light(&n), Some((10, 11, want)));
        }
        // 527: `0.6f32 * 0.4f32 = 0.24000001` and `0.3f32 * 0.4f32 =
        // 0.120000005` under f32 rounding (the C# `new Vector3(0.6f,
        // 0.3f, 1f) * 0.4f` rides the same float product), not the
        // decimal literals 0.24 / 0.12.
        let n = Npc::new(NpcKind::DesertGhoulHallow, 160.0, 176.0, 1, 0.0);
        assert_eq!(cs_type(&n), 527);
        let l = fighter_tail_light(&n).expect("ghoul tail lights");
        assert_eq!((l.0, l.1), (10, 11));
        assert_eq!(l.2, [0.6 * 0.4, 0.3 * 0.4, 1.0 * 0.4]);
        assert!((l.2[0] - 0.24).abs() < 1e-6);
        assert!((l.2[1] - 0.12).abs() < 1e-6);
        assert!((l.2[2] - 0.4).abs() < 1e-6);
        // A plain zombie never matches the tail.
        let z = Npc::new(NpcKind::Zombie, 160.0, 176.0, 1, 0.0);
        assert!(fighter_tail_light(&z).is_none());
    }

    #[test]
    fn slime_lantern_and_lava_arms_are_sim_side_not_draw_fed() {
        // Audit 4 c12625: the 75-lantern light (`NPC.cs:61038-61041`) and
        // the LavaSlime 59 light (`:62168-62174`, netOffset `:62170`/`:62174`)
        // are pushed onto `Npc::wants_ai_light` by
        // `npc_ai_slime::ai_001_slimes` at the C# AddLight point. The draw
        // feed must NOT emit them again (the double-feed).
        let mut p = LightParams::default();
        p.time_for_visuals = 180.0;
        let mut n = Npc::new(NpcKind::Slime, 160.0, 160.0, 1, 0.0);
        n.ai[1] = 75.0;
        assert!(slime_lights(&n, &p).is_empty(), "75 lantern is sim-side");
        let mut lava = Npc::new(NpcKind::LavaSlime, 160.0, 160.0, 1, 0.0);
        lava.net_offset = glam::Vec2::new(16.0, 0.0);
        assert!(slime_lights(&lava, &p).is_empty(), "LavaSlime 59 is sim-side");
    }

    #[test]
    fn rainbow_and_golden_slime_arms_light_their_colours() {
        // `NPC.cs:61751-61760` — RainbowSlime 244 lights
        // Main.DiscoR/G/B / 255 at the quotient-truncated centre. The
        // 60x42 box at (160, 160): ((160 + 30) / 16, (160 + 21) / 16) =
        // (190 / 16, 181 / 16) = (11, 11).
        let mut p = LightParams::default();
        p.disco = [200, 100, 50];
        let n = Npc::new(NpcKind::RainbowSlime, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 244);
        assert_eq!(
            slime_lights(&n, &p),
            vec![(11, 11, [200.0 / 255.0, 100.0 / 255.0, 50.0 / 255.0])]
        );
        // `NPC.cs:61811-61814` — GoldenSlime 667 lights the fixed
        // `new Color(204, 181, 72, 255)` / 255 * 1.1 at the
        // quotient-truncated centre. The 24x18 box at (160, 160):
        // (172 / 16, 169 / 16) = (10, 10).
        let g = Npc::new(NpcKind::GoldenSlime, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&g), 667);
        assert_eq!(
            slime_lights(&g, &LightParams::default()),
            vec![(
                10,
                10,
                [
                    204.0 / 255.0 * 1.1,
                    181.0 / 255.0 * 1.1,
                    72.0 / 255.0 * 1.1,
                ]
            )]
        );
        // A blue slime never matches any of these arms (676 is fed by the
        // dedicated `npc_lights::shimmer_slime_light` draw feed to avoid
        // the double-feed).
        let blue = Npc::new(NpcKind::Slime, 160.0, 160.0, 1, 0.0);
        assert!(slime_lights(&blue, &p).is_empty());
        // The shimmer torch-id overload truncates BEFORE dividing
        // (`Lighting.cs:155-159`). These assertions pin the expected tile
        // VALUES only: for any integer divisor >= 1 truncation toward zero
        // makes `(int)v / 16` identical to `(int)(v / 16f)` for every finite
        // v, so `CenterTruncated` and `Center` agree on all inputs and this
        // test cannot discriminate the two formulas (audit 4 c12674).
        let pos = glam::Vec2::new(175.9, 175.9);
        assert_eq!(tile_x(pos, 0.0, XAnchor::CenterTruncated), 10);
        assert_eq!(tile_x(pos, 0.0, XAnchor::Center), 10);
        let neg = glam::Vec2::new(-1.0, -1.0);
        assert_eq!(tile_x(neg, 0.0, XAnchor::CenterTruncated), 0);
        assert_eq!(tile_x(neg, 0.0, XAnchor::Center), 0);
    }

    #[test]
    fn illuminant_slime_trail_emits_nine_duplicates() {
        // `:92094-92098` — mode 4 (138) loops oldPos.Length-1 = 9 times
        // over the SAME raw tile. The 24×18 box at (160.9, 176.9):
        // (int)160.9/16 = 10, (int)176.9/16 = 11.
        let n = Npc::new(NpcKind::IlluminantSlime, 160.9, 176.9, 1, 0.0);
        let ls = trail_light(&n);
        assert_eq!(ls.len(), 9);
        assert!(ls.iter().all(|&l| l == (10, 11, [0.3, 0.0, 0.2])));
        // A non-trail kind emits nothing.
        let z = Npc::new(NpcKind::Zombie, 160.0, 176.0, 1, 0.0);
        assert!(trail_light(&z).is_empty());
    }

    #[test]
    fn buff_vfx_lights_the_offset_tile_plus_one_row() {
        // `:92507` — OnFire! 24 at ((int)(x/16), (int)(y/16 + 1)). The
        // zombie at (160, 160) + offset (0, 16): x = 10, y = (176/16+1)
        // = 12. The +1 rides INSIDE the truncation. The lights read the
        // tick's `UpdateNPC_BuffSetFlags` snapshot (`Npc::last_buff_flags`).
        let mut n = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        n.net_offset = glam::Vec2::new(0.0, 16.0);
        assert!(buff_vfx_lights(&n).is_empty(), "no flag, no light");
        n.last_buff_flags.on_fire = true;
        let ls = buff_vfx_lights(&n);
        assert_eq!(ls, vec![(10, 12, [1.0, 0.3, 0.1])]);
        // Betsy's Curse 203 is the purple one.
        let mut m = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        m.last_buff_flags.betsys_curse = true;
        assert_eq!(buff_vfx_lights(&m)[0].2, [0.6, 0.1, 0.9]);
    }

    #[test]
    fn buff_vfx_lights_survives_the_expiry_tick() {
        // Audit 4 c12658 — on the tick `buff_time` goes 1 -> 0 C#
        // `UpdateNPC_BuffSetFlags` still sets `onFire` (`:93277`) before
        // `BuffClearExpiredBuffs` (`:91610`) drops the slot, and
        // `BuffApplyVFX` (`:91612`) adds the light from the flag. The
        // preamble's flag snapshot keeps that final-tick light.
        let mut n = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        n.buffs.add_buff(24, 1);
        n.update_preamble(1.0 / 60.0);
        assert!(!n.buffs.has_buff(24), "the expired slot is cleared");
        assert_eq!(buff_vfx_lights(&n), vec![(10, 11, [1.0, 0.3, 0.1])]);
        // The next tick (flag no longer set) goes dark.
        n.update_preamble(1.0 / 60.0);
        assert!(buff_vfx_lights(&n).is_empty());
    }

    #[test]
    fn cast_lights_cyborg_209_uses_the_pre_ai_ai0_snapshot() {
        // Audit 4 c12662 — C# `:93684` `if (ai[0] == 12f)` runs in
        // `UpdateNPC_CastLights` (`:91585`) BEFORE `AI()` (`:91657`), whose
        // town ladder writes `ai[0] = 12f` (`:56122`). The light follows the
        // PRE-tick snapshot (`Npc::pre_ai_ai0`), not the post-AI value.
        let mut n = Npc::new(NpcKind::Cyborg, 160.0, 160.0, 1, 0.0);
        assert_eq!(cs_type(&n), 209);
        // Pre-tick 12, post-tick reset to 0: this frame still lights.
        n.ai[0] = 0.0;
        n.pre_ai_ai0 = 12.0;
        let ls = cast_lights(&n);
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].2, [0.3, 0.1, 0.1]);
        // Pre-tick 0, AI wrote 12: no light until the next tick.
        n.ai[0] = 12.0;
        n.pre_ai_ai0 = 0.0;
        assert!(cast_lights(&n).is_empty());
    }

    #[test]
    fn undead_miner_helmet_lamp_truncates_the_centre() {
        // `:93691` — ((int)(x + width/2)/16, (int)(y + 4)/16). The 18×40
        // miner at (160, 160): (169/16, 164/16) = (10, 10),
        // (0.9, 0.75, 0.5). RAW position.
        let mut n = Npc::new(NpcKind::UndeadMiner, 160.0, 160.0, 1, 0.0);
        let ls = cast_lights(&n);
        assert_eq!(ls, vec![(10, 10, [0.9, 0.75, 0.5])]);
        n.net_offset = glam::Vec2::new(16.0, 0.0);
        assert_eq!(cast_lights(&n), ls, "the 44 arm reads RAW position");
    }

    #[test]
    fn the_feed_runs_cast_then_buff_then_ai_then_trail() {
        // `UpdateNPC`'s call order: CastLights (`NPC.cs:91585`) →
        // BuffApplyVFX (`:91612`) → AI (`:91657`) → UpdateTrails
        // (`:91751`).
        let w = air();
        let p = LightParams::default();
        // Cast before buff: UndeadMiner 44's helmet lamp (`:93691`,
        // (10,10)) precedes OnFire! 24's buff light (`:92507`, (10,11)).
        let mut miner = Npc::new(NpcKind::UndeadMiner, 160.0, 160.0, 1, 0.0);
        miner.buffs.add_buff(24, 600);
        miner.last_buff_flags.on_fire = true;
        assert!(miner.buffs.has_buff(24), "UndeadMiner is immune only to 20");
        let ls = npc_lights_b(&miner, &w, &p);
        assert_eq!(ls.len(), 2);
        assert_eq!(ls[0], (10, 10, [0.9, 0.75, 0.5]), "cast light first");
        assert_eq!(ls[1], (10, 11, [1.0, 0.3, 0.1]), "buff second");
        // Buff-only: LavaSlime 59's slime AI light (`:62171`) is sim-side
        // (`npc_ai_slime::ai_001_slimes` -> `wants_ai_light`), so the draw
        // feed emits only its Betsy's Curse 203 buff light (`:92555`,
        // (10, 11), purple) — no double feed. OnFire! 24 cannot be used:
        // LavaSlime is in the SpecificallyImmuneTo {20, 24, 323} row
        // (`NPCID.cs:751-757`).
        let mut lava = Npc::new(NpcKind::LavaSlime, 160.0, 160.0, 1, 0.0);
        lava.buffs.add_buff(203, 600);
        lava.last_buff_flags.betsys_curse = true;
        assert!(lava.buffs.has_buff(203));
        let ls = npc_lights_b(&lava, &w, &p);
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0], (10, 11, [0.6, 0.1, 0.9]), "buff light; 59 AI arm is sim-side");
        // Buff before trail: an IlluminantSlime on fire emits the buff
        // light then the trail's nine duplicates; no AI arm matches 138.
        let mut n = Npc::new(NpcKind::IlluminantSlime, 160.0, 160.0, 1, 0.0);
        n.last_buff_flags.on_fire = true;
        let ls = npc_lights_b(&n, &w, &p);
        assert_eq!(ls.len(), 10);
        assert_eq!(ls[0], (10, 11, [1.0, 0.3, 0.1]), "buff first");
        assert_eq!(ls[1], (10, 10, [0.3, 0.0, 0.2]), "trail after");
    }

    /// F191 c1206 / audit 4 c12668-c12671 — `NPC.cs:93655-93670`: the
    /// mushroom band 254-261 (like 634/635) draws one `Next(28, 42)` and
    /// adds `(0.1, 0.3+n/2, 0.6+n)` at scale 0.35 (634: 0.65). The
    /// FungiSpore 261 is inside the band and spends its `Next(28, 42)`
    /// here at the UpdateNPC CastLights slot (routed through key 635).
    #[test]
    fn cast_flicker_light_covers_the_254_to_261_mushroom_band() {
        for t in 254..=261 {
            for mtc in [255u8, 200u8] {
                let mut rng = tr_core::UnifiedRandom::new(431);
                let mut twin = tr_core::UnifiedRandom::new(431);
                let num =
                    twin.next_range(28, 42) as f32 * 0.005 + (270 - mtc as i32) as f32 / 500.0;
                let l = cast_flicker_light(t, 160.0, 160.0, (24.0, 24.0), 0, mtc, &mut rng)
                    .unwrap_or_else(|| panic!("type {t} must add the flicker light"));
                assert_eq!((l.0, l.1), (10, 10), "type {t} anchor");
                let want = [
                    0.1f32 * 0.35,
                    (0.3f32 + num / 2.0) * 0.35,
                    (0.6f32 + num) * 0.35,
                ];
                assert_eq!(l.2, want, "type {t} colour (mtc {mtc})");
                assert_eq!(rng.peek(), twin.peek(), "type {t}: exactly one Next(28,42)");
            }
        }
        // Audit 4 c12663-c12671 — the live `Main.mouseTextColor` changes
        // the colour (255 vs 190: additive term 0.03 vs 0.16).
        let mut r_a = tr_core::UnifiedRandom::new(431);
        let mut r_b = tr_core::UnifiedRandom::new(431);
        let a = cast_flicker_light(254, 160.0, 160.0, (24.0, 24.0), 0, 255, &mut r_a).unwrap();
        let b = cast_flicker_light(254, 160.0, 160.0, (24.0, 24.0), 0, 190, &mut r_b).unwrap();
        assert!(b.2[1] > a.2[1] && b.2[2] > a.2[2], "mtc 190 must be brighter than 255");
        // A refusal (a type outside every band) draws nothing.
        let mut rng = tr_core::UnifiedRandom::new(431);
        assert!(cast_flicker_light(265, 160.0, 160.0, (24.0, 24.0), 0, 255, &mut rng).is_none());
        assert_eq!(rng.peek(), tr_core::UnifiedRandom::new(431).peek());
    }

    #[test]
    fn buff_vfx_can_display_buffs_clears_golem_only_under_ftw() {
        // `NPC.cs:17887`/`:18052-18066`: the Golem 245-248 rows clear
        // `canDisplayBuffs` only under `Main.getGoodWorld`; stock keeps it
        // true (and the free head 249 keeps it true either way).
        let stock = air();
        let mut ftw = air();
        ftw.seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        for kind in [
            NpcKind::Golem,
            NpcKind::GolemHead,
            NpcKind::GolemFistLeft,
            NpcKind::GolemFistRight,
        ] {
            let mut n = Npc::new(kind, 160.0, 160.0, 1, 0.0);
            n.last_buff_flags.on_fire = true;
            assert!(
                !buff_vfx_lights_world(&n, &stock).is_empty(),
                "{kind:?} stock keeps canDisplayBuffs"
            );
            assert!(
                buff_vfx_lights_world(&n, &ftw).is_empty(),
                "{kind:?} FTW clears canDisplayBuffs"
            );
        }
        let mut free = Npc::new(NpcKind::GolemHeadFree, 160.0, 160.0, 1, 0.0);
        free.last_buff_flags.on_fire = true;
        assert!(!buff_vfx_lights_world(&free, &ftw).is_empty(), "249 keeps true");
    }

    /// A02-0077 — C# `UpdateNPC_CastLights` (`:91585`),
    /// `UpdateNPC_BuffApplyVFX` (`:91612`) and `AI()` (`:91657`) all run
    /// BEFORE the post-AI integration (`:91729-91737`), so every light in
    /// this module except `trail_light` reads the pre-AI position snapshot
    /// (`pre_ai_x`/`pre_ai_y`), not the post-step `x`/`y`. `UpdateTrails`
    /// (`:91751`) runs AFTER the move and keeps the live position.
    #[test]
    fn a02_0077_lights_read_pre_ai_position_except_trail_which_is_post_step() {
        let w = air();
        // CastLights arm: UndeadMiner 44 at pre-AI (160, 160), stepped to
        // (400, 400) → still the pre-AI tile (10, 10), not (25, 25).
        let mut miner = Npc::new(NpcKind::UndeadMiner, 160.0, 160.0, 1, 0.0);
        miner.x = 400.0;
        miner.y = 400.0;
        assert_eq!(
            cast_lights(&miner),
            vec![(10, 10, [0.9, 0.75, 0.5])],
            "CastLights reads the pre-AI snapshot"
        );
        // Cyborg 209 rocket pose (`pre_ai_ai0 == 12`): Top anchor.
        let mut cyborg = Npc::new(NpcKind::Cyborg, 160.0, 160.0, 1, 0.0);
        cyborg.pre_ai_ai0 = 12.0;
        cyborg.x = 400.0;
        cyborg.y = 400.0;
        assert_eq!(cast_lights(&cyborg), vec![(10, 10, [0.3, 0.1, 0.1])]);
        // BuffApplyVFX arm: OnFire! 24 → ((int)(x/16), (int)(y/16+1)).
        let mut buffed = Npc::new(NpcKind::Zombie, 160.0, 160.0, 1, 0.0);
        buffed.last_buff_flags.on_fire = true;
        buffed.x = 400.0;
        buffed.y = 400.0;
        assert_eq!(
            buff_vfx_lights(&buffed),
            vec![(10, 11, [1.0, 0.3, 0.1])],
            "BuffApplyVFX reads the pre-AI snapshot"
        );
        // AI arms: Destroyer head, Probe gate+light, TorchZombie.
        let mut dh = Npc::new(NpcKind::TheDestroyer, 160.0, 160.0, 1, 0.0);
        dh.x = 400.0;
        dh.y = 400.0;
        assert_eq!(destroyer_light(&dh, &w), Some((11, 11, [0.3, 0.1, 0.05])));
        let mut probe = Npc::new(NpcKind::Probe, 160.0, 160.0, 1, 0.0);
        probe.x = 400.0;
        probe.y = 400.0;
        assert_eq!(probe_light(&probe, &w), Some((10, 10, [0.3, 0.1, 0.05])));
        let mut tz = Npc::new(NpcKind::TorchZombie, 160.0, 160.0, 1, 0.0);
        tz.x = 400.0;
        tz.y = 400.0;
        assert_eq!(torch_zombie_light(&tz, &w), Some((9, 10, [1.0, 0.95, 0.8])));
        // Trail mode 4 (UpdateTrails after integration) reads the live
        // post-step position: (400, 400) → tile (25, 25), nine copies.
        let mut slime = Npc::new(NpcKind::IlluminantSlime, 160.0, 160.0, 1, 0.0);
        slime.x = 400.0;
        slime.y = 400.0;
        let trail = trail_light(&slime);
        assert_eq!(trail.len(), 9);
        assert!(trail.iter().all(|&l| l == (25, 25, [0.3, 0.0, 0.2])));
    }

    /// C0836 — `NPC.cs:51116`/`:51232`: a mounted Probe's `Center` is written
    /// by `AI_005` BEFORE the type-139 `AddLight` reads `position`, so the
    /// draw feed must not use the pre-AI snapshot for it. The post-tick
    /// `noTileCollide` raw integration added `(vx, vy)`; `x - vx` recovers
    /// the mount position.
    #[test]
    fn a5_c0836_probe_mounted_uses_pre_integration_mount_position() {
        let w = air();
        let mut n = Npc::new(NpcKind::Probe, 100.0, 100.0, 1, 0.0);
        // Mount position (160, 160), velocity 40: post-integration x = 200.
        n.x = 200.0;
        n.y = 160.0;
        n.vx = 40.0;
        n.vy = 0.0;
        n.ai[3] = 1.0;
        assert_eq!(
            probe_light(&n, &w),
            Some((10, 10, [0.3, 0.1, 0.05])),
            "mounted light follows the mount center, not pre_ai (7, 7) or post-step (13, 10)"
        );
        // Unmounted (`ai[3] == 0`) keeps the pre-AI snapshot.
        n.ai[3] = 0.0;
        assert_eq!(
            probe_light(&n, &w),
            Some((7, 7, [0.3, 0.1, 0.05])),
            "unmounted Probe still reads pre_ai_x/pre_ai_y"
        );
    }

    /// C0837 — the per-NPC per-frame draw feed is inline (`Lights`, fixed
    /// stack buffer, no `Vec`/`vec!` allocation): C# `UpdateNPC_CastLights`,
    /// `BuffApplyVFX` and `AI` call `Lighting.AddLight` directly without
    /// per-NPC heap lists. Worst case is 7 buff + 9 trail = 16 entries.
    #[test]
    fn a5_c0837_npc_lights_b_feed_is_inline_without_heap_vec() {
        assert!(
            std::mem::size_of::<Lights>()
                <= 24 * std::mem::size_of::<Light>() + std::mem::size_of::<usize>(),
            "Lights is a fixed stack buffer"
        );
        let w = air();
        let p = LightParams::default();
        let mut n = Npc::new(NpcKind::IlluminantSlime, 160.0, 160.0, 1, 0.0);
        n.last_buff_flags.on_fire = true;
        n.last_buff_flags.on_fire3 = true;
        n.last_buff_flags.daybreak = true;
        n.last_buff_flags.betsys_curse = true;
        n.last_buff_flags.on_frost_burn = true;
        n.last_buff_flags.on_frost_burn2 = true;
        n.last_buff_flags.on_fire2 = true;
        let ls = npc_lights_b(&n, &w, &p);
        assert_eq!(ls.len(), 7 + 9, "7 buff lights then 9 trail copies");
        assert_eq!(ls.iter().count(), 16);
        assert_eq!(ls[6], (10, 11, [1.0, 0.3, 0.1]), "last buff light");
        assert_eq!(ls[15], (10, 10, [0.3, 0.0, 0.2]), "last trail light");
        // Source pin: the feed and its push helpers never touch `Vec`.
        let src = include_str!("npc_lights_b.rs").replace("\r\n", "\n");
        let start = src.find("pub(crate) fn npc_lights_b(").expect("feed fn");
        let body = &src[start..start + src[start..].find("\n}\n").expect("feed end") + 3];
        assert!(!body.contains("Vec"), "npc_lights_b must not allocate a Vec");
        assert!(!body.contains("vec!["), "npc_lights_b must not allocate a vec!");
        assert!(body.contains("push_trail_lights(n, &mut out)"));
    }
}
