//! The `TR_*` environment pins: the deterministic screenshot / benchmark / test
//! instrumentation the app reads from its process environment.
//!
//! Most pins live here as one named accessor so the dev surface is
//! discoverable in one file (the 2026-11-01 architecture plan's A6, the
//! `REFACTOR-env` row of `docs/ROADMAP.md`): a pin is set before the process
//! starts, so an accessor may resolve it once into a `OnceLock` and hand out
//! the same value for the rest of the run — the read semantics (`env::var` vs
//! `env::var_os`, presence vs value, the parse shape) of the original inline
//! call site are kept per accessor. Not every pin lives here yet (c0623):
//! inline reads remain in `app/loop.rs` (`TR_WINDOW_SIZE`, `TR_WINDOWED`,
//! `TR_FORCE_FULLSCREEN`, `TR_DEBUG_PANEL`), `world_sim/smart_cursor.rs`
//! (`TR_SMARTCURSOR`), `tr-render/src/gpu.rs` (`TR_BENCH`, `TR_BACKEND`,
//! `TR_LATENCY`), `tr-render/src/atlas.rs` (`TR_ATLAS_MAX_WIDTH`,
//! `TR_BACKEND`), `tr-render/src/sprite.rs` (`TR_PROBE`) and `tr-core`
//! (`TR_NOCACHE`, `TR_DUMP_LIQUID`, `TR_VANILLA_MAP`).
//!
//! Eight pins are deliberately **uncached** because the env-mutation tests
//! set/remove their flags between cases: [`sundial_pin`]/[`moondial_pin`]
//! (`set_var`/`remove_var` in `app/mod.rs`'s DW-1.6 pair, serialized by its
//! `ENV_LOCK`), [`light_mode`] (`app/settings_ui.rs`), [`shot_set`] (a flow
//! test's late `TR_SHOT` pin, `app/flow.rs`; [`deterministic_pointer_park`]
//! derives from it and stays live too), and the parser-backed
//! [`place_ops`]/[`dev_place_list`]/[`toggle_ops`]/[`tile_ops`] (`with_pin`
//! in `app/mod.rs`) each re-read the environment on every call — a `OnceLock`
//! on any of them would make the second test observe the first one's value.
//! Outside the dial pair, tests mutate `TR_LIGHT_MODE` (`app/settings_ui.rs`),
//! `TR_SHOT` (`app/flow.rs`), and `TR_PLACE`/`TR_TOGGLE`/`TR_TILES`
//! (`app/mod.rs`). The dynamic-key gateways ([`var_raw`], [`present_raw`],
//! [`parsed_raw`], [`fake_count`]) stay live for the same reason: they are
//! keyed at runtime.
//!
//! Infra module, not a port: no C# counterpart exists. The original read sites
//! are cited in each accessor's doc comment so the port's divergences (a
//! `TR_*` pin is a harness affordance, not game logic) stay auditable.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::OnceLock;

use glam::Vec2;
use tr_core::lighting::LightMode;

