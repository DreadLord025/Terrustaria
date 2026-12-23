//! The tracked-sound layer — `Terraria.Audio`'s `SoundPlayer` /
//! `ActiveSound` / `SoundStyle` / `SoundPlayOverrides` (`SoundPlayer.cs:1-158`,
//! `ActiveSound.cs:1-166`, `SoundStyle.cs:1-46`, `SoundPlayOverrides.cs`,
//! S1-E-23). The pool is `ReLogic`'s `SlotVector<ActiveSound>(4096)`
//! (`SoundPlayer.cs:9`, ported in `tr_core::slot`); every tracked sound lives
//! in a versioned slot the callers hold as a `SlotId` (`SceneState.cs:32-34`'s
//! blizzard ids, the NPC `localAI` float dance via `SlotId::to_float`).
//!
//! What the layer does that the fire-and-forget legacy path does not: the
//! sound stays addressable — `ActiveSound.Update` re-computes the intended
//! volume every frame against the live listener (`ActiveSound.cs:127-140`'s
//! `DetermineIntendedVolume`, `:142-165`), the looped plays carry a
//! `LoopedPlayCondition` that stops them the moment it turns false, and the
//! `MaxTrackedInstances` cap rejects new plays of a full style
//! (`SoundEngine.cs:130`'s `GetActiveSoundCount` guard).
//!
//! Engine deviations (ANALYSIS, S1-E-23): the per-frame re-pan of
//! `DetermineIntendedVolume` (`ActiveSound.cs:148`) reaches the PLAYING
//! source through shared atomic gains (the liquid-loop `PannedShared`
//! shape) rather than XNA's `SoundEffectInstance.Pan`. The per-frame
//! `Sound.Pitch = Pitch` (`:136-138`) rides `rodio::Sink::set_speed`
//! (`2^pitch`, the same playback-rate meaning as XNA's pitch): the
//! creation buffer is already resampled by the style's rolled pitch
//! (`audio.rs:6651-6655`), so the sink carries only the delta against
//! that baked pitch. The headless seam (no sink) applies neither, and
//! `SoundInstanceGarbageCollector` maps to nothing (rodio drops its
//! finished sources).

use tr_core::slot::{SlotId, SlotVector};

use crate::sound::Listener;

/// `Terraria.Audio.SoundType` (`SoundType.cs:3-9`): the slider
/// `DetermineIntendedVolume` multiplies by (`ActiveSound.cs:152-163`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundType {
    /// `Main.soundVolume`.
    Sound,
    /// `Main.ambientVolume`.
    Ambient,
    /// `Main.musicVolume`.
    Music,
}

/// The `SoundStyle` stand-in for the tracked plays (`SoundStyle.cs:6-46`'s
/// volume/pitch-variance/type + `LegacySoundStyle.cs`'s trackable identity:
/// the cue family and its variations). The C# compares the `SoundStyle`
/// reference itself (`SoundPlayer.cs:135`'s `value.Style == style`, `:151`);
/// the port compares the whole copied style value — an equal cue plus every
/// baked field (`variations`, `volume`, `pitch_variance`, type, cap) matches,
/// so the sibling `= <base>.WithVolume(0.4f)` clones that share a cue but
/// differ in volume stay distinct. Deliberate deviation, recorded in
/// docs/ANALYSIS.md (S1-E-23).
#[derive(Clone, Debug, PartialEq)]
pub struct TrackedStyle {
    /// The trackable base asset name (`Sounds/Custom/<cue>.xnb`, the
    /// `LegacySoundPlayer.cs:257` path); the variation assets are
    /// `<cue>_<n>` for `variations > 1` (`SoundID.cs:1210-1229`).
    pub cue: &'static str,
    /// `LegacySoundStyle.Variations` (`LegacySoundStyle.cs:14`).
    pub variations: u32,
    /// `SoundStyle.Volume` (`SoundStyle.cs:16`).
    pub volume: f32,
    /// `SoundStyle.PitchVariance` (`SoundStyle.cs:18`) — `GetRandomPitch`
    /// draws `NextFloat() * variance - variance * 0.5` (`:40-43`).
    pub pitch_variance: f32,
    /// `SoundStyle.Type` (`SoundStyle.cs:20`).
    pub sound_type: SoundType,
    /// `LegacySoundStyle.MaxTrackedInstances` (`LegacySoundStyle.cs:18`'s
    /// `_maxTrackedInstances`, getter `:34`) — 0 is uncapped.
    pub max_tracked_instances: u32,
}

