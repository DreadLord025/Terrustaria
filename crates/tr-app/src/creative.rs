//! The Journey-mode powers — `GameContent/Creative/CreativePowers.cs` +
//! `CreativePowerManager.cs`. The vanilla registers ~20 powers across the
//! four state families (the per-player/shared toggles, the buttons, the
//! sliders); the port v1 carries the registry with the shared/per-player
//! toggle+button+slider states and the first functional powers: the time
//! freeze, the time-rate slider, the day/night/noon/midnight buttons.
//!
//! ## The wire ids (`PowerId` is not the wire)
//! `CreativePowerManager.Register` hands each power a `ushort` from a counter
//! (`CreativePowerManager.cs:35-48`) in `Initialize`'s order
//! (`CreativePowerManager.cs:86-104`), and that id is the one the world file
//! carries (`SaveToWorld:125-137`/`LoadFromWorld:139-151`). The port's
//! [`PowerId`] order is its own — the powers it added later — so the mapping
//! lives in the [`PERSISTENT_POWERS`] table below rather than in the enum's
//! discriminants.
//! Only the `IPersistentPerWorldContent` set (`FreezeTime` 0, `ModifyTimeRate` 8,
//! `FreezeRainPower` 9, `FreezeWindDirectionAndStrength` 10,
//! `DifficultySliderPower` 12, `StopBiomeSpreadPower` 13) is writable: the four
//! `Start*Immediately` buttons (ids 1-4) are `ASharedButtonPower`, `GodmodePower`
//! (5) and `FarPlacementRangePower` (11) are per-player toggles
//! (`APerPlayerTogglePower`, persisted in the .plr),
//! `SpawnRateSliderPerPlayerPower` (14) is a per-player slider
//! (`APerPlayerSliderPower`, .plr), and `ModifyWindDirectionAndStrength` (6) /
//! `ModifyRainPower` (7) are shared sliders that do not implement the interface —
//! `SaveToWorld` never writes any of them, and `LoadFromWorld` aborts on the
//! ids it reads back.
//!
//! The byte codec itself is `tr_core::wld::sections::creative_powers`; the two
//! halves below are the state owner's seam for it (Phase 7's wiring calls
//! [`persistent_powers`] on save and [`apply_persistent`] on load).

/// The power id (`CreativePowerManager.Register`'s registration-order wire
/// id — the [`WIRE_POWERS`] table carries the mapping).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerId {
    FreezeTime,
    TimeRate,
    SetDay,
    SetNight,
    SetNoon,
    SetMidnight,
    Godmode,
    FarPlacementRange,
    StopBiomeSpread,
    /// `ModifyWindDirectionAndStrength` (`CreativePowers.cs:1198-1328`,
    /// vanilla id 6): the slider state is the *derived* wind target
    /// (`Lerp(-0.8, 0.8, cache)`, `:1209`) — not per-world content.
    WindStrength,
    /// `ModifyRainPower` (`:1330-1458`, vanilla id 7): the raw [0,1] cache
    /// (`GetSliderValueInner` reads the live `Main.cloudAlpha`, `:1351-1354`,
    /// so the cache itself is the state) — not per-world content.
    RainStrength,
    /// `FreezeRainPower` (`:1528-1560`, vanilla id 9).
    FreezeRain,
    /// `FreezeWindDirectionAndStrength` (`:1494-1526`, vanilla id 10).
    FreezeWind,
    /// `DifficultySliderPower` (`:1007-1196`, vanilla id 12): the derived
    /// `StrengthMultiplierToGiveNPCs` (`UpdateInfoFromSliderValueCache`,
    /// `:1023-1035`), consumed by `Main.UpdateCreativeGameModeOverride`
    /// (`Main.cs:17569-17580`).
    Difficulty,
    /// `SpawnRateSliderPerPlayerPower` (`:1596-1760`, vanilla id 14): the
    /// raw [0,1] cache, default 0.5 (`_sliderDefaultValue`, `:1603`).
    SpawnRate,
}

/// One power's state (`ASharedTogglePower`'s value halves — the per-player
/// split lands with the multiplayer pass; single-player folds them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerState {
    /// The toggle's boolean (`_shouldBeActive`).
    Toggle(bool),
    /// The button's momentary press (`_shouldBeActive`'s one-shot).
    Button,
    /// The slider's *derived* value: `ModifyTimeRate.TargetTimeRate`'s
    /// 1..24 (`CreativePowers.cs:882-885`'s remap of the `[0,1]`
    /// `_sliderCurrentValueCache`), not the cache itself — the codec
    /// (`tr_core::wld::sections::creative_powers`) owns that remap.
    Slider(f32),
}

/// The C# `PowerPermissionLevel` (`PowerPermissionLevel.cs:3-8`): the
/// per-power server permission the module-10 message carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // M6-CREATIVE: the netglue module-10 arm is the caller
pub enum PowerPermissionLevel {
    LockedForEveryone,
    CanBeChangedByHostAlone,
    CanBeChangedByEveryone,
}

impl PowerPermissionLevel {
    /// The C# cast `(PowerPermissionLevel)currentPermissionLevel`
    /// (`NetCreativePowerPermissionsModule.cs:34`): a byte outside 0..=2 has
    /// no name, and `CreativePowersHelper.IsAvailableForPlayer`'s switch
    /// default answers false (`CreativePowersHelper.cs:184-187`) — the same
    /// answer `LockedForEveryone` gives.
    #[allow(dead_code)]
    pub fn from_wire(level: u8) -> Self {
        match level {
            1 => Self::CanBeChangedByHostAlone,
            2 => Self::CanBeChangedByEveryone,
            _ => Self::LockedForEveryone,
        }
    }

    /// The inverse ([`Self::from_wire`]) — the module-10 wire byte
    /// (`NetCreativePowerPermissionsModule.cs:14-17` writes `(byte)level`).
    pub fn as_wire(self) -> u8 {
        match self {
            Self::LockedForEveryone => 0,
            Self::CanBeChangedByHostAlone => 1,
            Self::CanBeChangedByEveryone => 2,
        }
    }
}

/// One row of `CreativePowerManager.Initialize` (`CreativePowerManager.cs:90-104`):
/// the wire id `Register` hands out (`:35-48`) and the port's power.
pub struct WirePowerId {
    pub vanilla_id: u16,
    pub port: PowerId,
    /// The `Register` name — the server-config key
    /// (`CreativePowerManager.cs:90-104`, matched by `journeypermission_<name>`).
    pub config_name: &'static str,
}

/// The whole registry in registration order — the ids `TryGetPower` resolves
/// (`CreativePowerManager.cs:60-63`) and every module-6 body carries.
#[allow(dead_code)] // M6-CREATIVE: the netglue module-6 arm is the caller
pub const WIRE_POWERS: &[WirePowerId] = &[
    WirePowerId { vanilla_id: 0, port: PowerId::FreezeTime, config_name: "time_setfrozen" },
    WirePowerId { vanilla_id: 1, port: PowerId::SetDay, config_name: "time_setdawn" },
    WirePowerId { vanilla_id: 2, port: PowerId::SetNoon, config_name: "time_setnoon" },
    WirePowerId { vanilla_id: 3, port: PowerId::SetNight, config_name: "time_setdusk" },
    WirePowerId { vanilla_id: 4, port: PowerId::SetMidnight, config_name: "time_setmidnight" },
    WirePowerId { vanilla_id: 5, port: PowerId::Godmode, config_name: "godmode" },
    WirePowerId { vanilla_id: 6, port: PowerId::WindStrength, config_name: "wind_setstrength" },
    WirePowerId { vanilla_id: 7, port: PowerId::RainStrength, config_name: "rain_setstrength" },
    WirePowerId { vanilla_id: 8, port: PowerId::TimeRate, config_name: "time_setspeed" },
    WirePowerId { vanilla_id: 9, port: PowerId::FreezeRain, config_name: "rain_setfrozen" },
    WirePowerId { vanilla_id: 10, port: PowerId::FreezeWind, config_name: "wind_setfrozen" },
    WirePowerId { vanilla_id: 11, port: PowerId::FarPlacementRange, config_name: "increaseplacementrange" },
    WirePowerId { vanilla_id: 12, port: PowerId::Difficulty, config_name: "setdifficulty" },
    WirePowerId { vanilla_id: 13, port: PowerId::StopBiomeSpread, config_name: "biomespread_setfrozen" },
    WirePowerId { vanilla_id: 14, port: PowerId::SpawnRate, config_name: "setspawnrate" },
];

/// `CreativePowerManager.Instance.TryGetPower(id, out power)`
/// (`CreativePowerManager.cs:60-63`): the wire id's power.
#[allow(dead_code)] // M6-CREATIVE: the netglue module-6 arm is the caller
pub fn wire_power(id: u16) -> Option<PowerId> {
    WIRE_POWERS
        .iter()
        .find(|p| p.vanilla_id == id)
        .map(|p| p.port)
}

/// The inverse of [`wire_power`]: the `Register` id `id` carries in every
/// module-6 body (`NetCreativePowersModule.PreparePacket`, `:9-14`).
pub fn wire_id(id: PowerId) -> u16 {
    WIRE_POWERS
        .iter()
        .find(|p| p.port == id)
        .map_or(0, |p| p.vanilla_id)
}

/// `ModifyTimeRate.UpdateInfoFromSliderValueCache:882-885`:
/// `(int)Math.Round(Utils.Remap(cache, 0, 1, 1, 24))` — the [0,1] wire cache
/// to the ported 1..24 rate; `Utils.Remap` clamps the lerp factor
/// (`Utils.cs:345-348`) and `Math.Round` is banker's.
#[allow(dead_code)] // M6-CREATIVE: the netglue module-6 arm is the caller
pub fn time_rate_from_cache(cache: f32) -> f32 {
    let t = cache.clamp(0.0, 1.0);
    tr_core::damage::round_bankers(f64::from(1.0 + 23.0 * t)) as f32
}

/// The registry — `CreativePowerManager._powersById`'s port (the v1
/// carries the powers the sim consumes).
#[derive(Clone, Debug)]
pub struct CreativePowers {
    states: Vec<(PowerId, PowerState)>,
    /// `ICreativePower.CurrentPermissionLevel` (`CreativePowers.cs:40-42`
    /// and the same pair on the other three families): written by the
    /// module-10 message (`NetCreativePowerPermissionsModule.cs:34`) or by a
    /// `journeypermission_` config line. A power never named keeps the
    /// default below.
    permissions: Vec<(PowerId, PowerPermissionLevel)>,
    /// `ICreativePower.DefaultPermissionLevel` (`CreativePowers.cs:42`):
    /// `Register` seeds `CanBeChangedByEveryone` (`CreativePowerManager.cs:40-41`),
    /// a `journeypermission_` line overwrites it (`CreativePowerManager.cs:80`),
    /// and `Reset` restores `Current = Default` (`CreativePowerManager.cs:113`).
    default_permissions: Vec<(PowerId, PowerPermissionLevel)>,
    /// The raw `[0,1]` `_sliderCurrentValueCache` of the persistent sliders
    /// (`TimeRate` id 8 / `Difficulty` id 12) — the C# state
    /// (`ModifyTimeRate.Save:972`, `DifficultySliderPower.Save:1181`);
    /// `PowerState::Slider` carries the derived rate/strength
    /// (`UpdateInfoFromSliderValueCache`).
    slider_caches: Vec<(PowerId, f32)>,
    /// `Main.myPlayer` for the per-player rows (`APerPlayerSliderPower`'s
    /// `_cachePerPlayer` split, `CreativePowers.cs:249`): 0 in single-player
    /// and on the host; the module-6 decode / `S2c::PlayerId` updates it.
    my_player: u8,
    /// `APerPlayerSliderPower._cachePerPlayer` (`CreativePowers.cs:205`): the
    /// per-player spawn-rate cache, filled with `_sliderDefaultValue` = 0.5 by
    /// `Reset:354-360`.
    spawn_rate_cache: [f32; 256],
    /// `APerPlayerTogglePower._perPlayerIsEnabled` (`CreativePowers.cs:34`,
    /// A01-0036): the 255 per-player slots of Godmode (5) and FarPlacementRange
    /// (11), seeded with each class's `_defaultToggleState` (`:135`).
    per_player_toggles: Vec<(PowerId, [bool; 255])>,
}