/// Uncached `std::env::var` — the escape hatch for the flags the tests mutate
/// and for the dynamic-key gateways (a `OnceLock` would latch the first
/// reader's value and break `app/mod.rs`'s env-mutating pair).
pub(crate) fn var_raw(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Uncached presence (`std::env::var_os(name).is_some()`).
pub(crate) fn present_raw(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// Uncached `T: FromStr` parse — keeps the call site's inference (the shape of
/// `TR_EQUIPPAGE`'s struct-field default).
pub(crate) fn parsed_raw<T: FromStr>(name: &str) -> Option<T> {
    var_raw(name).and_then(|v| v.parse().ok())
}

/// The live lookup the injectable seams (`EnvPins::from_lookup`,
/// `apply_scene_forces`) bind to the environment.
pub(crate) fn lookup() -> impl Fn(&str) -> Option<String> {
    |name| var_raw(name)
}

/// Presence via `std::env::var(name).is_ok()` (`TR_STATS`, `TR_CART`, …): any
/// UTF-8 value counts, including an empty or unparsable one; a value that is
/// not valid Unicode reads as unset, unlike [`pin_bool`]'s `var_os` — which
/// counts any bytes.
macro_rules! pin_flag {
    ($(#[$doc:meta])* $name:ident, $flag:literal) => {
        $(#[$doc])*
        pub(crate) fn $name() -> bool {
            static V: OnceLock<bool> = OnceLock::new();
            *V.get_or_init(|| std::env::var($flag).is_ok())
        }
    };
}

/// Presence via `std::env::var_os(name).is_some()` — the dominant pin shape.
macro_rules! pin_bool {
    ($(#[$doc:meta])* $name:ident, $flag:literal) => {
        $(#[$doc])*
        pub(crate) fn $name() -> bool {
            static V: OnceLock<bool> = OnceLock::new();
            *V.get_or_init(|| std::env::var_os($flag).is_some())
        }
    };
}

/// `Option<T>`: the raw string parsed as `T` without trimming (the shape of
/// `std::env::var(..).ok().and_then(|v| v.parse().ok())`).
macro_rules! pin_num {
    ($(#[$doc:meta])* $name:ident, $flag:literal, $ty:ty) => {
        $(#[$doc])*
        pub(crate) fn $name() -> Option<$ty> {
            static V: OnceLock<Option<$ty>> = OnceLock::new();
            *V.get_or_init(|| std::env::var($flag).ok().and_then(|v| v.parse().ok()))
        }
    };
}

/// `Option<String>`: the raw value, resolved once.
macro_rules! pin_str {
    ($(#[$doc:meta])* $name:ident, $flag:literal) => {
        $(#[$doc])*
        pub(crate) fn $name() -> Option<String> {
            static V: OnceLock<Option<String>> = OnceLock::new();
            V.get_or_init(|| std::env::var($flag).ok()).clone()
        }
    };
}

/// Comma-separated `i64`s (`None` when any token is not a number) — the shared
/// tail of the `TR_POOL`/`TR_PAINT`/`TR_ECHO` rectangle parsers. Every
/// `TR_PLACE`/`TR_TOGGLE`/`TR_TILES` column is range-checked with
/// `i32::try_from`/`u16::try_from`/… at the call site, so an out-of-range
/// token drops the whole group instead of silently wrapping (the old
/// narrowing `as` casts turned `TR_TILES="1,2,70000,…"` into a different
/// tile kind).
pub(crate) fn tr_nums(s: &str) -> Option<Vec<i64>> {
    s.split(',').map(|v| v.trim().parse::<i64>().ok()).collect()
}

/// One `TR_PLACE` group: place this tile kind through the registry route.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrPlace {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) kind: u16,
    pub(crate) style: i32,
    pub(crate) dir: i32,
}

/// One `TR_TOGGLE` group: `n` interaction presses at one tile.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrToggle {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) n: u32,
}

/// One `TR_TILES` cell: write this exact tile kind with these exact frames.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrTile {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) kind: i64,
    pub(crate) fx: i16,
    pub(crate) fy: i16,
}

/// `parse_xy` (app/mod.rs:640): an `x,y` pair, both tokens trimmed. The first
/// two comma tokens decide the pair and a trailing token is ignored, exactly
/// like [`camera_pin`]/[`mouse_pin`] — `"1,2,3"` and `"1,2"` both yield
/// `(1, 2)`.
fn parse_xy(v: &str) -> Option<(i32, i32)> {
    let mut it = v.split(',').map(str::trim);
    Some((it.next()?.parse::<i32>().ok()?, it.next()?.parse::<i32>().ok()?))
}

/// `parse_light_mode` (app/mod.rs:643): the `TR_LIGHT_MODE` name table.
fn parse_light_mode(v: &str) -> Option<LightMode> {
    match v.trim().to_ascii_lowercase().as_str() {
        "color" | "colour" | "0" => Some(LightMode::Color),
        "white" | "1" => Some(LightMode::White),
        "retro" | "2" => Some(LightMode::Retro),
        "trippy" | "glitch" | "3" => Some(LightMode::Trippy),
        _ => None,
    }
}

/// The `TR_DYE=k1,k2,...` pin parse (app/mod.rs:664): the first ten
/// comma-separated kinds fill `Player.dye` positionally; garbage and 0 leave
/// the slot empty.
pub(crate) fn parse_tr_dye(list: &str) -> [u16; 10] {
    let mut out = [0u16; 10];
    for (slot, kind) in out.iter_mut().zip(list.split(',')) {
        *slot = kind.trim().parse().unwrap_or(0);
    }
    out
}

/// The `TR_DMOUNT=<kind>` pin parse (app/mod.rs:673: `App.equip.misc_dyes[3]`);
/// garbage → 0.
pub(crate) fn parse_tr_dmount(s: &str) -> u16 {
    s.trim().parse().unwrap_or(0)
}

/// `TR_MOUNT=<id|name>` (app/mod.rs:1569): the mount name table; an unknown
/// name resolves to no pin.
fn parse_mount_id(name: &str) -> Option<i32> {
    Some(match name {
        "rudolph" => 0,
        "bunny" => 1,
        "slime" => 3,
        "scutlix" => 9,
        "unicorn" => 10,
        "basilisk" => 14,
        "horse" | "painted_horse" => 40,
        "majestic_horse" => 41,
        "dark_horse" => 42,
        "pogo" | "pogo_stick" => 43,
        "wofgoat" | "goat" => 47,
        "queenslime" => 50,
        "pigron" => 2,
        "bee" => 5,
        "ufo" => 7,
        "drill" => 8,
        "cutefishron" => 12,
        "broom" | "witchbroom" => 23,
        "pirateship" => 44,
        "book" | "darkmagebook" => 48,
        "lavashark" => 49,
        "bat" => 56,
        "pixie" => 61,
        _ => return name.parse::<i32>().ok(),
    })
}

/// `TR_ARMOR=<set>` (app/mod.rs:2055): the four early-metal armor triples;
/// any other value is no pin.
fn parse_armor_set(set: &str) -> Option<[u16; 3]> {
    let ids = match set.trim() {
        "copper" => [89, 80, 76],
        "iron" => [90, 81, 77],
        "silver" => [91, 82, 78],
        "gold" => [92, 83, 79],
        _ => return None,
    };
    Some(ids)
}

// --- Startup pins (App::new / main / load_world) -----------------------------

/// `TR_WORLD=<path>`: the `.trwld` to load (the argv fallback in `main`).
/// `var_os` so a non-UTF-8 path survives.
pub(crate) fn world_path() -> Option<PathBuf> {
    static V: OnceLock<Option<PathBuf>> = OnceLock::new();
    V.get_or_init(|| std::env::var_os("TR_WORLD").map(PathBuf::from))
        .clone()
}

pin_str! {
    /// `TR_LANG=<culture>`: the startup culture (`-lang`'s stand-in), applied
    /// ahead of the saved `Settings.language`.
    lang,
    "TR_LANG"
}

/// `TR_LOCALE=<dir>`: the first localization resource probe dir (`var_os`, the
/// path survives non-UTF-8).
pub(crate) fn locale_dir() -> Option<PathBuf> {
    static V: OnceLock<Option<PathBuf>> = OnceLock::new();
    V.get_or_init(|| std::env::var_os("TR_LOCALE").map(PathBuf::from))
        .clone()
}

/// `TR_HOST_TOKEN=<token>`: the port's `Netplay.HostToken` (`Netplay.cs:85`,
/// set from `-hosttoken` / the host-and-play `NewToken`, `Main.cs:53377`).
/// Read live (`var_raw`), like the other test-mutable pins; empty when unset
/// (`161 HostToken` then refuses every claim, `MessageBuffer.cs:4581-4582`).
pub(crate) fn host_token() -> String {
    var_raw("TR_HOST_TOKEN").unwrap_or_default()
}

pin_bool! {
    /// `TR_NOHUD=1` hides the HUD, hotbar and minimap so screenshots show only
    /// the world. The debug overlay (`TR_DEBUG`) is independent and still drawn.
    no_hud,
    "TR_NOHUD"
}

pin_bool! {
    /// `TR_NOPLAYER=1` loads the world without the player body.
    no_player,
    "TR_NOPLAYER"
}

pin_bool! {
    /// `TR_DEBUG_COMMANDS`: `DebugOptions.enableDebugCommands`
    /// (`Testing/DebugOptions.cs:8`) — the `94 DevCommands` reader's gate
    /// (`MessageBuffer.cs:3556-3566`, gate `:3562`) and the `/hh`/`/loadouts` chat commands'
    /// registration gate (`DebugCommandProcessor.cs:30-33`, the W4-d85
    /// registry lane's pin, keep-one at the union).
    debug_commands,
    "TR_DEBUG_COMMANDS"
}

/// `TR_PAN=<tiles/frame>`: the per-frame camera pan step (benchmarks use it to
/// measure the moving-camera path, where the static-scene caches (D2/G6)
/// mostly miss). Non-finite values (`NaN`/`±inf`) are rejected (a13-193).
pub(crate) fn pan_step() -> Option<f32> {
    static V: OnceLock<Option<f32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_PAN")
            .ok()
            .and_then(|v| parse_finite_f32(&v))
    })
}

/// `TR_PAN` is pinned with a parseable step — the camera pans deterministically
/// instead of following. Derived from the parsed value (c0624), like
/// [`zoom_pinned`]: an unparsable `TR_PAN=abc` behaves like unset instead of
/// freezing the follow camera with no pan step applied.
pub(crate) fn pan_set() -> bool {
    pan_step().is_some()
}

/// Parse an `x,y` pair of `f32`s (the first two comma tokens, both trimmed) —
/// the shared shape of `TR_CAM` and `TR_MOUSE`.
fn parse_xy_f32(s: &str) -> Option<(f32, f32)> {
    let mut it = s.split(',').map(|v| v.trim().parse::<f32>());
    match (it.next(), it.next()) {
        (Some(Ok(x)), Some(Ok(y))) if x.is_finite() && y.is_finite() => Some((x, y)),
        _ => None,
    }
}

/// `TR_CAM=x,y`: the pinned camera centre (`loop.rs`'s startup read) — the
/// first two comma tokens decide the pin, exactly like the original read.
pub(crate) fn camera_pin() -> Option<(f32, f32)> {
    static V: OnceLock<Option<(f32, f32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_CAM").ok().and_then(|s| parse_xy_f32(&s)))
}

/// `TR_CAM=x,y` is pinned with a parseable pair — the camera is pinned instead
/// of following the player. Derived from the parsed value (c0624), so an
/// unparsable `TR_CAM=abc` behaves like unset (the camera keeps following)
/// instead of freezing at the world centre.
pub(crate) fn cam_set() -> bool {
    camera_pin().is_some()
}

pin_bool! {
    /// `TR_HOLD=right,jump`: deterministic held input for screenshots.
    hold_set,
    "TR_HOLD"
}

/// `TR_ZOOM=<f>`: the pinned in-game zoom (`loop.rs`/`mod.rs`), clamped to the
/// vanilla 1.0–2.0 range (S1-B-5, `Main.cs:17076-17090` (`:17083`/`:17087`),
/// draw clamp `Main.cs:63694-63704`). Non-finite values are rejected (a13-193).
pub(crate) fn zoom_pin() -> Option<f32> {
    static V: OnceLock<Option<f32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_ZOOM")
            .ok()
            .and_then(|v| parse_finite_f32(&v))
    })
}

/// `TR_ZOOM` is pinned — the zoom keys are locked rather than
/// user-controlled. Derived from the parsed value (a19-env-1-7), so an
/// unparsable `TR_ZOOM` (`TR_ZOOM=2x`) behaves like unset: the value arm never
/// applies, and the keys stay live instead of freezing the zoom on the
/// settings value with no pin at all.
pub(crate) fn zoom_pinned() -> bool {
    zoom_pin().is_some()
}

pin_bool! {
    /// `TR_NOMENU=1` skips the front-end menu straight into the world.
    no_menu,
    "TR_NOMENU"
}

pin_bool! {
    /// `TR_MENU=1` forces the front-end menu even with the skip flags set.
    force_menu,
    "TR_MENU"
}

pin_bool! {
    /// `TR_MAP=1` opens the world map on start.
    map_open,
    "TR_MAP"
}

pin_bool! {
    /// `TR_JOINED=1`: the session already joined once (skips the connect flow).
    joined_before,
    "TR_JOINED"
}

pin_str! {
    /// `TR_NAME=<name>`: the player name (menu/random fallback lives at the site).
    player_name,
    "TR_NAME"
}

/// The vanilla client launch parameters (`-j`/`-join`, `-pass`/`-password`,
/// `-host`; `LaunchInitializer.cs:40-57`) parsed from argv in `main`.
#[derive(Default)]
pub(crate) struct LaunchParams {
    /// `-j`/`-join` (bare host/IP, resolved against the `-p`/`-port` listen
    /// port) as an `ip:port` target; `None` when `SetRemoteIP` would reject it.
    pub(crate) join: Option<String>,
    /// `-pass`/`-password`, URL-unescaped (`Main.ConvertFromSafeArgument`).
    pub(crate) password: String,
    /// A09-0351 — `-pass`/`-password` was present on argv even with an empty
    /// value (`TryParameter` returns `""`, not null:
    /// `Initializers/LaunchInitializer.cs:48-52,225-238` → `Main.AutoPass`,
    /// `Main.cs:5414-5417`).
    pub(crate) password_present: bool,
    /// `-host`: `Main.AutoHost` menu intent — the listen port is always 7777
    /// (`Main.HostAndPlay`, `Main.cs:53411`; `-p` never sets it, A09-0360).
    pub(crate) host: Option<u16>,
}

impl LaunchParams {
    /// A09-0351 — the launch `Main.autoPass` for the auto-join:
    /// `-j`/`-join` plus a present `-pass`/`-password` (`AutoJoin` +
    /// `AutoPass`, `LaunchInitializer.cs:43-52`). A `37 PasswordRequest` is
    /// then answered with `38` at once (`MessageBuffer.cs:2282-2285`), even
    /// when the password is empty.
    pub(crate) fn auto_pass(&self) -> bool {
        self.join.is_some() && self.password_present
    }
}

static LAUNCH_PARAMS: OnceLock<LaunchParams> = OnceLock::new();

/// Publishes the argv launch parameters once (`main::run`); the accessors
/// below prefer them over the `TR_JOIN*`/`TR_HOST` harness pins.
pub(crate) fn set_launch_params(p: LaunchParams) {
    let _ = LAUNCH_PARAMS.set(p);
}

/// `TR_JOIN=<addr>` / `-j`/`-join` (`LaunchInitializer.cs:43-46`): the auto-join
/// target.
pub(crate) fn join_target() -> Option<String> {
    static V: OnceLock<Option<String>> = OnceLock::new();
    if let Some(j) = LAUNCH_PARAMS.get().and_then(|p| p.join.as_ref()) {
        return Some(j.clone());
    }
    V.get_or_init(|| std::env::var("TR_JOIN").ok()).clone()
}

/// `TR_JOIN_PW=<pw>` / `-pass`/`-password` (`LaunchInitializer.cs:48-52`): the
/// auto-join password (empty when unset).
pub(crate) fn join_password() -> Option<String> {
    static V: OnceLock<Option<String>> = OnceLock::new();
    if let Some(p) = LAUNCH_PARAMS.get() {
        if p.join.is_some() || !p.password.is_empty() {
            return (!p.password.is_empty()).then(|| p.password.clone());
        }
    }
    V.get_or_init(|| std::env::var("TR_JOIN_PW").ok()).clone()
}

/// A09-0351 — the launch `Main.autoPass` (`LaunchInitializer.cs:48-52` →
/// `Main.AutoPass`, `MessageBuffer.cs:2282-2285`): `-j`/`-join` together with
/// a present `-pass`/`-password` (even an empty one) answers `37` with `38`
/// instead of opening the password page.
pub(crate) fn launch_auto_pass() -> bool {
    LAUNCH_PARAMS.get().is_some_and(LaunchParams::auto_pass)
}

pin_str! {
    /// `TR_MOTD=<text>`: the server MOTD (`Main.motd`, `Main.cs:1959`; set by
    /// the `-motd` launch argument / the server config `motd=` row,
    /// `Main.cs:5292-5294`). Empty when unset — the vanilla default.
    server_motd,
    "TR_MOTD"
}

/// `TR_HOST=<port>` / `-host` (`LaunchInitializer.cs:53-56` → `Main.AutoHost`,
/// `Main.cs:5429-5435`): the AutoHost menu intent (character select → world
/// select → Host & Play on the chosen world). The listen server starts only at
/// the password submit (`App::start_hosting`) and is always fixed at 7777
/// (`Main.HostAndPlay`, `Main.cs:53411`; `-p` only feeds `-j`, A09-0360). The
/// port keeps the `Some(port)` shape of the launch pin (A09-0012).
pub(crate) fn auto_host() -> Option<u16> {
    static V: OnceLock<Option<u16>> = OnceLock::new();
    if let Some(h) = LAUNCH_PARAMS.get().and_then(|p| p.host) {
        return Some(h);
    }
    *V.get_or_init(|| std::env::var("TR_HOST").ok().and_then(|v| v.parse().ok()))
}

pin_str! {
    /// `TR_UI=<screen>`: the front-end preset name (decoded by
    /// `flow::tr_ui_preset`).
    ui_preset_name,
    "TR_UI"
}

pin_num! {
    /// `TR_COINS=<n>`: the starting coin purse.
    coins,
    "TR_COINS",
    u64
}

pin_num! {
    /// `TR_DASH=<0|1|2|3|6>`: the pinned dash type (clamped to the ported set).
    dash_type,
    "TR_DASH",
    i32
}

pin_str! {
    /// `TR_JUMPS=cloud,sandstorm,...`: the armed extra jumps (the comma list,
    /// the `balloon` arm included — the consumer maps the names).
    jumps_list,
    "TR_JUMPS"
}

/// Clamp a raw `TR_WINGS` id to the wing-stat table: `ArmorIDs.Wing.Count`
/// is 52 (`ArmorIDs.cs:2102`), so the valid ids are `1..=51` (0 = no wing;
/// `Initializers/WingStatsInitializer.cs:10` sizes the array to `Count` and
/// `:62` assigns `ArmorIDs.Wing.Sets.Stats`; `Player.GetWingStats`,
/// `Player.cs:14428`, rejects `<= 0 || >= Length`).
fn clamp_wing_id(id: i32) -> i32 {
    id.clamp(0, 51)
}

/// `TR_WINGS=<ArmorIDs.Wing>`: the pinned wing logic, clamped to the wing
/// table (`0..=51`). The clamp lives here (c0625) so an out-of-table id like
/// `TR_WINGS=100` saturates to a real wing (51) instead of granting
/// `has_wings` with a zero `wing_time_max` from `wing_stats`'s default arm.
pub(crate) fn wings() -> Option<i32> {
    static V: OnceLock<Option<i32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_WINGS")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .map(clamp_wing_id)
    })
}

pin_num! {
    /// `TR_BOOTS=<1..5>`: the pinned rocket-boot tier (clamped to the table).
    rocket_boots,
    "TR_BOOTS",
    i32
}

/// `TR_MOUNT=<id|name>`: the pinned mount (numeric id or the name table).
pub(crate) fn mount_pin() -> Option<i32> {
    static V: OnceLock<Option<i32>> = OnceLock::new();
    *V.get_or_init(|| {
        let v = std::env::var("TR_MOUNT").ok()?;
        parse_mount_id(v.trim().to_ascii_lowercase().as_str())
    })
}

/// `TR_SPOUT_KIND=<0..3>`: the fall's liquid kind (1 lava, 2 honey, 3
/// shimmer) for the typed waterfall branches.
pub(crate) fn spout_kind() -> u8 {
    static V: OnceLock<u8> = OnceLock::new();
    *V.get_or_init(|| {
        use tr_core::tile::{FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER};
        match std::env::var("TR_SPOUT_KIND").as_deref() {
            Ok("1") => FLAG_LIQUID_LAVA,
            Ok("2") => FLAG_LIQUID_HONEY,
            Ok("3") => FLAG_LIQUID_SHIMMER,
            _ => 0,
        }
    })
}

/// `TR_XY=x,y`: the debug spawn override — place the player at a tile
/// coordinate (the camera follows).
pub(crate) fn spawn_xy() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_XY").ok().and_then(|v| parse_xy(&v)))
}

/// `TR_SPOUT=x,y`: build the `FindWaterfalls` half-brick case at a fixed tile.
pub(crate) fn spout_xy() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_SPOUT").ok().and_then(|v| parse_xy(&v)))
}

