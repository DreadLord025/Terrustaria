//! Player mounts: the `MountData` data table, the mount instance state and the
//! equip/dismount core — `Mount.cs` (`MountData` :129-266, instance state
//! :325-383, `Reset` :680-699, per-type setup :701-2572, accessors :453-657,
//! `JumpHeight`/`JumpSpeed` :2815-2863, `CanFly` :2865-2884, `SetMount`
//! :6269-6379, `Dismount` :6214-6267, `CheckMountBuff` :5341-5347).
//!
//! The vanilla design keeps one static `MountData` per id plus a `Mount`
//! instance on the player whose accessors encode per-type overrides; the port
//! mirrors that split: this module owns the data rows and the pure state, the
//! `impl Player` blocks at the bottom wire it into the fixed step (the
//! per-tick block is `Player.cs:26623-26688`).
//!
//! Scope (M2-MOUNT-1..4): all the vanilla `MountData` rows — the ground
//! mounts, the hover/flyer rows (M2-MOUNT-2) and the 27 minecart rows
//! (`SetAsMinecart` `Mount.cs:2752-2804`, SuperCart — M2-MOUNT-3) — plus the
//! state/equip core and the Scutlix (9) / Santank (46) / Drill (8)
//! self-contained ability halves. Out of scope: the net sync (msg 13 — no
//! multiplayer), the draw path (Phase 5 of the plan) and the `UseDrill` mining
//! write (`Mount.cs:3071-3191`).
//!
//! W4-d8 DOC-SWEEP (3)/(4) exception: the Scutlix (9) ability's
//! SELF-CONTAINED half is ported here — `AimAbility`'s head aim
//! (`Mount.cs:5406-5487`), `UseAbility`'s two-beam fire (`:3271-3303`),
//! `ClampToDeadZone` (`:5362-5399`), the eye-offset table (`:1403-1426`),
//! `StopAbilityCharge` (`:2934-2943`) and the remote charge/active flag
//! writes — the 441/453 crosshair AI (`Projectile.cs:30621-30670`) calls
//! them.
//!
//! W4-d8 FINAL-PHASE (1) exception: the Drill (8) ability's SELF-CONTAINED
//! half is ported here too — the `DrillMountData` payload (`:36-58`),
//! `UpdateDrill`'s cooldown tick + diode lerp (`:3048-3069`), `AimAbility`'s
//! Drill case (`:5533-5562`, the diode target + wrap + crosshair pin), the
//! `UseAbility` toggle + 453 spawn tuple (`:3330-3355`) and the
//! `UpdateEffects` no-crosshair clear (`:5074-5078`). The mining WRITE
//! (`UseDrill` `:3071-3191` — `PickTile`/`PickWall`/`Tile.SmoothSlope`/
//! `Hurt`/dust) stays M2-MOUNT-4: the writes are App-level seams (the
//! split-contract doc, `docs/research/226`, renumbered from 97 per
//! registry-150). W4-d8 RETIRE (1): the
//! `Tile.SmoothSlope` blocker is CLOSED — `edit::smooth_slope{,_one}`
//! (`Tile.cs:792-865`) landed in `tr-core/src/edit/hammer.rs`; the write
//! half now only owes the App seams + the press wiring. The Santank (46)
//! ability stays M2-MOUNT-4.
//! M2-MOUNT-4 (W4-c14) adds the two projectile abilities — the Scutlix (9)
//! laser pair and the Santank (46) missile/gift barrage: `UseAbility`
//! (`Mount.cs:3267-3356` cases 9/46), `AimAbility` (`:5401-5566`),
//! `ClampToDeadZone` (`:5362-5399`), `StopAbilityCharge` (`:2934-2943`),
//! `ResetHeadPosition` (`:5349-5360`) and the auto-fire target scan
//! (`UpdateEffects` case 9/46, `:4943-5012`, driven from
//! `Player::update_mount_ability`). The Drill (8) mining WRITE (`UseDrill`)
//! stays M2-MOUNT-4; its self-contained half is ported above (W4-d8
//! FINAL-PHASE (1)).
//! The `AimAbility` eye-glow `Lighting.AddLight` heads are the light lane's.

use glam::Vec2;

/// `Mount.MountData` frame-set triple (`Mount.cs:207-249`): start/count/delay
/// (+ `idleFrameLoop` :237). A `count` of 0 means the set is unused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FrameSet {
    pub start: i32,
    pub count: i32,
    pub delay: i32,
    pub loops: bool,
}

/// `Mount.FrameStanding..FrameDashing` (`Mount.cs:277-287`).
pub(crate) const FRAME_STANDING: i32 = 0;
pub(crate) const FRAME_RUNNING: i32 = 1;
pub(crate) const FRAME_IN_AIR: i32 = 2;
pub(crate) const FRAME_FLYING: i32 = 3;
pub(crate) const FRAME_SWIMMING: i32 = 4;
pub(crate) const FRAME_DASHING: i32 = 5;

/// `Mount.DrillBeam` (`Mount.cs:20-34`) — one of the Drill's eight mining
/// beams. `cur_tile_target` is the `Point16` the beam is latched onto
/// (`(-1, -1)` = `Point16.NegativeOne`, no target); `cooldown` counts down
/// one per `UpdateDrill` tick and gates the beam's next pick; `last_purpose`
/// records whether the last hit was a block (0) or a wall (1) — the
/// smart-cursor scans skip a cell another beam already holds for the SAME
/// purpose (`Mount.cs:3212`/`:3249`). W4-d8 FINAL-PHASE (1): the beam STATE
/// is ported (the cooldown tick + the target latch the crosshair aim and
/// the mining write read); the `UseDrill` pick that ASSIGNS the target is
/// the M2-MOUNT-4 write half.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DrillBeam {
    pub cur_tile_target: (i32, i32),
    pub cooldown: i32,
    pub last_purpose: i32,
}

impl Default for DrillBeam {
    /// `DrillBeam()` (`Mount.cs:28-33`): no target, cooldown 0, purpose 0.
    fn default() -> Self {
        DrillBeam { cur_tile_target: (-1, -1), cooldown: 0, last_purpose: 0 }
    }
}

/// `Mount.DrillMountData` (`Mount.cs:36-58`) — the Drill's (8)
/// `_mountSpecificData` payload. `SetMount` news it fresh (`:6361-6364`):
/// eight default beams, all rotations 0, `beamCooldown` 0, crosshair unset.
/// W4-d8 FINAL-PHASE (1): the payload is ported as the self-contained
/// ability state — the diode rotation the `AimAbility` Drill case writes
/// (`:5533-5562`) and `UpdateDrill` lerps (`:3064`), the beam cooldowns
/// `UpdateDrill` ticks (`:3051-3063`), the `beamCooldown` gate and the
/// `crosshairPosition` the remote smart-cursor reads (`:3195`/`:3231`).
/// `outerRingRotation` (`:42`) is the DRAW's ring spin: `Mount.Hover`
/// advances it by `velocity.X / 80` with the ±π wrap (`Mount.cs:3545-3556`,
/// ported in [`MountState::hover_tail`], F016 c0797) and `Draw` reads it
/// (`:5879`). Until the player hover caller invokes `hover_tail` the value
/// stays 0 (cross-file follow-up).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrillMountData {
    pub diode_rotation_target: f32,
    pub diode_rotation: f32,
    pub outer_ring_rotation: f32,
    pub beams: [DrillBeam; 8],
    pub beam_cooldown: i32,
    pub crosshair_position: Vec2,
}

impl Default for DrillMountData {
    /// `DrillMountData()` (`Mount.cs:50-57`): eight fresh beams, the float
    /// fields default 0, `crosshairPosition` default `Vector2.Zero`.
    fn default() -> Self {
        DrillMountData {
            diode_rotation_target: 0.0,
            diode_rotation: 0.0,
            outer_ring_rotation: 0.0,
            beams: [DrillBeam::default(); 8],
            beam_cooldown: 0,
            crosshair_position: Vec2::ZERO,
        }
    }
}

/// The outputs of [`MountState::hover_tail`] (`Mount.cs:3516-3569`): the
/// player-side writes the caller applies after [`MountState::hover_integrate_ex`]
/// (`player.rs` cross-file follow-up, F016 c0797).
#[allow(dead_code)] // F016 c0797 seam: applied by the player.rs hover caller (cross-file)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HoverTail {
    /// `mountedPlayer.fullRotation = ...` (`:3530`/`:3544`/`:3567`).
    pub full_rotation: Option<f32>,
    /// `mountedPlayer.fullRotationOrigin = ...` (`:3568`, type 23 only).
    pub full_rotation_origin: Option<(f32, f32)>,
    /// `Lighting.AddLight(tileX, tileY, r, g, b)` (`:3529`, type 7 only).
    pub light: Option<(i32, i32, f32, f32, f32)>,
}


/// The static per-type row — `Mount.MountData` (`Mount.cs:129-266`). Fields the
/// framework does not consume yet (ability charges, minecart rails) are carried
/// so later tasks fill behaviour without reshaping the table. Texture sheets
/// are named content files (resolved by the atlas at draw time); an empty name
/// is the `Asset<Texture2D>.Empty` default.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MountData {
    /// Port-added: the `MountID` this row fills (vanilla keys the rows by
    /// array index in `Mount.mounts`).
    pub id: i32,
    /// `MountData.buff` (:163) — the buff that keeps the mount alive.
    pub buff: i32,
    /// `heightBoost` (:161) — the player grows to `42 + heightBoost`.
    pub height_boost: i32,
    /// `flightTimeMax` (:165); 0 = the mount cannot fly (`CanFly` :2865-2884).
    pub flight_time_max: i32,
    pub uses_hover: bool,
    /// `MountData.emitsLight` (`Mount.cs:261`) — the row adds its
    /// `lightColor` to the tile light every tick (`Mount.cs:3662-3666`).
    pub emits_light: bool,
    /// `MountData.lightColor` (`Mount.cs:259`) — the RGB the row emits.
    pub light_color: (f32, f32, f32),
    pub run_speed: f32,
    pub dash_speed: f32,
    pub swim_speed: f32,
    pub acceleration: f32,
    pub jump_speed: f32,
    pub jump_height: i32,
    /// `fallDamage` (:181) — the fall-damage multiplier; the C# default is 0.
    pub fall_damage: f32,
    pub extra_fall: i32,
    pub fatigue_max: i32,
    /// `constantJump` (:187) — auto-jump while held (`Mount.AutoJump` :518).
    pub constant_jump: bool,
    pub block_extra_jumps: bool,
    pub ability_charge_max: i32,
    pub ability_cooldown: i32,
    pub ability_duration: i32,
    pub walking_grace_time_max: i32,
    pub dismounts_on_item_use: bool,
    pub spawn_dust: i32,
    pub spawn_dust_no_gravity: bool,
    pub total_frames: i32,
    pub standing: FrameSet,
    pub running: FrameSet,
    pub flying: FrameSet,
    pub in_air: FrameSet,
    pub idle: FrameSet,
    pub swim: FrameSet,
    pub dashing: FrameSet,
    pub minecart: bool,
    pub can_ride_minecart_tracks: bool,
    pub can_use_wings: bool,
    pub movement_stats_are_additive: bool,
    pub back_sheet: &'static str,
    /// `MountData.backTextureExtra` (`Mount.cs:135`) — the second back strip
    /// (the C#'s draw type 1, `Mount.cs:5582-5585`). The port's mount renderer
    /// draws the back and front strips only (draw types 0 and 2); the field
    /// carries the row's data like `front_extra_sheet` does.
    pub back_extra_sheet: &'static str,
    /// `MountData.backTextureGlow` (`Mount.cs:133`) — the glow strip over the
    /// back texture. S1-L-8b: the data field exists; the draw pass that
    /// consumes it is still unported (the renderer draws back/front only).
    pub back_glow_sheet: &'static str,
    /// `MountData.backTextureExtraGlow` (`Mount.cs:137`) — no row sets it
    /// (the Drill's Initialize writes `Asset<Texture2D>.Empty`, `:1330`);
    /// carried so the slot mapping stays complete.
    pub back_extra_glow_sheet: &'static str,
    pub front_sheet: &'static str,
    /// `MountData.frontTextureGlow` (`Mount.cs:141`) — the glow strip over
    /// the front texture (the Drill seat, the mech cart, the Bat, the shroom
    /// cart). Data only until the glow draw pass lands (S1-L-8b).
    pub front_glow_sheet: &'static str,
    pub front_extra_sheet: &'static str,
    /// `MountData.frontTextureExtraGlow` (`Mount.cs:145`) — the Drill diode's
    /// glow (`Mount.cs:1334`). Data only (S1-L-8b).
    pub front_extra_glow_sheet: &'static str,
    pub x_offset: i32,
    pub y_offset: i32,
    /// `playerYOffsets[totalFrames]` (:155) — per-frame player draw offset.
    pub player_y_offsets: &'static [i32],
    pub body_frame: i32,
    pub player_head_offset: i32,
    pub player_x_offset: i32,
    /// `MountData.delegations.PlayerSize` (`Mount.cs:116`) — the three
    /// transformation rows override the mounted hitbox size: Rat 55 → 14×14
    /// (`DelegateMethods.Mount.RatPlayerSize`, `DelegateMethods.cs:191-195`,
    /// wired `Mount.cs:2371`), Bat 56 → 20×18 (`BatPlayerSize`,
    /// `DelegateMethods.cs:165-169`, `Mount.cs:2426`), Pixie 61 → 8×14
    /// (`PixiePlayerSize`, `DelegateMethods.cs:171-175`, `Mount.cs:2489`).
    /// `None` = no delegate (the `42 + heightBoost` growth, `Mount.cs:6337-6350`).
    pub player_size_override: Option<(f32, f32)>,
}

/// The `MountData` field defaults (C# initializer values, `Mount.cs:129-266`):
/// everything zero/false. Rows only override what `Initialize` sets.
const BASE: MountData = MountData {
    id: 0,
    buff: 0,
    height_boost: 0,
    flight_time_max: 0,
    uses_hover: false,
    emits_light: false,
    // `MountData.lightColor = Vector3.One` (`Mount.cs:259`) — the C# default
    // is white, not zero (S1-L-8b). Only the three `emitsLight` rows override
    // it (Drill `:1294`, SpookyWood `:1956`, LavaShark `:2164`).
    light_color: (1.0, 1.0, 1.0),
    run_speed: 0.0,
    dash_speed: 0.0,
    swim_speed: 0.0,
    acceleration: 0.0,
    jump_speed: 0.0,
    jump_height: 0,
    fall_damage: 0.0,
    extra_fall: 0,
    fatigue_max: 0,
    constant_jump: false,
    block_extra_jumps: false,
    ability_charge_max: 0,
    ability_cooldown: 0,
    ability_duration: 0,
    walking_grace_time_max: 0,
    dismounts_on_item_use: false,
    spawn_dust: 0,
    spawn_dust_no_gravity: false,
    total_frames: 0,
    standing: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    flying: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    in_air: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    idle: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    swim: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    dashing: FrameSet {
        start: 0,
        count: 0,
        delay: 0,
        loops: false,
    },
    minecart: false,
    can_ride_minecart_tracks: false,
    can_use_wings: false,
    movement_stats_are_additive: false,
    back_sheet: "",
    back_extra_sheet: "",
    back_glow_sheet: "",
    back_extra_glow_sheet: "",
    front_sheet: "",
    front_glow_sheet: "",
    front_extra_sheet: "",
    front_extra_glow_sheet: "",
    x_offset: 0,
    y_offset: 0,
    player_y_offsets: &[],
    body_frame: 0,
    player_head_offset: 0,
    player_x_offset: 0,
    // `MountDelegatesData.PlayerSize` defaults to null (`Mount.cs:116`).
    player_size_override: None,
};

// -- Per-type rows (Mount.Initialize, `Mount.cs:701-2572`) -------------------

/// 0 Rudolph (`Mount.cs:705-756`): partial flight, `flightTimeMax` 160.
static RUDOLPH_Y_OFFSETS: [i32; 12] = [30, 32, 30, 30, 30, 30, 30, 30, 30, 30, 30, 32];
const RUDOLPH: MountData = MountData {
    id: 0,
    buff: 90,
    height_boost: 20,
    flight_time_max: 160,
    run_speed: 5.5,
    dash_speed: 12.0,
    acceleration: 0.09,
    jump_height: 17,
    jump_speed: 5.31,
    spawn_dust: 57,
    total_frames: 12,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 6,
        count: 6,
        delay: 12,
        loops: false,
    },
    flying: FrameSet {
        start: 6,
        count: 6,
        delay: 6,
        loops: false,
    },
    in_air: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    idle: FrameSet {
        start: 2,
        count: 4,
        delay: 30,
        loops: true,
    },
    swim: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Rudolph_0",
    front_sheet: "Rudolph_1",
    front_extra_sheet: "Rudolph_2",
    x_offset: 13,
    y_offset: -7,
    player_y_offsets: &RUDOLPH_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 22,
    ..BASE
};

/// 1 Bunny (`Mount.cs:810-864`): the fall-damage nullify is `Player.cs:25496-25499`.
static BUNNY_Y_OFFSETS: [i32; 7] = [14, 14, 16, 18, 22, 22, 14];
const BUNNY: MountData = MountData {
    id: 1,
    buff: 128,
    height_boost: 20,
    fall_damage: 0.8,
    run_speed: 4.0,
    dash_speed: 7.8,
    acceleration: 0.13,
    jump_height: 15,
    jump_speed: 5.01,
    spawn_dust: 15,
    total_frames: 7,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 7,
        delay: 12,
        loops: false,
    },
    flying: FrameSet {
        start: 1,
        count: 6,
        delay: 6,
        loops: false,
    },
    in_air: FrameSet {
        start: 5,
        count: 1,
        delay: 12,
        loops: false,
    },
    // `swimFrame* = inAirFrame*` (`Mount.cs:853-855`) — S1-L-8b.
    swim: FrameSet {
        start: 5,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Mount_Bunny",
    x_offset: 1,
    y_offset: 4,
    player_y_offsets: &BUNNY_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 22,
    ..BASE
};

/// 3 Slime (`Mount.cs:865-916`): constant-jump bouncer; wet-slime handling is
/// `Player.cs:28161-28186` (`wetSlime = 30` at :28179-28186; the wetSlime gate
/// is :20799-20803, hyper-jump gate :4115) (M2-MOUNT-2).
static SLIME_Y_OFFSETS: [i32; 4] = [20, 22, 20, 18];
const SLIME: MountData = MountData {
    id: 3,
    buff: 130,
    height_boost: 20,
    fall_damage: 0.5,
    extra_fall: 10,
    run_speed: 4.0,
    dash_speed: 4.0,
    acceleration: 0.18,
    jump_height: 12,
    jump_speed: 8.25,
    constant_jump: true,
    spawn_dust: 56,
    total_frames: 4,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 4,
        delay: 12,
        loops: false,
    },
    in_air: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Mount_Slime",
    x_offset: 1,
    y_offset: 11,
    player_y_offsets: &SLIME_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 22,
    ..BASE
};

/// 9 Scutlix (`Mount.cs:1347-1426`): `8/8/0.4`; the aiming projectile ability
/// is M2-MOUNT-4 (the ability fields are already in the row). The decompile
/// asserts the frame size 45x54 (`:1414-1422`).
static SCUTLIX_Y_OFFSETS: [i32; 12] = [16; 12];

/// `Mount.scutlixTextureSize` (`Mount.cs:1414`) — the Scutlix half-box the
/// dead-zone clamp reads (`ClampToDeadZone` `:5368-5371` takes `.Y` as the
/// Y half-extent and `.X` as the X). The decompile's `:1414-1422` assert
/// pins it to the actual frame size (45x54).
pub(crate) const SCUTLIX_TEXTURE_SIZE: Vec2 = Vec2::new(45.0, 54.0);

/// `Mount.scutlixEyePositions` (`Mount.cs:1403-1426`): the 10-entry eye pair
/// table, MINUS `scutlixTextureSize` (45, 54) per the `:1423-1426` loop —
/// `UseAbility` case 9 (`:3284-3294`) and `AimAbility` case 9 (`:5406-5424`)
/// index it by `(frameExtra - 6) * 2` (the 6-10 aim bands). The raw rows are
/// (60,2) (70,6) (68,6) (76,12) (80,10) (84,18) (74,20) (76,24) (70,34)
/// (76,34); each subtracts (45,54).
pub(crate) const SCUTLIX_EYE_POSITIONS: [Vec2; 10] = [
    Vec2::new(15.0, -52.0),
    Vec2::new(25.0, -48.0),
    Vec2::new(23.0, -48.0),
    Vec2::new(31.0, -42.0),
    Vec2::new(35.0, -44.0),
    Vec2::new(39.0, -36.0),
    Vec2::new(29.0, -34.0),
    Vec2::new(31.0, -30.0),
    Vec2::new(25.0, -20.0),
    Vec2::new(31.0, -20.0),
];

const SCUTLIX: MountData = MountData {
    id: 9,
    buff: 143,
    height_boost: 16,
    fall_damage: 0.0,
    ability_charge_max: 40,
    ability_cooldown: 20,
    ability_duration: 0,
    run_speed: 8.0,
    dash_speed: 8.0,
    acceleration: 0.4,
    jump_height: 22,
    jump_speed: 10.01,
    block_extra_jumps: false,
    spawn_dust: 15,
    total_frames: 12,
    standing: FrameSet {
        start: 6,
        count: 6,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 6,
        delay: 12,
        loops: false,
    },
    flying: FrameSet {
        start: 0,
        count: 0,
        delay: 12,
        loops: false,
    },
    in_air: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    idle: FrameSet {
        start: 6,
        count: 0,
        delay: 12,
        loops: true,
    },
    swim: FrameSet {
        start: 0,
        count: 0,
        delay: 12,
        loops: false,
    },
    // `TextureAssets.ScutlixMount[0..2]` — the [1]/[2] sheet names are verified
    // against the atlas in the draw phase.
    back_sheet: "Mount_Scutlix",
    front_sheet: "Mount_ScutlixEyes",
    front_extra_sheet: "Mount_ScutlixEyeGlow",
    x_offset: 1,
    y_offset: 6,
    player_y_offsets: &SCUTLIX_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 18,
    ..BASE
};

/// 10 Unicorn (`Mount.cs:1427-1487`): the atlas "4/12/0.3" ground dasher.
static UNICORN_Y_OFFSETS: [i32; 16] = [
    28, 28, 28, 30, 30, 28, 28, 30, 30, 28, 28, 28, 30, 30, 28, 32,
];
const UNICORN: MountData = MountData {
    id: 10,
    buff: 162,
    height_boost: 34,
    fall_damage: 0.2,
    run_speed: 4.0,
    dash_speed: 12.0,
    acceleration: 0.3,
    jump_height: 10,
    jump_speed: 8.01,
    spawn_dust: 15,
    total_frames: 16,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 1,
        count: 7,
        delay: 15,
        loops: false,
    },
    dashing: FrameSet {
        start: 9,
        count: 6,
        delay: 40,
        loops: false,
    },
    flying: FrameSet {
        start: 1,
        count: 6,
        delay: 6,
        loops: false,
    },
    in_air: FrameSet {
        start: 15,
        count: 1,
        delay: 12,
        loops: false,
    },
    // `swimFrame* = inAirFrame*` (`Mount.cs:1476-1478`) — S1-L-8b.
    swim: FrameSet {
        start: 15,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Mount_Unicorn",
    x_offset: 5,
    y_offset: 1,
    player_y_offsets: &UNICORN_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 34,
    ..BASE
};

/// 14 Basilisk (`Mount.cs:1648-1697`): `dashSpeed` is never set in Initialize
/// (stays the 0 default) — verified against this decompile.
static BASILISK_Y_OFFSETS: [i32; 8] = [8, 10, 8, 10, 8, 8, 10, 8];
const BASILISK: MountData = MountData {
    id: 14,
    buff: 193,
    height_boost: 6,
    fall_damage: 0.2,
    run_speed: 8.0,
    acceleration: 0.25,
    jump_height: 20,
    jump_speed: 8.01,
    spawn_dust: 15,
    total_frames: 8,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 2,
        count: 6,
        delay: 30,
        loops: false,
    },
    in_air: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    // `swimFrame* = inAirFrame*` (`Mount.cs:1686-1688`) — S1-L-8b.
    swim: FrameSet {
        start: 1,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Mount_Basilisk",
    x_offset: 4,
    y_offset: 8,
    player_y_offsets: &BASILISK_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 10,
    ..BASE
};

/// 40/41/42 horses via `SetAsHorse` (`Mount.cs:2612-2673`, rows :1848-1855):
/// the atlas "3/9/0.25"; buffs 275/276/277.
static HORSE_Y_OFFSETS: [i32; 16] = [
    28, 28, 28, 30, 30, 28, 28, 30, 30, 28, 28, 28, 30, 30, 28, 32,
];
const fn horse(id: i32, buff: i32, back_sheet: &'static str) -> MountData {
    MountData {
        id,
        buff,
        height_boost: 34,
        fall_damage: 0.5,
        run_speed: 3.0,
        dash_speed: 9.0,
        acceleration: 0.25,
        jump_height: 6,
        jump_speed: 7.01,
        spawn_dust: 3,
        total_frames: 16,
        standing: FrameSet {
            start: 0,
            count: 1,
            delay: 12,
            loops: false,
        },
        running: FrameSet {
            start: 1,
            count: 7,
            delay: 15,
            loops: false,
        },
        dashing: FrameSet {
            start: 9,
            count: 6,
            delay: 40,
            loops: false,
        },
        flying: FrameSet {
            start: 1,
            count: 6,
            delay: 6,
            loops: false,
        },
        in_air: FrameSet {
            start: 15,
            count: 1,
            delay: 12,
            loops: false,
        },
        // `swimFrame* = inAirFrame*` (`Mount.cs:2661-2663`) — S1-L-8b.
        swim: FrameSet {
            start: 15,
            count: 1,
            delay: 12,
            loops: false,
        },
        back_sheet,
        x_offset: 5,
        y_offset: 1,
        player_y_offsets: &HORSE_Y_OFFSETS,
        body_frame: 3,
        player_head_offset: 34,
        ..BASE
    }
}
const PAINTED_HORSE: MountData = horse(40, 275, "Extra_161");
const MAJESTIC_HORSE: MountData = horse(41, 276, "Extra_162");
const DARK_HORSE: MountData = horse(42, 277, "Extra_163");

/// 43 PogoStick (`Mount.cs:1856-1904`): constant-jump hopper, `extraFall` 20,
/// `bodyFrame` 4 (the only one off row 3 in this set).
static POGO_Y_OFFSETS: [i32; 4] = [14; 4];
const POGO_STICK: MountData = MountData {
    id: 43,
    buff: 278,
    height_boost: 12,
    fall_damage: 0.25,
    extra_fall: 20,
    run_speed: 5.0,
    acceleration: 0.1,
    jump_height: 8,
    jump_speed: 8.0,
    constant_jump: true,
    spawn_dust: 15,
    total_frames: 4,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 5,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 4,
        delay: 5,
        loops: false,
    },
    in_air: FrameSet {
        start: 0,
        count: 1,
        delay: 5,
        loops: false,
    },
    swim: FrameSet {
        start: 0,
        count: 1,
        delay: 5,
        loops: false,
    },
    front_sheet: "Extra_164",
    x_offset: 5,
    y_offset: 10,
    player_y_offsets: &POGO_Y_OFFSETS,
    body_frame: 4,
    player_head_offset: 10,
    ..BASE
};

/// 47 WallOfFleshGoat (`Mount.cs:2045-2105`): Unicorn stats with a glow pass.
static WOF_GOAT_Y_OFFSETS: [i32; 16] = [
    30, 30, 30, 32, 32, 30, 30, 32, 32, 30, 30, 30, 32, 32, 30, 34,
];
const WOF_GOAT: MountData = MountData {
    id: 47,
    buff: 282,
    height_boost: 34,
    fall_damage: 0.2,
    run_speed: 4.0,
    dash_speed: 12.0,
    acceleration: 0.3,
    jump_height: 10,
    jump_speed: 8.01,
    spawn_dust: 5,
    total_frames: 16,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 1,
        count: 7,
        delay: 15,
        loops: false,
    },
    dashing: FrameSet {
        start: 9,
        count: 6,
        delay: 40,
        loops: false,
    },
    flying: FrameSet {
        start: 1,
        count: 6,
        delay: 6,
        loops: false,
    },
    in_air: FrameSet {
        start: 15,
        count: 1,
        delay: 12,
        loops: false,
    },
    // `swimFrame* = inAirFrame*` (`Mount.cs:2094-2096`) — S1-L-8b.
    swim: FrameSet {
        start: 15,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Extra_169",
    // `TextureAssets.GlowMask[284]` (`Mount.cs:2100`) loads as `Images/Glow_284`
    // (`AssetInitializer.cs:657-660`) — S1-L-8b fixes the sheet name (the old
    // `GlowMask_284` matches no content file). Data only: the glow draw pass
    // is still unported.
    back_glow_sheet: "Glow_284",
    x_offset: 5,
    y_offset: -1,
    player_y_offsets: &WOF_GOAT_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 34,
    ..BASE
};

/// 50 QueenSlime (`Mount.cs:2198-2249`): constant-jump bouncer with a short
/// flight meter (80) and the in-air +2 run boost (`RunSpeed` :478-481).
static QUEEN_SLIME_Y_OFFSETS: [i32; 8] = [20, 22, 20, 20, 22, 22, 20, 20];
const QUEEN_SLIME: MountData = MountData {
    id: 50,
    buff: 318,
    height_boost: 20,
    flight_time_max: 80,
    fall_damage: 0.5,
    run_speed: 5.5,
    dash_speed: 5.5,
    acceleration: 0.2,
    jump_height: 10,
    jump_speed: 7.25,
    constant_jump: true,
    spawn_dust: 243,
    total_frames: 8,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 5,
        delay: 16,
        loops: false,
    },
    in_air: FrameSet {
        start: 5,
        count: 1,
        delay: 12,
        loops: false,
    },
    back_sheet: "Extra_204",
    x_offset: 1,
    y_offset: -1,
    player_y_offsets: &QUEEN_SLIME_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 22,
    ..BASE
};

/// The full table — all 66 `MountID.Count` rows (`MountID.cs:168`), ids
/// `0..=65`. Vanilla fills all 66 in `Initialize` (`Mount.cs:701-2572`);
/// ids outside `0..=65` are rejected by `set_mount` (`Mount.cs:6271`, the
/// `m >= MountID.Count` guard).
// -- Hover/flier rows (M2-MOUNT-2, `Mount.cs:701-2572`) -----------------------

/// 2 Pigron (`Mount.cs:757-809`): partial flight, `flightTimeMax` 160.
static PIGRON_Y_OFFSETS: [i32; 16] = [
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 24, 26, 24, 22,
];
const PIGRON: MountData = MountData {
    id: 2,
    buff: 129,
    height_boost: 20,
    flight_time_max: 160,
    run_speed: 5.0,
    dash_speed: 9.0,
    acceleration: 0.08,
    jump_height: 10,
    jump_speed: 6.01,
    spawn_dust: 58,
    total_frames: 16,
    standing: FrameSet { start: 7, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 11, count: 5, delay: 12, loops: false },
    flying: FrameSet { start: 1, count: 6, delay: 6, loops: false },
    in_air: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    idle: FrameSet { start: 8, count: 3, delay: 20, loops: false },
    swim: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    back_sheet: "Mount_Pigron",
    x_offset: 1,
    y_offset: 8,
    player_y_offsets: &PIGRON_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 22,
    ..BASE
};

/// 5 Bee (`Mount.cs:1168-1222`): hover, 320 fuel + 320 fatigue, wings. S1-L-8b
/// fills the C# `backTextureExtra` (`Mount_BeeWings`, `:1217`) into the row;
/// the animated wing draw (the `UpdateFrame` bee arm) still waits for
/// M2-MOUNT-2 — the field carries the data only.
static BEE_Y_OFFSETS: [i32; 12] = [16, 16, 16, 16, 16, 16, 16, 16, 18, 16, 16, 16];
const BEE: MountData = MountData {
    id: 5,
    buff: 132,
    height_boost: 16,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    run_speed: 2.0,
    dash_speed: 2.0,
    acceleration: 0.16,
    jump_height: 10,
    jump_speed: 4.0,
    block_extra_jumps: true,
    spawn_dust: 152,
    total_frames: 12,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 0, count: 5, delay: 12, loops: false },
    flying: FrameSet { start: 5, count: 3, delay: 12, loops: false },
    in_air: FrameSet { start: 5, count: 3, delay: 12, loops: false },
    idle: FrameSet { start: 8, count: 4, delay: 12, loops: true },
    swim: FrameSet { start: 0, count: 0, delay: 12, loops: false },
    back_sheet: "Mount_Bee",
    // `backTextureExtra = BeeMount[1]` (`Mount.cs:1217`) — `Mount_BeeWings`
    // (`AssetInitializer.cs:748`). Data only (S1-L-8b).
    back_extra_sheet: "Mount_BeeWings",
    x_offset: 1,
    y_offset: 4,
    player_y_offsets: &BEE_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 18,
    ..BASE
};

/// 7 UFO (`Mount.cs:1223-1277`): hover, no fatigue penalty (ignores fatigue).
const UFO: MountData = MountData {
    id: 7,
    buff: 141,
    height_boost: 16,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    run_speed: 8.0,
    dash_speed: 8.0,
    acceleration: 0.16,
    jump_height: 10,
    jump_speed: 4.0,
    block_extra_jumps: true,
    spawn_dust: 226,
    spawn_dust_no_gravity: true,
    total_frames: 8,
    standing: FrameSet { start: 0, count: 8, delay: 4, loops: false },
    running: FrameSet { start: 0, count: 8, delay: 4, loops: false },
    flying: FrameSet { start: 0, count: 8, delay: 4, loops: false },
    in_air: FrameSet { start: 0, count: 8, delay: 4, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 12, loops: true },
    swim: FrameSet { start: 0, count: 0, delay: 12, loops: false },
    front_sheet: "Mount_UFO",
    front_extra_sheet: "Mount_UFOGlow",
    x_offset: 1,
    y_offset: 4,
    player_y_offsets: &[16; 8],
    body_frame: 3,
    player_head_offset: 18,
    ..BASE
};

