//! `LegacySoundPlayer.PlaySound` attenuation, the 3D-audio half of M6-3DAUDIO.
//!
//! Everything here is pure maths so it can be unit-tested without an audio device;
//! `audio.rs` turns the result into a rodio source. The port follows
//! `decompiled/Terraria/Audio/LegacySoundPlayer.cs` line by line — the C# line
//! numbers are quoted on every rule that is not self-evident.

/// `LegacySoundPlayer.SoundAttenuationDistance` (`LegacySoundPlayer.cs:160`).
pub const SOUND_ATTENUATION_DISTANCE: f32 = 2500.0;

/// `Main.MaxWorldViewSize.X` (`Main.cs:758`/`:762`); the pan denominator is half of it
/// (`LegacySoundPlayer.cs:395`).
pub const MAX_WORLD_VIEW_WIDTH: f32 = 1920.0;

/// `LegacySoundPlayer.DoesSoundScaleWithAmbientVolume` (`LegacySoundPlayer.cs:1451`).
///
/// These sounds are ambience (wind, rain, critters, thunder, …) and follow
/// `Main.ambientVolume` instead of `Main.soundVolume`.
pub fn does_sound_scale_with_ambient_volume(sound_type: u32) -> bool {
    matches!(
        sound_type,
        30 | 31 | 32 | 33 | 34 | 35 | 39 | 43 | 44 | 45 | 46 | 67 | 68 | 69
    )
}

/// The audible result of `LegacySoundPlayer.PlaySound`: `volume` is the final gain
/// (already scaled by the volume slider and `volumeScale`) and `pan` is the XNA
/// `-1` (left) .. `1` (right) stereo placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    pub volume: f32,
    pub pan: f32,
    /// `SoundEffectInstance.Pitch` — the per-family roll's result
    /// (`LegacySoundPlayer.cs:450`/`:613-626` + `SoundStyle.GetRandomPitch`).
    pub pitch: f32,
}

/// Parameters the caller supplies for one sound; mirrors the `Main` state the C#
/// reads while attenuating.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    /// `Main.Camera.Center` in world pixels.
    pub camera_center: (f32, f32),
    /// `Main.soundVolume` (0..1).
    pub sound_volume: f32,
    /// `Main.ambientVolume` (0..1).
    pub ambient_volume: f32,
    /// `FocusHelper.QuietAmbientSounds`.
    pub quiet_ambient_sounds: bool,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `WorldGen.isGeneratingOrLoadingWorld` — the `LegacySoundPlayer`
    /// position-walk's first guard (`LegacySoundPlayer.cs:382`): a sound at
    /// world coordinates during generation/loading returns `null`. The port
    /// is always `false` outside the worldgen worker, which never plays.
    pub generating_or_loading: bool,
    /// The dedicated-server process (`Main.dedServ`,
    /// `LegacySoundPlayer.cs:365-368`; the port's headless host — `NetRole::Host`
    /// with no local player, where `Main.netMode == 2` also holds): `PlaySound`
    /// returns null before the volume check, the `-1` sentinel arm and the
    /// positioned-walk `netMode == 2` guard (`:386-389`).
    pub server: bool,
}

/// `Main.Ambience`'s per-loop tick (`Main.cs:13739-13782`) + the
/// `LegacySoundPlayer` case-34/35 volume math (`:376-397` attenuation walk,
/// `:419-422` ambient scaling, `:1256-1319` strength/50 × the 0.2/0.65
/// multiplier × `(1 - shimmerAlpha)`).
///
/// `strength <= 0` re-plays at the CAMERA CENTRE with strength 0 — the
/// `Main.cs:13757`/`:13779` stop arm (the loop's volume falls to 0 and the
/// sink stops). The `(int)` casts of `Main.cs:13750`/`:13773` truncate the
/// triple before the walk. Out of attenuation range the C# falls out of the
/// `flag` block WITHOUT touching the live loop — `None` means "leave the
/// loop at its last volume", not "stop it". The pan divides by the FIXED
/// `MaxWorldViewSize.X * 0.5` (960, `Main.cs:758`/`:762`), not the window width.
///
/// The lavafall channel's `ambientLava` blend (`Main.cs:13761-13769`) is
/// resolved UPSTREAM by `ambient_sound::liquid_loop_update` (the Manhattan
/// position pick + the strength sum, the W4-g73 falls-adjacent census) —
/// this function receives the already-picked position and summed strength.
///
/// **DELEGATED-STATUS (W4-g75 retire-contract `d441713d`, folded):** this
/// pure fn is the VOLUME TIER of a two-tier split —
/// `ambient_sound::liquid_loop_update` (the DECISION tier: the Manhattan
/// position pick + the `ambientLavafallStrength + ambientLavaStrength` sum,
/// `Main.cs:13761-13769`, the play gate on the channel's OWN strength, the
/// slot/pitch bookkeeping) delegates its per-channel volume walk to this
/// fn. The `ambientLava` residual is thereby resolved UPSTREAM by the g73
/// tier; this fn itself stays blend-free. **The merger keeps BOTH fns,
/// two-tier** — do not collapse the decision tier into this walk or
/// re-derive either half. The retro `oldDrawWater` scan that writes
/// `Main.ambientLava*` is PORTED as of the W4-g73 closeout
/// (`tr_core::retro_water::ambient_lava_scan`, Retro/Trippy frames);
/// Color/White keeps the `Main.cs:67235-67236` load reset.
#[allow(clippy::too_many_arguments)]
pub fn liquid_ambience(
    strength: f32,
    x: f32,
    y: f32,
    mult: f32,
    camera: (f32, f32),
    ambient_volume: f32,
    quiet_or_menu: bool,
    shimmer_alpha: f32,
) -> Option<(f32, f32)> {
    // `Main.cs:13748-13760` / `:13771-13781`: strength > 0 plays at the
    // triple; otherwise the stop arm plays at the camera centre, strength 0.
    let (sx, sy, ss) = if strength > 0.0 {
        (x, y, strength)
    } else {
        (camera.0, camera.1, 0.0)
    };
    // `(int)Main.ambient*fallX/Y/Strength` (`Main.cs:13750`/`:13773`).
    let (px, py, ps) = (sx as i32 as f32, sy as i32 as f32, ss as i32);
    let sentinel = px == -1.0 || py == -1.0;
    let dx = px - camera.0;
    let dy = py - camera.1;
    let dist = (dx * dx + dy * dy).sqrt();
    if !sentinel && dist >= SOUND_ATTENUATION_DISTANCE {
        // `LegacySoundPlayer.cs:392-397`: flag stays false → the case never
        // runs → the live loop is untouched.
        return None;
    }
    let (atten, pan) = if sentinel {
        (1.0, 0.0)
    } else {
        (
            1.0 - dist / SOUND_ATTENUATION_DISTANCE,
            (dx / (MAX_WORLD_VIEW_WIDTH * 0.5)).clamp(-1.0, 1.0),
        )
    };
    // `:419-422`: the ambience slider, QuietAmbientSounds and gameMenu.
    let atten = atten * ambient_volume * if quiet_or_menu { 0.0 } else { 1.0 };
    // `:1258-1265` / `:1290-1297`: strength/50 clamped to 1, the per-channel
    // multiplier, the shimmer mute.
    let strength_factor = (ps as f32 / 50.0).min(1.0);
    let volume = atten * strength_factor * mult * (1.0 - shimmer_alpha);
    Some((volume, pan))
}