impl CreativePowers {
    pub fn new() -> Self {
        Self {
            states: vec![
                (PowerId::FreezeTime, PowerState::Toggle(false)),
                (PowerId::TimeRate, PowerState::Slider(1.0)),
                (PowerId::Godmode, PowerState::Toggle(false)),
                // `FarPlacementRangePower`'s ctor sets `base._defaultToggleState
                // = true` (`CreativePowers.cs:740`), and a fresh Journey world's
                // `ResetDataForNewPlayer` copies that default (`:754-757`), so
                // the force is ON until the player turns it off (K7-X1).
                (PowerId::FarPlacementRange, PowerState::Toggle(true)),
                (PowerId::StopBiomeSpread, PowerState::Toggle(false)),
                // The weather powers' fresh state: the wind target 0
                // (`Main.windSpeedTarget` starts 0), the rain cache 0 (no
                // event), the freezes off (`ASharedTogglePower.Reset`,
                // `CreativePowers.cs:469-472`).
                (PowerId::WindStrength, PowerState::Slider(0.0)),
                (PowerId::RainStrength, PowerState::Slider(0.0)),
                (PowerId::FreezeRain, PowerState::Toggle(false)),
                (PowerId::FreezeWind, PowerState::Toggle(false)),
                // `DifficultySliderPower.Reset` (`:1017-1021`): cache 0 →
                // strength 0.5 (`UpdateInfoFromSliderValueCache`).
                (PowerId::Difficulty, PowerState::Slider(0.5)),
                // `_sliderDefaultValue = 0.5f` (`:1603`, `ResetForPlayer`
                // `:362-370`).
                (PowerId::SpawnRate, PowerState::Slider(0.5)),
            ],
            permissions: Vec::new(),
            default_permissions: Vec::new(),
            // `ModifyTimeRate.Reset` / `DifficultySliderPower.Reset`:
            // `_sliderCurrentValueCache = 0` (`:878`, `:1019`).
            slider_caches: vec![(PowerId::TimeRate, 0.0), (PowerId::Difficulty, 0.0)],
            my_player: 0,
            spawn_rate_cache: [0.5; 256],
            // `APerPlayerTogglePower.Reset` (`CreativePowers.cs:131-137`):
            // every slot seeded with `_defaultToggleState` (Godmode false,
            // FarPlacementRangePower true, `:740`).
            per_player_toggles: vec![
                (PowerId::Godmode, [false; 255]),
                (PowerId::FarPlacementRange, [true; 255]),
            ],
        }
    }

    /// `TogglePower.SetActive`'s shape — a toggle flips, a slider sets.
    pub fn set(&mut self, id: PowerId, state: PowerState) {
        // A01-0036 / `APerPlayerTogglePower` (`CreativePowers.cs:34, 173, 188`):
        // the folded toggle is the local player's slot of `_perPlayerIsEnabled`,
        // so a direct write keeps that slot in step with the folded state.
        if let PowerState::Toggle(on) = state {
            let me = self.my_player as usize;
            if let Some((_, rows)) = self
                .per_player_toggles
                .iter_mut()
                .find(|(pid, _)| *pid == id)
            {
                if me < rows.len() {
                    rows[me] = on;
                }
            }
        }
        // A direct derived slider write has no raw cache: keep the sidecar in
        // step through the section codec's canonical inverse
        // (`ModifyTimeRate.Save:972` / `DifficultySliderPower.Save:1181`).
        if let PowerState::Slider(v) = state {
            let wire_id = match id {
                PowerId::TimeRate => Some(8u16),
                PowerId::Difficulty => Some(12u16),
                _ => None,
            };
            if let Some(wire_id) = wire_id {
                let cache = tr_core::wld::sections::creative_powers::slider_to_wire(wire_id, v);
                self.set_slider_cache(id, cache);
            }
        }
        for (eid, estate) in self.states.iter_mut() {
            if *eid == id {
                *estate = state;
                return;
            }
        }
        self.states.push((id, state));
    }

    /// The raw `[0,1]` `_sliderCurrentValueCache` of a persistent slider
    /// (`TimeRate` id 8 / `Difficulty` id 12) — the value the world file
    /// carries (`ModifyTimeRate.Save:972`, `DifficultySliderPower.Save:1181`).
    pub fn slider_cache(&self, id: PowerId) -> Option<f32> {
        self.slider_caches
            .iter()
            .find(|(pid, _)| *pid == id)
            .map(|(_, cache)| *cache)
    }

    fn set_slider_cache(&mut self, id: PowerId, cache: f32) {
        for (pid, current) in self.slider_caches.iter_mut() {
            if *pid == id {
                *current = cache;
                return;
            }
        }
        self.slider_caches.push((id, cache));
    }

    /// Sets a persistent slider from its raw `[0,1]` cache
    /// (`ModifyTimeRate.Load:977-981` / `DifficultySliderPower.Load:1186-1190`'s
    /// `UpdateInfoFromSliderValueCache`): the exact cache is remembered for the
    /// save seam, the derived rate/strength is stored in `PowerState::Slider`.
    pub fn set_slider_from_cache(&mut self, id: PowerId, cache: f32) {
        let derived = match id {
            PowerId::TimeRate => time_rate_from_cache(cache),
            PowerId::Difficulty => difficulty_strength_from_cache(cache),
            _ => cache,
        };
        self.set(id, PowerState::Slider(derived));
        if matches!(id, PowerId::TimeRate | PowerId::Difficulty) {
            self.set_slider_cache(id, cache);
        }
    }

    pub fn toggle(&self, id: PowerId) -> bool {
        for (eid, estate) in &self.states {
            if *eid == id {
                if let PowerState::Toggle(v) = estate {
                    return *v;
                }
            }
        }
        false
    }

    pub fn slider(&self, id: PowerId) -> f32 {
        for (eid, estate) in &self.states {
            if *eid == id {
                if let PowerState::Slider(v) = estate {
                    return *v;
                }
            }
        }
        1.0
    }

    /// `ModifyTimeRate`'s effect on the clock tick (`CreativePowers.cs:
    /// 866-1005`): the slider 0..24x, plus `FreezeTime`'s full stop.
    /// Returns the world clock's tick multiplier (0 = frozen).
    pub fn time_rate(&self) -> f32 {
        if self.toggle(PowerId::FreezeTime) {
            return 0.0;
        }
        self.slider(PowerId::TimeRate)
    }

    /// `GodmodePower` (`CreativePowers.cs:695-732`): the toggle the sim reads
    /// as `Player.creativeGodMode` (`Player.cs:25674-25677`).
    pub fn god_mode(&self) -> bool {
        self.toggle(PowerId::Godmode)
    }

    /// `FarPlacementRangePower` (`CreativePowers.cs:734-772`): while it is on,
    /// `Player.ResetEffects` doubles the tile range (`Player.cs:18916-18928`).
    pub fn far_placement_range(&self) -> bool {
        self.toggle(PowerId::FarPlacementRange)
    }

    /// `StopBiomeSpreadPower.Enabled` (`CreativePowers.cs:1562-1594`).
    pub fn stop_biome_spread(&self) -> bool {
        self.toggle(PowerId::StopBiomeSpread)
    }

    /// `WorldGen.AllowedToSpreadInfections` as the growth/spread drivers see
    /// it: `WorldGen.UpdateWorld` seeds it to `true` and then overwrites it
    /// with `!power.Enabled` whenever the power is unlocked
    /// (`WorldGen.cs:72270-72275`). Single-player, the power is always
    /// unlocked (`GetIsUnlocked`'s `return true`), so the toggle is the
    /// whole rule.
    pub fn allowed_to_spread_infections(&self) -> bool {
        !self.stop_biome_spread()
    }

    /// `StartDayImmediately`/`StartNightImmediately`'s targets
    /// (`CreativePowers.cs:774-864`): the day and the night endpoints
    /// (`Main.time = 0` with `dayTime` flipped).
    pub fn button_target(&self, id: PowerId) -> Option<(bool, f64)> {
        match id {
            PowerId::SetDay => Some((true, 0.0)),
            PowerId::SetNight => Some((false, 0.0)),
            PowerId::SetNoon => Some((true, 27000.0)),
            PowerId::SetMidnight => Some((false, 16200.0)),
            _ => None,
        }
    }

    /// `FreezeRainPower.Enabled` (`CreativePowers.cs:1528-1560`) — the rain
    /// event machine's gate (`Main.cs:66702`/`:66730`).
    pub fn freeze_rain(&self) -> bool {
        self.toggle(PowerId::FreezeRain)
    }

    /// `FreezeWindDirectionAndStrength.Enabled` (`:1494-1526`) — the wind
    /// target-walk gate (`Main.cs:60494`).
    pub fn freeze_wind(&self) -> bool {
        self.toggle(PowerId::FreezeWind)
    }

    /// `DifficultySliderPower.StrengthMultiplierToGiveNPCs`
    /// (`:1009`, `UpdateInfoFromSliderValueCache` `:1023-1035`): the derived
    /// NPC strength multiplier, the `Main._gameModeDifficultyOverride`
    /// source (`Main.cs:17569-17580`).
    pub fn difficulty_strength(&self) -> f32 {
        self.slider(PowerId::Difficulty)
    }

    /// `Main.UpdateCreativeGameModeOverride` (`Main.cs:17569-17580`):
    /// `Main._gameModeDifficultyOverride` — `Some(strength)` while in a
    /// Journey world with the (always-unlocked) difficulty power, else
    /// `None` (the world's own `GameMode` answers `Main.Difficulty`).
    pub fn game_mode_difficulty_override(&self, journey_mode: bool) -> Option<f32> {
        journey_mode.then(|| self.difficulty_strength())
    }

    /// `SpawnRateSliderPerPlayerPower.GetShouldDisableSpawnsFor`
    /// (`:1607-1618`): the local player's cache at exactly 0 disables
    /// enemy spawns (`NPC.CanSpawnEnemiesNear`, `NPC.cs:350-357`).
    pub fn spawn_rate_disabled(&self) -> bool {
        self.slider(PowerId::SpawnRate) == 0.0
    }

    /// `SpawnRateSliderPerPlayerPower.GetRemappedSliderValueFor`
    /// (`:222-231`) over [`spawn_rate_multiplier`]: the local player's
    /// remapped x0.1..10 spawn-rate factor (`NPC.cs:762-770`).
    pub fn spawn_rate_multiplier(&self) -> f32 {
        spawn_rate_multiplier(self.slider(PowerId::SpawnRate))
    }

