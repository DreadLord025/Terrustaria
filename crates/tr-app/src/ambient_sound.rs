//! The SceneState ambience emitters — the sound half of the ROADMAP §5
//! "Ambience emitters" row (`docs/ROADMAP.md:206-263`, M6-AUDIO-1).
//!
//! The vanilla emitters and their port status:
//!
//! * **Blizzard loops** (`SceneState.cs:235-297`) — the two tracked ambient
//!   loops (`blizzard_strong_loop`/`blizzard_inside_building_loop`, gated by
//!   `ZoneRain && ZoneSnow` (`:102`) with the ±0.01 volume ramp (`:256`) and
//!   the cloudAlpha/outside-weather split (`:257`)). Ported here as
//!   [`blizzard_loop_volumes`]; the engine half lives in
//!   `audio.rs::set_ambient_loop`.
//! * **Critter sounds** (`NPC.cs:93505-93608`, `UpdateNPC_CritterSounds`) —
//!   the one-shot bird/frog/ambient cues with the type gates and the
//!   per-type variation. The table lives here and the caller rides the NPC
//!   update loop (`world_sim/npcs.rs`) at the NPC slot head, BEFORE the
//!   `hp <= 0` gate and BEFORE `IdleSounds`/`AI()` — the C# call position
//!   (`NPC.cs:91588`, ahead of the `life <= 0` return `:91619` and `AI()`
//!   `:91657`). The table's kinds are already in the roster (Bird 74, Duck
//!   362-365, Seagull 602/603, Rat 610, Owl 611, GoldBird/GoldFrog/GoldMouse
//!   442/445/447, Macaw/Cockatiel/Toucan 671-675, OwlMimic 689). The legacy
//!   zombie-family voice resolution ([`critter_legacy_voice`]) consumes the
//!   same stream in the C#'s order, behind the draw-free play prologue probe.
//! * **Liquid-change sounds** (`WorldGen.cs:4535-4558`,
//!   `PlayLiquidChangeSound`) — the water/lava/honey merge cues fired from
//!   `Liquid.CreateLiquidMergeTile` (`Liquid.cs:1336`, the
//!   `PlayLiquidChangeSound` call `:1368`). The cue table
//!   lives here; the tr-core liquid engine queues its merge events
//!   (`LiquidSystem::drain_merge_events`) and the liquid tick plays them.
//! * **Thunder** (`Main.cs:60342-60411`) — the strike position (`:60381-60396`)
//!   and the `FocusHelper.UpdateBackgroundThunder` / `thunderSkipSound` gates
//!   (`FocusHelper.cs:73-83`, `Main.cs:60393`); the position math and the
//!   gating table live here, the cue plays from the weather tick.
//!
//! The blizzard, critter and thunder emitters are ambient cues: they follow
//! `Main.ambientVolume` (`LegacySoundPlayer.DoesSoundScaleWithAmbientVolume`
//! `:1451-1472` and `ActiveSound.DetermineIntendedVolume`'s
//! `SoundType.Ambient` case `ActiveSound.cs:155-165`) and are silent in the
//! menu. The liquid-change cues are NOT: they ride legacy types 19/42, which
//! `DoesSoundScaleWithAmbientVolume` never lists, so they scale with
//! `Main.soundVolume` (`LegacySoundPlayer.cs:427`) with no `Main.gameMenu`
//! mute (`:425-428`). Determinism: none of
//! the emitters touch the world RNG; the rolls they make (the critter rolls,
//! the thunder slot/pitch) come from the owning system's own stream.

/// `SoundID.BlizzardStrongLoop` (`SoundID.cs:846`): the outside blizzard
/// loop's tracked style — `CreateTrackable("blizzard_strong_loop",
/// SoundType.Ambient).WithVolume(0.5f)`, one variation, uncapped (S1-E-23).
pub fn blizzard_strong_loop_style() -> crate::tracked_sound::TrackedStyle {
    crate::tracked_sound::TrackedStyle {
        cue: "blizzard_strong_loop",
        variations: 1,
        volume: 0.5,
        pitch_variance: 0.0,
        sound_type: crate::tracked_sound::SoundType::Ambient,
        max_tracked_instances: 0,
    }
}

/// `SoundID.BlizzardInsideBuildingLoop` (`SoundID.cs:844`): the
/// inside-building loop's tracked style (`CreateTrackable("blizzard_
/// inside_building_loop", SoundType.Ambient)` — style volume 1).
pub fn blizzard_inside_loop_style() -> crate::tracked_sound::TrackedStyle {
    crate::tracked_sound::TrackedStyle {
        cue: "blizzard_inside_building_loop",
        variations: 1,
        volume: 1.0,
        pitch_variance: 0.0,
        sound_type: crate::tracked_sound::SoundType::Ambient,
        max_tracked_instances: 0,
    }
}

/// `Utils.MoveTowards(float original, float target, float amount)`
/// (`Utils.cs:1864-1877`) — the signed step with overshoot snap.
///
/// Kept here (rather than calling `tr_core::scene`'s identical helper) so the
/// emitter math stays a pure function of its inputs, like the vanilla
/// `SceneState` computes it from `metrics` alone.
pub fn move_towards(original: f32, target: f32, amount: f32) -> f32 {
    if original == target {
        return target;
    }
    let sign = (target - original).signum();
    let stepped = original + amount * sign;
    if (target - stepped).signum() != sign {
        return target;
    }
    stepped
}

/// The blizzard pair's per-frame volumes (`SceneState.cs:256-273`), reduced to
/// what the emitter needs. Returns `(strong, inside, volume)` — the
/// `_blizzardSoundVolume` is threaded through `volume` so the caller can hold
/// it as state.
///
/// `blizzard` = `metrics.ZoneRain && metrics.ZoneSnow` (`SceneState.cs:102`);
/// `cloud_alpha` = `Main.cloudAlpha` (`:257`'s `num11`);
/// `outside_weather_intensity` = `SceneState.outsideWeatherEffectIntensity`
/// (`:176`, the behind-backwall fade). `SceneState.MoveTowards` SNAPS to the
/// target while `skipTransitions` is set (`:479-491`, true on the load frame
/// after `Reset`); the caller (`world_sim/scene_scan.rs`) implements that by
/// feeding the already-snapped start, so this ramp runs from 1.0/0.0 on the
/// load frame. Otherwise vanilla always ramps the volume and only spells the
/// split out while it is above 0 (`:260-273`); the zeros are returned the
/// same way.
pub fn blizzard_loop_volumes(
    blizzard: bool,
    cloud_alpha: f32,
    outside_weather_intensity: f32,
    volume: f32,
) -> (f32, f32, f32) {
    // `:256`: the ramp toward `flag ? 1 : 0` at 0.01 per update.
    let volume = move_towards(volume, if blizzard { 1.0 } else { 0.0 }, 0.01);
    if volume <= 0.0 {
        // `:277-292`: both instances mute and drop their slot ids.
        return (0.0, 0.0, volume);
    }
    // `:257`: `min(1, cloudAlpha * 2) * outsideWeatherEffectIntensity` splits
    // the pair — more outside weather pushes the strong track up.
    let num11 = (cloud_alpha * 2.0).min(1.0) * outside_weather_intensity;
    (num11 * volume, (1.0 - num11) * volume, volume)
}

/// The `TileChangeType` (`ID/TileChangeType.cs:3`'s enum) merge
/// kinds — tr-core's liquid engine owns it (its merge events report the
/// kind, `Liquid.cs:1336`), this module maps it to the cue table.
pub use tr_core::liquid::TileChangeType;

/// One `PlayLiquidChangeSound` row (`WorldGen.cs:4535-4558`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidChangeCue {
    /// The asset name: the `Sounds/Custom/<cue>.xnb` trackable name for the
    /// `Liquids*` rows (`SoundID.cs:848-852`, the trackable path
    /// `LegacySoundPlayer.cs:257`) or `Splash_4`'s `Sounds/Splash_4.xnb`
    /// (`:233`) for the shimmer arms.
    pub cue: &'static str,
    /// The `LegacySoundPlayer` sound type: 42 = the trackable case
    /// (`LegacySoundPlayer.cs:1382`), 19 = the splash case.
    pub sound_type: u32,
    /// `LegacySoundStyle.Variations` (`LegacySoundStyle.cs:14`): 1 for the
    /// shimmer arm, 3 for the `Liquids*` tracks (`SoundID.cs:848-852`).
    pub variations: u32,
    /// The per-case `num2` multiplier the `LegacySoundPlayer` applies:
    /// 1.0 for the `Liquids*` tracks, 0.75 for the shimmer arm — case 19's
    /// `num2 *= 0.75f` for variants 4/5 (`LegacySoundPlayer.cs:881-884`;
    /// `WorldGen.cs:4549`'s trailing `4` is the Style argument, not a
    /// volume scale).
    pub volume_scale: f32,
    /// The shimmer arm's case-19 pitch roll bounds (`Next(-20, 1)`,
    /// `LegacySoundPlayer.cs:883`); the `Liquids*` rows carry none (the
    /// style path's `PitchVariance` is the engine's documented gap).
    pub pitch_roll: Option<(i32, i32)>,
}

/// `WorldGen.PlayLiquidChangeSound`'s merge table: the honey/lava pairs use
/// `SoundID.Liquids*` (three variations each, `SoundID.cs:848-852`'s
/// `CreateTrackable(name, 3, SoundType.Ambient)`), the three shimmer arms
/// share the legacy `PlaySound(19, x, y, Style 4)` (`WorldGen.cs:4548-4556`)
/// — case 19's `SoundSplash[4]`.
pub fn liquid_change_cue(event: TileChangeType) -> Option<LiquidChangeCue> {
    let cue = match event {
        TileChangeType::LavaWater => LiquidChangeCue {
            cue: "liquids_water_lava",
            sound_type: 42,
            variations: 3,
            volume_scale: 1.0,
            pitch_roll: None,
        },
        TileChangeType::HoneyWater => LiquidChangeCue {
            cue: "liquids_honey_water",
            sound_type: 42,
            variations: 3,
            volume_scale: 1.0,
            pitch_roll: None,
        },
        TileChangeType::HoneyLava => LiquidChangeCue {
            cue: "liquids_honey_lava",
            sound_type: 42,
            variations: 3,
            volume_scale: 1.0,
            pitch_roll: None,
        },
        TileChangeType::ShimmerWater
        | TileChangeType::ShimmerLava
        | TileChangeType::ShimmerHoney => LiquidChangeCue {
            // `PlaySound(19, x, y, 4)` (`WorldGen.cs:4548-4556`) → case 19 →
            // `SoundSplash[4]` (`LegacySoundPlayer.cs:871`, the Style doubles
            // as the splash variant). Variant 4 cuts the volume ×0.75 and
            // jitters the pitch `Next(-20, 1)` (`:881-884`); the playing
            // guard (`:872-874`) and the 4↔5 cross-guard (`:892-909`) are
            // both wired in `Audio::play_liquid_change`.
            cue: "Splash_4",
            sound_type: 19,
            variations: 1,
            volume_scale: 0.75,
            pitch_roll: Some((-20, 1)),
        },
        TileChangeType::None => return None,
    };
    Some(cue)
}

/// `Main.cs:60381-60396`'s thunder strike: the position, the `Next(2)` side
/// flip and the world-surface clamp, as a pure function of the frame's
/// inputs so the weather tick can call it inside its own RNG stream.
///
/// `center` = `Main.SceneMetrics.Center`, `thunder_distance` =
/// `Main.thunderDistance`, `flip_left` = the `Main.rand.Next(2) == 0` draw,
/// `world_surface_px` = `Main.worldSurface * 16` (the `num2` clamp line).
pub fn thunder_strike_position(
    center: (f32, f32),
    thunder_distance: f32,
    flip_left: bool,
    world_surface_px: f32,
) -> (f32, f32) {
    let mut x = center.0 + thunder_distance * 15.0 * if flip_left { -1.0 } else { 1.0 };
    let mut y = center.1;
    if y > world_surface_px - 500.0 {
        y = world_surface_px - 500.0;
    }
    // The strike's `x`/`y` are `int`s at the PlaySound call (`:60395`), so
    // the fractional part is truncated.
    (x.trunc(), y.trunc())
}

/// `FocusHelper.UpdateBackgroundThunder` (`FocusHelper.cs:73-83`) combined
/// with the `!Main.thunderSkipSound` half of the gate (`Main.cs:60393`):
/// whether the strike's cue plays. `background_thunder` IS the value of
/// `FocusHelper.UpdateBackgroundThunder`: `true` in the focused branch (the
/// property returns `true` unconditionally there, without reading the
/// setting) and `Main.SettingPlayWhenUnfocused` in the unfocused one.
/// BG-20: the caller gathers the property's value once per frame
/// (`world_sim/weather.rs`'s `thunder_inputs`, `window_focused ||
/// settings.play_when_unfocused`); `skip_sound` =
/// `Main.thunderSkipSound` (`NewLightning(skipSound:)`, `Main.cs:60342`,
/// only set true by the unported `ParticleOrchestrator.cs:1043`).
pub fn thunder_plays_when_focused(background_thunder: bool, skip_sound: bool) -> bool {
    !skip_sound && background_thunder
}

/// The critter sound table (`NPC.cs:93505-93608`,
/// `UpdateNPC_CritterSounds`) — the only emitter that plays ambience from NPC
/// AI. Returns `(sound_id, style)` — the legacy sound id and the `Style`
/// argument (`PlaySound`'s fourth parameter; it doubles as the per-type
/// variation for type 32, `LegacySoundPlayer.cs:1140-1150`).
///
/// Gates, in the C#'s if/else-if order (a matching arm consumes its roll even
/// when the inner condition fails — the RNG order is part of the contract):
/// 611/689 night `Next(700)` → 46 (`:93511`); 602-603 day `Next(1200)` → 44
/// (`:93515`); 362-365 day `Next(200)` → 30 (`:93519`); 361/445/687 slow +
/// (night or below surface) `Next(200)` → 31 (`:93526`); the
/// 74/297/298/442/671-675 day `time < 18000` `Next(400)` family →
/// 32/67/68/69 (`:93533-93602`); 300/447/610 `Next(1800)` → 33
/// (`:93604`). `roll(hi)` stands in for `Main.rand.Next(hi)`.
pub fn critter_sound_cue(
    npc_type: i32,
    day_time: bool,
    // `Main.time` (the 18000 gate, `:93535`).
    clock: f64,
    // `Main.worldSurface * 16` for the 361/445/687 underground half.
    world_surface_px: f32,
    y: f32,
    // `Math.Abs(base.velocity.X)` (`:93528`).
    speed_x: f32,
    roll: &mut dyn FnMut(u32) -> u32,
) -> Option<(u32, f32)> {
    if (npc_type == 611 || npc_type == 689) && !day_time && roll(700) == 0 {
        return Some((46, 1.0));
    }
    if (602..=603).contains(&npc_type) && day_time && roll(1200) == 0 {
        return Some((44, 1.0));
    }
    if (362..=365).contains(&npc_type) {
        if day_time && roll(200) == 0 {
            return Some((30, 1.0));
        }
    } else if (npc_type == 361 || npc_type == 445 || npc_type == 687)
        && speed_x < 0.5
        && (!day_time || y > world_surface_px)
        && roll(200) == 0
    {
        return Some((31, 1.0));
    } else if matches!(npc_type, 74 | 297 | 298 | 442 | 671..=675) {
        if day_time && clock < 18000.0 && roll(400) == 0 {
            return Some(match npc_type {
                74 => {
                    if roll(3) != 0 {
                        (32, 14.0)
                    } else {
                        (32, 18.0)
                    }
                }
                297 => (32, 16.0),
                298 => {
                    if roll(3) != 0 {
                        (32, 17.0)
                    } else {
                        (32, 19.0)
                    }
                }
                674 | 675 => (67, 1.0),
                671 | 672 => (68, 1.0),
                673 => (69, 1.0),
                442 => match roll(5) {
                    0 => (32, 16.0),
                    1 => (32, 17.0),
                    2 => (32, 19.0),
                    3 => (32, 14.0),
                    _ => (32, 18.0),
                },
                _ => unreachable!(),
            });
        }
    } else if (npc_type == 300 || npc_type == 447 || npc_type == 610) && roll(1800) == 0 {
        return Some((33, 1.0));
    }
    None
}

// (The merge fold, research/94 §4.1: e9's duplicate idle_sound_cue ladder
// + roll_range DROPPED — f2's idle_sounds below is the ONE ladder keeper.)

/// The per-thunder-strike cue family (`LegacySoundPlayer.cs:454-479`'s case
/// 43): the slot pick re-rolls while the picked instance is still playing —
/// one initial `Next(6)` draw plus up to six re-rolls inside the loop — then
/// the pitch jitter `Next(-10, 11) * 0.01f` (`:476`), all resolved inside
/// the port's per-consumer stream like the vanilla's `Main.rand` draws.
///
/// `roll` stands in for `Main.rand.Next(min, max)` (the max exclusive), and
/// `is_playing(slot)` for `SoundInstanceThunder[slot].State == Playing` —
/// the engine's live instance table.
pub fn thunder_cue_pick(
    roll: &mut dyn FnMut(i32, i32) -> i32,
    is_playing: &dyn Fn(u32) -> bool,
) -> (&'static str, u32, f32) {
    // `Sounds/Thunder_0..5` (`LegacySoundPlayer.cs:182-187`).
    const THUNDER: [&str; 6] = [
        "Thunder_0",
        "Thunder_1",
        "Thunder_2",
        "Thunder_3",
        "Thunder_4",
        "Thunder_5",
    ];
    let mut slot = roll(0, 6).max(0) as u32;
    // `:457-468`: the re-roll loop — one pass per family entry, so at most
    // six re-rolls before the pick gives up and steals the slot (`:469-472`'s
    // Stop() — the engine's sink replacement).
    for _ in 0..6 {
        if !is_playing(slot) {
            break;
        }
        slot = roll(0, 6).max(0) as u32;
    }
    (
        THUNDER[slot as usize % 6],
        slot % 6,
        roll(-10, 11) as f32 * 0.01,
    )
}

/// One zombie-family voice (`LegacySoundPlayer.cs`'s `SoundZombie` bank):
/// what `SoundEngine.PlaySound(legacy id, x, y, style)` resolves to for the
/// critter table's cues. `SoundZombie[k]` loads `Sounds/Zombie_<k>`
/// (`LegacySoundPlayer.cs:214-222`, the 131-entry bank `:112`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CritterVoice {
    /// The `SoundInstanceZombie` slot the case guards/overwrites
    /// (`LegacySoundPlayer.cs:112`'s instance array — the engine's per-slot
    /// playing table).
    pub slot: usize,
    /// The `Sounds/Zombie_<slot>.xnb` asset (the bank's name convention,
    /// `:221`).
    pub asset: &'static str,
    /// The per-case `num2` multiplier (`Volume = num2 * mult`).
    pub volume_mult: f32,
    /// The per-case `Main.rand.Next(lo, hi) * 0.01f` pitch, in XNA octaves.
    pub pitch: f32,
    /// The `LegacySoundPlayer` sound type the volume-scaling class reads
    /// (`LegacySoundPlayer.cs:417-422`): the CASE id (14/26/29/30/31/32/33/
    /// 44/46/65/67/68/69), NOT the asset row's `SFX_CUES` legacy id (case
    /// 29's `Zombie_13` maps to 31 in the bank but 29 is not on the
    /// ambient-scaling list and scales `Main.soundVolume`). AUDIT-4 c3898.
    pub legacy_type: u32,
}

/// The legacy zombie-family cases behind the critter table's ids
/// (`LegacySoundPlayer.cs:1051-1097`'s 44/46 and `:1109-1218`'s
/// 30/31/32/67/68/69/33), each consuming its `Main.rand` draws in the C#'s
/// order — slot picks, the rare-swap arms and the pitch — inside the port's
/// per-NPC stream. `roll(min, max)` stands in for `Main.rand.Next(min, max)`
/// (max exclusive, min may be negative); `is_playing(slot)` stands in for
/// `SoundInstanceZombie[slot].State == Playing` (the guard returns null =
/// silent, `:1072-1079` and friends). `style` carries the critter table's
/// `Style` argument (case 32's slot — the per-type variation, `:1140`).
pub fn critter_legacy_voice(
    legacy_id: u32,
    style: u32,
    roll: &mut dyn FnMut(i32, i32) -> i32,
    is_playing: &dyn Fn(usize) -> bool,
) -> Option<CritterVoice> {
    let voice = |slot: usize, volume_mult: f32, pitch: i32| CritterVoice {
        slot,
        asset: zombie_asset(slot),
        volume_mult,
        pitch: pitch as f32 * 0.01,
        legacy_type: legacy_id,
    };
    match legacy_id {
        // `:1051-1058`: `Next(106, 109)` slot pick, no guard (the old
        // instance is overwritten and keeps playing), ×0.2, `Next(-70, 1)`.
        44 => {
            let slot = roll(106, 109).max(0) as usize;
            Some(voice(slot, 0.2, roll(-70, 1)))
        }
        // `:1071-1097`: the 110/111 guards, then `Next(110, 112)` and the
        // rare `Next(300) == 0` swap arm (`Next(3) == 0 → 114`, else
        // `Next(2) != 0 → 112` else 113); ×0.9, `Next(-10, 11)`.
        46 => {
            if is_playing(110) || is_playing(111) {
                return None;
            }
            let mut slot = roll(110, 112).max(0) as usize;
            if roll(0, 300) == 0 {
                slot = if roll(0, 3) == 0 {
                    114
                } else if roll(0, 2) != 0 {
                    112
                } else {
                    113
                };
            }
            Some(voice(slot, 0.9, roll(-10, 11)))
        }
        // `:1109-1131`: `Next(10, 12)`, the rare `Next(300) == 0` arm
        // re-targets 12 behind the playing guard; ×0.75, and the pitch range
        // splits on the re-target (`Next(-70, 1)` vs `Next(-40, 21)`).
        30 => {
            let mut slot = roll(10, 12).max(0) as usize;
            if roll(0, 300) == 0 {
                if is_playing(12) {
                    return None;
                }
                slot = 12;
            }
            let pitch = if slot != 12 { roll(-70, 1) } else { roll(-40, 21) };
            Some(voice(slot, 0.75, pitch))
        }
        // `:1132-1139`: the owl's slot 13, no guard, ×0.35, `Next(-40, 21)`.
        31 => Some(voice(13, 0.35, roll(-40, 21))),
        // `:1140-1150`: the Style argument is the slot (the per-type
        // variation), the playing guard blocks a busy slot; ×0.15,
        // `Next(-70, 26)`.
        32 => {
            let slot = style as usize;
            // C# indexes `SoundInstanceZombie[num]` (`:1141`): a style outside
            // the 131-entry bank throws into the outer catch -> null, before
            // the `:1148` pitch draw (AUDIT-4 c0154).
            if slot >= 131 {
                return None;
            }
            if is_playing(slot) {
                return None;
            }
            Some(voice(slot, 0.15, roll(-70, 26)))
        }
        // `:1151-1162`: `Next(118, 121)` behind the guard; ×0.3,
        // `Next(-5, 6)`.
        67 => {
            let slot = roll(118, 121).max(0) as usize;
            if is_playing(slot) {
                return None;
            }
            Some(voice(slot, 0.3, roll(-5, 6)))
        }
        // `:1163-1174`: `Next(126, 129)` behind the guard; ×0.22,
        // `Next(-5, 6)`.
        68 => {
            let slot = roll(126, 129).max(0) as usize;
            if is_playing(slot) {
                return None;
            }
            Some(voice(slot, 0.22, roll(-5, 6)))
        }
        // `:1175-1186`: `Next(129, 131)` behind the guard; ×0.2,
        // `Next(-5, 6)`.
        69 => {
            let slot = roll(129, 131).max(0) as usize;
            if is_playing(slot) {
                return None;
            }
            Some(voice(slot, 0.2, roll(-5, 6)))
        }
        // `:1207-1218`: the slot-15 frog arm behind the guard; ×0.2,
        // `Next(-10, 31)`.
        33 => {
            if is_playing(15) {
                return None;
            }
            Some(voice(15, 0.2, roll(-10, 31)))
        }
        // S1-E-21e — case 45 (`:1059-1070`): the pinned slot 109 quack.
        // W4-c10 sweep census fix: the call site `NPC.cs:23678-23681`
        // (`ai[3] == 60 && Next(2) == 0`) sits inside the aiStyle-16
        // arm's `this.type == 615` block (`:23572`) — the DOLPHIN
        // (`NPCID.cs:11907`), NOT a duck: the waterfowl quack is case 30
        // (`UpdateNPC_CritterSounds` `:93519-93524`, the 362-365 row).
        // The Dolphin is unported; the arm stays table-complete. The
        // playing guard BEFORE the pitch draw, ×0.3, `Next(-10, 11)`.
        45 => {
            if is_playing(109) {
                return None;
            }
            Some(voice(109, 0.3, roll(-10, 11)))
        }
        // W4-f2 closeout (e9b tail union, research/94 §10) — case 65
        // (`LegacySoundPlayer.cs:1393-1413`): the Queen Slime's idle moan (`NPC.cs:45759`'s
        // `Next(360) == 0` site — the 657 kind is unported on f2, d33's
        // machine owns it; the arm lands table-complete). The 115/116/117
        // playing guards refuse BEFORE any draw; `Next(115, 118)` picks
        // the slot, ×0.5, NO pitch draw (the case sets Volume/Pan only).
        65 => {
            if is_playing(115) || is_playing(116) || is_playing(117) {
                return None;
            }
            let slot = roll(115, 118).max(0) as usize;
            Some(CritterVoice {
                slot,
                asset: zombie_asset(slot),
                volume_mult: 0.5,
                pitch: 0.0,
                legacy_type: legacy_id,
            })
        }
        // S1-E-21e — the fighter-moan cases (`AI_003_Fighters`,
        // `NPC.cs:58018-58045`). Case 14 (`:793-824`): NO pitch draw and no
        // playing guard — the style-542 slot 7, the 489/586 `Next(21, 24)`
        // pair and the default `Next(3)`, all ×0.4, the array entry
        // overwritten without a Stop (the old voice plays out).
        14 => {
            let slot = match style {
                542 => 7,
                489 | 586 => roll(21, 24).max(0) as usize,
                _ => roll(0, 3).max(0) as usize,
            };
            Some(CritterVoice {
                slot,
                asset: zombie_asset(slot),
                volume_mult: 0.4,
                pitch: 0.0,
                legacy_type: legacy_id,
            })
        }
        // Case 26 (`:969-978`): the mummy's `Next(3, 5)` slot pick, ×0.9,
        // one `Next(-10, 11)` pitch draw; no guard, overwrite without Stop.
        26 => {
            let slot = roll(3, 5).max(0) as usize;
            Some(voice(slot, 0.9, roll(-10, 11)))
        }
        // Case 29 (`:1008-1047`): the Style argument IS the slot; the
        // per-style volume arms, the playing guard returns null BEFORE the
        // pitch draw (`:1038-1041`), one `Next(-10, 11)` pitch (`:1045`).
        29 => {
            let slot = style as usize;
            // C# indexes `SoundInstanceZombie[num]` (`:1041`): style >= 131
            // throws into the outer catch -> null, before the `:1048` pitch
            // draw (AUDIT-4 c0154).
            if slot >= 131 {
                return None;
            }
            if is_playing(slot) {
                return None;
            }
            Some(critter_case29_voice(style, roll(-10, 11)))
        }
        _ => None,
    }
}