/// `LegacySoundPlayer.PlaySound(int type, int x, int y, int Style, float volumeScale)`
/// (`LegacySoundPlayer.cs:360`), reduced to what decides whether and how loud a cue
/// plays. The per-type instance bookkeeping, pitch randomisation and the remaining
/// `num2 *=` tweaks live at the call site.
///
/// `x`/`y` are world pixels; the sentinel `-1` in either matches the C#
/// `x == -1 || y == -1` early branch (no attenuation, pan 0).
///
/// Returns `None` when the original would `return null` (silent/ineligible),
/// `Some` with the final volume and pan otherwise.
#[allow(clippy::too_many_arguments)]
pub fn play_sound(
    sound_type: u32,
    x: f32,
    y: f32,
    listener: Listener,
    volume_scale: f32,
) -> Option<Playback> {
    // `if (Main.dedServ) return null;` (`LegacySoundPlayer.cs:365-368`): the
    // dedicated-server guard runs BEFORE the soundVolume check (`:369`) and
    // BEFORE the `x == -1 || y == -1` sentinel arm (`:376`), so the server
    // returns nothing for every cue (A09-0385).
    if listener.server {
        return None;
    }
    // `if (Main.soundVolume == 0f && (type < 30 || type > 35)) return null;`
    if listener.sound_volume == 0.0 && !(30..=35).contains(&sound_type) {
        return None;
    }
    // `if (WorldGen.isGeneratingOrLoadingWorld) return null;` +
    // `if (Main.netMode == 2) return null;` (`LegacySoundPlayer.cs:382-388`):
    // both guards sit INSIDE the `else` of `if (x == -1 || y == -1)`
    // (`:376-390`), so they gate only the fully positioned walk — a call with
    // the -1 sentinel in either axis takes the `flag = true` arm first and
    // bypasses them (the dedicated-server guard above is not bypassed).
    if x != -1.0 && y != -1.0 && (listener.generating_or_loading || listener.server) {
        return None;
    }

    let mut audible = false; // flag
    let mut volume = 1.0f32; // num2
    let mut pan = 0.0f32; // num3
    if x == -1.0 || y == -1.0 {
        audible = true;
    } else {
        let dx = x - listener.camera_center.0;
        let dy = y - listener.camera_center.1;
        let distance = (dx * dx + dy * dy).sqrt();
        if distance < SOUND_ATTENUATION_DISTANCE {
            audible = true;
            pan = (dx / (MAX_WORLD_VIEW_WIDTH * 0.5)).clamp(-1.0, 1.0);
            volume = 1.0 - distance / SOUND_ATTENUATION_DISTANCE;
        }
    }
    pan = pan.clamp(-1.0, 1.0);
    if volume > 1.0 {
        volume = 1.0;
    }
    // `if (num2 <= 0f && (type < 34 || type > 35 || type > 39)) return null;`
    // (`type > 39` is subsumed by `type > 35`.)
    if volume <= 0.0 && !(34..=35).contains(&sound_type) {
        return None;
    }
    if !audible {
        // Not audible at all: the C# skips the whole `if (flag)` block and returns
        // `soundEffectInstance` which is still null.
        return None;
    }

    if does_sound_scale_with_ambient_volume(sound_type) {
        volume *= listener.ambient_volume * if listener.quiet_ambient_sounds { 0.0 } else { 1.0 };
        if listener.game_menu {
            volume = 0.0;
        }
    } else {
        volume *= listener.sound_volume;
    }
    if volume > 1.0 {
        volume = 1.0;
    }
    // `if (num2 <= 0f && (type < 30 || type > 35) && type != 39) return null;`
    if volume <= 0.0 && !(30..=35).contains(&sound_type) && sound_type != 39 {
        return None;
    }

    // `LegacySoundPlayer.cs:1266-1272`/`:1298-1304`: the case-34/35 stop arm
    // (`num2 <= 0 || x == -1 || y == -1`) never creates an instance, so
    // `PlaySound` returns null. The positioned strength/0.2/0.65 volume math
    // lives in [`liquid_ambience`].
    if (34..=35).contains(&sound_type) && (x == -1.0 || y == -1.0 || volume <= 0.0) {
        return None;
    }
    // `soundEffectInstance.Volume *= volumeScale` (`LegacySoundPlayer.cs:1422`).
    volume *= volume_scale;
    Some(Playback {
        volume,
        pan,
        pitch: 0.0,
    })
}

/// The `LegacySoundPlayer.PlaySound` attenuation-gate probe for calls whose
/// case pitch roll (`:632` case 2 item, `:670` case 3 hit, `:693` case 4 death)
/// was hoisted to the `UpdateNPCs` call site as a pre-rolled value (the
/// `NpcSoundCue::*Pitched` cues): the C# runs the `:369-436` walk FIRST and
/// returns null BEFORE the switch draws `Main.rand` when the sound is silent
/// (`soundVolume == 0`), being generated/loaded, `netMode == 2`, or farther
/// than `SoundAttenuationDistance` from `Main.Camera.Center`. `true` = the
/// gate passed and the caller draws the roll; `false` = refusal, NO draw.
/// `x`/`y` are truncated here like `SoundEngine.cs:85`/`:90` (the Vector2
/// overloads pass `(int)position.X/Y`). `listener: None` is a headless caller
/// without audio state (unit tests, solo `update_rng` paths): the gate passes
/// unconditionally so the stream stays drawn, the
/// `npc_ai_style75::item_pitch_draw` convention (audit-02 A02-0012).
pub fn sound_pitch_gate(
    sound_type: u32,
    x: f32,
    y: f32,
    listener: Option<Listener>,
) -> bool {
    match listener {
        Some(l) => play_sound(sound_type, x.trunc(), y.trunc(), l, 1.0).is_some(),
        None => true,
    }
}

/// `LegacySoundStyle.WithVolumePerceived` (`LegacySoundStyle.cs:70-75`): the
/// style's stored volume becomes `volume ^ 1.6608999967575073` — the
/// "perceived loudness" power the C# bakes into the three quiet styles
/// (`SoundID.cs:642`'s `Item113_Quiet` = `2/3`, `:816`'s `MysticBloom` =
/// `0.65`, `:822`'s `ArcSurge` = `0.4`; S1-E-24).
pub fn perceived_volume(volume: f32) -> f32 {
    // `float num = 1.6609f; float volume2 = (float)Math.Pow(volume, num);`
    // (`LegacySoundStyle.cs:72-73`): both float32 operands widen to double for
    // the pow and the result is cast once to float - not `f32::powf`.
    (volume as f64).powf(1.660_899_996_757_507_3) as f32
}

/// The three `WithVolumePerceived` styles' baked volumes
/// (`SoundID.cs:642`/`:816`/`:822`) — the display table the styles read.
pub fn perceived_volume_styles() -> Vec<(&'static str, f32, f32)> {
    vec![
        // (const name, the perceived argument, the baked style volume)
        ("Item113_Quiet", 2.0 / 3.0, perceived_volume(2.0 / 3.0)),
        ("MysticBloom", 0.65, perceived_volume(0.65)),
        ("ArcSurge", 0.4, perceived_volume(0.4)),
    ]
}

/// `SoundStyle.GetRandomPitch` (`SoundStyle.cs:40-43`):
/// `SoundStyle._random.NextFloat() * PitchVariance - PitchVariance * 0.5f`.
/// `next_float` mirrors `NextFloat()`'s 0..1 draw.
pub fn get_random_pitch(variance: f32, next_float: f32) -> f32 {
    next_float * variance - variance * 0.5
}

/// `LegacySoundPlayer.PlaySound`'s per-family pitch rolls (`:450` — the dig
/// arm's `Next(-10, 11) * 0.01`; S1-E-22). `rng` mirrors `Main.rand`'s
/// `Next(min, max)` draw. The case-2 item pitch switch (`:610-643`) lives
/// only in [`item_use_case2`] (192 draws nothing, 26/35/47 use
/// `Main.musicPitch`, 169 drops 0.8).
pub fn legacy_family_pitch(family: Family, rng: &mut dyn FnMut(i32, i32) -> i32) -> f32 {
    match family {
        Family::Dig => rng(-10, 11) as f32 * 0.01,
        // Case 17 (`:862`): the run-step roll — the same window as the dig
        // arm, drawn from the same `Main.rand` (S1-E-21 wave D).
        Family::Run => rng(-10, 11) as f32 * 0.01,
        // Case 6 (`:714`): the grass roll — the wider ±0.30 window
        // (S1-E-21i, the KillWall grass arm).
        Family::Grass => rng(-30, 31) as f32 * 0.01,
        // Case 7 (`:725`): the grab roll — the pickup chime shares the
        // ±0.10 window (S1-E-21f, the GetItem `PlaySound(7)` arms).
        Family::Grab => rng(-10, 11) as f32 * 0.01,
        // Case 16 (`:851`): the double-jump roll — the same ±0.10 window
        // (S1-E-21f, the extra-jump chain's `PlaySound(16)` arms).
        Family::DoubleJump => rng(-10, 11) as f32 * 0.01,
        // Cases 8/9 (`:736`/`:747`): the door open/close rolls share the
        // ±0.20 window (S1-E-21i, WorldGen.OpenDoor/CloseDoor).
        Family::Door => rng(-20, 21) as f32 * 0.01,
    }
}

/// The pitch-roll families the legacy player switches over
/// (`LegacySoundPlayer.cs:440-462` the dig case; the case-2 item switch is
/// [`item_use_case2`]'s alone).
#[derive(Clone, Copy, Debug)]
pub enum Family {
    /// `type == 0` — the dig/sound-style case (`:440`).
    Dig,
    /// `type == 17` — the run/footstep case (`:854-864`, the `:862` roll).
    Run,
    /// `type == 6` — the grass case (`:706-716`, the `:714` roll).
    Grass,
    /// `type == 7` — the grab case (`:717-727`, the `:725` roll).
    Grab,
    /// `type == 16` — the double-jump case (`:843-853`, the `:851` roll).
    DoubleJump,
    /// `type == 8`/`9` — the door open/close cases (`:728-749`, the
    /// `:736`/`:747` rolls — one shared window).
    Door,
}