/// `TR_BREAK=x,y`: the dev break-target cell.
pub(crate) fn dev_break_xy() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_BREAK").ok().and_then(|v| parse_xy(&v)))
}

/// `TR_PLACE=x,y,kind[,style[,dir]][;...]`: the registry-route placements (the
/// `load_world` half; `App::new`'s simpler three-token tuple list is
/// [`dev_place_list`]).
pub(crate) fn place_ops() -> Vec<TrPlace> {
    std::env::var("TR_PLACE")
        .ok()
        .map(|v| {
            v.split(';')
                .filter_map(|group| {
                    let nums = tr_nums(group)?;
                    match nums[..] {
                        [x, y, kind] => Some(TrPlace {
                            x: i32::try_from(x).ok()?,
                            y: i32::try_from(y).ok()?,
                            kind: u16::try_from(kind).ok()?,
                            style: 0,
                            dir: 1,
                        }),
                        [x, y, kind, style] => Some(TrPlace {
                            x: i32::try_from(x).ok()?,
                            y: i32::try_from(y).ok()?,
                            kind: u16::try_from(kind).ok()?,
                            style: i32::try_from(style).ok()?,
                            dir: 1,
                        }),
                        [x, y, kind, style, dir] => Some(TrPlace {
                            x: i32::try_from(x).ok()?,
                            y: i32::try_from(y).ok()?,
                            kind: u16::try_from(kind).ok()?,
                            style: i32::try_from(style).ok()?,
                            dir: i32::try_from(dir).ok()?,
                        }),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `TR_PLACE=x,y,kind[;...]` (app/mod.rs:1770): the simplified dev-list shape.
pub(crate) fn dev_place_list() -> Vec<(i32, i32, u16)> {
    std::env::var("TR_PLACE")
        .ok()
        .map(|v| {
            v.split(';')
                .filter_map(|entry| {
                    let mut it = entry.split(',');
                    let x = it.next()?.trim().parse::<i32>().ok()?;
                    let y = it.next()?.trim().parse::<i32>().ok()?;
                    let k = it.next()?.trim().parse::<u16>().ok()?;
                    Some((x, y, k))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `TR_TOGGLE=x,y[,n][;...]`: the interaction-dispatcher presses.
pub(crate) fn toggle_ops() -> Vec<TrToggle> {
    std::env::var("TR_TOGGLE")
        .ok()
        .map(|v| {
            v.split(';')
                .filter_map(|group| match tr_nums(group)?[..] {
                    [x, y] => Some(TrToggle {
                        x: i32::try_from(x).ok()?,
                        y: i32::try_from(y).ok()?,
                        n: 1,
                    }),
                    [x, y, n] => Some(TrToggle {
                        x: i32::try_from(x).ok()?,
                        y: i32::try_from(y).ok()?,
                        n: u32::try_from(n.max(0)).ok()?,
                    }),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `TR_TILES=x,y,kind,fx,fy[;...]`: the explicit-frame world writes (the
/// 4-token `x,y,w,h` form clears a rectangle to air).
pub(crate) fn tile_ops() -> Vec<TrTile> {
    std::env::var("TR_TILES")
        .ok()
        .map(|v| {
            v.split(';')
                .filter_map(|group| match tr_nums(group)?[..] {
                    [x, y, w, h] => Some(TrTile {
                        x: i32::try_from(x).ok()?,
                        y: i32::try_from(y).ok()?,
                        w: i32::try_from(w).ok()?,
                        h: i32::try_from(h).ok()?,
                        kind: -1,
                        fx: 0,
                        fy: 0,
                    }),
                    [x, y, kind, fx, fy] => Some(TrTile {
                        x: i32::try_from(x).ok()?,
                        y: i32::try_from(y).ok()?,
                        w: 1,
                        h: 1,
                        kind: i64::from(u16::try_from(kind).ok()?),
                        fx: i16::try_from(fx).ok()?,
                        fy: i16::try_from(fy).ok()?,
                    }),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

pin_str! {
    /// `TR_FILL=tx,ty,w,h,kind[;...]`: the raw group list (`apply_tr_fill` parses
    /// each group through [`tr_nums`]).
    fill_rects,
    "TR_FILL"
}

pin_str! {
    /// `TR_POOL=tx,ty,w,h,kind`: the raw value (the liquid rectangle's parse runs
    /// at the site over [`tr_nums`], length-checked).
    pool_rect,
    "TR_POOL"
}

pin_str! {
    /// `TR_PAINT=tx,ty,w,h,paint[,wall]`: the raw value (length 5 or 6).
    paint_rect,
    "TR_PAINT"
}

pin_str! {
    /// `TR_ECHO=tx,ty,w,h`: the raw value (length 4).
    echo_rect,
    "TR_ECHO"
}

pin_bool! {
    /// `TR_CHEST`: the chest-panel screenshot fixture — a stocked, opened
    /// style-0 chest on the spawn plateau's floor.
    chest_fixture,
    "TR_CHEST"
}

pin_num! {
    /// `TR_THROW=<projectile id>`: throws one shot of that kind from the
    /// player's centre on the first world tick — the projectile-sprite
    /// screenshot fixture (the `app.dev_throw` path's real spawn).
    throw_kind,
    "TR_THROW",
    u16
}

pin_bool! {
    /// `TR_DIE`: kills the local player on the first world tick with the
    /// respawn-skip lockout already spent — the death-screen fixture for
    /// `TR_SHOT` (BUG-06b's skip prompt).
    die_pin,
    "TR_DIE"
}

pin_bool! {
    /// `TR_OPTIONS`: opens the in-game options window at boot so
    /// `TR_SHOT` captures the `IngameOptions` panel (M7-UI-4's fixture).
    ingame_options_open,
    "TR_OPTIONS"
}

pin_bool! {
    /// `TR_POSE`: adds the chair (tile 15) and bed (tile 79) sheets to the
    /// atlas usage set so the `TR_POSE=sit|sleep` fixture can draw its
    /// furniture (`app/mod.rs`'s usage scan); it does not clear the capture
    /// scene or suppress NPCs (c0627).
    pose_set,
    "TR_POSE"
}

pin_str! {
    /// `TR_POSE=sit|sleep`: the pose to apply through the real interaction decode.
    pose_mode,
    "TR_POSE"
}

/// `TR_THROW`: the legacy shuriken throw-arm fixture (presence-only). A
/// NUMERIC `TR_THROW=<kind>` pins [`throw_kind`] instead and must not also arm
/// this shuriken (c0626: the shared key double-spawned a SHURIKEN beside the
/// pinned kind, and `TR_THROW=3` spawned it twice).
pub(crate) fn dev_throw() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| legacy_dev_throw(std::env::var_os("TR_THROW").is_some(), throw_kind()))
}

/// The shuriken fixture gate: `TR_THROW` is present but did not parse as a
/// projectile id. A numeric pin arms [`throw_kind`] alone.
fn legacy_dev_throw(present: bool, pinned_kind: Option<u16>) -> bool {
    present && pinned_kind.is_none()
}

pin_bool! {
    /// `TR_SUMMON`: the summon draw fixture — one Hornet (373) + one Frost
    /// Hydra (308) beside the player (the M4-PROJ-8 Phase 1 DW-1.4 pair).
    summon_shot,
    "TR_SUMMON"
}

pin_bool! {
    /// `TR_INV`: opens the inventory on start.
    inv_open,
    "TR_INV"
}

pin_bool! {
    /// `TR_BESTIARY`: opens the bestiary on start.
    bestiary_open,
    "TR_BESTIARY"
}

pin_num! {
    /// `TR_BESTIARY=<n>`: the selected bestiary entry (1-based; the site bounds-checks it).
    bestiary_selected,
    "TR_BESTIARY",
    usize
}

pin_bool! {
    /// `TR_CHAT`: opens the chat panel with seeded lines.
    chat_open,
    "TR_CHAT"
}

pin_bool! {
    /// `TR_EMOTES`: opens the emote wheel.
    emotes_open,
    "TR_EMOTES"
}

pin_bool! {
    /// `TR_ACHIEVEMENTS`: opens the achievements menu on start.
    achievements_open,
    "TR_ACHIEVEMENTS"
}

pin_num! {
    /// `TR_ACHIEVEMENTS_CATS=<bitmask>`: the category filter bits of the
    /// opened achievements menu, Slayer = 1, Collector = 2, Explorer = 4,
    /// Challenger = 8 (all on by default, `InitializePage`'s
    /// `SetState(value: true)`).
    achievements_categories,
    "TR_ACHIEVEMENTS_CATS",
    u32
}

pin_bool! {
    /// `TR_DEBUG_COMMANDS_LIST`: opens `UIDebugCommandsList` on start (the
    /// W4-d85 screenshot fixture; the vanilla opens on `/hh` only).
    debug_commands_list_open,
    "TR_DEBUG_COMMANDS_LIST"
}

pin_bool! {
    /// `TR_DEBUG_LOADOUTS_LIST`: opens `UIDebugLoadoutsList` on start (the
    /// W4-d85 screenshot fixture; the vanilla opens on `/loadouts` only).
    debug_loadouts_list_open,
    "TR_DEBUG_LOADOUTS_LIST"
}

pin_bool! {
    /// `TR_NOCRAFT=1` turns the crafting panel off and overrides `TR_CRAFT=1`.
    no_craft,
    "TR_NOCRAFT"
}

pin_bool! {
    /// `TR_CRAFT=1` forces the crafting panel on.
    craft_open,
    "TR_CRAFT"
}

pin_bool! {
    /// `TR_VK_GRID`: shows the virtual-keyboard grid.
    vk_grid,
    "TR_VK_GRID"
}

pin_bool! {
    /// `TR_PVP=1` forces `Main.DrawPVPIcons`'s draw + click gates open
    /// (`Main.netMode == 1` / `Main.ShouldTeamSelectDraw`, `Main.cs:3121-3133`;
    /// `DrawPVPIcons` at `Main.cs:43787`, `:43806`)
    /// so a single-player screenshot can capture and exercise the PVP toggle
    /// and the six team cells. A harness pin, not a game rule — the vanilla
    /// shows these icons only inside a multiplayer client.
    pvp_icons,
    "TR_PVP"
}

/// `TR_MAPSTYLE=<0|1|2>`: the minimap style (an invalid value falls back to
/// `Main.mapStyle`'s default 1).
pub(crate) fn map_style() -> i32 {
    static V: OnceLock<i32> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_MAPSTYLE")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|v| (0..=2).contains(v))
            .unwrap_or(1)
    })
}

/// `TR_DEBUG`: the debug overlay's on/off — unset is off and only an explicit
/// `0` turns a set value off.
pub(crate) fn debug() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_DEBUG").map(|v| v != "0").unwrap_or(false))
}

pin_num! {
    /// `TR_BENCH=<frames>`: the benchmark length (the app's frame gate).
    /// Parsed, so `TR_BENCH=abc` is `None` and `TR_BENCH=0` is `Some(0)` —
    /// callers must test the parsed gate, never raw presence (`gpu.rs` and
    /// `saveglue.rs` now use the same `u32` parse rule; c0628).
    bench_frames,
    "TR_BENCH",
    u32
}

pin_str! {
    /// `TR_SHOT=<path>`: the deterministic screenshot target.
    shot_path,
    "TR_SHOT"
}

pin_num! {
    /// `TR_SHOT_FRAME=<n>`: the capture frame (default 20).
    shot_at,
    "TR_SHOT_FRAME",
    u64
}

pin_flag! {
    /// `TR_STATS`: the per-frame stats overlay (a set value counts, even garbage).
    stats_on,
    "TR_STATS"
}

/// `TR_LIGHT_MODE=<color|white|retro|trippy>`: the lighting mode (the
/// color/white 9-slice path). **Live read** (the `TR_SUNDIAL` precedent):
/// `apply_settings` re-reads it on every settings apply so the pin survives
/// the boot `apply_settings()` — and the unit tests can set/remove it.
pub(crate) fn light_mode() -> Option<LightMode> {
    std::env::var("TR_LIGHT_MODE")
        .ok()
        .and_then(|v| parse_light_mode(&v))
}

/// `TR_AMBIENCE=<SkyEntityType>[,seed]`: one forced ambience spawn with a
/// pinned seed (the `AmbienceServer.ForceEntitySpawn` path).
pub(crate) fn ambience_pin() -> Option<(crate::ambience::SkyEntityType, i32)> {
    static V: OnceLock<Option<(crate::ambience::SkyEntityType, i32)>> = OnceLock::new();
    *V.get_or_init(|| {
        let v = std::env::var("TR_AMBIENCE").ok()?;
        let mut it = v.split(',');
        let ty = it
            .next()
            .map(str::trim)
            .and_then(crate::ambience::parse_sky_entity_type);
        let seed = it
            .next()
            .map(str::trim)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(1);
        ty.map(|ty| (ty, seed))
    })
}

/// `TR_ARMOR=<set>`: the full early-metal set to equip at load.
pub(crate) fn armor_set() -> Option<[u16; 3]> {
    static V: OnceLock<Option<[u16; 3]>> = OnceLock::new();
    *V.get_or_init(|| {
        let v = std::env::var("TR_ARMOR").ok()?;
        parse_armor_set(&v)
    })
}

/// `TR_SOCIAL_ARMOR=<set>` (app/mod.rs: the `equip.armor[10..12]` fill):
/// the vanity/social armor column for the BUG-18 screenshot. Same four
/// early-metal triples as `TR_ARMOR`; `armor[10..12]` are the social armor
/// slots (`AchievementsHelper.cs:176,257`) whose draw override is
/// `Player.cs:36103-36105` (`GetEffectiveArmor(10..12)` in `PlayerFrame`).
pub(crate) fn social_armor_set() -> Option<[u16; 3]> {
    static V: OnceLock<Option<[u16; 3]>> = OnceLock::new();
    *V.get_or_init(|| {
        let v = std::env::var("TR_SOCIAL_ARMOR").ok()?;
        parse_armor_set(&v)
    })
}

/// `TR_DYE=k1,k2,...`: the dye slots filled positionally (garbage and 0 leave
/// the slot empty).
pub(crate) fn dye_kinds() -> [u16; 10] {
    static V: OnceLock<[u16; 10]> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_DYE")
            .map(|v| parse_tr_dye(&v))
            .unwrap_or([0u16; 10])
    })
}

/// `TR_DMOUNT=<kind>`: the mount-dye slot kind (garbage → 0).
pub(crate) fn misc_dye_mount() -> u16 {
    static V: OnceLock<u16> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_DMOUNT")
            .map(|v| parse_tr_dmount(&v))
            .unwrap_or(0)
    })
}

pin_flag! {
    /// `TR_REGEN`: regenerate the scratch world even when the file exists.
    regen,
    "TR_REGEN"
}

pin_num! {
    /// `TR_SEED=<n>`: the scratch-world generator seed.
    seed,
    "TR_SEED",
    u64
}

// --- load_world pins ---------------------------------------------------------

/// Parse a finite `f32` env pin: `NaN`/`±inf` are rejected (a13-193 —
/// `f32::clamp` passes `NaN` straight through, poisoning world state).
fn parse_finite_f32(raw: &str) -> Option<f32> {
    raw.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Parse a finite `f64` env pin: `NaN`/`±inf` are rejected, like the `f32` one.
fn parse_finite_f64(raw: &str) -> Option<f64> {
    raw.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Parse + clamp `TR_DAY` to `0..=1`; non-finite values are ignored.
fn parse_day_override(raw: &str) -> Option<f32> {
    parse_finite_f32(raw).map(|v| v.clamp(0.0, 1.0))
}

/// `TR_DAY=<0..1>` overrides the time of day: `0` = midnight, `0.5` = dawn
/// (day start), `1` = noon (`>= 0.5` is the day half, `< 0.5` the night half;
/// non-finite values are rejected, the rest clamps to `0..=1`). Both the
/// load-time world clock (`app/mod.rs`) and the sky clock
/// (`app/frame/draw.rs`) go through [`day_clock`]'s single `Main.time` mapping
/// (c0629).
pub(crate) fn day_override() -> Option<f32> {
    static V: OnceLock<Option<f32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_DAY")
            .ok()
            .and_then(|v| parse_day_override(&v))
    })
}

/// The one `TR_DAY` -> `Main.time` mapping: `d` in `0..=1` (`0` = midnight,
/// `0.5` = dawn/day start, `1` = noon) to `(day_time, time)` on the single
/// clock C# uses for both world logic and `DrawSunAndMoon` (`54000`-tick day,
/// `32400`-tick night; `Main.cs:64572-64576`, `Main.cs:66978/:66990`). Night
/// `[0, 0.5)` runs `16200..32400` (night tick 16200 = `32400/2` = midnight),
/// day `[0.5, 1]` runs `0..27000` (day tick 27000 = `54000/2` = noon);
/// monotonic in `d` inside each half and clamped to `0..=1`.
pub(crate) fn day_clock(d: f32) -> (bool, f64) {
    let d = d.clamp(0.0, 1.0) as f64;
    if d >= 0.5 {
        (true, (d - 0.5) * 54000.0)
    } else {
        (false, 16200.0 + d * 32400.0)
    }
}

/// Parse `TR_MOON`: only the `Main.moonPhase` domain `0..=7` is accepted
/// (out-of-range values are rejected, never masked — a13-196).
fn parse_moon_phase(raw: &str) -> Option<u8> {
    raw.parse::<u8>().ok().filter(|p| *p <= 7)
}

/// `TR_MOON=<0..7>` pins `Main.moonPhase` (the night light floor follows it);
/// values outside `0..=7` are ignored.
pub(crate) fn moon_phase() -> Option<u8> {
    static V: OnceLock<Option<u8>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_MOON")
            .ok()
            .and_then(|v| parse_moon_phase(&v))
    })
}

/// Parse `TR_TIME=<ticks>` / `TR_TIME=night:<ticks>` / `TR_TIME=day:<ticks>`
/// into `(day_time, ticks)`. Plain `<ticks>` keeps the day-window rule
/// (`day_time = t < 54000`); the `night:` / `day:` prefixes force the clock
/// half, so the night ticks 0..32400 (`day_time = false`, midnight 16200) are
/// expressible — plain `TR_TIME=20000` is forced to day, as is every t < 54000
/// (c2364). Non-finite values are rejected.
fn parse_time_pin(raw: &str) -> Option<(bool, f64)> {
    let v = raw.trim();
    if let Some(t) = v.strip_prefix("night:") {
        return parse_finite_f64(t.trim()).map(|t| (false, t));
    }
    if let Some(t) = v.strip_prefix("day:") {
        return parse_finite_f64(t.trim()).map(|t| (true, t));
    }
    parse_finite_f64(v).map(|t| (t < 54000.0, t))
}

/// `TR_TIME=<ticks>` (or `night:<ticks>` / `day:<ticks>`) pins the raw world
/// clock — the dawn/dusk windows the `TR_DAY` mapping cannot reach and, with
/// the `night:` selector, the night ticks 0..16200; non-finite values are
/// rejected.
pub(crate) fn time_pin() -> Option<(bool, f64)> {
    static V: OnceLock<Option<(bool, f64)>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_TIME")
            .ok()
            .and_then(|v| parse_time_pin(&v))
    })
}

/// Parse a boolean env pin value: explicit `1`/`true` arms it, so `=0`/garbage
/// stays off (the doc's `=1` contract).
fn parse_pin_bool(v: &str) -> bool {
    let v = v.trim();
    v == "1" || v.eq_ignore_ascii_case("true")
}

/// `TR_SUNDIAL=1` arms the dawn fast-forward at load — **live read**: the
/// DW-1.6 tests set and remove this var between `load_world` calls.
pub(crate) fn sundial_pin() -> bool {
    std::env::var("TR_SUNDIAL").is_ok_and(|v| parse_pin_bool(&v))
}

/// `TR_MOONDIAL=1` arms the dusk fast-forward at load — **live read** (see
/// [`sundial_pin`]).
pub(crate) fn moondial_pin() -> bool {
    std::env::var("TR_MOONDIAL").is_ok_and(|v| parse_pin_bool(&v))
}

// --- Diagnostics / atlas pins ------------------------------------------------

pin_flag! {
    /// `TR_DUMP_TILES`: dumps the near-spawn tile column histogram.
    dump_tiles,
    "TR_DUMP_TILES"
}

pin_num! {
    /// `TR_DUMP_X=<col>`: the dump window's column (defaults to the middle).
    dump_x,
    "TR_DUMP_X",
    i32
}

pin_num! {
    /// `TR_DUMP_Y=<row>`: the dump window's row (defaults below the spawn).
    dump_y,
    "TR_DUMP_Y",
    i32
}

pin_flag! {
    /// `TR_SCAN_WATER`: reports the liquid-window scan.
    scan_water,
    "TR_SCAN_WATER"
}

pin_flag! {
    /// `TR_SCAN_TORCH`: reports the torch-density window scan.
    scan_torch,
    "TR_SCAN_TORCH"
}

pin_flag! {
    /// `TR_SCAN_LIGHT`: reports the 40×40 window with the most self-lit tiles.
    scan_light,
    "TR_SCAN_LIGHT"
}

/// `TR_SCAN_Y=<a>,<b>`: the scan's row bounds (defaults to the whole world).
pub(crate) fn scan_y() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_SCAN_Y").ok().and_then(|v| parse_xy(&v)))
}

pin_flag! {
    /// `TR_CHECK_FRAMES`: warns about atlas frames with no user.
    check_frames,
    "TR_CHECK_FRAMES"
}

pin_str! {
    /// `TR_ATLAS_DUMP=<path>`: dumps the built atlas PNG.
    atlas_dump,
    "TR_ATLAS_DUMP"
}

// --- Per-frame sim / render pins --------------------------------------------

/// `TR_DAY` also freezes the clock: time-of-day advancement pauses. Derived
/// from the parsed [`day_override`] (c0630, like [`zoom_pinned`]), so an
/// unparsable `TR_DAY=abc` leaves the clock running instead of freezing it
/// with no day override applied.
pub(crate) fn day_pinned() -> bool {
    day_override().is_some()
}

pin_bool! {
    /// `TR_NOCACHE=1` disables D2 and G6, so benchmarks measure the full
    /// per-frame work instead of a cached scene. Also used to A/B the
    /// optimisations.
    no_cache,
    "TR_NOCACHE"
}

pin_bool! {
    /// `TR_NO_BG`: skips the whole background/parallax pass.
    no_bg,
    "TR_NO_BG"
}

/// `TR_NO_WALLS`: the wall pass runs unless this pin is set —
/// `std::env::var_os("TR_NO_WALLS").is_some()` (a set value, even an empty or
/// non-UTF-8 one, disables it).
pub(crate) fn walls_enabled() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var_os("TR_NO_WALLS").is_none())
}

pin_num! {
    /// `TR_WATER_STYLE=<n>`: pins the water style (capped at 14).
    water_style,
    "TR_WATER_STYLE",
    usize
}

/// `TR_LIGHT_AT=x,y`: log the light at one tile once (the one-shot guard
/// lives at the call site).
pub(crate) fn light_at() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_LIGHT_AT").ok().and_then(|v| parse_xy(&v)))
}

pin_bool! {
    /// `TR_DUMP_LIQUID`: per-frame dump of the liquid draw list near the camera.
    dump_liquid,
    "TR_DUMP_LIQUID"
}

pin_bool! {
    /// `TR_NO_LIQBACK`: skips the background liquid pass.
    no_liqback,
    "TR_NO_LIQBACK"
}

pin_bool! {
    /// `TR_NO_LIQFRONT`: skips the foreground liquid pass.
    no_liqfront,
    "TR_NO_LIQFRONT"
}

pin_bool! {
    /// `TR_NO_LIQBEHIND`: suppresses the per-tile water-behind-self quads.
    no_liqbehind,
    "TR_NO_LIQBEHIND"
}

pin_bool! {
    /// `TR_NO_FOLIAGE`: skips the tree foliage pass.
    no_foliage,
    "TR_NO_FOLIAGE"
}

pin_bool! {
    /// `TR_NO_WATERFALL`: skips the waterfall walk (and its light feed).
    no_waterfall,
    "TR_NO_WATERFALL"
}

pin_bool! {
    /// `TR_NO_SETTLE`: skips the world-load liquid settle
    /// (`IO/WorldFile.cs:750-776`, W4-g47) — the A/B escape hatch for the
    /// save/load round-trip pins and the liquid-staging captures.
    no_settle,
    "TR_NO_SETTLE"
}

pin_bool! {
    /// `TR_NO_WIND`: disables the sway counters (the walk itself stays).
    no_wind,
    "TR_NO_WIND"
}

/// `TR_WIND_FORCE=<speed>`: pins `windSpeedCurrent` (the sway and leaf
/// frequency strength); non-finite values are rejected (a13-193).
pub(crate) fn wind_force() -> Option<f32> {
    static V: OnceLock<Option<f32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_WIND_FORCE")
            .ok()
            .and_then(|v| parse_finite_f32(&v))
    })
}

/// `TR_HOLD=right,jump`: the deterministic held input pair (presence of the
/// substring decides each half).
pub(crate) fn hold_input() -> (bool, bool) {
    static V: OnceLock<(bool, bool)> = OnceLock::new();
    *V.get_or_init(|| {
        let v = std::env::var("TR_HOLD")
            .unwrap_or_default()
            .to_ascii_lowercase();
        (v.contains("right"), v.contains("jump"))
    })
}

/// A09-0352 — parse `TR_HOOK=<ProjectileID>`: a hook is a projectile id
/// (`u16`), so negative or `> u16::MAX` values are rejected instead of being
/// silently truncated by `as u16` (`Player.cs:6328` takes `item.shoot`, always
/// a valid projectile id).
fn parse_hook_type(v: &str) -> Option<u16> {
    u16::try_from(v.parse::<i32>().ok()?).ok()
}

/// `TR_HOOK=<ProjectileID>`: an explicit screenshot/test pin for the
/// grappling-hook projectile type. `None` (the default) means no hook is
/// granted out of thin air — `QuickGrapple` must find an equipped hook item
/// (`Player.QuickGrapple_GetItemToUse`, `Player.cs:6470-6489`), exactly like
/// the source's null-item return (`Player.cs:6306-6310`).
pub(crate) fn hook_type() -> Option<i32> {
    static V: OnceLock<Option<i32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_HOOK")
            .ok()
            .and_then(|v| parse_hook_type(&v))
            .map(i32::from)
    })
}

pin_flag! {
    /// `TR_CART`: pins the minecart mount (mounted idempotently, so a
    /// dismount re-mounts on the next tick).
    cart_pin,
    "TR_CART"
}

pin_bool! {
    /// `TR_HARDMODE=1`: runs the hardmode runner half once.
    hardmode_forced,
    "TR_HARDMODE"
}

pin_bool! {
    /// `TR_SHOW_INVISIBLE=1`: draws the invisible blocks/walls for A/B shots.
    show_invisible,
    "TR_SHOW_INVISIBLE"
}

pin_bool! {
    /// `TR_TILEPASS=1`: the g31 tile-pass union SHADOW attach
    /// (`render/tile_attach.rs`, UNION-CONTRACT-tilepass §8). Default OFF:
    /// the union's `draw_layer`/`post_draw_tiles` drivers + the g30
    /// registry + the g31 drains run over the SAME camera rect the fused
    /// pass draws, as PLANS ONLY (no extra pixels; the drain RNG stream
    /// is separate from `leaf_rng`, so the fused pass's rolls are
    /// untouched). The plans log per-pass counts under `TR_STATS`-style
    /// `log::info!` for the A/B; the pixel-binding merge (the fused loop
    /// split into the two `draw_layer` calls) is §8's script, NOT this
    /// gate. Unset = zero union code runs in the frame path.
    tilepass_shadow,
    "TR_TILEPASS"
}

/// `TR_NET_EDIT=tx,ty`: one client edit request at frame 90 (the round-trip
/// verification fixture).
pub(crate) fn net_edit() -> Option<(i32, i32)> {
    static V: OnceLock<Option<(i32, i32)>> = OnceLock::new();
    *V.get_or_init(|| std::env::var("TR_NET_EDIT").ok().and_then(|v| parse_xy(&v)))
}

pin_bool! {
    /// `TR_POST=1`: the post-pass debug capture.
    post_capture,
    "TR_POST"
}

pin_bool! {
    /// `TR_LAYER_TARGETS=1`: the S1-G-13 layer-target CONSUMERS — the draw
    /// passes render through the `RenderTargetFamily` (per-layer callbacks,
    /// the skyTarget bind and `Main.DrawCapture`'s chunk render) instead of
    /// the single cached world range. Default OFF: the fused frame path is
    /// frozen until the draw-pass-order A/B lands (ANALYSIS "The render-target
    /// family (S1-G-13)"). A harness gate, not a game rule.
    layer_targets,
    "TR_LAYER_TARGETS"
}

/// `TR_MOUSE=x,y`: the pinned logical pointer position, ignoring real cursor
/// motion, so screenshots can deterministically show the cursor and a hovered
/// item tooltip (like `TR_CAM`/`TR_DAY` do for the world).
pub(crate) fn mouse_pin() -> Option<Vec2> {
    static V: OnceLock<Option<Vec2>> = OnceLock::new();
    *V.get_or_init(|| parse_xy_f32(&std::env::var("TR_MOUSE").ok()?).map(|(x, y)| Vec2::new(x, y)))
}

/// True when a `TR_SHOT` capture runs without an explicit `TR_MOUSE` pin: the
/// OS pointer is then parked offscreen and `CursorMoved` is ignored, so two
/// runs of the same command produce SHA256-equal screenshots no matter where
/// the desktop mouse happens to be. The pointer is harness input, not scene
/// content; an explicit `TR_MOUSE` still wins (the cursor/tooltip shots).
/// **Live read** (c0631 / a13-194): `shot_set` is live so a flow test's late
/// `TR_SHOT` pin is seen; caching the derived bool latched the first
/// `App::new`'s `false` and left a later pinned run with `mouse_pos =
/// Vec2::ZERO` instead of the (-64, -64) park.
pub(crate) fn deterministic_pointer_park() -> bool {
    pointer_park(shot_set(), mouse_pin())
}

/// Pure core of [`deterministic_pointer_park`]: `TR_SHOT` present and no
/// explicit `TR_MOUSE` pin. Split out so the c0631 test checks the predicate
/// without mutating the process env (parallel tests read `TR_SHOT` without
/// `ENV_LOCK`).
fn pointer_park(shot_present: bool, mouse: Option<Vec2>) -> bool {
    shot_present && mouse.is_none()
}

/// `TR_SHOT` is set — a capture is pending, so the front-end flow skips the
/// menu. **Live read** (a19-env-2-3): a `pin_bool!` `OnceLock` here latched the
/// first reader's answer, so a flow test's late `TR_SHOT` pin was invisible to
/// the consumers that had already run (`ui/world_creation.rs`'s
/// `random_name_for_default`). Production sets the pin before start, so the
/// live read only changes the test-only case.
pub(crate) fn shot_set() -> bool {
    std::env::var_os("TR_SHOT").is_some()
}

pin_bool! {
    /// `TR_BOSS` is set — a boss fixture is placed beside the player.
    boss_set,
    "TR_BOSS"
}

/// `TR_BOSS=<boss>`: the boss fixture name (`golem`, `deerclops[,ai0]`,
/// `prime`, else the King Slime stand-in).
pub(crate) fn boss_mode() -> String {
    static V: OnceLock<String> = OnceLock::new();
    V.get_or_init(|| std::env::var("TR_BOSS").unwrap_or_default())
        .clone()
}

pin_str! {
    /// `TR_SLIME_AT=x[,x...]`: the dev slime-spawn columns.
    slime_at,
    "TR_SLIME_AT"
}

pin_str! {
    /// `TR_NPC=<kind>[,<kind>…]`: the humanoid-walker fixture names (the consumer
    /// maps the names).
    npc_names,
    "TR_NPC"
}

/// `TR_RAIN=<0..1.75>`: the forced rain strength at session start;
/// non-finite values are rejected (a13-193).
pub(crate) fn rain_forced() -> Option<f32> {
    static V: OnceLock<Option<f32>> = OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("TR_RAIN")
            .ok()
            .and_then(|v| parse_finite_f32(&v))
    })
}

