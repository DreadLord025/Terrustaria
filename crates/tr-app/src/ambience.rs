//! The ambient sky creatures: `GameContent/Skies/AmbientSky.cs` (the entity
//! classes and the `AmbientSky : CustomSky` manager) and
//! `GameContent/Ambience/AmbienceServer.cs` (the spawn scheduler).
//!
//! The C# split exists for multiplayer: `AmbienceServer.SpawnForPlayer`
//! broadcasts a `NetAmbienceModule` packet whose seed is one `Main.rand`
//! draw (`NetAmbienceModule.cs:13`), and the loopback constructs every entity
//! attribute from `FastRandom(seed)` (`AmbientSky.cs:1445`) — in single
//! player the port inlines the loopback: one draw from this module's
//! `Main.rand` stand-in becomes the seed, then `FastRandom(seed)` (the exact
//! C# stream) drives the constructor, exactly like the original. Per-tick
//! updates consume no RNG.
//!
//! Draw-side state is consumed by `render::sky` (the depth sandwich); sounds
//! are `M1.4-BG-20`'s scope. `SkyEntityType.BoneSerpent` is carried in the
//! enum but `AmbientSky.Spawn` has no entity case for it
//! (`AmbientSky.cs:1425-1537`) — it creates nothing yet still runs the
//! activation tail (`:1533-1536`).

use glam::Vec2;
use tr_core::tile_light::FastRandom;
use tr_core::UnifiedRandom;

/// `SkyEntityType` (`SkyEntityType.cs:3-24`), C# declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SkyEntityType {
    BirdsV,
    Wyvern,
    Airship,
    AirBalloon,
    Eyeball,
    Meteor,
    BoneSerpent,
    Bats,
    Butterflies,
    LostKite,
    Vulture,
    PixiePosse,
    Seagulls,
    SlimeBalloons,
    Gastropods,
    Pegasus,
    EaterOfSouls,
    Crimera,
    Hellbats,
}

use SkyEntityType::*;

/// Per-tick inputs the scheduler and entities read off `Main`/`Player`
/// (`AmbienceServer.Update`, the `FadingSkyEntity` velocity overrides).
/// `player_center` is `Main.LocalPlayer.Center`; `camera_center` is
/// `Main.Camera.Center` (`Graphics/Camera.cs:50`), the anchor `SetPositionInWorldBasedOnScreenSpace`
/// maps around (`AmbientSky.cs:45-49`) — distinct from `player_center`, which
/// `VirtualCamera` (`Graphics/VirtualCamera.cs:13`) uses. `player_y` is the
/// pixel Y for the height gates.
#[derive(Clone, Copy)]
pub(crate) struct AmbienceCtx<'a> {
    pub world: &'a tr_core::World,
    pub day_time: bool,
    pub eclipse: bool,
    pub blood_moon: bool,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub hard_mode: bool,
    /// `Main.IsItRaining` (`Main.cs:2597`, `cloudAlpha > 0`) — the
    /// `IsSunnyDay`/`IsCalmNight` gates (`AmbienceServer.cs:32/:50`) and the
    /// entity aborts (`AmbientSky.cs:224` passim) read the CLOUD, not the
    /// `Main.raining` event flag (g67b `112d1b20`'s fix — a post-StopRain
    /// ramp still suppresses the sunny spawns).
    pub is_raining: bool,
    pub is_storming: bool,
    pub happy_windy_day: bool,
    pub too_windy_for_butterflies: bool,
    pub butterfly_chance: i32,
    /// `Main.WindForVisuals` = `windSpeedCurrent` (`Main.cs:2823`).
    pub wind: f32,
    /// The scene-metrics zone flags the secondary spawn conditions read
    /// (`AmbienceServer.cs:77-84`).
    pub zone_desert: bool,
    pub zone_hallow: bool,
    pub zone_beach: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_jungle: bool,
    pub player_center: Vec2,
    /// `Main.Camera.Center` (`Main.screenPosition + screenSize * 0.5f`,
    /// already truncated/clamped in `world_sim/camera.rs`) — the
    /// `SetPositionInWorldBasedOnScreenSpace` anchor (`AmbientSky.cs:47-48`),
    /// NOT the player centre the `VirtualCamera` edges use.
    pub camera_center: Vec2,
    pub player_y: f32,
    /// The entity-update repetition per 60 Hz step (`SkyManager.Update`'s
    /// `max(1, dayRate)` loop, `SkyManager.cs:24-46`). `World::day_rate()`
    /// feeds 60 on a dial fast-forward, 5 while every player sleeps, else 1
    /// (BG-21 landed).
    pub day_rate: i32,
    /// `(byte)player.whoAmI` (`NetAmbienceModule.cs:13`) of the player the
    /// spawn is anchored to (`AmbienceServer.SpawnForPlayer`,
    /// `AmbienceServer.cs:200-202`): the local slot for the scheduler's
    /// `FindPlayerThatCanSeeBackgroundAmbience` pick, or the relayed packet's
    /// player on a client (`NetAmbienceModule.cs:34`).
    pub player_id: u8,
    /// `AnActiveSkyConflictsWithAmbience()` (`AmbientSky.cs:1362-1369`): a
    /// `MoonLord` or `MonolithMoonLord` sky is active (`IsActive` =
    /// `_isActive || _fadeOpacity > 0.001`, `MoonLordSky.cs:105-112`). While
    /// set, `AmbientSky.Update` deactivates the sky (`:1383-1386`) and
    /// `Spawn`'s tail skips `Activate` (`:1533-1536`, A09-0039).
    pub ambience_conflict: bool,
}

