//! The Projectile.cs `Lighting.AddLight` census freeze (W4-f7, proj batch 3).
//!
//! The full-file census (re-derived independently here from the gitignored
//! `decompiled/` junction, 81 535 lines) finds EXACTLY 107 `Lighting.AddLight`
//! call sites in `Projectile.cs` - every `AddLight` token in the file is one
//! of them (no bare/engine-direct/comment forms). The claim map:
//!
//! * Sites 1-67 (`:16680`...`:55011`) - W4-c19's slice (the `ProjLight`
//!   chain `:16175-16686` plus the AI-arm lights through `AI_001`'s head).
//!   Claimed by branch name; at probe time c19 sat clean at main `a725acb0`
//!   with nothing pushed (the in-flight probe).
//! * Sites 68-107 (`:55113`...`:80306`) - W4-e6's LANDED second wave
//!   (`origin/task/W4-e6-addlight-proj-2` `c8b072b6`, commits `3ece0525` /
//!   `66d75adb` / `fceb64db`), carried forward by the seal round and audit v2:
//!   `proj_ai_lights.rs`, **27 ported sites / 30 light contributions, 13
//!   absent** (10 still-unrowed kinds + the 2 owner-centre seeds 707/708 + the
//!   `:80306` rand-gated electrification scan). The landed `proj_ai_lights.rs`
//!   header is the authoritative site register; the earlier 20/23/20 (18
//!   unrowed) accounting here was stale (AUDIT 3 c2945, a17-043).
//!
//! The unclaimed THIRD-batch remainder is therefore EMPTY (the W4-f9
//! `c2740784` Main.cs precedent). This round adds the missing WITNESS half
//! (the W4-g19 `8005116f` precedent): the 107-site table frozen line-for-line
//! against the decompilation, the negative census (no engine-internal write
//! forms; the light-map delegate forms counted and frozen - they are the
//! documented skip lanes, NOT zero), the slice-boundary pins, the e6
//! arm-structure pins, and (AUDIT 3 c2945, a17-041) the Rust-witness pins
//! that read the landed `proj_ai_lights.rs` / `proj_lights.rs` /
//! `proj_lights_a.rs` sources. A future decomp refresh or lossy merge cannot
//! silently move/drop/add a C# site; on the Rust side only a SAMPLE of ported
//! arm markers (not every arm) is pinned, so dropping an unpinned arm does
//! not fail this test.
//!
//! Reads the gitignored `decompiled/` junction at test time and FAILS when
//! absent (the S1-L-12d localization precedent, g19's
//! `main_addlight_census.rs`). Code-only round: witnesses WRITTEN NOT RUN,
//! no compiler invoked.

use std::path::PathBuf;

fn decompiled_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../decompiled")
}

fn read_source(rel: &str) -> String {
    let path = decompiled_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} could not be read ({e}) - the C# source lives in the gitignored \
             `decompiled/` tree; create the junction \
             (`cmd /c mklink /J decompiled ..\\Terraria-Rust\\decompiled`) before \
             running the suite (the S1-L-12d precedent)",
            path.display()
        )
    })
}

/// Read a Rust port source under `crates/tr-app/src/` (the lossy-merge
/// witness half, AUDIT 3 c2945).
fn rust_source(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} could not be read ({e}) - the Rust port source must ship in \
             crates/tr-app/src",
            path.display()
        )
    })
}

/// The 1-based line, trimmed (the C# uses tab indentation).
fn line_at<'a>(lines: &[&'a str], n: usize) -> &'a str {
    assert!(n >= 1 && n <= lines.len(), "line {n} out of range");
    lines[n - 1].trim()
}