/// One `LegacySoundPlayer.PlaySound` case-28 (Mech) play's pitch decision
/// (`LegacySoundPlayer.cs:997-1007`, S1-E-21i — the `Wiring.HitSwitch`
/// clicks). `playing_0` is the `SoundInstanceMech[0].State == Playing` read
/// (`:998-1001`): while the click is live a new play returns `null` BEFORE
/// the pitch draw — `None` models that refusal. Otherwise the ONE
/// `Main.rand.Next(-10, 11) * 0.01` draw (`:1005`) rides the caller's
/// stream — the stage swap wrapping the `HitSwitch` call (`Main.cs:18034`
/// the player, `:18043` the weighted plates, `:18047` the NPCs, `:18082`
/// the wiring tick), never the wiring stand-in stream. The caller must
/// gate on audibility BEFORE calling (the C# reaches the switch only past
/// `:390-436`).
pub fn mech_case28(playing_0: bool, rng: &mut dyn FnMut(i32, i32) -> i32) -> Option<f32> {
    // `:998-1001` — the playing guard returns before any draw.
    if playing_0 {
        return None;
    }
    // `:1005` — one `Main.rand.Next(-10, 11) * 0.01` pitch draw.
    Some(rng(-10, 11) as f32 * 0.01)
}

/// W4-c14 doc-sweep — the case-2 playing guard
/// (`LegacySoundPlayer.cs:559-562` for 53/55, `:583-586` for 159): while the
/// style's `SoundInstanceItem[style]` slot is `SoundState.Playing`, a fresh
/// play returns null BEFORE the pitch draw. `playing` is the caller's slot
/// read (the `npc_hit_case3` 57-guard / `mech_case28` precedent). Only the
/// three guarded styles refuse; every other style plays regardless of its
/// slot. Returns `true` when the play must be refused.
pub fn item_case2_playing_guard(style: i32, playing: bool) -> bool {
    matches!(style, 53 | 55 | 159) && playing
}

/// One `LegacySoundPlayer.PlaySound` case-2 (item) play's decisions
/// (`LegacySoundPlayer.cs:516-644`, S1-E-21 wave A): the final style number
/// after the style-1 variation remap, the volume tweak the case applies to
/// the attenuated gain, and the instance pitch BEFORE the caller's
/// `pitchOffset` (the final `Clamp(pitch + pitchOffset, -1, 1)` is `:1410`).
///
/// `rng` mirrors `Main.rand` — the item-use wave passes the `UpdatePlayers`
/// stream (`Player.ItemCheck` runs under the `Main.cs:18034` swap). The C#
/// reaches this switch only after the attenuation walk passed (`:390-436`),
/// so the caller must gate on audibility BEFORE drawing.
///
/// The 53/55/159 playing guards and the per-style instance stop/re-create
/// pool (`:580-607`) ARE modelled (W4-c14 doc-sweep): the facade refuses a
/// guarded style while its `SoundInstanceItem[style]` slot is live, BEFORE
/// this function's pitch draw, and stops + re-creates the slot on a fresh
/// play (the stack-allowed styles `:595-605` keep the old source playing) —
/// `audio.rs::play_use_sound`, the `npc_hit_case3` guard precedent. This
/// function stays the pure volume/pitch decision; the slot read lives in the
/// facade (the caller owns the audio device).
pub fn item_use_case2(style: i32, music_pitch: f32, rng: &mut dyn FnMut(i32, i32) -> i32) -> (i32, f32, f32) {
    item_use_case2_inner(style, music_pitch, None, rng)
}

/// A09-0166 — the same case-2 decision (`LegacySoundPlayer.cs:516-644`) when
/// the default arm's `Main.rand.Next(-6, 7)` pitch roll was ALREADY drawn at
/// the call site (`roll`): all per-style volume tweaks, the style-1 remap,
/// the pitch windows, `Main.musicPitch` for 26/35/47 and the `-0.8` drop for
/// 169 still apply — only the default pitch draw is replaced by `roll`.
pub fn item_use_case2_prepitched(
    style: i32,
    music_pitch: f32,
    roll: i32,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    item_use_case2_inner(style, music_pitch, Some(roll), rng)
}

fn item_use_case2_inner(
    style: i32,
    music_pitch: f32,
    prepitched: Option<i32>,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    let mut num = style;
    let mut tweak = 1.0f32; // the num2 multipliers
    // `:517-535` — the per-style volume ifs.
    match num {
        176 => tweak *= 0.9,
        129 => tweak *= 0.6,
        123 => tweak *= 0.5,
        124 | 125 => tweak *= 0.65,
        116 => tweak *= 0.5,
        _ => {}
    }
    // `:537-578` — the first switch: the style-1 variation remap and the
    // 53/55/37/52/157/158/210 volume arms.
    match num {
        1 => {
            // `int num11 = Main.rand.Next(3);` (`:541`) — 1 → 18, 2 → 19.
            let roll = rng(0, 3);
            if roll == 1 {
                num = 18;
            }
            if roll == 2 {
                num = 19;
            }
        }
        53 | 55 => {
            tweak *= 0.75;
            if num == 55 {
                tweak *= 0.75;
            }
        }
        // `:580-588` — the 159 slot's playing guard arms the SAME ×0.75
        // volume cut (the guard itself lives in the facade).
        159 => tweak *= 0.75,
        37 => tweak *= 0.5,
        52 => tweak *= 0.35,
        157 => tweak *= 0.7,
        158 => tweak *= 0.8,
        210 => tweak *= 0.35,
        _ => {}
    }
    // `:610-634` — the pitch switch (one `Main.rand` draw per play; case
    // 192 reads `Projectile.kiteSoundPitch` — carried by the caller's
    // `pitchOffset` here — and draws NOTHING).
    let mut pitch = match num {
        53 => rng(-20, -11) as f32 * 0.02,
        55 => -(rng(-20, -11) as f32) * 0.02,
        132 => rng(-20, 21) as f32 * 0.001,
        153 => rng(-50, 51) as f32 * 0.003,
        156 => {
            tweak *= 0.6; // `:626` — Volume *= 0.6 rides the pitch arm
            rng(-50, 51) as f32 * 0.002
        }
        // `:628-630` — the kite reel: `Pitch = Projectile.kiteSoundPitch`,
        // no `Main.rand` draw (the caller's `pitchOffset` carries it).
        192 => 0.0,
        // A09-0166 — a pre-rolled default draw replays here without a second
        // `rng(-6, 7)` pull; every other arm still draws like the C#.
        _ => match prepitched {
            Some(roll) => roll as f32 * 0.01,
            None => rng(-6, 7) as f32 * 0.01,
        },
    };
    // `:635-639` — the music-box styles play at the music pitch; `:640-643`
    // — style 169 drops 0.8. W4-g49: `Main.musicPitch` now has a port field
    // (`App.music_pitch`, the `58` client store) — the caller passes it.
    if num == 26 || num == 35 || num == 47 {
        tweak *= 0.75;
        pitch = music_pitch; // `Main.musicPitch` (`:638`)
    }
    if num == 169 {
        pitch -= 0.8;
    }
    (num, tweak, pitch)
}

/// The case-2 pool decision (`LegacySoundPlayer.cs:580-606`): whether the
/// slot's old instance is Stop()ed before the fresh `CreateInstance`
/// (`:590-593`'s default arm). The listed styles replace the array entry
/// WITHOUT a Stop (`:595-605`) — the old voice plays out; 159 never reaches
/// the arm on a live slot (the guard refused), and a dead slot has nothing
/// to stop either way. Research/32 D4 closure — one voice per item style,
/// the second play cuts the first off except on the no-stop list.
pub fn item_case2_pool(num: i32) -> bool {
    !matches!(num, 9 | 10 | 24 | 26 | 34 | 43 | 103 | 156 | 159 | 162 | 205)
}

/// One `LegacySoundPlayer.PlaySound` case-37 play's decisions
/// (`LegacySoundPlayer.cs:1337-1347`): the `Next(57, 59)` slot pick (`:1339`
/// — the `Item_57`/`Item_58` assets), the volume arm
/// (`(!Main.starGame) ? num2 * (Style * 0.05f) : num2 * 0.15f`, `:1340`) and
/// the `Next(-40, 41) * 0.01` pitch (`:1344`). TWO `Main.rand` draws per
/// play, in that order; the caller must gate on audibility BEFORE drawing
/// (the C# reaches the switch only past `:390-436`). Returns
/// `(slot, volume_scale, pitch)`.
///
/// `star_game` is `Main.starGame` (the Everything seed's
/// `SeedFlags::ZENITH`, carried on `Audio`); while set,
/// the volume is the explicit `0.15` arm. This is
/// the ONE case-37 body — [`meowcart_case37`] and [`star_chime_case37`] were
/// byte-identical copies before drain a19-sound-core-4.
fn case37_item(
    style: i32,
    star_game: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    let slot = rng(57, 59);
    let volume = if star_game { 0.15 } else { style as f32 * 0.05 };
    let pitch = rng(-40, 41) as f32 * 0.01;
    (slot, volume, pitch)
}

/// [`case37_item`] for the mount's Meowcart sounds (`:1337`, W4-c14 —
/// `Mount.MeowcartLandingSound` `Mount.cs:666` style 5 /
/// `MeowcartBumperSound` `:671` style 3).
pub fn meowcart_case37(
    style: i32,
    star_game: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    case37_item(style, star_game, rng)
}