/// `SoundID.CreateTrackable`'s `maxInstances` (`SoundID.cs:1210-1229`) is now a
/// generated column (`soundid.rs`'s `SoundStyleDef::max_instances`), read
/// directly in [`TrackedStyle::by_name`] — the only non-zero declaration is
/// `DD2_FlameburstTowerShot = CreateTrackable("dd2_flameburst_tower_shot", 3,
/// SoundType.Sound, 6)` (`SoundID.cs:858`); every other `CreateTrackable`
/// leaves the `0` default (`SoundEngine.cs:130` — 0 is uncapped).

impl TrackedStyle {
    /// W4-d80 — resolve a `SoundID` field name to its tracked style through
    /// the generated `SOUND_STYLES` table (`soundid.rs`, the `SoundID.cs`
    /// static-ctor port): the trackable base name, the variation count, the
    /// baked volume/pitch-variance, the slider type and the
    /// `maxInstances` cap (`SoundStyleDef::max_instances`). `None` for a
    /// non-trackable or unknown name.
    pub fn by_name(name: &str) -> Option<Self> {
        let def = crate::soundid::SOUND_STYLES.iter().find(|s| s.name == name)?;
        let cue = def.trackable?;
        Some(Self {
            cue,
            variations: u32::from(def.variations),
            volume: def.volume,
            pitch_variance: def.pitch_variance,
            sound_type: match def.sound_type {
                1 => SoundType::Ambient,
                2 => SoundType::Music,
                _ => SoundType::Sound,
            },
            max_tracked_instances: u32::from(def.max_instances),
        })
    }

    /// `SoundStyle.GetRandomSound` for the trackable family: the `Style`
    /// getter picks the variation — `LegacySoundStyle.Random.Next(_style,
    /// _style + Variations)` (`LegacySoundStyle.cs:21-28`) — and the port
    /// resolves it to the `<cue>_<n>` asset. `rng` is the engine's
    /// `LegacySoundStyle.Random` stand-in (the C# seeds the static with
    /// `Environment.TickCount`; ANALYSIS, S1-E-23).
    pub fn random_sound(&self, rng: &mut tr_core::unified_random::UnifiedRandom) -> String {
        if self.variations != 1 {
            let n = rng.next_range(0, self.variations as i32).max(0) as u32;
            format!("{}_{}", self.cue, n)
        } else {
            self.cue.to_string()
        }
    }

    /// `SoundStyle.GetRandomPitch` (`SoundStyle.cs:40-43`) — the roll rides
    /// the `SoundStyle._random` static's stand-in (a second unobservable
    /// stream, distinct from `LegacySoundStyle.Random`).
    pub fn get_random_pitch(&self, rng: &mut tr_core::unified_random::UnifiedRandom) -> f32 {
        rng.next_float() * self.pitch_variance - self.pitch_variance * 0.5
    }
}

/// `Terraria.Audio.SoundPlayOverrides` (`SoundPlayOverrides.cs`): the
/// caller's `Volume` override (`ActiveSound.cs:37-43`'s `UseOverrides`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SoundPlayOverrides {
    /// `SoundPlayOverrides.Volume` — `Some` replaces the ActiveSound's
    /// default 1 (`ActiveSound.cs:49`).
    pub volume: Option<f32>,
}

/// `ActiveSound.LoopedPlayCondition` (`ActiveSound.cs:9`): the looped play
/// stops the moment it turns false (`:131-135`).
pub type LoopedPlayCondition = Box<dyn Fn() -> bool + Send>;