/// One ambient sky entity: the `SkyEntity` base fields (`AmbientSky.cs:19-33`)
/// plus the `FadingSkyEntity` envelope (`:84-102`) and the per-kind state the
/// C# subclasses carry.
pub(crate) struct SkyEntity {
    pub kind: SkyKind,
    /// The texture row count of the 1×N `SpriteFrame`.
    pub frames: u32,
    /// Which sheet of the kind's variants this entity uses: the pixie's
    /// day/night sheet (1/2, `:398-401`), the bat sheets (1..3, `:924`),
    /// hellbat sheets (1..3, `:814`) and the balloon sizes (0 = Large, 1 =
    /// Small, `:1113`). 0 where the kind has one sheet. The EOC/EOS/Crimera
    /// tier is derived from `depth` by `texture_tier()`, not stored here.
    pub variant: u8,
    /// `FadingSkyEntity.Position`.
    pub position: Vec2,
    pub velocity: Vec2,
    /// `SkyEntity.Depth`: the sandwich stratum (boundary table, P3).
    pub depth: f32,
    /// `SpriteEffects.FlipHorizontally`.
    pub flip: bool,
    pub rotation: f32,
    /// `SpriteFrame.CurrentRow`.
    pub frame: u32,
    /// `FadingSkyEntity.FramingSpeed` (`i32::MAX` = no animation).
    pub framing_speed: i32,
    pub frame_offset: i32,
    pub life_time: i32,
    /// `FadingSkyEntity.TimeEntitySpawnedIn` (-1 until the first update).
    pub spawned_at: i32,
    pub opacity: f32,
    pub brightness_lerper: f32,
    pub final_opacity_multiplier: f32,
    /// `OpacityNormalizedTimeToFadeIn` / `...FadeOut`.
    pub fade_in: f32,
    pub fade_out: f32,
    pub is_active: bool,
    /// Extra per-kind state (`EOCSkyEntity`'s machine, magnet groups).
    pub state: EntityState,
    /// The spawn seed, relayed to clients by the `82` ambience module
    /// (`NetAmbienceModule`).
    pub net_seed: i32,
    /// The spawning player's `whoAmI` the `82` packet carries
    /// (`NetAmbienceModule.SerializeSkyEntitySpawn`'s `(byte)player.whoAmI`,
    /// `NetAmbienceModule.cs:13`).
    pub net_player: u8,
    /// Whether this spawn has been broadcast to the clients already.
    pub net_sent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SkyKind {
    Butterflies,
    LostKite,
    Pegasus,
    Vulture,
    PixiePosse,
    BirdsPack,
    Seagulls,
    Gastropod,
    SlimeBalloons,
    HellBat,
    Bats,
    Wyvern,
    Airship,
    AirBalloon,
    /// `EOCSkyEntity` and its texture variants (`Crimera`, `EOS`).
    Eoc(EocVariant),
    Meteor,
    /// `NormalizedBackgroundLayerSpaceSkyEntity` — `BoneSerpentSkyEntity` is
    /// never constructed (no `Spawn` case); kept for the enum mapping only.
    BoneSerpent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EocVariant {
    /// `EOCSkyEntity` — `Images/Backgrounds/Ambience/EOC`, 3 frames.
    Eyeball,
    /// `EOSSkyEntity` — `EOS{1|2|3}` by depth, colour ×`bgAlphaFrontLayer[1]`.
    Eos,
    /// `CrimeraSkyEntity` — `Crimera{1|2|3}` by depth, colour ×`bgAlphaFrontLayer[8]`.
    Crimera,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum EntityState {
    #[default]
    Plain,
    /// `EOCSkyEntity`'s `_state`/`_direction`/`_waviness`
    /// (`STATE_ZIGZAG = 1`, `STATE_GOOVERPLAYER = 2`).
    Eoc {
        state: i32,
        direction: i32,
        waviness: f32,
    },
    /// The four magnet-group fields (`_magnetAccelerations`,
    /// `_magnetPointTarget`, `_positionVsMagnet`, `_velocityVsMagnet`).
    Magnet {
        accel: Vec2,
        target: Vec2,
        pos_vs_magnet: Vec2,
        vel_vs_magnet: Vec2,
    },
}

/// `Main.maxScreenW/H` on the HiDef profile (`Main.cs:3921-3926`) — the
/// `VirtualCamera` size (`Graphics/VirtualCamera.cs:7-16`); the Reach fallback
/// (`Main.cs:3927-3930`, `MaxWorldViewSize` at `:762`; 1920×1200 static
/// defaults at `Main.cs:764-766`) is not used by modern builds.
const VIRTUAL_CAMERA_SIZE: Vec2 = Vec2::new(4096.0, 4096.0);

/// `VirtualCamera.Position` = `Center - Size * 0.5`.
fn virtual_camera_position(player_center: Vec2) -> Vec2 {
    player_center - VIRTUAL_CAMERA_SIZE * 0.5
}

/// `Utils.GetLerpValue(from, to, t, clamped)` (`Utils.cs:315-343`).
fn lerp_clamped(from: f32, to: f32, t: f32) -> f32 {
    if to == from {
        // The degenerate `from == to` case: C# takes the `from >= to` arm
        // (`Utils.cs:330-340`) — 1 below the point, 0 above it — and at the
        // point itself falls through to `0 / 0` (NaN). Unreachable today:
        // every ctor has `0 < fade_in` and `fade_out < 1`.
        return if t < from {
            1.0
        } else if t > from {
            0.0
        } else {
            f32::NAN
        };
    }
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

impl SkyEntity {
    /// `FadingSkyEntity.IsMovementDone` (`AmbientSky.cs:151-163`).
    fn is_movement_done(&mut self, frame_count: i32) -> bool {
        if self.spawned_at == -1 {
            self.spawned_at = frame_count;
        }
        if frame_count - self.spawned_at >= self.life_time {
            self.is_active = false;
            return true;
        }
        false
    }

    /// `FadingSkyEntity.UpdateOpacity` (`AmbientSky.cs:138-149`).
    fn update_opacity(&mut self, frame_count: i32) {
        let age = (frame_count - self.spawned_at) as f32;
        if age >= self.life_time as f32 * self.fade_out {
            self.opacity = lerp_clamped(
                self.life_time as f32,
                self.life_time as f32 * self.fade_out,
                age,
            );
        } else {
            self.opacity = lerp_clamped(0.0, self.life_time as f32 * self.fade_in, age);
        }
    }

    /// `FadingSkyEntity.StartFadingOut` (`AmbientSky.cs:170-178`).
    fn start_fading_out(&mut self, current_frame_count: i32) {
        let shifted = current_frame_count - (self.life_time as f32 * self.fade_out) as i32;
        if shifted < self.spawned_at {
            self.spawned_at = shifted;
        }
    }

    /// `SkyEntity.NextFrame` (`AmbientSky.cs:36-39`).
    fn next_frame(&mut self) {
        self.frame = (self.frame + 1) % self.frames;
    }

    /// `FadingSkyEntity.Update` (`AmbientSky.cs:120-132`): the envelope, the
    /// frame advance and the per-kind velocity, then the position integrate.
    fn update(&mut self, frame_count: i32, ctx: &AmbienceCtx) {
        if self.is_movement_done(frame_count) {
            return;
        }
        self.update_opacity(frame_count);
        if (frame_count + self.frame_offset) % self.framing_speed == 0 {
            self.next_frame();
        }
        self.update_velocity(frame_count, ctx);
        self.position += self.velocity;
    }

    /// The `UpdateVelocity` overrides, one arm per C# subclass.
    fn update_velocity(&mut self, frame_count: i32, ctx: &AmbienceCtx) {
        let wind = ctx.wind;
        let dir: f32 = if self.flip { -1.0 } else { 1.0 };
        match self.kind {
            // `AmbientSky.cs:215-219`
            SkyKind::Butterflies => {
                self.velocity = Vec2::new((0.1 + wind.abs() * 0.05) * dir, 0.0);
            }
            // `:256-264` — the storm ×1.5; the storm frame rate is applied in
            // [`Ambience::step_once`].
            SkyKind::LostKite => {
                let mut speed = 1.2 + wind.abs() * 3.0;
                if ctx.is_storming {
                    speed *= 1.5;
                }
                self.velocity = Vec2::new(speed * dir, 0.0);
            }
            // `:309-312`
            SkyKind::Pegasus => {
                self.velocity = Vec2::new((1.5 + wind.abs() * 0.6) * dir, 0.0);
            }
            // `:357-360`
            SkyKind::Vulture => {
                self.velocity = Vec2::new((3.0 + wind.abs() * 0.8) * dir, 0.0);
            }
            // `:412-415`
            SkyKind::PixiePosse => {
                self.velocity = Vec2::new((0.12 + wind.abs() * 0.08) * dir, 0.0);
            }
            // `:460-463`
            SkyKind::BirdsPack => {
                self.velocity = Vec2::new((3.0 + wind.abs() * 0.8) * dir, 0.0);
            }
            // `:517-522`
            SkyKind::Seagulls => {
                self.magnet_step();
                self.velocity = Vec2::new(4.0 * dir, 0.0) + self.magnet_velocity();
            }
            // `:622-628`
            SkyKind::Gastropod => {
                self.magnet_step();
                self.velocity =
                    Vec2::new((1.5 + wind.abs() * 0.2) * dir, 0.0) + self.magnet_velocity();
                self.rotation = self.velocity.x * 0.1;
            }
            // `:728-734`
            SkyKind::SlimeBalloons => {
                self.magnet_step();
                self.velocity = Vec2::new((1.0 + wind.abs()) * dir, -0.01) + self.magnet_velocity();
                self.rotation = self.velocity.x * 0.1;
            }
            // `:830-835` / `:940-945`
            SkyKind::HellBat | SkyKind::Bats => {
                self.magnet_step();
                self.velocity =
                    Vec2::new((3.0 + wind.abs() * 0.8) * dir, 0.0) + self.magnet_velocity();
            }
            // `:1031-1034`
            SkyKind::Wyvern => {
                self.velocity = Vec2::new((3.0 + wind.abs() * 0.8) * dir, 0.0);
            }
            // `:1086-1089`
            SkyKind::Airship => {
                self.velocity = Vec2::new((6.0 + wind.abs() * 1.6) * dir, 0.0);
            }
            // `:1124-1141`: the ascent halves three times above the
            // `worldSurface * {12, 8, 4}` pixel bands; the drift is the signed
            // wind (not its magnitude).
            SkyKind::AirBalloon => {
                let mut climb = 3.0 + wind.abs();
                let surface = ctx.world.world_surface as f32;
                for band in [12.0, 8.0, 4.0] {
                    if (self.position.y as f64) < (surface * band) as f64 {
                        climb *= 0.5;
                    }
                }
                self.velocity = Vec2::new(wind * 4.0, -climb);
            }
            // `:1260-1288`: the two `EOCSkyEntity` states; rotation follows
            // the velocity (`:1271`).
            SkyKind::Eoc(_) => {
                let EntityState::Eoc {
                    state,
                    direction,
                    waviness,
                } = self.state
                else {
                    return;
                };
                if state == 1 {
                    // `ZigzagMove` (`:1299-1302`): the argument is f32, the
                    // cosine runs in `double` (`Math.Cos(double)`), then the
                    // result is cast to float before `* _waviness` (A09-0223).
                    let arg = (frame_count as f32 / 1200.0 * std::f32::consts::TAU) as f64;
                    self.velocity = Vec2::new(
                        direction as f32 * 3.0,
                        (arg.cos() as f32) * waviness,
                    );
                } else {
                    // `ChasePlayerTop` (`:1279-1288`).
                    let to_player = ctx.player_center + Vec2::new(0.0, -500.0) - self.position;
                    if to_player.length() >= 100.0 {
                        self.velocity.x += 0.1 * csharp_sign(to_player.x);
                        self.velocity.y += 0.1 * csharp_sign(to_player.y);
                        self.velocity = self.velocity.clamp(Vec2::splat(-18.0), Vec2::splat(18.0));
                    }
                }
                self.rotation = self.velocity.to_angle();
            }
            // `MeteorSkyEntity` never changes velocity after the constructor.
            SkyKind::Meteor | SkyKind::BoneSerpent => {}
        }
    }

    /// The magnet integration shared by the group kinds
    /// (`AmbientSky.cs:532-534,639-641,747-749,851-853,963-965`):
    /// `_velocityVsMagnet += accel * Sign(target - posVsMagnet)` per axis,
    /// then `_positionVsMagnet += _velocityVsMagnet`.
    fn magnet_step(&mut self) {
        if let EntityState::Magnet {
            accel,
            target,
            pos_vs_magnet,
            vel_vs_magnet,
        } = &mut self.state
        {
            let sign = Vec2::new(
                csharp_sign(target.x - pos_vs_magnet.x),
                csharp_sign(target.y - pos_vs_magnet.y),
            );
            *vel_vs_magnet += *accel * sign;
            *pos_vs_magnet += *vel_vs_magnet;
        }
    }

    fn magnet_velocity(&self) -> Vec2 {
        match self.state {
            EntityState::Magnet { vel_vs_magnet, .. } => vel_vs_magnet,
            _ => Vec2::ZERO,
        }
    }

    /// The `Update` overrides' abort conditions: `StartFadingOut` when the
    /// weather/night no longer permits the kind.
    fn aborts(&self, ctx: &AmbienceCtx) -> bool {
        let (rain, day, eclipse) = (ctx.is_raining, ctx.day_time, ctx.eclipse);
        match self.kind {
            // `:216-219` butterflies, `:317-320` pegasus, `:365-368` vulture,
            // `:467-471` birds, `:527-530` seagulls, `:1094-1097` airship,
            // `:1146-1149` air balloon:
            SkyKind::Butterflies
            | SkyKind::Pegasus
            | SkyKind::Vulture
            | SkyKind::BirdsPack
            | SkyKind::Seagulls
            | SkyKind::Airship
            | SkyKind::AirBalloon => rain || !day || eclipse,
            // `:274-277` lost kite — rain does NOT abort it.
            SkyKind::LostKite => !day || eclipse,
            // `:420-423` pixie posse — the variant must match the daytime.
            SkyKind::PixiePosse => {
                let day_variant = self.variant == 1;
                (day_variant && !day)
                    || (!day_variant && day)
                    || rain
                    || eclipse
                    || ctx.blood_moon
                    || ctx.pumpkin_moon
                    || ctx.snow_moon
            }
            // `:633-636` gastropods — the calm-night family.
            SkyKind::Gastropod => {
                rain || day || ctx.blood_moon || ctx.pumpkin_moon || ctx.snow_moon
            }
            // `:740-743` slime balloons — the wind gate too.
            SkyKind::SlimeBalloons => !ctx.happy_windy_day || rain || !day || eclipse,
            // `:947-953` bats — raining, day or an eclipse aborts them. The
            // hellbat's `Update` is `base.Update` only (`:836-838`): no abort.
            SkyKind::Bats => rain || !day || eclipse,
            // Wyvern (`:1003-1035`), the EOC family (`:1201-1289`) and the
            // meteor (`:1291-1314`) have no abort override — they fly their
            // lifetime out.
            SkyKind::HellBat
            | SkyKind::Wyvern
            | SkyKind::Eoc(_)
            | SkyKind::Meteor
            | SkyKind::BoneSerpent => false,
        }
    }
}

/// One `Main.player[]` entry the `AmbienceServer` scheduler reads
/// (`AmbienceServer.cs:87-187`): the active flag, `player.Center` (the
/// `VirtualCamera` spawn anchor), `position.Y` (the height gates) and the
/// six `Zone*` flags read by the secondary spawn conditions
/// (`AmbienceServer.cs:77-84`): the local slot's come from the scene
/// metrics, a remote peer's from its `36 SyncPlayerZone` state
/// (`PlayerNet.zone`, a09-0037).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AmbiencePlayer {
    /// `Player.whoAmI` (host slot id; the local fallback uses 0).
    pub id: u32,
    /// `Player.active`.
    pub active: bool,
    /// `Player.Center`.
    pub center: Vec2,
    /// `Player.position.Y` (hitbox top, `AmbienceServer.cs:191`).
    pub y: f32,
    /// `Player.ZoneDesert` (`zone2[5]`), `AmbienceServer.cs:77`.
    pub zone_desert: bool,
    /// `Player.ZoneHallow` (`zone1[2]`), `AmbienceServer.cs:78,80,81`.
    pub zone_hallow: bool,
    /// `Player.ZoneBeach` (`zone3[5]`), `AmbienceServer.cs:79`.
    pub zone_beach: bool,
    /// `Player.ZoneCorrupt` (`zone1[1]`), `AmbienceServer.cs:82`.
    pub zone_corrupt: bool,
    /// `Player.ZoneCrimson` (`zone1[6]`), `AmbienceServer.cs:83`.
    pub zone_crimson: bool,
    /// `Player.ZoneJungle` (`zone1[4]`), `AmbienceServer.cs:84`.
    pub zone_jungle: bool,
}

/// The `AmbientSky : CustomSky` manager (`AmbientSky.cs:16-1538`) plus the
/// `AmbienceServer` scheduler (`AmbienceServer.cs:9-204`). `sky_active` mirrors
/// membership of Ambience in `SkyManager._activeSkies` (set by
/// `AmbientSky.Spawn`'s `Activate`, cleared in the tick whose entity walk
/// empties `_entities`, `AmbientSky.cs:1394-1397`); the entity walk and
/// `_frameCounter` only run while it is set.
pub(crate) struct Ambience {
    /// The seed of the last `spawn` call — stamped onto the entities it
    /// creates so the net tick can relay them (`NetAmbienceModule`).
    spawn_seed: i32,
    /// `AmbientSky._entities` (`:1348`, a `SlotVector<SkyEntity>(500)`). The
    /// port keeps a spawn-ordered `Vec` (documented deviation: C# enumerates
    /// the slot vector in reused slot-index order, see ANALYSIS).
    pub(crate) entities: Vec<SkyEntity>,
    /// `AmbientSky._isActive` / membership in `SkyManager._activeSkies`
    /// (`AmbientSky.cs:1346`, `SkyManager.cs:31-44`): true from a successful
    /// `Spawn`'s `Activate` until the tick the entity list empties.
    sky_active: bool,
    /// The active `Main.player[]` entries (`AmbienceServer`): the port's local
    /// player plus `remote_players` snapshots, refreshed by the frame before
    /// the scheduler runs. Empty = local-only fallback through the ctx.
    players: Vec<AmbiencePlayer>,
    /// `NetAmbienceModule.Deserialize`'s `Main.QueueMainThreadAction` queue
    /// (`NetAmbienceModule.cs:34-37`): regular/forced spawns drawn by the
    /// scheduler construct at the end of the tick (`drain_pending_spawns`,
    /// `Main.cs:17063-17065`), reading the post-`DoUpdate` player/wind/time
    /// state. `(type, seed, chosen player id)`.
    pending_spawns: Vec<(SkyEntityType, i32, Option<u32>)>,
    /// `AmbientSky._frameCounter` (`:1350`): the global clock entities measure
    /// their lifetime against.
    frame_counter: i32,
    /// `AmbienceServer._updatesUntilNextAttempt` (`:26`). `i32::MIN` is the
    /// "constructor draw still owed" sentinel: `AmbienceServer`'s ctor calls
    /// `ResetSpawnTime()` (`AmbienceServer.cs:57-59`), but the port's `new()`
    /// takes no RNG, so the first `update` pays that single `Next(600,7200)`
    /// draw before any entity or scheduler work. A real countdown can go
    /// negative after `-= dayRate` (`AmbienceServer.cs:99-103`); only the
    /// exact sentinel triggers the deferred draw, so a negative countdown
    /// reaches `update_scheduler` and runs `ResetSpawnTime()` + the spawn
    /// attempt in the same tick as C#.
    updates_until_next_attempt: i32,
    /// `AmbienceServer._forcedSpawns` (`:28`): queued
    /// `(SkyEntityType, targetPlayer)` pairs, -1 = any eligible player.
    forced_spawns: Vec<(SkyEntityType, i32)>,
    /// The 60 Hz accumulator of the pre-gate `SkyManager.Update` entity walk
    /// (`Main.cs:17414`, `Main.cs:17214`).
    entity_accumulator: f32,
    /// The 60 Hz accumulator of the post-gate `AmbienceServer.Update`
    /// (`Main.cs:17489-17491`).
    scheduler_accumulator: f32,
    /// The `TR_AMBIENCE` test pin: the next forced spawn uses this seed
    /// instead of drawing the scheduler stream, keeping the entity's
    /// attributes reproducible for screenshots.
    pinned_seed: Option<i32>,
    /// A5-C0160 — `Main.netMode` for the `AmbientSky` transition gates
    /// (`AmbientSky.cs:1383,1394,1533`: all three `Spawn`/`Update`
    /// activate/deactivate arms require `Main.netMode != 2`). Default 0
    /// (single-player); `app/frame/world.rs` feeds `role_net_mode(&self.net)`
    /// every frame, so a listen host (`netMode == 2`) never activates the sky.
    net_mode: i32,
}

impl Default for Ambience {
    fn default() -> Self {
        Self::new()
    }
}

impl Ambience {
    pub(crate) fn new() -> Self {
        Self {
            entities: Vec::new(),
        spawn_seed: 0,
            sky_active: false,
            players: Vec::new(),
            pending_spawns: Vec::new(),
            frame_counter: 0,
            updates_until_next_attempt: i32::MIN,
            forced_spawns: Vec::new(),
            entity_accumulator: 0.0,
            scheduler_accumulator: 0.0,
            pinned_seed: None,
            net_mode: 0,
        }
    }

    /// A5-C0160 — `Main.netMode` (`0` SP, `1` client, `2` host/server); the
    /// `AmbientSky` activate/deactivate arms are gated on `net_mode != 2`
    /// (`AmbientSky.cs:1383`, `:1394`, `:1533`).
    pub(crate) fn set_net_mode(&mut self, net_mode: i32) {
        self.net_mode = net_mode;
    }

    /// Refresh the `Main.player[]` list the scheduler reads
    /// (`FindPlayerThatCanSeeBackgroundAmbience`, `SpawnForcedEntities`).
    pub(crate) fn set_players(&mut self, players: Vec<AmbiencePlayer>) {
        self.players = players;
    }

    /// `AmbientSky.IsActive` (`AmbientSky.cs:1416-1419`): membership of
    /// Ambience in `SkyManager._activeSkies` (`SkyManager.cs:39-42`).
    #[cfg(test)]
    pub(crate) fn is_active(&self) -> bool {
        self.sky_active
    }

    /// `SkyManager.Instance["Ambience"].Deactivate()` (`Main.cs:53635-53637`,
    /// `AmbientSky.cs:1357-1360`): `_isActive = false`, so the sky leaves
    /// `_activeSkies` and `SkyManager.DrawDepthRange` stops drawing it.
    pub(crate) fn deactivate(&mut self) {
        self.sky_active = false;
    }

    /// `AmbientSky.Draw`'s game-menu head (`AmbientSky.cs:1405-1409`):
    /// `if (Main.gameMenu && Main.netMode == 0 && SkyManager.Instance["Ambience"]
    /// .IsActive()) { _entities.Clear(); SkyManager.Instance.Deactivate("Ambience"); }`
    /// — stale ambience entities must not draw over the main-menu backdrop.
    pub(crate) fn menu_clear(&mut self, single_player: bool) {
        if single_player && self.sky_active {
            self.entities.clear();
            self.sky_active = false;
        }
    }

    /// `SkyManager.DrawDepthRange` (`SkyManager.cs:62-68`) walks only the
    /// active skies: an inactive `AmbientSky` contributes no entities.
    pub(crate) fn draw_entities(&self) -> &[SkyEntity] {
        if self.sky_active {
            &self.entities
        } else {
            &[]
        }
    }

    /// `AmbienceServer`'s constructor (`AmbienceServer.cs:57-59`): the world
    /// load hook (`Main.cs:6763-6765`, `WorldGen.Hooks.OnWorldLoad`) calls
    /// `ResetSpawnTime()` (`:131-138`), drawing `Main.rand.Next(600, 7200)`
    /// (`:133`) on the global stream at world-load time.
    ///
    /// The world-load call site (`App::new`, `app/mod.rs`, and the `flow.rs`
    /// test fixture) constructs with this seam — passing the freshly created
    /// `NamedRngs::global()` stream and
    /// `world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY)` for the `:134-137`
    /// halving — so the ctor draw keeps its C# position instead of being paid
    /// on the first `update` tick. `Ambience::new()` remains for tests, whose
    /// first `update` pays the owed draw through the `i32::MIN` sentinel.
    pub(crate) fn new_at_world_load(rng: &mut UnifiedRandom, tenth_anniversary: bool) -> Self {
        let mut amb = Self::new();
        amb.updates_until_next_attempt = rng.next_range(600, 7200);
        if tenth_anniversary {
            amb.updates_until_next_attempt /= 2;
        }
        amb
    }

    /// World-swap re-arm (`Main.LoadWorld` -> `WorldGen.Hooks.OnWorldLoad`,
    /// `Main.cs:6763-6765`): `SkyManager.Instance` keeps the one `AmbientSky`
    /// across loads (`Reset()` is empty, `AmbientSky.cs:1421-1423`), so
    /// `_frameCounter` survives a swap; only the `AmbienceServer` scheduler is
    /// reconstructed and its ctor pays a fresh `ResetSpawnTime()` draw
    /// (`Next(600, 7200)`, `AmbienceServer.cs:133`) on the carried `Main.rand`.
    pub(crate) fn rearmed_at_world_load(
        self,
        rng: &mut UnifiedRandom,
        tenth_anniversary: bool,
    ) -> Self {
        let mut fresh = Self::new_at_world_load(rng, tenth_anniversary);
        fresh.frame_counter = self.frame_counter;
        fresh
    }

    /// `AmbienceServer.ForceEntitySpawn` (`:139-142`).
    pub(crate) fn force_spawn(&mut self, ty: SkyEntityType, target_player: i32) {
        self.forced_spawns.push((ty, target_player));
    }

    /// `NetAmbienceModule.Deserialize` (`NetAmbienceModule.cs:34-37`): the
    /// receiving peer queues `AmbientSky.Spawn(Main.player[playerId], type,
    /// seed)` into `Main._mainThreadActions`; the frame drains it at the end
    /// of the world tick (`ConsumeAllMainThreadActions`, `Main.cs:17063-17065`,
    /// c0111), so the constructor reads the end-of-tick player/wind/time state.
    pub(crate) fn queue_spawn(&mut self, ty: SkyEntityType, seed: i32, player: u8) {
        self.pending_spawns.push((ty, seed, Some(player as u32)));
    }

    /// The `TR_AMBIENCE` test harness: queue a forced spawn whose entity
    /// attributes derive from the pinned seed.
    pub(crate) fn forced_spawn_for_tests(
        &mut self,
        ty: SkyEntityType,
        target_player: i32,
        seed: i32,
    ) {
        self.forced_spawns.push((ty, target_player));
        self.pinned_seed = Some(seed);
    }

    /// Test-only: block the regular scheduler (the next `update` steps
    /// entities only), so a test can drive the forced-spawn path in
    /// isolation — the relay stream assertions then see exactly that path's
    /// draws.
    #[cfg(test)]
    pub(crate) fn block_scheduler_for_tests(&mut self) {
        self.updates_until_next_attempt = i32::MAX;
    }

    /// The combined per-frame entry point (tests / direct callers): fixed-step
    /// 60 Hz like the original's update cadence (the rain accumulator
    /// precedent), so a variable display rate does not drift the frame
    /// counter. One tick runs the entity walk (`AmbientSky.Update`, `:1371-1400`)
    /// then the scheduler (`AmbienceServer.Update`, `:96-129`) and drains the
    /// tick's queued spawns. The scheduler's draws ride the bare `Main.rand`
    /// stand-in (`Main.cs:17214-17216` runs `AmbienceServer.Update` outside
    /// every `SwapRandom` block — `NamedRngs::global()`).
    pub(crate) fn update(&mut self, dt: f32, ctx: &AmbienceCtx, rng: &mut UnifiedRandom) {
        // The `AmbienceServer` ctor's `ResetSpawnTime()` (`AmbienceServer.cs:57-59`):
        // the port cannot draw from `new()` (no RNG there), so the owed
        // constructor draw is paid on the first update, before any entity or
        // scheduler work — keeping the global-stream draw and the 10-120 s
        // first-attempt wait (`Ambience::new()` test path only; production
        // constructs via [`Self::new_at_world_load`] at world load).
        // Only the exact `i32::MIN` sentinel means "owed": a negative countdown
        // from `-= day_rate` (`AmbienceServer.cs:99-103`) must fall through to
        // `update_scheduler`'s `ResetSpawnTime()` + attempt like C#.
        if self.updates_until_next_attempt == i32::MIN {
            self.reset_spawn_time(ctx, rng);
        }
        const STEP: f32 = 1.0 / 60.0;
        self.entity_accumulator += dt;
        self.scheduler_accumulator += dt;
        while self.entity_accumulator >= STEP || self.scheduler_accumulator >= STEP {
            if self.entity_accumulator >= STEP {
                self.entity_accumulator -= STEP;
                self.tick_entities(ctx);
            }
            if self.scheduler_accumulator >= STEP {
                self.scheduler_accumulator -= STEP;
                self.update_scheduler(ctx, rng);
                self.drain_pending_spawns(ctx);
            }
        }
    }

    /// c1863 + c0104: the pre-gate `SkyManager.Instance.Update` half
    /// (`Main.cs:17414`, `SkyManager.cs:24-46` → `AmbientSky.Update`
    /// `:1371-1400`). Runs for EVERY netMode and BEFORE `UpdateWindyDayState`
    /// (`Main.cs:17460`), so the entity walk reads the previous tick's
    /// storm/happy-windy flags; only `AmbienceServer.Update`
    /// (`Main.cs:17489`) is gated on `netMode != 1`.
    pub(crate) fn update_entities(&mut self, dt: f32, ctx: &AmbienceCtx) {
        const STEP: f32 = 1.0 / 60.0;
        self.entity_accumulator += dt;
        while self.entity_accumulator >= STEP {
            self.entity_accumulator -= STEP;
            self.tick_entities(ctx);
        }
    }

    /// c0104: the post-gate `AmbienceServer.Update` half (`Main.cs:17489`):
    /// steps the scheduler and queues the tick's spawns (`pending_spawns`);
    /// the frame drains them at the end of the world tick
    /// (`drain_pending_spawns`, the `ConsumeAllMainThreadActions` slot).
    pub(crate) fn update_scheduler_phase(
        &mut self,
        dt: f32,
        ctx: &AmbienceCtx,
        rng: &mut UnifiedRandom,
    ) {
        if self.updates_until_next_attempt == i32::MIN {
            self.reset_spawn_time(ctx, rng);
        }
        const STEP: f32 = 1.0 / 60.0;
        self.scheduler_accumulator += dt;
        while self.scheduler_accumulator >= STEP {
            self.scheduler_accumulator -= STEP;
            self.update_scheduler(ctx, rng);
        }
    }

    /// Whether the tick queued any `NetAmbienceModule` spawns waiting for the
    /// end-of-tick drain (c0111).
    pub(crate) fn has_pending_spawns(&self) -> bool {
        !self.pending_spawns.is_empty()
    }

    /// `Main._mainThreadActions` consume (`Main.cs:17040-17047`,
    /// `:17063-17065`): `NetAmbienceModule.Deserialize` queues
    /// `AmbientSky.Spawn(Main.player[playerId], type, seed)` and it runs AFTER
    /// `DoUpdate`, so the constructors read the end-of-tick player/wind/time
    /// state (c0111). The queued player id resolves its spawn anchor
    /// (`Main.player[playerId]` `Center`/`position.Y`). A slot missing from
    /// the snapshot is the C# inactive/never-synced `Main.player[playerId]`
    /// body at `position (0,0)` (`Center = width/2, height/2`) and keeps the
    /// packet's `whoAmI` — never the local player (A09-0224).
    pub(crate) fn drain_pending_spawns(&mut self, ctx: &AmbienceCtx) {
        if self.pending_spawns.is_empty() {
            return;
        }
        for (ty, seed, player_id) in std::mem::take(&mut self.pending_spawns) {
            let who = player_id.unwrap_or(ctx.player_id as u32) as u8;
            let anchor = player_id
                .and_then(|id| self.players.iter().find(|p| p.id == id).copied())
                .unwrap_or(AmbiencePlayer {
                    id: who as u32,
                    active: false,
                    center: Vec2::new(crate::player::WIDTH * 0.5, crate::player::HEIGHT * 0.5),
                    y: 0.0,
                    zone_desert: false,
                    zone_hallow: false,
                    zone_beach: false,
                    zone_corrupt: false,
                    zone_crimson: false,
                    zone_jungle: false,
                });
            let spawn_ctx = AmbienceCtx {
                player_center: anchor.center,
                player_y: anchor.y,
                player_id: who,
                ..*ctx
            };
            self.spawn_for(&spawn_ctx, ty, seed, who);
        }
    }

    /// `AmbientSky.Update` (`AmbientSky.cs:1371-1400`) ×`max(1, dayRate)`
    /// (`SkyManager.Update`, `SkyManager.cs:24-46`). The sky updates only
    /// while it sits in `SkyManager._activeSkies`: `Spawn` activates it
    /// (`:1533-1536`), the tick that empties `_entities` deactivates it
    /// (`:1394-1397`), and `SkyManager` removes it after that update — so
    /// `_frameCounter++` does not run for the remaining `dayRate` iterations
    /// nor for later ticks until the next `Spawn`.
    fn tick_entities(&mut self, ctx: &AmbienceCtx) {
        // `AmbientSky.cs:1378-1399`: `_frameCounter++` runs first, then a
        // conflicting `MoonLord`/`MonolithMoonLord` sky deactivates Ambience
        // (`:1383-1386`) WITHOUT skipping this call's entity walk — the
        // C# `foreach` over `_entities` runs regardless of `_isActive`, and
        // `SkyManager.Update` removes the sky from `_activeSkies` only after
        // the call (`SkyManager.cs:38-42`), so later `dayRate` iterations
        // and later ticks are frozen until a new `Spawn` activates it.
        for _ in 0..ctx.day_rate.max(1) {
            if !self.sky_active {
                break;
            }
            self.frame_counter += 1;
            // `AmbientSky.cs:1383`: `Main.netMode != 2 && ... && IsActive()`
            // — a netMode-2 host never deactivates here (A5-C0160).
            if ctx.ambience_conflict && self.net_mode != 2 {
                self.sky_active = false;
            }
            let frame_count = self.frame_counter;
            for entity in &mut self.entities {
                // The Lost Kite's storm frame rate (`:268-271`).
                if matches!(entity.kind, SkyKind::LostKite) && ctx.is_storming {
                    entity.framing_speed = 4;
                }
                // The kite flip tracks the wind BEFORE `base.Update`
                // (`:280`), while the slime balloon flip is set AFTER it
                // (`:757-758`). Both run before the abort check.
                if matches!(entity.kind, SkyKind::LostKite) {
                    entity.flip = !(ctx.wind > 0.0);
                }
                entity.update(frame_count, ctx);
                if matches!(entity.kind, SkyKind::SlimeBalloons) {
                    entity.flip = !(ctx.wind > 0.0);
                }
                if entity.aborts(ctx) {
                    entity.start_fading_out(frame_count);
                }
            }
            let before = self.entities.len();
            self.entities.retain(|e| e.is_active);
            // `AmbientSky.cs:1394`: `Main.netMode != 2 && _entities.Count == 0
            // && IsActive()` (A5-C0160). Only removing an inactive entity can
            // empty the list; an already-empty active sky has no removal
            // branch.
            if self.net_mode != 2 && before > 0 && self.entities.is_empty() {
                self.sky_active = false;
            }
        }
    }

    /// One 60 Hz tick: `AmbientSky.Update` ×`max(1, dayRate)` then
    /// `AmbienceServer.Update` and the spawn drain. The entities are walked
    /// FIRST, so a spawn created this tick gets its first update on the
    /// following tick, as in `Main.Update`.
    fn step_once(&mut self, ctx: &AmbienceCtx, rng: &mut UnifiedRandom) {
        self.tick_entities(ctx);
        self.update_scheduler(ctx, rng);
        self.drain_pending_spawns(ctx);
    }

    /// `AmbienceServer.Update` (`:96-129`). Draw census (re-read 2026-11-14):
    /// `Next(600,7200)` (`:133`), `Next(num)` for the visible-player pick
    /// (`:170-178`), `Next(5)` for the priority trick (`:117-123`, skipped
    /// when the secondary pool is empty), `Next(num)` for the pool pick
    /// (`:126`), and one bare `Next()` for the relay seed
    /// (`NetAmbienceModule.cs:13`) — each exactly one internal draw, in this
    /// order, on the bare `Main.rand` stand-in. The spawn is queued and
    /// constructed at the end of the tick (`drain_pending_spawns`), mirroring
    /// `NetAmbienceModule.Deserialize`'s `QueueMainThreadAction`
    /// (`NetAmbienceModule.cs:34-37`, `Main.cs:17063-17065`, c0111).
    fn update_scheduler(&mut self, ctx: &AmbienceCtx, rng: &mut UnifiedRandom) {
        self.spawn_forced_entities(ctx, rng);
        if self.updates_until_next_attempt > 0 {
            // `AmbienceServer.cs:99-103`: raw `Main.dayRate` — 0 under
            // Creative FreezeTime (`Main.cs:6498-6502`) freezes the spawn
            // countdown. The `max(1, dayRate)` clamp lives only in
            // `SkyManager.Update` (`SkyManager.cs:24-30`), i.e. the entity
            // loop above.
            self.updates_until_next_attempt -= ctx.day_rate;
            return;
        }
        self.reset_spawn_time(ctx, rng);
        let eligible: Vec<SkyEntityType> = PRIMARY_CONDITIONS
            .iter()
            .copied()
            .filter(|ty| self.primary_condition(*ty, ctx))
            .collect();
        if eligible.is_empty() {
            return;
        }
        // `FindPlayerThatCanSeeBackgroundAmbience` (`:170-178`): one
        // `Main.rand.Next(num)` over every active player that sees ambience
        // (the local player + `remote_players`, c0110); `num == 0` pays no
        // draw and spawns nothing.
        let Some(player) = self.find_player_that_can_see_ambience(ctx, rng) else {
            return;
        };
        // The priority trick (`:117-123`): the first pass only considers
        // types that have a secondary condition AND satisfy it (for the
        // chosen player); `num == 0` short-circuits the `Next(5)` draw. The
        // C# takes the broad pool when `Next(5) < 3`, so the secondary pool
        // wins on `Next(5) >= 3`.
        let secondary: Vec<SkyEntityType> = eligible
            .iter()
            .copied()
            .filter(|ty| {
                secondary_zone(*ty).is_some_and(|zone| self.secondary_holds(zone, &player))
                    && self.height_gate_at(*ty, ctx, player.y)
            })
            .collect();
        let pool = if !secondary.is_empty() && rng.next_max(5) >= 3 {
            secondary
        } else {
            eligible
                .iter()
                .copied()
                .filter(|ty| {
                    self.height_gate_at(*ty, ctx, player.y)
                        && secondary_zone(*ty).map_or(true, |zone| self.secondary_holds(zone, &player))
                })
                .collect()
        };
        if pool.is_empty() {
            return;
        }
        // `source2.ElementAt(Main.rand.Next(num))` — the C# enumerates a
        // `Dictionary`, whose order is implementation-defined; the port pins
        // the declaration order of `_spawnConditions` (documented).
        let ty = pool[rng.next_max(pool.len() as i32) as usize];
        // `SpawnForPlayer` → the `NetAmbienceModule` loopback
        // (`AmbienceServer.cs:199-202`): the seed is one `Main.rand.Next()`
        // draw (`NetAmbienceModule.cs:13`); the entity is constructed at the
        // end of the tick for the picked player.
        let seed = rng.next();
        self.pending_spawns.push((ty, seed, Some(player.id)));
    }

    /// `AmbienceServer.ResetSpawnTime` (`:131-138`): `Next(600, 7200)`, halved
    /// on tenth-anniversary worlds (W4-f39 Phase B compose — the port HAS the
    /// seed now; the draw itself is unchanged, only the post-divide).
    fn reset_spawn_time(&mut self, ctx: &AmbienceCtx, rng: &mut UnifiedRandom) {
        self.updates_until_next_attempt = rng.next_range(600, 7200);
        if ctx.world.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY) {
            self.updates_until_next_attempt /= 2;
        }
    }

    /// `SpawnForcedEntities` (`:144-168`): every queued request spawns or dies
    /// in the tick it was processed.
    fn spawn_forced_entities(&mut self, ctx: &AmbienceCtx, rng: &mut UnifiedRandom) {
        if self.forced_spawns.is_empty() {
            return;
        }
        // The C# walks the queue backwards (`:151`).
        for (ty, target) in std::mem::take(&mut self.forced_spawns).into_iter().rev() {
            // `:155-162`: `targetPlayer == -1` routes through
            // `FindPlayerThatCanSeeBackgroundAmbience`, which pays one
            // `Next(num)` draw when a visible player exists; an explicit
            // target resolves `Main.player[targetPlayer]` for its own height
            // gate and spawn anchor, with no draw (c0112).
            let player = if target == -1 {
                self.find_player_that_can_see_ambience(ctx, rng)
            } else {
                self.resolve_player(ctx, target)
            };
            // `:163`: `player != null && IsPlayerAtRightHeightForType(type, player)`.
            let Some(player) = player else {
                continue;
            };
            if self.height_gate_at(ty, ctx, player.y) {
                // The unpinned seed is `SerializeSkyEntitySpawn`'s bare
                // `Main.rand.Next()` (`NetAmbienceModule.cs:13`).
                let seed = self.pinned_seed.take().unwrap_or_else(|| rng.next());
                self.pending_spawns.push((ty, seed, Some(player.id)));
            }
        }
    }

    /// `FindPlayerThatCanSeeBackgroundAmbience` (`AmbienceServer.cs:171-179`):
    /// `Main.player` filtered to `active && IsPlayerInAPlaceWhereTheyCanSeeAmbience`,
    /// `num` of them, then one `Main.rand.Next(num)` pick (`ElementAt`).
    /// `None` is the C# `player == null` (`num == 0`, no draw paid).
    fn find_player_that_can_see_ambience(
        &self,
        ctx: &AmbienceCtx,
        rng: &mut UnifiedRandom,
    ) -> Option<AmbiencePlayer> {
        let visible: Vec<AmbiencePlayer> = self
            .player_candidates(ctx)
            .into_iter()
            .filter(|p| p.active && self.player_sees_ambience_y(ctx, p.y))
            .collect();
        if visible.is_empty() {
            return None;
        }
        let pick = rng.next_max(visible.len() as i32) as usize;
        Some(visible[pick])
    }

    /// The `Main.player[]` entries the scheduler reads: the refreshed
    /// `players` list (local + remote peers), or the local-only fallback built
    /// from the ctx when no list was supplied (tests / direct callers).
    fn player_candidates(&self, ctx: &AmbienceCtx) -> Vec<AmbiencePlayer> {
        if self.players.is_empty() {
            vec![AmbiencePlayer {
                id: ctx.player_id as u32,
                active: true,
                center: ctx.player_center,
                y: ctx.player_y,
                zone_desert: ctx.zone_desert,
                zone_hallow: ctx.zone_hallow,
                zone_beach: ctx.zone_beach,
                zone_corrupt: ctx.zone_corrupt,
                zone_crimson: ctx.zone_crimson,
                zone_jungle: ctx.zone_jungle,
            }]
        } else {
            self.players.clone()
        }
    }

    /// `Main.player[ambienceSpawnInfo.targetPlayer]` (`:161`): the named slot,
    /// `None` for the C# `player == null` arm (c0112).
    fn resolve_player(&self, ctx: &AmbienceCtx, target: i32) -> Option<AmbiencePlayer> {
        self.player_candidates(ctx)
            .into_iter()
            .find(|p| p.id == target as u32)
    }

    /// `_secondarySpawnConditionsPerPlayer[type](player)` (`:77-84`, `:117`,
    /// `:121`): the chosen player's own `Zone*` flags — the local slot's come
    /// from the scene metrics, a remote peer's from its `36 SyncPlayerZone`
    /// state (`PlayerNet.zone`, a09-0037/a09-0038).
    fn secondary_holds(&self, zone: fn(&AmbiencePlayer) -> bool, player: &AmbiencePlayer) -> bool {
        zone(player)
    }

    /// `IsPlayerInAPlaceWhereTheyCanSeeAmbience` (`:181-188`): the sky band or
    /// the hell band, at `plr.position.Y`.
    fn player_sees_ambience_y(&self, ctx: &AmbienceCtx, y: f32) -> bool {
        let sky = y <= ctx.world.world_surface as f32 * 16.0 + 1600.0;
        let hell = y >= (ctx.world.height - 200 - 100) as f32 * 16.0;
        sky || hell
    }

    /// `IsPlayerAtRightHeightForType` (`:87-94`): Hellbats need the hell band,
    /// everything else the sky band, at the chosen player's `position.Y`.
    fn height_gate_at(&self, ty: SkyEntityType, ctx: &AmbienceCtx, y: f32) -> bool {
        if ty == Hellbats {
            y >= (ctx.world.height - 200 - 100) as f32 * 16.0
        } else {
            y <= ctx.world.world_surface as f32 * 16.0 + 1600.0
        }
    }

    /// `_spawnConditions` (`:60-76`).
    fn primary_condition(&self, ty: SkyEntityType, ctx: &AmbienceCtx) -> bool {
        let (rain, day, eclipse) = (ctx.is_raining, ctx.day_time, ctx.eclipse);
        let sunny = !rain && day && !eclipse;
        let sunset = day && ctx.world.time > 40500.0;
        let calm_night = !rain && !day && !ctx.blood_moon && !ctx.pumpkin_moon && !ctx.snow_moon;
        match ty {
            BirdsV | Vulture | Seagulls | Pegasus => sunny,
            Wyvern => sunny && ctx.hard_mode,
            Airship | SlimeBalloons => sunny && ctx.happy_windy_day,
            AirBalloon => sunny && !ctx.happy_windy_day,
            Eyeball => !day,
            Butterflies => {
                sunny
                    && !ctx.happy_windy_day
                    && !ctx.too_windy_for_butterflies
                    && ctx.butterfly_chance < 6
            }
            LostKite => day && !eclipse && ctx.happy_windy_day,
            Bats => (sunset && sunny) || calm_night,
            PixiePosse => sunny || calm_night,
            Gastropods => calm_night,
            EaterOfSouls | Crimera => sunny || calm_night,
            Hellbats => true,
            // `SkyEntityType.Meteor` has no entry in `_spawnConditions`
            // (`AmbienceServer.cs:60-76`) — the meteor sky is only reachable
            // through `ForceEntitySpawn` during a landing (`Main.cs:65481`).
            // `BoneSerpent` has no condition either (and no `Spawn` case).
            Meteor | BoneSerpent => false,
        }
    }

    /// `AmbientSky.Spawn` (`:1425-1537`, switch `:1446-1532`): the factory
    /// switch. Each
    /// constructor's RNG draw order is normative — keep it in sync with the
    /// C# lines cited per arm.
    pub(crate) fn spawn(&mut self, ctx: &AmbienceCtx, ty: SkyEntityType, seed: i32) {
        self.spawn_for(ctx, ty, seed, ctx.player_id);
    }

    /// [`Self::spawn`] for `AmbienceServer.SpawnForPlayer(player, type)`
    /// (`AmbienceServer.cs:200-203`): `player` is the `whoAmI` the
    /// `NetAmbienceModule` packet is anchored to (`NetAmbienceModule.cs:13`).
    /// The scheduler's `FindPlayerThatCanSeeBackgroundAmbience` pick is the
    /// context player (`ctx.player_id`, the local slot); an explicit forced
    /// spawn target overrides it.
    fn spawn_for(
        &mut self,
        ctx: &AmbienceCtx,
        ty: SkyEntityType,
        seed: i32,
        player: u8,
    ) {
        // `NetAmbienceModule.Deserialize` (`:27-37`): a Remix world ignores
        // the packet before `AmbientSky.Spawn`. The scheduler already consumed
        // the seed, so only the entity is dropped.
        if ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
            return;
        }
        // The relayed seed: the host stamps every entity it creates and the
        // net tick broadcasts the unsent ones.
        self.spawn_seed = seed;
        let first = self.entities.len();
        let mut random = FastRandom::new(seed as u64);
        match ty {
            AirBalloon => self.entities.push(spawn_air_balloon(&mut random, ctx)),
            Airship => self.entities.push(spawn_airship(&mut random, ctx)),
            BirdsV => self.entities.push(spawn_birds_pack(&mut random, ctx)),
            Eyeball => self
                .entities
                .push(spawn_eoc(&mut random, ctx, EocVariant::Eyeball)),
            Meteor => self.entities.push(spawn_meteor(&mut random, ctx)),
            Wyvern => self.entities.push(spawn_wyvern(&mut random, ctx)),
            Bats => append_group(&mut self.entities, &mut random, ctx, GroupKind::Bats),
            Butterflies => self.entities.push(spawn_butterflies(&mut random, ctx)),
            LostKite => self.entities.push(spawn_lost_kite(&mut random, ctx)),
            Vulture => self.entities.push(spawn_vulture(&mut random, ctx)),
            PixiePosse => self.entities.push(spawn_pixie_posse(&mut random, ctx)),
            Seagulls => append_group(&mut self.entities, &mut random, ctx, GroupKind::Seagulls),
            SlimeBalloons => append_group(
                &mut self.entities,
                &mut random,
                ctx,
                GroupKind::SlimeBalloons,
            ),
            Gastropods => append_group(&mut self.entities, &mut random, ctx, GroupKind::Gastropods),
            Pegasus => self.entities.push(spawn_pegasus(&mut random, ctx)),
            EaterOfSouls => self
                .entities
                .push(spawn_eoc(&mut random, ctx, EocVariant::Eos)),
            Crimera => self
                .entities
                .push(spawn_eoc(&mut random, ctx, EocVariant::Crimera)),
            Hellbats => append_group(&mut self.entities, &mut random, ctx, GroupKind::HellBats),
            // No `Spawn` case (`:1425-1537`): create nothing, then fall
            // through to the activation tail (`:1533-1536`).
            BoneSerpent => {}
        }
        // `AmbienceServer.SpawnForPlayer` -> `BroadcastOrLoopback`
        // (`AmbienceServer.cs:199-202`) sends ONE `NetAmbienceModule` per
        // `Spawn` call, and the payload's int is the very seed the C#
        // constructor stream used (`NetAmbienceModule.cs:13-18`): the client
        // rebuilds the whole entity/group from `AmbientSky.Spawn(player, type,
        // seed)` (`:34-37`). Stamp that seed on every entity this call created
        // and leave only the first relayable, so `take_unsent_ambience` yields
        // one `(type, seed)` per spawn - not one packet (and one fresh group)
        // per entity, all with seed 0.
        for (i, e) in self.entities[first..].iter_mut().enumerate() {
            e.net_seed = seed;
            e.net_player = player;
            e.net_sent = i != 0;
        }
        // `AmbientSky._entities` is a `SlotVector<SkyEntity>(500)` (`:1348`);
        // `SlotVector.Add` drops the NEW entity once the 500 slots are taken
        // (the ctors' RNG draws above still happen, as in the C#).
        self.entities.truncate(500);
        // `AmbientSky.Spawn`'s tail (`:1533-1536`): `SkyManager.Instance.Activate("Ambience")`
        // sets `_isActive`, so the next `SkyManager.Update` walks the sky and
        // advances `_frameCounter` (`AmbientSky.cs:1371-1382`) — only while no
        // conflicting `MoonLord`/`MonolithMoonLord` sky is active (A09-0039).
        // `AmbientSky.cs:1533`: `Main.netMode != 2 &&
        // !AnActiveSkyConflictsWithAmbience() && !IsActive()` (A5-C0160): a
        // host never activates the sky, so `SkyManager.Update`/Draw skip it.
        if self.net_mode != 2 && !ctx.ambience_conflict {
            self.sky_active = true;
        }
    }
}

/// The `SkyEntityType` C# name parser for the `TR_AMBIENCE` pin.
pub(crate) fn parse_sky_entity_type(name: &str) -> Option<SkyEntityType> {
    Some(match name {
        "BirdsV" => BirdsV,
        "Wyvern" => Wyvern,
        "Airship" => Airship,
        "AirBalloon" => AirBalloon,
        "Eyeball" => Eyeball,
        "Meteor" => Meteor,
        "BoneSerpent" => BoneSerpent,
        "Bats" => Bats,
        "Butterflies" => Butterflies,
        "LostKite" => LostKite,
        "Vulture" => Vulture,
        "PixiePosse" => PixiePosse,
        "Seagulls" => Seagulls,
        "SlimeBalloons" => SlimeBalloons,
        "Gastropods" => Gastropods,
        "Pegasus" => Pegasus,
        "EaterOfSouls" => EaterOfSouls,
        "Crimera" => Crimera,
        "Hellbats" => Hellbats,
        _ => return None,
    })
}

/// The `_secondarySpawnConditionsPerPlayer` table (`:77-84`) as zone lookups
/// on the chosen player's own entry (a09-0037).
fn secondary_zone(ty: SkyEntityType) -> Option<fn(&AmbiencePlayer) -> bool> {
    match ty {
        Vulture => Some(|p: &AmbiencePlayer| p.zone_desert),
        PixiePosse | Gastropods | Pegasus => Some(|p: &AmbiencePlayer| p.zone_hallow),
        Seagulls => Some(|p: &AmbiencePlayer| p.zone_beach),
        EaterOfSouls => Some(|p: &AmbiencePlayer| p.zone_corrupt),
        Crimera => Some(|p: &AmbiencePlayer| p.zone_crimson),
        Bats => Some(|p: &AmbiencePlayer| p.zone_jungle),
        _ => None,
    }
}

/// The `_spawnConditions` table in declaration order (`:60-76`) — the pool the
/// scheduler picks from (the C# enumerates a `Dictionary`; the port pins this
/// order).
const PRIMARY_CONDITIONS: [SkyEntityType; 17] = [
    BirdsV,
    Wyvern,
    Airship,
    AirBalloon,
    Eyeball,
    Butterflies,
    LostKite,
    Vulture,
    Bats,
    PixiePosse,
    Seagulls,
    SlimeBalloons,
    Gastropods,
    Pegasus,
    EaterOfSouls,
    Crimera,
    Hellbats,
];

enum GroupKind {
    Bats,
    Seagulls,
    SlimeBalloons,
    Gastropods,
    HellBats,
}

/// `SetPositionInWorldBasedOnScreenSpace` (`AmbientSky.cs:45-49`): the anchor
/// is `Main.Camera.Center`, not the player centre.
fn set_position_in_world(position: Vec2, depth: f32, camera_center: Vec2) -> Vec2 {
    camera_center + (position - camera_center) * (depth / 3.0)
}

/// The side/flip rule every screen-space entity shares (`:184`, `:228`, …):
/// `Effects = wind <= 0 ? FlipHorizontally : None` — the flipped variant
/// spawns at the camera's right edge and flies left.
fn wind_flip(wind: f32) -> bool {
    !(wind > 0.0)
}

/// `Math.Sign(v)`: zero stays zero, unlike `f32::signum` which maps ±0.0 to
/// ±1.0. Used by the EOC chase (`AmbientSky.cs:1284-1285`) and the shared
/// magnet integration (`:519`, `:624`, `:730`, `:832`, `:942`).
fn csharp_sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn base_fading(fade_in: f32, fade_out: f32, brightness: f32, framing_speed: i32) -> SkyEntity {
    SkyEntity {
        kind: SkyKind::Butterflies, // overwritten by the caller
        frames: 1,
        variant: 0,
        position: Vec2::ZERO,
        velocity: Vec2::ZERO,
        depth: 0.0,
        flip: false,
        rotation: 0.0,
        frame: 0,
        framing_speed,
        frame_offset: 0,
        life_time: 0,
        spawned_at: -1,
        opacity: 0.0,
        brightness_lerper: brightness,
        final_opacity_multiplier: 1.0,
        fade_in,
        fade_out,
        is_active: true,
        state: EntityState::Plain,
        net_seed: 0,
        net_player: 0,
        net_sent: false,
    }
}

/// A09-0314 test hook: one fresh relayable entity (`net_sent == false`) for
/// the ambience spawn relay assertions in `netglue.rs`.
#[cfg(test)]
pub(crate) fn test_entity(kind: SkyKind) -> SkyEntity {
    let mut e = base_fading(60.0, 60.0, 1.0, 0);
    e.kind = kind;
    e
}

/// The shared screen-space spawn prologue for the single-flier family
/// (`:184-196` and its siblings): the flip picks the edge, then Y, depth and
/// the screen-space mapping draw in order. The lifetime draw is left to the
/// caller — the sheet draws sit between the depth and lifetime draws in the
/// C# ctors, and the order is normative.
fn spawn_flier_prologue(
    random: &mut FastRandom,
    ctx: &AmbienceCtx,
    kind: SkyKind,
    frames: u32,
    // The C# `+ band` term (`:201`, `:246`, ...).
    y_band: f32,
    // The C# multiplier's subtrahend: `worldSurface*16 - band_span`. The
    // butterflies/pixie family subtracts the band itself (4000); the other
    // six fliers subtract `1600 + 2400` (`:246`, `:304`, `:353`, `:459`,
    // `:1041`, `:1097`).
    band_span: f32,
    fade_in: f32,
    fade_out: f32,
    framing_speed: i32,
    depth_scale: f32,
) -> SkyEntity {
    let cam = virtual_camera_position(ctx.player_center);
    let mut e = base_fading(fade_in, fade_out, 0.2, framing_speed);
    e.kind = kind;
    e.frames = frames;
    e.flip = wind_flip(ctx.wind);
    const EDGE_MARGIN: f32 = 100.0;
    if e.flip {
        e.position.x = cam.x + VIRTUAL_CAMERA_SIZE.x + EDGE_MARGIN;
    } else {
        e.position.x = cam.x - EDGE_MARGIN;
    }
    // `Position.Y = NextFloat() * (worldSurface*16 - band_span) + y_band`.
    let surface_px = ctx.world.world_surface as f32 * 16.0;
    e.position.y = random.next_float() * (surface_px - band_span) + y_band;
    e.depth = random.next_float() * 3.0 + depth_scale;
    e.position = set_position_in_world(e.position, e.depth, ctx.camera_center);
    e
}

/// `ButterfliesSkyEntity` (`:186-229`): sheet draw between depth and lifetime.
fn spawn_butterflies(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::Butterflies,
        19,
        4000.0,
        4000.0,
        0.15,
        0.85,
        5,
        3.0,
    );
    // `num2 = Next(2) + 1`: sheet 1 has 17 rows, sheet 2 has 19.
    let sheet = random.next(2) + 1;
    e.variant = sheet as u8;
    if sheet == 1 {
        e.frames = 17;
    }
    e.life_time = random.next_range(60, 121) * 60;
    e
}

