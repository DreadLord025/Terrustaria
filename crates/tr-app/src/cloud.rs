//! The live cloud field — `Terraria.Cloud` (`Cloud.cs:9-456`) ported 1:1:
//! the 200-slot pool, `addCloud`'s spawn recipe in its exact RNG order, the
//! per-tick `Update` (wind drift, alpha ramps, rotation jitter, retire bounds),
//! `UpdateClouds`' bubble pass + spawn/kill balance, `UpdateCloudParallax`'s
//! camera-delta shift and `resetClouds`. Also the two `Main` walkers that feed
//! it: `updateCloudLayer` (`Main.cs:13443-13500`, the `cloudBGActive` state
//! machine) and `UpdateWeather`'s `numCloudsTemp` walk (`Main.cs:60592-60672`).
//!
//! RNG: `Cloud.rand` is a PRIVATE static `UnifiedRandom` (`Cloud.cs:35`,
//! `:447-450`) — separate from `Main.rand`. The C# seeds it with OS entropy
//! (`new UnifiedRandom()`); the port pins it to the world seed (the
//! `make_stars` precedent) so sessions stay deterministic. The `Main.rand`
//! draws of `updateCloudLayer`/the `numClouds` walk run outside every
//! `SwapRandom` block (`Main.DoUpdate`: `updateCloudLayer` `:17501`, the
//! `UpdateWeather` walk `:17503-17506`, `Cloud.UpdateClouds` `:17529`; all
//! before `DoUpdateInWorld` `:18006-18014`, whose `SwapRandom` is at `:18012`),
//! so the caller passes the bare-stream stand-in (`NamedRngs::global`).
//!
//! Draw side: `render/sky.rs`'s three `DrawClouds_*` passes consume this pool
//! (`Main.cs:61002-61382` + `NextHorizonRenderer.DrawCloud`
//! `GameContent/Drawing/NextHorizonRenderer.cs:246-257`);
//! W4-g69 wired them plus the tick glue — `updateCloudLayer`/the numClouds
//! tail/`UpdateClouds` ride `world_sim::weather::update_world_tick`,
//! `UpdateCloudParallax` + the `DrawBG` `resetClouds` latch ride the draw head
//! (`app/frame/draw.rs`).

use glam::Vec2;
use tr_core::{UnifiedRandom, World};

use crate::assets;

/// `Main.cloud[200]` (`Main.cs:66843`).
pub(crate) const CLOUD_SLOTS: usize = 200;

/// `CloudID.Sets.RareClouds_Normal` (`CloudID.cs:11-15`).
const RARE_NORMAL: [i32; 20] = [
    22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
];
/// `CloudID.Sets.RareClouds_Celebration` (`CloudID.cs:17-21`).
const RARE_CELEBRATION: [i32; 16] = [
    22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 41,
];

/// One `Cloud` (`Cloud.cs:11-33`). `width`/`height` are the `(int)(tex * scale)`
/// caches `addCloud`/`Update` maintain — the spawn-time overlap rejection reads
/// the OLD-type sizes (`Cloud.cs:84-85` runs before the type roll), kept verbatim.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cloud {
    pub position: Vec2,
    pub scale: f32,
    pub rotation: f32,
    pub r_speed: f32,
    /// `Cloud.sSpeed` — set to 0 at spawn, never read elsewhere in the C#.
    pub s_speed: f32,
    pub active: bool,
    /// `SpriteEffects.FlipHorizontally` (`Cloud.cs:88-91`).
    pub flip: bool,
    pub kind: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: f32,
    pub kill: bool,
}

/// The cross-system inputs the C# reads off `Main`/`NPC`/`WorldGen` statics.
#[derive(Clone, Copy)]
pub(crate) struct CloudEnv {
    /// `Main.screenWidth`/`screenHeight`.
    pub screen: Vec2,
    /// `Main.windSpeedCurrent`.
    pub wind_speed_current: f32,
    /// `Main.player[Main.myPlayer].velocity.X` (`Cloud.cs:95`).
    pub player_vx: f32,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `Main.netMode` (`0` single-player, `1` client, `2` host/server):
    /// `Cloud.addCloud`/`Cloud.UpdateClouds` return early on `2`
    /// (`Cloud.cs:62-65`, `:252-255`). [`CloudEnv::gather`] leaves it at `0`
    /// (the world carries no role); net callers set it from
    /// `bug_net::app_net_mode` (`NetRole::Host => 2`, `Client => 1`).
    pub net_mode: i32,
    /// `Main.dayRate`.
    pub day_rate: i32,
    /// `Main.cloudAlpha` — the RAW intensity (can exceed 1), not the clamped
    /// visual value.
    pub cloud_alpha: f32,
    /// `Main.bgAlphaFrontLayer[4]` — the ocean front layer (`Cloud.cs:393`).
    pub bg_alpha_front_4: f32,
    /// `Main.dontStarveWorld` / `Main.tenthAnniversaryWorld` (`Cloud.cs:140`).
    pub dont_starve: bool,
    pub tenth_anniversary: bool,
    /// `NPC.downedBoss1/2/3`, `WorldGen.crimson`, `Main.hardMode` — the
    /// `RollRareCloud` gates (`Cloud.cs:192-221`).
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    pub crimson: bool,
    pub hard_mode: bool,
    /// The drunk-menu type override's flags (`Cloud.cs:352-392`):
    /// `WorldGen.drunkWorldGenText && Main.gameMenu` gates the whole arm.
    /// A07-0045: all four are GENERATION-only (`drunkWorldGenText` is cleared
    /// in `WorldGen.Finish` `WorldGen.cs:22721`, the `*WorldGen` statics in
    /// `GenerateWorld`'s finally `:11123-11130`), so [`CloudEnv::gather`]
    /// leaves them `false` and the loading screen fills them with
    /// [`CloudEnv::with_gen_flags`].
    pub drunk_world_text: bool,
    pub dont_starve_gen: bool,
    pub get_good_gen: bool,
    pub only_shimmer_ocean: bool,
}

impl CloudEnv {
    /// Gather the world-side flags; the caller supplies the live per-tick
    /// values. `WorldGen.crimson` reads the world evil type (`World.crimson`,
    /// W4-g69 — persisted in the `.wld` flags block + the `.trwld` v18 tail);
    /// `NPC.downedBoss2` folds to `downed_eow`, which covers BOTH orb bosses
    /// (the EoW and the Brain share the flag — `world_sim/npcs.rs`'s death
    /// hooks, `NPC.cs:79443-79458`'s shared case 13/14/15/266). The
    /// drunk-menu arm (`Cloud.cs:352-392`) is NOT fed here: it keys on the
    /// generation-only `WorldGen` statics (A07-0045, see
    /// [`CloudEnv::with_gen_flags`]), so the four fields start `false`.
    pub(crate) fn gather(
        world: &World,
        screen: Vec2,
        wind_speed_current: f32,
        player_vx: f32,
        game_menu: bool,
        day_rate: i32,
        cloud_alpha: f32,
        bg_alpha_front_4: f32,
    ) -> Self {
        use tr_core::seeds::SeedFlags;
        Self {
            screen,
            wind_speed_current,
            player_vx,
            game_menu,
            net_mode: 0,
            day_rate,
            cloud_alpha,
            bg_alpha_front_4,
            dont_starve: world.seeds.contains(SeedFlags::DONT_STARVE),
            tenth_anniversary: world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY),
            downed_boss1: world.downed_eoc,
            downed_boss2: world.downed_eow,
            downed_boss3: world.downed_skeletron,
            crimson: world.crimson,
            hard_mode: world.hard_mode,
            // A07-0045 / `Cloud.cs:352-392`: the drunk-menu type override
            // reads generation-only `WorldGen` statics (`drunkWorldGenText`,
            // `dontStarveWorldGen`, `getGoodWorldGen`) — false outside the
            // world-gen job; persisted seed flags never drive it.
            drunk_world_text: false,
            dont_starve_gen: false,
            get_good_gen: false,
            only_shimmer_ocean: false,
        }
    }

    /// A07-0045 / `Cloud.cs:352-392`: the drunk-menu type override's inputs
    /// are the generation-only `WorldGen` statics — `drunkWorldGenText`
    /// (`= drunkWorldGen` in `WorldGen.Reset`, `WorldGen.cs:11164`; cleared in
    /// `Finish`, `:22721`), `dontStarveWorldGen` and `getGoodWorldGen`
    /// (cleared in `GenerateWorld`'s finally, `:11123-11130`) — plus
    /// `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`), reached only
    /// inside the `drunkWorldGenText` gate. `gen` is the running generation
    /// job's flags: the loading screen passes it, every other caller is empty
    /// so a persisted DRUNK / DONT_STARVE / FOR_THE_WORTHY world keeps normal
    /// cloud types.
    pub(crate) fn with_gen_flags(mut self, flags: tr_core::seeds::SeedFlags) -> Self {
        use tr_core::seeds::SeedFlags;
        self.drunk_world_text = flags.contains(SeedFlags::DRUNK);
        self.dont_starve_gen = flags.contains(SeedFlags::DONT_STARVE);
        self.get_good_gen = flags.contains(SeedFlags::FOR_THE_WORTHY);
        self.only_shimmer_ocean = crate::audio::shimmer_ocean_generation(flags);
        self
    }
}

/// `TextureAssets.Cloud[type].Width()/Height()` — the port's decoded sheet
/// sizes; a missing sheet (headless lookups) reads 0×0.
fn tex_size(lookups: &assets::Lookups, kind: i32) -> (f32, f32) {
    lookups
        .clouds
        .get(kind.max(0) as usize)
        .and_then(|t| t.as_ref())
        .map(|t| (t.w, t.h))
        .unwrap_or((0.0, 0.0))
}