#[test]
fn the_projectile_cs_addlight_census_is_exactly_107_sites() {
    let text = read_source("Terraria/Projectile.cs");
    let lines: Vec<&str> = text.lines().collect();
    let sites: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("Lighting.AddLight("))
        .map(|(i, l)| (i + 1, l.trim()))
        .collect();
    // The verbatim 107 - line numbers AND argument text frozen, in line
    // order (the site numbering both slices' registers use).
    assert_eq!(
        sites,
        vec![
            (16680, "Lighting.AddLight(Center, rgb);"),
            (16684, "Lighting.AddLight((int)((position.X + (float)(width / 2)) / 16f), (int)((position.Y + (float)(height / 2)) / 16f), num, num2, num3);"),
            (17355, "Lighting.AddLight(boxPosition + new Vector2((float)boxWidth / 2f, (float)boxHeight / 2f), vector * 0.5f);"),
            (24525, "Lighting.AddLight(Center, num72, num73, num74);"),
            (25111, "Lighting.AddLight(Center, 0.25f, 0.2f, 0f);"),
            (25115, "Lighting.AddLight(Center, 0.15f, 0.15f, 0.15f);"),
            (25653, "Lighting.AddLight(Center, 0.3f, 0.25f, 0.1f);"),
            (28257, "Lighting.AddLight(Center, 0.3f, 0.6f, 0.8f);"),
            (30095, "Lighting.AddLight(Center, 0.8f, 0.3f, 0.1f);"),
            (30099, "Lighting.AddLight(Center, 0.3f, 0.5f, 0.7f);"),
            (30815, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.1f, 0.4f, 0.6f);"),
            (31703, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.3f * num682, 0.4f * num682, 1f * num682);"),
            (32374, "Lighting.AddLight(Center, 0.3f, 0.75f, 0.9f);"),
            (32405, "Lighting.AddLight(vector82, 0.3f, 0.75f, 0.9f);"),
            (32512, "Lighting.AddLight(Center, 0.4f, 0.85f, 0.9f);"),
            (32563, "Lighting.AddLight(Center, 0.3f, 0.45f, 0.5f);"),
            (32672, "Lighting.AddLight(Center, 0.3f, 0.45f, 0.5f);"),
            (32907, "Lighting.AddLight(Center, 1.1f, 0.9f, 0.4f);"),
            (32933, "Lighting.AddLight(base.position, 0.35f, 0.35f, 0.1f);"),
            (33512, "Lighting.AddLight(Center, num806 * 0.3f, num807 * 0.3f, num808 * 0.3f);"),
            (34142, "Lighting.AddLight(Center, 0.5f, 0.1f, 0.3f);"),
            (34799, "Lighting.AddLight(Center, num867, num868, num869);"),
            (34838, "Lighting.AddLight(Center, newColor3.ToVector3() * 0.5f);"),
            (34977, "Lighting.AddLight(Center + velocity * 3f, portalColor.ToVector3() * 0.5f);"),
            (34991, "Lighting.AddLight(Center, new Vector3(0.075f, 0.3f, 0.15f));"),
            (35064, "Lighting.AddLight(Center, 0.9f, 0.8f, 0.6f);"),
            (35389, "Lighting.AddLight(Center, 0.7f, 0.2f, 0.6f);"),
            (36755, "Lighting.AddLight(Center, newColor4.ToVector3() * 0.5f);"),
            (37638, "Lighting.AddLight(Center, new Vector3(0.2f, 0.5f, 0.8f) * Utils.Remap(ai[0], 0f, 60f, 0.5f, 1f));"),
            (37686, "Lighting.AddLight(Center, new Vector3(0.3f, 0.9f, 0.7f) * Opacity);"),
            (38449, "Lighting.AddLight(Center, 0.2f, 0.5f, 0.7f);"),
            (38638, "Lighting.AddLight(Center, num24 * num26, num24 * num27, num24 * num28);"),
            (39112, "Lighting.AddLight(Center, Vector3.One * 0.3f);"),
            (39361, "Lighting.AddLight(Center, 0.3f, 0.3f, 0.1f);"),
            (39675, "Lighting.AddLight((int)(Center.X / 16f), (int)(Center.Y / 16f), r, g, b);"),
            (39676, "Lighting.AddLight((int)(Center.X / 16f), (int)(Center.Y / 16f) - 1, r, g, b);"),
            (40451, "Lighting.AddLight(Center, rgb);"),
            (40712, "Lighting.AddLight(Center, 1f, 0f, 0f);"),
            (40721, "Lighting.AddLight(Center, 0.2f * num, 0.275f * num, 0.075f * num);"),
            (41183, "Lighting.AddLight(Center, vector);"),
            (41189, "Lighting.AddLight(Center, vector * Utils.Remap(timeLeft, 120f, 0f, 1f, 0f));"),
            (41570, "Lighting.AddLight(Center, 0.2f, 0.6f, 0.7f);"),
            (41574, "Lighting.AddLight(Center, 0.8f, 0.7f, 0.4f);"),
            (41717, "Lighting.AddLight(Center, Vector3.One * 0.3f);"),
            (42479, "Lighting.AddLight(Center + rotation.ToRotationVector2() * 85f * scale, value.ToVector3());"),
            (42898, "Lighting.AddLight(Center, value5.ToVector3());"),
            (42923, "Lighting.AddLight(Center, value7.ToVector3());"),
            (43943, "Lighting.AddLight(Center, vector5 * 0.5f * Opacity);"),
            (43944, "Lighting.AddLight(mountedCenter, vector6 * Opacity * 0.15f);"),
            (45408, "Lighting.AddLight(Center, 0.9f, 0.75f, 0.1f);"),
            (45458, "Lighting.AddLight(Center, 0.9f, 0.9f, 0.7f);"),
            (46860, "Lighting.AddLight(Center, 0.65f, 0.9f, 1f);"),
            (47422, "Lighting.AddLight(Center, Color.HotPink.ToVector3() * 0.3f);"),
            (48417, "Lighting.AddLight(Center, rgb);"),
            (48498, "Lighting.AddLight(Center, color.ToVector3());"),
            (48698, "Lighting.AddLight(r2.Center.ToVector2(), new Vector3(0.2f, 0f, 0.4f));"),
            (48865, "Lighting.AddLight(r16.Center.ToVector2(), new Vector3(0.1f, 0.1f, 0.2f));"),
            (50159, "Lighting.AddLight(Center, Vector3.One * 0.5f);"),
            (50163, "Lighting.AddLight(Center, Vector3.One * 0.8f);"),
            (50167, "Lighting.AddLight(Center, Color.Lerp(Main.OurFavoriteColor, Color.White, 0.8f).ToVector3() * 1f);"),
            (50340, "Lighting.AddLight(Center, 0.9f, 0.1f, 0.3f);"),
            (52384, "Lighting.AddLight(Center, new Vector3(0.5f, 0.1f, 0.1f) * scale);"),
            (53508, "Lighting.AddLight(mountedCenter, 0f, 0.4f, 0.3f);"),
            (53543, "Lighting.AddLight(mountedCenter, vector2);"),
            (53544, "Lighting.AddLight(Center, vector2);"),
            (53802, "Lighting.AddLight(Center, GetCeleb2Color().ToVector3() * 0.5f);"),
            (55011, "Lighting.AddLight(Center + velocity * 3f, rgb);"),
            (55113, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.3f, 1.1f, 0.5f);"),
            (55203, "Lighting.AddLight(Center, 1.1f, 0.9f, 0.4f);"),
            (55350, "Lighting.AddLight(Center, 0.2f, 0.1f, 0.6f);"),
            (55517, "Lighting.AddLight(Center, rgb2);"),
            (55620, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.4f, 0.85f, 0.9f);"),
            (55660, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.4f, 0.85f, 0.9f);"),
            (55701, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.3f, 0.45f, 0.8f);"),
            (55732, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.25f, 0.4f, 0.7f);"),
            (55736, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.7f, 0.65f, 0.3f);"),
            (55740, "Lighting.AddLight(Center, 0.7f, 0.3f, 0.3f);"),
            (55779, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.4f, 0.1f, 0.2f);"),
            (55783, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.4f, 0.1f, 0.3f);"),
            (55806, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.15f, 0.15f, 0.4f);"),
            (55880, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.3f, 0.8f, 1.1f);"),
            (55916, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.5f, 0.2f, 1.1f);"),
            (55941, "Lighting.AddLight(Center, 1.1f, 0.3f, 0.4f);"),
            (56086, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.9f, 0.6f, 0.2f);"),
            (56120, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.9f, 0.6f, 0.2f);"),
            (57089, "Lighting.AddLight(Center, vector27.X, vector27.Y, vector27.Z);"),
            (57257, "Lighting.AddLight(Center, 0.1f, 0.3f, 0.4f);"),
            (57261, "Lighting.AddLight(Center, 0.4f, 0.2f, 0.4f);"),
            (57384, "Lighting.AddLight(Center, 0.3f, 0.05f, 0.05f);"),
            (58149, "Lighting.AddLight(Center, 0.6f, 0.4f, 0.3f);"),
            (59188, "Lighting.AddLight(Center, 0.5f, 0.3f, 0.1f);"),
            (59201, "Lighting.AddLight(Center, 0.5f, 0.3f, 0.1f);"),
            (62232, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, 0.9f, 0.6f, 0.2f);"),
            (66141, "Lighting.AddLight(Center, 0.2f, 0.6f, 0.7f);"),
            (67306, "Lighting.AddLight((int)Center.X / 16, (int)Center.Y / 16, vector5.X, vector5.Y, vector5.Z);"),
            (67721, "Lighting.AddLight(vector20, 0.8f, 0.8f, 0.8f);"),
            (67774, "Lighting.AddLight(vector21, 0.8f, 0.8f, 0.8f);"),
            (69172, "Lighting.AddLight(Center, new Vector3(0.4f, 0.2f, 0.1f));"),
            (69173, "Lighting.AddLight(Bottom + new Vector2(0f, -10f), new Vector3(0.4f, 0.2f, 0.1f));"),
            (69220, "Lighting.AddLight(Center, new Vector3(0.4f, 0.2f, 0.1f) * 1.2f);"),
            (69221, "Lighting.AddLight(Bottom + new Vector2(0f, -10f), new Vector3(0.4f, 0.2f, 0.1f) * 1.2f);"),
            (69272, "Lighting.AddLight(Center, new Vector3(0.4f, 0.2f, 0.1f) * 1.5f);"),
            (69273, "Lighting.AddLight(Bottom + new Vector2(0f, -10f), new Vector3(0.4f, 0.2f, 0.1f) * 1.5f);"),
            (70398, "Lighting.AddLight(Center, 0.6f, 0.5f, 0.3f);"),
            (70577, "Lighting.AddLight(player.Center, 0.75f, 0.9f, 1.15f);"),
            (70958, "Lighting.AddLight(player.Center, 0.75f, 0.9f, 1.15f);"),
            (80306, "Lighting.AddLight(x, y, 1f, 1f, 1f);"),
        ],
        "the Projectile.cs AddLight census moved - re-run the W4-c19/e6/f7 \
         census and re-pin the family registers (proj_lights.rs cites \
         :16175-16686, proj_ai_lights.rs cites :55113-:80306)"
    );
    // No other AddLight spelling exists in the file: the token count equals
    // the site count (the g19 Main.cs negative-census form).
    assert_eq!(
        text.matches("AddLight").count(),
        107,
        "a 108th AddLight form appeared in Projectile.cs - census it before porting"
    );
}