/// `LostKiteSkyEntity` (`:231-287`): lifetime, then a random start frame.
fn spawn_lost_kite(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::LostKite,
        42,
        2400.0,
        4000.0,
        0.15,
        0.85,
        6,
        3.0,
    );
    e.life_time = random.next_range(60, 121) * 60;
    let start = random.next(e.frames as i32);
    for _ in 0..start {
        e.next_frame();
    }
    e
}

/// `PegasusSkyEntity` (`:281-327`).
fn spawn_pegasus(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::Pegasus,
        11,
        2400.0,
        4000.0,
        0.15,
        0.85,
        5,
        3.0,
    );
    e.life_time = random.next_range(60, 121) * 60;
    e
}

/// `VultureSkyEntity` (`:329-376`).
fn spawn_vulture(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::Vulture,
        10,
        2400.0,
        4000.0,
        0.15,
        0.85,
        5,
        3.0,
    );
    e.life_time = random.next_range(60, 121) * 60;
    e
}

/// `PixiePosseSkyEntity` (`:378-430`): the depth base is 2, brightness 0.6 and
/// the sheet variant is the daytime at spawn.
fn spawn_pixie_posse(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::PixiePosse,
        25,
        4000.0,
        4000.0,
        0.15,
        0.85,
        5,
        2.0,
    );
    e.variant = if ctx.day_time { 1 } else { 2 };
    e.brightness_lerper = 0.6;
    e.life_time = random.next_range(60, 121) * 60;
    e
}