/// Case 29's per-style `num2` volume multiplier (`LegacySoundPlayer.cs:1008-1040`).
pub fn critter_case29_volume_mult(style: i32) -> f32 {
    let mut mult = 1.0f32;
    let s = style;
    if (24..=87).contains(&s) {
        mult *= 0.5;
    }
    if (88..=91).contains(&s) {
        mult *= 0.7;
    }
    if (93..=99).contains(&s) {
        mult *= 0.4;
    }
    if s == 92 {
        mult *= 0.5;
    }
    if s == 103 {
        mult *= 0.4;
    }
    if s == 104 {
        mult *= 0.55;
    }
    if s == 100 || s == 101 {
        mult *= 0.25;
    }
    if s == 102 {
        mult *= 0.4;
    }
    mult
}

/// Case 29's voice for a caller that already drew the `Next(-10, 11)` pitch
/// (`LegacySoundPlayer.cs:1041-1048`): no RNG here.
pub fn critter_case29_voice(style: u32, pitch: i32) -> CritterVoice {
    let slot = style as usize;
    CritterVoice {
        slot,
        asset: zombie_asset(slot),
        volume_mult: critter_case29_volume_mult(style as i32),
        pitch: pitch as f32 * 0.01,
        legacy_type: 29,
    }
}

/// The zombie bank's asset name (`LegacySoundPlayer.cs:221`'s
/// `Sounds/Zombie_ + k`, the 131-entry bank `:112`) — the slots the critter
/// table's cases can name.
pub(crate) fn zombie_asset(slot: usize) -> &'static str {
    match slot {
        10 => "Zombie_10",
        11 => "Zombie_11",
        12 => "Zombie_12",
        13 => "Zombie_13",
        14 => "Zombie_14",
        15 => "Zombie_15",
        16 => "Zombie_16",
        17 => "Zombie_17",
        18 => "Zombie_18",
        19 => "Zombie_19",
        106 => "Zombie_106",
        107 => "Zombie_107",
        108 => "Zombie_108",
        112 => "Zombie_112",
        113 => "Zombie_113",
        114 => "Zombie_114",
        118 => "Zombie_118",
        119 => "Zombie_119",
        120 => "Zombie_120",
        126 => "Zombie_126",
        127 => "Zombie_127",
        128 => "Zombie_128",
        129 => "Zombie_129",
        130 => "Zombie_130",
        // S1-E-21e — the fighter-moan slots: case 14's `Next(3)` default
        // (`LegacySoundPlayer.cs:815-821`), case 26's `Next(3, 5)` (`:971`),
        // case 14's style-542 slot 7 (`:796`) and 489/586's `Next(21, 24)`
        // (`:807`), case 29's Style-is-the-slot rows 6/7/8 (`:1038-1046`)
        // plus the full switch's slot 5 row, case 45's pinned slot 109
        // (`:1060`).
        0 => "Zombie_0",
        1 => "Zombie_1",
        2 => "Zombie_2",
        3 => "Zombie_3",
        4 => "Zombie_4",
        5 => "Zombie_5",
        6 => "Zombie_6",
        7 => "Zombie_7",
        8 => "Zombie_8",
        21 => "Zombie_21",
        22 => "Zombie_22",
        23 => "Zombie_23",
        // W4-f2 - the IdleSounds Style-is-the-slot rows 24-87
        // (NPC.cs:91345-91469; the case-29 full switch's x0.5 band,
        // LegacySoundPlayer.cs:1009-1011).
        24 => "Zombie_24",
        25 => "Zombie_25",
        26 => "Zombie_26",
        27 => "Zombie_27",
        28 => "Zombie_28",
        29 => "Zombie_29",
        30 => "Zombie_30",
        31 => "Zombie_31",
        32 => "Zombie_32",
        33 => "Zombie_33",
        34 => "Zombie_34",
        35 => "Zombie_35",
        36 => "Zombie_36",
        37 => "Zombie_37",
        38 => "Zombie_38",
        39 => "Zombie_39",
        40 => "Zombie_40",
        41 => "Zombie_41",
        42 => "Zombie_42",
        43 => "Zombie_43",
        44 => "Zombie_44",
        45 => "Zombie_45",
        46 => "Zombie_46",
        47 => "Zombie_47",
        48 => "Zombie_48",
        49 => "Zombie_49",
        50 => "Zombie_50",
        51 => "Zombie_51",
        52 => "Zombie_52",
        53 => "Zombie_53",
        54 => "Zombie_54",
        55 => "Zombie_55",
        56 => "Zombie_56",
        57 => "Zombie_57",
        58 => "Zombie_58",
        59 => "Zombie_59",
        60 => "Zombie_60",
        61 => "Zombie_61",
        62 => "Zombie_62",
        63 => "Zombie_63",
        64 => "Zombie_64",
        65 => "Zombie_65",
        66 => "Zombie_66",
        67 => "Zombie_67",
        68 => "Zombie_68",
        69 => "Zombie_69",
        70 => "Zombie_70",
        71 => "Zombie_71",
        72 => "Zombie_72",
        73 => "Zombie_73",
        74 => "Zombie_74",
        75 => "Zombie_75",
        76 => "Zombie_76",
        77 => "Zombie_77",
        78 => "Zombie_78",
        79 => "Zombie_79",
        80 => "Zombie_80",
        81 => "Zombie_81",
        82 => "Zombie_82",
        83 => "Zombie_83",
        84 => "Zombie_84",
        85 => "Zombie_85",
        86 => "Zombie_86",
        87 => "Zombie_87",
        // S1-E-21e — case 29's Style-is-the-slot rows 88-102 (the
        // `LegacySoundPlayer.cs:1009-1049` per-style volume switch:
        // 88-91 ×0.7, 92 ×0.5, 93-99 ×0.4, 100-101 ×0.25, 102 ×0.4).
        // `critter_legacy_voice(29, style)` already resolves those arms;
        // the bank rows are named here so a future caller cannot fall back
        // to the `Zombie_0` catch-all. Their `SFX_CUES` registration lives
        // in `audio.rs` (the bank table's owner).
        88 => "Zombie_88",
        89 => "Zombie_89",
        90 => "Zombie_90",
        91 => "Zombie_91",
        92 => "Zombie_92",
        93 => "Zombie_93",
        94 => "Zombie_94",
        95 => "Zombie_95",
        96 => "Zombie_96",
        97 => "Zombie_97",
        98 => "Zombie_98",
        99 => "Zombie_99",
        100 => "Zombie_100",
        101 => "Zombie_101",
        102 => "Zombie_102",
        // W4-f2 closeout (e9b tail union) — the Queen Slime moan's case-65
        // slots (`LegacySoundPlayer.cs:1407`'s `Next(115, 118)`).
        115 => "Zombie_115",
        116 => "Zombie_116",
        117 => "Zombie_117",
        109 => "Zombie_109",
        104 => "Zombie_104",
        110 => "Zombie_110",
        111 => "Zombie_111",
        // S1-E-21h d77 deferred-arm wave — the Phantasmal Eye's death moan
        // slot 103 (`Projectile.cs:72989`, case 29's ×0.4 arm).
        103 => "Zombie_103",

        // audit4 — the remaining valid bank slots (the C# `SoundZombie` bank
        // loads every k in 0..130, `LegacySoundPlayer.cs:219-222`): 9/20/105
        // and the 121-125 range must never fall into the `Zombie_0` catch-all.
        9 => "Zombie_9",
        20 => "Zombie_20",
        105 => "Zombie_105",
        121 => "Zombie_121",
        122 => "Zombie_122",
        123 => "Zombie_123",
        124 => "Zombie_124",
        125 => "Zombie_125",
        // Every in-range slot 0..=130 is named above; the critter_legacy_voice
        // cases 29/32 reject style >= 131 before drawing, so this arm is only
        // a defensive fallback (C#'s out-of-range index throws -> null).
        _ => {
            debug_assert!(slot < 131, "zombie_asset: slot {slot} is outside SoundZombie[131]");
            "Zombie_0"
        }
    }
}

/// S1-E-21e — the aiStyle-3 kinds whose port machine is the plain
/// `AI_003_Fighters` walker (`update_zombie`/`update_skeleton`) and whose
/// `ai[3]` slot is therefore free for the C#'s idle counter. The other
/// aiStyle-3 machines (the martian shooters, the scutlix rider, the vortex
/// rifleman, …) have claimed `ai[3]` for their own state in the port; their
/// C# idle-counter share lands with each machine's full migration. The
/// kinds the port routes through `npc_ai_style3::fighter_core_step`
/// (`npc.rs:7997-8007`) ARE included (a19-asound-fighter-1): that machine's
/// chase gate reads `ai[3]` (`npc_ai_style3.rs:196`), so a missing kind
/// leaves the C# counter (`NPC.cs:57797-57826`) unticked at 0 and the
/// `:58014` gate permanently open. The
/// Headless Horseman/Hellhound walker stand-ins are aiStyle 26 in the C#
/// (`AI_026_Unicorns`), not AI_003 — excluded.
pub fn fighter_walker_kind(kind: crate::npc::NpcKind) -> bool {
    use crate::npc::NpcKind::*;
    matches!(
        kind,
        Zombie
            // S1-D-3z — the ten wave-A zombie variants + the five holiday
            // zombies ride the SAME plain `update_zombie` walker, so their
            // `ai[3]` is free for the idle counter and their C# moan arms
            // (`NPC.cs:58018` lists 132/161/186-189/200/223/319-321/331-332)
            // draw the family's one `Next(1000)` on the caller stream.
            | DoctorBones
            | TheGroom
            | BaldZombie
            | ZombieEskimo
            | PincushionZombie
            | SlimedZombie
            | SwampZombie
            | TwiggyZombie
            | FemaleZombie
            | ZombieRaincoat
            | ZombieDoctor
            | ZombieSuperman
            | ZombiePixie
            | ZombieXmas
            | ZombieSweater
            // S1-D-3z — the Blood Zombie (489) rides the same plain
            // walker; its moan is the 489/586 `Next(800)` arm
            // (`NPC.cs:58022`, `fighter_ambient_moans` below), NOT the
            // family's `Next(1000)` (489 is absent from the `:58018`
            // list) — the kind gate keeps the draw shape exact.
            | BloodZombie
            | Skeleton
            | UndeadMiner
            | GoblinThief
            | GoblinWarrior
            | GoblinPeon
            | PirateDeckhand
            | PirateCaptainsMate
            // W4-g8 machine round 3 — the Vampire 159 rides the plain
            // aiStyle-3 walker (`update_vampire` → `update_skeleton`); its
            // `ai[3]` is free for the idle counter and its moan is the
            // type-159 `Next(500)` arm (`NPC.cs:58030-58033`, case 29
            // style 7 — `fighter_ambient_moans` below).
            | Vampire
            // W4-f42 — the desert aiStyle-3 walkers: the mummies (78/79/80/
            // 630) draw their own `Next(500)` moan (`NPC.cs:58026`,
            // `fighter_ambient_moans` below) and the WalkingAntlion (580)
            // draws nothing — both ride the same idle counter.
            | Mummy
            | DarkMummy
            | BloodMummy
            | LightMummy
            | WalkingAntlion
            | Scarecrow1
            | Scarecrow2
            | Scarecrow3
            | Scarecrow4
            | Scarecrow5
            | Scarecrow6
            | Scarecrow7
            | Scarecrow8
            | Scarecrow9
            | Scarecrow10
            | Splinterling
            // W4-d37 — the NPCID 211-280 band's aiStyle-3 walkers ride the
            // shared `walker_step_fighter` (their `ai[3]` is free for the idle
            // counter). The armored bones 269-280 draw the `:58042` 1000-roll
            // moan; the other walkers have no moan arm (the type lists at
            // `:58018`/`:58042` name none of them) — the counter-only kinds.
            | CochinealBeetle
            | CyanBeetle
            | LacBeetle
            | SeaSnail
            | JungleCreeper
            | BloodCrawler
            | IceGolem
            | Eyezor
            | ZombieMushroom
            | ZombieMushroomHat
            | AnomuraFungus
            | MushiLadybug
            | RustyArmoredBonesAxe
            | RustyArmoredBonesFlail
            | RustyArmoredBonesSword
            | RustyArmoredBonesSwordNoArmor
            | BlueArmoredBones
            | BlueArmoredBonesMace
            | BlueArmoredBonesNoPants
            | BlueArmoredBonesSword
            | HellArmoredBones
            | HellArmoredBonesSpikeShield
            | HellArmoredBonesMace
            | HellArmoredBonesSword
            // W4-d22 (style-3 axis): the shared core's newly claimed plain
            // walkers — their `ai[3]` is the C# idle counter now (the core
            // reads it at the `:58014` chase gate). None of these ids sits
            // in the moan type lists (`NPC.cs:58018-58042`), so the moan
            // emitter stays draw-free for them; the counter is the change.
            // A09-0040 — the martian officer/engineer/zapper (383/386/389)
            // are listed below with the walker 520: their head arms own only
            // ai[2]/localAI[0], so ai[3] is the C# idle counter
            // (`NPC.cs:57797-57826`).
            | GrayGrunt
            | Scutlix
            | VortexSoldier
            | SolarSpearman
            // W4-d41 — the cavern crawdads ride the same counter-only
            // walker (the `:57749` flag8 list names 494-506; neither is
            // in the `:58018` moan list — the counter runs, the moan
            // arms stay silent).
            | Crawdad
            | Crawdad2
            // W4-d41 — the salamanders ride the same counter-only walker
            // (the `:57749` flag8 list names 494-506; the `:57760-57795`
            // flag10 switch freezes the counter while ai[2] > 0 — the
            // shooter's stop state).
            | Salamander
            | Salamander2
            | Salamander3
            | Salamander4
            | Salamander5
            | Salamander6
            | Salamander7
            | Salamander8
            | Salamander9
            // W4-d41 — the antlion charger rides the same counter-only
            // walker (the `:57749` flag8 list names 508).
            | GiantWalkingAntlion
            // W4-d36 E4b - Frankenstein rides the same plain
            // `update_skeleton` walker; 162 IS in the `:58018` 1000-roll
            // moan list and carries its own `:58034` 500-roll arm (case 29
            // style 6) — both LIVE in `fighter_ambient_moans` below.
            | Frankenstein
            // W4-d36 E4 batch 2 — the remaining fighters ride the same
            // plain walker (the Swamp Thing's dwell pre-arm returns before
            // it, but the counter still ticks), so their `ai[3]` is free
            // for the idle counter. The moan arms: 167 is in the `:58018`
            // 1000-roll list; 163/166 are in NEITHER moan list — the gate
            // keeps their draw shape exact (the rolls never fire).
            | BlackRecluse
            | SwampThing
            | UndeadViking
            // W4-d36 E4 batch 3 — the Corrupt Penguin / Face Monster ride
            // the same plain `update_skeleton` walker, so their `ai[3]` is
            // free for the idle counter. The moan arms: 168 is in NEITHER
            // moan list (its `:58018` absence keeps the draw shape exact);
            // 181 carries its OWN `:58038` 500-roll, case 29 style 8 —
            // LIVE in `fighter_ambient_moans` below.
            | CorruptPenguin
            | FaceMonster
            // W4-d36 E4 batch 4 — the four ride the same plain
            // `update_skeleton` walker (the Lihzahrd's transform request
            // returns nothing before it), so their `ai[3]` is free for
            // the idle counter. The moan arms: 197 IS in the `:58018`
            // 1000-roll list (LIVE below); 185 is in NEITHER AI_003 moan
            // list; 198/199 carry their OWN `IdleSounds` 1000-roll
            // (`NPC.cs:91367-91370`, style Next(36, 38)), LIVE in
            // `idle_sounds` below (the 198/199 arm) — the gate keeps their
            // AI_003 draw shape exact (the AI_003 rolls never fire).
            | SnowFlinx
            | ArmoredViking
            | Lihzahrd
            | LihzahrdCrawler
            // W4-d36 E4 batch 5 — the bone trio ride the same plain
            // `update_skeleton` walker, so their `ai[3]` is free for the
            // idle counter; all three ARE in the `:58018` 1000-roll moan
            // list (LIVE in `fighter_ambient_moans`). The Icy Merman
            // rides the shooter machine (the pirate/martian precedent —
            // the shooters stay OUT of this gate) and is in NEITHER moan
            // list, so it keeps no arm here.
            | HeadacheSkeleton
            | MisassembledSkeleton
            | PantlessSkeleton
            // a19-asound-fighter-1 — the aiStyle-3 kinds the port routes
            // through `npc_ai_style3::fighter_core_step` (`npc.rs:7997-8007`).
            // The C# counter block (`NPC.cs:57797-57826`) runs for every
            // AI_003 fighter and the very next gate (`:58014`) reads that
            // slot; the 31/77 pair also sits in the `:58018` 1000-roll moan
            // list (`fighter_ambient_moans`), the rest are draw-free.
            | AngryBones
            | ArmoredSkeleton
            | BoneLee
            | Clown
            | CrimsonBunny
            | CrimsonPenguin
            | GoblinScout
            | PossessedArmor
            | Werewolf
            // audit4 — the AI_003 kinds that were missing from the gate: the
            // six Frost Moon walkers (338/339/340/342/343/351) and the ten
            // other aiStyle-3 fighters routed through `update_skeleton` /
            // `walker_step_fighter` (ArmedZombie 430-436, SolarDrakomire 415,
            // SolarSelenian 419, Predictor 424). The C# counter block
            // (`NPC.cs:57797-57826`) runs for every AI_003 type; none of these
            // ids sits in the `NPC.cs:58018-58042` moan lists (and 424 keeps
            // its `flag10` freeze while `ai[2] > 0` in `fighter_idle_counter`).
            | ZombieElf
            | ZombieElfBeard
            | ZombieElfGirl
            | GingerbreadMan
            | Yeti
            | Krampus
            | ArmedZombie
            | ArmedZombieEskimo
            | ArmedZombiePincussion
            | ArmedZombieSlimed
            | ArmedZombieSwamp
            | ArmedZombieTwiggy
            | ArmedZombieCenx
            | SolarDrakomire
            | SolarSelenian
            | Predictor
            // audit4 p00343 — the four dungeon AI_003 shooters (290-293):
            // `dungeon_shooter_ai` no longer ticks the `ai[3]` counter or the
            // `:58018` moan itself; the pre-pass runs the counter
            // (`:57797-57826`) and `fighter_ambient_moans` (`:58014-58046`)
            // for them, so 291-293 pay the `Next(1000)` moan roll and 290
            // (not in the `:58018` list) stays draw-free.
            | Paladin
            | SkeletonSniper
            | TacticalSkeleton
            | SkeletonCommando
            // The CultistArcher 379/380 pair: the AI_003 idle counter
            // (`NPC.cs:57797-57827`) ticks its `ai[3]` for the `:58014`
            // chase gate (`flag10` freezes it while `ai[2] > 0`); neither id
            // sits in the `:58018-58042` moan lists, so the moan emitter
            // stays draw-free for them.
            | CultistArcherBlue
            | CultistArcherWhite
            // Audit 4 p00275 c8361 — the Stardust 409/411 pair run the shared
            // `AI_003_Fighters` head too (`NPC.cs:57797-57826` runs for every
            // AI_003 type; both sit in the `:57776-57777` flag10 switch and
            // freeze while `ai[2] > 0`). Neither is in the `:58018-58042` moan
            // lists, so the moan emitter stays draw-free for them.
            | StardustSpiderBig
            | StardustSoldier
            // Audit 4 p00283 c8448/c8450/c8451 — the vortex trio (426/427/428)
            // runs the AI_003_Fighters idle counter (`NPC.cs:57797-57826`;
            // 426's flag10 row freezes it while `ai[2] > 0`); none sits in
            // the `:58018-58042` moan lists, so the moan emitter stays
            // draw-free for them.
            | VortexHunter
            | VortexAlien
            | VortexHeadcrab
            // Audit 4 p01517 c8129 — the pirate/martian shooters
            // (`update_martian_shooter`) now run the shared `:58014` chase gate,
            // so their `ai[3]` idle counter must tick pre-AI (`:57797-57826`;
            // 206/214/215/216/381/382/520 are all in the `:57776-57790` flag10
            // switch and freeze while `ai[2] > 0`). None is in the
            // `:58018-58042` moan lists, so the moan emitter stays draw-free.
            | IcyMerman
            | PirateArcher
            | PirateCorsair
            | PirateCaptain
            | BrainScrambler
            | RayGunner
            | MartianWalker
            // A09-0040 — the Martian officer (383), engineer (386) and
            // zapper (389) ride the C# `AI_003_Fighters` walker through
            // `update_skeleton`; none sits in the `:57760-57795` flag10
            // switch (or flag9 `:57755`), so the `ai[3]` idle counter ticks
            // (`NPC.cs:57797-57826`) and the `:58014` chase gate reads it.
            | MartianOfficer
            | MartianEngineer
            | GigaZapper
    )
        // A02-0004 — the aiStyle-3 kinds without a per-type arm ride the
        // shared `npc_ai_style3::fighter_core_step` fallback: their `ai[3]`
        // is the C# idle counter (`NPC.cs:57797-57826`) and the ambient
        // moans (`:58014-58046`) fire for the listed ids (294-296, 590/591,
        // 110, 162, 167, 181, 197, 201-203, 449-452, 481, 586, 632, 635,
        // 691, ...), so the pre-pass must admit them.
        || crate::npc_ai_style3::fallback_fighter(kind)
}