/// 8 Drill (`Mount.cs:1278-1346`): swim 4, hover, light-emitting (`:1294-1295`,
/// added by S1-L-8b). The idle band's `start` is 8 (`:1321`) even though the
/// count is 0 — the drill rotation arm of `UpdateFrame` reads it. The three
/// glow strips (`DrillMount[3..5]`, `:1328`/`:1332`/`:1334`) are data-only
/// until the glow draw pass lands.
const DRILL: MountData = MountData {
    id: 8,
    buff: 142,
    height_boost: 16,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 1.0,
    uses_hover: true,
    swim_speed: 4.0,
    run_speed: 6.0,
    dash_speed: 4.0,
    acceleration: 0.16,
    jump_height: 10,
    jump_speed: 4.0,
    block_extra_jumps: true,
    emits_light: true,
    light_color: (0.3, 0.3, 0.4),
    spawn_dust: 226,
    total_frames: 1,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    flying: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    in_air: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    // `idleFrameStart = 8` (`Mount.cs:1321`); count/delay stay 0/12.
    idle: FrameSet { start: 8, count: 0, delay: 12, loops: false },
    swim: FrameSet { start: 0, count: 0, delay: 12, loops: false },
    back_sheet: "Mount_DrillRing",
    // `backTextureGlow = DrillMount[3]` (`:1328`) = `Mount_Glow_DrillRing`
    // (`AssetInitializer.cs:754`).
    back_glow_sheet: "Mount_Glow_DrillRing",
    front_sheet: "Mount_DrillSeat",
    // `frontTextureGlow = DrillMount[4]` (`:1332`) = `Mount_Glow_DrillSeat`
    // (`AssetInitializer.cs:755`).
    front_glow_sheet: "Mount_Glow_DrillSeat",
    front_extra_sheet: "Mount_DrillDiode",
    // `frontTextureExtraGlow = DrillMount[5]` (`:1334`) =
    // `Mount_Glow_DrillDiode` (`AssetInitializer.cs:756`).
    front_extra_glow_sheet: "Mount_Glow_DrillDiode",
    x_offset: 1,
    y_offset: 4,
    player_y_offsets: &[4; 1],
    body_frame: 3,
    player_head_offset: 18,
    ..BASE
};

/// 12 CuteFishron (`Mount.cs:1541-1595`): swim 16, swim frames, hover with the
/// half speed multiplier (`MountFishronSpecial` — not ported). S1-L-8b fills
/// the `backTextureGlow` strip `Mount_CuteFishron2` (`:1590`); the glow draw
/// pass is still unported — data only.
static FISHRON_Y_OFFSETS: [i32; 23] = [12; 23];
const CUTE_FISHRON: MountData = MountData {
    id: 12,
    buff: 168,
    height_boost: 14,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    swim_speed: 16.0,
    run_speed: 2.0,
    dash_speed: 1.0,
    acceleration: 0.2,
    jump_height: 4,
    jump_speed: 3.0,
    block_extra_jumps: true,
    spawn_dust: 15,
    total_frames: 23,
    standing: FrameSet { start: 8, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 8, count: 7, delay: 14, loops: false },
    flying: FrameSet { start: 0, count: 8, delay: 16, loops: false },
    in_air: FrameSet { start: 0, count: 8, delay: 6, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 15, count: 8, delay: 4, loops: false },
    back_sheet: "Mount_CuteFishron1",
    // `backTextureGlow = CuteFishronMount[1]` (`Mount.cs:1590`) =
    // `Mount_CuteFishron2` (`AssetInitializer.cs:743`). Data only (S1-L-8b).
    back_glow_sheet: "Mount_CuteFishron2",
    x_offset: 2,
    y_offset: 16,
    player_y_offsets: &FISHRON_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 16,
    ..BASE
};

/// 23 WitchBroom (`Mount.cs:1745-1799`): hover, `inAir` 6/8 band, heightBoost 0.
static BROOM_Y_OFFSETS: [i32; 6] = [6, 6, 6, 6, 6, 6];
const WITCH_BROOM: MountData = MountData {
    id: 23,
    buff: 230,
    height_boost: 0,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    run_speed: 9.0,
    dash_speed: 9.0,
    acceleration: 0.16,
    jump_height: 10,
    jump_speed: 4.0,
    block_extra_jumps: true,
    spawn_dust: 43,
    spawn_dust_no_gravity: true,
    total_frames: 6,
    standing: FrameSet { start: 0, count: 1, delay: 0, loops: false },
    running: FrameSet { start: 0, count: 1, delay: 0, loops: false },
    flying: FrameSet { start: 0, count: 1, delay: 0, loops: false },
    in_air: FrameSet { start: 0, count: 6, delay: 8, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: true },
    swim: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    back_sheet: "Extra_113",
    x_offset: -2,
    y_offset: 8,
    player_y_offsets: &BROOM_Y_OFFSETS,
    body_frame: 0,
    player_head_offset: 0,
    ..BASE
};

/// 44 PirateShip (`Mount.cs:1905-1943`): hover, the running-only row.
static PIRATE_Y_OFFSETS: [i32; 10] = [9; 10];
const PIRATE_SHIP: MountData = MountData {
    id: 44,
    buff: 279,
    height_boost: 24,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    run_speed: 3.0,
    dash_speed: 6.0,
    acceleration: 0.12,
    jump_height: 3,
    jump_speed: 1.0,
    swim_speed: 3.0,
    block_extra_jumps: true,
    spawn_dust: 228,
    total_frames: 10,
    running: FrameSet { start: 0, count: 10, delay: 8, loops: false },
    front_sheet: "Extra_166",
    x_offset: 0,
    y_offset: 8,
    player_y_offsets: &PIRATE_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 16,
    ..BASE
};

/// 48 DarkMageBook (`Mount.cs:2106-2148`): `usesHover` but `CanFly` false
/// (`Mount.cs:2865-2884`); hover without flight fuel, `flag4` off so the
/// acceleration term never applies.
static BOOK_Y_OFFSETS: [i32; 6] = [15, 15, 13, 13, 13, 15];
const DARK_MAGE_BOOK: MountData = MountData {
    id: 48,
    buff: 283,
    height_boost: 14,
    flight_time_max: 320,
    uses_hover: true,
    run_speed: 8.0,
    dash_speed: 8.0,
    acceleration: 0.2,
    jump_height: 5,
    jump_speed: 6.0,
    swim_speed: 8.0,
    spawn_dust: 62,
    total_frames: 6,
    running: FrameSet { start: 0, count: 6, delay: 8, loops: false },
    back_sheet: "Extra_170",
    x_offset: 1,
    y_offset: 16,
    player_y_offsets: &BOOK_Y_OFFSETS,
    body_frame: 0,
    player_head_offset: 16,
    ..BASE
};

/// 49 LavaShark (`Mount.cs:2149-2197`): `CanHover` only in the swim state,
/// `flightTimeMax` 0, `fatigueMax` 320. S1-L-8b adds the light
/// (`emitsLight`/`lightColor`, `:2164-2165`) and the `backTextureGlow`
/// `GlowMask[285]` = `Glow_285` (`:2192`, `AssetInitializer.cs:657-660`).
static LAVA_SHARK_Y_OFFSETS: [i32; 8] = [10; 8];
const LAVA_SHARK: MountData = MountData {
    id: 49,
    buff: 305,
    height_boost: 8,
    run_speed: 2.0,
    dash_speed: 1.0,
    acceleration: 0.4,
    jump_height: 4,
    jump_speed: 3.0,
    swim_speed: 14.0,
    block_extra_jumps: true,
    flight_time_max: 0,
    fatigue_max: 320,
    uses_hover: true,
    emits_light: true,
    light_color: (0.3, 0.15, 0.1),
    spawn_dust: 35,
    total_frames: 8,
    standing: FrameSet { start: 4, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 4, count: 4, delay: 14, loops: false },
    in_air: FrameSet { start: 4, count: 1, delay: 6, loops: false },
    swim: FrameSet { start: 0, count: 4, delay: 16, loops: false },
    back_sheet: "Extra_172",
    // `backTextureGlow = GlowMask[285]` (`Mount.cs:2192`). Data only (S1-L-8b).
    back_glow_sheet: "Glow_285",
    x_offset: 2,
    y_offset: 1,
    player_y_offsets: &LAVA_SHARK_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 16,
    ..BASE
};

/// 56 Bat (`Mount.cs:2421-2483`): dismounts on item use, no fuel, hover with
/// the dash-speed rise cap. S1-L-8b: `fatigueMax` 320 (`:2431`) and the
/// `frontTextureGlow` `GlowMask[370]` = `Glow_370` (`:2479`,
/// `AssetInitializer.cs:657-660`) — data only.
const BAT: MountData = MountData {
    id: 56,
    buff: 377,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    dismounts_on_item_use: true,
    block_extra_jumps: true,
    dash_speed: 4.5,
    run_speed: 4.5,
    acceleration: 0.2,
    jump_height: 8,
    jump_speed: 5.0,
    spawn_dust: 31,
    total_frames: 16,
    standing: FrameSet { start: 0, count: 1, delay: 6, loops: false },
    dashing: FrameSet { start: 9, count: 6, delay: 40, loops: false },
    flying: FrameSet { start: 1, count: 8, delay: 5, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    running: FrameSet { start: 1, count: 8, delay: 5, loops: false },
    in_air: FrameSet { start: 1, count: 8, delay: 5, loops: false },
    swim: FrameSet { start: 1, count: 8, delay: 5, loops: false },
    front_sheet: "Extra_274",
    // `frontTextureGlow = GlowMask[370]` (`Mount.cs:2479`). Data only (S1-L-8b).
    front_glow_sheet: "Glow_370",
    x_offset: -4,
    y_offset: -1,
    player_y_offsets: &[0; 16],
    body_frame: 3,
    player_head_offset: -24,
    // `DelegateMethods.Mount.BatPlayerSize` (`Mount.cs:2426` →
    // `DelegateMethods.cs:165-169`): the bat body is 20×18.
    player_size_override: Some((20.0, 18.0)),
    ..BASE
};

/// 61 Pixie (`Mount.cs:2484-2547`): same flight shape as the Bat. S1-L-8b:
/// `fatigueMax` 320 (`:2495`); `frontTextureGlow` stays Empty (`:2543`).
const PIXIE: MountData = MountData {
    id: 61,
    buff: 384,
    flight_time_max: 320,
    fatigue_max: 320,
    fall_damage: 0.0,
    uses_hover: true,
    dismounts_on_item_use: true,
    block_extra_jumps: true,
    dash_speed: 4.5,
    run_speed: 4.5,
    acceleration: 0.2,
    jump_height: 8,
    jump_speed: 5.0,
    spawn_dust: 43,
    spawn_dust_no_gravity: true,
    total_frames: 4,
    standing: FrameSet { start: 0, count: 4, delay: 8, loops: false },
    dashing: FrameSet { start: 0, count: 4, delay: 2, loops: false },
    flying: FrameSet { start: 0, count: 4, delay: 6, loops: false },
    idle: FrameSet { start: 0, count: 4, delay: 8, loops: true },
    running: FrameSet { start: 0, count: 4, delay: 6, loops: false },
    in_air: FrameSet { start: 0, count: 4, delay: 6, loops: false },
    swim: FrameSet { start: 0, count: 4, delay: 6, loops: false },
    front_sheet: "Extra_290",
    front_extra_sheet: "Extra_291",
    x_offset: -2,
    y_offset: -1,
    player_y_offsets: &[0; 4],
    body_frame: 0,
    player_head_offset: -24,
    // `DelegateMethods.Mount.PixiePlayerSize` (`Mount.cs:2489` →
    // `DelegateMethods.cs:171-175`): the pixie body is 8×14.
    player_size_override: Some((8.0, 14.0)),
    ..BASE
};
// -- Minecart rows (M2-MOUNT-3, `Mount.cs:917-1115` `SetAsMinecart`) -----------

/// `Mount.SetAsMinecart` (`Mount.cs:2752-2804`): the shared cart body —
/// `Minecart`/Sparks dust 213, heightBoost 10, flightTimeMax 0, fallDamage 1,
/// run/dash 13, accel 0.04, jump 15/5.15, blockExtraJumps, 3 frames, the
/// standing 1/12/0 + running 3/12/0 bands, only the front texture.
const fn cart(id: i32, buff: i32, front_sheet: &'static str) -> MountData {
    MountData {
        id,
        buff,
        minecart: true,
        spawn_dust: 213,
        height_boost: 10,
        flight_time_max: 0,
        fall_damage: 1.0,
        run_speed: 13.0,
        dash_speed: 13.0,
        acceleration: 0.04,
        jump_height: 15,
        jump_speed: 5.15,
        block_extra_jumps: true,
        total_frames: 3,
        standing: FrameSet {
            start: 0,
            count: 1,
            delay: 12,
            loops: false,
        },
        running: FrameSet {
            start: 0,
            count: 3,
            delay: 12,
            loops: false,
        },
        flying: FrameSet {
            start: 0,
            count: 0,
            delay: 0,
            loops: false,
        },
        in_air: FrameSet {
            start: 0,
            count: 0,
            delay: 0,
            loops: false,
        },
        idle: FrameSet {
            start: 0,
            count: 0,
            delay: 0,
            loops: false,
        },
        swim: FrameSet {
            start: 0,
            count: 0,
            delay: 0,
            loops: false,
        },
        front_sheet,
        x_offset: 1,
        y_offset: 13,
        player_y_offsets: &[8; 3],
        body_frame: 3,
        player_head_offset: 14,
        ..BASE
    }
}

/// `SetAsMinecart` with the vertical offsets (`Mount.cs:1102` Fart, `:1110`
/// Terra-Fart, both `(-10, -8)`): `yOffset = 13 + verticalOffset` (= 3,
/// `:2777`), the y-offsets `8 - verticalOffset + playerVerticalOffset`
/// (= `8 + 10 - 8` = **10**, `:2772` — S1-L-8b fixes the port's old 0). The
/// shared offsets are STATIC so the row stays a promoted `const` (`'static`
/// borrow).
const CART_VO_Y_OFFSETS: [i32; 3] = [10, 10, 10];

const fn cart_vo(id: i32, buff: i32, front_sheet: &'static str) -> MountData {
    MountData {
        y_offset: 13 - 10,
        player_y_offsets: &CART_VO_Y_OFFSETS,
        ..cart(id, buff, front_sheet)
    }
}

/// `MountID.Minecart` — the base cart's row id (`MountID.cs:48`: `Minecart = 6`).
pub(crate) const MOUNT_MINECART: i32 = 6;

/// 6 Minecart (`Mount.cs:917-968`, hand-written; identical to the
/// `SetAsMinecart` body): the base cart, buff 118, `Mount_Minecart`.
const MINECART: MountData = MountData {
    id: 6,
    buff: 118,
    ..cart(6, 118, "Mount_Minecart")
};

/// 11 MinecartMech (`Mount.cs:1488-1540`, hand-written): heightBoost 12,
/// playerYOffsets 9, xOffset -1, yOffset 11, the mech body + glow textures.
/// S1-L-8b: `spawnDust` is 213 (`:1493` — the port had 0), and the glow strip
/// is `frontTextureGlow` (`:1536`), not a front-extra. The sheet names are the
/// content files `Mount_MinecartMech`/`Mount_MinecartMechGlow`
/// (`AssetInitializer.cs:740-741`); the old `MinecartMechMount*` names match
/// no file.
const MINECART_MECH: MountData = MountData {
    id: 11,
    buff: 166,
    minecart: true,
    spawn_dust: 213,
    height_boost: 12,
    flight_time_max: 0,
    fall_damage: 1.0,
    run_speed: 13.0,
    dash_speed: 13.0,
    acceleration: 0.04,
    jump_height: 15,
    jump_speed: 5.15,
    block_extra_jumps: true,
    total_frames: 3,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 3,
        delay: 12,
        loops: false,
    },
    front_sheet: "Mount_MinecartMech",
    // `frontTextureGlow = MinecartMechMount[1]` (`Mount.cs:1536`). Data only
    // until the glow draw pass lands (S1-L-8b).
    front_glow_sheet: "Mount_MinecartMechGlow",
    x_offset: -1,
    y_offset: 11,
    player_y_offsets: &[9; 3],
    body_frame: 3,
    player_head_offset: 14,
    ..BASE
};

/// 13 MinecartWood (`Mount.cs:1596-1647`, hand-written): run/dash 10, accel
/// 0.03, jump 12, buff 184; the sheet is the content file `Mount_MinecartWood`
/// (`AssetInitializer.cs:744` — S1-L-8b name fix).
const MINECART_WOOD: MountData = MountData {
    id: 13,
    buff: 184,
    minecart: true,
    spawn_dust: 213,
    height_boost: 10,
    flight_time_max: 0,
    fall_damage: 1.0,
    run_speed: 10.0,
    dash_speed: 10.0,
    acceleration: 0.03,
    jump_height: 12,
    jump_speed: 5.15,
    block_extra_jumps: true,
    total_frames: 3,
    standing: FrameSet {
        start: 0,
        count: 1,
        delay: 12,
        loops: false,
    },
    running: FrameSet {
        start: 0,
        count: 3,
        delay: 12,
        loops: false,
    },
    front_sheet: "Mount_MinecartWood",
    x_offset: 1,
    y_offset: 13,
    player_y_offsets: &[8; 3],
    body_frame: 3,
    player_head_offset: 14,
    ..BASE
};

/// 16 FishMinecart (`Mount.cs:1048-1099`, hand-written; identical to the
/// `SetAsMinecart` body), buff 210; the sheet is the content file
/// `Mount_MinecartMineCarp` (`AssetInitializer.cs:746` — S1-L-8b name fix).
const FISH_MINECART: MountData = MountData {
    id: 16,
    buff: 210,
    ..cart(16, 210, "Mount_MinecartMineCarp")
};

/// 39 DiggingMoleMinecart (`Mount.cs:1037-1047`): `SetAsMinecart` +
/// yOffset −2, front-extra `Extra_165`, run/dash 6, accel 0.02.
const MOLE_MINECART: MountData = MountData {
    id: 39,
    buff: 272,
    ..MountData {
        y_offset: 13 - 2,
        front_extra_sheet: "Extra_165",
        run_speed: 6.0,
        dash_speed: 6.0,
        acceleration: 0.02,
        ..cart(39, 272, "Extra_155")
    }
};

// The plain `SetAsMinecart` cosmetic rows (`Mount.cs:971-1029`). The desert
// cart's sheet is the content file `Mount_MinecartDesert`
// (`AssetInitializer.cs:745` — S1-L-8b name fix).
const DESERT_MINECART: MountData = cart(15, 208, "Mount_MinecartDesert");
const BEE_MINECART: MountData = cart(18, 220, "Extra_108");
const LADYBUG_MINECART: MountData = cart(19, 222, "Extra_109");
const PIGRON_MINECART: MountData = cart(20, 224, "Extra_110");
const SUNFLOWER_MINECART: MountData = cart(21, 226, "Extra_111");
const HELL_MINECART: MountData = cart(22, 228, "Extra_112");
// 24 Shroom (`Mount.cs:988-990`): `Extra_116` is `frontTextureGlow` (`:990`),
// NOT a front-extra — S1-L-8b moves it to the glow slot (data only).
const SHROOM_MINECART: MountData = MountData {
    front_glow_sheet: "Extra_116",
    ..cart(24, 231, "Extra_115")
};
const AMETHYST_MINECART: MountData = cart(25, 233, "Extra_117");
const TOPAZ_MINECART: MountData = cart(26, 235, "Extra_118");
const SAPPHIRE_MINECART: MountData = cart(27, 237, "Extra_119");
const EMERALD_MINECART: MountData = cart(28, 239, "Extra_120");
const RUBY_MINECART: MountData = cart(29, 241, "Extra_121");
const DIAMOND_MINECART: MountData = cart(30, 243, "Extra_122");
const AMBER_MINECART: MountData = cart(31, 245, "Extra_123");
const BEETLE_MINECART: MountData = cart(32, 247, "Extra_124");
const MEOWMERE_MINECART: MountData = cart(33, 249, "Extra_125");
const PARTY_MINECART: MountData = cart(34, 251, "Extra_126");
const PIRATE_MINECART: MountData = cart(35, 253, "Extra_127");
const STEAMPUNK_MINECART: MountData = cart(36, 255, "Extra_128");
// 38 Coffin/Hellwizard (`Mount.cs:1031-1036`): `backTexture = frontTexture`
// (`:1035`) — the cart draws behind the player too (S1-L-8b fills the slot).
const HELLWIZARD_MINECART: MountData = MountData {
    back_sheet: "Extra_150",
    ..cart(38, 269, "Extra_150")
};
// 51/53 the fart carts (`Mount.cs:1101-1115`): `SetAsMinecart(..., -10, -8)`
// plus `spawnDust = 211` (`:1103`/`:1111` — S1-L-8b; the shared body's 213 is
// overwritten).
const FART_MINECART: MountData = MountData {
    spawn_dust: 211,
    ..cart_vo(51, 338, "Extra_246")
};
const TERRA_FART_MINECART: MountData = MountData {
    spawn_dust: 211,
    ..cart_vo(53, 346, "Extra_251")
};
// -- S1-L-9: the sixteen rows `Mount.Initialize` never ported -----------------

/// 4 Turtle (`Mount.cs:1116-1167`): the reef rider — buff 131, heightBoost
/// 26, fallDamage 1, run 2 / dash 5 / swim 10, accel 0.08, jump 12/3.7 and
/// twelve frames of a 26 px player offset.
const TURTLE: MountData = MountData {
    id: 4,
    buff: 131,
    height_boost: 26,
    flight_time_max: 0,
    fall_damage: 1.0,
    run_speed: 2.0,
    dash_speed: 5.0,
    swim_speed: 10.0,
    acceleration: 0.08,
    jump_height: 12,
    jump_speed: 3.7,
    spawn_dust: 56,
    total_frames: 12,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 0, count: 6, delay: 12, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 3, count: 1, delay: 12, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 6, count: 6, delay: 12, loops: false },
    back_sheet: "Mount_Turtle",
    x_offset: 1,
    y_offset: 13,
    player_y_offsets: &[26; 12],
    body_frame: 3,
    player_head_offset: 28,
    ..BASE
};

/// 17 GolfCartSomebodySaveMe (`Mount.cs:1698-1744`): buff 212, heightBoost
/// 16, fallDamage 0.2, run 8, accel 0.25, jump 20/8.01 — the four-frame
/// cart with the `Extra_96`/`Extra_97` sheet pair.
const GOLF_CART: MountData = MountData {
    id: 17,
    buff: 212,
    height_boost: 16,
    flight_time_max: 0,
    fall_damage: 0.2,
    run_speed: 8.0,
    acceleration: 0.25,
    jump_height: 20,
    jump_speed: 8.01,
    spawn_dust: 15,
    total_frames: 4,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 0, count: 4, delay: 12, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 1, count: 1, delay: 12, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 1, count: 1, delay: 12, loops: false },
    back_sheet: "Extra_97",
    back_extra_sheet: "Extra_96",
    x_offset: 2,
    y_offset: 1, // `:1718` — `17 - heightBoost`
    player_y_offsets: &[8; 4],
    body_frame: 3,
    player_head_offset: 18,
    ..BASE
};

/// 37 Flamingo (`Mount.cs:1800-1846`): buff 265, heightBoost 12, fallDamage
/// 0.2, run 6, accel 0.15, jump 14/6.01 — ten frames, body row 4.
const FLAMINGO: MountData = MountData {
    id: 37,
    buff: 265,
    height_boost: 12,
    flight_time_max: 0,
    fall_damage: 0.2,
    run_speed: 6.0,
    acceleration: 0.15,
    jump_height: 14,
    jump_speed: 6.01,
    spawn_dust: 282,
    total_frames: 10,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 2, count: 7, delay: 20, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 1, count: 1, delay: 12, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    // `:1835-1837`: the swim band rides the running count/start with its own
    // 10-tick delay.
    swim: FrameSet { start: 2, count: 7, delay: 10, loops: false },
    back_sheet: "Extra_149",
    x_offset: 5,
    y_offset: 1,
    player_y_offsets: &[20; 10],
    body_frame: 4,
    player_head_offset: 20,
    ..BASE
};

/// 45 SpookyWood (`Mount.cs:1944-1990`): buff 280, heightBoost 25, fallDamage
/// 0.1, run 12 / dash 16, accel 0.5, jump 14/7 — one of the three rows that
/// emit light (`:1956-1957`; the Drill `:1294-1295` and the LavaShark
/// `:2164-2165` are the others).
const SPOOKY_WOOD: MountData = MountData {
    id: 45,
    buff: 280,
    height_boost: 25,
    flight_time_max: 0,
    fall_damage: 0.1,
    emits_light: true,
    light_color: (0.6, 0.4, 0.35),
    run_speed: 12.0,
    dash_speed: 16.0,
    acceleration: 0.5,
    jump_height: 14,
    jump_speed: 7.0,
    spawn_dust: 6,
    total_frames: 8,
    standing: FrameSet { start: 0, count: 1, delay: 20, loops: false },
    running: FrameSet { start: 2, count: 6, delay: 20, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 1, count: 1, delay: 20, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 2, count: 6, delay: 20, loops: false },
    back_sheet: "Extra_167",
    // `GlowMask[283]` (`Mount.cs:1985`) = `Images/Glow_283`
    // (`AssetInitializer.cs:657-660`) — S1-L-8b name fix; data only.
    back_glow_sheet: "Glow_283",
    x_offset: 2, // `:1967` — the second write wins
    y_offset: 1,
    player_y_offsets: &[30; 8],
    body_frame: 0,
    player_head_offset: 20,
    ..BASE
};

/// 46 Santank (`Mount.cs:1991-2044`): the ability mount — buff 281, the
/// 40-charge ability (`:1999-2001`), run 8 / dash 8, accel 0.4, jump 8/9.01
/// and 27 frames.
static SANTANK_Y_OFFSETS: [i32; 27] = [
    4, 6, 6, 4, 4, 4, 4, 6, 6, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
];

/// `Mount.santankTextureSize` (`Mount.cs:2035`) — the Santank half-box the
/// dead-zone clamp reads (`ClampToDeadZone` `:5372-5375`: `.Y` = 2 is the Y
/// half-extent, `.X` = 23 the X). The 2-px Y half-extent makes the Santank's
/// dead zone a thin horizontal band (the missile aims almost freely).
pub(crate) const SANTANK_TEXTURE_SIZE: Vec2 = Vec2::new(23.0, 2.0);

/// `Mount.drillTextureSize` (`Mount.cs:1338` — `new Vector2(80f, 80f)`) — the
/// Drill's square half-box the dead-zone clamp reads (`ClampToDeadZone`
/// `:5376-5379` takes `.Y` as the Y half-extent and `.X` as the X).
pub(crate) const DRILL_TEXTURE_SIZE: Vec2 = Vec2::new(80.0, 80.0);

const SANTANK: MountData = MountData {
    id: 46,
    buff: 281,
    height_boost: 0,
    flight_time_max: 0,
    fatigue_max: 0,
    fall_damage: 0.0,
    ability_charge_max: 40,
    ability_cooldown: 40,
    ability_duration: 0,
    run_speed: 8.0,
    dash_speed: 8.0,
    acceleration: 0.4,
    jump_height: 8,
    jump_speed: 9.01,
    block_extra_jumps: false,
    spawn_dust: 15,
    total_frames: 27,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 0, count: 11, delay: 12, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 1, count: 11, delay: 12, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 0, count: 11, delay: 12, loops: false },
    front_sheet: "Extra_168",
    front_extra_sheet: "Extra_168",
    x_offset: 1,
    y_offset: 1,
    player_y_offsets: &SANTANK_Y_OFFSETS,
    body_frame: 3,
    player_head_offset: 2,
    ..BASE
};

/// 52 Wolf (`Mount.cs:2250-2313`): buff 342, fallDamage 0.1, run 9.5, accel
/// 0.18, jump 18/9.01 — fifteen frames with the mouth-position delegate.
static WOLF_Y_OFFSETS: [i32; 15] = [0, -14, -10, -8, 18, -2, 0, 2, 4, 4, 2, 0, 4, 2, -4];
const WOLF: MountData = MountData {
    id: 52,
    buff: 342,
    flight_time_max: 0,
    fall_damage: 0.1,
    run_speed: 9.5,
    acceleration: 0.18,
    jump_height: 18,
    jump_speed: 9.01,
    spawn_dust: 31,
    total_frames: 15,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 5, count: 6, delay: 20, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 12, count: 3, delay: 12, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 12, count: 3, delay: 12, loops: false },
    front_sheet: "Extra_253",
    front_extra_sheet: "Extra_254",
    x_offset: 4,
    y_offset: -1,
    player_y_offsets: &WOLF_Y_OFFSETS,
    body_frame: 3,
    ..BASE
};

/// 54 Velociraptor (`Mount.cs:2314-2365`): buff 370, fallDamage 0.1, run 4.5
/// / dash 7.5, accel 0.15, jump 15/6.01 — the only row of the new set with a
/// flying band (5 frames from 16).
const VELOCIRAPTOR: MountData = MountData {
    id: 54,
    buff: 370,
    flight_time_max: 0,
    fall_damage: 0.1,
    run_speed: 4.5,
    dash_speed: 7.5,
    acceleration: 0.15,
    jump_height: 15,
    jump_speed: 6.01,
    spawn_dust: 31,
    total_frames: 21,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 8, count: 7, delay: 20, loops: false },
    flying: FrameSet { start: 16, count: 5, delay: 6, loops: false },
    in_air: FrameSet { start: 5, count: 2, delay: 6, loops: false },
    idle: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    swim: FrameSet { start: 5, count: 2, delay: 6, loops: false },
    front_sheet: "Extra_271",
    front_extra_sheet: "Extra_272",
    x_offset: 4,
    y_offset: -4,
    player_y_offsets: &[0; 21],
    body_frame: 0,
    ..BASE
};

/// 55 Rat (`Mount.cs:2366-2420`): buff 374, fallDamage 0.1, run 4.5 / dash 7.5,
/// accel 0.15, jump 15/6.01 — the transformation mount that dismounts on item
/// use (`:2376`).
const RAT: MountData = MountData {
    id: 55,
    buff: 374,
    flight_time_max: 0,
    fall_damage: 0.1,
    dismounts_on_item_use: true,
    run_speed: 4.5,
    dash_speed: 7.5,
    acceleration: 0.15,
    jump_height: 15,
    jump_speed: 6.01,
    spawn_dust: 31,
    total_frames: 16,
    standing: FrameSet { start: 0, count: 1, delay: 12, loops: false },
    running: FrameSet { start: 4, count: 7, delay: 12, loops: false },
    dashing: FrameSet { start: 11, count: 5, delay: 16, loops: false },
    flying: FrameSet { start: 0, count: 0, delay: 0, loops: false },
    in_air: FrameSet { start: 12, count: 3, delay: 6, loops: false },
    idle: FrameSet { start: 0, count: 4, delay: 16, loops: false },
    swim: FrameSet { start: 12, count: 3, delay: 6, loops: false },
    front_sheet: "Extra_273",
    x_offset: 0,
    y_offset: -2,
    player_y_offsets: &[0; 16],
    body_frame: 3,
    player_head_offset: -30,
    // `DelegateMethods.Mount.RatPlayerSize` (`Mount.cs:2371` →
    // `DelegateMethods.cs:191-195`): the rat body is 14×14.
    player_size_override: Some((14.0, 14.0)),
    ..BASE
};

/// `Mount.idleFrames_Rat` (`Mount.cs:385-389`) — the rat's own idle-frame
/// walk (the animator reads it instead of the linear band, `Mount.cs:4224-4235`).
const RAT_IDLE_FRAMES: [i32; 11] = [0, 1, 3, 2, 3, 2, 3, 2, 1, 0, 0];

/// 57-60 the roller skates — `Mount.SetAsRollerSkate` (`Mount.cs:2574-2610`):
/// the Minecart-tracks rider with additive movement stats and wings.
const fn roller_skate(id: i32, buff: i32) -> MountData {
    MountData {
        id,
        buff,
        spawn_dust: 31,
        can_ride_minecart_tracks: true,
        can_use_wings: true,
        movement_stats_are_additive: true,
        dash_speed: 1.0,
        run_speed: 1.0,
        acceleration: 0.1,
        jump_height: 2,
        jump_speed: 1.0,
        fall_damage: 1.0,
        block_extra_jumps: false,
        total_frames: 1,
        standing: FrameSet { start: 0, count: 1, delay: 6, loops: false },
        x_offset: 0,
        body_frame: 3,
        y_offset: 0,
        player_y_offsets: &[2],
        ..BASE
    }
}
const ROLLER_SKATES: MountData = roller_skate(57, 378);
const ROLLER_SKATES_GREEN: MountData = roller_skate(58, 379);
const ROLLER_SKATES_WHITE: MountData = roller_skate(59, 380);
const ROLLER_SKATES_PINK: MountData = roller_skate(60, 381);