/// One `LegacySoundPlayer.PlaySound` case-3 (NPC hit) play's decisions
/// (`LegacySoundPlayer.cs:646-672`, S1-E-21 wave C): the volume tweak the
/// case applies to the attenuated gain and the instance pitch BEFORE the
/// caller's `pitchOffset` (the final `Clamp(pitch + pitchOffset, -1, 1)` is
/// `:1410`). `rng` mirrors `Main.rand` — the strike sites pass the stage's
/// named stream (`Player.ItemCheck`/`Projectile.Damage` run under the
/// `Main.cs:18034`/`:18055` swaps). The C# reaches this switch only after
/// the attenuation walk passed (`:390-436`), so the caller must gate on
/// audibility BEFORE drawing.
///
/// `playing_57` is the `SoundInstanceNpcHit[57].State == Playing` read
/// (`:651-654`): while the Moon Lord's hit voice is live, a new 57 play
/// returns `null` BEFORE the pitch draw. `None` models that refusal. The
/// stop/re-create pool itself (`:663-666`) is the standing D4 deviation.
pub fn npc_hit_case3(
    style: i32,
    playing_57: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<(f32, f32)> {
    let mut tweak = 1.0f32;
    // `:647-650` — styles 20..54 play at half volume.
    if (20..=54).contains(&style) {
        tweak *= 0.5;
    }
    // `:651-654` — the 57 playing guard returns before any draw.
    if style == 57 && playing_57 {
        return None;
    }
    // `:655-662` — 57 plays at ×0.6, 55/56 at ×0.5.
    if style == 57 {
        tweak *= 0.6;
    }
    if style == 55 || style == 56 {
        tweak *= 0.5;
    }
    // `:670` — one `Main.rand.Next(-10, 11) * 0.01` pitch draw.
    let pitch = rng(-10, 11) as f32 * 0.01;
    Some((tweak, pitch))
}

/// One `LegacySoundPlayer.PlaySound` case-4 (NPC killed) play's decisions
/// (`LegacySoundPlayer.cs:673-695`, S1-E-21 wave C) — the death-side peer
/// of [`npc_hit_case3`]. `playing_10` is the
/// `SoundInstanceNpcKilled[10].State == Playing` read (`:686-689`): while
/// the Wall of Flesh's death voice is live a new 10 play returns `null`
/// BEFORE the pitch draw. Unlike case 3 the pool entry is overwritten
/// without a Stop (`:690`), the standing D4 deviation either way.
pub fn npc_killed_case4(
    style: i32,
    playing_10: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<(f32, f32)> {
    let mut tweak = 1.0f32;
    // `:674-677` — styles 23..57 play at half volume.
    if (23..=57).contains(&style) {
        tweak *= 0.5;
    }
    // `:678-685` — 61 and 62 play at ×0.6.
    if style == 61 || style == 62 {
        tweak *= 0.6;
    }
    // `:686-689` — the 10 playing guard returns before any draw.
    if style == 10 && playing_10 {
        return None;
    }
    // `:693` — one `Main.rand.Next(-10, 11) * 0.01` pitch draw.
    let pitch = rng(-10, 11) as f32 * 0.01;
    Some((tweak, pitch))
}

/// One `LegacySoundPlayer.PlaySound` case-1 (player hurt) play's variation
/// pick (`LegacySoundPlayer.cs:503-515`, S1-E-21f): `Main.rand.Next(3)`
/// (`:505`) selects the `SoundPlayerHit[0..2]` slot — NO pitch draw (the
/// case sets Volume/Pan only). The caller's `pitchOffset` rides `:1410`'s
/// clamp. The C# reaches the switch only after the attenuation walk passed
/// (`:390-436`), so the caller must gate on audibility BEFORE drawing.
pub fn player_hit_case1(rng: &mut dyn FnMut(i32, i32) -> i32) -> i32 {
    rng(0, 3)
}

/// One `LegacySoundPlayer.PlaySound` case-19 (splash) play's decisions
/// (`LegacySoundPlayer.cs:871-910`, S1-E-21f): the volume tweak and the
/// pitch BEFORE the caller's `pitchOffset`. `playing` is the
/// `SoundInstanceSplash[num].State != Stopped` read (`:872-874`): a live
/// slot refuses BEFORE any draw — `None` models that refusal.
///
/// The style arms: 2/3 (shimmer) cut the volume ×0.75 (`:877-880`) and
/// roll `Next(-10, 11) * 0.01`; 4/5 (the liquid-merge shimmer) cut ×0.75
/// AND roll `Next(-20, 1) * 0.01` (`:881-885`); every other style rolls
/// the plain `Next(-10, 11) * 0.01` (`:888`). The 4/5 cross-slot playback
/// suppression (`:892-909`) only gates the returned instance; `Audio::
/// play_liquid_change_count` enforces it as an early return AFTER the pitch
/// draw (the C# draw-before-guard order) and BEFORE the slot write, so the
/// slot is not re-created either. The standing D4 fresh-source note now
/// covers slot creation only: the C# stores the fresh `Stopped` instance and
/// never Plays it, and the next play's `:872-874` guard treats such a slot as
/// free, so an early return is observationally identical.
pub fn splash_case19(
    style: i32,
    playing: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<(f32, f32)> {
    // `:872-874` — the playing guard returns before any draw.
    if playing {
        return None;
    }
    let mut tweak = 1.0f32;
    // `:877-880` — styles 2/3 play at ×0.75.
    if style == 2 || style == 3 {
        tweak *= 0.75;
    }
    let pitch = if style == 4 || style == 5 {
        // `:881-885` — ×0.75 and the narrow -0.20..0.00 window.
        tweak *= 0.75;
        rng(-20, 1) as f32 * 0.01
    } else {
        // `:888` — the plain ±0.10 window.
        rng(-10, 11) as f32 * 0.01
    };
    Some((tweak, pitch))
}

/// [`case37_item`] for the star chime (`:1337`, S1-E-21h d75 part 4): the
/// 502 Meowmere's bounce (`Projectile.cs:18225`) passes Style `5 + ai[0]`
/// (6..10 → ×0.30..0.50). Was a byte-for-byte duplicate of
/// [`meowcart_case37`] (drain a19-sound-core-4) — both now share one body.
pub fn star_chime_case37(
    style: i32,
    star_game: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    case37_item(style, star_game, rng)
}

/// One `LegacySoundPlayer.PlaySound` case-38 (coin pickup) play's decisions
/// (`LegacySoundPlayer.cs:1348-1361`, S1-E-21f): `star_game`
/// (`Main.starGame`, the `star` seed) cuts the volume ×0.15 (`:1350-1353`),
/// then `Main.rand.Next(5)` (`:1354`) picks the `SoundCoin[0..4]` slot and
/// `Main.rand.Next(-40, 41) * 0.002` (`:1358`) rolls the pitch — TWO draws,
/// slot first. The slot is overwritten WITHOUT a Stop (`:1355`). The
/// caller must gate on audibility BEFORE drawing (`:390-436`).
pub fn coin_pickup_case38(
    star_game: bool,
    rng: &mut dyn FnMut(i32, i32) -> i32,
) -> (i32, f32, f32) {
    let tweak = if star_game { 0.15 } else { 1.0 };
    let slot = rng(0, 5);
    let pitch = rng(-40, 41) as f32 * 0.002;
    (slot, tweak, pitch)
}

/// One `LegacySoundPlayer.PlaySound` case-15 (Roar) play's decisions
/// (`LegacySoundPlayer.cs:826-842`, S1-E-21 wave G): the style-4 remap
/// (`num == 4` → slot 1 at ×0.25, `:829-833`) and the
/// `SoundInstanceRoar[num]` null-or-Stopped guard (`:834`): while the
/// slot's roar is live a new play returns `null` — `None` models that
/// refusal. The case draws NO `Main.rand` at all (no pitch roll, no
/// variation pick) — the boss roars are stream-neutral.
///
/// Returns `(slot, volume tweak)`; the caller plays `Roar_<slot>` at the
/// attenuated gain × the tweak and replaces the slot's instance (`:836`,
/// a fresh `CreateInstance` — the old one is only reached when Stopped).
pub fn roar_case15(style: i32, slot_playing: bool) -> Option<(usize, f32)> {
    let (num, tweak) = if style == 4 { (1usize, 0.25f32) } else { (style as usize, 1.0) };
    // `:834` — the guard refuses BEFORE the instance is created; no draws
    // exist either way.
    if slot_playing {
        return None;
    }
    Some((num, tweak))
}

/// One `LegacySoundPlayer.PlaySound` case-36 (the dash roar) play's
/// decisions (`LegacySoundPlayer.cs:1320-1335`, S1-E-21 wave G): the
/// Style IS the `SoundRoar` slot, `-1` maps to slot 0 with `Pitch += 0.6`
/// (`:1323-1326`/`:1330-1333`). Unlike case 15 there is NO playing guard —
/// the slot's instance is overwritten outright (`:1327`) — and NO
/// `Main.rand` draw. Returns `(slot, pitch)`.
pub fn roar_case36(style: i32) -> (usize, f32) {
    if style == -1 {
        (0, 0.6)
    } else {
        (style as usize, 0.0)
    }
}

/// Left/right amplitude for an XNA `Pan` in `-1..1`.
///
/// XNA applies `Pan` inside XAudio2, which the decompilation does not contain, so
/// this is the standard linear pan law used by the reference implementation: the
/// far channel is attenuated, the near channel is untouched.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    if pan <= 0.0 {
        (1.0, 1.0 + pan)
    } else {
        (1.0 - pan, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener() -> Listener {
        Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        }
    }

    #[test]
    fn ambient_volume_set_matches_the_switch() {
        for t in [30, 31, 32, 33, 34, 35, 39, 43, 44, 45, 46, 67, 68, 69] {
            assert!(does_sound_scale_with_ambient_volume(t), "{t}");
        }
        for t in [0, 1, 2, 3, 16, 18, 29, 36, 38, 40, 66, 70] {
            assert!(!does_sound_scale_with_ambient_volume(t), "{t}");
        }
    }

    #[test]
    fn silent_sound_volume_drops_non_ambient_sounds() {
        let mut l = listener();
        l.sound_volume = 0.0;
        // Type 0 (Dig) is not in the 30..=35 exception, so it is dropped outright.
        assert_eq!(play_sound(0, -1.0, -1.0, l, 1.0), None);
        // Type 30 (Rain) is exempt from the early-out; it follows the ambient
        // slider (still 1.0 here) rather than the muted `soundVolume`.
        assert_eq!(
            play_sound(30, -1.0, -1.0, l, 1.0),
            Some(Playback {
            volume: 1.0,
            pan: 0.0,
            pitch: 0.0,
        })
        );
        // Types 34/35 are exempt too, but their case takes the stop arm on the
        // `-1` sentinel (`LegacySoundPlayer.cs:1266`/`:1298`) and returns null;
        // the strength/0.2/0.65 volume math is `liquid_ambience`'s.
        assert_eq!(play_sound(34, -1.0, -1.0, l, 1.0), None);
        assert_eq!(play_sound(35, -1.0, -1.0, l, 1.0), None);
    }

    #[test]
    fn volume_falls_off_linearly_over_the_attenuation_distance() {
        let l = listener();
        // 1250 px is half of 2500, so the gain is exactly 1 - 0.5 = 0.5.
        let half = play_sound(3, 1250.0, 0.0, l, 1.0).unwrap();
        assert!((half.volume - 0.5).abs() < 1e-6);
        // Just inside the radius stays audible; at/after it is dropped.
        assert!(play_sound(3, 2499.0, 0.0, l, 1.0).is_some());
        assert_eq!(play_sound(3, 2500.0, 0.0, l, 1.0), None);
        assert_eq!(play_sound(3, 5000.0, 0.0, l, 1.0), None);
    }

    #[test]
    fn pan_is_clamped_to_the_view_half_width() {
        let l = listener();
        // dx / 960, clamped.
        assert_eq!(play_sound(3, 960.0, 0.0, l, 1.0).unwrap().pan, 1.0);
        assert_eq!(play_sound(3, -960.0, 0.0, l, 1.0).unwrap().pan, -1.0);
        assert_eq!(play_sound(3, 480.0, 0.0, l, 1.0).unwrap().pan, 0.5);
        // Beyond the half-width is clamped, and volume keeps falling with distance.
        assert_eq!(play_sound(3, 2000.0, 0.0, l, 1.0).unwrap().pan, 1.0);
    }

    #[test]
    fn negative_coordinates_are_two_dimensional() {
        let mut l = listener();
        l.sound_volume = 0.5;
        // x == -1 -> flag = true, full 1.0 * soundVolume.
        let p = play_sound(3, -1.0, -1.0, l, 1.0).unwrap();
        assert_eq!(p, Playback {
        volume: 0.5,
        pan: 0.0,
        pitch: 0.0,
    });
    }

    #[test]
    fn ambient_sounds_use_the_ambient_slider() {
        let mut l = listener();
        l.sound_volume = 0.5;
        l.ambient_volume = 0.25;
        // Type 45 (Dolphin) scales with ambient, not sound.
        let p = play_sound(45, -1.0, -1.0, l, 1.0).unwrap();
        assert!((p.volume - 0.25).abs() < 1e-6);
    }

    #[test]
    fn ambient_sounds_are_silent_in_the_menu() {
        let mut l = listener();
        l.game_menu = true;
        // Ambient sounds are forced to 0 in the menu...
        assert_eq!(play_sound(45, -1.0, -1.0, l, 1.0), None);
        // ... but a non-ambient sound still plays.
        assert!(play_sound(3, -1.0, -1.0, l, 1.0).is_some());
    }

    #[test]
    fn volume_scale_is_applied_last_without_reclamp() {
        let l = listener();
        let p = play_sound(3, -1.0, -1.0, l, 0.5).unwrap();
        assert!((p.volume - 0.5).abs() < 1e-6);
        // `LegacySoundPlayer.cs:1422`: `Volume *= volumeScale` — the only
        // clamp is the `:429-432` one before the switch, so the scaled value
        // is not clamped again (production callers pass <= 1.0).
        let p = play_sound(3, -1.0, -1.0, l, 4.0).unwrap();
        assert_eq!(p.volume, 4.0);
    }

    #[test]
    fn pan_gains_attenuate_the_far_channel() {
        assert_eq!(pan_gains(0.0), (1.0, 1.0));
        assert_eq!(pan_gains(-1.0), (1.0, 0.0));
        assert_eq!(pan_gains(1.0), (0.0, 1.0));
        assert_eq!(pan_gains(0.5), (0.5, 1.0));
        assert_eq!(pan_gains(-0.25), (1.0, 0.75));
        // Clamped beyond the legal range.
        assert_eq!(pan_gains(9.0), (0.0, 1.0));
    }
#[test]
fn s1_e_24_the_worldgen_and_server_guards_mute_the_positioned_walk() {
    // `LegacySoundPlayer.cs:382-388`: the position-walk returns null during
    // generation/loading and on the server (`netMode == 2`).
    let mut l = listener();
    l.generating_or_loading = true;
    assert_eq!(
        play_sound(12, 100.0, 100.0, l.clone(), 1.0),
        None,
        "the generation guard"
    );
    l.generating_or_loading = false;
    l.server = true;
    assert_eq!(
        play_sound(12, 100.0, 100.0, l.clone(), 1.0),
        None,
        "the server guard"
    );
    // The unpositioned arm (`x == -1`) passes the position-walk guards in the
    // C#'s order — it sets `flag` before reaching them. The dedicated-server
    // `dedServ` guard (`:365-368`) is NOT bypassed (A09-0385): see below.
    l.generating_or_loading = true;
    l.server = false;
    assert!(
        play_sound(12, -1.0, -1.0, l.clone(), 1.0).is_some(),
        "the unpositioned arm precedes the position-walk guards"
    );
}

/// A09-0385 / `LegacySoundPlayer.cs:365-368`: `if (Main.dedServ) return null;`
/// is the FIRST guard, before `soundVolume` (`:369`) and before the `-1`
/// sentinel arm (`:376`), so the dedicated-server listener (`server: true`,
/// the port's headless host) returns `None` for every cue — including 2D
/// sentinel calls and ambient types exempt from the volume check.
#[test]
fn a09_0385_ded_serv_guard_precedes_the_volume_and_sentinel_checks() {
    let mut l = listener();
    l.server = true;
    l.sound_volume = 0.0;
    assert_eq!(play_sound(0, -1.0, -1.0, l, 1.0), None, "dedServ: 2D cue");
    assert_eq!(play_sound(30, -1.0, -1.0, l, 1.0), None, "dedServ: ambient cue");
    l.sound_volume = 1.0;
    assert_eq!(play_sound(0, -1.0, -1.0, l, 1.0), None, "dedServ: sentinel -1,-1");
    assert_eq!(play_sound(3, 100.0, -1.0, l, 1.0), None, "dedServ: y sentinel");
    assert_eq!(play_sound(3, 100.0, 100.0, l, 1.0), None, "dedServ: positioned cue");
    assert!(
        !sound_pitch_gate(2, -1.0, -1.0, Some(l)),
        "dedServ: the gate refuses before any pitch draw"
    );
    // A non-server listener still takes the sentinel arm ahead of the
    // positioned-only worldgen guard (`:376-385`).
    let mut sp = listener();
    sp.generating_or_loading = true;
    assert!(play_sound(3, -1.0, -1.0, sp, 1.0).is_some());
}

#[test]
fn s1_e_24_the_perceived_volume_is_the_16609_power() {
    // `Math.Pow(volume, 1.6608999967575073)` (`LegacySoundStyle.cs:72-73`).
    assert!((perceived_volume(2.0 / 3.0) - (2.0f32 / 3.0).powf(1.660_899_996_757_507_3)).abs() < 1e-7);
    assert!((perceived_volume(0.65) - 0.65f32.powf(1.660_899_996_757_507_3)).abs() < 1e-7);
    assert!((perceived_volume(0.4) - 0.4f32.powf(1.660_899_996_757_507_3)).abs() < 1e-7);
    // C# `float num = 1.6609f; float volume2 = (float)Math.Pow(volume, num);`
    // (`LegacySoundStyle.cs:72-73`): the two float32 operands widen to double
    // and the pow result is cast once to float (c2316). These are the exact
    // C# bits, not the f64 `**` operand the generator used before the fix.
    assert_eq!(perceived_volume(2.0f32 / 3.0).to_bits(), 0x3f02_8c46);
    assert_eq!(perceived_volume(0.65f32).to_bits(), 0x3efa_5825);
    assert_eq!(perceived_volume(0.4f32).to_bits(), 0x3e5f_8b0d);
    // `soundid.rs:272`/`:359`/`:362` bake the same three float32 volumes
    // (`Item113_Quiet` and `MysticBloom` were 1 ULP off before c2316).
    for (name, want) in [
        ("Item113_Quiet", 0x3f02_8c46u32),
        ("MysticBloom", 0x3efa_5825),
        ("ArcSurge", 0x3e5f_8b0d),
    ] {
        let row = crate::soundid::SOUND_STYLES
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(row.volume.to_bits(), want, "{name}");
    }
    // The styles table carries the three quiet styles with their baked volumes.
    for (name, arg, baked) in perceived_volume_styles() {
        assert!((baked - perceived_volume(arg)).abs() < 1e-7, "{name}");
    }
    // The perceived power compresses: for every 0..1 argument the baked
    // volume sits below it (`0.5^1.66 = 0.316` — the exponent is above 1).
    assert!(perceived_volume(0.5) < 0.5);
}

// ---- FALLS RESIDUALS ambience-consumer witnesses (written, not run — code-only) ----

/// `Main.cs:13748-13757`: a positive-strength tick plays case 34 at the
/// triple with `(int)` truncation and the strength/50 × 0.2 math
/// (`LegacySoundPlayer.cs:1256-1265`).
#[test]
fn liquid_ambience_plays_the_triple_with_int_truncation() {
    // strength 25.9 → (int) 25 → 0.5; dist 1250 → atten 0.5;
    // volume = 0.5 * 0.5 * 0.2 = 0.05; pan = 1250/960 clamped to 1.
    let (v, p) = liquid_ambience(25.9, 1250.7, 0.2, 0.2, (0.0, 0.0), 1.0, false, 0.0).unwrap();
    assert!((v - 0.05).abs() < 1e-6, "{v}");
    assert_eq!(p, 1.0);
    // strength >= 50 clamps the factor at 1: atten 1 (dist 0) * 1 * 0.65.
    let (v, _) = liquid_ambience(80.0, 0.0, 0.0, 0.65, (0.0, 0.0), 1.0, false, 0.0).unwrap();
    assert!((v - 0.65).abs() < 1e-6);
}

/// `LegacySoundPlayer.cs:395`: the pan denominator is the FIXED
/// `MaxWorldViewSize.X * 0.5` = 960 (`Main.cs:758-762`), independent of the
/// window width — dx 480 pans 0.5 on any screen.
#[test]
fn liquid_ambience_pan_rides_the_fixed_1920_view() {
    let (_, p) = liquid_ambience(50.0, 480.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 0.0).unwrap();
    assert_eq!(p, 0.5);
    let (_, p) = liquid_ambience(50.0, -480.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 0.0).unwrap();
    assert_eq!(p, -0.5);
}

/// `Main.cs:13753-13759` (stop call `:13757`) / `Main.cs:13775-13781`
/// (`:13779`): a zero-strength tick plays the STOP arm at the camera centre
/// with strength 0 — volume 0 regardless of the stale triple.
#[test]
fn liquid_ambience_zero_strength_stops_at_the_camera() {
    // The stale triple points far away; the stop arm re-centres, so the
    // distance is 0 and the walk still runs — volume 0.
    let (v, p) = liquid_ambience(0.0, 99999.0, 99999.0, 0.2, (100.0, 200.0), 1.0, false, 0.0)
        .unwrap();
    assert_eq!(v, 0.0);
    assert_eq!(p, 0.0);
}

/// `LegacySoundPlayer.cs:392-397`: beyond the attenuation radius the C#
/// falls out of the `flag` block without touching the live loop — `None`,
/// NOT volume 0 (the loop keeps its last volume).
#[test]
fn liquid_ambience_out_of_range_leaves_the_loop_untouched() {
    assert_eq!(
        liquid_ambience(50.0, 2500.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 0.0),
        None
    );
    // Just inside stays audible.
    assert!(liquid_ambience(50.0, 2499.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 0.0).is_some());
}

/// `LegacySoundPlayer.cs:419-422` + `:1265`/`:1297`: the ambient slider scales, the
/// menu/quiet state zeroes, and `(1 - shimmerAlpha)` mutes the loops while
/// the player is shimmering.
#[test]
fn liquid_ambience_scales_with_the_slider_menu_and_shimmer() {
    let (v, _) = liquid_ambience(50.0, 0.0, 0.0, 0.2, (0.0, 0.0), 0.5, false, 0.0).unwrap();
    assert!((v - 0.1).abs() < 1e-6);
    let (v, _) = liquid_ambience(50.0, 0.0, 0.0, 0.2, (0.0, 0.0), 1.0, true, 0.0).unwrap();
    assert_eq!(v, 0.0);
    let (v, _) = liquid_ambience(50.0, 0.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 0.5).unwrap();
    assert!((v - 0.1).abs() < 1e-6);
    let (v, _) = liquid_ambience(50.0, 0.0, 0.0, 0.2, (0.0, 0.0), 1.0, false, 1.0).unwrap();
    assert_eq!(v, 0.0);
}
}

#[test]
fn s1_e_22_the_legacy_family_pitch_rolls_follow_the_switches() {
    // The dig arm (`LegacySoundPlayer.cs:450`): `Next(-10, 11) * 0.01`.
    let mut draw = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-10, 11), "the dig roll's window");
        5
    };
    assert!((legacy_family_pitch(Family::Dig, &mut draw) - 0.05).abs() < 1e-6, "5 * 0.01 in f32");
    // The case-2 item switch's per-cue windows (`:612-626`) live in
    // `item_use_case2`: 53 (down 0.02), 55 (mirrored up), 132 (0.001),
    // 153 (0.003), 156 (0.002, ×0.6 volume), the default 0.01.
    let seq: [(i32, i32); 6] = [
        (-20, -11),
        (-20, -11),
        (-20, 21),
        (-50, 51),
        (-50, 51),
        (-6, 7),
    ];
    let mut i = 0;
    let mut draw2 = move |lo: i32, hi: i32| {
        assert_eq!((lo, hi), seq[i], "the item roll {}'s window", i);
        let r = seq[i].0 + 1;
        i += 1;
        r
    };
    let (_, _, p53) = item_use_case2(53, 0.0, &mut draw2);
    assert!((p53 - (-19 as f32 * 0.02)).abs() < 1e-6);
    let (_, _, p55) = item_use_case2(55, 0.0, &mut draw2);
    assert!((p55 - 19.0 * 0.02).abs() < 1e-6, "the mirrored 55 arm negates the draw");
    let (_, _, p132) = item_use_case2(132, 0.0, &mut draw2);
    assert!((p132 - (-19 as f32 * 0.001)).abs() < 1e-6);
    let (_, _, p153) = item_use_case2(153, 0.0, &mut draw2);
    assert!((p153 - (-49 as f32 * 0.003)).abs() < 1e-6);
    let (_, _, p156) = item_use_case2(156, 0.0, &mut draw2);
    assert!(
        (p156 - (-49 as f32 * 0.002)).abs() < 1e-6,
        "156 keeps 153's window at the halved 0.002 scale"
    );
    let (_, _, pd) = item_use_case2(999, 0.0, &mut draw2);
    assert!((pd - (-5 as f32 * 0.01)).abs() < 1e-6, "the default -6..7 window");
    // 192 (`:628-630`): `Pitch = Projectile.kiteSoundPitch` — NO draw.
    let mut nodraw = |lo: i32, hi: i32| panic!("192 draws nothing: ({lo}, {hi})");
    let (_, tweak192, p192) = item_use_case2(192, 0.0, &mut nodraw);
    assert_eq!(p192, 0.0, "the kite pitch rides the caller's pitchOffset");
    assert_eq!(tweak192, 1.0);
    // 169 (`:640-643`): the default roll, then `Pitch -= 0.8`.
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-6, 7), "169 takes the default pitch window");
        5
    };
    let (_, _, p169) = item_use_case2(169, 0.0, &mut roll);
    assert!((p169 - (0.05 - 0.8)).abs() < 1e-6, "169 drops 0.8 from the roll");
}

