//! The dust layer: the `Dust` record and the 6000-slot pressure-gated pool of
//! `Main.dust`, with the verbatim `NewDust` spawn family
//! (`decompiled/Terraria/Dust.cs:11-426`, `NewDust` at `:76-263`).
//!
//! The C# keeps the pool as the static `Main.dust[6001]` array plus three
//! static pressure counters (`Dust.dCount`, `lavaBubbles`, `SandStormCount`,
//! `Dust.cs:13-17`); the port carries them on [`DustPool`], which the App owns
//! (Phase 2 of S1-E-1). Slot 6000 is the sentinel the C# returns when a spawn
//! is refused — it is never scanned, never drawn ([`DUST_SENTINEL`]).
//!
//! Everything player-visible here is a 1:1 transcription: the guard chain
//! (`:78-101`), the off-screen cull with the `400*(1-dCount)` margin
//! (`:102-108`), the first-inactive-slot scan and the five pressure bands rolled
//! on the caller's `UnifiedRandom` (`:110-159`), the default block with the
//! per-100 frame shift (`:160-200`), the `ChildSafety` re-type arm
//! (`:201-220`) and the per-type tweak chain (`:221-259`).
//!
//! Documented drops (each at its site below): the `Main.rand == null`
//! re-seed, the `Main.netMode == 2` server guard, the dead `Main.NoPooling`
//! realloc arm (`Main.cs:2279` sets it `false`), and the `customData` record
//! field (the `customData` followers live in `UpdateDust`, task S1-E-3).
//! `shader` (`Dust.cs:49`) is carried as the armor-shader item id in
//! [`Dust::shader`] (`0` = null; A10-0056: the Meowmere cart spark 2870
//! draws through `dye::shader_id_for` + the fx dye channel, the other spawn
//! sites stay dropped until wired).
//!
//! The pool draws from the **caller-passed** [`UnifiedRandom`] — the C#'s
//! global `Main.rand` interleaving across call sites is the S1-A-11 residual,
//! and per-consumer streams stay untouched here (the audit seed's "no
//! determinism change").

use crate::dust_physics::DustChildSpawn;
use crate::unified_random::UnifiedRandom;
use crate::world::World;
use glam::Vec2;

/// The draw seam the pool rolls on (S1-E-1 phase 2): the C# `Next`/`NextFloat`
/// conversions (`UnifiedRandom.cs:120-141`) over the **caller's** stream —
/// `Dust.NewDust` rolls `Main.rand`, and the port's clients keep their own
/// per-consumer streams (the minecart's and the sandstorm's splitmix state)
/// feeding them straight to [`DustPool::new_dust`]. One draw = one stream
/// step; no new streams or instances are created.
pub trait DustRng {
    /// `Next(max)` — `[0, max)`.
    fn next_max(&mut self, max: i32) -> i32;
    /// `Next(min, max)` — `[min, max)`.
    fn next_range(&mut self, min: i32, max: i32) -> i32;
    /// `Utils.NextFloat` (`Utils.cs:1225-1228`).
    fn next_float(&mut self) -> f32;
}

impl DustRng for UnifiedRandom {
    fn next_max(&mut self, max: i32) -> i32 {
        UnifiedRandom::next_max(self, max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        UnifiedRandom::next_range(self, min, max)
    }
    fn next_float(&mut self) -> f32 {
        UnifiedRandom::next_float(self)
    }
}

/// The refuse sentinel: `NewDust` returns 6000 when no slot is taken
/// (`Dust.cs:80` and passim); `Main.dust[6000]` exists but is never scanned
/// (`Main.cs:1716`, scan `Dust.cs:110`).
pub const DUST_SENTINEL: usize = 6000;

/// `DustID.Count` — the upper bound of the `Type` range guard
/// (`Dust.cs:98-101`: `if (Type < 0 || Type >= DustID.Count) return 6000;`).
/// The 1.4.6.2 enum's last member is 331, so 332 is the first refused id.
pub const DUST_ID_COUNT: i32 = 332;

/// The C# unchecked `(int)` float cast (ECMA-335 `conv.i4`): NaN and any
/// out-of-range value (incl. ±inf) become `int.MinValue` on the x86
/// `cvttss2si` the vanilla runs — NOT Rust's saturating `as i32`. Used by
/// the `NewDust` cull rectangle (`Dust.cs:102-103`), whose position can drift
/// to a degenerate value (velocity is never clamped before it moves).
pub fn csharp_int_cast(x: f32) -> i32 {
    // The in-range window: [-2^31, 2^31). NaN fails `contains`.
    if (-2147483648.0..2147483648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}

/// XNA `Microsoft.Xna.Framework.Color` as sRGB bytes — the C# `Dust.color`
/// carrier. `default(Color)` and `Color.Transparent` are both all-zero
/// (`Dust.cs:211`, cf. `MapHelper.cs:214/1696`); the draw side converts to
/// linear `[f32; 4]` when this record is rendered (E-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// `Color.Transparent` (XNA/FNA): the packed-zero colour `(0, 0, 0, 0)`,
    /// the same value as `default(Color)` — Terraria's `MapHelper.Initialize`
    /// relies on that identity: `Color[] array8 = new Color[13]` leaves unset
    /// option slots at `(0,0,0,0)` and the counter at `MapHelper.cs:1696`
    /// stops only when `array8[num18] == Color.Transparent` (a
    /// white-at-alpha-0 reading would force every `tileOptionCounts` row to
    /// 13). The ChildSafety re-type (`Dust.cs:211`) writes this one.
    pub const TRANSPARENT: Color = Color {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    /// `Color.White`.
    pub const WHITE: Color = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// One dust record — `Dust.cs:11-53` with the three statics moved to
/// [`DustPool`]. `shader` (`ArmorShaderData`, `Dust.cs:49`) is carried as the
/// armor-shader item id in [`Dust::shader`] (`0` = null). `customData`
/// (`Dust.cs:51`) is carried
/// only for the tag kinds the follower arms read: a `Color`
/// ([`Dust::custom_color`]), an NPC slot ([`Dust::custom_npc`]), a follower
/// point ([`Dust::custom_vec`]), an int tag ([`Dust::custom_int`]) and a
/// float tag ([`Dust::custom_float`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dust {
    /// The slot's own index, written once at pool init (`Main.cs:6971-6975`).
    /// `CloneDust`'s early return compares it against `maxDustToDraw`
    /// (`Dust.cs:272`).
    pub dust_index: usize,
    pub position: Vec2,
    pub velocity: Vec2,
    pub fade_in: f32,
    pub no_gravity: bool,
    pub scale: f32,
    pub rotation: f32,
    pub no_light: bool,
    pub no_light_emittance: bool,
    pub full_bright: bool,
    pub active: bool,
    /// C# `Dust.type` (`Dust.cs:41`).
    pub dust_type: i32,
    pub color: Color,
    /// C# `Dust.shader` (`Dust.cs:49`) as the armor shader's item id
    /// (`GameShaders.Armor.GetShaderFromItemId`, A10-0056): `0` = null, else
    /// a `dye::shader_id_for(kind)` item (2870 = the Meowmere cart's Living
    /// Rainbow). Cleared on spawn (`Dust.cs:183`) and copied by `CloneDust`
    /// (`:290`).
    pub shader: u16,
    /// C# `Dust.customData` when it holds a `Color` (`Dust.cs:51`, `:2347`) —
    /// set ONLY where C# writes `customData = dust.color`
    /// (`ParticleOrchestrator.cs:1175/1188/1203`, `StormLightningParticle.cs:216`,
    /// `Projectile.cs:40513`); `None` = no `Color` customData. Cleared on spawn
    /// (`Dust.cs:184`) and copied by `CloneDust` (`:291`).
    pub custom_color: Option<Color>,
    /// C# `Dust.customData` when it holds an `NPC` (`Dust.cs:51`,
    /// `:2405-2409`, `:1352-1371`) — the `Main.npc` slot whose per-tick
    /// displacement `position - oldPosition` the type-272 / type-31 followers
    /// add to `position`. `None` = no NPC customData. Cleared on spawn
    /// (`Dust.cs:184`) and copied by `CloneDust` (`:291`).
    pub custom_npc: Option<usize>,
    /// C# `Dust.customData` when it holds a `Vector2` (`Dust.cs:51`) — the
    /// follower point read by the 228/229/279 arm (`Dust.cs:913-920`) and the
    /// type-269 arm (`Dust.cs:1122-1126`). Set by the spawners
    /// (`customData = Center` / `Center + (2,10)`). Cleared on spawn
    /// (`Dust.cs:184`) and copied by `CloneDust` (`:291`).
    pub custom_vec: Option<Vec2>,
    /// C# `Dust.customData` when it holds an `int` (`Dust.cs:51`) — the 0/1
    /// tag read by the 259/6/158/135 solid-contact damp (`Dust.cs:609-628`).
    /// Cleared on spawn (`Dust.cs:184`) and copied by `CloneDust` (`:291`).
    pub custom_int: Option<i32>,
    /// C# `Dust.customData` when it holds a `float` (`Dust.cs:51`) — the
    /// type-75 CursedTorch light scale (`Dust.cs:940-943`) and the type-31
    /// velocity sink (`Dust.cs:1347-1350`). Cleared on spawn (`Dust.cs:184`)
    /// and copied by `CloneDust` (`:291`).
    pub custom_float: Option<f32>,
    /// C# `Dust.customData` when it holds a `Player` (`Dust.cs:51`) — the
    /// type-228/229/279 follower that translates by `player.position -
    /// player.oldPosition` (`Dust.cs:908-912`). Cleared on spawn
    /// (`Dust.cs:184`) and copied by `CloneDust` (`:291`).
    pub custom_player: bool,
    /// C# `Dust.customData` when it holds a `Projectile` (`Dust.cs:51`) — the
    /// `Main.projectile` slot the gem-dust 86-92/286 follower translates by
    /// `projectile.position - projectile.oldPosition` while active
    /// (`Dust.cs:583-590`; set by the 618 tether, `Projectile.cs:35466`).
    /// `None` = no Projectile customData. Cleared on spawn (`Dust.cs:184`) and
    /// copied by `CloneDust` (`:291`).
    pub custom_projectile: Option<usize>,
    pub alpha: i32,
    /// C# `Rectangle frame` (`Dust.cs:47`) — the 8×8 sheet cell
    /// (`frame.X = 10*Type`, per-100 shift, `Dust.cs:181-193`).
    pub frame_x: i32,
    pub frame_y: i32,
    pub frame_w: i32,
    pub frame_h: i32,
    pub first_frame: bool,
    /// Transient per-tick snapshot (NOT a C# `Dust` field, `Dust.cs:11-53`):
    /// the `dust.scale` the C# arm reads at its `Lighting.AddLight` in the
    /// second chain (`Dust.cs:1135-2389`), stamped by
    /// `dust_physics::type_chain` BEFORE that arm's post-AddLight scale writes
    /// and BEFORE the generic fadeIn/burn-out/noGravity tail. The light feed
    /// (`dust_lights_b.rs::light_scale`) reads this instead of the
    /// end-of-update `scale`.
    pub light_scale_sample: f32,
    /// Transient per-tick snapshot (NOT a C# `Dust` field): `dust.scale` at
    /// the moment the FIRST-ladder `AddLight` arm reads it
    /// (`Dust.cs:491-1121`), stamped by `dust_physics::type_chain`. Entry
    /// scale for every arm — the light precedes the arm's own post-light
    /// writes (309 `*= 0.97` `:497`, 230 `+= 0.02` `:658`, 261 drift
    /// `:726-735`) — and re-stamped after the decrement for 206 (`:815`) and
    /// 174 (`:880`), whose `AddLight` follows it. `None` = not stamped
    /// (direct test records); `dust_lights::pre_ramp_scale` then falls back
    /// to inverting the POST-update record. Carries the fadeIn
    /// ramp-crossing tick exactly (C# branches on the PRE-update `fadeIn`,
    /// `Dust.cs:2158`).
    pub arm_light_scale: Option<f32>,
    /// Transient per-tick snapshot (NOT a C# `Dust` field): `dust.position`
    /// at the entry of `dust_physics::type_chain`, BEFORE the arm's
    /// `customData` Player/Projectile/NPC follower shifts it. The first- and
    /// second-ladder arms whose `Lighting.AddLight` precedes the follower
    /// (`Dust.cs:514`/`:574`/`:635`/`:706`/`:724`/`:1516`/`:2291-2303`/
    /// `:2331`/`:2389`) anchor on this stamp; the post-follower arms
    /// (27/45, 267, 228/229/279, the 226 `:2352` second light) read the
    /// stored `position`. `None` = not stamped (direct test records) — the
    /// light feeds fall back to `position`.
    pub arm_light_pos: Option<Vec2>,
    /// Transient per-tick flag (NOT a C# `Dust` field): this slot ran the
    /// `Dust.UpdateDust` body this tick (`particles.rs::update_dust_impl`).
    /// The second-chain light feed emits for `lit` slots even when the body
    /// later set `active = false` (C# has no `continue` after the in-body
    /// kills, `Dust.cs:449-452`, `:2465-2468`).
    pub lit: bool,
}

impl Dust {
    /// `Dust.HackFrame` (`Dust.cs:305-316`): recompute the sheet cell for a
    /// new type, drawing the row on the passed stream (`Main.rand.Next(3)`).
    pub fn hack_frame(&mut self, rng: &mut UnifiedRandom, dust_type: i32) {
        self.frame_x = 10 * dust_type;
        self.frame_y = 10 * rng.next_max(3);
        let mut num = dust_type;
        while num >= 100 {
            num -= 100;
            self.frame_x -= 1000;
            self.frame_y += 30;
        }
    }
}

/// `Terraria.GameContent.ChildSafety` — the blood gate. The C# `SafeDust`
/// table is `CreateBoolSet(true, 5, 227, 273, 237, 248, 249, 250, 251)`
/// (`ChildSafety.cs:13`); `SetFactory.CreateBoolSet` fills the default state
/// and flips the listed ids (`SetFactory.cs:97-109`), so `DangerousDust(id)`
/// is true exactly for the listed ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildSafety {
    /// `ChildSafety.Disabled` — `true` by default (`ChildSafety.cs:15`), i.e.
    /// the gate is off until the App arms it (`Settings::blood` off → armed).
    pub disabled: bool,
}

impl Default for ChildSafety {
    fn default() -> Self {
        Self { disabled: true }
    }
}

/// The dust ids `DangerousDust` re-types to 16 (`ChildSafety.cs:13` — the
/// blood family).
const DANGEROUS_DUST: &[i32] = &[5, 227, 273, 237, 248, 249, 250, 251];

impl ChildSafety {
    /// `ChildSafety.DangerousDust` (`ChildSafety.cs:22-25`):
    /// `!SafeDust[id]`, true exactly for [`DANGEROUS_DUST`].
    pub fn dangerous_dust(id: i32) -> bool {
        DANGEROUS_DUST.contains(&id)
    }
}

/// The per-call inputs the C# reads as `Main` statics during `NewDust`
/// (`Dust.cs:78-101`). There is no `netMode` field: the port is single-player
/// and the `netMode == 2` server guard (`Dust.cs:94-97`) is a documented drop.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpawnCtx {
    /// `Main.gameMenu` (`Dust.cs:78`).
    pub game_menu: bool,
    /// `Main.gamePaused` (`Dust.cs:86`).
    pub game_paused: bool,
    /// `WorldGen.isGeneratingOrLoadingWorld` (`Dust.cs:90`).
    pub generating: bool,
    /// `Main.screenPosition` (`Dust.cs:103`).
    pub screen_position: Vec2,
    /// `Main.screenWidth` / `Main.screenHeight` (`Dust.cs:103`), as exact
    /// whole floats.
    pub screen_size: Vec2,
    /// `Main.maxDustToDraw` — the live per-frame value (`Dust.cs:121` passim).
    pub max_dust_to_draw: i32,
}