#[test]
fn projectile_cs_has_no_engine_direct_light_writes() {
    let text = read_source("Terraria/Projectile.cs");
    // No engine internals are touched directly - every light rides the
    // Lighting.AddLight funnel (Lighting.cs:161-167).
    for token in ["_activeEngine", "perFrameLights", "LightingEngine", "DynamicLight"] {
        assert_eq!(
            text.matches(token).count(),
            0,
            "`{token}` appeared in Projectile.cs - the census closed with no \
             engine-direct forms; a new form needs a census row"
        );
    }
    // The light-MAP delegate writes are a DIFFERENT family (the documented
    // skip lanes: the 870 FloodFillTile pair, the 445 >=30f PlotTileLine
    // flood half, the laser/held-item CastLightOpen trails). Their counts
    // are frozen so a decomp refresh cannot silently grow the skip lane.
    for (token, count) in [
        ("FloodFillTile", 2),       // :16679 (the 870 spread) + :71634 (helper)
        ("PlotTileLine", 44),       // the CutTiles/CastLight* trail family
        ("CastLight", 40),          // 31 CastLightOpen + 9 CastLight delegate refs
        ("SpreadLight", 1),         // :16679 SpreadLightOpen_StopForSolids
    ] {
        assert_eq!(
            text.matches(token).count(),
            count,
            "`{token}` count moved in Projectile.cs - re-census the light-map \
             skip lane before touching the entity-light registers"
        );
    }
}