#[test]
fn s1_e_22_get_random_pitch_is_the_variance_walk() {
    // `SoundStyle.GetRandomPitch` (`SoundStyle.cs:40-43`):
    // `NextFloat() * PitchVariance - PitchVariance * 0.5`.
    assert_eq!(get_random_pitch(0.2, 0.0), -0.1, "the draw-0 floor");
    assert_eq!(get_random_pitch(0.2, 1.0), 0.1, "the draw-1 ceiling");
    assert_eq!(get_random_pitch(0.2, 0.5), 0.0, "the draw-0.5 centre");
}

#[test]
fn s1_e_21c_npc_hit_case3_tweaks_the_volume_and_guards_57() {
    // `LegacySoundPlayer.cs:646-672`: styles 20..54 ×0.5, 55/56 ×0.5,
    // 57 ×0.6 — one Next(-10, 11) * 0.01 pitch draw each (`:670`).
    for style in [1, 19, 20, 54, 55, 56, 58] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-10, 11), "style {style}'s pitch window");
            5
        };
        let (tweak, pitch) = npc_hit_case3(style, false, &mut roll).unwrap();
        let want = if (20..=54).contains(&style) || style == 55 || style == 56 { 0.5 } else { 1.0 };
        assert!((tweak - want).abs() < 1e-6, "style {style}");
        assert!((pitch - 0.05).abs() < 1e-6);
    }
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-10, 11));
        -10
    };
    let (tweak, pitch) = npc_hit_case3(57, false, &mut roll).unwrap();
    assert!((tweak - 0.6).abs() < 1e-6, "the 57 arm's ×0.6");
    assert!((pitch - (-0.1)).abs() < 1e-6);
    // The 57 playing guard (`:651-654`) returns BEFORE the pitch draw.
    let mut roll = |_: i32, _: i32| panic!("the guarded play draws nothing");
    assert_eq!(npc_hit_case3(57, true, &mut roll), None);
    // Other styles ignore the 57 slot's state.
    let mut roll = |_: i32, _: i32| 0;
    assert!(npc_hit_case3(1, true, &mut roll).is_some());
}