/// 62-65 the Chillemt family — `Mount.SetAsChillet`
/// (`Mount.cs:2675-2750`): buff 387/388/391/392, heightBoost 4, fallDamage
/// 0.5, run 3, accel 0.32, walkingGraceTimeMax 10 and thirteen frames; the
/// hard-mode pair (64/65) rides the faster dash and jump (`:2682-2689`).
static CHILLET_Y_OFFSETS: [i32; 13] = [10, 10, 10, 10, 12, 16, 12, 10, 12, 16, 16, 14, 10];
const fn chillet(id: i32, buff: i32, back_sheet: &'static str, hardmode: bool) -> MountData {
    MountData {
        id,
        buff,
        spawn_dust: 15,
        height_boost: 4,
        flight_time_max: 0,
        fall_damage: 0.5,
        run_speed: 3.0,
        dash_speed: if hardmode { 9.0 } else { 6.5 },
        acceleration: 0.32,
        jump_height: if hardmode { 11 } else { 6 },
        jump_speed: if hardmode { 8.1 } else { 8.01 },
        walking_grace_time_max: 10,
        total_frames: 13,
        standing: FrameSet { start: 0, count: 4, delay: 12, loops: false },
        running: FrameSet { start: 6, count: 6, delay: 30, loops: false },
        dashing: FrameSet { start: 5, count: 7, delay: 130, loops: false },
        flying: FrameSet { start: 1, count: 6, delay: 6, loops: false },
        in_air: FrameSet { start: 4, count: 1, delay: 12, loops: false },
        idle: FrameSet { start: 0, count: 4, delay: 4, loops: true },
        swim: FrameSet { start: 4, count: 1, delay: 12, loops: false },
        back_sheet,
        x_offset: 7,
        body_frame: 3,
        y_offset: -10,
        player_y_offsets: &CHILLET_Y_OFFSETS,
        player_head_offset: 10,
        ..BASE
    }
}
const CHILLET: MountData = chillet(62, 387, "Extra_301", false);
const CHILLET_IGNIS: MountData = chillet(63, 388, "Extra_302", false);
const TRUSTY_CHILLET: MountData = chillet(64, 391, "Extra_301", true);
const TRUSTY_CHILLET_IGNIS: MountData = chillet(65, 392, "Extra_302", true);

pub(crate) static MOUNTS: &[MountData] = &[
    RUDOLPH,        // 0
    BUNNY,          // 1
    SLIME,          // 3
    SCUTLIX,        // 9
    UNICORN,        // 10
    BASILISK,       // 14
    PAINTED_HORSE,  // 40
    MAJESTIC_HORSE, // 41
    DARK_HORSE,     // 42
    POGO_STICK,     // 43
    WOF_GOAT,       // 47
    QUEEN_SLIME,    // 50
    PIGRON,         // 2
    BEE,            // 5
    UFO,            // 7
    DRILL,          // 8
    CUTE_FISHRON,   // 12
    WITCH_BROOM,    // 23
    PIRATE_SHIP,    // 44
    DARK_MAGE_BOOK, // 48
    LAVA_SHARK,     // 49
    BAT,            // 56
    PIXIE,          // 61
    MINECART,          // 6
    MINECART_MECH,     // 11
    MINECART_WOOD,     // 13
    FISH_MINECART,     // 16
    DESERT_MINECART,   // 15
    BEE_MINECART,      // 18
    LADYBUG_MINECART,  // 19
    PIGRON_MINECART,   // 20
    SUNFLOWER_MINECART,// 21
    HELL_MINECART,     // 22
    SHROOM_MINECART,   // 24
    AMETHYST_MINECART, // 25
    TOPAZ_MINECART,    // 26
    SAPPHIRE_MINECART, // 27
    EMERALD_MINECART,  // 28
    RUBY_MINECART,     // 29
    DIAMOND_MINECART,  // 30
    AMBER_MINECART,    // 31
    BEETLE_MINECART,   // 32
    MEOWMERE_MINECART, // 33
    PARTY_MINECART,    // 34
    PIRATE_MINECART,   // 35
    STEAMPUNK_MINECART,// 36
    HELLWIZARD_MINECART,// 38
    MOLE_MINECART,     // 39
    FART_MINECART,     // 51
    TERRA_FART_MINECART,// 53
    // -- S1-L-9: the sixteen rows `Mount.Initialize` never ported ------------
    TURTLE,            // 4
    GOLF_CART,         // 17
    FLAMINGO,          // 37
    SPOOKY_WOOD,       // 45
    SANTANK,           // 46
    WOLF,              // 52
    VELOCIRAPTOR,      // 54
    RAT,               // 55
    ROLLER_SKATES,     // 57
    ROLLER_SKATES_GREEN, // 58
    ROLLER_SKATES_WHITE, // 59
    ROLLER_SKATES_PINK,  // 60
    CHILLET,           // 62
    CHILLET_IGNIS,     // 63
    TRUSTY_CHILLET,    // 64
    TRUSTY_CHILLET_IGNIS, // 65
];

/// The saddle items — `Item.SetDefaults`' `Item.mountType` assignments:
/// `Item.cs:17416` Reindeer Bells 1914 -> Rudolph 0, `:20219` Fuzzy Carrot
/// 2428 -> Bunny 1, `:20239` Slimy Saddle 2430 -> Slime 3, `:22284` Brain
/// Scrambler 2771 -> Scutlix 9, `:25334` Blessed Apple 3260 -> Unicorn 10,
/// `:28285` Ancient Horn 3771 -> Basilisk 14, `:33285` the horse saddles
/// 4785-4787 -> 40-42, `:33315` Pogo Stick 4791 -> 43, `:33331` Wall Of
/// Flesh Goat Mount Item 4795 -> 44 + (4795 - 4792) = 47, `:33971` Queen
/// Slime Mount Saddle 4981 -> 50.
const MOUNT_ITEMS: [(u16, i32); 65] = [
    (1914, 0),
    (2428, 1),
    (2430, 3),
    (2771, 9),
    (3260, 10),
    (3771, 14),
    (4785, 40),
    (4786, 41),
    (4787, 42),
    (4791, 43),
    (4795, 47),
    (4981, 50),
    // `Item.SetDefaults`' `mountType` assignments (M2-MOUNT-2):
    // `:20229` Scaly Truffle 2429 -> 2, `:20438` Honeyed Goggles 2502 -> 5,
    // `:22263` Cosmic Car Key 2769 -> 7, `:22273` Drill Containment Unit
    // 2768 -> 8, `:26010` Shrimpy Truffle 3367 -> 12, `:31769` Witch Broom
    // 4444 -> 23, `:33331` 4792/4796 -> 44/48, `:33439` Superheated Blood
    // 4828 -> 49, `:37233` 5597 -> 56, `:37553` 5662 -> 61.
    (2429, 2),
    (2502, 5),
    (2769, 7),
    (2768, 8),
    (3367, 12),
    (4444, 23),
    (4792, 44),
    (4796, 48),
    (4828, 49),
    (5597, 56),
    (5662, 61),
    // The cart items (`Item.DefaultToMinecart`, `Item.cs:40615-40620` +
    // the per-item call sites): 2343 -> 6, 3353 -> 11, 4066 -> 15,
    // 4067 -> 16, 4426 -> 18, 4427 -> 19, 4428 -> 20, 4429 -> 21,
    // 4443 -> 22, 4450 -> 24, 4451 -> 25, 4452 -> 26, 4453 -> 27,
    // 4454 -> 28, 4455 -> 29, 4456 -> 30, 4467 -> 31, 4468 -> 32,
    // 4469 -> 33, 4470 -> 34, 4471 -> 35, 4472 -> 36, 4745 -> 38,
    // 4763 -> 39, 5125 -> 51, 5288 -> 53.
    (2343, 6),
    (3353, 11),
    (4066, 15),
    (4067, 16),
    (4426, 18),
    (4427, 19),
    (4428, 20),
    (4429, 21),
    (4443, 22),
    (4450, 24),
    (4451, 25),
    (4452, 26),
    (4453, 27),
    (4454, 28),
    (4455, 29),
    (4456, 30),
    (4467, 31),
    (4468, 32),
    (4469, 33),
    (4470, 34),
    (4471, 35),
    (4472, 36),
    (4745, 38),
    (4763, 39),
    (5125, 51),
    (5288, 53),
    // -- S1-L-9: the items of the sixteen new rows --------------------------
    // `Item.SetDefaults`' `Item.mountType` assignments: `:20347` Turtle Mount
    // 2491 -> 4, `:31045` Golf Cart 4264 -> 17, `:32800` Flamingo Feather
    // 4716 -> 37, `:33331` the `44 + type - 4792` run (4793 -> 45, 4794 ->
    // 46), `:35148` Wolf Mount 5130 -> 52, `:36690` Velociraptor 5510 ->
    // 54, `:36808` Rat 5525 -> 55 (S1-P-i41: 5524 is the Chlorophyte Visor,
    // `:36802-36806` headSlot 283 — NOT a saddle), `:37252` Roller Skates
    // 5600 -> 57 (5599 is the Retro Monolith, `:37247-37250`), `:37428`
    // 5640 -> 58 (5638/5639 are the Torch God music boxes, `:37421-37426`),
    // `:37439` 5641 -> 59, `:37450` 5642 -> 60, `:37605` Chillet 5665 -> 62,
    // `:37615` 5666 -> 63, `:39650` 6150 -> 64, `:39661` 6151 -> 65.
    (2491, 4),
    (4264, 17),
    (4716, 37),
    (4793, 45),
    (4794, 46),
    (5130, 52),
    (5510, 54),
    (5525, 55),
    (5600, 57),
    (5640, 58),
    (5641, 59),
    (5642, 60),
    (5665, 62),
    (5666, 63),
    (6150, 64),
    (6151, 65),
];

/// `Item.mountType` for the ported rows.
/// `MountID.Sets.DoesNotOverrideLegFrames` (`MountID.cs:15`) — the roller-skate
/// mounts (57-60) let the legs keep their own rows.
pub(crate) fn does_not_override_leg_frames(id: i32) -> bool {
    matches!(id, 57..=60)
}

/// `MountID.Sets.DoesNotOverrideBodyFrames` (`MountID.cs:13`) — the same set.
pub(crate) fn does_not_override_body_frames(id: i32) -> bool {
    does_not_override_leg_frames(id)
}

/// `MountID.Sets.IsRollerSkates` (`MountID.cs:21`) — the same set again; the
/// walk branch locks their leg counter to `2` at full speed.
pub(crate) fn is_roller_skates(id: i32) -> bool {
    does_not_override_leg_frames(id)
}

/// `MountID.Sets.CanDash` (`MountID.cs:11`, `Factory.CreateBoolSet(56-65)`):
/// only these mounts may start a player dash (`Player.cs:21393`/`:21564`).
pub(crate) fn can_dash(id: i32) -> bool {
    matches!(id, 56..=65)
}

/// `MountID.Sets.Cart` (`MountID.cs:23`): the 27 minecart ids. `Mount.CanMount`
/// exempts them from the grapple gate (`Mount.cs:6678`).
pub(crate) fn is_cart(id: i32) -> bool {
    matches!(
        id,
        6 | 11 | 13 | 15 | 16 | 18..=22 | 24..=36 | 38 | 39 | 51 | 53
    )
}

/// `MountID.Sets.CanUseHooks` (`MountID.cs:9`): the mounts that keep a hook
/// usable while ridden — the second half of the `CanMount` grapple exemption.
pub(crate) fn can_use_hooks(id: i32) -> bool {
    matches!(id, 54 | 57..=60)
}

/// `MountID.Sets.DontDismountWhenCCed` (`MountID.cs:31`): the Rat 55, the
/// Bat 56 and the Pixie 61 — `Mount.CanDismountWithResult` (`Mount.cs:6694`)
/// refuses the dismount while the rider is `CCed`.
pub(crate) fn dont_dismount_when_cced(id: i32) -> bool {
    matches!(id, 55 | 56 | 61)
}

/// `MountID.Sets.DontHoldItems` (`MountID.cs:29`): the same Rat/Bat/Pixie
/// trio hold no item — `MowTheLawn` (`Player.cs:20310`) and the visual-hold
/// gate read it.
pub(crate) fn dont_hold_items(id: i32) -> bool {
    matches!(id, 55 | 56 | 61)
}

/// `Mount.DismountCheckResult` (`Mount.cs:268-273`) — the dismount gate's
/// outcome; `QuickMount`'s no-space ladder reads it (`Player.cs:6049`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DismountCheck {
    Succeeded,
    FailedCCed,
    FailedNoSpace,
}

pub(crate) fn mount_type_of_item(item: u16) -> Option<i32> {
    MOUNT_ITEMS
        .iter()
        .find(|(id, _)| *id == item)
        .map(|(_, m)| *m)
}

/// `BuffID.Sets.MountType` for the ported rows — each mount keeps its own
/// buff alive (`MountData.buff`).
pub(crate) fn mount_type_of_buff(buff: i32) -> Option<i32> {
    MOUNTS.iter().find(|row| row.buff == buff).map(|row| row.id)
}

/// `MountID.Count` (`MountID.cs:168`) — the number of mount rows the table
/// carries; the renderer's per-mount sheet arrays are sized by it.
pub(crate) const MOUNT_COUNT: usize = 66;

/// The index of a mount's row in [`MOUNTS`] — the key of the renderer's
/// per-mount sheet tables.
pub(crate) fn mount_index(id: i32) -> Option<usize> {
    MOUNTS.iter().position(|row| row.id == id)
}

/// `Mount.mounts[m]` lookup; `None` for ids outside the 66-row table (`0..=65`).
pub(crate) fn mount_data(id: i32) -> Option<&'static MountData> {
    // The rows are `const`s, so a found reference is genuinely 'static.
    if let Some(pos) = MOUNTS.iter().position(|row| row.id == id) {
        Some(&MOUNTS[pos])
    } else {
        None
    }
}

/// The SuperCart stat overrides (`Mount.cs:373-381` statics, read :482-485,
/// :494-497, :506-509, :2834-2837, :2858-2861) — the values the inline field
/// initialisers write (`Mount.cs:373-381`).
const SUPER_CART_RUN_SPEED: f32 = 20.0;
const SUPER_CART_DASH_SPEED: f32 = 20.0;
const SUPER_CART_ACCELERATION: f32 = 0.1;
const SUPER_CART_JUMP_HEIGHT: i32 = 15;
const SUPER_CART_JUMP_SPEED: f32 = 5.15;

/// `Player.defaultGravity` (`Player.cs:2494`, `0.4f`) — the denominator of
/// the hover fatigue rate (read at `Mount.cs:3378`).
const DEFAULT_GRAVITY: f32 = 0.4;

/// What the caller must apply after a successful [`MountState::set_mount`]:
/// the buff swap plus the hitbox growth (`SetMount` `Mount.cs:6299`,
/// :6337-6350 — the PlayerSize-delegate branch does not exist in this set).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Equip {
    /// `ClearBuff(old data.buff)` on a swap (:6277).
    pub clear_buff: Option<i32>,
    /// `AddBuff(data.buff, 3600)` (:6299).
    pub add_buff: i32,
    /// The new player height is `42 + height_boost`, bottom-anchored.
    pub height_boost: i32,
    /// `Mount.SetMount`'s swap branch (`:6277-6285`) only runs when the mount
    /// was already active — the cart flip / last boost / full rotation are
    /// cleared there.
    pub was_active: bool,
    /// `Mount.AnyTrackRider` (`Mount.cs:558-572`) on the OLD row: a minecart
    /// or a minecart-track rider (the roller skates). Only meaningful with
    /// `was_active`.
    pub track_rider: bool,
    /// The NEW row's `PlayerSize` delegate result (`Mount.cs:6317-6336`):
    /// `Some((w, h))` replaces the `42 + heightBoost` growth with the
    /// bottom-center resize to that exact size (Rat 14×14, Bat 20×18,
    /// Pixie 8×14); `None` takes the height-boost growth branch.
    pub size_override: Option<(f32, f32)>,
}

/// W4-e4 — the player snapshot `Mount.UpdateFrame`'s per-type extras read
/// (`Mount.cs:3873-4172`). The C# reads `mountedPlayer` live; the port hands
/// the tick-moment values in (the d51 `JumpDust`/`DashDust` convention — the
/// mount animator owns no player borrow). `centre`/`bottom`/`bottom_left`
/// are the C# `Center`/`Bottom`/`BottomLeft` (the port's `width`-based
/// forms); `direction` is `player.direction`; `c_mount` gates the
/// basilisk's `FloorVisuals` sandwich (`:4140`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct MountFrameContext {
    pub centre: Vec2,
    pub position: Vec2,
    pub bottom: Vec2,
    pub bottom_left: Vec2,
    pub width: f32,
    pub height: f32,
    pub direction: i32,
    pub pvx: f32,
    pub pvy: f32,
    pub c_mount: u32,
}

/// The mount instance state — `Mount` (`Mount.cs:325-383`). Plain data so the
/// per-tick `Player` clone (the draw's raw fixed-step copy) stays cheap; the
/// per-type payload `_mountSpecificData` is mirrored by `drill` (Drill 8,
/// `Mount.cs:6361-6364`), `extra_frame`/`extra_frame_counter` (ExtraFrame 35,
/// `:6365-6368`), `selective_allowed_to_fly` (Velociraptor 54,
/// `:6369-6372`) and `dash_latch` (Pirate Ship 44 / Spooky Wood 45, `:6285`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MountState {
    active: bool,
    /// `Mount._type`; -1 = none (after `Reset` :683).
    kind: i32,
    flip_draw: bool,
    frame: i32,
    frame_counter: f32,
    frame_extra: i32,
    frame_extra_counter: f32,
    frame_state: i32,
    fly_time: i32,
    idle_time: i32,
    idle_time_next: i32,
    fatigue: f32,
    fatigue_max: f32,
    /// `Player.MountFishronSpecial` cached for the Cute Fishron's (12) hover
    /// multiplier (`Mount.cs:3402-3405`). The getter needs world/rain, so the
    /// player computes it in its tick and hands it in; not part of `Reset`
    /// (it is recomputed every tick).
    fishron_special: bool,
    ability_charging: bool,
    ability_charge: i32,
    ability_cooldown: i32,
    ability_duration: i32,
    ability_active: bool,
    aiming: bool,
    should_super_cart: bool,
    walking_grace_time_left: i32,
    /// `SelectiveFlyingMountData.allowedToFly` (`Mount.cs:70-81`) — the
    /// Velociraptor's (54) `_mountSpecificData` payload: `UpdateAfterEquips`
    /// (`Mount.cs:3001-3009`) sets it to `wingsLogic > 0` every tick;
    /// `CanFly` (`:2871-2874`) reads it BEFORE the `flightTimeMax` gate.
    /// The other `_mountSpecificData` payloads (ExtraFrame 35 —
    /// `SetMount` `:6365-6368`) are M2-MOUNT-4 state and not carried yet.
    selective_allowed_to_fly: bool,
    /// `DrillMountData` (`Mount.cs:36-58`) — the Drill's (8)
    /// `_mountSpecificData` payload, newed fresh by `SetMount` (`:6361-
    /// 6364`). W4-d8 FINAL-PHASE (1): the self-contained ability state (the
    /// diode rotation, the eight beam cooldowns/targets, the `beamCooldown`
    /// gate, the crosshair pin). `Reset` does NOT clear it (the C# `Reset`
    /// `:680-699` never touches `_mountSpecificData`); `set_mount` rebuilds
    /// it on a Drill mount. The `UseDrill` mining write that consumes the
    /// beams is M2-MOUNT-4.
    drill: DrillMountData,
    /// `ExtraFrameMountData` (`Mount.cs:83-94`) — the Pirate Minecart's (35)
    /// `_mountSpecificData` payload, newed fresh by `SetMount`
    /// (`:6365-6368`): the 8-frame `Extra[142]` overlay animation
    /// (`Draw` case 35, `:5935-5965`). `Reset` never touches it; `Dismount`
    /// (`:6223`) and the `SetMount` swap (`:6285`) null the payload.
    extra_frame: i32,
    extra_frame_counter: f32,
    /// W4-f6 wiring — the Pirate Ship (44) / Spooky Wood (45) dash-start
    /// latch: the bool half of `_mountSpecificData` (`Mount.cs:3956-3963`
    /// / `:4017-4024`). The rising edge fires the 20-dust ring; `Dismount`
    /// nulls the payload (`:6223`) and the `SetMount` swap branch nulls it
    /// too (`:6285`); `Reset` never touches it.
    dash_latch: bool,

    #[cfg(test)]
    test_can_use_wings: Option<bool>,
    #[cfg(test)]
    test_additive: Option<bool>,
    #[cfg(test)]
    test_dismounts_on_item_use: Option<bool>,
    /// The splitmix64 stream behind the idle-pick stand-in (see
    /// [`MountState::update_frame`]); deliberately NOT reset by
    /// [`MountState::reset`] — the vanilla `Main.rand` it stands in for is
    /// global (`Mount.cs:680-699` never touches it either).
    idle_rng: u64,
}

impl Default for MountState {
    /// `Mount()` → `Reset()` (`Mount.cs:674-699`).
    fn default() -> Self {
        let mut state = MountState {
            active: false,
            kind: -1,
            flip_draw: false,
            frame: 0,
            frame_counter: 0.0,
            frame_extra: 0,
            frame_extra_counter: 0.0,
            frame_state: 0,
            fly_time: 0,
            idle_time: 0,
            idle_time_next: -1,
            fatigue: 0.0,
            fatigue_max: 0.0,
            fishron_special: false,
            ability_charging: false,
            ability_charge: 0,
            ability_cooldown: 0,
            ability_duration: 0,
            ability_active: false,
            aiming: false,
            should_super_cart: false,
            walking_grace_time_left: 0,
            selective_allowed_to_fly: false,
            drill: DrillMountData::default(),
            extra_frame: 0,
            extra_frame_counter: 0.0,
            dash_latch: false,
            #[cfg(test)]
            test_can_use_wings: None,
            #[cfg(test)]
            test_additive: None,
            #[cfg(test)]
            test_dismounts_on_item_use: None,
            idle_rng: IDLE_RNG_SEED,
        };
        state.reset();
        state
    }
}

/// The seed of the animator's private splitmix64 stream. The vanilla idle
/// pick reads `Main.rand.Next(900, 1500)` (`Mount.cs:4195`); the port-wide
/// `Main.rand` sequence is not reproduced (docs/ANALYSIS.md "the port-wide
/// RNG deviation"), so the animator owns a deterministic stand-in instead —
/// the same tick sequence always picks the same idle delays.
const IDLE_RNG_SEED: u64 = 0x5EED_C0FF_EE12_3456;

fn idle_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn idle_range(state: &mut u64, lo: i32, hi: i32) -> i32 {
    lo + (idle_next(state) % (hi - lo) as u64) as i32
}

impl MountState {
    /// `Mount.Reset` (`Mount.cs:680-699`) — note the vanilla quirk that
    /// `_fatigue`, `_abilityCooldown` and `_abilityDuration` are NOT zeroed.
    pub(crate) fn reset(&mut self) {
        self.active = false;
        self.kind = -1;
        self.flip_draw = false;
        self.frame = 0;
        self.frame_counter = 0.0;
        self.frame_extra = 0;
        self.frame_extra_counter = 0.0;
        self.frame_state = 0;
        self.fly_time = 0;
        self.idle_time = 0;
        self.idle_time_next = -1;
        self.fatigue_max = 0.0;
        self.ability_charging = false;
        self.ability_charge = 0;
        self.aiming = false;
        self.should_super_cart = false;
        self.walking_grace_time_left = 0;
        // `Mount.Reset` (`Mount.cs:680-699`) never touches `_mountSpecificData`
        // or its mirrors: `Dismount` (`:6223`) and the `SetMount` swap
        // (`:6285`) null the payload themselves, `Reset` does not.
    }

    /// W4-f6 wiring — `Mount._frameExtra` read for the dash-ring emitters
    /// (the POST-increment value, `Mount.cs:3890` runs before the ring).
    pub(crate) fn frame_extra(&self) -> i32 {
        self.frame_extra
    }

    /// `Mount.Draw` case 35 (`Mount.cs:5935-5963`) — the Pirate Minecart
    /// overlay's 8-frame `Extra[142]` animation (`_mountSpecificData` frame
    /// and frameCounter). The C# mutates the payload inside Draw while
    /// `shadow == 0`; the port runs the same step once per tick with the
    /// tick's velocity.
    pub(crate) fn pirate_extra_frame(&self) -> i32 {
        self.extra_frame
    }

    pub(crate) fn update_extra_frame(&mut self, vx: f32) {
        if self.kind != 35 {
            return;
        }
        if vx.abs() > 1.0 {
            self.extra_frame_counter += (vx * 0.4).abs().min(2.0);
            while self.extra_frame_counter > 6.0 {
                self.extra_frame_counter -= 6.0;
                self.extra_frame += 1;
                if (self.extra_frame > 2 && self.extra_frame < 5) || self.extra_frame > 7 {
                    self.extra_frame = 0;
                }
            }
        } else {
            self.extra_frame_counter += 1.0;
            while self.extra_frame_counter > 6.0 {
                self.extra_frame_counter -= 6.0;
                self.extra_frame += 1;
                if self.extra_frame > 5 {
                    self.extra_frame = 5;
                }
            }
        }
    }