/// `BirdsPackSkyEntity` (`:432-473`).
fn spawn_birds_pack(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::BirdsPack,
        4,
        2400.0,
        4000.0,
        0.15,
        0.85,
        5,
        3.0,
    );
    e.life_time = random.next_range(60, 121) * 60;
    e
}

/// `WyvernSkyEntity` (`:1003-1035`): a shorter lifetime.
fn spawn_wyvern(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = spawn_flier_prologue(
        random,
        ctx,
        SkyKind::Wyvern,
        5,
        2400.0,
        4000.0,
        0.15,
        0.85,
        4,
        3.0,
    );
    e.life_time = random.next_range(40, 71) * 60;
    e
}

/// `AirshipSkyEntity` (`:1082-1124`): the flip is a coin, not the wind; the
/// fade window is 0.05/0.95 and the lifetime is shorter. The raw screen-space
/// pair is mapped once (`:1099`), so it does not go through
/// `spawn_flier_prologue` (whose Y is mapped before the edge X is known).
fn spawn_airship(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    // `:1087`: the flip coin is the ctor's FIRST draw
    // (`Effects = random.Next(2) != 0`), before the edge X (`:1089-1096`),
    // Y (`:1097`) and Depth (`:1098`).
    let mut e = base_fading(0.05, 0.95, 0.2, 4);
    e.kind = SkyKind::Airship;
    e.frames = 4;
    e.flip = random.next(2) != 0;
    let cam = virtual_camera_position(ctx.player_center);
    e.position.x = if e.flip {
        cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
    } else {
        cam.x - 100.0
    };
    // `Position.Y = NextFloat() * (worldSurface*16 - 1600 - 2400) + 2400`.
    let surface_px = ctx.world.world_surface as f32 * 16.0;
    e.position.y = random.next_float() * (surface_px - 4000.0) + 2400.0;
    e.depth = random.next_float() * 3.0 + 3.0;
    e.position = set_position_in_world(e.position, e.depth, ctx.camera_center);
    e.life_time = random.next_range(40, 71) * 60;
    e
}

/// `AirBalloonSkyEntity` (`:1126-1176`): raw world coordinates (no screen
/// mapping), a tile-anchored X, sheet + row draws before the lifetime and no
/// frame animation.
fn spawn_air_balloon(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = base_fading(0.05, 0.95, 0.2, i32::MAX);
    e.kind = SkyKind::AirBalloon;
    e.frames = 5;
    e.flip = random.next(2) != 0;
    // `player.Center.ToTileCoordinates().X` (`Utils.cs`: `(int)v >> 4`).
    let tile_x = (ctx.player_center.x as i32) >> 4;
    e.position.x = (tile_x as f32 + 100.0 * (random.next_float() * 2.0 - 1.0)) * 16.0;
    e.position.y = ctx.world.world_surface as f32 * 16.0 - random.next_range(50, 81) as f32 * 16.0;
    e.depth = random.next_float() * 3.0 + 3.0;
    // `AirBalloons_Large` when `Next(2) == 0`, else `AirBalloons_Small`
    // (`:1113`); then the random current row (`:1115`).
    e.variant = if random.next(2) == 0 { 0 } else { 1 };
    e.frame = random.next(5) as u32;
    e.life_time = random.next_range(20, 51) * 60;
    e
}

/// `EOCSkyEntity` (`:1226-1314`) — also the base of `Crimera`/`EOS`.
fn spawn_eoc(random: &mut FastRandom, ctx: &AmbienceCtx, variant: EocVariant) -> SkyEntity {
    let mut e = base_fading(0.1, 0.9, 0.2, 5);
    e.kind = SkyKind::Eoc(variant);
    e.frames = match variant {
        EocVariant::Eyeball | EocVariant::Crimera => 3,
        EocVariant::Eos => 4,
    };
    e.depth = random.next_float() * 3.0 + 4.5;
    e.state = if random.next(4) != 0 {
        // `BeginZigZag` (`:1235-1251`): the direction draw is the argument,
        // then the lifetime and the waviness.
        let direction = if random.next(2) == 1 { 1 } else { -1 };
        e.life_time = random.next_range(18, 31) * 60;
        let waviness = random.next_float() + 1.0;
        let cam = virtual_camera_position(ctx.player_center);
        e.position.y = cam.y;
        e.position.x = if direction == 1 {
            cam.x - 100.0
        } else {
            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
        };
        EntityState::Eoc {
            state: 1,
            direction,
            waviness,
        }
    } else {
        // `BeginChasingPlayer` (`:1253-1258`).
        e.life_time = random.next_range(18, 31) * 60;
        let cam = virtual_camera_position(ctx.player_center);
        e.position =
            cam + VIRTUAL_CAMERA_SIZE * Vec2::new(random.next_float(), random.next_float());
        EntityState::Eoc {
            state: 2,
            direction: 0,
            waviness: 0.0,
        }
    };
    e.position = set_position_in_world(e.position, e.depth, ctx.camera_center);
    e
}

/// `MeteorSkyEntity` (`:1316-1342`): crosses the surface column in 1200 ticks,
/// spawned mid-trajectory around the player.
fn spawn_meteor(random: &mut FastRandom, ctx: &AmbienceCtx) -> SkyEntity {
    let mut e = base_fading(0.05, 0.95, 0.5, 5);
    e.kind = SkyKind::Meteor;
    e.frames = 4;
    e.flip = random.next(2) != 0;
    e.depth = random.next_float() * 3.0 + 3.0;
    // `angle = PI/4 + NextFloat() * PI/2`; `num = (worldSurface*16) / dir.y`
    // and the velocity is `dir * (num / 1200)` (`:1300-1303`) — the vertical
    // leg always covers the surface column in 1200 ticks.
    // `ToRotationVector2` (`Utils.cs`): `(float)Math.Cos(f)`, `(float)Math.Sin(f)`
    // — f64 trig rounded to f32 (A09-0223).
    let angle = std::f32::consts::FRAC_PI_4 + random.next_float() * std::f32::consts::FRAC_PI_2;
    let surface_px = ctx.world.world_surface as f32 * 16.0;
    let (sin_a, cos_a) = (angle as f64).sin_cos();
    let dir = Vec2::new(cos_a as f32, sin_a as f32);
    e.velocity = dir * (surface_px / dir.y / 1200.0);
    const RANGE: i32 = 100;
    e.position = ctx.player_center
        + Vec2::new(
            random.next_range(-RANGE, RANGE + 1) as f32,
            random.next_range(-RANGE, RANGE + 1) as f32,
        )
        - e.velocity * 1200.0 * 0.5;
    e.life_time = 1200;
    e.rotation = e.velocity.to_angle() + std::f32::consts::FRAC_PI_2;
    e
}

