//! W4-g35 — the NPC glow-mask census: every `TextureAssets.GlowMask[...]`
//! overlay `Main.DrawNPC` draws (`Main.cs:23873-26888`). There is NO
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
// (`Main.cs:23873-26888`): 76 records over 74 npc types. No draw pass reads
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
}
