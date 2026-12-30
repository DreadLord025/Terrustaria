//! The chat-portrait DRAW (W4-g58 retire) — `Main.DrawNPCPortrait`
//! (`Main.cs:41388-41527`) from `NPCChatPanel.Draw`
//! (`NPCChatPanel.cs:79`); the hop-state's first CONSUMER (research/240
//! §4). Scope: the `Disabled` gate (`:41391-41394`), the unconditional
//! backdrop (`:41445`) + name label (`:41522-41526`), the `Detailed`
//! portrait sprite (`:41447-41450`, default preference 0), and the
//! `CloseUp`/`FullBodyRetro` dummy-NPC body draws (`:41451-41521`) with
//! the `NPCID.Sets.NPCPortraits{,FullBodyRetro}Offsets` tables. The dead
//! wobble/sway (`:41417-41444`) dropped. Provider: [`super::chat_portrait_data`];
//! tests: [`super::chat_portrait_tests`].

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::chat_portrait_data::{is_shimmer_variant, portrait_sheet_name};
use super::text;
use crate::assets::Lookups;
use crate::npc::{Npc, NpcKind};

/// `DialoguePortraitDrawOption`'s draw arms (`Main.cs:41390-41521`):
/// `(window_backdrop, detailed_sprite)`. Disabled draws neither; Detailed
/// draws both; CloseUp/FullBodyRetro draw the window/backdrop plus the
/// dummy body (`draw_retro_dummy`) but not the Detailed sprite sheet.
/// K8-20.
pub(crate) fn portrait_arms(preference: u8) -> (bool, bool) {
    match preference {
        3 => (false, false), // Disabled (`:41391-41394`)
        0 => (true, true),   // Detailed (`:41445`, `:41447-41450`)
        _ => (true, false),  // CloseUp/FullBodyRetro: window + dummy body
    }
}

/// The portrait anchor (`Main.cs:41406-41407` + the hop lift
/// `:41425-41431`): `npcChatTopLeft + (-56 - 6, 56 + 6)`, `y += hop_lift` —
/// the CENTRE both sprites draw around (`origin = rect.Size()/2`).
pub(crate) fn portrait_anchor(panel_top_left: Vec2, frame_counter: i32) -> Vec2 {
    let v = panel_top_left + Vec2::new(-62.0, 62.0);
    Vec2::new(v.x, v.y + super::npc_chat::portrait_hop_lift(frame_counter))
}

/// The world/session inputs the `CloseUp` / `FullBodyRetro` dummy pass needs
/// beyond the NPC: the birthday-party hat (`A08-0118`: `BirthdayParty.PartyIsUp`,
/// `Main.moonPhase`, `Main.dayTime`) and the rainbow-slime hue clock
/// (`A08-0306`: `Main.GlobalTimeWrappedHourly`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PortraitEnv {
    pub party_is_up: bool,
    pub moon_phase: i32,
    pub day_time: bool,
    pub global_time: f32,
}