/// S1-E-21e - `AI_003_Fighters`' idle counter (`NPC.cs:57711-57826`): the
/// `num57` cap (60; the type-120 row's 180 — its `-120` teleport arm is
/// ported here as the returned `teleport` flag), the
/// `flag9`/`flag10` type gates (`:57753-57795`), the
/// turnaround `flag7` (`:57799-57802`), the stuck-or-idle `ai[3]++` / the
/// moving `ai[3]--` (`:57803-57810`), the `num57 * 10` wrap (`:57811-57814`),
/// the `justHit` reset (`:57815-57818`), the `netUpdate` flag at
/// `ai[3] == num57` (`:57819-57822`) and the player-hitbox reset
/// (`:57823-57826` — the `Main.player[target].Hitbox.Intersects` read).
/// `x`/`old_x` are the C#'s `position.X`/`oldPosition.X` at AI time: the
/// previous tick's pre-integration stamp (the `Entity.Update` position copy,
/// `NPC.cs:91735`/`:91737`'s `oldPosition = position` + `position += velocity`
/// shape), which the port's
/// `old_x` still holds when this runs ahead of `update_rng`. The
/// `ai[3] == num57` `netUpdate` flag (`:57819-57822`) rides the returned
/// `net_update` bool (checked after the `justHit` reset, before the
/// player-hitbox reset); the callers OR it into `Npc::net_update`.
/// `just_hit` is the C#'s `justHit`: the one-tick `Npc::just_hit` strike
/// flag (cleared at the `UpdateNPC` tail, `NPC.cs:91755`), passed by the
/// callers at `world_sim/npcs.rs:10933` and `npc_ai_dungeon_shooter.rs:123`
/// — a single-tick reset (`if (justHit) ai[3] = 0f;`, `NPC.cs:57815-57818`),
/// not a hurt-cooldown stand-in.
/// @audit4 p00004 c0162/c0163 — the type-120 `ai[3] == -120f` teleport arm
/// (`NPC.cs:57712-57742`: `velocity *= 0f`, `ai[3] = 0f`, `position +=
/// netOffset`, `SoundID.Item8`, the 20+20 dust-71 burst around `oldPos[2]`,
/// `position -= netOffset`) is signalled through `teleport`; the caller
/// applies the velocity zero, the sound and the dust (the function itself
/// resets `ai[3]` and runs the counter with the zeroed velocity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FighterIdleCounter {
    /// The new `ai[3]` (`NPC.cs:57797-57826`).
    pub ai3: f32,
    /// `if (ai[3] == (float)num58) netUpdate = true;` (`NPC.cs:57819-57822`).
    pub net_update: bool,
    /// The type-120 `ai[3] == -120f` teleport fired (`NPC.cs:57715-57741`).
    pub teleport: bool,
}

/// S1-E-21e - `AI_003_Fighters`' idle counter (`NPC.cs:57711-57826`).
pub fn fighter_idle_counter(
    npc_type: i32,
    ai2: f32,
    ai3: f32,
    vx: f32,
    vy: f32,
    facing: i32,
    x: f32,
    old_x: f32,
    just_hit: bool,
    player_intersects: bool,
) -> FighterIdleCounter {
    // `int num57 = 60;` + the type-120 row (`NPC.cs:57711-57714`).
    let num57 = if npc_type == 120 { 180.0 } else { 60.0 };
    let mut ai3 = ai3;
    // `NPC.cs:57712-57742` — the type-120 `ai[3] == -120f` teleport arm:
    // `velocity *= 0f; ai[3] = 0f;` then the netOffset round trip, the
    // `SoundEngine.PlaySound(SoundID.Item8, position)` play and the two
    // 20-dust-71 bursts (the caller applies those from `teleport`). The
    // counter below runs with the zeroed velocity (`flag7` false, the
    // moving-decrement guard false — the C# order).
    let teleport = npc_type == 120 && ai3 == -120.0;
    let (vx, vy) = if teleport {
        ai3 = 0.0;
        (0.0, 0.0)
    } else {
        (vx, vy)
    };
    // `flag9` (`:57753-57758`): the sigil/sigil-adjacent types 425/471.
    let flag9 = npc_type == 425 || npc_type == 471;
    // `flag10` (`:57759-57795`): the busy-with-action types freeze the
    // counter while `ai[2] > 0`.
    let flag10 = !(matches!(
        npc_type,
        110 | 111
            | 206
            | 214
            | 215
            | 216
            | 291
            | 292
            | 293
            | 350
            | 379
            | 380
            | 381
            | 382
            | 409
            | 411
            | 424
            | 426
            | 466
            | 498
            | 499
            | 500
            | 501
            | 502
            | 503
            | 504
            | 505
            | 506
            | 520
    ) && ai2 > 0.0);
    let mut net_update = false;
    if !flag9 && flag10 {
        // `flag7` (`:57799-57802`): grounded and moving against the facing.
        let flag7 = vy == 0.0 && ((vx > 0.0 && facing < 0) || (vx < 0.0 && facing > 0));
        // `:57803-57810` — the C#'s `|` is non-short-circuiting; both sides
        // are pure reads, so the port's `||` keeps the value.
        if x == old_x || ai3 >= num57 || flag7 {
            ai3 += 1.0;
        } else if vx.abs() > 0.9 && ai3 > 0.0 {
            ai3 -= 1.0;
        }
        if ai3 > num57 * 10.0 {
            ai3 = 0.0;
        }
        if just_hit {
            ai3 = 0.0;
        }
        // `if (ai[3] == (float)num58) netUpdate = true;` (`NPC.cs:57819-57822`)
        // — after the justHit reset, before the player-hitbox reset.
        if ai3 == num57 {
            net_update = true;
        }
        if player_intersects {
            ai3 = 0.0;
        }
    }
    FighterIdleCounter {
        ai3,
        net_update,
        teleport,
    }
}

/// S1-E-21e — `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged`
/// (`NPC.cs:60995-61025`), the moan arms' gate (`:58014`), ported whole:
/// the long `if` condition (`:60997`) — the five live scene terms (eclipse,
/// day, statue, surface, graveyard), the event terms (snow-moon 343/350,
/// goblin invasion 26/27/28/111/471, don't-starve 163/164, pirate invasion
/// 212-216, martian invasion 381/382/383/385/386/389/391/520), the
/// unconditional exclusion list (31/294-296/47/67/77/78-80/630/110/120/
/// 168/181/185/198/199/206/217-220/239/243/254/255/257/258/291-293/379/
/// 380/464/470/424/73/624), the 631 `ai[2]` and 411 `ai[1]` arms — and the
/// switch (`:60999-61022`): the case-listed types (409/415/419/425/427-429/
/// 508/524-527/580/582) and 528/529/530/532 break to `return true`, every
/// other type returns `NPCID.Sets.CritterThatCanTurnOnPlayers[npcID]`
/// (`NPCID.cs:4781`: 645/639/644/642/643/641/640/299/539/538 — false for
/// the zombie 3 and the skeleton 21). A condition failure falls through to
/// `return true` (`:61024`) — the excluded moan types (the mummies 78-80/
/// 630, the face monster 181, 110, 31/77/291-296) are NOT discouraged even
/// on a non-eclipse day above the surface. `npcInstance` is never null at
/// the moan call site, so the null arms fold to the instance reads.
///
/// `is_it_day` is the C# `Main.IsItDay()` (`Main.cs:64539-64546`): false on
/// a remix world regardless of the clock, so the caller must fold the seed
/// check into this argument rather than passing raw `day_time` (B1).
#[allow(clippy::too_many_arguments)]
pub fn fighter_not_discouraged(
    npc_type: i32,
    y: f64,
    world_surface_px: f64,
    eclipse: bool,
    is_it_day: bool,
    spawned_from_statue: bool,
    zone_graveyard: bool,
    snow_moon: bool,
    invasion_type: i32,
    dont_starve: bool,
    ai1: f32,
    ai2: f32,
) -> bool {
    // `:60997` — the whole condition, term for term.
    let cond = !eclipse
        && is_it_day
        && !spawned_from_statue
        && !(y > world_surface_px)
        && !zone_graveyard
        && (!snow_moon || (npc_type != 343 && npc_type != 350))
        && (invasion_type != 1 || !matches!(npc_type, 26 | 27 | 28 | 111 | 471))
        && (!dont_starve || (npc_type != 164 && npc_type != 163))
        && npc_type != 73
        && npc_type != 624
        && (npc_type != 631 || !(ai2 > 0.0))
        && (invasion_type != 3 || !(212..=216).contains(&npc_type))
        && (invasion_type != 4 || !matches!(npc_type, 381 | 382 | 383 | 385 | 386 | 389 | 391 | 520))
        && !matches!(
            npc_type,
            31 | 294
                | 295
                | 296
                | 47
                | 67
                | 77
                | 78
                | 79
                | 80
                | 630
                | 110
                | 120
                | 168
                | 181
                | 185
                | 198
                | 199
                | 206
                | 217
                | 218
                | 219
                | 220
                | 239
                | 243
                | 254
                | 255
                | 257
                | 258
                | 291
                | 292
                | 293
                | 379
                | 380
                | 464
                | 470
                | 424
        )
        && (npc_type != 411 || (!(ai1 >= 180.0) && !(ai1 < 90.0)));
    if cond {
        // `:60999-61022` — the switch: the case-listed types break to the
        // tail's `return true`; the default returns the critter set unless
        // the type is 528/529/530/532 (those break too).
        match npc_type {
            409 | 415 | 419 | 425 | 427 | 428 | 429 | 508 | 524 | 525 | 526 | 527 | 580 | 582 => {}
            _ => {
                if !matches!(npc_type, 528 | 529 | 530 | 532) {
                    // `NPCID.Sets.CritterThatCanTurnOnPlayers` (`NPCID.cs:4781`).
                    return matches!(npc_type, 645 | 639 | 644 | 642 | 643 | 641 | 640 | 299 | 539 | 538);
                }
            }
        }
    }
    // `:61024` — the early-exit path: NOT discouraged.
    true
}

/// S1-E-21e — `AI_003_Fighters`' ambient moan arms (`NPC.cs:58014-58046`):
/// behind `ai[3] < num57 && DespawnEncouragement_AIStyle3_Fighters_
/// NotDiscouraged` (`:58014`) and `shimmerTransparency < 1f` (`:58016`),
/// seven independent `if` arms each roll `Main.rand.Next(N) == 0` on the
/// `UpdateNPCs` stream (`Main.cs:17767`) and play their legacy cue at the
/// NPC's position. The arms are NOT else-chained — the type-162
/// Frankenstein matches both the 1000-roll zombie arm and its own 500-roll
/// `PlaySound(29, …, 6)` arm, so both rolls are consumed in the C#'s order
/// and `play` fires per hit, interleaved with the later arms' rolls. The
/// caller's `play` is [`crate::audio::Audio::play_fighter_moan`] — the
/// legacy case's slot/pitch draws run inside it, AFTER the attenuation
/// gate (the `PlaySound` prologue, `LegacySoundPlayer.cs:360-431`).
///
/// `not_discouraged` is the caller's
/// [`fighter_not_discouraged`] — the full
/// `DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged` port
/// (`NPC.cs:60995-61025`): the `:60997` condition's event/exclusion terms
/// are NOT vacuous for the moan type sets — the mummies 78-80/630, the
/// face monster 181, and 31/77/110/291-296 sit in the unconditional
/// exclusion list and reach `return true` (`:61024`) even on a day above
/// the surface; the non-excluded types (the zombie 3, the skeleton 21)
/// fall to the switch's default `CritterThatCanTurnOnPlayers` arm (false
/// for both), so for them the five live scene terms decide.
pub fn fighter_ambient_moans(
    npc_type: i32,
    idle_counter: f32,
    not_discouraged: bool,
    shimmer_transparency: f32,
    rng: &mut tr_core::UnifiedRandom,
    play: &mut dyn FnMut(u32, i32, &mut tr_core::UnifiedRandom),
) {
    // `:58014` — `num57` is 60 for every type the arms name (the 120 row's
    // 180 cannot reach an arm).
    if !(idle_counter < 60.0 && not_discouraged) {
        return;
    }
    // `:58016` — the shimmer gate wraps ALL seven arms.
    if !(shimmer_transparency < 1.0) {
        return;
    }
    // `:58018-58021` — the zombie/skeleton family's 1000-roll, case 14.
    if matches!(
        npc_type,
        3 | 691
            | 591
            | 590
            | 331
            | 332
            | 21
            | 31
            | 294
            | 295
            | 296
            | 77
            | 110
            | 132
            | 167
            | 161
            | 162
            | 186
            | 187
            | 188
            | 189
            | 197
            | 200
            | 201
            | 202
            | 203
            | 223
            | 291
            | 292
            | 293
            | 320
            | 321
            | 319
            | 481
            | 632
            | 635
    ) || (449..=452).contains(&npc_type)
    {
        if rng.next_max(1000) == 0 {
            play(14, 1, rng);
        }
    }
    // `:58022-58025` — the 489/586 pair's 800-roll, case 14 with the type
    // as the Style (the `Next(21, 24)` slot arm).
    if (npc_type == 489 || npc_type == 586) && rng.next_max(800) == 0 {
        play(14, npc_type, rng);
    }
    // `:58026-58029` — the mummy family's 500-roll, case 26.
    if matches!(npc_type, 78 | 79 | 80 | 630) && rng.next_max(500) == 0 {
        play(26, 1, rng);
    }
    // `:58030-58033` — the vampire's 500-roll, case 29 style 7.
    if npc_type == 159 && rng.next_max(500) == 0 {
        play(29, 7, rng);
    }
    // `:58034-58037` — Frankenstein's own 500-roll, case 29 style 6.
    if npc_type == 162 && rng.next_max(500) == 0 {
        play(29, 6, rng);
    }
    // `:58038-58041` — the face monster's 500-roll, case 29 style 8.
    if npc_type == 181 && rng.next_max(500) == 0 {
        play(29, 8, rng);
    }
    // `:58042-58045` — the armored-bones 269-280 range's 1000-roll, case 14.
    if (269..=280).contains(&npc_type) && rng.next_max(1000) == 0 {
        play(14, 1, rng);
    }
}

/// W4-f2 — `NPC.IdleSounds` (`NPC.cs:91339-91472`), called from
/// `UpdateNPC` at `:91656` immediately BEFORE `AI()`: ONE else-if chain
/// of per-type `Main.rand.Next(N) == 0` gates, each playing legacy case
/// 29 (the Style-is-the-slot zombie bank, `LegacySoundPlayer.cs:
/// 1008-1050` — the full per-style switch S1-E-21e ported "for the later
/// waves' callers"; every style this chain names sits in the 24-87
/// ×0.5 band). The chain is ELSE-IF — a type matches at most one arm,
/// and the FIRST matching arm's gate roll is the only one consumed
/// (a failed gate draws once and falls out; the later arms' rolls never
/// run for that type). The `shimmerTransparency > 0` head gate
/// (`:91341`) wraps the whole chain; arm 6 carries the `base.wet` term
/// (`:91363`) INSIDE its condition, so a dry 63/64/103 falls through to
/// the later arms' type tests (none match those types — the chain ends
/// draw-free for them).
///
/// The caller's `play` is [`crate::audio::Audio::play_fighter_moan`]
/// with legacy id 29 — the attenuation gate runs FIRST inside it, then
/// the case-29 playing guard, then the one `Next(-10, 11)` pitch draw,
/// all on the `UpdateNPCs` stream (`Main.cs:17767`). The style-roll
/// arms (`Next(24, 26)` etc.) draw AFTER the gate roll passed and
/// BEFORE the play's own guard/pitch (the C#'s argument evaluation
/// order, `:91345`).
pub fn idle_sounds(
    npc_type: i32,
    wet: bool,
    shimmer_transparency: f32,
    rng: &mut tr_core::UnifiedRandom,
    play: &mut dyn FnMut(u32, i32, &mut tr_core::UnifiedRandom),
) {
    // `:91341` — the shimmered state silences the whole chain.
    if shimmer_transparency > 0.0 {
        return;
    }
    // `:91343-91346` — the Hungry pair's 900-roll, styles Next(24, 26).
    if (npc_type == 239 || npc_type == 240) && rng.next_max(900) == 0 {
        let style = rng.next_range(24, 26);
        play(29, style, rng);
    }
    // `:91347-91350` — the 62/156 pair's 700-roll, Next(26, 30).
    else if (npc_type == 62 || npc_type == 156) && rng.next_max(700) == 0 {
        let style = rng.next_range(26, 30);
        play(29, style, rng);
    }
    // `:91351-91354` — type 177's 600-roll, Next(30, 32).
    else if npc_type == 177 && rng.next_max(600) == 0 {
        let style = rng.next_range(30, 32);
        play(29, style, rng);
    }
    // `:91355-91358` — type 226's 800-roll, pinned style 32.
    else if npc_type == 226 && rng.next_max(800) == 0 {
        play(29, 32, rng);
    }
    // `:91359-91362` — type 153's 1000-roll, pinned style 33.
    else if npc_type == 153 && rng.next_max(1000) == 0 {
        play(29, 33, rng);
    }
    // `:91363-91366` — the wet 63/64/103 trio's 1000-roll, Next(34, 36).
    // The `base.wet` term is INSIDE the condition: a dry trio member
    // falls through (no later arm names those types — zero further draws).
    else if wet && (npc_type == 63 || npc_type == 64 || npc_type == 103)
        && rng.next_max(1000) == 0
    {
        let style = rng.next_range(34, 36);
        play(29, style, rng);
    }
    // `:91367-91370` — the 198/199 pair's 1000-roll, Next(36, 38).
    else if (npc_type == 198 || npc_type == 199) && rng.next_max(1000) == 0 {
        let style = rng.next_range(36, 38);
        play(29, style, rng);
    }
    // `:91371-91374` — the 170/180/171 trio's 600-roll, Next(38, 41).
    else if (npc_type == 170 || npc_type == 180 || npc_type == 171)
        && rng.next_max(600) == 0
    {
        let style = rng.next_range(38, 41);
        play(29, style, rng);
    }
    // `:91375-91378` — the Angry Nimbus's 700-roll, Next(41, 44).
    else if npc_type == 250 && rng.next_max(700) == 0 {
        let style = rng.next_range(41, 44);
        play(29, style, rng);
    }
    // `:91379-91382` — type 580's 800-roll, pinned style 44.
    else if npc_type == 580 && rng.next_max(800) == 0 {
        play(29, 44, rng);
    }
    // `:91383-91386` — type 582's 800-roll, pinned style 44.
    else if npc_type == 582 && rng.next_max(800) == 0 {
        play(29, 44, rng);
    }
    // `:91387-91390` — type 581's 800-roll, Next(44, 47).
    else if npc_type == 581 && rng.next_max(800) == 0 {
        let style = rng.next_range(44, 47);
        play(29, style, rng);
    }
    // `:91391-91394` — type 508's 800-roll, pinned style 44.
    else if npc_type == 508 && rng.next_max(800) == 0 {
        play(29, 44, rng);
    }
    // `:91395-91398` — type 509's 800-roll, Next(44, 47).
    else if npc_type == 509 && rng.next_max(800) == 0 {
        let style = rng.next_range(44, 47);
        play(29, style, rng);
    }
    // `:91399-91402` — type 494's 600-roll, pinned style 47.
    else if npc_type == 494 && rng.next_max(600) == 0 {
        play(29, 47, rng);
    }
    // `:91403-91406` — the Deadly Sphere's 700-roll, Next(48, 50).
    else if npc_type == 467 && rng.next_max(700) == 0 {
        let style = rng.next_range(48, 50);
        play(29, style, rng);
    }
    // `:91407-91410` — type 468's 700-roll, Next(50, 53).
    else if npc_type == 468 && rng.next_max(700) == 0 {
        let style = rng.next_range(50, 53);
        play(29, style, rng);
    }
    // `:91411-91414` — the Dungeon Spirit's 400-roll, Next(53, 55).
    else if npc_type == 288 && rng.next_max(400) == 0 {
        let style = rng.next_range(53, 55);
        play(29, style, rng);
    }
    // `:91415-91418` — the 524-527 quartet's 700-roll, Next(55, 57).
    else if (npc_type == 524 || npc_type == 525 || npc_type == 526 || npc_type == 527)
        && rng.next_max(700) == 0
    {
        let style = rng.next_range(55, 57);
        play(29, style, rng);
    }
    // `:91419-91422` — the 496/497 pair's 600-roll, Next(57, 59).
    else if (npc_type == 496 || npc_type == 497) && rng.next_max(600) == 0 {
        let style = rng.next_range(57, 59);
        play(29, style, rng);
    }
    // `:91423-91426` — type 389's 800-roll, Next(59, 61).
    else if npc_type == 389 && rng.next_max(800) == 0 {
        let style = rng.next_range(59, 61);
        play(29, style, rng);
    }
    // `:91427-91430` — the Goblin Summoner's 600-roll, Next(61, 63).
    else if npc_type == 471 && rng.next_max(600) == 0 {
        let style = rng.next_range(61, 63);
        play(29, style, rng);
    }
    // `:91431-91434` — type 482's 600-roll, Next(63, 66).
    else if npc_type == 482 && rng.next_max(600) == 0 {
        let style = rng.next_range(63, 66);
        play(29, style, rng);
    }
    // `:91435-91438` — the Martian Drone's 700-roll, Next(66, 69).
    else if npc_type == 388 && rng.next_max(700) == 0 {
        let style = rng.next_range(66, 69);
        play(29, style, rng);
    }
    // `:91439-91442` — the Martian Walker's 800-roll, Next(69, 73).
    else if npc_type == 520 && rng.next_max(800) == 0 {
        let style = rng.next_range(69, 73);
        play(29, style, rng);
    }
    // `:91443-91446` — Mothron's 600-roll, pinned style 73.
    else if npc_type == 477 && rng.next_max(600) == 0 {
        play(29, 73, rng);
    }
    // `:91447-91450` — type 258's 700-roll, Next(74, 78).
    else if npc_type == 258 && rng.next_max(700) == 0 {
        let style = rng.next_range(74, 78);
        play(29, style, rng);
    }
    // `:91451-91454` — type 252's 700-roll, pinned style 78.
    else if npc_type == 252 && rng.next_max(700) == 0 {
        play(29, 78, rng);
    }
    // `:91455-91458` — type 469's 700-roll, Next(79, 81).
    else if npc_type == 469 && rng.next_max(700) == 0 {
        let style = rng.next_range(79, 81);
        play(29, style, rng);
    }
    // `:91459-91462` — the 253/82 pair's 700-roll, Next(81, 84).
    else if (npc_type == 253 || npc_type == 82) && rng.next_max(700) == 0 {
        let style = rng.next_range(81, 84);
        play(29, style, rng);
    }
    // `:91463-91466` — the 498-506 range's 600-roll, Next(84, 86).
    else if (498..=506).contains(&npc_type) && rng.next_max(600) == 0 {
        let style = rng.next_range(84, 86);
        play(29, style, rng);
    }
    // `:91467-91470` — the Scutlix's 700-roll, Next(86, 87) (a one-slot
    // range — the draw still happens, `UnifiedRandom.cs:126-130`).
    else if npc_type == 391 && rng.next_max(700) == 0 {
        let style = rng.next_range(86, 87);
        play(29, style, rng);
    }
}

/// W4-f2 — the `Collision_WaterCollision` splash state
/// (`NPC.cs:94335-94558`), the `Entity` wet flags the pass reads/writes.
/// Kept as a plain snapshot so the pass stays a pure fn of its inputs
/// (the `idle_sounds` shape); the sim copies the `Npc` fields in and the
/// mutated state back out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterWetState {
    /// `Entity.wet` — the previous tick's liquid-overlap flag. The sim
    /// snapshots `Npc::wet_prev` here (NOT `Npc::wet` — the bat/swimmer
    /// wrappers overwrite that pre-AI with the `is_wet` stand-in; the
    /// edge keys on the pass latch, e9b's point — research/94 §9).
    pub wet: bool,
    /// `Entity.wetCount` — the 10-tick splash cooldown.
    pub wet_count: i32,
    /// `Entity.lavaWet`/`honeyWet`/`shimmerWet` — the per-liquid latches.
    pub lava_wet: bool,
    pub honey_wet: bool,
    pub shimmer_wet: bool,
    /// `Entity.velocity.X` — the exit edge halves it (`NPC.cs:94462`,
    /// BEFORE the wet clear + the splash arms). e9b's wiring write,
    /// adopted into the pure pass (research/94 §9): the sim snapshots
    /// `Npc::vx` in and copies it back out; only the exit edge writes.
    pub vx: f32,
}