/// The per-tick inputs `Dust.UpdateDust` reads as statics (`Dust.cs:428-2500`,
/// S1-E-3). Deliberately NOT a reuse of [`SpawnCtx`]: its `screen_height`
/// scalar (`Dust.cs:2420`) differs in kind from the spawn cull's `screen_size`
/// box, and the update reads no menu/generating guard.
pub struct UpdateCtx {
    /// `Main.maxDustToDraw` — the loop's budget split (`Dust.cs:442`).
    pub max_dust_to_draw: i32,
    /// `Main.screenPosition` (`Dust.cs:2420`).
    pub screen_position: Vec2,
    /// `Main.screenHeight` (`Dust.cs:2420`).
    pub screen_height: f32,
}

/// The wet probe seam for the type-34 arm: `Collision.WetCollision(pos, 4, 4)`
/// (`Dust.cs:255`). The port's probe lives in `tr-app` (`player.rs::
/// wet_collision`, the `Collision.cs:1572-1651` port), which tr-core cannot
/// depend on — the App injects it once at pool init. `None` = always dry (a
/// world with no liquid never reports wet), so type 34 then deactivates.
type WetProbe = Box<dyn Fn(&World, f32, f32, f32, f32) -> bool>;

/// The `Main.dust` pool: 6001 slots (0..6000 scanned, 6000 the sentinel) plus
/// the three C# statics (`Dust.cs:13-17`) and `Main.snowDust` (`Main.cs:702`,
/// a Main static the type-76 arm feeds — W4-d130).
pub struct DustPool {
    slots: Vec<Dust>,
    /// `Dust.dCount` — pool pressure for the cull margin (`Dust.cs:102`); the
    /// low band resets it (`:158`), `UpdateDust` increments it (`:448`, E-3).
    pub d_count: f32,
    /// `Dust.lavaBubbles` (`Dust.cs:15`); the head reset (`:435`) + the
    /// inline type-35 increment (`:483`) maintain it — the retro lava-bubble
    /// draw gate reads it (`Main.cs:59398`, W4-g13's canonical increment).
    pub lava_bubbles: i32,
    /// `Dust.SandStormCount` (`Dust.cs:17`); its consumers are E-3.
    pub sand_storm_count: i32,
    /// `Main.snowDust` (`Main.cs:702`): reset per `UpdateDust` head
    /// (`Dust.cs:436`), `++` per live type-76 slot (`Dust.cs:1822`); the
    /// snowfall budget reads it (`Main.cs:13326`). The shared tick's
    /// `type_chain` 76 arm feeds it through the env delta (W4-d50 wiring,
    /// the d54 ONE-EDIT hunk `84eb739b` — the d130 field union).
    pub snow_dust: i32,
    /// A05-0115 — `Lighting.AddLight` intents queued by emitters that hold
    /// no `EntityLights` sink (`ParticleOrchestrator.cs:3635`
    /// `Spawn_LightningSmall`): `(tile x, tile y, rgb)`. The frame pass
    /// drains this into the per-frame light list; never read by `Dust` logic.
    pub pending_lights: Vec<(i32, i32, [f32; 3])>,
    /// The blood gate; `disabled` defaults `true` (`ChildSafety.cs:15`).
    pub child_safety: ChildSafety,
    wet_probe: Option<WetProbe>,
}

impl Default for DustPool {
    fn default() -> Self {
        Self::new()
    }
}

impl DustPool {
    /// `Main.dust = new Dust[6001]` with `dustIndex = j` per slot
    /// (`Main.cs:1716`, `:6971-6975`).
    pub fn new() -> Self {
        Self::with_slots(DUST_SENTINEL)
    }

    /// A scratch pool with `n` usable slots (+ the final sentinel slot)
    /// instead of `Main.dust`'s 6001 — for the test-only shims that run one
    /// arm on a handful of bodies (`projectile_ai_djinn::curse_ai`, B2
    /// confirm). The scanners stop before the final slot (`len - 1`, capped
    /// at [`DUST_SENTINEL`]), mirroring the C# scan `0..6000` that never
    /// touches the sentinel — so a small pool spawns at most `n` bodies. An
    /// exhausted pool still returns [`DUST_SENTINEL`]; only the full pool has
    /// that index, and the overwrite helpers skip the write when it is out of
    /// range (the C# writes its never-scanned `Main.dust[6000]`, which no
    /// scan or draw observes).
    pub fn with_slots(n: usize) -> Self {
        let mut slots = vec![Dust::default(); n + 1];
        for (i, slot) in slots.iter_mut().enumerate() {
            slot.dust_index = i;
        }
        Self {
            slots,
            d_count: 0.0,
            lava_bubbles: 0,
            sand_storm_count: 0,
            snow_dust: 0,
            pending_lights: Vec::new(),
            child_safety: ChildSafety::default(),
            wet_probe: None,
        }
    }

    /// The whole slot array, sentinel included (`Main.dust`).
    pub fn slots(&self) -> &[Dust] {
        &self.slots
    }

    /// Mutable slot array (the per-type AI arms iterate it, Phase 2).
    pub fn slots_mut(&mut self) -> &mut [Dust] {
        &mut self.slots
    }

    /// `Main.dust[i]`.
    pub fn slot(&self, i: usize) -> &Dust {
        &self.slots[i]
    }

    /// `Main.dust[i]` mutable.
    pub fn slot_mut(&mut self, i: usize) -> &mut Dust {
        &mut self.slots[i]
    }

    /// Inject the type-34 wet probe (`Dust.cs:255`); see [`WetProbe`].
    pub fn set_wet_probe(&mut self, probe: WetProbe) {
        self.wet_probe = Some(probe);
    }

    /// `Dust.UpdateDust` (`Dust.cs:428-2500`) — the generic per-tick loop,
    /// verbatim (S1-E-3): the head + counter resets, the `i < maxDustToDraw`
    /// split whose `else` arm kills the past-budget slots (`:2470-2473`),
    /// `dCount++` per active slot (`:448`), the `scale > 10` kill (no
    /// `continue` — the C# body falls through, `:449-452`), the ChildSafety
    /// firstFrame re-type arm (`:453-474`, rolled on the caller's stream),
    /// `position += velocity` (`:485`), the per-type hook (the `:486-2411`
    /// chain + its standalone arms are S1-E-2's), the gravity tail as the
    /// chain's final `else if` (`:2412-2419`), the screen-bottom kill
    /// (`:2420-2423`), the `dCount` nibbles (`:2424-2444`) and the `num86`
    /// floor ladder (`:2445-2464`) with the scale-floor kill (`:2465-2468`).
    ///
    /// **Two C# dead arms, ported dead.** (a) The live counter `num` is
    /// declared at `:434` and never incremented anywhere in the pass, so the
    /// post-loop recompute (`:2475-2499`) always falls to its final
    /// `else { dCount = 0f }`. (b) The nibble/floor comparisons use `==`
    /// against `Dust.dCount`, which the pass leaves integral (reset to 0, then
    /// `++` per active slot), so 0.5/0.6/0.7/0.8/0.9 never matches in any
    /// reachable state. Both blocks are transcribed verbatim, citation
    /// attached — the port mirrors the source, not a tidied one.
    ///
    /// The `customData` follower arms (325/its family, `:499-528`-region)
    /// and the light arms ride the same hook position; they are S1-E-2's.
    ///
    /// The hook receives the SAME stream the head rolls (W4-d50 wiring): the
    /// C# chain draws `Main.rand` (`dust_physics`'s census), so the hook body
    /// (`dust_physics::type_chain`) needs the caller's `rng` — one stream, no
    /// new instances (the S1-E-3 rule).
    pub fn update_dust<R: DustRng>(
        &mut self,
        ctx: &UpdateCtx,
        rng: &mut R,
        mut type_arm: impl FnMut(&mut Dust, &mut R) -> bool,
    ) {
        self.update_dust_impl(ctx, rng, |d, r, _| type_arm(d, r), None);
    }

    /// `Dust.UpdateDust` with the C#'s **mid-pass** child `NewDust` (the
    /// 159/164/173/160/162 arms, `Dust.cs:1158-1163` and the siblings): the
    /// `type_arm` hook appends [`DustChildSpawn`] requests to the sink it is
    /// handed, and each request is allocated by [`Self::new_dust`] at the
    /// triggering slot — on the same stream position, with the running
    /// `Dust.dCount` the `:102` cull reads — instead of after the whole pass.
    /// A child that lands in a slot **after** the current one is therefore
    /// revisited by this same loop and takes its first update on the spawn
    /// tick, exactly as the C#'s `for (int i = 0; i < 6000; i++)` scan does
    /// (`:110-116`).
    pub fn update_dust_spawning<R: DustRng>(
        &mut self,
        ctx: &UpdateCtx,
        rng: &mut R,
        spawn_ctx: &SpawnCtx,
        world: &World,
        mut type_arm: impl FnMut(&mut Dust, &mut R, &mut Vec<DustChildSpawn>) -> bool,
    ) {
        self.update_dust_impl(ctx, rng, &mut type_arm, Some((spawn_ctx, world)));
    }