#[test]
fn s1_e_21c_npc_killed_case4_tweaks_the_volume_and_guards_10() {
    // `LegacySoundPlayer.cs:673-695`: styles 23..57 ×0.5, 61/62 ×0.6 —
    // one Next(-10, 11) * 0.01 pitch draw each (`:693`).
    for style in [1, 22, 23, 57, 58, 61, 62] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-10, 11), "style {style}'s pitch window");
            0
        };
        let (tweak, pitch) = npc_killed_case4(style, false, &mut roll).unwrap();
        let want = if (23..=57).contains(&style) {
            0.5
        } else if style == 61 || style == 62 {
            0.6
        } else {
            1.0
        };
        assert!((tweak - want).abs() < 1e-6, "style {style}");
        assert_eq!(pitch, 0.0);
    }
    // The 10 playing guard (`:686-689`) returns BEFORE the pitch draw.
    let mut roll = |_: i32, _: i32| panic!("the guarded play draws nothing");
    assert_eq!(npc_killed_case4(10, true, &mut roll), None);
    let mut roll = |_: i32, _: i32| 0;
    assert!(npc_killed_case4(10, false, &mut roll).is_some());
}

#[test]
fn s1_e_21a_item_use_case2_remaps_style1_and_tweaks_the_volume() {
    // `LegacySoundPlayer.cs:539-550`: style 1 draws Next(3); 1 → 18, 2 → 19,
    // then the default pitch arm draws Next(-6, 7) (`:632`).
    let seq: [(i32, i32); 2] = [(0, 3), (-6, 7)];
    let mut i = 0;
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), seq[i], "the draw {i}'s window");
        i += 1;
        1 // remap roll 1 → style 18
    };
    let (num, tweak, pitch) = item_use_case2(1, 0.0, &mut roll);
    assert_eq!(num, 18);
    assert_eq!(tweak, 1.0);
    assert!((pitch - 1.0 * 0.01).abs() < 1e-6);
    // The per-style volume arms (`:564-578`): 37 → 0.5, 52 → 0.35,
    // 157 → 0.7, 158 → 0.8, 210 → 0.35 — one default pitch draw each.
    for (style, want) in [(37, 0.5f32), (52, 0.35), (157, 0.7), (158, 0.8), (210, 0.35)] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-6, 7), "style {style}'s default pitch window");
            0
        };
        let (num, tweak, pitch) = item_use_case2(style, 0.0, &mut roll);
        assert_eq!(num, style);
        assert!((tweak - want).abs() < 1e-6, "style {style}");
        assert_eq!(pitch, 0.0);
    }
    // Style 156 (`:624-627`): Next(-50, 51) * 0.002 and Volume *= 0.6.
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-50, 51));
        -50
    };
    let (num, tweak, pitch) = item_use_case2(156, 0.0, &mut roll);
    assert_eq!(num, 156);
    assert!((tweak - 0.6).abs() < 1e-6);
    assert!((pitch - (-50.0 * 0.002)).abs() < 1e-6);
    // The ifs at `:517-535`: 123/116 → 0.5, 129 → 0.6, 124/125 → 0.65,
    // 176 → 0.9.
    for (style, want) in [(123, 0.5f32), (116, 0.5), (129, 0.6), (124, 0.65), (125, 0.65), (176, 0.9)] {
        let mut roll = |_: i32, _: i32| 0;
        let (_, tweak, _) = item_use_case2(style, 0.0, &mut roll);
        assert!((tweak - want).abs() < 1e-6, "style {style}");
    }
}