/// `Main.DrawNPCPortrait` (`Main.cs:41388-41527`). `preference`: 0 Detailed /
/// 1 CloseUp / 2 FullBodyRetro / 3 Disabled — 3 returns (`:41391-41394`);
/// the provider/texture gates (`:41395-41404`) also return BEFORE the
/// counter increment `int num = npcChatPortraitFrameCounter++` (`:41405`), so
/// the read-then-increment happens INSIDE this function after those gates
/// (the caller passes `&mut` and no longer ticks on its own). 1/2 draw the
/// window + dummy body (`:41451-41521`). Returns whether the window drew
/// (false only for the Disabled/no-provider/texture gates).
pub(crate) fn draw_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    npc: &Npc,
    panel_top_left: Vec2,
    frame_counter: &mut i32,
    preference: u8,
    lycanthrope: bool,
    ui_scale: f32,
    env: PortraitEnv,
) -> bool {
    if preference == 3 {
        return false; // `DialoguePortraitDrawOption.Disabled` (`:41391-41394`)
    }
    let Some(name) = portrait_sheet_name(
        npc.kind,
        is_shimmer_variant(npc),
        lycanthrope,
        npc.variation_index,
    ) else {
        return false; // no provider row (`:41395-41399`)
    };
    let Some(&sheet) = lookups.chat_portraits.get(&name) else {
        return false; // texture null-gate (`:41401-41404`)
    };
    // `int num = npcChatPortraitFrameCounter++;` (`:41405`) — read the
    // pre-increment value for this frame's hop/anchor, then tick only on a
    // frame that passed all three gates (the panel-draw site in `ui/mod.rs`
    // matches GUIChatDraw's gate, so panel-not-drawn frames do not tick).
    let num = *frame_counter;
    *frame_counter = (*frame_counter).wrapping_add(1);
    let anchor = portrait_anchor(panel_top_left, num);
    // `:41445` — the Portrait_Window backdrop at the chatBack tint
    // (`Color(200,200,200,200)`, `NPCChatPanel.cs:62`), centre origin. It is
    // drawn for EVERY non-Disabled preference: only the portrait sprite
    // below is mode-dependent (`Main.cs:41447-41521`, K8-20).
    if let Some(bg) = lookups.npc_portrait_background {
        let (bw, bh) = (bg.width as f32, bg.height as f32);
        let uv = sheet_uv(lookups, bg.x as f32, bg.y as f32, bw, bh);
        let pos = [anchor.x - bw * 0.5, anchor.y - bh * 0.5];
        r.push_ui_sprite(pos, [bw, bh], uv, [200.0 / 255.0; 4]);
    }
    // `:41447-41450` — the Detailed arm's portrait texture, Color.White,
    // centre origin.
    if portrait_arms(preference).1 {
        let (pw, ph) = (sheet.width as f32, sheet.height as f32);
        let uv = sheet_uv(lookups, sheet.x as f32, sheet.y as f32, pw, ph);
        r.push_ui_sprite([anchor.x - pw * 0.5, anchor.y - ph * 0.5], [pw, ph], uv, [1.0; 4]);
    }
    // `:41451-41521` — the CloseUp / FullBodyRetro dummy body.
    match preference {
        1 | 2 => draw_retro_dummy(r, lookups, npc, anchor, preference, ui_scale, env),
        _ => {}
    }
    draw_name_label(r, lookups, npc, anchor);
    true
}