    /// W4-f6 wiring — `Mount.UpdateFrame`'s per-type extras head
    /// (`Mount.cs:3667-4172`), the dust-bearing subset: the case-10/47
    /// dash-window `state = 5` re-route + `_frameExtra` latch (`:3879-3895`),
    /// the case-44 forced-run + `_mountSpecificData` bool latch
    /// (`:3950-3963`), the case-45 latch (`:4012-4024`) and the case-14
    /// Basilisk dusts (the `basiliskCharge` fold is player-side, `:4123`).
    /// `snap` is the player read at the C# call
    /// moment; the emitters queue onto `dust_out` (the live
    /// `mount_dust::MountDustRequest` channel — the drain draws on
    /// `UpdatePlayers`).
    /// Returns the possibly re-routed state for the frame-table switch.
    /// The non-dust extras (drill rotation `:3532-3557`, the 8/17/43/54
    /// extras tails) stay with their machines. The Golf Cart (17) tail
    /// (`Mount.cs:4667-4672`) is wired: the `17` arm queues the two
    /// `EmitGolfCartWheelDust` probes (`MountDustRequest::GolfCartWheelDust`,
    /// `mount_dust.rs` — `Next(5)` + solid probe + `KillTile_MakeTileDust`),
    /// and the every-tick `EmitGolfCartlight` is
    /// `player_lights::golf_cart_lights`. The
    /// `cMount == 0` FloorVisuals
    /// hop (`:4140-4145`) is returned by [`Self::update_frame_extras`] (the
    /// caller applies it around its `FloorVisuals` pass).
    pub(crate) fn frame_extras(
        &mut self,
        state: i32,
        vx: f32,
        vy: f32,
        snap: &crate::mount_dust::MountFrameSnap,
        dust_out: &mut Vec<crate::mount_dust::MountDustRequest>,
    ) -> i32 {
        use crate::mount_dust::MountDustRequest as Req;
        let vel = glam::Vec2::new(vx, vy);
        let center = glam::Vec2::new(snap.center_x, snap.center_y);
        let pos = glam::Vec2::new(snap.pos_x, snap.pos_y);
        let bottom_left = glam::Vec2::new(snap.pos_x, snap.pos_y + snap.height);
        match self.kind {
            // `:3873-3946` — the Unicorn/horses/Goat dash window.
            10 | 40 | 41 | 42 | 47 => {
                let flag7 = vx.abs() > self.dash_speed() - self.run_speed() / 2.0;
                let mut state = state;
                if state == FRAME_RUNNING {
                    // `:3880-3895` — the dash-start window + the latch.
                    let mut flag8 = false;
                    if flag7 {
                        state = FRAME_DASHING;
                        if self.frame_extra < 6 {
                            flag8 = true;
                        }
                        self.frame_extra += 1;
                    } else {
                        self.frame_extra = 0;
                    }
                    // `:3896-3922` — the ring (the POST-increment extra).
                    if (self.kind == 10 || self.kind == 47) && flag8 {
                        let anchor =
                            center + glam::Vec2::new(snap.width * snap.facing as f32, 0.0);
                        dust_out.push(Req::UnicornGoatRing {
                            kind: self.kind,
                            anchor,
                            frame_extra: self.frame_extra,
                            run_speed: self.run_speed(),
                            vx,
                        });
                    }
                }
                // `:3924-3932` - the Unicorn body (ANY state, flag7).
                if self.kind == 10 && flag7 {
                    dust_out.push(Req::UnicornBody {
                        pos,
                        width: snap.width as i32,
                        height: snap.height as i32,
                    });
                }
                // `:3933-3945` - the WoF goat's flames: `type == 47 && flag7`
                // and `velocity.Y == 0`, probing the tile row below the feet.
                if self.kind == 47 && flag7 && vy == 0.0 {
                    let tx = (center.x as i32) / 16;
                    let ty = ((pos.y + snap.height - 1.0) as i32) / 16 + 1;
                    dust_out.push(Req::WofGoatFlames {
                        tx,
                        ty,
                        position: glam::Vec2::new(
                            tx as f32 * 16.0 + 8.0,
                            (ty - 1) as f32 * 16.0 + 16.0,
                        ),
                    });
                }
                state
            }
            // `:3948-4008` — the Pirate Ship: forced run + the bool latch.
            44 => {
                // `Mount.cs:3619` stored `_frameState = state` before the
                // extras switch, and `RunSpeed` in case 44 (`:3951`, `:3988`)
                // reads that state (`_type == 44 && _frameState == 2` →
                // `runSpeed + 4`, `:469-472`). `frame_extras` runs before
                // `update_frame_with_state`, so evaluate RunSpeed against
                // the incoming `state`, not the stale `self.frame_state`.
                let run_speed = self.run_speed_for_state(state);
                let flag3 = vx.abs() > self.dash_speed() - run_speed / 4.0;
                if self.dash_latch && !flag3 {
                    self.dash_latch = false; // `:3957-3960`
                } else if !self.dash_latch && flag3 {
                    self.dash_latch = true; // `:3961-3963`
                    let anchor =
                        center + glam::Vec2::new(snap.width * snap.facing as f32, 0.0);
                    dust_out.push(Req::DashRing20 {
                        dust_type: 228,
                        anchor,
                        run_speed,
                        vel,
                    });
                }
                // `:3988-4007` — the run puff gate draws EVERY tick.
                dust_out.push(Req::PirateRunPuff {
                    bottom: glam::Vec2::new(
                        snap.pos_x + snap.width * 0.5,
                        snap.pos_y + snap.height,
                    ),
                    width: snap.width as i32,
                    run_speed,
                    vx,
                });
                FRAME_RUNNING // `:3950` — `state = 1`
            }
            // `:4010-4073` — the Spooky Wood: latch ring + dash body.
            45 => {
                let flag5 = vx.abs() > self.dash_speed() * 0.9;
                if self.dash_latch && !flag5 {
                    self.dash_latch = false; // `:4018-4021`
                } else if !self.dash_latch && flag5 {
                    self.dash_latch = true; // `:4022-4024`
                    let anchor =
                        center + glam::Vec2::new(snap.width * snap.facing as f32, 0.0);
                    dust_out.push(Req::DashRing20 {
                        dust_type: 6,
                        anchor,
                        run_speed: self.run_speed(),
                        vel,
                    });
                }
                if flag5 {
                    // `:4049-4071` — the body (SelectRandom(6,6,31)).
                    dust_out.push(Req::SpookyBody { center, vel });
                }
                state
            }
            // `:4111-4171` — the Basilisk charge fold + run/charge dusts.
            // `Player.basiliskCharge` (`Player.cs:842`) is PLAYER state
            // (survives the dismount); the caller owns it — the fold runs
            // player-side (`update_frame_visuals`) and arrives via snap.
            14 => {
                dust_out.push(Req::Basilisk {
                    charge: snap.basilisk_charge,
                    center,
                    bottom_left,
                    width: snap.width as i32,
                    facing: snap.facing,
                    vel,
                    vx,
                    vy,
                    run_speed: self.run_speed(),
                });
                state
            }
            // `:4667-4672` — the Golf Cart (17) tail: two `EmitGolfCartWheelDust`
            // probes while `state` is not 2/0/3/4; the every-tick
            // `EmitGolfCartlight` is `player_lights::golf_cart_lights`.
            17 => {
                if state != 2 && state != 0 && state != 3 && state != 4 {
                    let dir = snap.facing as f32;
                    let bottom =
                        glam::Vec2::new(snap.pos_x + snap.width * 0.5, snap.pos_y + snap.height);
                    dust_out.push(Req::GolfCartWheelDust {
                        leg_spot: bottom + glam::Vec2::new(dir * -20.0, 0.0),
                    });
                    dust_out.push(Req::GolfCartWheelDust {
                        leg_spot: bottom + glam::Vec2::new(dir * 20.0, 0.0),
                    });
                }
                state
            }
            _ => state,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// `Mount.UpdateEffects` (`Mount.cs:4859`): the Super Cart flag rides the
    /// cart set (`MountID.Sets.Cart`) and the player's unlock/enable pair.
    /// The flag then overrides the run/dash/acceleration/jump getters
    /// (`:482-509`, `:2834-2861`).
    pub(crate) fn set_should_super_cart(&mut self, value: bool) {
        self.should_super_cart = value;
    }

    pub(crate) fn kind(&self) -> i32 {
        self.kind
    }

    pub(crate) fn frame(&self) -> i32 {
        self.frame
    }

    pub(crate) fn frame_state(&self) -> i32 {
        self.frame_state
    }

    /// `Mount.RunningGraceTime` (:407).
    pub(crate) fn running_grace_time(&self) -> i32 {
        self.walking_grace_time_left
    }

    /// `Mount.UpdateFrame` (`Mount.cs:3611-4554`) — the ground subset: the
    /// head (state change, the idle timer, the walking grace) plus the frame
    /// table arms standing/idle, running, in-air, flying, swimming and
    /// dashing (the state selector never emits 5; [`Self::frame_extras`]
    /// re-routes the dash mounts' running tick to it). The ported per-type
    /// extras of `:3667-4172` (the dash-window latches and their dust
    /// emitters) live in [`Self::frame_extras`]; the in-air frame overrides
    /// (`:4377-4490`) are ported inline in the `FRAME_IN_AIR` arm. `grappling`
    /// is `Player.grappling[0] >= 0` (the Velociraptor (54) in-air arm reads
    /// it, `:4436`).
    pub(crate) fn update_frame(
        &mut self,
        state: i32,
        vx: f32,
        vy: f32,
        just_jumped: bool,
        control_down: bool,
        sliding: bool,
        dash: i32,
        dash_delay: i32,
        grappling: bool,
    ) {
        self.update_frame_with_state(
            state, state, vx, vy, just_jumped, control_down, sliding, dash, dash_delay, grappling,
            false, false, false,
        );
    }

    /// [`Self::update_frame`] with the incoming state split from the frame-table
    /// branch: the C# stores `_frameState = state` once (`Mount.cs:3619`) and the
    /// per-type extras may rewrite only the LOCAL `state` (`:3782`, `:3950`).
    /// `wet` is `Player.wet` (the LavaShark (49) extras head, `:3734`).
    /// `wing_gate` is the Velociraptor (54) wing-animation gate of
    /// `UpdateFrame_Velociraptor` (`:4564-4565`): `(num2 > 0 &&
    /// !ArmorIDs.Wing.Sets.AlwaysAnimated[num2]) ||
    /// ShouldDrawWingsThatAreAlwaysAnimated(ignoreMounts: true)`, computed by
    /// the caller from `Player.wings`/`wingsLogic`.
    pub(crate) fn update_frame_with_state(
        &mut self,
        state: i32,
        frame_branch: i32,
        vx: f32,
        vy: f32,
        just_jumped: bool,
        control_down: bool,
        sliding: bool,
        dash: i32,
        dash_delay: i32,
        grappling: bool,
        wet: bool,
        is_display_doll_or_inanimate: bool,
        wing_gate: bool,
    ) {
        let Some(row) = self.data() else { return };
        // `:3613-3641`: a state change resets the counter — unless the row is
        // one of the four that keep their counter across the switch (48/56/61
        // and the rat 55, whose sliding arm rides `Player.sliding`).
        if self.frame_state != state {
            // `:3615-3618`: the bat (56) resets on the dash-state switch.
            if self.kind == 56
                && ((self.frame_state == 5 && (dash <= 0 || dash_delay >= 0))
                    || (self.frame_state != 5 && dash > 0 && dash_delay < 0))
            {
                self.frame_counter = 0.0;
            }
            self.frame_state = state;
            let mut flag = true;
            if self.kind == 48 && (state == 1 || state == 2) {
                flag = false; // :3621-3624
            }
            if self.kind == 56 && (state == 1 || state == 4 || state == 2) {
                flag = false; // :3625-3628
            }
            if self.kind == 61 && (state == 1 || state == 4 || state == 2) {
                flag = false; // :3629-3632
            }
            if self.kind == 55 && (state == 1 || state == 5 || state == 4 || (state == 2 && sliding))
            {
                flag = false; // :3633-3636
            }
            if flag {
                self.frame_counter = 0.0;
            }
        }
        // `:3642-3645`: any non-standing state clears the idle timer.
        if state != FRAME_STANDING {
            self.idle_time = 0;
        }
        // `:3646-3649`: a display doll / inanimate mount never idles.
        if is_display_doll_or_inanimate {
            self.idle_time = 0;
        }
        // `:3650-3661`: the walking grace — full on any rest tick, decays in
        // the air, zeroed by a jump or a held downward fall.
        if vy == 0.0 {
            self.walking_grace_time_left = row.walking_grace_time_max;
        } else if self.walking_grace_time_left > 0 {
            self.walking_grace_time_left -= 1;
        }
        if just_jumped || (control_down && vy > 0.0) {
            self.walking_grace_time_left = 0;
        }
        // `:3662-3666`: `emitsLight` — the row's `light_color` is fed to the
        // tile-light pass (rows 8/45/49 set it); the feed itself is the
        // player-light lane (see the note in [`Self::update_frame`]).
        // `:3667-4172` — the per-type extras head, pure subset: the state
        // re-routes (55 sliding/4/1/5, 56 dash/2, 52 4, 5 reset, 7 force 2,
        // 48 force 1, 49 wet, 54 4→3/2 + fly promotion, 61 4→2) and the
        // 9/17/39/46/50 `_frameExtra` ramps. The rotation tails (8 Drill
        // `Mount.cs:3823-3872` tile-slope tilt via `Collision.GetTileRotation`,
        // 43 Pogo `:3748-3762` trick/lean tilt, 49 Shark `:3732-3747`
        // `fullRotation`/`fullRotationOrigin`) write `Player.fullRotation` and
        // run in `player.rs` `mount_update_frame`; the 17 Golf Cart tail
        // (`:4667-4672`) — two `EmitGolfCartWheelDust` probes (state not
        // 2/0/3/4) + the every-tick `EmitGolfCartlight` — is queued from
        // `frame_extras`' kind-17 arm, with the 5-ray headlight fed by
        // `player_lights::golf_cart_lights`.
        let mut state = frame_branch;
        match self.kind {
            55 => {
                if sliding {
                    self.frame_state = FRAME_RUNNING;
                    state = FRAME_RUNNING;
                } else if state == FRAME_SWIMMING {
                    self.frame_state = FRAME_IN_AIR; // `:3688-3690`
                    state = FRAME_IN_AIR;
                } else if (state == FRAME_RUNNING || state == FRAME_DASHING)
                    && vx.abs() > 4.0
                {
                    self.frame_state = FRAME_DASHING; // `:3691-3697`
                    state = FRAME_DASHING;
                }
            }
            56 => {
                if dash > 0 && dash_delay < 0 {
                    self.frame_state = FRAME_DASHING; // `:3701-3704`
                    state = FRAME_DASHING;
                } else if state != FRAME_STANDING && state != FRAME_RUNNING {
                    self.frame_state = FRAME_IN_AIR; // `:3705-3708`
                    state = FRAME_IN_AIR;
                }
            }
            52 => {
                if state == FRAME_SWIMMING {
                    state = FRAME_IN_AIR; // `:3710-3714` (branch only)
                }
            }
            5 => {
                if state != FRAME_IN_AIR {
                    self.frame_extra = 0; // `:3722-3728`
                    self.frame_extra_counter = 0.0;
                }
            }
            7 => {
                state = FRAME_IN_AIR; // `:3729-3731`
            }
            48 => {
                state = FRAME_RUNNING; // `:4074-4076` (branch only)
            }
            17 => {
                // `Mount.cs:4622-4673` — `UpdateFrame_GolfCart`: the idle
                // exhaust `_frameExtra` ramp (`:4624-4666`). The tail
                // (`:4667-4672`) — two `EmitGolfCartWheelDust` calls while
                // `state` is not 2/0/3/4 (`:4718-4748`; queued as
                // `MountDustRequest::GolfCartWheelDust` from `frame_extras`'
                // kind-17 arm) and the every-tick `EmitGolfCartlight`
                // (`:4672`/`:4693-4711`, `player_lights::golf_cart_lights`) —
                // is wired.
                if state != FRAME_IN_AIR {
                    if self.frame_extra_counter != 0.0 || self.frame_extra != 0 {
                        if self.frame_extra_counter == -1.0 {
                            self.frame_extra_counter = 0.0;
                            self.frame_extra = 1;
                        }
                        self.frame_extra_counter += 1.0;
                        if self.frame_extra_counter >= 6.0 {
                            self.frame_extra_counter = 0.0;
                            if self.frame_extra > 0 {
                                self.frame_extra -= 1;
                            }
                        }
                    } else {
                        self.frame_extra = 0;
                        self.frame_extra_counter = 0.0;
                    }
                } else if vy >= 0.0 {
                    if self.frame_extra < 1 {
                        self.frame_extra = 1;
                    }
                    if self.frame_extra == 2 {
                        self.frame_extra_counter = -1.0;
                    } else {
                        self.frame_extra_counter += 1.0;
                        if self.frame_extra_counter >= 6.0 {
                            self.frame_extra_counter = 0.0;
                            if self.frame_extra < 2 {
                                self.frame_extra += 1;
                            }
                        }
                    }
                }
            }
            49 => {
                if state != FRAME_SWIMMING && wet {
                    self.frame_state = FRAME_SWIMMING; // `:3734-3736`
                    state = FRAME_SWIMMING;
                }
                // `Mount.cs:3738-3745` also writes
                // `fullRotation = velocity.Y * 0.05 * sign(direction)` and
                // `fullRotationOrigin = (width/2, height/2)` — applied in
                // player.rs `mount_update_frame` (needs
                // `Player.direction`/`width`/`height`/`fullRotation`).
            }
            9 => {
                // `:3763-3778` — the Scutlix idle turret band.
                if !self.aiming {
                    self.frame_extra_counter += 1.0;
                    if self.frame_extra_counter >= 12.0 {
                        self.frame_extra_counter = 0.0;
                        self.frame_extra += 1;
                        if self.frame_extra >= 6 {
                            self.frame_extra = 0;
                        }
                    }
                }
            }
            39 => {
                // `:4077-4088` — the 39 row's 0-5 `_frameExtra` ramp.
                self.frame_extra_counter += 1.0;
                if self.frame_extra_counter > 6.0 {
                    self.frame_extra_counter = 0.0;
                    self.frame_extra += 1;
                    if self.frame_extra > 5 {
                        self.frame_extra = 0;
                    }
                }
            }
            46 => {
                // `:3779-3822` — the Santank turret band (12-23 idle, 24-26 aim).
                if state != FRAME_STANDING {
                    state = FRAME_RUNNING;
                }
                if !self.aiming {
                    if state == FRAME_STANDING {
                        self.frame_extra = 12;
                        self.frame_extra_counter = 0.0;
                    } else {
                        if self.frame_extra < 12 {
                            self.frame_extra = 12;
                        }
                        self.frame_extra_counter += vx.abs();
                        if self.frame_extra_counter >= 8.0 {
                            self.frame_extra_counter = 0.0;
                            self.frame_extra += 1;
                            if self.frame_extra >= 24 {
                                self.frame_extra = 12;
                            }
                        }
                    }
                } else {
                    if self.frame_extra < 24 {
                        self.frame_extra = 24;
                    }
                    self.frame_extra_counter += 1.0;
                    if self.frame_extra_counter >= 3.0 {
                        self.frame_extra_counter = 0.0;
                        self.frame_extra += 1;
                        if self.frame_extra >= 27 {
                            self.frame_extra = 24;
                        }
                    }
                }
            }
            50 => {
                // `:4089-4110` — the Queen Slime's flight fan.
                if vy == 0.0 {
                    self.frame_extra_counter = 0.0;
                    self.frame_extra = 3;
                } else {
                    self.frame_extra_counter += 1.0;
                    if self.fly_time > 0 {
                        self.frame_extra_counter += 1.0;
                    }
                    if self.frame_extra_counter > 7.0 {
                        self.frame_extra_counter = 0.0;
                        self.frame_extra += 1;
                        if self.frame_extra > 3 {
                            self.frame_extra = 0;
                        }
                    }
                }
            }
            54 => {
                // `UpdateFrame_Velociraptor` (`Mount.cs:4556-4573`): the
                // swimming state rewrites via `allowedToFly` (`:4559-4562`),
                // then the air/flying pair promotes to flying only while the
                // wing-animation gate holds (`:4563-4568`); otherwise state 3
                // demotes to 2 (`:4569-4572`).
                if state == FRAME_SWIMMING {
                    state = if self.selective_allowed_to_fly {
                        FRAME_FLYING
                    } else {
                        FRAME_IN_AIR
                    };
                }
                let num = state == FRAME_IN_AIR || state == FRAME_FLYING;
                if num && self.selective_allowed_to_fly && wing_gate {
                    state = FRAME_FLYING; // `:4563-4568`
                } else if state == FRAME_FLYING {
                    state = FRAME_IN_AIR; // `:4569-4572`
                }
            }
            61 => {
                // `:3669-3679` — the Pixie's fairy-light head + 4→2.
                if self.frame_state == FRAME_SWIMMING {
                    self.frame_state = FRAME_IN_AIR;
                    state = FRAME_IN_AIR;
                }
            }
            _ => {}
        }
        let state = if self.kind == 61 && state == FRAME_SWIMMING {
            FRAME_IN_AIR
        } else {
            state
        };
        match state {
            FRAME_STANDING => {
                // `:4175-4214`: the idle timer. The per-type ranges are the
                // C#'s (`Main.rand.Next(min, max)`): 17 → 120-300, 2 → 600-900,
                // 55 → 120-420, 62-65 → 900-1500; every other row picks
                // 900-1500. The stand-in stream replaces `Main.rand`
                // (docs/ANALYSIS.md "the port-wide RNG deviation"), so the
                // extra vanilla draw of the per-type overrides is not
                // reproduced. The Bee (5) arm (`Mount.cs:4178-4192`) runs on
                // EVERY standing tick, regardless of `_idleTime`: with
                // fatigue it arms the one-tick delay only at `_idleTime == 0`;
                // with zero fatigue it rewrites `_idleTime = 0;
                // _idleTimeNext = 2` every tick BEFORE the `:4213` increment,
                // so the counter stays at 1 and the bee never enters the
                // idle band.
                if row.idle.count != 0 {
                    if self.kind == 5 {
                        if self.fatigue != 0.0 {
                            if self.idle_time == 0 {
                                self.idle_time_next = self.idle_time + 1; // `:4182-4185`
                            }
                        } else {
                            self.idle_time = 0; // `:4187-4191`
                            self.idle_time_next = 2;
                        }
                    } else if self.idle_time == 0 {
                        let (lo, hi) = match self.kind {
                            17 => (120, 300),
                            2 => (600, 900),
                            55 => (120, 420),
                            _ => (900, 1500),
                        };
                        self.idle_time_next = idle_range(&mut self.idle_rng, lo, hi);
                    }
                    self.idle_time += 1; // `:4213`
                }
                self.frame_counter += 1.0;
                // `:4218-4222`: the idle band's delay; the Bee's stretches as
                // fatigue builds (`2 - fatigue/fatigueMax`).
                let mut idle_delay = row.idle.delay as f32;
                if self.kind == 5 && self.fatigue_max > 0.0 {
                    idle_delay *= 2.0 - self.fatigue / self.fatigue_max;
                }
                if row.idle.count != 0 && self.idle_time >= self.idle_time_next {
                    // `:4224-4235`: the rat (55) walks its own idle-frame table
                    // instead of the linear band.
                    if self.kind == 55 {
                        let num32 = ((self.idle_time - self.idle_time_next) as f32
                            / idle_delay
                            / row.idle.count as f32
                            * RAT_IDLE_FRAMES.len() as f32) as i32;
                        if num32 >= RAT_IDLE_FRAMES.len() as i32 {
                            self.frame_counter = 0.0;
                            self.frame = row.standing.start;
                            self.idle_time = 0;
                        } else {
                            self.frame = row.idle.start + RAT_IDLE_FRAMES[num32 as usize];
                        }
                        return;
                    }
                    // `:4239-4274`: the idle band; type 55's rat table is
                    // outside this set.
                    let num33 = ((self.idle_time - self.idle_time_next) as f32 / idle_delay) as i32;
                    if num33 >= row.idle.count {
                        if row.idle.loops {
                            // `:4242-4251`: loop back; the Chillet family
                            // (62-65) breaks the loop 1-in-20 so it stands up.
                            self.idle_time = self.idle_time_next;
                            self.frame = row.idle.start;
                            if matches!(self.kind, 62..=65)
                                && idle_next(&mut self.idle_rng) % 20 == 0
                            {
                                self.frame_counter = 0.0;
                                self.frame = row.standing.start;
                                self.idle_time = 0;
                            }
                        } else {
                            // `:4253-4258`: back to standing.
                            self.frame_counter = 0.0;
                            self.frame = row.standing.start;
                            self.idle_time = 0;
                        }
                    } else {
                        self.frame = row.idle.start + num33;
                        // `:4262-4273`: the out-of-range guards.
                        if self.frame < row.idle.start
                            || self.frame >= row.idle.start + row.idle.count
                        {
                            self.frame = if row.idle.loops {
                                row.idle.start
                            } else {
                                row.standing.start
                            };
                        }
                    }
                    // `:4275-4283`: the Bee mirrors the idle frame into
                    // `_frameExtra` (its wing band), the GolfCart zeroes the
                    // body frame instead.
                    if self.kind == 5 {
                        self.frame_extra = self.frame;
                    }
                    if self.kind == 17 {
                        self.frame_extra = self.frame;
                        self.frame = 0;
                    }
                } else {
                    // `:4287-4295`: the standing loop.
                    if self.frame_counter > row.standing.delay as f32 {
                        self.frame_counter -= row.standing.delay as f32;
                        self.frame += 1;
                    }
                    if self.frame < row.standing.start
                        || self.frame >= row.standing.start + row.standing.count
                    {
                        self.frame = row.standing.start;
                    }
                }
            }
            FRAME_RUNNING => {
                // `:4299-4325`: the counter speed per type. The Scutlix/Santank
                // (9/46) reverse under `flipDraw`; PirateShip (44) paces at a
                // quarter with a 1 floor; DarkMageBook (48) an eighth with a
                // 0.5 floor; QueenSlime (50) half; Rat (55) uses the vector
                // length while sliding; Bat (56) clamps to 1..2.
                let vel_len = (vx * vx + vy * vy).sqrt();
                let num25 = match self.kind {
                    9 | 46 => {
                        if self.flip_draw {
                            -vx.abs()
                        } else {
                            vx.abs()
                        }
                    }
                    44 => (vx.abs() * 0.25).max(1.0),
                    48 => (vel_len * 0.125).max(0.5),
                    50 => vx.abs() * 0.5,
                    55 => {
                        if sliding {
                            vel_len
                        } else {
                            vx.abs()
                        }
                    }
                    56 => (vel_len * 0.5).clamp(1.0, 2.0),
                    _ => vx.abs(),
                };
                self.frame_counter += num25;
                if num25 >= 0.0 {
                    if self.frame_counter > row.running.delay as f32 {
                        self.frame_counter -= row.running.delay as f32;
                        self.frame += 1;
                    }
                    if self.frame < row.running.start
                        || self.frame >= row.running.start + row.running.count
                    {
                        self.frame = row.running.start;
                    }
                } else {
                    // `:4339-4350` — the reversed band (Scutlix flipDraw).
                    if self.frame_counter < 0.0 {
                        self.frame_counter += row.running.delay as f32;
                        self.frame -= 1;
                    }
                    if self.frame < row.running.start
                        || self.frame >= row.running.start + row.running.count
                    {
                        self.frame = row.running.start + row.running.count - 1;
                    }
                }
            }
            FRAME_IN_AIR => {
                // `:4377-4490`: one step per in-air delay, then the per-type
                // overrides. The 56/61 pace on `velocity.Length() * 0.5`
                // clamped to 1..2 (`:4380-4383`).
                let mut num26 = 1.0;
                if self.kind == 56 || self.kind == 61 {
                    num26 = ((vx * vx + vy * vy).sqrt() * 0.5).clamp(1.0, 2.0);
                }
                // `:4384` — the pre-increment frame the 62-65 arm reads.
                let frame_before = self.frame;
                self.frame_counter += num26;
                if self.frame_counter > row.in_air.delay as f32 {
                    self.frame_counter -= row.in_air.delay as f32;
                    self.frame += 1;
                }
                if self.frame < row.in_air.start
                    || self.frame >= row.in_air.start + row.in_air.count
                {
                    self.frame = row.in_air.start;
                }
                // `:4395-4411` — the Chillet family (62-65): the pre-increment
                // frame seeds the counter, then the 6-tick window pins frame 5.
                if matches!(self.kind, 62..=65) {
                    let mut num27 = row.in_air.delay - 1;
                    if frame_before < 4 {
                        self.frame_counter = num27 as f32;
                    }
                    num27 = 6;
                    if self.frame_counter < num27 as f32 {
                        self.frame = 5;
                    } else {
                        self.frame_counter = num27 as f32;
                    }
                } else if self.kind == 4 {
                    // `:4412-4422` — the Turtle: rising = 3, falling = 6.
                    self.frame = if vy < 0.0 { 3 } else { 6 };
                } else if self.kind == 52 || self.kind == 55 {
                    // `:4423-4433` — the Wolf/Rat: rising snaps to the first
                    // in-air frame; the last frame clears the counter.
                    if vy < 0.0 {
                        self.frame = row.in_air.start;
                    }
                    if self.frame == row.in_air.start + row.in_air.count - 1 {
                        self.frame_counter = 0.0;
                    }
                } else if self.kind == 54 {
                    // `:4434-4461` — the Velociraptor: hooking re-uses the
                    // last frame's counter while moving, pins 7 while still;
                    // without a hook rising clears the last counter and any
                    // other vertical motion pins 7.
                    let vel_len = (vx * vx + vy * vy).sqrt();
                    if grappling {
                        if vel_len > 0.01 {
                            if self.frame == row.in_air.start + row.in_air.count - 1 {
                                self.frame_counter = 0.0;
                            }
                        } else {
                            self.frame = 7;
                        }
                    } else if vy < 0.0 {
                        if self.frame == row.in_air.start + row.in_air.count - 1 {
                            self.frame_counter = 0.0;
                        }
                    } else {
                        self.frame = 7;
                    }
                } else if self.kind == 5 {
                    // `:4462-4475` — the Bee wings walk the FLYING band on
                    // `_frameExtraCounter`, which fills slower as fatigue
                    // builds (`6 - 4 * fatigue/max`).
                    self.frame_extra_counter += 6.0 - 4.0 * (self.fatigue / self.fatigue_max);
                    if self.frame_extra_counter > row.flying.delay as f32 {
                        self.frame_extra += 1;
                        self.frame_extra_counter -= row.flying.delay as f32;
                    }
                    if self.frame_extra < row.flying.start
                        || self.frame_extra >= row.flying.start + row.flying.count
                    {
                        self.frame_extra = row.flying.start;
                    }
                } else if self.kind == 23 {
                    // `:4476-4488` — the WitchBroom: a slow fall pins the
                    // first frame, a fast one advances a second time.
                    let num28 = (vx * vx + vy * vy).sqrt();
                    if num28 < 1.0 {
                        self.frame = 0;
                        self.frame_counter = 0.0;
                    } else if num28 > 5.0 {
                        self.frame_counter += 1.0;
                    }
                }
            }
            FRAME_FLYING => {
                // `:4353-4376`: the flight loop. The Bat/Pixie (56/61) pace on
                // `velocity.Length()*0.5` clamped 1..2; the Velociraptor (54)
                // shortens its delay by 2 while `_flyTime > 0`.
                let vel_len = (vx * vx + vy * vy).sqrt();
                let mut num29 = 1.0;
                if self.kind == 56 || self.kind == 61 {
                    num29 = (vel_len * 0.5).clamp(1.0, 2.0);
                }
                self.frame_counter += num29;
                let mut delay = row.flying.delay;
                if self.kind == 54 && self.fly_time > 0 {
                    delay -= 2;
                }
                if self.frame_counter > delay as f32 {
                    self.frame_counter -= delay as f32;
                    self.frame += 1;
                }
                if self.frame < row.flying.start
                    || self.frame >= row.flying.start + row.flying.count
                {
                    self.frame = row.flying.start;
                }
            }
            FRAME_SWIMMING => {
                // `:4491-4509`: the swim loop paces on the integer-truncated
                // speed average; the Flamingo (37) pins frame 4 at rest.
                self.frame_counter += ((vx.abs() + vy.abs()) / 2.0) as i32 as f32;
                if self.frame_counter > row.swim.delay as f32 {
                    self.frame_counter -= row.swim.delay as f32;
                    self.frame += 1;
                }
                if self.frame < row.swim.start
                    || self.frame >= row.swim.start + row.swim.count
                {
                    self.frame = row.swim.start;
                }
                if self.kind == 37 && vx == 0.0 {
                    self.frame = 4;
                }
            }
            FRAME_DASHING => {
                // W4-e4 — `:4510-4548`: the dash loop. `num25` = |vx| for
                // every mount but the Scutlix (9), whose flipDraw reverses
                // the sign; the counter paces on it, the frame wraps the
                // dashing set (the negative branch is the Scutlix-only
                // reverse — no ported row reaches it with num25 < 0).
                let num25 = if self.kind != 9 {
                    vx.abs()
                } else if !self.flip_draw {
                    vx.abs()
                } else {
                    0.0 - vx.abs()
                };
                self.frame_counter += num25;
                if num25 >= 0.0 {
                    if self.frame_counter > row.dashing.delay as f32 {
                        self.frame_counter -= row.dashing.delay as f32;
                        self.frame += 1;
                    }
                    if self.frame < row.dashing.start
                        || self.frame >= row.dashing.start + row.dashing.count
                    {
                        self.frame = row.dashing.start;
                    }
                } else {
                    if self.frame_counter < 0.0 {
                        self.frame_counter += row.dashing.delay as f32;
                        self.frame -= 1;
                    }
                    if self.frame < row.dashing.start
                        || self.frame >= row.dashing.start + row.dashing.count
                    {
                        self.frame = row.dashing.start + row.dashing.count - 1;
                    }
                }
            }
            _ => {
                // `:4173-4549` — no default arm: a state outside 0..=5 does
                // nothing in the C# (the port never emits one).
            }
        }
        // `:4550-4553` — the Chillet family's dash window pins frame 5 after
        // the switch (`dashDelay` in -5..-1).
        if matches!(self.kind, 62..=65) && dash_delay < 0 && dash_delay >= -5 {
            self.frame = 5;
        }
    }

    /// F1 — the ONE piece of `Mount.UpdateFrame`'s per-type extras
    /// (`Mount.cs:3667-4172`) that [`Self::frame_extras`] cannot hand back:
    /// the basilisk's `FloorVisuals` sandwich (`:4140-4145`). It needs the
    /// caller's `cMount` and mutates the player position between the two
    /// dust batches, so it returns the `±24` shift instead.
    ///
    /// The extras themselves (the `_frameExtra` ramp, the wolf/witch dash
    /// latches, the charge fold and every emitter) run ONCE per tick in
    /// `frame_extras` (and the caller's charge fold, `:4117-4124`) — this
    /// function used to carry a second, live copy of all of them, so every
    /// dust batch drew twice and `basiliskCharge` filled in 90 ticks
    /// instead of 180. `state`/`basilisk_charge` stay in the signature for
    /// the caller's call site.
    pub(crate) fn update_frame_extras(
        &mut self,
        _state: i32,
        vx: f32,
        vy: f32,
        ctx: &MountFrameContext,
        _basilisk_charge: &mut f32,
    ) -> Option<Vec2> {
        if self.kind != 14 {
            return None;
        }
        // `:4113` — `|velocity.X| > RunSpeed / 2`; `:4129` — `velocity.Y == 0`.
        if vx.abs() <= self.run_speed() / 2.0 || vy != 0.0 {
            return None;
        }
        // `:4140` — `cMount == 0` (an undyed mount; every dye item, ported or
        // not, has a nonzero id — see `dye::shader_id_for`), so the sandwich
        // only runs in the default mount slot.
        if ctx.c_mount != 0 {
            return None;
        }
        // `:4114` — `num = Sign(velocity.X)`, the shift direction.
        Some(Vec2::new(
            crate::mount_dust::math_sign(ctx.pvx) as f32 * 24.0,
            0.0,
        ))
    }

    pub(crate) fn fly_time(&self) -> i32 {
        self.fly_time
    }

    pub(crate) fn data(&self) -> Option<&'static MountData> {
        if !self.active {
            return None;
        }
        mount_data(self.kind)
    }

    /// `Mount.AllowDirectionChange` (`Mount.cs:634-645`): true for every
    /// mount except the Scutlix (9), whose ability cooldown must be under
    /// half the row's (`_abilityCooldown < _data.abilityCooldown / 2`).
    /// An inactive mount allows the change (`_type == -1` never equals 9).
    /// S1-P-i05: the run-key direction lock (`Player.cs:19950`) reads it.
    pub(crate) fn allow_direction_change(&self) -> bool {
        if self.kind == 9 {
            return self
                .data()
                .is_some_and(|d| self.ability_cooldown < d.ability_cooldown / 2);
        }
        true
    }

    /// `Mount.SetMount` (`Mount.cs:6269-6379`) — the state transitions; the
    /// buff add/clear and the hitbox growth are returned for the caller
    /// (the net SendData(13) :6295-6297 and the sound/dust effects have no port
    /// counterpart yet). `wet` is `Player.wet` (the `m == 5` guard :6271).
    pub(crate) fn set_mount(&mut self, m: i32, wet: bool) -> Option<Equip> {
        let old_buff = self.data().map(|d| d.buff);
        // :6277-6285 — the swap branch reads the OLD row: `AnyTrackRider`
        // (`:558-572`) is a minecart or a minecart-track rider.
        let was_active = self.active;
        let track_rider = self
            .data()
            .map(|d| d.minecart || d.can_ride_minecart_tracks)
            .unwrap_or(false);
        if self.kind == m || m <= -1 || m >= 66 || (m == 5 && wet) || mount_data(m).is_none() {
            return None;
        }
        let row = mount_data(m).unwrap();
        if !self.active {
            self.active = true; // :6214-6217
        }
        self.fly_time = 0; // :6218
        self.kind = m;
        self.fatigue_max = row.fatigue_max as f32; // :6221
                                                   // :6300 `_flipDraw = false`
        self.flip_draw = false;
        // `:6285` — the swap nulls the old `_mountSpecificData`; the port's
        // latch/payload fields must start clean for the new mount (the
        // first-mount branch already has the `Default` false values).
        self.dash_latch = false;
        self.selective_allowed_to_fly = false;
        self.drill = DrillMountData::default();
        self.extra_frame = 0;
        self.extra_frame_counter = 0.0;
        // :6309-6316 — the Scutlix/Santank ability-cooldown floors.
        if self.kind == 9 && self.ability_cooldown < 20 {
            self.ability_cooldown = 20;
        }
        if self.kind == 46 && self.ability_cooldown < 40 {
            self.ability_cooldown = 40;
        }
        // `:6361-6364` — the Drill (8) news a fresh `DrillMountData` (eight
        // default beams, rotations 0, beamCooldown 0). W4-d8 FINAL-PHASE
        // (1): the self-contained ability payload. `FinalizeMountData`
        // (`:6381-6392`) seeds `diodeRotation` to π for a LEFT-facing
        // display-doll/inanimate mount — the port has no display-doll
        // player, so the seed never fires (the fresh 0 stands).
        if self.kind == 8 {
            self.drill = DrillMountData::default();
        }
        // `:6365-6368` — the Pirate Minecart (35) news an `ExtraFrameMountData`
        // (frame 0, frameCounter 0).
        if self.kind == 35 {
            self.extra_frame = 0;
            self.extra_frame_counter = 0.0;
        }
        Some(Equip {
            clear_buff: old_buff,
            add_buff: row.buff,
            height_boost: row.height_boost,
            was_active,
            track_rider,
            size_override: row.player_size_override,
        })
    }

    /// `Mount.Dismount` (`Mount.cs:6214-6267`) — the state transitions; returns
    /// the buff to clear. The dust effect (:6240-6243) and the hitbox restore
    /// (:6249-6266, via `Collision.TryChangingSizeFromBottomCenter`) are the
    /// caller's (Phase 2 wires both; the noItems restore :6224-6228 only
    /// concerns transformation mounts 55/56).
    pub(crate) fn dismount(&mut self) -> Option<i32> {
        if !self.active {
            return None; // :6216-6219
        }
        let buff = self.data().map(|d| d.buff);
        self.active = false; // :6221
        // `:6223` — `_mountSpecificData = null`: the Pirate Ship / Spooky Wood
        // dash latches, the Velociraptor's fly permission, the Drill's
        // `DrillMountData` and the Pirate Minecart's `ExtraFrameMountData`
        // all die with the payload (Reset itself never touches them).
        self.dash_latch = false;
        self.selective_allowed_to_fly = false;
        self.drill = DrillMountData::default();
        self.extra_frame = 0;
        self.extra_frame_counter = 0.0;
        self.reset(); // :6244
        buff
    }

    /// `Mount.CheckMountBuff` (`Mount.cs:5341-5347`): the buff expiring is a
    /// dismount request — `true` when the caller must run the dismount path
    /// (the `TryDismount` gates live on the Player side, `Mount.cs:6685-6703`).
    /// The C# runs this every tick from `ResetEffects` (`Player.cs:18933`);
    /// the port calls it from `player.rs::update_with_grapple_pooled`
    /// (`player.rs:14395`).
    pub(crate) fn check_mount_buff(&self, has_mount_buff: bool) -> bool {
        self.kind != -1 && !has_mount_buff
    }

    // -- Accessors (the per-type overrides live here, as in C#) --------------

    /// `Mount.RunSpeed` (`Mount.cs:453-488`). The swim/special-state overrides
    /// reference the full type set; only the rows this table carries can fire.
    pub(crate) fn run_speed(&self) -> f32 {
        self.run_speed_for_state(self.frame_state)
    }

    /// `Mount.RunSpeed` (`Mount.cs:453-488`) evaluated against an explicit
    /// `_frameState`. The per-type extras run before the head's
    /// `_frameState = state` store (`Mount.cs:3619`), so they read the
    /// incoming state (`case 44`: `:3951`, `:3988`).
    fn run_speed_for_state(&self, frame_state: i32) -> f32 {
        let Some(row) = self.data() else { return 0.0 };
        if (self.kind == 4 || self.kind == 12 || self.kind == 44 || self.kind == 49)
            && frame_state == 4
        {
            return row.swim_speed;
        }
        if self.kind == 12 && frame_state == 2 {
            return row.run_speed + 13.5;
        }
        if self.kind == 44 && frame_state == 2 {
            return row.run_speed + 4.0;
        }
        if self.kind == 5 && frame_state == 2 {
            let num = self.fatigue / self.fatigue_max;
            return row.run_speed + 4.0 * (1.0 - num);
        }
        if self.kind == 50 && frame_state == 2 {
            return row.run_speed + 2.0;
        }
        if self.should_super_cart {
            return SUPER_CART_RUN_SPEED;
        }
        row.run_speed
    }

    /// `Mount.DashSpeed` (`Mount.cs:490-500`).
    pub(crate) fn dash_speed(&self) -> f32 {
        let Some(row) = self.data() else { return 0.0 };
        if self.should_super_cart {
            return SUPER_CART_DASH_SPEED;
        }
        row.dash_speed
    }

    /// `Mount.Acceleration` (`Mount.cs:502-512`).
    pub(crate) fn acceleration(&self) -> f32 {
        let Some(row) = self.data() else { return 0.0 };
        if self.should_super_cart {
            return SUPER_CART_ACCELERATION;
        }
        row.acceleration
    }

    /// `Mount.JumpHeight` (`Mount.cs:2815-2839`) — the |xVelocity| scaling for
    /// types 0/1 (the C# `(int)` cast truncates toward zero) and the swim +5.
    pub(crate) fn jump_height(&self, x_velocity: f32) -> i32 {
        let Some(row) = self.data() else { return 0 };
        let mut num = row.jump_height;
        match self.kind {
            0 => num += (x_velocity.abs() / 4.0) as i32,
            1 => num += (x_velocity.abs() / 2.5) as i32,
            4 | 49 => {
                if self.frame_state == 4 {
                    num += 5;
                }
            }
            _ => {}
        }
        if self.should_super_cart {
            num = SUPER_CART_JUMP_HEIGHT;
        }
        num
    }

    /// `Mount.JumpSpeed` (`Mount.cs:2841-2863`).
    pub(crate) fn jump_speed(&self, x_velocity: f32) -> f32 {
        let Some(row) = self.data() else { return 0.0 };
        let mut num = row.jump_speed;
        match self.kind {
            0 | 1 => num += x_velocity.abs() / 7.0,
            4 | 49 => {
                if self.frame_state == 4 {
                    num += 2.5;
                }
            }
            _ => {}
        }
        if self.should_super_cart {
            num = SUPER_CART_JUMP_SPEED;
        }
        num
    }

    /// `Mount.CanFly` (`Mount.cs:2865-2884`) — the type-54 selective-fly
    /// branch reads the `SelectiveFlyingMountData.allowedToFly` payload
    /// (`UpdateAfterEquips` arms it from `wingsLogic > 0`, `:3003-3004`)
    /// BEFORE the `flightTimeMax == 0` refusal.
    /// Gate merge (i40 ⨉ i41): the i41 latched-payload shape wins over the
    /// i40 derive-live `can_fly(wings_logic)` copy — same semantics, but the
    /// latch is the C# structure (`_mountSpecificData`).
    pub(crate) fn can_fly(&self) -> bool {
        if !self.active {
            return false;
        }
        // `:2871-2874` — the raptor flies while wings are equipped even
        // though its own `flightTimeMax` is 0.
        if self.kind == 54 && self.selective_allowed_to_fly {
            return true;
        }
        let Some(row) = self.data() else { return false };
        if row.flight_time_max == 0 {
            return false;
        }
        if self.kind == 48 {
            return false;
        }
        true
    }

    /// `Mount.UpdateAfterEquips`' type-54 arm (`Mount.cs:3001-3009`): the
    /// selective-fly permission mirrors `wingsLogic > 0`; with the Empress
    /// Brooch (`Player.cs:14771-14774` grants `empressBrooch`), the flight
    /// budget refills to `wingTimeMax` every tick while wings are equipped
    /// (`:3005-3008`).
    pub(crate) fn update_selective_flight(
        &mut self,
        wings_logic: i32,
        empress_brooch: bool,
        wing_time_max: i32,
    ) {
        if !self.active || self.kind != 54 {
            return;
        }
        self.selective_allowed_to_fly = wings_logic > 0;
        if self.selective_allowed_to_fly && empress_brooch {
            self.fly_time = wing_time_max;
        }
    }

    /// `Mount.ResetFlightTime` (`Mount.cs:5328-5339`) — the type-0 |v|*20
    /// bonus and the type-54 wings borrow (`_flyTime = wingTimeMax`).
    pub(crate) fn reset_flight_time(&mut self, x_velocity: f32, wing_time_max: i32) {
        self.fly_time = if self.active {
            mount_data(self.kind).map_or(0, |d| d.flight_time_max)
        } else {
            0
        };
        if self.kind == 0 {
            self.fly_time += (x_velocity.abs() * 20.0) as i32;
        }
        // `:5335-5338` — the Velociraptor borrows the wing budget outright.
        if self.kind == 54 {
            self.fly_time = wing_time_max;
        }
    }

    pub(crate) fn flight_time_max(&self) -> i32 {
        self.data().map_or(0, |d| d.flight_time_max)
    }

    // Gate merge (i40 ⨉ i41): the i40 `refill_wing_flight` duplicate is
    // folded into `update_selective_flight` above — the i41 copy is the
    // canonical `UpdateAfterEquips` type-54 arm (permission latch + brooch
    // refill in one call, `Mount.cs:3001-3009`); one grant path.

    /// `Mount.Flight` (`Mount.cs:2985-2993`): one tick of budget per call.
    pub(crate) fn flight(&mut self) -> bool {
        if self.fly_time <= 0 {
            return false;
        }
        self.fly_time -= 1;
        true
    }

    /// `Mount.CanHover` (`Mount.cs:2886-2901`): `usesHover`; the lava shark
    /// (49) only in its swim state. Ten table rows set `usesHover`, matching
    /// the ten `mountData.usesHover = true` sites in the C# (`Mount.cs:1176-2497`).
    pub(crate) fn can_hover(&self) -> bool {
        let Some(row) = self.data() else { return false };
        if !row.uses_hover {
            return false;
        }
        if self.kind == 49 {
            return self.frame_state == 4;
        }
        true
    }


    /// `Mount.DoesHoverIgnoresFatigue` (`Mount.cs:3582-3589`): the fatigue-free
    /// hover set — the UFO, Drill, CuteFishron, WitchBroom, PirateShip,
    /// LavaShark, Bat and Pixie never build fatigue.
    pub(crate) fn does_hover_ignore_fatigue(&self) -> bool {
        matches!(self.kind, 7 | 8 | 12 | 23 | 44 | 49 | 56 | 61)
    }

    /// `Mount.FatigueRecovery` (`Mount.cs:2973-2983`): -2 per resting tick,
    /// called by the player whenever `velocity.Y == 0`.
    pub(crate) fn fatigue_recovery(&mut self) {
        if self.fatigue > 2.0 {
            self.fatigue -= 2.0;
        } else {
            self.fatigue = 0.0;
        }
    }

    /// `Mount.Hover` (`Mount.cs:3358-3571`): the hover branch of the mounted
    /// vertical movement. Returns the integrated `velocity.Y`; the caller
    /// treats the branch as consumed (the gravity arm is inside, like the
    /// original's `else if` chain). The live caller (`player.rs:22905-22918`)
    /// passes `control_up`/`control_jump`/`control_down` straight through.
    ///
    /// F177 c0796 PARTIAL: the C# tail (`Mount.cs:3492-3498`) also applies
    /// the `-0.001` sentinel shift (`position.Y -= -0.001f` when `num4`,
    /// `num5` and `num6` are all `-0.001`) and
    /// `TryStabilizingSmallMountPositionBetweenSlopes` (`Mount.cs:3573-3580`,
    /// `Collision.SlopeCollision` when `height < 42`) before storing
    /// `fallStart`. Both need the caller's `Player.position`/`height` and
    /// the world's slopes, so they stay in `player.rs` (cross-file).
    ///
    /// F016 c0797 PARTIAL: the rotation/light tail (`Mount.cs:3516-3569`) is
    /// ported in [`Self::hover_tail`] (type 7 `fullRotation` + `AddLight`,
    /// type 8 `fullRotation` + `outerRingRotation` wrap, type 23
    /// `fullRotation` + origin), and the non-hover `0.001` pin's tile probe
    /// (`Mount.cs:3504-3510`) is the `tile_blocked` input of
    /// [`Self::hover_integrate_ex_probed`]. The live `player.rs` caller does
    /// not pass the probe (it has no `World`) nor apply the tail yet —
    /// cross-file follow-up.
    pub(crate) fn hover_integrate(
        &mut self,
        vy: f32,
        control_up: bool,
        control_jump: bool,
        control_down: bool,
        gravity: f32,
    ) -> f32 {
        // The port-only callers (tests) keep the pre-W7 signature; the live
        // call site uses [`Self::hover_integrate_ex`] with the player flags.
        self.hover_integrate_ex(
            vy,
            control_up,
            control_jump,
            control_down,
            gravity,
            false,
            self.fishron_special,
        )
    }

    /// `Player.MountFishronSpecial` for the Cute Fishron's hover multiplier
    /// (`Mount.cs:3402-3405`); recomputed by the player each tick.
    pub(crate) fn set_fishron_special(&mut self, value: bool) {
        self.fishron_special = value;
    }

    pub(crate) fn hover_integrate_ex(
        &mut self,
        vy: f32,
        control_up: bool,
        control_jump: bool,
        control_down: bool,
        gravity: f32,
        slow_fall: bool,
        fishron_special: bool,
    ) -> f32 {
        // Legacy/test wrapper (no World probe): the live `player.rs` hover
        // caller supplies `tile_blocked` to [`Self::hover_integrate_ex_state`].
        self.hover_integrate_ex_probed(
            vy,
            control_up,
            control_jump,
            control_down,
            gravity,
            slow_fall,
            fishron_special,
            false,
        )
    }

    /// [`Self::hover_integrate_ex_state`] keeping the plain `f32` return for
    /// callers/tests that do not need the `Mount.cs:3493` sentinel flag.
    pub(crate) fn hover_integrate_ex_probed(
        &mut self,
        vy: f32,
        control_up: bool,
        control_jump: bool,
        control_down: bool,
        gravity: f32,
        slow_fall: bool,
        fishron_special: bool,
        tile_blocked: bool,
    ) -> f32 {
        self.hover_integrate_ex_state(
            vy,
            control_up,
            control_jump,
            control_down,
            gravity,
            1.0, // legacy wrapper: normal gravity; the live caller passes `Player.grav_dir`
            slow_fall,
            fishron_special,
            tile_blocked,
        )
        .0
    }

    /// [`Self::hover_integrate_ex`] with the `Mount.cs:3504-3510` tile probe
    /// and the `Mount.cs:3493` sentinel flag: `tile_blocked` is
    /// `Collision.TileCollision(position, UnitY * gravDir * 1f, width, height,
    /// fallThrough: false, fall2: false, (int)gravDir).Y != 0f` for the
    /// non-hover fatigue-free branch (`:3507`). The returned flag is
    /// `num4 == -0.001 && num5 == -0.001 && num6 == -0.001` (`:3493`): when
    /// set the caller applies `position.Y -= -0.001` and
    /// `TryStabilizingSmallMountPositionBetweenSlopes` (`:3573-3580`,
    /// `Collision.SlopeCollision` when `height < 42`) before storing
    /// `fallStart`. F016 c0797: `player.rs::flight_section` has no `World`
    /// handle, so the probe stays a caller input (cross-file).
    pub(crate) fn hover_integrate_ex_state(
        &mut self,
        vy: f32,
        control_up: bool,
        control_jump: bool,
        control_down: bool,
        gravity: f32,
        grav_dir: f32,
        slow_fall: bool,
        fishron_special: bool,
        tile_blocked: bool,
    ) -> (f32, bool) {
        let Some(row) = self.data() else {
            return (vy, false);
        };
        // `:3360` — the flag: the free-hover set never drains fatigue.
        let flag = self.does_hover_ignore_fatigue();
        // `:3361-3373` — the active-hover frame states; the lava shark (49)
        // only in its swim state, the Bat (56) and Pixie (61) also dashing.
        let flag2 = match self.kind {
            49 => self.frame_state == 4,
            56 => matches!(self.frame_state, 2 | 3),
            61 => matches!(self.frame_state, 2 | 3 | 4),
            _ => matches!(self.frame_state, 2 | 4),
        };
        let num = if self.kind == 12 && !(fishron_special || self.fishron_special) {
            0.5
        } else {
            1.0
        };
        if flag2 {
            // `:3378-3386` — the fatigue rate: `gravity / defaultGravity`,
            // divided by 3 under `slowFall`, floored at 0.25.
            let mut num2 = gravity / DEFAULT_GRAVITY;
            if slow_fall {
                num2 /= 3.0;
            }
            if num2 < 0.25 {
                num2 = 0.25;
            }
            // `:3387-3401` — the fuel drain lives INSIDE the hover arm: the
            // flight seconds first, then the fatigue pool builds; empties the
            // hover.
            let mut fuel = true;
            if !flag {
                if self.fly_time > 0 {
                    self.fly_time -= 1;
                } else if self.fatigue < self.fatigue_max {
                    self.fatigue += num2;
                } else {
                    fuel = false;
                }
            }
            // `:3406-3410` — the fatigue fraction is read AFTER the drain and is
            // unclamped; `flag` pins it to zero for the free-hover set.
            let mut num3 = self.fatigue / self.fatigue_max;
            if flag {
                num3 = 0.0;
            }
            // `:3411-3415` — the acceleration applies unless the DarkMageBook.
            let flag4 = self.kind != 48;
            let mut num4 = 4.0 * num3;
            let mut num5 = 4.0 * num3;
            // `:3416-3431` — `flag5` can only be set by the Book (48) with an
            // exhausted fuel pool; the Book also pins its descent target at 8
            // while Down is held.
            let mut flag5 = false;
            if self.kind == 48 {
                num4 = 0.0;
                num5 = 0.0;
                if !fuel {
                    flag5 = true;
                }
                if control_down {
                    num5 = 8.0;
                }
            }
            if num4 == 0.0 {
                num4 = -0.001;
            }
            if num5 == 0.0 {
                num5 = -0.001;
            }
            let mut vy = vy;
            if flag4 && (control_up || control_jump) && fuel {
                // `:3441-3453` — the ascend target: fatigue slows the rise;
                // the Bat/Pixie cap at their dash speed.
                num4 = -2.0 - 6.0 * (1.0 - num3);
                if self.kind == 48 {
                    num4 /= 3.0;
                }
                if matches!(self.kind, 56 | 61) {
                    num4 = -row.dash_speed;
                }
                vy -= row.acceleration * num;
            } else if control_down {
                num5 = 8.0;
                if matches!(self.kind, 56 | 61) {
                    num5 = row.dash_speed;
                }
                vy += row.acceleration * num;
            } else if flag5 {
                // `:3463-3468` — the Book's idle drift (fuel exhausted only):
                // gravity with the flat 4 px/tick descent target. The other
                // hover rows take the no-op arm (`:3469-3472`).
                // A01-0011 / `Mount.cs:3465-3466`: `num7 = gravity * gravDir`.
                vy += gravity * grav_dir;
                num5 = 4.0;
            }
            // `:3473-3480` — the vertical clamp toward num4 / num5. The snap
            // test compares the remaining distance with `acceleration` (NOT
            // `acceleration * num`), exactly as the source.
            if vy < num4 {
                vy = if num4 - vy < row.acceleration {
                    num4
                } else {
                    vy + row.acceleration * num
                };
            } else if vy > num5 {
                vy = if vy - num5 < row.acceleration {
                    num5
                } else {
                    vy - row.acceleration * num
                };
            }
            // `:3481-3491` - the Bat/Pixie snap re-clamps to the dash bounds
            // whenever the target was set (the `-0.001` sentinel means unset).
            if self.kind == 56 || self.kind == 61 {
                if num4 != -0.001 {
                    vy = vy.max(num4);
                }
                if num5 != -0.001 {
                    vy = vy.min(num5);
                }
            }
            // `:3493` — the all-`-0.001` sentinel triplet: the caller shifts
            // `position.Y` by `+0.001` and stabilizes small mounts.
            return (vy, num4 == -0.001 && num5 == -0.001 && vy == -0.001);
        }
        // `:3500-3515` — not hovering: the fatigue-free set adds gravity; the
        // rest keep the velocity. F016 c0797: the `:3504-3510` `0.001` pin
        // takes the caller's tile probe (`tile_blocked`) or Down; the probe
        // is up to the caller (`player.rs::flight_section` has no `World`).
        // The returned sentinel flag is always false here (`:3493` is inside
        // the active-hover arm only).
        if !flag {
            // A01-0011 / `Mount.cs:3502`: `velocity.Y += gravity * gravDir`.
            return (vy + gravity * grav_dir, false);
        }
        if vy == 0.0 {
            // `:3507` — `TileCollision(...).Y != 0f || controlDown`.
            if tile_blocked || control_down {
                return (0.001, false);
            }
        } else if vy == -0.001 {
            return (vy + 0.001, false);
        }
        (vy, false)
    }

    /// `Mount.Hover`'s rotation/light tail (`Mount.cs:3516-3569`), run after
    /// `velocity.Y = num6` (`:3492`) / the non-hover arms (`:3500-3515`).
    /// Type 7 (UFO) writes `fullRotation = PI/4 * clamp(vx/dashSpeed, ±0.95)
    /// / 2` + the `AddLight(tileX, tileY, 0.4, 0.2 * |2 - frame/2| / 2, 0)`
    /// head (`:3516-3531`); type 8 (Drill) writes the same `fullRotation`
    /// and advances `DrillMountData.outerRingRotation += vx / 80` with the
    /// ±PI wrap (`:3532-3557`); type 23 (WitchBroom) writes `fullRotation`
    /// from the clamped `-vy/dashSpeed` / `vx/dashSpeed` pair + origin
    /// `(width/2, height)` (`:3558-3569`). F016 c0797: the mount-side state
    /// (`outer_ring_rotation`) is updated here; the live `player.rs` hover
    /// branch calls this and applies the rotation/origin/light outputs.
    pub(crate) fn hover_tail(
        &mut self,
        vx: f32,
        vy: f32,
        direction: i32,
        width: f32,
        height: f32,
        position: Vec2,
    ) -> HoverTail {
        let Some(row) = self.data() else {
            return HoverTail::default();
        };
        match self.kind {
            7 => {
                // `:3518-3530`
                let mut num8 = vx / row.dash_speed;
                if (num8 as f64) > 0.95 {
                    num8 = 0.95;
                }
                if (num8 as f64) < -0.95 {
                    num8 = -0.95;
                }
                let full_rotation = std::f32::consts::PI / 4.0 * num8 / 2.0;
                let num9 = (2.0 - self.frame as f32 / 2.0).abs() / 2.0;
                // `:3529` — `(int)(position.X + width/2) / 16` and the Y
                // twin (both integer divisions in the C#).
                let half_w = (width as i32 / 2) as f32;
                let half_h = (height as i32 / 2) as f32;
                let tx = ((position.x + half_w) as i32) / 16;
                let ty = ((position.y + half_h) as i32) / 16;
                HoverTail {
                    full_rotation: Some(full_rotation),
                    full_rotation_origin: None,
                    light: Some((tx, ty, 0.4, 0.2 * num9, 0.0)),
                }
            }
            8 => {
                // `:3534-3556`
                let mut num10 = vx / row.dash_speed;
                if (num10 as f64) > 0.95 {
                    num10 = 0.95;
                }
                if (num10 as f64) < -0.95 {
                    num10 = -0.95;
                }
                let full_rotation = std::f32::consts::PI / 4.0 * num10 / 2.0;
                let mut outer = self.drill.outer_ring_rotation + vx / 80.0;
                if outer > std::f32::consts::PI {
                    outer -= std::f32::consts::PI * 2.0;
                } else if outer < -std::f32::consts::PI {
                    outer += std::f32::consts::PI * 2.0;
                }
                self.drill.outer_ring_rotation = outer;
                HoverTail {
                    full_rotation: Some(full_rotation),
                    full_rotation_origin: None,
                    light: None,
                }
            }
            23 => {
                // `:3560-3568`
                let value = (-vy / row.dash_speed).clamp(-1.0, 1.0);
                let value2 = (vx / row.dash_speed).clamp(-1.0, 1.0);
                let num11 = -(std::f32::consts::PI) / 16.0 * value * direction as f32;
                let num12 = std::f32::consts::PI / 16.0 * value2;
                let full_rotation = num11 + num12;
                HoverTail {
                    full_rotation: Some(full_rotation),
                    full_rotation_origin: Some(((width as i32 / 2) as f32, height as i32 as f32)),
                    light: None,
                }
            }
            _ => HoverTail::default(),
        }
    }

    /// `Mount.AbilityRecovery` (`Mount.cs:2950-2971`): the charge fills while
    /// charging, decays one per tick otherwise; the cooldown and the duration
    /// count down. (The ability consumers themselves are M2-MOUNT-4.)
    pub(crate) fn ability_recovery(&mut self) {
        if self.ability_charging {
            if let Some(row) = self.data() {
                if self.ability_charge < row.ability_charge_max {
                    self.ability_charge += 1;
                }
            }
        } else if self.ability_charge > 0 {
            self.ability_charge -= 1;
        }
        if self.ability_cooldown > 0 {
            self.ability_cooldown -= 1;
        }
        if self.ability_duration > 0 {
            self.ability_duration -= 1;
        }
    }

    /// `Mount.StartAbilityCharge`'s REMOTE branch (`Mount.cs:2924-2931`):
    /// the non-local owner only sets the flag — the local-owner 441 spawn
    /// (`:2910-2922`) is the auto-aim's `UpdateEffects` path (M2-MOUNT-4).
    /// The 441 crosshair's remote gate (`Projectile.cs:30660-30663`) calls
    /// it when not already charging.
    pub(crate) fn start_ability_charge_remote(&mut self) {
        if self.kind == 9 {
            self.ability_charging = true;
        }
    }

    /// `Mount.AbilityActive` (`Mount.cs:630`) — the Drill's mining gate
    /// (`UseDrill` `:3073`, the 453 crosshair's remote check
    /// `Projectile.cs:30665`).
    pub(crate) fn ability_active(&self) -> bool {
        self.ability_active
    }

    /// `Mount.UseAbility`'s Drill (8) `_abilityActive` write
    /// (`Mount.cs:3330-3355`): `toggleOn: false` clears it (the local
    /// release / the remote 453 gate), `toggleOn: true` sets it (the
    /// `ItemCheck_HandleMount` press, `Player.cs:53608` — the 453 spawn is
    /// wired in `world_sim/editing.rs`).
    pub(crate) fn set_ability_active(&mut self, value: bool) {
        if self.kind == 8 {
            self.ability_active = value;
        }
    }

    /// `Mount.StopAbilityCharge` (`Mount.cs:2934-2943`): the Scutlix (9) /
    /// Santank (46) drop the charge flag and re-arm the row's cooldown +
    /// duration. W4-d8 DOC-SWEEP (3): the 441 crosshair's `Kill()` arm
    /// (`Projectile.cs:73394-73397`) calls it on EVERY 441 death.
    // --- M2-MOUNT-4: the Scutlix/Santank projectile-ability machine ---------
    // (`UseAbility` `Mount.cs:3267-3356` cases 9/46 + the aim/scan support;
    // research/371 §1). The fire itself lives on `Player`
    // (`update_mount_ability` — it needs the NPC list, the pool and the RNG).

    /// `Mount._abilityCharging` — the scan's else-arm sets it (the charge
    /// fills via [`MountState::ability_recovery`]).
    pub(crate) fn ability_charging(&self) -> bool {
        self.ability_charging
    }

    /// The scan's charge write (`Mount.cs:5003` sets true, `:5008` false) —
    /// the driver's else-arms.
    pub(crate) fn set_ability_charging(&mut self, value: bool) {
        self.ability_charging = value;
    }

    /// `Mount._abilityCooldown` — the fire cadence gate (9: `== 0`;
    /// 46: `% 10 == 0`) and the gift window (`<= 10`).
    pub(crate) fn ability_cooldown(&self) -> i32 {
        self.ability_cooldown
    }

    /// `Mount.AbilityCharge` (`Mount.cs:632`) — `charge / chargeMax` as f32;
    /// the AimAbility eye-glow reads it in `player_lights::mount_aim_lights`.
    pub(crate) fn ability_charge_ratio(&self) -> f32 {
        self.data()
            .map_or(0.0, |d| self.ability_charge as f32 / d.ability_charge_max as f32)
    }

    /// `Mount._aiming` (`Mount.cs:5403` sets it in `AimAbility`, `:5353`
    /// clears it in `ResetHeadPosition`): the live-aim gate the AimAbility
    /// eye-glow lights read (`player_lights::mount_aim_lights`).
    pub(crate) fn aiming(&self) -> bool {
        self.aiming
    }

    /// `Mount.ClampToDeadZone` (`Mount.cs:5362-5399`): an aim INSIDE the
    /// mount's texture half-box pushes out to the box edge (the smaller
    /// axis ratio wins); anything outside passes through. The half-extents:
    /// Scutlix X 45 / Y 54 (`:5368-5371` — `.X` is the X bound, `.Y` the Y),
    /// Santank X 23 / Y 2 (`:5372-5375`), Drill X 80 / Y 80 (`:5376-5379`).
    /// Every other type returns the position unchanged (`:5380-5381`).
    pub(crate) fn clamp_to_dead_zone(&self, center: Vec2, position: Vec2) -> Vec2 {
        let (num2, num) = match self.kind {
            9 => (
                SCUTLIX_TEXTURE_SIZE.x as i32 as f32,
                SCUTLIX_TEXTURE_SIZE.y as i32 as f32,
            ),
            46 => (
                SANTANK_TEXTURE_SIZE.x as i32 as f32,
                SANTANK_TEXTURE_SIZE.y as i32 as f32,
            ),
            8 => (
                DRILL_TEXTURE_SIZE.x as i32 as f32,
                DRILL_TEXTURE_SIZE.y as i32 as f32,
            ),
            _ => return position,
        };
        let mut pos = position - center;
        // `:5385` — the strict inside test on all four edges.
        if pos.x > -num2 && pos.x < num2 && pos.y > -num && pos.y < num {
            // `:5387-5396` — the two edge ratios; the SMALLER one scales the
            // whole vector onto the box edge (an exact-0 axis divides to
            // +inf in the C# float, so the other axis wins — the port's f32
            // division reproduces that).
            let num3 = num2 / pos.x.abs();
            let num4 = num / pos.y.abs();
            if num3 > num4 {
                pos *= num4;
            } else {
                pos *= num3;
            }
        }
        pos + center
    }

    /// `Mount.AimAbility` (`Mount.cs:5401-5566`) cases 9/46: face the clamped
    /// aim, fold the angle into the Scutlix `_frameExtra` band (6/7/8/9/10
    /// at the ±22.5/±67.5/±112.5 degree thresholds), and set `_flipDraw`
    /// when the facing opposes the velocity. Returns the C#'s bool (the
    /// frame/facing changed). The eye-glow `Lighting.AddLight` heads
    /// (`:5460-5481`/`:5515-5526`) are emitted by
    /// `player_lights::mount_aim_lights` from the `_aiming` + charge state.
    /// Case 8 (the Drill diode) is ported by [`Self::aim_ability_drill`].
    /// `facing`/`vx` are the player's direction and X velocity; the caller
    /// writes the returned facing back.
    pub(crate) fn aim_ability(
        &mut self,
        center: Vec2,
        target: Vec2,
        facing: i32,
        vx: f32,
    ) -> (bool, i32) {
        self.aiming = true;
        match self.kind {
            9 | 46 => self.aim_ability_common(center, target, facing, vx),
            _ => (false, facing),
        }
    }

    /// Shared `Mount.AimAbility` cases 9/46 body (`Mount.cs:5406-5531`): the
    /// dead-zone-clamped cursor angle (C# `ToRotation` =
    /// `(float)Math.Atan2(Y, X)`, `Utils.cs:1721-1724`), the ±90° facing
    /// fold, the flip-draw rule and the Scutlix 22.5/67.5/112.5° frame
    /// buckets. Returns `(changed, new_facing)` with the C# change verdict
    /// (`:5482-5486`/`:5527-5531`). `aim_ability` (9/46) and
    /// `aim_ability_scutlix` (9) both delegate here.
    fn aim_ability_common(
        &mut self,
        center: Vec2,
        target: Vec2,
        facing: i32,
        vx: f32,
    ) -> (bool, i32) {
        let old_frame_extra = self.frame_extra;
        let old_facing = facing;
        let rel = self.clamp_to_dead_zone(center, target) - center;
        // `:5410`/`:5492` — double `Math.Atan2` cast to f32, then
        // `MathHelper.ToDegrees` (a single f32 product).
        let rad = (rel.y as f64).atan2(rel.x as f64) as f32;
        let mut deg = rad.to_degrees();
        let new_facing;
        if deg > 90.0 {
            new_facing = -1;
            deg = 180.0 - deg;
        } else if deg < -90.0 {
            new_facing = -1;
            deg = -180.0 - deg;
        } else {
            new_facing = 1;
        }
        // `:5425-5432`/`:5507-5514` — the draw flip when the facing
        // opposes the run.
        self.flip_draw = (new_facing > 0 && vx < 0.0) || (new_facing < 0 && vx > 0.0);
        if self.kind == 9 {
            // `:5433-5459` — the five bands. `>= 0` folds the lower
            // half; the C# leaves the band UNCHANGED past ±112.5
            // (unreachable after the >90/<-90 fold, kept verbatim).
            if deg >= 0.0 {
                if (deg as f64) < 22.5 {
                    self.frame_extra = 8;
                } else if (deg as f64) < 67.5 {
                    self.frame_extra = 9;
                } else if (deg as f64) < 112.5 {
                    self.frame_extra = 10;
                }
            } else if (deg as f64) > -22.5 {
                self.frame_extra = 8;
            } else if (deg as f64) > -67.5 {
                self.frame_extra = 7;
            } else if (deg as f64) > -112.5 {
                self.frame_extra = 6;
            }
        }
        // Case 46 keeps `_frameExtra` (`:5488-5532` — no band write).
        let changed = if self.frame_extra == old_frame_extra {
            new_facing != old_facing
        } else {
            true
        };
        (changed, new_facing)
    }
    /// `Mount.StopAbilityCharge` (`Mount.cs:2934-2943`): types 9/46 clear
    /// the charging flag and re-arm the row's cooldown + duration (the fire
    /// cadence restarts).
    pub(crate) fn stop_ability_charge(&mut self) {
        if matches!(self.kind, 9 | 46) {
            self.ability_charging = false;
            if let Some(row) = self.data() {
                self.ability_cooldown = row.ability_cooldown;
                self.ability_duration = row.ability_duration;
            }
        }
    }


    /// The Scutlix eye offsets — `Mount.scutlixEyePositions`
    /// (`Mount.cs:1403-1426`): the ten raw pairs MINUS the 45×54 texture
    /// size (`:1423-1425`), so index 0 = (60−45, 2−54) = (15, −52). The
    /// aim/fire reads `[(frameExtra − 6) * 2 + i]` for the two eyes.
    pub(crate) fn scutlix_eye_positions() -> [(f32, f32); 10] {
        // `:1404-1413` — the raw pairs, verbatim.
        const RAW: [(f32, f32); 10] = [
            (60.0, 2.0),
            (70.0, 6.0),
            (68.0, 6.0),
            (76.0, 12.0),
            (80.0, 10.0),
            (84.0, 18.0),
            (74.0, 20.0),
            (76.0, 24.0),
            (70.0, 34.0),
            (76.0, 34.0),
        ];
        // `:1414` + `:1423-1425` — the (45, 54) subtract.
        let mut out = [(0.0f32, 0.0f32); 10];
        for i in 0..10 {
            out[i] = (RAW[i].0 - 45.0, RAW[i].1 - 54.0);
        }
        out
    }


    /// `Mount.AimAbility`'s Scutlix (9) half (`Mount.cs:5406-5487`) — the
    /// head's aim: the dead-zone-clamped cursor angle picks the facing
    /// (±90° fold), the flip-draw flag (facing against the velocity) and
    /// the `_frameExtra` bucket (8 level / 9,10 up / 7,6 down, the 22.5° /
    /// 67.5° / 112.5° gates). Returns the C#'s `bool` — true when the
    /// frame or the facing changed (`:5482-5486`). The eye-glow light
    /// (`:5460-5481`, `Lighting.AddLight` per eye while the charge > 0) is
    /// emitted by `player_lights::mount_aim_lights`. W4-d8 DOC-SWEEP (4):
    /// the 441/453 crosshair's local + remote aim calls (`Projectile.cs:30648`/
    /// `:30669`) reach this; the Drill (8) half writes the unported
    /// `DrillMountData` diode rotation (`:5533-5562`, M2-MOUNT-4) and
    /// folds out with it.
    pub(crate) fn aim_ability_scutlix(
        &mut self,
        center: Vec2,
        facing: &mut i32,
        vx: f32,
        mouse: Vec2,
    ) -> bool {
        // `:5403` — `_aiming = true` for EVERY type (the switch's head).
        self.aiming = true;
        if self.kind != 9 {
            return false; // `:5563-5564` — the default arm
        }
        let (changed, new_facing) = self.aim_ability_common(center, mouse, *facing, vx);
        *facing = new_facing;
        changed
    }

    /// `Mount.UseAbility`'s Scutlix (9) half (`Mount.cs:3271-3303`) — the
    /// laser fire: TWO 606 beams from the head's eyes toward the
    /// dead-zone-clamped cursor, each at velocity 14 (the normalized
    /// eye→cursor delta × 14), damage 150, knockback 0, spawned 14 px
    /// along the aim from the eye. Returns the two `(x, y, vx, vy)` spawn
    /// tuples (the eye anchor + the beam velocity); the caller spawns
    /// them through the pool (`NewProjectile` centres the box, the port's
    /// seam takes the top-left — the half-box subtract is the caller's).
    /// The eye anchor: `(position.X + width/2, position.Y + height)` +
    /// the eye offset (X mirrored by the facing, ± xOffset; Y + yOffset).
    /// W4-d8 DOC-SWEEP (3): the 441 crosshair's channel-release
    /// `UseAbility` (`Projectile.cs:30651`) reaches this. The Santank
    /// (46) / Drill (8) halves are their own abilities (M2-MOUNT-4).
    pub(crate) fn scutlix_laser_fire(
        &self,
        pos: Vec2,
        width: f32,
        height: f32,
        facing: i32,
        mouse: Vec2,
    ) -> Option<[(f32, f32, f32, f32); 2]> {
        if self.kind != 9 {
            return None; // `:3269-3271` — the switch's case 9 only
        }
        let row = self.data()?;
        let center = Vec2::new(pos.x + width * 0.5, pos.y + height * 0.5);
        let mouse = self.clamp_to_dead_zone(center, mouse);
        // `:3279-3281` — the head anchor (the player's bottom-centre).
        let anchor = Vec2::new(pos.x + (width as i32 / 2) as f32, pos.y + height);
        let eyes = Self::scutlix_eye_positions();
        let base = (self.frame_extra - 6) * 2; // `:3269`
        let mut out = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 2];
        for i in 0..2 {
            // `:3286-3294` — the eye point: Y + yOffset, X ± xOffset by
            // the facing.
            let eye = Vec2::new(
                if facing == -1 {
                    anchor.x - eyes[base as usize + i].0 - row.x_offset as f32
                } else {
                    anchor.x + eyes[base as usize + i].0 + row.x_offset as f32
                },
                anchor.y + eyes[base as usize + i].1 + row.y_offset as f32,
            );
            // `:3295-3300` — the normalized aim × 14, the spawn 14 px out.
            let mut aim = mouse - eye;
            aim = aim.normalize_or_zero();
            aim *= 14.0;
            let spawn = eye + aim;
            out[i] = (spawn.x, spawn.y, aim.x, aim.y);
        }
        Some(out)
    }