/// A09-0166 — the prepitched case-2 entry (`LegacySoundPlayer.cs:516-644`):
/// the default `Next(-6, 7)` was already rolled at the call site, but the
/// per-style volume tweaks / pitch overrides still apply (Item129 ×0.6,
/// Item176 ×0.9, 169 −0.8, 26/35/47 musicPitch ×0.75).
#[test]
fn a09_0166_prepitched_item_case2_keeps_the_per_style_tweaks() {
    // No rng draw at all for the ordinary prepitched styles.
    let mut no_draw = |lo: i32, hi: i32| panic!("prepitched draws nothing (asked {lo}..{hi})");
    // Item129 (golf cup explosion): ×0.6 volume, default pitch arm replayed.
    let (num, tweak, pitch) = item_use_case2_prepitched(129, 0.0, 3, &mut no_draw);
    assert_eq!(num, 129);
    assert!((tweak - 0.6).abs() < 1e-6, "C# :521-524 num2 *= 0.6f");
    assert!((pitch - 0.03).abs() < 1e-6, "pre-rolled 3 * 0.01");
    // Item176: ×0.9.
    let (_, tweak, pitch) = item_use_case2_prepitched(176, 0.0, -5, &mut no_draw);
    assert!((tweak - 0.9).abs() < 1e-6, "C# :517-520");
    assert!((pitch - (-0.05)).abs() < 1e-6);
    // Item37/52/157/158/210/123/116/124/125 tweaks survive the prepitched path.
    for (style, want) in [
        (123, 0.5f32),
        (116, 0.5),
        (124, 0.65),
        (125, 0.65),
        (37, 0.5),
        (52, 0.35),
        (157, 0.7),
        (158, 0.8),
        (210, 0.35),
    ] {
        let (_, tweak, _) = item_use_case2_prepitched(style, 0.0, 0, &mut no_draw);
        assert!((tweak - want).abs() < 1e-6, "style {style}");
    }
    // Style 169 drops 0.8 from the pitch (`:640-643`).
    let (_, tweak, pitch) = item_use_case2_prepitched(169, 0.0, 2, &mut no_draw);
    assert_eq!(tweak, 1.0);
    assert!((pitch - (0.02 - 0.8)).abs() < 1e-6);
    // 26/35/47 play at Main.musicPitch with ×0.75 (`:635-639`).
    for style in [26, 35, 47] {
        let (_, tweak, pitch) = item_use_case2_prepitched(style, 0.45, 4, &mut no_draw);
        assert!((tweak - 0.75).abs() < 1e-6, "style {style}");
        assert_eq!(pitch, 0.45, "musicPitch overrides the pre-rolled draw");
    }
    // A prepitched pitch-window style still reaches its own arm (draws rng).
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-20, -11), "style 53 keeps its own window");
        -20
    };
    let (_, tweak, pitch) = item_use_case2_prepitched(53, 0.0, 0, &mut roll);
    assert!((tweak - 0.75).abs() < 1e-6);
    assert!((pitch - (-0.4)).abs() < 1e-6);
}

/// W4-g49 `58 InstrumentSound`'s music-pitch fold
/// (`LegacySoundPlayer.cs:635-639`): the 26/35/47 music styles take
/// `Main.musicPitch` as the instance pitch (the default-arm draw still
/// runs first, `:632`) and ×0.75 volume.
#[test]
fn w4_g49_music_styles_play_at_the_music_pitch() {
    for style in [26, 35, 47] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-6, 7), "the default pitch draw still runs");
            3
        };
        let (num, tweak, pitch) = item_use_case2(style, 0.45, &mut roll);
        assert_eq!(num, style);
        assert!((tweak - 0.75).abs() < 1e-6, "style {style} ×0.75 (`:637`)");
        assert_eq!(pitch, 0.45, "Main.musicPitch overwrites the draw (`:638`)");
    }
}