    /// The shared `Dust.UpdateDust` body. `children` enables the inline child
    /// allocation (only [`Self::update_dust_spawning`] passes it).
    fn update_dust_impl<
        R: DustRng,
        F: FnMut(&mut Dust, &mut R, &mut Vec<DustChildSpawn>) -> bool,
    >(
        &mut self,
        ctx: &UpdateCtx,
        rng: &mut R,
        mut type_arm: F,
        children: Option<(&SpawnCtx, &World)>,
    ) {
        let max = ctx.max_dust_to_draw.max(0) as usize;
        let child_safety_on = !self.child_safety.disabled;
        // `:434` — the live counter, never incremented below (dead, see the
        // method doc); it exists for the verbatim post-loop ladder.
        let num = 0;
        // `:435-438` — the head resets. `Main.snowDust` is a `Main` static
        // (`Main.cs:702`, read at `:13326`); the pool carries it since the
        // W4-d50 wiring (the d130 field union) — the type-76 arm (`:1822`)
        // feeds it through the tick's env delta, the snowfall budget reads it.
        self.lava_bubbles = 0;
        self.sand_storm_count = 0;
        self.snow_dust = 0;
        let mut d_count = self.d_count;
        let bottom = ctx.screen_position.y + ctx.screen_height;
        // The child `NewDust` requests the hook appends (see
        // [`Self::update_dust_spawning`]); empty and unused on the plain path.
        let mut child_requests: Vec<DustChildSpawn> = Vec::new();
        for i in 0..self.slots.len().saturating_sub(1).min(DUST_SENTINEL) {
            if i >= max {
                // `:2470-2473` — the else arm: past-budget slots die, active or not.
                self.slots[i].active = false;
                self.slots[i].lit = false;
                continue;
            }
            if !self.slots[i].active {
                // Dead slot: no UpdateDust body this tick, so no light arm.
                // C1089: checked before any struct copy so the 6000-slot scan
                // touches inactive slots in place.
                self.slots[i].lit = false;
                continue;
            }
            // `:441` — this slot ran the body: its light arm fires this tick
            // even if the body later sets `active = false` (the C# shape).
            // `:448` — the running pressure (the spawn cull/bands read it).
            d_count += 1.0;
            if children.is_none() {
                // C1089: the common `UpdateDust` pass borrows the live slot in
                // place (the C# `Dust dust = Main.dust[i]` is a reference); no
                // ~200-byte struct copy per active slot. Only the spawning path
                // below still snapshots the slot, because its inline `NewDust`
                // borrows the whole pool.
                let dust = &mut self.slots[i];
                let matched = Self::update_slot_pre(
                    dust,
                    rng,
                    &mut type_arm,
                    child_safety_on,
                    &mut self.lava_bubbles,
                    &mut child_requests,
                );
                Self::update_slot_tail(dust, matched, bottom, d_count);
                continue;
            }
            let mut dust = self.slots[i];
            let matched = Self::update_slot_pre(
                &mut dust,
                rng,
                &mut type_arm,
                child_safety_on,
                &mut self.lava_bubbles,
                &mut child_requests,
            );
            if let Some((spawn_ctx, world)) = children {
                // `Dust.cs:441` — `Dust dust = Main.dust[i]` is a REFERENCE:
                // the body's writes so far (including the `scale > 10` /
                // ChildSafety deactivation) are already on the slot, so the
                // inline `NewDust` scan can reuse the deactivated slot `i`.
                // Publish the local copy before draining so the scan sees the
                // same live record the C# does.
                self.slots[i] = dust;
                let mut reused_self = false;
                for s in child_requests.drain(..) {
                    // `Dust.dCount` is the running per-pass counter at the
                    // `:448` increment (the cull margin's input).
                    self.d_count = d_count;
                    let idx = self.new_dust(
                        rng,
                        spawn_ctx,
                        world,
                        s.position,
                        s.width,
                        s.height,
                        s.dust_type,
                        0.0,
                        0.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    // `NewDust`'s low-pressure band rewrites the static
                    // `Dust.dCount = 0f` (`:158`); the running count follows.
                    d_count = self.d_count;
                    // The C#'s post-writes (`:1161-1162` family): the sentinel
                    // slot is written too on a refusal (the C# shape).
                    if let Some(child) = self.slots.get_mut(idx) {
                        child.no_gravity = true;
                        if idx == i {
                            // `Dust.cs:441` — `dust` aliases `Main.dust[i]`:
                            // when `NewDust` reuses the just-deactivated slot
                            // `i`, the RHS `dust.scale` is the fresh child's
                            // own scale (`:1162` `* 2.5f`).
                            child.scale *= s.scale_mul;
                        } else {
                            // `Dust.cs:1161-1162`: `dust.scale` is read at the
                            // `NewDust` call (before the burn-out tail
                            // `:2196-2206` steps the parent), so the child uses
                            // the push-time parent scale recorded on the request.
                            child.scale = s.parent_scale * s.scale_mul;
                        }
                    }
                    if idx == i {
                        reused_self = true;
                    }
                }
                if reused_self {
                    // The child took slot `i` while the C# local `dust` still
                    // aliases `Main.dust[i]`: the tail below runs on the live
                    // child record instead of the stale parent copy
                    // (`Dust.cs:441`, `:270-293`), so the clone is not
                    // overwritten by the write-back.
                    dust = self.slots[i];
                }
            }
            Self::update_slot_tail(&mut dust, matched, bottom, d_count);
            self.slots[i] = dust;
        }
        // `:2475-2499` — the recompute ladder over the (never-incremented)
        // live count: only its final `else { dCount = 0f }` is reachable.
        let num87 = num;
        if num87 as f64 > ctx.max_dust_to_draw as f64 * 0.9 {
            d_count = 0.9;
        } else if num87 as f64 > ctx.max_dust_to_draw as f64 * 0.8 {
            d_count = 0.8;
        } else if num87 as f64 > ctx.max_dust_to_draw as f64 * 0.7 {
            d_count = 0.7;
        } else if num87 as f64 > ctx.max_dust_to_draw as f64 * 0.6 {
            d_count = 0.6;
        } else if num87 as f64 > ctx.max_dust_to_draw as f64 * 0.5 {
            d_count = 0.5;
        } else {
            d_count = 0.0;
        }
        self.d_count = d_count;
    }

    /// The `Dust.UpdateDust` slot body up to the hook: the `scale > 10` kill,
    /// the ChildSafety firstFrame re-type (`Dust.cs:453-474`, C0647 clears
    /// `shader`/`customData`), the pre-move shrink+lift, the type-35
    /// `lavaBubbles` increment, the move and the hook call. Returns the hook's
    /// `matched` flag for the gravity tail.
    fn update_slot_pre<R: DustRng, F: FnMut(&mut Dust, &mut R, &mut Vec<DustChildSpawn>) -> bool>(
        dust: &mut Dust,
        rng: &mut R,
        type_arm: &mut F,
        child_safety_on: bool,
        lava_bubbles: &mut i32,
        child_requests: &mut Vec<DustChildSpawn>,
    ) -> bool {
        dust.lit = true;
        if dust.scale > 10.0 {
            dust.active = false;
        }
        if dust.first_frame && child_safety_on && ChildSafety::dangerous_dust(dust.dust_type) {
            if rng.next_max(2) == 0 {
                dust.first_frame = false;
                dust.dust_type = 16;
                dust.scale = rng.next_float() * 1.6 + 0.3;
                dust.color = Color::TRANSPARENT;
                dust.frame_x = 10 * dust.dust_type;
                dust.frame_y = 10 * rng.next_max(3);
                // `Dust.cs:463-464`: `dust.shader = null; dust.customData = null;`
                // — the re-typed slot drops the old occupant's shader and tags
                // (C0647), matching the spawn reset (`:183-184`).
                dust.shader = 0;
                dust.custom_color = None;
                dust.custom_npc = None;
                dust.custom_vec = None;
                dust.custom_int = None;
                dust.custom_float = None;
                dust.custom_player = false;
                dust.custom_projectile = None;
                let num2 = dust.dust_type / 100;
                dust.frame_x -= 1000 * num2;
                dust.frame_y += 30 * num2;
                dust.no_gravity = true;
            } else {
                dust.active = false;
            }
        }
        // `:475-480` — the 299/300/301/305 pre-move shrink+lift, BEFORE the
        // move (the W4-d50 wiring; `dust_physics::pre_move` owns the
        // statements, research/69 §4 — the skeleton lacked them).
        crate::dust_physics::pre_move(dust);
        // `:481-484` — the lava-bubble budget: every live type-35 slot
        // increments the static BEFORE the move (the C# order). The head reset
        // (`:435`) above zeroes it each pass; the draw-path
        // `Dust.lavaBubbles < 200` gate (`Main.cs:59398`, the retro
        // lava-bubble pair, W4-g13) reads the running total. No RNG draw.
        // CANONICAL increment — d50's `pre_move` 35 arm is stripped
        // (research/69 §4 strip-contract): exactly one per live 35.
        if dust.dust_type == 35 {
            *lava_bubbles += 1;
        }
        // `:485` — the move.
        dust.position += dust.velocity;
        // `:486-2411` — the per-type chain + its standalone arms: the hook is
        // `dust_physics::type_chain` (the W4-d50 wiring); it returns true when
        // a SECOND-chain arm matched, because the generic gravity tail below
        // is the chain's final `else if` (`:2412`) and must not run when an arm
        // did.
        type_arm(dust, rng, child_requests)
    }

    /// The `Dust.UpdateDust` tail after the hook / inline children: the
    /// gravity/no-gravity drift (`:2412-2419`), the screen-bottom kill
    /// (`:2420-2423`), the dead `== dCount` nibbles (`:2424-2444`) and the
    /// `num86` scale-floor kill (`:2445-2468`).
    fn update_slot_tail(dust: &mut Dust, matched: bool, bottom: f32, d_count: f32) {
        if !matched && dust.dust_type != 304 && dust.no_gravity {
            // `:2412-2419` — the no-gravity drift; `fadeIn` gates the scale.
            dust.velocity *= 0.92;
            if dust.fade_in == 0.0 {
                dust.scale -= 0.04;
            }
        }
        if dust.position.y > bottom {
            dust.active = false;
        }
        // `:2424-2444` — the `==` dCount nibbles (dead: dCount is integral,
        // see the method doc). Transcribed verbatim.
        if d_count == 0.5 {
            dust.scale -= 0.001;
        }
        if d_count == 0.6 {
            dust.scale -= 0.0025;
        }
        if d_count == 0.7 {
            dust.scale -= 0.005;
        }
        if d_count == 0.8 {
            dust.scale -= 0.01;
        }
        if d_count == 0.9 {
            dust.scale -= 0.02;
        }
        // `:2445-2464` — the `num86` scale floor (same dead `==` form).
        let mut num86 = 0.1f32;
        if d_count == 0.5 {
            num86 = 0.11;
        }
        if d_count == 0.6 {
            num86 = 0.13;
        }
        if d_count == 0.7 {
            num86 = 0.16;
        }
        if d_count == 0.8 {
            num86 = 0.22;
        }
        if d_count == 0.9 {
            num86 = 0.25;
        }
        if dust.scale < num86 {
            dust.active = false;
        }
    }

    /// `Dust.NewDust`'s pre-loop guard chain and off-screen cull
    /// (`Dust.cs:78-108`): `true` when the call proceeds to the slot scan,
    /// `false` when it returns [`DUST_SENTINEL`] before any RNG draw.
    pub fn new_dust_precheck(&self, ctx: &SpawnCtx, position: Vec2, dust_type: i32) -> bool {
        // Guards (`Dust.cs:78-97`). The `Main.rand == null` re-seed
        // (`:82-85`) has no port equivalent: streams are caller-owned and
        // never null.
        if ctx.game_menu {
            return false;
        }
        if ctx.game_paused {
            return false;
        }
        if ctx.generating {
            return false;
        }
        // `Main.netMode == 2` (`:94-97`): server-only, dropped (single-player
        // port).
        // `Type < 0 || Type >= DustID.Count` (`:98-101`): the id-range arm sits
        // between the `netMode == 2` drop and the cull in the C# order.
        if !(0..DUST_ID_COUNT).contains(&dust_type) {
            return false;
        }
        // Off-screen cull (`:102-108`): margin `num = (int)(400f*(1f-dCount))`.
        // The `(int)` casts use the .NET `cvttss2si` conversion ([`csharp_int_cast`]),
        // not Rust's saturating `as i32` (a NaN/huge position differs).
        let margin = csharp_int_cast(400.0f32 * (1.0f32 - self.d_count));
        let rx = csharp_int_cast(ctx.screen_position.x - margin as f32);
        let ry = csharp_int_cast(ctx.screen_position.y - margin as f32);
        let rw = ctx.screen_size.x as i32 + margin * 2;
        let rh = ctx.screen_size.y as i32 + margin * 2;
        let sx = csharp_int_cast(position.x);
        let sy = csharp_int_cast(position.y);
        // XNA `Rectangle.Intersects`: strict `<` on both axes.
        rx < sx + 10 && sx < rx + rw && ry < sy + 10 && sy < ry + rh
    }

    /// `Dust.NewDust` (`Dust.cs:76-263`) — the only allocator, verbatim:
    /// guards → cull → scan + pressure bands → default block → ChildSafety →
    /// per-type tweaks. Returns the slot index, or [`DUST_SENTINEL`]. The
    /// pressure bands and the default block roll the caller's stream (see
    /// [`DustRng`]).
    #[allow(clippy::too_many_arguments)]
    pub fn new_dust<R: DustRng>(
        &mut self,
        rng: &mut R,
        ctx: &SpawnCtx,
        world: &World,
        position: Vec2,
        width: i32,
        height: i32,
        dust_type: i32,
        speed_x: f32,
        speed_y: f32,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        // Guards (`Dust.cs:78-97`) + off-screen cull (`:102-108`), before any
        // RNG draw.
        if !self.new_dust_precheck(ctx, position, dust_type) {
            return DUST_SENTINEL;
        }
        let armed = !self.child_safety.disabled;
        let mut result = DUST_SENTINEL;
        for i in 0..self.slots.len().saturating_sub(1).min(DUST_SENTINEL) {
            if self.slots[i].active {
                continue;
            }
            // `Main.NoPooling` realloc arm (`:117-120`) is dead —
            // `Main.NoPooling = false` (`Main.cs:2279`) — dropped.
            // Pressure bands (`:121-159`), each on the caller's stream. A
            // refusal returns without touching `d_count`.
            let fi = i as f64;
            let max = ctx.max_dust_to_draw as f64;
            if fi > max * 0.9 {
                if rng.next_max(4) != 0 {
                    return DUST_SENTINEL;
                }
            } else if fi > max * 0.8 {
                if rng.next_max(3) != 0 {
                    return DUST_SENTINEL;
                }
            } else if fi > max * 0.7 {
                if rng.next_max(2) == 0 {
                    return DUST_SENTINEL;
                }
            } else if fi > max * 0.6 {
                if rng.next_max(4) == 0 {
                    return DUST_SENTINEL;
                }
            } else if fi > max * 0.5 {
                if rng.next_max(5) == 0 {
                    return DUST_SENTINEL;
                }
            } else {
                self.d_count = 0.0;
            }
            // Default block (`:160-200`).
            let mut num2 = width;
            let mut num3 = height;
            if num2 < 5 {
                num2 = 5;
            }
            if num3 < 5 {
                num3 = 5;
            }
            result = i;
            {
                let d = &mut self.slots[i];
                d.fade_in = 0.0;
                d.active = true;
                // A recycled slot must not carry the previous occupant's
                // transient light snapshot or `lit` flag.
                d.lit = false;
                d.light_scale_sample = 0.0;
                d.arm_light_scale = None;
                d.arm_light_pos = None;
                d.dust_type = dust_type;
                d.no_gravity = false;
                d.color = color;
                d.alpha = alpha;
                d.position.x = position.x + rng.next_max(num2 - 4) as f32 + 4.0;
                d.position.y = position.y + rng.next_max(num3 - 4) as f32 + 4.0;
                d.velocity.x = rng.next_range(-20, 21) as f32 * 0.1 + speed_x;
                d.velocity.y = rng.next_range(-20, 21) as f32 * 0.1 + speed_y;
                d.frame_x = 10 * dust_type;
                d.frame_y = 10 * rng.next_max(3);
                // `dust.shader = null; dust.customData = null;` (`:183-184`) —
                // `shader` clears to 0 (= null); `customData` clears the tag fields.
                d.shader = 0;
                d.custom_color = None;
                d.custom_npc = None;
                d.custom_vec = None;
                d.custom_int = None;
                d.custom_float = None;
                d.custom_player = false;
                d.custom_projectile = None;
                d.no_light_emittance = false;
                d.full_bright = false;
                let mut num4 = dust_type;
                while num4 >= 100 {
                    num4 -= 100;
                    d.frame_x -= 1000;
                    d.frame_y += 30;
                }
                d.frame_w = 8;
                d.frame_h = 8;
                d.rotation = 0.0;
                d.scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
                d.scale *= scale;
                d.no_light = false;
                d.first_frame = true;
            }
            // ChildSafety arm (`:201-220`). A 50 % deactivate leaves the
            // written slot inactive and returns the sentinel — the C#'s own
            // shape.
            {
                let d = &mut self.slots[i];
                if armed && ChildSafety::dangerous_dust(d.dust_type) {
                    if rng.next_max(2) != 0 {
                        d.active = false;
                        return DUST_SENTINEL;
                    }
                    d.first_frame = false;
                    d.dust_type = 16;
                    d.scale = rng.next_float() * 1.6 + 0.3;
                    d.color = Color::TRANSPARENT;
                    d.frame_x = 10 * d.dust_type;
                    d.frame_y = 10 * rng.next_max(3);
                    let num5 = d.dust_type / 100;
                    d.frame_x -= 1000 * num5;
                    d.frame_y += 30 * num5;
                    d.no_gravity = true;
                }
            }
            // Per-type tweak chain (`:221-259`); the type-34 wet probe is
            // taken after the slot borrow (the probe reads the pool).
            let mut type_34_at: Option<(f32, f32)> = None;
            {
                let d = &mut self.slots[i];
                if matches!(
                    d.dust_type,
                    228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158
                        | 293..=298 | 302 | 307 | 310
                ) {
                    d.velocity.y = rng.next_range(-10, 6) as f32 * 0.1;
                    d.velocity.x *= 0.3;
                    d.scale *= 0.7;
                }
                if d.dust_type == 127 || d.dust_type == 187 {
                    d.velocity *= 0.3;
                    d.scale *= 0.7;
                }
                if d.dust_type == 308 {
                    d.velocity *= 0.5;
                    d.velocity.y += 1.0;
                }
                if matches!(d.dust_type, 33 | 52 | 266 | 98..=105) {
                    d.alpha = 170;
                    d.velocity *= 0.5;
                    d.velocity.y += 1.0;
                }
                if d.dust_type == 41 {
                    d.velocity *= 0.0;
                }
                if d.dust_type == 80 {
                    d.alpha = 50;
                }
                if d.dust_type == 34 || d.dust_type == 35 || d.dust_type == 152 {
                    d.velocity *= 0.1;
                    d.velocity.y = -0.5;
                    if d.dust_type == 34 {
                        type_34_at = Some((d.position.x, d.position.y - 8.0));
                    }
                }
            }
            if let Some((px, py)) = type_34_at {
                let wet = self
                    .wet_probe
                    .as_ref()
                    .is_some_and(|probe| probe(world, px, py, 4.0, 4.0));
                if !wet {
                    // `Dust.cs:257`: deactivate but still return the slot.
                    self.slots[i].active = false;
                }
            }
            break;
        }
        result
    }
}

impl DustPool {
    /// `Dust.NewDustPerfect` (`Dust.cs:55-64`): a `NewDust` with a 0×0 box,
    /// then the position (and velocity) are overwritten exactly. Note the C#
    /// writes into whatever slot `NewDust` returned — the sentinel included.
    /// W4-g64: generic over the pool's [`DustRng`] seam (the `new_dust`
    /// shape) — the concrete `UnifiedRandom` callers are unchanged.
    /// W4-g61 (union-exec per research/116): the stream parameter
    /// generalised from `&mut UnifiedRandom` to the [`DustRng`] seam
    /// (behaviour identical — `UnifiedRandom` implements it; the
    /// teleport-in arms roll a recording witness stream through the
    /// same internals).
    pub fn new_dust_perfect<R: DustRng>(
        &mut self,
        rng: &mut R,
        ctx: &SpawnCtx,
        world: &World,
        position: Vec2,
        dust_type: i32,
        velocity: Option<Vec2>,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        let index = self.new_dust(
            rng, ctx, world, position, 0, 0, dust_type, 0.0, 0.0, alpha, color, scale,
        );
        // `NewDustPerfect` writes whatever slot `NewDust` returned, the
        // sentinel included (`Dust.cs:57`). A scratch pool has no such slot;
        // the write is unobservable there (the sentinel is never scanned), so
        // skip it instead of panicking.
        if let Some(d) = self.slots.get_mut(index) {
            d.position = position;
            if let Some(vel) = velocity {
                d.velocity = vel;
            }
        }
        index
    }