/// `Terraria.Audio.ActiveSound` (`ActiveSound.cs:7-166`): one tracked sound —
/// its style, its live position/volume override, the instance pitch and the
/// engine sink. The engine (`audio.rs`) builds it with the initial gain
/// already applied (`:85`'s `Volume = DetermineIntendedVolume()`); the
/// per-frame [`ActiveSound::update`] keeps the volume, pan and pitch live.
pub struct ActiveSound {
    /// `ActiveSound.IsGlobal` (`:11`): a global play skips the attenuation
    /// and the pan (`:145-150`).
    pub is_global: bool,
    /// `ActiveSound.Position` (`:13`) — live: the sizzle site re-points it
    /// every update (`Player.cs:28821-28833`).
    pub position: (f32, f32),
    /// `ActiveSound.Volume` (`:15`): the caller's override the per-frame
    /// update multiplies in (`SceneState.cs:258-280`'s split).
    pub volume: f32,
    /// `ActiveSound.Pitch` (`:17`): the instance pitch — seeded with the
    /// creation roll (`:83-84`'s `Pitch += Style.GetRandomPitch()`), then
    /// live: callers overwrite it every tick (`Projectile.cs:38916/38950/
    /// 41680`, the RC-car / Jim's-drone engine loops) and `update` applies
    /// it (`:138`'s `Sound.Pitch = Pitch`).
    pub pitch: f32,
    /// `ActiveSound.Condition` (`:19`) — the looped play's stop condition.
    pub condition: Option<LoopedPlayCondition>,
    /// `ActiveSound.Style` (`:23`) — the port's copied fields (the cue
    /// identity, the style volume, the slider type).
    pub style: TrackedStyle,
    /// `ActiveSound.Sound` (`:21`) — the engine instance: a rodio sink (the
    /// port's `SoundEffectInstance`; `None` headless).
    sound: Option<rodio::Sink>,
    /// The explicit pause state: rodio exposes no `SoundState` query, so the
    /// `Pause`/`Resume` pair (`:111-125`) records it here — `IsPlaying`
    /// (`:25-35`) reads `State == Playing`, which is false while paused.
    paused: bool,
    /// The pan baked at creation — `MathHelper.Clamp(vector.X /
    /// (MaxWorldViewSize.X * 0.5), -1, 1)` (`ActiveSound.cs:148`). The live
    /// re-pan goes through `pan_gains` (the C#
    /// `DetermineIntendedVolume` rewrites `Sound.Pan` every `Update`,
    /// `:136-138`); this field keeps the creation value for the engine seam.
    pan: f32,
    /// The pitch baked into the creation buffer's resample (`audio.rs:6651`
    /// re-steps the PCM by `2^pitch.clamp(-1, 1)` once). [`ActiveSound::update`]
    /// scales the sink's playback rate by the remaining ratio, so the
    /// effective pitch is always the absolute `self.pitch` — the C#
    /// `Sound.Pitch = Pitch` write (`:138`).
    base_pitch: f32,
    /// The live stereo gains of the playing source (`:148`) — the same
    /// `Arc<AtomicU32>` handle the liquid loops use, read per sample by the
    /// audio thread. `None` headless (no sink).
    pan_gains: Option<crate::audio::LiquidPanGains>,
    /// The test seam: a headless run has no output device, so the pool tests
    /// force the playing state to exercise the count/cap/update paths.
    #[cfg(test)]
    test_playing: bool,
    /// The test seam: the headless tracked plays have no sink, so the pool
    /// would reap every sound on its first update — the flag keeps the
    /// addressable slot alive for the ensure/follow witnesses.
    #[cfg(test)]
    test_keep_alive: bool,
}

/// XNA `SoundEffectInstance.Pitch` (octaves) as a playback-rate factor:
/// `2^pitch`, clamped to XNA's `-1..1` range — the same clamp the creation
/// resample applies (`audio.rs:6651`).
fn pitch_rate(pitch: f32) -> f32 {
    2.0f32.powf(pitch.clamp(-1.0, 1.0))
}

/// The live `Sound.Pitch = Pitch` (`ActiveSound.cs:138`) sink rate. The
/// creation buffer already carries `base_pitch` (`audio.rs:6651-6655`
/// resampled the PCM by `pitch_rate(base_pitch)`), so the sink scales by the
/// ratio that makes the effective pitch the absolute `pitch`.
fn pitch_sink_speed(pitch: f32, base_pitch: f32) -> f32 {
    pitch_rate(pitch) / pitch_rate(base_pitch)
}

impl ActiveSound {
    /// The engine constructor — every field the C# ctors set
    /// (`:45-78`), plus the baked pan and the pre-built sink. The C#
    /// `Play`/`PlayLooped` end with a trailing `Update()` after the
    /// garbage-collector track (`:87-88`); that runs at this crate's engine
    /// seam, after the sink is attached (`audio.rs:6712-6719`), not here.
    pub(crate) fn new(
        style: TrackedStyle,
        position: (f32, f32),
        is_global: bool,
        overrides: SoundPlayOverrides,
        condition: Option<LoopedPlayCondition>,
        sound: Option<rodio::Sink>,
        pan: f32,
        pitch: f32,
    ) -> Self {
        Self {
            is_global,
            position,
            volume: overrides.volume.unwrap_or(1.0),
            pitch,
            condition,
            style,
            sound,
            paused: false,
            pan,
            base_pitch: pitch.clamp(-1.0, 1.0),
            pan_gains: None,
            #[cfg(test)]
            test_playing: false,
            #[cfg(test)]
            test_keep_alive: false,
        }
    }