#[test]
fn the_two_claimed_slices_cover_all_107_sites() {
    let text = read_source("Terraria/Projectile.cs");
    let lines: Vec<&str> = text.lines().collect();
    let nums: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("Lighting.AddLight("))
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(nums.len(), 107);
    // W4-c19's claimed slice: sites 1-67, :16680 (the 870 ProjLight arm)
    // through :55011 (the last pre-AI_001-tail site).
    assert_eq!(nums[0], 16680);
    assert_eq!(nums[66], 55011);
    // W4-e6's LANDED slice: sites 68-107, :55113 (the 436 arm) through
    // :80306 (the rand-gated electrification scan).
    assert_eq!(nums[67], 55113);
    assert_eq!(nums[106], 80306);
    // The ProjLight boundary: the chain's two sites sit inside the method
    // (:16175-16686); every later site is an AI-arm light.
    assert_eq!(line_at(&lines, 16175), "public void ProjLight()");
    assert_eq!(nums[1], 16684);
    assert!(nums[2] > 16686, "a third ProjLight-internal site appeared");
    // The remainder beyond both claims is EMPTY by construction: 67 + 40
    // = 107 = the whole census. Nothing is left for a fourth batch.
    assert_eq!(67 + 40, nums.len());
}

#[test]
fn the_ported_rust_light_sources_keep_their_arms() {
    // AUDIT 3 c2945 (a17-041): the C# census tests above read only the
    // decompilation; a lossy merge over the Rust side would pass them
    // silently. Pin the landed port sources too (functions + a sample of
    // the arm markers; not exhaustive - both sources have many more arms).
    let ai = rust_source("proj_ai_lights.rs");
    for marker in [
        "pub(crate) fn proj_ai_lights(",
        "if kind == BRAIN_SCRAMBLER {",
        "} else if kind == CULTIST_BOSS_FIRE_BALL || kind == CULTIST_BOSS_FIRE_BALL_CLONE {",
        "} else if kind == NEBULA_BLAZE_1 || kind == NEBULA_BLAZE_2 {",
        "} else if kind == CHARGED_BLASTER_ORB || kind == 709 {",
        "} else if kind == ELECTROSPHERE_MISSILE {",
        "} else if kind == SAUCER_LASER {",
        "} else if kind == 606 {",
        "} else if kind == RAY_GUNNER {",
        "} else if kind == 435 {",
        "} else if kind == MISSILE || kind == FLAMING_WOOD {",
        "} else if kind == crate::projectile::BLOOD_ARROW {",
        "} else if kind == 576 {",
        "} else if kind == 312 {",
        "if kind == 1094 || kind == 1113 {",
        "if kind == STARDUST_CELL {",
        "if kind == LASER_DRILL {",
        "if kind == FLAME_BURST_TOWER_1 || kind == FLAME_BURST_TOWER_2 || kind == FLAME_BURST_TOWER_3 {",
        "if kind == EXPLOSIVE_TRAP_1 || kind == EXPLOSIVE_TRAP_2 || kind == EXPLOSIVE_TRAP_3 {",
    ] {
        assert!(
            ai.contains(marker),
            "proj_ai_lights.rs lost `{marker}` - a lossy merge dropped a \
             second-wave (sites 68-107) light arm"
        );
    }

    let chain = rust_source("proj_lights.rs");
    for marker in [
        "pub(crate) fn proj_light(",
        "if !(light > 0.0) {",
        "match kind {",
        "987 => {",
        "993 => {",
        "if kind == ANTI_GRAVITY_HOOK {",
        "} else if kind == CHRISTMAS_HOOK {",
        "} else if kind == ILLUMINANT_HOOK {",
        "} else if kind == crate::projectile::RAINBOW_GLOWSTICK {",
        "} else if kind == RAINBOW_ROD_BULLET {",
        "} else if matches!(kind, 226 | 221 | 229) {",
        "} else if kind == 251 {",
    ] {
        assert!(
            chain.contains(marker),
            "proj_lights.rs lost `{marker}` - a lossy merge dropped a \
             ProjLight-chain arm"
        );
    }

    let first = rust_source("proj_lights_a.rs");
    for marker in [
        "pub(crate) fn proj_lights_a(",
        "pub(crate) fn chillet_mount_light(",
        "if p.kind == 502 {",
        "} else if p.kind == ORNAMENT_HOSTILE {",
        "} else if p.kind == THUNDER_SPEAR_BOLT {",
        "} else if p.kind == DEADLY_SPHERE {",
        "} else if p.kind == VORTEX_RITUAL_BOLT {",
        "} else if p.kind == RAINBOW_CRYSTAL_EXPLOSION {",
        "} else if p.kind == TERRARIAN_BEAM {",
        "} else if p.kind == NEBULA_ARCANUM {",
        "} else if p.kind == MOONLORD_TURRET {",
        "} else if p.kind == SPARKLE_GUITAR {",
        "} else if p.kind == CRIMSON_HEART {",
        "} else if p.kind == ANTI_GRAVITY_HOOK {",
        "} else if p.kind == LUNAR_HOOK_SOLAR",
        "} else if p.kind == CANNON_EXPLOSIVE {",
        "} else if matches!(",
    ] {
        assert!(
            first.contains(marker),
            "proj_lights_a.rs lost `{marker}` - a lossy merge dropped a \
             first-wave light arm"
        );
    }
}

