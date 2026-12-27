//! W4-g35 — the NPC glow-mask census: every `TextureAssets.GlowMask[...]`
//! overlay `Main.DrawNPC` draws (`Main.cs:23873-26888`). There is NO
//! `NPC.glowMask` field and no static table in the C# — each type's draw arm
//! hard-codes its sheet index(es), gate and colour; this module ports those
//! RECORDS as a census of the sheet ids (the port's pillar ghosts
//! `render/entities.rs:3347-3392` already draw their own hard-coded ids; this
//! table pins their ids and completes the census). Consumed by the entity
//! renderer's generic glow pass (`render/entities.rs` `draw_npc_glow_overlays`
//! via [`body_glow_plan`]): the per-row sheet id, tint class and 4-copy ghost
//! ring for the plain `DrawNPC` body arms. The arms that already have their
//! own dedicated draws (427/426, 541, 568/569, 520, 416, 548, 493/507/422/517)
//! and the dedicated glow overlays (DD2 551/564/565, 402's oldPos trail/head,
//! 381's rider frame — `render/entities.rs` `draw_npc_dedicated_glow_overlays`)
//! are skipped by [`body_glow_plan`].
//!
//! Census notes (verbatim source state, not port gaps):
//! - The Firefly 355 / LightningBug 358 arms draw the NAMED sheets
//!   `Firefly`/`Lightningbug` (`:25699`/`:25703`), not GlowMask ids.
//! - The SolarFlare 516 arm draws `TextureAssets.Npc[type]` copies
//!   (`:26223-26227`), not a glow sheet.
//! - The Prime family (125/127/131/139/120) uses `EyeLaser`/`Probe`/
//!   `Bone_Eyes`/`Bone_Laser` named sheets (`:25577-25642`) — already bound
//!   in `render/entities.rs` (prime_eyes/bone_laser).
//! - The Golem 245/246/249 arms draw `Golem[1..3]`/`Extra[106/107]`
//!   (`:25729-25768`), not GlowMask ids.
//! - 393 (SaucerTurret) shares the 392-395 arm but draws NO glow (only the
//!   −8 origin shift, `:25157-25160`); 382 (RayGunner) draws `Extra[1]`
//!   only (`:25932`) — its glow is not a GlowMask sheet.

/// One NPC glow record: the type, its GlowMask sheet id(s) and the C# draw
/// site. `masks` holds every sheet the arm draws (the town variants and the
/// trail alternates included); the per-row comments note which of those ids
/// the draw arm selects at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcGlowRecord {
    pub npc: u16,
    pub masks: &'static [u16],
    /// The `Main.cs` draw line (the first GlowMask draw of the arm).
    pub line: u32,
}

/// How `Main.DrawNPC` tints the overlay of one [`NPC_GLOW_RECORDS`] row
/// (`Main.cs:25511-26892`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NpcGlowTint {
    /// `new Color(255 - alpha, ..., 0)`.
    Grey255A0,
    /// `new Color(128 - alpha / 2, ..., 0)`.
    Grey128A0,
    /// `new Color(127 - alpha / 2, ..., 0)` (399).
    Grey127A0,
    /// `new Color(255 - alpha, ..., 255 - alpha)` (also `GetAlpha(Color.White)`).
    Grey255A255,
    /// literal `new Color(255, 255, 255, 0)`.
    WhiteA0,
    /// literal `new Color(255, 255, 255, 100)`.
    WhiteA100,
    /// literal `new Color(200, 200, 200, 100)`.
    Grey200A100,
    /// literal `new Color(200, 200, 200, 200)`.
    Grey200A200,
    /// literal `new Color(200, 200, 200, 0)` (392/394/395).
    Grey200A0,
    /// `Color.White` with `A = 200` (437's first mask).
    White200,
    /// `new Color(200, 200, 200, 100) * 0.5f` (344).
    Grey200A100Half,
    /// 387: `White * 0.75`, lerped to White while `ai[0] > 0`, `* Opacity`.
    Turret387,
    /// 412-414: `(255 - alpha)` grey, or the 414 tail's `localAI[2]` recolour.
    Crawltipede,
    /// 160: `(128 - alpha / 2)` grey dimmed by `1 - shimmerTransparency`.
    Grey128A0Shimmer,
}