    /// `ActiveSound.IsPlaying` (`:25-35`): the instance's `State == Playing`
    /// — a finished rodio sink is empty, and the explicit `paused` flag
    /// stands in for the `State == Paused` arm (`SoundPlayer.Update` reaps a
    /// paused sound, `SoundPlayer.cs:101-126`); the test seam forces the
    /// state.
    pub fn is_playing(&self) -> bool {
        if self.paused {
            return false;
        }
        #[cfg(test)]
        if self.test_playing || self.test_keep_alive {
            return true;
        }
        self.sound.as_ref().is_some_and(|sink| !sink.empty())
    }

    /// `ActiveSound.Stop` (`:103-109`).
    pub fn stop(&mut self) {
        if let Some(sink) = &self.sound {
            sink.stop();
        }
    }

    /// `ActiveSound.Pause` (`:111-117`): only a Playing instance pauses
    /// (`Sound != null && Sound.State == SoundState.Playing`; a paused,
    /// stopped or headless sound is a no-op).
    pub fn pause(&mut self) {
        if !self.is_playing() {
            return;
        }
        self.paused = true;
        if let Some(sink) = &self.sound {
            sink.pause();
        }
    }

    /// `ActiveSound.Resume` (`:119-125`): only a Paused instance resumes
    /// (`Sound != null && Sound.State == SoundState.Paused`).
    pub fn resume(&mut self) {
        if !self.paused {
            return;
        }
        self.paused = false;
        if let Some(sink) = &self.sound {
            sink.play();
        }
    }

    /// `ActiveSound.Update` (`:127-140`): the loop condition stops the sound
    /// outright, then `Sound.Volume = volume; Sound.Pitch = Pitch`
    /// (`:136-138`) re-applies both every frame — the volume live on the
    /// sink, the pitch as the sink's playback rate against the creation
    /// resample (`base_pitch`). `music_volume` is `Main.musicVolume` (the
    /// `SoundType.Music` arm's live slider, `:160-162`).
    pub fn update(&mut self, listener: &Listener, music_volume: f32) {
        // `:129` — the whole body is guarded by `if (Sound != null)`: a
        // headless/unsinked sound never evaluates the loop condition and
        // never writes volume/pitch/pan.
        if self.sound.is_none() {
            return;
        }
        if let Some(condition) = &self.condition {
            if !condition() {
                self.stop();
                return;
            }
        }
        let gain = self.determine_intended_volume(listener, music_volume);
        if let Some(sink) = &self.sound {
            sink.set_volume(gain);
            // `:138` — `Sound.Pitch = Pitch`: XNA's instance pitch is a
            // playback-rate factor (`2^pitch`); rodio 0.20's `Sink::set_speed`
            // updates the playing source's rate live (periodic accessor).
            sink.set_speed(pitch_sink_speed(self.pitch, self.base_pitch));
        }
        // `:147-148` — the live pan, `Sound.Pan = Clamp(vector.X /
        // (MaxWorldViewSize.X * 0.5), -1, 1)` against the current camera
        // centre (a global sound keeps pan 0). The source reads the shared
        // atomics per sample, so the write is audible without a rebuild.
        if let Some(gains) = &self.pan_gains {
            let pan = if self.is_global {
                0.0
            } else {
                let dx = self.position.0 - listener.camera_center.0;
                (dx / (crate::sound::MAX_WORLD_VIEW_WIDTH * 0.5)).clamp(-1.0, 1.0)
            };
            let (left, right) = crate::sound::pan_gains(pan);
            gains.store_left(left);
            gains.store_right(right);
        }
    }