#[test]
fn the_second_waves_ported_arm_structure_is_pinned() {
    let text = read_source("Terraria/Projectile.cs");
    let lines: Vec<&str> = text.lines().collect();
    // The e6 audit (this round, verbatim against <=100-line windows): the
    // gates/anchors/colours proj_ai_lights.rs replays. The AddLight lines
    // themselves are frozen in the census table above; these are their
    // structural contexts.
    // AI_001's per-type arms.
    assert_eq!(line_at(&lines, 55090), "if (type == 436)");
    assert_eq!(line_at(&lines, 55416), "Vector3 rgb2 = new Vector3(0.7f, 0.1f, 0.5f);");
    assert_eq!(line_at(&lines, 55427), "rgb2 = new Vector3(0.4f, 0.6f, 0.9f);");
    // The 459 box rewrite keeps the centre invariant (position = Center,
    // width = height = (int)(22*scale), Center = position).
    assert_eq!(line_at(&lines, 55616), "position = Center;");
    assert_eq!(line_at(&lines, 55618), "width = (height = (int)(22f * scale));");
    assert_eq!(line_at(&lines, 55619), "Center = position;");
    // The 442 alpha gate + the localAI[1] >= 120 kill BEFORE the light.
    assert_eq!(line_at(&lines, 55693), "if (alpha == 0)");
    assert_eq!(line_at(&lines, 55696), "if (localAI[1] >= 120f)");
    // The 440/449/606 shared arm's 449 sub-if.
    assert_eq!(line_at(&lines, 55720), "if (type == 440 || type == 449 || type == 606)");
    assert_eq!(line_at(&lines, 55734), "if (type == 449)");
    // The twin orange arms' gates; the rand-bearing dust halves follow.
    assert_eq!(line_at(&lines, 56079), "if (type == 350)");
    assert_eq!(line_at(&lines, 56113), "if (type == 325)");
    // The 819 else-if chain tail.
    assert_eq!(line_at(&lines, 57351), "else if (type == 819)");
    // AI_026's foxsparks pair - unconditional inside each type block.
    assert_eq!(line_at(&lines, 59178), "if (type == 1094)");
    assert_eq!(line_at(&lines, 59191), "if (type == 1113)");
    // AI_062's StardustCell block.
    assert_eq!(line_at(&lines, 66131), "if (type == 613)");
    // AI_075's LaserDrill: the hand anchor, the localAI[0] cycle, the
    // distance gate, the triangle wave, the >=30f flood half (skipped),
    // and the TAIL pin AFTER the light (the ported-but-dark deviation).
    assert_eq!(line_at(&lines, 67165), "Vector2 vector = player.RotatedRelativePoint(mountedCenter);");
    assert_eq!(line_at(&lines, 67283), "localAI[0]++;");
    assert_eq!(line_at(&lines, 67284), "if (localAI[0] >= 60f)");
    assert_eq!(line_at(&lines, 67288), "if (Vector2.Distance(vector, Center) >= 5f)");
    assert_eq!(line_at(&lines, 67290), "float num12 = localAI[0] / 60f;");
    assert_eq!(line_at(&lines, 67291), "if (num12 > 0.5f)");
    assert_eq!(line_at(&lines, 67293), "num12 = 1f - num12;");
    // The triangle-wave lerp now decompiles as three statements (the two
    // endpoint colours, then the Lerp) instead of one `vector7` line.
    assert_eq!(
        line_at(&lines, 67295),
        "Vector3 value2 = new Vector3(0f, 1f, 0.7f);"
    );
    assert_eq!(
        line_at(&lines, 67296),
        "Vector3 value3 = new Vector3(0f, 0.7f, 1f);"
    );
    assert_eq!(
        line_at(&lines, 67297),
        "Vector3 vector5 = Vector3.Lerp(value2, value3, 1f - num12 * 2f) * 0.5f;"
    );
    assert_eq!(line_at(&lines, 67298), "if (Vector2.Distance(vector, Center) >= 30f)");
    assert_eq!(
        line_at(&lines, 68372),
        "position = player.RotatedRelativePoint(mountedCenter) - Size / 2f;"
    );
    // AI_130's tower cases - the Centre light then the Bottom+(0,-10) light.
    assert_eq!(line_at(&lines, 69170), "case 663:");
    assert_eq!(line_at(&lines, 69218), "case 665:");
    assert_eq!(line_at(&lines, 69270), "case 667:");
    // AI_138's shared tail AFTER the sentry-backpack reposition arm.
    assert_eq!(line_at(&lines, 69351), "AI_Sentries_HeavySlingReposition();");
    // The electrification scan's rand gate (the absent-wholesale reason).
    assert_eq!(line_at(&lines, 80299), "if (Main.rand.Next(4) == 0)");
    // Entity.cs: Center halves FLOAT (width/2f), Bottom = pos + full height
    // - the feed's `w * 0.5` centre and `pos.y + h` bottom are exact.
    let entity = read_source("Terraria/Entity.cs");
    let elines: Vec<&str> = entity.lines().collect();
    assert_eq!(
        line_at(&elines, 54),
        "return new Vector2(position.X + (float)width / 2f, position.Y + (float)height / 2f);"
    );
    assert_eq!(
        line_at(&elines, 126),
        "return new Vector2(position.X + (float)width / 2f, position.Y + (float)height);"
    );
}