    /// `CreativePowerManager.SyncThingsToJoiningPlayer`
    /// (`CreativePowerManager.cs:167-181`): one module-10 permission frame
    /// per registered power (all of `WIRE_POWERS`, dictionary order), then
    /// the module-6 `IOnPlayerJoining.OnPlayerJoining` frame of every power
    /// that implements it. Returns `(module, body)` frames for the joiner.
    /// This frame-only half carries no `IOnPlayerJoining` state reset; use
    /// [`Self::join_sync_frames_for`] for the full `SyncThingsToJoiningPlayer`
    /// side effect (kept for callers/tests that only need the frames).
    pub fn join_sync_frames(&self) -> Vec<(u16, Vec<u8>)> {
        use crate::app::netmodules::module_id;
        let mut out = Vec::new();
        for wp in WIRE_POWERS {
            // `NetCreativePowerPermissionsModule.cs:11-18`: `[0][u16][u8]`.
            let mut body = Vec::with_capacity(4);
            body.push(0);
            body.extend_from_slice(&wp.vanilla_id.to_le_bytes());
            body.push(self.permission_level(wp.port).as_wire());
            out.push((module_id::CREATIVE_PERMISSIONS, body));
        }
        for wp in WIRE_POWERS {
            let mut body = Vec::new();
            body.extend_from_slice(&wp.vanilla_id.to_le_bytes());
            match wp.port {
                // `ASharedTogglePower.OnPlayerJoining` (`CreativePowers.cs:474-479`).
                PowerId::FreezeTime
                | PowerId::FreezeRain
                | PowerId::FreezeWind
                | PowerId::StopBiomeSpread => {
                    body.push(u8::from(self.toggle(wp.port)));
                }
                // `ASharedSliderPower.OnPlayerJoining` (`:682-690`) sends the
                // raw slider cache (`:686-687`) only when `_syncToJoiningPlayers`
                // (`:552`) is set.
                PowerId::TimeRate | PowerId::Difficulty => {
                    let cache = self.slider_cache(wp.port).unwrap_or_else(|| {
                        tr_core::wld::sections::creative_powers::slider_to_wire(
                            wp.vanilla_id,
                            self.slider(wp.port),
                        )
                    });
                    body.extend_from_slice(&cache.to_le_bytes());
                }
                // A01-0007 / `ModifyWindDirectionAndStrength` (`:1204`) and
                // `ModifyRainPower` (`:1336`) clear `_syncToJoiningPlayers` in
                // their constructors, so `OnPlayerJoining` (`:684`) sends nothing.
                PowerId::WindStrength | PowerId::RainStrength => continue,
                // A01-0036 / `APerPlayerTogglePower.OnPlayerJoining` (`:139-159`):
                // sub-message 0 (`SyncEveryone`) + the real 255-flag
                // `_perPlayerIsEnabled` mask, 8 bits per byte (32 bytes; the
                // break at index 255 keeps bit 7 of the last byte clear).
                PowerId::Godmode | PowerId::FarPlacementRange => {
                    let flags = self.per_player_flags(wp.port);
                    body.push(0);
                    for i in 0..32 {
                        let mut byte = 0u8;
                        for j in 0..8 {
                            let index = i * 8 + j;
                            if index >= flags.len() {
                                break;
                            }
                            if flags[index] {
                                byte |= 1u8 << j;
                            }
                        }
                        body.push(byte);
                    }
                }
                // Buttons do not implement `IOnPlayerJoining`; the per-player
                // slider's handler only calls `ResetForPlayer` (`:372-375`).
                _ => continue,
            }
            out.push((module_id::CREATIVE_POWERS, body));
        }
        out
    }

    /// `CreativePowerManager.SyncThingsToJoiningPlayer(playerIndex)`
    /// (`CreativePowerManager.cs:167-181`) with its `IOnPlayerJoining`
    /// side effect: `SpawnRateSliderPerPlayerPower` inherits
    /// `APerPlayerSliderPower.OnPlayerJoining` → `ResetForPlayer`
    /// (`CreativePowers.cs:362-375`), which resets the joining player's
    /// `_cachePerPlayer[playerIndex]` to `_sliderDefaultValue` (0.5) and,
    /// for the local player, the folded slider pair as well, then builds
    /// the synced frames. The host's join handler must call this with the
    /// joining slot (`whoAmI`).
    pub fn join_sync_frames_for(&mut self, player_index: usize) -> Vec<(u16, Vec<u8>)> {
        if player_index < self.spawn_rate_cache.len() {
            self.spawn_rate_cache[player_index] = 0.5;
            if player_index == self.my_player as usize {
                self.set(PowerId::SpawnRate, PowerState::Slider(0.5));
            }
        }
        self.join_sync_frames()
    }
}

/// `ModifyWindDirectionAndStrength.UpdateInfoFromSliderValueCache`
/// (`CreativePowers.cs:1207-1210`):
/// `windSpeedCurrent = windSpeedTarget = Lerp(-0.8, 0.8, cache)`.
pub fn wind_target_from_cache(v: f32) -> f32 {
    -0.8 + 1.6 * v
}

/// `ModifyWindDirectionAndStrength.GetSliderValueInner` (`:1212-1215`):
/// `Utils.GetLerpValue(-0.8, 0.8, Main.windSpeedTarget)` — UNCLAMPED
/// (`Utils.cs:315-343`'s default `clamped = false`): the target walk can
/// push past ±0.8 (`Main.cs:60555`'s ±0.85 draws), and the slider reads
/// the out-of-range lerp verbatim.
pub fn wind_cache_from_target(target: f32) -> f32 {
    (target + 0.8) / 1.6
}

/// `DifficultySliderPower.UpdateInfoFromSliderValueCache`
/// (`CreativePowers.cs:1023-1035`): cache <= 0.33 remaps [0,0.33]→[0.5,1],
/// else [0.33,1]→[1,3] (`Utils.Remap` clamps, `Utils.cs:345-348`); then
/// `Math.Round(strength * 20f) / 20f` — banker's rounding to 1/20 steps.
/// The codec owns the math (`wld::sections::creative_powers`) so the wire
/// and the UI derive the same strength.
pub fn difficulty_strength_from_cache(v: f32) -> f32 {
    tr_core::wld::sections::creative_powers::difficulty_strength_from_cache(v)
}

/// `SpawnRateSliderPerPlayerPower.RemapSliderValueToPowerValue`
/// (`CreativePowers.cs:1624-1631`): cache < 0.5 remaps [0,0.5]→[0.1,1],
/// else [0.5,1]→[1,10]. NO rounding — the consumers divide/multiply the
/// raw float (`NPC.cs:767-768`).
pub fn spawn_rate_multiplier(v: f32) -> f32 {
    if v < 0.5 {
        0.1 + 0.9 * (v / 0.5).clamp(0.0, 1.0)
    } else {
        1.0 + 9.0 * ((v - 0.5) / 0.5).clamp(0.0, 1.0)
    }
}

impl Default for CreativePowers {
    fn default() -> Self {
        Self::new()
    }
}

/// One `IPersistentPerWorldContent` registration of
/// `CreativePowerManager.cs:86-104`, as the world file's records carry it: the
/// registration-order `ushort`, the C# class and server-config name that own
/// it, and the port's power when the port has one.
pub struct PersistentPowerId {
    /// The u16 on the wire — `Register`'s counter
    /// (`CreativePowerManager.cs:35-55`).
    pub vanilla_id: u16,
    /// The C# power class (`CreativePowers.cs`): `FreezeTime` at `:1460`,
    /// `ModifyTimeRate` at `:866`, `FreezeRainPower` at `:1528`,
    /// `FreezeWindDirectionAndStrength` at `:1494`, `DifficultySliderPower` at
    /// `:1007`, `StopBiomeSpreadPower` at `:1562`.
    pub class_name: &'static str,
    /// The `Register` name — the server-config key (`time_setfrozen`, …).
    pub config_name: &'static str,
    /// The port's power, when the port carries it. `None` = the vanilla
    /// per-world power the port has not ported: the save seam never writes it
    /// (nothing invents an id) and the load seam drops its record.
    pub port: Option<PowerId>,
}

/// The six per-world persistent powers in registration order — the whole set
/// `SaveToWorld:125-137` writes. Ascending by [`PersistentPowerId::vanilla_id`]
/// so the save seam emits the C#'s `_powersById` walk order directly.
pub const PERSISTENT_POWERS: &[PersistentPowerId] = &[
    PersistentPowerId {
        vanilla_id: 0,
        class_name: "FreezeTime",
        config_name: "time_setfrozen",
        port: Some(PowerId::FreezeTime),
    },
    PersistentPowerId {
        vanilla_id: 8,
        class_name: "ModifyTimeRate",
        config_name: "time_setspeed",
        port: Some(PowerId::TimeRate),
    },
    PersistentPowerId {
        vanilla_id: 9,
        class_name: "FreezeRainPower",
        config_name: "rain_setfrozen",
        port: Some(PowerId::FreezeRain),
    },
    PersistentPowerId {
        vanilla_id: 10,
        class_name: "FreezeWindDirectionAndStrength",
        config_name: "wind_setfrozen",
        port: Some(PowerId::FreezeWind),
    },
    PersistentPowerId {
        vanilla_id: 12,
        class_name: "DifficultySliderPower",
        config_name: "setdifficulty",
        port: Some(PowerId::Difficulty),
    },
    PersistentPowerId {
        vanilla_id: 13,
        class_name: "StopBiomeSpreadPower",
        config_name: "biomespread_setfrozen",
        port: Some(PowerId::StopBiomeSpread),
    },
];

impl CreativePowers {
    /// The state a power carries, if the registry holds one.
    pub fn state(&self, id: PowerId) -> Option<&PowerState> {
        self.states
            .iter()
            .find(|(eid, _)| *eid == id)
            .map(|(_, state)| state)
    }
}

/// The save seam for world-file section 11: `SaveToWorld:125-137`'s input over
/// the port's [`CreativePowers`]. Walks [`PERSISTENT_POWERS`] (so the records
/// come out in the C#'s registration order) and emits a record only for the
/// powers the port carries — the vanilla persistent powers the port has not
/// ported stay unwritten rather than being faked with a default.
///
/// The payload's shape is the state's own variant, which is the same split the
/// C# expresses through the class's interface membership: a toggle's
/// `Enabled` is a `bool` (`FreezeTime.Save:1477-1480`), a slider's
/// `_sliderCurrentValueCache` an `f32` (`ModifyTimeRate.Save:972-975`,
/// `DifficultySliderPower.Save:1181-1184`). For the two persistent sliders the
/// f32 is the **raw `[0,1]` cache** the C# state carries ([`CreativePowers::slider_cache`]),
/// written verbatim by the section codec; the derived rate/strength
/// (`UpdateInfoFromSliderValueCache`) is never what the file holds.
pub fn persistent_powers(powers: &CreativePowers) -> tr_core::wld::sections::WldCreativePowers {
    let mut records = Vec::new();
    for power in PERSISTENT_POWERS {
        let Some(port) = power.port else { continue };
        let value = match powers.state(port) {
            Some(PowerState::Toggle(v)) => tr_core::wld::sections::WldCreativeValue::Bool(*v),
            Some(PowerState::Slider(v)) => {
                let cache = match port {
                    PowerId::TimeRate | PowerId::Difficulty => {
                        powers.slider_cache(port).unwrap_or(*v)
                    }
                    _ => *v,
                };
                tr_core::wld::sections::WldCreativeValue::F32(cache)
            }
            // A button has no per-world payload, and an unregistered power
            // would have to be faked: neither writes a record.
            Some(PowerState::Button) | None => continue,
        };
        records.push((power.vanilla_id, value));
    }
    tr_core::wld::sections::WldCreativePowers { records }
}