    /// `Mount.UpdateDrill` (`Mount.cs:3048-3069`) — the Drill's (8) per-tick
    /// ability maintenance, called from `Player.Update`'s mount block
    /// (`Player.cs:26683-26686`). W4-d8 FINAL-PHASE (1): the self-contained
    /// cooldown tick + diode lerp. Each beam's cooldown decrements; at 1 it
    /// drops to 0 AND the beam's target latches back to `(-1, -1)`
    /// (`:3058-3062`). The diode rotation lerps 15% toward its target
    /// (`:3064`, the `AimAbility` Drill case writes the target). The shared
    /// `beamCooldown` decrements (`:3065-3068`). The `controlUp`/
    /// `controlDown` params are UNUSED in the C# body (the mining write's
    /// reach is cursor-driven) — carried for signature parity. Zero draws.
    pub(crate) fn update_drill(&mut self) {
        if self.kind != 8 {
            return;
        }
        for beam in self.drill.beams.iter_mut() {
            // `:3054-3062` — the two-arm countdown.
            if beam.cooldown > 1 {
                beam.cooldown -= 1;
            } else if beam.cooldown == 1 {
                beam.cooldown = 0;
                beam.cur_tile_target = (-1, -1);
            }
        }
        // `:3064` — `diodeRotation = diodeRotation * 0.85f + 0.15f *
        // diodeRotationTarget` (the f32 lerp, verbatim).
        self.drill.diode_rotation =
            self.drill.diode_rotation * 0.85 + 0.15 * self.drill.diode_rotation_target;
        // `:3065-3068` — the shared gate countdown.
        if self.drill.beam_cooldown > 0 {
            self.drill.beam_cooldown -= 1;
        }
    }