/// research/32 D4 — the case-2 playing guards and the pool decision
/// (`LegacySoundPlayer.cs:559-562`/`:583-586`/`:589-605`): 53/55/159 refuse
/// a live slot BEFORE the pitch draw; the no-stop style list replaces the
/// slot without a Stop, every other style stops the old instance first.
#[test]
fn w4_d79_item_case2_guards_the_live_slots_and_picks_the_pool_arm() {
    // The guarded styles refuse a live slot BEFORE any draw (the facade
    // checks `item_case2_playing_guard` first; `item_use_case2` stays pure).
    for style in [53, 55, 159] {
        assert!(item_case2_playing_guard(style, true), "style {style} refuses live");
        assert!(!item_case2_playing_guard(style, false), "style {style} plays idle");
    }
    // A dead slot plays: 53/55 keep their windows, 159 cuts x0.75 (`:587`).
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-20, -11));
        -20
    };
    let (_, tweak, _) = item_use_case2(53, 0.0, &mut roll);
    assert!((tweak - 0.75).abs() < 1e-6);
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-6, 7), "159 takes the default pitch window");
        0
    };
    let (_, tweak, _) = item_use_case2(159, 0.0, &mut roll);
    assert!((tweak - 0.75).abs() < 1e-6, "the :587 x0.75");
    // Non-guarded styles ignore the slot state (`:589-593` stops it).
    assert!(!item_case2_playing_guard(1, true));
    // The pool arm: the `:595-605` list keeps the old voice, the default
    // stops it.
    for num in [9, 10, 24, 26, 34, 43, 103, 156, 159, 162, 205] {
        assert!(!item_case2_pool(num), "style {num} replaces without a Stop");
    }
    for num in [1, 2, 18, 19, 37, 52, 53, 55, 127, 177] {
        assert!(item_case2_pool(num), "style {num} stops the old instance");
    }
}

/// S1-E-21i — the grass/door pitch windows (`LegacySoundPlayer.cs:714`
/// case 6, `:736`/`:747` cases 8/9): one draw per play, the exact window
/// and the 0.01 scale.
#[test]
fn s1_e_21i_the_grass_and_door_pitch_windows() {
    // Case 6 (`:714`): Next(-30, 31) * 0.01.
    let mut draw = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-30, 31), "the grass roll's window");
        12
    };
    assert!(
        (legacy_family_pitch(Family::Grass, &mut draw) - 0.12).abs() < 1e-6,
        "12 * 0.01"
    );
    // Cases 8 and 9 (`:736`/`:747`): the shared Next(-20, 21) * 0.01.
    let mut draw = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-20, 21), "the door roll's window");
        -20
    };
    assert!(
        (legacy_family_pitch(Family::Door, &mut draw) - (-0.2)).abs() < 1e-6,
        "-20 * 0.01 — the window floor"
    );
}

/// S1-E-21i — case 28's playing guard (`LegacySoundPlayer.cs:998-1001`)
/// returns BEFORE the pitch draw (`:1005`); a fresh slot draws exactly one
/// Next(-10, 11) * 0.01.
/// S1-E-21g — case 15's style-4 remap + playing guard
/// (`LegacySoundPlayer.cs:826-842`): the roar cases draw NOTHING from
/// `Main.rand` — the only decision is the slot/tweak pair and the guard.
#[test]
fn s1_e_21g_roar_case15_remaps_style4_and_guards_the_slot() {
    // Styles 0..2 keep their slot at full volume.
    for style in 0..=2 {
        assert_eq!(roar_case15(style, false), Some((style as usize, 1.0)));
    }
    // `:829-833` — style 4 → slot 1 at ×0.25 (the Sand Shark's quiet roar).
    let (slot, tweak) = roar_case15(4, false).unwrap();
    assert_eq!(slot, 1);
    assert!((tweak - 0.25).abs() < 1e-6);
    // `:834` — a live slot refuses the play (no instance, no draws).
    assert_eq!(roar_case15(0, true), None);
    assert_eq!(roar_case15(4, true), None);
}

/// S1-E-21g — case 36's Style-is-slot mapping
/// (`LegacySoundPlayer.cs:1320-1335`): `-1` → slot 0 with `Pitch += 0.6`,
/// any other Style keeps its slot at pitch 0; NO guard, NO draws.
#[test]
fn s1_e_21g_roar_case36_maps_the_dash_styles() {
    assert_eq!(roar_case36(-1), (0, 0.6));
    assert_eq!(roar_case36(0), (0, 0.0));
    assert_eq!(roar_case36(2), (2, 0.0));
}

#[test]
fn s1_e_21i_mech_case28_guards_before_the_pitch_draw() {
    // The live-instance refusal draws nothing.
    let mut roll = |_: i32, _: i32| panic!("the guarded play draws nothing");
    assert_eq!(mech_case28(true, &mut roll), None);
    // A fresh slot draws one pitch in the ±0.10 window.
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (-10, 11), "the mech roll's window");
        7
    };
    assert!(
        (mech_case28(false, &mut roll).unwrap() - 0.07).abs() < 1e-6,
        "7 * 0.01"
    );
}

/// S1-E-21f — case 1 (`LegacySoundPlayer.cs:503-515`): ONE `Next(3)` slot
/// pick, NO pitch draw; cases 7/16 (`:725`/`:851`) roll the ±0.10 window.
#[test]
fn s1_e_21f_the_hurt_pick_and_the_grab_jump_windows() {
    // Case 1: exactly one Next(0, 3) — the slot pick.
    let mut roll = |lo: i32, hi: i32| {
        assert_eq!((lo, hi), (0, 3), "the hurt slot pick's window");
        2
    };
    assert_eq!(player_hit_case1(&mut roll), 2);
    // Case 7 (Grab) and case 16 (DoubleJump): one Next(-10, 11) * 0.01 each.
    for family in [Family::Grab, Family::DoubleJump] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-10, 11), "the ±0.10 window");
            -10
        };
        assert!(
            (legacy_family_pitch(family, &mut roll) - (-0.1)).abs() < 1e-6,
            "{family:?}: -10 * 0.01 — the window floor"
        );
    }
}

/// S1-E-21f — case 19 (`LegacySoundPlayer.cs:871-910`): the playing guard
/// refuses BEFORE any draw; styles 2/3 cut ×0.75 with the ±0.10 roll,
/// styles 4/5 cut ×0.75 with the narrow Next(-20, 1) roll, the plain
/// styles keep volume 1 with ±0.10.
#[test]
fn s1_e_21f_splash_case19_guards_and_tweaks_per_style() {
    // The live-slot refusal draws nothing (`:872-874`).
    let mut roll = |_: i32, _: i32| panic!("the guarded play draws nothing");
    assert_eq!(splash_case19(0, true, &mut roll), None);
    // Styles 0/1: volume 1, the ±0.10 window (`:888`).
    for style in [0, 1] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-10, 11), "the plain splash window");
            5
        };
        let (tweak, pitch) = splash_case19(style, false, &mut roll).unwrap();
        assert!((tweak - 1.0).abs() < 1e-6, "style {style}: no volume cut");
        assert!((pitch - 0.05).abs() < 1e-6, "5 * 0.01");
    }
    // Styles 2/3 (shimmer): ×0.75, the same ±0.10 window (`:877-880`/:888).
    for style in [2, 3] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-10, 11));
            -3
        };
        let (tweak, pitch) = splash_case19(style, false, &mut roll).unwrap();
        assert!((tweak - 0.75).abs() < 1e-6, "style {style}: the shimmer cut");
        assert!((pitch - (-0.03)).abs() < 1e-6);
    }
    // Styles 4/5 (the liquid-merge shimmer): ×0.75 AND Next(-20, 1)
    // (`:881-885`) — the narrow, negative-only window.
    for style in [4, 5] {
        let mut roll = |lo: i32, hi: i32| {
            assert_eq!((lo, hi), (-20, 1), "the merge-shimmer window");
            -20
        };
        let (tweak, pitch) = splash_case19(style, false, &mut roll).unwrap();
        assert!((tweak - 0.75).abs() < 1e-6);
        assert!((pitch - (-0.2)).abs() < 1e-6, "the window floor");
    }
}

/// S1-E-21f — case 38 (`LegacySoundPlayer.cs:1348-1361`): the starGame
/// ×0.15 cut, then TWO draws in order — `Next(5)` slot, then
/// `Next(-40, 41) * 0.002` pitch.
#[test]
fn s1_e_21f_coin_case38_draws_slot_then_pitch() {
    let mut draws: Vec<(i32, i32)> = Vec::new();
    let mut roll = |lo: i32, hi: i32| {
        draws.push((lo, hi));
        match draws.len() {
            1 => 4,  // the slot pick
            _ => 40, // the pitch roll
        }
    };
    let (slot, tweak, pitch) = coin_pickup_case38(true, &mut roll);
    assert_eq!(draws, vec![(0, 5), (-40, 41)], "slot first, pitch second");
    assert_eq!(slot, 4);
    assert!((tweak - 0.15).abs() < 1e-6, "the starGame cut");
    assert!((pitch - 0.08).abs() < 1e-6, "40 * 0.002");
    // No starGame: volume stays 1, the same two draws.
    let mut n = 0;
    let mut roll = |_: i32, _: i32| {
        n += 1;
        0
    };
    let (_, tweak, _) = coin_pickup_case38(false, &mut roll);
    assert!((tweak - 1.0).abs() < 1e-6);
    assert_eq!(n, 2, "the draws are unconditional");
}