/// The `CloseUp` / `FullBodyRetro` body pass (`Main.cs:41451-41521`): a
/// fresh portrait dummy (`SetDefaults` + `FindFrame`, `:41453-41458` /
/// `:41496-41501`) drawn through `DrawNPCDirect`'s generic arm (`:26088`).
/// Only the talkable kinds `portrait_sheet_name` admits reach here; their
/// `FindFrame` at zero velocity/ai rests on row 0. The Mechanic's headgear
/// overlay (`Main.cs:23571-23607` — Projectile[582], or Extra[263] for the
/// shimmer variant, `:23586-23589`) is ported below. `DrawNPCDirect` calls
/// `DrawNPCExtras` when `aiStyle == 7` (`:26897-26900`), which draws the
/// party hat (`:27601-27877`; `UsesPartyHat` lets a portrait dummy through,
/// `NPC.cs:67488`) and the Diva Slime's Extra[250] overlay (`:27878-27880`).
/// The town-slime rainbow shader (`:25971-26005`) stays the documented HSL
/// stand-in (`diva_body_tint`).
fn draw_retro_dummy(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    npc: &Npc,
    anchor: Vec2,
    preference: u8,
    ui_scale: f32,
    env: PortraitEnv,
) {
    let kind = npc.kind;
    let Some(sheet) = npc_portrait_sheet(lookups, kind) else {
        return;
    };
    // `NPC.SetDefaults(nPC.type)` hitbox (`width`/`height`, unscaled).
    let (dummy_w, dummy_h) = kind.size();
    // `SetDefaults` + `FindFrame` on a fresh dummy: direction 0, no
    // velocity/ai (`Npc::new`'s facing is the port's `direction`).
    let mut dummy = Npc::new(kind, 0.0, 0.0, 0, 0.0);
    dummy.given_name = npc.given_name.clone();
    dummy.variation_index = npc.variation_index;
    // `portraitDummy.whoAmI = nPC.whoAmI` (`Main.cs:41455` / `:41498`): the
    // party-hat colour hash reads whoAmI (`NPC.cs:67511-67512`). A08-0118.
    dummy.slot = npc.slot;
    dummy.find_frame();
    let net_id = kind.cs_id();
    let (scale, pos) = if preference == 1 {
        // CloseUp (`Main.cs:41459-41479`).
        let mut num13 = 16i32;
        let mut num14 = -(dummy_w as i32) / 2;
        if kind.is_town_pet() {
            // `NPCID.Sets.IsTownPet[type]` (`:41462-41472`): `num15 =
            // 96 - nPC.frame.Width; /= 2; /= 6; *= 6`; `nPC.frame.Width`
            // is the sheet width.
            num13 = -20;
            let mut num15 = 96 - sheet.width as i32;
            num15 /= 2;
            num15 /= 6;
            num15 *= 6;
            num14 = -36 + num15;
        }
        let mut p = anchor + Vec2::new(num14 as f32, (48 + num13) as f32);
        if let Some(v) = close_up_offset(net_id) {
            p += Vec2::new(v[0], v[1]);
        }
        (3.0f32, p)
    } else {
        // FullBodyRetro (`Main.cs:41502-41514`): `num16 = -height`,
        // `num17 = -width/2`, then `direction = 1` (the sprite flip reads
        // `spriteDirection`, which stays the fresh dummy's -1, so the
        // body is unflipped).
        let num16 = -(dummy_h as i32);
        let num17 = -(dummy_w as i32) / 2;
        let mut p = anchor + Vec2::new(num17 as f32, (48 + num16) as f32);
        if let Some(v) = full_body_retro_offset(net_id) {
            p += Vec2::new(v[0], v[1]);
        }
        dummy.facing = 1; // `portraitDummy2.direction = 1` (`:41514`)
        (2.0f32, p)
    };
    // `portraitDummy.scale = 3f`/`2f` (`:41460`, `:41503`) before
    // `DrawNPCDirect`; `NPCAddHeight` multiplies by `scale`.
    dummy.scale = scale;
    // `portraitDummy.position = vector + ...` (`:41474` / `:41506`): the
    // party-hat pass anchors on `n.Bottom` (`Main.cs:27748-27853`).
    dummy.x = pos.x;
    dummy.y = pos.y;
    let rows = crate::render::entities::npc_rows(net_id).max(1);
    let tex_w = sheet.width as f32;
    let tex_h = sheet.height as f32;
    // `DrawNPCDirect`'s generic arm (`Main.cs:26088`) taking the XNA draw
    // position minus `origin * scale` to get the top-left:
    //   X = position.X + width/2 - texW*scale/2
    //   Y = position.Y + height - texH*scale/rows + 4 + num47 + num46
    let nudge = crate::render::entities::npc_anchor_nudge(&dummy);
    let top_x = pos.x + (dummy_w as i32 / 2) as f32 - tex_w * scale / 2.0;
    let top_y = pos.y + dummy_h - tex_h * scale / rows as f32 + 4.0 + nudge;
    // `SetFrameSize`'s frame rect (`NPC.cs:67530`): the sheet width and the
    // integer `height / npcFrameCount` row.
    let fh = (sheet.height / rows) as f32;
    let row = dummy.frame;
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let fy = sheet.y as f32 + row as f32 * fh;
    let mut uv = [
        sheet.x as f32 / aw,
        fy / ah,
        (sheet.x as f32 + tex_w) / aw,
        (fy + fh) / ah,
    ];
    // `spriteEffects` (`Main.cs:23566-23570`): flip iff `spriteDirection == 1`.
    if dummy.sprite_dir == 1 {
        uv = crate::render::entities::flip_uv(uv, true);
    }
    if preference == 1 {
        // CloseUp scissor (`Main.cs:41485-41488`): `CenteredRectangle(anchor
        // * UIScale, (96,96) * UIScale)` then `Y -= 50; Height += 50`. The
        // 50 px lift/extension is applied in DEVICE pixels in C#, while the
        // renderer's `push_clip` multiplies the logical rect by `ui_scale`
        // (in-game `clip_scale` is 1); divide the 50 by `ui_scale` so the
        // scaled scissor matches C# exactly at any UI scale.
        let lift = 50.0 / ui_scale.max(1e-6);
        r.push_clip([anchor.x - 48.0, anchor.y - 48.0 - lift, 96.0, 96.0 + lift]);
    }
    // `Main.cs:23571-23607`: `DrawNPCDirect`'s type-124 headgear overlay
    // (Projectile[582], or Extra[263] for the shimmer variant, drawn BEFORE
    // the body). The fresh portrait dummy has `localAI[0] == 0`; `frame.Y`
    // is the row's pixel offset (56 px rows).
    if net_id == 124 && dummy.local_ai[0] == 0.0 {
        // `Main.cs:23584-23589`: `if (townNpcVariationIndex == 1) value2 =
        // TextureAssets.Extra[263].Value;` — A08-0307.
        let headgear_sheet = if dummy.variation_index == 1 {
            lookups.extra_263.as_ref()
        } else {
            lookups.proj_sheets.get(&582u16)
        };
        if let Some(p) = headgear_sheet {
            let frame_y = row as i32 * (fh as i32);
            let mut num51 = 0i32;
            if frame_y > 56 {
                num51 += 4;
            }
            num51 += frame_y / 56;
            if num51 >= 20 {
                num51 = 0; // `Main.OffsetsPlayerHeadgear.Length`
            }
            let headgear = crate::player::offsets_player_headgear_y(num51 as usize);
            let sd = dummy.sprite_dir as f32;
            let p_tex_w = p.width as f32;
            let p_tex_h = p.height as f32;
            let mut zero_x = -((p.width / 2) as f32) - 3.0 * sd;
            let mut zero_y = nudge + headgear - ((dummy_h as i32 / 2) as f32) - 1.0;
            zero_x *= scale;
            zero_y *= scale;
            if scale == 2.0 {
                zero_y -= 6.0;
            } else if scale == 3.0 {
                zero_y -= 12.0;
            }
            // `position = rCurrentNPC.Bottom + zero3`; origin `(0, texH/2)`.
            let dst = [
                pos.x + dummy_w + zero_x,
                pos.y + dummy_h + zero_y - p_tex_h * 0.5 * scale,
            ];
            let mut p_uv = [
                p.x as f32 / aw,
                p.y as f32 / ah,
                (p.x + p.width) as f32 / aw,
                (p.y + p.height) as f32 / ah,
            ];
            if dummy.sprite_dir == 1 {
                p_uv = crate::render::entities::flip_uv(p_uv, true);
            }
            r.push_ui_sprite(dst, [p_tex_w * scale, p_tex_h * scale], p_uv, [1.0; 4]);
        }
    }
    // `GetAlpha` forces Color.White for `IsABestiaryIconDummy`
    // (`NPC.cs:94691-94694`; `:41480-41481`, `:41512-41513`). The 683
    // Mystic Slime arm (`NPC.cs:94760-94768`) clamps `result.B` up to `num4`
    // = 255 for that White input, so its result is White too (A08-0308
    // refuted). 681's `case 676: case 681:` body goes through the
    // RainbowTownSlime shader (`Main.cs:25988-25990`), whose port stand-in is
    // the HSL hue cycle (A08-0306).
    let body_tint = diva_body_tint(net_id, env.global_time);
    r.push_ui_sprite([top_x, top_y], [tex_w * scale, fh * scale], uv, body_tint);
    // `DrawNPCDirect`'s `if (rCurrentNPC.aiStyle == 7) DrawNPCExtras(...)`
    // (`Main.cs:26897-26900`), inside the CloseUp scissor: the party hat
    // (`:27601-27877`) then the Diva Slime Extra[250] overlay
    // (`:27878-27880`). A08-0118 / A08-0306.
    draw_party_hat(r, lookups, &dummy, env, fh);
    if net_id == 681 {
        if let Some(extra) = lookups.extra_250.as_ref() {
            // `n.frame` source rect of the dummy (row 0) on Extra[250] at the
            // body's top-left, `GetAlpha(npcColor)` = White for the portrait
            // dummy (`NPC.cs:94691-94694`).
            let mut e_uv = [
                extra.x as f32 / aw,
                extra.y as f32 / ah,
                (extra.x as f32 + tex_w) / aw,
                (extra.y as f32 + fh) / ah,
            ];
            if dummy.sprite_dir == 1 {
                e_uv = crate::render::entities::flip_uv(e_uv, true);
            }
            r.push_ui_sprite([top_x, top_y], [tex_w * scale, fh * scale], e_uv, [1.0; 4]);
        }
    }
    if preference == 1 {
        r.pop_clip();
    }
}