/// The 4-copy `(64, 64, 64, 0)` ghost ring a body arm draws with its overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NpcGlowGhosts {
    None,
    /// After the body: `velocity.RotatedBy(i*pi/2) * (base + |GetAlpha(c)-0.5|*base)`.
    Velocity,
    /// After the body: `UnitX.RotatedBy(i*pi/2) * 4` (419, `ai[2] < -6`).
    UnitXAfter,
    /// Before the body: `UnitX.RotatedBy(i*pi/2) * base` (346, 315).
    UnitXBefore,
}

/// The draw spec the entity renderer derives from one [`NPC_GLOW_RECORDS`] row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NpcGlowPlan {
    pub mask: u16,
    pub tint: NpcGlowTint,
    pub ghosts: NpcGlowGhosts,
    pub ghost_base: f32,
    /// The `+ 4f` anchor term (653 draws `+ 3f`).
    pub y_plus: f32,
    /// The `origin = halfSize + (origin_x, 0)` X shift (518 draws -10).
    pub origin_x: f32,
    /// The 392/394/395 `Center`-floored anchor instead of the generic bottom anchor.
    pub centre_anchor: bool,
}

/// The body-arm record of `npc`: the largest `line` (419's and 421's earlier
/// rows are the oldPos-trail / player-latch arms, not the body overlay).
pub(crate) fn body_glow_record(npc: u16) -> Option<&'static NpcGlowRecord> {
    NPC_GLOW_RECORDS
        .iter()
        .filter(|r| r.npc == npc)
        .max_by_key(|r| r.line)
}