pin_bool! {
    /// `TR_NO_WEATHER`: the session starts calm (no rain, no storm).
    no_weather,
    "TR_NO_WEATHER"
}

pin_num! {
    /// `TR_FOCUS=<index>`: the focused menu row (the keyboard nav's start).
    menu_focus,
    "TR_FOCUS",
    usize
}

pin_str! {
    /// `TR_PAGE=<page>`: the menu page name (`menu::page_from_name` decodes it).
    menu_page,
    "TR_PAGE"
}

/// `TR_FAKE_CHARS`/`TR_FAKE_WORLDS=<n>`: the screenshot lists' fake counts
/// (`save_list::list_players`/`list_worlds` prepend `Player n`/`World n`).
/// Keyed at runtime, so it keeps a live read.
pub(crate) fn fake_count(key: &str) -> usize {
    var_raw(key).and_then(|v| v.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c0626_numeric_tr_throw_pin_does_not_also_arm_the_legacy_shuriken() {
        // c0626 / a13-200: `TR_THROW=<kind>` pins `throw_kind` only; a numeric
        // value must not also set `dev_throw` (which would spawn a SHURIKEN
        // beside the pinned projectile, twice for `TR_THROW=3`).
        assert!(
            legacy_dev_throw(true, None),
            "legacy presence-only TR_THROW keeps the shuriken fixture"
        );
        assert!(
            !legacy_dev_throw(true, Some(974)),
            "numeric pin: only the pinned projectile kind spawns"
        );
        assert!(
            !legacy_dev_throw(true, Some(3)),
            "TR_THROW=3 spawns the shuriken once, not twice"
        );
        assert!(!legacy_dev_throw(false, None), "unset pin is off");
        assert!(!legacy_dev_throw(false, Some(206)));
    }

    #[test]
    fn c0629_float_pins_reject_non_finite_and_day_clamps() {
        // a13-193: `NaN`/`±inf` are rejected before any clamp can pass them on.
        assert_eq!(parse_finite_f32("NaN"), None);
        assert_eq!(parse_finite_f32("inf"), None);
        assert_eq!(parse_finite_f32("-inf"), None);
        assert_eq!(parse_finite_f32("1.25"), Some(1.25));
        assert_eq!(parse_finite_f64("NaN"), None);
        assert_eq!(parse_finite_f64("inf"), None);
        assert_eq!(parse_finite_f64("-inf"), None);
        assert_eq!(parse_finite_f64("1234.5"), Some(1234.5));
        assert_eq!(parse_day_override("NaN"), None);
        assert_eq!(parse_day_override("inf"), None);
        assert_eq!(parse_day_override("2.5"), Some(1.0));
        assert_eq!(parse_day_override("-1"), Some(0.0));
        assert_eq!(parse_day_override("0.25"), Some(0.25));
        assert_eq!(parse_day_override("abc"), None);
    }

    #[test]
    fn c0629_moon_phase_is_range_checked_to_zero_through_seven() {
        // a13-196: 0..=7 is the whole `Main.moonPhase` domain; 8..=255 are
        // rejected instead of silently masked (`p & 7`).
        assert_eq!(parse_moon_phase("0"), Some(0));
        assert_eq!(parse_moon_phase("7"), Some(7));
        assert_eq!(parse_moon_phase("8"), None);
        assert_eq!(parse_moon_phase("255"), None);
        assert_eq!(parse_moon_phase("256"), None);
        assert_eq!(parse_moon_phase("-1"), None);
        assert_eq!(parse_moon_phase("x"), None);
    }

    #[test]
    fn c0624_cam_parse_rejects_garbage_so_the_presence_pin_stays_off() {
        // a13-202: `cam_set()`/`pan_set()` derive from the parsed value
        // (like `zoom_pinned`), so an unparsable `TR_CAM=abc` behaves like
        // unset instead of pinning the camera at the world centre.
        assert_eq!(parse_xy_f32("1.5,2.5"), Some((1.5, 2.5)));
        assert_eq!(parse_xy_f32(" 1, 2 "), Some((1.0, 2.0)));
        assert_eq!(parse_xy_f32("1,2,3"), Some((1.0, 2.0)));
        assert_eq!(parse_xy_f32("abc"), None);
        assert_eq!(parse_xy_f32("1"), None);
        assert_eq!(parse_xy_f32("1,abc"), None);
        assert_eq!(parse_xy_f32("NaN,1"), None);
        assert_eq!(parse_xy_f32("1,inf"), None);
        assert_eq!(parse_xy_f32("-inf,1"), None);
    }

    #[test]
    fn c0629_day_clock_is_one_monotonic_main_time_mapping() {
        // c0629: TR_DAY maps to the single Main.time clock (0 = midnight,
        // 0.5 = dawn/day start, 1 = noon) shared by the world and the sky.
        assert_eq!(day_clock(0.0), (false, 16200.0));
        assert_eq!(day_clock(0.25), (false, 24300.0));
        assert_eq!(day_clock(0.5), (true, 0.0));
        assert_eq!(day_clock(0.75), (true, 13500.0));
        assert_eq!(day_clock(1.0), (true, 27000.0));
        assert_eq!(day_clock(-1.0), (false, 16200.0));
        assert_eq!(day_clock(2.0), (true, 27000.0));
    }

    #[test]
    fn c2364_time_pin_reaches_night_ticks_with_the_night_selector() {
        // c2364: plain ticks keep the day-window rule; `night:`/`day:` force
        // the clock half so night ticks 0..16200 become expressible.
        assert_eq!(parse_time_pin("20000"), Some((true, 20000.0)));
        assert_eq!(parse_time_pin("43200"), Some((true, 43200.0)));
        assert_eq!(parse_time_pin("night:20000"), Some((false, 20000.0)));
        assert_eq!(parse_time_pin("night:0"), Some((false, 0.0)));
        assert_eq!(parse_time_pin("day: 13500 "), Some((true, 13500.0)));
        assert_eq!(parse_time_pin("night:NaN"), None);
        assert_eq!(parse_time_pin("inf"), None);
        assert_eq!(parse_time_pin("abc"), None);
    }

    #[test]
    fn c5490_dial_pins_require_truthy_value() {
        // c5490: the doc promises `=1`; `=0`/garbage no longer arms the dials.
        assert!(parse_pin_bool("1"));
        assert!(parse_pin_bool("true"));
        assert!(parse_pin_bool("TRUE"));
        assert!(!parse_pin_bool("0"));
        assert!(!parse_pin_bool("false"));
        assert!(!parse_pin_bool("abc"));
        assert!(!parse_pin_bool(""));
    }

    #[test]
    fn c0625_wing_ids_clamp_to_the_wing_stats_table() {
        // a13-204: ArmorIDs.Wing.Count = 52 (`ArmorIDs.cs:2102`), so
        // `Initializers/WingStatsInitializer.cs:10` sizes the `Stats` array to 52
        // (`:62` assigns it) and `Player.GetWingStats` (`Player.cs:14428`) accepts 1..=51.
        assert_eq!(clamp_wing_id(-1), 0);
        assert_eq!(clamp_wing_id(0), 0);
        assert_eq!(clamp_wing_id(50), 50);
        assert_eq!(clamp_wing_id(51), 51);
        assert_eq!(clamp_wing_id(100), 51);
        // The saturated id lands on a real 150/7 wing
        // (`Initializers/WingStatsInitializer.cs:61`: 47..=51 share the 150/7 chain), not
        // on `wing_stats`'s zeroed default arm.
        assert_eq!(crate::player::Player::wing_stats(clamp_wing_id(100)).0, 150);
        assert_eq!(crate::player::Player::wing_stats(clamp_wing_id(50)).0, 150);
    }

    #[test]
    fn c0630_unparsable_day_has_no_pinned_override() {
        // a13-192: `day_pinned()` = `day_override().is_some()`, so the same
        // parse that rejects `TR_DAY=abc` also keeps the clock advancing.
        assert_eq!(parse_day_override("abc"), None);
        assert_eq!(parse_day_override("NaN"), None);
        assert!(parse_day_override("0.5").is_some());
    }

    #[test]
    fn c0631_deterministic_pointer_park_reads_tr_shot_live() {
        // c0631 / a13-194 / c5497: `deterministic_pointer_park` is a pure
        // predicate of the live `shot_set()` and the `mouse_pin()` (no
        // `OnceLock`), so a flow test's late `TR_SHOT` pin is seen by a
        // later `App::new` (mouse_pos (-64,-64) instead of Vec2::ZERO).
        // Tested without mutating the process env: parallel tests read
        // `TR_SHOT` without holding `ENV_LOCK`.
        assert!(
            !pointer_park(false, None),
            "no TR_SHOT: the pointer is never parked"
        );
        assert!(
            pointer_park(true, None),
            "TR_SHOT with no TR_MOUSE: the pointer parks offscreen"
        );
        assert!(
            !pointer_park(true, Some(Vec2::new(1.0, 2.0))),
            "an explicit TR_MOUSE wins over the park"
        );
        assert!(!pointer_park(false, Some(Vec2::new(1.0, 2.0))));
        // Live read: the derived bool tracks the live `TR_SHOT`/`TR_MOUSE`
        // readers (no cached OnceLock in between).
        assert_eq!(
            deterministic_pointer_park(),
            shot_set() && mouse_pin().is_none()
        );
    }

    /// A09-0351 — `-j host -pass` (empty value) is still a present `-pass`
    /// (`TryParameter` returns "", `LaunchInitializer.cs:225-238`), so
    /// `Main.autoPass` answers `37` without the password page.
    #[test]
    fn a09_0351_launch_auto_pass_needs_present_pass_with_join() {
        let armed = LaunchParams {
            join: Some("127.0.0.1:7777".into()),
            password: String::new(),
            password_present: true,
            host: None,
        };
        assert!(armed.auto_pass(), "`-j host -pass` auto-answers with \"\"");
        let no_pass = LaunchParams {
            join: Some("127.0.0.1:7777".into()),
            password: String::new(),
            password_present: false,
            host: None,
        };
        assert!(!no_pass.auto_pass(), "`-j host` alone opens the page");
        let no_join = LaunchParams {
            join: None,
            password: "pw".into(),
            password_present: true,
            host: None,
        };
        assert!(!no_join.auto_pass(), "no launch auto-join target");
    }

    /// A09-0352 — `TR_HOOK` rejects ids outside `u16` instead of truncating.
    #[test]
    fn a09_0352_hook_pin_rejects_ids_outside_u16() {
        assert_eq!(parse_hook_type("250"), Some(250));
        assert_eq!(parse_hook_type("65535"), Some(65535));
        assert_eq!(parse_hook_type("65537"), None, "would truncate to 1");
        assert_eq!(parse_hook_type("-1"), None, "would truncate to 65535");
        assert_eq!(parse_hook_type("abc"), None);
    }
}