/// The `case 676: case 681:` body tint for the portrait dummy (`A08-0306`,
/// `Main.cs:25988-25990`): the `RainbowTownSlime` misc shader's documented
/// port stand-in — the HSL hue cycle `render/entities.rs` uses for
/// `TownSlimeRainbow` (`docs/ANALYSIS.md`, audit 4 c19939-c19941) — with the
/// 681 `GetAlpha` white lift `Lerp(rgb, White, 0.4)` (`NPC.cs:94756-94759`,
/// `fade = 1` for the portrait dummy). Every other kind is plain White.
pub(super) fn diva_body_tint(net_id: u16, global_time: f32) -> [f32; 4] {
    if net_id != 681 {
        return [1.0; 4];
    }
    let rgb = tr_core::tile_light::hsl_to_rgb((global_time * 0.1).rem_euclid(1.0), 1.0, 0.5);
    [
        rgb[0] + (1.0 - rgb[0]) * 0.4,
        rgb[1] + (1.0 - rgb[1]) * 0.4,
        rgb[2] + (1.0 - rgb[2]) * 0.4,
        1.0,
    ]
}

/// `NPC.UsesPartyHat` + `GetPartyHatColor` for a portrait dummy (`A08-0118`):
/// the dummy's `whoAmI`/`GivenOrTypeName`/`townNpcVariationIndex` were copied
/// from the talk NPC (`Main.cs:41455-41457` / `:41498-41500`), and
/// `UsesPartyHat` only rejects bestiary dummies that are NOT portrait dummies
/// (`NPC.cs:67488-67494`), so a town NPC/pet/slime wears its hat on the
/// portrait whenever `BirthdayParty.PartyIsUp`.
pub(super) fn portrait_party_hat_color(dummy: &Npc, env: PortraitEnv) -> Option<crate::party_hat::PartyHatColor> {
    if !crate::party_hat::uses_party_hat(dummy, env.party_is_up) {
        return None;
    }
    let name = if dummy.given_name.is_empty() {
        crate::lang::npc_name(dummy.kind.cs_id() as i32)
    } else {
        dummy.given_name.clone()
    };
    Some(crate::party_hat::party_hat_color(
        &name,
        dummy.slot as i32,
        env.moon_phase,
        env.day_time,
    ))
}