/// `Cloud.GetParallax` (`Cloud.cs:326-348`) — verbatim, including the DOUBLE
/// compare on the 1.15 bucket edge (`(double)scale <= 1.15`): a float 1.15f
/// promotes to 1.14999997… which is `<= 1.15`, so scale 1.15f lands in the
/// middle bucket here while `DrawClouds_Closest`'s FLOAT `>= 1.15f` also
/// claims it — the C# draws such a cloud twice, kept.
pub(crate) fn cloud_parallax(scale: f32) -> f32 {
    let (num, num2) = if scale < 1.0 {
        (0.07, (scale + 0.15 + 1.0) / 2.0)
    } else if (scale as f64) <= 1.15 {
        (0.19, scale - 0.075)
    } else {
        (0.23, scale - 0.15 - 0.075)
    };
    num * (num2 * num2)
}

/// The three `DrawClouds_*` bucket gates, verbatim:
/// distant `scale < 1f` (`Main.cs:61375`), closer `(double)scale < 1.15 &&
/// scale >= 1f` (`:61351`), closest `scale >= 1.15f` (`:61331`).
pub(crate) fn cloud_in_bucket(scale: f32, pass: u8) -> bool {
    match pass {
        1 => scale < 1.0,
        2 => (scale as f64) < 1.15 && scale >= 1.0,
        _ => scale >= 1.15,
    }
}

/// `Cloud.cloudColor` (`Cloud.cs:231-243`): every channel (alpha included) is
/// `(byte)(float)(int)((float)(int)bg * min(scale*Alpha, 1))` — the XNA byte
/// truncation, the `render/gore.rs` convention.
pub(crate) fn cloud_color(scale: f32, alpha: f32, bg: [u8; 4]) -> [u8; 4] {
    let mut num = scale * alpha;
    if num > 1.0 {
        num = 1.0;
    }
    let ch = |c: u8| ((c as f32 * num) as i32) as u8;
    [ch(bg[0]), ch(bg[1]), ch(bg[2]), ch(bg[3])]
}

/// `NextHorizonRenderer.OriginalColorsForCloud` (`NextHorizonRenderer.cs:259-268`):
/// the distant pass pulls red/green down through the same byte cast.
pub(crate) fn original_colors_for_cloud(color: &mut [u8; 4], scale: f32, pass: u8) {
    if pass == 1 {
        let num = scale * 0.8;
        let num2 = (scale + 1.0) / 2.0 * 0.9;
        color[0] = ((color[0] as f32 * num) as i32) as u8;
        color[1] = ((color[1] as f32 * num2) as i32) as u8;
    }
}

/// The live pool + the `Main` cloud-count statics that drive it.
pub(crate) struct CloudField {
    /// `Main.cloud[200]`.
    pub slots: [Cloud; CLOUD_SLOTS],
    /// `Cloud.rand` (`Cloud.cs:35`) — the private static stream, pinned to the
    /// world seed (module doc).
    pub rand: UnifiedRandom,
    /// `Cloud.lastCameraCenter` (`Cloud.cs:37`).
    last_camera_center: Option<Vec2>,
    /// `Main.numClouds` (`Main.cs:1358`) — init 200. The C# sets it from
    /// worldgen (`WorldGen.cs:7720` `genRand.Next(10, 200)`) and restores it
    /// from the save (`WorldFile.cs:2171`); the port seeds the live field from
    /// `World.num_clouds` on install (`app/mod.rs`, a17-cld-01-2) and from the
    /// save in [`CloudField::load_from_world`]; the ctor's 200 is only the
    /// pre-install default.
    pub num_clouds: i32,
    /// `Main.numCloudsTemp` (`Main.cs:1360`).
    pub num_clouds_temp: i32,
    /// `Main.weatherCounter` (`Main.cs:1356`) — the jump cadence. The ctor's
    /// 0 is only the static default; [`CloudField::arm_weather_counter`] runs
    /// the world-load re-arm (`WorldFile.cs:777`) before the first tick.
    pub weather_counter: i32,
    /// `Main.cloudBGActive` (`Main.cs:551`) — the overcast state machine's
    /// value: >0 active (≥1 while the deck shows), <0 the cooldown climb.
    pub cloud_bg_active: f32,
    /// `Main.resetClouds` (`Main.cs:1380`, set at `:66845`, consumed by
    /// `DrawBG` `:63980-63984`).
    pub reset_pending: bool,
}

impl CloudField {
    pub(crate) fn new(world_seed: u64) -> Self {
        Self {
            slots: [Cloud::default(); CLOUD_SLOTS],
            rand: UnifiedRandom::new((world_seed ^ 0x434C_4F55) as i32),
            last_camera_center: None,
            num_clouds: 200,
            num_clouds_temp: 200,
            weather_counter: 0,
            cloud_bg_active: 0.0,
            reset_pending: true,
        }
    }

    /// `WorldFile.LoadWorld`'s weather re-arm (`WorldFile.cs:777`):
    /// `Main.weatherCounter = WorldGen.genRand.Next(3600, 18000)`. `genRand` is
    /// the bare `Main.rand` (`WorldGen.cs:4349`) and `LoadWorld` runs outside
    /// every `SwapRandom`, so the caller passes the port's bare-`Main.rand`
    /// stand-in (`NamedRngs::global`, A09-0072). It must NOT advance the cloud
    /// deck's own `rand` (whose draws the frame witnesses pin). Without this
    /// the counter starts 0, the first `UpdateClouds` tick decrements to −1 and
    /// runs the 1–3-minute jump (`Main.cs:60647-60671`) on frame 1.
    pub(crate) fn arm_weather_counter(&mut self, rng: &mut UnifiedRandom) {
        self.weather_counter = rng.next_range(3600, 18000);
    }

    /// `WorldFile.cs:2168-2173`: on load the C# derives `cloudBGAlpha` from
    /// the saved `cloudBGActive`, then **re-rolls** the countdown
    /// (`-genRand.Next(8640, 86400)`), reads `numClouds` and copies
    /// `windSpeedTarget` into `windSpeedCurrent`. The port's live cloud machine
    /// is this field (not `World`), so without this it started with the
    /// ctor's `num_clouds = 200` and the saved `numClouds` was dead (D5-15).
    /// The saved `cloudBGActive` feeds `Main.cloudBGAlpha` in the C# — the
    /// port's alpha is `rain::Rain::cloud_bg`, seeded from the same saved
    /// value on the install path (`app/mod.rs`, a17-cld-01-3); the countdown
    /// below is always re-rolled, exactly like `:2170`.
    ///
    /// The re-roll is a `LoadWorldFlags` draw: `WorldGen.genRand` is the bare
    /// `Main.rand` (`WorldGen.cs:4349`) and the load runs outside every
    /// `SwapRandom`, so `rng` is the caller's `NamedRngs::global()` (A09-0072).
    /// It precedes `LoadChests`' prefix re-rolls; the `:777` `weatherCounter`
    /// tail draw is the separate [`CloudField::arm_weather_counter`] roll.
    pub(crate) fn load_from_world(&mut self, world: &World, rng: &mut UnifiedRandom) {
        // a17-cld-01-1: honour the saved `numClouds` unconditionally —
        // `WorldFile.cs:2171` reads it as-is (`Main.numClouds = reader.ReadInt16()`),
        // so a legal saved 0 must stay 0 (clear sky). The old `> 0` guard
        // swallowed it. A fresh world now carries `RandomizeWeather`'s
        // `Next(10, 200)` roll on `World.num_clouds` (a17-cld-01-2), so the
        // guard is no longer needed to paper over the pre-stamp zero; only a
        // pre-v23 `.trwld` (no such field in the file, `save.rs` default 0)
        // now loads an empty deck instead of 200.
        self.num_clouds = world.num_clouds;
        // `Main.numCloudsTemp` is NOT assigned by `WorldFile.LoadWorld` — the
        // C# leaves it at the static ctor default 200 (`Main.cs:1360`) until
        // the `UpdateWeather` walk runs, so the load must not copy the saved
        // `numClouds` into it (the old copy started the walk off the saved
        // value instead of the default).
        // `:2169`: the C# turns the saved `cloudBGActive` into
        // `Main.cloudBGAlpha` (1 for an active bank, else 0) and ramps it in
        // `DrawSurfaceBG` (`Main.cs:61027-61042`). The port's alpha lives on
        // `Rain` (`rain::Rain::cloud_bg`); the install path seeds it from
        // `World.cloud_bg_active` (`app/mod.rs`, a17-cld-01-3). The
        // `cloud_bg_active` written below is only the re-rolled countdown,
        // exactly like `:2170`.
        self.cloud_bg_active = -rng.next_range(8640, 86400) as f32; // `:2170`
        self.reset_pending = true; // `Cloud.resetClouds` (`:762`)
    }

    /// `Cloud.resetClouds` (`Cloud.cs:39-58`). The caller applies the
    /// `Main.windSpeedCurrent = Main.windSpeedTarget` head (`:43`) on the
    /// `Wind` before calling. The `cloud[j].Alpha = 1` loop indexes `j`, NOT
    /// the slot `addCloud` picked — verbatim quirk; the final loop sets every
    /// slot's Alpha anyway.
    pub(crate) fn reset_clouds(&mut self, env: &CloudEnv, lookups: &assets::Lookups) {
        for c in self.slots.iter_mut() {
            c.active = false;
        }
        for j in 0..(self.num_clouds.max(0) as usize).min(CLOUD_SLOTS) {
            self.add_cloud(env, lookups);
            self.slots[j].alpha = 1.0;
        }
        for c in self.slots.iter_mut() {
            c.alpha = 1.0;
        }
    }