/// Resolve the overlay the generic NPC glow pass draws for `npc`, reading the
/// sheet ids from [`NPC_GLOW_RECORDS`] and the per-row tint/ghost detail from
/// `Main.cs:25511-26892`. `None` for the rows dedicated arms already draw
/// (427/426, 541, 568/569, 520, 416, 548, 493/507/422/517) and the dedicated
/// glow overlays in `render/entities.rs` (`draw_npc_dedicated_glow_overlays`:
/// 551, 564/565, 402's trail/head, 381's rider frame).
pub(crate) fn body_glow_plan(
    npc: u16,
    variation_index: i32,
    alt_texture: i32,
) -> Option<NpcGlowPlan> {
    let rec = body_glow_record(npc)?;
    let mut plan = NpcGlowPlan {
        mask: rec.masks[0],
        tint: NpcGlowTint::Grey255A0,
        ghosts: NpcGlowGhosts::None,
        ghost_base: 0.0,
        y_plus: 4.0,
        origin_x: 0.0,
        centre_anchor: false,
    };
    match npc {
        // Dedicated arms in `render/entities.rs`.
        427 | 426 | 541 | 568 | 569 | 520 | 416 | 548 | 493 | 507 | 422 | 517 => return None,
        // Dedicated overlays in `render/entities.rs` (A02-0072): DD2Betsy
        // (24068), DD2DarkMage (24440), the StardustWormHead oldPos trail +
        // head glow (24824-24833) and BrainScrambler's Extra[0] rider frame
        // (26442).
        551 | 564 | 565 | 402 | 381 => return None,
        // `:25164-25172`: (200, 200, 200, 0) at the floored Centre anchor.
        392 | 395 | 394 => {
            plan.tint = NpcGlowTint::Grey200A0;
            plan.centre_anchor = true;
        }
        // `:25671`: mask 100 is the body overlay (101 rides Extra[20]).
        399 => plan.tint = NpcGlowTint::Grey127A0,
        // `GetAlpha(Color.White)` / literal (255-alpha) grey.
        24 | 639 | 640 | 641 | 642 | 643 | 644 | 645 | 646 | 647 | 648 | 649 | 650 | 651
        | 652 => plan.tint = NpcGlowTint::Grey255A255,
        // `:26292`: literal (255, 255, 255, 0), +4 anchor.
        654 | 383 | 386 | 388 | 389 => plan.tint = NpcGlowTint::WhiteA0,
        // `:26296`: literal (255, 255, 255, 0), +3 anchor.
        653 => {
            plan.tint = NpcGlowTint::WhiteA0;
            plan.y_plus = 3.0;
        }
        // `:26558`: White*0.75, lerped to White while ai[0] > 0.
        387 => plan.tint = NpcGlowTint::Turret387,
        // `:26585`: mask 109 on the frame (mask 108 is the full-sheet twin).
        437 => plan.tint = NpcGlowTint::White200,
        // `:26643` 472 keeps the default (255-alpha) grey a0; `:26700`,
        // `:26703`, `:26706` use (255-alpha) in all four channels.
        409 | 410 | 407 => plan.tint = NpcGlowTint::Grey255A255,
        // Audit 4 c19923 — `:26643` ShadowFlameApparition 472: (255-alpha)
        // grey a0 (the default plan); the census row existed but no arm
        // matched it, so the generic glow pass skipped the GlowMask[110]
        // overlay. An explicit no-op arm opts into the default plan.
        472 => {}
        // `:26764`: 157 + type - 412; 414's tail recolours on localAI[2] != 0.
        412 | 413 | 414 => plan.tint = NpcGlowTint::Crawltipede,
        // `:26697`, `:26709-26736`: (128 - alpha/2) grey a0.
        411 | 405 | 406 | 424 | 423 | 420 | 425 | 429 | 421 => {
            plan.tint = NpcGlowTint::Grey128A0;
        }
        // `:26740`: 4 velocity ghosts, radius 0.25 + |...|*0.25.
        418 => {
            plan.tint = NpcGlowTint::Grey255A255;
            plan.ghosts = NpcGlowGhosts::Velocity;
            plan.ghost_base = 0.25;
        }
        // `:26772`: 4 velocity ghosts, radius 0.5 + |...|*0.5.
        415 => {
            plan.tint = NpcGlowTint::Grey255A255;
            plan.ghosts = NpcGlowGhosts::Velocity;
            plan.ghost_base = 0.5;
        }
        // `:26781-26798`: velocity ghosts while ai[2] >= -6, else UnitX * 4.
        419 => {
            plan.tint = NpcGlowTint::Grey255A255;
            plan.ghosts = NpcGlowGhosts::Velocity;
            plan.ghost_base = 0.5;
        }
        // `:26801`: 4 velocity ghosts, radius 0.25 + |...|*0.25.
        417 => {
            plan.tint = NpcGlowTint::Grey255A255;
            plan.ghosts = NpcGlowGhosts::Velocity;
            plan.ghost_base = 0.25;
        }
        // `:26822-26828`: 4 velocity ghosts, origin halfSize + (-10, 0).
        518 => {
            plan.tint = NpcGlowTint::Grey255A255;
            plan.ghosts = NpcGlowGhosts::Velocity;
            plan.ghost_base = 0.5;
            plan.origin_x = -10.0;
        }
        // `:26831`: (200, 200, 200, 100) * 0.5.
        344 => plan.tint = NpcGlowTint::Grey200A100Half,
        // `:26838`: 4 UnitX * 4 ghosts, then the (200, 200, 200, 100) body.
        346 => {
            plan.tint = NpcGlowTint::Grey200A100;
            plan.ghosts = NpcGlowGhosts::UnitXBefore;
            plan.ghost_base = 4.0;
        }
        // `:26848`: 4 UnitX * 2 ghosts, then the (200, 200, 200, 200) body.
        315 => {
            plan.tint = NpcGlowTint::Grey200A200;
            plan.ghosts = NpcGlowGhosts::UnitXBefore;
            plan.ghost_base = 2.0;
        }
        // `:26854-26860`: (200, 200, 200, 100).
        525 | 526 | 527 => plan.tint = NpcGlowTint::Grey200A100,
        // `:26863`: (255, 255, 255, 100).
        533 => plan.tint = NpcGlowTint::WhiteA100,
        // `:26868`: variation != 1 -> 166, else 352; shimmer dims RGB.
        160 => {
            plan.tint = NpcGlowTint::Grey128A0Shimmer;
            if variation_index == 1 {
                plan.mask = rec.masks[1];
            }
        }
        // `:26882-26888`: variation != 1 -> 167, else altTexture != 1 -> 350,
        // else 351 (A02-0134: the party altTexture=1 arm now reads the port's
        // `Npc::alt_texture`).
        209 => {
            plan.tint = NpcGlowTint::Grey128A0;
            if variation_index == 1 {
                plan.mask = if alt_texture == 1 {
                    rec.masks[2]
                } else {
                    rec.masks[1]
                };
            }
        }
        _ => return None,
    }
    Some(plan)
}