/// `Main.DrawNPCExtras`'s `!beforeDraw && n.UsesPartyHat()` block
/// (`Main.cs:27601-27877`) for the portrait dummy: the Extra[72] hat strip at
/// the `hat_draw` anchor, the 2-px trimmed cell (`Width -= 2; Height -= 2`),
/// `n.scale` and the town-slime flip, in the raw `npcColor * Opacity * num8`
/// tint (White for the portrait dummy). A08-0118.
fn draw_party_hat(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    dummy: &Npc,
    env: PortraitEnv,
    frame_h: f32,
) {
    let Some(color) = portrait_party_hat_color(dummy, env) else {
        return;
    };
    let Some((hat_uv, cell)) = lookups.party_hat_cell(crate::party_hat::hat_frame_column(color)) else {
        return;
    };
    let hd = crate::party_hat::hat_draw(dummy, color, frame_h, cell[0], cell[1]);
    let draw_size = [hd.cell[0] * hd.scale, hd.cell[1] * hd.scale];
    let mut top_left = [
        hd.anchor[0] - hd.origin[0] * hd.scale,
        hd.anchor[1] - hd.origin[1] * hd.scale,
    ];
    // `Main.cs:27864-27874`: `if (n.IsAPortraitDummy) { if (n.scale == 2f)
    // bottom.Y -= 4f; if (n.scale == 3f) bottom.Y -= 8f; }` — the portrait
    // hat rides 4/8 logical px higher.
    if dummy.scale == 2.0 {
        top_left[1] -= 4.0;
    } else if dummy.scale == 3.0 {
        top_left[1] -= 8.0;
    }
    // The 2-px trim insets the source rect by 1 px each side (same fold as
    // `render/entities.rs`'s world hat draw).
    let du = (hat_uv[2] - hat_uv[0]) / cell[0];
    let dv = (hat_uv[3] - hat_uv[1]) / cell[1];
    let trimmed = [
        hat_uv[0],
        hat_uv[1],
        hat_uv[2] - 2.0 * du,
        hat_uv[3] - 2.0 * dv,
    ];
    let huv = if hd.flip {
        crate::render::entities::flip_uv(trimmed, true)
    } else {
        trimmed
    };
    r.push_ui_sprite(top_left, draw_size, huv, [1.0; 4]);
}