    /// `Cloud.addCloud` (`Cloud.cs:60-182`) — the spawn recipe in its exact
    /// RNG order, short-circuits included. The `netMode == 2` head
    /// (`Cloud.cs:62-65`) is the host/server role (`CloudEnv::net_mode`).
    pub(crate) fn add_cloud(&mut self, env: &CloudEnv, lookups: &assets::Lookups) {
        // `:62-65`: the host/server never spawns clouds (nor draws rand).
        if env.net_mode == 2 {
            return;
        }
        // `:66-78`: first inactive slot.
        let Some(num) = self.slots.iter().position(|c| !c.active) else {
            return;
        };
        let c = &mut self.slots[num];
        c.kill = false;
        c.r_speed = 0.0;
        c.s_speed = 0.0;
        // `:82-83`.
        c.scale = self.rand.next_range(70, 131) as f32 * 0.01;
        c.rotation = self.rand.next_range(-10, 11) as f32 * 0.01;
        // `:84-85`: the OLD type's sizes (the type roll comes later).
        let (w0, h0) = tex_size(lookups, c.kind);
        c.width = (w0 * c.scale) as i32;
        c.height = (h0 * c.scale) as i32;
        c.alpha = 0.0;
        c.flip = false;
        // `:88-91`.
        if self.rand.next_max(2) == 0 {
            c.flip = true;
        }
        // `:92-106`: the spawn-side margins from the effective wind.
        let mut num2 = env.wind_speed_current;
        if !env.game_menu {
            num2 = env.wind_speed_current - env.player_vx * 0.1;
        }
        let mut num3 = 0;
        let mut num4 = 0;
        if num2 > 0.0 {
            num3 -= 200;
        }
        if num2 < 0.0 {
            num4 += 200;
        }
        // `:107-108`.
        let num5 = 300;
        let x = self
            .rand
            .next_range(num3 - num5, env.screen.x as i32 + num4 + num5) as f32;
        c.alpha = 0.0;
        // `:110-114`.
        c.position.y = self.rand.next_range(
            (-env.screen.y * 0.25) as i32,
            (env.screen.y * 0.15) as i32,
        ) as f32;
        if self.rand.next_max(3) == 0 {
            c.position.y -= self.rand.next_max((env.screen.y * 0.1) as i32) as f32;
        }
        // `:115`.
        c.kind = self.rand.next_max(4);
        // `:116-127`: the rain-cloud branch — dark storm types 18..21 while
        // raining (`cloudAlpha > 0`, 3-in-4) or overcast (`cloudBGActive >= 1`,
        // coin flip). The second clause's draw only happens when the first
        // short-circuits false — verbatim.
        if (env.cloud_alpha > 0.0 && self.rand.next_max(4) != 0)
            || (self.cloud_bg_active >= 1.0 && self.rand.next_max(2) == 0)
        {
            c.kind = self.rand.next_range(18, 22);
            if (c.scale as f64) >= 1.15 {
                c.position.y -= 150.0;
            }
            if c.scale >= 1.0 {
                c.position.y -= 150.0;
            }
        } else if self.cloud_bg_active <= 0.0
            && env.cloud_alpha == 0.0
            && c.scale < 1.0
            && c.position.y < -env.screen.y * 0.15
            && (self.num_clouds as f64) <= 80.0
        {
            // `:128-131`: high wisps on a clear sky.
            c.kind = self.rand.next_range(9, 14);
        } else if (((c.scale as f64) < 1.15 && c.position.y < -env.screen.y * 0.3)
            || ((c.scale as f64) < 0.85 && c.position.y < env.screen.y * 0.15))
            && ((self.num_clouds as f64) > 70.0 || self.cloud_bg_active >= 1.0)
        {
            // `:132-135`: the whole condition (count gate included) is one
            // C# `else if` — a failed count gate FALLS THROUGH to branch 4.
            // No draws in the condition, so the grouping is RNG-equivalent.
            c.kind = self.rand.next_range(4, 9);
        } else if c.position.y > -env.screen.y * 0.15
            && self.rand.next_max(2) == 0
            && (self.num_clouds as f64) > 20.0
        {
            // `:136-139`: low cumulus; the coin is drawn BEFORE the count gate.
            c.kind = self.rand.next_range(14, 18);
        }
        // `:140-147`: the rare-cloud rolls (the anniversary extra roll only
        // when the first missed).
        let rare_odds = if env.dont_starve || env.tenth_anniversary {
            25
        } else {
            150
        };
        if self.rand.next_max(rare_odds) == 0 {
            c.kind = roll_rare_cloud(&mut self.rand, env);
        } else if env.tenth_anniversary && self.rand.next_max(3) == 0 {
            c.kind = roll_rare_cloud(&mut self.rand, env);
        }
        // `:148-159`.
        if (c.scale as f64) > 1.2 {
            c.position.y += 100.0;
        }
        if (c.scale as f64) > 1.3 {
            c.scale = 1.3;
        }
        if (c.scale as f64) < 0.7 {
            c.scale = 0.7;
        }
        // `:160-169`.
        c.active = true;
        c.position.x = x;
        if c.position.x > env.screen.x + 400.0 {
            c.alpha = 1.0;
        }
        let (tw, _) = tex_size(lookups, c.kind);
        if c.position.x + tw * c.scale < -400.0 {
            c.alpha = 1.0;
        }
        // `:170-177`: the spawn-time overlap rejection against the OTHER
        // active slots, using the old-type width/height caches. XNA
        // `Rectangle.Intersects` is strict overlap on both axes.
        let rect = (c.position.x as i32, c.position.y as i32, c.width, c.height);
        for j in 0..CLOUD_SLOTS {
            if num != j && self.slots[j].active {
                let o = &self.slots[j];
                let intersects = rect.0 < o.position.x as i32 + o.width
                    && (o.position.x as i32) < rect.0 + rect.2
                    && rect.1 < o.position.y as i32 + o.height
                    && (o.position.y as i32) < rect.1 + rect.3;
                if intersects {
                    self.slots[num].active = false;
                }
            }
        }
    }

    /// `Cloud.UpdateClouds` (`Cloud.cs:250-301`): the per-slot update + alive
    /// count, the two-neighbour bubble pass (note `j > 1`, not `j > 0` —
    /// verbatim), then ONE add or ONE kill-mark per tick to track `numClouds`.
    /// The `netMode == 2` head (`Cloud.cs:252-255`) skips it on a host/server.
    pub(crate) fn update_clouds(&mut self, env: &CloudEnv, lookups: &assets::Lookups) {
        // `:252-255`: the host/server skips the update and its rand draws.
        if env.net_mode == 2 {
            return;
        }
        let mut num = 0;
        for i in 0..CLOUD_SLOTS {
            if self.slots[i].active {
                self.update_one(i, env, lookups);
                if !self.slots[i].kill {
                    num += 1;
                }
            }
        }
        // `:260-277`: the scale-ordering bubble pass.
        for j in 0..CLOUD_SLOTS {
            if self.slots[j].active {
                if j > 1
                    && (!self.slots[j - 1].active
                        || (self.slots[j - 1].scale as f64)
                            > (self.slots[j].scale as f64) + 0.02)
                {
                    self.slots.swap(j - 1, j);
                }
                if j < CLOUD_SLOTS - 1
                    && (!self.slots[j].active
                        || (self.slots[j + 1].scale as f64)
                            < (self.slots[j].scale as f64) - 0.02)
                {
                    self.slots.swap(j + 1, j);
                }
            }
        }
        // `:278-292`.
        if num < self.num_clouds {
            self.add_cloud(env, lookups);
        } else if num > self.num_clouds {
            let mut num2 = self.rand.next_max(num) as usize;
            let mut num3 = 0;
            while self.slots[num2].kill && num3 < 100 {
                num3 += 1;
                num2 = self.rand.next_max(num) as usize;
            }
            self.slots[num2].kill = true;
        }
    }

    /// `Cloud.lastCameraCenter = null` (`Main.cs:64275`,
    /// `BlackFadeCameraTeleport`): the next draw's parallax delta starts from
    /// the teleport destination instead of the old camera.
    pub(crate) fn reset_camera_center(&mut self) {
        self.last_camera_center = None;
    }

    /// `Cloud.UpdateCloudParallax` (`Cloud.cs:303-324`): each active cloud
    /// shifts against the camera's X delta by its own `GetParallax` fraction.
    /// Runs per draw, right after the camera update (`Main.cs:61832-61833`).
    pub(crate) fn update_parallax(&mut self, center: Vec2) {
        let mut num = 0.0;
        if let Some(last) = self.last_camera_center {
            num = center.x - last.x;
        }
        self.last_camera_center = Some(center);
        if num == 0.0 {
            return;
        }
        for c in self.slots.iter_mut() {
            if c.active {
                c.position.x -= num * cloud_parallax(c.scale);
            }
        }
    }