    /// `Mount.AimAbility`'s Drill (8) case (`Mount.cs:5533-5562`) — the
    /// diode's aim. W4-d8 FINAL-PHASE (1): the self-contained half the
    /// 453 crosshair's local + remote aim calls reach (`Projectile.cs:
    /// 30648`/`:30669`). The dead-zone-clamped cursor's angle (wrapped to
    /// `[0, 2π)`) becomes `diodeRotationTarget`; the CURRENT rotation is
    /// wrapped to `[0, 2π)` then nudged ±2π so the lerp takes the SHORT way
    /// round (`:5548-5558`); the crosshair position pins the RAW mouse
    /// (`:5560`, the remote smart-cursor reads it). Returns true (the C#
    /// case always does, `:5561`). The `_aiming = true` head (`:5403`) is
    /// the switch's, shared with the Scutlix aim. Zero draws.
    pub(crate) fn aim_ability_drill(&mut self, center: Vec2, mouse: Vec2) -> bool {
        self.aiming = true; // `:5403`
        if self.kind != 8 {
            return false; // `:5563-5564` — the default arm
        }
        // `:5535-5542` — the clamped cursor's angle, wrapped to [0, 2π).
        let v = self.clamp_to_dead_zone(center, mouse) - center;
        let mut target = (v.y as f64).atan2(v.x as f64) as f32;
        if target < 0.0 {
            target += std::f32::consts::PI * 2.0;
        }
        self.drill.diode_rotation_target = target;
        // `:5543-5558` — the current rotation's wrap + the short-way nudge.
        let mut cur = self.drill.diode_rotation % (std::f32::consts::PI * 2.0);
        if cur < 0.0 {
            cur += std::f32::consts::PI * 2.0;
        }
        if cur < target {
            if target - cur > std::f32::consts::PI {
                cur += std::f32::consts::PI * 2.0;
            }
        } else if cur - target > std::f32::consts::PI {
            cur -= std::f32::consts::PI * 2.0;
        }
        self.drill.diode_rotation = cur;
        // `:5560` — the RAW mouse pin (NOT the clamped point).
        self.drill.crosshair_position = mouse;
        true
    }

    /// `Mount.UseAbility`'s Drill (8) case (`Mount.cs:3330-3355`) — the
    /// mining toggle + the 453 crosshair spawn. W4-d8 FINAL-PHASE (1): the
    /// self-contained flag/spawn half. LOCAL owner (`Main.myPlayer ==
    /// whoAmI`): `toggleOn: false` clears `_abilityActive` (`:3333-3336`);
    /// `toggleOn: true` on an INACTIVE drill spawns the 453 crosshair at the
    /// mouse with `ai0/ai1` = the mouse−player offset, zero velocity, damage
    /// 0 (`:3337-3348`) and sets the flag. REMOTE owner: the flag follows
    /// `toggleOn` (`:3350-3353`). Returns the 453 spawn tuple
    /// `(x, y, ai0, ai1)` when the local press spawns it (the caller spawns
    /// through the pool, the `scutlix_laser_fire` intent precedent); `None`
    /// otherwise. The `mouse` is `Main.screenPosition + (mouseX, mouseY)`.
    /// Zero draws (the spawn is deterministic).
    pub(crate) fn use_ability_drill(
        &mut self,
        player_pos: Vec2,
        mouse: Vec2,
        toggle_on: bool,
        local_owner: bool,
    ) -> Option<(f32, f32, f32, f32)> {
        if self.kind != 8 {
            return None; // `:3330` — the switch's case 8 only
        }
        if local_owner {
            if !toggle_on {
                // `:3333-3336` — the release clears the flag.
                self.ability_active = false;
                return None;
            }
            if !self.ability_active {
                // `:3337-3348` — the press on an inactive drill: the 453
                // spawn (ai0/ai1 = the owner-relative mouse offset).
                self.ability_active = true;
                return Some((
                    mouse.x,
                    mouse.y,
                    mouse.x - player_pos.x,
                    mouse.y - player_pos.y,
                ));
            }
            return None; // already active — no re-spawn (`:3337` gate)
        }
        // `:3350-3353` — the remote branch: the flag follows toggleOn.
        self.ability_active = toggle_on;
        None
    }

    /// `Mount.UpdateEffects`'s Drill (8) case (`Mount.cs:5074-5078`) — the
    /// no-crosshair clear: when the owner holds NO live 453 crosshair
    /// (`ownedProjectileCounts[453] < 1`), `_abilityActive` drops. W4-d8
    /// FINAL-PHASE (1): the self-contained gate the per-tick mount block
    /// reads (`Player::update_mount`). `crosshair_count` is the owner's
    /// live 453 count (the `owned_projectile_counts` recount). Zero draws.
    pub(crate) fn drill_update_effects_gate(&mut self, crosshair_count: i32) {
        if self.kind == 8 && crosshair_count < 1 {
            self.ability_active = false;
        }
    }

    /// The Drill's `DrillMountData` payload (read-only) — the mining write's
    /// beam/cooldown/crosshair census and the draw's diode rotation read it.
    pub(crate) fn drill_data(&self) -> &DrillMountData {
        &self.drill
    }

    /// `Mount.ResetHeadPosition` (`Mount.cs:5349-5360`): while aiming, clear
    /// the aim; `_frameExtra` zeroes UNLESS type 46 (the Santank keeps its
    /// band); `_flipDraw` clears.
    pub(crate) fn reset_head_position(&mut self) {
        if self.aiming {
            self.aiming = false;
            if self.kind != 46 {
                self.frame_extra = 0;
            }
            self.flip_draw = false;
        }
    }

    /// Test-only: the aim state the witnesses pin.
    #[cfg(test)]
    pub(crate) fn test_ability_state(&self) -> (bool, bool, i32, i32) {
        (self.aiming, self.flip_draw, self.frame_extra, self.ability_cooldown)
    }

    /// Test-only: the charging/cooldown writes the scan witnesses stage.
    #[cfg(test)]
    pub(crate) fn test_set_ability(&mut self, charging: bool, cooldown: i32) {
        self.ability_charging = charging;
        self.ability_cooldown = cooldown;
    }

    /// `Mount.ExtraFall` / `Mount.FallDamage` (`MountData` :183/:181, properties :514/:516).
    pub(crate) fn extra_fall(&self) -> i32 {
        self.data().map_or(0, |d| d.extra_fall)
    }

    pub(crate) fn fall_damage(&self) -> f32 {
        self.data().map_or(0.0, |d| d.fall_damage)
    }

    /// `Mount.AutoJump` (:518) / `Mount.BlockExtraJumps` (:520).
    pub(crate) fn auto_jump(&self) -> bool {
        self.data().map_or(false, |d| d.constant_jump)
    }

    pub(crate) fn block_extra_jumps(&self) -> bool {
        self.data().map_or(false, |d| d.block_extra_jumps)
    }

    /// `Mount.CanUseWings` (`Mount.cs:574-584`) — an inactive mount leaves the
    /// player's wings untouched (`true`).
    pub(crate) fn can_use_wings(&self) -> bool {
        #[cfg(test)]
        if let Some(v) = self.test_can_use_wings {
            return v;
        }
        self.data().map_or(true, |d| d.can_use_wings)
    }

    /// `Mount.MovementStatsAreAdditive` (`Mount.cs:586-596`).
    pub(crate) fn movement_stats_are_additive(&self) -> bool {
        #[cfg(test)]
        if let Some(v) = self.test_additive {
            return v;
        }
        self.data().map_or(false, |d| d.movement_stats_are_additive)
    }

    /// `Mount.DismountOnItemUse` (:647-657).
    pub(crate) fn dismount_on_item_use(&self) -> bool {
        #[cfg(test)]
        if let Some(v) = self.test_dismounts_on_item_use {
            return self.active && v;
        }
        self.active && self.data().map_or(false, |d| d.dismounts_on_item_use)
    }

    /// `Mount.IsConsideredASlimeMount` (:522-532) — types 3 and 50.
    pub(crate) fn is_considered_a_slime_mount(&self) -> bool {
        self.kind == 3 || self.kind == 50
    }

    /// `Mount.PlayerOffset` (:411-425) — the per-frame player draw offset.
    pub(crate) fn player_offset(&self) -> i32 {
        if !self.active {
            return 0;
        }
        let Some(row) = self.data() else { return 0 };
        if self.frame >= row.total_frames {
            return 0;
        }
        row.player_y_offsets[self.frame as usize]
    }

    /// `Mount.PlayerOffsetHitbox` (:427-437).
    pub(crate) fn player_offset_hitbox(&self) -> i32 {
        if !self.active {
            return 0;
        }
        -self.player_offset() + self.data().map_or(0, |d| d.height_boost)
    }

    /// `Mount.IsAtIdle` (:598-612): the idle band active — Rudolph's draw
    /// uses it to hide the front strip (`Mount.cs:5586-5590`).
    pub(crate) fn is_at_idle(&self) -> bool {
        let Some(row) = self.data() else { return false };
        row.idle.count != 0 && self.idle_time >= self.idle_time_next
    }

    /// S1-P-i05: the frame state the hover gates read.
    #[cfg(test)]
    pub(crate) fn test_set_frame_state(&mut self, state: i32) {
        self.frame_state = state;
    }

    /// Test-only: the animator frame the HeightOffset family reads
    /// (`Mount.PlayerOffset` indexes `playerYOffsets[_frame]`, W4-d8 retire
    /// (1)).
    #[cfg(test)]
    pub(crate) fn test_set_frame(&mut self, frame: i32) {
        self.frame = frame;
    }

    /// Test-only: the fatigue pool value.
    #[cfg(test)]
    pub(crate) fn test_set_fatigue(&mut self, v: f32) {
        self.fatigue = v;
    }

    // The M2-MOUNT-2 rows (wing-allowed, additive-stat mounts) do not exist
    // yet; these test-only overrides let the merge branches be exercised now.
    #[cfg(test)]
    pub(crate) fn set_test_overrides(
        &mut self,
        can_use_wings: Option<bool>,
        additive: Option<bool>,
    ) {
        self.test_can_use_wings = can_use_wings;
        self.test_additive = additive;
    }

    #[cfg(test)]
    pub(crate) fn set_test_dismount_on_item_use(&mut self, v: Option<bool>) {
        self.test_dismounts_on_item_use = v;
    }
}

#[cfg(test)]
mod tests {
    // Both gate witnesses survive the M1 keep-one (i05's `allow_direction_change`
    // is the single fn): the i04 boundary probe (direct cooldown writes) and
    // the i12 recovery-decrement mirror.

    /// S1-P-i04 — `Mount.AllowDirectionChange` (`Mount.cs:634-645`): only
    /// the Scutlix (9) gates on the ability cooldown's half-max window
    /// (`abilityCooldown = 20`, `Mount.cs:1347-1426` — the row's
    /// `ability_cooldown`); every other mount allows the turn.
    #[test]
    fn s1_p_i04_only_the_scutlix_gates_the_direction_change() {
        let mut m = MountState::default();
        assert!(m.allow_direction_change(), "no mount allows the turn");
        m.set_mount(10, false); // the Unicorn
        assert!(m.allow_direction_change(), "the Unicorn allows it");
        m.set_mount(9, false); // the Scutlix
        // `SetMount` floors the Scutlix cooldown at 20 (`Mount.cs:6309-
        // 6316`, the port's `set_mount`): 20 >= 20/2 → LOCKED on equip.
        assert!(!m.allow_direction_change(), "the equip floor locks it");
        m.ability_cooldown = 11;
        assert!(!m.allow_direction_change(), "11 >= 10 stays locked");
        m.ability_cooldown = 10;
        assert!(!m.allow_direction_change(), "10 >= 10 locks");
        m.ability_cooldown = 9;
        assert!(m.allow_direction_change(), "9 < 10 opens the window");
        m.ability_cooldown = 0;
        assert!(m.allow_direction_change());
    }

    /// S1-P-i12 — `Mount.AllowDirectionChange` (`Mount.cs:634-645`): the
    /// Scutlix (type 9) reads `_abilityCooldown < _data.abilityCooldown / 2`
    /// (20/2 = 10, integer division); every other type returns true. The
    /// witness drives the cooldown through the real `SetMount` floor
    /// (`:6309-6316`) and the `AbilityRecovery` per-tick decrement
    /// (`:2950-2971`). Mirror clone, written not run.
    #[test]
    fn i12_allow_direction_change_is_the_scutlix_half_cooldown_gate() {
        let mut m = super::MountState::default();
        // No mount / a non-Scutlix type: always true (`:638`).
        assert!(m.allow_direction_change());
        assert!(m.set_mount(10, false).is_some());
        assert!(m.allow_direction_change(), "the Unicorn always allows");
        // The Scutlix floors its cooldown at 20 on equip (`:6309-6316`):
        // 20 < 10 is false — the fresh mount locks the turn.
        assert!(m.set_mount(9, false).is_some());
        assert!(!m.allow_direction_change(), "the fresh Scutlix locks");
        // Tick the cooldown down past the half-max boundary: 10 still
        // locks (`<` is strict), 9 allows.
        for _ in 0..10 {
            m.ability_recovery();
        }
        assert!(!m.allow_direction_change(), "10 is not < 10");
        m.ability_recovery();
        assert!(m.allow_direction_change(), "9 < 10 allows the turn");
    }

    /// W4-d8 DOC-SWEEP (3)/(4) — the Scutlix ability's self-contained half
    /// (WRITTEN NOT RUN, code-only): the eye table, the dead-zone clamp,
    /// the aim buckets, the two-beam fire and the charge-stop. Every
    /// expected value is hand-derived from the cited C# lines.
    #[test]
    fn w4_d8_the_scutlix_ability_math() {
        use super::*;
        let mut m = MountState::default();
        assert!(m.set_mount(9, false).is_some());
        // The eye table (`Mount.cs:1404-1425`): raw (60, 2) − (45, 54).
        let eyes = MountState::scutlix_eye_positions();
        assert_eq!(eyes[0], (15.0, -52.0), "index 0 = (60−45, 2−54)");
        assert_eq!(eyes[9], (31.0, -20.0), "index 9 = (76−45, 34−54)");
        // The dead-zone clamp (`:5385-5396`): a cursor inside the ±45×±54
        // box projects onto the edge. Center (1000, 500), cursor
        // (1010, 510): rel (10, 10), sx = 45/10 = 4.5, sy = 54/10 = 5.4;
        // sx < sy → *= sx → rel (45, 45) → (1045, 545).
        let c = Vec2::new(1000.0, 500.0);
        let clamped = m.clamp_to_dead_zone(c, Vec2::new(1010.0, 510.0));
        assert_eq!(clamped, Vec2::new(1045.0, 545.0), "the smaller scale wins");
        // Outside the box: the point stands.
        let far = Vec2::new(1200.0, 500.0);
        assert_eq!(m.clamp_to_dead_zone(c, far), far);
        // The aim buckets (`:5433-5459`): a level-right cursor → frame 8,
        // facing +1. The player centre (1000, 500), the cursor (1200, 500)
        // is outside the dead zone → angle 0°.
        let mut facing = -1;
        let changed = m.aim_ability_scutlix(c, &mut facing, 0.0, Vec2::new(1200.0, 500.0));
        assert_eq!(facing, 1, "the right cursor faces right (`:5423`)");
        assert_eq!(m.frame_extra(), 8, "0° < 22.5 → frame 8 (`:5437`)");
        assert!(changed, "the facing flipped");
        assert!(!m.flip_draw, "vx 0 → no flip (`:5425-5432`)");
        // A straight-up cursor (1000, 300): angle −90° → the < −90 branch
        // is NOT taken (−90 is not < −90) → facing +1, deg −90 → the
        // > −112.5 bucket → frame 6.
        let mut facing2 = 1;
        let _ = m.aim_ability_scutlix(c, &mut facing2, 0.0, Vec2::new(1000.0, 300.0));
        assert_eq!(m.frame_extra(), 6, "−90° > −112.5 → frame 6 (`:5458`)");
        // A left cursor (800, 500): angle 180° > 90 → facing −1,
        // deg = 180 − 180 = 0 → frame 8.
        let mut facing3 = 1;
        let _ = m.aim_ability_scutlix(c, &mut facing3, 0.0, Vec2::new(800.0, 500.0));
        assert_eq!(facing3, -1, "the left fold (`:5413`)");
        assert_eq!(m.frame_extra(), 8);
        // The fire (`:3279-3300`): frame 8 → eye base (8−6)×2 = 4, the
        // eyes[4] = (80−45, 10−54) = (35, −44), eyes[5] = (39, −36).
        // Player pos (980, 458), width 20, height 42 → anchor
        // (980 + 20/2, 458 + 42) = (990, 500). Facing +1, xOffset 1,
        // yOffset 6: eye0 = (990 + 35 + 1, 500 − 44 + 6) = (1026, 462).
        // The cursor (1200, 500) is outside the dead zone (rel 200, 0).
        // aim = normalize((1200, 500) − (1026, 462)) × 14.
        let mut fire_facing = 1;
        m.aim_ability_scutlix(c, &mut fire_facing, 0.0, Vec2::new(1200.0, 500.0));
        let beams = m
            .scutlix_laser_fire(
                Vec2::new(980.0, 458.0),
                20.0,
                42.0,
                1,
                Vec2::new(1200.0, 500.0),
            )
            .expect("the Scutlix fires");
        let d = Vec2::new(1200.0 - 1026.0, 500.0 - 462.0).normalize_or_zero() * 14.0;
        assert!((beams[0].0 - (1026.0 + d.x)).abs() < 1e-4, "eye0 + the aim");
        assert!((beams[0].1 - (462.0 + d.y)).abs() < 1e-4);
        assert!((beams[0].2 - d.x).abs() < 1e-4, "the ×14 velocity");
        assert!((beams[0].3 - d.y).abs() < 1e-4);
        // The second eye: eyes[5] = (39, −36) → (990 + 39 + 1, 500 − 36 + 6)
        // = (1030, 470).
        let d2 = Vec2::new(1200.0 - 1030.0, 500.0 - 470.0).normalize_or_zero() * 14.0;
        assert!((beams[1].0 - (1030.0 + d2.x)).abs() < 1e-4, "eye1 + the aim");
        // A non-Scutlix mount never fires.
        let mut u = MountState::default();
        assert!(u.set_mount(10, false).is_some());
        assert!(u.scutlix_laser_fire(Vec2::ZERO, 20.0, 42.0, 1, Vec2::X).is_none());
        // StopAbilityCharge (`:2934-2943`): the flag drops, the row's
        // cooldown 20 / duration 0 re-arm.
        m.start_ability_charge_remote();
        assert!(m.ability_charging());
        m.ability_cooldown = 3;
        m.stop_ability_charge();
        assert!(!m.ability_charging());
        assert_eq!(m.ability_cooldown, 20, "the row's cooldown (`:1356`)");
        assert_eq!(m.ability_duration, 0, "the row's duration (`:1357`)");
    }

    /// W4-d8 FINAL-PHASE (1) — the Drill (8) ability's self-contained half
    /// (WRITTEN NOT RUN, code-only): the fresh `DrillMountData`, the
    /// `UpdateDrill` cooldown tick + diode lerp, the `AimAbility` diode
    /// target/wrap + crosshair pin, the `UseAbility` toggle + 453 spawn
    /// tuple, and the `UpdateEffects` no-crosshair clear. Every expected
    /// value is hand-derived from the cited C# lines. The `UseDrill` mining
    /// WRITE stays M2-MOUNT-4 (the split-contract doc, research/226).
    #[test]
    fn w4_d8_the_drill_ability_math() {
        use super::*;
        let mut m = MountState::default();
        assert!(m.set_mount(8, false).is_some());
        // The fresh payload (`:6361-6364` → `:50-57`): eight default beams,
        // rotations 0, beamCooldown 0, crosshair unset.
        let d = m.drill_data();
        assert_eq!(d.beams.len(), 8);
        assert_eq!(d.beams[0], DrillBeam::default(), "(-1,-1), cd 0, purpose 0");
        assert_eq!(d.diode_rotation, 0.0);
        assert_eq!(d.beam_cooldown, 0);
        assert_eq!(d.crosshair_position, Vec2::ZERO);
        // UpdateDrill's beam countdown (`:3054-3062`): a beam at cd 3 ticks
        // 3→2→1, then the 1→0 arm latches the target back to (-1,-1).
        m.drill.beams[0].cooldown = 3;
        m.drill.beams[0].cur_tile_target = (10, 20);
        m.update_drill();
        assert_eq!(m.drill.beams[0].cooldown, 2, "3 → 2 (`:3056`)");
        assert_eq!(m.drill.beams[0].cur_tile_target, (10, 20), "target holds");
        m.update_drill();
        assert_eq!(m.drill.beams[0].cooldown, 1, "2 → 1");
        m.update_drill();
        assert_eq!(m.drill.beams[0].cooldown, 0, "1 → 0 (`:3060`)");
        assert_eq!(m.drill.beams[0].cur_tile_target, (-1, -1), "the latch (`:3061`)");
        // The diode lerp (`:3064`): rotation 0, target 2 → 0*0.85 + 0.15*2
        // = 0.3. The shared gate (`:3065-3068`): beamCooldown 2 → 1.
        m.drill.diode_rotation = 0.0;
        m.drill.diode_rotation_target = 2.0;
        m.drill.beam_cooldown = 2;
        m.update_drill();
        assert!((m.drill.diode_rotation - 0.3).abs() < 1e-6, "the 15% lerp");
        assert_eq!(m.drill.beam_cooldown, 1, "the gate countdown");
        // AimAbility's Drill case (`:5533-5562`): a level-right cursor
        // (1200, 500) from centre (1000, 500) is outside the ±80×±80 dead
        // zone → angle 0 → target 0. The crosshair pins the RAW mouse.
        let c = Vec2::new(1000.0, 500.0);
        let mouse = Vec2::new(1200.0, 500.0);
        assert!(m.aim_ability_drill(c, mouse), "the case always returns true");
        assert!((m.drill.diode_rotation_target - 0.0).abs() < 1e-6, "angle 0");
        assert_eq!(m.drill.crosshair_position, mouse, "the raw pin (`:5560`)");
        // A straight-up cursor (1000, 300): angle −π/2 → wrapped to 3π/2
        // (`:5537-5541`). Reset the current rotation to 0 so it wraps to 0;
        // 0 < 3π/2 and 3π/2 − 0 > π → cur += 2π (`:5548-5554`) so the lerp
        // goes the short way (down through 2π toward 3π/2).
        m.drill.diode_rotation = 0.0;
        let _ = m.aim_ability_drill(c, Vec2::new(1000.0, 300.0));
        let three_pi_2 = std::f32::consts::PI * 1.5;
        assert!((m.drill.diode_rotation_target - three_pi_2).abs() < 1e-4, "−π/2 → 3π/2");
        assert!((m.drill.diode_rotation - std::f32::consts::PI * 2.0).abs() < 1e-4, "the +2π nudge");
        // UseAbility's local toggle (`:3330-3355`): the press on an inactive
        // drill spawns the 453 at the mouse with ai0/ai1 = mouse − player.
        let player_pos = Vec2::new(980.0, 458.0);
        let spawn = m
            .use_ability_drill(player_pos, mouse, true, true)
            .expect("the press spawns the crosshair");
        assert_eq!(spawn, (1200.0, 500.0, 220.0, 42.0), "x, y, ai0, ai1");
        assert!(m.ability_active(), "the flag sets (`:3347`)");
        // A second press while active spawns nothing (`:3337` gate).
        assert!(m.use_ability_drill(player_pos, mouse, true, true).is_none());
        // The release clears the flag, no spawn (`:3333-3336`).
        assert!(m.use_ability_drill(player_pos, mouse, false, true).is_none());
        assert!(!m.ability_active());
        // The remote branch (`:3350-3353`): the flag follows toggleOn.
        assert!(m.use_ability_drill(player_pos, mouse, true, false).is_none());
        assert!(m.ability_active(), "remote toggleOn sets");
        assert!(m.use_ability_drill(player_pos, mouse, false, false).is_none());
        assert!(!m.ability_active(), "remote toggleOff clears");
        // UpdateEffects' no-crosshair gate (`:5074-5078`): count 0 drops the
        // flag; count 1 keeps it.
        m.ability_active = true;
        m.drill_update_effects_gate(0);
        assert!(!m.ability_active(), "no 453 → the flag drops");
        m.ability_active = true;
        m.drill_update_effects_gate(1);
        assert!(m.ability_active(), "a live 453 keeps it");
        // A non-Drill mount is inert: update_drill / aim / use are no-ops.
        let mut u = MountState::default();
        assert!(u.set_mount(10, false).is_some());
        u.update_drill();
        assert!(!u.aim_ability_drill(c, mouse), "the default arm (`:5563`)");
        assert!(u.use_ability_drill(player_pos, mouse, true, true).is_none());

    }

    // --- M2-MOUNT-4 witnesses (WRITTEN NOT RUN — code-only lane) ------------

    /// `Mount.scutlixEyePositions` (`Mount.cs:1403-1426`): every row is the
    /// raw pair MINUS (45, 54); the pair index `(frameExtra - 6) * 2` walks
    /// the five aim bands.
    #[test]
    fn m4_the_scutlix_eye_table_is_the_raw_pairs_minus_the_texture_size() {
        use super::{SCUTLIX_EYE_POSITIONS, SCUTLIX_TEXTURE_SIZE};
        let raw = [
            (60.0f32, 2.0f32),
            (70.0, 6.0),
            (68.0, 6.0),
            (76.0, 12.0),
            (80.0, 10.0),
            (84.0, 18.0),
            (74.0, 20.0),
            (76.0, 24.0),
            (70.0, 34.0),
            (76.0, 34.0),
        ];
        for (i, (x, y)) in raw.iter().enumerate() {
            assert_eq!(
                SCUTLIX_EYE_POSITIONS[i],
                glam::Vec2::new(x - SCUTLIX_TEXTURE_SIZE.x, y - SCUTLIX_TEXTURE_SIZE.y),
                "row {i}"
            );
        }
        // The band-8 pair (frameExtra 8 → index 4/5).
        assert_eq!(SCUTLIX_EYE_POSITIONS[4], glam::Vec2::new(35.0, -44.0));
        assert_eq!(SCUTLIX_EYE_POSITIONS[5], glam::Vec2::new(39.0, -36.0));
    }

    /// `Mount.ClampToDeadZone` (`Mount.cs:5362-5399`): an aim inside the
    /// half-box pushes to the edge by the SMALLER axis ratio; an outside aim
    /// passes through; a non-ability mount is the identity.
    #[test]
    fn m4_the_dead_zone_clamp_pushes_inside_aims_to_the_box_edge() {
        use super::MountState;
        let center = glam::Vec2::new(100.0, 100.0);
        let mut m = MountState::default();
        // No mount: the identity (`:5380-5381`).
        let p = center + glam::Vec2::new(3.0, 3.0);
        assert_eq!(m.clamp_to_dead_zone(center, p), p);
        // The Scutlix: X bound 45, Y bound 54. An aim (10, 10) inside both:
        // ratioX 45/10 = 4.5 > ratioY 54/10 = 5.4? No — 4.5 < 5.4, so the X
        // ratio (the smaller) scales: (45, 45).
        m.set_mount(9, false);
        let out = m.clamp_to_dead_zone(center, center + glam::Vec2::new(10.0, 10.0));
        assert_eq!(out - center, glam::Vec2::new(45.0, 45.0));
        // (40, 1): ratioX 45/40 = 1.125 < ratioY 54/1 = 54 → X wins:
        // (45, 1.125).
        let out = m.clamp_to_dead_zone(center, center + glam::Vec2::new(40.0, 1.0));
        assert_eq!(out - center, glam::Vec2::new(45.0, 1.125));
        // Outside the box: untouched (`:5385` fails).
        let far = center + glam::Vec2::new(100.0, 0.0);
        assert_eq!(m.clamp_to_dead_zone(center, far), far);
        // The Santank: X bound 23, Y bound 2 — the thin band. (10, 1) inside:
        // ratioX 23/10 = 2.3 > ratioY 2/1 = 2 → Y wins: (20, 2).
        m.set_mount(46, false);
        let out = m.clamp_to_dead_zone(center, center + glam::Vec2::new(10.0, 1.0));
        assert_eq!(out - center, glam::Vec2::new(20.0, 2.0));
        // A vertical Santank aim (0, 1): ratioX 23/0 = +inf > 2 → Y wins:
        // (0, 2) — the C#'s float divide-by-zero, reproduced.
        let out = m.clamp_to_dead_zone(center, center + glam::Vec2::new(0.0, 1.0));
        assert_eq!(out - center, glam::Vec2::new(0.0, 2.0));
        // The Drill: an 80x80 square box; (10, 10) scales by 8 → (80, 80)
        // (`ClampToDeadZone` case 8, `Mount.cs:5376-5379`).
        m.set_mount(8, false);
        let out = m.clamp_to_dead_zone(center, center + glam::Vec2::new(10.0, 10.0));
        assert_eq!(out - center, glam::Vec2::new(80.0, 80.0));
    }