/// The load seam for world-file section 11: `LoadFromWorld:139-151`'s effect
/// over the port's [`CreativePowers`]. Each record is applied to the ported
/// power its id names; records for powers the port has not ported are dropped
/// (the vanilla state has no home here, and inventing a `PowerId` for them
/// would put an invented id on the wire the next time the world saves).
pub fn apply_persistent(
    powers: &mut CreativePowers,
    records: &tr_core::wld::sections::WldCreativePowers,
) {
    for (id, value) in &records.records {
        let Some(power) = PERSISTENT_POWERS.iter().find(|p| p.vanilla_id == *id) else {
            continue; // not per-world content: the codec's abort already dropped it
        };
        let Some(port) = power.port else { continue };
        if let tr_core::wld::sections::WldCreativeValue::F32(f) = *value {
            if matches!(port, PowerId::TimeRate | PowerId::Difficulty) {
                // The file carries the raw `_sliderCurrentValueCache`
                // (`ModifyTimeRate.Load:977-981`, `DifficultySliderPower.Load:1186-1190`):
                // derive the rate/strength through `UpdateInfoFromSliderValueCache`.
                powers.set_slider_from_cache(port, f);
                continue;
            }
        }
        let state = match *value {
            tr_core::wld::sections::WldCreativeValue::Bool(b) => PowerState::Toggle(b),
            tr_core::wld::sections::WldCreativeValue::F32(f) => PowerState::Slider(f),
        };
        powers.set(port, state);
    }
}

/// The side effect of a module-6 slider message that the folded registry
/// cannot carry: the C# `UpdateInfoFromSliderValueCache` writes
/// `Main.windSpeedCurrent = Main.windSpeedTarget = Lerp(-0.8, 0.8, cache)`
/// (`ModifyWindDirectionAndStrength`, `CreativePowers.cs:1207-1210`) and runs
/// the rain ladder (`ModifyRainPower`, `:1339-1349`). The module-6 caller
/// (`app/netmodules.rs::client_module`) applies it to `App.wind` / `App.rain`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NetPowerEffect {
    SetWindTarget(f32),
    SetRainCache(f32),
}

/// The creative powers' network seam — the halves of
/// `NetCreativePowersModule`/`NetCreativePowerPermissionsModule` that live in
/// the state owner. The module-6/10 dispatch (`app/netmodules.rs`'s
/// `client_module` and `host_module`) is the caller: `client_module` applies
/// the host's frames, and `host_module` (A08-0011) checks the sender's
/// permission and normalizes the `netMode == 2` branches (`userId` override,
/// broadcast in `netmodules.rs`) before calling the same decoders here. A
/// per-player row lands in `_cachePerPlayer` and only the local player
/// mirrors it into the folded slider (`CreativePowers.cs:249`).
#[allow(dead_code)] // M6-CREATIVE: the netglue module 6/10 arms are the callers
impl CreativePowers {
    /// `ICreativePower.CurrentPermissionLevel` (`CreativePowers.cs:40-42`);
    /// falls back to `DefaultPermissionLevel` (a `journeypermission_` config
    /// line, `CreativePowerManager.cs:80`), then to `Register`'s
    /// `CanBeChangedByEveryone` (`CreativePowerManager.cs:40-41`).
    pub fn permission_level(&self, id: PowerId) -> PowerPermissionLevel {
        self.permissions
            .iter()
            .find(|(pid, _)| *pid == id)
            .map(|(_, level)| *level)
            .or_else(|| {
                self.default_permissions
                    .iter()
                    .find(|(pid, _)| *pid == id)
                    .map(|(_, level)| *level)
            })
            .unwrap_or(PowerPermissionLevel::CanBeChangedByEveryone)
    }

    /// Sets `ICreativePower.CurrentPermissionLevel`. The C# only does this on
    /// a client (`NetCreativePowerPermissionsModule.cs:26-34`: a server
    /// returns before the assignment).
    pub fn set_permission_level(&mut self, id: PowerId, level: PowerPermissionLevel) {
        for (pid, current) in self.permissions.iter_mut() {
            if *pid == id {
                *current = level;
                return;
            }
        }
        self.permissions.push((id, level));
    }

    fn set_default_permission_level(&mut self, id: PowerId, level: PowerPermissionLevel) {
        for (pid, current) in self.default_permissions.iter_mut() {
            if *pid == id {
                *current = level;
                return;
            }
        }
        self.default_permissions.push((id, level));
    }

    /// `CreativePowerManager.TryListingPermissionsFrom` (`CreativePowerManager.cs:65-84`):
    /// parses ONE `journeypermission_<server-config-name>=<0..2>` line, clamps
    /// the level to 0..2 and writes both `DefaultPermissionLevel` and
    /// `CurrentPermissionLevel` (`:78-82`) of the matching power (`WIRE_POWERS`
    /// carries the `Register` names). Returns true when the line applied.
    /// **UNWIRED**: the port has no server-config reader yet (same seam as
    /// `tr_core::seeds::flag_for_server_config`); wire it from the
    /// `serverconfig.txt` load path.
    pub fn apply_permission_config_line(&mut self, line: &str) -> bool {
        const PREFIX: &str = "journeypermission_";
        if line.len() < PREFIX.len()
            || !line.as_bytes()[..PREFIX.len()].eq_ignore_ascii_case(PREFIX.as_bytes())
        {
            return false;
        }
        let Some((name, value)) = line[PREFIX.len()..].split_once('=') else {
            return false;
        };
        if value.contains('=') {
            return false;
        }
        // `int.TryParse(array[1].Trim(), out var result)` + `Utils.Clamp(result, 0, 2)`.
        let Ok(result) = value.trim().parse::<i32>() else {
            return false;
        };
        let level = PowerPermissionLevel::from_wire(result.clamp(0, 2) as u8);
        let key = name.trim().to_ascii_lowercase();
        let Some(wp) = WIRE_POWERS.iter().find(|p| p.config_name == key.as_str()) else {
            return false;
        };
        self.set_default_permission_level(wp.port, level);
        self.set_permission_level(wp.port, level);
        true
    }

    /// `CreativePowerManager.Reset`'s permission half (`CreativePowerManager.cs:109-123`):
    /// `CurrentPermissionLevel = DefaultPermissionLevel` for every power
    /// (clearing the module-10 / config overrides lets `permission_level` fall
    /// back to the default).
    pub fn reset_permissions(&mut self) {
        self.permissions.clear();
    }

    /// `CreativePowersHelper.IsAvailableForPlayer` (`CreativePowersHelper.cs:182-197`):
    /// the permission gate a server checks before a power acts for `user_id`
    /// (`counts_as_host` = `Main.countsAsHostForGameplay[playerIndex]`).
    pub fn is_available_for_player(&self, id: PowerId, counts_as_host: bool) -> bool {
        match self.permission_level(id) {
            PowerPermissionLevel::LockedForEveryone => false,
            PowerPermissionLevel::CanBeChangedByHostAlone => counts_as_host,
            PowerPermissionLevel::CanBeChangedByEveryone => true,
        }
    }

    /// `NetCreativePowersModule.Deserialize` (`NetCreativePowersModule.cs:16-25`):
    /// the `ushort` wire id then the power's own `DeserializeNetMessage` body.
    /// `my_player` is the C# `Main.myPlayer`: a per-player row only lands on
    /// the folded state when it names the local player (`:92`/`:249`).
    pub fn deserialize_net_message(&mut self, body: &[u8], my_player: u8) -> bool {
        let mut r = crate::net::NetReader::new(body);
        let Some(id) = r.u16() else { return false };
        let Some(power) = wire_power(id) else { return false };
        match power {
            // `ASharedTogglePower.DeserializeNetMessage` (`:481-494`).
            PowerId::FreezeTime
            | PowerId::FreezeRain
            | PowerId::FreezeWind
            | PowerId::StopBiomeSpread => {
                let Some(on) = r.bool() else { return false };
                self.set(power, PowerState::Toggle(on));
            }
            // `APerPlayerTogglePower.DeserializeNetMessage` (`:53-76`):
            // SyncEveryone (32 bytes for the 255 flags, `:78-102`) or
            // SyncOnePlayer (the player byte + the bool, `:60-73`).
            // The C# `switch` has no `default` arm: an unknown subtype is
            // ignored and `NetCreativePowersModule.Deserialize` still
            // returns true (`NetCreativePowersModule.cs:23-24`).
            PowerId::Godmode | PowerId::FarPlacementRange => {
                let Some(sub) = r.u8() else { return false };
                match sub {
                    // A01-0036 / `Deserialize_SyncEveryone` (`:78-102`): 32
                    // packed bytes; every slot except `Main.myPlayer` (`:92`)
                    // lands in `_perPlayerIsEnabled` (`:98`), and the tail past
                    // 255 stops (`:94-97`). Only SyncOnePlayer names the local
                    // folded row, so the full sync leaves it untouched.
                    0 => {
                        let mut bytes = [0u8; 32];
                        for b in bytes.iter_mut() {
                            let Some(v) = r.u8() else { return false };
                            *b = v;
                        }
                        let me = my_player as usize;
                        if let Some((_, rows)) = self
                            .per_player_toggles
                            .iter_mut()
                            .find(|(pid, _)| *pid == power)
                        {
                            for (i, byte) in bytes.iter().enumerate() {
                                for j in 0..8 {
                                    let index = i * 8 + j;
                                    if index >= rows.len() {
                                        break;
                                    }
                                    if index != me {
                                        rows[index] = *byte & (1u8 << j) != 0;
                                    }
                                }
                            }
                        }
                    }
                    // `:60-73` → `SetEnabledState(playerIndex, state)`
                    // (`:104-106`): the named player's slot; the local
                    // player's slot also folds into the toggle (`:173`).
                    1 => {
                        let Some(player) = r.u8() else { return false };
                        let Some(on) = r.bool() else { return false };
                        if player == my_player {
                            self.set(power, PowerState::Toggle(on));
                        } else if let Some((_, rows)) = self
                            .per_player_toggles
                            .iter_mut()
                            .find(|(pid, _)| *pid == power)
                        {
                            if (player as usize) < rows.len() {
                                rows[player as usize] = on;
                            }
                        }
                    }
                    _ => {}
                }
            }
            // `ASharedButtonPower.DeserializeNetMessage` (`:407-413`): no
            // payload; `UsePower` is a no-op on a client
            // (`StartDayImmediately.UsePower:776-781`'s `netMode != 1`, and
            // the same gate on the other three).
            PowerId::SetDay | PowerId::SetNight | PowerId::SetNoon | PowerId::SetMidnight => {}
            // `ASharedSliderPower.DeserializeNetMessage` (`:568-582`): the raw
            // [0,1] cache, converted to the quantity the port stores.
            PowerId::WindStrength => {
                // `ModifyWindDirectionAndStrength.UpdateInfoFromSliderValueCache`
                // (`:1207-1210`): cache -> the derived target.
                let Some(cache) = r.f32() else { return false };
                self.set(power, PowerState::Slider(wind_target_from_cache(cache)));
            }
            PowerId::RainStrength => {
                // `ModifyRainPower`'s cache is the ported state (`:1330-1458`).
                let Some(cache) = r.f32() else { return false };
                self.set(power, PowerState::Slider(cache));
            }
            PowerId::TimeRate | PowerId::Difficulty => {
                // `ASharedSliderPower.DeserializeNetMessage` (`:568-582`) +
                // `UpdateInfoFromSliderValueCache` (`:882-885` / `:1023-1035`):
                // the raw cache is stored and the derived value computed.
                let Some(cache) = r.f32() else { return false };
                self.set_slider_from_cache(power, cache);
            }
            // `APerPlayerSliderPower.DeserializeNetMessage` (`:236-254`): the
            // player byte then the cache; EVERY player's row lands in
            // `_cachePerPlayer` (`:248`) and only the local player also
            // mirrors it into the folded slider (`:249-253`).
            PowerId::SpawnRate => {
                let Some(player) = r.u8() else { return false };
                let Some(cache) = r.f32() else { return false };
                self.spawn_rate_cache[player as usize] = cache;
                if player == my_player {
                    self.set(power, PowerState::Slider(cache));
                }
            }
        }
        true
    }