    /// `Dust.NewDustDirect` (`Dust.cs:66-74`): a `NewDust` whose NaN velocity
    /// is zeroed (`Vector2.HasNaNs`). W4-g64: generic over the pool's
    /// [`DustRng`] seam (the `new_dust` shape) — the concrete
    /// `UnifiedRandom` callers are unchanged; W4-g61: the seam
    /// generalisation (see [`Self::new_dust_perfect`]).
    #[allow(clippy::too_many_arguments)]
    pub fn new_dust_direct<R: DustRng>(
        &mut self,
        rng: &mut R,
        ctx: &SpawnCtx,
        world: &World,
        position: Vec2,
        width: i32,
        height: i32,
        dust_type: i32,
        speed_x: f32,
        speed_y: f32,
        alpha: i32,
        color: Color,
        scale: f32,
    ) -> usize {
        let index = self.new_dust(
            rng, ctx, world, position, width, height, dust_type, speed_x, speed_y, alpha, color,
            scale,
        );
        // The sentinel has no slot on a scratch pool; skip the unobservable
        // write instead of panicking (`Dust.cs:66-74`).
        if let Some(d) = self.slots.get_mut(index) {
            if d.velocity.x.is_nan() || d.velocity.y.is_nan() {
                d.velocity = Vec2::ZERO;
            }
        }
        index
    }

