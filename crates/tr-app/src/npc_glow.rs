//! W4-g35 — the NPC glow-mask census: every `TextureAssets.GlowMask[...]`
//! overlay `Main.DrawNPC` draws (`Main.cs:23406-26297`). There is NO
//! `NPC.glowMask` field and no static table in the C# — each type's draw arm
//! hard-codes its sheet index(es), gate and colour; this module ports those
//! RECORDS as a census of the sheet ids (the port's pillar ghosts
//! `render/entities.rs:3347-3392` already draw their own hard-coded ids; this
//! table pins their ids and completes the census). Census only: no render
//! path reads [`NPC_GLOW_RECORDS`] yet — the entity glow-draw binding that
//! will consume it is still pending.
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
//!   −8 origin shift, `:24594-24597`); 382 (RayGunner) draws `Extra[1]`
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

/// The census, in `Main.DrawNPC` source order. Colour/gate detail rides the
/// per-row comments. Census only: no render/draw pass reads this table yet
/// (the entity glow-draw binding is still pending).
pub const NPC_GLOW_RECORDS: &[NpcGlowRecord] = &[
    // :23409 — VortexHornet, (255-alpha) grey a0.
    NpcGlowRecord { npc: 427, masks: &[152], line: 23409 },
    // :23412 — VortexHornetQueen, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 426, masks: &[153], line: 23412 },
    // :23425/:23427 — SandElemental, gold-multiplied (127-alpha) grey:
    // num55 ring copies *(1-num56) + the centre copy.
    NpcGlowRecord { npc: 541, masks: &[216], line: 23425 },
    // :23452/:23454 — DD2WitherBeastT2/T3, gate localAI[3] >= 60 (:23442),
    // colour9 = (127-alpha) grey * color5; ring + centre copies.
    NpcGlowRecord { npc: 568, masks: &[224], line: 23452 },
    NpcGlowRecord { npc: 569, masks: &[224], line: 23452 },
    // :23596 — DD2Betsy, Lerp(npcColor, White, 0.6) A=66 * (0.7+0.3*lerp2);
    // the lerpValue2=2f overwrite (:23579) makes the factor 1.3 verbatim.
    NpcGlowRecord { npc: 551, masks: &[226], line: 23596 },
    // :23941/:23953 — DD2DarkMageT1/T3, gate Opacity > 0 (:23936):
    // White A/2 *Opacity + 4 ring copies *0.35 *(1-num111).
    NpcGlowRecord { npc: 564, masks: &[225], line: 23941 },
    NpcGlowRecord { npc: 565, masks: &[225], line: 23941 },
    // :24039 — DD2EterniaCrystal, gate alpha < 255 (:24017):
    // (140,50,255,0)*0.6, 3 pulse copies at scale*0.75.
    NpcGlowRecord { npc: 548, masks: &[239], line: 24039 },
    // :24174 — LunarTowerStardust, 4 ghosts (64,64,64,0)*Opacity,
    // offset 4+|light-0.5|*4 (already drawn: entities.rs glow_stardust).
    NpcGlowRecord { npc: 493, masks: &[132], line: 24174 },
    // :24184 — LunarTowerNebula, same ghost form (entities.rs glow_nebula).
    NpcGlowRecord { npc: 507, masks: &[143], line: 24184 },
    // :24194 — LunarTowerVortex (entities.rs glow_vortex).
    NpcGlowRecord { npc: 422, masks: &[149], line: 24194 },
    // :24204 — LunarTowerSolar, offset 2+|light-0.5|*9 + UnitX*2
    // (entities.rs glow_solar).
    NpcGlowRecord { npc: 517, masks: &[162], line: 24204 },
    // :24306/:24312 — StardustWormHead 402: the oldPos trail alternates
    // GlowMask[133]/[134] per copy parity (:24295 Npc[403]/[404] twin),
    // the head draws [135]; colour (255,255,255,0)*(1-num339*i/2)*num343.
    NpcGlowRecord { npc: 402, masks: &[133, 134, 135], line: 24306 },
    // :24601 — MartianSaucer, (200,200,200,0) steady.
    NpcGlowRecord { npc: 392, masks: &[48], line: 24601 },
    // :24605 — MartianSaucerCore (the type==395 arm), same colour.
    NpcGlowRecord { npc: 395, masks: &[49], line: 24605 },
    // :24609 — MartianSaucerCannon (type==394), same colour.
    NpcGlowRecord { npc: 394, masks: &[50], line: 24609 },
    // :25070/:25074 — SolarDrakomireRider 416: (255-alpha) grey a=255-alpha
    // + 4 ghosts (64,64,64,0) at rider-velocity rotations (the 415 mount
    // sync block :25051-25063 feeds position9/spinningpoint6).
    NpcGlowRecord { npc: 416, masks: &[156], line: 25070 },
    // :25103 — MartianProbe 399 body, (127-alpha/2) grey a0.
    NpcGlowRecord { npc: 399, masks: &[100, 101], line: 25103 },
    // :25152/:25169 — SolarSolenian 419, gate ai[2] <= -9: the oldPos trail
    // re-frames GlowMask[154] rows (num205-3-i)%3 + 5, white *(10-i)/20 a0,
    // scale Lerp(0.75, 1.2, (10-i)/10).
    NpcGlowRecord { npc: 419, masks: &[154], line: 25152 },
    // :25381 — NebulaHeadcrab 421, gate ai[0] == 5 (the latch-on-player
    // arm): mask 146 at the PLAYER's Top/Bottom + direction*4, GetAlpha.
    NpcGlowRecord { npc: 421, masks: &[146], line: 25381 },
    // :25563 — FireImp 24, GetAlpha(White) full-frame overlay.
    NpcGlowRecord { npc: 24, masks: &[360], line: 25563 },
    // :25567 — the gem squirrels 639..645, GetAlpha(White).
    NpcGlowRecord { npc: 639, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 640, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 641, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 642, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 643, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 644, masks: &[286], line: 25567 },
    NpcGlowRecord { npc: 645, masks: &[286], line: 25567 },
    // :25571 — the gem bunnies 646..652, GetAlpha(White).
    NpcGlowRecord { npc: 646, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 647, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 648, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 649, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 650, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 651, masks: &[287], line: 25571 },
    NpcGlowRecord { npc: 652, masks: &[287], line: 25571 },
    // :25707 — Lavafly 654, (255,255,255,0) full-frame (the aiStyle-64
    // family's draw twin; the Firefly/LightningBug use NAMED sheets).
    NpcGlowRecord { npc: 654, masks: &[290], line: 25707 },
    // :25711 — HellButterfly 653, (255,255,255,0), the +3f (not +4f) Y.
    NpcGlowRecord { npc: 653, masks: &[288], line: 25711 },
    // :25772 — MartianOfficer 383, (255,255,255,0); the ForceBubble 384
    // companion copy (:25776) is Npc[384], not a glow sheet.
    NpcGlowRecord { npc: 383, masks: &[11], line: 25772 },
    // :25855 — BrainScrambler 381, (255,255,255,0) over the Extra[0] rider
    // frame (32x42 cell, the ai[2]/velocity.Y frame pick :25820-25827).
    NpcGlowRecord { npc: 381, masks: &[24], line: 25855 },
    // :25936/:25955 — MartianWalker 520: body mask 164 (255,255,255,0) +
    // the Extra[56] antenna's mask 165 at localAI[3] rotation (+pi flipped).
    NpcGlowRecord { npc: 520, masks: &[164, 165], line: 25936 },
    // :25959 — MartianEngineer 386, (255,255,255,0).
    NpcGlowRecord { npc: 386, masks: &[31], line: 25959 },
    // :25971 — MartianTurret 387: white*0.75, the ai[0]>0 Lerp-to-White
    // (ai[0]+1)/60 with A lerp to 0 (:25964-25968), *(255-alpha)/255.
    NpcGlowRecord { npc: 387, masks: &[32], line: 25971 },
    // :25975 — MartianDrone 388, (255,255,255,0).
    NpcGlowRecord { npc: 388, masks: &[33], line: 25975 },
    // :25979 — GigaZapper 389, (255,255,255,0).
    NpcGlowRecord { npc: 389, masks: &[34], line: 25979 },
    // :25998/:25999 — CultistTablet 437: mask 109 on frame6 + mask 108 on
    // the FULL sheet (null rect), both White A=200.
    NpcGlowRecord { npc: 437, masks: &[109, 108], line: 25998 },
    // :26056 — ShadowFlameApparition 472, (255-alpha) grey a0.
    NpcGlowRecord { npc: 472, masks: &[110], line: 26056 },
    // :26109 — StardustSoldier 411, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 411, masks: &[136], line: 26109 },
    // :26112 — StardustSpiderBig 409, (255-alpha) grey a=255-alpha.
    NpcGlowRecord { npc: 409, masks: &[138], line: 26112 },
    // :26115 — StardustSpiderSmall 410, (255-alpha) grey a=255-alpha.
    NpcGlowRecord { npc: 410, masks: &[137], line: 26115 },
    // :26118 — StardustJellyfishBig 407, same form.
    NpcGlowRecord { npc: 407, masks: &[139], line: 26118 },
    // :26121 — StardustCellBig 405, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 405, masks: &[141], line: 26121 },
    // :26124 — StardustCellSmall 406, same.
    NpcGlowRecord { npc: 406, masks: &[142], line: 26124 },
    // :26127 — NebulaSoldier 424, same.
    NpcGlowRecord { npc: 424, masks: &[144], line: 26127 },
    // :26130 — NebulaBeast 423, same.
    NpcGlowRecord { npc: 423, masks: &[145], line: 26130 },
    // :26133 — NebulaHeadcrab 421 body arm (the ai[0]==5 player-latch arm
    // :25381 draws the same mask at the player anchor instead).
    NpcGlowRecord { npc: 421, masks: &[146], line: 26133 },
    // :26136 — NebulaBrain 420, (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 420, masks: &[147], line: 26136 },
    // :26141 — VortexRifleman 425, same; the DrawPrettyStarSparkle at
    // +27*-spriteDirection (:26144) is not a glow sheet.
    NpcGlowRecord { npc: 425, masks: &[150], line: 26141 },
    // :26148 — VortexSoldier 429, same.
    NpcGlowRecord { npc: 429, masks: &[151], line: 26148 },
    // :26152/:26156 — SolarCorite 418: (255-alpha) grey a=255-alpha + 4
    // ghosts (64,64,64,0), offset 0.25+|light-0.5|*0.25.
    NpcGlowRecord { npc: 418, masks: &[161], line: 26152 },
    // :26176 — the Crawltipede trio 412/413/414: mask = 157 + type - 412
    // (:26165); the 414 tail's localAI[2] != 0 recolours to
    // (255-n, n, n, 255-n), n = |localAI[2]| clamped via the <0 +128 form.
    NpcGlowRecord { npc: 412, masks: &[157], line: 26176 },
    NpcGlowRecord { npc: 413, masks: &[158], line: 26176 },
    NpcGlowRecord { npc: 414, masks: &[159], line: 26176 },
    // :26184/:26188 — SolarDrakomire 415, (255-alpha) a=255-alpha + 4
    // ghosts, offset 0.5+|light-0.5|*0.5 (the rider 416 syncs onto it).
    NpcGlowRecord { npc: 415, masks: &[155], line: 26184 },
    // :26193/:26199/:26207 — SolarSolenian 419 body arm: (255-alpha)
    // a=255-alpha; ai[2] >= -6 → 4 velocity ghosts (0.5+|light-0.5|*0.5),
    // else 4 UnitX ghosts at radius 4.
    NpcGlowRecord { npc: 419, masks: &[154], line: 26193 },
    // :26213/:26217 — SolarSroller 417, (255-alpha) a=255-alpha + 4 ghosts,
    // offset 0.25+|light-0.5|*0.25.
    NpcGlowRecord { npc: 417, masks: &[160], line: 26213 },
    // :26234/:26238 — SolarSpearman 518, (255-alpha) a=255-alpha + 4 ghosts
    // (0.5+|light-0.5|*0.5), origin halfSize + (-10, 0).
    NpcGlowRecord { npc: 518, masks: &[163], line: 26234 },
    // :26243 — Everscream 344, (200,200,200,100)*0.5.
    NpcGlowRecord { npc: 344, masks: &[253], line: 26243 },
    // :26250/:26252 — SantaNK1 346: 4 UnitX ghosts radius 4 (64,64,64,0)
    // then the body (200,200,200,100).
    NpcGlowRecord { npc: 346, masks: &[254], line: 26250 },
    // :26260/:26262 — HeadlessHorseman 315: 4 UnitX ghosts radius 2 then
    // the body (200,200,200,200).
    NpcGlowRecord { npc: 315, masks: &[255], line: 26260 },
    // :26266 — DesertGhoulCorruption 525, (200,200,200,100).
    NpcGlowRecord { npc: 525, masks: &[169], line: 26266 },
    // :26269 — DesertGhoulCrimson 526, same.
    NpcGlowRecord { npc: 526, masks: &[170], line: 26269 },
    // :26272 — DesertGhoulHallow 527, same.
    NpcGlowRecord { npc: 527, masks: &[171], line: 26272 },
    // :26275 — DesertDjinn 533, (255,255,255,100).
    NpcGlowRecord { npc: 533, masks: &[172], line: 26275 },
    // :26280 — Truffle 160: townNpcVariationIndex != 1 → mask 166, else
    // 352; (128-alpha/2) grey a0, shimmerTransparency dims RGB (:26282-87).
    NpcGlowRecord { npc: 160, masks: &[166, 352], line: 26280 },
    // :26294 — Cyborg 209: variation != 1 → 167, else altTexture != 1 →
    // 350, else 351; (128-alpha/2) grey a0.
    NpcGlowRecord { npc: 209, masks: &[167, 350, 351], line: 26294 },
];
// The census is COMPLETE for `Main.DrawNPC`'s GlowMask draws
// (`Main.cs:23406-26297`): 76 records over 74 npc types. No draw pass reads
// `NPC_GLOW_RECORDS` yet — it is the verified census that the pending
// entity glow-draw binding will consume. The named-sheet
// arms (Firefly/Lightningbug, Prime's Bone_Eyes/Bone_Laser/EyeLaser/Probe,
// the Golem extras, the Wraith/Reaper eyes) and the non-glow twins (393,
// 382, 516) are documented in the module header.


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
        assert_eq!(n421[0].line, 25381);
        assert_eq!(n421[1].line, 26133);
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
}