/// The five group spawners: `CreateGroup` draws the shared parameters, then
/// constructs each member whose own ctor draws (and then overrides) its
/// attributes — the discarded draws are part of the stream.
fn append_group(
    entities: &mut Vec<SkyEntity>,
    random: &mut FastRandom,
    ctx: &AmbienceCtx,
    which: GroupKind,
) {
    let cam = virtual_camera_position(ctx.player_center);
    let surface_px = ctx.world.world_surface as f32 * 16.0;
    let underworld_px = (ctx.world.height - 200) as f32 * 16.0;
    match which {
        GroupKind::Seagulls => {
            // `SeagullsGroupSkyEntity.CreateGroup` (`:564-598`).
            let count = random.next_range(5, 9);
            let flip = wind_flip(ctx.wind);
            let base_y = random.next_float() * (surface_px - 1600.0 - 2400.0) + 2400.0;
            let depth_base = random.next_float() * 2.0 + 1.0;
            let life_base = random.next_range(30, 61) * 60;
            let accel_base = Vec2::new(
                random.next_float() * 0.5 + 0.5,
                random.next_float() * 0.5 + 0.5,
            );
            let target = Vec2::new(
                random.next_float() * 2.0 - 1.0,
                random.next_float() * 2.0 - 1.0,
            ) * 100.0;
            for _ in 0..count {
                // The member ctor (`:498-528`) draws Y/depth/lifetime/offset/
                // start frame before the group overrides them.
                let mut member = base_fading(0.1, 0.9, 0.2, 4);
                member.kind = SkyKind::Seagulls;
                member.frames = 9;
                member.flip = flip;
                let _ = random.next_float() * (surface_px - 1600.0 - 2400.0) + 2400.0; // ctor Y
                let _ = random.next_float() * 3.0 + 3.0; // ctor depth
                let _ = random.next_range(60, 121) * 60; // ctor lifetime
                member.frame_offset = random.next(9);
                member.frame = random.next(9) as u32;
                member.depth = depth_base + random.next_float() * 0.5;
                member.position =
                    Vec2::new(
                        if flip {
                            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
                        } else {
                            cam.x - 100.0
                        },
                        base_y,
                    ) + Vec2::new(random.next_float() * 20.0 - 10.0, random.next_float() * 3.0)
                        * 50.0;
                member.life_time = life_base + random.next(301);
                let accel = accel_base * (random.next_float() * 0.3 + 0.85) * 0.05;
                member.position =
                    set_position_in_world(member.position, member.depth, ctx.camera_center);
                member.state = EntityState::Magnet {
                    accel,
                    target,
                    pos_vs_magnet: Vec2::ZERO,
                    vel_vs_magnet: Vec2::ZERO,
                };
                entities.push(member);
            }
        }
        GroupKind::Gastropods => {
            // `GastropodGroupSkyEntity.CreateGroup` (`:672-706`).
            let count = random.next_range(3, 8);
            let flip = wind_flip(ctx.wind);
            let base_y = random.next_float() * (surface_px - 1600.0 - 3200.0) + 3200.0;
            let depth_base = random.next_float() * 3.0 + 2.0;
            let life_base = random.next_range(30, 61) * 60;
            let accel_base = Vec2::new(
                random.next_float() * 0.1 + 0.1,
                random.next_float() * 0.3 + 0.3,
            );
            let target = Vec2::new(
                random.next_float() * 2.0 - 1.0,
                random.next_float() * 2.0 - 1.0,
            ) * 120.0;
            for _ in 0..count {
                // The member ctor (`:611-635`) draws Y/depth/lifetime (no
                // frames — `FramingSpeed` is `int.MaxValue`).
                let mut member = base_fading(0.1, 0.9, 0.75, i32::MAX);
                member.kind = SkyKind::Gastropod;
                member.frames = 1;
                member.flip = flip;
                let _ = random.next_float() * (surface_px - 1600.0 - 3200.0) + 3200.0; // ctor Y
                let _ = random.next_float() * 3.0 + 2.0; // ctor depth
                let _ = random.next_range(60, 121) * 60; // ctor lifetime
                member.depth = depth_base + random.next_float() * 0.5;
                member.position =
                    Vec2::new(
                        if flip {
                            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
                        } else {
                            cam.x - 100.0
                        },
                        base_y,
                    ) + Vec2::new(random.next_float() * 20.0 - 10.0, random.next_float() * 3.0)
                        * 60.0;
                member.life_time = life_base + random.next(301);
                let accel = accel_base * (random.next_float() * 0.5) * 0.05;
                member.position =
                    set_position_in_world(member.position, member.depth, ctx.camera_center);
                member.state = EntityState::Magnet {
                    accel,
                    target,
                    pos_vs_magnet: Vec2::ZERO,
                    vel_vs_magnet: Vec2::ZERO,
                };
                entities.push(member);
            }
        }
        GroupKind::SlimeBalloons => {
            // `SlimeBalloonGroupSkyEntity.CreateGroup` (`:771-805`).
            let count = random.next_range(5, 10);
            let flip = wind_flip(ctx.wind);
            let base_y = random.next_float() * (surface_px - 1600.0 - 2400.0) + 2400.0;
            let depth_base = random.next_float() * 3.0 + 3.0;
            let life_base = random.next_range(80, 121) * 60;
            let accel_base = Vec2::new(
                random.next_float() * 0.1 + 0.1,
                random.next_float() * 0.1 + 0.1,
            );
            let target = Vec2::new(
                random.next_float() * 2.0 - 1.0,
                random.next_float() * 2.0 - 1.0,
            ) * 150.0;
            for _ in 0..count {
                // The member ctor (`:718-743`) draws Y/depth/row/lifetime.
                let mut member = base_fading(0.025, 0.975, 0.2, i32::MAX);
                member.kind = SkyKind::SlimeBalloons;
                member.frames = 7;
                member.flip = flip;
                let _ = random.next_float() * (surface_px - 1600.0 - 4000.0) + 4000.0; // ctor Y
                let _ = random.next_float() * 3.0 + 3.0; // ctor depth
                member.frame = random.next(7) as u32; // ctor current row
                let _ = random.next_range(60, 121) * 60; // ctor lifetime
                member.depth = depth_base + random.next_float() * 0.5;
                member.position =
                    Vec2::new(
                        if flip {
                            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
                        } else {
                            cam.x - 100.0
                        },
                        base_y,
                    ) + Vec2::new(random.next_float() * 20.0 - 10.0, random.next_float() * 3.0)
                        * 80.0;
                member.life_time = life_base + random.next(301);
                let accel = accel_base * (random.next_float() * 0.2) * 0.05;
                member.position =
                    set_position_in_world(member.position, member.depth, ctx.camera_center);
                member.state = EntityState::Magnet {
                    accel,
                    target,
                    pos_vs_magnet: Vec2::ZERO,
                    vel_vs_magnet: Vec2::ZERO,
                };
                entities.push(member);
            }
        }
        GroupKind::HellBats | GroupKind::Bats => {
            let hell = matches!(which, GroupKind::HellBats);
            // `HellBatsGoupSkyEntity.CreateGroup` (`:874-907`) /
            // `BatsGroupSkyEntity.CreateGroup` (`:990-1023`).
            let count = random.next_range(20, 40);
            let flip = wind_flip(ctx.wind);
            let base_y = if hell {
                random.next_float() * 800.0 + underworld_px
            } else {
                random.next_float() * (surface_px - 1600.0 - 2400.0) + 2400.0
            };
            let depth_base = if hell {
                random.next_float() * 5.0 + 3.0
            } else {
                random.next_float() * 3.0 + 3.0
            };
            let life_base = random.next_range(30, 61) * 60;
            let accel_base = Vec2::new(
                random.next_float() * 0.5 + 0.5,
                random.next_float() * 0.5 + 0.5,
            );
            let target = Vec2::new(
                random.next_float() * 2.0 - 1.0,
                random.next_float() * 2.0 - 1.0,
            ) * 100.0;
            for _ in 0..count {
                // The member ctors (`:817-847` hell / `:929-959` bats) draw
                // Y/depth/sheet/lifetime/offset/start frame in that order.
                let mut member = base_fading(0.1, 0.9, 0.2, 4);
                member.kind = if hell {
                    SkyKind::HellBat
                } else {
                    SkyKind::Bats
                };
                member.frames = 10;
                member.flip = flip;
                let _ = if hell {
                    random.next_float() * 400.0 + underworld_px // ctor Y
                } else {
                    random.next_float() * (surface_px - 1600.0 - 2400.0) + 2400.0
                };
                let _ = if hell {
                    random.next_float() * 5.0 + 3.0 // ctor depth
                } else {
                    random.next_float() * 3.0 + 3.0
                };
                // `HellBat{Next(1,3)}` (`:833`) / `Bat{Next(1,4)}` (`:945`).
                member.variant = random.next_range(1, if hell { 3 } else { 4 }) as u8;
                let _ = random.next_range(60, 121) * 60; // ctor lifetime
                member.frame_offset = random.next(10);
                member.frame = random.next(10) as u32;
                member.depth = depth_base + random.next_float() * 0.5;
                member.position =
                    Vec2::new(
                        if flip {
                            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
                        } else {
                            cam.x - 100.0
                        },
                        base_y,
                    ) + Vec2::new(random.next_float() * 20.0 - 10.0, random.next_float() * 3.0)
                        * 50.0;
                member.life_time = life_base + random.next(301);
                let accel = accel_base * (random.next_float() * 0.3 + 0.85) * 0.05;
                member.position =
                    set_position_in_world(member.position, member.depth, ctx.camera_center);
                member.state = EntityState::Magnet {
                    accel,
                    target,
                    pos_vs_magnet: Vec2::ZERO,
                    vel_vs_magnet: Vec2::ZERO,
                };
                entities.push(member);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small world: `world_surface = 300` rows (4800 px), underworld at row
    /// 1000 (16000 px).
    fn test_world() -> tr_core::World {
        tr_core::World::new("ambience".into(), 4200, 1200)
    }

    fn ctx<'a>(world: &'a tr_core::World, day: bool, player_y: f32) -> AmbienceCtx<'a> {
        AmbienceCtx {
            world,
            day_time: day,
            eclipse: false,
            blood_moon: false,
            pumpkin_moon: false,
            snow_moon: false,
            hard_mode: false,
            is_raining: false,
            is_storming: false,
            happy_windy_day: false,
            too_windy_for_butterflies: false,
            butterfly_chance: 0,
            wind: 0.0,
            zone_desert: false,
            zone_hallow: false,
            zone_beach: false,
            zone_corrupt: false,
            zone_crimson: false,
            zone_jungle: false,
            player_center: Vec2::new(1000.0 * 16.0, player_y),
            // Deliberately offset from the player centre (a camera clamp /
            // gfxOffY delta) so the tests pin the `Main.Camera.Center` anchor.
            camera_center: Vec2::new(1000.0 * 16.0 + 7.0, player_y - 21.0),
            player_y,
            day_rate: 1,
            player_id: 0,
            ambience_conflict: false,
        }
    }

    const SURFACE_Y: f32 = 4800.0; // world_surface 300 * 16
    const HELL_Y: f32 = (1000.0 - 100.0) * 16.0;

    // --- Per-entity ctor characterization: the RNG draw order is normative ---

    #[test]
    fn butterflies_ctor_replays_the_csharp_draw_order() {
        // `AmbientSky.cs:188-213`: Y, depth, sheet, lifetime — in that order.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let seed = 42u64;
        let e = spawn_butterflies(&mut FastRandom::new(seed), &ctx);
        let mut reference = FastRandom::new(seed);

        let y = reference.next_float() * (4800.0 - 4000.0) + 4000.0;
        let depth = reference.next_float() * 3.0 + 3.0;
        let sheet = reference.next(2) + 1;
        let life = reference.next_range(60, 121) * 60;
        assert_eq!(e.depth, depth);
        assert_eq!(e.variant, sheet as u8);
        assert_eq!(e.frames, if sheet == 1 { 17 } else { 19 });
        assert_eq!(e.life_time, life);
        // `SetPositionInWorldBasedOnScreenSpace` (`:203`) from the wind-flipped
        // edge 100 px outside the virtual camera (`:190-200`).
        let cam = virtual_camera_position(ctx.player_center);
        let expected_x = if e.flip {
            cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
        } else {
            cam.x - 100.0
        };
        let raw = Vec2::new(expected_x, y);
        assert_eq!(
            e.position,
            ctx.camera_center + (raw - ctx.camera_center) * (e.depth / 3.0)
        );
    }

    #[test]
    fn the_six_fliers_spawn_in_the_minus_1600_band() {
        // `:246/:304/:353/:459/:1041/:1097`: the multiplier is
        // `worldSurface*16 - 1600 - 2400`, the base 2400 — the spawn band is
        // [2400, surface*16 - 1600], never inside the top 1600 px. Call each
        // real `spawn_*` ctor so a wrong band argument in any spawner fails.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let cases: [(SkyKind, fn(&mut FastRandom, &AmbienceCtx) -> SkyEntity, bool); 6] = [
            (SkyKind::LostKite, spawn_lost_kite, false),
            (SkyKind::Pegasus, spawn_pegasus, false),
            (SkyKind::Vulture, spawn_vulture, false),
            (SkyKind::BirdsPack, spawn_birds_pack, false),
            (SkyKind::Wyvern, spawn_wyvern, false),
            // The Airship draws its flip coin before Y (`:1087`).
            (SkyKind::Airship, spawn_airship, true),
        ];
        for (kind, spawn, flip_first) in cases {
            let e = spawn(&mut FastRandom::new(31), &ctx);
            assert_eq!(e.kind, kind);
            let mut r = FastRandom::new(31);
            if flip_first {
                let _ = r.next(2);
            }
            let expect_y = r.next_float() * (4800.0 - 1600.0 - 2400.0) + 2400.0;
            let _ = r.next_float(); // depth
            // The raw Y before the screen-space mapping: recover it from the
            // mapping (pos = center + (raw - center) * depth/3).
            let raw_y =
                ctx.camera_center.y + (e.position.y - ctx.camera_center.y) / (e.depth / 3.0);
            assert!(
                (raw_y - expect_y).abs() < 1e-3,
                "{kind:?}: {raw_y} vs {expect_y}"
            );
            assert!(
                raw_y <= 4800.0 - 1600.0 + 1e-3,
                "{kind:?} too deep: {raw_y}"
            );
        }
    }

    #[test]
    fn pixie_posse_depth_uses_the_two_base_and_night_variant() {
        // `:396-401`: `Depth = NextFloat()*3 + 2`; a night spawn takes sheet 2.
        let world = test_world();
        let night = ctx(&world, false, SURFACE_Y);
        let e = spawn_pixie_posse(&mut FastRandom::new(7), &night);
        let mut reference = FastRandom::new(7);
        let _ = reference.next_float(); // Y
        assert_eq!(e.depth, reference.next_float() * 3.0 + 2.0);
        assert_eq!(e.variant, 2);
        assert_eq!(e.brightness_lerper, 0.6);
    }

    #[test]
    fn air_balloon_uses_raw_world_coordinates_and_sheet_draws() {
        // `:1127-1176`: flip coin, tile-anchored X, Y above the surface,
        // depth, sheet, row, lifetime — in that order, no screen mapping.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let seed = 9u64;
        let e = spawn_air_balloon(&mut FastRandom::new(seed), &ctx);
        let mut r = FastRandom::new(seed);
        let flip = r.next(2) != 0;
        let x = (1000.0 + 100.0 * (r.next_float() * 2.0 - 1.0)) * 16.0;
        let y = 4800.0 - r.next_range(50, 81) as f32 * 16.0;
        let depth = r.next_float() * 3.0 + 3.0;
        let variant = r.next(2);
        let row = r.next(5);
        let life = r.next_range(20, 51) * 60;
        assert_eq!(e.flip, flip);
        assert_eq!(e.position.x, x);
        assert_eq!(e.position.y, y);
        assert_eq!(e.depth, depth);
        assert_eq!(e.variant, variant as u8);
        assert_eq!(e.frame, row as u32);
        assert_eq!(e.life_time, life);
        assert_eq!(e.framing_speed, i32::MAX);
    }

    #[test]
    fn air_balloon_tile_x_uses_the_arithmetic_shift() {
        // `player.Center.ToTileCoordinates().X` = `(int)v >> 4` (`Utils.cs`):
        // Center.X = -1 is tile -1, not 0.
        let world = test_world();
        let mut ctx = ctx(&world, true, SURFACE_Y);
        ctx.player_center.x = -1.0;
        let seed = 11u64;
        let e = spawn_air_balloon(&mut FastRandom::new(seed), &ctx);
        let mut r = FastRandom::new(seed);
        let _ = r.next(2); // flip
        let x = (-1.0 + 100.0 * (r.next_float() * 2.0 - 1.0)) * 16.0;
        assert_eq!(e.position.x, x);
    }

    #[test]
    fn a01_001_airship_draws_the_flip_coin_before_y_and_depth() {
        // `AmbientSky.cs:1087-1102`: the Airship ctor draws the flip coin
        // FIRST (`Effects = random.Next(2) != 0`), then `Position.Y`
        // (`NextFloat`), `Depth` (`NextFloat`) and `LifeTime`
        // (`Next(40,71)*60`) — the old order drew the coin after Y/depth.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let seed = 1234u64;
        let e = spawn_airship(&mut FastRandom::new(seed), &ctx);
        let mut r = FastRandom::new(seed);
        let flip = r.next(2) != 0;
        let y = r.next_float() * (4800.0 - 1600.0 - 2400.0) + 2400.0;
        let depth = r.next_float() * 3.0 + 3.0;
        let life = r.next_range(40, 71) * 60;
        assert_eq!(e.flip, flip, "coin is the first draw");
        assert_eq!(e.depth, depth);
        assert_eq!(e.life_time, life);
        let cam = virtual_camera_position(ctx.player_center);
        let raw = Vec2::new(
            if flip {
                cam.x + VIRTUAL_CAMERA_SIZE.x + 100.0
            } else {
                cam.x - 100.0
            },
            y,
        );
        let expect = set_position_in_world(raw, depth, ctx.camera_center);
        // The raw pair is mapped once (`AmbientSky.cs:1099`) — exact equality.
        assert_eq!(e.position, expect);
    }

    #[test]
    fn eoc_branches_split_three_to_one_and_the_chase_clamps() {
        // `:1219-1258`: `Next(4) != 0` -> zigzag (3/4), else the chase.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let mut zigzag = 0;
        for seed in 0..400u64 {
            let e = spawn_eoc(&mut FastRandom::new(seed), &ctx, EocVariant::Eyeball);
            if let EntityState::Eoc { state, .. } = e.state {
                if state == 1 {
                    zigzag += 1;
                }
            } else {
                panic!("EOC entity without the state machine");
            }
            assert!((4.5..=7.5).contains(&e.depth));
        }
        assert_eq!(zigzag, 300); // exactly 3/4 over the exact C# stream
        // The chase accelerates toward the player's head and clamps at 18
        // (`:1279-1288`): take the first chase-state seed and run it far away.
        let mut e = None;
        for seed in 0..400u64 {
            let candidate = spawn_eoc(&mut FastRandom::new(seed), &ctx, EocVariant::Eyeball);
            if matches!(candidate.state, EntityState::Eoc { state: 2, .. }) {
                e = Some(candidate);
                break;
            }
        }
        let mut e = e.expect("no chase-state seed in 400 draws");
        e.position = Vec2::new(0.0, 0.0);
        for i in 0..400 {
            e.update_velocity(i, &ctx);
        }
        // `Vector2.Clamp(velocity, (-18, -18), (18, 18))` clamps per axis
        // (`:1286`) — the diagonal may reach 18*sqrt(2).
        assert!(e.velocity.x.abs() <= 18.0 + 1e-3);
        assert!(e.velocity.y.abs() <= 18.0 + 1e-3);
    }

    #[test]
    fn meteor_lifetime_is_1200_ticks() {
        // `:1334`: `LifeTime = (int)num2` = 1200; framing 5, brightness 0.5.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let e = spawn_meteor(&mut FastRandom::new(3), &ctx);
        assert_eq!(e.life_time, 1200);
        assert_eq!(e.framing_speed, 5);
        assert_eq!(e.brightness_lerper, 0.5);
        // The velocity's Y leg crosses the surface column in 1200 ticks:
        // `velocity = dir(angle) * (surfacePx / 1200)` with the angle in
        // `[pi/4, 3pi/4]` — `velocity.y >= 0` and `velocity.y * 1200` is at
        // least `surfacePx / sqrt(2)`.
        // `num = surfacePx / dir.y` (`:1326`): the vertical leg covers the
        // surface column exactly in 1200 ticks.
        assert!(
            (e.velocity.y * 1200.0 - 4800.0).abs() < 1e-3,
            "{:?}",
            e.velocity
        );
    }

    #[test]
    fn group_sizes_follow_the_csharp_ranges() {
        // Seagulls `Next(5,9)` = 5-8; Gastropods `Next(3,8)` = 3-7;
        // SlimeBalloons `Next(5,10)` = 5-9; Bats/Hellbats `Next(20,40)` = 20-39.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..300u64 {
            // Spread the seeds over the 32-bit range the real `Main.rand`
            // seed draw covers; tiny seeds all land in the LCG's first bucket.
            let seed = 1_000_003 + i * 0x9E37_79B9;
            let mut entities = Vec::new();
            append_group(
                &mut entities,
                &mut FastRandom::new(seed),
                &ctx,
                GroupKind::Seagulls,
            );
            assert!((5..=8).contains(&entities.len()));
            seen.insert(entities.len());
        }
        assert!(seen.len() >= 3, "seagull counts never varied: {seen:?}");
        for i in 0..50u64 {
            let seed = 7_000_001 + i * 0x9E37_79B9;
            let mut entities = Vec::new();
            append_group(
                &mut entities,
                &mut FastRandom::new(seed),
                &ctx,
                GroupKind::Bats,
            );
            assert!((20..=39).contains(&entities.len()));
            let mut entities = Vec::new();
            append_group(
                &mut entities,
                &mut FastRandom::new(seed),
                &ctx,
                GroupKind::HellBats,
            );
            assert!((20..=39).contains(&entities.len()));
        }
        for i in 0..50u64 {
            let seed = 13_000_009 + i * 0x9E37_79B9;
            let mut entities = Vec::new();
            append_group(
                &mut entities,
                &mut FastRandom::new(seed),
                &ctx,
                GroupKind::Gastropods,
            );
            assert!((3..=7).contains(&entities.len()));
            let mut entities = Vec::new();
            append_group(
                &mut entities,
                &mut FastRandom::new(seed),
                &ctx,
                GroupKind::SlimeBalloons,
            );
            assert!((5..=9).contains(&entities.len()));
        }
    }

    #[test]
    fn seagull_members_share_the_group_depth_base() {
        // `:589`: member depth = group base + NextFloat()*0.5 — the spread is
        // at most 0.5 around the shared base, and the flip is shared.
        let world = test_world();
        let ctx = ctx(&world, true, SURFACE_Y);
        let mut entities = Vec::new();
        append_group(
            &mut entities,
            &mut FastRandom::new(11),
            &ctx,
            GroupKind::Seagulls,
        );
        let min = entities.iter().map(|e| e.depth).fold(f32::MAX, f32::min);
        let max = entities.iter().map(|e| e.depth).fold(f32::MIN, f32::max);
        assert!(max - min <= 0.5 + 1e-4);
        assert!(entities.iter().all(|e| e.flip == entities[0].flip));
    }

    #[test]
    fn bone_serpent_spawns_nothing() {
        // No `Spawn` case (`AmbientSky.cs:1425-1537`): the dead path is silent.
        let world = test_world();
        let mut amb = Ambience::new();
        amb.spawn(&ctx(&world, true, SURFACE_Y), BoneSerpent, 1);
        assert!(amb.entities.is_empty());
    }

    /// A09-0225: `AmbientSky.Spawn` has no switch case for BoneSerpent, but
    /// the activation tail (`:1533-1536`) still runs; the empty active sky
    /// keeps incrementing `_frameCounter` because `:1394-1397` only fires
    /// when an inactive entity is removed from a non-empty list.
    #[test]
    fn a09_0225_bone_serpent_spawn_activates_the_sky_tail() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = i32::MAX;
        amb.spawn(&c, BoneSerpent, 1);
        assert!(amb.entities.is_empty());
        assert!(amb.is_active(), "tail activates AmbientSky (`:1533-1536`)");
        for _ in 0..5 {
            amb.update_entities(1.0 / 60.0, &c);
        }
        assert!(amb.is_active(), "empty list has no removal branch");
        assert_eq!(amb.frame_counter, 5, "_frameCounter advances while active");
    }

    #[test]
    fn menu_clear_drops_the_entities_only_in_single_player() {
        // `AmbientSky.Draw` (`:1405-1409`): `gameMenu && netMode == 0 && IsActive()`
        // clears `_entities` and deactivates; a net client keeps the list.
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut amb = Ambience::new();
        amb.spawn(&c, BirdsV, 5);
        assert!(amb.is_active(), "spawn activates (`:1533-1536`)");
        assert!(!amb.draw_entities().is_empty());
        amb.menu_clear(false); // netMode != 0: the branch is skipped
        assert!(amb.is_active() && !amb.entities.is_empty());
        amb.menu_clear(true); // gameMenu && netMode == 0
        assert!(amb.entities.is_empty() && !amb.is_active());
        assert!(amb.draw_entities().is_empty());
        // `ClearVisualPostProcessEffects` (`Main.cs:53635-53637`): Deactivate
        // stops the draw even when entities survive.
        amb.spawn(&c, BirdsV, 5);
        amb.deactivate();
        assert!(!amb.is_active());
        assert_eq!(amb.entities.len(), 1, "Deactivate alone keeps _entities");
        assert!(amb.draw_entities().is_empty());
    }

    // --- Life cycle (FadingSkyEntity) ---

    #[test]
    fn fade_envelope_fades_in_then_out_and_expires() {
        // `:114-157`: opacity ramps to 1 by `life*fade_in`, falls from
        // `life*fade_out`, and the entity dies at `life`.
        let world = test_world();
        let mut amb = Ambience::new();
        amb.spawn(&ctx(&world, true, SURFACE_Y), BirdsV, 5);
        let e = &amb.entities[0];
        let life = e.life_time;
        let ramp_end = (life as f32 * e.fade_in) as i32;
        let fade_start = (life as f32 * e.fade_out) as i32;
        // Block the scheduler so the test drives exactly one entity.
        amb.updates_until_next_attempt = i32::MAX;
        let mut rng = UnifiedRandom::new(1);
        let c = ctx(&world, true, SURFACE_Y);
        amb.update(ramp_end as f32 / 60.0, &c, &mut rng);
        let e = &amb.entities[0];
        assert!((e.opacity - 1.0).abs() < 0.02, "opacity {}", e.opacity);
        amb.update((fade_start - ramp_end) as f32 / 60.0, &c, &mut rng);
        let mid = amb.entities[0].opacity;
        amb.update(10.0 / 60.0, &c, &mut rng);
        let later = amb.entities[0].opacity;
        assert!(later < mid, "{later} !< {mid}");
        amb.update(((life - fade_start) + 5) as f32 / 60.0, &c, &mut rng);
        assert!(amb.entities.is_empty());
    }

    #[test]
    fn abort_pulls_the_fade_forward() {
        // `StartFadingOut` (`:164-171`) shifts the spawn time so the fade-out
        // begins now: rain aborts the birds (`:467-471`).
        let world = test_world();
        let mut amb = Ambience::new();
        amb.spawn(&ctx(&world, true, SURFACE_Y), BirdsV, 5);
        let life = amb.entities[0].life_time;
        let fade_out_ticks = (life as f32 * amb.entities[0].fade_out) as i32;
        // Block the scheduler; ramp the fade-in to full.
        amb.updates_until_next_attempt = i32::MAX;
        let mut rng = UnifiedRandom::new(1);
        let ramp = (life as f32 * amb.entities[0].fade_in) as i32;
        amb.update(ramp as f32 / 60.0, &ctx(&world, true, SURFACE_Y), &mut rng);
        assert!((amb.entities[0].opacity - 1.0).abs() < 0.02);
        // Rain starts: the fade-out begins now (`:164-171`), i.e. the spawn
        // time moves back to `now - life*fadeOut`.
        let mut rainy = ctx(&world, true, SURFACE_Y);
        rainy.is_raining = true;
        amb.update(60.0 / 60.0, &rainy, &mut rng);
        let e = &amb.entities[0];
        // `StartFadingOut` fires on the FIRST rainy frame (ramp+1); the float
        // accumulator can round the stepped frame count by one.
        let expected = ramp + 1 - fade_out_ticks;
        assert!(
            (e.spawned_at - expected).abs() <= 2,
            "spawned_at {} != {expected}",
            e.spawned_at
        );
        assert!(e.opacity < 1.0);
    }

    // --- Scheduler ---

    #[test]
    fn spawn_timer_stays_inside_the_csharp_bounds() {
        // `Next(600, 7200)` (`:133`); the anniversary halving (`:134-137`)
        // keeps a classic world inside the full bounds.
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..200 {
            amb.reset_spawn_time(&c, &mut rng);
            assert!((600..7200).contains(&amb.updates_until_next_attempt));
        }
        // W4-f39 Phase B compose: the anniversary world halves the reset (the
        // draw is the same `Next(600,7200)`, only the post-divide).
        let mut anniv = test_world();
        anniv.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let ca = ctx(&anniv, true, SURFACE_Y);
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(7);
        let mut twin = UnifiedRandom::new(7);
        amb.reset_spawn_time(&ca, &mut rng);
        let raw = twin.next_range(600, 7200);
        assert_eq!(rng, twin, "the halving consumes no extra draw");
        assert_eq!(amb.updates_until_next_attempt, raw / 2);
        assert!((300..3600).contains(&amb.updates_until_next_attempt));
    }

    #[test]
    fn biome_gated_types_win_forty_percent_then_the_rest_splits() {
        // `:117-123`: with a desert player the first pass is [Vulture] and
        // wins on `Next(5) >= 3` (40%); the broad pass keeps only types whose
        // secondary condition is absent or satisfied — here
        // [BirdsV, AirBalloon, Butterflies, Vulture] — so Vulture ends at
        // 0.4 + 0.6/4 = 0.55.
        let world = test_world();
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(0xDEB);
        let mut vulture = 0;
        let runs = 4000;
        for _ in 0..runs {
            amb.entities.clear();
            amb.updates_until_next_attempt = 0;
            let mut c = ctx(&world, true, SURFACE_Y);
            c.zone_desert = true;
            amb.update(1.0 / 60.0, &c, &mut rng);
            assert_eq!(amb.entities.len(), 1);
            if matches!(amb.entities[0].kind, SkyKind::Vulture) {
                vulture += 1;
            }
        }
        let share = vulture as f64 / runs as f64;
        // 0.4 (the priority trick) + 0.6 * 1/4 (the broad pool excludes the
        // gated types whose zone is off: `!ContainsKey || secondary`,
        // `AmbienceServer.cs:121`).
        assert!((0.50..=0.60).contains(&share), "vulture share {share}");
    }

    #[test]
    fn night_brings_the_eyeball_and_day_brings_the_birds() {
        let world = test_world();
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(3);
        // Day, no zones: the broad pool keeps only types whose secondary
        // condition is absent or satisfied (`:121`) — here
        // [BirdsV, AirBalloon, Butterflies]; Hellbats fail the height gate and
        // the gated types fail their zones.
        let mut day_kinds = std::collections::BTreeSet::new();
        for _ in 0..50 {
            amb.entities.clear();
            amb.updates_until_next_attempt = 0;
            amb.update(1.0 / 60.0, &ctx(&world, true, SURFACE_Y), &mut rng);
            for e in &amb.entities {
                day_kinds.insert(format!("{:?}", e.kind));
            }
        }
        assert_eq!(
            day_kinds,
            ["Butterflies", "AirBalloon", "BirdsPack"]
                .into_iter()
                .map(str::to_string)
                .collect()
        );
        // Night: only the Eyeball survives the gates.
        let mut night_kinds = std::collections::BTreeSet::new();
        for _ in 0..50 {
            amb.entities.clear();
            amb.updates_until_next_attempt = 0;
            amb.update(1.0 / 60.0, &ctx(&world, false, SURFACE_Y), &mut rng);
            for e in &amb.entities {
                night_kinds.insert(format!("{:?}", e.kind));
            }
        }
        assert_eq!(
            night_kinds,
            ["Eoc(Eyeball)"].into_iter().map(str::to_string).collect()
        );
    }

    #[test]
    fn height_gates_admit_the_hell_band_only_for_hellbats() {
        // `:87-94`: Hellbats need the hell band, the rest the sky band. A
        // player deep in the underworld only ever gets hellbats.
        let world = test_world();
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(5);
        for _ in 0..50 {
            amb.entities.clear();
            amb.updates_until_next_attempt = 0;
            amb.update(1.0 / 60.0, &ctx(&world, true, HELL_Y), &mut rng);
            assert!(
                amb.entities
                    .iter()
                    .all(|e| matches!(e.kind, SkyKind::HellBat))
            );
        }
        // A surface player's forced hellbat spawn is rejected (`:162`). Rain
        // blocks the regular scheduler (no sunny condition holds and the
        // hellbats fail the height gate), so the entity list stays empty.
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(6);
        let mut rainy = ctx(&world, true, SURFACE_Y);
        rainy.is_raining = true;
        amb.force_spawn(Hellbats, -1);
        amb.update(1.0 / 60.0, &rainy, &mut rng);
        assert!(amb.entities.is_empty());
        // A forced meteor (a sky-band type) spawns through the same gate.
        amb.force_spawn(Meteor, -1);
        amb.update(1.0 / 60.0, &rainy, &mut rng);
        assert!(matches!(amb.entities[0].kind, SkyKind::Meteor));
    }

    #[test]
    fn scheduler_without_an_eligible_player_never_spawns() {
        // `:112-116`: a player between the bands sees no ambience.
        let world = test_world();
        let mut amb = Ambience::new();
        let mut rng = UnifiedRandom::new(9);
        let between = (SURFACE_Y + 1600.0 + 100.0).min(HELL_Y - 100.0);
        for _ in 0..30 {
            amb.updates_until_next_attempt = 0;
            amb.update(1.0 / 60.0, &ctx(&world, true, between), &mut rng);
            assert!(amb.entities.is_empty());
        }
    }

    /// DW-5.1 — the scheduler's draw census on the bare-`Main.rand` stand-in
    /// (`global()`), re-read from `AmbienceServer.cs:96-129`:
    /// `Next(600,7200)` (`:131-138`) → `Next(num)` for the visible-player
    /// pick (`:170-178`) → `Next(5)` for the priority trick (`:117-123`,
    /// skipped when the secondary pool is empty) → `Next(num)` for the pool
    /// pick (`:126`) → one bare `Next()` for the relay seed
    /// (`NetAmbienceModule.cs:13`).
    #[test]
    fn test_dw_5_1_ambience_scheduler_matches_the_csharp_draw_census() {
        let world = test_world();
        // A seed whose priority arm wins: after paying the reset and the
        // find-player draws, `Next(5) >= 3` keeps the secondary pool.
        let seed = (1..)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                let _ = r.next_range(600, 7200);
                let _ = r.next_max(1);
                r.next_max(5) >= 3
            })
            .expect("a priority-arm seed exists");
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = 0;
        let mut c = ctx(&world, true, SURFACE_Y);
        c.zone_desert = true; // the secondary pool is [Vulture]
        let mut rng = UnifiedRandom::new(seed);
        amb.update(1.0 / 60.0, &c, &mut rng);
        // The census twin: exactly the five C# draws, in order, on a fresh
        // stream with the same seed.
        let mut twin = UnifiedRandom::new(seed);
        let reset = twin.next_range(600, 7200); // ResetSpawnTime (:131-138)
        let _ = twin.next_max(1); // FindPlayerThatCanSeeBackgroundAmbience (:170-178)
        let _ = twin.next_max(5); // the priority trick (:117-123)
        let _ = twin.next_max(1); // source2.ElementAt(Next(num)) (:126) — pool [Vulture]
        let expected_seed = twin.next(); // SerializeSkyEntitySpawn (NetAmbienceModule.cs:13)
        assert_eq!(rng, twin, "the scheduler paid exactly the five census draws");
        assert_eq!(
            amb.updates_until_next_attempt, reset,
            "the reset shape is Next(600, 7200)"
        );
        assert_eq!(amb.entities.len(), 1);
        assert!(
            matches!(amb.entities[0].kind, SkyKind::Vulture),
            "the priority pool won: {:?}",
            amb.entities[0].kind
        );
        assert_eq!(
            amb.spawn_seed, expected_seed,
            "the relay seed is one bare Next() draw"
        );

        // A positive attempt timer pays NOTHING (`:101-106` returns before
        // `ResetSpawnTime`).
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = 10;
        let mut rng = UnifiedRandom::new(7);
        amb.update(1.0 / 60.0, &c, &mut rng);
        assert_eq!(rng, UnifiedRandom::new(7), "a blocked timer pays no draws");
        assert_eq!(amb.updates_until_next_attempt, 9);

        // Rain: no type spawns, but the eligible list is NEVER empty —
        // Hellbats' `_spawnConditions` entry is `() => true` (`:60-76`) — so
        // the visible-player draw IS paid (`:170-178`), then the broad pool
        // empties on the height gate (`:121`) and the census stops there.
        let mut amb = Ambience::new();
        let mut rainy = ctx(&world, true, SURFACE_Y);
        rainy.is_raining = true;
        amb.updates_until_next_attempt = 0;
        let mut rng = UnifiedRandom::new(11);
        amb.update(1.0 / 60.0, &rainy, &mut rng);
        let mut twin = UnifiedRandom::new(11);
        let reset = twin.next_range(600, 7200);
        let _ = twin.next_max(1);
        assert_eq!(rng, twin, "rain: reset + find-player, then an empty pool");
        assert_eq!(amb.updates_until_next_attempt, reset);
        assert!(amb.entities.is_empty());

        // No visible player (between the bands): eligible types exist but
        // `FindPlayerThatCanSeeBackgroundAmbience` draws only when `num != 0`
        // (`:170-178`) — the census still stops after the reset.
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = 0;
        let between = (SURFACE_Y + 1600.0 + 100.0).min(HELL_Y - 100.0);
        let mut rng = UnifiedRandom::new(13);
        amb.update(1.0 / 60.0, &ctx(&world, true, between), &mut rng);
        let mut twin = UnifiedRandom::new(13);
        let reset = twin.next_range(600, 7200);
        assert_eq!(rng, twin, "no visible player: only the reset paid");
        assert_eq!(amb.updates_until_next_attempt, reset);
        assert!(amb.entities.is_empty());
    }

    #[test]
    fn a01_002_scheduler_subtracts_the_raw_day_rate() {
        // `AmbienceServer.cs:99-103`: `_updatesUntilNextAttempt -= Main.dayRate`.
        // Under Creative FreezeTime `Main.dayRate == 0` (`Main.cs:6498-6502`),
        // so the countdown freezes; the `max(1, dayRate)` clamp exists only in
        // `SkyManager.Update` (`SkyManager.cs:24-30`) and must not be applied
        // to the scheduler timer.
        let world = test_world();
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = 50;
        let mut rng = UnifiedRandom::new(7);

        let mut frozen = ctx(&world, true, SURFACE_Y);
        frozen.day_rate = 0;
        amb.update(1.0 / 60.0, &frozen, &mut rng);
        assert_eq!(
            amb.updates_until_next_attempt, 50,
            "FreezeTime freezes the spawn timer"
        );
        assert_eq!(
            amb.frame_counter, 0,
            "an inactive sky (empty list, AmbientSky.cs:1371-1397) never advances _frameCounter"
        );
        assert_eq!(rng, UnifiedRandom::new(7), "the frozen timer pays no draws");

        let mut fast = ctx(&world, true, SURFACE_Y);
        fast.day_rate = 5;
        amb.update(1.0 / 60.0, &fast, &mut rng);
        assert_eq!(
            amb.updates_until_next_attempt, 45,
            "raw dayRate is subtracted"
        );
        assert_eq!(amb.frame_counter, 0, "the entity walk stays inactive while empty");
        assert_eq!(rng, UnifiedRandom::new(7), "a positive timer pays no draws");
    }

    /// c0105-c0109: the sky-active machine (`SkyManager._activeSkies` /
    /// `AmbientSky.IsActive`): `_frameCounter` is frozen until the first
    /// `Spawn` activates the sky, runs once per `max(1, dayRate)` while
    /// entities live, and freezes again after the last entity expires.
    #[test]
    fn c0105_frame_counter_freezes_while_the_sky_is_inactive() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = i32::MAX;
        let tick = 1.0 / 60.0;
        for _ in 0..10 {
            amb.update_entities(tick, &c);
        }
        assert_eq!(amb.frame_counter, 0, "no Spawn yet: AmbientSky.Update is not called");
        amb.spawn(&c, BirdsV, 5);
        for _ in 0..3 {
            amb.update_entities(tick, &c);
        }
        assert_eq!(amb.frame_counter, 3, "active sky advances _frameCounter per tick");
        // Expire the only entity: the tick that removes it still ticks, then
        // the sky deactivates (AmbientSky.cs:1394-1397) and the counter freezes.
        amb.entities[0].is_active = false;
        amb.update_entities(tick, &c);
        let frozen = amb.frame_counter;
        assert_eq!(frozen, 4, "the removal tick still advances _frameCounter");
        assert!(amb.entities.is_empty());
        for _ in 0..10 {
            amb.update_entities(tick, &c);
        }
        assert_eq!(amb.frame_counter, frozen, "inactive sky freezes _frameCounter");
        // A new spawn re-activates it and the counter resumes from its value.
        amb.spawn(&c, BirdsV, 5);
        for _ in 0..2 {
            amb.update_entities(tick, &c);
        }
        assert_eq!(amb.frame_counter, frozen + 2, "reactivated sky resumes the counter");
    }

    /// c0110/c0112: the scheduler picks among every active visible player
    /// (`Main.rand.Next(num)`) and gates height/spawn anchor on the chosen
    /// player; an explicit forced-spawn target resolves its own player.
    #[test]
    fn c0110_players_list_pick_draws_next_num_and_gates_on_the_chosen_player() {
        let world = test_world();
        let mut amb = Ambience::new();
        let c = ctx(&world, true, SURFACE_Y);
        // Two visible players: local at the surface, a remote peer in the
        // underworld band (sees ambience, but fails the sky height gate).
        amb.set_players(vec![
            AmbiencePlayer {
                id: 0,
                active: true,
                center: c.player_center,
                y: SURFACE_Y,
                zone_desert: false,
                zone_hallow: false,
                zone_beach: false,
                zone_corrupt: false,
                zone_crimson: false,
                zone_jungle: false,
            },
            AmbiencePlayer {
                id: 1,
                active: true,
                center: Vec2::new(500.0, HELL_Y),
                y: HELL_Y,
                zone_desert: false,
                zone_hallow: false,
                zone_beach: false,
                zone_corrupt: false,
                zone_crimson: false,
                zone_jungle: false,
            },
        ]);
        // The visible-player pick draws Next(2), not Next(1).
        let mut rng = UnifiedRandom::new(21);
        let mut twin = UnifiedRandom::new(21);
        let picked = amb.find_player_that_can_see_ambience(&c, &mut rng).unwrap();
        assert_eq!(picked.id, twin.next_max(2) as u32);
        assert_eq!(rng, twin, "one Next(num) draw over the visible players");
        // A forced spawn with an explicit target gates on THAT player's Y:
        // player 1 (hell band) fails the sky gate for a Meteor; player 0 passes.
        amb.updates_until_next_attempt = i32::MAX;
        amb.forced_spawn_for_tests(Meteor, 1, 777);
        let before = amb.entities.len();
        let mut rng2 = UnifiedRandom::new(5);
        amb.step_once(&c, &mut rng2);
        assert_eq!(amb.entities.len(), before, "hell-band target rejects a sky-band type");
        amb.forced_spawn_for_tests(Meteor, 0, 778);
        amb.step_once(&c, &mut rng2);
        assert_eq!(amb.entities.len(), before + 1, "surface target passes the sky gate");
        assert!(matches!(amb.entities.last().unwrap().kind, SkyKind::Meteor));
    }

    #[test]
    fn a01_003_slime_balloons_flip_applies_after_base_update() {
        // `AmbientSky.cs:755-763`: `SlimeBalloonGroupSkyEntity.Update` calls
        // `base.Update(frameCount)` FIRST (`UpdateVelocity` reads the previous
        // tick's `Effects`), then sets `Effects = wind <= 0 ?
        // FlipHorizontally : None` (`:758`) before the abort check. The Lost
        // Kite keeps the opposite order (`:280-281`).
        let world = test_world();
        let mut c = ctx(&world, true, SURFACE_Y);
        c.happy_windy_day = true;
        c.wind = -1.0; // wind_flip = true (flipped)
        let mut amb = Ambience::new();
        amb.spawn(&c, SlimeBalloons, 4);
        let e = &mut amb.entities[0];
        e.flip = false; // previous tick's Effects: unflipped, flies right
        if let EntityState::Magnet { accel, target, .. } = &mut e.state {
            *accel = Vec2::ZERO;
            *target = Vec2::ZERO;
        }
        amb.updates_until_next_attempt = i32::MAX;
        let mut rng = UnifiedRandom::new(1);
        amb.step_once(&c, &mut rng);
        let e = &amb.entities[0];
        // `base.Update` ran with the OLD flip: dir = +1, vx = 1 + |wind| = 2,
        // rotation = vx * 0.1.
        assert!(
            (e.velocity.x - 2.0).abs() < 1e-5,
            "velocity {:?}",
            e.velocity
        );
        assert!((e.rotation - 0.2).abs() < 1e-5, "rotation {}", e.rotation);
        // After `base.Update` the flip tracks the wind for the next tick.
        assert!(e.flip, "flip updated after base.Update");
    }

    // --- Draw colour chain (GetColor overrides, DW-3.4) ---

    fn draw_ctx<'a>(bg: &'a [f32; 16], backgrounds: bool) -> SkyDrawCtx<'a> {
        SkyDrawCtx {
            camera: Vec2::ZERO,
            zoom: 1.0,
            screen: Vec2::new(1280.0, 720.0),
            color_of_the_skies: [0.5, 0.6, 0.7],
            atmo: 1.0,
            bg_alpha_front: bg,
            background_enabled: backgrounds,
            world_surface: 400.0,
            ocean_line: std::cell::Cell::new((0.0, 0.0)),
        }
    }

    #[test]
    fn pegasus_multiplies_by_bg_alpha_six() {
        // `:332-335`: `base.GetColor * bgAlphaFrontLayer[6]`.
        let mut bg = [0.0f32; 16];
        bg[6] = 0.25;
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut e = spawn_pegasus(&mut FastRandom::new(1), &c);
        e.opacity = 1.0;
        let rgba = e.draw_color(&draw_ctx(&bg, true), 0.0);
        // The base lerp: sky (0.5,0.6,0.7) toward white by 0.2, times alpha 1.
        assert!(
            (rgba[0] - (0.5 + 0.5 * 0.2) * 0.25).abs() < 1e-5,
            "{rgba:?}"
        );
        assert!((rgba[3] - 0.25).abs() < 1e-5, "{rgba:?}");
    }

    #[test]
    fn vulture_takes_the_max_of_its_layer_set() {
        // `:381-386`: `max(bg[2], max(bg[5], bg[14], bg[13]))`.
        let mut bg = [0.0f32; 16];
        bg[2] = 0.1;
        bg[14] = 0.9;
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut e = spawn_vulture(&mut FastRandom::new(1), &c);
        e.opacity = 1.0;
        let rgba = e.draw_color(&draw_ctx(&bg, true), 0.0);
        assert!((rgba[0] - (0.5 + 0.5 * 0.2) * 0.9).abs() < 1e-5, "{rgba:?}");
    }

    #[test]
    fn hellbat_vanishes_with_backgrounds_off_and_grays_with_depth() {
        // `:869-916`: `Lerp(White, Gray, Depth/15) * ... * BackgroundsOff`.
        let world = test_world();
        let c = ctx(&world, true, HELL_Y);
        let bg = [0.0f32; 16];
        let mut entities = Vec::new();
        append_group(
            &mut entities,
            &mut FastRandom::new(4),
            &c,
            GroupKind::HellBats,
        );
        let e = &mut entities[0];
        // `FadingSkyEntity` starts at `Opacity = 0` (`:112`) and the colour is
        // scaled by it (`:871`) — at zero both branches are unobservable, so
        // set full opacity to make the gate and the grey lerp measurable.
        e.opacity = 1.0;
        let off = e.draw_color(&draw_ctx(&bg, false), 0.0);
        assert_eq!(
            off,
            [0.0, 0.0, 0.0, 0.0],
            "backgrounds off: helper returns 0 (`:909-916`)"
        );
        let on = e.draw_color(&draw_ctx(&bg, true), 0.0);
        let t = e.depth / 15.0;
        let expect = 1.0 + (128.0 / 255.0 - 1.0) * t;
        assert!((on[0] - expect).abs() < 1e-5, "{on:?} vs {expect}");
        assert!((on[1] - expect).abs() < 1e-5, "{on:?} vs {expect}");
        assert!((on[2] - expect).abs() < 1e-5, "{on:?} vs {expect}");
        assert!((on[3] - 1.0).abs() < 1e-5, "alpha {on:?}");
    }

    #[test]
    fn gastropod_lerps_toward_the_glow_colour_without_the_bg_alpha() {
        // `:656-659`: `Lerp(bg, (102, 0, 63), 0.75) * opacity`.
        let world = test_world();
        let c = ctx(&world, false, SURFACE_Y);
        let bg = [0.0f32; 16];
        let mut entities = Vec::new();
        append_group(
            &mut entities,
            &mut FastRandom::new(4),
            &c,
            GroupKind::Gastropods,
        );
        let e = &mut entities[0];
        e.opacity = 1.0;
        let rgba = e.draw_color(&draw_ctx(&bg, true), 0.0);
        let t = e.brightness_lerper;
        let expect_r = 0.5 + (102.0 / 255.0 - 0.5) * t;
        assert!((rgba[0] - expect_r).abs() < 1e-5, "{rgba:?}");
        assert!((rgba[2] - (0.7 + (63.0 / 255.0 - 0.7) * t)).abs() < 1e-5);
    }

    #[test]
    fn seagull_bats_crimera_eos_colour_multipliers() {
        // `:554-557` seagulls [4]; `:985-988` bats max(3,0,10,11,12);
        // `:1196-1199` crimera [8]; `:1220-1223` EOS [1].
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut bg = [0.0f32; 16];
        bg[4] = 0.4;
        bg[3] = 0.9;
        bg[8] = 0.5;
        bg[1] = 0.6;
        let dctx = draw_ctx(&bg, true);
        let mut entities = Vec::new();
        append_group(
            &mut entities,
            &mut FastRandom::new(2),
            &c,
            GroupKind::Seagulls,
        );
        let e = &mut entities[0];
        e.opacity = 1.0;
        let base = 0.5 + 0.5 * 0.2;
        assert!((e.draw_color(&dctx, 0.0)[0] - base * 0.4).abs() < 1e-5);
        let mut entities = Vec::new();
        append_group(&mut entities, &mut FastRandom::new(2), &c, GroupKind::Bats);
        let e = &mut entities[0];
        e.opacity = 1.0;
        assert!((e.draw_color(&dctx, 0.0)[0] - base * 0.9).abs() < 1e-5);
        let mut e = spawn_eoc(&mut FastRandom::new(2), &c, EocVariant::Crimera);
        e.opacity = 1.0;
        assert!((e.draw_color(&dctx, 0.0)[0] - base * 0.5).abs() < 1e-5);
        let mut e = spawn_eoc(&mut FastRandom::new(2), &c, EocVariant::Eos);
        e.opacity = 1.0;
        assert!((e.draw_color(&dctx, 0.0)[0] - base * 0.6).abs() < 1e-5);
    }

    #[test]
    fn atmo_scales_the_drawn_colour() {
        // `CommonDraw` (`:64`): `GetColor(...) * Main.atmo` — the shared draw
        // applies the atmosphere density on top of every kind's colour.
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut e = spawn_birds_pack(&mut FastRandom::new(1), &c);
        e.opacity = 1.0;
        let bg = [0.0f32; 16];
        let mut ctx_draw = draw_ctx(&bg, true);
        ctx_draw.atmo = 0.5;
        let rgba = e.draw_color(&ctx_draw, 0.0);
        // draw_color itself does not include atmo; draw_depth_range multiplies.
        assert!((rgba[3] - 1.0).abs() < 1e-5);
        let full = 0.5 + 0.5 * 0.2;
        assert!((rgba[0] * ctx_draw.atmo - full * 0.5).abs() < 1e-5);
    }

    #[test]
    fn ocean_water_line_fades_fading_entities_only() {
        // `AmbientSky.cs:76-85`, `:165-168`: `Helper_GetOpacityWithAccountingForOceanWaterLine`
        // multiplies the FadingSkyEntity base colour; the Gastropod/HellBat
        // overrides (`:656-659`, `:869-872`) omit it.
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let bg = [0.0f32; 16];
        let mut ctx_draw = draw_ctx(&bg, true);
        // draw_pos = (0, 0); top_left = (-640, -360) -> vector.Y = 360.
        // yScreen 365, opacity 0.8: t = 360 in [355, 363] -> lerp 5/8 = 0.625,
        // * 0.8 = 0.5 -> factor 0.5.
        ctx_draw.ocean_line.set((365.0, 0.8));
        let mut e = spawn_birds_pack(&mut FastRandom::new(1), &c);
        e.opacity = 1.0;
        e.position = Vec2::ZERO;
        let rgba = e.draw_color(&ctx_draw, 0.0);
        let exp = [
            (0.5 + 0.5 * 0.2) * 0.5,
            (0.6 + 0.4 * 0.2) * 0.5,
            (0.7 + 0.3 * 0.2) * 0.5,
        ];
        for i in 0..3 {
            assert!((rgba[i] - exp[i]).abs() < 1e-5, "{rgba:?}");
        }
        assert!((rgba[3] - 0.5).abs() < 1e-5, "{rgba:?}");
        // The Gastropod glow is exempt from the ocean-line fade.
        let night = ctx(&world, false, SURFACE_Y);
        let mut entities = Vec::new();
        append_group(
            &mut entities,
            &mut FastRandom::new(4),
            &night,
            GroupKind::Gastropods,
        );
        let g = &mut entities[0];
        g.opacity = 1.0;
        g.position = Vec2::ZERO;
        let grgba = g.draw_color(&ctx_draw, 0.0);
        let t = g.brightness_lerper;
        assert!(
            (grgba[0] - (0.5 + (102.0 / 255.0 - 0.5) * t)).abs() < 1e-5,
            "{grgba:?}"
        );
    }

    // --- Determinism ---

    #[test]
    fn two_runs_with_the_same_seed_are_identical() {
        let world = test_world();
        let run = |rng_seed: i32| {
            let mut amb = Ambience::new();
            let mut rng = UnifiedRandom::new(rng_seed);
            for _ in 0..600 {
                amb.updates_until_next_attempt = 0;
                let mut c = ctx(&world, true, SURFACE_Y);
                c.zone_desert = true;
                c.zone_hallow = true;
                amb.update(1.0 / 60.0, &c, &mut rng);
            }
            amb.entities
                .iter()
                .map(|e| {
                    format!(
                        "{:?}/{:?}/{}/{}/{}/{}/{}",
                        e.kind,
                        e.variant,
                        e.flip,
                        e.depth.to_bits(),
                        e.position.x.to_bits(),
                        e.position.y.to_bits(),
                        e.life_time
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(123), run(123));
        assert_ne!(run(123), run(124));
    }

    /// DW-5.3 — the shared-global determinism pair: two same-seed sessions
    /// (an ambience schedule plus a `/roll` issued mid-session on the SAME
    /// bare-`Main.rand` stand-in) replay identically, and the chat command's
    /// draws shift the following ambience schedule exactly as the C#'s bare
    /// `Main.rand` interleave would (`Main.cs:17489-17492` runs outside every
    /// swap, shared with the chat path).
    #[test]
    fn test_dw_5_3_same_seed_sessions_reproduce_the_shared_global_stream() {
        let world = test_world();
        let run = |with_command: bool| -> (Vec<String>, Option<u32>) {
            let mut amb = Ambience::new();
            let mut rng = UnifiedRandom::new(77);
            let mut schedule = Vec::new();
            let mut roll = None;
            for frame in 0..400 {
                if with_command && frame == 200 {
                    let mut chat = crate::chat::ChatMonitor::default();
                    chat.send(
                        "/roll",
                        "Belsin",
                        &mut rng,
                        &mut crate::emotes::EmoteSystem::default(),
                    );
                    roll = chat.messages[0]
                        .text
                        .rsplit(' ')
                        .next()
                        .and_then(|n| n.parse().ok());
                }
                amb.entities.clear();
                amb.updates_until_next_attempt = 0;
                amb.update(1.0 / 60.0, &ctx(&world, true, SURFACE_Y), &mut rng);
                for e in &amb.entities {
                    schedule.push(format!("{:?}/{}", e.kind, e.net_seed));
                }
            }
            (schedule, roll)
        };
        // The determinism pair: same seed + same interleave → byte-identical
        // schedule and the same roll.
        let (a_schedule, a_roll) = run(true);
        let (b_schedule, b_roll) = run(true);
        assert_eq!(a_schedule, b_schedule, "the shifted schedule replays");
        assert_eq!(a_roll, b_roll, "the chat command's roll replays");
        assert!(a_roll.is_some(), "the /roll produced a number");
        // The interleave is real: the session WITHOUT the command matches up
        // to the command's frame and diverges after it (the command drew from
        // the same stream).
        let (plain_schedule, _) = run(false);
        assert_eq!(a_schedule.len(), plain_schedule.len(), "one spawn per frame");
        let cut = 200.min(a_schedule.len());
        assert_eq!(
            a_schedule[..cut], plain_schedule[..cut],
            "frames before the command are identical"
        );
        assert_ne!(
            a_schedule, plain_schedule,
            "the chat command shifted the ambience stream"
        );
    }

    /// a01-004 — `AmbienceServer`'s constructor (`AmbienceServer.cs:57-59`)
    /// calls `ResetSpawnTime()` (`:131-138`): the world-load draw
    /// `Main.rand.Next(600, 7200)` (`:133`) rides the global stream at load
    /// time (`Main.cs:6763-6765`), not the first update tick. The seam pays
    /// it up front and arms the timer so the first `update` draws nothing.
    #[test]
    fn a01_004_world_load_constructor_pays_the_ctor_draw() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut rng = UnifiedRandom::new(11);
        let mut twin = UnifiedRandom::new(11);
        let mut amb = Ambience::new_at_world_load(&mut rng, false);
        let expected = twin.next_range(600, 7200);
        assert_eq!(amb.updates_until_next_attempt, expected);
        assert_eq!(rng, twin, "exactly one ctor draw");
        // The first update consumes no spawn-timer draw (already armed).
        let before = rng.clone();
        amb.update(0.0, &c, &mut rng);
        assert_eq!(rng, before, "0 dt: no deferred ctor draw on the first update");
        // The tenth-anniversary post-divide (`AmbienceServer.cs:134-137`) rides
        // the constructor with no extra draw.
        let mut rng = UnifiedRandom::new(11);
        let mut twin = UnifiedRandom::new(11);
        let ann = Ambience::new_at_world_load(&mut rng, true);
        assert_eq!(
            ann.updates_until_next_attempt,
            twin.next_range(600, 7200) / 2
        );
        assert_eq!(rng, twin, "the halving consumes no extra draw");
    }

    /// World-swap re-arm (`App::swap_world` -> `Main.cs:6763-6765`): the
    /// `AmbienceServer` ctor pays one `Next(600, 7200)` on the carried global
    /// stream, the entity list restarts empty, and the `AmbientSky` singleton's
    /// `_frameCounter` survives (`Reset()` is empty, `AmbientSky.cs:1421-1423`).
    #[test]
    fn rearmed_at_world_load_keeps_the_frame_counter_and_pays_one_draw() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        let mut amb = Ambience::new();
        amb.spawn(&c, BirdsV, 5);
        for _ in 0..3 {
            amb.update_entities(1.0 / 60.0, &c);
        }
        assert_eq!(amb.frame_counter, 3);
        let mut rng = UnifiedRandom::new(17);
        let mut twin = UnifiedRandom::new(17);
        let amb = amb.rearmed_at_world_load(&mut rng, false);
        assert_eq!(amb.updates_until_next_attempt, twin.next_range(600, 7200));
        assert_eq!(rng, twin, "exactly one ctor draw on the carried stream");
        assert_eq!(amb.frame_counter, 3, "the singleton counter survives the swap");
        assert!(amb.entities.is_empty(), "entities restart empty");
    }

    /// c1863 — `SkyManager.Instance.Update` (`Main.cs:17414`) walks
    /// `AmbientSky.Update` for every netMode, so a client's relayed entities
    /// still advance; only `AmbienceServer.Update` (`:17489`) needs the
    /// scheduler RNG. `update_entities` ticks the entity walk and touches the
    /// scheduler countdown not at all.
    #[test]
    fn c1863_update_entities_ticks_the_sky_without_the_scheduler() {
        let world = test_world();
        let mut amb = Ambience::new();
        amb.spawn(&ctx(&world, true, SURFACE_Y), BirdsV, 5);
        amb.updates_until_next_attempt = 1234;
        let c = ctx(&world, true, SURFACE_Y);
        let before_opacity = amb.entities[0].opacity;
        let before_frame = amb.frame_counter;
        amb.update_entities(10.0 / 60.0, &c);
        assert!(
            amb.frame_counter >= before_frame + 9,
            "frames advance per 60 Hz tick ({before_frame} -> {})",
            amb.frame_counter
        );
        assert!(
            amb.entities[0].opacity > before_opacity,
            "the entity advanced ({} !> {before_opacity})",
            amb.entities[0].opacity
        );
        assert_eq!(
            amb.updates_until_next_attempt, 1234,
            "the scheduler countdown is untouched by the entity-only path"
        );
    }

    /// A09-0037: `_secondarySpawnConditionsPerPlayer[type](player)`
    /// (`AmbienceServer.cs:77-84,117,121`) reads the CHOSEN player's own
    /// `Zone*` flags. A remote peer's flags now come from its synced
    /// `36 SyncPlayerZone` state (`PlayerNet.zone`) instead of `false`.
    #[test]
    fn a09_0037_remote_player_zone_flags_drive_the_secondary_pool() {
        let world = test_world();
        let mut amb = Ambience::new();
        let c = ctx(&world, true, SURFACE_Y);
        // The local player sits between the bands (not visible); the remote
        // desert peer is the only visible player, so the pick is forced to it.
        let between = (SURFACE_Y + 1600.0 + 100.0).min(HELL_Y - 100.0);
        amb.set_players(vec![
            AmbiencePlayer {
                id: 0,
                active: true,
                center: c.player_center,
                y: between,
                zone_desert: false,
                zone_hallow: false,
                zone_beach: false,
                zone_corrupt: false,
                zone_crimson: false,
                zone_jungle: false,
            },
            AmbiencePlayer {
                id: 1,
                active: true,
                center: Vec2::new(500.0, SURFACE_Y),
                y: SURFACE_Y,
                zone_desert: true,
                zone_hallow: false,
                zone_beach: false,
                zone_corrupt: false,
                zone_crimson: false,
                zone_jungle: false,
            },
        ]);
        // A seed whose priority arm wins (`Next(5) >= 3`).
        let seed = (1..)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                let _ = r.next_range(600, 7200);
                let _ = r.next_max(1);
                r.next_max(5) >= 3
            })
            .expect("a priority-arm seed exists");
        amb.updates_until_next_attempt = 0;
        let mut rng = UnifiedRandom::new(seed);
        amb.update(1.0 / 60.0, &c, &mut rng);
        // Census twin: reset, visible pick Next(1), Next(5), pool Next(1),
        // relay seed Next() — the secondary pool was non-empty, so `Next(5)`
        // was paid exactly as in C#.
        let mut twin = UnifiedRandom::new(seed);
        let _ = twin.next_range(600, 7200);
        let _ = twin.next_max(1);
        let _ = twin.next_max(5);
        let _ = twin.next_max(1);
        let _ = twin.next();
        assert_eq!(
            rng, twin,
            "the remote ZoneDesert keeps the secondary pool non-empty (Next(5) paid)"
        );
        assert_eq!(amb.entities.len(), 1);
        assert!(
            matches!(amb.entities[0].kind, SkyKind::Vulture),
            "the remote player's ZoneDesert selects Vulture: {:?}",
            amb.entities[0].kind
        );
        assert_eq!(amb.entities[0].net_player, 1, "anchored to the remote slot");
    }

    /// A09-0038: the six `Player.Zone*` bits (`Player.cs:3426-3676`) gate
    /// their own secondary type; for a remote entry they are its synced
    /// `36 SyncPlayerZone` bits and the local ctx's scene-metric zones do not
    /// leak into them.
    #[test]
    fn a09_0038_remote_player_zone_bits_gate_each_secondary_type() {
        let world = test_world();
        let amb = Ambience::new();
        let mut c = ctx(&world, true, SURFACE_Y);
        // All local ctx zones are ON: they must not leak into a remote entry.
        c.zone_desert = true;
        c.zone_hallow = true;
        c.zone_beach = true;
        c.zone_corrupt = true;
        c.zone_crimson = true;
        c.zone_jungle = true;
        let remote = |zone_desert,
                      zone_hallow,
                      zone_beach,
                      zone_corrupt,
                      zone_crimson,
                      zone_jungle| AmbiencePlayer {
            id: 1,
            active: true,
            center: Vec2::ZERO,
            y: SURFACE_Y,
            zone_desert,
            zone_hallow,
            zone_beach,
            zone_corrupt,
            zone_crimson,
            zone_jungle,
        };
        let none = remote(false, false, false, false, false, false);
        for ty in [
            Vulture,
            PixiePosse,
            Gastropods,
            Pegasus,
            Seagulls,
            EaterOfSouls,
            Crimera,
            Bats,
        ] {
            let zone = secondary_zone(ty).expect("secondary type");
            assert!(
                !amb.secondary_holds(zone, &none),
                "{ty:?} must not read the local ctx zones"
            );
        }
        let cases = [
            (Vulture, remote(true, false, false, false, false, false)),
            (PixiePosse, remote(false, true, false, false, false, false)),
            (Gastropods, remote(false, true, false, false, false, false)),
            (Pegasus, remote(false, true, false, false, false, false)),
            (Seagulls, remote(false, false, true, false, false, false)),
            (EaterOfSouls, remote(false, false, false, true, false, false)),
            (Crimera, remote(false, false, false, false, true, false)),
            (Bats, remote(false, false, false, false, false, true)),
        ];
        for (ty, p) in cases {
            let zone = secondary_zone(ty).expect("secondary type");
            assert!(
                amb.secondary_holds(zone, &p),
                "{ty:?} must read the remote zone bit"
            );
        }
        for ty in [BirdsV, Eyeball, Hellbats, Meteor] {
            assert!(secondary_zone(ty).is_none(), "{ty:?} has no secondary condition");
        }
    }

    /// A09-0039: `AnActiveSkyConflictsWithAmbience` (`AmbientSky.cs:1362-1369`)
    /// — while `MoonLord` or `MonolithMoonLord` is active, `AmbientSky.Update`
    /// deactivates the sky (`:1383-1386`) but still walks `_entities` once in
    /// that call, and `Spawn`'s tail (`:1533-1536`) skips `Activate`.
    #[test]
    fn a09_0039_conflicting_sky_deactivates_ambience_and_blocks_activate() {
        let world = test_world();
        let mut amb = Ambience::new();
        let c = ctx(&world, true, SURFACE_Y);
        amb.updates_until_next_attempt = i32::MAX;
        amb.spawn(&c, BirdsV, 5);
        assert!(amb.is_active(), "no conflict: Spawn activates");
        // First tick initialises `spawned_at` (opacity stays 0); a warm-up tick
        // makes the opacity ramp observable on the conflict tick.
        amb.update_entities(1.0 / 60.0, &c);
        let before_frame = amb.frame_counter;
        let before_opacity = amb.entities[0].opacity;
        let mut conflict = c;
        conflict.ambience_conflict = true;
        // The conflict tick still ticks `_frameCounter` and walks the entity
        // (opacity ramps), then the sky is inactive and undrawn.
        amb.update_entities(1.0 / 60.0, &conflict);
        assert!(!amb.is_active(), "conflict calls Deactivate (`:1385`)");
        assert_eq!(amb.frame_counter, before_frame + 1, "the conflict tick still ticks");
        assert!(
            amb.entities[0].opacity > before_opacity,
            "the entity walk still ran this call"
        );
        assert!(amb.draw_entities().is_empty(), "a deactivated sky is not drawn");
        // Later ticks freeze while the sky is out of `_activeSkies`.
        amb.update_entities(5.0 / 60.0, &conflict);
        assert_eq!(
            amb.frame_counter,
            before_frame + 1,
            "inactive sky freezes _frameCounter"
        );
        assert_eq!(amb.entities.len(), 1, "Deactivate keeps _entities");
        // A spawn during the conflict constructs the entity but does not
        // activate the sky (`:1533` `!AnActiveSkyConflictsWithAmbience()`).
        amb.spawn(&conflict, BirdsV, 9);
        assert!(!amb.is_active(), "conflict skips the Spawn Activate tail");
        assert_eq!(amb.entities.len(), 2);
        // Once the conflict clears, the next Spawn re-activates the sky and
        // the frozen entities resume from the old frame counter.
        amb.spawn(&c, BirdsV, 5);
        assert!(amb.is_active(), "conflict cleared: Spawn activates");
        amb.update_entities(1.0 / 60.0, &c);
        assert_eq!(amb.frame_counter, before_frame + 2);
    }

    /// A5-C0160 — `AmbientSky.cs:1383,1394,1533`: all three transition arms
    /// require `Main.netMode != 2`. A listen host (`netMode == 2`) never
    /// activates the Ambience sky on Spawn (`IsActive` stays false, so
    /// `SkyManager.Update`/Draw skip it); an active sky on netMode 2 ignores
    /// the conflict and empty-list Deactivate arms. SP (0) and client (1)
    /// keep the existing behaviour.
    #[test]
    fn a5_c0160_net_mode_two_gates_ambience_sky_transitions() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        // Host: Spawn still constructs the entities, but the Activate tail is
        // gated, so Update never runs (frame counter frozen, nothing drawn).
        let mut host = Ambience::new();
        host.updates_until_next_attempt = i32::MAX;
        host.set_net_mode(2);
        host.spawn(&c, BirdsV, 5);
        assert_eq!(host.entities.len(), 1, "Spawn still builds entities on host");
        assert!(!host.is_active(), "netMode 2 never activates the sky (:1533)");
        let frame = host.frame_counter;
        host.update_entities(5.0 / 60.0, &c);
        assert_eq!(host.frame_counter, frame, "inactive sky does not tick on host");
        assert!(host.draw_entities().is_empty(), "host never draws ambience sky");

        // The gate is `!= 2`: single-player (0) and client (1) still activate.
        for net_mode in [0, 1] {
            let mut amb = Ambience::new();
            amb.updates_until_next_attempt = i32::MAX;
            amb.set_net_mode(net_mode);
            amb.spawn(&c, BirdsV, 5);
            assert!(amb.is_active(), "netMode {net_mode} activates");
        }

        // Deactivate arms: an active sky switched to netMode 2 ignores the
        // conflict deactivation (:1383) and the empty-list deactivation (:1394).
        let mut amb = Ambience::new();
        amb.updates_until_next_attempt = i32::MAX;
        amb.spawn(&c, BirdsV, 5);
        assert!(amb.is_active());
        amb.update_entities(1.0 / 60.0, &c);
        amb.set_net_mode(2);
        let mut conflict = c;
        conflict.ambience_conflict = true;
        let before = amb.frame_counter;
        amb.update_entities(1.0 / 60.0, &conflict);
        assert!(amb.is_active(), "netMode 2 ignores the conflict deactivation");
        assert_eq!(amb.frame_counter, before + 1, "active sky still ticks on host");
        for e in &mut amb.entities {
            e.is_active = false;
        }
        amb.update_entities(1.0 / 60.0, &c);
        assert!(amb.entities.is_empty(), "the expired entity is removed");
        assert!(amb.is_active(), "netMode 2 ignores the empty-list deactivation");
        // Back to SP: the same empty list now deactivates on the next removal.
        amb.set_net_mode(0);
        amb.spawn(&c, BirdsV, 9);
        amb.entities[0].is_active = false;
        amb.update_entities(1.0 / 60.0, &c);
        assert!(amb.entities.is_empty());
        assert!(!amb.is_active(), "netMode 0 deactivates on the empty list");
    }

    /// A09-0223: `AmbientSky.cs:1301` (`ZigzagMove`) and `:1325`
    /// (`MeteorSkyEntity` `ToRotationVector2`) compute `Math.Cos`/`Math.Sin`
    /// in double and cast the result to float; f32 trig differs by 1 ulp.
    #[test]
    fn a09_0223_sky_trig_rounds_f64_math_to_f32() {
        let world = test_world();
        let c = ctx(&world, true, SURFACE_Y);
        // Frame 155: f32 cosf = 0x3f303802, (float)Math.Cos = 0x3f303801.
        let mut e = spawn_eoc(&mut FastRandom::new(1), &c, EocVariant::Eyeball);
        e.state = EntityState::Eoc {
            state: 1,
            direction: 1,
            waviness: 1.0,
        };
        e.update_velocity(155, &c);
        let arg = (155.0f32 / 1200.0 * std::f32::consts::TAU) as f64;
        assert_eq!(e.velocity.y.to_bits(), (arg.cos() as f32).to_bits());
        assert_eq!(
            e.velocity.y.to_bits(),
            0x3f30_3801,
            "f64 cos rounded to f32, not the f32 cosf result"
        );

        // Meteor seed 118: `(float)Math.Cos(f)` / `(float)Math.Sin(f)`.
        let seed = 118u64;
        let e = spawn_meteor(&mut FastRandom::new(seed), &c);
        let mut r = FastRandom::new(seed);
        let _flip = r.next(2);
        let _depth = r.next_float();
        let angle = std::f32::consts::FRAC_PI_4 + r.next_float() * std::f32::consts::FRAC_PI_2;
        let (sin_a, cos_a) = (angle as f64).sin_cos();
        let dir = Vec2::new(cos_a as f32, sin_a as f32);
        assert_eq!(dir.x.to_bits(), 0x3f2a_ae67, "f64 cos rounded to f32");
        let surface_px = world.world_surface as f32 * 16.0;
        let expected = dir * (surface_px / dir.y / 1200.0);
        assert_eq!(e.velocity.x.to_bits(), expected.x.to_bits());
        assert_eq!(e.velocity.y.to_bits(), expected.y.to_bits());
    }

    /// A09-0224: a relayed `82` ambience packet names its
    /// `Main.player[playerId]` anchor (`NetAmbienceModule.cs:34-37`). When
    /// that slot is missing from the snapshot the port uses the inactive
    /// `new Player()` body at `(0,0)` (`Center = width/2, height/2`) with the
    /// packet's `whoAmI` — never the local player.
    #[test]
    fn a09_0224_missing_spawn_slot_keeps_packet_player_and_neutral_anchor() {
        let world = test_world();
        let mut c = ctx(&world, true, SURFACE_Y);
        c.player_id = 0;
        let mut amb = Ambience::new();
        amb.set_players(vec![AmbiencePlayer {
            id: 0,
            active: true,
            center: c.player_center,
            y: SURFACE_Y,
            zone_desert: false,
            zone_hallow: false,
            zone_beach: false,
            zone_corrupt: false,
            zone_crimson: false,
            zone_jungle: false,
        }]);
        // Player 7 is not in the snapshot (e.g. its `14 PlayerActive false`
        // raced the packet): the spawn must not anchor to local player 0.
        amb.queue_spawn(BirdsV, 5, 7);
        amb.drain_pending_spawns(&c);
        assert_eq!(amb.entities.len(), 1);
        let e = &amb.entities[0];
        assert_eq!(e.net_player, 7, "the packet's player id is kept");
        let mut neutral = c;
        neutral.player_center = Vec2::new(crate::player::WIDTH * 0.5, crate::player::HEIGHT * 0.5);
        neutral.player_y = 0.0;
        let expected = spawn_birds_pack(&mut FastRandom::new(5), &neutral);
        assert_eq!(e.position, expected.position, "anchored to the zeroed slot body");
        assert_eq!(e.depth, expected.depth);
        let local = spawn_birds_pack(&mut FastRandom::new(5), &c);
        assert_ne!(e.position, local.position, "not anchored to the local player");
    }
}