/// The NPC's `TextureAssets.Npc[type]` sheet (`NPC_<type>`) from the bestiary
/// pack, keyed by the vanilla type (`NpcKind::cs_id`).
fn npc_portrait_sheet<'a>(
    lookups: &'a Lookups,
    kind: NpcKind,
) -> Option<&'a tr_render::SheetRect> {
    let slot = lookups.bestiary_sheet_index(kind.cs_id())?;
    lookups.bestiary_npc_sheets.get(slot)?.as_ref()
}

/// `NPCID.Sets.NPCPortraitsCloseUpOffsets` (`ID/NPCID.cs:4517-4679`).
fn close_up_offset(net_id: u16) -> Option<[f32; 2]> {
    Some(match net_id {
        17 => [6.0, 0.0],
        18 => [-6.0, 0.0],
        19 => [0.0, 0.0],
        20 => [0.0, 0.0],
        22 => [0.0, 0.0],
        38 => [0.0, -6.0],
        54 => [6.0, 0.0],
        37 => [0.0, 0.0],
        107 => [0.0, 0.0],
        108 => [6.0, 4.0],
        124 => [-6.0, 4.0],
        142 => [3.0, 6.0],
        160 => [-6.0, 18.0],
        178 => [-6.0, 12.0],
        207 => [0.0, 0.0],
        208 => [-12.0, 0.0],
        209 => [0.0, 6.0],
        227 => [-3.0, 0.0],
        228 => [9.0, 6.0],
        229 => [0.0, 0.0],
        353 => [-6.0, 6.0],
        368 => [0.0, 6.0],
        369 => [-6.0, -6.0],
        441 => [-9.0, 0.0],
        453 => [-12.0, 0.0],
        550 => [15.0, 12.0],
        588 => [3.0, 0.0],
        633 => [-3.0, 0.0],
        663 => [0.0, -6.0],
        637 => [-15.0, 8.0],
        638 => [-24.0, 12.0],
        656 => [0.0, 0.0],
        684 => [-3.0, 2.0],
        670 => [0.0, 2.0],
        678 => [-3.0, 2.0],
        679 => [0.0, 2.0],
        680 => [-6.0, 2.0],
        681 => [0.0, 2.0],
        683 => [-6.0, 2.0],
        682 => [-3.0, 2.0],
        _ => return None,
    })
}

/// `NPCID.Sets.NPCPortraitsFullBodyRetroOffsets` (`ID/NPCID.cs:4681-4767`).
fn full_body_retro_offset(net_id: u16) -> Option<[f32; 2]> {
    Some(match net_id {
        18 => [-3.0, 0.0],
        20 => [-4.0, 0.0],
        124 => [-6.0, 2.0],
        178 => [-4.0, 0.0],
        208 => [-4.0, 0.0],
        227 => [6.0, 0.0],
        353 => [-4.0, 0.0],
        369 => [-4.0, 0.0],
        441 => [-10.0, 0.0],
        588 => [-2.0, 0.0],
        633 => [-6.0, 0.0],
        637 => [-8.0, 0.0],
        638 => [-8.0, 0.0],
        684 => [-12.0, 0.0],
        670 => [-6.0, 0.0],
        678 => [-8.0, 0.0],
        679 => [-6.0, 0.0],
        680 => [-10.0, 0.0],
        681 => [-6.0, 0.0],
        683 => [-6.0, 0.0],
        682 => [-6.0, 0.0],
        _ => return None,
    })
}