    /// `ActiveSound.DetermineIntendedVolume` (`:142-165`): the attenuation
    /// (unless global), × `Style.Volume × Volume`, × the `SoundType`'s
    /// slider (`:152-163` — `Main.soundVolume` / `Main.ambientVolume` /
    /// `Main.musicVolume`), clamped to 0..1. The `Sound.Pan` write (`:148`)
    /// is the live leg in [`ActiveSound::update`].
    pub fn determine_intended_volume(&self, listener: &Listener, music_volume: f32) -> f32 {
        let mut num = 1.0;
        if !self.is_global {
            // `:147-150`.
            let dx = self.position.0 - listener.camera_center.0;
            let dy = self.position.1 - listener.camera_center.1;
            let distance = (dx * dx + dy * dy).sqrt();
            num = (1.0 - distance / crate::sound::SOUND_ATTENUATION_DISTANCE).clamp(0.0, 1.0);
        }
        num *= self.style.volume * self.volume;
        // `:152-163`: the slider per `SoundType` — `Music` reads the live
        // `Main.musicVolume` the engine mirrors into `Audio::music_volume`
        // (`Main.cs:11330-11333` gates the music stream on it).
        num *= match self.style.sound_type {
            SoundType::Sound => listener.sound_volume,
            SoundType::Ambient => listener.ambient_volume,
            SoundType::Music => music_volume,
        };
        num.clamp(0.0, 1.0)
    }

    /// The baked pan (read by the engine at creation).
    pub(crate) fn pan(&self) -> f32 {
        self.pan
    }

    /// The test seam: force the playing state.
    #[cfg(test)]
    pub(crate) fn set_test_playing(&mut self, playing: bool) {
        self.test_playing = playing;
    }

    /// The test seam: keep the headless slot addressable across pool
    /// updates (no sink, so `is_playing` would reap it otherwise).
    #[cfg(test)]
    pub(crate) fn set_test_keep_alive(&mut self, keep: bool) {
        self.test_keep_alive = keep;
    }

    /// The engine attaches the built instance after computing the initial
    /// gain (`ActiveSound.cs:85`'s order — `DetermineIntendedVolume` at
    /// creation, then the instance starts).
    pub(crate) fn attach_sink(&mut self, sink: rodio::Sink) {
        self.sound = Some(sink);
    }

    /// The engine's live-pan handle (`ActiveSound.cs:148`): the source's
    /// stereo gains, re-stored by every [`ActiveSound::update`].
    pub(crate) fn attach_pan_gains(&mut self, gains: crate::audio::LiquidPanGains) {
        self.pan_gains = Some(gains);
    }
}

/// `Terraria.Audio.SoundPlayer` (`SoundPlayer.cs:7-158`): the 4096-slot
/// pool. `Update` runs per frame (`SoundEngine.cs:64`) and reaps the dead;
/// `GetActiveSoundCount` feeds the `MaxTrackedInstances` cap
/// (`SoundEngine.cs:130`).
pub struct SoundPlayer {
    tracked_sounds: SlotVector<Option<ActiveSound>>,
    /// `SoundEngine.AreSoundsPaused` (`SoundEngine.cs:15`): the pause flip's
    /// edge state.
    are_sounds_paused: bool,
}

impl Default for SoundPlayer {
    fn default() -> Self {
        Self {
            tracked_sounds: SlotVector::new(4096),
            are_sounds_paused: false,
        }
    }
}

impl SoundPlayer {
    /// `SoundEngine.PlayTrackedSound`'s `MaxTrackedInstances` guard
    /// (`SoundEngine.cs:130`): a full style rejects the play. The
    /// distance guard (`SoundPlayer.cs:20-23`) and the sink construction
    /// stay at the [`crate::audio::Audio`] seam (they need the decoded cue
    /// and the live listener).
    pub fn style_is_at_cap(&self, style: &TrackedStyle) -> bool {
        style.max_tracked_instances > 0
            && self.get_active_sound_count(style) >= style.max_tracked_instances as usize
    }

    /// `SoundPlayer.Play/PlayLooped`'s `Add` (`SoundPlayer.cs:25`/`:42`/
    /// `:59`): the engine hands over the built [`ActiveSound`].
    pub(crate) fn add(&mut self, sound: ActiveSound) -> SlotId {
        self.tracked_sounds.add(Some(sound))
    }

    /// `SoundPlayer.GetActiveSound` (`SoundPlayer.cs:62-71`).
    pub fn get_active_sound(&self, id: SlotId) -> Option<&ActiveSound> {
        self.tracked_sounds.get(id)?.as_ref()
    }