#[test]
fn the_lighting_cs_funnel_and_gate_are_pinned() {
    let text = read_source("Terraria/Lighting.cs");
    let lines: Vec<&str> = text.lines().collect();
    // The Vector3 overload (the rgb2/colour-vector arms): QUOTIENT truncation.
    assert_eq!(
        line_at(&lines, 139),
        "public static void AddLight(Vector2 position, Vector3 rgb)"
    );
    assert_eq!(
        line_at(&lines, 141),
        "AddLight((int)(position.X / 16f), (int)(position.Y / 16f), rgb.X, rgb.Y, rgb.Z);"
    );
    // The Vector2 float overload: the same QUOTIENT truncation.
    assert_eq!(
        line_at(&lines, 144),
        "public static void AddLight(Vector2 position, float r, float g, float b)"
    );
    assert_eq!(
        line_at(&lines, 146),
        "AddLight((int)(position.X / 16f), (int)(position.Y / 16f), r, g, b);"
    );
    // The torchID overload (int,int,int,float) bypasses the pause/server gate
    // and writes _activeEngine directly (Lighting.cs:149-153).
    assert_eq!(
        line_at(&lines, 149),
        "public static void AddLight(int i, int j, int torchID, float lightAmount)"
    );
    assert_eq!(
        line_at(&lines, 151),
        "TorchID.TorchColor(torchID, out var R, out var G, out var B);"
    );
    assert_eq!(
        line_at(&lines, 152),
        "_activeEngine.AddLight(i, j, new Vector3(R * lightAmount, G * lightAmount, B * lightAmount));"
    );
    // The Vector2/torchID overload funnels into the GATED int/float form
    // (Lighting.cs:155-159).
    assert_eq!(
        line_at(&lines, 155),
        "public static void AddLight(Vector2 position, int torchID)"
    );
    assert_eq!(
        line_at(&lines, 158),
        "AddLight((int)position.X / 16, (int)position.Y / 16, R, G, B);"
    );
    // The remaining overloads funnel into the int form behind the pause/server gate.
    assert_eq!(
        line_at(&lines, 161),
        "public static void AddLight(int i, int j, float r, float g, float b)"
    );
    assert_eq!(line_at(&lines, 163), "if (!Main.gamePaused && Main.netMode != 2)");
    assert_eq!(
        line_at(&lines, 165),
        "_activeEngine.AddLight(i, j, new Vector3(r, g, b));"
    );
    // Exactly five AddLight overloads exist (lines 139/144/149/155/161).
    assert_eq!(
        text.matches("public static void AddLight(").count(),
        5,
        "Lighting.cs AddLight overload count moved - re-check the funnel pins"
    );
}