    /// `Mount.AimAbility` case 9 (`Mount.cs:5406-5487`): the five degree
    /// bands fold into frameExtra 6-10, the >90/<-90 arms flip the facing,
    /// and the flipDraw follows the facing-vs-velocity opposition.
    #[test]
    fn m4_the_scutlix_aim_bands_fold_the_angle_into_frame_extra() {
        use super::MountState;
        let center = glam::Vec2::ZERO;
        let mut m = MountState::default();
        m.set_mount(9, false);
        // Straight right (0°) → band 8, facing 1, no flip (vx 0).
        let (changed, facing) =
            m.aim_ability(center, glam::Vec2::new(200.0, 0.0), 1, 0.0);
        assert_eq!((m.frame_extra(), facing), (8, 1));
        assert!(changed, "the band moved off the reset 0");
        assert!(!m.test_ability_state().1, "no flip at rest");
        // 45° down-right → band 9 (`22.5 <= 45 < 67.5`).
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(100.0, 100.0), 1, 0.0);
        assert_eq!((m.frame_extra(), facing), (9, 1));
        // Straight down (90°) → band 10 (`67.5 <= 90 < 112.5`).
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(0.0, 100.0), 1, 0.0);
        assert_eq!((m.frame_extra(), facing), (10, 1));
        // Up-left (-135°) → facing -1, deg folds to -45 → band 7.
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(-100.0, -100.0), 1, 0.0);
        assert_eq!((m.frame_extra(), facing), (7, -1));
        // Straight left (180°) → facing -1, deg 0 → band 8; running right
        // (vx > 0) against the left facing sets flipDraw.
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(-200.0, 0.0), 1, 5.0);
        assert_eq!((m.frame_extra(), facing), (8, -1));
        assert!(m.test_ability_state().1, "the left aim vs the right run flips");
        // Straight up (-90°) → band 6 (`-112.5 < -90 <= -67.5`).
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(0.0, -100.0), 1, 0.0);
        assert_eq!((m.frame_extra(), facing), (6, 1));
    }

    /// `Mount.AimAbility` case 46 (`Mount.cs:5488-5532`): the Santank folds
    /// the facing + flipDraw but KEEPS frameExtra; `ResetHeadPosition`
    /// (`:5349-5360`) keeps the Santank's band and zeroes the Scutlix's.
    #[test]
    fn m4_the_santank_aim_keeps_the_band_and_the_reset_spares_it() {
        use super::MountState;
        let center = glam::Vec2::ZERO;
        let mut m = MountState::default();
        m.set_mount(46, false);
        m.frame_extra = 3; // a pre-existing band (the animator's)
        let (_, facing) = m.aim_ability(center, glam::Vec2::new(-200.0, 0.0), 1, 0.0);
        assert_eq!(facing, -1);
        assert_eq!(m.frame_extra(), 3, "the Santank keeps its band");
        assert!(m.test_ability_state().0, "aiming armed");
        m.reset_head_position();
        assert_eq!(m.frame_extra(), 3, "the reset spares the Santank band");
        assert!(!m.test_ability_state().0, "aiming cleared");
        // The Scutlix reset zeroes the band.
        m.set_mount(9, false);
        m.aim_ability(center, glam::Vec2::new(100.0, 100.0), 1, 0.0);
        assert_eq!(m.frame_extra(), 9);
        m.reset_head_position();
        assert_eq!(m.frame_extra(), 0, "the Scutlix band zeroes");
    }

    /// `Mount.StopAbilityCharge` (`Mount.cs:2934-2943`): the 9/46 fire
    /// re-arms the row cooldown (20/40) + duration and clears charging;
    /// other types no-op.
    #[test]
    fn m4_stop_ability_charge_rearms_the_row_cooldown() {
        use super::MountState;
        let mut m = MountState::default();
        m.set_mount(9, false);
        m.test_set_ability(true, 0);
        m.stop_ability_charge();
        assert!(!m.ability_charging());
        assert_eq!(m.ability_cooldown(), 20, "the Scutlix row's 20");
        m.set_mount(46, false);
        m.test_set_ability(true, 5);
        m.stop_ability_charge();
        assert!(!m.ability_charging());
        assert_eq!(m.ability_cooldown(), 40, "the Santank row's 40");
        // The Unicorn: no arm (`:2937` gates 9/46 only).
        m.set_mount(10, false);
        m.test_set_ability(true, 7);
        m.stop_ability_charge();
        assert!(m.ability_charging(), "the Unicorn keeps charging");
        assert_eq!(m.ability_cooldown(), 7);
    }

    #[test]
    fn the_cart_rows_carry_the_setas_minecart_body() {
        // `Mount.SetAsMinecart` (`Mount.cs:2752-2804`): the shared body plus
        // the base cart's own fields.
        let m = mount_data(6).expect("the base minecart row");
        assert!(m.minecart);
        assert_eq!(m.buff, 118);
        assert_eq!(m.height_boost, 10);
        assert_eq!(m.flight_time_max, 0);
        assert_eq!(m.fall_damage, 1.0);
        assert_eq!(m.run_speed, 13.0);
        assert_eq!(m.acceleration, 0.04);
        assert_eq!(m.jump_height, 15);
        assert_eq!(m.jump_speed, 5.15);
        assert!(m.block_extra_jumps);
        assert_eq!(m.total_frames, 3);
        assert_eq!(m.player_y_offsets.len(), m.total_frames as usize);
        assert_eq!(m.standing.count, 1);
        assert_eq!(m.running.count, 3);
        assert_eq!(m.flying.count, 0);
        assert_eq!(m.front_sheet, "Mount_Minecart");
        // The cosmetic variants (`Mount.cs:971-1115`): all 27 cart rows.
        for id in [6, 11, 13, 15, 16, 18, 19, 20, 21, 22, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 38, 39, 51, 53] {
            let row = mount_data(id).unwrap_or_else(|| panic!("cart row {id}"));
            assert!(row.minecart, "row {id} is a cart");
            assert_eq!(row.flight_time_max, 0, "row {id} cannot fly");
            assert!(!row.can_use_wings, "row {id} suppresses wings");
        }
        // The mech/wood/mole overrides.
        let mech = mount_data(11).unwrap();
        assert_eq!(mech.height_boost, 12);
        assert_eq!(mech.x_offset, -1);
        assert_eq!((mech.y_offset, mech.player_head_offset), (11, 14));
        assert_eq!(mech.spawn_dust, 213, "S1-L-8b: `Mount.cs:1493` (was 0)");
        let wood = mount_data(13).unwrap();
        assert_eq!((wood.run_speed, wood.acceleration), (10.0, 0.03));
        let mole = mount_data(39).unwrap();
        assert_eq!((mole.run_speed, mole.acceleration), (6.0, 0.02));
        assert_eq!(mole.y_offset, 13 - 2);
        // The fart carts' vertical offsets (`Mount.cs:1102`, `:1110`, both
        // `SetAsMinecart(..., -10, -8)`): `yOffset = 13 + (-10)` (`:2777`) and
        // `playerYOffsets = 8 - (-10) + (-8) = 10` (`:2772` — S1-L-8b fixes
        // the port's old 0).
        let fart = mount_data(51).unwrap();
        assert_eq!(fart.y_offset, 13 - 10);
        assert_eq!(fart.player_y_offsets[0], 10);
        assert_eq!(fart.spawn_dust, 211, "`Mount.cs:1103` overwrites the 213");
        assert_eq!(mount_data(53).unwrap().spawn_dust, 211, ":1111");
    }

    #[test]
    fn the_cart_items_summon_their_rows() {
        // `Item.DefaultToMinecart` (`Item.cs:40615-40620` + the per-item sites).
        let pairs = [
            (2343, 6),
            (3353, 11),
            (4066, 15),
            (4067, 16),
            (4426, 18),
            (4443, 22),
            (4450, 24),
            (4469, 33),
            (4472, 36),
            (4745, 38),
            (4763, 39),
            (5125, 51),
            (5288, 53),
        ];
        for (item, id) in pairs {
            assert_eq!(mount_type_of_item(item), Some(id), "item {item}");
        }
        // A saddle still routes to its own row (the shared table grew).
        assert_eq!(mount_type_of_item(1914), Some(0));
        assert_eq!(mount_type_of_buff(118), Some(6), "the cart buff maps back to its row");
    }

    #[test]
    fn the_flyer_rows_answer_the_flight_gates() {
        // `Mount.CanFly` (`:2865-2884`): `flightTimeMax > 0`, the Dark Mage
        // Book (48) excluded; `CanHover` (`:2886-2901`) needs `usesHover`
        // (the lava shark only while swimming).
        let mut m = MountState::default();
        // The Pigron flies (160 partial) and does not hover.
        m.set_mount(2, false);
        assert!(m.can_fly());
        assert!(!m.can_hover());
        m.dismount();
        // The Book hovers but never flies.
        m.set_mount(48, false);
        assert!(!m.can_fly());
        assert!(m.can_hover());
        m.dismount();
        // The lava shark hovers only in the swim frame state.
        m.set_mount(49, false);
        assert!(!m.can_fly(), "flightTimeMax is 0");
        m.test_set_frame_state(2);
        assert!(!m.can_hover());
        m.test_set_frame_state(4);
        assert!(m.can_hover());
        m.dismount();
        // The UFO ignores fatigue; the Pigron builds it.
        m.set_mount(7, false);
        assert!(m.does_hover_ignore_fatigue());
        m.dismount();
        m.set_mount(2, false);
        assert!(!m.does_hover_ignore_fatigue());
    }

    #[test]
    fn the_hover_fuel_drains_and_the_fatigue_builds() {
        let mut m = MountState::default();
        m.set_mount(5, false);
        assert!(m.can_hover());
        m.test_set_frame_state(2);
        // A fresh mount has an empty flight budget (`:6291`), so the very
        // first hover tick burns fatigue (gravity/defaultGravity = 1).
        let vy = m.hover_integrate(-4.0, false, true, false, 0.4);
        assert_eq!(m.fly_time(), 0);
        assert_eq!(m.fatigue, 1.0);
        // Ascending (control_jump) subtracts the acceleration: vy gets more
        // negative, i.e. upward, and saturates at the fatigue-scaled cap.
        assert!(vy < -4.0);
        // The grounded refill restores the budget (`ResetFlightTime`), then
        // the flight seconds burn before the fatigue builds again.
        m.test_set_fatigue(0.0);
        m.reset_flight_time(0.0, 0);
        assert_eq!(m.fly_time(), 320);
        let vy = m.hover_integrate(-4.0, false, true, false, 0.4);
        assert_eq!(m.fly_time(), 319);
        assert_eq!(m.fatigue, 0.0);
        assert!(vy < -4.0);
        // Not hovering (frame state 0): pure gravity, no fuel drain.
        m.test_set_frame_state(0);
        let vy = m.hover_integrate(1.0, false, false, false, 0.4);
        assert_eq!(vy, 1.4);
        assert_eq!(m.fly_time(), 319);
    }

    #[test]
    fn the_hover_fatigue_recovers_on_rest() {
        // `Mount.FatigueRecovery` (`Mount.cs:2973-2983`): -2 to 0.
        let mut m = MountState::default();
        m.set_mount(5, false);
        m.test_set_fatigue(7.0);
        m.fatigue_recovery();
        assert_eq!(m.fatigue, 5.0);
        m.test_set_fatigue(1.0);
        m.fatigue_recovery();
        assert_eq!(m.fatigue, 0.0);
    }

    /// F016 c0794 — `Mount.UpdateFrame`'s Bee (5) idle arm (`Mount.cs:4173-4214`).
    /// The `_type == 5` block (`:4178-4192`) runs on EVERY standing tick, not
    /// only while `_idleTime == 0`: with fatigue it sets `_idleTimeNext =
    /// _idleTime + 1` only at `_idleTime == 0` (`:4182-4185`); with zero
    /// fatigue it rewrites `_idleTime = 0; _idleTimeNext = 2` (`:4187-4191`)
    /// before the `:4213` increment, pinning the counter at 1 so the bee never
    /// enters the idle band.
    #[test]
    fn c0794_bee_zero_fatigue_never_enters_the_idle_band() {
        let mut m = MountState::default();
        assert!(m.set_mount(5, false).is_some());
        m.test_set_fatigue(0.0);
        for tick in 0..10 {
            m.update_frame(FRAME_STANDING, 0.0, 0.0, false, false, false, 0, 0, false);
            assert_eq!(m.idle_time, 1, "tick {tick}: `:4189-4190` + `:4213` pin 1");
            assert_eq!(m.idle_time_next, 2, "tick {tick}: `:4190`");
            assert_eq!(m.frame, 0, "tick {tick}: standing frame");
            assert!(!m.is_at_idle(), "tick {tick}: zero fatigue never idles");
        }
        // A fatigued bee arms the one-tick delay at `_idleTime == 0`
        // (`:4180-4185`), then the same tick's increment reaches the idle
        // band (`1 >= 1`, `:4216`): `_frame = idleFrameStart` (8) and the
        // Bee mirrors it into `_frameExtra` (`:4275-4278`).
        m.test_set_fatigue(1.0);
        m.idle_time = 0;
        m.idle_time_next = -1;
        m.update_frame(FRAME_STANDING, 0.0, 0.0, false, false, false, 0, 0, false);
        assert_eq!(m.idle_time, 1);
        assert_eq!(m.idle_time_next, 1, "`:4184`: _idleTimeNext = _idleTime + 1");
        assert_eq!(m.frame, 8, "idleFrameStart (BEE.idle.start, `Mount.cs:1209`)");
        assert_eq!(m.frame_extra, 8, "`:4275-4278`");
    }

    /// F016 c0797 — `Mount.Hover`'s rotation/light tail (`Mount.cs:3516-3569`),
    /// ported as [`MountState::hover_tail`].
    #[test]
    fn c0797_hover_tail_writes_the_three_type_rotations() {
        // Type 7 (UFO, dashSpeed 8): `PI/4 * clamp(vx/8, ±0.95) / 2`; the
        // light head `(0.4, 0.2 * |2 - frame/2| / 2, 0)` at
        // `(int)(x + width/2) / 16`, `(int)(y + height/2) / 16` (`:3516-3531`).
        let mut ufo = MountState::default();
        assert!(ufo.set_mount(7, false).is_some());
        ufo.frame = 2;
        let tail = ufo.hover_tail(16.0, 0.0, 1, 20.0, 42.0, Vec2::new(100.0, 200.0));
        let expected = std::f32::consts::PI / 4.0 * 0.95 / 2.0;
        assert!((tail.full_rotation.unwrap() - expected).abs() < 1e-6);
        assert_eq!(tail.full_rotation_origin, None);
        assert_eq!(tail.light, Some((6, 13, 0.4, 0.1, 0.0)));
        // Frame 4 → |2 - 2| / 2 = 0: the light's green channel goes dark.
        ufo.frame = 4;
        let tail = ufo.hover_tail(-16.0, 0.0, 1, 20.0, 42.0, Vec2::new(100.0, 200.0));
        assert!((tail.full_rotation.unwrap() + expected).abs() < 1e-6);
        assert_eq!(tail.light, Some((6, 13, 0.4, 0.0, 0.0)));
        // Type 8 (Drill, dashSpeed 4): full rotation + `outerRingRotation +=
        // vx/80` with the ±PI wrap (`:3532-3557`); the payload lives on the
        // mount, so the state write is live inside `hover_tail`.
        let mut drill = MountState::default();
        assert!(drill.set_mount(8, false).is_some());
        let tail = drill.hover_tail(2.0, 0.0, 1, 20.0, 42.0, Vec2::ZERO);
        let expected8 = std::f32::consts::PI / 4.0 * 0.5 / 2.0;
        assert!((tail.full_rotation.unwrap() - expected8).abs() < 1e-6);
        assert!((drill.drill.outer_ring_rotation - 2.0 / 80.0).abs() < 1e-7);
        assert_eq!(tail.light, None);
        assert_eq!(tail.full_rotation_origin, None);
        // Wrap across +PI (`:3548-3551`) and -PI (`:3552-3555`).
        drill.drill.outer_ring_rotation = std::f32::consts::PI - 0.01;
        drill.hover_tail(4.0, 0.0, 1, 20.0, 42.0, Vec2::ZERO);
        assert!(
            (drill.drill.outer_ring_rotation - (-std::f32::consts::PI + 0.04)).abs() < 1e-5
        );
        drill.drill.outer_ring_rotation = -std::f32::consts::PI + 0.01;
        drill.hover_tail(-4.0, 0.0, 1, 20.0, 42.0, Vec2::ZERO);
        assert!((drill.drill.outer_ring_rotation - (std::f32::consts::PI - 0.04)).abs() < 1e-5);
        // Type 23 (WitchBroom, dashSpeed 9): `-PI/16 * clamp(-vy/9) *
        // direction + PI/16 * clamp(vx/9)`, origin `(width/2, height)`
        // (`:3558-3569`).
        let mut broom = MountState::default();
        assert!(broom.set_mount(23, false).is_some());
        let tail = broom.hover_tail(4.5, -9.0, 1, 20.0, 42.0, Vec2::ZERO);
        let expected23 =
            -(std::f32::consts::PI) / 16.0 * 1.0 + std::f32::consts::PI / 16.0 * 0.5;
        assert!((tail.full_rotation.unwrap() - expected23).abs() < 1e-6);
        assert_eq!(tail.full_rotation_origin, Some((10.0, 42.0)));
        // direction -1 flips the vertical term (`:3564`).
        let tail = broom.hover_tail(0.0, -9.0, -1, 20.0, 42.0, Vec2::ZERO);
        let expected23 = -(std::f32::consts::PI) / 16.0 * 1.0 * -1.0;
        assert!((tail.full_rotation.unwrap() - expected23).abs() < 1e-6);
        // A hover type with no rotation tail (Cute Fishron 12) returns nothing.
        let mut fish = MountState::default();
        assert!(fish.set_mount(12, false).is_some());
        let tail = fish.hover_tail(1.0, -1.0, 1, 20.0, 42.0, Vec2::ZERO);
        assert_eq!(tail, HoverTail::default());
    }

    /// F016 c0797 — the non-hover `0.001` pin's tile probe (`Mount.cs:3504-3510`):
    /// `Collision.TileCollision(position, UnitY * gravDir * 1f, width, height,
    /// fallThrough: false, fall2: false, (int)gravDir).Y != 0f || controlDown`.
    #[test]
    fn c0797_hover_non_hover_zero_pin_takes_the_tile_probe() {
        let mut m = MountState::default();
        assert!(m.set_mount(7, false).is_some());
        m.test_set_frame_state(0); // not hovering -> the `else if (flag)` arm
        let probe = |m: &mut MountState, tile_blocked: bool, control_down: bool| {
            m.hover_integrate_ex_probed(
                0.0, false, false, control_down, 0.4, false, false, tile_blocked,
            )
        };
        // vy 0, no probe, no Down: velocity stays 0 (`:3507` false).
        assert_eq!(probe(&mut m, false, false), 0.0);
        // Solid probe below: pins 0.001.
        assert_eq!(probe(&mut m, true, false), 0.001);
        // Down held pins 0.001 even without the probe (`:3507` `|| controlDown`).
        assert_eq!(probe(&mut m, false, true), 0.001);
        // The `-0.001` sentinel shifts back to 0 (`:3512-3515`).
        assert_eq!(
            m.hover_integrate_ex_probed(-0.001, false, false, false, 0.4, false, false, false),
            0.0
        );
        // The pre-F016 wrapper keeps the controlDown-only pin until the
        // player caller passes the probe (cross-file).
        assert_eq!(m.hover_integrate_ex(0.0, false, false, false, 0.4, false, false), 0.0);
        assert_eq!(m.hover_integrate_ex(0.0, false, false, true, 0.4, false, false), 0.001);
    }

    /// A01-0011 — `Mount.Hover` integration scales gravity by `gravDir`
    /// (`Mount.cs:3465-3466`, `:3502`), while the fatigue rate (`:3380`) keeps
    /// the unsigned `gravity / defaultGravity`.
    #[test]
    fn a01_0011_hover_gravity_is_signed_by_grav_dir() {
        // DarkMageBook (48) is a hover mount outside `DoesHoverIgnoresFatigue`:
        // its non-hover arm adds `gravity * gravDir` (`:3502`).
        let non_hover = |grav_dir: f32| {
            let mut m = MountState::default();
            assert!(m.set_mount(48, false).is_some());
            m.test_set_frame_state(0);
            m.hover_integrate_ex_state(
                0.0, false, false, false, 0.4, grav_dir, false, false, false,
            )
        };
        assert_eq!(non_hover(1.0), (0.4, false));
        assert_eq!(non_hover(-1.0), (-0.4, false));
        // The Book's fuel-exhausted idle drift arm (`:3465-3466`): reversed
        // gravity drifts upward (then the clamp moves toward the -0.001 floor).
        let drift = |grav_dir: f32| {
            let mut m = MountState::default();
            assert!(m.set_mount(48, false).is_some());
            m.test_set_frame_state(2);
            m.hover_integrate_ex_state(
                0.0, false, false, false, 0.4, grav_dir, false, false, false,
            )
            .0
        };
        assert!((drift(1.0) - 0.4).abs() < 1e-6, "normal gravity drifts down");
        let down = drift(-1.0);
        assert!(down < 0.0 && (down + 0.2).abs() < 1e-5, "reversed gravity drifts up: {down}");
        // The fatigue rate stays on unsigned gravity (`:3380`): the Bee (5,
        // fatigued set) with gravDir -1 still gains +gravity/DEFAULT_GRAVITY.
        let mut bee = MountState::default();
        assert!(bee.set_mount(5, false).is_some());
        bee.test_set_frame_state(2);
        let _ = bee.hover_integrate_ex_state(
            0.0, false, false, false, 0.4, -1.0, false, false, false,
        );
        assert_eq!(bee.fatigue, 1.0);
    }

    use super::*;

    /// S1-P-i05 — the Scutlix's `AllowDirectionChange` (`Mount.cs:634-645`):
    /// the ability cooldown must drop under half the row's 20; every other
    /// mount (and the inactive state) allows the change. The run-key
    /// direction lock (`Player.cs:19837`) reads it. WRITTEN NOT RUN.
    #[test]
    fn s1_p_i05_the_scutlix_cooldown_gates_the_direction_change() {
        let mut m = MountState::default();
        assert!(m.allow_direction_change(), "no mount allows the change");
        m.set_mount(9, false);
        m.ability_cooldown = 20;
        assert!(!m.allow_direction_change(), "the full cooldown locks it");
        m.ability_cooldown = 10;
        assert!(!m.allow_direction_change(), "10 == 20/2 is still locked");
        m.ability_cooldown = 9;
        assert!(m.allow_direction_change(), "under half unlocks it");
        // A non-Scutlix mount always allows it (the `_type == 9` gate).
        // The Drill (8, `Mount.cs:1278-1346`) — a ported row with no
        // ability-cooldown direction gate; even a pinned cooldown never
        // locks it.
        let mut drill = MountState::default();
        drill.set_mount(8, false);
        drill.ability_cooldown = 100;
        assert!(drill.allow_direction_change(), "the drill never locks");
    }

    #[test]
    fn the_twelve_ground_rows_carry_the_exact_c_constants() {
        // DW-1.2 — values read from Mount.Initialize (`Mount.cs:701-2572`).
        let unicorn = mount_data(10).unwrap();
        assert_eq!(
            (unicorn.run_speed, unicorn.dash_speed, unicorn.acceleration),
            (4.0, 12.0, 0.3)
        );
        assert_eq!(unicorn.buff, 162);
        assert_eq!(unicorn.height_boost, 34);
        let horse = mount_data(40).unwrap();
        assert_eq!(
            (horse.run_speed, horse.dash_speed, horse.acceleration),
            (3.0, 9.0, 0.25)
        );
        assert_eq!(horse.buff, 275);
        assert_eq!(mount_data(41).unwrap().buff, 276);
        assert_eq!(mount_data(42).unwrap().buff, 277);
        let rudolph = mount_data(0).unwrap();
        assert_eq!(rudolph.flight_time_max, 160);
        assert_eq!(rudolph.buff, 90);
        assert!(mount_data(3).unwrap().constant_jump);
        assert!(mount_data(43).unwrap().constant_jump);
        assert!(mount_data(50).unwrap().constant_jump);
        assert_eq!(mount_data(3).unwrap().extra_fall, 10); // Mount.cs:872
        assert_eq!(mount_data(43).unwrap().extra_fall, 20); // :1863
        assert_eq!(mount_data(1).unwrap().fall_damage, 0.8); // :816
        assert_eq!(mount_data(14).unwrap().dash_speed, 0.0); // never set, :1648-1697
        assert_eq!(mount_data(9).unwrap().ability_charge_max, 40); // :1355
        assert_eq!(mount_data(43).unwrap().body_frame, 4); // :1877
                                                           // every row's buff id resolves and its offsets cover total_frames
        for &id in [0, 1, 3, 9, 10, 14, 40, 41, 42, 43, 47, 50].iter() {
            let row = mount_data(id).unwrap();
            assert!(row.buff > 0, "row {id} has no buff");
            assert_eq!(
                row.player_y_offsets.len() as i32,
                row.total_frames,
                "row {id}"
            );
        }
    }

    #[test]
    fn set_mount_dismount_and_swap_follow_the_c_guards() {
        // DW-1.3 — `SetMount` (:6269-6379) / `Dismount` (:6214-6267).
        let mut m = MountState::default();
        assert!(!m.is_active());
        assert_eq!(
            m.dismount(),
            None,
            "dismount while inactive is a no-op (:6216)"
        );
        // The wet gate: the Bee (5) cannot mount in water (`Mount.cs:6271`).
        assert_eq!(m.set_mount(5, true), None);
        // The Pigron (2) equips normally on dry land.
        assert_eq!(
            m.set_mount(2, false).map(|e| e.add_buff),
            Some(129)
        );
        m.dismount();
        let equip = m.set_mount(10, false).expect("unicorn equips");
        assert_eq!(
            equip,
            Equip {
                clear_buff: None,
                add_buff: 162,
                height_boost: 34,
                was_active: false,
                track_rider: false,
                size_override: None,
            }
        );
        assert!(m.is_active());
        // same type is a no-op (:6271) — the buff refresh must not re-add
        assert_eq!(m.set_mount(10, false), None);
        // type 5 while wet is guarded (:6271): the wet gate refuses Bee (5)
        // before any row state is touched
        assert_eq!(m.set_mount(5, true), None);
        // a swap clears the old buff (:6277)
        let swap = m.set_mount(40, false).expect("horse swap");
        assert_eq!(
            swap,
            Equip {
                clear_buff: Some(162),
                add_buff: 275,
                height_boost: 34,
                was_active: true,
                track_rider: false,
                size_override: None,
            }
        );
        assert_eq!(m.kind(), 40);
        // dismount returns the buff to clear
        assert_eq!(m.dismount(), Some(275));
        assert!(!m.is_active());
        assert_eq!(m.kind(), -1, "Reset sets _type = -1 (:683)");
        // the Reset quirk: fatigue/abilityCooldown/abilityDuration survive (:680-699)
        let mut m2 = MountState::default();
        m2.set_mount(9, false);
        m2.ability_cooldown = 7;
        m2.ability_duration = 3;
        m2.fatigue = 5.0;
        m2.dismount();
        assert_eq!((m2.ability_cooldown, m2.ability_duration), (7, 3));
        assert_eq!(m2.fatigue, 5.0);
    }

    #[test]
    fn jump_height_and_speed_scale_with_x_velocity_like_the_c() {
        // DW-1.4 — `JumpHeight`/`JumpSpeed` (`Mount.cs:2815-2863`).
        let mut m = MountState::default();
        m.set_mount(0, false); // Rudolph, type 0
        assert_eq!(m.jump_height(0.0), 17);
        assert_eq!(m.jump_height(4.0), 18, "(int)(4/4f) = 1");
        assert_eq!(m.jump_height(-8.0), 19, "Abs first, then the cast");
        assert_eq!(m.jump_speed(7.0), 5.31 + 1.0, "|v|/7f");
        m.dismount();
        m.set_mount(1, false); // Bunny, type 1
        assert_eq!(m.jump_height(4.0), 16, "(int)(4/2.5f) = 1");
        assert_eq!(m.jump_speed(14.0), 5.01 + 2.0);
        m.dismount();
        m.set_mount(10, false); // Unicorn — no scaling branch
        assert_eq!(m.jump_height(16.0), 10);
        assert_eq!(m.jump_speed(16.0), 8.01);
    }

    #[test]
    fn run_speed_queen_slime_air_boost_and_can_fly() {
        // `RunSpeed` (:453-488) type-50 branch + `CanFly` (:2865-2884).
        let mut m = MountState::default();
        m.set_mount(50, false);
        assert_eq!(m.run_speed(), 5.5);
        m.frame_state = 2; // in air
        assert_eq!(m.run_speed(), 7.5, "type 50 in-air +2 (:478-481)");
        m.frame_state = 0;
        assert!(m.can_fly(), "flightTimeMax 80 (:2203)");
        m.dismount();
        m.set_mount(1, false);
        assert!(!m.can_fly(), "flightTimeMax 0 (:2875-2878)");
        assert_eq!(m.run_speed(), 4.0);
    }

    #[test]
    fn the_sixteen_missing_rows_carry_the_exact_c_constants() {
        // S1-L-9 — the rows `Mount.Initialize` (`Mount.cs:701-2572`) never
        // ported: the table carried 50 of the 66 `MountID` ids. Every value
        // below is read off the decompiled source.

        // 4 Turtle (`Mount.cs:1116-1167`).
        let turtle = mount_data(4).unwrap();
        assert_eq!((turtle.buff, turtle.height_boost), (131, 26));
        assert_eq!(
            (turtle.run_speed, turtle.dash_speed, turtle.swim_speed),
            (2.0, 5.0, 10.0)
        );
        assert_eq!(
            (turtle.acceleration, turtle.jump_height, turtle.jump_speed),
            (0.08, 12, 3.7)
        );
        assert_eq!(
            (turtle.fall_damage, turtle.spawn_dust, turtle.total_frames),
            (1.0, 56, 12)
        );
        assert_eq!(turtle.back_sheet, "Mount_Turtle");
        assert_eq!(
            (
                turtle.x_offset,
                turtle.y_offset,
                turtle.body_frame,
                turtle.player_head_offset
            ),
            (1, 13, 3, 28)
        );

        // 17 GolfCartSomebodySaveMe (`Mount.cs:1698-1744`).
        let golf = mount_data(17).unwrap();
        assert_eq!((golf.buff, golf.height_boost), (212, 16));
        assert_eq!((golf.run_speed, golf.acceleration), (8.0, 0.25));
        assert_eq!((golf.jump_height, golf.jump_speed), (20, 8.01));
        assert_eq!(
            (golf.fall_damage, golf.spawn_dust, golf.total_frames),
            (0.2, 15, 4)
        );
        assert_eq!(
            (golf.back_sheet, golf.back_extra_sheet),
            ("Extra_97", "Extra_96")
        );
        assert_eq!(
            (
                golf.x_offset,
                golf.y_offset,
                golf.body_frame,
                golf.player_head_offset
            ),
            (2, 1, 3, 18)
        );

        // 37 Flamingo (`Mount.cs:1800-1846`).
        let flamingo = mount_data(37).unwrap();
        assert_eq!((flamingo.buff, flamingo.height_boost), (265, 12));
        assert_eq!((flamingo.run_speed, flamingo.acceleration), (6.0, 0.15));
        assert_eq!((flamingo.jump_height, flamingo.jump_speed), (14, 6.01));
        assert_eq!(
            (flamingo.fall_damage, flamingo.spawn_dust, flamingo.total_frames),
            (0.2, 282, 10)
        );
        assert_eq!(flamingo.back_sheet, "Extra_149");
        assert_eq!(
            (
                flamingo.x_offset,
                flamingo.y_offset,
                flamingo.body_frame,
                flamingo.player_head_offset
            ),
            (5, 1, 4, 20)
        );

        // 45 SpookyWood (`Mount.cs:1944-1990`).
        let spooky = mount_data(45).unwrap();
        assert_eq!((spooky.buff, spooky.height_boost), (280, 25));
        assert_eq!(
            (spooky.run_speed, spooky.dash_speed, spooky.acceleration),
            (12.0, 16.0, 0.5)
        );
        assert_eq!((spooky.jump_height, spooky.jump_speed), (14, 7.0));
        assert_eq!(
            (spooky.fall_damage, spooky.spawn_dust, spooky.total_frames),
            (0.1, 6, 8)
        );
        assert!(spooky.emits_light, ":1956");
        assert_eq!(spooky.light_color, (0.6, 0.4, 0.35), ":1957");
        assert_eq!(
            (spooky.back_sheet, spooky.back_glow_sheet),
            // S1-L-8b: `GlowMask[283]` loads as `Glow_283`
            // (`AssetInitializer.cs:657-660`), not `GlowMask_283`.
            ("Extra_167", "Glow_283")
        );

        // 46 Santank (`Mount.cs:1991-2044`).
        let santank = mount_data(46).unwrap();
        assert_eq!(santank.buff, 281);
        assert_eq!(santank.height_boost, 0);
        assert_eq!(
            (
                santank.ability_charge_max,
                santank.ability_cooldown,
                santank.ability_duration
            ),
            (40, 40, 0)
        );
        assert_eq!(
            (santank.run_speed, santank.dash_speed, santank.acceleration),
            (8.0, 8.0, 0.4)
        );
        assert_eq!((santank.jump_height, santank.jump_speed), (8, 9.01));
        assert_eq!((santank.spawn_dust, santank.total_frames), (15, 27));
        assert_eq!(
            (santank.front_sheet, santank.front_extra_sheet),
            ("Extra_168", "Extra_168")
        );

        // 52 Wolf (`Mount.cs:2250-2313`).
        let wolf = mount_data(52).unwrap();
        assert_eq!(wolf.buff, 342);
        assert_eq!(
            (
                wolf.run_speed,
                wolf.acceleration,
                wolf.jump_height,
                wolf.jump_speed
            ),
            (9.5, 0.18, 18, 9.01)
        );
        assert_eq!(
            (wolf.fall_damage, wolf.spawn_dust, wolf.total_frames),
            (0.1, 31, 15)
        );
        assert_eq!(
            (wolf.front_sheet, wolf.front_extra_sheet),
            ("Extra_253", "Extra_254")
        );
        assert_eq!((wolf.x_offset, wolf.y_offset, wolf.body_frame), (4, -1, 3));

        // 54 Velociraptor (`Mount.cs:2314-2365`).
        let raptor = mount_data(54).unwrap();
        assert_eq!(raptor.buff, 370);
        assert_eq!(
            (raptor.run_speed, raptor.dash_speed, raptor.acceleration),
            (4.5, 7.5, 0.15)
        );
        assert_eq!((raptor.jump_height, raptor.jump_speed), (15, 6.01));
        assert_eq!(
            (raptor.fall_damage, raptor.spawn_dust, raptor.total_frames),
            (0.1, 31, 21)
        );
        assert_eq!(
            (raptor.front_sheet, raptor.front_extra_sheet),
            ("Extra_271", "Extra_272")
        );
        assert_eq!((raptor.x_offset, raptor.y_offset, raptor.body_frame), (4, -4, 0));
        assert_eq!(
            (raptor.flying.start, raptor.flying.count, raptor.flying.delay),
            (16, 5, 6)
        );

        // 55 Rat (`Mount.cs:2366-2420`).
        let rat = mount_data(55).unwrap();
        assert_eq!(rat.buff, 374);
        assert!(rat.dismounts_on_item_use, ":2376");
        assert_eq!(
            (rat.run_speed, rat.dash_speed, rat.acceleration),
            (4.5, 7.5, 0.15)
        );
        assert_eq!((rat.jump_height, rat.jump_speed), (15, 6.01));
        assert_eq!(
            (rat.fall_damage, rat.spawn_dust, rat.total_frames),
            (0.1, 31, 16)
        );
        assert_eq!(rat.front_sheet, "Extra_273");
        assert_eq!(
            (
                rat.x_offset,
                rat.y_offset,
                rat.body_frame,
                rat.player_head_offset
            ),
            (0, -2, 3, -30)
        );
        assert_eq!(
            (rat.dashing.start, rat.dashing.count, rat.dashing.delay),
            (11, 5, 16)
        );

        // 57-60 the roller skates (`Mount.SetAsRollerSkate`, `Mount.cs:2574-2610`).
        for (id, buff) in [(57, 378), (58, 379), (59, 380), (60, 381)] {
            let skate = mount_data(id).unwrap();
            assert_eq!(skate.buff, buff, "row {id}");
            assert_eq!(skate.spawn_dust, 31, "row {id}");
            assert!(skate.can_ride_minecart_tracks, "row {id}");
            assert!(skate.can_use_wings, "row {id}");
            assert!(skate.movement_stats_are_additive, "row {id}");
            assert_eq!(
                (skate.run_speed, skate.dash_speed, skate.acceleration),
                (1.0, 1.0, 0.1),
                "row {id}"
            );
            assert_eq!((skate.jump_height, skate.jump_speed), (2, 1.0), "row {id}");
            assert_eq!(skate.fall_damage, 1.0, "row {id}");
            assert_eq!(skate.total_frames, 1, "row {id}");
            assert_eq!(skate.body_frame, 3, "row {id}");
        }

        // 62-65 the Chillemt family (`Mount.SetAsChillet`, `Mount.cs:2675-2750`).
        for (id, buff, sheet) in [
            (62, 387, "Extra_301"),
            (63, 388, "Extra_302"),
            (64, 391, "Extra_301"),
            (65, 392, "Extra_302"),
        ] {
            let chillet = mount_data(id).unwrap();
            assert_eq!(chillet.buff, buff, "row {id}");
            assert_eq!(chillet.spawn_dust, 15, "row {id}");
            assert_eq!(chillet.height_boost, 4, "row {id}");
            assert_eq!(chillet.fall_damage, 0.5, "row {id}");
            assert_eq!(chillet.run_speed, 3.0, "row {id}");
            assert_eq!(chillet.acceleration, 0.32, "row {id}");
            assert_eq!(chillet.walking_grace_time_max, 10, "row {id}");
            assert_eq!(chillet.total_frames, 13, "row {id}");
            assert_eq!(chillet.back_sheet, sheet, "row {id}");
            assert_eq!(
                (
                    chillet.x_offset,
                    chillet.y_offset,
                    chillet.player_head_offset
                ),
                (7, -10, 10),
                "row {id}"
            );
            assert_eq!(
                (
                    chillet.dashing.start,
                    chillet.dashing.count,
                    chillet.dashing.delay
                ),
                (5, 7, 130),
                "row {id}"
            );
            assert!(chillet.idle.loops, "row {id}: :2737");
        }
        // The hard-mode pair (64/65) rides the faster numbers (:2682-2689).
        assert_eq!(
            (
                mount_data(64).unwrap().dash_speed,
                mount_data(64).unwrap().jump_height
            ),
            (9.0, 11)
        );
        assert_eq!(mount_data(64).unwrap().jump_speed, 8.1);
        assert_eq!(
            (
                mount_data(62).unwrap().dash_speed,
                mount_data(62).unwrap().jump_height
            ),
            (6.5, 6)
        );
        assert_eq!(mount_data(62).unwrap().jump_speed, 8.01);

        // Every row's offsets cover its frame count.
        for id in [4, 17, 37, 45, 46, 52, 54, 55, 57, 58, 59, 60, 62, 63, 64, 65] {
            let row = mount_data(id).unwrap();
            assert!(row.buff > 0, "row {id} has no buff");
            assert_eq!(
                row.player_y_offsets.len() as i32,
                row.total_frames,
                "row {id}"
            );
        }
    }

    #[test]
    fn the_new_mount_items_map_to_their_rows() {
        // S1-L-9 — `Item.SetDefaults`' `Item.mountType` assignments.
        assert_eq!(mount_type_of_item(2491), Some(4)); // :20347
        assert_eq!(mount_type_of_item(4264), Some(17)); // :31045
        assert_eq!(mount_type_of_item(4716), Some(37)); // :32800
        assert_eq!(mount_type_of_item(4793), Some(45)); // :33331 (44 + type - 4792)
        assert_eq!(mount_type_of_item(4794), Some(46)); // :33331
        assert_eq!(mount_type_of_item(5130), Some(52)); // :35148
        assert_eq!(mount_type_of_item(5510), Some(54)); // :36690
        // S1-P-i41: only 5525 is the rat saddle (`:36807-36808`); 5524 is
        // the Chlorophyte Visor (`:36802-36806`).
        assert_eq!(mount_type_of_item(5524), None);
        assert_eq!(mount_type_of_item(5525), Some(55)); // :36808
        // 5599 is the Retro Monolith (`:37247-37250`); 5600 the skates.
        assert_eq!(mount_type_of_item(5599), None);
        assert_eq!(mount_type_of_item(5600), Some(57)); // :37252
        // 5638/5639 are the Torch God music boxes (`:37421-37426`); only
        // 5640 is the green-skate saddle.
        assert_eq!(mount_type_of_item(5638), None);
        assert_eq!(mount_type_of_item(5639), None);
        assert_eq!(mount_type_of_item(5640), Some(58)); // :37428
        assert_eq!(mount_type_of_item(5641), Some(59)); // :37439
        assert_eq!(mount_type_of_item(5642), Some(60)); // :37450
        assert_eq!(mount_type_of_item(5665), Some(62)); // :37605
        assert_eq!(mount_type_of_item(5666), Some(63)); // :37615
        assert_eq!(mount_type_of_item(6150), Some(64)); // :39650
        assert_eq!(mount_type_of_item(6151), Some(65)); // :39661
    }

    #[test]
    fn the_rat_uses_its_own_idle_band_and_frame_table() {
        // S1-L-9 — `Mount.UpdateFrame` (`Mount.cs:4224-4235`) with
        // `Mount.idleFrames_Rat` (`:385-389`).
        let mut m = MountState::default();
        m.set_mount(55, false);
        m.update_frame(FRAME_STANDING, 0.0, 0.0, false, false, false, 0, 0, false);
        assert!(
            m.idle_time_next >= 120 && m.idle_time_next < 420,
            "the rat's idle band (:4204-4207): {}",
            m.idle_time_next
        );
        while m.idle_time < m.idle_time_next {
            m.update_frame(FRAME_STANDING, 0.0, 0.0, false, false, false, 0, 0, false);
        }
        assert_eq!(m.frame, 0, "the table's first entry (:4235)");
        // 64 ticks later the table index leaves the range and the C# resets
        // to the standing frame (`:4228-4232`).
        for _ in 0..64 {
            m.update_frame(FRAME_STANDING, 0.0, 0.0, false, false, false, 0, 0, false);
        }
        assert_eq!(m.idle_time, 0, "the out-of-range pick resets the timer");
        assert_eq!(m.frame, m.data().unwrap().standing.start);
    }

    #[test]
    fn the_super_cart_statics_are_the_c_values() {
        // S1-L-9 — `Mount.SuperCart*` (`Mount.cs:373-381`), read by the
        // speed getters when `_shouldSuperCart` is set (:482-509, :2834-2861).
        let mut m = MountState::default();
        m.set_mount(6, false); // a cart row
        assert_eq!(m.run_speed(), 13.0, "the vanilla cart speed");
        m.set_should_super_cart(true);
        assert_eq!(m.run_speed(), 20.0);
        assert_eq!(m.dash_speed(), 20.0);
        assert_eq!(m.acceleration(), 0.1);
        assert_eq!(m.jump_height(0.0), 15);
        assert_eq!(m.jump_speed(0.0), 5.15);
        m.set_should_super_cart(false);
        assert_eq!(m.run_speed(), 13.0);
    }

    #[test]
    fn player_offset_follows_the_frame_table() {
        // `PlayerOffset` (:411-425) / `PlayerOffsetHitbox` (:427-437).
        let mut m = MountState::default();
        assert_eq!(m.player_offset(), 0, "inactive");
        m.set_mount(10, false);
        m.frame = 15;
        assert_eq!(m.player_offset(), 32);
        m.frame = 16; // >= totalFrames
        assert_eq!(m.player_offset(), 0);
        m.frame = 3;
        assert_eq!(m.player_offset(), 30);
        assert_eq!(m.player_offset_hitbox(), -30 + 34);
    }

    // -- S1-L-8b: the field-level fidelity pass over the 66-row table --------
    // WRITTEN, NOT RUN (code-only mode): every pin below is read off
    // `Mount.Initialize` / the `SetAs*` helpers in `Mount.cs`.

    #[test]
    fn s1_l_8b_the_light_color_default_is_white() {
        // `MountData.lightColor = Vector3.One` (`Mount.cs:259`) — the BASE
        // default, not zero. Only the three `emitsLight` rows override it.
        assert_eq!(BASE.light_color, (1.0, 1.0, 1.0));
        assert!(!BASE.emits_light, "`Mount.cs:261` defaults false");
        // The Drill (`:1294-1295`).
        let drill = mount_data(8).unwrap();
        assert!(drill.emits_light, ":1294");
        assert_eq!(drill.light_color, (0.3, 0.3, 0.4), ":1295");
        // The Spooky Wood (`:1956-1957`).
        let spooky = mount_data(45).unwrap();
        assert!(spooky.emits_light, ":1956");
        assert_eq!(spooky.light_color, (0.6, 0.4, 0.35), ":1957");
        // The Lava Shark (`:2164-2165`).
        let shark = mount_data(49).unwrap();
        assert!(shark.emits_light, ":2164");
        assert_eq!(shark.light_color, (0.3, 0.15, 0.1), ":2165");
        // Every other row keeps the white default and emits nothing.
        for row in MOUNTS {
            if !matches!(row.id, 8 | 45 | 49) {
                assert!(!row.emits_light, "row {} emits no light", row.id);
                assert_eq!(row.light_color, (1.0, 1.0, 1.0), "row {}", row.id);
            }
        }
    }

    #[test]
    fn s1_l_8b_the_drill_row_carries_its_idle_start_and_glow_slots() {
        // 8 Drill (`Mount.cs:1278-1346`).
        let d = mount_data(8).unwrap();
        // `idleFrameStart = 8` (`:1321`) with count 0 / delay 12 (`:1319-1320`).
        assert_eq!((d.idle.start, d.idle.count, d.idle.delay), (8, 0, 12));
        // The six texture slots (`:1327-1334`), named by their content files
        // (`AssetInitializer.cs:751-756`).
        assert_eq!(d.back_sheet, "Mount_DrillRing", "DrillMount[0], :1327");
        assert_eq!(d.back_glow_sheet, "Mount_Glow_DrillRing", "DrillMount[3], :1328");
        assert_eq!(d.front_sheet, "Mount_DrillSeat", "DrillMount[1], :1331");
        assert_eq!(d.front_glow_sheet, "Mount_Glow_DrillSeat", "DrillMount[4], :1332");
        assert_eq!(d.front_extra_sheet, "Mount_DrillDiode", "DrillMount[2], :1333");
        assert_eq!(
            d.front_extra_glow_sheet, "Mount_Glow_DrillDiode",
            "DrillMount[5], :1334"
        );
        // `backTextureExtraGlow` stays Empty (`:1330`).
        assert_eq!(d.back_extra_glow_sheet, "");
    }

    #[test]
    fn s1_l_8b_the_glow_and_extra_slots_match_the_c_assignments() {
        // 5 Bee: `backTextureExtra = BeeMount[1]` (`Mount.cs:1217`).
        let bee = mount_data(5).unwrap();
        assert_eq!(bee.back_sheet, "Mount_Bee", ":1216");
        assert_eq!(bee.back_extra_sheet, "Mount_BeeWings", ":1217");
        // 12 CuteFishron: `backTextureGlow = CuteFishronMount[1]` (`:1590`).
        let fishron = mount_data(12).unwrap();
        assert_eq!(fishron.back_sheet, "Mount_CuteFishron1", ":1589");
        assert_eq!(fishron.back_glow_sheet, "Mount_CuteFishron2", ":1590");
        // 7 UFO: the glow is `frontTextureExtra = UfoMount[1]` (`:1274`) —
        // the C# puts it in the EXTRA slot, not a glow slot.
        let ufo = mount_data(7).unwrap();
        assert_eq!(ufo.front_sheet, "Mount_UFO", ":1273");
        assert_eq!(ufo.front_extra_sheet, "Mount_UFOGlow", ":1274");
        assert_eq!(ufo.front_glow_sheet, "", "the UFO has no frontTextureGlow");
        // 9 Scutlix: `frontTextureExtra = ScutlixMount[2]` (`:1399`).
        let scutlix = mount_data(9).unwrap();
        assert_eq!(scutlix.front_extra_sheet, "Mount_ScutlixEyeGlow", ":1399");
        // 11 mech cart: `frontTextureGlow = MinecartMechMount[1]` (`:1536`).
        let mech = mount_data(11).unwrap();
        assert_eq!(mech.front_sheet, "Mount_MinecartMech", ":1535");
        assert_eq!(mech.front_glow_sheet, "Mount_MinecartMechGlow", ":1536");
        assert_eq!(mech.front_extra_sheet, "", ":1537 Empty");
        // 24 shroom cart: `frontTextureGlow = Extra[116]` (`:990`).
        let shroom = mount_data(24).unwrap();
        assert_eq!(shroom.front_sheet, "Extra_115", ":989");
        assert_eq!(shroom.front_glow_sheet, "Extra_116", ":990");
        assert_eq!(shroom.front_extra_sheet, "", "SetAsMinecart :2800 Empty");
        // 38 coffin cart: `backTexture = frontTexture` (`:1035`).
        let coffin = mount_data(38).unwrap();
        assert_eq!(coffin.front_sheet, "Extra_150", ":1032");
        assert_eq!(coffin.back_sheet, "Extra_150", ":1035");
        // 45 SpookyWood / 47 WoF goat / 49 LavaShark: the GlowMask strips load
        // as `Glow_{id}` (`AssetInitializer.cs:657-660`).
        assert_eq!(mount_data(45).unwrap().back_glow_sheet, "Glow_283", ":1985");
        assert_eq!(mount_data(47).unwrap().back_glow_sheet, "Glow_284", ":2100");
        assert_eq!(mount_data(49).unwrap().back_glow_sheet, "Glow_285", ":2192");
        // 56 Bat: `frontTextureGlow = GlowMask[370]` (`:2479`); 61 Pixie's
        // stays Empty (`:2543`).
        assert_eq!(mount_data(56).unwrap().front_glow_sheet, "Glow_370", ":2479");
        assert_eq!(mount_data(61).unwrap().front_glow_sheet, "", ":2543");
        assert_eq!(mount_data(61).unwrap().front_extra_sheet, "Extra_291", ":2544");
    }

    #[test]
    fn s1_l_8b_the_swim_bands_copy_their_source_bands() {
        // The rows whose `swimFrame*` reads another band in Initialize.
        // 1 Bunny = inAir (`Mount.cs:853-855`).
        let bunny = mount_data(1).unwrap();
        assert_eq!(bunny.swim, bunny.in_air, ":853-855");
        assert_eq!((bunny.swim.start, bunny.swim.count, bunny.swim.delay), (5, 1, 12));
        // 10 Unicorn = inAir (`:1476-1478`).
        let unicorn = mount_data(10).unwrap();
        assert_eq!(unicorn.swim, unicorn.in_air, ":1476-1478");
        assert_eq!((unicorn.swim.start, unicorn.swim.count), (15, 1));
        // 14 Basilisk = inAir (`:1686-1688`).
        let basilisk = mount_data(14).unwrap();
        assert_eq!(basilisk.swim, basilisk.in_air, ":1686-1688");
        // 40-42 horses = inAir (`SetAsHorse` `:2661-2663`).
        for id in [40, 41, 42] {
            let horse = mount_data(id).unwrap();
            assert_eq!(horse.swim, horse.in_air, "row {id}, :2661-2663");
            assert_eq!((horse.swim.start, horse.swim.count), (15, 1));
        }
        // 47 WoF goat = inAir (`:2094-2096`).
        let goat = mount_data(47).unwrap();
        assert_eq!(goat.swim, goat.in_air, ":2094-2096");
        // 37 Flamingo = running count/start with its OWN 10-tick delay
        // (`:1835-1837`).
        let flamingo = mount_data(37).unwrap();
        assert_eq!(
            (flamingo.swim.start, flamingo.swim.count, flamingo.swim.delay),
            (2, 7, 10),
            ":1835-1837"
        );
        // 45 SpookyWood = running count/start, delay 20 (`:1979-1981`).
        let spooky = mount_data(45).unwrap();
        assert_eq!((spooky.swim.start, spooky.swim.count, spooky.swim.delay), (2, 6, 20));
        // 46 Santank = running (`:2032-2034`).
        let santank = mount_data(46).unwrap();
        assert_eq!(santank.swim, santank.running, ":2032-2034");
        // 52 Wolf / 54 Velociraptor / 55 Rat = inAir (`:2302-2304`,
        // `:2354-2356`, `:2409-2411`).
        for id in [52, 54, 55] {
            let row = mount_data(id).unwrap();
            assert_eq!(row.swim, row.in_air, "row {id}");
        }
        // 62-65 Chillemts = inAir (`SetAsChillet` `:2738-2740`).
        for id in [62, 63, 64, 65] {
            let row = mount_data(id).unwrap();
            assert_eq!(row.swim, row.in_air, "row {id}, :2738-2740");
        }
    }

    #[test]
    fn s1_l_8b_the_bat_and_pixie_carry_their_fatigue_max() {
        // `fatigueMax = 320` (`Mount.cs:2431` Bat, `:2495` Pixie) — the port
        // rows left it at the 0 default.
        assert_eq!(mount_data(56).unwrap().fatigue_max, 320, ":2431");
        assert_eq!(mount_data(61).unwrap().fatigue_max, 320, ":2495");
    }

    #[test]
    fn s1_l_8b_the_cart_sheet_names_are_the_content_files() {
        // `AssetInitializer.cs:729-759` — the port's old `MinecartMechMount*`/
        // `MinecartWoodMount`/`Mount_FishMinecart`/`Mount_DesertMinecart`
        // spellings matched no `.xnb` in `assets/Content/Images`.
        assert_eq!(mount_data(6).unwrap().front_sheet, "Mount_Minecart", ":964");
        assert_eq!(mount_data(11).unwrap().front_sheet, "Mount_MinecartMech", ":1535");
        assert_eq!(mount_data(13).unwrap().front_sheet, "Mount_MinecartWood", ":1643");
        assert_eq!(mount_data(15).unwrap().front_sheet, "Mount_MinecartDesert", ":971");
        assert_eq!(mount_data(16).unwrap().front_sheet, "Mount_MinecartMineCarp", ":1095");
    }

    #[test]
    fn s1_l_8b_every_named_mount_sheet_is_packed() {
        // The rows name content files; the atlas packing list must carry each
        // one or the draw silently falls through (`sky_tex` → None). The glow
        // slots are data-only today but their sheets are packed for the draw
        // pass that lands with M2-MOUNT.
        use crate::assets::STATIC_SHEET_NAMES;
        let packed = |name: &str| STATIC_SHEET_NAMES.contains(&name);
        for row in MOUNTS {
            for name in [
                row.back_sheet,
                row.back_extra_sheet,
                row.back_glow_sheet,
                row.back_extra_glow_sheet,
                row.front_sheet,
                row.front_glow_sheet,
                row.front_extra_sheet,
                row.front_extra_glow_sheet,
            ] {
                if !name.is_empty() {
                    assert!(packed(name), "row {} names {name}, never packed", row.id);
                }
            }
        }
        // The non-row overlay sheets of `Mount.Draw`'s switch: Pirate
        // Minecart 35's 8-frame `Extra[142]` (`Mount.cs:5964`), Coffin 38's
        // `Extra[151]` (`:5984`), Slime 50's `Extra[205]`/`[206]`/`[207]`
        // (`:6010`, `:6020`, `:5917`) and the Witch Broom 23 trinket
        // `Extra[114]` (`:6069`).
        for name in [
            "Extra_142",
            "Extra_151",
            "Extra_205",
            "Extra_206",
            "Extra_207",
            "Extra_114",
        ] {
            assert!(packed(name), "draw overlay {name} is never packed");
        }
    }

    /// `Mount.cs:5935-5963` — the Pirate Minecart's (35) `ExtraFrameMountData`
    /// overlay run by `update_extra_frame`: slow ticks advance +1/tick and
    /// clamp at frame 5; fast ticks add `min(2, |vx * 0.4|)` and skip frames
    /// 3-4 (so 2 wraps to 0). `SetMount` (`:6365-6368`) news it at frame 0.
    #[test]
    fn s1_l_8b_pirate_minecart_extra_frame_advances_and_wraps() {
        let mut m = MountState::default();
        assert!(m.set_mount(35, false).is_some());
        assert_eq!((m.extra_frame, m.extra_frame_counter), (0, 0.0));
        // vx == 0: +1 counter per tick; the 7th tick crosses 6 → frame 1.
        for _ in 0..6 {
            m.update_extra_frame(0.0);
        }
        assert_eq!((m.extra_frame, m.extra_frame_counter), (0, 6.0));
        m.update_extra_frame(0.0);
        assert_eq!((m.extra_frame, m.extra_frame_counter), (1, 1.0));
        // Slow ticks clamp at frame 5.
        for _ in 0..60 {
            m.update_extra_frame(0.0);
        }
        assert_eq!((m.extra_frame, m.extra_frame_counter), (5, 1.0));
        // vx = 10: +min(2, 4) = 2 per tick; tick 4 crosses 6 → frame 1, then
        // every 3 ticks steps 1 → 2 → 0 (frames 3-4 skipped).
        let mut fast = MountState::default();
        assert!(fast.set_mount(35, false).is_some());
        for _ in 0..4 {
            fast.update_extra_frame(10.0);
        }
        assert_eq!((fast.extra_frame, fast.extra_frame_counter), (1, 2.0));
        for expected in [2, 0] {
            for _ in 0..3 {
                fast.update_extra_frame(10.0);
            }
            assert_eq!((fast.extra_frame, fast.extra_frame_counter), (expected, 2.0));
        }
    }

}