    /// The `GetActiveSound(...)` reference the C# mutates through
    /// (`SceneState.cs:233`'s `activeSound3.Volume = ...`).
    pub fn get_active_sound_mut(&mut self, id: SlotId) -> Option<&mut ActiveSound> {
        self.tracked_sounds.get_mut(id)?.as_mut()
    }

    /// `SoundEngine.Update`'s pause half (`SoundEngine.cs:54-63`): the
    /// `FocusHelper.PauseSounds` edge flips the whole pool
    /// (`SoundPlayer.cs:73-89`).
    pub fn update_pause_state(&mut self, pause_sounds: bool) {
        if !self.are_sounds_paused && pause_sounds {
            let ids: Vec<SlotId> = self.tracked_sounds.pairs().map(|(id, _)| id).collect();
            for id in ids {
                if let Some(sound) = self.tracked_sounds.get_mut(id).and_then(|o| o.as_mut()) {
                    sound.pause();
                }
            }
            self.are_sounds_paused = true;
        } else if self.are_sounds_paused && !pause_sounds {
            let ids: Vec<SlotId> = self.tracked_sounds.pairs().map(|(id, _)| id).collect();
            for id in ids {
                if let Some(sound) = self.tracked_sounds.get_mut(id).and_then(|o| o.as_mut()) {
                    sound.resume();
                }
            }
            self.are_sounds_paused = false;
        }
    }

    /// `SoundPlayer.StopAll` (`SoundPlayer.cs:91-99`): the Reload path
    /// (`SoundEngine.cs:76-80`) — the port has no hot-reload, the API stays
    /// for completeness.
    pub fn stop_all(&mut self) {
        let ids: Vec<SlotId> = self.tracked_sounds.pairs().map(|(id, _)| id).collect();
        for id in ids {
            if let Some(sound) = self.tracked_sounds.get_mut(id).and_then(|o| o.as_mut()) {
                sound.stop();
            }
        }
        self.tracked_sounds.clear();
    }

    /// `SoundPlayer.Update` (`SoundPlayer.cs:101-126`): every sound updates
    /// against the live listener and the dead ones leave the pool.
    /// `music_volume` is `Main.musicVolume` (the `SoundType.Music` arm).
    pub fn update(&mut self, listener: &Listener, music_volume: f32) {
        // The full live set: the reap happens inside the loop, so this
        // snapshot is every current id, not a pre-computed dead list.
        let mut ids: Vec<SlotId> = Vec::new();
        for (id, _) in self.tracked_sounds.pairs() {
            ids.push(id);
        }
        for id in ids {
            if let Some(sound) = self.tracked_sounds.get_mut(id).and_then(|o| o.as_mut()) {
                sound.update(listener, music_volume);
                if !sound.is_playing() {
                    self.tracked_sounds.remove(id);
                }
            }
        }
    }

    /// `SoundPlayer.GetActiveSoundCount` (`SoundPlayer.cs:128-141`): the
    /// playing instances of one style (the full style value is the identity,
    /// matching the C#'s `value.Style == style` reference compare, `:135`).
    pub fn get_active_sound_count(&self, style: &TrackedStyle) -> usize {
        self.tracked_sounds
            .pairs()
            .filter_map(|(_, sound)| sound.as_ref())
            .filter(|sound| &sound.style == style && sound.is_playing())
            .count()
    }

    /// `SoundPlayer.FindActiveSound` (`SoundPlayer.cs:143-157`) — note the
    /// C# has no `IsPlaying` filter here.
    pub fn find_active_sound(&self, style: &TrackedStyle) -> Option<&ActiveSound> {
        self.tracked_sounds
            .pairs()
            .find(|(_, sound)| sound.as_ref().is_some_and(|s| &s.style == style))
            .and_then(|(_, sound)| sound.as_ref())
    }