/// The census, in `Main.DrawNPC` source order. Colour/gate detail rides the
/// per-row comments; [`body_glow_plan`] turns a row into the draw spec the
/// renderer consumes.
pub const NPC_GLOW_RECORDS: &[NpcGlowRecord] = &[
    // :23873 — VortexHornet, (255-alpha) grey a0.
    NpcGlowRecord { npc: 427, masks: &[152], line: 23873 },
    // :23876 — VortexHornetQueen, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 426, masks: &[153], line: 23876 },
    // :23890/:23892 — SandElemental, gold-multiplied (127-alpha) grey:
    // num55 ring copies *(1-num56) + the centre copy.
    NpcGlowRecord { npc: 541, masks: &[216], line: 23890 },
    // :23922/:23924 — DD2WitherBeastT2/T3, gate localAI[3] >= 60 (:23911),
    // colour9 = (127-alpha) grey * color5; ring + centre copies.
    NpcGlowRecord { npc: 568, masks: &[224], line: 23922 },
    NpcGlowRecord { npc: 569, masks: &[224], line: 23922 },
    // :24068 — DD2Betsy, Lerp(npcColor, White, 0.6) A=66 * (0.7+0.3*lerp2);
    // the lerpValue2=2f overwrite (:24051) makes the factor 1.3 verbatim.
    NpcGlowRecord { npc: 551, masks: &[226], line: 24068 },
    // :24440/:24452 — DD2DarkMageT1/T3, gate Opacity > 0 (:24435):
    // White A/2 *Opacity + 4 ring copies *0.35 *(1-num111).
    NpcGlowRecord { npc: 564, masks: &[225], line: 24440 },
    NpcGlowRecord { npc: 565, masks: &[225], line: 24440 },
    // :24553 — DD2EterniaCrystal, gate alpha < 255 (:24531):
    // (140,50,255,0)*0.6, 3 pulse copies at scale*0.75.
    NpcGlowRecord { npc: 548, masks: &[239], line: 24553 },
    // :24692 — LunarTowerStardust, 4 ghosts (64,64,64,0)*Opacity,
    // offset 4+|light-0.5|*4 (already drawn: entities.rs glow_stardust).
    NpcGlowRecord { npc: 493, masks: &[132], line: 24692 },
    // :24702 — LunarTowerNebula, same ghost form (entities.rs glow_nebula).
    NpcGlowRecord { npc: 507, masks: &[143], line: 24702 },
    // :24712 — LunarTowerVortex (entities.rs glow_vortex).
    NpcGlowRecord { npc: 422, masks: &[149], line: 24712 },
    // :24722 — LunarTowerSolar, offset 2+|light-0.5|*9 + UnitX*2
    // (entities.rs glow_solar).
    NpcGlowRecord { npc: 517, masks: &[162], line: 24722 },
    // :24824/:24832 — StardustWormHead 402: the oldPos trail alternates
    // GlowMask[133]/[134] per copy parity (:24813 Npc[403]/[404] twin),
    // the head draws [135]; colour (255,255,255,0)*(1-num339*i/2)*num343.
    NpcGlowRecord { npc: 402, masks: &[133, 134, 135], line: 24824 },
    // :25164 — MartianSaucer, (200,200,200,0) steady.
    NpcGlowRecord { npc: 392, masks: &[48], line: 25164 },
    // :25168 — MartianSaucerCore (the type==395 arm), same colour.
    NpcGlowRecord { npc: 395, masks: &[49], line: 25168 },
    // :25172 — MartianSaucerCannon (type==394), same colour.
    NpcGlowRecord { npc: 394, masks: &[50], line: 25172 },
    // :25638/:25642 — SolarDrakomireRider 416: (255-alpha) grey a=255-alpha
    // + 4 ghosts (64,64,64,0) at rider-velocity rotations (the 415 mount
    // sync block :25619-25631 feeds position9/spinningpoint6).
    NpcGlowRecord { npc: 416, masks: &[156], line: 25638 },
    // :25671 — MartianProbe 399 body, (127-alpha/2) grey a0.
    NpcGlowRecord { npc: 399, masks: &[100, 101], line: 25671 },
    // :25723/:25741 — SolarSolenian 419, gate ai[2] <= -9: the oldPos trail
    // re-frames GlowMask[154] rows (num205-3-i)%3 + 5, white *(10-i)/20 a0,
    // scale Lerp(0.75, 1.2, (10-i)/10).
    NpcGlowRecord { npc: 419, masks: &[154], line: 25723 },
    // :25955 — NebulaHeadcrab 421, gate ai[0] == 5 (the latch-on-player
    // arm): mask 146 at the PLAYER's Top/Bottom + direction*4, GetAlpha.
    NpcGlowRecord { npc: 421, masks: &[146], line: 25955 },
    // :26145 — FireImp 24, GetAlpha(White) full-frame overlay.
    NpcGlowRecord { npc: 24, masks: &[360], line: 26145 },
    // :26149 — the gem squirrels 639..645, GetAlpha(White).
    NpcGlowRecord { npc: 639, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 640, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 641, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 642, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 643, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 644, masks: &[286], line: 26149 },
    NpcGlowRecord { npc: 645, masks: &[286], line: 26149 },
    // :26153 — the gem bunnies 646..652, GetAlpha(White).
    NpcGlowRecord { npc: 646, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 647, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 648, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 649, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 650, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 651, masks: &[287], line: 26153 },
    NpcGlowRecord { npc: 652, masks: &[287], line: 26153 },
    // :26292 — Lavafly 654, (255,255,255,0) full-frame (the aiStyle-64
    // family's draw twin; the Firefly/LightningBug use NAMED sheets).
    NpcGlowRecord { npc: 654, masks: &[290], line: 26292 },
    // :26296 — HellButterfly 653, (255,255,255,0), the +3f (not +4f) Y.
    NpcGlowRecord { npc: 653, masks: &[288], line: 26296 },
    // :26359 — MartianOfficer 383, (255,255,255,0); the ForceBubble 384
    // companion copy (:26363) is Npc[384], not a glow sheet.
    NpcGlowRecord { npc: 383, masks: &[11], line: 26359 },
    // :26442 — BrainScrambler 381, (255,255,255,0) over the Extra[0] rider
    // frame (32x42 cell, the ai[2]/velocity.Y frame pick :26405-26414).
    NpcGlowRecord { npc: 381, masks: &[24], line: 26442 },
    // :26523/:26542 — MartianWalker 520: body mask 164 (255,255,255,0) +
    // the Extra[56] antenna's mask 165 at localAI[3] rotation (+pi flipped).
    NpcGlowRecord { npc: 520, masks: &[164, 165], line: 26523 },
    // :26546 — MartianEngineer 386, (255,255,255,0).
    NpcGlowRecord { npc: 386, masks: &[31], line: 26546 },
    // :26558 — MartianTurret 387: white*0.75, the ai[0]>0 Lerp-to-White
    // (ai[0]+1)/60 with A lerp to 0 (:26551-26555), *(255-alpha)/255.
    NpcGlowRecord { npc: 387, masks: &[32], line: 26558 },
    // :26562 — MartianDrone 388, (255,255,255,0).
    NpcGlowRecord { npc: 388, masks: &[33], line: 26562 },
    // :26566 — GigaZapper 389, (255,255,255,0).
    NpcGlowRecord { npc: 389, masks: &[34], line: 26566 },
    // :26585/:26586 — CultistTablet 437: mask 109 on frame6 + mask 108 on
    // the FULL sheet (null rect), both White A=200.
    NpcGlowRecord { npc: 437, masks: &[109, 108], line: 26585 },
    // :26643 — ShadowFlameApparition 472, (255-alpha) grey a0.
    NpcGlowRecord { npc: 472, masks: &[110], line: 26643 },
    // :26697 — StardustSoldier 411, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 411, masks: &[136], line: 26697 },
    // :26700 — StardustSpiderBig 409, (255-alpha) grey a=255-alpha.
    NpcGlowRecord { npc: 409, masks: &[138], line: 26700 },
    // :26703 — StardustSpiderSmall 410, (255-alpha) grey a=255-alpha.
    NpcGlowRecord { npc: 410, masks: &[137], line: 26703 },
    // :26706 — StardustJellyfishBig 407, same form.
    NpcGlowRecord { npc: 407, masks: &[139], line: 26706 },
    // :26709 — StardustCellBig 405, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 405, masks: &[141], line: 26709 },
    // :26712 — StardustCellSmall 406, same.
    NpcGlowRecord { npc: 406, masks: &[142], line: 26712 },
    // :26715 — NebulaSoldier 424, same.
    NpcGlowRecord { npc: 424, masks: &[144], line: 26715 },
    // :26718 — NebulaBeast 423, same.
    NpcGlowRecord { npc: 423, masks: &[145], line: 26718 },
    // :26721 — NebulaHeadcrab 421 body arm (the ai[0]==5 player-latch arm
    // :25955 draws the same mask at the player anchor instead).
    NpcGlowRecord { npc: 421, masks: &[146], line: 26721 },
    // :26724 — NebulaBrain 420, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 420, masks: &[147], line: 26724 },
    // :26729 — VortexRifleman 425, same; the DrawPrettyStarSparkle at
    // +27*-spriteDirection (:26732) is not a glow sheet.
    NpcGlowRecord { npc: 425, masks: &[150], line: 26729 },
    // :26736 — VortexSoldier 429, same.
    NpcGlowRecord { npc: 429, masks: &[151], line: 26736 },
    // :26740/:26744 — SolarCorite 418: (255-alpha) grey a=255-alpha + 4
    // ghosts (64,64,64,0), offset 0.25+|light-0.5|*0.25.
    NpcGlowRecord { npc: 418, masks: &[161], line: 26740 },
    // :26764 — the Crawltipede trio 412/413/414: mask = 157 + type - 412
    // (:26753); the 414 tail's localAI[2] != 0 recolours to
    // (255-n, n, n, 255-n), n = |localAI[2]| clamped via the <0 +128 form.
    NpcGlowRecord { npc: 412, masks: &[157], line: 26764 },
    NpcGlowRecord { npc: 413, masks: &[158], line: 26764 },
    NpcGlowRecord { npc: 414, masks: &[159], line: 26764 },
    // :26772/:26776 — SolarDrakomire 415, (255-alpha) a=255-alpha + 4
    // ghosts, offset 0.5+|light-0.5|*0.5 (the rider 416 syncs onto it).
    NpcGlowRecord { npc: 415, masks: &[155], line: 26772 },
    // :26781/:26787/:26795 — SolarSolenian 419 body arm: (255-alpha)
    // a=255-alpha; ai[2] >= -6 → 4 velocity ghosts (0.5+|light-0.5|*0.5),
    // else 4 UnitX ghosts at radius 4.
    NpcGlowRecord { npc: 419, masks: &[154], line: 26781 },
    // :26801/:26805 — SolarSroller 417, (255-alpha) a=255-alpha + 4 ghosts,
    // offset 0.25+|light-0.5|*0.25.
    NpcGlowRecord { npc: 417, masks: &[160], line: 26801 },
    // :26822/:26826 — SolarSpearman 518, (255-alpha) a=255-alpha + 4 ghosts
    // (0.5+|light-0.5|*0.5), origin halfSize + (-10, 0).
    NpcGlowRecord { npc: 518, masks: &[163], line: 26822 },
    // :26831 — Everscream 344, (200,200,200,100)*0.5.
    NpcGlowRecord { npc: 344, masks: &[253], line: 26831 },
    // :26838/:26840 — SantaNK1 346: 4 UnitX ghosts radius 4 (64,64,64,0)
    // then the body (200,200,200,100).
    NpcGlowRecord { npc: 346, masks: &[254], line: 26838 },
    // :26848/:26850 — HeadlessHorseman 315: 4 UnitX ghosts radius 2 then
    // the body (200,200,200,200).
    NpcGlowRecord { npc: 315, masks: &[255], line: 26848 },
    // :26854 — DesertGhoulCorruption 525, (200,200,200,100).
    NpcGlowRecord { npc: 525, masks: &[169], line: 26854 },
    // :26857 — DesertGhoulCrimson 526, same.
    NpcGlowRecord { npc: 526, masks: &[170], line: 26857 },
    // :26860 — DesertGhoulHallow 527, same.
    NpcGlowRecord { npc: 527, masks: &[171], line: 26860 },
    // :26863 — DesertDjinn 533, (255,255,255,100).
    NpcGlowRecord { npc: 533, masks: &[172], line: 26863 },
    // :26868 — Truffle 160: townNpcVariationIndex != 1 → mask 166, else
    // 352; (128-alpha/2) grey a0, shimmerTransparency dims RGB (:26870-75).
    NpcGlowRecord { npc: 160, masks: &[166, 352], line: 26868 },
    // :26884 — Cyborg 209: variation != 1 → 167, else altTexture != 1 →
    // 350, else 351; (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 209, masks: &[167, 350, 351], line: 26884 },
];
// The census is COMPLETE for `Main.DrawNPC`'s GlowMask draws
// (`Main.cs:23873-26888`): 76 records over 74 npc types. The entity renderer's
// `draw_npc_glow_overlays` (`render/entities.rs`) consumes it through
// [`body_glow_plan`] for every plain body arm; the dedicated arms listed in
// the module header draw their own rows, and the dedicated glow overlays
// (551/564/565, 402's trail/head, 381's rider frame) draw in
// `render/entities.rs` (`draw_npc_dedicated_glow_overlays`).
// The named-sheet arms (Firefly/Lightningbug, Prime's
// Bone_Eyes/Bone_Laser/EyeLaser/Probe, the Golem extras, the Wraith/Reaper
// eyes) and the non-glow twins (393, 382, 516) are documented in the module
// header.


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w4_g35_the_landed_npc_records_match_the_source() {
        let r = |npc| NPC_GLOW_RECORDS.iter().find(|r| r.npc == npc).unwrap();
        assert_eq!(r(427).masks, &[152]);
        assert_eq!(r(426).masks, &[153]);
        assert_eq!(r(493).masks, &[132]);
        assert_eq!(r(568).masks, r(569).masks); // the shared WitherBeast arm
        // 421 appears twice: the player-latch arm and the body arm.
        let n421: Vec<_> = NPC_GLOW_RECORDS.iter().filter(|r| r.npc == 421).collect();
        assert_eq!(n421.len(), 2);
        assert_eq!(n421[0].line, 25955);
        assert_eq!(n421[1].line, 26721);
    }

    #[test]
    fn w4_g35_the_npc_census_is_complete() {
        assert_eq!(NPC_GLOW_RECORDS.len(), 76);
        let mut types: Vec<u16> = NPC_GLOW_RECORDS.iter().map(|r| r.npc).collect();
        types.sort_unstable();
        types.dedup();
        assert_eq!(types.len(), 74);
        // 419 and 421 are the two dual-arm types.
        for &t in &[419u16, 421] {
            assert_eq!(NPC_GLOW_RECORDS.iter().filter(|r| r.npc == t).count(), 2);
        }
        // Every mask id is inside GlowMaskID.Count = 384 (GlowMaskID.cs:781).
        for r in NPC_GLOW_RECORDS {
            for &m in r.masks {
                assert!(m < 384, "npc {} mask {m} out of range", r.npc);
            }
        }
        // The town variants carry their alternates.
        let r = |npc| NPC_GLOW_RECORDS.iter().find(|r| r.npc == npc).unwrap();
        assert_eq!(r(160).masks, &[166, 352]);
        assert_eq!(r(209).masks, &[167, 350, 351]);
    }

    #[test]
    fn body_glow_plan_consumes_the_census_for_the_plain_arms() {
        // 392/394/395 saucers: the Centre-floored (200,200,200,0) overlays.
        let p = body_glow_plan(392, 0, 0).unwrap();
        assert_eq!((p.mask, p.tint, p.centre_anchor), (48, NpcGlowTint::Grey200A0, true));
        assert_eq!(body_glow_plan(395, 0, 0).unwrap().mask, 49);
        assert_eq!(body_glow_plan(394, 0, 0).unwrap().mask, 50);
        // 24 FireImp GetAlpha(White) -> the 360 mask, (255-alpha) in all channels.
        let p = body_glow_plan(24, 0, 0).unwrap();
        assert_eq!((p.mask, p.tint, p.ghosts), (360, NpcGlowTint::Grey255A255, NpcGlowGhosts::None));
        // 653 HellButterfly uses the +3 anchor term; 654 Lavafly +4.
        assert_eq!(body_glow_plan(653, 0, 0).unwrap().y_plus, 3.0);
        assert_eq!(body_glow_plan(654, 0, 0).unwrap().mask, 290);
        // 418 = 4 velocity ghosts at 0.25; 518 = 0.5 with the -10 origin shift.
        let p = body_glow_plan(418, 0, 0).unwrap();
        assert_eq!((p.ghosts, p.ghost_base), (NpcGlowGhosts::Velocity, 0.25));
        let p = body_glow_plan(518, 0, 0).unwrap();
        assert_eq!((p.ghost_base, p.origin_x), (0.5, -10.0));
        // 346/315 draw their UnitX ghosts BEFORE the body.
        assert_eq!(body_glow_plan(346, 0, 0).unwrap().ghosts, NpcGlowGhosts::UnitXBefore);
        assert_eq!(body_glow_plan(315, 0, 0).unwrap().ghost_base, 2.0);
        // 160/209 pick the town variant mask from the record's alternates.
        assert_eq!(body_glow_plan(160, 0, 0).unwrap().mask, 166);
        assert_eq!(body_glow_plan(160, 1, 0).unwrap().mask, 352);
        assert_eq!(body_glow_plan(209, 0, 0).unwrap().mask, 167);
        assert_eq!(body_glow_plan(209, 1, 0).unwrap().mask, 350);
        // 421's body arm is the later record (26721 -> mask 146).
        assert_eq!(body_glow_plan(421, 0, 0).unwrap().mask, 146);
        // Dedicated / unwired arms stay with their own draws.
        for npc in [427u16, 426, 541, 568, 569, 520, 416, 548, 493, 507, 422, 517, 551, 564, 565, 402, 381, 393] {
            assert!(body_glow_plan(npc, 0, 0).is_none(), "npc {npc} is not a generic arm");
        }
        // Every plan comes from a census row's masks.
        for npc in [24u16, 392, 399, 405, 412, 415, 418, 419, 429, 437, 518, 533] {
            let plan = body_glow_plan(npc, 0, 0).unwrap();
            let rec = body_glow_record(npc).unwrap();
            assert!(rec.masks.contains(&plan.mask), "npc {npc} mask {} not in census", plan.mask);
        }
    }

    /// A02-0134 — Cyborg 209's shimmer glow arm reads `Npc::alt_texture`
    /// (`Main.cs:26888`): `variation != 1 -> 167`, else `altTexture != 1 ->
    /// 350`, else (party hat, altTexture == 1) -> `351`.
    #[test]
    fn a02_0134_cyborg_209_glow_reads_alt_texture() {
        assert_eq!(body_glow_plan(209, 0, 0).unwrap().mask, 167);
        assert_eq!(body_glow_plan(209, 0, 1).unwrap().mask, 167);
        assert_eq!(body_glow_plan(209, 1, 0).unwrap().mask, 350);
        assert_eq!(body_glow_plan(209, 1, 1).unwrap().mask, 351);
        // The other variants (Zoologist lycanthrope altTexture=2) stay on 350.
        assert_eq!(body_glow_plan(209, 1, 2).unwrap().mask, 350);
        // The party branch does not disturb Truffle 160 (`:26868`).
        assert_eq!(body_glow_plan(160, 1, 1).unwrap().mask, 352);
    }
}