// --- Draw side (the CommonDraw port; consumed by render::sky) ---

/// The draw-time inputs `CommonDraw` reads off `Main`
/// (`AmbientSky.cs:59-69`): the view centre, the backbuffer size, the sky
/// colour, the atmosphere density and the per-layer cross-fade alphas.
pub(crate) struct SkyDrawCtx<'a> {
    /// The view centre in world pixels (`Main.Camera.Center`).
    pub camera: Vec2,
    pub zoom: f32,
    /// The backbuffer size (`Main.screenWidth/Height`).
    pub screen: Vec2,
    /// `Main.ColorOfTheSkies`.
    pub color_of_the_skies: [f32; 3],
    /// `Main.atmo` (`Main.cs:2701`).
    pub atmo: f32,
    /// `Main.bgAlphaFrontLayer`.
    pub bg_alpha_front: &'a [f32; 16],
    /// `Main.BackgroundEnabled` - the hellbat visibility gate
    /// (`AmbientSky.cs:909-916`).
    pub background_enabled: bool,
    /// W4-f40: `Main.worldSurface` (tiles) — the `LanternSky` underground
    /// gate (`LanternSky.cs:165`).
    pub world_surface: f64,
    /// `AmbientSkyDrawCache.OceanLineInfo` (`YScreenPosition`, `OceanOpacity`),
    /// written by `Main.UpdateOceanWaterLineForAmbience` (`Main.cs:61644-61663`)
    /// at the head of `DrawSurfaceBG_BackMountainsStep2` (`Main.cs:61568`) and
    /// read by `Helper_GetOpacityWithAccountingForOceanWaterLine`
    /// (`AmbientSky.cs:76-85`) in the fading entities' `GetColor` (`:165-168`).
    pub ocean_line: std::cell::Cell<(f32, f32)>,
}