    /// The pool-entry count of one style (no `IsPlaying` filter — the
    /// `find_active_sound` semantics) — the test seam the headless flows
    /// count plays through (no output device ever drains an entry); the
    /// reader is `Audio::tracked_count_for`.
    #[allow(dead_code)] // test-only reader (Audio::tracked_count_for, also test-only)
    pub fn count_style_entries(&self, style: &TrackedStyle) -> usize {
        self.tracked_sounds
            .pairs()
            .filter(|(_, sound)| sound.as_ref().is_some_and(|s| &s.style == style))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blizzard outside loop's style (`SoundID.cs:846`'s
    /// `CreateTrackable("blizzard_strong_loop", SoundType.Ambient)
    /// .WithVolume(0.5f)`).
    fn strong_style() -> TrackedStyle {
        TrackedStyle {
            cue: "blizzard_strong_loop",
            variations: 1,
            volume: 0.5,
            pitch_variance: 0.0,
            sound_type: SoundType::Ambient,
            max_tracked_instances: 0,
        }
    }

    fn capped_style(cap: u32) -> TrackedStyle {
        TrackedStyle {
            max_tracked_instances: cap,
            ..strong_style()
        }
    }

    fn sound(style: TrackedStyle, overrides: SoundPlayOverrides) -> ActiveSound {
        ActiveSound::new(style, (0.0, 0.0), true, overrides, None, None, 0.0, 0.0)
    }

    #[test]
    fn the_pool_tracks_addresses_and_reaps_the_dead() {
        // `SoundPlayer.cs:25`'s Add + `:101-126`'s Update: a live sound stays
        // addressable through its SlotId, a dead one leaves the pool.
        let mut player = SoundPlayer::default();
        let mut active = sound(strong_style(), SoundPlayOverrides::default());
        active.set_test_playing(true);
        let id = player.add(active);
        assert!(player.get_active_sound(id).is_some());
        assert_eq!(player.get_active_sound_count(&strong_style()), 1);

        // The instance finishes: the update reaps the slot.
        let stale = player.get_active_sound_mut(id).unwrap();
        stale.set_test_playing(false);
        player.update(& Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        }, 1.0);
        assert!(
            player.get_active_sound(id).is_none(),
            "Update removed the finished sound"
        );
        assert_eq!(player.get_active_sound_count(&strong_style()), 0);
    }

    #[test]
    fn the_max_tracked_instances_cap_rejects_a_full_style() {
        // `SoundEngine.cs:130-133`: `GetActiveSoundCount(style) >=
        // style.MaxTrackedInstances` → `SlotId.Invalid` (the play seam's
        // rejection is asserted through `style_is_at_cap`).
        let mut player = SoundPlayer::default();
        let mut first = sound(capped_style(1), SoundPlayOverrides::default());
        first.set_test_playing(true);
        let id = player.add(first);
        assert!(player.style_is_at_cap(&capped_style(1)));
        assert!(!player.style_is_at_cap(&strong_style()), "0 is uncapped");

        // A finished instance frees the cap (the count filters on
        // IsPlaying, `SoundPlayer.cs:135`).
        player
            .get_active_sound_mut(id)
            .unwrap()
            .set_test_playing(false);
        assert!(!player.style_is_at_cap(&capped_style(1)));
    }

    #[test]
    fn the_blizzard_split_rides_the_volume_override() {
        // `SceneState.cs:258-280`: the split lands on the ActiveSound.Volume
        // override and DetermineIntendedVolume multiplies the style's 0.5
        // and the ambient slider in (`ActiveSound.cs:151-158`).
        let mut player = SoundPlayer::default();
        let id = player.add(sound(strong_style(), SoundPlayOverrides::default()));
        let listener = Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 0.8,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        let gain = {
            let sound_ref = player
                .get_active_sound_mut(id)
                .expect("the added sound is live");
            sound_ref.volume = 0.9;
            sound_ref.determine_intended_volume(&listener, 1.0)
        };
        assert!((gain - 0.5 * 0.9 * 0.8).abs() < 1e-6, "gain {gain}");
    }

    #[test]
    fn the_variation_and_pitch_picks_follow_the_style() {
        // `LegacySoundStyle.cs:21-28`'s variation pick + `SoundStyle.cs:40-43`'s
        // pitch roll — deterministic over the fixed-seed stand-ins.
        let style = TrackedStyle {
            cue: "dd2_betsy_wind_attack",
            variations: 3,
            volume: 1.0,
            pitch_variance: 0.1,
            sound_type: SoundType::Sound,
            max_tracked_instances: 0,
        };
        let mut legacy_rng = tr_core::unified_random::UnifiedRandom::new(42);
        let mut pitch_rng = tr_core::unified_random::UnifiedRandom::new(42);
        let asset = style.random_sound(&mut legacy_rng);
        assert!(
            asset.starts_with("dd2_betsy_wind_attack_"),
            "asset {asset}"
        );
        let pitch = style.get_random_pitch(&mut pitch_rng);
        assert!(
            pitch >= -0.05 && pitch <= 0.05,
            "the roll sits inside ±variance/2: {pitch}"
        );
        let single = TrackedStyle {
            variations: 1,
            ..style
        };
        let mut rng = tr_core::unified_random::UnifiedRandom::new(1);
        assert_eq!(
            single.random_sound(&mut rng),
            "dd2_betsy_wind_attack",
            "one variation keeps the base name"
        );
    }