    /// `Dust.CloneDust(Dust)` (`Dust.cs:270-293`): a fresh spawn of the
    /// source's type, overwritten with the copied field list. The
    /// `dustIndex >= maxDustToDraw` early return (`:272`) is the C#'s own
    /// guard (it fires for the sentinel slot, whose index is 6000, and for any
    /// slot at or beyond a quality-reduced cap).
    /// W4-g64: generic over the pool's [`DustRng`] seam (the `new_dust`
    /// shape) so the machines' `DropRng` streams drive the clone's internal
    /// `NewDust` rolls — the concrete `UnifiedRandom` callers are unchanged.
    /// W4-g61: the [`DustRng`] seam generalisation (see
    /// [`Self::new_dust_perfect`]).
    pub fn clone_dust<R: DustRng>(
        &mut self,
        rng: &mut R,
        ctx: &SpawnCtx,
        world: &World,
        dust_index: usize,
    ) -> usize {
        let rf = self.slots[dust_index];
        if rf.dust_index as i32 >= ctx.max_dust_to_draw {
            return dust_index;
        }
        let num = self.new_dust(
            rng,
            ctx,
            world,
            rf.position,
            0,
            0,
            rf.dust_type,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        // `Dust.cs:277-292` — `obj = Main.dust[num]` aliases `rf` (a
        // reference to `Main.dust[dustIndex]`) when `NewDust` returns the
        // source slot itself (`num == dustIndex`, e.g. an inactive source
        // that is the first free slot). Every copy assignment is then a
        // self-assignment no-op, so the fresh active clone survives — the
        // snapshot below would overwrite it with the stale record.
        if num == dust_index {
            return num;
        }
        {
            // The sentinel has no slot on a scratch pool; skip the
            // unobservable copy instead of panicking (`Dust.cs:270-293`).
            if let Some(obj) = self.slots.get_mut(num) {
                obj.position = rf.position;
                obj.velocity = rf.velocity;
                obj.fade_in = rf.fade_in;
                obj.no_gravity = rf.no_gravity;
                obj.scale = rf.scale;
                obj.rotation = rf.rotation;
                obj.no_light = rf.no_light;
                obj.active = rf.active;
                obj.dust_type = rf.dust_type;
                obj.color = rf.color;
                obj.alpha = rf.alpha;
                obj.frame_x = rf.frame_x;
                obj.frame_y = rf.frame_y;
                obj.frame_w = rf.frame_w;
                obj.frame_h = rf.frame_h;
                obj.custom_color = rf.custom_color; // `:291` `obj.customData = rf.customData`
                obj.custom_npc = rf.custom_npc;
                obj.custom_vec = rf.custom_vec;
                obj.custom_int = rf.custom_int;
                obj.custom_float = rf.custom_float;
                obj.custom_player = rf.custom_player;
                obj.custom_projectile = rf.custom_projectile;
                obj.shader = rf.shader; // `:290` `obj.shader = rf.shader`
                // `noLightEmittance`, `fullBright` and `firstFrame` are not in
                // the C# copy list either.
            }
        }
        num
    }

    /// `Dust.QuickDust(Vector2, Color)` (`Dust.cs:375-385`): a type-267 spawn
    /// overwritten into the debug-dust shape. Returns the slot for callers
    /// that tweak it (the C# returns the record reference).
    pub fn quick_dust<R: DustRng>(
        &mut self,
        rng: &mut R,
        ctx: &SpawnCtx,
        world: &World,
        pos: Vec2,
        color: Color,
    ) -> usize {
        let index = self.new_dust(
            rng,
            ctx,
            world,
            pos,
            0,
            0,
            267,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        {
            // The sentinel has no slot on a scratch pool; the C# write targets
            // its never-scanned `Main.dust[6000]` (`Dust.cs:375-385`), so skip.
            if let Some(obj) = self.slots.get_mut(index) {
                obj.position = pos;
                obj.velocity = Vec2::ZERO;
                obj.fade_in = 1.0;
                obj.no_light = true;
                obj.no_gravity = true;
                obj.color = color;
            }
        }
        index
    }

    /// `Dust.QuickDust(int, int, Color)` + `QuickDust(Point, Color)`
    /// (`Dust.cs:295-303`): tile coords → world coords via
    /// `Utils.ToWorldCoordinates` (`Utils.cs:1844-1853`, `p*16 + (8, 8)`).
    pub fn quick_dust_tile(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        tile_x: i32,
        tile_y: i32,
        color: Color,
    ) -> usize {
        let pos = Vec2::new(tile_x as f32 * 16.0 + 8.0, tile_y as f32 * 16.0 + 8.0);
        self.quick_dust(rng, ctx, world, pos, color)
    }

    /// `Dust.QuickDustSmall` (`Dust.cs:387-397`).
    pub fn quick_dust_small(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        pos: Vec2,
        color: Color,
        floor_position_values: bool,
    ) -> usize {
        let index = self.quick_dust(rng, ctx, world, pos, color);
        {
            if let Some(d) = self.slots.get_mut(index) {
                d.fade_in = 0.0;
                d.scale = 0.35;
                if floor_position_values {
                    // `Utils.Floor` (`Utils.cs:1782-1787`) casts to int:
                    // truncation toward zero, not `f32::floor`.
                    d.position = Vec2::new(d.position.x.trunc(), d.position.y.trunc());
                }
            }
        }
        index
    }

    /// `Dust.QuickDustLine` (`Dust.cs:399-408`): both endpoints plus the
    /// lerped walk, each scaled 0.3.
    pub fn quick_dust_line(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        start: Vec2,
        end: Vec2,
        splits: f32,
        color: Color,
    ) {
        let index = self.quick_dust(rng, ctx, world, start, color);
        if let Some(d) = self.slots.get_mut(index) {
            d.scale = 0.3;
        }
        let index = self.quick_dust(rng, ctx, world, end, color);
        if let Some(d) = self.slots.get_mut(index) {
            d.scale = 0.3;
        }
        let num = 1.0 / splits;
        let mut num2 = 0.0f32;
        while num2 < 1.0 {
            let pos = Vec2::new(
                start.x + (end.x - start.x) * num2,
                start.y + (end.y - start.y) * num2,
            );
            let index = self.quick_dust(rng, ctx, world, pos, color);
            if let Some(d) = self.slots.get_mut(index) {
                d.scale = 0.3;
            }
            num2 += num;
        }
    }

    /// `Dust.QuickBox` (`Dust.cs:318-340`): the four box edges walked
    /// `divisions + 3` times, scale/fadein set per dust. The C#'s optional
    /// `Action<Dust>` manipulator is the trailing closure.
    #[allow(clippy::too_many_arguments)]
    pub fn quick_box(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        top_left: Vec2,
        bottom_right: Vec2,
        divisions: i32,
        color: Color,
        fadein: f32,
        dust_scale: f32,
        manipulator: Option<&mut dyn FnMut(&mut Dust)>,
    ) {
        let num = (divisions + 2) as f32;
        let mut manip = manipulator;
        let mut num2 = 0.0f32;
        while num2 <= num {
            let t = num2 / num;
            let x = top_left.x + (bottom_right.x - top_left.x) * t;
            let y = top_left.y + (bottom_right.y - top_left.y) * t;
            for pos in [
                Vec2::new(x, top_left.y),
                Vec2::new(x, bottom_right.y),
                Vec2::new(top_left.x, y),
                Vec2::new(bottom_right.x, y),
            ] {
                let index = self.quick_dust(rng, ctx, world, pos, color);
                if let Some(d) = self.slots.get_mut(index) {
                    d.scale = dust_scale;
                    d.fade_in = fadein;
                    if let Some(manip) = &mut manip {
                        manip(d);
                    }
                }
            }
            num2 += 1.0;
        }
    }

    /// `Dust.QuickCircle` (`Dust.cs:342-351`): `(radius, 0)` walked a full
    /// turn in `divisions` steps through `Utils.RotatedBy`
    /// (`Utils.cs:1744-1753` — `(float)Math.Cos/Sin` of the double-widened
    /// angle), the required manipulator applied per dust.
    pub fn quick_circle(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        center: Vec2,
        radius: f32,
        divisions: i32,
        color: Color,
        manipulator: &mut dyn FnMut(&mut Dust),
    ) {
        let num = 1.0 / 1f32.max(divisions as f32);
        let mut num2 = 0.0f32;
        while num2 < 1.0 {
            let radians = num2 * (std::f32::consts::PI * 2.0);
            let cos = (radians as f64).cos() as f32;
            let sin = (radians as f64).sin() as f32;
            // `RotatedBy` of `(radius, 0)` about `Vector2.Zero`.
            let pos = Vec2::new(center.x + radius * cos, center.y + radius * sin);
            let index = self.quick_dust(rng, ctx, world, pos, color);
            if let Some(d) = self.slots.get_mut(index) {
                manipulator(d);
            }
            num2 += num;
        }
    }

    /// `Dust.DrawDebugBox` (`Dust.cs:353-373`): the rectangle's perimeter
    /// cells (the C#'s edge test pins `Width - 1` / `Height - 1` while the
    /// loops run to `<=` — kept verbatim), scale 0.31, fadein 0, white when
    /// the caller passed `default(Color)`.
    pub fn draw_debug_box(
        &mut self,
        rng: &mut UnifiedRandom,
        ctx: &SpawnCtx,
        world: &World,
        rect: (i32, i32, i32, i32),
        color: Color,
    ) {
        let (rx, ry, rw, rh) = rect;
        let color = if color == Color::default() {
            Color::WHITE
        } else {
            color
        };
        let base = Vec2::new(rx as f32, ry as f32);
        for i in 0..=rw {
            for j in 0..=rh {
                if i == 0 || j == 0 || i == rw - 1 || j == rh - 1 {
                    let index = self.quick_dust(
                        rng,
                        ctx,
                        world,
                        base + Vec2::new(i as f32, j as f32),
                        color,
                    );
                    if let Some(d) = self.slots.get_mut(index) {
                        d.scale = 0.31;
                        d.fade_in = 0.0;
                    }
                }
            }
        }
    }
}

/// `Dust.dustWater()` (`Dust.cs:410-426`): the per-water-style splash dust id.
/// Canonical copy — every live caller goes through this one (`rain.rs:1597`,
/// `item.rs:2245`, `player_dust.rs:1502`, `main_dust.rs:2460`);
/// `crates/tr-app/src/world_dust.rs:61-76` still carries a byte-identical
/// duplicate (audit a18-pa2-1, cross-file: that local fn and its `:431`
/// caller must switch to this one).
pub fn dust_water(water_style: i32) -> i32 {
    match water_style {
        2 => 98,
        3 => 99,
        4 => 100,
        5 => 101,
        6 => 102,
        7 => 103,
        8 => 104,
        9 => 105,
        10 => 123,
        12 => 288,
        _ => 33,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::unified_random::UnifiedRandom;

    /// `GOLDEN_42[0..10]` — the C#-pinned seed-42 `Next()` stream
    /// (`unified_random.rs:264`); every expected draw below is derived from it
    /// by hand-tracing the C# (`Sample = next * 2^-31`, `Next(k) =
    /// (int)(Sample*k)`, `Next(min,max) = (int)(Sample*(max-min)) + min`, f32
    /// literals rounded). Kept `pub(crate)` so `unified_random.rs`'s tests can
    /// cross-check the two copies (audit a18-pa3-9).
    pub(crate) const S42: [i32; 10] = [
        1434747710, 302596119, 269548474, 1122627734, 361709742, 563913476, 1555655117, 1101493307,
        372913049, 1634773126,
    ];
    /// `GOLDEN_1[0..10]` (`unified_random.rs:253`) — same oracle, seed 1.
    pub(crate) const S1: [i32; 10] = [
        534011718, 237820880, 1002897798, 1657007234, 1412011072, 929393559, 760389092, 2026928803,
        217468053, 1379662799,
    ];

    /// The inline prefixes above are the oracle for every hand-traced draw, so
    /// they must stay byte-identical to `unified_random.rs`'s `GOLDEN_42`/
    /// `GOLDEN_1` — `unified_random.rs`'s
    /// `the_particle_oracle_prefix_matches_the_golden_arrays` asserts exactly
    /// that (a18-pa3-9), and the test below re-derives them from the live
    /// generator, so a typo in either copy cannot hide.
    #[test]
    fn the_inline_golden_prefix_matches_the_seeded_stream() {
        let mut r42 = UnifiedRandom::new(42);
        let mut r1 = UnifiedRandom::new(1);
        for i in 0..S42.len() {
            assert_eq!(r42.next(), S42[i], "seed 42 draw {i}");
            assert_eq!(r1.next(), S1[i], "seed 1 draw {i}");
        }
    }

    fn new_pool() -> DustPool {
        DustPool::new()
    }

    fn world() -> World {
        World::new("test".into(), 64, 64)
    }

    /// A 1920x1080 screen at the origin with the given dust cap.
    fn ctx(max: i32) -> SpawnCtx {
        SpawnCtx {
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: max,
            ..SpawnCtx::default()
        }
    }

    /// Activate slots `0..n` so the scan's first inactive slot is `n`
    /// (the tests control the found index directly).
    fn fill_active(pool: &mut DustPool, n: usize) {
        for slot in &mut pool.slots_mut()[..n] {
            slot.active = true;
        }
    }

    fn spawn(
        pool: &mut DustPool,
        rng: &mut UnifiedRandom,
        world: &World,
        ctx: &SpawnCtx,
        dust_type: i32,
    ) -> usize {
        pool.new_dust(
            rng,
            ctx,
            world,
            Vec2::new(100.0, 200.0),
            10,
            10,
            dust_type,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        )
    }

    /// DW-1.1 — the guard chain refuses before any RNG draw for
    /// menu / paused / generating / an out-of-range type (`Dust.cs:78-101`;
    /// the `netMode == 2` arm is a documented single-player drop, and the
    /// `Type < 0 || Type >= DustID.Count` arm (`:98-101`) is the fourth live
    /// guard), so this test pins the four ported guards.
    #[test]
    fn s1_e_1_the_guard_chain_returns_the_sentinel_without_a_draw() {
        let mut pool = new_pool();
        let world = world();
        for ctx in [
            SpawnCtx {
                game_menu: true,
                ..ctx(6000)
            },
            SpawnCtx {
                game_paused: true,
                ..ctx(6000)
            },
            SpawnCtx {
                generating: true,
                ..ctx(6000)
            },
        ] {
            let mut rng = UnifiedRandom::new(42);
            let r = spawn(&mut pool, &mut rng, &world, &ctx, 213);
            assert_eq!(r, DUST_SENTINEL);
            // The stream is untouched: the next raw draw is still the first.
            assert_eq!(rng.next(), S42[0], "a refused guard consumed a draw");
        }
        // The type-range arm (`:98-101`): both ends refuse before any draw.
        for bad in [-1, DUST_ID_COUNT] {
            let mut rng = UnifiedRandom::new(42);
            let r = spawn(&mut pool, &mut rng, &world, &ctx(6000), bad);
            assert_eq!(r, DUST_SENTINEL, "type {bad} must refuse");
            assert_eq!(rng.next(), S42[0], "the type guard consumed a draw");
        }
    }

    /// DW-1.2 — the pressure bands refuse per the C# odds at each boundary
    /// (`Dust.cs:121-155`), with seeded accept/refuse vectors; the roll
    /// happens before the refuse branch (a refusal consumes exactly one
    /// draw).
    #[test]
    fn s1_e_1_the_pressure_bands_refuse_per_the_csharp_odds() {
        let world = world();
        // Slot 2001 vs max 4000: the 0.5 band, refuse iff Next(5) == 0.
        // Seed 42 draw 1 → Next(5) = 3 → accept (1 band + 6 default draws).
        let mut pool = new_pool();
        fill_active(&mut pool, 2001);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2001);
        assert!(pool.slot(2001).active);
        assert_eq!(rng.next(), S42[7], "0.5-band accept consumed 7 draws");
        // Same band, seed 42 with one pre-burn: draw 2 → Next(5) = 0 → refuse.
        let mut pool = new_pool();
        fill_active(&mut pool, 2001);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(rng.next(), S42[0]);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert!(!pool.slot(2001).active);
        assert_eq!(rng.next(), S42[2], "0.5-band refuse consumed 1 draw");
        // Slot 2401: the 0.6 band, refuse iff Next(4) == 0.
        // Seed 42 → 2 → accept; seed 1 → 0 → refuse.
        let mut pool = new_pool();
        fill_active(&mut pool, 2401);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2401);
        assert_eq!(rng.next(), S42[7]);
        let mut pool = new_pool();
        fill_active(&mut pool, 2401);
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S1[1], "0.6-band refuse consumed 1 draw");
        // Slot 2801: the 0.7 band, refuse iff Next(2) == 0.
        // Seed 42 → 1 → accept; seed 1 → 0 → refuse.
        let mut pool = new_pool();
        fill_active(&mut pool, 2801);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2801);
        assert_eq!(rng.next(), S42[7]);
        let mut pool = new_pool();
        fill_active(&mut pool, 2801);
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S1[1], "0.7-band refuse consumed 1 draw");
        // Slot 3201: the 0.8 band, refuse iff Next(3) != 0.
        // Seed 42 → 2 → refuse; seed 1 → 0 → accept.
        let mut pool = new_pool();
        fill_active(&mut pool, 3201);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S42[1], "0.8-band refuse consumed 1 draw");
        let mut pool = new_pool();
        fill_active(&mut pool, 3201);
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 3201);
        assert_eq!(rng.next(), S1[7], "0.8-band accept consumed 7 draws");
        // Slot 3601: the 0.9 band, refuse iff Next(4) != 0.
        // Seed 42 → 2 → refuse; seed 1 → 0 → accept.
        let mut pool = new_pool();
        fill_active(&mut pool, 3601);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S42[1], "0.9-band refuse consumed 1 draw");
        let mut pool = new_pool();
        fill_active(&mut pool, 3601);
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 3601);
        assert_eq!(rng.next(), S1[7], "0.9-band accept consumed 7 draws");
        // The f64 boundary artifact: `4000 * 0.9` is exactly 3600.0 in f64,
        // so slot 3600 falls into the 0.8 band (Next(3)), not the 0.9 band.
        // Seed 42 with draws 1..5 pre-burned: draw 6 → Next(3) = 0 → accept
        // (a 0.9-band Next(4) would be 1 → refuse).
        let mut pool = new_pool();
        fill_active(&mut pool, 3600);
        let mut rng = UnifiedRandom::new(42);
        for expected in S42.iter().take(5) {
            assert_eq!(rng.next(), *expected);
        }
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 3600);
        assert!(pool.slot(3600).active);
        // Equality vectors: `i == max*{0.5,0.6,0.7,0.8}` stays in the LOWER
        // band because the C# is a strict `>` at every level
        // (`Dust.cs:121-155`, dCount reset at `:158`). Slot 2000 vs max 4000 (the 0.5 edge): the low
        // band takes no band roll, so seed 42 consumes 6 draws.
        let mut pool = new_pool();
        fill_active(&mut pool, 2000);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2000);
        assert_eq!(
            rng.next(),
            S42[6],
            "the 0.5 edge takes the low band (6 draws)"
        );
        // Slot 2400 (the 0.6 edge): seed 1's Next(5) = 1 accepts, while a
        // `>=` mutant would drop into the 0.6 band where Next(4) = 0 refuses.
        let mut pool = new_pool();
        fill_active(&mut pool, 2400);
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2400);
        assert_eq!(
            rng.next(),
            S1[7],
            "the 0.6 edge took the 0.5 band (7 draws)"
        );
        // Slot 2800 (the 0.7 edge): pre-burn five draws so S42[5] lands on the
        // 0.6 band's Next(4) = 1 (accept); a `>=` mutant's 0.7-band Next(2) = 0
        // refuses — the accept is what separates them.
        let mut pool = new_pool();
        fill_active(&mut pool, 2800);
        let mut rng = UnifiedRandom::new(42);
        for expected in S42.iter().take(5) {
            assert_eq!(rng.next(), *expected);
        }
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2800);
        assert!(pool.slot(2800).active, "the 0.7 edge took the 0.6 band");
        // Slot 3200 (the 0.8 edge): seed 42's Next(2) = 1 accepts; a `>=`
        // mutant would fall into the 0.8 band where Next(3) = 2 refuses.
        let mut pool = new_pool();
        fill_active(&mut pool, 3200);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 3200);
        assert_eq!(
            rng.next(),
            S42[7],
            "the 0.8 edge took the 0.7 band (7 draws)"
        );
    }

    /// DW-1.2 — a band refusal leaves `d_count` untouched; a low-band spawn
    /// resets it (`Dust.cs:158`).
    #[test]
    fn s1_e_1_band_refusals_leave_d_count_and_the_low_band_resets_it() {
        let world = world();
        let mut pool = new_pool();
        pool.d_count = 0.7;
        fill_active(&mut pool, 3601);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(4000), 213),
            DUST_SENTINEL
        );
        assert_eq!(pool.d_count, 0.7, "a band refusal touched d_count");
        // An accept inside a band leaves it alone too.
        let mut pool = new_pool();
        pool.d_count = 0.7;
        fill_active(&mut pool, 2401);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(4000), 213), 2401);
        assert_eq!(pool.d_count, 0.7);
        // The low band (`i <= 0.5*max`) resets it.
        let mut pool = new_pool();
        pool.d_count = 0.7;
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(6000), 213), 0);
        assert_eq!(pool.d_count, 0.0);
    }

    /// DW-1.3 — the cull margin is `400*(1-dCount)` (`Dust.cs:102-108`) and
    /// off-screen spawns refuse with no RNG draw.
    #[test]
    fn s1_e_1_the_cull_margin_scales_with_d_count_and_refuses_off_screen() {
        let world = world();
        let at = |x: f32| Vec2::new(x, 100.0);
        // d_count 0 → margin 400: the cull box covers x < 2320.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                at(2330.7),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S42[0], "a culled spawn consumed a draw");
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(6000), 213),
            0,
            "on-screen spawns pass the cull"
        );
        // d_count 0.5 → margin 200: the box covers x < 2120.
        let mut pool = new_pool();
        pool.d_count = 0.5;
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                at(2200.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL
        );
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                at(2120.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL,
            "x = 2120 is the 200-margin box's right edge"
        );
        assert_eq!(rng.next(), S42[0], "the edge cull consumed a draw");
        // x = 2119 is the last column inside the box (strict `<`).
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                at(2119.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            0,
            "x = 2119 is still inside the 200-margin box"
        );
        // d_count 2.0 → margin -400: the box shrinks to (400, 400, 1120, 280).
        let mut pool = new_pool();
        pool.d_count = 2.0;
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                at(100.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL
        );
        // The shrunk box's right (x < 1520) and bottom (y < 680) edges are
        // strict too.
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                Vec2::new(1530.0, 500.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL,
            "x = 1530 is past the shrunk right edge"
        );
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                Vec2::new(1000.0, 700.0),
                10,
                10,
                213,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL,
            "y = 700 is past the shrunk bottom edge"
        );
        assert_eq!(rng.next(), S42[0], "no culled spawn consumed a draw");
    }

    /// DW-1.4 — the default block (`Dust.cs:160-200`) against a hand-computed
    /// C# trace (seed 42, slot 0, W=H=10, type 213, speed (0.5, -1.0), alpha
    /// 7, scale 1.25): jitter 4/0 → position (108, 204); velocity jitter
    /// -15/+1 → (-1.0, 0.1f-1.0); frame (130, 60) via the per-100 shift;
    /// scale (1 - 10*0.01f)*1.25 = 1.125. Floats compared by bit pattern.
    #[test]
    fn s1_e_1_the_default_block_matches_a_hand_computed_csharp_trace() {
        let mut pool = new_pool();
        let world = world();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.new_dust(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(100.0, 200.0),
            10,
            10,
            213,
            0.5,
            -1.0,
            7,
            Color::new(10, 20, 30, 255),
            1.25,
        );
        assert_eq!(r, 0);
        let d = pool.slot(0);
        assert_eq!(d.position, Vec2::new(108.0, 204.0));
        assert_eq!(d.velocity.x.to_bits(), (-1.0f32).to_bits());
        assert_eq!(
            d.velocity.y.to_bits(),
            (-0.899_999_976_158_142_1f32).to_bits()
        );
        assert_eq!(
            (d.frame_x, d.frame_y, d.frame_w, d.frame_h),
            (130, 60, 8, 8)
        );
        assert_eq!(d.scale.to_bits(), 1.125f32.to_bits());
        assert_eq!(d.dust_type, 213);
        assert_eq!(d.alpha, 7);
        assert_eq!(d.color, Color::new(10, 20, 30, 255));
        assert_eq!(d.rotation, 0.0);
        assert_eq!(d.fade_in, 0.0);
        assert!(d.active && d.first_frame);
        assert!(!d.no_gravity && !d.no_light && !d.no_light_emittance && !d.full_bright);
        // The width/height floor: W=H=2 behaves as 5 (Next(1) jitter).
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.new_dust(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(100.0, 200.0),
            2,
            2,
            213,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        assert_eq!(pool.slot(0).position, Vec2::new(104.0, 204.0));
        // 6 draws consumed (slot 0 is the low band: no band roll).
        assert_eq!(rng.next(), S42[6]);
    }

    /// DW-1.5 — the ChildSafety arm (`Dust.cs:201-220`): blood gate armed →
    /// dangerous types draw Next(2); 0 re-types to 16 (scale, transparent
    /// colour, frame, noGravity, firstFrame), non-0 deactivates the written
    /// slot and returns the sentinel; safe types and the disabled gate are
    /// untouched.
    #[test]
    fn s1_e_1_child_safety_retypes_dangerous_dust_and_can_deactivate() {
        let world = world();
        // Armed, type 5 (dangerous), seed 1: the 7th draw → Next(2) = 0 →
        // re-type. Trace: 6 default draws then Next(2), NextFloat, Next(3).
        let mut pool = new_pool();
        pool.child_safety.disabled = false;
        let mut rng = UnifiedRandom::new(1);
        let r = pool.new_dust(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::ZERO,
            10,
            10,
            5,
            0.0,
            0.0,
            0,
            Color::new(200, 0, 0, 255),
            1.0,
        );
        assert_eq!(r, 0);
        let d = pool.slot(0);
        assert_eq!(d.dust_type, 16);
        assert_eq!(d.scale.to_bits(), 1.810_179_710_388_183_6f32.to_bits());
        assert_eq!(d.color, Color::TRANSPARENT);
        assert_eq!((d.frame_x, d.frame_y, d.frame_w, d.frame_h), (160, 0, 8, 8));
        assert!(d.no_gravity && d.active && !d.first_frame);
        assert_eq!(
            d.position,
            Vec2::new(5.0, 4.0),
            "the re-type keeps position"
        );
        assert_eq!(rng.next(), S1[9], "re-type consumed 9 draws");
        // Armed, seed 42: the 7th draw → Next(2) = 1 → deactivate; the slot
        // was already written and is left inactive — the C#'s own shape.
        let mut pool = new_pool();
        pool.child_safety.disabled = false;
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.new_dust(
                &mut rng,
                &ctx(6000),
                &world,
                Vec2::ZERO,
                10,
                10,
                5,
                0.0,
                0.0,
                0,
                Color::default(),
                1.0
            ),
            DUST_SENTINEL
        );
        let d = pool.slot(0);
        assert!(!d.active);
        assert_eq!(d.dust_type, 5, "the deactivate arm leaves the write");
        assert_eq!(rng.next(), S42[7], "deactivate consumed 7 draws");
        // Armed but a safe type (16 is not in the dangerous set): no arm draws.
        let mut pool = new_pool();
        pool.child_safety.disabled = false;
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 16);
        assert_eq!(pool.slot(0).dust_type, 16);
        assert_eq!(rng.next(), S42[6], "safe type consumed 6 draws");
        // Disabled (blood on, the default): dangerous type untouched.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 5);
        assert_eq!(pool.slot(0).dust_type, 5);
        assert!(pool.slot(0).active);
        assert_eq!(rng.next(), S42[6], "disabled gate consumed 6 draws");
    }

    /// DW-1.5 — `ChildSafety.DangerousDust` (`ChildSafety.cs:13`, `:22-25`):
    /// `!SafeDust[id]` is true for exactly the eight ids in
    /// [`DANGEROUS_DUST`], and every one of them (not just 5) takes the armed
    /// arm. Seeded so the 7th draw's `Next(2)` is 1 → every id deactivates.
    #[test]
    fn s1_e_1_dangerous_dust_is_exactly_the_eight_ids() {
        for id in DANGEROUS_DUST {
            assert!(ChildSafety::dangerous_dust(*id), "id {id} must be dangerous");
        }
        for id in [4, 6, 16, 213, 252] {
            assert!(!ChildSafety::dangerous_dust(id), "id {id} must be safe");
        }
        let world = world();
        for id in DANGEROUS_DUST {
            let mut pool = new_pool();
            pool.child_safety.disabled = false;
            let mut rng = UnifiedRandom::new(42);
            assert_eq!(
                spawn(&mut pool, &mut rng, &world, &ctx(6000), *id),
                DUST_SENTINEL,
                "id {id} deactivates under the armed gate"
            );
            assert!(!pool.slot(0).active, "id {id} left the slot active");
            assert_eq!(rng.next(), S42[7], "id {id} consumed 7 draws");
        }
    }

    /// DW-1.6 (type 34) — the wet probe seam: type 34 dies unless the
    /// injected probe (`Collision.WetCollision`, `Dust.cs:255`) reports water
    /// at `(pos.x, pos.y - 8, 4, 4)`; the slot stays written and the spawn
    /// still returns its index. No probe = always dry.
    #[test]
    fn s1_e_1_type_34_dies_unless_the_wet_probe_reports_water() {
        let world = world();
        // Dry probe → inactive.
        let mut pool = new_pool();
        pool.set_wet_probe(Box::new(|_, _, _, _, _| false));
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(6000), 34), 0);
        assert!(!pool.slot(0).active);
        // Wet probe → active; the probe sees the jittered position minus
        // (0, 8) and the fixed 4x4 box. Seed 42 position trace: (108, 204).
        let mut pool = new_pool();
        let probed = std::rc::Rc::new(core::cell::Cell::new((0.0f32, 0.0f32, 0.0f32, 0.0f32)));
        let probe_cell = probed.clone();
        pool.set_wet_probe(Box::new(move |_, x, y, w, h| {
            probe_cell.set((x, y, w, h));
            true
        }));
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(6000), 34), 0);
        assert!(pool.slot(0).active);
        assert_eq!(probed.get(), (108.0, 196.0, 4.0, 4.0));
        // Types 35/152 take the velocity shape without any probe (one arm for
        // all three, `Dust.cs:251-259`); only 34 consults the wet check.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 35);
        assert!(pool.slot(0).active);
        assert_eq!(pool.slot(0).velocity.y, -0.5);
        // Type 152 takes the same forced velocity, no probe.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(6000), 152), 0);
        let d = pool.slot(0);
        assert!(d.active, "152 is never probed");
        assert_eq!(d.velocity.y, -0.5);
        assert_eq!(
            d.velocity.x.to_bits(),
            (-0.150_000_005_960_464_48f32).to_bits()
        );
        // No probe injected = always dry.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 34);
        assert!(!pool.slot(0).active);
    }

    /// DW-1.6 — each per-type tweak family (`Dust.cs:221-259`) pinned against
    /// the seed-42 trace: pre-tweak velocity (-1.5, 0.1f), pre-tweak scale
    /// 0.8999999761581421 (speed 0, scale param 1.0).
    #[test]
    fn s1_e_1_per_type_tweak_families_match_the_csharp_deltas() {
        let world = world();
        // Velocity-damp family (type 6): velY = Next(-10,6)*0.1 (one extra
        // draw), velX *= 0.3, scale *= 0.7. Seed 1's damp roll (draw 6) is
        // Next(-10,6) = -5, so the damp overwrites the pre-tweak 1.1f — the
        // golden is derived from the same stream (a deleted damp line leaves
        // 1.1f and fails). The 127 case below pins the velX/scale products on
        // seed 42 where no extra draw happens.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(1);
        let mut probe = UnifiedRandom::new(1);
        for _ in 0..6 {
            probe.next();
        }
        let damp_y = probe.next_range(-10, 6) as f32 * 0.1;
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 6);
        let d = pool.slot(0);
        assert_eq!(d.velocity.y.to_bits(), damp_y.to_bits());
        assert_eq!(rng.next(), S1[7], "the damp family consumed 7 draws");
        // {127, 187}: velocity *= 0.3 on both axes, scale *= 0.7, no draw.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 127);
        let d = pool.slot(0);
        assert_eq!(
            d.velocity.x.to_bits(),
            (-0.450_000_017_881_393_43f32).to_bits()
        );
        assert_eq!(
            d.velocity.y.to_bits(),
            0.030_000_001_192_092_896f32.to_bits()
        );
        assert_eq!(d.scale.to_bits(), 0.629_999_995_231_628_4f32.to_bits());
        assert_eq!(rng.next(), S42[6]);
        // 308: velocity *= 0.5, velY += 1.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 308);
        let d = pool.slot(0);
        assert_eq!(d.velocity.x, -0.75);
        assert_eq!(d.velocity.y.to_bits(), 1.049_999_952_316_284_2f32.to_bits());
        // Alpha-170 family (type 33): alpha = 170, velocity *= 0.5, velY += 1.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 33);
        let d = pool.slot(0);
        assert_eq!(d.alpha, 170);
        assert_eq!(d.velocity.x, -0.75);
        assert_eq!(d.velocity.y.to_bits(), 1.049_999_952_316_284_2f32.to_bits());
        // 41: velocity zeroed.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 41);
        assert_eq!(pool.slot(0).velocity, Vec2::ZERO);
        // 80: alpha = 50, velocity kept.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 80);
        assert_eq!(pool.slot(0).alpha, 50);
        assert_eq!(pool.slot(0).velocity.x, -1.5);
        // {35}: velocity *= 0.1, velY forced to -0.5.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        spawn(&mut pool, &mut rng, &world, &ctx(6000), 35);
        let d = pool.slot(0);
        assert_eq!(
            d.velocity.x.to_bits(),
            (-0.150_000_005_960_464_48f32).to_bits()
        );
        assert_eq!(d.velocity.y, -0.5);
        assert!(d.active);
    }

    /// DW-1.7 — a full pool refuses with zero RNG draws; the first inactive
    /// slot wins the scan (`Dust.cs:110-116`).
    #[test]
    fn s1_e_1_pool_full_refuses_without_a_draw_and_the_first_inactive_slot_wins() {
        let world = world();
        let mut pool = new_pool();
        fill_active(&mut pool, DUST_SENTINEL);
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            spawn(&mut pool, &mut rng, &world, &ctx(6000), 213),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S42[0], "a pool-full scan consumed a draw");
        // Free slot 1234: the scan takes it.
        let mut pool = new_pool();
        fill_active(&mut pool, 3000);
        pool.slot_mut(1234).active = false;
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(spawn(&mut pool, &mut rng, &world, &ctx(6000), 213), 1234);
        assert!(pool.slot(1234).active);
    }

    /// DW-1.7 — `NewDustPerfect` (`Dust.cs:55-64`) overwrites position and
    /// velocity exactly (jitter replaced), including into the sentinel slot
    /// on a refused spawn — the C#'s own shape.
    #[test]
    fn s1_e_1_new_dust_perfect_overwrites_position_and_velocity() {
        let world = world();
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.new_dust_perfect(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(7.25, -3.5),
            6,
            Some(Vec2::new(9.0, -9.0)),
            0,
            Color::default(),
            1.0,
        );
        assert_eq!(r, 0);
        let d = pool.slot(0);
        assert_eq!(d.position, Vec2::new(7.25, -3.5));
        assert_eq!(d.velocity, Vec2::new(9.0, -9.0));
        // The spawn's own work stays: type 6's damp family scaled it.
        assert_eq!(d.scale.to_bits(), 0.629_999_995_231_628_4f32.to_bits());
        assert_eq!(d.dust_type, 6);
        assert_eq!(rng.next(), S42[7], "7 draws: 6 default + the damp roll");
        // Refused spawn: the sentinel record still receives the overwrite.
        let mut pool = new_pool();
        fill_active(&mut pool, DUST_SENTINEL);
        let mut rng = UnifiedRandom::new(42);
        let r = pool.new_dust_perfect(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(7.25, -3.5),
            6,
            Some(Vec2::new(9.0, -9.0)),
            0,
            Color::default(),
            1.0,
        );
        assert_eq!(r, DUST_SENTINEL);
        assert_eq!(pool.slot(DUST_SENTINEL).position, Vec2::new(7.25, -3.5));
        assert_eq!(pool.slot(DUST_SENTINEL).velocity, Vec2::new(9.0, -9.0));
        assert!(!pool.slot(DUST_SENTINEL).active);
        assert_eq!(rng.next(), S42[0], "no draws on a refused spawn");
    }

    /// DW-1.7 — `NewDustDirect` (`Dust.cs:66-74`) zeroes a NaN velocity.
    #[test]
    fn s1_e_1_new_dust_direct_fixes_nan_velocity() {
        let world = world();
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.new_dust_direct(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(100.0, 200.0),
            10,
            10,
            213,
            f32::NAN,
            2.0,
            0,
            Color::default(),
            1.0,
        );
        assert_eq!(r, 0);
        let d = pool.slot(0);
        assert_eq!(d.velocity, Vec2::ZERO);
        assert_eq!(d.velocity.y.to_bits(), 0.0f32.to_bits());
        // A clean spawn keeps its jittered velocity.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.new_dust_direct(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(100.0, 200.0),
            10,
            10,
            213,
            0.0,
            0.0,
            0,
            Color::default(),
            1.0,
        );
        assert_eq!(pool.slot(0).velocity, Vec2::new(-1.5, 0.1));
    }

    /// DW-1.7 — `CloneDust` (`Dust.cs:270-293`): the early return for
    /// `dustIndex == maxDustToDraw` (the sentinel), then the exact copy list.
    #[test]
    fn s1_e_1_clone_dust_copies_the_source_record() {
        let world = world();
        let mut pool = new_pool();
        {
            let rf = pool.slot_mut(7);
            rf.active = true;
            rf.position = Vec2::new(1.0, 2.0);
            rf.velocity = Vec2::new(3.0, 4.0);
            rf.fade_in = 5.5;
            rf.no_gravity = true;
            rf.scale = 0.5;
            rf.rotation = 0.25;
            rf.no_light = true;
            rf.no_light_emittance = true;
            rf.full_bright = true;
            rf.first_frame = true;
            rf.dust_type = 6;
            rf.color = Color::new(9, 8, 7, 6);
            rf.alpha = 3;
            (rf.frame_x, rf.frame_y, rf.frame_w, rf.frame_h) = (13, 17, 8, 8);
        }
        let mut rng = UnifiedRandom::new(42);
        let num = pool.clone_dust(&mut rng, &ctx(6000), &world, 7);
        assert_eq!(num, 0, "the scan's first inactive slot takes the clone");
        let obj = pool.slot(0);
        assert_eq!(obj.position, Vec2::new(1.0, 2.0));
        assert_eq!(obj.velocity, Vec2::new(3.0, 4.0));
        assert_eq!(obj.fade_in, 5.5);
        assert!(obj.no_gravity && obj.no_light && obj.active);
        assert_eq!(obj.scale, 0.5);
        assert_eq!(obj.rotation, 0.25);
        assert_eq!(obj.dust_type, 6);
        assert_eq!(obj.color, Color::new(9, 8, 7, 6));
        assert_eq!(obj.alpha, 3);
        assert_eq!(
            (obj.frame_x, obj.frame_y, obj.frame_w, obj.frame_h),
            (13, 17, 8, 8)
        );
        // Not in the C# copy list: these keep the fresh spawn's values.
        assert!(!obj.no_light_emittance && !obj.full_bright && obj.first_frame);
        assert_eq!(obj.dust_index, 0);
        // The sentinel early return: slot 6000's index equals the cap.
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.clone_dust(&mut rng, &ctx(6000), &world, DUST_SENTINEL),
            DUST_SENTINEL
        );
        assert_eq!(rng.next(), S42[0], "the guarded clone consumed no draws");
        // `dustIndex >= maxDustToDraw` (`Dust.cs:272`) also fires for a slot
        // below 6000 when the cap is quality-reduced (1949 at qaStyle 2): the
        // clone returns the source index and consumes no draws. The old `==`
        // guard would clone it (and draw) here.
        let mut rng = UnifiedRandom::new(42);
        assert_eq!(
            pool.clone_dust(&mut rng, &ctx(1949), &world, 2000),
            2000,
            "a slot at/above the reduced cap is not cloned"
        );
        assert_eq!(
            rng.next(),
            S42[0],
            "the capped clone consumed no draws"
        );
    }

    /// The QuickDust family (`Dust.cs:295-408`): the overwrite shape, the
    /// tile-coord lift, the small/floor variants, the line walk, the box and
    /// the circle with their manipulators.
    #[test]
    fn s1_e_1_quick_dust_family_pins_the_overwrite_shape() {
        let world = world();
        // QuickDust: type 267, exact position, zero velocity, the debug shape.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.quick_dust(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(10.5, 20.5),
            Color::new(1, 2, 3, 4),
        );
        assert_eq!(r, 0);
        let d = pool.slot(0);
        assert_eq!(d.dust_type, 267);
        assert_eq!(d.position, Vec2::new(10.5, 20.5));
        assert_eq!(d.velocity, Vec2::ZERO);
        assert_eq!(d.fade_in, 1.0);
        assert!(d.no_light && d.no_gravity);
        assert_eq!(d.color, Color::new(1, 2, 3, 4));
        assert_eq!(
            (d.frame_x, d.frame_y, d.frame_w, d.frame_h),
            (670, 60, 8, 8)
        );
        // QuickDust(Point): tile coords lift to world coords (`p*16 + 8`).
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.quick_dust_tile(&mut rng, &ctx(6000), &world, 3, 4, Color::WHITE);
        assert_eq!(pool.slot(r).position, Vec2::new(56.0, 72.0));
        // QuickDustSmall: fadein 0, scale 0.35, optional floor.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let r = pool.quick_dust_small(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(10.7, 20.9),
            Color::WHITE,
            true,
        );
        let d = pool.slot(r);
        assert_eq!(d.position, Vec2::new(10.0, 20.0));
        assert_eq!(d.fade_in, 0.0);
        assert_eq!(d.scale, 0.35);
        // QuickDustLine: both endpoints then the lerped walk, scale 0.3.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.quick_dust_line(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 50.0),
            2.0,
            Color::WHITE,
        );
        let at = [0, 1, 2, 3].map(|i| pool.slot(i).position);
        assert_eq!(
            at,
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(100.0, 50.0),
                Vec2::new(0.0, 0.0),
                Vec2::new(50.0, 25.0)
            ]
        );
        assert!([0, 1, 2, 3].iter().all(|&i| pool.slot(i).scale == 0.3));
        // QuickBox: (divisions+3) rings of four, scale/fadein set, the
        // manipulator runs per dust.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.quick_box(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 10.0),
            1,
            Color::WHITE,
            2.0,
            3.0,
            Some(&mut |d: &mut Dust| d.rotation = 0.5),
        );
        assert!(pool.slot(15).active, "16 box spawns");
        assert_eq!(pool.slot(4).position.x.to_bits(), 3.333_333_5f32.to_bits());
        assert_eq!(pool.slot(4).position.y, 0.0);
        assert_eq!(pool.slot(4).scale, 3.0);
        assert_eq!(pool.slot(4).fade_in, 2.0);
        assert_eq!(pool.slot(4).rotation, 0.5);
        assert_eq!(pool.slot(12).position, Vec2::new(10.0, 0.0));
        // QuickCircle: `divisions` steps around the turn, manipulator applied.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.quick_circle(
            &mut rng,
            &ctx(6000),
            &world,
            Vec2::new(50.0, 50.0),
            10.0,
            4,
            Color::WHITE,
            &mut |d: &mut Dust| d.fade_in = 9.0,
        );
        let at = [0, 1, 2, 3].map(|i| pool.slot(i).position);
        assert_eq!(
            at,
            [
                Vec2::new(60.0, 50.0),
                Vec2::new(50.0, 60.0),
                Vec2::new(40.0, 50.0),
                Vec2::new(50.0, 40.0)
            ]
        );
        assert!([0, 1, 2, 3].iter().all(|&i| pool.slot(i).fade_in == 9.0));
    }

    /// `dustWater` (`Dust.cs:410-426`): every arm plus the default.
    #[test]
    fn s1_e_1_dust_water_matches_the_csharp_switch() {
        assert_eq!(dust_water(2), 98);
        assert_eq!(dust_water(3), 99);
        assert_eq!(dust_water(4), 100);
        assert_eq!(dust_water(5), 101);
        assert_eq!(dust_water(6), 102);
        assert_eq!(dust_water(7), 103);
        assert_eq!(dust_water(8), 104);
        assert_eq!(dust_water(9), 105);
        assert_eq!(dust_water(10), 123);
        assert_eq!(dust_water(12), 288);
        assert_eq!(dust_water(1), 33);
        assert_eq!(dust_water(11), 33);
        assert_eq!(dust_water(0), 33);
    }

    /// `HackFrame` (`Dust.cs:305-316`) recomputes the sheet cell; the debug
    /// box (`Dust.cs:353-373`) walks its perimeter with the C#'s own edge
    /// test, white on a default colour, scale 0.31, fadein 0.
    #[test]
    fn s1_e_1_hack_frame_and_debug_box_recompute_frames() {
        let mut rng = UnifiedRandom::new(42);
        let mut d = Dust::default();
        d.hack_frame(&mut rng, 213);
        // Draw 1 row = 2, then two per-100 shifts: 20 + 60 = 80.
        assert_eq!((d.frame_x, d.frame_y), (130, 80));
        d.hack_frame(&mut rng, 5);
        assert_eq!((d.frame_x, d.frame_y), (50, 0), "seed 42 draw 2 row = 0");
        assert_eq!(rng.next(), S42[2], "two rows drawn");
        // DrawDebugBox on a 3x2 rect: 10 perimeter cells — (1,2) and (3,2)
        // fall outside the C#'s edge test.
        let world = world();
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.draw_debug_box(&mut rng, &ctx(6000), &world, (0, 0, 3, 2), Color::default());
        let active: Vec<usize> = (0..DUST_SENTINEL)
            .filter(|&i| pool.slot(i).active)
            .collect();
        assert_eq!(active.len(), 10, "the edge test skips (1,2) and (3,2)");
        assert_eq!(pool.slot(0).position, Vec2::new(0.0, 0.0));
        assert_eq!(pool.slot(9).position, Vec2::new(3.0, 1.0));
        assert_eq!(pool.slot(0).color, Color::WHITE);
        assert_eq!(pool.slot(0).scale, 0.31);
        assert_eq!(pool.slot(0).fade_in, 0.0);
        assert_eq!(pool.slot(0).dust_type, 267);
        // An explicit colour is kept.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        pool.draw_debug_box(
            &mut rng,
            &ctx(6000),
            &world,
            (0, 0, 1, 1),
            Color::new(7, 7, 7, 7),
        );
        assert_eq!(pool.slot(0).color, Color::new(7, 7, 7, 7));
    }

    /// The tick ctx: a 1920x1080 screen at the origin with the full budget.
    fn uctx(max: i32) -> UpdateCtx {
        UpdateCtx {
            max_dust_to_draw: max,
            screen_position: Vec2::ZERO,
            screen_height: 1080.0,
        }
    }

    /// One no-op-hook tick (`type_arm` is E-2's position).
    fn tick(pool: &mut DustPool, rng: &mut UnifiedRandom, c: &UpdateCtx) {
        pool.update_dust(c, rng, |_, _| false);
    }

    /// DW-1.4 — the gravity tail as the second chain's final `else if`
    /// (`Dust.cs:2412-2419`): no-gravity dust damps (`velocity *= 0.92`) and
    /// loses scale only while `fadeIn == 0`; type 304 is exempt; gravity dust
    /// is untouched. Type 60 is a valid tail fixture: its first-chain arm
    /// (`:895`, `59..=65`) does not suppress the second chain `:2207-2419`,
    /// whose final `else if` runs for every type outside `130..=134`/`278`/
    /// `219..=223`/`226`/`331`/`272`/`304` (the no-op hook isolates the tail).
    #[test]
    fn s1_e_3_the_gravity_tail_damps_the_fade_in_gate_and_the_304_exemption() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let t = uctx(6000);
        let ng = 3;
        {
            let s = pool.slot_mut(ng);
            s.active = true;
            s.no_gravity = true;
            s.fade_in = 0.0;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(2.0, -2.0);
            s.dust_type = 60;
        }
        let faded = 4;
        {
            let s = pool.slot_mut(faded);
            s.active = true;
            s.no_gravity = true;
            s.fade_in = 1.0;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(2.0, -2.0);
            s.dust_type = 60;
        }
        let exempt = 5;
        {
            let s = pool.slot_mut(exempt);
            s.active = true;
            s.no_gravity = true;
            s.fade_in = 0.0;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(2.0, -2.0);
            s.dust_type = 304;
        }
        let grav = 6;
        {
            let s = pool.slot_mut(grav);
            s.active = true;
            s.no_gravity = false;
            s.fade_in = 0.0;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(2.0, -2.0);
            s.dust_type = 60;
        }
        tick(&mut pool, &mut rng, &t);
        assert_eq!(pool.slot(ng).velocity, Vec2::new(2.0 * 0.92, -2.0 * 0.92));
        assert_eq!(pool.slot(ng).scale, 1.0 - 0.04, "fadeIn == 0 loses scale");
        assert_eq!(pool.slot(faded).velocity, Vec2::new(2.0 * 0.92, -2.0 * 0.92), "velocity damps regardless");
        assert_eq!(pool.slot(faded).scale, 1.0, "fadeIn != 0 keeps its scale");
        assert_eq!(pool.slot(exempt).velocity, Vec2::new(2.0, -2.0), "304 exempt from the damp");
        assert_eq!(pool.slot(exempt).scale, 1.0);
        assert_eq!(pool.slot(grav).velocity, Vec2::new(2.0, -2.0), "gravity dust takes no tail");
        assert_eq!(pool.slot(grav).scale, 1.0);
    }

    /// DW-1.5 — the screen-bottom kill at the exact boundary
    /// (`Dust.cs:2420-2423`): `position.y > screenPosition.y + screenHeight`
    /// dies, the slot just above lives.
    #[test]
    fn s1_e_3_the_screen_bottom_kill_sits_at_the_exact_boundary() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let t = uctx(6000);
        for (i, y) in [(3, 1079.0), (4, 1080.0), (5, 1080.001)] {
            let s = pool.slot_mut(i);
            s.active = true;
            s.no_gravity = true;
            s.fade_in = 1.0;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, y);
            s.velocity = Vec2::new(0.0, 0.0);
            s.dust_type = 60;
        }
        tick(&mut pool, &mut rng, &t);
        assert!(pool.slot(3).active, "just above the bottom lives");
        assert!(pool.slot(4).active, "exactly at the bottom lives (strict >)");
        assert!(!pool.slot(5).active, "one step past the bottom dies");
    }

    /// DW-1.6 — the `==` dCount nibbles (`Dust.cs:2424-2468`) fire only when
    /// the running count equals 0.5/0.6/…: the pass itself never produces a
    /// half count (end ladder `:2475-2499`, `++` per active slot at `:448`),
    /// but a pre-set `dCount` is the loop's entry value and the first active
    /// slot adds 1.0. A pre-set 0.5 becomes 1.5 → no nibble; a pre-set -0.5
    /// becomes exactly 0.5 → the 0.5 nibble (`scale -= 0.001`, `:2425-2428`)
    /// fires on slot 0 only, and the dead `num` ladder (`:434`, `:2475-2499`)
    /// always resets `dCount` to 0 at the pass end.
    #[test]
    fn s1_e_3_the_nibble_fires_at_a_running_half_count_and_the_pass_resets_d_count() {
        let mut rng = UnifiedRandom::new(42);
        let t = uctx(6000);
        let arm = |pool: &mut DustPool| {
            for i in 0..6 {
                let s = pool.slot_mut(i);
                s.active = true;
                s.no_gravity = false;
                s.scale = 1.0;
                s.position = Vec2::new(100.0, 200.0);
                s.velocity = Vec2::new(0.0, 0.0);
                s.dust_type = 60;
            }
        };
        // Pre-set 0.5 → the first active slot bumps it to 1.5: no nibble.
        let mut pool = new_pool();
        arm(&mut pool);
        pool.d_count = 0.5;
        tick(&mut pool, &mut rng, &t);
        assert!(
            (0..6).all(|i| pool.slot(i).scale == 1.0),
            "no nibble fires on the 1.5..6.5 running counts"
        );
        assert_eq!(pool.d_count, 0.0, "the dead num ladder resets d_count to 0");
        // Pre-set -0.5 → slot 0 sees exactly 0.5 and takes the nibble/floor.
        let mut pool = new_pool();
        arm(&mut pool);
        pool.d_count = -0.5;
        tick(&mut pool, &mut rng, &t);
        assert_eq!(
            pool.slot(0).scale.to_bits(),
            (1.0f32 - 0.001f32).to_bits(),
            "dCount == 0.5 takes the `scale -= 0.001` nibble (`Dust.cs:2425-2428`)"
        );
        for i in 1..6 {
            assert_eq!(
                pool.slot(i).scale,
                1.0,
                "slot {i} sees dCount {} — no nibble",
                i as f32 + 0.5
            );
        }
        assert!(pool.slot(0).active, "0.999 stays above the 0.11 num117 floor");
        assert_eq!(pool.d_count, 0.0, "the dead num ladder resets d_count to 0");
    }

    /// DW-1.1 + DW-1.7 — the golden frame sequence and the dead recompute:
    /// a fixed pool state ticks a pinned number of frames and the per-slot
    /// end state matches the hand-derived C# trace (the position moves first,
    /// the gravity tail follows, the kills and the reset at the pass end).
    #[test]
    fn s1_e_3_the_golden_frame_sequence_pins_the_loop_order() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let w = world();
        let sc = ctx(6000);
        let t = uctx(6000);
        // Two spawns ride the verbatim allocator (their own vectors); a
        // hand-set slot pins the golden arithmetic. The spawned pair is only
        // held to its MOVE: the no-op hook never consults
        // `dust_physics::type_chain`, so no per-type arm runs for any type and
        // a "velocity unchanged" assertion here would hold with the tick
        // deleted (a18-pa4-3).
        let a = spawn(&mut pool, &mut rng, &w, &sc, 213);
        let b = spawn(&mut pool, &mut rng, &w, &sc, 268);
        assert_ne!(a, b, "the first two slots");
        let a_p0 = pool.slot(a).position;
        let b_p0 = pool.slot(b).position;
        let mut c = pool.slot_mut(5);
        c.active = true;
        c.dust_type = 60;
        c.no_gravity = true;
        c.fade_in = 0.0;
        c.scale = 1.0;
        c.position = Vec2::new(100.0, 200.0);
        c.velocity = Vec2::new(1.0, 2.0);
        let _ = &mut c;
        // Three ticks.
        tick(&mut pool, &mut rng, &t);
        tick(&mut pool, &mut rng, &t);
        tick(&mut pool, &mut rng, &t);
        // The spawned pair only moves: both are gravity dusts (no tail) and
        // the hook leaves the chain unconsulted, so each position is the start
        // plus three `:485` velocity steps replayed in order.
        let mut a_ex = a_p0;
        let mut b_ex = b_p0;
        for _ in 0..3 {
            a_ex += pool.slot(a).velocity;
            b_ex += pool.slot(b).velocity;
        }
        assert_eq!(pool.slot(a).position, a_ex, "the 213 spawn moved 3 steps");
        assert_eq!(pool.slot(b).position, b_ex, "the 268 spawn likewise");
        // The hand-set slot: position integrates with the PRE-damp velocity
        // each frame, then the tail damps — the C# order (`:485` before
        // `:2414`). The expected sequence is replayed move-then-damp: a damp-
        // first implementation would land on a different position.
        let mut ex = 100.0f32;
        let mut ev = 1.0f32;
        let mut ey = 200.0f32;
        let mut evy = 2.0f32;
        let mut escale = 1.0f32;
        for _ in 0..3 {
            ex += ev;
            ey += evy;
            escale -= 0.04;
            ev *= 0.92;
            evy *= 0.92;
        }
        let c5 = pool.slot(5);
        assert_eq!(c5.position, Vec2::new(ex, ey));
        assert_eq!(c5.velocity, Vec2::new(ev, evy));
        assert_eq!(c5.scale, escale);
        assert!(c5.active);
        // The dead recompute: dCount lands at 0 no matter how many were active.
        assert_eq!(pool.d_count, 0.0);
        // The counters reset each pass.
        pool.lava_bubbles = 7;
        pool.sand_storm_count = 9;
        pool.snow_dust = 11;
        tick(&mut pool, &mut rng, &t);
        assert_eq!(pool.lava_bubbles, 0);
        assert_eq!(pool.sand_storm_count, 0);
        assert_eq!(pool.snow_dust, 0, "`Dust.cs:436` — the snowDust head reset");
    }

    /// W4-g13 — `Dust.lavaBubbles` maintenance (`Dust.cs:435` reset +
    /// `:481-484` increment): every live type-35 slot bumps the static once per
    /// pass, before the move; non-35 slots do not; the head reset zeroes it each
    /// pass so the count is the live population, not an accumulator. The
    /// draw-path `< 200` gate (`Main.cs:57785`) reads this. No RNG draws.
    /// Run through the real `dust_physics::type_chain` (dry probes): the
    /// increment is pre-chain, so pass 1 counts all three live bubbles, then
    /// the dry type-35 wet arm (`Dust.cs:2028-2071`) sets `scale = 0` and the
    /// `num117` floor (`:2465-2468`) kills each in the same pass — pass 2
    /// therefore sees none. (Transplanted from g13 `150e7204a` at the W4-d50
    /// wiring — the canonical inline increment, research/69 §4.)
    #[test]
    fn w4_g13_lava_bubbles_counts_the_live_type35_population() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let w = world();
        let sc = ctx(6000);
        let a = spawn(&mut pool, &mut rng, &w, &sc, 35);
        let b = spawn(&mut pool, &mut rng, &w, &sc, 35);
        let c = spawn(&mut pool, &mut rng, &w, &sc, 35);
        let other = spawn(&mut pool, &mut rng, &w, &sc, 60);
        for &i in &[a, b, c] {
            pool.slot_mut(i).scale = 1.0;
        }
        let t = uctx(6000);
        let before = rng.clone();
        let solid = |_: Vec2, _: f32, _: f32| false;
        let wet = |_: Vec2, _: f32, _: f32| false;
        let light = |_: i32, _: i32| Color::WHITE;
        let mut spawns: Vec<crate::dust_physics::DustChildSpawn> = Vec::new();
        let (mut sand, mut snow) = (0, 0);
        let mut step = |pool: &mut DustPool, rng: &mut UnifiedRandom| {
            let mut env = crate::dust_physics::DustPhysicsEnv {
                world: &w,
                show_sandstorm_visuals: true,
                player_vx: 0.0,
                player_vy: 0.0,
                player_wet: false,
                player_centers: &[],
                player_delta: Vec2::ZERO,
                projectile_delta: &|_: usize| None::<Vec2>,
                solid_collision: &solid,
                wet_collision: &wet,
                light_color: &light,
                spawns: &mut spawns,
                sand_storm_count: &mut sand,
                snow_dust: &mut snow,
            };
            pool.update_dust(&t, rng, |d, r| crate::dust_physics::type_chain(d, r, &mut env));
        };
        step(&mut pool, &mut rng);
        assert_eq!(pool.lava_bubbles, 3, "three live type-35 slots bumped in pass 1");
        assert_eq!(rng, before, "the increment draws nothing");
        assert!(
            !pool.slot(a).active && !pool.slot(b).active && !pool.slot(c).active,
            "the dry type-35 arm (`Dust.cs:2028-2071`) kills each bubble in the same pass"
        );
        // A second pass resets then re-counts the population that is left: 0.
        step(&mut pool, &mut rng);
        assert_eq!(pool.lava_bubbles, 0, "the head reset keeps it a population");
        // Re-arm two bubbles: the next pass counts exactly the live two.
        for &i in &[a, b] {
            let s = pool.slot_mut(i);
            s.active = true;
            s.scale = 1.0;
            s.alpha = 0;
        }
        step(&mut pool, &mut rng);
        assert_eq!(pool.lava_bubbles, 2, "only the two live type-35 slots count");
        // The non-35 slot never contributed.
        assert!(pool.slot(other).active);
    }

    /// DW-1.2 — the loop's `else` arm kills the past-budget slots, active or
    /// not, at the exact `maxDustToDraw` boundary (`Dust.cs:2470-2473`).
    #[test]
    fn s1_e_3_past_budget_slots_die_at_the_boundary() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let w = world();
        let sc = ctx(6000);
        let _a = spawn(&mut pool, &mut rng, &w, &sc, 60);
        let _b = spawn(&mut pool, &mut rng, &w, &sc, 60);
        let _c = spawn(&mut pool, &mut rng, &w, &sc, 60);
        let t = uctx(2);
        tick(&mut pool, &mut rng, &t);
        assert!(pool.slot(0).active && pool.slot(1).active, "slots below the budget live");
        assert!(!pool.slot(2).active, "slot 2 >= max 2 dies");
        // The else arm has no active check: an inactive slot past the budget
        // is simply rewritten inactive (no panic, no revival).
        assert!(!pool.slot(5).active, "the inactive past-budget slot stays dead");
        // And a budget of 0 kills everything.
        let t0 = uctx(0);
        tick(&mut pool, &mut rng, &t0);
        assert!(!pool.slot(0).active && !pool.slot(1).active, "budget 0 kills all");
    }

    /// DW-1.3 — the head: `dCount++` per active slot (observed mid-pass in
    /// `s1_e_3_the_running_d_count_increments_per_active_slot`), the
    /// `scale > 10` kill with the body's fall-through (the position still
    /// moves — no `continue` in the C#), and the ChildSafety firstFrame
    /// re-type arm both ways.
    #[test]
    fn s1_e_3_the_head_increments_and_kills_and_the_child_safety_arm_fires() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let w = world();
        let sc = ctx(6000);
        // A runaway-scale dust: killed, but still moved (the fall-through).
        let a = spawn(&mut pool, &mut rng, &w, &sc, 60);
        {
            let s = pool.slot_mut(a);
            s.scale = 11.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(1.0, 0.0);
        }
        // The strict `>` at 10f (`Dust.cs:449-452`): scale == 10.0 SURVIVES.
        let edge = 2;
        {
            let s = pool.slot_mut(edge);
            s.active = true;
            s.dust_type = 60;
            s.scale = 10.0;
            s.fade_in = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(1.0, 0.0);
        }
        let t = uctx(6000);
        tick(&mut pool, &mut rng, &t);
        assert!(!pool.slot(a).active, "scale > 10 dies");
        assert_eq!(pool.slot(a).position.x, 101.0, "the body falls through: it still moved");
        assert!(pool.slot(edge).active, "scale == 10.0 survives the strict >");
        assert_eq!(pool.slot(edge).scale, 10.0);
        assert_eq!(pool.slot(edge).position.x, 101.0, "the edge slot still moves");
        assert_eq!(pool.d_count, 0.0, "the dead recompute resets");
        // The ChildSafety tick arm: a dangerous first-frame dust with the gate
        // armed (settings blood off) re-types on Next(2) == 0. Seed 1's first
        // update draw (S1[0] → 0.2487) takes the re-type half — the pre-tune
        // `first` guard keeps the test on that half, and the `frame_y` golden
        // is the THIRD draw of the same stream (the C# draws Next(2),
        // NextFloat, Next(3) in order, `Dust.cs:455-468`).
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(1);
        pool.child_safety.disabled = false;
        let mut probe = UnifiedRandom::new(1);
        let first = probe.next_max(2);
        assert_eq!(first, 0, "seed 1 takes the re-type half");
        let _scale_draw = probe.next_float();
        let expected_frame_y = 10 * probe.next_max(3);
        {
            let d = pool.slot_mut(3);
            d.active = true;
            d.dust_type = 5; // the blood family
            d.first_frame = true;
            d.scale = 1.0;
            d.position = Vec2::new(100.0, 200.0);
            d.velocity = Vec2::new(0.0, 0.0);
            d.frame_x = 50;
            d.frame_y = 10;
        }
        tick(&mut pool, &mut rng, &t);
        let after = pool.slot(3);
        assert!(after.active && !after.first_frame, "armed: the 50% half re-types");
        assert_eq!(after.dust_type, 16, "re-typed to the smoke puff");
        assert_eq!(after.color, Color::TRANSPARENT);
        assert_eq!(after.frame_x, 160, "frame recomputed for type 16");
        assert_eq!(
            after.frame_y, expected_frame_y,
            "frame_y comes from the third draw of the same stream"
        );
        assert!(after.no_gravity, "the re-typed particle is no-gravity");
        // Disabled (the vanilla default): the arm does not fire, first_frame stays.
        let mut pool2 = new_pool();
        let mut rng2 = UnifiedRandom::new(42);
        let mut d2 = pool2.slot_mut(3);
        d2.active = true;
        d2.dust_type = 5;
        d2.first_frame = true;
        d2.position = Vec2::new(100.0, 200.0);
        let _ = &mut d2;
        tick(&mut pool2, &mut rng2, &t);
        assert!(pool2.slot(3).first_frame, "disabled: the arm is skipped");
    }

    /// DW-1.3 — `dCount++` per active slot (`Dust.cs:448`) is observable
    /// mid-pass: the inline child `NewDust` reads the running `Dust.dCount`
    /// into its cull margin `400*(1-dCount)` (`:102`, `:158`), and the child
    /// request is drained at the triggering slot (the `:1160` shape). With one
    /// active slot `dCount == 1` (margin 0, the 1600 px child spawns); with two
    /// active slots `dCount == 2` (margin -400, the box's right edge is 1520,
    /// so the same child is culled). The post-pass `num` ladder then resets
    /// `dCount` to 0 (`:2475-2499`).
    #[test]
    fn s1_e_3_the_running_d_count_increments_per_active_slot() {
        fn run(
            pool: &mut DustPool,
            rng: &mut UnifiedRandom,
            sc: &SpawnCtx,
            world: &World,
            t: &UpdateCtx,
            marker_x: f32,
        ) {
            pool.update_dust_spawning(t, rng, sc, world, |d, _r, kids| {
                if d.dust_type == 60 && (d.position.x - marker_x).abs() < 0.5 {
                    kids.push(crate::dust_physics::DustChildSpawn {
                        position: Vec2::new(1600.0, 500.0),
                        width: 10,
                        height: 10,
                        dust_type: 60,
                        parent_scale: 1.0,
                        scale_mul: 1.0,
                    });
                }
                false
            });
        }
        let world = world();
        let sc = ctx(6000);
        let t = uctx(6000);
        // One active slot → dCount == 1 at the drain → margin 0: the child spawns.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        {
            let s = pool.slot_mut(0);
            s.active = true;
            s.dust_type = 60;
            s.scale = 1.0;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::ZERO;
        }
        run(&mut pool, &mut rng, &sc, &world, &t, 100.0);
        assert!(
            pool.slot(1).active,
            "dCount == 1 → margin 0 → the 1600 px child spawns"
        );
        assert_eq!(pool.d_count, 0.0, "the pass-end ladder resets dCount");
        // Two active slots → dCount == 2 at the drain → margin -400 → box right 1520.
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        for (slot, x) in [(0usize, 100.0f32), (1, 120.0)] {
            let s = pool.slot_mut(slot);
            s.active = true;
            s.dust_type = 60;
            s.scale = 1.0;
            s.position = Vec2::new(x, 200.0);
            s.velocity = Vec2::ZERO;
        }
        run(&mut pool, &mut rng, &sc, &world, &t, 120.0);
        assert!(
            !pool.slot(2).active,
            "dCount == 2 → margin -400 → the child is culled"
        );
        assert_eq!(pool.d_count, 0.0, "the pass-end ladder resets dCount");
    }

    /// c3115 part 1 — `Dust.CloneDust(Dust rf)` (`Dust.cs:270-293`): `rf` is
    /// a reference to `Main.dust[dustIndex]`. When `NewDust` returns the
    /// source slot itself (`num == dustIndex`, an inactive source that is the
    /// first free slot), `obj = Main.dust[num]` aliases `rf` and every copy
    /// assignment is a self-assignment no-op: the fresh active clone
    /// survives. The old snapshot copy overwrote it with the stale inactive
    /// record.
    #[test]
    fn c3115_clone_dust_self_slot_keeps_the_fresh_clone() {
        let world = world();
        let mut pool = new_pool();
        fill_active(&mut pool, 7);
        {
            let rf = pool.slot_mut(7);
            rf.active = false;
            rf.position = Vec2::new(50.0, 60.0);
            rf.velocity = Vec2::new(0.0, 0.0);
            rf.dust_type = 60;
        }
        let mut rng = UnifiedRandom::new(42);
        let num = pool.clone_dust(&mut rng, &ctx(6000), &world, 7);
        assert_eq!(num, 7, "NewDust's first free slot is the source slot");
        let obj = pool.slot(7);
        assert!(
            obj.active,
            "the fresh active clone survives (C# self-assignments, Dust.cs:277-291)"
        );
        assert_eq!(obj.dust_type, 60);
        assert_eq!(obj.dust_index, 7);
    }

    /// c3115 part 2 — `Dust.UpdateDust`'s inline child `NewDust`
    /// (`Dust.cs:441`, `:1160-1163`): the local `dust` is a reference to
    /// `Main.dust[i]`, so the `scale > 10` deactivation is already on the
    /// slot when the child spawn scans; the child lands in slot `i`, and the
    /// tail (`:2412-2468`) runs on the live child. The old local copy both
    /// hid the deactivation from the scan and overwrote the child at
    /// write-back.
    #[test]
    fn c3115_spawning_child_reuses_the_deactivated_parent_slot() {
        let mut pool = new_pool();
        let mut rng = UnifiedRandom::new(42);
        let world = world();
        let sc = ctx(6000);
        {
            let s = pool.slot_mut(0);
            s.active = true;
            s.dust_type = 60;
            s.scale = 11.0; // `scale > 10` -> `active = false` before the arm
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(0.0, 0.0);
        }
        let t = uctx(6000);
        pool.update_dust_spawning(&t, &mut rng, &sc, &world, |_d, _r, kids| {
            kids.push(crate::dust_physics::DustChildSpawn {
                position: Vec2::new(100.0, 200.0),
                width: 10,
                height: 10,
                dust_type: 60,
                parent_scale: 1.0,
                scale_mul: 1.0,
            });
            false
        });
        let child = pool.slot(0);
        assert!(
            child.active,
            "the child reclaimed the deactivated parent slot `i` (Dust.cs:441)"
        );
        assert_eq!(child.dust_type, 60);
        assert!(child.no_gravity, "the child post-write (`:1161-1162`)");
        // The fresh child `NewDust(..., 60)` gets the default-block scale
        // `1f + Next(-20,21) * 0.01f` (`Dust.cs:197`) and then the type-60
        // tweak `*= 0.7f` (`:225`), both on the same seed-42 stream — so a
        // reference spawn on an empty pool yields the exact fresh scale.
        let mut ref_pool = new_pool();
        let mut ref_rng = UnifiedRandom::new(42);
        let ref_idx = spawn(&mut ref_pool, &mut ref_rng, &world, &sc, 60);
        let fresh_scale = ref_pool.slot(ref_idx).scale;
        // `Main.dust[num63].scale = dust.scale * 2.5f` (`:1160-1162`) with
        // `dust` aliasing `Main.dust[i]`: on self-reuse the `scale_mul`
        // (1.0 here) multiplies the fresh child's own scale, and then the
        // live-child tail subtracts 0.04 (`:2414`).
        let expected_scale = fresh_scale * 1.0f32 - 0.04f32;
        assert!(
            (child.scale - expected_scale).abs() < 1e-6,
            "the tail ran on the live child: fresh {fresh_scale} - 0.04 = {} (want {expected_scale})",
            child.scale
        );
        assert!(!pool.slot(1).active, "no child landed in the next slot");
    }

    /// C0647: the ChildSafety firstFrame re-type (`Dust.cs:453-474`) clears
    /// `shader` and every `customData` tag (`:463-464`) before re-typing a
    /// dangerous dust to 16. Seed 1's first `Next(2)` is 0, so the re-type arm
    /// runs.
    #[test]
    fn a5_c0647_child_safety_retype_clears_shader_and_custom_data() {
        let mut pool = new_pool();
        pool.child_safety.disabled = false;
        {
            let s = pool.slot_mut(0);
            s.active = true;
            s.first_frame = true;
            s.dust_type = 5;
            s.position = Vec2::new(100.0, 200.0);
            s.velocity = Vec2::new(0.0, 0.0);
            s.scale = 1.0;
            s.shader = 2870;
            s.custom_color = Some(Color::new(1, 2, 3, 4));
            s.custom_npc = Some(0);
            s.custom_vec = Some(Vec2::new(1.0, 2.0));
            s.custom_int = Some(1);
            s.custom_float = Some(2.0);
            s.custom_player = true;
            s.custom_projectile = Some(0);
        }
        let mut rng = UnifiedRandom::new(1);
        let t = uctx(6000);
        tick(&mut pool, &mut rng, &t);
        let d = pool.slot(0);
        assert_eq!(d.dust_type, 16, "seed 1 retypes the dangerous dust");
        assert_eq!(d.shader, 0, "Dust.cs:463 dust.shader = null");
        assert_eq!(d.custom_color, None, "Dust.cs:464 customData = null");
        assert_eq!(d.custom_npc, None);
        assert_eq!(d.custom_vec, None);
        assert_eq!(d.custom_int, None);
        assert_eq!(d.custom_float, None);
        assert!(!d.custom_player);
        assert_eq!(d.custom_projectile, None);
    }

    /// C1089: the plain `UpdateDust` path borrows the live slot in place (no
    /// `Dust` struct copy per active slot), and the inactive check precedes the
    /// child-path snapshot so dead slots are not copied at all.
    #[test]
    fn a5_c1089_update_dust_borrows_slot_in_place() {
        let src = include_str!("particles.rs").replace("\r\n", "\n");
        let at = src.find("fn update_dust_impl").expect("update_dust_impl");
        let end = src[at..]
            .find("fn update_slot_pre")
            .map(|i| at + i)
            .expect("update_slot_pre follows");
        let body = &src[at..end];
        assert!(
            body.contains("let dust = &mut self.slots[i];"),
            "the plain path must borrow the slot in place"
        );
        let inactive = body
            .find("if !self.slots[i].active")
            .expect("the inactive fast path");
        let copy = body
            .find("let mut dust = self.slots[i];")
            .expect("the child-path snapshot remains");
        assert!(
            inactive < copy,
            "inactive slots are skipped before any struct copy"
        );
        assert_eq!(
            body.matches("let mut dust = self.slots[i];").count(),
            1,
            "only the spawning path snapshots the slot"
        );
    }
}