    /// `Cloud.Update` (`Cloud.cs:350-455`) for one slot — verbatim order:
    /// the drunk-menu type override, the bucket-edge nudges, the wind drift,
    /// the ocean kill, the alpha ramps, the retire bounds, the rotation
    /// jitter draw, the clamps, the size caches, the cirrus storm kill.
    fn update_one(&mut self, i: usize, env: &CloudEnv, lookups: &assets::Lookups) {
        let c = &mut self.slots[i];
        // `:352-392`: the drunk-world menu override (inert in-world).
        if env.drunk_world_text && env.game_menu {
            if env.only_shimmer_ocean {
                c.kind = 29;
            } else if env.dont_starve_gen {
                c.kind = if (c.scale as f64) < 0.7 {
                    40
                } else if (c.scale as f64) < 0.8 {
                    39
                } else if (c.scale as f64) < 0.9 {
                    38
                } else {
                    37
                };
            } else if env.get_good_gen {
                c.kind = if (c.scale as f64) < 0.8 { 25 } else { 26 };
            } else {
                c.kind = 28;
            }
        }
        // `:393-400`: the float `== 1f` nudge fires; the DOUBLE `== 1.15`
        // compare never matches a float 1.15f (1.14999997… != 1.15) — dead in
        // the C#, kept verbatim.
        if c.scale == 1.0 {
            c.scale -= 0.0001;
        }
        if (c.scale as f64) == 1.15 {
            c.scale -= 0.0001;
        }
        // `:401`: the wind drift — `windSpeedCurrent * 9 * GetParallax * dayRate`.
        c.position.x +=
            env.wind_speed_current * 9.0 * cloud_parallax(c.scale) * env.day_rate as f32;
        // `:402-407`: the ocean front layer retires low clouds faster.
        let num = 600.0;
        if env.bg_alpha_front_4 == 1.0 && c.position.y > 200.0 {
            c.kill = true;
            c.alpha -= 0.005 * env.day_rate as f32;
        }
        // `:409-426`: the fade-in / fade-out ramps.
        if !c.kill {
            if c.alpha < 1.0 {
                c.alpha += 0.001 * env.day_rate as f32;
                if c.alpha > 1.0 {
                    c.alpha = 1.0;
                }
            }
        } else {
            c.alpha -= 0.001 * env.day_rate as f32;
            if c.alpha <= 0.0 {
                c.active = false;
            }
        }
        // `:427-430`: retire 600 px off either side.
        let (tw, th) = tex_size(lookups, c.kind);
        if c.position.x + tw * c.scale < 0.0 - num || c.position.x > env.screen.x + num {
            c.active = false;
        }
        // `:431-439`: one rotation-jitter draw per active cloud per tick.
        c.r_speed += self.rand.next_range(-10, 11) as f32 * 2E-05;
        if (c.r_speed as f64) > 0.0002 {
            c.r_speed = 0.0002;
        }
        if (c.r_speed as f64) < -0.0002 {
            c.r_speed = -0.0002;
        }
        // `:440-448`: clamp BEFORE integrating (verbatim order).
        if (c.rotation as f64) > 0.02 {
            c.rotation = 0.02;
        }
        if (c.rotation as f64) < -0.02 {
            c.rotation = -0.02;
        }
        c.rotation += c.r_speed;
        // `:449-450`.
        c.width = (tw * c.scale) as i32;
        c.height = (th * c.scale) as i32;
        // `:451-454`: the clear-weather wisps die when rain/overcast arrives.
        if (9..=13).contains(&c.kind) && (env.cloud_alpha > 0.0 || self.cloud_bg_active >= 1.0)
        {
            c.kill = true;
        }
    }

    /// `Main.updateCloudLayer` (`Main.cs:13443-13500`) — the `cloudBGActive`
    /// overcast state machine, on the bare `Main.rand` stream. `net_mode` is
    /// `Main.netMode` (`0` single-player, `1` client, `2` host/server): the
    /// C# head `if (netMode == 1 || (netMode == 0 && gameMenu)) return;`
    /// (`Main.cs:13445-13448`) skips the machine for a client and for the
    /// single-player menu; a host (`2`) runs it even in the menu. Returns the
    /// number of host `NetMessage.SendData(7)` re-pushes owed
    /// (`:13465-13468`/`:13487-13498`; 0 off a host).
    pub(crate) fn update_cloud_layer_with_net_mode(
        &mut self,
        rng: &mut UnifiedRandom,
        cloud_alpha: f32,
        day_rate: i32,
        raining: bool,
        storming: bool,
        net_mode: i32,
        game_menu: bool,
    ) -> u32 {
        if net_mode == 1 || (net_mode == 0 && game_menu) {
            return 0;
        }
        let num = 86400;
        let num2 = num / 24;
        let num3 = (1.0 + 4.0 * cloud_alpha).max(1.0);
        let mut repushes = 0u32;
        if self.cloud_bg_active > 0.0 {
            if self.cloud_bg_active > 1.0 {
                self.cloud_bg_active -= day_rate as f32 / num3;
            }
            if self.cloud_bg_active < 1.0 {
                self.cloud_bg_active = 1.0;
            }
            if self.cloud_bg_active == 1.0
                && rng.next_max(
                    ((num2 * 2 / day_rate.max(1)) as f32 * num3) as i32,
                ) == 0
            {
                self.cloud_bg_active = -rng.next_range(num2 * 4, num * 4) as f32;
                if net_mode == 2 {
                    repushes += 1;
                }
            }
            return repushes;
        }
        if self.cloud_bg_active < 0.0 {
            self.cloud_bg_active += day_rate as f32 * num3;
            if raining {
                self.cloud_bg_active += (2 * day_rate) as f32 * num3;
            }
        }
        if self.cloud_bg_active > 0.0 {
            self.cloud_bg_active = 0.0;
        }
        if self.cloud_bg_active == 0.0
            && rng.next_max(
                ((num2 * 12 / if day_rate == 0 { 1 } else { day_rate }) as f32 / num3) as i32,
            ) == 0
        {
            self.cloud_bg_active = rng.next_range(num2 * 3, num * 2) as f32;
            if net_mode == 2 {
                repushes += 1;
            }
        } else if storming {
            self.cloud_bg_active = rng.next_range(num2, num2 * 4) as f32;
            if net_mode == 2 {
                repushes += 1;
            }
        }
        repushes
    }

    /// The folded-gate entry: `game_menu` is the port caller's already-combined
    /// `netMode == 0 && gameMenu` term (`world_sim/weather.rs` passes
    /// `game_menu && !is_host` behind `weather_after_early_return`, matching
    /// `Main.cs:17499` + `:13445-13448`), so this delegates as single-player.
    pub(crate) fn update_cloud_layer(
        &mut self,
        rng: &mut UnifiedRandom,
        cloud_alpha: f32,
        day_rate: i32,
        raining: bool,
        storming: bool,
        game_menu: bool,
    ) {
        self.update_cloud_layer_with_net_mode(
            rng,
            cloud_alpha,
            day_rate,
            raining,
            storming,
            0,
            game_menu,
        );
    }

    /// `UpdateWeather`'s cloud-count tail (`Main.cs:60592-60676`) — runs once
    /// per dayRate iteration, on the bare `Main.rand` stream.
    /// `cloud_bg_alpha` is `Main.cloudBGAlpha` (the port's `Rain::cloud_bg`).
    pub(crate) fn update_num_clouds(
        &mut self,
        rng: &mut UnifiedRandom,
        cloud_alpha: f32,
        cloud_bg_alpha: f32,
    ) {
        self.update_num_clouds_with_net_mode(rng, cloud_alpha, cloud_bg_alpha, 0);
    }

    /// [`Self::update_num_clouds`] with `Main.netMode`: a host (`2`) owes the
    /// two `NetMessage.SendData(7)` re-pushes (`Main.cs:60642-60645` and
    /// `:60673-60676`), returned as a count (0 off a host).
    pub(crate) fn update_num_clouds_with_net_mode(
        &mut self,
        rng: &mut UnifiedRandom,
        cloud_alpha: f32,
        cloud_bg_alpha: f32,
        net_mode: i32,
    ) -> u32 {
        let mut repushes = 0u32;
        if rng.next_max(60) == 0 {
            self.num_clouds_temp += rng.next_range(-1, 2);
        }
        if (rng.next_max(1000) as f32) < 50.0 * cloud_bg_alpha {
            self.num_clouds_temp += 1;
        }
        if (rng.next_max(1300) as f32) < 25.0 * (1.0 - cloud_bg_alpha) {
            self.num_clouds_temp -= 1;
        }
        if (rng.next_max(1000) as f32) < 200.0 * cloud_alpha && self.num_clouds_temp < 100 {
            self.num_clouds_temp += 1;
        }
        if (rng.next_max(1000) as f32) < 50.0 * cloud_alpha {
            self.num_clouds_temp += 1;
        }
        if self.num_clouds_temp > 66 && rng.next_max(100) == 0 {
            self.num_clouds_temp -= rng.next_range(1, 3);
        }
        if self.num_clouds_temp < 50 && rng.next_max(100) == 0 {
            self.num_clouds_temp += rng.next_range(1, 3);
        }
        if self.cloud_bg_active <= 0.0 && self.num_clouds_temp > 100 && cloud_alpha == 0.0 {
            self.num_clouds_temp = 100;
        }
        if self.num_clouds_temp < -20 {
            self.num_clouds_temp = -20;
        }
        if cloud_alpha > 0.0 && (self.num_clouds as f32) < 200.0 * cloud_alpha {
            while (self.num_clouds as f32) < 200.0 * cloud_alpha {
                self.num_clouds += rng.next_max(30);
                if self.num_clouds > 200 {
                    self.num_clouds = 200;
                }
                if self.num_clouds_temp < self.num_clouds {
                    self.num_clouds_temp = self.num_clouds;
                }
            }
            if net_mode == 2 {
                repushes += 1;
            }
        }
        self.weather_counter -= 1;
        if self.weather_counter > 0 {
            return repushes;
        }
        if rng.next_max(2) == 0 {
            if rng.next_max(2) == 0 {
                self.num_clouds_temp += rng.next_max(250);
            } else {
                self.num_clouds_temp += rng.next_max(100);
            }
        }
        if self.num_clouds_temp < 0 {
            self.num_clouds_temp = 0;
        }
        if self.num_clouds_temp > 200 {
            self.num_clouds_temp = 200;
        }
        self.num_clouds = self.num_clouds_temp;
        self.weather_counter = rng.next_range(3600, 10800);
        if net_mode == 2 {
            repushes += 1;
        }
        repushes
    }
}