/// W4-f2 — `NPC.Collision_WaterCollision`'s splash-cue half
/// (`NPC.cs:94335-94558`, called from `UpdateCollision` `:93809` AFTER
/// `AI()`): the entry/exit edges arm the `wetCount` 10-tick cooldown and
/// play legacy case 19 (`LegacySoundPlayer.cs:871-910` — the
/// `splash_case19` styles-4/5 arms S1-E-21f ported for THIS wave).
///
/// The never-wet head gate (`:94338`) zeroes `wetCount` and forces
/// `lava = false` for its kinds/styles; aiStyle 116 pins `wetCount` to
/// 10 every tick (`:94360-94363`). The entry edge (`flag && !wet &&
/// wetCount == 0`, `:94368`) plays shimmer 4 / honey 1 / water 0 / lava
/// 1; the exit edge (`!flag && wet && wetCount == 0`, `:94468`) plays
/// shimmer 5 / honey 1 / water 0 / lava 1 — the exit arms read the OLD
/// per-liquid latches. The per-liquid kind/noGravity exclusion gates
/// ride each arm; BOTH exit gates drop the `type != 147` term their
/// entry twins carry — the exit-lava gate (`:94550` vs `:94452`) and the
/// exit-WATER gate (`:94533` vs `:94435`, the reconcile finding,
/// research/94 §6) — the C# quirks kept verbatim.
///
/// RNG: [`water_collision_sounds`] is the sound-only wrapper — it draws
/// NOTHING itself, and the case-19 pitch draw rides the caller's `play`
/// closure (`Audio::play_splash_sound`, wired to the `npcs_rng`
/// `UpdateNPCs` stream at `world_sim/npcs.rs:9620-9622`), which runs the
/// attenuation gate FIRST (`audio.rs:3646` `return None` on
/// `play_sound(19, …).is_none()`), then the playing guard (`splash_case19`
/// returns `None` before any draw, `sound.rs:552-555`), then the pitch draw
/// (`sound.rs:564/567`). That is exactly the C# gate-then-draw order
/// (`LegacySoundPlayer.cs:411-436`, then `:872-874`, then `:884/888`) with
/// NO extra draw on an out-of-range/muted or playing-slot refusal.
///
/// [`water_collision_sounds_with_effects`] is the full C# body
/// (`NPC.cs:94364-94555`): it adds the two pieces this sound-only wrapper
/// omits — the `TryRemovingWaterPerishableEffects(lavaWet)` strip
/// (`:94364-94367`, helper `:94560-94584`) and the `Dust.NewDust` bursts
/// BEFORE each `PlaySound` (30 shimmer 308 + one `Main.rand.Next(6)` colour
/// per particle `:94379-94401`/`:94477-94499`, 10 honey 152
/// `:94410-94418`, 30 water `Dust.dustWater()` `:94426-94434`, 10 lava 35
/// `:94443-94451`; exit mirrors `:94508-94549`). The dust draws ride the
/// caller's `UpdateNPCs` stream in the C# per-particle order; the `play`
/// callback receives that same stream for the case-19 pitch draw. The
/// production caller is the `world_sim/npcs.rs` water collision block
/// (`WaterCollisionEnv` + the `npcs_rng` play closure, wired there at the
/// `UpdateCollision` position); [`water_collision_sounds`] remains the
/// cue-only wrapper driven by the unit tests. The
/// exit velocity.X halving (`:94462`) rides [`WaterWetState::vx`] (the
/// e9b union, research/94 §9); the type-620 exit jump (`:94464-94467`) is
/// [`water_exit_jump`], applied by the sim caller at the exit edge (the
/// 620 kind is ported; its aiStyle-107 target machine is not).
///
/// `wet_now`/`honey_now`/`shimmer_now` are THIS tick's
/// `Collision.WetCollision` results (`npc_ai_slime::wet_collision`);
/// `lava` is the `Collision_LavaCollision` result with the type-441
/// refusal (`:94601-94604`) already applied by the caller.
/// `Collision_WaterCollision`'s never-wet head gate (`NPC.cs:94338-94343`):
/// the kind/style `ai[0]` list that refuses every wet latch (its own dust
/// body included). Shared by the emitter and the pre-AI wet stamp
/// (a05-S05-108-3), so the two cannot disagree.
pub fn never_wet(npc_type: i32, ai_style: i32, ai0: f32) -> bool {
    (npc_type == 690 && ai0 == 0.0)
        || npc_type == 72
        || ai_style == 21
        || ai_style == 67
        || npc_type == 376
        || npc_type == 579
        || npc_type == 541
        || (ai_style == 7 && ai0 == 25.0)
}

pub fn water_collision_sounds(
    npc_type: i32,
    ai_style: i32,
    ai0: f32,
    no_gravity: bool,
    state: &mut WaterWetState,
    wet_now: bool,
    honey_now: bool,
    shimmer_now: bool,
    lava: bool,
    play: &mut dyn FnMut(i32),
) {
    let mut sink = SoundOnlySink { play };
    water_collision_core(
        npc_type, ai_style, ai0, no_gravity, state, wet_now, honey_now, shimmer_now, lava,
        &mut sink,
    );
}

/// `NPC.TryRemovingWaterPerishableEffects` (`NPC.cs:94560-94584`), called
/// from `Collision_WaterCollision` for every colliding NPC
/// (`if (flag) TryRemovingWaterPerishableEffects(lavaWet);`, `:94364-94367`).
/// Removes the two fire debuffs (24 On Fire / 323 Hellfire) when the NPC is
/// not in lava and 120 Stinky regardless of lava, on both sides of the
/// `Main.netMode != 1` gate. The per-slot `DelBuff` loop mirrors the C#
/// shift-left scan; a removal latches `expired_send` (the port's host `54`
/// drain, the `del_buff_loud` contract).
pub fn try_removing_water_perishable_effects(
    buffs: &mut crate::npc_buffs::NpcBuffs,
    is_in_lava: bool,
    net_mode: i32,
) {
    if net_mode == 1 {
        return;
    }
    if !is_in_lava {
        for i in 0..buffs.buff_type.len() {
            let t = buffs.buff_type[i];
            if buffs.buff_time[i] > 0 && (t == 24 || t == 323) {
                buffs.del_buff(i);
                buffs.expired_send = true;
            }
        }
    }
    for j in 0..buffs.buff_type.len() {
        if buffs.buff_time[j] > 0 && buffs.buff_type[j] == 120 {
            buffs.del_buff(j);
            buffs.expired_send = true;
        }
    }
}

/// The NPC-side environment the full C# `Collision_WaterCollision` body
/// reads beyond the [`WaterWetState`] snapshot: the `Dust.NewDust` lane
/// (`Main.dust` + the spawn ctx + the tile grid), the `UpdateNPCs` stream
/// the dust and the case-19 pitch roll share, `Main.waterStyle`
/// (`Dust.dustWater()`), the body box and position used by the burst
/// anchors, and the NPC buffs + `Main.netMode` for the water-perishable
/// strip.
pub struct WaterCollisionEnv<'a> {
    pub dust: &'a mut tr_core::particles::DustPool,
    pub ctx: &'a tr_core::particles::SpawnCtx,
    pub world: &'a tr_core::World,
    pub rng: &'a mut tr_core::UnifiedRandom,
    pub water_style: i32,
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    pub buffs: &'a mut crate::npc_buffs::NpcBuffs,
    pub net_mode: i32,
}

impl WaterCollisionEnv<'_> {
    /// One `Dust.NewDust(new Vector2(position.X - 6f, position.Y +
    /// (float)(height / 2) - 8f), width + 12, 24, type)` (`NPC.cs:94381`
    /// etc) on the caller's stream. The pool's own guards/cull/bands and
    /// the `Dust.cs:153-252` default block + tweak chain run inside
    /// [`tr_core::particles::DustPool::new_dust`].
    fn spawn_dust(&mut self, dust_type: i32) -> usize {
        use tr_core::particles::Color;
        let anchor = glam::Vec2::new(
            self.x - 6.0,
            self.y + (self.height / 2) as f32 - 8.0,
        );
        let rng = &mut *self.rng;
        self.dust.new_dust(
            rng,
            self.ctx,
            self.world,
            anchor,
            self.width + 12,
            24,
            dust_type,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        )
    }

    /// One shimmer burst particle (`NPC.cs:94379-94401` / `:94477-94499`):
    /// type 308, `velocity.Y -= 4`, `velocity.X *= 2.5`, `scale = 0.8`,
    /// `noGravity`, then the `Main.rand.Next(6)` colour pick.
    fn shimmer_particle(&mut self) {
        let i = self.spawn_dust(308);
        {
            let d = self.dust.slot_mut(i);
            d.velocity.y -= 4.0;
            d.velocity.x *= 2.5;
            d.scale = 0.8;
            d.no_gravity = true;
        }
        let roll = self.rng.next_max(6);
        let color = match roll {
            0 => tr_core::particles::Color::new(255, 255, 210, 255),
            1 => tr_core::particles::Color::new(190, 245, 255, 255),
            2 => tr_core::particles::Color::new(255, 150, 255, 255),
            _ => tr_core::particles::Color::new(190, 175, 255, 255),
        };
        self.dust.slot_mut(i).color = color;
    }

    /// One honey burst particle (`NPC.cs:94410-94418` / `:94508-94516`):
    /// type 152, `velocity.Y--`, `velocity.X *= 2.5`, `scale = 1.3`,
    /// `alpha = 100`, `noGravity`.
    fn honey_particle(&mut self) {
        let i = self.spawn_dust(152);
        let d = self.dust.slot_mut(i);
        d.velocity.y -= 1.0;
        d.velocity.x *= 2.5;
        d.scale = 1.3;
        d.alpha = 100;
        d.no_gravity = true;
    }

    /// One water burst particle (`NPC.cs:94426-94434` / `:94524-94532`):
    /// type `Dust.dustWater()`, `velocity.Y -= 4`, `velocity.X *= 2.5`,
    /// `scale *= 0.8`, `alpha = 100`, `noGravity`.
    fn water_particle(&mut self) {
        let dust_type = tr_core::particles::dust_water(self.water_style);
        let i = self.spawn_dust(dust_type);
        let d = self.dust.slot_mut(i);
        d.velocity.y -= 4.0;
        d.velocity.x *= 2.5;
        d.scale *= 0.8;
        d.alpha = 100;
        d.no_gravity = true;
    }

    /// One lava burst particle (`NPC.cs:94443-94451` / `:94541-94549`):
    /// type 35, `velocity.Y -= 1.5`, `velocity.X *= 2.5`, `scale = 1.3`,
    /// `alpha = 100`, `noGravity`.
    fn lava_particle(&mut self) {
        let i = self.spawn_dust(35);
        let d = self.dust.slot_mut(i);
        d.velocity.y -= 1.5;
        d.velocity.x *= 2.5;
        d.scale = 1.3;
        d.alpha = 100;
        d.no_gravity = true;
    }
}

/// The per-arm effects of `Collision_WaterCollision`'s wet edges in C#
/// statement order: the dust-burst bodies interleaved with the shimmer
/// colour picks, the water-perishable strip, and the case-19 play.
trait WaterCollisionSink {
    fn shimmer_dust(&mut self);
    fn honey_dust(&mut self);
    fn water_dust(&mut self);
    fn lava_dust(&mut self);
    fn remove_perishable(&mut self, is_in_lava: bool);
    fn add_shimmer_buff(&mut self);
    fn play(&mut self, style: i32);
}

/// The sound-only sink of the legacy [`water_collision_sounds`] wrapper.
struct SoundOnlySink<'a> {
    play: &'a mut dyn FnMut(i32),
}

impl WaterCollisionSink for SoundOnlySink<'_> {
    fn shimmer_dust(&mut self) {}
    fn honey_dust(&mut self) {}
    fn water_dust(&mut self) {}
    fn lava_dust(&mut self) {}
    fn remove_perishable(&mut self, _is_in_lava: bool) {}
    fn add_shimmer_buff(&mut self) {}
    fn play(&mut self, style: i32) {
        (self.play)(style);
    }
}

struct EnvSink<'a, 'b> {
    env: &'a mut WaterCollisionEnv<'b>,
    play: &'a mut dyn FnMut(i32, &mut tr_core::UnifiedRandom),
}

impl WaterCollisionSink for EnvSink<'_, '_> {
    fn shimmer_dust(&mut self) {
        self.env.shimmer_particle();
    }
    fn honey_dust(&mut self) {
        self.env.honey_particle();
    }
    fn water_dust(&mut self) {
        self.env.water_particle();
    }
    fn lava_dust(&mut self) {
        self.env.lava_particle();
    }
    fn remove_perishable(&mut self, is_in_lava: bool) {
        let net_mode = self.env.net_mode;
        let buffs = &mut *self.env.buffs;
        try_removing_water_perishable_effects(buffs, is_in_lava, net_mode);
    }
    fn add_shimmer_buff(&mut self) {
        // `:94351-94357`: `if (Main.netMode != 1) TryAddingRepeatedBuff(353, 100);`
        if self.env.net_mode != 1 {
            self.env.buffs.try_adding_repeated_buff(353, 100, 10);
        }
    }
    fn play(&mut self, style: i32) {
        let rng: &mut tr_core::UnifiedRandom = &mut *self.env.rng;
        (self.play)(style, rng);
    }
}

/// The full `NPC.Collision_WaterCollision` body (`NPC.cs:94335-94558`):
/// the [`water_collision_sounds`] wet-edge decision plus the
/// water-perishable buff strip (`:94364-94367`) and the per-liquid dust
/// bursts BEFORE each `PlaySound` (`:94379-94404` etc). All draws ride the
/// caller's `UpdateNPCs` stream (`env.rng` and the same stream handed to
/// `play` for the case-19 pitch draw). `env.width`/`env.height` are the
/// integer body box the burst anchors use (`(float)(height / 2)`).
#[allow(clippy::too_many_arguments)]
pub fn water_collision_sounds_with_effects(
    npc_type: i32,
    ai_style: i32,
    ai0: f32,
    no_gravity: bool,
    state: &mut WaterWetState,
    wet_now: bool,
    honey_now: bool,
    shimmer_now: bool,
    lava: bool,
    env: &mut WaterCollisionEnv<'_>,
    play: &mut dyn FnMut(i32, &mut tr_core::UnifiedRandom),
) {
    let mut sink = EnvSink { env, play };
    water_collision_core(
        npc_type, ai_style, ai0, no_gravity, state, wet_now, honey_now, shimmer_now, lava,
        &mut sink,
    );
}

#[allow(clippy::too_many_arguments)]
fn water_collision_core(
    npc_type: i32,
    ai_style: i32,
    ai0: f32,
    no_gravity: bool,
    state: &mut WaterWetState,
    wet_now: bool,
    honey_now: bool,
    shimmer_now: bool,
    lava: bool,
    sink: &mut dyn WaterCollisionSink,
) {
    // `:94338-94343` - the never-wet head gate.
    let never_wet = never_wet(npc_type, ai_style, ai0);
    let mut lava = lava;
    let flag;
    if never_wet {
        flag = false;
        state.wet_count = 0;
        lava = false;
    } else {
        // `:94346-94359` — WetCollision + the honey/shimmer latches.
        flag = wet_now;
        if honey_now {
            state.honey_wet = true;
        }
        if shimmer_now {
            state.shimmer_wet = true;
            // `:94351-94357` — `if (Main.netMode != 1) TryAddingRepeatedBuff(353, 100);`
            sink.add_shimmer_buff();
        }
    }
    // `:94360-94363` — aiStyle 116 pins the cooldown.
    if ai_style == 116 {
        state.wet_count = 10;
    }
    // The shared water/shimmer exclusion gate (`:94402`/`:94435`/
    // `:94500`/`:94533`): the long kind/style list OR the type-615
    // override. The honey/lava gates use the shorter list (no 376/579/
    // 362/364/361/445/68 terms).
    let water_gate = (npc_type != 376
        && npc_type != 579
        && ai_style != 1
        && npc_type != 1
        && npc_type != 16
        && npc_type != 147
        && npc_type != 59
        && npc_type != 300
        && ai_style != 39
        && ai_style != 68
        && npc_type != 362
        && npc_type != 364
        && npc_type != 361
        && npc_type != 445
        && !no_gravity)
        || npc_type == 615;
    let honey_gate = ai_style != 1
        && npc_type != 1
        && npc_type != 16
        && npc_type != 147
        && npc_type != 59
        && npc_type != 300
        && ai_style != 39
        && !no_gravity;
    // W4-f2 reconcile (research/94 §6) — the exit-WATER gate (`:94533`)
    // DROPS the `type != 147` term its entry twin (`:94435`) carries —
    // the SECOND 147-quirk (both e9 and the original f2 pass reused the
    // entry gate here). Latent in practice (147 IceSlime is aiStyle 1,
    // excluded everywhere) but kept verbatim like the lava twin.
    let water_exit_gate = (npc_type != 376
        && npc_type != 579
        && ai_style != 1
        && npc_type != 1
        && npc_type != 16
        && npc_type != 59
        && npc_type != 300
        && ai_style != 39
        && ai_style != 68
        && npc_type != 362
        && npc_type != 364
        && npc_type != 361
        && npc_type != 445
        && !no_gravity)
        || npc_type == 615;
    // The entry-lava gate (`:94452`) carries `type != 147`; the exit-lava
    // gate (`:94550`) drops it — two distinct gates, kept verbatim.
    let lava_entry_gate = ai_style != 1
        && npc_type != 1
        && npc_type != 16
        && npc_type != 147
        && npc_type != 59
        && npc_type != 300
        && ai_style != 39
        && !no_gravity;
    let lava_exit_gate = ai_style != 1
        && npc_type != 1
        && npc_type != 16
        && npc_type != 59
        && npc_type != 300
        && ai_style != 39
        && !no_gravity;
    // `:94364-94367` — `if (flag) TryRemovingWaterPerishableEffects(lavaWet);`.
    if flag {
        sink.remove_perishable(state.lava_wet);
    }
    if flag {
        // `:94368-94458` — the entry edge.
        if !state.wet && state.wet_count == 0 {
            state.wet_count = 10;
            if !lava {
                if state.shimmer_wet {
                    if npc_type != 617 && npc_type != 616 && npc_type != 625 {
                        for _ in 0..30 {
                            sink.shimmer_dust(); // `:94379-94401`
                        }
                        if water_gate {
                            sink.play(4); // `:94404`
                        }
                    }
                } else if state.honey_wet {
                    for _ in 0..10 {
                        sink.honey_dust(); // `:94410-94418`
                    }
                    if honey_gate {
                        sink.play(1); // `:94421` — the default Style 1
                    }
                } else if npc_type != 617 && npc_type != 616 && npc_type != 625 {
                    for _ in 0..30 {
                        sink.water_dust(); // `:94426-94434`
                    }
                    if water_gate {
                        sink.play(0); // `:94437`
                    }
                }
            } else {
                for _ in 0..10 {
                    sink.lava_dust(); // `:94443-94451`
                }
                if lava_entry_gate {
                    sink.play(1); // `:94454` — the lava arm, default Style 1
                }
            }
        }
        state.wet = true; // `:94458`
    } else if state.wet {
        // `:94460-94555` — the exit edge. The velocity halving
        // (`:94462`) runs FIRST, before the wet clear + the arms (e9b's
        // wiring write, adopted into the pass — research/94 §9); the
        // type-620 jump (`:94464-94467`) is staged as [`water_exit_jump`]
        // (the 620 kind is unported — research/94 §8a).
        state.vx *= 0.5; // `:94462`
        state.wet = false; // `:94463`
        if state.wet_count == 0 {
            state.wet_count = 10;
            if !state.lava_wet {
                if state.shimmer_wet {
                    if npc_type != 617 && npc_type != 616 && npc_type != 625 {
                        for _ in 0..30 {
                            sink.shimmer_dust(); // `:94477-94499`
                        }
                        if water_gate {
                            sink.play(5); // `:94502`
                        }
                    }
                } else if state.honey_wet {
                    for _ in 0..10 {
                        sink.honey_dust(); // `:94508-94516`
                    }
                    if honey_gate {
                        sink.play(1); // `:94519`
                    }
                } else if npc_type != 617 && npc_type != 616 && npc_type != 625 {
                    for _ in 0..30 {
                        sink.water_dust(); // `:94524-94532`
                    }
                    if water_exit_gate {
                        sink.play(0); // `:94535` — the gate at `:94533` drops 147
                    }
                }
            } else {
                for _ in 0..10 {
                    sink.lava_dust(); // `:94541-94549`
                }
                if lava_exit_gate {
                    sink.play(1); // `:94552`
                }
            }
        }
    }
}

/// W4-f2 doc-sweep (research/94 §8a) — the type-620 water-exit jump
/// (`NPC.cs:94464-94467`, inside `Collision_WaterCollision`'s exit edge
/// AFTER the velocity.X halving + wet clear, BEFORE the wetCount check):
/// `if (type == 620 && GetTargetData().Center.Y < base.Center.Y)
/// velocity.Y -= 8f` — the GoblinShark leaps when its target sits ABOVE
/// it. Census: type 620 ONLY (`NPCID.GoblinShark`, `NPCID.cs:12311`;
/// SetDefaults `NPC.cs:16993-17011`, the aiStyle-107 improved walker).
/// Returns the velocity.Y delta (−8 or 0); the sim caller adds it at the
/// exit edge. The 620 kind is ported, but its `AI_107_ImprovedWalkers`
/// target machine is not — the caller supplies `GetTargetData().Center.Y`
/// through the same slot mapping (the default-invalid centre is (0,0),
/// `NPCAimedTarget.cs:20-22`). The strict `<` is verbatim — equal centres
/// do NOT jump. RNG-free.
pub fn water_exit_jump(npc_type: i32, target_center_y: f32, center_y: f32) -> f32 {
    if npc_type == 620 && target_center_y < center_y {
        -8.0 // `:94466`
    } else {
        0.0
    }
}

/// W4-f2 — `UpdateCollision`'s post-water-collision tail
/// (`NPC.cs:93810-93819`): the dry clear of the three per-liquid latches
/// and the `wetCount` decrement. Runs AFTER [`water_collision_sounds`]
/// (the C#'s order — the exit arms read the OLD latches before the
/// clear). The sim calls it once per NPC at the collision position.
pub fn water_collision_tail(state: &mut WaterWetState) {
    // `:93810-93815` — `if (!base.wet)` clears the latches.
    if !state.wet {
        state.lava_wet = false;
        state.honey_wet = false;
        state.shimmer_wet = false;
    }
    // `:93816-93819` — the cooldown ticks down.
    if state.wet_count > 0 {
        state.wet_count -= 1;
    }
}

/// `Main.cs:60374-60396`'s thunder strike tick (the `currentDayRateIteration
/// == 0` arm of `UpdateWeather`): decrements `thunder_delay` and, on the tick
/// it reaches 0, returns the cue position — or `None` when the focus/skip gate
/// (`Main.cs:60393`) blocks it. The flash math stays in `rain.rs`. This is
/// the single implementation of the flip/position/gate step: the production
/// lightning path `rain::Rain::thunder_step_gated` delegates its strike
/// step here (the once-duplicate inline copy was folded into this call).
pub fn thunder_strike(
    thunder_delay: &mut i32,
    thunder_distance: i32,
    scene_center: (f32, f32),
    world_surface_px: f32,
    weather: &crate::rain::ThunderInputs,
    roll: &mut dyn FnMut(u32) -> u32,
) -> Option<(f32, f32)> {
    if *thunder_delay <= 0 {
        return None;
    }
    *thunder_delay -= 1;
    if *thunder_delay != 0 {
        return None;
    }
    let flip_left = roll(2) == 0;
    let (x, y) = thunder_strike_position(
        scene_center,
        thunder_distance as f32,
        flip_left,
        world_surface_px,
    );
    // The gate is `updateBackgroundThunder && !thunderSkipSound`
    // (`Main.cs:60375`/`:60393`); `weather.update_background_thunder` is the
    // caller's `FocusHelper.UpdateBackgroundThunder` mirror (`rain.rs:198`,
    // wired at `rain.rs:847-849`).
    if !thunder_plays_when_focused(
        weather.update_background_thunder,
        weather.thunder_skip_sound,
    ) {
        return None;
    }
    Some((x, y))
}

/// One `Main.Ambience` liquid-loop decision (`Main.cs:13739-13782` +
/// `LegacySoundPlayer.PlaySound`'s `:360-435` head + cases 34/35
/// `:1256-1319`). The caller runs it every ¼ s (`Main.ambientCounter`'s
/// 15-tick gate, `Main.cs:13741-13746`) and feeds the result to
/// `Audio::set_liquid_loop`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidLoopUpdate {
    /// The `SoundInstanceLiquid[n]` slot: true while the loop plays.
    pub playing: bool,
    /// The C# `(int)` truncations of the `PlaySound(34/35, x, y, strength)`
    /// play call (`Main.cs:13750`/`:13773`) — -1 keeps the 2D arm. On the
    /// stop arm (`triple.0 <= 0.0`) these are the C# stop-call args
    /// `(int)Camera.Center.X/Y` and strength 0 (`Main.cs:13757`/`:13779`).
    pub x: i32,
    pub y: i32,
    pub strength: i32,
    /// The instance's new Volume/Pan — `None` when the C# leaves the block
    /// untouched (an out-of-range position: `flag` stays false at
    /// `LegacySoundPlayer.cs:392-397`, so the `if (flag)` at `:415` never
    /// runs and the live loop keeps its last volume) or stops the slot.
    pub volume_pan: Option<(f32, f32)>,
    /// The case-34 re-volume arm's `Pitch = -0.2f` (`:1277`); case 35 sets
    /// `-0f` (`:1309`) — the fresh-create arms set no pitch at all.
    pub pitch: Option<f32>,
}