    fn quiet_listener() -> Listener {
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

    /// `ActiveSound.cs:136-138` — `Sound.Pitch = Pitch` every frame: the
    /// update drives the playing sink's playback rate (`2^pitch`). A live
    /// overwrite (the RC-car / Jim's-drone engine loops, `Projectile.cs:38916`
    /// /`:38950` /`:41680`) reaches the sink on the next update.
    #[test]
    fn the_live_pitch_sets_the_sink_speed() {
        let mut active = sound(strong_style(), SoundPlayOverrides::default());
        active.pitch = 0.25;
        let (sink, _output) = rodio::Sink::new_idle();
        active.attach_sink(sink);
        let listener = quiet_listener();
        active.update(&listener, 1.0);
        let speed = active.sound.as_ref().unwrap().speed();
        assert!(
            (speed - 2.0f32.powf(0.25)).abs() < 1e-6,
            "the live pitch reaches the sink: speed {speed}"
        );
        // The caller rewrites Pitch every tick (absolute XNA write, not +=).
        active.pitch = -0.5;
        active.update(&listener, 1.0);
        let speed = active.sound.as_ref().unwrap().speed();
        assert!(
            (speed - 2.0f32.powf(-0.5)).abs() < 1e-6,
            "the overwrite replaces the rate: speed {speed}"
        );
        // Pitch 0 is the normal rate; XNA clamps to ±1 octave.
        active.pitch = 0.0;
        active.update(&listener, 1.0);
        assert!((active.sound.as_ref().unwrap().speed() - 1.0).abs() < 1e-6);
        active.pitch = 5.0;
        active.update(&listener, 1.0);
        assert!((active.sound.as_ref().unwrap().speed() - 2.0).abs() < 1e-6);
    }

    /// `ActiveSound.cs:83-84` + `:138` — the creation roll is already
    /// resampled into the buffer by `audio.rs:6651-6655`; the creation
    /// `Update()` therefore sets rate 1 (no double pitch), and a later
    /// absolute `Pitch = 0` write compensates the baked roll.
    #[test]
    fn the_creation_pitch_is_not_double_applied() {
        let mut active = ActiveSound::new(
            strong_style(),
            (0.0, 0.0),
            true,
            SoundPlayOverrides::default(),
            None,
            None,
            0.0,
            0.1,
        );
        let (sink, _output) = rodio::Sink::new_idle();
        active.attach_sink(sink);
        let listener = quiet_listener();
        active.update(&listener, 1.0);
        let speed = active.sound.as_ref().unwrap().speed();
        assert!(
            (speed - 1.0).abs() < 1e-6,
            "the baked creation pitch is not re-applied: speed {speed}"
        );
        active.pitch = 0.0;
        active.update(&listener, 1.0);
        let speed = active.sound.as_ref().unwrap().speed();
        assert!(
            (speed - 2.0f32.powf(-0.1)).abs() < 1e-6,
            "Pitch = 0 cancels the baked 0.1 roll: speed {speed}"
        );
    }

    /// `ActiveSound.Pause`/`Resume` (`ActiveSound.cs:111-125`): Pause only a
    /// Playing instance (`Sound != null && State == Playing`), Resume only a
    /// Paused one (`State == Paused`).
    #[test]
    fn the_pause_resume_pair_guards_the_sound_state() {
        // Headless (Sound == null): both are no-ops.
        let mut s = sound(strong_style(), SoundPlayOverrides::default());
        s.pause();
        assert!(!s.paused, "Pause needs a playing instance");
        s.resume();
        assert!(!s.paused, "Resume needs a paused instance");
        // A Playing instance pauses; a second Pause is a no-op.
        s.set_test_playing(true);
        assert!(s.is_playing());
        s.pause();
        assert!(s.paused);
        assert!(!s.is_playing(), "paused is not Playing");
        s.resume();
        assert!(!s.paused);
        assert!(s.is_playing(), "Resume restores Playing");
        // Resume on a playing sound is a no-op (stays playing).
        s.resume();
        assert!(!s.paused);
        assert!(s.is_playing());
    }
}