impl SkyEntity {
    /// The texture key this entity draws from — the `Main.Assets.Request`
    /// argument of its class (`AmbientSky.cs`).
    pub(crate) fn sheet_name(&self) -> &'static str {
        match self.kind {
            SkyKind::Butterflies => match self.variant {
                1 => "Backgrounds/Ambience/ButterflySwarm1",
                _ => "Backgrounds/Ambience/ButterflySwarm2",
            },
            SkyKind::LostKite => "Backgrounds/Ambience/LostKite",
            SkyKind::Pegasus => "Backgrounds/Ambience/Pegasus",
            SkyKind::Vulture => "Backgrounds/Ambience/Vulture",
            SkyKind::PixiePosse => match self.variant {
                1 => "Backgrounds/Ambience/PixiePosse1",
                _ => "Backgrounds/Ambience/PixiePosse2",
            },
            SkyKind::BirdsPack => "Backgrounds/Ambience/BirdsVShape",
            SkyKind::Seagulls => "Backgrounds/Ambience/Seagull",
            SkyKind::Gastropod => "Backgrounds/Ambience/Gastropod",
            SkyKind::SlimeBalloons => "Backgrounds/Ambience/SlimeBalloons",
            SkyKind::HellBat => match self.variant {
                1 => "Backgrounds/Ambience/HellBat1",
                _ => "Backgrounds/Ambience/HellBat2",
            },
            SkyKind::Bats => match self.variant {
                1 => "Backgrounds/Ambience/Bat1",
                2 => "Backgrounds/Ambience/Bat2",
                _ => "Backgrounds/Ambience/Bat3",
            },
            SkyKind::Wyvern => "Backgrounds/Ambience/Wyvern",
            SkyKind::Airship => "Backgrounds/Ambience/FlyingShip",
            SkyKind::AirBalloon => match self.variant {
                0 => "Backgrounds/Ambience/AirBalloons_Large",
                _ => "Backgrounds/Ambience/AirBalloons_Small",
            },
            SkyKind::Eoc(EocVariant::Eyeball) => "Backgrounds/Ambience/EOC",
            SkyKind::Eoc(EocVariant::Eos) => match self.texture_tier() {
                1 => "Backgrounds/Ambience/EOS1",
                2 => "Backgrounds/Ambience/EOS2",
                _ => "Backgrounds/Ambience/EOS3",
            },
            SkyKind::Eoc(EocVariant::Crimera) => match self.texture_tier() {
                1 => "Backgrounds/Ambience/Crimera1",
                2 => "Backgrounds/Ambience/Crimera2",
                _ => "Backgrounds/Ambience/Crimera3",
            },
            SkyKind::Meteor => "Backgrounds/Ambience/Meteor",
            SkyKind::BoneSerpent => "Backgrounds/Ambience/BoneSerpant",
        }
    }

    /// The EOC depth tier (`:1183-1191`/`:1207-1215`):
    /// `3`, demoted at depth <= 6 and <= 5.
    fn texture_tier(&self) -> u8 {
        if self.depth <= 5.0 {
            1
        } else if self.depth <= 6.0 {
            2
        } else {
            3
        }
    }

    /// `Helper_GetOpacityWithAccountingForOceanWaterLine` (`AmbientSky.cs:76-85`):
    /// `1 - GetLerpValue(yScreen - 10, yScreen - 2, (GetDrawPositionByDepth()
    /// - Main.Camera.UnscaledPosition).Y + SourceRectangle.Height / 2,
    /// clamped) * OceanOpacity`.
    fn ocean_water_line_factor(&self, ctx: &SkyDrawCtx, source_height: f32) -> f32 {
        let (y_screen_position, ocean_opacity) = ctx.ocean_line.get();
        if ocean_opacity == 0.0 {
            return 1.0;
        }
        let depth = self.depth;
        let draw_pos =
            ctx.camera + (self.position - ctx.camera) * Vec2::new(1.0 / depth, 0.9 / depth);
        let top_left = ctx.camera - ctx.screen * 0.5 / ctx.zoom;
        // `int num = SourceRectangle.Height / 2;` (integer division).
        let num = ((source_height as i32) / 2) as f32;
        let t = (draw_pos.y - top_left.y) + num;
        let lerp_value = lerp_clamped(y_screen_position - 10.0, y_screen_position - 2.0, t)
            * ocean_opacity;
        1.0 - lerp_value
    }

    /// The `GetColor` overrides (`AmbientSky.cs`): the returned RGBA is the
    /// lerped/opacity-scaled colour *before* the `x Main.atmo` the shared
    /// draw applies. `ctx.color_of_the_skies` is `Main.ColorOfTheSkies`;
    /// `source_height` is `SourceRectangle.Height` of the drawn frame.
    fn draw_color(&self, ctx: &SkyDrawCtx, source_height: f32) -> [f32; 4] {
        let sky = ctx.color_of_the_skies;
        let opacity = self.opacity * self.final_opacity_multiplier;
        match self.kind {
            // `:869-872`: `Lerp(White, Gray, Depth/15) * opacity * mult *
            // Helper_GetOpacityWithAccountingForBackgroundsOff` — the hellbat
            // is invisible with backgrounds off. (`Color.Gray` = 128.)
            SkyKind::HellBat => {
                let t = (self.depth / 15.0).clamp(0.0, 1.0);
                let on = if ctx.background_enabled { 1.0 } else { 0.0 };
                let gray = 128.0 / 255.0;
                let ch = (1.0 + (gray - 1.0) * t) * opacity * on;
                [ch, ch, ch, opacity * on]
            }
            // `:656-659`: the gastropod glows — `Lerp(bg,
            // Colors.AmbientNPCGastropodLight (102, 0, 63), BrightnessLerper)
            // * opacity * mult`, with no ocean-line term.
            SkyKind::Gastropod => {
                let t = self.brightness_lerper;
                let light = [102.0 / 255.0, 0.0, 63.0 / 255.0];
                [
                    (sky[0] + (light[0] - sky[0]) * t) * opacity,
                    (sky[1] + (light[1] - sky[1]) * t) * opacity,
                    (sky[2] + (light[2] - sky[2]) * t) * opacity,
                    opacity,
                ]
            }
            // The `FadingSkyEntity` base (`:165-168`): `Lerp(bg, White,
            // BrightnessLerper) * Opacity * FinalOpacityMultiplier *
            // Helper_GetOpacityWithAccountingForOceanWaterLine()` (`:76-85`).
            // The per-type overrides that only scale (`:332-335` pegasus [6],
            // `:381-386` vulture, `:554-557` seagulls [4], `:985-988` bats,
            // `:1196-1199` crimera [8], `:1220-1223` EOS [1]) fold their
            // `bgAlphaFrontLayer` multiplier in here.
            kind => {
                let t = self.brightness_lerper;
                let ocean = self.ocean_water_line_factor(ctx, source_height);
                let mut rgba = [
                    (sky[0] + (1.0 - sky[0]) * t) * opacity * ocean,
                    (sky[1] + (1.0 - sky[1]) * t) * opacity * ocean,
                    (sky[2] + (1.0 - sky[2]) * t) * opacity * ocean,
                    opacity * ocean,
                ];
                let bg = ctx.bg_alpha_front;
                let multiplier = match kind {
                    SkyKind::Pegasus => bg[6],
                    SkyKind::Vulture => bg[2].max(bg[5].max(bg[14].max(bg[13]))),
                    SkyKind::Seagulls => bg[4],
                    SkyKind::Bats => bg[3].max(bg[0].max(bg[10].max(bg[11].max(bg[12])))),
                    SkyKind::Eoc(EocVariant::Crimera) => bg[8],
                    SkyKind::Eoc(EocVariant::Eos) => bg[1],
                    _ => 1.0,
                };
                for c in &mut rgba {
                    *c *= multiplier;
                }
                rgba
            }
        }
    }
}