    /// [`Self::deserialize_net_message`] plus the module-6 slider side effect
    /// the folded registry cannot carry (`CreativePowers.cs:568-582`'s
    /// `UpdateInfoFromSliderValueCache`): the wind slider's derived target
    /// (`:1207-1210`) and the rain slider's cache (`:1339-1349`). The
    /// `app/netmodules.rs` module-6 arm applies it to `App.wind` / `App.rain`.
    pub fn deserialize_net_message_effect(
        &mut self,
        body: &[u8],
        my_player: u8,
    ) -> (bool, Option<NetPowerEffect>) {
        if !self.deserialize_net_message(body, my_player) {
            return (false, None);
        }
        let Some(id) = body
            .get(0..2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
        else {
            return (true, None);
        };
        let effect = match wire_power(id) {
            Some(PowerId::WindStrength) => Some(NetPowerEffect::SetWindTarget(
                self.slider(PowerId::WindStrength),
            )),
            Some(PowerId::RainStrength) => Some(NetPowerEffect::SetRainCache(
                self.slider(PowerId::RainStrength),
            )),
            _ => None,
        };
        (true, effect)
    }

    /// `NetCreativePowerPermissionsModule.Deserialize` (`:20-37`):
    /// `[0][ushort id][byte level]`. A server refuses the module
    /// (`:26-29`), so `is_server` reproduces that early `false`.
    pub fn deserialize_permission_message(&mut self, body: &[u8], is_server: bool) -> bool {
        let mut r = crate::net::NetReader::new(body);
        let Some(action) = r.u8() else { return false };
        // An unknown sub-message skips the body and still answers true (`:22`).
        if action != 0 {
            return true;
        }
        let Some(id) = r.u16() else { return false };
        let Some(level) = r.u8() else { return false };
        if is_server {
            return false;
        }
        let Some(power) = wire_power(id) else { return false };
        self.set_permission_level(power, PowerPermissionLevel::from_wire(level));
        true
    }

    /// Sets `Main.myPlayer` for the per-player rows (`CreativePowers.cs:249`).
    pub fn set_my_player(&mut self, player: u8) {
        self.my_player = player;
    }

    /// `SpawnRateSliderPerPlayerPower.GetShouldDisableSpawnsFor`
    /// (`CreativePowers.cs:1607-1618`) for `player_index` (`whoAmI`): the
    /// local player reads the folded slider (`_sliderCurrentValueCache`,
    /// `:1613-1616`), anyone else their `_cachePerPlayer` row (`:1617`); an
    /// index outside 0..256 answers false (`:1609-1612`).
    pub fn spawn_rate_disabled_for(&self, player_index: usize) -> bool {
        if player_index >= self.spawn_rate_cache.len() {
            return false;
        }
        if player_index == self.my_player as usize {
            return self.slider(PowerId::SpawnRate) == 0.0;
        }
        self.spawn_rate_cache[player_index] == 0.0
    }

    /// `SpawnRateSliderPerPlayerPower.GetRemappedSliderValueFor`
    /// (`CreativePowers.cs:222-231`) for `player_index` (`whoAmI`): the
    /// per-player x0.1..10 spawn-rate factor (`NPC.cs:766-769`); out of range
    /// answers 1.0 (the C# `false` leaves `spawnRate` untouched).
    pub fn spawn_rate_multiplier_for(&self, player_index: usize) -> f32 {
        if player_index >= self.spawn_rate_cache.len() {
            return 1.0;
        }
        let cache = if player_index == self.my_player as usize {
            self.slider(PowerId::SpawnRate)
        } else {
            self.spawn_rate_cache[player_index]
        };
        spawn_rate_multiplier(cache)
    }

    /// `APerPlayerTogglePower._perPlayerIsEnabled` (`CreativePowers.cs:34`,
    /// A01-0036): the 255 per-player slots of a per-player toggle (all false
    /// for a power the table does not carry).
    fn per_player_flags(&self, id: PowerId) -> [bool; 255] {
        self.per_player_toggles
            .iter()
            .find(|(pid, _)| *pid == id)
            .map_or([false; 255], |(_, rows)| *rows)
    }

    /// `APerPlayerTogglePower.IsEnabledForPlayer` (`CreativePowers.cs:44-51`):
    /// an out-of-range player index answers false.
    pub fn is_enabled_for_player(&self, id: PowerId, player_index: usize) -> bool {
        self.per_player_flags(id)[..]
            .get(player_index)
            .copied()
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::wld::sections::{WldCreativePowers, WldCreativeValue};

    #[test]
    fn the_powers_toggle_and_slide() {
        let mut p = CreativePowers::new();
        // The freeze stops the clock.
        assert!(!p.toggle(PowerId::FreezeTime));
        assert!((p.time_rate() - 1.0).abs() < 0.001, "the default rate 1x");
        p.set(PowerId::FreezeTime, PowerState::Toggle(true));
        assert!(p.toggle(PowerId::FreezeTime));
        assert!((p.time_rate() - 0.0).abs() < 0.001, "the freeze stops");
        // The rate slider.
        p.set(PowerId::TimeRate, PowerState::Slider(5.0));
        p.set(PowerId::FreezeTime, PowerState::Toggle(false));
        assert!((p.time_rate() - 5.0).abs() < 0.001, "the rate 5x");
    }

    #[test]
    fn the_sim_powers_read_back_through_their_accessors() {
        // `GodmodePower`/`FarPlacementRangePower`/`StopBiomeSpreadPower` —
        // the three toggles the sim consumes (`CreativePowers.cs:695`,
        // `:734`, `:1562`).
        let mut p = CreativePowers::new();
        assert!(!p.god_mode());
        // `FarPlacementRangePower._defaultToggleState = true` (`:740`) — the
        // fresh Journey world's "Infinite Placement Range" starts ON (K7-X1).
        assert!(p.far_placement_range());
        assert!(!p.stop_biome_spread());
        // `AllowedToSpreadInfections` starts `true` (`WorldGen.cs:4136`, then
        // the power overwrites it at `:72270-72275`).
        assert!(p.allowed_to_spread_infections());
        p.set(PowerId::Godmode, PowerState::Toggle(true));
        p.set(PowerId::FarPlacementRange, PowerState::Toggle(true));
        p.set(PowerId::StopBiomeSpread, PowerState::Toggle(true));
        assert!(p.god_mode());
        assert!(p.far_placement_range());
        assert!(p.stop_biome_spread());
        assert!(!p.allowed_to_spread_infections(), "the spread stops");
    }

    #[test]
    fn the_time_buttons_target_the_clock_endpoints() {
        // `StartDayImmediately` etc. (`CreativePowers.cs:774-864`): the
        // (dayTime, time) endpoints.
        let p = CreativePowers::new();
        assert_eq!(p.button_target(PowerId::SetDay), Some((true, 0.0)));
        assert_eq!(p.button_target(PowerId::SetNight), Some((false, 0.0)));
        assert_eq!(p.button_target(PowerId::SetNoon), Some((true, 27000.0)));
        assert_eq!(
            p.button_target(PowerId::SetMidnight),
            Some((false, 16200.0))
        );
        assert_eq!(p.button_target(PowerId::Godmode), None);
    }

    #[test]
    fn test_DW_6_3_the_vanilla_id_map_pins_the_six_persistent_powers() {
        // `CreativePowerManager.cs:86-104` — the registration order is the
        // wire, and the port's `PowerId` order is not. Each row is pinned by
        // id, C# class, server-config name and portedness.
        let rows: Vec<(u16, &str, &str, Option<PowerId>)> = PERSISTENT_POWERS
            .iter()
            .map(|p| (p.vanilla_id, p.class_name, p.config_name, p.port))
            .collect();
        assert_eq!(
            rows,
            vec![
                (0, "FreezeTime", "time_setfrozen", Some(PowerId::FreezeTime)),
                (
                    8,
                    "ModifyTimeRate",
                    "time_setspeed",
                    Some(PowerId::TimeRate)
                ),
                (9, "FreezeRainPower", "rain_setfrozen", Some(PowerId::FreezeRain)),
                (
                    10,
                    "FreezeWindDirectionAndStrength",
                    "wind_setfrozen",
                    Some(PowerId::FreezeWind)
                ),
                (12, "DifficultySliderPower", "setdifficulty", Some(PowerId::Difficulty)),
                (
                    13,
                    "StopBiomeSpreadPower",
                    "biomespread_setfrozen",
                    Some(PowerId::StopBiomeSpread)
                ),
            ]
        );
        // The table is in ascending id order, so the save seam's records
        // already walk in the C#'s `_powersById` order.
        let ids: Vec<u16> = PERSISTENT_POWERS.iter().map(|p| p.vanilla_id).collect();
        assert_eq!(ids, [0, 8, 9, 10, 12, 13]);
        // The ids are the *port's* power set's complement, not its order: the
        // port's buttons (1-4 in vanilla), godmode (5) and far placement (11)
        // are absent because they are not `IPersistentPerWorldContent`.
        assert!(!ids.contains(&1));
        assert!(!ids.contains(&5));
        assert!(!ids.contains(&11));
        // …and the two sliders that are not persistent either.
        assert!(!ids.contains(&6));
        assert!(!ids.contains(&7));
        // The per-player spawn-rate slider (14) rides the .plr, not the .wld.
        assert!(!ids.contains(&14));
    }

    #[test]
    fn test_DW_6_3_the_persistent_powers_seam_round_trips_the_ported_values() {
        // The ported persistent values: the freeze toggle, the time rate at
        // its maximum, the biome-spread freeze off — plus the weather
        // freezes and the difficulty slider at their fresh defaults
        // (`FreezeRainPower.Reset` false, `DifficultySliderPower.Reset`:
        // raw `_sliderCurrentValueCache` 0 → strength 0.5).
        let mut powers = CreativePowers::new();
        powers.set(PowerId::FreezeTime, PowerState::Toggle(true));
        powers.set(PowerId::TimeRate, PowerState::Slider(24.0));
        let records = persistent_powers(&powers);
        assert_eq!(
            records.records,
            vec![
                (0, WldCreativeValue::Bool(true)),
                // c5073/c5074: the slider record is the raw `[0,1]` cache the
                // codec writes verbatim (`ModifyTimeRate.Save:972`); the
                // derived rate is 24x (`time_rate_from_cache(1.0)`).
                (8, WldCreativeValue::F32(1.0)),
                (9, WldCreativeValue::Bool(false)),
                (10, WldCreativeValue::Bool(false)),
                // c5073/c5074: the difficulty record is also the raw `[0,1]`
                // cache (`DifficultySliderPower.Save:1181-1184`); the fresh
                // `Reset` cache 0 writes 0.0, not the derived 0.5 strength.
                (12, WldCreativeValue::F32(0.0)),
                (13, WldCreativeValue::Bool(false)),
            ],
            "all six per-world powers, ascending"
        );
        // …and the load seam lands them back on a fresh registry.
        let mut restored = CreativePowers::new();
        apply_persistent(&mut restored, &records);
        assert!(restored.toggle(PowerId::FreezeTime));
        assert!((restored.slider(PowerId::TimeRate) - 24.0).abs() < 1e-6);
        assert!(!restored.toggle(PowerId::StopBiomeSpread));
        assert_eq!(
            persistent_powers(&restored),
            records,
            "the seam is a round-trip"
        );
    }

    #[test]
    fn test_DW_6_3_the_unported_vanilla_ids_are_never_written() {
        // The wind/rain *sliders* (6/7) and the per-player powers (5/11/14)
        // are not per-world content — nothing fakes an id for them.
        let mut powers = CreativePowers::new();
        powers.set(PowerId::FreezeTime, PowerState::Toggle(true));
        let records = persistent_powers(&powers);
        let ids: Vec<u16> = records.records.iter().map(|(id, _)| *id).collect();
        for absent in [5, 6, 7, 11, 14] {
            assert!(!ids.contains(&absent), "id {absent} must not be invented");
        }
        // The load seam applies the known persistent records in the order the
        // codec emits them; the unknown-id abort (the C# `LoadFromWorld:139-151`
        // `break` on the first id without `IPersistentPerWorldContent`) is the
        // codec's half, pinned by `creative_powers.rs`'s
        // `test_DW_6_3_an_unknown_id_aborts_the_loop_and_keeps_the_earlier_values`.
        let vanilla = WldCreativePowers {
            records: vec![
                (9, WldCreativeValue::Bool(true)),
                (10, WldCreativeValue::Bool(true)),
                // The raw cache 0.33 is the difficulty slider's segment seam
                // (`UpdateInfoFromSliderValueCache:1023-1035` → strength 1.0).
                (12, WldCreativeValue::F32(0.33)),
                (0, WldCreativeValue::Bool(true)),
            ],
        };
        let mut loaded = CreativePowers::new();
        apply_persistent(&mut loaded, &vanilla);
        assert!(loaded.toggle(PowerId::FreezeTime), "id 0 still lands");
        assert!(loaded.freeze_rain(), "id 9 lands on the ported power");
        assert!(loaded.freeze_wind(), "id 10 lands");
        assert!(
            (loaded.difficulty_strength() - 1.0).abs() < 1e-6,
            "id 12 carries the raw cache (the state owner derives the strength)"
        );
        assert_eq!(
            loaded.states.len(),
            CreativePowers::new().states.len(),
            "no state is created for the unported ids"
        );
    }

    #[test]
    fn test_DW_6_3_the_slider_stores_the_rate_and_the_codec_remaps_it() {
        // F3 (Phase-6 review N1) + c5073/c5074: `ModifyTimeRate.Save:972-975`
        // writes the `[0,1]` `_sliderCurrentValueCache`, which the C# derives
        // the rate from (`UpdateInfoFromSliderValueCache:882-885`). The seam
        // emits the raw cache for the codec to write verbatim; a direct derived
        // `set` keeps the sidecar at the canonical inverse (11/23 for x12).
        let mut powers = CreativePowers::new();
        powers.set(PowerId::TimeRate, PowerState::Slider(12.0));
        let records = persistent_powers(&powers);
        let rate = records
            .records
            .iter()
            .find(|(id, _)| *id == 8)
            .expect("the time rate rides id 8");
        assert_eq!(
            rate.1,
            WldCreativeValue::F32(11.0 / 23.0),
            "the seam emits the raw cache, not the derived rate"
        );
        let mut restored = CreativePowers::new();
        apply_persistent(&mut restored, &records);
        assert!((restored.slider(PowerId::TimeRate) - 12.0).abs() < 1e-6);
        assert!(
            (restored.time_rate() - 12.0).abs() < 1e-6,
            "the freeze is off"
        );
        // A cache-driven write (the UI/network path) keeps the exact cache:
        // the x12 middle-click cache 0.5 stays 0.5 on the save seam.
        powers.set_slider_from_cache(PowerId::TimeRate, 0.5);
        assert_eq!(powers.slider(PowerId::TimeRate), 12.0);
        assert_eq!(powers.slider_cache(PowerId::TimeRate), Some(0.5));
        assert!(
            persistent_powers(&powers)
                .records
                .contains(&(8, WldCreativeValue::F32(0.5))),
            "the raw cache 0.5 is preserved"
        );
    }

    #[test]
    fn test_DW_6_3_a_power_with_no_state_writes_no_record() {
        // A button power (no per-world payload in vanilla) and a power with no
        // registry entry at all write nothing rather than faking a default.
        let powers = CreativePowers {
            states: vec![(PowerId::SetDay, PowerState::Button)],
            permissions: Vec::new(),
            default_permissions: Vec::new(),
            slider_caches: Vec::new(),
            my_player: 0,
            spawn_rate_cache: [0.5; 256],
            per_player_toggles: Vec::new(),
        };
        assert!(
            persistent_powers(&powers).records.is_empty(),
            "a button is not `IPersistentPerWorldContent`"
        );
    }

    #[test]
    fn test_DW_6_3_the_payload_shape_follows_the_state_variant() {
        // The C# decides the payload through the class's interface membership;
        // the port reads it off the state's variant — a toggle writes the
        // `bool Enabled` of `FreezeTime.Save:1477-1480`, a slider the raw f32 of
        // `ModifyTimeRate.Save:972-975`. The two shapes must not cross.
        let toggles = CreativePowers::new();
        let toggles = persistent_powers(&toggles)
            .records
            .into_iter()
            .collect::<Vec<_>>();
        assert_eq!(toggles[0], (0, WldCreativeValue::Bool(false)));
        assert_eq!(toggles[5], (13, WldCreativeValue::Bool(false)));
        assert_eq!(toggles[1].0, 8, "the rate rides the slider id");
        assert!(matches!(toggles[1].1, WldCreativeValue::F32(_)));
    }

    // ---- W4-c24 phase 4: the weather / spawn-rate / difficulty powers ------

    /// `ModifyWindDirectionAndStrength` (`CreativePowers.cs:1207-1215`):
    /// the cache ↔ target lerp pair, the UNCLAMPED read-back.
    #[test]
    fn the_wind_slider_lerps_the_target_both_ways() {
        assert!((wind_target_from_cache(0.0) + 0.8).abs() < 1e-6);
        assert!((wind_target_from_cache(0.5)).abs() < 1e-6);
        assert!((wind_target_from_cache(1.0) - 0.8).abs() < 1e-6);
        // `GetSliderValueInner`'s unclamped GetLerpValue: a walked target
        // past ±0.8 reads past [0,1] verbatim (`Main.cs:60555`'s ±0.85).
        assert!((wind_cache_from_target(0.8) - 1.0).abs() < 1e-6);
        assert!(wind_cache_from_target(0.85) > 1.0);
        assert!(wind_cache_from_target(-0.85) < 0.0);
        // The registry carries the derived target, not the cache.
        let mut p = CreativePowers::new();
        p.set(PowerId::WindStrength, PowerState::Slider(wind_target_from_cache(0.25)));
        assert!((p.slider(PowerId::WindStrength) + 0.4).abs() < 1e-6);
    }

    /// `DifficultySliderPower.UpdateInfoFromSliderValueCache`
    /// (`CreativePowers.cs:1023-1035`): the two-segment remap + the
    /// banker's-rounded 1/20 quantisation.
    #[test]
    fn the_difficulty_slider_remaps_and_quantises() {
        // The endpoints and the segment seam.
        assert_eq!(difficulty_strength_from_cache(0.0), 0.5);
        assert_eq!(difficulty_strength_from_cache(0.33), 1.0);
        assert_eq!(difficulty_strength_from_cache(1.0), 3.0);
        // The label clicks' exact caches (`Click_Normal/Expert/Master`,
        // `:1055-1070`): 0.66 → Remap(0.33,1,1,3) = 1.9850746 → *20 =
        // 39.701 → round 40 → 2.0; 1.0 → 3.0.
        assert_eq!(difficulty_strength_from_cache(0.66), 2.0);
        // The quantisation: 0.5 → Remap = 1.5074627 → *20 = 30.149 → 30 →
        // 1.5; a mid-segment cache lands on the nearest 1/20.
        assert_eq!(difficulty_strength_from_cache(0.5), 1.5);
        // Banker's rounding at an exact .5 tie: strength*20 = 10.5 rounds
        // to 10 (even), not 11. Remap(0,0.33,0.5,1) hits 0.525 at
        // v = 0.33*0.05 = 0.0165.
        assert_eq!(difficulty_strength_from_cache(0.0165), 0.5);
        // A hostile/corrupt NaN cache stays NaN (`Math.Round(NaN)` = NaN,
        // `CreativePowers.cs:1025-1034`), not 0.0.
        assert!(difficulty_strength_from_cache(f32::NAN).is_nan());
        // The override seam (`Main.cs:17569-17580`): Journey answers the
        // strength, a Classic world answers None (the world's GameMode).
        let p = CreativePowers::new();
        assert_eq!(p.game_mode_difficulty_override(false), None);
        assert_eq!(p.game_mode_difficulty_override(true), Some(0.5));
    }

    /// `SpawnRateSliderPerPlayerPower.RemapSliderValueToPowerValue`
    /// (`CreativePowers.cs:1624-1631`) + `GetShouldDisableSpawnsFor`
    /// (`:1607-1618`): the x0.1..10 remap and the exact-zero disable.
    #[test]
    fn the_spawn_rate_slider_remaps_and_disables_at_zero() {
        assert!((spawn_rate_multiplier(0.0) - 0.1).abs() < 1e-6);
        assert!((spawn_rate_multiplier(0.25) - 0.55).abs() < 1e-6);
        assert!((spawn_rate_multiplier(0.5) - 1.0).abs() < 1e-6);
        assert!((spawn_rate_multiplier(0.75) - 5.5).abs() < 1e-6);
        assert!((spawn_rate_multiplier(1.0) - 10.0).abs() < 1e-6);
        let mut p = CreativePowers::new();
        // The fresh default 0.5 (`_sliderDefaultValue`, `:1603`) is x1.
        assert!(!p.spawn_rate_disabled());
        assert!((p.spawn_rate_multiplier() - 1.0).abs() < 1e-6);
        // Exactly 0 disables (`GetShouldDisableSpawnsFor`, `:1615`).
        p.set(PowerId::SpawnRate, PowerState::Slider(0.0));
        assert!(p.spawn_rate_disabled());
        // A near-zero cache does NOT disable — only the exact 0.
        p.set(PowerId::SpawnRate, PowerState::Slider(0.001));
        assert!(!p.spawn_rate_disabled());
        assert!(p.spawn_rate_multiplier() > 0.1);
    }

    /// The freeze toggles ride the registry and the per-world seam
    /// (`FreezeRainPower.Save:1545-1548`, `FreezeWindDirectionAndStrength
    /// .Save:1511-1514`).
    #[test]
    fn the_weather_freezes_toggle_and_persist() {
        let mut p = CreativePowers::new();
        assert!(!p.freeze_rain());
        assert!(!p.freeze_wind());
        p.set(PowerId::FreezeRain, PowerState::Toggle(true));
        p.set(PowerId::FreezeWind, PowerState::Toggle(true));
        let records = persistent_powers(&p);
        assert!(records.records.contains(&(9, WldCreativeValue::Bool(true))));
        assert!(records.records.contains(&(10, WldCreativeValue::Bool(true))));
        let mut back = CreativePowers::new();
        apply_persistent(&mut back, &records);
        assert!(back.freeze_rain());
        assert!(back.freeze_wind());
    }

    /// The house rule's citation probe for this module's half of the section:
    /// the anchors the golden rule demands for the ported blocks. Only the
    /// production text is scanned (everything before `#[cfg(test)]`) so the
    /// anchor literals in this test cannot satisfy the probe by themselves.
    #[test]
    fn test_DW_6_4_the_citations_are_present() {
        let src = include_str!("creative.rs");
        let source = src
            .split_once("#[cfg(test)]")
            .map_or(src, |(production, _)| production);
        assert!(
            source.contains("CreativePowerManager.cs:86-104"),
            "the registration order"
        );
        for anchor in [
            "CreativePowerManager.cs:35-48",
            "`SaveToWorld:125-137`",
            "`LoadFromWorld:139-151`",
            "FreezeTime.Save:1477-1480",
            "ModifyTimeRate.Save:972-975",
            "DifficultySliderPower.Save:1181-1184",
            "ModifyTimeRate.UpdateInfoFromSliderValueCache:882-885",
            "CreativePowers.cs:1207-1210",
            "CreativePowers.cs:1624-1631",
            "`:1607-1618`",
            // 1.4.6.2 line refresh (c5064/c5067/c5068/c5079/c5080).
            "Main.cs:17569-17580",
            "Main.cs:66702",
            "Main.cs:60494",
            "Main.cs:60555",
            "Player.cs:25674-25677",
            "Player.cs:18916-18928",
            "WorldGen.cs:72270-72275",
            "CreativePowers.cs:740",
            "`:754-757`",
            "CreativePowers.cs:469-472",
            "`:1017-1021`",
            "`:1603`",
            "`:1351-1354`",
            "`:1330-1458`",
        ] {
            assert!(source.contains(anchor), "missing {anchor}");
        }
    }

    // ---- a14-m01-3: the module-6/10 decode seam -------------------------

    fn power_body(id: u16, tail: &[u8]) -> Vec<u8> {
        let mut body = id.to_le_bytes().to_vec();
        body.extend_from_slice(tail);
        body
    }

    #[test]
    fn test_a14_m01_3_the_wire_ids_match_the_registration_order() {
        // `CreativePowerManager.Initialize` (`CreativePowerManager.cs:86-104`)
        // in `Register`'s counter order (`:35-48`).
        let rows: Vec<(u16, PowerId)> = WIRE_POWERS
            .iter()
            .map(|p| (p.vanilla_id, p.port))
            .collect();
        assert_eq!(
            rows,
            vec![
                (0, PowerId::FreezeTime),
                (1, PowerId::SetDay),
                (2, PowerId::SetNoon),
                (3, PowerId::SetNight),
                (4, PowerId::SetMidnight),
                (5, PowerId::Godmode),
                (6, PowerId::WindStrength),
                (7, PowerId::RainStrength),
                (8, PowerId::TimeRate),
                (9, PowerId::FreezeRain),
                (10, PowerId::FreezeWind),
                (11, PowerId::FarPlacementRange),
                (12, PowerId::Difficulty),
                (13, PowerId::StopBiomeSpread),
                (14, PowerId::SpawnRate),
            ]
        );
        assert_eq!(wire_power(99), None);
    }

    #[test]
    fn test_a14_m01_3_net_messages_land_on_the_folded_state() {
        // `ASharedTogglePower` (`:481-494`): id 0, the bool.
        let mut p = CreativePowers::new();
        assert!(p.deserialize_net_message(&power_body(0, &[1]), 0));
        assert!(p.toggle(PowerId::FreezeTime));
        // `ASharedButtonPower` (`:407-413`): no payload, no state.
        assert!(p.deserialize_net_message(&power_body(1, &[]), 0));
        // `ASharedSliderPower` (`:568-582`): id 8 cache 0.5 → x12
        // (`:882-885`).
        assert!(p.deserialize_net_message(&power_body(8, &0.5f32.to_le_bytes()), 0));
        assert_eq!(p.slider(PowerId::TimeRate), 12.0);
        // id 12 cache 0.75 → strength 2.25 (`:1023-1035`).
        assert!(p.deserialize_net_message(&power_body(12, &0.75f32.to_le_bytes()), 0));
        assert_eq!(p.slider(PowerId::Difficulty), 2.25);
        // id 6 cache 0.5 → target 0 (`:1207-1210`).
        assert!(p.deserialize_net_message(&power_body(6, &0.5f32.to_le_bytes()), 0));
        assert!(p.slider(PowerId::WindStrength).abs() < 1e-6);
        // A truncated body is refused.
        assert!(!p.deserialize_net_message(&power_body(0, &[]), 0));
        // Unknown wire id.
        assert!(!p.deserialize_net_message(&power_body(99, &[1]), 0));
    }

    #[test]
    fn test_a14_m01_3_per_player_rows_apply_only_to_the_named_local_player() {
        let mut p = CreativePowers::new();
        // `APerPlayerSliderPower` (`:236-254`): id 14, player 3, cache 0.25.
        let mut body = power_body(14, &[3]);
        body.extend_from_slice(&0.25f32.to_le_bytes());
        assert!(p.deserialize_net_message(&body, 3));
        assert_eq!(p.slider(PowerId::SpawnRate), 0.25);
        // The same body for a local player 0 still stores player 3's
        // `_cachePerPlayer` row (`CreativePowers.cs:248`), but not the folded
        // local slider (`:249-253`).
        let mut q = CreativePowers::new();
        assert!(q.deserialize_net_message(&body, 0));
        assert_eq!(q.slider(PowerId::SpawnRate), 0.5, "the fresh default");
        assert!(
            (q.spawn_rate_multiplier_for(3) - 0.55).abs() < 1e-6,
            "player 3's row survives: cache 0.25 remaps to x0.55"
        );
        assert!(!q.spawn_rate_disabled_for(3));
        // `APerPlayerTogglePower` SyncOnePlayer (`:60-73`): id 11, player 0.
        let far = power_body(11, &[1, 0, 0]);
        assert!(p.deserialize_net_message(&far, 0));
        assert!(!p.far_placement_range());
        // SyncEveryone (`:78-102`) skips the local player: 32 zero bytes keep
        // the folded state.
        let mut p2 = CreativePowers::new();
        let mut everyone = power_body(5, &[0]);
        everyone.extend_from_slice(&[0u8; 32]);
        assert!(p2.deserialize_net_message(&everyone, 0));
        assert!(!p2.god_mode());
        // A short SyncEveryone body is refused.
        assert!(!p2.deserialize_net_message(&power_body(5, &[0]), 0));
    }

    /// `APerPlayerTogglePower.DeserializeNetMessage` (`CreativePowers.cs:53-76`):
    /// the `switch` on `SubMessageType` has no `default` arm, so an unknown
    /// sub-message is a no-op and `NetCreativePowersModule.Deserialize`
    /// still returns true (`NetCreativePowersModule.cs:23-24`).
    #[test]
    fn test_a14_m01_3_unknown_per_player_toggle_subtype_is_ignored() {
        for id in [5u16, 11u16] {
            let mut p = CreativePowers::new();
            let before = persistent_powers(&p);
            assert!(
                p.deserialize_net_message(&power_body(id, &[2]), 0),
                "unknown subtype on power {id} is ignored, not refused"
            );
            assert!(
                !p.toggle(PowerId::Godmode),
                "the default godmode state is untouched"
            );
            assert!(
                p.far_placement_range(),
                "the default far-placement state is untouched"
            );
            assert_eq!(persistent_powers(&p), before, "no persisted state moved");
        }
    }

    #[test]
    fn test_a14_m01_3_permission_messages_set_the_current_level() {
        let mut p = CreativePowers::new();
        // `Register` seeds everyone (`CreativePowerManager.cs:40-41`).
        assert_eq!(
            p.permission_level(PowerId::Difficulty),
            PowerPermissionLevel::CanBeChangedByEveryone
        );
        // `NetCreativePowerPermissionsModule` (`:11-18`): [0][id 12][level 1].
        assert!(p.deserialize_permission_message(&[0, 12, 0, 1], false));
        assert_eq!(
            p.permission_level(PowerId::Difficulty),
            PowerPermissionLevel::CanBeChangedByHostAlone
        );
        // A server refuses the module before applying (`:26-29`).
        let mut s = CreativePowers::new();
        assert!(!s.deserialize_permission_message(&[0, 12, 0, 1], true));
        assert_eq!(
            s.permission_level(PowerId::Difficulty),
            PowerPermissionLevel::CanBeChangedByEveryone
        );
        // An unknown id is refused (`:30-33`).
        assert!(!p.deserialize_permission_message(&[0, 99, 0, 1], false));
        // An unknown sub-message is consumed without a change (`:22`).
        assert!(p.deserialize_permission_message(&[7], false));
    }

    #[test]
    fn c5066_permission_config_lines_set_defaults_and_reset_restores_them() {
        // `CreativePowerManager.TryListingPermissionsFrom` (`:65-84`).
        let mut p = CreativePowers::new();
        assert!(!p.apply_permission_config_line("seed_drunk=1"));
        assert!(!p.apply_permission_config_line("journeypermission_setdifficulty=abc"));
        assert!(!p.apply_permission_config_line("journeypermission_setdifficulty=1=2"));
        assert!(!p.apply_permission_config_line("journeypermission_unknown=1"));
        assert!(p.apply_permission_config_line("journeypermission_setdifficulty=1"));
        assert_eq!(
            p.permission_level(PowerId::Difficulty),
            PowerPermissionLevel::CanBeChangedByHostAlone
        );
        // `Utils.Clamp(result, 0, 2)`: 5 → 2, -1 → 0.
        assert!(p.apply_permission_config_line("journeypermission_time_setfrozen = 5"));
        assert_eq!(
            p.permission_level(PowerId::FreezeTime),
            PowerPermissionLevel::CanBeChangedByEveryone
        );
        assert!(p.apply_permission_config_line("journeypermission_time_setfrozen=-1"));
        assert_eq!(
            p.permission_level(PowerId::FreezeTime),
            PowerPermissionLevel::LockedForEveryone
        );
        // A module-10 override is undone by `Reset` (`:109-123`): Current = Default.
        p.set_permission_level(PowerId::FreezeTime, PowerPermissionLevel::CanBeChangedByEveryone);
        p.reset_permissions();
        assert_eq!(
            p.permission_level(PowerId::FreezeTime),
            PowerPermissionLevel::LockedForEveryone
        );
        // `CreativePowersHelper.IsAvailableForPlayer` (`CreativePowersHelper.cs:182-197`).
        p.set_permission_level(PowerId::Difficulty, PowerPermissionLevel::CanBeChangedByHostAlone);
        assert!(p.is_available_for_player(PowerId::Difficulty, true));
        assert!(!p.is_available_for_player(PowerId::Difficulty, false));
        assert!(!p.is_available_for_player(PowerId::FreezeTime, true));
        assert!(p.is_available_for_player(PowerId::TimeRate, false));
    }

    #[test]
    fn c5078_wind_and_rain_net_messages_emit_their_effects() {
        let mut p = CreativePowers::new();
        let (ok, effect) =
            p.deserialize_net_message_effect(&power_body(6, &0.25f32.to_le_bytes()), 0);
        assert!(ok);
        assert_eq!(
            effect,
            Some(NetPowerEffect::SetWindTarget(wind_target_from_cache(0.25)))
        );
        let (ok, effect) =
            p.deserialize_net_message_effect(&power_body(7, &0.75f32.to_le_bytes()), 0);
        assert!(ok);
        assert_eq!(effect, Some(NetPowerEffect::SetRainCache(0.75)));
        let (ok, effect) = p.deserialize_net_message_effect(&power_body(0, &[1]), 0);
        assert!(ok);
        assert_eq!(effect, None);
        // A truncated slider body is refused and emits nothing.
        let (ok, effect) = p.deserialize_net_message_effect(&power_body(6, &[]), 0);
        assert!(!ok);
        assert_eq!(effect, None);
    }

    #[test]
    fn c5074_the_raw_slider_caches_round_trip_through_the_seam() {
        let mut p = CreativePowers::new();
        assert_eq!(p.slider_cache(PowerId::TimeRate), Some(0.0));
        assert_eq!(p.slider_cache(PowerId::Difficulty), Some(0.0));
        // The x12 middle-click cache 0.5 stays 0.5, the derived rate is 12.
        p.set_slider_from_cache(PowerId::TimeRate, 0.5);
        assert_eq!(p.slider(PowerId::TimeRate), 12.0);
        assert_eq!(p.time_rate(), 12.0);
        // The difficulty cache 0.75 stays 0.75, the derived strength 2.25.
        p.set_slider_from_cache(PowerId::Difficulty, 0.75);
        assert_eq!(p.difficulty_strength(), 2.25);
        let records = persistent_powers(&p);
        assert!(records.records.contains(&(8, WldCreativeValue::F32(0.5))));
        assert!(records.records.contains(&(12, WldCreativeValue::F32(0.75))));
        let mut back = CreativePowers::new();
        apply_persistent(&mut back, &records);
        assert_eq!(back.slider_cache(PowerId::TimeRate), Some(0.5));
        assert_eq!(back.slider_cache(PowerId::Difficulty), Some(0.75));
        assert_eq!(back.time_rate(), 12.0);
        assert_eq!(back.difficulty_strength(), 2.25);
        assert_eq!(persistent_powers(&back), records, "cache round-trips");
    }

    #[test]
    fn a01_0007_join_sync_skips_the_unsynced_weather_sliders() {
        // `ModifyWindDirectionAndStrength` (`CreativePowers.cs:1204`) and
        // `ModifyRainPower` (`:1336`) set `_syncToJoiningPlayers = false`, so
        // `ASharedSliderPower.OnPlayerJoining` (`:682-690`) sends no module-6
        // frame for wire ids 6/7.
        use crate::app::netmodules::module_id;
        let mut p = CreativePowers::new();
        p.set(PowerId::WindStrength, PowerState::Slider(0.4));
        p.set(PowerId::RainStrength, PowerState::Slider(0.75));
        let frames = p.join_sync_frames();
        let power_ids: Vec<u16> = frames
            .iter()
            .filter(|(module, _)| *module == module_id::CREATIVE_POWERS)
            .map(|(_, body)| u16::from_le_bytes([body[0], body[1]]))
            .collect();
        assert!(!power_ids.contains(&6), "wind slider (6) is not synced on join");
        assert!(!power_ids.contains(&7), "rain slider (7) is not synced on join");
        // The synced set: shared toggles (0, 9, 10, 13), the persistent sliders
        // (8, 12) and the per-player masks (5, 11) — in registration order.
        assert_eq!(power_ids, vec![0, 5, 8, 9, 10, 11, 12, 13]);
        // The permission half still carries every registered power.
        let perms = frames
            .iter()
            .filter(|(module, _)| *module == module_id::CREATIVE_PERMISSIONS)
            .count();
        assert_eq!(perms, WIRE_POWERS.len());
    }

    #[test]
    fn a01_0036_join_mask_packs_the_per_player_flags() {
        // `APerPlayerTogglePower.OnPlayerJoining` (`CreativePowers.cs:139-159`):
        // the 255-flag `_perPlayerIsEnabled` array packed 8 bits per byte.
        use crate::app::netmodules::module_id;
        let mask = |frames: &[(u16, Vec<u8>)], wire: u16| -> Vec<u8> {
            let body = frames
                .iter()
                .find(|(m, body)| {
                    *m == module_id::CREATIVE_POWERS
                        && body.len() == 35
                        && u16::from_le_bytes([body[0], body[1]]) == wire
                })
                .map(|(_, body)| body)
                .expect("per-player mask frame");
            assert_eq!(body[2], 0, "SyncEveryone sub-message");
            body[3..].to_vec()
        };
        let mut p = CreativePowers::new();
        // Fresh state: Godmode all off (`_defaultToggleState` false), the
        // placement range all on (`:740`).
        assert_eq!(mask(&p.join_sync_frames(), 5), vec![0u8; 32]);
        let mut far = vec![0xFFu8; 31];
        far.push(0x7F);
        assert_eq!(mask(&p.join_sync_frames(), 11), far, "255 slots → 31*0xFF + 0x7F");

        // SyncOnePlayer for another player (3) sets only that slot: wire id 5,
        // sub 1, player 3, on.
        assert!(p.deserialize_net_message(&power_body(5, &[1, 3, 1]), 0));
        let god = mask(&p.join_sync_frames(), 5);
        assert_eq!(god[0], 1 << 3, "bit 3 of byte 0 is player 3");
        assert_eq!(&god[1..], &[0u8; 31][..]);
        assert!(p.is_enabled_for_player(PowerId::Godmode, 3));
        assert!(!p.is_enabled_for_player(PowerId::Godmode, 4));
        assert!(!p.god_mode(), "the local folded row is untouched");

        // The local player (0) row folds into the toggle and its own bit.
        assert!(p.deserialize_net_message(&power_body(5, &[1, 0, 1]), 0));
        assert!(p.god_mode());
        let god = mask(&p.join_sync_frames(), 5);
        assert_eq!(god[0], (1 << 3) | 1);
        assert!(!p.is_enabled_for_player(PowerId::Godmode, 255), "out of range");

        // SyncEveryone (`:78-102`): byte 0 = bit 2 (player 2), byte 31 bit 6
        // (player 254); bit 7 is past 255 and dropped; slot 0 (`Main.myPlayer`)
        // is skipped (`:92`), so both the array row and the folded toggle stay.
        let mut everyone = vec![1u8 << 2];
        everyone.extend(std::iter::repeat(0).take(30));
        everyone.push((1 << 6) | (1 << 7));
        let mut body = power_body(5, &[0]);
        body.extend_from_slice(&everyone);
        assert!(p.deserialize_net_message(&body, 0));
        assert!(p.god_mode(), "SyncEveryone does not touch the local folded row");
        assert!(p.is_enabled_for_player(PowerId::Godmode, 0), "local slot skipped");
        assert!(p.is_enabled_for_player(PowerId::Godmode, 2));
        assert!(!p.is_enabled_for_player(PowerId::Godmode, 3), "slot 3 was overwritten");
        assert!(p.is_enabled_for_player(PowerId::Godmode, 254));
        let god = mask(&p.join_sync_frames(), 5);
        assert_eq!(god[0], (1 << 2) | 1);
        assert_eq!(&god[1..31], &[0u8; 30][..]);
        assert_eq!(god[31], 1 << 6);

        // A direct folded write mirrors the local player's slot (`:173`).
        p.set(PowerId::FarPlacementRange, PowerState::Toggle(false));
        let far = mask(&p.join_sync_frames(), 11);
        assert_eq!(far[0], 0xFE, "slot 0 follows the folded toggle");
        assert_eq!(&far[1..31], &[0xFFu8; 30][..]);
        assert_eq!(far[31], 0x7F);
    }

    /// A05 C0742/C0743 — `CreativePowerManager.SyncThingsToJoiningPlayer`
    /// (`CreativePowerManager.cs:167-181`) calls
    /// `SpawnRateSliderPerPlayerPower.OnPlayerJoining(playerIndex)` →
    /// `APerPlayerSliderPower.ResetForPlayer` (`CreativePowers.cs:362-375`):
    /// the joining slot's `_cachePerPlayer` resets to 0.5 and the local
    /// player's folded slider pair resets too, while other slots stay put.
    #[test]
    fn a5_c0742_join_sync_for_resets_spawn_rate_cache() {
        let mut p = CreativePowers::new();
        // Previous occupant of slot 3 left spawns disabled (cache 0.0).
        let mut body = power_body(14, &[3]);
        body.extend_from_slice(&0.0f32.to_le_bytes());
        assert!(p.deserialize_net_message(&body, 0));
        assert!(p.spawn_rate_disabled_for(3), "stale slot 3 cache disables spawns");
        // Another connected player's row must survive the join reset.
        let mut body4 = power_body(14, &[4]);
        body4.extend_from_slice(&0.75f32.to_le_bytes());
        assert!(p.deserialize_net_message(&body4, 0));
        let frames = p.join_sync_frames_for(3);
        assert!(!frames.is_empty(), "join sync still emits frames");
        assert!(!p.spawn_rate_disabled_for(3), "ResetForPlayer clears slot 3");
        assert!(
            (p.spawn_rate_multiplier_for(3) - 1.0).abs() < 1e-6,
            "slot 3 cache reset to 0.5 -> x1.0"
        );
        assert!(
            (p.spawn_rate_multiplier_for(4) - 5.5).abs() < 1e-6,
            "slot 4 untouched"
        );
        // Local player row: ResetForPlayer also folds the slider (`:365-369`).
        let mut q = CreativePowers::new();
        let mut local = power_body(14, &[0]);
        local.extend_from_slice(&0.0f32.to_le_bytes());
        assert!(q.deserialize_net_message(&local, 0));
        assert!(q.spawn_rate_disabled());
        let _ = q.join_sync_frames_for(0);
        assert_eq!(q.slider(PowerId::SpawnRate), 0.5);
        assert!(!q.spawn_rate_disabled());
        assert!(!q.spawn_rate_disabled_for(0));
        assert!((q.spawn_rate_multiplier() - 1.0).abs() < 1e-6);
    }
}