/// `Cloud.RollRareCloud` (`Cloud.cs:184-229`): re-roll until the picked rare
/// type's progression gate passes. The 28/37-40 arms draw their own 1-in-10
/// (the dontStarve arm short-circuits the draw). Free fn so `add_cloud` can
/// call it while a slot borrow is live (disjoint `rand` field).
fn roll_rare_cloud(rand: &mut UnifiedRandom, env: &CloudEnv) -> i32 {
    loop {
        let num = if !env.tenth_anniversary {
            RARE_NORMAL[rand.next_max(RARE_NORMAL.len() as i32) as usize]
        } else {
            RARE_CELEBRATION[rand.next_max(RARE_CELEBRATION.len() as i32) as usize]
        };
        let ok = match num {
            31 => env.downed_boss3,
            36 => env.downed_boss2 && env.crimson,
            25 | 26 => env.downed_boss1,
            30 | 35 | 41 => env.hard_mode,
            28 => rand.next_max(10) == 0,
            37 | 38 | 39 | 40 => env.dont_starve || rand.next_max(10) == 0,
            _ => true,
        };
        if ok {
            return num;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookups() -> assets::Lookups {
        let mut l = assets::Lookups::default();
        l.clouds = (0..42)
            .map(|_| {
                Some(assets::CloudTex {
                    uv: [0.0; 4],
                    w: 100.0,
                    h: 50.0,
                })
            })
            .collect();
        l
    }

    fn env() -> CloudEnv {
        CloudEnv {
            screen: Vec2::new(1280.0, 720.0),
            wind_speed_current: 0.3,
            player_vx: 0.0,
            game_menu: false,
            net_mode: 0,
            day_rate: 1,
            cloud_alpha: 0.0,
            bg_alpha_front_4: 0.0,
            dont_starve: false,
            tenth_anniversary: false,
            downed_boss1: false,
            downed_boss2: false,
            downed_boss3: false,
            crimson: false,
            hard_mode: false,
            drunk_world_text: false,
            dont_starve_gen: false,
            get_good_gen: false,
            only_shimmer_ocean: false,
        }
    }

    fn field() -> CloudField {
        CloudField::new(42)
    }

    #[test]
    fn parallax_buckets_are_the_csharp_formula() {
        // `Cloud.cs:326-348`: 0.07*((s+1.15)/2)^2 / 0.19*(s-0.075)^2 /
        // 0.23*(s-0.225)^2.
        let p = cloud_parallax(0.8);
        assert!((p - 0.07 * (0.975f32 * 0.975)).abs() < 1e-7);
        let p = cloud_parallax(1.0);
        assert!((p - 0.19 * (0.925f32 * 0.925)).abs() < 1e-7);
        let p = cloud_parallax(1.3);
        assert!((p - 0.23 * (1.075f32 * 1.075)).abs() < 1e-7);
        // The DOUBLE `<= 1.15` edge: a float 1.15f promotes BELOW the double
        // literal, so it stays in the middle bucket.
        let p = cloud_parallax(1.15);
        assert!((p - 0.19 * (1.075f32 * 1.075)).abs() < 1e-7);
    }

    #[test]
    fn bucket_gates_keep_the_double_float_edge_quirk() {
        // `Main.cs:61331/61351/61375`: scale 1.15f passes BOTH the closer
        // (double < 1.15) and closest (float >= 1.15f) gates — drawn twice.
        assert!(cloud_in_bucket(1.15, 2));
        assert!(cloud_in_bucket(1.15, 3));
        assert!(!cloud_in_bucket(1.15, 1));
        assert!(cloud_in_bucket(0.9999, 1));
        assert!(!cloud_in_bucket(0.9999, 2));
        assert!(cloud_in_bucket(1.0, 2));
    }

    #[test]
    fn cloud_color_truncates_every_channel_through_the_byte_cast() {
        // `Cloud.cs:231-243`: (byte)(float)(int)(bg * min(scale*Alpha, 1)).
        let c = cloud_color(0.5, 1.0, [200, 100, 50, 255]);
        assert_eq!(c, [100, 50, 25, 127]);
        // scale*Alpha > 1 clamps at 1 (no wrap).
        let c = cloud_color(1.3, 1.0, [200, 100, 50, 255]);
        assert_eq!(c, [200, 100, 50, 255]);
        // The distant pull (`NextHorizonRenderer.cs:259-268`), byte-truncated.
        let mut c = [200u8, 100, 50, 255];
        original_colors_for_cloud(&mut c, 0.8, 1);
        assert_eq!(c[0], (200.0f32 * (0.8 * 0.8)) as i32 as u8);
        assert_eq!(c[1], (100.0f32 * ((0.8 + 1.0) / 2.0 * 0.9)) as i32 as u8);
        assert_eq!(c[2], 50);
        // Passes 2/3 leave the colour alone.
        let mut c2 = [200u8, 100, 50, 255];
        original_colors_for_cloud(&mut c2, 0.8, 2);
        assert_eq!(c2, [200, 100, 50, 255]);
    }

    #[test]
    fn add_cloud_replays_the_csharp_rng_order() {
        // State-pin witness: an independent stream replays `Cloud.cs:82-147`
        // draw-for-draw (clear sky, numClouds 200 — branch 2's count gate is
        // false) and must land on the same fields AND post-spawn stream state.
        let l = lookups();
        let e = env();
        let mut f = field();
        let mut r = f.rand.clone();
        let scale_raw = r.next_range(70, 131) as f32 * 0.01;
        let rotation = r.next_range(-10, 11) as f32 * 0.01;
        let flip = r.next_max(2) == 0;
        // wind 0.3 - vx*0.1 > 0 -> num3 = -200, num4 = 0.
        let x = r.next_range(-500, 1280 + 300) as f32;
        let mut y =
            r.next_range((-720.0f32 * 0.25) as i32, (720.0f32 * 0.15) as i32) as f32;
        if r.next_max(3) == 0 {
            y -= r.next_max((720.0f32 * 0.1) as i32) as f32;
        }
        let mut kind = r.next_max(4);
        // Branch 1 false without draws (cloudAlpha 0, cloudBGActive 0).
        // Branch 2: numClouds 200 > 80 -> false, no draws.
        if ((scale_raw as f64) < 1.15 && y < -720.0 * 0.3)
            || ((scale_raw as f64) < 0.85 && y < 720.0 * 0.15)
        {
            // numClouds 200 > 70 -> the cirro branch draws.
            kind = r.next_range(4, 9);
        } else if y > -720.0 * 0.15 && r.next_max(2) == 0 {
            // numClouds 200 > 20.
            kind = r.next_range(14, 18);
        }
        if r.next_max(150) == 0 {
            kind = roll_rare_cloud(&mut r, &e);
        }
        let mut scale = scale_raw;
        if (scale as f64) > 1.3 {
            scale = 1.3;
        }
        if (scale as f64) < 0.7 {
            scale = 0.7;
        }
        if (scale as f64) > 1.2 {
            y += 100.0;
        }
        f.add_cloud(&e, &l);
        let c = f.slots[0];
        assert!(c.active);
        assert_eq!(c.scale, scale);
        assert_eq!(c.rotation, rotation);
        assert_eq!(c.flip, flip);
        assert_eq!(c.position.x, x);
        assert_eq!(c.position.y, y);
        assert_eq!(c.kind, kind);
        assert_eq!(
            f.rand.peek(),
            r.peek(),
            "the spawn consumed the replayed draws"
        );
    }

    #[test]
    fn rain_spawn_takes_the_dark_type_branch() {
        // `Cloud.cs:116-127`: cloudAlpha > 0 with Next(4) != 0 -> type 18..21,
        // with the scale >= 1 / >= 1.15 lifts.
        let l = lookups();
        let mut e = env();
        e.cloud_alpha = 0.9;
        let mut dark = 0;
        let mut f = field();
        for _ in 0..60 {
            f.slots.iter_mut().for_each(|c| c.active = false);
            f.add_cloud(&e, &l);
            if let Some(c) = f.slots.iter().find(|c| c.active).copied() {
                if (18..22).contains(&c.kind) {
                    dark += 1;
                    if c.scale >= 1.15 {
                        // The FIRST -150 lift is gated on the DOUBLE compare
                        // (`Cloud.cs:119`): a float 1.15f promotes to
                        // 1.14999997, so the exact edge takes only the
                        // `scale >= 1f` lift (`:123`) — -150, not -300.
                        if (c.scale as f64) >= 1.15 {
                            // Both lifts; the +100 lift for scale > 1.2
                            // (band floor -180-72, minus 300, plus 100).
                            assert!(c.position.y <= 108.0 - 300.0 + 100.0);
                        } else {
                            // The 1.15f edge: one -150 lift only.
                            assert!(c.position.y <= 108.0 - 150.0);
                        }
                    }
                }
            }
        }
        assert!(dark > 30, "3-in-4 rain spawns are dark clouds, got {dark}/60");
    }

    #[test]
    fn spawn_overlap_rejection_deactivates_the_new_cloud() {
        // `Cloud.cs:170-177`: a covering active neighbour kills the spawn.
        let l = lookups();
        let mut f = field();
        f.slots[0] = Cloud {
            active: true,
            position: Vec2::new(-50000.0, -50000.0),
            width: 100000,
            height: 100000,
            ..Default::default()
        };
        f.add_cloud(&env(), &l);
        assert!(!f.slots[1].active, "the overlapping spawn is rejected");
        assert!(f.slots[0].active, "the blocker survives");
    }

    #[test]
    fn reset_clouds_spawns_num_clouds_and_sets_all_alphas() {
        // `Cloud.cs:39-58` with 0x0 sheets (no overlap possible): exactly
        // numClouds active, every slot Alpha 1.
        let mut f = field();
        f.num_clouds = 5;
        f.reset_clouds(&env(), &assets::Lookups::default());
        assert_eq!(f.slots.iter().filter(|c| c.active).count(), 5);
        assert!(f.slots.iter().all(|c| c.alpha == 1.0));
    }

    #[test]
    fn update_drifts_by_wind_times_parallax_and_draws_one_jitter() {
        // `Cloud.cs:401` + `:431`: x += wind*9*GetParallax*dayRate; exactly
        // one Next(-10,11) per active cloud per tick. numClouds 1 = the alive
        // count: num == numClouds, so neither balance arm runs.
        let l = lookups();
        let e = env();
        let mut f = field();
        f.num_clouds = 1;
        f.slots[0] = Cloud {
            active: true,
            scale: 1.0,
            position: Vec2::new(100.0, 0.0),
            alpha: 1.0,
            ..Default::default()
        };
        let mut r = f.rand.clone();
        let jitter = r.next_range(-10, 11) as f32 * 2E-05;
        // scale == 1f nudges to 0.9999 BEFORE the drift (`:393-396`).
        let expected_scale = 1.0f32 - 0.0001;
        let expected_x = 100.0 + e.wind_speed_current * 9.0 * cloud_parallax(expected_scale);
        f.update_clouds(&e, &l);
        let c = f.slots.iter().find(|c| c.active).copied().unwrap();
        assert_eq!(c.scale, expected_scale);
        assert!((c.position.x - expected_x).abs() < 1e-4);
        assert_eq!(c.r_speed, jitter);
        assert_eq!(c.rotation, jitter);
        assert_eq!(f.rand.peek(), r.peek(), "one jitter draw per tick");
    }

    #[test]
    fn update_alpha_ramps_and_kill_fade() {
        // `Cloud.cs:409-426`: +0.001*dayRate capped at 1; kill -0.001*dayRate
        // deactivates at <= 0. numClouds 2 is above the alive count (1: slot 1
        // deactivated while kill stays set), so addCloud runs; slot 0's ramp is
        // unaffected.
        let l = lookups();
        let mut e = env();
        e.day_rate = 2;
        let mut f = field();
        f.num_clouds = 2;
        f.slots[0] = Cloud {
            active: true,
            scale: 0.9,
            alpha: 0.9995,
            ..Default::default()
        };
        f.slots[1] = Cloud {
            active: true,
            scale: 0.9,
            alpha: 0.001,
            kill: true,
            ..Default::default()
        };
        f.update_clouds(&e, &l);
        let live = f.slots.iter().find(|c| c.active && !c.kill).copied().unwrap();
        assert_eq!(live.alpha, 1.0, "the ramp caps at 1");
        assert!(
            !f.slots.iter().any(|c| c.active && c.kill),
            "the faded kill deactivated"
        );
    }

    #[test]
    fn update_retires_past_the_600px_bounds_and_ocean_kills_low_clouds() {
        // `Cloud.cs:427-430` + `:403-407`.
        let l = lookups();
        let mut e = env();
        e.bg_alpha_front_4 = 1.0;
        let mut f = field();
        f.num_clouds = 1;
        f.slots[0] = Cloud {
            active: true,
            scale: 0.9,
            position: Vec2::new(1280.0 + 601.0, 0.0),
            alpha: 1.0,
            ..Default::default()
        };
        f.slots[1] = Cloud {
            active: true,
            scale: 0.9,
            position: Vec2::new(100.0, 201.0),
            alpha: 1.0,
            ..Default::default()
        };
        f.update_clouds(&e, &l);
        assert!(
            !f.slots.iter().any(|c| c.active && c.position.x > 1880.0),
            "the off-screen cloud retired"
        );
        let low = f.slots.iter().find(|c| c.active).copied().unwrap();
        assert!(low.kill, "the ocean layer kills low clouds");
        assert!((low.alpha - (1.0 - 0.005 - 0.001)).abs() < 1e-6);
    }

    #[test]
    fn cirrus_wisps_die_when_rain_arrives() {
        // `Cloud.cs:451-454`: types 9..13 kill on cloudAlpha > 0 or overcast.
        let l = lookups();
        let mut e = env();
        e.cloud_alpha = 0.2;
        let mut f = field();
        f.num_clouds = 1;
        f.slots[0] = Cloud {
            active: true,
            scale: 0.9,
            kind: 11,
            alpha: 1.0,
            ..Default::default()
        };
        f.update_clouds(&e, &l);
        // The bubble pass may shuffle the wisp (and `addCloud` fills the
        // vacated slot 0), so find the type-11 cloud itself, not "the first
        // active slot".
        assert!(f
            .slots
            .iter()
            .any(|c| c.active && c.kind == 11 && c.kill));
    }

    #[test]
    fn bubble_pass_skips_slot_zero_and_orders_by_scale() {
        // `Cloud.cs:272`: `j > 1` — slot 1 never pulls into slot 0; slot 2
        // swaps down when slot 1 is bigger by > 0.02.
        let l = lookups();
        let mut f = field();
        f.num_clouds = 2;
        f.slots[1] = Cloud {
            active: true,
            scale: 1.3,
            alpha: 1.0,
            position: Vec2::new(100.0, 0.0),
            ..Default::default()
        };
        f.slots[2] = Cloud {
            active: true,
            scale: 0.7,
            alpha: 1.0,
            position: Vec2::new(200.0, 0.0),
            ..Default::default()
        };
        f.update_clouds(&env(), &l);
        assert!(!f.slots[0].active, "the j > 1 quirk keeps slot 0 empty");
        let small_first = f
            .slots
            .iter()
            .filter(|c| c.active)
            .map(|c| c.scale)
            .collect::<Vec<_>>();
        assert_eq!(small_first, vec![0.7, 1.3], "small scales bubble forward");
    }

    #[test]
    fn kill_balance_marks_one_cloud_when_over_target() {
        // `Cloud.cs:290-300`: num > numClouds -> one Next(num) pick (re-rolled
        // while already killed), kill = true.
        let l = lookups();
        let mut f = field();
        f.num_clouds = 1;
        for i in 0..3 {
            f.slots[i] = Cloud {
                active: true,
                scale: 0.9,
                alpha: 1.0,
                position: Vec2::new(100.0 + i as f32 * 10.0, 0.0),
                ..Default::default()
            };
        }
        f.update_clouds(&env(), &l);
        assert_eq!(
            f.slots.iter().filter(|c| c.active && c.kill).count(),
            1,
            "exactly one kill mark per tick"
        );
    }

    #[test]
    fn camera_parallax_shifts_each_cloud_by_its_own_fraction() {
        // `Cloud.cs:303-324`: first call only latches; the delta call shifts
        // x -= dx * GetParallax(scale); inactive slots untouched.
        let mut f = field();
        f.slots[0] = Cloud {
            active: true,
            scale: 0.8,
            position: Vec2::new(500.0, 0.0),
            ..Default::default()
        };
        f.slots[1] = Cloud {
            active: true,
            scale: 1.3,
            position: Vec2::new(500.0, 0.0),
            ..Default::default()
        };
        f.slots[2] = Cloud {
            scale: 0.9,
            position: Vec2::new(500.0, 0.0),
            ..Default::default()
        };
        f.update_parallax(Vec2::new(1000.0, 0.0));
        assert_eq!(f.slots[0].position.x, 500.0, "the latch call does not move");
        f.update_parallax(Vec2::new(1100.0, 0.0));
        assert!((f.slots[0].position.x - (500.0 - 100.0 * cloud_parallax(0.8))).abs() < 1e-4);
        assert!((f.slots[1].position.x - (500.0 - 100.0 * cloud_parallax(1.3))).abs() < 1e-4);
        assert_eq!(f.slots[2].position.x, 500.0, "inactive slots never move");
    }

    /// L1-7 — `WorldFile.LoadWorld` re-arms the counter with
    /// `WorldGen.genRand.Next(3600, 18000)` (`WorldFile.cs:777`). A09-0072:
    /// `genRand` is the bare `Main.rand` (`WorldGen.cs:4349`), so the draw is
    /// taken from the caller's `NamedRngs::global` stream; the cloud deck's own
    /// `rand` is untouched.
    #[test]
    fn l1_7_the_world_load_arms_the_weather_counter() {
        let mut global = UnifiedRandom::new(0xDEAD_BEEFu32 as i32);
        let mut twin = global.clone();
        let mut f2 = field();
        f2.arm_weather_counter(&mut global);
        assert_eq!(
            f2.weather_counter,
            twin.next_range(3600, 18000),
            "the re-arm is `Next(3600, 18000)` on the passed stream"
        );
        assert_eq!(global.next(), twin.next(), "one bare-stream draw");
        // The same stream state arms the same value (deterministic install).
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        let mut f3 = field();
        let mut f4 = field();
        f3.arm_weather_counter(&mut a);
        f4.arm_weather_counter(&mut b);
        assert_eq!(f3.weather_counter, f4.weather_counter);
        // The deck's own stream starts where it did.
        let expected = {
            let mut base = field();
            base.rand.next()
        };
        assert_eq!(f4.rand.next(), expected);
    }

    /// A09-0072 — the load rolls (`WorldFile.cs:2170` `cloudBGActive` in
    /// `LoadWorldFlags`, `:777` `weatherCounter` in the `LoadWorld` tail) draw
    /// on the bare `Main.rand` stand-in (`WorldGen.genRand => Main.rand`,
    /// `WorldGen.cs:4349`; the load runs outside every `SwapRandom`), in C#
    /// order and on one shared stream — not on a private seed-only stream; the
    /// cloud deck's own `rand` is not advanced.
    #[test]
    fn a09_0072_cloud_load_rolls_draw_from_the_shared_global_stream() {
        let mut world = World::new("Clouds".into(), 64, 64);
        world.seed = 0x1234_5678;
        world.num_clouds = 77;
        let mut global = UnifiedRandom::new(world.seed as i32);
        let mut twin = global.clone();
        let mut f = field();
        let mut deck_before = f.rand.clone();
        f.load_from_world(&world, &mut global);
        assert_eq!(f.num_clouds, 77, "numClouds read as-is (`:2171`)");
        assert_eq!(
            f.cloud_bg_active,
            -twin.next_range(8640, 86400) as f32,
            "`:2170` is the stream's first load draw"
        );
        f.arm_weather_counter(&mut global);
        assert_eq!(
            f.weather_counter,
            twin.next_range(3600, 18000),
            "`:777` is the stream's second load draw"
        );
        assert_eq!(global.next(), twin.next(), "exactly two bare-stream draws");
        assert_eq!(
            f.rand.next(),
            deck_before.next(),
            "the deck's own `Cloud.rand` is untouched"
        );
    }

    #[test]
    fn clear_sky_clamps_the_count_walk_at_100() {
        // `Main.cs:60620-60622`: cloudBGActive <= 0 && temp > 100 &&
        // cloudAlpha == 0 -> temp = 100 (before the weatherCounter jump).
        let mut f = field();
        f.num_clouds_temp = 150;
        f.weather_counter = 5; // no jump this tick
        let mut rng = UnifiedRandom::new(7);
        f.update_num_clouds(&mut rng, 0.0, 0.0);
        assert_eq!(f.num_clouds_temp, 100);
        assert_eq!(f.weather_counter, 4);
    }

    #[test]
    fn rain_surge_lifts_num_clouds_to_the_200_alpha_band() {
        // `Main.cs:60628-60641`: while numClouds < 200*cloudAlpha, += Next(30)
        // capped at 200, temp follows.
        let mut f = field();
        f.num_clouds = 0;
        f.num_clouds_temp = 0;
        f.weather_counter = 5;
        let mut rng = UnifiedRandom::new(7);
        f.update_num_clouds(&mut rng, 1.0, 0.0);
        assert_eq!(f.num_clouds, 200);
        assert!(f.num_clouds_temp >= 200);
    }

    /// W4-g69 doc-sweep — the SPAWN-CADENCE verify: the whole
    /// `Main.cs:60592-60672` tail replays draw-for-draw on an independent
    /// stream, INCLUDING the `weatherCounter` jump (`:60647-60672`): the
    /// 50/50 arm's `Next(250)`/`Next(100)` bump, the 0..200 clamp, the
    /// `numClouds = numCloudsTemp` copy and the `Next(3600, 10800)` re-arm.
    #[test]
    fn w4_g69_the_weather_counter_jump_replays_the_full_cadence() {
        let mut f = field();
        f.num_clouds = 30;
        f.num_clouds_temp = 60;
        f.weather_counter = 1; // decrements to 0 -> the jump fires this tick
        f.cloud_bg_active = 0.0;
        let mut rng = UnifiedRandom::new(2026);
        let mut r = rng.clone();
        // The independent replay, in the C#'s draw order.
        let mut temp = 60i32;
        let mut clouds = 30i32;
        if r.next_max(60) == 0 {
            temp += r.next_range(-1, 2);
        }
        if (r.next_max(1000) as f32) < 50.0 * 0.0 {
            temp += 1;
        }
        if (r.next_max(1300) as f32) < 25.0 * (1.0 - 0.0) {
            temp -= 1;
        }
        if (r.next_max(1000) as f32) < 200.0 * 0.0 && temp < 100 {
            temp += 1;
        }
        if (r.next_max(1000) as f32) < 50.0 * 0.0 {
            temp += 1;
        }
        if temp > 66 && r.next_max(100) == 0 {
            temp -= r.next_range(1, 3);
        }
        if temp < 50 && r.next_max(100) == 0 {
            temp += r.next_range(1, 3);
        }
        if temp > 100 {
            temp = 100; // cloudBGActive <= 0 && cloudAlpha == 0 (`:60620`)
        }
        if temp < -20 {
            temp = -20;
        }
        // cloudAlpha 0: no surge loop (`:60628`).
        // weatherCounter 1 -> 0: the jump (`:60647-60672`).
        if r.next_max(2) == 0 {
            if r.next_max(2) == 0 {
                temp += r.next_max(250);
            } else {
                temp += r.next_max(100);
            }
        }
        temp = temp.clamp(0, 200);
        clouds = temp;
        let counter = r.next_range(3600, 10800);
        f.update_num_clouds(&mut rng, 0.0, 0.0);
        assert_eq!(f.num_clouds_temp, temp);
        assert_eq!(f.num_clouds, clouds, "the jump copies temp to numClouds");
        assert_eq!(f.weather_counter, counter, "the 1-3 minute re-arm");
        assert_eq!(rng.peek(), r.peek(), "the cadence consumed the replayed draws");
        assert!((3600..10800).contains(&f.weather_counter));
    }

    #[test]
    fn overcast_active_value_decays_to_one_and_holds() {
        // `Main.cs:13454-13464`: >1 decays by dayRate/num3, floors at 1; the
        // end-roll replays on an independent stream (state pin).
        let mut f = field();
        f.cloud_bg_active = 1.5;
        let mut rng = UnifiedRandom::new(9);
        let mut r = rng.clone();
        f.update_cloud_layer(&mut rng, 0.0, 1, false, false, false);
        let roll = r.next_max((3600 * 2) as f32 as i32);
        let expected = if roll == 0 {
            -(r.next_range(3600 * 4, 86400 * 4) as f32)
        } else {
            1.0
        };
        assert_eq!(f.cloud_bg_active, expected);
        assert_eq!(rng.peek(), r.peek());
    }

    #[test]
    fn overcast_cooldown_climbs_faster_while_raining() {
        // `Main.cs:13472-13478`: += dayRate*num3, +2*dayRate*num3 more while
        // raining, clamped at 0. num3 = 1 + 4*cloudAlpha.
        let mut f = field();
        f.cloud_bg_active = -100.0;
        let mut rng = UnifiedRandom::new(9);
        f.update_cloud_layer(&mut rng, 0.5, 2, true, false, false);
        assert_eq!(f.cloud_bg_active, -100.0 + 6.0 + 12.0);
    }

    #[test]
    fn w4_g69_rare_cloud_36_reads_the_live_crimson_and_boss2_flags() {
        // `Cloud.cs:199-200`: type 36's gate is `NPC.downedBoss2 &&
        // WorldGen.crimson` — W4-g69: `CloudEnv::gather` now feeds the real
        // `World.crimson` (the v18-persisted evil type) and `downed_eow`
        // (the SHARED boss2 flag — the Brain's death sets it too,
        // `world_sim/npcs.rs`). Pin a stream whose first rare pick is 36
        // (RARE_NORMAL index 14) and replay the gate both ways.
        let pick36 = (1..100_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(20) == 14)
            .expect("a type-36 first pick exists");
        // Gate OPEN: boss2 downed on a crimson world -> 36 accepted on the
        // first draw (state pin: exactly one draw consumed).
        let mut e = env();
        e.downed_boss2 = true;
        e.crimson = true;
        let mut r = UnifiedRandom::new(pick36);
        assert_eq!(roll_rare_cloud(&mut r, &e), 36);
        let mut replay = UnifiedRandom::new(pick36);
        let _ = replay.next_max(20); // the one accepted pick
        assert_eq!(r.peek(), replay.peek(), "exactly one draw consumed");
        // Gate CLOSED, crimson half: corruption world -> 36 rejected, the
        // loop re-rolls until another type passes.
        e.crimson = false;
        let mut r = UnifiedRandom::new(pick36);
        let got = roll_rare_cloud(&mut r, &e);
        assert_ne!(got, 36, "a corruption world never keeps type 36");
        // Gate CLOSED, boss2 half: crimson world, boss alive -> rejected.
        e.crimson = true;
        e.downed_boss2 = false;
        let mut r = UnifiedRandom::new(pick36);
        assert_ne!(roll_rare_cloud(&mut r, &e), 36);
        // The gather feeds the World fields (not a pinned false).
        let mut w = World::new("t".into(), 64, 64);
        w.crimson = true;
        w.downed_eow = true;
        let g = CloudEnv::gather(&w, Vec2::new(1280.0, 720.0), 0.0, 0.0, false, 1, 0.0, 0.0);
        assert!(g.crimson && g.downed_boss2, "the live flags reach the env");
        w.crimson = false;
        let g = CloudEnv::gather(&w, Vec2::new(1280.0, 720.0), 0.0, 0.0, false, 1, 0.0, 0.0);
        assert!(!g.crimson, "a corruption world reads false");
    }

    #[test]
    fn same_seed_same_field() {
        let l = lookups();
        let e = env();
        let mut a = field();
        let mut b = field();
        a.num_clouds = 30;
        b.num_clouds = 30;
        a.reset_clouds(&e, &l);
        b.reset_clouds(&e, &l);
        for _ in 0..120 {
            a.update_clouds(&e, &l);
            b.update_clouds(&e, &l);
        }
        for (x, y) in a.slots.iter().zip(b.slots.iter()) {
            assert_eq!(x.active, y.active);
            assert_eq!(x.position, y.position);
            assert_eq!(x.kind, y.kind);
            assert_eq!(x.alpha, y.alpha);
        }
        assert_eq!(a.rand.peek(), b.rand.peek());
    }

    #[test]
    fn c0569_add_cloud_and_update_clouds_return_early_on_the_host_role() {
        // `Cloud.cs:62-65` / `:252-255`: `if (Main.netMode == 2) return;` —
        // a host/server never spawns or updates clouds and never draws
        // `Cloud.rand` (`NetRole::Host` is netMode 2, `bug_net::app_net_mode`).
        let l = lookups();
        let mut e = env();
        e.net_mode = 2;
        let mut f = field();
        let rand_before = f.rand.peek();
        f.add_cloud(&e, &l);
        assert!(
            f.slots.iter().all(|c| !c.active),
            "addCloud is a no-op on netMode == 2"
        );
        assert_eq!(f.rand.peek(), rand_before, "no spawn draws on the host");
        // update_clouds: the active cloud is left untouched (no drift, no
        // jitter draw) and the count balance spawns nothing even though
        // numClouds (5) is above the alive count (1).
        f.num_clouds = 5;
        f.slots[0] = Cloud {
            active: true,
            scale: 0.9,
            position: Vec2::new(100.0, 0.0),
            alpha: 1.0,
            ..Default::default()
        };
        f.update_clouds(&e, &l);
        assert_eq!(f.slots[0].position.x, 100.0, "no wind drift on the host");
        assert_eq!(f.slots[0].alpha, 1.0);
        assert!(!f.slots[0].kill);
        assert_eq!(
            f.slots.iter().filter(|c| c.active).count(),
            1,
            "no balance spawn on the host"
        );
        assert_eq!(f.rand.peek(), rand_before, "no update draws on the host");
        // resetClouds (`Cloud.cs:39-58`) still clears active and sets every
        // Alpha to 1, but its addCloud calls return on netMode == 2.
        f.reset_clouds(&e, &l);
        assert!(f.slots.iter().all(|c| !c.active));
        assert!(f.slots.iter().all(|c| c.alpha == 1.0));
        assert_eq!(f.rand.peek(), rand_before, "no reset draws on the host");
        // Single-player env: gather leaves `net_mode` at 0 and add_cloud runs.
        let w = World::new("t".into(), 64, 64);
        let g = CloudEnv::gather(&w, Vec2::new(1280.0, 720.0), 0.3, 0.0, false, 1, 0.0, 0.0);
        assert_eq!(g.net_mode, 0, "gather defaults to single-player");
        let mut sp = field();
        sp.add_cloud(&g, &l);
        assert!(
            sp.slots.iter().any(|c| c.active),
            "netMode 0 still spawns clouds"
        );
    }

    #[test]
    fn c0570_update_cloud_layer_net_mode_head() {
        // `Main.cs:13445-13448`: `if (netMode == 1 || (netMode == 0 &&
        // gameMenu)) return;` — a client never steps the machine, the
        // single-player menu skips it, and a host runs it even in the menu.
        let mut rng = UnifiedRandom::new(9);
        let before = rng.peek();
        // Client (1): no decay, no Main.rand draw.
        let mut f = field();
        f.cloud_bg_active = 5.0;
        f.update_cloud_layer_with_net_mode(&mut rng, 0.0, 1, false, false, 1, false);
        assert_eq!(f.cloud_bg_active, 5.0, "a client skips updateCloudLayer");
        assert_eq!(rng.peek(), before, "no Main.rand draws on a client");
        // Single-player menu (0 && gameMenu): skipped.
        let mut f = field();
        f.cloud_bg_active = 5.0;
        f.update_cloud_layer_with_net_mode(&mut rng, 0.0, 1, false, false, 0, true);
        assert_eq!(f.cloud_bg_active, 5.0, "the single-player menu skips it");
        assert_eq!(rng.peek(), before, "no Main.rand draws in the menu");
        // Host (2): runs even with gameMenu true; 5.0 decays by
        // dayRate/num3 = 1/1 -> 4.0 (above 1, so no end-roll draw).
        let mut f = field();
        f.cloud_bg_active = 5.0;
        f.update_cloud_layer_with_net_mode(&mut rng, 0.0, 1, false, false, 2, true);
        assert_eq!(f.cloud_bg_active, 4.0, "a host runs updateCloudLayer");
        assert_eq!(rng.peek(), before, "the decay itself draws nothing");
        // The folded legacy entry keeps the old `game_menu` head (`weather.rs`
        // supplies `weather_after_early_return` + `game_menu && !is_host`).
        let mut f = field();
        f.cloud_bg_active = 5.0;
        f.update_cloud_layer(&mut rng, 0.0, 1, false, false, true);
        assert_eq!(f.cloud_bg_active, 5.0, "the folded game_menu gate holds");
        // ...and runs single-player in-world (`netMode == 0`, no menu).
        let mut f = field();
        f.cloud_bg_active = 5.0;
        f.update_cloud_layer(&mut rng, 0.0, 1, false, false, false);
        assert_eq!(f.cloud_bg_active, 4.0);
    }

    /// A07-0045 / `Cloud.cs:352-392`, `WorldGen.cs:11123-11130`, `:22721`:
    /// the drunk-menu cloud type override reads the generation-only `WorldGen`
    /// statics (`drunkWorldGenText`, `dontStarveWorldGen`, `getGoodWorldGen`),
    /// never the persisted world seeds — outside world generation a DRUNK /
    /// DONT_STARVE / FOR_THE_WORTHY world keeps the normal cloud types.
    #[test]
    fn a07_0045_drunk_menu_cloud_types_are_generation_only() {
        use tr_core::seeds::SeedFlags;
        let l = lookups();
        // Persisted secret seeds in the world do NOT feed the env.
        let mut w = World::new("t".into(), 64, 64);
        w.seeds = SeedFlags::from(
            SeedFlags::DRUNK
                | SeedFlags::DONT_STARVE
                | SeedFlags::FOR_THE_WORTHY
                | SeedFlags::TENTH_ANNIVERSARY,
        );
        let persisted = CloudEnv::gather(
            &w,
            Vec2::new(1280.0, 720.0),
            0.0,
            0.0,
            true,
            1,
            0.0,
            0.0,
        );
        assert!(
            !persisted.drunk_world_text
                && !persisted.dont_starve_gen
                && !persisted.get_good_gen
                && !persisted.only_shimmer_ocean,
            "persisted seeds never turn the takeover on"
        );
        let kind_after = |env: &CloudEnv, scale: f32| {
            let mut f = field();
            f.slots[0] = Cloud {
                scale,
                kind: 3,
                active: true,
                alpha: 1.0,
                ..Default::default()
            };
            f.update_one(0, env, &l);
            f.slots[0].kind
        };
        // Menu open, no running generation job: every cloud keeps its type.
        let plain = persisted.with_gen_flags(SeedFlags::default());
        for s in [0.65, 0.75, 0.85, 0.95, 1.1] {
            assert_eq!(
                kind_after(&plain, s),
                3,
                "persisted seeds keep the cloud type at scale {s}"
            );
        }
        // Generation job active: the WorldGen statics decide the type.
        let drunk = persisted.with_gen_flags(SeedFlags::from(SeedFlags::DRUNK));
        assert!(
            drunk.drunk_world_text
                && !drunk.dont_starve_gen
                && !drunk.get_good_gen
                && !drunk.only_shimmer_ocean
        );
        assert_eq!(kind_after(&drunk, 1.1), 28, "drunk -> type 28");
        // In-world (`game_menu` false) the takeover is inert even mid-gen.
        let mut in_world = drunk;
        in_world.game_menu = false;
        assert_eq!(kind_after(&in_world, 1.1), 3);

        let ds = persisted.with_gen_flags(SeedFlags::from(
            SeedFlags::DRUNK | SeedFlags::DONT_STARVE,
        ));
        assert_eq!(kind_after(&ds, 0.65), 40);
        assert_eq!(kind_after(&ds, 0.75), 39);
        assert_eq!(kind_after(&ds, 0.85), 38);
        assert_eq!(kind_after(&ds, 0.95), 37);

        let ftw = persisted.with_gen_flags(SeedFlags::from(
            SeedFlags::DRUNK | SeedFlags::FOR_THE_WORTHY,
        ));
        assert_eq!(kind_after(&ftw, 0.75), 25);
        assert_eq!(kind_after(&ftw, 0.85), 26);

        let shimmer = persisted.with_gen_flags(SeedFlags::from(
            SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY,
        ));
        assert!(shimmer.only_shimmer_ocean);
        assert_eq!(kind_after(&shimmer, 0.75), 29);
        let remix = persisted.with_gen_flags(SeedFlags::from(
            SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY | SeedFlags::REMIX,
        ));
        assert!(!remix.only_shimmer_ocean);
        assert_eq!(kind_after(&remix, 0.75), 28);

        // Wiring: gather leaves the takeover off; the menu callers fill it
        // from the generation flags only.
        let src = include_str!("cloud.rs").replace("\r\n", "\n");
        let gather_at = src.find("pub(crate) fn gather(").expect("gather");
        let gather_body = &src[gather_at..gather_at + src[gather_at..].find("\n    }\n").expect("end")];
        assert!(gather_body.contains("drunk_world_text: false,"));
        assert!(!gather_body.contains(["world.seeds.contains(SeedFlags::DRUNK", ")"].concat().as_str()));
        assert!(!gather_body.contains("shimmer_ocean_generation(world.seeds)"));
        let draw = include_str!("app/frame/draw.rs").replace("\r\n", "\n");
        let menu_start = draw
            .find("fn menu_background_update(&mut self")
            .expect("menu_background_update");
        let menu_end = menu_start
            + draw[menu_start..]
                .find("fn bounce_oscillator(")
                .expect("end of menu_background_update");
        assert_eq!(
            draw[menu_start..menu_end].matches(".with_gen_flags(gen_flags)").count(),
            2,
            "both menu cloud updates take the generation flags"
        );
        let weather = include_str!("world_sim/weather.rs").replace("\r\n", "\n");
        assert!(weather.contains("crate::app::generation_seed_flags("));
        assert!(weather.contains(".with_gen_flags(gen_flags)"));
    }
}