#[cfg(test)]
mod w4_e4_mount_extras_tests {
    //! W4-e4 — the mount per-type extras' state-machine witnesses. WRITTEN
    //! NOT RUN (code-only mode). Each pins one `Mount.UpdateFrame` extra's
    //! gate/latch/ramp contract (`Mount.cs:3873-4172`): the unicorn frameExtra
    //! ramp + ring gate, the wolf/witch rising-edge latch, the basilisk charge
    //! ramp + trail count, and the WoF goat's tile-gated flame request. The
    //! emitter bodies' draw counts ride `mount_dust.rs`'s own witnesses.
    use super::*;
    use crate::mount_dust::{MountDustRequest, MountFrameSnap};

    fn ctx() -> MountFrameContext {
        let position = Vec2::new(890.0, 880.0);
        let (width, height) = (20.0, 42.0);
        MountFrameContext {
            // `Entity.Center` = position + (width / 2, height / 2) (`Entity.cs:50`).
            centre: Vec2::new(position.x + width / 2.0, position.y + height / 2.0),
            position,
            bottom: Vec2::new(position.x + width / 2.0, position.y + height),
            bottom_left: Vec2::new(position.x, position.y + height),
            width,
            height,
            direction: 1,
            // Not read by `frame_extras` (it takes `vx` per call); only
            // `update_frame_extras` reads `ctx.pvx`, and these witnesses never
            // call it.
            pvx: 0.0,
            pvy: 0.0,
            c_mount: 0,
        }
    }

    fn snap(c: &MountFrameContext) -> MountFrameSnap {
        MountFrameSnap {
            pos_x: c.position.x,
            pos_y: c.position.y,
            center_x: c.centre.x,
            center_y: c.centre.y,
            width: c.width,
            height: c.height,
            facing: c.direction,
            basilisk_charge: 0.0,
        }
    }

    /// `Mount.cs:3879-3922` — the unicorn's dash ring fires only while
    /// frameExtra < 6 (the pre-increment gate); the ramp increments per
    /// dash tick and resets below the speed gate. The ring request carries
    /// the POST-increment frameExtra. (`frame_extras` owns the extras; the
    /// emitter bodies drain through `mount_dust`.)
    #[test]
    fn w4_e4_the_unicorn_ring_gates_on_frame_extra_under_six() {
        let mut m = MountState::default();
        assert!(m.set_mount(10, false).is_some());
        let c = ctx();
        let s = snap(&c);
        // The unicorn's dash gate: |vx| > 12 − 4/2 = 10. vx = 11 passes.
        let mut rings = 0;
        for _ in 0..8 {
            let mut out = Vec::new();
            m.frame_extras(FRAME_RUNNING, 11.0, 0.0, &s, &mut out);
            rings += out
                .iter()
                .filter(|r| matches!(r, MountDustRequest::UnicornGoatRing { .. }))
                .count();
        }
        // frameExtra ramps 1..6 then the gate (pre-increment < 6) closes:
        // rings fire on the first 6 ticks (frameExtra 0..5 pre-increment).
        assert_eq!(rings, 6, "the ring fires while frameExtra < 6");
        // Below the gate the ramp resets.
        let mut out = Vec::new();
        m.frame_extras(FRAME_RUNNING, 5.0, 0.0, &s, &mut out);
        assert_eq!(m.frame_extra, 0, "the sub-gate tick resets frameExtra");
    }

    /// F177 c0788 — `Mount.UpdateFrame` stores `_frameState = state`
    /// (`Mount.cs:3619`) before the extras switch; case 44's `RunSpeed`
    /// reads (`Mount.cs:3951`, `:3988`) therefore see the INCOMING state
    /// (`_type == 44 && _frameState == 2` → `runSpeed + 4`, `Mount.cs:469-472`).
    /// `frame_extras` runs before `update_frame_with_state`, so the branch
    /// must evaluate RunSpeed against its `state` argument, not the stale
    /// `self.frame_state`.
    #[test]
    fn c0788_pirate_ship_extras_read_run_speed_at_the_incoming_frame_state() {
        let mut m = MountState::default();
        assert!(m.set_mount(44, false).is_some());
        let c = ctx();
        let s = snap(&c);
        // Type 44: runSpeed 3, dashSpeed 6 (`Mount.cs:1914-1915`). In the
        // incoming in-air state (2) RunSpeed = 3 + 4 = 7, so the ring gate
        // is |vx| > 6 - 7/4 = 4.25: vx 5.0 passes. With the stale standing
        // frame state (0) RunSpeed is 3 and the gate is 5.25 — 5.0 fails.
        let mut out = Vec::new();
        m.frame_extras(FRAME_IN_AIR, 5.0, 0.0, &s, &mut out);
        let ring = out.iter().find_map(|r| match r {
            MountDustRequest::DashRing20 { run_speed, .. } => Some(*run_speed),
            _ => None,
        });
        assert_eq!(ring, Some(7.0), "RunSpeed at the incoming in-air state is 3 + 4");
        let puff = out.iter().find_map(|r| match r {
            MountDustRequest::PirateRunPuff { run_speed, .. } => Some(*run_speed),
            _ => None,
        });
        assert_eq!(puff, Some(7.0), "the run puff reads the same RunSpeed");
        // frame_extras must not consume the head's `_frameState = state`.
        assert_eq!(m.frame_state(), 0, "frame_state stays for update_frame_with_state");
        // With the incoming running state (1) the base 3.0 applies: 5.0 is
        // below the 6 - 3/4 = 5.25 gate, so no ring fires.
        let mut out = Vec::new();
        m.frame_extras(FRAME_RUNNING, 5.0, 0.0, &s, &mut out);
        assert!(
            !out.iter().any(|r| matches!(r, MountDustRequest::DashRing20 { .. })),
            "standing RunSpeed 3 keeps the gate closed"
        );
        let puff = out.iter().find_map(|r| match r {
            MountDustRequest::PirateRunPuff { run_speed, .. } => Some(*run_speed),
            _ => None,
        });
        assert_eq!(puff, Some(3.0), "the standing state reads the base RunSpeed");
    }

    /// `Mount.cs:3948-3987` — the Pirate Ship's (44) dash ring is a RISING-EDGE
    /// latch: it fires once when the speed gate flips true, holds while true,
    /// and re-arms only after a drop. The ground puff queues every tick.
    #[test]
    fn w4_e4_the_pirate_ship_ring_is_a_rising_edge_latch() {
        let mut m = MountState::default();
        assert!(m.set_mount(44, false).is_some());
        let c = ctx();
        let s = snap(&c);
        // The Pirate Ship's gate: |vx| > dash - run/4. Drive above it.
        let dash = m.dash_speed();
        let run = m.run_speed();
        let fast = dash - run / 4.0 + 1.0;
        let slow = dash - run / 4.0 - 1.0;
        let tick = |m: &mut MountState, vx: f32| {
            let mut out = Vec::new();
            m.frame_extras(FRAME_RUNNING, vx, 0.0, &s, &mut out);
            out.into_iter()
                .filter(|r| matches!(r, MountDustRequest::DashRing20 { .. }))
                .count()
        };
        assert_eq!(tick(&mut m, fast), 1, "the rising edge fires once");
        assert_eq!(tick(&mut m, fast), 0, "the held gate does not re-fire");
        let _ = tick(&mut m, slow);
        assert_eq!(tick(&mut m, fast), 1, "the drop + re-rise re-arms");
    }

    /// `Mount.cs:4111-4171` — the basilisk charge ramps +1/180 per dash tick
    /// (clamped 0..1), zeroes below the gate; the request carries the
    /// POST-fold charge and the trail count rides the emitter. The fold is
    /// player-side (`basilisk_charge_update`, `Player.basiliskCharge`).
    #[test]
    fn w4_e4_the_basilisk_charge_ramps_and_gates_the_trail() {
        let mut m = MountState::default();
        assert!(m.set_mount(14, false).is_some());
        let c = ctx();
        let run = m.run_speed();
        let fast = run / 2.0 + 1.0;
        // `:4117-4124` — 180 gated ticks ramp the charge to 1.0 (clamped).
        let mut charge = 0.0;
        for _ in 0..180 {
            charge = crate::mount_dust::basilisk_charge_update(charge, fast, run);
        }
        assert!((charge - 1.0).abs() < 1e-4, "the charge clamps at 1: {charge}");
        // `:4113` — below the gate the fold zeroes.
        assert_eq!(
            crate::mount_dust::basilisk_charge_update(charge, 0.0, run),
            0.0,
            "the sub-gate tick zeroes the charge"
        );
        // The request carries the post-fold charge (the emitter counts
        // `(int)(3*charge)` = 3 at 1.0 and breaks on sign mismatch).
        let s = MountFrameSnap { basilisk_charge: charge, ..snap(&c) };
        let mut out = Vec::new();
        m.frame_extras(FRAME_RUNNING, fast, 0.0, &s, &mut out);
        let trail = out.into_iter().find_map(|r| match r {
            MountDustRequest::Basilisk { charge, .. } => Some(charge),
            _ => None,
        });
        assert_eq!(trail, Some(1.0), "the request reads the full charge");
    }

    /// `Mount.cs:3933-3945` — the WoF goat's flames queue only while
    /// (type 47) & flag7 && vy == 0; the request carries the tile probe
    /// coords + the tile-derived position.
    #[test]
    fn w4_e4_the_wof_goat_flames_queue_on_the_dash_gate() {
        let mut m = MountState::default();
        assert!(m.set_mount(47, false).is_some());
        let c = ctx();
        let s = snap(&c);
        let dash = m.dash_speed();
        let run = m.run_speed();
        let fast = dash - run / 2.0 + 1.0;
        // vy == 0 + the dash gate -> one flame request.
        let mut out = Vec::new();
        m.frame_extras(FRAME_RUNNING, fast, 0.0, &s, &mut out);
        let flames: Vec<_> = out
            .into_iter()
            .filter_map(|r| match r {
                MountDustRequest::WofGoatFlames { tx, ty, position } => Some((tx, ty, position)),
                _ => None,
            })
            .collect();
        assert_eq!(flames.len(), 1, "the gated dash queues one flame probe");
        let (tx, ty, pos) = flames[0];
        assert_eq!(tx, c.centre.x as i32 / 16);
        assert_eq!(ty, (c.position.y + c.height - 1.0) as i32 / 16 + 1);
        assert_eq!(pos, Vec2::new(tx as f32 * 16.0 + 8.0, (ty - 1) as f32 * 16.0 + 16.0));
        // Airborne (vy != 0) skips the flames.
        let mut out = Vec::new();
        m.frame_extras(FRAME_RUNNING, fast, 1.0, &s, &mut out);
        let airborne = out
            .iter()
            .any(|r| matches!(r, MountDustRequest::WofGoatFlames { .. }));
        assert!(!airborne, "the airborne tick skips the flames");
    }
}