/// The waterfall/lavafall loop update of `Main.Ambience`.
///
/// `channel` is 0 (case 34, the `ambientWaterfall*` triple) or 1 (case 35,
/// the lavafall arm). `triple` is `(strength, x, y)` — the App store order;
/// `lava` is `Main.ambientLava(X/Y/Strength)` in the same order, read only
/// by channel 1. `screen_center` is `Main.screenPosition + (screenWidth/2,
/// screenHeight/2)` with the int halving (`Main.cs:13761-13762`),
/// `camera_center` is `Main.Camera.Center` (the attenuation origin,
/// `LegacySoundPlayer.cs:390`). `ambient_volume` is `Main.ambientVolume`;
/// `quiet_or_menu` is the combined `Main.gameMenu || FocusHelper.QuietAmbientSounds`
/// multiplier (`:419-423`): the live caller passes `menu || front ||
/// !window_focused`, with `QuietAmbientSounds = !IsSelectedApplication`
/// (`FocusHelper.cs:109`) mirrored as `quiet_ambient_sounds =
/// !window_focused` (`app/frame.rs:595`, call `:699-701`) — NOT pinned
/// false. Either term zeroes the case-34/35 volume. `playing` is the slot's
/// current state (`SoundInstanceLiquid[n] != null && State == Playing`);
/// `shimmer_alpha` is `Main.shimmerAlpha` (the `1 - shimmerAlpha` factor
/// of cases 34/35, `:1265`/`:1297`).
///
/// The lavafall arm's position pick (`Main.cs:13761-13769`): the Manhattan
/// distances of the pooled-lava and lavafall triples to the screen centre
/// decide which position plays; the strength is ALWAYS the sum
/// `ambientLavafallStrength + ambientLavaStrength` (`:13770`). The play
/// gate is the LAVAFALL strength alone (`:13771`), so pooled lava with no
/// lavafall takes the stop arm.
///
/// The per-channel volume walk delegates to the shared pure
/// [`crate::sound::liquid_ambience`] (the W4-g75 residuals census) — this
/// decision half owns the `Main.Ambience` arms above it and the slot/pitch
/// bookkeeping below it.
pub fn liquid_loop_update(
    channel: usize,
    triple: (f32, f32, f32),
    lava: (f32, f32, f32),
    screen_center: (f32, f32),
    camera_center: (f32, f32),
    ambient_volume: f32,
    quiet_or_menu: bool,
    playing: bool,
    shimmer_alpha: f32,
) -> LiquidLoopUpdate {
    let (mut strength, mut x, mut y) = triple;
    if channel == 1 {
        // `Main.cs:13761-13770`: the Manhattan pick + the strength sum.
        let d_lava = (lava.1 - screen_center.0).abs() + (lava.2 - screen_center.1).abs();
        let d_fall = (x - screen_center.0).abs() + (y - screen_center.1).abs();
        if d_fall < d_lava {
            x = triple.1;
            y = triple.2;
        } else {
            x = lava.1;
            y = lava.2;
        }
        strength = triple.0 + lava.0;
    }
    // The `(int)` casts of the PlaySound call (`Main.cs:13750`/`:13773`).
    let (xi, yi, si) = (x as i32, y as i32, strength as i32);
    let stop = LiquidLoopUpdate {
        playing: false,
        x: xi,
        y: yi,
        strength: si,
        volume_pan: None,
        pitch: None,
    };
    // The play gate: the channel's OWN strength (`:13748`/`:13771`) — the
    // lavafall arm's summed strength only rides the PlaySound argument.
    // The else arm plays a zero-strength stop only while the loop was live
    // (`_isWaterfallMusicPlaying`, `:13755-13760`); stopping an already
    // stopped slot is a no-op, so the port folds both into the stop record.
    // Its C# call args are `(int)Camera.Center.X, (int)Camera.Center.Y, 0`
    // (`Main.cs:13757`/`:13779`) — NOT the triple (c0190).
    if triple.0 <= 0.0 {
        return LiquidLoopUpdate {
            playing: false,
            x: camera_center.0 as i32,
            y: camera_center.1 as i32,
            strength: 0,
            volume_pan: None,
            pitch: None,
        };
    }
    // The shared pure volume half (`sound::liquid_ambience`, the W4-g75
    // residuals census): the `LegacySoundPlayer.cs:376-397` walk (-1
    // sentinel → 2D atten 1/pan 0; the FIXED `MaxWorldViewSize.X * 0.5` =
    // 960 pan denominator, `:395`), the `:419-422` slider/quiet/menu scale
    // and the case-34/35 `strength/50 × mult × (1 - shimmerAlpha)` math
    // (`:1256-1265`/`:1288-1297`). `None` = out of attenuation range:
    // `flag` stays false, the whole `if (flag)` block (`:415`) is skipped
    // and the live loop keeps its last volume — it does NOT stop.
    let mult = if channel == 0 { 0.2 } else { 0.65 };
    let Some((volume, pan)) = crate::sound::liquid_ambience(
        strength,
        x,
        y,
        mult,
        camera_center,
        ambient_volume,
        quiet_or_menu,
        shimmer_alpha,
    ) else {
        return LiquidLoopUpdate { playing, x: xi, y: yi, strength: si, volume_pan: None, pitch: None };
    };
    if volume <= 0.0 || xi == -1 || yi == -1 {
        // `:1257-1262`/`:1287-1292`: the zero-volume OR sentinel-position
        // stop (a -1 position with positive strength cannot arise from the
        // scan — every contributing cell sets x/y — but the C# condition
        // is verbatim).
        return stop;
    }
    LiquidLoopUpdate {
        playing: true,
        x: xi,
        y: yi,
        strength: si,
        volume_pan: Some((volume, pan)),
        // The re-volume arm sets the pitch; the fresh create does not
        // (`:1264-1276`/`:1294-1306`).
        pitch: if playing {
            Some(if channel == 0 { -0.2 } else { 0.0 })
        } else {
            None
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:13739-13782`: the waterfall wrapper's own arms — the
    /// `(int)` truncation of the triple, the strength gate and the slot/pitch
    /// bookkeeping. The attenuation/pan/volume maths is `sound.rs`'s
    /// (`liquid_ambience_plays_the_triple_with_int_truncation` /
    /// `liquid_ambience_pan_rides_the_fixed_1920_view`, a19-asound-tests-1-12)
    /// and is not re-pinned here.
    #[test]
    fn the_waterfall_loop_truncates_and_pans_against_the_1920_view() {
        // Strength 30.9 → (int)30; position (168.7, 168.2) → (168, 168).
        let u = liquid_loop_update(
            0,
            (30.9, 168.7, 168.2),
            (0.0, -1.0, -1.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            false,
            0.0,
        );
        assert_eq!((u.x, u.y, u.strength), (168, 168, 30));
        assert!(u.playing);
        assert!(u.volume_pan.is_some(), "in range");
        // Fresh create: no pitch write (`:1272-1275`).
        assert_eq!(u.pitch, None);
        // The re-volume arm sets Pitch = -0.2 (`:1277`).
        let again = liquid_loop_update(
            0,
            (30.9, 168.7, 168.2),
            (0.0, -1.0, -1.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            true,
            0.0,
        );
        assert_eq!(again.pitch, Some(-0.2));
    }

    /// `LegacySoundPlayer.cs:392-397` + `:415`: a position beyond
    /// SoundAttenuationDistance leaves `flag` false — the whole volume
    /// block is skipped, so a LIVE loop keeps its last volume (it does
    /// not stop), and a dead slot stays dead.
    #[test]
    fn an_out_of_range_position_keeps_the_live_loop_untouched() {
        let far = (10.0, 5000.0, 0.0);
        let live = liquid_loop_update(
            0, far, (0.0, -1.0, -1.0), (0.0, 0.0), (0.0, 0.0), 1.0, false, true, 0.0,
        );
        assert!(live.playing);
        assert_eq!(live.volume_pan, None);
        assert_eq!(live.pitch, None);
        let dead = liquid_loop_update(
            0, far, (0.0, -1.0, -1.0), (0.0, 0.0), (0.0, 0.0), 1.0, false, false, 0.0,
        );
        assert!(!dead.playing);
        assert_eq!(dead.volume_pan, None);
    }

    /// `Main.cs:13754-13759`: strength 0 takes the else arm — the stop
    /// record (`_isWaterfallMusicPlaying`'s zero-strength PlaySound).
    #[test]
    fn zero_strength_stops_the_waterfall_loop() {
        let u = liquid_loop_update(
            0,
            (0.0, -1.0, -1.0),
            (0.0, -1.0, -1.0),
            (0.0, 0.0),
            (123.7, -45.9),
            1.0,
            false,
            true,
            0.0,
        );
        assert!(!u.playing);
        assert_eq!(u.volume_pan, None);
        // `Main.cs:13757`/`:13779`: the stop call plays at
        // `(int)Camera.Center.X/Y` with strength 0 (c0190).
        assert_eq!((u.x, u.y, u.strength), (123, -45, 0));
        // a19-asound-tests-1-2 — the xi == -1 leg (`:1257-1262`) needs a
        // POSITIVE-strength triple: the sentinel gives the 2D attenuation
        // (volume > 0) and must still take the stop record.
        let sentinel = liquid_loop_update(
            0,
            (30.0, -1.0, -1.0),
            (0.0, -1.0, -1.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            true,
            0.0,
        );
        assert!(!sentinel.playing);
        assert_eq!(sentinel.volume_pan, None);
        assert_eq!(
            (sentinel.x, sentinel.y, sentinel.strength),
            (-1, -1, 30),
            "the stop record keeps the truncated sentinel position"
        );
    }

    /// `Main.cs:13761-13770`: the lavafall arm picks the position by the
    /// MANHATTAN distance to the screen centre and sums the strengths —
    /// the pooled-lava triple wins the position when nearer, but the
    /// lavafall strength alone gates the play (`:13771`).
    #[test]
    fn the_lavafall_arm_picks_the_nearer_position_and_sums_strength() {
        // Lavafall at (1000, 0), pooled lava at (100, 0), screen centre 0:
        // |100| < |1000| → the lava position plays; strength = 20 + 30 = 50.
        let u = liquid_loop_update(
            1,
            (20.0, 1000.0, 0.0),
            (30.0, 100.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            false,
            0.0,
        );
        assert_eq!((u.x, u.y, u.strength), (100, 0, 50));
        assert!(u.volume_pan.is_some(), "in range");
        // The lavafall position wins when it is nearer.
        let v = liquid_loop_update(
            1,
            (20.0, 100.0, 0.0),
            (30.0, 1000.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            false,
            0.0,
        );
        assert_eq!((v.x, v.y, v.strength), (100, 0, 50));
        // Pooled lava alone (lavafall strength 0) never plays — the gate
        // is `ambientLavafallStrength > 0` (`:13771`), not the sum.
        let w = liquid_loop_update(
            1,
            (0.0, -1.0, -1.0),
            (30.0, 100.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            true,
            0.0,
        );
        assert!(!w.playing);
        assert_eq!(w.volume_pan, None);
        // The case-35 re-volume arm's pitch is -0f (`:1309`). The play
        // position must clear the `:1298` sentinel, so keep the pooled-lava
        // triple farther than the lavafall (`:13761-13769`).
        let again = liquid_loop_update(
            1,
            (20.0, 100.0, 0.0),
            (30.0, 1000.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            1.0,
            false,
            true,
            0.0,
        );
        assert!(again.playing);
        assert_eq!((again.x, again.y), (100, 0));
        assert_eq!(again.pitch, Some(0.0));
    }

    /// The wrapper's forwarding of `Main.gameMenu` / `Main.shimmerAlpha`
    /// into the stop record (the scaling maths itself is `sound.rs`'s
    /// `liquid_ambience_scales_with_the_slider_menu_and_shimmer`,
    /// a19-asound-tests-1-12): the menu zeroes the ambient scale and full
    /// shimmer mutes the loop, so both compose to the stop record.
    #[test]
    fn the_menu_mutes_and_the_shimmer_factor_scales_the_loop() {
        let near = (40.0, 100.0, 0.0);
        let menu = liquid_loop_update(
            0, near, (0.0, -1.0, -1.0), (0.0, 0.0), (0.0, 0.0), 1.0, true, true, 0.0,
        );
        assert!(!menu.playing);
        assert_eq!(menu.volume_pan, None);
        // Full shimmer (alpha 1) stops the loop outright.
        let muted = liquid_loop_update(
            0, near, (0.0, -1.0, -1.0), (0.0, 0.0), (0.0, 0.0), 1.0, false, true, 1.0,
        );
        assert!(!muted.playing);
    }

    /// A deterministic stand-in for the per-consumer `Main.rand`: call-index
    /// based, so a gate can force an exact roll to 0.
    struct Rolls {
        calls: u32,
        zeros: Vec<u32>,
    }

    impl Rolls {
        fn new() -> Self {
            Self {
                calls: 0,
                zeros: Vec::new(),
            }
        }
        fn with_zero(at: u32) -> Self {
            Self {
                calls: 0,
                zeros: vec![at],
            }
        }
    }

    fn roll(state: &mut Rolls) -> impl FnMut(u32) -> u32 + '_ {
        move |hi: u32| {
            let call = state.calls;
            state.calls += 1;
            if state.zeros.contains(&call) {
                0
            } else {
                1 % hi.max(1)
            }
        }
    }

    // (The merge fold, research/94 В§4.6: e9's two idle-ladder witnesses
    // DROPPED вЂ” they drove the retired idle_sound_cue; f2's 32-arm
    // seed-146 draw-order witness + the case-29 bank witnesses cover
    // the same contracts.)

    /// TAIL-ACTIVATION-2 (research/141 §8.1) — the landed roster lanes'
    /// ambient-key census witness, table-side (WRITTEN NOT RUN; the
    /// kinds live on d42/f42, not this base). The `IdleSounds` ladder
    /// names the antlion trio (580/581/582, `:91379-91390`) but NEVER the
    /// buried Antlion 69 — f42's rowed 69 draws nothing through the idle
    /// seam, while d42's WalkingAntlion 580 / LarvaeAntlion 582 pin slot
    /// 44 and f42's FlyingAntlion 581 ranges Next(44, 47). The
    /// `UpdateNPC_CritterSounds` table names the Owl 611 + Seagull
    /// 602/603 + Rat 610 (d42-rowed) but NEVER the dragonflies 595-601
    /// (d33's LIVE axis) — the wired family is ambient-silent by C#, not
    /// by omission. The cs_id key space (`world_sim/npcs.rs:4501/:4685`)
    /// is what these vanilla ids must ride. The merge fold: the idle-half
    /// probes retired with e9's `idle_sound_cue` (f2's 32-arm seed-146
    /// draw-order witness pins the ladder); the critter-table half stays.
    #[test]
    fn w4_e9_tail_activation_2_the_landed_roster_ambient_census() {
        // The buried Antlion 69 (f42 `75f055fc`, cs_id 69 via the
        // bestiary net_id fallback): no critter arm.
        let mut rolls = Rolls::new();
        assert_eq!(
            critter_sound_cue(69, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(rolls.calls, 0, "69 is outside the critter table");
        // The d42 critter rows: the Owl 611 hoots only at night
        // (`:93511`, Next(700), case 46); the Seagull 602/603 pair only
        // by day (`:93515`, Next(1200), case 44); the Rat 610 any time
        // (`:93604`, Next(1800), case 33). The day-gated arms draw
        // NOTHING off-gate (the `&&` short-circuit precedes the roll).
        let mut rolls = Rolls::new();
        assert_eq!(
            critter_sound_cue(611, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(rolls.calls, 0, "the owl is night-only, the day gate draws nothing");
        let mut rolls = Rolls::with_zero(0);
        assert_eq!(
            critter_sound_cue(611, false, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
            Some((46, 1.0))
        );
        for ty in [602, 603] {
            let mut rolls = Rolls::with_zero(0);
            assert_eq!(
                critter_sound_cue(ty, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
                Some((44, 1.0))
            );
            let mut rolls = Rolls::new();
            assert_eq!(
                critter_sound_cue(ty, false, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
                None
            );
            assert_eq!(rolls.calls, 0, "the seagulls are day-only");
        }
        let mut rolls = Rolls::with_zero(0);
        assert_eq!(
            critter_sound_cue(610, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
            Some((33, 1.0))
        );
        // The dragonflies 595-601 (d33 `b08acf46`, the LIVE axis): the
        // critter table skips them — no draws day or night (the idle
        // ladder's skip rides f2's fall-through witness).
        for ty in 595..=601 {
            for day in [true, false] {
                let mut rolls = Rolls::new();
                assert_eq!(
                    critter_sound_cue(ty, day, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut rolls)),
                    None
                );
                assert_eq!(rolls.calls, 0, "type {ty}: no critter arm (day={day})");
            }
        }
    }

    #[test]
    fn move_towards_steps_by_the_amount_and_snaps_past_the_target() {
        assert_eq!(move_towards(0.0, 1.0, 0.01), 0.01);
        assert_eq!(move_towards(0.0, 1.0, 0.3), 0.3);
        assert_eq!(move_towards(0.0, 1.0, 2.0), 1.0);
        assert_eq!(move_towards(1.0, 0.0, 0.01), 0.99);
        assert_eq!(move_towards(1.0, 0.0, 2.0), 0.0);
        assert_eq!(move_towards(0.5, 0.5, 0.1), 0.5);
    }

    #[test]
    fn blizzard_volumes_ramp_and_split() {
        // 100 frames of ramp reach the target exactly.
        let mut volume = 0.0f32;
        for _ in 0..100 {
            let (_, _, v) = blizzard_loop_volumes(true, 0.5, 1.0, volume);
            volume = v;
        }
        assert!((volume - 1.0).abs() < 1e-6);
        // cloudAlpha*2 = 1.0 → the strong track owns the split at full ramp.
        let (strong, inside, v) = blizzard_loop_volumes(true, 0.5, 1.0, 1.0);
        assert_eq!((strong, inside, v), (1.0, 0.0, 1.0));
        // Half ramp, half clouds: the ramp runs first (`:256` then `:257`),
        // so 0.5 → 0.51 and the split 0.5 gives 0.255 strong / 0.255 inside.
        let (strong, inside, ramped) = blizzard_loop_volumes(true, 0.25, 1.0, 0.5);
        assert!((ramped - 0.51).abs() < 1e-6, "ramped {ramped}");
        assert!((strong - 0.51 * 0.5).abs() < 1e-6, "strong {strong}");
        assert!((inside - 0.51 * 0.5).abs() < 1e-6, "inside {inside}");
        // The outside-weather intensity scales the split (behind a backwall).
        let (strong, inside, _) = blizzard_loop_volumes(true, 0.5, 0.4, 1.0);
        assert!((strong - 0.4).abs() < 1e-6);
        assert!((inside - 0.6).abs() < 1e-6);
        // Off: the ramp walks down and the pair keeps playing through the
        // 100-frame fade (`:256-273`); the mute lands only at volume 0.
        let (strong, inside, v) = blizzard_loop_volumes(false, 0.5, 1.0, 1.0);
        assert!((v - 0.99).abs() < 1e-6, "ramped {v}");
        assert!((strong - 0.99).abs() < 1e-6 && inside == 0.0);
        let mut volume = 1.0f32;
        for _ in 0..100 {
            let (strong, inside, v) = blizzard_loop_volumes(false, 0.5, 1.0, volume);
            volume = v;
            if volume <= 0.0 {
                assert_eq!((strong, inside), (0.0, 0.0));
            }
        }
        // The ±0.01 steps land on 0 (up to float error), like the C# ramp.
        assert!(volume.abs() < 1e-3, "volume {volume}");
    }

    #[test]
    fn thunder_position_flips_and_clamps_y() {
        // thunderDistance 2 → ±30 px around the centre, y untouched high up.
        let (x, y) = thunder_strike_position((100.0, 100.0), 2.0, false, 5000.0);
        assert_eq!((x, y), (130.0, 100.0));
        let (x, y) = thunder_strike_position((100.0, 100.0), 2.0, true, 5000.0);
        assert_eq!((x, y), (70.0, 100.0));
        // Deep in the world the strike is pulled to worldSurface*16 - 500.
        let (x, y) = thunder_strike_position((100.0, 9999.0), 0.0, false, 5000.0);
        assert_eq!((x, y), (100.0, 4500.0));
    }

    #[test]
    fn thunder_skip_sound_blocks_the_cue() {
        // The C# `FocusHelper.UpdateBackgroundThunder` reads `true` while
        // focused and `Main.SettingPlayWhenUnfocused` while not
        // (`FocusHelper.cs:73-83`); the gate ANDs in `!thunderSkipSound`
        // (`Main.cs:60393`). All four rows of that truth table:
        assert!(thunder_plays_when_focused(true, false));
        assert!(!thunder_plays_when_focused(true, true));
        assert!(!thunder_plays_when_focused(false, false));
        assert!(!thunder_plays_when_focused(false, true));
    }

    #[test]
    fn thunder_strike_tick_returns_the_position_once() {
        let weather = crate::rain::ThunderInputs {
            thunder_skip_sound: false,
            ..Default::default()
        };
        let mut delay = 2;
        let mut rolls = Rolls::new();
        // First tick: 2 → 1, no strike.
        assert_eq!(
            thunder_strike(&mut delay, 2, (0.0, 0.0), 5000.0, &weather, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(delay, 1);
        // Second tick: 1 → 0, the strike fires. `Rolls::new()` returns
        // `1 % 2` = 1 on the flip roll (NOT left), so x = +2*15 and y is the
        // unclamped centre; the position is truncated at the PlaySound call.
        let hit = thunder_strike(&mut delay, 2, (0.0, 0.0), 5000.0, &weather, &mut roll(&mut rolls));
        assert_eq!(hit, Some((30.0, 0.0)));
        assert_eq!(rolls.calls, 1, "the strike tick spends exactly one flip roll");
        assert_eq!(delay, 0);
        // And a delay of 0 never strikes again.
        assert_eq!(
            thunder_strike(&mut delay, 2, (0.0, 0.0), 5000.0, &weather, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(rolls.calls, 1, "the spent-delay arm draws nothing");
        // a19-asound-tests-1-3 — `thunderSkipSound` gates the cue AFTER the
        // flip roll is drawn (`Main.cs:60393`), so the roll is still spent.
        let skip = crate::rain::ThunderInputs {
            thunder_skip_sound: true,
            ..Default::default()
        };
        let mut delay = 1;
        let mut rolls = Rolls::new();
        assert_eq!(
            thunder_strike(&mut delay, 2, (0.0, 0.0), 5000.0, &skip, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(delay, 0);
        assert_eq!(rolls.calls, 1, "the skip gate runs after the flip roll");
        // `updateBackgroundThunder` (`Main.cs:60375/60393`): an unfocused
        // window with `play_when_unfocused` off still spends the flip roll
        // but suppresses the cue.
        let unfocused = crate::rain::ThunderInputs {
            update_background_thunder: false,
            ..Default::default()
        };
        let mut delay = 1;
        let mut rolls = Rolls::new();
        assert_eq!(
            thunder_strike(&mut delay, 2, (0.0, 0.0), 5000.0, &unfocused, &mut roll(&mut rolls)),
            None
        );
        assert_eq!(delay, 0);
        assert_eq!(rolls.calls, 1, "the updateBackgroundThunder gate runs after the flip roll");
        // A fractional centre is truncated: 10.7 + 30 = 40.7 → 40, 20.9 → 20.
        let mut delay = 1;
        let mut rolls = Rolls::new();
        assert_eq!(
            thunder_strike(&mut delay, 2, (10.7, 20.9), 5000.0, &weather, &mut roll(&mut rolls)),
            Some((40.0, 20.0))
        );
        assert_eq!(rolls.calls, 1);
    }

    /// A signed `Main.rand.Next(min, max)` stand-in over [`Rolls`]: the same
    /// call-index pattern, so a gate can force an exact draw to a value.
    fn signed_roll<'a>(
        state: &'a mut Rolls,
        forced: &'a dyn Fn(i32, i32, u32) -> Option<i32>,
    ) -> impl FnMut(i32, i32) -> i32 + 'a {
        move |lo: i32, hi: i32| {
            let call = state.calls;
            state.calls += 1;
            if let Some(v) = forced(lo, hi, call) {
                return v;
            }
            lo + (1 % (hi - lo).max(1)) as i32
        }
    }

    #[test]
    fn thunder_cue_pick_wraps_the_six_family() {
        // A free engine: one slot draw + the pitch draw, the slot cycles.
        for slot in 0..6u32 {
            let mut state = Rolls::new();
            let (cue, picked, _) = thunder_cue_pick(
                &mut signed_roll(&mut state, &|lo, hi, _| {
                    Some(lo + (slot as i32 % (hi - lo).max(1)))
                }),
                &|_| false,
            );
            assert_eq!(cue, format!("Thunder_{slot}"));
            assert_eq!(picked, slot);
            assert_eq!(state.calls, 2, "one slot draw + one pitch draw");
        }
        // The pitch jitter is `Next(-10, 11) * 0.01`.
        let mut state = Rolls::new();
        let (_, _, pitch) = thunder_cue_pick(
            &mut signed_roll(&mut state, &|lo, hi, call| {
                if call == 1 {
                    Some(-7)
                } else {
                    Some(lo)
                }
            }),
            &|_| false,
        );
        assert!((pitch + 0.07).abs() < 1e-6);
    }

    #[test]
    fn thunder_cue_pick_rerolls_while_the_slot_is_playing() {
        // `LegacySoundPlayer.cs:456-468`: every draw lands on a playing slot
        // for the first four re-rolls, then the engine frees up — the pick
        // takes the fifth draw's slot. 1 initial + 4 re-rolls + the pitch.
        let mut state = Rolls::new();
        let (cue, picked, _) = thunder_cue_pick(
            &mut signed_roll(&mut state, &|lo, hi, call| {
                Some(lo + ((call.min(4) as i32) % (hi - lo).max(1)))
            }),
            &|slot| slot < 4,
        );
        assert_eq!(cue, "Thunder_4");
        assert_eq!(picked, 4);
        assert_eq!(state.calls, 6, "1 initial + 4 re-rolls + the pitch");
        // All six slots busy for the whole loop: the pick stops after the
        // six re-rolls (1 + 6 slot draws) and steals the last pick's slot
        // (`:469-472`'s Stop()), then still draws the pitch.
        let mut state = Rolls::new();
        let (cue, picked, _) = thunder_cue_pick(
            &mut signed_roll(&mut state, &|lo, hi, call| {
                Some(lo + (((call % 6) as i32) % (hi - lo).max(1)))
            }),
            &|_| true,
        );
        assert_eq!(cue, "Thunder_0", "call 6 → (6 % 6) = 0");
        assert_eq!(picked, 0);
        assert_eq!(state.calls, 8, "7 slot draws + the pitch");
    }

    #[test]
    fn liquid_change_cues_match_the_case_tables() {
        // a19-asound-tests-1-13 — drive ALL six merge kinds, not just the
        // lava-water / shimmer-water pair: the three `Liquids*` rows ride
        // the trackable type 42 (3 variations, volume 1, no legacy pitch
        // roll, `SoundID.cs:848-852`), the three shimmer arms share
        // `PlaySound(19, x, y, Style 4)` → `SoundSplash[4]` with volume
        // ×0.75 and `Next(-20, 1)` (`LegacySoundPlayer.cs:871-884`).
        for (event, cue) in [
            (TileChangeType::LavaWater, "liquids_water_lava"),
            (TileChangeType::HoneyWater, "liquids_honey_water"),
            (TileChangeType::HoneyLava, "liquids_honey_lava"),
        ] {
            let row = liquid_change_cue(event).unwrap_or_else(|| panic!("{event:?} has a row"));
            assert_eq!(row.cue, cue, "{event:?}");
            assert_eq!(row.sound_type, 42, "{event:?}");
            assert_eq!(row.variations, 3, "{event:?}");
            assert_eq!(row.volume_scale, 1.0, "{event:?}");
            assert_eq!(row.pitch_roll, None, "{event:?}");
        }
        for event in [
            TileChangeType::ShimmerWater,
            TileChangeType::ShimmerLava,
            TileChangeType::ShimmerHoney,
        ] {
            let row = liquid_change_cue(event).unwrap_or_else(|| panic!("{event:?} has a row"));
            assert_eq!(row.cue, "Splash_4", "{event:?}");
            assert_eq!(row.sound_type, 19, "{event:?}");
            assert_eq!(row.variations, 1, "{event:?}");
            assert_eq!(row.volume_scale, 0.75, "{event:?}");
            assert_eq!(row.pitch_roll, Some((-20, 1)), "{event:?}");
        }
        assert!(liquid_change_cue(TileChangeType::None).is_none());
    }

    #[test]
    fn critter_voices_resolve_the_zombie_family_in_order() {
        // Case 44 is pinned by `w4_c10_the_quack_and_cry_voices_draw_in_order`
        // (a19-asound-tests-1-11: one witness, not two).

        // Case 46 (`:1071-1097`): the 110/111 guards return null; then the
        // slot draw, the rare `Next(300)` swap (`Next(3) == 0 → 114`) and
        // the pitch — five draws in the C#'s order when the swap fires.
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(46, 1, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|s| {
                s == 111
            })
            .is_none(),
            "a busy 111 blocks the whole cue"
        );
        assert_eq!(state.calls, 0, "the guard precedes any draw");
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            46,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| match call {
                0 => Some(110), // Next(110, 112)
                1 => Some(0),   // Next(300) == 0 → swap
                2 => Some(1),   // Next(3) == 1 → the Next(2) arm
                3 => Some(1),   // Next(2) != 0 → 112
                _ => Some(-10), // the pitch
            }),
            // The guards run before the pick: a busy 110 or 111 blocks the
            // cue outright (`:1072-1079`) — the first block pins that. Here
            // both are free.
            &|_| false,
        )
        .unwrap();
        assert_eq!(voice.slot, 112);
        assert_eq!(voice.asset, "Zombie_112");
        assert_eq!(voice.volume_mult, 0.9);
        assert_eq!(state.calls, 5, "slot + Next(300) + Next(3) + Next(2) + pitch");

        // Case 32 (`:1140-1150`): the Style is the slot, behind the guard;
        // ×0.15, `Next(-70, 26)`.
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(32, 17, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|s| s
                == 17)
            .is_none(),
            "a busy style slot blocks the cue"
        );
        assert_eq!(state.calls, 0, "the guard precedes any draw");
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            32,
            18,
            &mut signed_roll(&mut state, &|lo, hi, call| {
                if call == 0 {
                    Some(26 - 1)
                } else {
                    Some(lo)
                }
            }),
            &|s| s == 14,
        )
        .unwrap();
        assert_eq!(voice.slot, 18);
        assert_eq!(voice.asset, "Zombie_18");
        assert_eq!(voice.volume_mult, 0.15);
        assert!((voice.pitch - 0.25).abs() < 1e-6);
        assert_eq!(state.calls, 1);

        // Case 30 (`:1109-1131`): `Next(10, 12)` without the rare arm keeps
        // the `Next(-70, 1)` pitch; ×0.75.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            30,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| match call {
                0 => Some(11),
                1 => Some(299), // Next(300) != 0 → no swap
                _ => Some(-70),
            }),
            &|s| s == 12,
        )
        .unwrap();
        assert_eq!(voice.slot, 11);
        assert_eq!(voice.asset, "Zombie_11");
        assert_eq!(voice.volume_mult, 0.75);
        assert!((voice.pitch + 0.7).abs() < 1e-6);

        // Case 33 (`:1207-1218`): slot 15 behind the guard; ×0.2,
        // `Next(-10, 31)`.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            33,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| {
                if call == 0 {
                    Some(31 - 1)
                } else {
                    Some(lo)
                }
            }),
            // The busy-15 block is the same shape the case-32 block pins.
            &|_| false,
        )
        .unwrap();
        assert_eq!(voice.slot, 15);
        assert_eq!(voice.volume_mult, 0.2);
        assert!((voice.pitch - 0.30).abs() < 1e-6);

        // An id outside the family resolves to nothing.
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(19, 4, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|_| {
                false
            })
            .is_none()
        );
    }

    #[test]
    fn critter_gates_fire_only_through_their_rolls() {
        // A firefly-family NPC (674) on a clear day rolls 400 → 67.
        let mut state = Rolls::with_zero(0);
        let gate = critter_sound_cue(674, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state));
        assert_eq!(gate, Some((67, 1.0)));
        // The same NPC at night never fires (the day gate comes first).
        let mut state = Rolls::new();
        assert_eq!(
            critter_sound_cue(674, false, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            None
        );
        // Night crawler family (611) is covered by
        // `w4_e9_tail_activation_2_the_landed_roster_ambient_census`
        // (a19-asound-tests-1-10) — keep only the unique rows here.
        // An NPC outside every table is silent.
        let mut state = Rolls::new();
        assert_eq!(
            critter_sound_cue(4, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            None
        );
    }

    /// a19-asound-tests-1-1 — the 74/297/298/442/671-675 day family
    /// (`NPC.cs:93533-93602`): the 400-roll, the per-type variation
    /// sub-draws (74/298 `Next(3)`, 442 `Next(5)`), the 671-675 pin arms,
    /// and the `clock >= 18000` early return that draws NOTHING (`:93535`).
    #[test]
    fn critter_day_family_rolls_and_the_time_gate() {
        // zeros at call 0 (the 400 roll) and call 1 (the 3/5 sub-roll).
        let mut state = Rolls { calls: 0, zeros: vec![0, 1] };
        assert_eq!(
            critter_sound_cue(74, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            Some((32, 18.0)),
            "the 74 sub-roll's zero takes the 18 style (:93546-93552)"
        );
        assert_eq!(state.calls, 2, "400 roll + Next(3)");
        let mut state = Rolls { calls: 0, zeros: vec![0, 1] };
        assert_eq!(
            critter_sound_cue(298, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            Some((32, 19.0)),
            "the 298 sub-roll's zero takes the 19 style (:93561-93567)"
        );
        assert_eq!(state.calls, 2, "400 roll + Next(3)");
        let mut state = Rolls { calls: 0, zeros: vec![0, 1] };
        assert_eq!(
            critter_sound_cue(442, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            Some((32, 16.0)),
            "the 442 Next(5) case 0 takes style 16 (:93586-93588)"
        );
        assert_eq!(state.calls, 2, "400 roll + Next(5)");
        // 297 pins style 16 with NO sub-draw (`:93555-93558`).
        let mut state = Rolls::with_zero(0);
        assert_eq!(
            critter_sound_cue(297, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
            Some((32, 16.0))
        );
        assert_eq!(state.calls, 1, "the pin arm draws no style roll");
        // The 671-675 pin arms (`:93570-93581`) — one 400 roll each.
        for (ty, cue) in [(671, 68u32), (672, 68), (673, 69), (674, 67), (675, 67)] {
            let mut state = Rolls::with_zero(0);
            assert_eq!(
                critter_sound_cue(ty, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
                Some((cue, 1.0)),
                "type {ty}"
            );
            assert_eq!(state.calls, 1, "type {ty}: one Next(400)");
        }
        // `Main.time == 18000` fails the `< 18000` gate BEFORE the roll
        // (`:93535-93538`) — zero draws.
        for ty in [74, 297, 298, 442, 671, 674] {
            let mut state = Rolls::new();
            assert_eq!(
                critter_sound_cue(ty, true, 18000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
                None,
                "type {ty}: the clock gate"
            );
            assert_eq!(state.calls, 0, "type {ty}: no draw past 18000");
        }
    }

    // a19-asound-tests-1-9 — `critter_roll_is_consumed_even_when_the_roll_fails`
    // was folded into `w4_c10_the_waterfowl_ambient_rows_census` (it already
    // pins 362 day+fail → 1 draw and every duck night → 0 draws).

    /// W4-c10 sweep — the waterfowl ambient census
    /// (`NPC.UpdateNPC_CritterSounds`, `NPC.cs:93505-93608`): the ducks
    /// 362-365 quack case 30 by day behind `Next(200)` (`:93519-93524`),
    /// the seagulls 602/603 cry case 44 by day behind `Next(1200)`
    /// (`:93515-93518`), the grebes 608/609 match NO row — silent, zero
    /// draws. The hit/death rows are the SetDefaults NPCHit1/NPCDeath1
    /// (`:13621-13622` etc., landed phase 1); there is NO takeoff/
    /// landing cue (the TransformVisuals census: the pairs match no
    /// arm) and NO idle quack beyond these rolls.
    #[test]
    fn w4_c10_the_waterfowl_ambient_rows_census() {
        // The four ducks: day + Next(200) == 0 → case 30.
        for ty in [362, 363, 364, 365] {
            let mut state = Rolls::with_zero(0);
            let cue =
                critter_sound_cue(ty, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state));
            assert_eq!(cue, Some((30, 1.0)), "type {ty} quacks (:93523)");
            assert_eq!(state.calls, 1, "type {ty}: one Next(200)");
            // Night: the day gate short-circuits — NO draw.
            let mut night = Rolls::new();
            assert_eq!(
                critter_sound_cue(ty, false, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut night)),
                None
            );
            assert_eq!(night.calls, 0, "type {ty}: the night gate draws nothing");
        }
        // The seagulls: day + Next(1200) == 0 → case 44 (the row sits
        // ABOVE the duck row, an independent if — `:93515`).
        for ty in [602, 603] {
            let mut state = Rolls::with_zero(0);
            let cue =
                critter_sound_cue(ty, true, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state));
            assert_eq!(cue, Some((44, 1.0)), "type {ty} cries (:93517)");
            assert_eq!(state.calls, 1, "type {ty}: one Next(1200)");
        }
        // The grebes 608/609: no row in the whole chain — silent, and
        // the else-if ladder draws NOTHING for them (the 361/445/687
        // row's speed gate is on the else branch, `:93526`).
        for ty in [608, 609] {
            for day in [true, false] {
                let mut state = Rolls::new();
                assert_eq!(
                    critter_sound_cue(ty, day, 1000.0, 3000.0, 3000.0, 0.0, &mut roll(&mut state)),
                    None,
                    "type {ty} has no ambient row"
                );
                assert_eq!(state.calls, 0, "type {ty}: zero draws");
            }
        }
        // The failing-roll stream contract: a duck by day with a
        // failing Next(200) still consumes the draw (the `&&` draws
        // the right operand; the branch then ends the chain).
        let mut calls = 0u32;
        let mut fail = |hi: u32| {
            calls += 1;
            1 % hi.max(1)
        };
        assert_eq!(
            critter_sound_cue(362, true, 1000.0, 3000.0, 3000.0, 0.0, &mut fail),
            None
        );
        assert_eq!(calls, 1);
    }

    /// W4-c10 sweep — the waterfowl voice arms: case 30 (the duck
    /// quack, `LegacySoundPlayer.cs:1109-1131`) and case 44 (the
    /// seagull cry, `:1051-1058`) resolve the zombie bank in the C#
    /// draw order. Case 30: `Next(10, 12)` slot, `Next(300)` rare
    /// re-target (the playing guard on 12 blocks BEFORE any further
    /// draw), the pitch range splits on the re-target.
    #[test]
    fn w4_c10_the_quack_and_cry_voices_draw_in_order() {
        // Case 30 plain: slot 10, no re-target, pitch Next(-70, 1).
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            30,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| match call {
                0 => Some(10),  // Next(10, 12)
                1 => Some(1),   // Next(300) != 0 — no re-target
                _ => Some(-40), // the pitch Next(-70, 1)
            }),
            &|_| unreachable!("the guard only runs on the re-target"),
        )
        .unwrap();
        assert_eq!(voice.slot, 10);
        assert_eq!(voice.asset, "Zombie_10");
        assert_eq!(voice.volume_mult, 0.75);
        // `:1124` — `(float)Next(-70, 1) * 0.01f`: f32 multiply, not /100.
        assert_eq!(voice.pitch, -40.0f32 * 0.01);
        assert_eq!(state.calls, 3, "slot + Next(300) + pitch");
        // Case 30 re-target: Next(300) == 0, slot 12 free → the pitch
        // range flips to Next(-40, 21).
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            30,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| match call {
                0 => Some(11),
                1 => Some(0), // the re-target fires
                _ => Some(5), // the pitch Next(-40, 21)
            }),
            &|_| false,
        )
        .unwrap();
        assert_eq!(voice.slot, 12);
        assert_eq!(voice.pitch, 5.0f32 * 0.01);
        assert_eq!(state.calls, 3);
        // Case 30 re-target blocked: slot 12 busy → None, NO pitch draw.
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(
                30,
                1,
                &mut signed_roll(&mut state, &|_, _, call| match call {
                    0 => Some(10),
                    1 => Some(0),
                    _ => unreachable!("the guard precedes the pitch"),
                }),
                &|s| s == 12,
            )
            .is_none()
        );
        assert_eq!(state.calls, 2, "slot + Next(300), the guard blocks");
        // Case 44: Next(106, 109) + Next(-70, 1), no guard, ×0.2.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            44,
            1,
            &mut signed_roll(&mut state, &|_, _, call| match call {
                0 => Some(108),
                _ => Some(-55),
            }),
            &|_| unreachable!("case 44 has no guard"),
        )
        .unwrap();
        assert_eq!(voice.slot, 108);
        assert_eq!(voice.asset, "Zombie_108");
        assert_eq!(voice.volume_mult, 0.2);
        assert_eq!(voice.pitch, -0.55);
        assert_eq!(state.calls, 2);
    }

    /// S1-E-21e — the fighter-moan cases' draw contract
    /// (`LegacySoundPlayer.cs:793-824/:969-978/:1008-1050/:1059-1070`).
    #[test]
    fn s1_e_21e_the_moan_cases_draw_in_the_c_order() {
        // Case 14 default (`:817`): ONE `Next(3)` slot draw, NO pitch draw
        // (the case never sets `Pitch`), ×0.4, no guard — the busy slot is
        // overwritten without a Stop.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            14,
            1,
            &mut signed_roll(&mut state, &|lo, hi, _| Some(lo + (2 % (hi - lo).max(1)))),
            &|_| unreachable!("case 14 has no playing guard"),
        )
        .unwrap();
        assert_eq!(voice.slot, 2);
        assert_eq!(voice.asset, "Zombie_2");
        assert_eq!(voice.volume_mult, 0.4);
        assert_eq!(voice.pitch, 0.0, "case 14 draws no pitch");
        assert_eq!(state.calls, 1, "the slot draw only");

        // Case 14 style 542 (`:796-803`): slot 7 pinned, ZERO draws.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            14,
            542,
            &mut signed_roll(&mut state, &|_, _, _| unreachable!("style 542 draws nothing")),
            &|_| false,
        )
        .unwrap();
        assert_eq!(voice.slot, 7);
        assert_eq!(voice.asset, "Zombie_7");
        assert_eq!(state.calls, 0);

        // Case 14 styles 489/586 (`:805-813`): the `Next(21, 24)` slot arm,
        // still no pitch.
        for style in [489u32, 586] {
            let mut state = Rolls::new();
            let voice = critter_legacy_voice(
                14,
                style,
                &mut signed_roll(&mut state, &|lo, hi, _| {
                    Some(lo + (1 % (hi - lo).max(1)))
                }),
                &|_| false,
            )
            .unwrap();
            assert_eq!(voice.slot, 22);
            assert_eq!(voice.volume_mult, 0.4);
            assert_eq!(voice.pitch, 0.0);
            assert_eq!(state.calls, 1);
        }

        // Case 26 (`:969-978`): `Next(3, 5)` + one `Next(-10, 11)` pitch,
        // ×0.9, no guard.
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            26,
            1,
            &mut signed_roll(&mut state, &|lo, hi, call| {
                if call == 0 {
                    Some(4)
                } else {
                    Some(-7)
                }
            }),
            &|_| unreachable!("case 26 has no playing guard"),
        )
        .unwrap();
        assert_eq!(voice.slot, 4);
        assert_eq!(voice.asset, "Zombie_4");
        assert_eq!(voice.volume_mult, 0.9);
        assert!((voice.pitch + 0.07).abs() < 1e-6);
        assert_eq!(state.calls, 2, "slot + pitch");

        // Case 29 (`:1008-1050`): the Style IS the slot; the playing guard
        // returns BEFORE the pitch draw (`:1041-1044`).
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(29, 7, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|s| s
                == 7)
            .is_none(),
            "a busy style slot blocks the cue"
        );
        assert_eq!(state.calls, 0, "the guard precedes the pitch draw");
        // The moan arms' styles 6/7/8 keep mult 1.0; one pitch draw.
        for style in [6u32, 7, 8] {
            let mut state = Rolls::new();
            let voice = critter_legacy_voice(
                29,
                style,
                &mut signed_roll(&mut state, &|_, _, _| Some(5)),
                &|_| false,
            )
            .unwrap();
            assert_eq!(voice.slot, style as usize);
            assert_eq!(voice.volume_mult, 1.0);
            assert!((voice.pitch - 0.05).abs() < 1e-6);
            assert_eq!(state.calls, 1);
        }
        // The full switch's volume arms (`:1009-1040`): 24..87 ×0.5,
        // 88..91 ×0.7, 92 ×0.5, 93..99 ×0.4, 100/101 ×0.25, 102 ×0.4,
        // 103 ×0.4, 104 ×0.55.
        for (style, mult) in [
            (24u32, 0.5f32),
            (87, 0.5),
            (90, 0.7),
            (92, 0.5),
            (95, 0.4),
            (100, 0.25),
            (101, 0.25),
            (102, 0.4),
            (103, 0.4),
            (104, 0.55),
        ] {
            let mut state = Rolls::new();
            let voice = critter_legacy_voice(
                29,
                style,
                &mut signed_roll(&mut state, &|_, _, _| Some(0)),
                &|_| false,
            )
            .unwrap();
            assert_eq!(voice.volume_mult, mult, "style {style}");
        }

        // Case 45 (`:1059-1070`): slot 109 pinned, the guard before the
        // pitch draw, ×0.3, `Next(-10, 11)`.
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(45, 1, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|s| s
                == 109)
            .is_none()
        );
        assert_eq!(state.calls, 0);
        let mut state = Rolls::new();
        let voice = critter_legacy_voice(
            45,
            1,
            &mut signed_roll(&mut state, &|_, _, _| Some(-10)),
            &|_| false,
        )
        .unwrap();
        assert_eq!(voice.slot, 109);
        assert_eq!(voice.asset, "Zombie_109");
        assert_eq!(voice.volume_mult, 0.3);
        assert!((voice.pitch + 0.10).abs() < 1e-6);
        assert_eq!(state.calls, 1);
    }

    /// S1-E-21e — `fighter_idle_counter`'s branches (`NPC.cs:57711-57826`).
    #[test]
    fn s1_e_21e_the_idle_counter_follows_the_branch_table() {
        // Stuck (`position.X == oldPosition.X`, `:57803`): the counter ticks
        // up even while moving fast.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 2.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            6.0
        );
        // Moving with the facing (`:57807-57809`): |vx| > 0.9 decrements.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 2.0, 0.0, 1, 100.0, 90.0, false, false).ai3,
            4.0
        );
        // A slow walk neither ticks nor decrements.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 0.5, 0.0, 1, 100.0, 90.0, false, false).ai3,
            5.0
        );
        // The turnaround `flag7` (`:57799-57802`): grounded, moving against
        // the facing — ticks up despite the motion.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 2.0, 0.0, -1, 100.0, 90.0, false, false).ai3,
            6.0
        );
        // At/over the cap (`ai[3] >= num57`) the counter keeps ticking up.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 60.0, 2.0, 0.0, 1, 100.0, 90.0, false, false).ai3,
            61.0
        );
        // The `num57 * 10` wrap (`:57811-57814`): 601 → 0.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 600.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            0.0
        );
        // The `justHit` reset (`:57815-57818`) and the player-hitbox reset
        // (`:57823-57826`) both zero the counter.
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, true, false).ai3,
            0.0
        );
        assert_eq!(
            fighter_idle_counter(3, 0.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, false, true).ai3,
            0.0
        );
        // `flag9` (the sigil types 425/471, `:57753-57758`): frozen.
        assert_eq!(
            fighter_idle_counter(425, 0.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            5.0
        );
        // `flag10` (the busy-with-action types, `:57759-57795`): frozen
        // while `ai[2] > 0`, live once it clears.
        assert_eq!(
            fighter_idle_counter(110, 3.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            5.0
        );
        assert_eq!(
            fighter_idle_counter(110, 0.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            6.0
        );
        // The type-120 row's 180 cap (`:57713-57715`): the wrap is 1800.
        assert_eq!(
            fighter_idle_counter(120, 0.0, 600.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
            601.0
        );
        // audit4 p00004 c0163 — `if (ai[3] == (float)num58) netUpdate = true;`
        // (`:57819-57822`): the tick that lands the counter on the cap flags
        // the update (before the player-hitbox reset can zero it); a non-cap
        // value or a justHit reset does not.
        let capped = fighter_idle_counter(3, 0.0, 59.0, 0.0, 0.0, 1, 100.0, 100.0, false, false);
        assert_eq!(capped.ai3, 60.0);
        assert!(capped.net_update, "ai[3] == 60 flags netUpdate");
        let hit = fighter_idle_counter(3, 0.0, 59.0, 0.0, 0.0, 1, 100.0, 100.0, false, true);
        assert_eq!(hit.ai3, 0.0, "the player-hitbox reset zeroes ai[3]");
        assert!(hit.net_update, "the flag check precedes the hitbox reset");
        assert!(
            !fighter_idle_counter(3, 0.0, 59.0, 0.0, 0.0, 1, 100.0, 100.0, true, false).net_update,
            "justHit zeroes before the flag check"
        );
        // audit4 p00004 c0162 — the type-120 `ai[3] == -120f` teleport arm
        // (`NPC.cs:57712-57742`): ai[3] resets to 0 and the teleport flag is
        // reported; the counter runs with the zeroed velocity so the
        // against-facing `flag7` does not tick it.
        let warp = fighter_idle_counter(120, 0.0, -120.0, 2.0, 0.0, -1, 100.0, 90.0, false, false);
        assert_eq!(warp.ai3, 0.0, "the teleport resets ai[3]");
        assert!(warp.teleport, "the teleport arm fired");
        assert!(!warp.net_update);
        // Non-120 types do not arm the teleport even at -120.
        assert!(!fighter_idle_counter(3, 0.0, -120.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).teleport);
    }

    /// S1-E-21e — `fighter_ambient_moans`' roll consumption
    /// (`NPC.cs:58014-58045`): the seven arms are independent `if`s on the
    /// `UpdateNPCs` stream; a matching type consumes its roll even when the
    /// roll fails, and the type-162 Frankenstein matches TWO arms.
    #[test]
    fn s1_e_21e_the_moan_arms_roll_in_the_c_order() {
        use tr_core::UnifiedRandom;
        // The play stand-in consumes the legacy case's own draws on the
        // passed stream, like `Audio::play_fighter_moan` (every playing
        // guard is free headless): case 14 default `Next(3)` (`:817`),
        // styles 489/586 `Next(21, 24)` (`:808`), case 26 `Next(3, 5)` +
        // `Next(-10, 11)` (`:971`/`:975`), case 29 `Next(-10, 11)` (`:1048`).
        fn record(plays: &mut Vec<(u32, i32)>, c: u32, s: i32, r: &mut tr_core::UnifiedRandom) {
            plays.push((c, s));
            match c {
                14 if s == 489 || s == 586 => {
                    let _ = r.next_range(21, 24);
                }
                14 => {
                    let _ = r.next_max(3);
                }
                26 => {
                    let _ = r.next_range(3, 5);
                    let _ = r.next_range(-10, 11);
                }
                29 => {
                    let _ = r.next_range(-10, 11);
                }
                _ => {}
            }
        }
        // Seed 1: `Next(1000)` fails — the zombie's arm consumes exactly
        // one draw and plays nothing.
        let mut rng = UnifiedRandom::new(1);
        let mut witness = UnifiedRandom::new(1);
        let _ = witness.next_max(1000);
        let mut plays: Vec<(u32, i32)> = Vec::new();
        fighter_ambient_moans(3, 0.0, true, 0.0, &mut rng, &mut |c, s, _| plays.push((c, s)));
        assert!(plays.is_empty());
        assert_eq!(rng.peek(), witness.peek(), "one failed roll consumed");

        // Seed 146: `Next(1000)` hits 0 — the zombie plays case 14 style 1;
        // the case's own draws run inside the play callback (the caller's
        // `Audio::play_fighter_moan`), not in the arm table.
        let mut rng = UnifiedRandom::new(146);
        let mut witness = UnifiedRandom::new(146);
        let _ = witness.next_max(1000);
        let _ = witness.next_max(3); // the case-14 default slot draw
        let mut plays: Vec<(u32, i32)> = Vec::new();
        fighter_ambient_moans(3, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
            record(&mut plays, c, s, r)
        });
        assert_eq!(plays, vec![(14, 1)]);
        assert_eq!(rng.peek(), witness.peek());

        // The 489/586 pair's 800-roll arm carries the TYPE as the Style
        // (the case-14 `Next(21, 24)` slot arm, `:58022-58025`).
        for npc_type in [489, 586] {
            let mut rng = UnifiedRandom::new(146);
            let mut witness = UnifiedRandom::new(146);
            let _ = witness.next_max(800);
            let _ = witness.next_range(21, 24); // the case-14 489/586 slot draw
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
                record(&mut plays, c, s, r)
            });
            assert_eq!(plays, vec![(14, npc_type)]);
            assert_eq!(rng.peek(), witness.peek());
        }

        // The mummy family's 500-roll → case 26 (`:58026-58029`).
        for npc_type in [78, 79, 80, 630] {
            let mut rng = UnifiedRandom::new(146);
            let mut witness = UnifiedRandom::new(146);
            let _ = witness.next_max(500);
            let _ = witness.next_range(3, 5); // the case-26 slot draw
            let _ = witness.next_range(-10, 11); // the case-26 pitch draw
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
                record(&mut plays, c, s, r)
            });
            assert_eq!(plays, vec![(26, 1)], "type {npc_type}");
            assert_eq!(rng.peek(), witness.peek());
        }

        // The vampire 159 → case 29 style 7, Frankenstein 162 → style 6,
        // the face monster 181 → style 8 (`:58030-58041`).
        for (npc_type, style) in [(159, 7), (181, 8)] {
            let mut rng = UnifiedRandom::new(146);
            let mut witness = UnifiedRandom::new(146);
            let _ = witness.next_max(500);
            let _ = witness.next_range(-10, 11); // the case-29 pitch draw
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
                record(&mut plays, c, s, r)
            });
            assert_eq!(plays, vec![(29, style)], "type {npc_type}");
            assert_eq!(rng.peek(), witness.peek());
        }

        // The armored-bones 269-280 range's 1000-roll → case 14
        // (`:58042-58045`).
        for npc_type in [269, 280] {
            let mut rng = UnifiedRandom::new(146);
            let mut witness = UnifiedRandom::new(146);
            let _ = witness.next_max(1000);
            let _ = witness.next_max(3); // the case-14 default slot draw
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
                record(&mut plays, c, s, r)
            });
            assert_eq!(plays, vec![(14, 1)], "type {npc_type}");
            assert_eq!(rng.peek(), witness.peek());
        }

        // The type-162 Frankenstein matches BOTH the zombie-family 1000
        // arm AND its own 500 arm — the arms are NOT else-chained. Seed
        // 104314 hits 0 on both: the arm rolls and the plays' own draws
        // interleave exactly as in C# — `Next(1000)`, the case-14
        // `Next(3)`, `Next(500)`, the case-29 `Next(-10, 11)`.
        let mut rng = UnifiedRandom::new(104314);
        let mut witness = UnifiedRandom::new(104314);
        let _ = witness.next_max(1000);
        let _ = witness.next_max(3); // the case-14 default slot draw
        let _ = witness.next_max(500);
        let _ = witness.next_range(-10, 11); // the case-29 pitch draw
        let mut plays: Vec<(u32, i32)> = Vec::new();
        fighter_ambient_moans(162, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
            record(&mut plays, c, s, r)
        });
        assert_eq!(plays, vec![(14, 1), (29, 6)]);
        assert_eq!(rng.peek(), witness.peek(), "both arms' rolls consumed");
        // Seed 580: the first arm fails, the second hits — the failed roll
        // is still consumed ahead of the second arm's draw.
        let mut rng = UnifiedRandom::new(580);
        let mut witness = UnifiedRandom::new(580);
        let _ = witness.next_max(1000);
        let _ = witness.next_max(500);
        let _ = witness.next_range(-10, 11); // the case-29 pitch draw
        let mut plays: Vec<(u32, i32)> = Vec::new();
        fighter_ambient_moans(162, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
            record(&mut plays, c, s, r)
        });
        assert_eq!(plays, vec![(29, 6)]);
        assert_eq!(rng.peek(), witness.peek());

        // The gates are draw-free: the idle counter at the cap, a
        // discouraged fighter, and a fully-shimmered NPC each consume
        // nothing (`:58014`/`:58016`).
        for (counter, not_discouraged, shimmer) in
            [(60.0, true, 0.0), (0.0, false, 0.0), (0.0, true, 1.0)]
        {
            let mut rng = UnifiedRandom::new(146);
            let peek = rng.peek();
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(
                3,
                counter,
                not_discouraged,
                shimmer,
                &mut rng,
                &mut |c, s, _| plays.push((c, s)),
            );
            assert!(plays.is_empty());
            assert_eq!(rng.peek(), peek, "the gate is draw-free");
        }
        // A kind outside every arm (the skeleton 21 matches the first arm;
        // the scarecrow 305 matches none) draws nothing.
        let mut rng = UnifiedRandom::new(146);
        let peek = rng.peek();
        let mut plays: Vec<(u32, i32)> = Vec::new();
        fighter_ambient_moans(305, 0.0, true, 0.0, &mut rng, &mut |c, s, _| plays.push((c, s)));
        assert!(plays.is_empty());
        assert_eq!(rng.peek(), peek);
    }

    /// S1-D-3z — the sixteen zombie variants (the eleven wave-A kinds + the
    /// five holiday kinds) are plain `update_zombie` walkers: their `ai[3]`
    /// is free for the idle counter (`fighter_walker_kind`) and the holiday
    /// types 319-321/331-332 sit in the C#'s zombie-family 1000-roll moan
    /// arm (`NPC.cs:58018`), consuming one gate roll per qualifying tick
    /// on the caller stream plus the case-14 `Next(3)` slot draw on a hit.
    #[test]
    fn s1_d_3z_the_zombie_variants_are_walker_kinds_and_moan_once() {
        use crate::npc::NpcKind;
        use tr_core::UnifiedRandom;
        for kind in [
            NpcKind::Zombie,
            NpcKind::DoctorBones,
            NpcKind::TheGroom,
            NpcKind::BaldZombie,
            NpcKind::ZombieEskimo,
            NpcKind::PincushionZombie,
            NpcKind::SlimedZombie,
            NpcKind::SwampZombie,
            NpcKind::TwiggyZombie,
            NpcKind::FemaleZombie,
            NpcKind::ZombieRaincoat,
            NpcKind::ZombieDoctor,
            NpcKind::ZombieSuperman,
            NpcKind::ZombiePixie,
            NpcKind::ZombieXmas,
            NpcKind::ZombieSweater,
        ] {
            assert!(fighter_walker_kind(kind), "{kind:?} is a plain walker");
        }
        // Each holiday type draws the family's `Next(1000)` gate roll
        // (seed 146 hits 0 → case 14 style 1, whose own `Next(3)` slot draw
        // rides the play; seed 1 fails → still one draw).
        for npc_type in [319, 320, 321, 331, 332] {
            let mut rng = UnifiedRandom::new(146);
            let mut witness = UnifiedRandom::new(146);
            let _ = witness.next_max(1000);
            let _ = witness.next_max(3); // the case-14 default slot draw
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, r| {
                plays.push((c, s));
                let _ = r.next_max(3); // the case-14 default slot draw
            });
            assert_eq!(plays, vec![(14, 1)], "type {npc_type}");
            assert_eq!(rng.peek(), witness.peek(), "type {npc_type}: gate + slot");

            let mut rng = UnifiedRandom::new(1);
            let mut witness = UnifiedRandom::new(1);
            let _ = witness.next_max(1000);
            let mut plays: Vec<(u32, i32)> = Vec::new();
            fighter_ambient_moans(npc_type, 0.0, true, 0.0, &mut rng, &mut |c, s, _| {
                plays.push((c, s))
            });
            assert!(plays.is_empty(), "type {npc_type}");
            assert_eq!(rng.peek(), witness.peek(), "type {npc_type}: failed roll consumed");
        }
    }

    /// a19-asound-fighter-1 — the nine aiStyle-3 kinds the port routes
    /// through `npc_ai_style3::fighter_core_step` are walker kinds too:
    /// their `ai[3]` is the C# idle counter (`NPC.cs:57797-57826`), so the
    /// gate must admit them or the counter never ticks.
    #[test]
    fn a19_the_fighter_core_step_kinds_are_walker_kinds() {
        use crate::npc::NpcKind;
        for kind in [
            NpcKind::AngryBones,
            NpcKind::ArmoredSkeleton,
            NpcKind::BoneLee,
            NpcKind::Clown,
            NpcKind::CrimsonBunny,
            NpcKind::CrimsonPenguin,
            NpcKind::GoblinScout,
            NpcKind::PossessedArmor,
            NpcKind::Werewolf,
        ] {
            assert!(fighter_walker_kind(kind), "{kind:?} ticks the ai[3] counter");
        }
        // The counter is type-generic: a stationary walker under the cap
        // increments (the `:57803-57806` arm).
        assert_eq!(
            fighter_idle_counter(31, 0.0, 0.0, 0.0, 0.0, -1, 100.0, 100.0, false, false).ai3,
            1.0
        );
    }

    /// Audit 4 p00275 c8361 — the Stardust 409/411 pair run the shared
    /// `AI_003_Fighters` head, so the `ai[3]` idle counter must tick for
    /// them (`NPC.cs:57776-57777` flag10; neither is in a moan list).
    #[test]
    fn p00275_stardust_shooters_tick_the_ai3_counter() {
        use crate::npc::NpcKind;
        for kind in [NpcKind::StardustSpiderBig, NpcKind::StardustSoldier] {
            assert!(fighter_walker_kind(kind), "{kind:?} ticks the ai[3] counter");
        }
        for npc_type in [409, 411] {
            assert_eq!(
                fighter_idle_counter(npc_type, 0.0, 0.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
                1.0,
                "type {npc_type}: idle under the cap increments"
            );
            // `:57791-57794`: flag10 freezes the counter while `ai[2] > 0`.
            assert_eq!(
                fighter_idle_counter(npc_type, 1.0, 5.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
                5.0,
                "type {npc_type}: the stop state freezes the counter"
            );
        }
    }

    /// A09-0040 — the Martian officer (383), engineer (386) and zapper
    /// (389) ride `update_skeleton` -> `fighter_ai3_tail_rng`, whose chase
    /// gate reads `ai[3] < 60` (`NPC.cs:58014`). None sits in the
    /// `:57760-57795` flag10 switch (or flag9 `:57755`), so the idle
    /// counter (`:57797-57826`) must tick pre-AI for them even while
    /// `ai[2] > 0`.
    #[test]
    fn a09_0040_martian_officer_engineer_zapper_tick_the_ai3_counter() {
        use crate::npc::NpcKind;
        for kind in [
            NpcKind::MartianOfficer,
            NpcKind::MartianEngineer,
            NpcKind::GigaZapper,
        ] {
            assert!(fighter_walker_kind(kind), "{kind:?} ticks the ai[3] counter");
        }
        for npc_type in [383, 386, 389] {
            assert_eq!(
                fighter_idle_counter(npc_type, 0.0, 0.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
                1.0,
                "type {npc_type}: idle under the cap increments"
            );
            // Not in flag10: `ai[2] > 0` does not freeze the counter.
            assert_eq!(
                fighter_idle_counter(npc_type, 5.0, 0.0, 0.0, 0.0, 1, 100.0, 100.0, false, false).ai3,
                1.0,
                "type {npc_type}: ai[2] > 0 does not freeze the counter"
            );
        }
    }

    /// S1-E-21e — `fighter_not_discouraged`'s table
    /// (`NPC.cs:60995-61025`): the `:60997` condition, the switch's
    /// case-list / critter-set default and the `:61024` early-exit tail.
    /// The excluded moan types are NOT discouraged even by day above the
    /// surface — the Lead-review witness.
    #[test]
    fn s1_e_21e_the_not_discouraged_gate_follows_the_c_table() {
        // A plain scene: no eclipse, no statue, above the surface (y 100 <
        // surface 800), no graveyard, no events, ai[1]/ai[2] at 0. Only
        // `day` varies unless a case overrides.
        let gate = |npc_type: i32, day: bool| {
            fighter_not_discouraged(
                npc_type, 100.0, 800.0, false, day, false, false, false, 0, false, 0.0, 0.0,
            )
        };
        // The zombie 3 / skeleton 21: the condition holds by day, the
        // switch's default returns CritterThatCanTurnOnPlayers (false for
        // both) — discouraged; night opens the gate.
        for t in [3, 21] {
            assert!(!gate(t, true), "type {t}: day above surface discourages");
            assert!(gate(t, false), "type {t}: night is not discouraged");
        }
        // The five live scene terms each open the gate by day (`:60997`).
        assert!(fighter_not_discouraged(3, 100.0, 800.0, true, true, false, false, false, 0, false, 0.0, 0.0)); // eclipse
        assert!(fighter_not_discouraged(3, 100.0, 800.0, false, true, true, false, false, 0, false, 0.0, 0.0)); // statue
        assert!(fighter_not_discouraged(3, 900.0, 800.0, false, true, false, false, false, 0, false, 0.0, 0.0)); // below surface
        assert!(fighter_not_discouraged(3, 100.0, 800.0, false, true, false, true, false, 0, false, 0.0, 0.0)); // graveyard
        // THE EXCLUDED MOAN TYPES (`:60997`'s unconditional list): the
        // condition fails, the tail returns TRUE — not discouraged even on
        // a plain day above the surface. The mummies 78-80/630 ride moan
        // arm 3, the face monster 181 arm 6, 110/31/77/291-296 arm 1.
        for t in [31, 77, 78, 79, 80, 110, 181, 291, 292, 293, 294, 295, 296, 630] {
            assert!(gate(t, true), "excluded type {t}: not discouraged by day");
        }
        // The event terms: each fails the condition for its own ids BY
        // DAY (where the plain scene otherwise discourages them — the
        // same ids without their event assert false below).
        assert!(fighter_not_discouraged(343, 100.0, 800.0, false, true, false, false, true, 0, false, 0.0, 0.0)); // snow moon
        assert!(fighter_not_discouraged(26, 100.0, 800.0, false, true, false, false, false, 1, false, 0.0, 0.0)); // goblin invasion
        assert!(fighter_not_discouraged(212, 100.0, 800.0, false, true, false, false, false, 3, false, 0.0, 0.0)); // pirate invasion
        assert!(fighter_not_discouraged(381, 100.0, 800.0, false, true, false, false, false, 4, false, 0.0, 0.0)); // martian invasion
        assert!(fighter_not_discouraged(163, 100.0, 800.0, false, true, false, false, false, 0, true, 0.0, 0.0)); // don't starve
        // …and the same ids WITHOUT their event fall to the default arm
        // (false — none is in the critter set): the day gate applies.
        for t in [26, 212, 381, 163, 343] {
            assert!(!gate(t, true), "type {t} without its event: day discourages");
        }
        // The 631 `ai[2]` arm and the 411 `ai[1]` band (`:60997`), by day
        // so the term is the only difference.
        assert!(fighter_not_discouraged(631, 100.0, 800.0, false, true, false, false, false, 0, false, 0.0, 1.0));
        assert!(!fighter_not_discouraged(631, 100.0, 800.0, false, true, false, false, false, 0, false, 0.0, 0.0));
        assert!(fighter_not_discouraged(411, 100.0, 800.0, false, true, false, false, false, 0, false, 200.0, 0.0)); // >= 180
        assert!(fighter_not_discouraged(411, 100.0, 800.0, false, true, false, false, false, 0, false, 50.0, 0.0)); // < 90
        assert!(!fighter_not_discouraged(411, 100.0, 800.0, false, true, false, false, false, 0, false, 100.0, 0.0)); // in-band
        // The switch's default: a critter-set member returns TRUE by day
        // (`NPCID.cs:4781`), the case-listed and 528-532 types break to
        // the tail's TRUE.
        assert!(gate(299, true), "the critter set returns true");
        assert!(gate(425, true), "the case list breaks to true");
        assert!(gate(528, true), "the 528-532 break arm");
    }

    /// W4-f2 — `IdleSounds`' else-if chain (`NPC.cs:91343-91470`, all 32
    /// arms): a matching type consumes its gate roll, then (on a hit) the
    /// style roll, then the play's case-29 pitch draw — in that order, on
    /// the caller's stream. Seed 146 draws 0 on every gate (the derived
    /// witness seed); the `play` stand-in consumes the one
    /// `Next(-10, 11)` pitch like `play_fighter_moan`'s case-29 path.
    #[test]
    fn w4_f2_idle_sounds_the_first_ten_arms_draw_in_the_c_order() {
        use tr_core::UnifiedRandom;
        // (type, wet, gate N, style roll range or None for a pinned style,
        //  expected style) — the C#'s arms 1-10 in chain order.
        let arms: &[(i32, bool, i32, Option<(i32, i32)>, i32)] = &[
            (239, false, 900, Some((24, 26)), 25),
            (240, false, 900, Some((24, 26)), 25),
            (62, false, 700, Some((26, 30)), 28),
            (156, false, 700, Some((26, 30)), 28),
            (177, false, 600, Some((30, 32)), 31),
            (226, false, 800, None, 32),
            (153, false, 1000, None, 33),
            (63, true, 1000, Some((34, 36)), 35),
            (64, true, 1000, Some((34, 36)), 35),
            (103, true, 1000, Some((34, 36)), 35),
            (198, false, 1000, Some((36, 38)), 37),
            (199, false, 1000, Some((36, 38)), 37),
            (170, false, 600, Some((38, 41)), 39),
            (180, false, 600, Some((38, 41)), 39),
            (171, false, 600, Some((38, 41)), 39),
            (250, false, 700, Some((41, 44)), 42),
            (580, false, 800, None, 44),
            // Batch 2 — arms 11-20 (`:91383-91422`).
            (582, false, 800, None, 44),
            (581, false, 800, Some((44, 47)), 45),
            (508, false, 800, None, 44),
            (509, false, 800, Some((44, 47)), 45),
            (494, false, 600, None, 47),
            (467, false, 700, Some((48, 50)), 49),
            (468, false, 700, Some((50, 53)), 51),
            (288, false, 400, Some((53, 55)), 54),
            (524, false, 700, Some((55, 57)), 56),
            (525, false, 700, Some((55, 57)), 56),
            (526, false, 700, Some((55, 57)), 56),
            (527, false, 700, Some((55, 57)), 56),
            (496, false, 600, Some((57, 59)), 58),
            (497, false, 600, Some((57, 59)), 58),
            // Batch 3 — arms 21-30 (`:91423-91462`).
            (389, false, 800, Some((59, 61)), 60),
            (471, false, 600, Some((61, 63)), 62),
            (482, false, 600, Some((63, 66)), 64),
            (388, false, 700, Some((66, 69)), 67),
            (520, false, 800, Some((69, 73)), 71),
            (477, false, 600, None, 73),
            (258, false, 700, Some((74, 78)), 76),
            (252, false, 700, None, 78),
            (469, false, 700, Some((79, 81)), 80),
            (253, false, 700, Some((81, 84)), 82),
            (82, false, 700, Some((81, 84)), 82),
            // Batch 4 — arms 31-32 (`:91463-91470`), the chain's tail.
            // The 498-506 C# range (`type >= 498 && type <= 506`, NPC.cs:91463)
            // is rowed for every type, interior included.
            (498, false, 600, Some((84, 86)), 85),
            (499, false, 600, Some((84, 86)), 85),
            (500, false, 600, Some((84, 86)), 85),
            (501, false, 600, Some((84, 86)), 85),
            (502, false, 600, Some((84, 86)), 85),
            (503, false, 600, Some((84, 86)), 85),
            (504, false, 600, Some((84, 86)), 85),
            (505, false, 600, Some((84, 86)), 85),
            (506, false, 600, Some((84, 86)), 85),
            (391, false, 700, Some((86, 87)), 86),
        ];
        // Seed set pinning every gate constant and style-range edge
        // (`NPC.cs:91343-91467`):
        // * 146 passes every gate (first sample 0.000339) and lands mid-style
        //   (second sample 0.656);
        // * 6166/1350 pass every gate with second samples 0.037 / 0.932 —
        //   the low/high edges of every `Next(lo, hi)` range;
        // * 0 fails every gate (0.726);
        // * 592/4583/2175/971/10982 sit between the gate thresholds
        //   1/400, 1/600, 1/700, 1/800, 1/900 and 1/1000, so a changed
        //   modulus flips the gate outcome against the witness.
        const SEEDS: [i32; 9] = [146, 6166, 1350, 0, 592, 4583, 2175, 971, 10982];
        for &(ty, wet, gate, style_roll, style) in arms {
            for seed in SEEDS {
                let mut rng = UnifiedRandom::new(seed);
                let mut witness = UnifiedRandom::new(seed);
                let gate_roll = witness.next_max(gate);
                let expected: Vec<(u32, i32)> = if gate_roll == 0 {
                    let expected_style = match style_roll {
                        Some((lo, hi)) => witness.next_range(lo, hi),
                        None => style,
                    };
                    // The case-29 play's one pitch draw (the guard is free
                    // headless — the fresh-slot table, the E21e precedent).
                    let _ = witness.next_range(-10, 11);
                    vec![(29, expected_style)]
                } else {
                    Vec::new()
                };
                let mut plays: Vec<(u32, i32)> = Vec::new();
                idle_sounds(ty, wet, 0.0, &mut rng, &mut |case, st, r| {
                    plays.push((case, st));
                    // The case-29 play's one pitch draw (the guard is free
                    // headless — the fresh-slot table, the E21e precedent).
                    let _ = r.next_range(-10, 11);
                });
                assert_eq!(plays, expected, "type {ty} seed {seed}: gate {gate}");
                assert_eq!(rng.peek(), witness.peek(), "type {ty} seed {seed}: gate+style+pitch");
            }
        }
    }

    /// W4-f2 — the chain's draw-free paths: the shimmer head gate
    /// (`:91341`), a failed gate (ONE draw, the else-if falls out — no
    /// later arm's roll runs), the dry wet-trio fall-through (`:91363`'s
    /// `base.wet` term is inside the condition), and an unlisted type
    /// (zero draws — no arm's type test matches).
    #[test]
    fn w4_f2_idle_sounds_the_gates_and_fall_throughs_draw_nothing_extra() {
        use tr_core::UnifiedRandom;
        // The shimmer gate wraps the whole chain — zero draws.
        let mut rng = UnifiedRandom::new(146);
        let peek = rng.peek();
        let mut plays = 0;
        idle_sounds(239, false, 1.0, &mut rng, &mut |_, _, _| plays += 1);
        assert_eq!(plays, 0);
        assert_eq!(rng.peek(), peek, "the shimmer head gate draws nothing");
        // A failed gate: seed 1 draws 223 on Next(900) — ONE draw, no play,
        // and the else-if chain ends (no later arm's roll for type 239).
        let mut rng = UnifiedRandom::new(1);
        let mut witness = UnifiedRandom::new(1);
        let g = witness.next_max(900);
        assert_ne!(g, 0, "the witness seed's gate must fail");
        let mut plays = 0;
        idle_sounds(239, false, 0.0, &mut rng, &mut |_, _, _| plays += 1);
        assert_eq!(plays, 0);
        assert_eq!(rng.peek(), witness.peek(), "the failed gate's one draw only");
        // The dry 63/64/103 trio: the wet term fails INSIDE arm 6's
        // condition; no later arm names those types — zero draws.
        for ty in [63, 64, 103] {
            let mut rng = UnifiedRandom::new(146);
            let peek = rng.peek();
            let mut plays = 0;
            idle_sounds(ty, false, 0.0, &mut rng, &mut |_, _, _| plays += 1);
            assert_eq!(plays, 0, "dry type {ty}");
            assert_eq!(rng.peek(), peek, "dry type {ty}: the chain falls out");
        }
        // An unlisted type (the zombie 3): no arm matches — zero draws.
        let mut rng = UnifiedRandom::new(146);
        let peek = rng.peek();
        let mut plays = 0;
        idle_sounds(3, false, 0.0, &mut rng, &mut |_, _, _| plays += 1);
        assert_eq!(plays, 0);
        assert_eq!(rng.peek(), peek, "an unlisted type draws nothing");
    }

    /// W4-f2 — the case-29 bank rows this wave registers: every
    /// IdleSounds style 24-87 resolves to its `Zombie_<style>` asset at
    /// the ×0.5 band (`LegacySoundPlayer.cs:1009-1011`), and the asset
    /// table names each slot (the `zombie_asset` arms).
    #[test]
    fn w4_f2_the_idle_case29_slots_resolve_the_bank() {
        for style in 24u32..=87 {
            let voice = critter_legacy_voice(
                29,
                style,
                &mut |_, _| 0,
                &|_| false,
            )
            .expect("a free slot plays");
            assert_eq!(voice.slot, style as usize);
            assert_eq!(voice.volume_mult, 0.5, "the 24-87 band is x0.5");
            assert_eq!(voice.pitch, 0.0, "the forced 0 pitch roll");
            // The asset name is the slot's own file — the Zombie_0
            // fallback would mean a missing `zombie_asset` arm.
            assert_ne!(voice.asset, "Zombie_0", "style {style} has no asset arm");
        }
        assert_eq!(zombie_asset(24), "Zombie_24");
        assert_eq!(zombie_asset(87), "Zombie_87");
        // AUDIT-4 c0151-c0157 — the full 131-entry SoundZombie bank: the
        // previously missing slots 9/20/105/121-125 name their own asset
        // instead of falling into the Zombie_0 fallback (Pigron style 9,
        // type-378 style 124).
        for slot in [9usize, 20, 105, 121, 122, 123, 124, 125] {
            let expected = format!("Zombie_{slot}");
            assert_eq!(zombie_asset(slot), expected.as_str(), "slot {slot}");
        }
        assert_eq!(zombie_asset(9), "Zombie_9");
        assert_eq!(zombie_asset(124), "Zombie_124");
        // AUDIT-4 c0154 — a Style outside the 131-entry SoundZombie bank is
        // the C# out-of-range index (`LegacySoundPlayer.cs:1141`/`:1041`)
        // throwing into the outer catch -> null BEFORE any pitch draw.
        for (case, style) in [(29u32, 131u32), (29, 500), (32, 131), (32, 200)] {
            let mut state = Rolls::new();
            assert!(
                critter_legacy_voice(
                    case,
                    style,
                    &mut signed_roll(&mut state, &|_, _, _| Some(0)),
                    &|_| false,
                )
                .is_none(),
                "case {case} style {style} is outside SoundZombie[131]"
            );
            assert_eq!(state.calls, 0, "case {case} style {style}: no draw");
        }
        // The busy-slot guard refuses BEFORE the pitch draw (the case-29
        // contract the idle plays inherit).
        let mut state = Rolls::new();
        assert!(
            critter_legacy_voice(29, 25, &mut signed_roll(&mut state, &|_, _, _| Some(0)), &|s| s
                == 25)
            .is_none(),
            "a busy idle slot blocks the cue"
        );
        assert_eq!(state.calls, 0, "the guard precedes the pitch draw");
    }

    /// W4-f2 — the water-collision entry quartet (`NPC.cs:94404`/
    /// `:94421`/`:94437`/`:94454`): a dry→wet edge arms `wetCount` 10 and
    /// plays the per-liquid style (shimmer 4 / honey 1 / water 0 / lava
    /// 1). The pass draws NOTHING itself (the case-19 pitch rides inside
    /// the caller's play); the `play` stand-in records the style.
    #[test]
    fn w4_f2_water_collision_the_entry_quartet_plays_the_per_liquid_style() {
        // (shimmer_now, honey_now, lava, expected style) — a plain
        // ground kind (type 3, aiStyle 3, gravity) passes every gate.
        for &(shimmer, honey, lava, style) in &[
            (true, false, false, 4),
            (false, true, false, 1),
            (false, false, false, 0),
            (false, false, true, 1),
        ] {
            let mut st = WaterWetState::default();
            let mut plays: Vec<i32> = Vec::new();
            water_collision_sounds(
                3, 3, 0.0, false, &mut st,
                true, honey, shimmer, lava,
                &mut |s| plays.push(s),
            );
            assert_eq!(plays, vec![style], "shimmer={shimmer} honey={honey} lava={lava}");
            assert_eq!(st.wet_count, 10, "the entry arms the cooldown");
            assert!(st.wet, "the entry sets wet");
            // The pass itself is draw-free (no rng parameter at all).
        }
    }

    /// W4-f2 — the water-collision exit quartet (`NPC.cs:94502`/
    /// `:94519`/`:94535`/`:94552`): a wet→dry edge reads the OLD
    /// per-liquid latches (shimmer 5 / honey 1 / water 0 / lava 1) and
    /// arms the cooldown; the tail then clears the latches.
    #[test]
    fn w4_f2_water_collision_the_exit_quartet_reads_the_old_latches() {
        for &(lava_wet, shimmer_wet, honey_wet, style) in &[
            (false, true, false, 5),
            (false, false, true, 1),
            (false, false, false, 0),
            (true, false, false, 1),
        ] {
            let mut st = WaterWetState {
                wet: true,
                wet_count: 0,
                lava_wet,
                honey_wet,
                shimmer_wet,
                vx: 4.0,
            };
            let mut plays: Vec<i32> = Vec::new();
            water_collision_sounds(
                3, 3, 0.0, false, &mut st,
                false, false, false, false,
                &mut |s| plays.push(s),
            );
            assert_eq!(plays, vec![style], "lava={lava_wet} shimmer={shimmer_wet} honey={honey_wet}");
            assert_eq!(st.wet_count, 10);
            assert!(!st.wet, "the exit clears wet");
            assert_eq!(st.vx, 2.0, ":94462's halving (e9b union, research/94 §9)");
            // The tail clears the latches on the dry state + ticks down.
            water_collision_tail(&mut st);
            assert!(!st.lava_wet && !st.honey_wet && !st.shimmer_wet);
            assert_eq!(st.wet_count, 9);
        }
    }

    /// W4-f2 — the water-collision gates: the never-wet head (`:94338`)
    /// zeroes the cooldown and forces lava false; the `wetCount != 0`
    /// cooldown suppresses the play; the noGravity/kind exclusion gates
    /// block the cue; the exit-lava gate drops the `type != 147` term
    /// its entry twin carries (`:94452` vs `:94550`); the exit-WATER gate
    /// (`:94533`) drops it too — the reconcile's second quirk pin.
    #[test]
    fn w4_f2_water_collision_the_gates_block_and_the_lava_quirk() {
        // The never-wet head: aiStyle 21 (the Blazing Wheel) — wetCount
        // zeroed, no play even on a wet overlap.
        let mut st = WaterWetState { wet_count: 5, ..Default::default() };
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(72, 21, 0.0, false, &mut st, true, false, false, true, &mut |s| plays.push(s));
        assert!(plays.is_empty(), "the never-wet head plays nothing");
        assert_eq!(st.wet_count, 0, "the head zeroes the cooldown");
        // The cooldown: a wet entry with wetCount != 0 plays nothing.
        let mut st = WaterWetState { wet_count: 3, ..Default::default() };
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(3, 3, 0.0, false, &mut st, true, false, false, false, &mut |s| plays.push(s));
        assert!(plays.is_empty(), "the cooldown suppresses the entry");
        assert!(st.wet, "wet still sets");
        // The noGravity exclusion: a floating kind plays no water cue.
        let mut st = WaterWetState::default();
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(3, 3, 0.0, true, &mut st, true, false, false, false, &mut |s| plays.push(s));
        assert!(plays.is_empty(), "noGravity blocks the water gate");
        // The type-615 override: it plays despite noGravity.
        let mut st = WaterWetState::default();
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(615, 0, 0.0, true, &mut st, true, false, false, false, &mut |s| plays.push(s));
        assert_eq!(plays, vec![0], "the 615 override plays water");
        // The lava quirk: type 147 (`NPCID.IceSlime`, NPCID.cs:11365) —
        // the ENTRY lava gate (`NPC.cs:94452`) carries `type != 147`
        // (blocks), the EXIT lava gate (`:94550`) drops it (plays).
        // Entry: lava overlap, dry→wet, aiStyle 0 so ONLY the 147 term
        // differs (aiStyle 1 is excluded by every gate).
        let mut st = WaterWetState::default();
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(147, 0, 0.0, false, &mut st, true, false, false, true, &mut |s| plays.push(s));
        assert!(plays.is_empty(), "the entry lava gate blocks type 147 at aiStyle 0");
        // Control: a plain kind (type 3) at aiStyle 0 plays the lava cue,
        // so the refusal above is the `type != 147` term alone.
        let mut st = WaterWetState::default();
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(3, 0, 0.0, false, &mut st, true, false, false, true, &mut |s| plays.push(s));
        assert_eq!(plays, vec![1], "the aiStyle-0 control plays the lava entry");
        // Exit: type 147 with aiStyle 0 (so only the 147 term differs),
        // lavaWet latched — the exit gate plays.
        let mut st = WaterWetState { wet: true, lava_wet: true, ..Default::default() };
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(147, 0, 0.0, false, &mut st, false, false, false, false, &mut |s| plays.push(s));
        assert_eq!(plays, vec![1], "the exit lava gate drops the 147 term");
        // W4-f2 reconcile (research/94 §6) — the SECOND quirk: the
        // exit-WATER gate (`:94533`) drops 147 too (the entry twin
        // `:94435` carries it). Entry: type 147 @ aiStyle 0, water
        // overlap — the entry gate blocks.
        let mut st = WaterWetState::default();
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(147, 0, 0.0, false, &mut st, true, false, false, false, &mut |s| plays.push(s));
        assert!(plays.is_empty(), "the entry water gate blocks type 147");
        // Exit: the same body leaves the water — the exit gate plays.
        let mut st = WaterWetState { wet: true, ..Default::default() };
        let mut plays: Vec<i32> = Vec::new();
        water_collision_sounds(147, 0, 0.0, false, &mut st, false, false, false, false, &mut |s| plays.push(s));
        assert_eq!(plays, vec![0], "the exit water gate drops the 147 term");
    }

    /// W4-f2 doc-sweep (research/94 §8a) — `NPC.cs:94464-94467`: the
    /// type-620 exit jump fires ONLY for 620 with the target centre
    /// STRICTLY above the body's centre (the −8 velocity.Y delta); any
    /// other type, an equal centre or a below-target draws the zero.
    #[test]
    fn w4_f2_the_goblin_shark_exit_jump_is_type_and_height_gated() {
        // 620, target above (smaller Y): the −8 leap.
        assert_eq!(water_exit_jump(620, 100.0, 200.0), -8.0);
        // Equal centres: the strict `<` refuses.
        assert_eq!(water_exit_jump(620, 200.0, 200.0), 0.0);
        // Target below: no leap.
        assert_eq!(water_exit_jump(620, 300.0, 200.0), 0.0);
        // Any other type: nothing, whatever the heights (the census is
        // the single 620 row — the BloodEel 621 / BloodSquid 619
        // neighbours do NOT jump).
        assert_eq!(water_exit_jump(619, 100.0, 200.0), 0.0);
        assert_eq!(water_exit_jump(621, 100.0, 200.0), 0.0);
        assert_eq!(water_exit_jump(3, 100.0, 200.0), 0.0);
        // The default-invalid target centre (0,0) is ABOVE any positive
        // body centre — the C# reads it raw (the empress precedent).
        assert_eq!(water_exit_jump(620, 0.0, 200.0), -8.0);
    }

    /// W4-f2 closeout (e9b tail union, research/94 §10) — case 65
    /// (`LegacySoundPlayer.cs:1393-1413`): the Queen Slime moan's slot
    /// pick is `Next(115, 118)` behind the 115/116/117 playing guards;
    /// ×0.5, NO pitch draw. The guards refuse BEFORE the slot draw.
    #[test]
    fn w4_f2_the_case65_moan_picks_115_118_behind_the_guards() {
        // A hitting slot roll (lo=115): the pick lands the rolled slot,
        // ×0.5, pitch 0 — exactly ONE roll call.
        let mut calls = 0u32;
        let voice = critter_legacy_voice(
            65,
            0,
            &mut |lo, hi| {
                calls += 1;
                assert_eq!((lo, hi), (115, 118), "the slot window");
                lo + 1 // slot 116
            },
            &|_| false,
        )
        .expect("the guards clear");
        assert_eq!(calls, 1, "the slot pick is the only draw");
        assert_eq!(voice.slot, 116);
        assert_eq!(voice.asset, "Zombie_116");
        assert_eq!(voice.volume_mult, 0.5);
        assert_eq!(voice.pitch, 0.0, "case 65 sets Volume/Pan only");
        // Each playing guard refuses BEFORE any draw.
        for busy in [115usize, 116, 117] {
            let mut calls = 0u32;
            let v = critter_legacy_voice(
                65,
                0,
                &mut |_, _| {
                    calls += 1;
                    0
                },
                &|slot| slot == busy,
            );
            assert!(v.is_none(), "slot {busy} playing refuses");
            assert_eq!(calls, 0, "the guard precedes the draw");
        }
    }

    /// F135 c0013 — `NPC.TryRemovingWaterPerishableEffects`
    /// (`NPC.cs:94560-94584`, called at `:94364-94367`): the fire debuffs
    /// 24/323 drop only outside lava, 120 Stinky always, both only when
    /// `Main.netMode != 1`.
    #[test]
    fn water_collision_effects_strip_the_water_perishable_buffs() {
        use crate::npc_buffs::NpcBuffs;
        // Not in lava: 24 / 323 / 120 are all removed.
        for buff in [24, 323, 120] {
            let mut b = NpcBuffs::default();
            b.add_buff(buff, 100);
            assert!(b.has_buff(buff));
            try_removing_water_perishable_effects(&mut b, false, 0);
            assert!(!b.has_buff(buff), "buff {buff} removed out of lava");
        }
        // In lava: the fire pair survives, Stinky still goes.
        for buff in [24, 323] {
            let mut b = NpcBuffs::default();
            b.add_buff(buff, 100);
            try_removing_water_perishable_effects(&mut b, true, 0);
            assert!(b.has_buff(buff), "buff {buff} kept in lava");
        }
        let mut b = NpcBuffs::default();
        b.add_buff(120, 100);
        try_removing_water_perishable_effects(&mut b, true, 0);
        assert!(!b.has_buff(120), "Stinky removed even in lava");
        // Client (`netMode == 1`): both blocks return early.
        for buff in [24, 323, 120] {
            let mut b = NpcBuffs::default();
            b.add_buff(buff, 100);
            try_removing_water_perishable_effects(&mut b, false, 1);
            assert!(b.has_buff(buff), "buff {buff} kept on the client");
        }
    }

    /// F135 c0013 — the full `Collision_WaterCollision` body
    /// (`NPC.cs:94379-94555`): every wet-edge arm spawns its `Dust.NewDust`
    /// burst (with the shimmer `Main.rand.Next(6)` colour pick per particle)
    /// BEFORE the case-19 play on the same stream, and the colliding flag
    /// runs the water-perishable strip.
    #[test]
    fn water_collision_effects_replay_the_dust_bursts_on_the_shared_stream() {
        use tr_core::particles::{dust_water, Color, DustPool, SpawnCtx};
        use tr_core::UnifiedRandom;
        let world = tr_core::World::new("wc".into(), 80, 80);
        let ctx = SpawnCtx {
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        // (label, shimmer, honey, lava, exit, expected style, expected dust
        //  type, count, shimmer colour draws) — the four liquids on both
        // edges (`NPC.cs:94373-94555`); `water_style = 0` ->
        // `Dust.dustWater() == 33`.
        let rows: &[(&str, bool, bool, bool, bool, i32, i32, usize, bool)] = &[
            ("entry_water", false, false, false, false, 0, 33, 30, false),
            ("exit_water", false, false, false, true, 0, 33, 30, false),
            ("entry_honey", false, true, false, false, 1, 152, 10, false),
            ("exit_honey", false, true, false, true, 1, 152, 10, false),
            ("entry_shimmer", true, false, false, false, 4, 308, 30, true),
            ("exit_shimmer", true, false, false, true, 5, 308, 30, true),
            ("entry_lava", false, false, true, false, 1, 35, 10, false),
            ("exit_lava", false, false, true, true, 1, 35, 10, false),
        ];
        for &(label, shimmer, honey, lava, exit, style, dtype, count, shimmer_col) in rows {
            let mut state = if exit {
                WaterWetState {
                    wet: true,
                    lava_wet: lava,
                    honey_wet: honey,
                    shimmer_wet: shimmer,
                    wet_count: 0,
                    vx: 4.0,
                }
            } else {
                WaterWetState {
                    lava_wet: lava,
                    ..Default::default()
                }
            };
            let mut pool = DustPool::with_slots(64);
            let mut buffs = crate::npc_buffs::NpcBuffs::default();
            buffs.add_buff(24, 100); // the strip also rides the full body
            let mut rng = UnifiedRandom::new(99);
            let mut plays: Vec<i32> = Vec::new();
            {
                let mut env = WaterCollisionEnv {
                    dust: &mut pool,
                    ctx: &ctx,
                    world: &world,
                    rng: &mut rng,
                    water_style: 0,
                    x: 100.0,
                    y: 100.0,
                    width: 20,
                    height: 30,
                    buffs: &mut buffs,
                    net_mode: 0,
                };
                water_collision_sounds_with_effects(
                    3, 0, 0.0, false, &mut state,
                    !exit, honey, shimmer, lava,
                    &mut env,
                    &mut |style, r| {
                        plays.push(style);
                        // The case-19 pitch draw rides the same stream
                        // after the burst (the caller's play contract):
                        // styles 4/5 (shimmer) draw `Next(-20, 1)`
                        // (`LegacySoundPlayer.cs:884`), the rest
                        // `Next(-10, 11)` (`:888`).
                        let _ = if style == 4 || style == 5 {
                            r.next_range(-20, 1)
                        } else {
                            r.next_range(-10, 11)
                        };
                    },
                );
            }
            assert_eq!(plays, vec![style], "{label}: cue style");
            // `:94351-94357`: a shimmer contact also adds buff 353 when
            // netMode != 1 (c0185).
            assert_eq!(
                buffs.has_buff(353),
                shimmer,
                "{label}: shimmer adds buff 353 (TryAddingRepeatedBuff)"
            );
            if !exit {
                if lava {
                    assert!(buffs.has_buff(24), "{label}: in lava On Fire stays");
                } else {
                    assert!(!buffs.has_buff(24), "{label}: the wet strip removed On Fire");
                }
            } else {
                assert!(buffs.has_buff(24), "{label}: no flag on the exit edge");
            }
            // The dust burst: `count` active particles of `dtype`.
            let active: Vec<_> = pool.slots().iter().filter(|d| d.active).collect();
            assert_eq!(active.len(), count, "{label}: burst size");
            assert!(active.iter().all(|d| d.dust_type == dtype), "{label}: dust type");
            assert!(active.iter().all(|d| d.no_gravity), "{label}: noGravity");
            assert!(
                active.iter().all(|d| d.alpha == if shimmer { 0 } else { 100 }),
                "{label}: alpha"
            );
            assert_eq!(dust_water(0), 33);
            if matches!(label, "entry_lava" | "exit_lava") {
                assert_eq!(active[0].velocity.y, -2.0, "{label}: -0.5 NewDust pin then -1.5");
            }
            // The stream replay: per particle the `Dust.NewDust` draws
            // (`width + 12 - 4` and `24 - 4` position picks, two velocity
            // rolls, the frame-row `Next(3)`, the scale roll), then the
            // shimmer `Next(6)` colour; finally the pitch draw.
            let mut witness = UnifiedRandom::new(99);
            let mut colors = Vec::new();
            for _ in 0..count {
                witness.next_max(20 + 12 - 4); // width + 12 - 4 = 28
                witness.next_max(24 - 4); // height 24 - 4 = 20
                witness.next_range(-20, 21);
                witness.next_range(-20, 21);
                witness.next_max(3);
                witness.next_range(-20, 21);
                if shimmer_col {
                    let roll = witness.next_max(6);
                    colors.push(match roll {
                        0 => Color::new(255, 255, 210, 255),
                        1 => Color::new(190, 245, 255, 255),
                        2 => Color::new(255, 150, 255, 255),
                        _ => Color::new(190, 175, 255, 255),
                    });
                }
            }
            let _ = if style == 4 || style == 5 {
                witness.next_range(-20, 1) // the case-19 shimmer pitch
            } else {
                witness.next_range(-10, 11) // the case-19 default pitch
            };
            if shimmer_col {
                for (i, want) in colors.iter().enumerate() {
                    assert_eq!(pool.slot(i).color, *want, "{label}: particle {i} colour");
                }
            }
            assert_eq!(rng, witness, "{label}: dust burst + colour + pitch stream");
        }
        // `:94354`: the shimmer buff add is gated on `Main.netMode != 1`.
        let mut state = WaterWetState::default();
        let mut pool = DustPool::with_slots(64);
        let mut buffs = crate::npc_buffs::NpcBuffs::default();
        let mut rng = UnifiedRandom::new(7);
        {
            let mut env = WaterCollisionEnv {
                dust: &mut pool,
                ctx: &ctx,
                world: &world,
                rng: &mut rng,
                water_style: 0,
                x: 100.0,
                y: 100.0,
                width: 20,
                height: 30,
                buffs: &mut buffs,
                net_mode: 1,
            };
            water_collision_sounds_with_effects(
                3, 0, 0.0, false, &mut state,
                true, false, true, false,
                &mut env,
                &mut |_, _| {},
            );
        }
        assert!(!buffs.has_buff(353), "netMode 1 skips the shimmer buff");
    }
}