/// The whole-sheet UV rect in atlas space (the `push_crop` precedent's
/// full-frame case — the portrait sheets are single-frame wholes).
fn sheet_uv(lookups: &Lookups, x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    [x / aw, y / ah, (x + w) / aw, (y + h) / ah]
}

/// The name label (`Main.cs:41522-41526`): `GivenOrTypeName`
/// (`NPC.cs:6774-6784` — given name if any, else type name) in
/// `FontAssets.ItemStack`, White, origin = MeasureString/2 at
/// `anchor + (0, 57)`. Bitmap fallback: 8 px/char, 16 px line height.
/// `(MeasureString(name).X, MeasureString(name).Y)` for the name label:
/// retail `ItemStack` sheets measure through `text_wrap::measure_string`
/// (per-line glyph `Padding.Height` floor, `DynamicSpriteFont.cs:311`);
/// the bitmap-only fallback keeps 8 px/char and 16 px line height.
fn name_label_size(font: Option<&crate::assets::UiFont>, label: &str) -> (f32, f32) {
    match font {
        Some(f) => {
            let [w, h] = text::font_text_size(f, label);
            (w, h)
        }
        None => (label.chars().count() as f32 * 8.0, 16.0),
    }
}

fn draw_name_label(r: &mut SpriteRenderer, lookups: &Lookups, npc: &Npc, anchor: Vec2) {
    let label = if npc.given_name.is_empty() {
        crate::lang::npc_name(npc.kind.cs_id() as i32)
    } else {
        npc.given_name.clone()
    };
    let (lw, lh) = name_label_size(lookups.item_font.as_ref(), &label);
    const SHADOW_RING: [[f32; 2]; 4] = [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]];
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Item,
        anchor.x - lw * 0.5,
        anchor.y + 57.0 - lh * 0.5,
        1.0,
        &SHADOW_RING,
        [1.0; 4],
        &label,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `NPCID.Sets.NPCPortraitsCloseUpOffsets` (`ID/NPCID.cs:4517-4679`)
    /// and `NPCPortraitsFullBodyRetroOffsets` (`:4681-4767`), spot-checked
    /// against the C# dictionary rows.
    #[test]
    fn the_retro_portrait_offset_tables_match_the_csharp() {
        assert_eq!(close_up_offset(17), Some([6.0, 0.0]));
        assert_eq!(close_up_offset(638), Some([-24.0, 12.0]));
        assert_eq!(close_up_offset(682), Some([-3.0, 2.0]));
        assert_eq!(close_up_offset(99), None);
        assert_eq!(full_body_retro_offset(20), Some([-4.0, 0.0]));
        assert_eq!(full_body_retro_offset(680), Some([-10.0, 0.0]));
        assert_eq!(full_body_retro_offset(682), Some([-6.0, 0.0]));
        assert_eq!(full_body_retro_offset(17), None);
    }

    /// C0976 — `draw_name_label`'s origin is `MeasureString(name) / 2`
    /// (`Main.cs:41522-41526`): Y floors each line by the glyph
    /// `Padding.Height` (`DynamicSpriteFont.cs:311`), not `line_spacing`.
    #[test]
    fn a5_c0976_name_label_height_uses_measure_string() {
        let mut f = crate::assets::UiFont {
            line_spacing: 24.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        f.glyphs.insert(
            'X',
            crate::assets::FontGlyph {
                uv: [0.0; 4],
                w: 8.0,
                h: 12.0,
                pad: [0.0, 0.0, 0.0, 25.0],
                kerning: [0.0, 8.0, 0.0],
                layer: 1,
            },
        );
        let (w, h) = name_label_size(Some(&f), "X");
        assert_eq!(w, 8.0);
        assert_eq!(h, 25.0, "Padding.Height 25 > LineSpacing 24 wins");
        f.glyphs.get_mut(&'X').unwrap().pad = [0.0; 4];
        assert_eq!(name_label_size(Some(&f), "X"), (8.0, 24.0));
        assert_eq!(name_label_size(None, "AB"), (16.0, 16.0));
    }
}