/// `SkyManager.DrawDepthRange`'s semantics on the port's surface pass: draw
/// every entity with `Depth in (min_depth, last]`, then move the tracker down
/// (`SkyManager.cs:53-60`). A call with `min_depth >= *last` no-ops — exactly
/// the stale-parallax no-op of `Main.cs:54136`/`:61302`.
pub(crate) fn draw_range_min(
    r: &mut tr_render::SpriteRenderer,
    entities: &[SkyEntity],
    lookups: &crate::assets::Lookups,
    ctx: &SkyDrawCtx,
    min_depth: f32,
    last: &mut f32,
) {
    if *last <= min_depth {
        return;
    }
    draw_depth_range(r, entities, lookups, ctx, min_depth, *last);
    *last = min_depth;
}

/// `SkyManager.DrawRemainingDepth` (`SkyManager.cs:70-75`): flush everything
/// below the tracker (`Main.cs:59626`).
pub(crate) fn draw_range_remaining(
    r: &mut tr_render::SpriteRenderer,
    entities: &[SkyEntity],
    lookups: &crate::assets::Lookups,
    ctx: &SkyDrawCtx,
    last: &mut f32,
) {
    draw_depth_range(r, entities, lookups, ctx, f32::NEG_INFINITY, *last);
    *last = f32::NEG_INFINITY;
}

/// `AmbientSky.Draw` (`:1402-1414`) then `CommonDraw` (`:59-69`): the depth
/// cull, the `(1/Depth, 0.9/Depth)` parallax about the view centre, the
/// `depthScale / Depth` scale with the manager's `depthScale = 3` (`:1412`),
/// the centred origin and the `GetColor * Main.atmo` colour.
fn draw_depth_range(
    r: &mut tr_render::SpriteRenderer,
    entities: &[SkyEntity],
    lookups: &crate::assets::Lookups,
    ctx: &SkyDrawCtx,
    min_depth: f32,
    max_depth: f32,
) {
    for e in entities {
        if e.depth <= min_depth || e.depth > max_depth {
            continue;
        }
        let Some(sheet) = lookups.ambience.get(e.sheet_name()) else {
            continue;
        };
        // The `Draw` overrides' `depthScale - x` arguments (`:440` pixie and
        // `:663` gastropod at -0.1, `:561` seagull at -1.5; the rest use the
        // manager's 3, `:1412`).
        let depth_scale = match e.kind {
            SkyKind::Seagulls => 1.5,
            SkyKind::PixiePosse | SkyKind::Gastropod => 2.9,
            _ => 3.0,
        };
        // `GetDrawPositionByDepth` (`:71-74`).
        let depth = e.depth;
        let parallax = Vec2::new(1.0 / depth, 0.9 / depth);
        let draw_pos = ctx.camera + (e.position - ctx.camera) * parallax;
        // The sprite's screen-space centre: the batch position is
        // `drawPos - Main.Camera.UnscaledPosition` (`:67`) - the unscaled
        // top-left of the view is `camera - screen*0.5/zoom`.
        let top_left = ctx.camera - ctx.screen * 0.5 / ctx.zoom;
        let centre = (draw_pos - top_left) * ctx.zoom;
        // `scale: depthScale / Depth` on the source frame; the frame is row
        // `frame` of the 1xN grid (`SourceRectangle`, `:34`).
        let scale = depth_scale / depth;
        // `SpriteFrame.GetSourceRectangle` (`SpriteFrame.cs:72-77`): the row
        // origin advances by the full `texture.Height / RowCount` stride, but
        // the drawn height subtracts `PaddingY = 2` unless `RowCount == 1`
        // (`AmbientSky.cs:34`). The UV V extent follows the padding-stripped
        // height, not the full stride.
        let stride_h = sheet.h / sheet.frames as f32;
        let frame_h = if sheet.frames != 1 {
            stride_h - 2.0
        } else {
            stride_h
        };
        let rows = sheet.frames as f32;
        let v0 = sheet.uv[1] + (sheet.uv[3] - sheet.uv[1]) * (e.frame as f32 / rows);
        let frame_uv = [
            sheet.uv[0],
            v0,
            sheet.uv[2],
            v0 + (sheet.uv[3] - sheet.uv[1]) * (frame_h / sheet.h),
        ];
        // The sprite-batch transform carries the zoom, so the on-screen size
        // is `source * scale * zoom` (the batch position mapping above is the
        // same transform).
        let size = [sheet.w * scale * ctx.zoom, frame_h * scale * ctx.zoom];
        // `color: GetColor(Main.ColorOfTheSkies) * Main.atmo` (`:64`).
        let mut color = e.draw_color(ctx, frame_h);
        for c in &mut color {
            *c *= ctx.atmo;
        }
        // The flip swaps the UV horizontally (the `SpriteEffects` port the
        // cloud pass uses).
        let uv = if e.flip {
            [frame_uv[2], frame_uv[1], frame_uv[0], frame_uv[3]]
        } else {
            frame_uv
        };
        crate::render::bg::push_screen_rot(
            r,
            ctx.camera,
            ctx.zoom,
            ctx.screen,
            centre.to_array(),
            size,
            uv,
            color,
            e.rotation,
        );
    }
}
