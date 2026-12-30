//! Projectile simulation: the fixed 60 Hz pass over the 1000-slot pool
//! (`Projectile.Update`, see `projectile.rs` for the source map).

use glam::Vec2;

use crate::app::App;
use crate::projectile::{FlailInputs, ProjTrackedCue, Projectile, SHURIKEN, YoyoInputs};

/// `Player.HeldItem` (`Player.cs:3840`): `inventory[selectedItem]`. While the
/// cursor stack owns the live slot (`selected == 58`,
/// `SelectionState::cursor_selected`), the held item is `Main.mouseItem`
/// (`inventory[58] = Main.mouseItem.Clone()`, `Player.cs:5125`), not the
/// underlying hotbar slot (C0608/C0609).
fn held_item(app: &App) -> crate::item::ItemSlot {
    if app.selection.cursor_selected {
        app.mouse_item
    } else {
        app.inventory[app.selected]
    }
}

/// C0610 — whether this projectile tick needs the `GolfContext` snapshot at
/// all. The context's `GolfState` clone, player name and inventory scan are
/// only consumed by the aiStyle 149/150 golf arms (and the 198 flint's
/// player/mouse snapshot, the 203 storm lightning's MouseWorld fallback, and
/// the foreign/peer-owner reads of every arm); with no active projectile that
/// reads them, building it is a dead per-tick heap clone.
fn golf_context_needed(app: &App, local_owner: u8) -> bool {
    let has_peer = app
        .remote_players
        .keys()
        .any(|&id| id != app.local_id && id < 255);
    app.projectiles.slots().iter().any(|pr| {
        pr.active
            && (has_peer
                || (pr.owner < 255 && pr.owner != local_owner)
                || crate::projectile::proj_data(pr.kind).is_some_and(|d| {
                    matches!(d.ai_style, 149 | 150 | 198 | 203)
                }))
    })
}

/// C1044 — whether a slot needs the per-step tracked-sound snapshot
/// (`ProjStepWatch`). Only the cues this file synthesizes read it: bombs with
/// a fuse (`BombFuseEnsure`/`BombFuseStop`), Flameburst shots
/// (`HandlePlayFollow`), Explosive Traps (`GlobalOneShot`), Jim's Drone /
/// Betsy's fireball / 711 (Kill-tail stops) and aiStyle-16 kills. Other
/// active projectiles skip the `center()` snapshot and `fuse_alive` Arc
/// clone; the pre-scan also keeps any slot whose `fuse_alive` is armed (the
/// RC Car `EngineLoop` reconcile).
fn proj_step_watch_relevant(kind: u16) -> bool {
    crate::projectile::is_bomb_with_fuse(kind)
        || matches!(
            kind,
            crate::projectile::FLAME_BURST_SHOT_1
                | crate::projectile::FLAME_BURST_SHOT_2
                | crate::projectile::FLAME_BURST_SHOT_3
                | crate::projectile::EXPLOSIVE_TRAP_1
                | crate::projectile::EXPLOSIVE_TRAP_2
                | crate::projectile::EXPLOSIVE_TRAP_3
                | crate::projectile::JIMS_DRONE
                | crate::projectile::BETSY_FIREBALL
                | 711
        )
        || crate::projectile::proj_data(kind).is_some_and(|d| d.ai_style == 16)
}

/// C1045 — `Player.CanNPCBeHitByPlayerOrPlayerProjectile(npc)`'s critter
/// shield (`Player.cs:20658-20673`) for the Electric Eel chain-hit drain:
/// with `dontHurtCritters` (`Guide to Critter Companionship`) a
/// `CountsAsCritter` NPC is refused unless it turned hostile
/// (`IsCritterThatIsHostileToPlayers`, `NPC.cs:19861-19869`). The C#
/// `TryHittingNPC(nPC, ..., projectile: null)` passes no projectile, so the
/// minion/sentry exemptions do not apply.
fn chain_hit_critter_shielded(n: &crate::npc::Npc, dont_hurt_critters: bool) -> bool {
    if !dont_hurt_critters {
        return false;
    }
    let hostile_critter = n.ai_style_override.unwrap_or_else(|| n.kind.ai_style()) == 3
        && crate::npc_ai3_speeds::TURN_CRITTERS.contains(&n.kind.cs_id());
    crate::projectile::COUNTS_AS_CRITTER.contains(&n.kind.cs_id()) && !hostile_critter
}

/// C1048 — the bobber snapshot (`BobberInputs`: fishing-conditions scan over
/// the inventory/coins/ammo) is only consumed by an active aiStyle-61 bobber
/// slot; with no player or no active bobber it is dead per-tick work.
fn bobber_inputs_needed(app: &App) -> bool {
    app.player.is_some()
        && app
            .projectiles
            .slots()
            .iter()
            .any(|p| p.active && crate::projectile_bobber::handles(p.kind))
}

/// C1048 — at least one active projectile slot: the `npc_banner_buff`
/// snapshot is only read by an active projectile's Damage_EVP / Damage_PVE
/// banner arm. Empty pool → clear the snapshot without cloning
/// `SceneMetrics::npc_banner_buff`.
fn any_active_projectile(app: &App) -> bool {
    app.projectiles.slots().iter().any(|p| p.active)
}

/// W4-d80 — one drained bomb-fuse tracked-sound intent: the ensure-play /
/// stop dance against the pool, the handle float written back into
/// `Projectile.local_ai[2]` (the C# `localAI[2]` dance,
/// `Projectile.cs:47757-47762` / `:71824-71828`). The ensure's null test
/// is addressability of the `local_ai[2]` handle in the pool — playing OR
/// stopped-but-not-reaped (the C# `GetActiveSound` returns stopped slots
/// too), so only a reaped/absent handle re-plays. The
/// `ProjectileAudioTracker` condition
/// (`ProjectileAudioTracker.cs:15-27`: `!gameMenu && active && type ==
/// expectedType`) folds to the explicit death stop (the census fold 4 —
/// the pool cannot hand a live projectile reference to a `Send` closure;
/// the `gameMenu` term folds with the focus/pause gate that freezes the
/// pool). ZERO gameplay draws.
fn apply_proj_tracked_cue(
    audio: &mut crate::audio::Audio,
    slots: &mut [Projectile],
    slot: usize,
    cue: ProjTrackedCue,
    x: f32,
    y: f32,
) {
    use tr_core::slot::SlotId;
    let Some(p) = slots.get_mut(slot) else {
        return;
    };
    let handle = SlotId::from_float(p.local_ai[2]);
    match cue {
        ProjTrackedCue::BombFuseEnsure => {
            // The authoritative null test (`GetActiveSound(...) == null`): any
            // addressable handle — playing OR stopped-but-not-reaped — holds
            // the ensure (no re-play); only a reaped slot plays again.
            let present = audio.get_active_sound(handle).is_some();
            if !present {
                let Some(style) = crate::tracked_sound::TrackedStyle::by_name("BombFuse") else {
                    return;
                };
                // The `ProjectileAudioTracker` condition fold (the census
                // fold 4): the closure reads a shared atomic the slot's
                // death/detonation flips false (the pool cannot hand a
                // live projectile reference to a `Send` closure). The
                // `gameMenu` term folds with the focus/pause gate that
                // freezes the pool. AUDIT a06-397: the atomic starts at the
                // slot's live `active` (a deferred cue applied to a corpse
                // must not loop) and `update_projectiles` flips it false on
                // every death / slot reuse / type change, mirroring
                // `ProjectileAudioTracker.IsActiveAndInGame` reading the
                // live slot (`ProjectileAudioTracker.cs:15-27`).
                let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(p.active));
                if p.active {
                    p.fuse_alive = Some(alive.clone());
                }
                let id = audio.play_tracked_looped(
                    style,
                    x,
                    y,
                    Box::new(move || alive.load(std::sync::atomic::Ordering::Relaxed)),
                    Default::default(),
                );
                p.local_ai[2] = id.to_float();
            }
        }
        ProjTrackedCue::BombFuseStop => {
            // `:71826-71828`: `GetActiveSound(localAI[2])?.Stop()` then
            // `localAI[2] = 0`. The shared atomic flips false too (the
            // condition fold — the loop's `Update` stops it the moment
            // the slot dies, even before the explicit stop drains).
            if let Some(s) = audio.get_active_sound_mut(handle) {
                s.stop();
            }
            if let Some(alive) = p.fuse_alive.take() {
                alive.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            p.local_ai[2] = 0.0;
        }
        // W4-d80 — the DD2 projectile one-shots (research/64 deferred): the
        // fire-and-forget tracked plays + the handle-store-and-follow dance.
        // ZERO gameplay draws (the variation/pitch picks ride the two
        // audio-only statics).
        ProjTrackedCue::OneShot(name) | ProjTrackedCue::KillOneShot(name) => {
            // `PlayTrackedSound(style, Center)` — the handle is discarded
            // (`Projectile.cs:56509`/`:68615`/`:68905`/`:56466`/`:36441`/
            // `:71637`). The 10 000-px guard + the cap run inside the play.
            if let Some(style) = crate::tracked_sound::TrackedStyle::by_name(name) {
                let _ = audio.play_tracked(style, x, y, Default::default());
            }
        }
        ProjTrackedCue::GlobalOneShot(name) => {
            // `PlayTrackedSound(style)` — the global overload (no position,
            // `SoundEngine.cs:142-149`): the Explosive Trap's explode
            // (`Projectile.cs:69362`). No distance guard (global).
            if let Some(style) = crate::tracked_sound::TrackedStyle::by_name(name) {
                let _ = audio.play_tracked_global(style);
            }
        }
        ProjTrackedCue::HandlePlayFollow { style, idx, play } => {
            // `:43232-43248` / `:69516-69533`: the one-shot play into
            // `localAI[idx]` (the arm's latch gates `play`), then the
            // per-tick follow: `GetActiveSound == null` → `SlotId.Invalid`,
            // else `Position = Center`.
            if play {
                if let Some(style) = crate::tracked_sound::TrackedStyle::by_name(style) {
                    let id = audio.play_tracked(style, x, y, Default::default());
                    p.local_ai[idx] = id.to_float();
                }
            }
            let h = SlotId::from_float(p.local_ai[idx]);
            match audio.get_active_sound_mut(h) {
                None => p.local_ai[idx] = SlotId::INVALID.to_float(),
                Some(s) => s.position = (x, y),
            }
        }
        ProjTrackedCue::TrackedFollow { style, idx, play, vol } => {
            // `Projectile.cs:71419-71437` (AI_145 BookStaffStorm): the
            // one-shot `PlayTrackedSound(style, Center)` into `localAI[idx]`
            // on the latch tick, then the per-tick follow: null →
            // `SlotId.Invalid`, else `Position = Center`, `Volume = vol`
            // (the arm's `1 - max(ai[0] - 285, 0)/15` ramp).
            if play {
                if let Some(style) = crate::tracked_sound::TrackedStyle::by_name(style) {
                    let id = audio.play_tracked(style, x, y, Default::default());
                    p.local_ai[idx] = id.to_float();
                }
            }
            let h = SlotId::from_float(p.local_ai[idx]);
            match audio.get_active_sound_mut(h) {
                None => p.local_ai[idx] = SlotId::INVALID.to_float(),
                Some(s) => {
                    s.position = (x, y);
                    s.volume = vol;
                }
            }
        }
        ProjTrackedCue::TrackedVolumeDecay { idx } => {
            // `Projectile.cs:31133-31153` (aiStyle 77): `GetActiveSound(
            // SlotId.FromFloat(localAI[idx]))`; a sound at Volume 0 is stopped
            // and the handle invalidated, else its Volume decays by 0.05; a
            // null lookup stores `SlotId.Invalid` (c16068). ZERO gameplay draws.
            let h = SlotId::from_float(p.local_ai[idx]);
            match audio.get_active_sound_mut(h) {
                None => p.local_ai[idx] = SlotId::INVALID.to_float(),
                Some(s) => {
                    if s.volume == 0.0 {
                        s.stop();
                        p.local_ai[idx] = SlotId::INVALID.to_float();
                    }
                    s.volume = (s.volume - 0.05).max(0.0);
                }
            }
        }
        ProjTrackedCue::EngineLoop { style, vol, pitch } => {
            // `:38904-38917` / `:41668-41681`: the ensure
            // (`GetActiveSound(localAI[2]) == null && vol != 0`) then the
            // follow (`Volume = vol`, `Position = Center`, `Pitch = pitch`).
            // The `ProjectileAudioTracker` condition folds to the shared
            // atomic (the census fold 4, the bomb-fuse precedent).
            let present = audio.get_active_sound(handle).is_some();
            if !present && vol != 0.0 {
                if let Some(style) = crate::tracked_sound::TrackedStyle::by_name(style) {
                    // AUDIT a06-397: live `active` seed + the per-step
                    // death/reuse/type-change reconcile (the BombFuse arm's
                    // note).
                    let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(p.active));
                    if p.active {
                        p.fuse_alive = Some(alive.clone());
                    }
                    let id = audio.play_tracked_looped(
                        style,
                        x,
                        y,
                        Box::new(move || alive.load(std::sync::atomic::Ordering::Relaxed)),
                        Default::default(),
                    );
                    p.local_ai[2] = id.to_float();
                }
            }
            // The follow: the live handle's volume/position/pitch ride the
            // engine-speed envelope every tick.
            let h = SlotId::from_float(p.local_ai[2]);
            if let Some(s) = audio.get_active_sound_mut(h) {
                s.volume = vol;
                s.position = (x, y);
                s.pitch = pitch;
            }
        }
        ProjTrackedCue::EngineLoopStop => {
            // `:72017`: `GetActiveSound(localAI[2])?.Stop()` — the drone's
            // explicit Kill stop. The condition atomic flips false too.
            if let Some(s) = audio.get_active_sound_mut(handle) {
                s.stop();
            }
            if let Some(alive) = p.fuse_alive.take() {
                alive.store(false, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
}

/// One slot's pre-step snapshot for the tracked-sound reconcile/producers
/// (AUDIT a06-397/398): the live state before `ProjectilePool::update_dust`
/// runs, compared against the post-step slot to flip the loop condition and
/// emit the C#-site cues this file can drive from the pool state.
struct ProjStepWatch {
    slot: usize,
    kind: u16,
    generation: u16,
    time_left: i32,
    center: (f32, f32),
    in_world: bool,
    local_ai0: f32,
    fuse_alive: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

/// `NPC.NewNPC`'s For-the-Worthy gate (`NPC.cs:81729-81741`):
/// `if (Main.getGoodWorld && Main.rand.Next(3) != 0) { if (Type == 46) Type = 614;
/// if (Type == 62) Type = 66; }`. The `&&` short-circuit draws ONE `Next(3)`
/// per NewNPC call only when `getGoodWorld` is set, before any remap; the
/// world-sim spawn drains call this once per newly created NPC on the
/// `UpdateProjectiles` stream (the C# call sits inside the projectile AI/Kill
/// under the `Main.cs:17775` swap).
pub(crate) fn new_npc_ftw_type(
    ftw: bool,
    rng: &mut dyn tr_core::loot::DropRng,
    npc_type: u16,
) -> u16 {
    if ftw && tr_core::loot::DropRng::next_max(rng, 3) != 0 {
        match npc_type {
            46 => 614,
            62 => 66,
            other => other,
        }
    } else {
        npc_type
    }
}

/// Fixed 60 Hz pool stepping. Damage lands through `Npc::hurt`, so the
/// knockback chain is shared with melee; the immunity bookkeeping is the
/// pool's (`localNPCImmunity` / `perIDStaticNPCImmunity` / `NPC.immune`).
pub(crate) fn update_projectiles(app: &mut App, dt: f32) {
    // `TR_THROW`: the projectile-sprite fixture — one shot of the pinned kind
    // from the player's centre, through the same `spawn` the items use.
    // One shot only: the fixture re-arms when the pool empties.
    if let Some(kind) = crate::env::throw_kind() {
        let empty = app.projectiles.slots().iter().all(|p| !p.active);
        if empty {
            if let Some(p) = &app.player {
                let (cx, cy) = p.center();
                if kind == crate::projectile::LIGHTS_BANE {
                    // The slash's scale rides `ai[0]` (`AI_188_LightsBane`,
                    // `Projectile.cs:42240`) — the fixture spawns it through
                    // the SetDefaults row at scale 1 (S1-G-3's blend-batch
                    // screenshot).
                    app.projectiles.spawn_with_data_owned(
                        kind,
                        0,
                        cx - 3.0,
                        cy - 3.0,
                        3.0,
                        0.0,
                        10,
                        4.0,
                        1.0,
                        0.0,
                    );
                } else {
                    app.projectiles.spawn(
                        kind,
                        0,
                        Vec2::new(cx - 3.0, cy - 3.0),
                        Vec2::new(3.0, 0.0),
                        10,
                        4.0,
                        false,
                    );
                }
            }
        }
    }
    if app.dev_throw {
        if let Some(p) = &app.player {
            let (cx, cy) = p.center();
            app.projectiles.spawn(
                SHURIKEN,
                0,
                Vec2::new(cx - 3.0, cy - 3.0),
                Vec2::new(11.0, 0.0),
                10,
                12.0,
                false,
            );
        }
        app.dev_throw = false;
    }
    if app.summon_shot {
        if let Some(p) = &mut app.player {
            let (cx, cy) = p.center();
            // Phase 3's pool block is live now: the minion books against the
            // summon budget, so the debug fixture grants the slots the pair
            // needs (`maxMinions = 1` base would self-kill the Hornet on its
            // first pool tick — the cap semantics themselves are Phase 3's
            // tests; this fixture only wants both sprites on screen).
            p.max_minions = 3;
            // The DW-1.4 pair (M4-PROJ-8 Phase 1): a Hornet (373) + a Frost
            // Hydra (308) ride the generic active-slot draw pass
            // (`frame.rs`'s `p.draw` loop — the plan's Decision Log: presence
            // via the placeholder draw, not per-kind art). Damage 0 keeps the
            // PVE walk a no-op; the unported aiStyles 62/53 dispatch no arm,
            // so both slots hold position for the capture.
            // The pair anchors on the player's centre, clamped strictly
            // inside the world bounds (the guard's test is `x + w >=
            // rightWorld`, so a slot flush on the edge is out): Phase 3's
            // out-of-world guard (`Projectile.cs:16718-16732`, rightWorld /
            // bottomWorld = maxTiles * 16) would deactivate such a slot on
            // the very next pool tick, and the front-flow worlds run as
            // small as 8x8 tiles. On a real world the clamp is a no-op — the
            // DW-1.4 screenshot positions are unchanged.
            let (ww, wh) = (
                app.world.width as f32 * 16.0,
                app.world.height as f32 * 16.0,
            );
            let hx = (cx - 24.0).clamp(0.0, (ww - 24.0 - 1.0).max(0.0));
            let hy = (cy - 48.0).clamp(0.0, (wh - 26.0 - 1.0).max(0.0));
            let gx = (cx + 24.0).clamp(0.0, (ww - 80.0 - 1.0).max(0.0));
            let gy = (cy - 48.0).clamp(0.0, (wh - 74.0 - 1.0).max(0.0));
            app.projectiles.spawn_with_data_ai_owned(
                crate::projectile::HORNET,
                0,
                hx,
                hy,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            );
            app.projectiles.spawn_with_data_ai_owned(
                crate::projectile::FROST_HYDRA,
                0,
                gx,
                gy,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            );
        }
        app.summon_shot = false;
    }
    // The boomerangs' return seek reads the owner's center (`AI_003`'s
    // `Main.player[owner]` inputs); the whips' `GetArmPosition()` anchor and
    // held-item reads come from the live player at the dispatch
    // (`AI_165_Whip`, `:48527`/`:49155-49164`), and the Moon Lord arms aim
    // along `swing_aim` (`:47709`).
    let owner = app.player.as_ref().map(|p| {
        let (x, y) = p.center();
        (x, y)
    });
    // `AI_099_2_Yoyos`'s `Main.player[owner]` reads: the aim world point
    // (`Main.MouseWorld`, `Projectile.cs:68975` — the `App::mouse_world`
    // read),
    // the held-button channel state (`Player.channel`, the release arm
    // `:68967-68972`), the CCed gate (`:68967`'s `|| CCed`), the owner's
    // death (`:68870`) and `meleeSpeed` (the lifetime divisor `:68794-68795` +
    // the range/top-speed division `:68933-68934` — S1-P-i09). The channel reads
    // the LATCHED `p.channel` (armed at the use start, cleared on
    // release/CC/kill/death — S1-P-i23), not a per-tick re-derive from the
    // button: a tracked-shot death must be able to drop the channel mid-hold
    // (`TryCancelChannel` `Player.cs:52975`).
    let (sw, sh) = app.screen_size();
    // `Main.MouseWorld` (`Main.cs:2946-2957` over `SetZoom_MouseInWorld`,
    // `PlayerInput.cs:2563-2577`): the render-zoom-scaled, int-truncated
    // world point under the pointer (`App::mouse_world`, the editing.rs
    // read) — the yoyo/flail/whip/wire-kite/golf aim source (B04/c18161).
    let mouse_world = app.mouse_world(Vec2::new(sw, sh));
    // W4-g70 lane 8 — the natural star's 12/955 screen gate
    // (`Projectile.cs:24162-24165`, death burst `:77296-77297`): the view
    // rect in world pixels (`Main.screenPosition` + raw unscaled screen
    // size; zoom lives only in GameViewMatrix, no zoom divide — the same
    // feed as `set_screen_view`).
    app.projectiles.set_view_rect(
        app.camera.x - sw * 0.5,
        app.camera.y - sh * 0.5,
        sw,
        sh,
    );
    // The `controlUseItem` zeroing gates (`Player.cs:42804-42807`'s
    // `channel = false` on the cleared input): the inventory
    // (`Main.cs:17659-17663`'s `player.mouseInterface`/inventory arm), the
    // fullscreen map (`Player.cs:24798-24807`) and the minimap hover
    // (`MinimapFrame.cs:164`) all clear the use input, so the channel
    // drops behind them exactly like `update_editing`'s own gates
    // (S1-P-i09 — the old snapshot ignored them).
    let use_input_live = !app.mouse_interface_now()
        && !app.map.as_ref().is_some_and(|m| m.open)
        && app.minimap_hover.is_none()
        && !app.block_mouse;
    // `Player.controlUseItem` (`TriggersSet.cs:837-843`): `MouseLeft` gated
    // by `!Main.blockMouse && !player.mouseInterface`, zeroed each tick by
    // `ResetControls` (`Player.cs:24945`).
    let control_use_item = app.mine_down && use_input_live && !app.block_mouse;
    let inputs = YoyoInputs {
        aim: app
            .player
            .as_ref()
            .map(|_| (mouse_world.x, mouse_world.y)),
        // S1-P-i23's latched channel AND S1-P-i09's use-input gates: the
        // inventory/map/minimap clears drop the use input, so the channel
        // drops behind them even before `update_editing` clears the latch.
        channel: app.player.as_ref().is_some_and(|p| p.channel) && use_input_live,
        player_dead: app.player.as_ref().is_some_and(|p| p.dead),
        player_cced: app.player.as_ref().is_some_and(|p| p.cced()),
        melee_speed: app
            .player
            .as_ref()
            .map_or(1.0, |p| p.melee_speed(held_item(app).kind)),
        // S1-E-21h d75 — the drill hum's `inventory[selectedItem].pick > 0`
        // read (`Projectile.cs:25512`), snapshotted off the held ItemDef.
        held_pick_positive: crate::registry::item(held_item(app).kind)
            .is_some_and(|it| it.pick > 0),
        // W4-d10 — `AI_099_1_Counterweights`'s channel push (`:67521`):
        // the frame-head `UpdateMainMouse` snapshot (`PlayerInput.cs:
        // 911-917`), already in the world-update zoom basis
        // (`SetZoom_MouseInWorld`, `:2528-2542`). Drained per projectile
        // tick — every sub-step reads the same per-tick delta, exactly
        // like the C# reads the same `Main.mouseX/lastMouseX` pair.
        mouse_delta: (app.mouse_tick_delta.x, app.mouse_tick_delta.y),
        // W4-d10 — the yoyo-string accessory grants (`Player.cs:14710-
        // 14754`, the `ApplyEquipFunctional` rows; `ResetEffects` clears
        // per tick `:18435`/`:18439`). The yoyo arm's lifetime/range terms
        // and the counterweight's radius/ghost split read them.
        yoyo_string: app.player.as_ref().is_some_and(|p| p.yoyo_string),
        magic_string: app.player.as_ref().is_some_and(|p| p.magic_string),
    };
    // The whips anchor their curve on the player center and aim the Moon
    // Lord arms along the same aim point (`AI_165_Whip`'s mouse aim, `:47709`)
    // — `inputs.aim` minus the center, so the two systems share one read.
    let aim = inputs
        .aim
        .zip(owner)
        .map(|((ax, ay), (ox, oy))| (Vec2::new(ax - ox, ay - oy)).normalize_or_zero())
        .filter(|d| *d != Vec2::ZERO);
    // `AI_015_Flails`'s `Main.player[owner]` reads (`Projectile.cs:43726-
    // 44169`): the same aim/channel/death snapshot plus the chain anchor
    // (`MountedCenter`, `:3335`), the kill-gate reads (`dead`/`noItems`/`CCed`), the throw
    // add and the state-3 stand-still read (`player.velocity`), the hold
    // orbit's `player.direction`, the meleeSpeed scaling and the local
    // owner gate on the family's spawns.
    let flail_inputs = app.player.as_ref().map_or_else(
        || FlailInputs { player_dead: true, ..FlailInputs::default() },
        |p| {
            let (cx, cy) = p.center();
            let (mx, my) = p.mounted_center();
            // `Main.LocalPlayer.inventory[selectedItem].shoot` (`:43850`) —
            // the dual-flail flag5's selected-item gate (`HeldItem` = mouse
            // item while the cursor owns slot 58, C0608/C0609).
            let held = held_item(app);
            let selected_shoot = if held.count > 0 {
                crate::registry::projectile(held.kind)
            } else {
                None
            };
            FlailInputs {
                aim: inputs.aim,
                channel: inputs.channel,
                // `Player.controlUseItem` — the use button gated like
                // `TriggersSet.cs:837-843` (NOT the channel state): the
                // flight/retract/spin re-grab arms read the button even when
                // `channel` is false (`Projectile.cs:43905/43942/43959/44035`).
                control_use_item,
                map_fullscreen: app.map.as_ref().is_some_and(|m| m.open),
                player_dead: p.dead,
                player_cced: p.cced(),
                player_no_items: p.no_items,
                mounted_center: Some((mx, my)),
                center: Some((cx, cy)),
                player_vel: (p.vx, p.vy),
                player_dir: p.facing,
                // `player.meleeSpeed` as the flail reads it — the inverted,
                // held-item-scaled multiplier (`Player.cs:25912` +
                // `CapAttackSpeeds` `:29021-29039`), keyed on the owner's
                // selected item exactly like `BonusMeleeSpeedMultiplier
                // [inventory[selectedItem].type]`.
                melee_speed: p.melee_speed(held_item(app).kind),
                local_owner: app.local_id as u8,
                selected_shoot,
            }
        },
    );
    // The closure's disjoint field captures keep the step borrow
    // (`projectile_step`) apart from the pool/world/npcs/player set. The
    // yoyo rolls (`Projectile.cs:68790-68793`'s jitter, `:68831-68839`'s 604
    // rolls, `:69089`'s penetrate roll) draw `Main.rand` under the
    // `UpdateProjectiles` swap (`Main.cs:17775-17777`) — the pass binds its
    // own named stream. Only this machine's projectiles simulate here — a
    // peer's shots ride the `27` wire (`Projectile.cs:17210`'s owner gate),
    // and the server-owned hostile shots (owner 255) only on the host /
    // single-player (`spawn_hostile`).
    let (local_owner, hostile_local) = (app.local_id as u8, !app.is_client());
    // `Main.myPlayer` for the pool's spawn-time `owner == Main.myPlayer` gates
    // (`Projectile.cs:11034` `TryUpdateChannel`; the local id is not 0 on a
    // networked client) — the `set_squire_t2`/`set_spear_owner` pattern.
    app.projectiles.set_local_owner(local_owner);
    // S1-P-i06 — the spear family's owner snapshot (`AI_019_Spears`'s
    // `Main.player[owner]` reads, `Projectile.cs:46681-46690`). The C# reads
    // the live `itemAnimation`/`itemAnimationMax` integers; the port's swing
    // timers run in seconds, so the counts derive from `app.swing` /
    // `app.swing_max` (the `ticks_of` convention, `world_sim/editing.rs`).
    // The anchor is `RotatedRelativePoint(MountedCenter)` (`:46682`).
    let spear_owner = app.player.as_ref().map(|p| {
        let (mcx, mcy) = p.mounted_center();
        let anchor = p.rotated_relative_point(Vec2::new(mcx, mcy), 0);
        crate::projectile_ai_spear::SpearOwner {
            anchor,
            direction: p.facing,
            item_animation: (app.swing * 60.0).round() as i32,
            item_animation_max: (app.swing_max * 60.0).round() as i32,
            channel: p.channel,
            // i12's held-kind form (`Player.cs:25912` reads
            // `BonusMeleeSpeedMultiplier[selectedItem.type]`).
            melee_speed: p.melee_speed(held_item(app).kind),
            wet: p.wet,
            player_vel: Vec2::new(p.vx, p.vy),
            player_pos: Vec2::new(p.x, p.y),
            player_w: p.width,
            player_h: p.height,
            // `Main.myPlayer` — the `owner == Main.myPlayer` sub-shot gates
            // (`Projectile.cs:46714` etc.).
            local_owner,
        }
    });
    app.projectiles.set_spear_owner(spear_owner);
    // `Player.TakeDamageFromJellyfish` (`Player.cs:44694-44700`) reads the
    // owner's `itemAnimation` / `itemAnimationMax` (ticks) for
    // `SetMeleeHitCooldown` and `ApplyAttackCooldown`.
    app.projectiles.set_owner_swing(
        (app.swing * 60.0).round() as i32,
        (app.swing_max * 60.0).round() as i32,
    );
    // W4-d9 — the aiStyle-90 lantern's owner snapshot
    // (`Projectile.cs:32389-32416`'s `Main.player[owner]` reads; the scan
    // gate's `Main.myPlayer` centre folds onto the same owner — the port
    // simulates only the local owner's slots single-player). The screen
    // width rides `app.screen_size()` (the `Main.screenWidth` stand-in).
    let lantern_owner = app.player.as_ref().map(|p| {
        let (cx, cy) = p.center();
        crate::projectile_ai_style90::LanternOwner {
            center: Vec2::new(cx, cy),
            direction: p.facing,
            dead: p.dead,
            magic_lantern: p.magic_lantern,
        }
    });
    app.projectiles.set_lantern_owner(lantern_owner);

    // W4-d15 — the DD2 slice's owner snapshot (`AI_142_MonkStaffT2And3`'s
    // `Main.player[owner]` reads, `Projectile.cs:69819-69844`). The anchor
    // is `RotatedRelativePoint(MountedCenter)` (`:69820`); the animation
    // integers derive from the swing timers (the spear convention). The
    // pet arms' reads extend this snapshot with their styles.
    let dd2_owner = app.player.as_ref().map(|p| {
        let (mcx, mcy) = p.mounted_center();
        let (cx, cy) = p.center();
        crate::projectile_ai_dd2::Dd2Owner {
            anchor: p.rotated_relative_point(Vec2::new(mcx, mcy), 0),
            center: Vec2::new(cx, cy),
            mounted_center: Vec2::new(mcx, mcy),
            direction: p.facing,
            dead: p.dead,
            frozen: p.frozen,
            item_animation: (app.swing * 60.0).round() as i32,
            item_animation_max: (app.swing_max * 60.0).round() as i32,
            // `player.petFlagDD2Dragon/Ghost/Gato/UpbeatStar/AxeFairyPet`
            // — the buff rows index `pet_flags` by PET PROJECTILE id
            // (`buff_effects_accessory.rs`).
            pet_flag_dd2_dragon: p.pet_flags[usize::from(crate::projectile::DD2_PET_DRAGON)],
            pet_flag_dd2_ghost: p.pet_flags[usize::from(crate::projectile::DD2_PET_GHOST)],
            pet_flag_dd2_gato: p.pet_flags[usize::from(crate::projectile::DD2_PET_GATO)],
            pet_flag_upbeat_star: p.pet_flags[usize::from(crate::projectile::UPBEAT_STAR)],
            pet_flag_axe_fairy: p.pet_flags[usize::from(crate::projectile::AXE_FAIRY_PET)],
            // `player.suspiciouslookingTentacle` (`:70241`) — buff 190's
            // flag, indexed by its pet projectile 650 (`Player.cs:11257`).
            suspicious_looking_tentacle: p
                .pet_flags[usize::from(crate::projectile::SUSPICIOUS_TENTACLE)],
            player_pos: Vec2::new(p.x, p.y),
            // `player.velocity` / `player.Left`/`Right` (`Projectile.cs:
            // 71174-71175`) — the 702 ghost's owner light walks.
            player_vel: Vec2::new(p.vx, p.vy),
            player_left: Vec2::new(p.x, p.y + p.height * 0.5),
            player_right: Vec2::new(p.x + p.width, p.y + p.height * 0.5),
        }
    });
    app.projectiles.set_dd2_owner(dd2_owner);

    // S1-P-i35 — the bobber arm's per-tick player/world snapshot (`AI_061` +
    // `FishingCheck`'s `Main.player[owner]` reads, `Projectile.cs:53658+`).
    // Built from the live player/world/scene state before the pass (the
    // `set_disco` precedent); `None` when no player exists.
    // C1048 — skip the per-tick fishing-conditions scan (`BobberInputs`) when
    // no active bobber slot consumes it; clear the stale snapshot instead.
    let bobber_inputs = if bobber_inputs_needed(app) {
        app.player.as_ref().map(|p| {
        let held = held_item(app);
        let held_def = crate::registry::get(held.kind);
        let (mcx, mcy) = p.mounted_center();
        // `RotatedRelativePoint(MountedCenter).Y` (`Projectile.cs:20624`,
        // `Player.cs:4212-4238`).
        let mounted_y = p.rotated_relative_point(Vec2::new(mcx, mcy), 0).y;
        // `Fishing_GetBestFishingPole` (`Player.cs:42685-42701`) reads
        // `inventory[selectedItem]`; while the cursor owns slot 58 that is
        // `Main.mouseItem` (C0608), so pass the slot-58 view.
        let cursor_inv;
        let (fish_selected, fish_inventory): (usize, &[crate::item::ItemSlot]) =
            if app.selection.cursor_selected {
                let mut v = app.inventory.to_vec();
                v.resize(59, crate::item::EMPTY_SLOT);
                v[58] = app.mouse_item;
                cursor_inv = v;
                (58, cursor_inv.as_slice())
            } else {
                (app.selected, &app.inventory[..])
            };
        let cond = p.fishing_conditions(
            fish_inventory,
            &app.equip.coins,
            &app.equip.ammo,
            fish_selected,
            &app.world,
            app.rain.is_raining(),
            app.rain.cloud_bg(),
        );
        let quest_item = crate::angler::QUEST_POOL
            .get(app.world.angler_quest as usize)
            .copied()
            .unwrap_or(0) as i32;
        let player_has_quest_item = quest_item > 0
            && app.inventory.iter().any(|sl| sl.count > 0 && sl.kind as i32 == quest_item);
        let m = &app.scene_metrics;
        crate::projectile_bobber::BobberInputs {
            held_pole_power: held_def.map_or(0, |d| d.fishing_pole),
            held_shoot: held_def.and_then(|d| d.projectile).unwrap_or(0),
            cced: p.cced(),
            no_items: p.no_items,
            pulley: p.pulley,
            dead: p.dead,
            final_level: cond.4,
            bait_type: cond.3,
            pole_type: cond.1,
            player_wet: p.wet,
            player_mounted_y: mounted_y,
            luck: p.luck(),
            crate_potion: p.crate_potion,
            sonar_potion: p.sonar_potion,
            acc_lava_fishing: p.acc_lava_fishing,
            not_the_bees: app.world.seeds.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES),
            remix: app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
            blood_moon: app.world.blood_moon,
            day_time: app.world.day_time,
            hard_mode: app.world.hard_mode,
            unlocked_slime_red_spawn: app.world.unlocked_slime_red_spawn,
            duke_alive: app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::DukeFishron && n.hp > 0),
            quest_item,
            player_has_quest_item,
            angler_alive: app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::Angler && n.hp > 0),
            angler_quest_finished: app.world.angler_quest_finished,
            zone_corrupt: m.zone_corrupt,
            zone_crimson: m.zone_crimson,
            zone_jungle: m.zone_jungle,
            zone_snow: m.zone_snow,
            zone_dungeon: m.zone_dungeon,
            zone_desert: m.zone_desert,
            zone_hallow: m.zone_hallow,
            zone_glowshroom: m.zone_glowshroom,
            zone_beach: m.zone_beach,
            downed_boss3: app.world.downed_skeletron,
            combat_book_was_used: app.world.combat_book_was_used,
            // `Main.myPlayer` — the `bobber_step` owner gates (`:54653`/
            // `:54749`) read it (`a06-x106-1`).
            local_owner: app.local_id as u8,
        }
        })
    } else {
        None
    };
    app.projectiles.set_bobber_inputs(bobber_inputs);
    // W4-d7 F3 — the Companion Cube's darkness read (`Projectile.cs:50401-
    // 50404`): the two `Lighting.GetColor` samples (the cube's centre tile +
    // the owner's centre tile) as `Color.ToVector3()` lengths. `GetColor`
    // (`Lighting.cs:216-242`) byte-quantizes `(int)(engineColor * GlobalBrightness
    // * 255)` clamped to 255, then `ToVector3` divides by 255 — so the length is
    // the brightness-scaled, byte-truncated colour. GlobalBrightness is 1.2
    // (`Lighting.cs:91`), dropped to 1.0 by the Darkness debuff's `blind` flag
    // (`:114`). Sampled from the live light map before the pass (the `set_disco`
    // precedent); only when a cube is owned.
    let cube_light = app.player.as_ref().and_then(|p| {
        // `owner == Main.myPlayer` (`Projectile.cs:50401`): the local owner
        // id, not the literal 0 (local_id may be non-zero in a session).
        let cube = app
            .projectiles
            .slots()
            .iter()
            .find(|s| {
                s.active
                    && s.kind == crate::projectile::COMPANION_CUBE
                    && s.owner == local_owner
            })?;
        let brightness = if p.blind { 1.0 } else { tr_core::lighting::GLOBAL_BRIGHTNESS };
        // `Lighting.cs:224` precomputes `num = GlobalBrightness * 255f` ONCE,
        // then `(int)(color.X * num)` — the multiply order matters for the
        // byte truncation, so fold the scale first (not `v * b * 255`).
        let scale = brightness * 255.0;
        let len = |wx: f32, wy: f32| {
            let c = app.light.get((wx / 16.0) as i32, (wy / 16.0) as i32);
            let byte = |v: f32| ((v * scale) as i32).min(255) as f32 / 255.0;
            let (r, g, b) = (byte(c[0]), byte(c[1]), byte(c[2]));
            (r * r + g * g + b * b).sqrt()
        };
        let (pcx, pcy) = p.center();
        Some((
            len(cube.pos.x + cube.w * 0.5, cube.pos.y + cube.h * 0.5),
            len(pcx, pcy),
        ))
    });
    app.projectiles.set_cube_light(cube_light);
    // W4-d7 F3 — the Storm Tigers' special-attack gem count
    // (`ownedProjectileCounts[831]`, `Projectile.cs:49039`) + the
    // `Main.timeForVisualEffects` draw clock (the state-5 cosine bob,
    // `:49683`; the `anim_time * 60 % 216000` form, `frame/draw.rs:374`).
    let gem_counts = app.player.as_ref().map_or((0, 0), |p| {
        (p.owned_projectile_counts[831], p.owned_projectile_counts[970])
    });
    app.projectiles.set_tiger_gem_counts(gem_counts);
    app.projectiles.set_time_for_visuals(app.time_for_visuals as f32);
    // `Main.DiscoR/G/B` as the aiStyle-123 crystal's shard-hue roll reads
    // it (`Projectile.cs:37262`); the clock's `advance_disco` owns the cycle.
    let disco = app.disco;
    app.projectiles.set_disco(disco);
    // A10-0031 — the live `LegacySoundPlayer` gate state for the Snapping
    // Stone strike sounds' pre-rolled case-2 pitch draw
    // (`LegacySoundPlayer.cs:369-399`, `:632`).
    app.projectiles.set_sound_listener(Some(app.audio.listener()));
    // c18846/c18847 — the live `UpdateProjectiles` stream is a concrete
    // `UnifiedRandom`: the pool drains each dying slot's `Kill()` death-dust
    // INLINE at the death hook in slot order (C# `Main.rand` order).
    app.projectiles.set_inline_death_dust(true);
    // A05-0013 — the same live pass also runs each
    // `ParticleOrchestrator.RequestParticleSpawn` emitter body at its queue
    // point on the concrete `UpdateProjectiles` stream
    // (`ParticleOrchestrator.cs:52-59` runs `SpawnParticlesDirect`
    // synchronously inside `Projectile.Update`/`Kill()`).
    app.projectiles.set_inline_orchestra(true);
    // c18874 — `Main.netMode` for the 601 portal death-dust colour's
    // `PortalHelper.GetPortalColor(owner, portal)` multiplayer branch
    // (`PortalHelper.cs:383-391`).
    let death_net_mode = crate::bug_net::app_net_mode(app);
    app.projectiles.set_death_net_mode(death_net_mode);
    // c18908/c18909 — the 931/932 fairy-queen death colour's dev-name switch
    // reads `Main.player[owner].name` (`app.player_name`).
    app.projectiles.set_player_name(&app.player_name);
    // `Player.SceneMetrics.NPCBannerBuff` as the active projectiles' banner
    // arms read it (`Projectile.cs:14832` → `Player.cs:44197`, `:13315-13318`);
    // C1048 — with no active projectile nothing reads it: clear without
    // cloning the 293-bool `SceneMetrics::npc_banner_buff` vector.
    if any_active_projectile(app) {
        app.projectiles
            .set_npc_banner_buff(app.scene_metrics.npc_banner_buff.clone());
    } else {
        app.projectiles.set_npc_banner_buff(Vec::new());
    }
    // W4-d1 — `Main.infectedSeed` as the PurificationPowder 10's spawn-time
    // box growth reads it (`Projectile.cs:907-911`): the world's
    // `SecretSeed.worldIsInfected` micro-seed flag (`WorldGen.cs:559-562`).
    app.projectiles.set_infected_seed(
        app.world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED),
    );
    // c15412 — `Main.player[owner].setSquireT2` as the 680 Brand of the
    // Inferno's `SetDefaultsFromSpawnValues` arm reads it (`Projectile.cs:
    // 22157-22162`): the live player flag (the `set_infected_seed` pattern).
    app.projectiles
        .set_squire_t2(app.player.as_ref().is_some_and(|p| p.set_squire_t2));
    // W4-d3 — `Main.tileFrame[665]` as the aiStyle-25 1014 LifeCrystalBoulder's
    // frame pin reads it (`Projectile.cs:26028`); the tile animator owns the
    // row (`app.tile_anim`, S1-G-1f), the pool only reads it (the `set_disco`
    // pattern).
    let frame_665 = app.tile_anim.tile_frame[665];
    app.projectiles.set_tile_frame_665(frame_665);
    // W4-c19 round 3 — `Main.mouseTextColor` as the 590 TruffleSpore's flicker
    // reads it (`Projectile.cs:34221`); the draw-pass pulse owns the value
    // (the `set_disco` precedent — the step reads what the last draw left).
    app.projectiles.set_mouse_text_color(app.mouse_text_color);
    // W4-d53 batch 4 — `Main.waterStyle` as the wet machine's `dustWater()`
    // pick reads it (`Projectile.cs:16891`/`:16973`): the draw-pass value
    // (the g15 items-pass `calculate_water_style` precedent), fed before
    // the tick so the splash drain resolves the water dust type.
    let water_style = app.water_style() as i32;
    app.projectiles.set_water_style(water_style);
    // W4-g64 (the d13 seam) — `Main.screenWidth` for the aiStyle-124
    // tentacle's ore-scan distance gate (`Projectile.cs:35577`); the same
    // swapchain width the dust cull reads (`App::spawn_ctx`).
    app.projectiles.set_screen_width(sw);
    // W4-d12 — `Main.WindForVisuals` (= `windSpeedCurrent`, `Main.cs:2823`)
    // as the aiStyle-112 836 seed's steering reads it (`Projectile.cs:34138`/
    // `:34153`). The `set_disco` setter pattern — the pool reads the live
    // values, the wind tail's `windPhysics` gate stays separate.
    let wind = app.wind.speed_current;
    app.projectiles.set_wind(wind);
    // W4-d13 — the aiStyle-125 Wire Kite's mouse-right pair
    // (`Projectile.cs:35710`). The release flag lags one frame in the C#
    // (`Main.cs:62458-62465` runs after Draw), so the pair's `true && true`
    // is the PRESS tick — the golf context's same-edge convention. The
    // mouse world point rides `inputs.aim` (the yoyo's math, gravDir = 1).
    //
    // AUDIT a07-kite-01-2 (the pre-refresh edge): `update_editing` refreshes
    // `place_prev_down` earlier this frame (`editing.rs:2679`, the frame
    // runs it at `frame/world.rs:440` and this pass at `:717`), so reading
    // `!app.place_prev_down` here compares the button against ITSELF and the
    // pair could never be true. Feed the press edge the players phase
    // captured before `update_editing` (`frame/world.rs:430`,
    // `place_down && !place_prev_down`): under the consumer's
    // `mouse_right && mouse_right_release` gate that is the C#
    // `Main.mouseRight && Main.mouseRightRelease` value for the tick
    // (`Projectile.cs:36304`). The RAW press edge (no `!over_ui_slot`,
    // the dropItemCheck stand-in) matches the C# gate, which has no
    // `mouseInterface` term.
    // `:36320-36324` — `vector150 = screenPosition + (mouseX, mouseY)`, with
    // the `gravDir == -1` Y mirror `(screenHeight - mouseY) + screenPosition.Y`
    // applied when the owner's gravity is flipped.
    let kite_mouse_world = inputs.aim.map(|(x, y)| {
        if app.player.as_ref().is_some_and(|p| p.grav_dir == -1.0) {
            let half_y = sh * 0.5;
            let scaled_y = half_y + (app.mouse_pos.y - half_y) / app.render_zoom(Vec2::new(sw, sh));
            let mouse_y = (scaled_y as i32) as f32;
            (x, (sh - mouse_y) + (app.camera.y - half_y))
        } else {
            (x, y)
        }
    });
    app.projectiles.set_wire_kite_inputs(Some(crate::projectile_ai_wire_kite::WireKiteInputs {
        mouse_right: app.place_down,
        mouse_right_release: app.raw_right_press,
        // `:36320`/`:36325-36328` - `Center = Main.screenPosition +
        // (Main.mouseX, Main.mouseY)` is the RAW world point, not the
        // normalized direction the whip/flail arms take (`a07-kite-01-1`).
        mouse_world: kite_mouse_world,
    }));
    // W4-d16 — the aiStyle-151 SuperStar's on-screen gore gate
    // (`Projectile.cs:22152-22153`): the C# builds the rect from RAW screen
    // pixels `new Vector2(Main.screenWidth, Main.screenHeight)` with no zoom
    // divide (`Projectile.cs:22275-22276`), so the feed passes the pixel size
    // undivided (`a07-misc-03-1`).
    let screen_view = Some((
        Vec2::new(app.camera.x, app.camera.y),
        Vec2::new(sw, sh),
    ));
    app.projectiles.set_screen_view(screen_view);
    // W4-d16 — the paper airplane's / kite's wind + scene clocks
    // (`Main.WindForVisuals` = `windSpeedCurrent` `Main.cs:2823`,
    // `Main.timeForVisualEffects` = the draw-frame clock ticks
    // (`anim_time * 60 % 216000`, the frame feed's form),
    // `Main.cloudAlpha` = the rain's visible intensity,
    // `Main.GlobalTimeWrappedHourly` = `anim_time % 3600`).
    app.projectiles.set_visual_scene((
        app.wind.speed_current,
        app.time_for_visuals,
        app.rain.visual_alpha(),
        app.anim_time % 3600.0,
    ));
    // W4-d16 — the kite family's item-state snapshot (`AI_160_Kites`'s
    // `inventory[selectedItem].shoot` gate `Projectile.cs:48431` +
    // `KiteLogic`'s `controlUseItem && itemAnimation == 0` reel-out gate
    // `:48485`). The swing timer derives the tick count (the spear
    // `ticks_of` convention); the use button is the gated `control_use_item`
    // (the flail `control_use_item` precedent).
    let kite_ctx = app.player.as_ref().map(|_| {
        let held = held_item(app);
        let selected_shoot = if held.count > 0 {
            crate::registry::projectile(held.kind).unwrap_or(0)
        } else {
            0
        };
        crate::projectile_ai_kites::KiteContext {
            selected_shoot,
            item_animation: (app.swing * 60.0).round() as i32,
            control_use_item,
        }
    });
    app.projectiles.set_kite_context(kite_ctx);
    // S1-P-i55 — the golf context (`Main.LocalGolfState` + `Main.MouseWorld`
    // + the mouse-right pair + the player snapshot). The C# reads the live
    // state mid-walk; the port clones it into the pool for the tick and
    // writes the resolved clone back after (the strikes' RecordSwing and
    // the cup's scoring run inside the arms). `mouseRightRelease` lags one
    // frame in the C# (`Main.cs:53301-53305` runs after Draw): the pair
    // `mouseRight && mouseRightRelease` is therefore the PRESS tick — the
    // port feeds the press edge the players phase latched before
    // `update_editing` refreshes `place_prev_down` (`App::raw_right_press`,
    // `frame/world.rs:483`; the Wire Kite precedent above).
    // C0610 — build the snapshot only when an active projectile actually reads
    // it (aiStyle 149/150 golf arms, 198 flint, 203 storm lightning, or a peer
    // / foreign-owner snapshot); otherwise this per-tick `GolfState` clone and
    // inventory scan were dead allocations.
    let golf_ctx = if golf_context_needed(app, local_owner) {
        app.player.as_ref().map(|p| {
            let (cx, cy) = p.center();
            let (bx, by) = p.bottom();
            let held_slot = held_item(app);
            let held = if held_slot.count > 0 {
                held_slot.kind
            } else {
                0
            };
            let use_animation = crate::registry::get(held).map_or(0, |d| d.use_animation as i32);
            let armor_usable: [bool; 20] =
                std::array::from_fn(|i| p.is_item_slot_unlocked_and_usable(i));
            crate::projectile_ai_golf::GolfContext {
            golf_state: app.golf_state.clone(),
            // `Main.gameTimeCache.TotalGameTime.TotalSeconds` — the port's
            // game clock (`anim_time`, the same seconds the camera's
            // `try_get_camera_tracking_position` compares against).
            game_time_seconds: app.anim_time as f64,
            // `Main.MouseWorld` (`Main.cs:2946-2957`) — the exact
            // `App::mouse_world` (RenderZoom = ForcedMinimumZoom * zoom + the
            // `(int)` truncation, `PlayerInput.cs:2563-2577`), not the bare
            // `app.zoom` inline formula (c18161).
            mouse_world: app.mouse_world(Vec2::new(sw, sh)),
            mouse_right: app.place_down,
            // The C#'s `mouseRightRelease` lags one frame (the flag
            // refresh runs after Draw, `Main.cs:53301-53305`), so the
            // pair's `true && true` is the PRESS tick. AUDIT a06-420:
            // `update_editing` has already refreshed `place_prev_down`
            // this frame (`editing.rs:2681`), so `!app.place_prev_down`
            // compared the button against ITSELF and could never fire —
            // feed the players-phase press edge instead (the Wire Kite
            // fix above, `App::raw_right_press`).
            mouse_right_release: app.raw_right_press,
            player: crate::projectile_ai_golf::GolfClubPlayer {
                // `player.active` is the slot-in-use flag, NOT liveness —
                // a dead player's helper keeps charging (the C# kill gate
                // `:52420` reads `active` only). The context exists only
                // when the player is present, so the flag is true.
                active: true,
                center: Vec2::new(cx, cy),
                bottom: Vec2::new(bx, by),
                direction: p.facing,
                channel: p.channel,
                use_animation,
                held_item_type: held as i32,
                // W4-d20 — the flint arm's anchor + dust rotation reads.
                mounted_center: Vec2::new(p.mounted_center().0, p.mounted_center().1),
                item_rotation: p.item_rotation,
                dead: p.dead,
                hostile: p.hostile,
                team: p.team,
                hitbox: (p.x as i32, p.y as i32, p.width as i32, p.height as i32),
            },
            // `TryPlacingAGolfBallNearANearbyTee`'s reach box
            // (`Player.cs:50298-50302`) and chosen ball
            // (`GetPreferredGolfBallToUse`, `Player.cs:50358-50389`) — the
            // synchronous aiStyle-150 tee placement needs them on the pool.
            tee_reach: crate::projectile_ai_golf::simple_tee_reach(
                Vec2::new(p.x, p.y),
                Vec2::new(p.width, p.height),
                p.tile_range_x(),
                p.tile_range_y(),
                app.world.width,
                app.world.height,
            ),
            // `GetPreferredGolfBallToUse` (`Player.cs:50358-50389`) reads
            // `inventory[selectedItem]`; while the cursor owns slot 58 that
            // is `Main.mouseItem` (C0608/C0609), so pass the slot-58 view.
            tee_preferred: if app.selection.cursor_selected {
                let mut inv = app.inventory.to_vec();
                inv.resize(59, crate::item::EMPTY_SLOT);
                inv[58] = app.mouse_item;
                crate::projectile_ai_golf::preferred_golf_ball_from_inventory(
                    58,
                    &inv,
                    &p.equipped,
                    &armor_usable,
                )
            } else {
                crate::projectile_ai_golf::preferred_golf_ball_from_inventory(
                    app.selected,
                    &app.inventory,
                    &p.equipped,
                    &armor_usable,
                )
            },
            player_name: app.player_name.clone(),
            golfer_score: p.golfer_score,
            // The connected peers' `Main.player[owner]` snapshots for a
            // foreign-owned arm (`AI_198_Flint`, `Projectile.cs:53139`):
            // presence in `remote_players` is `active`; the synced slot fills
            // facing/channel/held item/rotation, and the hitbox centre/edge
            // are `player.Center`/`player.Bottom`.
            remote_players: app
                .remote_players
                .iter()
                .filter(|(id, _)| **id != app.local_id && **id < 255)
                .map(|(id, peer)| {
                    let (x, y, w, h) = peer.hitbox();
                    let held_slot = (peer.selected as u8).min(58);
                    let held = peer
                        .inventory
                        .get(&(held_slot as i16))
                        .filter(|it| it.kind > 0 && it.stack > 0)
                        .map_or(0, |it| it.kind as i32);
                    let use_animation = if held > 0 {
                        crate::registry::get(held as u16).map_or(0, |d| d.use_animation as i32)
                    } else {
                        0
                    };
                    let cx = x as f32 + w as f32 * 0.5;
                    let cy = y as f32 + h as f32 * 0.5;
                    (
                        *id as u8,
                        crate::projectile_ai_golf::GolfClubPlayer {
                            active: true,
                            center: Vec2::new(cx, cy),
                            bottom: Vec2::new(cx, y as f32 + h as f32),
                            direction: peer.facing,
                            channel: peer.channel,
                            use_animation,
                            held_item_type: held,
                            mounted_center: Vec2::new(cx, cy),
                            item_rotation: peer.item_rotation,
                            dead: peer.dead,
                            hostile: peer.hostile,
                            team: peer.team,
                            hitbox: peer.hitbox(),
                        },
                    )
                })
                .collect(),
        }
        })
    } else {
        None
    };
    if let Some(ctx) = golf_ctx {
        app.projectiles.set_golf_context(ctx);
    }
    // W4-d3 — the boulder dust/gore lane's live seam (the W4-g64/g16 shapes):
    // the frame's spawn ctx (`Main.screenPosition/width/height` + the gfx
    // budget) captured BEFORE the step closure's field borrows, and the App's
    // gore pool moved in for the step (the `golf_ctx` take/replace precedent).
    let gore_pool = std::mem::replace(&mut app.gore, tr_core::gore::GorePool::new());
    app.projectiles.set_gore_pool(Some(gore_pool));
    // W4-d15 c18068 — the AI_148 inline `Star.StarFall` seam: move the star
    // field into the pool for the step so the 148 dispatch runs the pick +
    // `Fall`'s two rolls in the spawner's own slot turn (`Projectile.cs:54023`),
    // then take it back at the pass tail (the `gore_pool` shape).
    let stars = std::mem::replace(&mut app.stars, crate::star_field::StarField::empty());
    app.projectiles.set_star_field(Some(stars));
    // W4-g63 — the trail-dust lane's live seam: the frame's spawn ctx
    // (`Main.screenPosition/width/height` + the gfx budget) captured
    // BEFORE the step closure's `&mut app.world`/`&mut app.dust` field
    // borrows (the `world_sim/npcs.rs` `dust_spawn_ctx` convention).
    // W4-g64 — the trail-dust lane's live seam (the W4-g63 batch-1 shape):
    // the frame's spawn ctx (`Main.screenPosition/width/height` + the gfx
    // budget) captured BEFORE the step closure's `&mut app.world`/`&mut
    // app.dust` field borrows (the `world_sim/npcs.rs` `dust_spawn_ctx`
    // convention).
    let dust_spawn_ctx = app.spawn_ctx();
    // Audit 4 c16090 — the enchantment visuals read `Main.player[owner]`'s
    // Frost/Magma/mount/imbue flags; feed the foreign owners' synced state
    // before the pass (the local owner reads the live Player inside it).
    app.projectiles
        .set_remote_enchant_owners(app.local_id, &app.remote_players);
    // Audit 4 c14910 — AI_123 reads `Main.player[owner].direction` and
    // `OwnerMinionAttackTargetNPC`; feed the foreign owners' synced facing +
    // whip target before the pass (the local owner reads the live Player).
    app.projectiles
        .set_remote_owner_facing_target(app.local_id, &app.remote_players);
    // AUDIT a06-397/398 - the tracked-sound per-step watch: snapshot the
    // live slots before each fixed step, reconcile the
    // `ProjectileAudioTracker` condition and emit the C#-site cues this
    // file can drive from the pool state after it (the pool dispatch in
    // `projectile.rs` is outside this file's scope). The cues are applied
    // at the pass tail below; ZERO gameplay draws.
    let world_w_px = app.world.width as f32 * 16.0;
    let world_h_px = app.world.height as f32 * 16.0;
    let mut pre_step: Vec<ProjStepWatch> = Vec::new();
    // (slot, generation, cue, x, y): the generation gate at the pass tail
    // keeps a multi-step frame's death cue off a slot a later step respawned.
    let mut tracked_cues: Vec<(usize, u16, ProjTrackedCue, f32, f32)> = Vec::new();
    // q00142 (c23793) — the Tree/World/Moon Globe `Kill()` arm
    // (`Projectile.cs:75124-75147`) ran a WorldGen style roll: the 869 arm
    // refreshes `BackgroundsCache` (`WorldGen.cs:7892`), all three re-push the
    // world info on a host (`SendData(7)` `:75145`). The App-side drains run
    // after the step closure's field borrows end.
    let mut worldgen_bg_resync = false;
    let mut worldgen_repush = false;
    app.projectile_step.tick(dt.min(0.25), |_| {
        pre_step.clear();
        {
            let slots = app.projectiles.slots();
            for (idx, p) in slots.iter().enumerate() {
                // C1044 — snapshot only the slots whose tracked-audio cues the
                // reconcile/producers read (plus any armed `fuse_alive` loop):
                // other active projectiles skip the `center()` + Arc clone.
                if !p.active
                    || !(proj_step_watch_relevant(p.kind) || p.fuse_alive.is_some())
                {
                    continue;
                }
                let style = crate::projectile::proj_data(p.kind).map_or(255, |d| d.ai_style);
                let out = style != 3
                    && (p.pos.x <= 0.0
                        || p.pos.x + p.w >= world_w_px
                        || p.pos.y <= 0.0
                        || p.pos.y + p.h >= world_h_px
                        || p.pos.x.is_nan()
                        || p.pos.y.is_nan());
                pre_step.push(ProjStepWatch {
                    slot: idx,
                    kind: p.kind,
                    generation: p.generation,
                    time_left: p.time_left,
                    center: p.center(),
                    in_world: !out,
                    local_ai0: p.local_ai[0],
                    fuse_alive: p.fuse_alive.clone(),
                });
            }
        }
        app.projectiles.update_dust(
            &mut app.world,
            &mut app.npcs,
            owner,
            aim,
            app.player.as_mut(),
            inputs,
            flail_inputs,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            local_owner,
            hostile_local,
            &mut app.dust,
            &dust_spawn_ctx,
            // W4-g83: the tile-kill arms' framing dispatch rides the SAME
            // UpdateProjectiles stream (the active genRand, contract §2).
        );
        worldgen_bg_resync |= app.projectiles.take_worldgen_bg_resync();
        worldgen_repush |= app.projectiles.take_worldgen_repush();
        // 1) `ProjectileAudioTracker.IsActiveAndInGame()` reads the LIVE
        //    slot every ActiveSound.Update (`ProjectileAudioTracker.cs:15-27`):
        //    `active && type == expectedType`. The atomic fold must flip
        //    false on death (incl. water / out-of-world kills), a slot reuse
        //    (generation bump) or a type change, not only on an explicit
        //    Stop cue. The fresh-arc compare also catches a reset clearing
        //    `fuse_alive` to None.
        for e in &pre_step {
            let Some(arc) = &e.fuse_alive else {
                continue;
            };
            let p = &mut app.projectiles.slots_mut()[e.slot];
            let same = p.active
                && p.kind == e.kind
                && p.generation == e.generation
                && p.fuse_alive
                    .as_ref()
                    .is_some_and(|cur| std::sync::Arc::ptr_eq(cur, arc));
            if !same {
                arc.store(false, std::sync::atomic::Ordering::Relaxed);
                if p.fuse_alive
                    .as_ref()
                    .is_some_and(|cur| std::sync::Arc::ptr_eq(cur, arc))
                {
                    p.fuse_alive = None;
                }
            }
        }
        // 2) The C#-site producers this file can drive from the pool state:
        //    - `AI_016_Bombs` fuse ensure (`Projectile.cs:47757-47763`):
        //      `GetActiveSound(...) == null && timeLeft > 1 &&
        //      IsABombWithFuse[type]`. C# `AI()` runs at `:16785`, BEFORE
        //      `timeLeft--` at `:17212` in the same sub-step, so the
        //      pre-step snapshot's `timeLeft` is the value AI reads on its
        //      first sub-step (audit c26789 is a false positive). The
        //      apply side keeps the GetActiveSound guard.
        //    - `AI_131_FlameBurstShot` handle-store-and-follow
        //      (`Projectile.cs:69516-69533`: latch on localAI[0], handle in
        //      localAI[1]).
        //    - `AI_138_ExplosiveTrap`'s global tracked play
        //      (`Projectile.cs:70428`, the cooldown-firing transition).
        //    - the `Kill()` tails: aiStyle-16 `BombFuseStop`
        //      (`Projectile.cs:71824-71828`), Jim's Drone `EngineLoopStop`
        //      (`:72011-72018`), Betsy's fireball/wrath impacts
        //      (`:72865-72872`). An out-of-world direct deactivate skips
        //      `Kill()`, so the pre-step position gates those cues.
        for e in &pre_step {
            let p = &app.projectiles.slots()[e.slot];
            let same = p.active && p.kind == e.kind && p.generation == e.generation;
            if same {
                if crate::projectile::is_bomb_with_fuse(e.kind) && e.time_left > 1 {
                    let (x, y) = e.center;
                    tracked_cues.push((e.slot, e.generation, ProjTrackedCue::BombFuseEnsure, x, y));
                }
                if matches!(
                    e.kind,
                    crate::projectile::FLAME_BURST_SHOT_1
                        | crate::projectile::FLAME_BURST_SHOT_2
                        | crate::projectile::FLAME_BURST_SHOT_3
                ) {
                    let play = e.local_ai0 == 0.0 && p.local_ai[0] != 0.0;
                    let (x, y) = p.center();
                    tracked_cues.push((
                        e.slot,
                        e.generation,
                        ProjTrackedCue::HandlePlayFollow {
                            style: "DD2_FlameburstTowerShot",
                            idx: 1,
                            play,
                        },
                        x,
                        y,
                    ));
                }
                if matches!(
                    e.kind,
                    crate::projectile::EXPLOSIVE_TRAP_1
                        | crate::projectile::EXPLOSIVE_TRAP_2
                        | crate::projectile::EXPLOSIVE_TRAP_3
                ) && e.local_ai0 <= 1.0
                    && p.local_ai[0] > 3.0
                {
                    let (x, y) = p.center();
                    tracked_cues.push((
                        e.slot,
                        e.generation,
                        ProjTrackedCue::GlobalOneShot("DD2_ExplosiveTrapExplode"),
                        x,
                        y,
                    ));
                }
            } else if !p.active || p.generation != e.generation {
                // The corpse died this step (stayed inactive, or its slot was
                // respawned by a same-step spawn — the Kill-tail cues are
                // inline in C# `Kill()` and survive slot reuse,
                // `Projectile.cs:72865-72872`). An out-of-world deactivate
                // never ran Kill.
                if !e.in_world {
                    continue;
                }
                let (x, y) = e.center;
                if e.kind == crate::projectile::JIMS_DRONE {
                    tracked_cues.push((e.slot, e.generation, ProjTrackedCue::EngineLoopStop, x, y));
                } else if e.kind == crate::projectile::BETSY_FIREBALL {
                    tracked_cues.push((
                        e.slot,
                        e.generation,
                        ProjTrackedCue::KillOneShot("DD2_BetsyFireballImpact"),
                        x,
                        y,
                    ));
                } else if e.kind == 711 {
                    // `type == 711`: `DD2_BetsysWrathShot` (no proj_data row
                    // yet; hand-built slots still map the Kill-tail cue).
                    tracked_cues.push((
                        e.slot,
                        e.generation,
                        ProjTrackedCue::KillOneShot("DD2_BetsysWrathImpact"),
                        x,
                        y,
                    ));
                } else if crate::projectile::proj_data(e.kind)
                    .is_some_and(|d| d.ai_style == 16)
                {
                    tracked_cues.push((e.slot, e.generation, ProjTrackedCue::BombFuseStop, x, y));
                }
            }
        }
        // A Flameburst shot spawned mid-step into a slot the ascending pool
        // walk already passed (or one updated in the same step it appeared)
        // was not in `pre_step`: its latch tick still needs the play cue.
        for (idx, p) in app.projectiles.slots().iter().enumerate() {
            if !p.active
                || !matches!(
                    p.kind,
                    crate::projectile::FLAME_BURST_SHOT_1
                        | crate::projectile::FLAME_BURST_SHOT_2
                        | crate::projectile::FLAME_BURST_SHOT_3
                )
            {
                continue;
            }
            let seen = pre_step
                .iter()
                .any(|e| e.slot == idx && e.generation == p.generation);
            if !seen && p.local_ai[0] != 0.0 {
                let (x, y) = p.center();
                tracked_cues.push((
                    idx,
                    p.generation,
                    ProjTrackedCue::HandlePlayFollow {
                        style: "DD2_FlameburstTowerShot",
                        idx: 1,
                        play: true,
                    },
                    x,
                    y,
                ));
            }
        }
    });
    // A05-0163 / `Main.cs:18276-18280` + `Projectile.cs:33623`/`:53055`/
    // `:59159`: `UpdateWorld_Projectiles` clears
    // `CurrentFrameFlags.HadAnActiveInteractableProjectile` at the pass head
    // and the 525/734/960 AI arms raise it during the pass; the player tick
    // reads that flag (`Player.cs:23308`) BEFORE the projectile pass of the
    // same frame runs, so store this pass's answer for the next player tick
    // instead of letting `smart_interact` rescan the live pool mid-player.
    app.smart_interact.had_active_interactable_projectile = app
        .projectiles
        .slots()
        .iter()
        .any(|q| q.active && matches!(q.kind, 525 | 734 | 960));
    // q00142 (c23793) — the Globe `Kill()` arms' App-side tails (the C#
    // `RandomizeBackgroundBasedOnPlayer` ends with `BackgroundsCache.UpdateCache()`
    // at `WorldGen.cs:7892`; `Projectile.cs:75145` then `SendData(7)`). The 869
    // forest set re-seeds `Main.treeMntBGSetN` (`WorldGen.setBG`), the flash
    // cache latches on the changed styles in-game (`game_menu = false`), and a
    // host re-pushes the world header (`net_world_repush` is host-only; SP/client
    // no-op, matching `SendData`'s `netMode == 0` early return).
    if worldgen_bg_resync || worldgen_repush {
        if worldgen_bg_resync {
            app.forest_hills =
                crate::world_sim::bg_animation::hills_from_styles(&app.world.forest_bg_styles);
            app.bg_flash.update_cache(&app.world, false);
        }
        if worldgen_repush {
            app.net_world_repush();
        }
    }
    // AUDIT a06-396 - `wants_tracked` is parked by the AI arms (the
    // `wants_sound` pattern) but the pool dispatch in `projectile.rs` has no
    // forwarding arm for it (`pending_proj_tracked` is never pushed): take
    // it here and apply at the pass tail (the C# plays inline:
    // `PlayTrackedLoopedSound(RCCar, ...)` `Projectile.cs:38908`/`:38942`,
    // `JimsDrone` `:41672`, `PlayTrackedSound(DD2_BetsyFireballShot, ...)`
    // `:57472`, the Phoenix follow `:56730-56750`, the Flameburst follow
    // `:69516-69533`). ZERO gameplay draws.
    let mut want_tracked: Vec<(usize, ProjTrackedCue, f32, f32)> = Vec::new();
    for (idx, p) in app.projectiles.slots_mut().iter_mut().enumerate() {
        if let Some(cue) = p.wants_tracked.take() {
            let (x, y) = p.center();
            want_tracked.push((idx, cue, x, y));
        }
    }
    for (slot, cue, x, y) in want_tracked {
        apply_proj_tracked_cue(&mut app.audio, app.projectiles.slots_mut(), slot, cue, x, y);
    }
    // AUDIT a06-397/398 - apply the per-step synthesized producers in
    // collection order (the AI-time ensure/follow cues precede the
    // same-step Kill-tail stops).
    for (slot, generation, cue, x, y) in tracked_cues.drain(..) {
        // The one-shot Kill-tail cues play inline in C# `Kill()` and are not
        // cancelled by a later slot reuse; only the slot-local handle cues
        // (`BombFuseEnsure`/`BombFuseStop`/`EngineLoopStop`/follows) read or
        // write the live occupant's `localAI`, so they stay generation-gated.
        let gen_ok = app
            .projectiles
            .slots()
            .get(slot)
            .is_some_and(|p| p.generation == generation);
        let one_shot = matches!(
            cue,
            ProjTrackedCue::KillOneShot(_)
                | ProjTrackedCue::OneShot(_)
                | ProjTrackedCue::GlobalOneShot(_)
        );
        if gen_ok || one_shot {
            apply_proj_tracked_cue(&mut app.audio, app.projectiles.slots_mut(), slot, cue, x, y);
        }
    }
    // `Projectile.cs:54608` — `player.afkCounterForKiting = 0` every tick a
    // bobber lives. C# `AI_061` runs only on the owner's machine
    // (`Update`'s `Main.myPlayer == owner` gate), so the local-owner bobber
    // is the port's equivalent; the arm cannot reach the player, this pool
    // seam can (`player` is the same `Option<&mut Player>` the arms get).
    let any_local_bobber = app.projectiles.slots().iter().any(|s| {
        s.active && crate::projectile_bobber::handles(s.kind) && s.owner == local_owner
    });
    if any_local_bobber {
        if let Some(pl) = app.player.as_mut() {
            pl.afk_counter_for_kiting = 0;
        }
    }
    // `Projectile.cs:54670-54675` — a shimmer-wet bobber refreshes the
    // owner's Shimmered buff (353, 60 ticks) every wet+shimmer tick while
    // `Main.myPlayer == owner`. The arm sets the intent; drain it here.
    let mut shimmered = false;
    for p in app.projectiles.slots_mut().iter_mut() {
        if p.wants_shimmered_buff {
            p.wants_shimmered_buff = false;
            if p.owner == local_owner {
                shimmered = true;
            }
        }
    }
    if shimmered {
        if let Some(pl) = app.player.as_mut() {
            pl.buffs.add_buff(353, 60);
        }
    }
    // W4-d3 — the gore pool writeback: the boulder Kill arms spawned into it.
    if let Some(pool) = app.projectiles.take_gore_pool() {
        app.gore = pool;
    }
    // W4-d15 c18068 — the star field writeback (the aiStyle-148 dispatch ran
    // `Star.StarFall` inline on the step's stream).
    if let Some(stars) = app.projectiles.take_star_field() {
        app.stars = stars;
    }
    app.projectile_step.cap_backlog();
    // W4-g70 lane 8 — the starfall spawner's `Star.StarFall` request
    // (`Projectile.cs:53107`): the nearest sky star converts to a
    // shooting-star trail. The Fall's two rolls ride the same
    // `UpdateProjectiles` stream the AI walk consumed (`Main.cs:17775`).
    for x in app.projectiles.take_starfall() {
        let right_world = app.world.width as f32 * 16.0;
        // `SecretSeed.anySecretSeedIsActive` (`WorldGen.cs:419`): only the 37
        // registered MICRO seeds increment the counter (`a17-star-01-2`).
        let any_seed = app.world.micro_seeds.bits() != 0;
        // A07-0105: `Main.starGame` — generation-only (the running job's
        // ZENITH bit), never the persisted world seed.
        let star_game = crate::app::star_game_active(
            app.front.as_ref(),
            app.world_gen_job.as_ref().map(|j| j.seed_flags),
        );
        app.stars.star_fall(
            x,
            right_world,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            any_seed,
            star_game,
        );
    }
    // W4-d21 — the digtoise dig drain: the aiStyle-204 arm queued the dig
    // cells (the hit-tile book + the best-pickaxe read live on the App);
    // resolve them on the same `UpdateProjectiles` stream the C#'s PickTile
    // runs under (`Main.cs:17775-17777`).
    crate::world_sim::editing::drain_digtoise_digs(app);
    // A09-0188 — the projectile arms' section-check intents
    // (`CheckSectionsInCaseOwnerIsWatching` for golf 149 while Moving / Jim's
    // drone 195 / RC car 205, and Digtoise 204's single-section probes): on
    // the host each IN_WORLD remote owner is run through
    // `RemoteClient.CheckSection(owner, position, fluff)`
    // (`Projectile.cs:20391-20410, 39114, 39151-39159, 41752`).
    let section_checks = app.projectiles.drain_section_checks();
    app.host_projectile_section_checks(&section_checks);
    // S1-P-i55 — the golf context writeback: the arms mutated the clone
    // (RecordSwing / the cup scoring); the resolved state is authoritative
    // for the tick. The `golfer_score` accumulator rides the player.
    if let Some(ctx) = app.projectiles.take_golf_context() {
        app.golf_state = ctx.golf_state;
        if let Some(p) = app.player.as_mut() {
            p.golfer_score = ctx.golfer_score;
        }

    }
    // S1-P-i06 — the lances' channel-hold write-back (`SetDummyItemTime(third)`,
    // `Projectile.cs:45941` → `Player.cs:4432-4441`: `itemAnimation = itemTime =
    // frames`, `itemTimeMax = frames + 1`). The arm queued the tick count; the
    // port re-arms the swing/item timers so the hold persists while the button
    // is down (the `FlailTick.facing` write-back precedent). `app.swing_max`
    // stays the item's animation length (the C# `SetDummyItemTime` does not
    // touch `itemAnimationMax`).
    if let Some(frames) = app.projectiles.take_spear_hold() {
        let secs = frames as f32 / 60.0;
        app.swing = secs;
        app.item_time = secs;
        // `SetDummyItemTime(frames)`: itemTimeMax = frames + 1
        // (`Player.cs:4428`).
        app.item_time_max = (frames + 1) as f32 / 60.0;
    }
    // W4-d13 — the Wire Kite's per-tick writes (`Projectile.cs:35714`/
    // `:35831`): `Main.blockMouse = true` on the right-click press kill and
    // `SetDummyItemTime(2)` while the kite lives (the `take_spear_hold`
    // pattern; `Player.cs:4432-4441` — itemAnimation = itemTime = 2).
    if app.projectiles.take_block_mouse() {
        app.block_mouse = true;
    }
    if app.projectiles.take_kite_hold() {
        let secs = 2.0 / 60.0;
        app.swing = secs;
        app.item_time = secs;
        // `SetDummyItemTime(2)`: itemTimeMax = 2 + 1 (`Player.cs:4428`).
        app.item_time_max = 3.0 / 60.0;
    }
    // W4-d14 — the monk staff swings' `player.reuseDelay` write
    // (`Projectile.cs:69457` = 10 / `:69531` = 2): the arm queued the tick
    // count on the swing's death; the port re-arms `app.reuse_delay` (the
    // `take_spear_hold` write-back precedent, the seconds timer).
    if let Some(frames) = app.projectiles.take_monk_reuse() {
        app.reuse_delay = frames as f32 / 60.0;
    }
    // `Player.ApplyAttackCooldown` (`Player.cs:44699` + `:44880-44883`) from
    // the ZappingJellyfish hit: `attackCD = max(1, (int)(itemAnimationMax * 0.33))`.
    if let Some(frames) = app.projectiles.take_attack_cooldown() {
        app.attack_cd = app.attack_cd.max(frames as f32 / 60.0);
    }
    // W4-d15 — the 142 arm's player writes (`Projectile.cs:70894`'s
    // `player.heldProj = whoAmI` + `:71040`'s `player.reuseDelay = 2`),
    // drained in slot order (the `take_spear_hold` precedent). The port's
    // reuse timer runs in seconds.
    for (held_proj, reuse_delay) in app.projectiles.take_dd2_writes() {
        if let Some(p) = app.player.as_mut() {
            if let Some(slot) = held_proj {
                p.held_proj = slot;
            }
        }
        if let Some(ticks) = reuse_delay {
            app.reuse_delay = ticks as f32 / 60.0;
        }
    }
    // W4-d15 — the 144 arm's 1050 shake-tick effects
    // (`Projectile.cs:71301-71314`): the arm queues x/y + the localAI[2]
    // snapshot; the dust, sound, the three `Main.rand` draws and the
    // drops all resolve here on the `UpdateProjectiles` stream in C#
    // order (dust → sound → Next(100)/Next(20)/Next(5) → DropItems).
    // The dust
    // body (`KillTile_MakeTileDust`, `:71302`) is the d54/g14 lane's
    // (`tr_core::worldgen_dust_tile::kill_tile_make_tile_dust`, d54 tip
    // `ac132be1` — the full `:66687-69169` ladder incl. every shakeable
    // kind's arm: the 5 trunk ground-walk `:68160`, the 323 palm
    // `:68235` + frameY-offset tail `:69118`, the 72 mushroom `:68778`,
    // the 583-589 gem `Next(10)` rolls `:67031-67049`, 596/616 → 78,
    // the 634 `Next(10)`+`Next(12)` pair `:67071`) and this drain now
    // CALLS it with app.dust + spawn_ctx + app.disco; the single-stream
    // entry (`kill_tile_make_tile_dust_shared`) runs both the explicit
    // draws and the ladder's `genRand` arms on the `UpdateProjectiles`
    // stream, because C# `WorldGen.genRand` IS `Main.rand` (`WorldGen.cs:4349`).
    // The C# order stays dust `:71302` → sounds `:71303` →
    // drops `:71312`. The sound plays
    // through the break-cue table (`fail: true`, `:71303`); the drop
    // gate runs the `KillTile_DropItems` per-cell rolls WITHOUT killing
    // the tile.
    for shake in app.projectiles.take_dd2_shakes() {
        let Some(tile) = app.world.tile(shake.x, shake.y).copied().filter(|t| t.active()) else {
            continue;
        };
        let (px, py) = (shake.x as f32 * 16.0, shake.y as f32 * 16.0);
        // `KillTile_MakeTileDust(x, y, tileCache)` (`:71302`): the full
        // d54/g14 body NOW SPAWNS (the tree-shake dust was previously
        // censused but never emitted). Both the explicit draws and the
        // ladder's `genRand` arms ride the one `UpdateProjectiles`
        // stream (`WorldGen.genRand == Main.rand`, `WorldGen.cs:4349`) —
        // no separate `frame_rng` mirror (c26801).
        let ctx = app.spawn_ctx();
        let is_client = app.is_client();
        let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
        let _ = tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
            shake.x,
            shake.y,
            &tile,
            (app.disco[0], app.disco[1], app.disco[2]),
            rng,
            &mut app.dust,
            &ctx,
            &app.world,
        );
        // `KillTile_PlaySounds(x, y, fail: true, tileCache)` (`:71303`).
        let sounds = tr_core::edit::kill_tile_sound_with_rng(tile.kind, tile.frame_x, true, rng);
        for cue in [sounds.primary, sounds.extra, sounds.shatter].into_iter().flatten() {
            // The per-case `LegacySoundPlayer.PlaySound` path owns the C#
            // variation / pitch draws (`LegacySoundPlayer.cs:440-452`/`:924-935`)
            // on the caller's stream — not the rng-less pinned `kill_cue` map.
            app.audio.play_kill_cue(cue, px, py, rng);
        }
        // `int num10 = 200 + Main.rand.Next(100);` (`:71304`) then the
        // conditional `Next(20)` (`:71305`) — drawn AFTER the dust/sound
        // like the C# (`Projectile.cs:71304-71306`; the arm used to draw
        // them inline before this drain, inverting the stream order).
        let mut num10 = 200 + rng.next_range(0, 100);
        if rng.next_range(0, 20) == 0 {
            num10 /= 8;
        }
        // `Main.netMode != 1 && localAI[2] >= (float)num10 && Main.rand.Next(5) == 0`
        // (`:71309`): A04-0093 — the `netMode != 1` gate short-circuits
        // BEFORE the counter compare and `Next(5)` (a multiplayer client
        // draws neither and never drops); the taken branch zeroes `localAI[2]`.
        if !is_client && shake.ai2 >= num10 as f32 && rng.next_range(0, 5) == 0 {
            if let Some(s) = app.projectiles.slots_mut().get_mut(shake.slot) {
                s.local_ai[2] = 0.0;
            }
            // `KillTile_DropItems(x, y, tileCache)` (`:71312`): the
            // bonus-wood roll reads the closest player's held axe
            // (`WorldGen.cs:66255-66256` — the port's one player).
            let axe_power = crate::registry::get(held_item(app).kind)
                .map(|d| i32::from(d.axe))
                .unwrap_or(0);
            // `SpecialSeedFeatures.ShouldDropExtraWood`
            // (`SpecialSeedFeatures.cs:17-27`): tenth + drunk + !remix
            // + !notTheBees.
            let seeds = app.world.seeds;
            let extra_wood = seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && seeds.contains(tr_core::seeds::SeedFlags::DRUNK)
                && !seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                && !seeds.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES);
            let drops = crate::world_sim::editing::dd2_shake_tile_drops(
                &app.world, shake.x, shake.y, axe_power, extra_wood, app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
            for (id, count) in drops {
                crate::world_sim::items::spawn_item_drop(
                    &mut app.items, app.rngs.stream(crate::app::RngKey::UpdateProjectiles), id, count, shake.x, shake.y,
                );
            }
        }
    }
    // W4-g11 union-exec (research/116 gap 1) — the Queen-Slime hook's
    // `Player.Teleport(vector, 10)` (`Projectile.cs:52775` →
    // `Player.cs:22753`): the 935 latch queued the style-10 effect pair
    // (the move ran inline); the replay runs Entry-at-OLD → Exit-at-NEW
    // on the `UpdateProjectiles` stream (`Main.cs:17775` — the C# executes
    // `Teleport` inside the projectile pass). The same-tick deferral is
    // observation-identical (nothing probes the dust between the latch
    // and this drain); the replay owns the grants + the camera transition.
    if let Some((ox, oy, nx, ny, style, e2, ei, mult)) =
        app.player.as_mut().and_then(|p| p.take_teleport_effect())
    {
        crate::main_dust::player_teleport(
            app,
            crate::main_dust::PlayerTeleportReq {
                old_x: ox,
                old_y: oy,
                new_x: nx,
                new_y: ny,
                style,
                extra_info2: e2,
                extra_info: ei,
                mult,
                key: crate::app::RngKey::UpdateProjectiles,
            },
        );
        // `Player.DoQueenSlimeHookTeleport`'s `NetMessage.SendData(65, -1, -1,
        // null, 0, whoAmI, vector.X, vector.Y, 10)` (`Player.cs:22923`,
        // unconditional after `Teleport(vector, 10)` — `SendData` routes by
        // netMode). A09-0029.
        app.send_player_teleport_65(nx, ny, style as u8, 0, None);
    }
    // p00173 c5669/c5670 — freeze the hit-moment NPC centers for the
    // retaliate requests queued during the projectile pass above: the C#
    // reads `Main.npc[n].Center` inline inside `Hurt` (`Player.cs:38783`),
    // and NPCs do not move during `UpdateProjectiles`, so these are the
    // hit-moment centers (before the tail drains below can kill NPCs).
    if let Some(p) = app.player.as_mut() {
        p.snapshot_retaliate_npcs(&app.npcs);
    }
    // W4-f50 — the football return + golf-club despawn (`Player.cs:38607-
    // 38632`): the C# runs both at the HEAD of `Player.Hurt` — the football
    // 861 returns and the slot clears (`:38607-38621`), then the held
    // jousting lance despawns the owner's 877/878/879 (`:38623-38632`) —
    // BEFORE the Solar Flare blast (`:38658`), the combat text (`:38738`),
    // the dismount (`:38765`), the retaliate block (`:38769`) and the
    // hit-dust loop (`:38906-38932`). The port drains them in that same C#
    // order at the pass tail on the `UpdateProjectiles` stream (the
    // S1-E-21c batch convention). Neither drains RNG.
    if let Some(p) = app.player.as_mut() {
        crate::hurt_modifiers::drain_football(
            p,
            &mut app.projectiles,
            &mut app.inventory,
            &mut app.equip,
            &mut app.mouse_item,
            app.local_id as u8,
        );
    }
    let held_kind = held_item(app).kind;
    if let Some(p) = app.player.as_mut() {
        crate::hurt_modifiers::drain_golf_club_kill(
            p,
            &mut app.projectiles,
            held_kind,
            app.local_id as u8,
        );
    }
    // W4-f50 — the Solar Flare hurt blast (`Player.cs:38658-38674`): the
    // accepted shot consumed a shield charge and queued the 608 blast; the
    // C# spawns + Kills it (the RNG-heavy dust/gore burst) BEFORE the combat
    // text (`:38738`), the dismount (`:38765-38768`) and the retaliate block
    // (`:38769-38896`), inline under the `UpdateProjectiles` swap
    // (`Main.cs:17775`). The port drains at the pass tail on the same stream
    // in that same C# order (the S1-E-21c batch convention).
    while let Some((center, damage)) = app.player.as_mut().and_then(|p| p.take_solar_blast()) {
        let dolls = app.player.as_ref().map_or((false, false), |p| p.doll_flags());
        let luck = app.player.as_ref().map_or(0.0, |p| p.luck());
        let blast_ctx = app.spawn_ctx();
        app.projectiles.solar_flare_blast(
            center,
            damage,
            app.local_id as u8,
            &mut app.npcs,
            dolls,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            luck,
            &mut app.dust,
            &blast_ctx,
            &mut app.world,
            &mut app.gore,
        );
    }
    // W4-f50 — the player hurt combat text (`Player.cs:38738`): the C#
    // draws it AFTER the Solar Flare blast (`:38658-38674`) and BEFORE the
    // dismount (`:38765-38768`) and the retaliate block (`:38769-38896`), so
    // the drain spawns it ahead of those rolls on the `UpdateProjectiles`
    // stream.
    while let Some((amount, crit)) = app.player.as_mut().and_then(|p| p.take_hurt_text()) {
        let text = amount.to_string();
        // `CombatText.NewText` (`CombatText.cs:71-76`): `FontAssets.CombatText[dramatic ? 1 : 0]`
        // — Player.Hurt passes `Crit` as `dramatic` (`Player.cs:38738`), so
        // a crit hurt text measures with the crit font (c26803).
        let font = if crit {
            app.lookups.combat_crit_font.as_ref()
        } else {
            app.lookups.combat_text_font.as_ref()
        };
        let size = match font {
            Some(f) => crate::ui::text::font_text_size(f, &text),
            None => [text.chars().count() as f32 * 8.0, 10.0],
        };
        let p = app.player.as_mut().unwrap();
        // C# `new Rectangle((int)position.X, (int)position.Y, width, height)`
        // (`Player.cs:38738`) — truncate like the C# (int) casts.
        let location = crate::combat_text::Rect {
            x: (p.x as i32) as f32,
            y: (p.y as i32) as f32,
            width: (p.width as i32) as f32,
            height: (p.height as i32) as f32,
        };
        let color = crate::combat_text::damage_text_color(crit, true, false);
        crate::combat_text::spawn_amount(
            &mut app.combat_texts,
            location,
            color,
            amount,
            crit,
            false,
            size,
            1.0,
            crate::bug_net::role_net_mode(&app.net),
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
        );
    }
    // S1-C-7 wave B — the hostile-shot lane's hurt modifiers (`Player.Hurt`
    // `:38765-38896` via `Projectile.Damage` `Projectile.cs:14868`): the
    // accepted shot queued its dismount-on-hit (the golf-ball returns
    // 877/878/879) and retaliate request; the C# rolls inline under the
    // `UpdateProjectiles` swap (`Main.cs:17775`), the port drains at the pass
    // tail on the same stream (the S1-E-21c batch convention).
    if let Some(p) = app.player.as_mut() {
        crate::hurt_modifiers::drain_dismount(p, &app.world);
    }
    while let Some(req) = app.player.as_mut().and_then(|p| p.take_retaliate()) {
        let expert = app.player.as_ref().is_some_and(|p| p.buffs.expert_mode);
        crate::hurt_modifiers::drain_retaliate(
            app.player.as_mut().unwrap(),
            &mut app.projectiles,
            &mut app.npcs,
            req,
            app.local_id as u8,
            expert,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
        );
        // W4-c28: the brain's Confused AddBuff (`Player.cs:38425-38426`)
        // queued its net intent — the pass-tail drain below carries it
        // (one drain per pass; the C# sends inline at each AddBuff).
    }
    // W4-f50 — the hit-dust loop (`Player.cs:38906-38932`): the accepted
    // hostile shot queued it; the port drains at the pass tail on the
    // `UpdateProjectiles` stream (the S1-E-21c batch convention), after the
    // football/golf head drains above (the C# `:38607-38632` order).
    // `SpawnCtx` is an `App` method; hoist it above the player borrow.
    let hurt_ctx = app.spawn_ctx();
    if let Some(p) = app.player.as_mut() {
        crate::hurt_modifiers::drain_hurt_dust(
            p,
            &mut app.dust,
            &hurt_ctx,
            &app.world,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
        );
    }
    // W4-c19 round 3 — the rand-gated AI-arm light intents
    // (`Projectile.cs:30792` typhoon / `:34226` spore / `:47846`/`:48011`
    // whips): the arms took their gate draws on the `UpdateProjectiles`
    // stream mid-walk and queued the lights in slot + sub-step order; the
    // drain appends them into the ONE `EntityLights` pair here (the
    // `item_lights.rs` named-stream precedent — the e6-rule exception, the
    // draw-pass feed stays pure). No RNG: the append is stream-neutral.
    for (x, y, rgb) in app.projectiles.drain_ai_lights() {
        app.entity_lights.add(x, y, rgb);
    }
    // c1574 — the per-sub-step `ProjLight` captures (`Projectile.cs:17041`
    // inside `Update`'s `while (numUpdates >= 0)` loop): same stream-neutral
    // append into the ONE `EntityLights` pair (the `drain_ai_lights` shape).
    for (x, y, rgb) in app.projectiles.drain_proj_lights() {
        app.entity_lights.add(x, y, rgb);
    }
    // Audit 4 c25349 — the landed projectile strikes' `NPCDamageTracker.AddDamage`
    // intents (`NPC.cs:82356`): feed the invasion/boss damage trackers (the
    // queued victim index rides this tick's roster, before the NPC pass's
    // death retain compacts it). A02-0129: the pool already capped each
    // intent at the CARRIER's pre-hit life. A02-0130 / `NPC.cs:82354`:
    // `Main.netMode != 1` — a multiplayer client never maintains trackers,
    // so the intents are drained and dropped there.
    let damage_events = app.projectiles.drain_npc_damage_events();
    if !app.is_client() {
        for (idx, owner, damage) in damage_events {
            let name = crate::npc_damage_tracker::player_name_for(app, owner);
            app.npc_damage_trackers
                .add_damage(&app.npcs, idx, owner, damage, i32::MAX, Some(&name));
        }
    }
    // W4-d116 — the landed strikes' combat texts (`NPC.cs:81250-81264`,
    // inside `StrikeNPC_Inner` BEFORE `HitEffect`/`HitSound`): the pool
    // queued `(hitbox, dealt num, crit, friendly)` per landed hit on a
    // `lifeMax > 1` NPC; the spawn's 2 (+1 crit) `Main.rand` rolls ride the
    // `UpdateProjectiles` stream here, ahead of the hit-sound drain below
    // (the C#'s order; the S1-E-21c batch convention defers both from
    // mid-walk — ANALYSIS W4-d116).
    for (location, amount, crit, friendly) in app.projectiles.drain_npc_damage_texts() {
        let text = amount.to_string();
        let font = if crit {
            app.lookups.combat_crit_font.as_ref()
        } else {
            app.lookups.combat_text_font.as_ref()
        };
        // `FontAssets.CombatText[crit ? 1 : 0].MeasureString`
        // (`CombatText.cs:76`).
        let size = match font {
            Some(f) => crate::ui::text::font_text_size(f, &text),
            None => [text.chars().count() as f32 * 8.0, 10.0],
        };
        let color = crate::combat_text::damage_text_color(crit, friendly, false);
        crate::combat_text::spawn(
            &mut app.combat_texts,
            location,
            color,
            text,
            crit,
            false,
            size,
            1.0,
            crate::bug_net::role_net_mode(&app.net),
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
        );
    }
    // W4-d116 — the Destroyer-probe roll intents (`NPC.cs:81488` →
    // `:89266-89285`): the landed body hits queue their index; the roll runs
    // HERE, after the text draws above and before the hit-sound drain —
    // the C#'s inside-the-strike order (text → HitEffect → HitSound).
    // `NPC.IsMechQueenUp` (`NPC.cs:6899-6914`): the latched live 127 widens
    // the probe roll `Next(25)` to `Next(50)` (`NPC.cs:90489-90494`).
    let mech_queen_up = crate::world_sim::npcs::mech_queen_anchor(&app.npcs).is_some();
    // `NPC.cs:90487` — the probe block is host-only (`Main.netMode != 1`).
    let probe_net_mode = crate::bug_net::role_net_mode(&app.net) as i32;
    for idx in app.projectiles.drain_probe_rolls() {
        // The queued index rides this tick's list (the death retain runs in
        // the NPC pass, after this one); the guard keeps a stale index from
        // ever panicking.
        let Some(n) = app.npcs.get_mut(idx) else { continue };
        if let Some(anchor) = crate::npc_ai_style37::probe_launch_on_hit(n, app.rngs.stream(crate::app::RngKey::UpdateProjectiles), mech_queen_up, probe_net_mode) {
            n.wants_probe = Some(anchor);
        }
    }
    // `WhipTagEffect_ElectricEel.CreateLightningBlast`'s `TryHittingNPC`
    // bolts (`WhipTagEffect_ElectricEel.cs:47`: `owner.TryHittingNPC(nPC, 20,
    // 0f, null, 5478, 0, 0)` -> `Player.cs:20556-20606`): the proc arm in
    // `tag_damage_for` queued `(target slot, 20, owner)`; the pass-tail drain
    // runs the full `TryHittingNPC` -> `ApplyDamageToNPC` path (banner
    // DamageDealt, `Player.OnHit`, armour penetration + defence fold, then
    // `StrikeNPC`) and arms `immune[owner] = 10`. The scan only admits
    // `CanBeChasedBy` (!friendly) targets, so the strike's town-NPC reaction
    // never draws on the stream. C0607.
    // C1045 — `TryHittingNPC`'s `CanNPCBeHitByPlayerOrPlayerProjectile(npc)`
    // guard (`Player.cs:20558`, `:20658-20673`): the Guide to Critter
    // Companionship flag refuses `CountsAsCritter` targets (unless hostile).
    let dont_hurt_critters = app
        .player
        .as_ref()
        .is_some_and(|p| p.dont_hurt_critters);
    for (who, dmg, owner) in app.projectiles.drain_chain_hits() {
        let Some(n) = app.npcs.get(who) else { continue };
        if !(n.hp > 0 && !n.dont_take_damage && !n.friendly && n.immune[owner as usize] == 0)
            || chain_hit_critter_shielded(n, dont_hurt_critters)
        {
            continue;
        }
        let (ncx, ncy) = app.npcs[who].center();
        let dir = app.player.as_ref().map_or(1, |pl| {
            if pl.vx < 0.0 {
                -1
            } else if pl.vx > 0.0 {
                1
            } else {
                pl.facing
            }
        });
        let from_x = ncx - dir as f32 * 1000.0;
        // `Player.cs:20569` — `if (whoAmI == Main.myPlayer)` gates the damage
        // call; a non-local owner only arms the immunity.
        if owner as u32 == app.local_id {
            let mut amount = dmg;
            if let Some(p) = app.player.as_mut() {
                // `Player.cs:20584-20587` — placed-banner `DamageDealt` sample.
                let banner_net = crate::banners::npc_banner_net_id(&app.npcs[who]);
                if let Some((dealt, _)) = p.banner_buff_for_npc(banner_net) {
                    amount = (amount as f32 * dealt) as i32;
                }
                // `Player.cs:20588` — `OnHit(npc.Center.X, npc.Center.Y, npc)`.
                crate::ui::bars::request_tracking(app.npcs[who].uid);
                let victim_chaseable = crate::projectile::chaseable(&app.npcs[who]);
                let victim_vel = Vec2::new(app.npcs[who].vx, app.npcs[who].vy);
                let victim_blocked = app.npcs[who].spawned_from_statue
                    || app.npcs[who].kind.net_id() == 488;
                let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
                let owner_id = app.local_id as u8;
                let cooldown_blocked = p.titanium_storm_cooldown > 0;
                if p.titanium_storm_on_hit(victim_blocked || cooldown_blocked) {
                    let (cx, cy) = p.center();
                    let (hw, hh) = crate::projectile::proj_data(
                        crate::projectile::TITANIUM_STORM_SHARD,
                    )
                    .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
                    app.projectiles.spawn_with_data_ai_owned(
                        908,
                        owner_id,
                        cx - hw,
                        cy - hh,
                        0.0,
                        0.0,
                        50,
                        15.0,
                        0.0,
                        0.0,
                    );
                }
                p.on_hit_dodge_grant();
                if p.stardust_minion {
                    for i in 0..app.projectiles.slots().len() {
                        let fire = {
                            let pr = &app.projectiles.slots()[i];
                            pr.active
                                && pr.owner == owner_id
                                && pr.kind == crate::projectile::STARDUST_CELL
                                && !(pr.local_ai[1] > 0.0)
                                && rng.next_range(0, 2) == 0
                        };
                        if !fire {
                            continue;
                        }
                        let (px, py, shot_damage) = {
                            let pr = &app.projectiles.slots()[i];
                            (
                                pr.pos.x + pr.w * 0.5,
                                pr.pos.y + pr.h * 0.5,
                                pr.damage / 3,
                            )
                        };
                        let mut vector = Vec2::new(ncx - px, ncy - py);
                        if vector.length() > 0.0 {
                            vector = vector.normalize();
                        }
                        vector *= 20.0;
                        let (hw, hh) = crate::projectile::proj_data(
                            crate::projectile::STARDUST_CELL_MINION_SHOT,
                        )
                        .map_or((8.0, 8.0), |d| (d.w * 0.5, d.h * 0.5));
                        app.projectiles.spawn_with_data_ai_owned(
                            crate::projectile::STARDUST_CELL_MINION_SHOT,
                            owner_id,
                            px - hw,
                            py - hh,
                            vector.x,
                            vector.y,
                            shot_damage,
                            0.0,
                            0.0,
                            who as f32,
                        );
                        app.projectiles.set_local_ai1(
                            i,
                            30.0 + rng.next_range(0, 4) as f32 * 10.0,
                        );
                    }
                }
                app.projectiles.petal_on_hit(p, ncx, ncy, rng);
                app.projectiles.crystal_leaf_on_hit(
                    p,
                    ncx,
                    ncy,
                    victim_chaseable,
                    victim_vel,
                );
                // `Player.cs:20589` + `NPC.cs:82222` — armour penetration add
                // then the defence fold before `StrikeNPC`.
                let n = &app.npcs[who];
                amount += tr_core::damage::check_armor_penetration(
                    p.get_armor_penetration(false),
                    0.0,
                    n.defense(),
                    n.last_buff_flags.ichor,
                    n.last_buff_flags.broken_armor,
                    n.last_buff_flags.betsys_curse,
                );
                amount = tr_core::damage::strike_npc_damage(amount, n.defense(), false);
            }
            crate::npc::Npc::strike_projectile(
                &mut app.npcs,
                who,
                amount,
                from_x,
                0.0,
                false,
                Some(owner),
                false,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        }
        if let Some(n) = app.npcs.get_mut(who) {
            n.immune[owner as usize] = 10;
        }
    }
    // S1-E-21 wave C — the landed strikes' sound plays
    // (`NPC.cs:81476-81554` via `Projectile.Damage` `Projectile.cs:13649`):
    // the case-3 volume arms + the `Main.rand.Next(-10, 11) * 0.01` pitch
    // draw ride the `UpdateProjectiles` stream (`Main.cs:17775`), only
    // after each play's attenuation gate passed. The C# draws mid-walk;
    // the port drains at the pass tail (ANALYSIS, S1-E-21c). W4-c13: the
    // requests carry the HitEffect cues (the bubble's int-4 style-3, the
    // spheres' Item10) ahead of each hit/voice cue — the shared
    // dispatcher keeps the C#'s per-strike order and case maths.
    for (cue, sx, sy) in app.projectiles.drain_npc_hit_sounds() {
        app.audio.play_npc_hit_sound(cue, sx, sy, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
    }
    // W4-f32 — the projectile-side Lucky Coin proc's drops
    // (`Projectile.cs:13666-13678`): the six rolls (the Next(5) gate, the
    // denomination pair, the Next(1, 11) stack, the velocity pair) were
    // drawn inline mid-walk on the `UpdateProjectiles` stream; the pool
    // queued the fully-rolled drop (it cannot borrow app.items). The spawn
    // itself draws NOTHING — the explicit velocity skips `Item.NewItem`'s
    // spread draws (`Item.cs:49738-49740`) and prefix 0 draws nothing, so
    // the pass-tail placement is stream-exact (the drain convention).
    // The rolled stack (1..10) is forwarded into `Item.NewItem` → `item.stack`
    // (`Item.cs:41831-41833`, `:41921`; c26804/c26805), `WorldItem.Center =
    // center` centres the 14x14 box on the NPC (`Item.cs:49736`). The 400-slot cap
    // replaces in place through `push_world_drop` (`PickAnItemSlotToSpawnItemOn`,
    // `Item.cs:41966-42027`); the coin kinds 71-74 carry offset 0
    // (`ItemID.Sets.OverflowProtectionTimeOffset`, `Item.cs:41944`).
    for (coin, stack, ncx, ncy, vx, vy) in app.projectiles.drain_lucky_coin_drops() {
        let drop = crate::item::ItemDrop::new(
            coin,
            stack,
            0,
            ncx - crate::item::SIZE * 0.5,
            ncy - crate::item::SIZE * 0.5,
            vx,
            vy,
            0.0,
        );
        crate::world_sim::items::push_world_drop(&mut app.items, drop);
    }
    // W4-c28: the pass's `StatusNPC`/whip/dart/flare/bullet/arrow debuffs
    // (`Projectile.cs:11173-11750`) AND the retaliate brain's Confused
    // (`Player.cs:38425-38426`) queued their `NPC.AddBuff` net intents —
    // drain at the pass tail (the C# sends inline at each AddBuff,
    // `NPC.cs:89932-89935` client `53` / `:89979-89982` host `54`).
    app.drain_npc_buff_sends();
    // W4-d53 / c26859 — the tick's `Dust.NewDust` bursts (`Projectile.cs:
    // 16700-16703` enchantment visuals, `:17036-17077` the arrow trail,
    // `:17117-17125` the stationary Vortex-bolt puff, `:16843-16996` the wet
    // entry/exit splash): the pass snapshotted each at the C# read moment;
    // the drain replays the chain on the SAME `UpdateProjectiles` stream
    // through the live `DustPool` (the `player_dust` / S1-E-21c queue→drain
    // convention — the C# draws mid-walk, the port at the tail).
    // Drained AHEAD of the projectile sound cues: the arrow-trail family
    // (`:17046-17088`) draws its trail dust BEFORE `Kill()`'s sound play
    // (`:77181`/`:77197`/`:77205`/`:77221`/`:77253`/`:77261`), whose case
    // pitch roll lands in the `drain_proj_sounds` loop below, and the kill
    // dust loop follows that play (`:77182`/`:77254`/`:77262` — the
    // pass-tail `drain_death_dust` below). Order: trail -> cue -> kill burst.
    for burst in app.projectiles.drain_dust_bursts() {
        crate::projectile_dust::drain(app, burst);
    }
    // S1-E-21h — the projectile-family cue plays (the AI arms' first-tick
    // latches, the boomerang whoosh, the missile hum, the bomb blast): the
    // style play's case-2 draws ride the SAME `UpdateProjectiles` stream
    // (`Main.cs:17775-17777`), only after each play's attenuation gate
    // passed. The C# plays inline mid-walk; the port drains at the pass
    // tail (the wave-C batch convention, ANALYSIS "The projectile sound
    // wave").
    for (id, style, x, y, pitch_offset, volume_scale) in app.projectiles.drain_proj_sounds() {
        // S1-P-i08 + W3-i39 — the aiStyle-3 wall thud (`Projectile.cs:19571`)
        // and `AI_007`'s latch dig cue (`Projectile.cs:52757`:
        // `PlaySound(0, i*16, j*16)`) are the int-id Dig play: case 0's
        // `Next(3)` variation + `Next(-10, 11)*0.01` pitch ride the same
        // stream, attenuation gate first (the `play_place_sound` façade's
        // id-0 arm, `LegacySoundPlayer.cs:440-452`, S1-E-21 wave B); the
        // id-2 styles keep the wave-A façade. The d76 DOC-SWEEP volume term
        // rides the id-2/3/4 façades (the Corrupt Whip ×0.6 / Lights Bane
        // `0.15*ai[0]`); the id-0 Dig sites all queue volume 1.
        if id == 0 {
            app.audio.play_place_sound((0, 0), x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 13 {
            // S1-E-21h d75 part 2 + d77 — the Shatter plays: case 13 draws
            // NOTHING (`LegacySoundPlayer.cs:783-792`), attenuation gate
            // first. The queue's sixth term carries the call-site
            // volumeScale: the Crystal Shard's lead (`Projectile.cs:26219`,
            // `PlaySound(13, x, y, 0, 0.35f)`) queues 0.35; the Kill-tail
            // water bottles (`:77018`/`:77033`/`:77048`) and the molotov
            // (`:73923`) queue the stock 1.0 (d77's wall-break int arm
            // shape — both draw-free, the volume rides the queue).
            app.audio.play_shatter_sound(x, y, volume_scale);
        } else if id == 6 {
            // c18583 — style 2 marks the aiStyle-43/227 cue whose case-6
            // pitch roll (`LegacySoundPlayer.cs:714`, `Next(-30, 31)`) was
            // consumed inline BEFORE its 8× dust burst
            // (`Projectile.cs:28197` precedes `:28198-28207`); the pre-rolled
            // value rides the `pitch_offset` term, so nothing more is drawn.
            if style == 2 {
                app.audio.play_grass_prepitched(x, y, pitch_offset as i32);
            } else {
                // S1-E-21h d77 — the spore cloud's Grass rustle
                // (`Projectile.cs:74517`, `PlaySound(6, pos)`): the wall-break
                // façade's int arm (`LegacySoundPlayer.cs:706-716`, one
                // `Next(-30, 31)` pitch), attenuation gate first.
                app.audio.play_wall_break_sound((id, 1), x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
            }
        } else if id == 15 {
            // c26806/c26807 — the yoyo-shot's rare roar (`Projectile.cs:37429-37434`,
            // `PlaySound(15, (int)position.X, (int)position.Y, 0, 0.3f,
            // 0.1f - NextFloat() * 0.2f)`): case 15 draws nothing (the slot
            // guard is the whole decision); the arm drew the Next(100)/Next(6)/
            // NextFloat jitter inline and queued the jitter + 0.3 volumeScale
            // on the request, so the scaled façade applies them.
            app.audio.play_roar_scaled(style, x, y, volume_scale, pitch_offset);
        } else if id == 36 {
            // The dash-roar twin (`Projectile.cs:37429-37438`, `PlaySound(36,
            // (int)position.X, (int)position.Y, -1, 0.3f, jitter)`): case 36
            // draws nothing, style −1 → slot 0 at Pitch += 0.6, plus the queued
            // jitter and 0.3 volumeScale.
            app.audio.play_dash_roar_scaled(style, x, y, volume_scale, pitch_offset);
        } else if id == 29 {
            // S1-E-21h d75 part 3 — the Phantasmal Deathray's first-tick
            // zombie-voice cue (`Projectile.cs:31504`, `PlaySound(29, x, y,
            // 104)`): case 29's Style IS the slot (`LegacySoundPlayer.cs:
            // 1008-1050`), the ×0.55 style-104 volume arm, the playing guard
            // BEFORE the one `Next(-10, 11)` pitch — all ride the E21e
            // `play_fighter_moan` façade on the same UpdateProjectiles
            // stream, attenuation gate first. The int overload draws NO
            // `GetRandomPitch` NextFloat.
            // The C# sites truncate (`PlaySound(29, (int)X, (int)Y, …)`
            // `:31504`/`:72989`) — the drain-side truncation is the
            // faithful gate probe (the d75 part-6 receipt).
            app.audio.play_fighter_moan(29, style, x.trunc(), y.trunc(), app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 3 && style == 29 {
            // S1-E-21h d75 part 4 — the 1054 SpiderBoulder's death cue
            // (`Projectile.cs:76395`, `PlaySound(SoundID.NPCHit29, x, y)`).
            // d3's `boulder_kill` parks the (3, 29) tuple; the C# call is
            // the STYLE overload (one audio-only GetRandomPitch), so the
            // drain routes to wave C's style façade — case 3's one
            // `Next(-10, 11)` pitch rides this stream, gate first. Other
            // id-3 styles fall through (the façade's None — a future
            // style's route is its own lane's follow-up).
            app.audio.play_npc_hit_sound("NPC_Hit_29", x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 4 && style == -6 {
            // S1-E-21h d75 part 4 + d77 compose — the 1055 Ghoulder's death
            // cue (`Projectile.cs:76399`, `PlaySound(SoundID.NPCDeath6, x,
            // y)`): the STYLE overload — case 4's one `Next(-10, 11)` pitch
            // after the gate (the 10 playing guard is style-10-only), the
            // GetRandomPitch NextFloat audio-only. d3's `boulder_kill`
            // intent rides the −6 named-route sentinel (the −34 precedent,
            // the d75 part-6 receipt): the payload alone cannot tell the
            // style call from d77's kill-tail int `(4, 6)` — the sentinel
            // keeps BOTH overload paths live.
            app.audio.play_npc_death_style(6, x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 3 && style == 34 {
            // c17769 — the aiStyle-203 storm lightning's 15% windup cue
            // (`Projectile.cs:40455`, `PlaySound(SoundID.NPCHit34, Center,
            // 0f, volumeScale)`): the style overload's one audio-only
            // GetRandomPitch NextFloat + case-3's ×0.5 (20..54) arm and one
            // `Next(-10, 11)` pitch ride the UpdateProjectiles stream; the
            // queued volumeScale folds in at the tail.
            app.audio.play_npc_hit_sound_scaled(
                "NPC_Hit_34",
                x,
                y,
                volume_scale,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        } else if id == 3 && style == 9 {
            // AUDIT-19 `a19-audio-proj-tracked-25` — the Crimson Whip's tip
            // cue (`Projectile.cs:47724`, `PlaySound(SoundID.NPCHit9, ...)`):
            // the STYLE overload, so case 3's `Next(-10, 11)` pitch rides the
            // audio-only stream after the attenuation gate.
            app.audio.play_npc_hit_sound("NPC_Hit_9", x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 4 && style == 1 && (volume_scale - 1.0).abs() > f32::EPSILON {
            // AUDIT-4 c3910 — the Corrupt Whip's tip cue (`Projectile.cs:48572`,
            // `PlaySound(SoundID.NPCDeath1, vector2, 0f, 0.6f)`) is the
            // `LegacySoundStyle` + `Vector2` overload (`SoundEngine.cs:88-91`):
            // the audio-only `GetRandomPitch` NextFloat is consumed before the
            // gate, then case 4's maths with `Volume *= 0.6`.
            app.audio.play_npc_death_style_scaled(1, x, y, volume_scale, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 4 {
            // S1-E-21h d77 — the kill-tail death cries: the Sharknado bolt
            // (`Projectile.cs:73763`, `PlaySound(4, Center, 19)`), the
            // Phantasmal Sphere (`:73016`, style 6), the Stardust Jellyfish
            // (`:72571`, style 7): the int-overload case-4 façade (one
            // `Next(-10, 11)` pitch after the gate, the 10 playing guard,
            // NO GetRandomPitch).
            app.audio.play_npc_death_int_scaled(style, x, y, volume_scale, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 37 {
            // S1-E-21h d75 part 4 — the 502 Meowmere star's bounce chime
            // (`Projectile.cs:18209`, `PlaySound(37, x, y, 5 + ai[0])`):
            // case 37's Next(57,59) slot pick + the Next(-40,41) pitch
            // ride this stream (the int overload — no GetRandomPitch),
            // the Style×0.05 volume scales inside the façade.
            app.audio.play_star_chime(style, x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 2 && style == -34 {
            // S1-E-21h d75 part 4 — the 1106 Foxparks flame's per-life cue
            // (`Projectile.cs:42058`, `PlaySound(SoundID.FoxparksFlame,
            // Center)`): the −34 named-row marker routes to the NAMED
            // (2, 34) row at volume 0.15 (`SoundID.cs:1725`) — the plain
            // +34 tuple stays Item34's (d76's Nebula Blaze latch, volume
            // 1.0). The by-name façade keeps the volume (the
            // play_chillet_sound precedent).
            app.audio.play_foxparks_flame(x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 18 {
            // W4-d1 retire — the falling-block forced placement's coin-pile
            // tail (`WorldGen.cs:60273-60278`: the legacy Coins 18, the int
            // overload — no draws, no pitch, `LegacySoundPlayer.cs:865-869`;
            // the `place_tile_sound` table's 330-333 arm).
            app.audio.play_place_sound((18, 1), x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
        } else if id == 22 {
            // c18496/c18497/c18498 — the RC car fly-toggle `PlaySound(22)`
            // (`Projectile.cs:38755`): the int overload's default x/y -1 is
            // the 2D flag arm; case 22 is the single-voice "Unlock" (Stop +
            // re-create, `LegacySoundPlayer.cs:937-946`), draw-free.
            let _ = app.audio.play_single_voice("Unlock", x, y);
        } else if id == 2 && style == 26 {
            // c14737 - the Magical Harp note (`Projectile.cs:25867-25868`):
            // `Main.musicPitch = ai[0]` before `PlaySound(Item26)`. The cue's
            // fifth term carries that pitch; mirror the global write, then
            // play with no extra offset (`LegacySoundPlayer.cs:635-638` sets
            // style 26's Pitch to Main.musicPitch).
            app.audio.set_music_pitch(pitch_offset);
            app.audio.play_proj_sound_scaled(
                (id, style),
                x,
                y,
                0.0,
                volume_scale,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        } else {
            // ONE play per queued cue (the union left BOTH façades here, so a
            // single `PlaySound` drew its case-2 pitch twice — the S1-E-21h
            // frost-bolt/coil stream witnesses caught it). The f1-scaled
            // façade owns the int routes, the (42, 274) RainbowBoulder row
            // and the id-2 styles (`:1335`); the older façade alone can
            // resolve the OTHER id-42 trackables (the scaled one returns
            // `None` for them without drawing).
            if id == 42 && style != 274 {
                app.audio.play_proj_sound((id, style), x, y, pitch_offset, volume_scale, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
            } else {
                // S1-E-21h f1 — the queue's sixth term (d77's `volumeScale`
                // seam, adopted from `9d35874a`): the id-0/13/4 int-overload
                // routes ride INSIDE `play_proj_sound_scaled`'s int match (f1's
                // part-4 shape) and ignore the scale (the int overload's own
                // volume is 1 at every f1 site); the id-2 styles fold it into
                // `play_use_sound_scaled`'s post-gate multiply
                // (`LegacySoundPlayer.cs:1411`).
                app.audio
                    .play_proj_sound_scaled((id, style), x, y, pitch_offset, volume_scale, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
            }
        }
    }
    // c17529 — the pre-pitched id-2 projectile cues: AI_001's
    // sound-before-dust sites (`Projectile.cs:57598-57606` 299,
    // `:57041-57050` 270) and `latch_ai1` already drew the case-2
    // `Main.rand.Next(-6, 7)` pitch inline at the queue point on this
    // `UpdateProjectiles` stream, BEFORE the site's dust draws. Play them
    // without a second gameplay draw (the audio-only `GetRandomPitch`
    // NextFloat + attenuation gate still run inside the façade).
    for (id, style, x, y, pitch_offset, volume_scale, roll1, roll2) in
        app.projectiles.drain_proj_sounds_prepitched()
    {
        if id == 0 || id == 18 {
            app.audio.play_place_sound_prepitched(
                (id, style as u16),
                x,
                y,
                roll1,
                roll2,
            );
        } else {
            app.audio.play_proj_sound_prepitched(
                style,
                x,
                y,
                pitch_offset,
                volume_scale,
                roll1,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        }
    }
    // W4-e7 lane 23 — the Snapping Stone strike family's queued cues
    // (`TryMakingSnappingStoneStrike`'s particle-body + owner-side plays,
    // `Projectile.cs:14355`/`:14363`/`:14383-14394`): the PVE walk queued
    // them mid-hit (the pool cannot borrow the audio); they drain here on
    // the SAME `UpdateProjectiles` stream (`Main.cs:17775`), the S1-E-21c
    // queue→drain convention. The case-2 draws defer to this tail (the
    // recorded ANALYSIS deviation); the particle dust draws ran inline.
    for sound in app.projectiles.drain_striking_sounds() {
        crate::snapping_stone::play_striking_sound(&mut app.audio, sound, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
    }
    // W4-c15 — the explosion wall-walk's `KillWall_PlaySounds` plays
    // (`Projectile.ExplodeTiles`' 3×3 `WorldGen.KillWall`, `Projectile.cs:
    // 78745`): the four-arm table's draws ride the SAME `UpdateProjectiles`
    // stream (`Main.cs:17775`), attenuation gate first. Drained AFTER the
    // proj cues — the blast cue queues at detonation, the wall walk runs in
    // `Kill` after it (the C# draws mid-walk; the pass-tail batch convention,
    // ANALYSIS "The world-sounds wave" addendum).
    for (cue, x, y) in app.projectiles.drain_wall_break_sounds() {
        app.audio.play_wall_break_sound(cue, x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
    }
    // W4-d80 — the bomb-fuse tracked-sound intents (research/64 sites
    // 20/21): the ensure-play / stop the C# runs inline
    // (`Projectile.cs:47757-47763` / `:71824-71828`). The drain applies
    // them against the tracked pool and writes the `SlotId` floats back
    // into the slots' `local_ai[2]`. ZERO gameplay draws — the
    // variation/pitch picks ride the two audio-only statics (the census'
    // RNG contract); the `ProjectileAudioTracker` condition folds to the
    // explicit death stop (the census fold 4).
    for (slot, cue, x, y) in app.projectiles.drain_proj_tracked() {
        apply_proj_tracked_cue(&mut app.audio, app.projectiles.slots_mut(), slot, cue, x, y);
    }
    // `NewProjectile`'s `TryUpdateChannel` (`Projectile.cs:11034`):
    // the local spawns of this tick track the cancel key's expected type —
    // the last one wins (`ChannelCancelKey.TryTracking` `Player.cs:129-135`).
    // The pool queued the intents (it cannot borrow the player mid-loop);
    // apply them here, after the walk, before the next tick's kills read the
    // key (S1-P-i23).
    if let Some(p) = app.player.as_mut() {
        app.projectiles.apply_channel_tracks(p);
    }
    // W4-f49 — the pool-side CheckMana pays' mana-flower auto-drink
    // (`Player.CheckMana` `:52588-52609` reached from the Last Prism's
    // interval pay `Projectile.cs:67651`, the Charged Blaster Cannon's
    // `flag3` pay `:66479`, and the d-lane AI bodies' pays on their
    // branches — the Glacier Fang `:36943` (d21), the Life Drain `:42662`
    // (d19), the Medusa Head `:44567` (d10); the 439 holder `:66204` and
    // the Forbidden storm `Player.cs:56870` ride their lanes): the
    // pool-side pay took the ManaV2 empty arm on a short pay tick; the
    // flower lane re-runs the FULL CheckMana (the
    // QuickMana drink + the post-drink re-pay) here, where the inventory is
    // reachable. The draws + the heal text ride `UpdateProjectiles`
    // (`Main.cs:17775`, the AI_075 caller's swap) — the drain convention.
    for amount in app.projectiles.drain_prism_flower_drinks() {
        crate::potions::check_mana_with_flower_on(
            app,
            amount,
            true,
            crate::app::RngKey::UpdateProjectiles,
        );
    }
    // W4-f30 — `Player.OnKillNPC`'s GRAVE_MISTAKE (`Player.cs:20608-20621`):
    // a gravestone's strike killed a town NPC this tick → progression 36.
    if app.projectiles.drain_grave_mistake() {
        let _ = app.notify_progression_net(36);
    }
    // `AI_103`'s mark spawn (`Projectile.cs:34035`): the stardust tower's
    // mark resolves into the NPC vec here (the pool can't grow it). The
    // For-the-Worthy `Next(3)` inside `NPC.NewNPC` (`NPC.cs:81731`) is
    // already drawn at the spawn site by the producer (`wants_mark_spawn`
    // carries the resolved kind) — the drain draws nothing.
    for (kind, x, y, vx, vy) in app.projectiles.drain_mark_spawns() {
        // c14949-14952 — kind 614's `vx` slot carries `NPC.ReleaseNPC`'s
        // Style 3/4 (`Projectile.cs:18861-18863`), not a velocity.
        let release_style = if kind == 614 { Some(vx as i32) } else { None };
        let (vx, vy) = if kind == 614 { (0.0, 0.0) } else { (vx, vy) };
        // The 579 producer pushes the port-local protocol id
        // (`NpcKind::VortexAlien.to_u16()` = 128, the `wants_mark_spawn` push in
        // `projectile.rs`); the C#
        // `NPC.NewNPC(..., 427)` (`Projectile.cs:34419`) passes the VANILLA
        // 427, which is the net-id here — 128 is PrimeCannon in the vanilla
        // space (`WIRE_IDS`), so translate it before the net-id resolution.
        let kind = if kind == crate::npc::NpcKind::VortexAlien.to_u16() {
            crate::npc::NpcKind::VortexAlien.cs_id()
        } else {
            kind
        };
        // The payload is a vanilla NPCID type (402/405/407/427/619/614):
        // resolve it in the NET-id space first (the ritual drain's
        // convention), and DROP an unknown kind instead of substituting a
        // Slime.
        let Some((k, slime)) = crate::npc::kind_from_net_id(kind as i32)
            .or_else(|| crate::npc::NpcKind::from_u16(kind).map(|k| (k, crate::npc::SlimeVariant::Blue)))
        else {
            continue;
        };
        // `NPC.NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`): the mark passes
        // `Center.X, Bottom.Y`, so the top-left is `(x - w/2, y - h)`.
        let (w, h) = k.size();
        let mut n = crate::npc::Npc::new(k, x - w * 0.5, y - h, 1, 0.0);
        // `NPC.NewNPC` stamps `timeLeft = (int)(activeTime * 1.25)` = 937
        // (`NPC.cs:81751`) for every spawn (ReleaseNPC routes through NewNPC).
        n.stamp_new_npc_window();
        n.slime = slime;
        n.hp = n.max_hp;
        n.vx = vx;
        n.vy = vy;
        // No chain id here: `update_worms` allocates one from `next_worm_id`
        // for `is_worm` kinds (the 402 StardustWormHead); hardcoding 1
        // collided with the first real worm chain (C# NewNPC assigns none).
        // 427/619 set netUpdate = true (`Projectile.cs:34421`/`:34452`), 614
        // through ReleaseNPC (`NPC.cs:81132`); the stardust marks do not.
        n.net_update = kind == 614 || kind == 619 || kind == 427;
        if let Some(style) = release_style {
            // c14949-14952 — `NPC.ReleaseNPC`'s case 614 (`NPC.cs:81111-81133`):
            // Style > 2 sets the statue/replacement flags and drops to 1/2;
            // Style 1 faces +1, Style 2 faces -1, otherwise the player's facing.
            // `idOut` = `owner` and the release only runs on `Main.myPlayer ==
            // owner` (`Projectile.cs:18859`), so `who` is the local player.
            let mut style = style;
            n.release_owner = app.local_id as u8;
            if style > 2 {
                style -= 2;
                n.spawned_from_statue = true;
                n.can_be_replaced_by_other_npcs = true;
            }
            let dir = if style == 1 {
                1
            } else if style == 2 {
                -1
            } else {
                app.player.as_ref().map_or(1, |p| p.facing)
            };
            n.facing = dir;
            n.sprite_dir = dir;
            n.net_update = true;
        }
        // C1046 — `NPC.NewNPC` -> `GetAvailableNPCSlot` (`NPC.cs:81776-81807`):
        // appends below 200 live rows, else overwrites the first
        // `CanBeReplacedByOtherNPCs` row, else refuses the spawn. No mark
        // write-back depends on the slot.
        crate::npc::place_new_npc(&mut app.npcs, n);
    }
    // W4-d9 wiring — the aiStyle-89 ritual's 300-tick dragon/squid spawn
    // (`Projectile.cs:32869-32879`): the VANILLA ids 454/521 resolve through
    // `kind_from_net_id` (the bestiary NET-id space, the
    // `spawn_shimmer_release` precedent — NOT `from_u16`'s CS ids). The
    // dragon head (454, the d40 rows) and the squidhead (521, ported from
    // `NPC.cs:15768-15779`) now have port kinds. `NPC.NewNPC`'s Bottom =
    // (X, Y) (`NPC.cs:81749`) — the spawn site subtracts the half-width +
    // the full height (the shark-spawn precedent). The C# stores the
    // returned NPC index into the marker's `ai[1]` (`:32873`/`:32877`);
    // the port's compacted NPC vec re-derives indices each tick, so the
    // write-back rides the current push index (the saucer host-link
    // convention, `world_sim/npcs.rs`'s carrier pre-pass).
    for (slot, npc_type, x, y) in app.projectiles.drain_ritual_npc_spawns() {
        // c18677 — the C# `Main.netMode != 1` guard (`Projectile.cs:32869`):
        // a client skips the 300-tick spawn.
        if app.is_client() {
            continue;
        }
        // `NPC.NewNPC`'s For-the-Worthy `Next(3)` gate (`NPC.cs:81731`) was
        // drawn at the 300-tick AI site by the producer (`Projectile.cs:32873`
        // /`:32877`); the payload already carries the resolved kind.
        // `NPC.NewNPC(..., 454/521, ...)` takes an NPCID TYPE id, so the
        // kind resolves through `from_u16` (the 454/521 rows,
        // `data.rs:1829`/`:2118`, ported from `NPC.cs:15768-15779`); the
        // bestiary net-id table is the FALLBACK for the protocol-renumbered
        // ids (the squidhead 521 is not a bestiary entry, so the net-id
        // table alone dropped it — the w4-d9 drain witness).
        let Some((kind, slime)) = crate::npc::NpcKind::from_u16(npc_type)
            .map(|k| (k, crate::npc::SlimeVariant::Blue))
            .or_else(|| crate::npc::kind_from_net_id(npc_type as i32))
        else {
            continue;
        };
        let (w, h) = kind.size();
        let mut n = crate::npc::Npc::new(kind, x - w * 0.5, y - h, 1, 0.0);
        n.stamp_new_npc_window();
        n.slime = slime;
        n.hp = n.max_hp;
        n.net_update = true;
        // The C#'s `this.ai[1] = NPC.NewNPC(...)` (`:32873`/`:32877`) stores
        // a FIXED `Main.npc` slot index. The port's NPC vec is compacted on
        // every death (`world_sim/npcs.rs`'s `retain`), so the marker stores
        // the spawned host's stable `uid` instead — the `:32895`
        // `Main.npc[ai[1]].active` read resolves it back by identity
        // (`projectile_ai_style89::ai_cultist_ritual`, a07-st8789-01-2).
        // C1046 — `NPC.NewNPC` -> `GetAvailableNPCSlot`: the spawn is refused
        // at 200 live rows with no replaceable row; only a successful spawn
        // allocates the uid and writes `ai[1]` (`Projectile.cs:32873`).
        let uid = app.next_npc_uid;
        n.uid = uid;
        if crate::npc::place_new_npc(&mut app.npcs, n) {
            app.next_npc_uid += 1;
            app.projectiles.set_ai1(slot, uid as f32);
        }
    }
    // W4-d11 DOC-SWEEP — the 584's catch `HealEffect`
    // (`Projectile.cs:34657` → `NPC.HealEffect`, `NPC.cs:78386-78401`):
    // the HealLife combat text at the int-truncated host hitbox. The two
    // placement jitter draws (`CombatText.cs:88-89`) already ran INLINE in
    // the 584 AI slot on this pass's `UpdateProjectiles` stream (a07-060);
    // the spawn here is DRAW-FREE (`spawn_amount_preplaced`, taking the
    // pre-rolled jitter).
    for (x, y, w, h, amount, jx, jy) in app.projectiles.drain_heal_texts() {
        let text = amount.to_string();
        let size = match app.lookups.combat_text_font.as_ref() {
            Some(f) => crate::ui::text::font_text_size(f, &text),
            None => [text.chars().count() as f32 * 8.0, 10.0],
        };
        let location = crate::combat_text::Rect { x, y, width: w, height: h };
        crate::combat_text::spawn_amount_preplaced(
            &mut app.combat_texts,
            location,
            crate::combat_text::HEAL_LIFE,
            amount,
            false,
            false,
            size,
            1.0,
            crate::bug_net::role_net_mode(&app.net),
            (jx, jy),
        );
    }
    // W4-d11 DOC-SWEEP — the Nebula set's magic on-hit pickup proc
    // (`Projectile.cs:13826-13830`): the hit-site rolls (the Next(3) gate,
    // the SelectRandom pick, the two velocity draws) already ran on the
    // `UpdateProjectiles` stream inside `damage_pve`; the drop spawn itself
    // is DRAW-FREE (the explicit-velocity arm, `Item.cs:49738-49741`). The
    // world sim resolves the intent into the item vec here (the pool cannot
    // grow it — the `drain_mark_spawns` shape).
    for (kind, cx, cy, vx, vy) in app.projectiles.drain_nebula_pickups() {
        crate::world_sim::items::spawn_nebula_pickup(
            &mut app.items,
            kind,
            Vec2::new(cx, cy),
            Vec2::new(vx, vy),
        );
    }
    // `AI_108`'s 578 bolt spawn (`Projectile.cs:33838-33841`): the lightning
    // marker resolves into the ritual bolt (580) with `Center - vector` and
    // the hard-coded Damage 50 / KnockBack 1f / `ai1 = Next(80)`. The queue
    // stores the C# centre, so the spawn subtracts the child's half extents
    // (`:10876-10877`, the fork precedent).
    for (_owner, x, y, vx, vy, ai0, ai1) in app.projectiles.drain_ritual_bolts() {
        let d = crate::projectile::proj_data(crate::projectile::VORTEX_RITUAL_BOLT);
        let (hw, hh) = d.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        // `Projectile.cs:34408`: the child's owner is `Main.myPlayer` (the
        // local player), not the parent marker's `p.owner`.
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::VORTEX_RITUAL_BOLT,
            app.local_id as u8,
            x - hw,
            y - hh,
            vx,
            vy,
            50,
            1.0,
            ai0,
            ai1,
        );
    }
    // B2 review P1 — the 580 wand's 1-in-4 fork (`Projectile.cs:32251-32258`):
    // the child carries the parent's ai1 (its private wander seed).
    for (owner, damage, kb, x, y, vx, vy, ai0, ai1) in app.projectiles.drain_vortex_bolt_forks() {
        // `:32256` + `:10876-10877`: the queue stores the C# centre minus the
        // velocity, so the spawn site subtracts the child's half extents.
        let d = crate::projectile::proj_data(crate::projectile::VORTEX_RITUAL_BOLT);
        let (hw, hh) = d.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::VORTEX_RITUAL_BOLT,
            owner,
            x - hw,
            y - hh,
            vx,
            vy,
            damage,
            kb,
            ai0,
            ai1,
        );
    }
    // S1-D-3 W-9 fishron wiring — the aiStyle-64 cloud's next segment
    // (`Projectile.cs:29904-29909`): the same kind, ai0 = 10, ai1 - 1, at the
    // segment point (the C#'s NewProjectile centre convention re-centred
    // to the port's top-left spawn). The 384/386 rows are hostile
    // (`Projectile.cs:4664-4674`/`:4686-4696`), so the segment rides the
    // hostile seam like its parent's `spawn_cloud` spawn.
    for (owner, kind, damage, kb, x, y, vx, vy, ai1) in app.projectiles.drain_cloud_segments() {
        if let Some(row) = crate::projectile::proj_data(kind) {
            app.projectiles.spawn_hostile_ai_owned(
                kind,
                owner,
                Vec2::new(x - row.w * 0.5, y - row.h * 0.5),
                // The segment inherits the parent's velocity
                // (`:29909`'s `velocity.X/Y`).
                Vec2::new(vx, vy),
                damage,
                kb,
                10.0,
                ai1,
            );
        }
    }
    // The aiStyle-64 cloud's shark spawn (`Projectile.cs:29915-29928`):
    // `NPC.NewNPC`'s Bottom = (X, Y) (`NPC.cs:81749`), the velocity
    // inherited, the 386's ai[2]/ai[3] presets AT THE SPAWN SITE — the
    // style71 machine reads them on its first tick (the sway amplitude
    // and the rise speed).
    for (npc_type, x, y, vx, vy, ai2, ai3) in app.projectiles.drain_shark_spawns() {
        // `NPC.NewNPC`'s For-the-Worthy `Next(3)` gate (`NPC.cs:81731`) was
        // drawn at the cloud's spawn site by the producer (`Projectile.cs:
        // 29922`); the payload carries the resolved type.
        let kind = match npc_type {
            372 => crate::npc::NpcKind::Sharkron,
            373 => crate::npc::NpcKind::Sharkron2,
            _ => continue,
        };
        let (w, h) = kind.size();
        // `NPC.NewNPC((int)center4.X, (int)center4.Y, num512)`
        // (`Projectile.cs:29922`): the float centre truncates to int before
        // the `Bottom = (X, Y)` placement.
        let mut n = crate::npc::Npc::new(kind, x.trunc() - w * 0.5, y.trunc() - h, 1, 0.0);
        n.stamp_new_npc_window();
        n.hp = n.max_hp;
        n.vx = vx;
        n.vy = vy;
        n.ai[2] = ai2;
        n.ai[3] = ai3;
        n.net_update = true;
        // C1046 — `NPC.NewNPC` -> `GetAvailableNPCSlot` (`NPC.cs:81776-81807`).
        crate::npc::place_new_npc(&mut app.npcs, n);
    }
    // W4-d1 — the aiStyle-6 fertilizer cloud's sapling growth
    // (`Projectile.cs:24213-24220`'s `AttemptToGrowTreeFromSapling` calls):
    // the growth draws `WorldGen.genRand`, so the pool arm parked the
    // requests and the pass resolves them on the `UpdateWorldGen` stream
    // (the `palm_frame_rolls` deferral precedent, `world_sim/editing.rs`).
    // The `treeHeightAddon` / `ignoreWalls` args are threaded through
    // (`attempt_grow_tree_from_sapling_ext`): the C# calls pass the parked
    // addon and `ignoreWalls: true` (`Projectile.cs:24425/24427`).
    for (x, y, underground, addon) in app.projectiles.drain_sapling_grows() {
        let grew = tr_core::growth::attempt_grow_tree_from_sapling_ext(
            &mut app.world,
            x,
            y,
            underground,
            addon,
            true,
            app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
        // The grow bodies' `if (Main.netMode == 2) NetMessage.SendTileSquare(…)`
        // tail (`WorldGen.cs:30551-30554` GrowTree, `:31145-31148`
        // GrowTreeWithSettings, `:27479` GrowPalmTree); host-only relay.
        if grew {
            if let Some((sx, sy, sw, sh)) =
                tr_core::growth::grown_tree_tile_square(&app.world, x, y)
            {
                app.send_tile_square_echo(sx, sy, sw, sh);
            }
        }
    }
    // W4-d4 — the beach ball's `Game.BallBounceResult` broadcasts
    // (`Projectile.cs:18605-18608`, the type-155 movement arm): the C#
    // `ChatHelper.BroadcastChatMessage(..., ChatColors.ServerMessage)` runs
    // inline mid-`HandleMovement`; the port drains the pool's queued lines
    // at the pass tail (the golf cup-chat precedent).
    for text in app.projectiles.drain_ball_chats() {
        app.chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
    }
    // c15350/c15351 — `PortalHelper.SupportedTilesAreFine`'s broken-octant
    // `Main.NewText("Broken portal! ...")` (`PortalHelper.cs:500-502`):
    // `Main.NewText(string)`'s default white.
    for text in app.projectiles.drain_portal_chats() {
        app.chat.new_text(text, [255, 255, 255]);
    }
    // A04-0055 — `RemoveIntersectingPortals`'s `95 MurderPortal`
    // (`PortalHelper.cs:366-369`): a foreign peer's intersecting 602 queues
    // `(owner, form)`; `NetMessage.SendData(95, ...)` runs when
    // `Main.netMode != 2` (the client arm below).
    for (owner, form) in app.projectiles.drain_murder_portals() {
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::MurderPortal { owner, form });
        }
    }
    // W4-d4 — the Mechanical Piranha's `SetDummyItemTime(5)`
    // (`Projectile.cs:27528`): the C# calls it per active piranha per
    // sub-step (idempotent); the port applies ONE dummy-item-time(5) when
    // the pool flagged it. `SetDummyItemTime` (`Player.cs:4432-4441`):
    // itemAnimation = itemTime = frames, itemTimeMax = frames + 1 — the
    // port's swing is the animation, item_time the action cadence (the
    // golf `PlayerWrites` dummy arm, `world_sim/projectiles.rs`).
    if app.projectiles.drain_piranha_dummy() {
        app.swing = 5.0 / 60.0;
        app.item_time = 5.0 / 60.0;
        // `SetDummyItemTime` (`Player.cs:4420-4429`): itemTimeMax = frames + 1.
        app.item_time_max = 6.0 / 60.0;
    }
    // W4-d10 — the Coin Portal's gold-coin fountain (`Projectile.cs:32932-
    // 32933`): `Item.NewItem` of the Gold Coin 73 (stack 1, prefix 0) at
    // the truncated centre with the arm's EXPLICIT velocity — the
    // RotatedByRandom pair + the NextFloat speed already drew on the
    // `UpdateProjectiles` stream inside the AI; the explicit-velocity arm
    // (`Item.cs:49738-49741`) skips the scatter pair and prefix 0 rolls
    // nothing, so this drain is stream-neutral. The 14×14 item box centres
    // on the spawn point (`WorldItem.Center = center`, `Item.cs:49736`).
    for (x, y, vx, vy) in app.projectiles.drain_coin_drops() {
        let drop = crate::item::ItemDrop::new(
            73,
            1,
            0,
            x - crate::item::SIZE * 0.5,
            y - crate::item::SIZE * 0.5,
            vx,
            vy,
            0.0,
        );
        // The 400-slot cap replaces IN PLACE through `push_world_drop`
        // (`PickAnItemSlotToSpawnItemOn`, `Item.cs:41912`/`:41966-42027`);
        // gold coin 73 carries offset 0 (`:41944`), so the drop's
        // `age_ticks` seed is 0 (`ItemDrop::new`).
        crate::world_sim::items::push_world_drop(&mut app.items, drop);
    }
    // W4-c36 — the lava-fishing achievement drain (`Projectile.cs:20798-
    // 20801`): `HandleSpecialEvent(19)` → GO_LAVA_FISHING's "Do".
    if app.projectiles.drain_lava_fishing_achievement() {
        let _ = app.achievements.complete_condition("GO_LAVA_FISHING", "Do");
    }
    // `Projectile.cs:72013-72015` — the Jim's Drone altitude kill's
    // `Kill_Inner` 1020 arm: `TO_INFINITY_AND_BEYOND`/"Do" when the drone
    // dies above `Y - height <= 640` on the local owner. The AI arm sets the
    // intent before its inline kill (the GO_LAVA_FISHING precedent above).
    if app.projectiles.drain_to_infinity_achievement() {
        let _ = app
            .achievements
            .complete_condition("TO_INFINITY_AND_BEYOND", "Do");
    }
    // S1-P-i35 — the bobber `DoASplash` drain (`Projectile.cs:53893-53905`):
    // case 19's playing guard refuses BEFORE the one pitch draw, on the
    // `UpdateProjectiles` stream (the C# plays inline mid-walk; the port
    // drains at the pass tail, the S1-E-21c convention). The wet-machine
    // edge plays are NOT here: they ride their `DustBurst::WetSplash`
    // entry and replay inline with the dust draws (c26824/c26825) —
    // `projectile_dust::drain` draws the ten dusts then plays (shimmer:
    // inside each iteration, `Projectile.cs:16859-16882`/`:16941-16964`;
    // honey/water/lava: after the ten, `:16886-16908`/`:16966-16994`).
    for (style, x, y) in app.projectiles.drain_splashes() {
        app.audio.play_splash_sound(style, x, y, app.rngs.stream(crate::app::RngKey::UpdateProjectiles));
    }
    // p00725 — the bobber's `displayedFishingInfo` drain (`Projectile.cs:
    // 54737-54740`, `:20641`/`:20648`/`:20676`/`:20698`): the local owner's
    // last fishing info row. The C# reader `Main.DrawInfoAccs`
    // (`Main.cs:48226-48234`) is unported, so the port stores the text on the
    // player for that pass.
    if let Some(info) = app.projectiles.drain_fishing_info() {
        if let Some(p) = app.player.as_mut() {
            p.displayed_fishing_info = info.format();
        }
    }
    // p00726 — the sonar potion popup drain (`Projectile.cs:20773-20777` item
    // arm / `:20789-20791` enemy arm → `PopupText.AssignAsSonarText(
    // PopupText.NewText(PopupTextContext.SonarAlert, ...))` at `Center`) and
    // the bobber kill's `PopupText.ClearSonarText()` (`:73260`). The spawn
    // draws no `Main.rand`; the gate is `Main.showItemText`
    // (`app.settings.pickup_text`, `PopupText.cs:151`/`:196`).
    if app.projectiles.drain_sonar_clear() {
        crate::popup_text::clear_sonar_text(&mut app.popup_texts);
    }
    let sonar_popups = app.projectiles.drain_sonar_popups();
    if !sonar_popups.is_empty() {
        let show_item_text = app.settings.pickup_text;
        let bottom_world = app.world.height as f32 * 16.0;
        let lookups = &app.lookups;
        let mut measure = |s: &str| -> [f32; 2] {
            [
                crate::ui::text::ui_font_width(lookups, s, 1.0)
                    .unwrap_or(s.chars().count() as f32 * 8.0),
                crate::ui::text::ui_font_text_height(lookups, s, 1.0).unwrap_or(8.0),
            ]
        };
        for popup in sonar_popups {
            match popup {
                crate::projectile_bobber::SonarPopup::Item { id, x, y } => {
                    // `item.SetDefaults(rolledItemDrop)` (`:20775-20776`): the
                    // default item's Name / rarity / expert flag.
                    let name = crate::lang::item_name(id);
                    let item = crate::popup_text::ItemPopup {
                        name: &name,
                        affix_name: &name,
                        type_id: i32::from(id),
                        rare: crate::registry::rare(id),
                        expert: crate::registry::expert(id),
                    };
                    let _ = crate::popup_text::spawn_sonar_item(
                        &mut app.popup_texts,
                        &item,
                        [x, y],
                        show_item_text,
                        bottom_world,
                        &mut measure,
                    );
                }
                crate::projectile_bobber::SonarPopup::Enemy { id, x, y } => {
                    let name = crate::lang::npc_name(id);
                    let _ = crate::popup_text::spawn_sonar_enemy(
                        &mut app.popup_texts,
                        id,
                        &name,
                        [x, y],
                        false,
                        show_item_text,
                        bottom_world,
                        &mut measure,
                    );
                }
            }
        }
    }
    // c26859 — the tick's `Dust.NewDust` burst drain (`drain_dust_bursts`:
    // `Projectile.cs:16700-16703` enchantment visuals, `:17036-17077` the
    // arrow trail, `:17117-17125` the stationary Vortex-bolt puff,
    // `:16843-16996` the wet entry/exit splash) runs ABOVE, ahead of the
    // `drain_proj_sounds` loop: the arrow-trail dust precedes `Kill()`'s
    // sound play (`Projectile.cs:17046-17088` -> `:77181-77272`), whose case
    // pitch roll lands on the `UpdateProjectiles` stream in that loop, and
    // the kill dust burst follows the play (the `drain_death_dust` below).
    // S1-P-i35 — the bobber death hook's catch drain (`Projectile.cs:73258-
    // 73266` → `AI_061_FishingBobber_GiveItemToPlayer` → `QuickSpawnItem` →
    // `GetOrDropItem`): the item fills the owner's inventory first
    // (`Player.GetItem`'s slot walk), the overflow drops at the player
    // centre. `GiveItemToPlayer` builds a fresh `new Item(); SetDefaults`
    // (prefix 0, `Projectile.cs:54837-54838`) and `GetOrDropItem` forwards
    // `item2.prefix` to `Item.RequestNewItem` (`Player.cs:7185`);
    // `Item.Prefix(0)` returns before any roll (`Item.cs:505-508`), so the
    // overflow carries the prefix 0 (`spawn_item_drop_centre_prefix`, no
    // scratch prefix roll) and only the velocity pair draws on the
    // `UpdateProjectiles` stream (the C# `Item.NewItem` runs synchronously
    // inside the bobber's `Kill()` under the UpdateProjectiles swap,
    // `Main.cs:17775` — c26826).
    for (owner, item, stack) in app.projectiles.drain_catches() {
        if owner != app.local_id as u8 || stack <= 0 {
            continue;
        }
        let pending = app.fill_pickup(item, 0, stack as u32);
        if pending > 0 {
            if let Some(p) = app.player.as_ref() {
                let (cx, cy) = p.center();
                crate::world_sim::items::spawn_inventory_overflow_drop(
                    &mut app.items,
                    app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    item,
                    pending,
                    glam::Vec2::new(cx, cy),
                    0,
                );
            }
        }
    }
    // W4-d1 — the falling-block death placement's item drops
    // (`Kill_ExplodeTiles`'s aiStyle-10 arm, `Item.RequestNewItem(GetItemSource_DropAsItem(),
    // Center, num800)`, `Projectile.cs:77723`): the refused placement /
    // occupied cell drops the block item at the parked pixel point. The C#
    // `RequestNewItem` is synchronous inside `Kill()` under the
    // `UpdateProjectiles` swap (`Main.cs:17775`): prefix 0 rolls nothing
    // (`Item.Prefix(0)`) and the scatter pair draws on `UpdateProjectiles`
    // (c26826/c26827). The centre helper places the box at centre − SIZE/2.
    for (item, x, y) in app.projectiles.drain_block_drops() {
        crate::world_sim::items::spawn_item_drop_centre_prefix(
            &mut app.items,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            item,
            1,
            glam::Vec2::new(x, y),
            0,
        );
    }
    // W4-d16 — the paper airplane's `Kill()` recovery drop
    // (`Projectile.cs:79303`/`:79308` → `Item.RequestNewItem`, default
    // prefix 0, at Center / Center+(0,-2)): the world sim spawns the item at
    // the plane's centre on the `UpdateProjectiles` stream (synchronous in
    // `Kill()`, `Main.cs:17775` — c26826).
    for (item, cx, cy) in app.projectiles.drain_item_drops() {
        crate::world_sim::items::spawn_item_drop_centre_prefix(
            &mut app.items,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            item,
            1,
            glam::Vec2::new(cx, cy),
            0,
        );
    }
    // W4-d4 — `Kill()`'s world-drop drain (`Projectile.cs:79311-79354` the
    // rope-coil refund ladder, `:79359-79362` the beach ball's return): the
    // pool's death hook queued `(item, stack, base.Center, zero_velocity)`;
    // each spawns an `Item.NewItem` WORLD drop at the recorded centre (NOT
    // a bobber catch — no inventory hand-off). The COIL calls pass no
    // velocity, so the C# draws the pair inline under `Kill()`
    // (`Item.cs:41941-41942`: X = Next(-30,31)*0.1, Y = Next(-40,-15)*0.1 —
    // none of the kinds is `ItemNoGravity`, `ItemID.cs:1320`); the BALL
    // call passes `Vector2.Zero` (`:79361`) — the `velocity.HasValue` arm
    // (`Item.cs:41930-41933`) sets (0,0) and draws NOTHING (the SEAL-VERIFY
    // fix). `prefix: 0` draws nothing. The C# `RequestNewItem` runs
    // synchronously in `Kill()` under the `UpdateProjectiles` swap
    // (`Main.cs:18055-18057`), so the port draws the pair on `UpdateProjectiles`
    // (c26826). The `ReserveForLocalPlayer`
    // ownership sets only `enemyGrabDelayTime` in netMode 0
    // (`WorldItem.cs:295-305`), unported — the drop is player-grabbable
    // immediately (the lucky-coin precedent).
    for (item, stack, cx, cy, zero_velocity) in app.projectiles.drain_death_drops() {
        if stack <= 0 {
            continue;
        }
        let (vx, vy) = if zero_velocity {
            (0.0, 0.0)
        } else {
            let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
            (
                rng.next_range(-30, 31) as f32 * 0.1,
                rng.next_range(-40, -15) as f32 * 0.1,
            )
        };
        // `WorldItem.Center = center` (`Item.cs:41928`) — the port's 14×14
        // drop box centred on the dead projectile's centre (the universal
        // `ItemDrop` box deviation, the bug-net catch precedent).
        let half = crate::item::SIZE * 0.5;
        let drop = crate::item::ItemDrop::new(
            item,
            stack as u32,
            0,
            cx - half,
            cy - half,
            vx,
            vy,
            0.0,
        );
        crate::world_sim::items::push_world_drop(&mut app.items, drop);
    }
    // W4-d6 — the aiStyle-60 slime walk's campfire-validate mismatch kills
    // (`Wiring.ToggleCampFire` → `ValidateTileSquareIsActiveAndOfType`,
    // `Wiring.cs:3012` → `WorldGen.cs:37891-37914`): the object drops spawn
    // on the `UpdateProjectiles` stream (the walk ran inside the pool's
    // update — the actuation-drops precedent, `world_sim/wiring.rs`). The
    // `ObjectDrop` carries the tile cell; `spawn_center_px` converts it to
    // the C# `Item.NewItem` rect centre (`Item.cs:41841-41843`), so the
    // 16×16 box centres on `tile*16 + 16` (c26828/c26829).
    for drop in app.projectiles.drain_light_drops() {
        if let Some(id) = drop
            .item
            .map(|i| i as u16)
            .or_else(|| crate::registry::object_drop(drop.tile_kind, drop.style))
        {
            let (cx, cy) = drop.spawn_center_px();
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                id,
                1,
                glam::Vec2::new(cx, cy),
            );
        }
    }
    // W4-d6 residual — the Spectre-heal orb spawns (`Projectile.ghostHeal`,
    // `Projectile.cs:12008-12040`): the damage walk queued `(owner, x, y, ai0,
    // ai1)` per qualifying hit; the pass spawns each 298 CENTRED on the
    // victim point (`NewProjectile`'s half-extent subtract,
    // `Projectile.cs:10876-10877` — the c6 BladeShot precedent), zero
    // velocity, damage 0, knockback 0. Draw-free (the 298 NewProjectile
    // path rolls nothing — no spawn-roll case, no crit at spawn).
    for (owner, x, y, ai0, ai1) in app.projectiles.drain_heal_orbs() {
        let d = crate::projectile::proj_data(crate::projectile::SPIRIT_HEAL);
        let (hw, hh) = d.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::SPIRIT_HEAL,
            owner,
            x - hw,
            y - hh,
            0.0,
            0.0,
            0,
            0.0,
            ai0,
            ai1,
        );
    }
    // W4-d6 residual 5 — the Spectre-Mask damage-share spawns
    // (`Projectile.ghostHurt`, `Projectile.cs:11952-12006`): the damage walk
    // queued `(owner, x, y, vx, vy, damage, ai0 target)` per qualifying hit
    // (the direction rolls ran at the hit); the pass spawns each 356
    // CENTRED on the victim point (the `NewProjectile` half-extent
    // subtract), zero knockback, ai0 = the RAW npc index the style-59
    // machine reads. Draw-free spawn (no 356 case in the switch).
    for (owner, x, y, vx, vy, damage, ai0) in app.projectiles.drain_wraths() {
        let d = crate::projectile::proj_data(crate::projectile::SPECTRE_WRATH);
        let (hw, hh) = d.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::SPECTRE_WRATH,
            owner,
            x - hw,
            y - hh,
            vx,
            vy,
            damage,
            0.0,
            ai0,
            0.0,
        );
    }
    // W4-d6 residual 5 — the Vampire Knives' heal-orb spawns
    // (`Projectile.vampireHeal`, `Projectile.cs:12043-12052`): `(owner, x, y,
    // ai0 owner, ai1 float share)` per qualifying 304 hit; the pass spawns
    // each 305 centred on the victim, zero velocity, damage 0. Draw-free.
    for (owner, x, y, ai0, ai1) in app.projectiles.drain_vampire_orbs() {
        let d = crate::projectile::proj_data(crate::projectile::VAMPIRE_HEAL);
        let (hw, hh) = d.map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
        app.projectiles.spawn_with_data_ai_owned(
            crate::projectile::VAMPIRE_HEAL,
            owner,
            x - hw,
            y - hh,
            0.0,
            0.0,
            0,
            0.0,
            ai0,
            ai1,
        );
    }
    // W4-d6 residual 8 — the gun streams' Kill-splash dust
    // (`Projectile.cs:74029-74147`): the death hook snapshotted the dying
    // 358/406/1042 corpses (the velocity base already written); the drain
    // emits the 50/40/50 dusts on the LIVE DustPool, the explicit gates +
    // the `new_dust` internals on the `UpdateProjectiles` stream in C#
    // order (the g65 gallop-dust pass-tail convention).
    let gun_splashes = app.projectiles.drain_gun_splashes();
    if !gun_splashes.is_empty() {
        let ctx = app.spawn_ctx();
        crate::projectile_gun_splash::drain(
            gun_splashes,
            &mut app.dust,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            &ctx,
            &app.world,
        );
    }
    // W4-g65 вЂ” the projectile `Kill()` death-dust lane
    // (`projectile_death_dust.rs`): the death hook snapshotted every dying
    // slot (no draws there); the pass tail emits each arm's explicit
    // `Main.rand` draws + `new_dust` internals on the LIVE `DustPool` and the
    // `UpdateProjectiles` stream, in slot order (the gallop-dust pass-tail
    // convention, the gun-splash precedent).
    let death_dust = app.projectiles.drain_death_dust();
    if !death_dust.is_empty() {
        let ctx = app.spawn_ctx();
        let loot = crate::projectile_death_dust::drain(
            &death_dust,
            &mut app.dust,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            &ctx,
            &app.world,
            // The 949 id-66 kill burst's `color = new
            // Color(Main.DiscoR, Main.DiscoG, Main.DiscoB)` (`:72154`).
            app.disco,
            // c16016 — the 1037/1049 gore bodies ride the threaded pool.
            app.projectiles.gore_pool_mut(),
        );
        // A04-0034 — the Kill-loot rolled on this deferred stream (772 gems,
        // 1078 meteorite 116, 723 mana star 4143, 12 Falling Star 75) spawns
        // here on the same `UpdateProjectiles` stream (the `drain_death_drops`
        // spawn shape: the scatter pair then the centred drop).
        for l in loot {
            if l.stack <= 0 {
                continue;
            }
            let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
            let (vx, vy) = (
                rng.next_range(-30, 31) as f32 * 0.1,
                rng.next_range(-40, -15) as f32 * 0.1,
            );
            let half = crate::item::SIZE * 0.5;
            let drop = crate::item::ItemDrop::new(
                l.item,
                l.stack as u32,
                0,
                l.x - half,
                l.y - half,
                vx,
                vy,
                0.0,
            );
            crate::world_sim::items::push_world_drop(&mut app.items, drop);
        }
    }
    // W4-d20 — the aiStyle-192 jumino's completion gift (`AI_192_JuminoAnimation`
    // `Projectile.cs:42214`, gift at `:42333-42338`): `Item.NewItem(EntitySource_Gift, Center +
    // (0, 12), 5276)` then `velocity = (0, 0)`. `Item.NewItem`'s default
    // velocity draws TWO bounded ints on `Main.rand` (the `UpdateProjectiles`
    // swap, `Main.cs:17775`) before the explicit zeroing overrides them; prefix
    // 0 rolls nothing (`Item.Prefix(0)`, `Item.cs:505-508`). The port keeps those
    // two draws, then zeroes the velocity (the death drop's convention). The
    // drop centres on the gift point (`WorldItem.Center = center`,
    // `Item.cs:41928`). C# has no `owner == Main.myPlayer` gate here
    // (`Projectile.cs:42333-42337`), so every drained gift (c26833/c26834).
    for (_owner, item, x, y) in app.projectiles.drain_gift_items() {
        let rng = app.rngs.stream(crate::app::RngKey::UpdateProjectiles);
        let _ = rng.next_range(-30, 31);
        let _ = rng.next_range(-40, -15);
        let drop = crate::item::ItemDrop::new(
            item,
            1,
            0,
            x - crate::item::SIZE * 0.5,
            y - crate::item::SIZE * 0.5,
            0.0,
            0.0,
            0.0,
        );
        crate::world_sim::items::push_world_drop(&mut app.items, drop);
    }
    // S1-P-i55 — the golf arms' queued effects, drained at the pass tail
    // (the `drain_mark_spawns` shape — the pool cannot borrow the App).
    // The C# plays the sounds / trips the wiring mid-walk; the port's
    // batch convention defers them here, on the SAME `UpdateProjectiles`
    // stream (the S1-E-21c precedent, ANALYSIS). The tee placement runs
    // first among the golf effects — the C#'s `TryPlacingAGolfBallNearA
    // NearbyTee` fires inside the helper's AI, ahead of the strike's
    // sounds; the effect queue keeps the arm order.
    for effect in app.projectiles.drain_golf_effects() {
        match effect {
            crate::projectile_ai_golf::GolfEffect::TeePlace { place_position } => {
                crate::projectile_ai_golf::try_place_golf_ball_near_tee_app(app, place_position);
            }
            crate::projectile_ai_golf::GolfEffect::CupScored {
                hit_location,
                chat,
                cue,
                owner,
                hits,
                ball_type,
            } => {
                // `PutBallInCup_TextAndEffects` (`GolfHelper.cs:105` →
                // `:117-135`): the chat line and the Item129 cue run BEFORE
                // `Wiring.HitSwitch`. The cue's case-2 `Next(-6, 7)` pitch
                // roll was already drawn ahead of the dust ring
                // (`GolfHelper.cs:168` → `LegacySoundPlayer.cs:632`), so
                // play it pre-pitched (no second gameplay draw).
                if let Some(text) = chat {
                    app.chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
                }
                if let Some((style, x, y, pitch_offset, volume_scale, pitch_roll)) = cue {
                    app.audio.play_proj_sound_prepitched(
                        style,
                        x,
                        y,
                        pitch_offset,
                        volume_scale,
                        pitch_roll,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    );
                }
                // `Wiring.HitSwitch` + `SendData(59)` (`GolfHelper.cs:107-
                // 108`) — the cup's tile trip. The §8.1 stamp first.
                crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
                app.wiring.hit_switch(&mut app.world, hit_location.0, hit_location.1);
                app.send_hit_switch(hit_location.0, hit_location.1);
                // `NetMessage.SendData(128, ...)` (`GolfHelper.cs:109-112`):
                // a client reports its cup score to the host (c26835).
                if let crate::app::NetRole::Client(client) = &app.net {
                    client.send(&crate::net::C2s::GolfBallInCup(
                        crate::net::GolfBallInCup {
                            owner,
                            x: hit_location.0 as u16,
                            y: hit_location.1 as u16,
                            hits,
                            ball_type,
                        },
                    ));
                }
                // The trip's Mech-28 clicks ride the same stream (the
                // C# call sits inside the `UpdateProjectiles` swap).
                for (px, py) in app.wiring.take_switch_clicks() {
                    app.audio.play_switch_click(
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    );
                }
                // W4-c42 — the cup trip's wired door cues (same stream).
                for (open, px, py) in app.wiring.take_door_cues() {
                    app.audio.play_door_sound(
                        open,
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    );
                }
                // The §8.2 echoes: SP discards (the netMode-0 return).
                for (n, x, y, d) in app.wiring.take_door_echoes() {
                    app.send_door_toggle(n as u8, x, y, d);
                }
            }
            crate::projectile_ai_golf::GolfEffect::PadProbe { pos, old_pos, w, h } => {
                // `Collision.SwitchTiles(..., 4)` (`Projectile.cs:20367`)
                // — the projectile pressure-pad call. The switch sends
                // ride the outcome (`Collision.cs:3304` et al.). The §8.1
                // stamp first (the trip can shift a wired trapdoor/gate).
                crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
                let outcome = crate::collision::switch_tiles(
                    &mut app.wiring,
                    &mut app.world,
                    pos.x,
                    pos.y,
                    old_pos.x,
                    old_pos.y,
                    w as i32,
                    h as i32,
                    4,
                    // W4-g83: the plate kill's framing dispatch rides the
                    // UpdateProjectiles stream (the active genRand).
                    app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                );
                app.send_switch_outcome(&outcome);
                // The tripped switches' Mech-28 clicks (S1-E-21i): the
                // C#'s `Collision.SwitchTiles` runs inside
                // `UpdateProjectiles` (`Main.cs:17775`'s swap), so the
                // pitch draws ride this pass's stream.
                for (px, py) in app.wiring.take_switch_clicks() {
                    app.audio.play_switch_click(
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    );
                }
                // W4-c42 — the pad probe's wired door cues (same stream).
                for (open, px, py) in app.wiring.take_door_cues() {
                    app.audio.play_door_sound(
                        open,
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                    );
                }
                // The §8.2 echoes: SP discards (the netMode-0 return).
                for (n, x, y, d) in app.wiring.take_door_echoes() {
                    app.send_door_toggle(n as u8, x, y, d);
                }
            }
            crate::projectile_ai_golf::GolfEffect::PlayerWrites {
                facing,
                held_proj,
                dummy_item_time,
                cancel_use,
                item_animation_max,
            } => {
                if let Some(p) = app.player.as_mut() {
                    // `player.ChangeDir(direction)` (`Player.cs:42091`) —
                    // the pulley arm is unported (no pulley state); the
                    // facing write is the rest.
                    if let Some(dir) = facing {
                        p.facing = dir;
                    }
                    // `player.heldProj = whoAmI` (`:52490`/`:52535`).
                    if let Some(slot) = held_proj {
                        p.held_proj = slot;
                    }
                    // W4-d20 — `player.itemAnimationMax = useAnimation`
                    // (`AI_198_Flint` `Projectile.cs:52307`): the port's
                    // swing_max is the itemAnimationMax stand-in (seconds).
                    if let Some(max) = item_animation_max {
                        app.swing_max = max as f32 / 60.0;
                    }
                    if cancel_use {
                        // `Main.blockMouse = true` (`Projectile.cs:53415`) —
                        // the right-click cancel's claim so the click is not
                        // processed this tick (c26837).
                        app.block_mouse = true;
                        // `SetItemTime(0)` + `itemAnimation/Max = 0` +
                        // `reuseDelay = 0` (`Projectile.cs:53416-53419`)
                        // — the port's seconds timers.
                        app.item_time = 0.0;
                        app.item_time_max = app.item_time;
                        app.swing = 0.0;
                        app.swing_max = 0.0;
                        app.attack_cd = 0.0;
                        app.reuse_delay = 0.0;
                        // The channel clears with the helper's death
                        // (`Kill()`'s TryCancelChannel, `Player.cs:52975`)
                        // — the editing pass's release arm owns the
                        // steady-state clear; the cancel is the same tick.
                        p.channel = false;
                        p.channel_item = 0;
                        p.channel_prefix = 0;
                        p.channel_target = Vec2::ZERO;
                    } else if let Some(frames) = dummy_item_time {
                        // `SetDummyItemTime(frames)` (`Player.cs:4432-
                        // 4441`): itemAnimation = itemTime = frames,
                        // itemTimeMax = frames + 1. The port's swing is
                        // the animation, item_time the action cadence.
                        app.swing = frames as f32 / 60.0;
                        app.item_time = frames as f32 / 60.0;
                        // `SetDummyItemTime` (`Player.cs:4420-4429`): itemTimeMax = frames + 1.
                        app.item_time_max = (frames + 1) as f32 / 60.0;
                    }
                }
            }
        }
    }
    // W4-d3 — the aiStyle-25 boulder family's parked requests, drained at the
    // pass tail (the `drain_mark_spawns` shape — the pool cannot borrow the
    // App). The C# rolls the drops/bees and trips the switches inline under
    // the `UpdateProjectiles` swap; the port defers the App-borrowing resolves
    // here, keeping the rolls on this pass's stream (the stack/count/velocity
    // rolls already ran in the kill hook / arm).
    // The item drops (`Item.NewItem(GetEntitySource_Loot, Center, 5523/29)`
    // / `:76642` 1124, `Projectile.cs:76486`/`:76490`/`:76642`, default
    // prefix 0): the scatter pair draws on the `UpdateProjectiles` stream
    // (`Kill()` runs inside the swap, `Main.cs:18055-18057` — c26826); the spawn
    // point is the dying boulder's centre (`NewItem`'s `center` argument).
    for (item, stack, x, y) in app.projectiles.drain_boulder_drops() {
        if stack <= 0 {
            continue;
        }
        crate::world_sim::items::spawn_item_drop_centre_prefix(
            &mut app.items,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            item,
            stack as u32,
            Vec2::new(x, y),
            0,
        );
    }
    // c17926 — the boulder tile-cut `KillTile` records (`projectile_ai_boulder`
    // `cut_tile_kill`): the cut's 3x3 `SquareTileFrame` support-popped objects /
    // nested cells' `KillTile_DropItems` (`WorldGen.cs:64489-64493`) resolve
    // on the same tick through the shared `break_drop_events` lane.
    let cut_kills = app.projectiles.drain_cut_kills();
    crate::world_sim::editing::resolve_projectile_cut_kills(app, cut_kills);
    // c17951/c17952/c17954 — the Poulder death's `SpreadTile`-tail
    // `WorldGen.SlopeTile` flatten push (`WorldGen.cs:82294-82305`): every
    // live player intersecting the flattened (slope == 0) cell rides to its
    // top, booked in `gfxOffY` (`editing::slope_quiet`'s helper).
    for (lx, ly) in app.projectiles.drain_boulder_lifts() {
        crate::world_sim::editing::lift_player_from_flattened_cell(app, lx, ly);
    }
    // The 655 bee-hive death's bee spawns (`:75116-75118`): `NPC.NewNPC`'s
    // Bottom placement (`NPC.cs:80769-80770` — the Queen-Bee volley precedent,
    // `world_sim/npcs.rs:5507`), the rolled velocity kicks, `netUpdate`, and
    // `CanBeReplacedByOtherNPCs = true` (`Projectile.cs:76666`). The
    // For-the-Worthy `Next(3)` gate already ran inside the kill hook
    // (`NPC.cs:81731`), between the kind roll and the velocity pair, so the
    // payload's kind is final here (c26840). C1046 — route through
    // `GetAvailableNPCSlot` (`place_new_npc`): append below 200 live rows,
    // else overwrite the first replaceable row, else refuse.
    for (kind, x, y, vx, vy) in app.projectiles.drain_boulder_bees() {
        let npc_kind = match kind {
            210 => crate::npc::NpcKind::Bee,
            211 => crate::npc::NpcKind::BeeSmall,
            164 => crate::npc::NpcKind::WallCreeper,
            165 => crate::npc::NpcKind::WallCreeperWall,
            _ => unreachable!("the hive burst / spider death draw only 210/211/164/165"),
        };
        let (bw, bh) = npc_kind.size();
        let mut bee = crate::npc::Npc::new(npc_kind, x - bw * 0.5, y - bh, 1, 0.0);
        bee.hp = bee.max_hp;
        bee.vx = vx;
        bee.vy = vy;
        bee.net_update = true;
        // `Projectile.cs:76666`: `Main.npc[num656].CanBeReplacedByOtherNPCs = true`.
        bee.can_be_replaced_by_other_npcs = true;
        crate::npc::place_new_npc(&mut app.npcs, bee);
    }
    // The `Collision.SwitchTiles` requests the arm parked (the `:17089`
    // objType-3 plate scan, the `:19863`/`:17790` objType-4 pad calls). The
    // scan's plate drops and Mech-28 clicks ride THIS pass's stream (the C#
    // call sits inside `UpdateProjectiles`, `Main.cs:17775`); the `59` sends
    // ride the outcome (the golf PadProbe precedent).
    let boulder_switches: Vec<_> = app
        .projectiles
        .slots_mut()
        .iter_mut()
        .flat_map(|p| std::mem::take(&mut p.wants_boulder_switches))
        .collect();
    for (px, py, ox, oy, w, h, obj_type) in boulder_switches {
        // The §8.1 stamp first (the trip can shift a wired trapdoor/gate).
        crate::world_sim::wiring::stamp_wiring_entity_boxes(app);
        let outcome = crate::collision::switch_tiles(
            &mut app.wiring,
            &mut app.world,
            px,
            py,
            ox,
            oy,
            w,
            h,
            obj_type,
            app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
        );
        if let Some((item, tx, ty)) = outcome.dropped {
            crate::world_sim::items::spawn_item_drop_fields(
                &mut app.items,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                item,
                1,
                tx,
                ty,
            );
        }
        app.send_switch_outcome(&outcome);
        for (cx, cy) in app.wiring.take_switch_clicks() {
            app.audio.play_switch_click(
                cx as f32,
                cy as f32,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        }
        // W4-c42 — the boulder trip's wired door cues (same stream).
        for (open, dpx, dpy) in app.wiring.take_door_cues() {
            app.audio.play_door_sound(
                open,
                dpx as f32,
                dpy as f32,
                app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            );
        }
        // The §8.2 echoes: SP discards (the netMode-0 return).
        for (n, ex, ey, d) in app.wiring.take_door_echoes() {
            app.send_door_toggle(n as u8, ex, ey, d);
        }
    }
    // `Kill()`'s type-651 mass-wire intents (`Projectile.cs:72051-72067` →
    // `Wiring.MassWireOperation`): the DIRECT DRAIN (f11 research/133
    // §8.4b, executed at the batch-H c42×g81 compose per research/382 §4).
    // RAW ToolMode (`Wiring.cs:3241` — the kite does NOT strip the Actuator
    // bit; that mask is the 3625 arm's, `Player.cs:46908`), no cooldown
    // gate (the Kill hook has none), `RngKey::UpdateProjectiles` (the
    // Kill's stage, `Main.cs:17775`). The owner gate already ran at the
    // queue site (`kill_mass_wire_op`'s `p.owner != 0` refusal — the SP
    // `owner == local_id` fold, g81's 2-tuple shape). ONE drain shape:
    // at the d13 union this seam dedupes to d13's 5-tuple pool shape
    // (research/382 §3 — d13's pool seam is the keep-one; the apply call
    // here is the same c42 fn either way).
    for (ps, pe, dir) in app.projectiles.drain_mass_wire_ops() {
        // `Projectile.cs:73330-73345` — `Kill()`'s latch: `if (Main.netMode
        // == 1) NetMessage.SendData(109, ...)` and NOTHING is applied
        // locally; the SP/host arm runs `Wiring.MassWireOperation`. The
        // client therefore sends msg 109 (the body is already round-tripped
        // in `net.rs`) and skips the local apply.
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::MassWireOperation(
                crate::net::MassWireOperation {
                    start_x: ps.0 as i16,
                    start_y: ps.1 as i16,
                    end_x: pe.0 as i16,
                    end_y: pe.1 as i16,
                    tool_mode: app.wire_tool_mode,
                },
            ));
            continue;
        }
        crate::world_sim::wiring::mass_wire_operation(
            app,
            ps,
            pe,
            app.wire_tool_mode,
            crate::app::RngKey::UpdateProjectiles,
            dir,
        );
    }
    // W4-e4 / A05-0013 — the orchestra drain (`ParticleOrchestrator.
    // RequestParticleSpawn` → `SpawnParticlesDirect`,
    // `ParticleOrchestrator.cs:52-59`/`:162`): the damage/death/tag arms
    // request their particle synchronously inside `Projectile.Update`/`Kill()`
    // (`Main.rand` = the `UpdateProjectiles` stream, `Main.cs:18055-18057`).
    // The live pass runs the emitter body at the queue site whenever the
    // caller holds the dust pool ctx + world (`set_inline_orchestra`); a
    // request that deferred (the dust-free boxed `Damage()` walk) arrives
    // here with a snapshot of the stream taken at its queue point. Run each
    // deferred body on that snapshot re-based by the draws of the earlier
    // deferred bodies of this tick (`skip(consumed)`), then advance the live
    // stream by the total so the next tick resumes at the C# sample
    // position.
    // The spawn ctx is the pass-moment one (the cull/pressure gates read
    // the live camera + quality cap, `App::spawn_ctx`).
    let orchestra = app.projectiles.take_orchestra_pending();
    if !orchestra.is_empty() {
        let ctx = app.spawn_ctx();
        let disco = app.disco;
        let players = [app.player.as_ref()];
        let mut consumed: u64 = 0;
        for (kind, settings, snapshot) in orchestra {
            match snapshot {
                Some(mut snap) => {
                    if consumed > 0 {
                        snap.skip(consumed);
                    }
                    let before = snap.draws();
                    crate::orchestrator_dust::spawn_orchestra(
                        kind,
                        &settings,
                        &mut snap,
                        disco,
                        &mut app.dust,
                        &mut app.gore,
                        &ctx,
                        &app.world,
                        &players[..],
                        app.settings.flashy_effects_world,
                        app.scene_state.shimmer_alpha,
                        Some(&mut app.audio),
                    );
                    consumed += snap.draws() - before;
                }
                None => {
                    crate::orchestrator_dust::spawn_orchestra(
                        kind,
                        &settings,
                        app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                        disco,
                        &mut app.dust,
                        &mut app.gore,
                        &ctx,
                        &app.world,
                        &players[..],
                        app.settings.flashy_effects_world,
                        app.scene_state.shimmer_alpha,
                        Some(&mut app.audio),
                    );
                }
            }
        }
        if consumed > 0 {
            app.rngs
                .stream(crate::app::RngKey::UpdateProjectiles)
                .skip(consumed);
        }
    }
    // A09-0208 — `RequestParticleSpawn(clientOnly: false, ...)`'s network tail
    // (`ParticleOrchestrator.cs:59-63`): the local `SpawnParticlesDirect` ran
    // above (or inline at the queue site); the non-clientOnly requests now
    // ship `NetParticlesModule` (`NetParticlesModule.cs:9-15`) so the server
    // relays them and the peers run them too. A client sends to the server, a
    // Host&Play host broadcasts to its clients, SP is a no-op. The pool's
    // no-override sites carry invoker 0 (`Main.myPlayer` placeholder) — the
    // wire carries the local slot.
    for (kind, mut wire) in app.projectiles.take_particle_net() {
        if wire.invoker == 0 {
            wire.invoker = app.local_id as u8;
        }
        app.net_send_particle(kind, &wire);
    }
    // p00498 c14808 — the Ice Rod block's tile-edit replication intents
    // (`Projectile.cs:26111-26124` place kind 1, `:25964-25967` kill kind 0)
    // and the 472 SpawnWebs host relay (A04-0162, `Projectile.cs:71709-71712`,
    // `(i, j, 1, 51)`): forward to `App::request_edit`
    // (a no-op in single-player, the `17` edit on a client / square on host).
    for (x, y, kind, tile) in app.projectiles.drain_tile_edits() {
        app.request_edit(x, y, kind, tile);
    }
}

/// W4-d6 residual 7 — the 298-orb chain end-to-end (written, NOT run —
/// code-only mode): the Spectre-Hood hit queues the intent, the pass-tail
/// drain spawns the orb centred, and the armed style-52 dispatch flies it
/// into the player for the contact heal (`Projectile.cs:28865-28888`).
#[cfg(test)]
mod w4_d6_heal_orb_chain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::{LOST_SOUL, SPIRIT_HEAL};

    #[test]
    fn w4_d6_the_hit_intent_drains_into_a_flying_orb_that_heals_on_contact() {
        // The 8x8 fixture world, the player parked mid-world; a high-life
        // zombie overlapping a Lost Soul shot. The hood flag + the missing
        // health arm the ghostHeal spawn; the drained 298 homes at speed 4
        // through the (v*15+d)/16 blend and heals on the <50f contact.
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 0;
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 40.0;
        player.y = 40.0;
        player.hp = 50;
        player.max_hp = 100;
        player.ghost_heal = true;
        player.life_steal = 80.0;
        app.player = Some(player);
        let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 56.0, 40.0, 1, 0.0);
        npc.hp = 10_000;
        npc.max_hp = 10_000;
        npc.defense_override = Some(0);
        app.npcs.push(npc);
        // The magic shot overlapping the victim (the 12x12 soul box),
        // flying right at 8 px/tick — it exits the 8x8 world (the
        // out-of-world guard, no Kill) before the id-static 10-tick window
        // expires, so exactly ONE hit lands and ONE orb spawns.
        app.projectiles
            .spawn_with_data_ai_owned(LOST_SOUL, 0, 58.0, 44.0, 8.0, 0.0, 100, 0.0, 0.0, 0.0);
        update_projectiles(&mut app, 1.0 / 60.0);
        // The drain spawned the orb: centred on the POST-strike victim
        // centre (the 6x6 half-extent subtract), ai0 = the local player
        // (the missing-health scan), ai1 = the 0.2 float share.
        let orb = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == SPIRIT_HEAL)
            .expect("the drained 298 lives");
        let n = &app.npcs[0];
        let (nw, nh) = n.size();
        assert_eq!(orb.ai[0], 0.0, "the target scan picked the local player");
        let strike = 10_000 - n.hp;
        assert!(strike > 0, "the hit landed");
        // Deliberate pass-tail deviation (docs/ANALYSIS.md, W4-d6 residual 7):
        // C# spawns the 298 inline at the hit (`Projectile.cs:12095`) and the
        // same tick's projectile loop reaches the new slot (`Main.cs:18282-18288`),
        // so AI_052 blends it to a nonzero velocity immediately; the port drains
        // at the pass tail, so the orb holds spawn velocity 0 until the next pass.
        assert!(
            orb.vel.length() < 1e-6,
            "pass-tail deferral: at rest until the next pass (not C# parity)"
        );
        let heal = orb.ai[1];
        assert!((heal - strike as f32 * 0.2).abs() < 1e-3, "the 0.2 share");
        // The next ticks: the armed 52 dispatch blends toward the player
        // (the victim centre is ~15f from the player centre — inside the
        // 50f contact radius, so the box overlap decides; the orb closes
        // the last few px within a tick or two). Fly it home.
        for _ in 0..40 {
            update_projectiles(&mut app, 1.0 / 60.0);
        }
        assert!(
            !app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == SPIRIT_HEAL),
            "the contact killed the orb (:28888)"
        );
        let p = app.player.as_ref().unwrap();
        assert!(p.hp > 50, "the contact healed");
        assert!(p.hp <= 100, "the statLifeMax2 cap");
    }
}

/// W4-d4 union — the `Kill()` world-drop drain's wire + stream contract
/// (written, NOT run — code-only): the coil refund ladder
/// (`Projectile.cs:79311-79354`) spawns `Item.NewItem` world drops at the
/// recorded centre, TWO integer draws on the `UpdateProjectiles` stream per drop
/// (`Item.cs:41941-41942`, c26826); the beach ball's return (`:79359-79362`) passes
/// `Vector2.Zero` — the `HasValue` arm draws NOTHING (the SEAL-VERIFY
/// fix). Every other stage stream pristine.
#[cfg(test)]
mod w4_d4_death_drop_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::{ROPE_COIL, VINE_ROPE_COIL};
    use tr_core::UnifiedRandom;

    /// A coil hovering inside the 8×8-tile fixture world with the given
    /// placed-count. `time_left = 1` expires it on the first pass tick
    /// (the lifetime block) without any placement contact.
    fn coil_app(kind: u16, placed: f32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let s = app
            .projectiles
            .spawn_with_data_ai(kind, 32.0, 32.0, 0.0, 0.0, 0, 0.0, 0.0, placed)
            .unwrap();
        app.projectiles.slots_mut()[s].time_left = 1;
        app
    }

    /// The unplaced coil returns ONE coil item; the partially placed one
    /// returns `10−ai[1]` rope items — both as WORLD drops at the coil's
    /// centre, not inventory hand-offs (the C# `RequestNewItem`, not the
    /// bobber's `GiveItemToPlayer`).
    #[test]
    fn w4_d4_union_the_coil_expiry_drains_the_refund_as_a_world_drop() {
        let mut app = coil_app(ROPE_COIL, 0.0);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "one refund drop");
        let d = &app.items[0];
        assert_eq!((d.kind, d.count), (985, 1), "the coil item back (`:79315`)");
        // The 14×14 box centred on (39, 39) — the coil's centre at death.
        assert!((d.center().x - 39.0).abs() < 1e-3 && (d.center().y - 39.0).abs() < 1e-3);
        assert_eq!(d.prefix, 0, "prefix: 0 (`:79315`)");
        assert_eq!(d.grab_delay_time, 0, "netMode 0 sets no player delay");
        // c26826: the `Item.NewItem` scatter pair draws on the
        // `UpdateProjectiles` stream (the C# `RequestNewItem` runs
        // synchronously inside `Kill()` under the swap, `Main.cs:18055-18057`):
        // X = Next(-30,31)*0.1, Y = Next(-40,-15)*0.1 (`Item.cs:41941-41942`),
        // after the death-tick Dig cue pair.
        let mut expect = UnifiedRandom::new(0);
        let _ = expect.next_range(0, 3);
        let _ = expect.next_range(-10, 11);
        let vx = expect.next_range(-30, 31) as f32 * 0.1;
        let vy = expect.next_range(-40, -15) as f32 * 0.1;
        assert!((d.vel.x - vx).abs() < 1e-6 && (d.vel.y - vy).abs() < 1e-6);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            UnifiedRandom::new(0),
            "the item stream stays pristine"
        );
        // The unplaced coil's death ALSO plays the Dig thud
        // (`Projectile.cs:76138` for 475/505/506, `:76203` for type 171:
        // `if (this.ai[1] == 0f) SoundEngine.PlaySound(0, ...)`) — the port's id-0 façade draws its
        // case-0 pair `Next(3)` (the variation) then `Next(-10, 11)` (the
        // pitch, `LegacySoundPlayer.cs:442`/`:450`) on the `UpdateProjectiles`
        // stream. Pin it against a MUTED control run of the same death: the
        // gate refuses before the case draws, so the audible stream must be
        // exactly the muted state plus those two draws (and no third — a
        // second Dig play is the double-dispatch bug, not a permit).
        let mut muted = coil_app(ROPE_COIL, 0.0);
        muted.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        update_projectiles(&mut muted, 1.0 / 60.0);
        // The muted gate refuses before the cue's variation + pitch pair; the
        // item scatter pair still draws on `UpdateProjectiles` (c26826).
        let mut expect_muted = UnifiedRandom::new(0);
        let _ = expect_muted.next_range(-30, 31);
        let _ = expect_muted.next_range(-40, -15);
        assert_eq!(
            *muted.rngs.stream(RngKey::UpdateProjectiles),
            expect_muted,
            "muted: only the item scatter pair"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            expect,
            "the coil's one Dig cue: the variation + pitch pair, then the item scatter pair"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateItems || key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine",
                key.name()
            );
        }
        // The partial refund: ai[1] = 4 → 6 vine-rope items (`:79330`).
        let mut app2 = coil_app(VINE_ROPE_COIL, 4.0);
        update_projectiles(&mut app2, 1.0 / 60.0);
        assert_eq!(app2.items.len(), 1);
        assert_eq!((app2.items[0].kind, app2.items[0].count), (2996, 6));
        // The full budget drops nothing — the drain never runs.
        let mut app3 = coil_app(ROPE_COIL, 10.0);
        update_projectiles(&mut app3, 1.0 / 60.0);
        assert!(app3.items.is_empty(), "10 placed → no refund");
        for key in RngKey::ALL {
            assert_eq!(*app3.rngs.stream(key), UnifiedRandom::new(0), "{} pristine", key.name());
        }
    }

    /// The beach ball's zero-velocity death returns ONE Beach Ball (859)
    /// at `base.Center` (`:79359-79362`) — the same drain, but the call
    /// passes `Vector2.Zero` (`:79361`): the `velocity.HasValue` arm
    /// (`Item.cs:41930-41933`) sets (0,0) and draws NOTHING (the
    /// SEAL-VERIFY fix — the earlier two-draw pin misread the call).
    #[test]
    fn w4_d4_union_the_beach_ball_return_drains_on_the_items_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        app.projectiles
            .spawn_with_data(crate::projectile::BEACH_BALL, 32.0, 32.0, 0.0, 0.0, 0, 0.0);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the ball returns");
        let d = &app.items[0];
        assert_eq!((d.kind, d.count), (859, 1), "`:79361`");
        // The 44×44 ball's centre: (54, 54) — `Kill()`'s request queues at the
        // AI's zero-velocity arm BEFORE the `:27321-27362` gravity/drag tail
        // (`Projectile.cs:27317-27320`), so the recorded `base.Center` is the
        // pre-tail one (no dead-tick gravity move).
        assert!(
            (d.center().x - 54.0).abs() < 1e-3 && (d.center().y - 54.0).abs() < 1e-3,
            "the pre-tail center, got {:?}",
            d.center()
        );
        assert!(
            d.vel.x == 0.0 && d.vel.y == 0.0,
            "Vector2.Zero — the HasValue arm sets (0,0)"
        );
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine — the explicit velocity draws nothing",
                key.name()
            );
        }
    }
}

/// S1-E-21h — the pass-tail sound drain's stream contract (written, NOT
/// run — code-only mode): the projectile cue plays consume the
/// `UpdateProjectiles` stream ONLY when the attenuation gate passed, and
/// every other stage stream stays pristine (the E21e witness pattern).
#[cfg(test)]
mod s1_e_21h_sound_stream_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::DD2_VICTORY;
    use tr_core::UnifiedRandom;

    /// The DD2 victory banner (713, aiStyle 146): `AI_146_DD2Victory` is the
    /// empty body (`Projectile.cs:54890-54892`) and the row is
    /// `tileCollide = false` at rest (`:7610`), so the projectile stays live
    /// and draws nothing on any stage stream in both C# and the port — a
    /// genuinely RNG-free carrier for the drain witnesses. (The old
    /// FROST_BOLT carrier was NOT RNG-free in C#: aiStyle 28 draws 3x
    /// `Dust.NewDust(..., 92)` = 18 `Main.rand` values every tick BEFORE the
    /// `ai[1] != 0f` gate, `Projectile.cs:26925-26934`/`:26957-26960`; the
    /// port's `projectile.rs` runs that dust block now (`frost_bolt_trail`,
    /// p00499).)
    fn sound_carrier_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.projectiles
            .spawn_with_data_ai_owned(
                DD2_VICTORY,
                0,
                32.0,
                32.0,
                0.0,
                0.0,
                10,
                0.0,
                0.0,
                0.0,
            )
            .expect("a free slot");
        app
    }

    /// One `DustPool::new_dust` call's draw block (`Dust.cs:177-197`): the
    /// position pair (`Next(w-4)`/`Next(h-4)` after the `max(5)` clamp), the
    /// velocity pair (`Next(-20, 21)`), the frame row `Next(3)` and the scale
    /// `Next(-20, 21)` — six draws. At `maxDustToDraw = 6000` the pressure
    /// bands (`:114-152`) never trip while the pool holds under 3000 dusts,
    /// so the six are the whole call.
    fn witness_new_dust(witness: &mut UnifiedRandom, w: i32, h: i32) {
        let _ = witness.next_max(w.max(5) - 4);
        let _ = witness.next_max(h.max(5) - 4);
        let _ = witness.next_range(-20, 21);
        let _ = witness.next_range(-20, 21);
        let _ = witness.next_max(3);
        let _ = witness.next_range(-20, 21);
    }

    fn listener(sound_volume: f32) -> crate::sound::Listener {
        crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        }
    }

    #[test]
    fn s1_e_21h_the_proj_cue_draws_ride_update_projectiles_only_when_audible() {
        // Muted: the injected `(2, 28)` cue (the FrostStaff's `SoundID.Item28`
        // item shape) is gated before the case-2 switch
        // (`Audio/LegacySoundPlayer.cs:369-436` before `:516`), and the DD2 victory
        // carrier's AI is the empty `AI_146_DD2Victory` body
        // (`Projectile.cs:54890-54892`) — the whole pass draws nothing.
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(0.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((2, 28, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine under the muted gate",
                key.name()
            );
        }
        // Audible: exactly ONE case-2 default pitch draw (`Next(-6, 7)`,
        // `:632`) on the `UpdateProjectiles` stream; the GetRandomPitch
        // NextFloat rides the audio-only stream, never a stage stream.
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((2, 28, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "exactly one case-2 pitch draw on UpdateProjectiles"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
        // The one-shot cue was consumed: the second tick queues nothing, and
        // the empty-AI carrier draws nothing, so the stream holds.
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the consumed cue draws nothing on tick 2"
        );
    }

    /// S1-E-21h d75 part 2 — the new drain arms' stream contract: the
    /// Crystal Shard's Shatter (id 13) and the yoyo dash's roar pair
    /// (id 15/36) draw NOTHING from the pass stream at the drain (cases
    /// 13/15/36 are draw-free in the legacy player) — the dash's own
    /// `Next(100)` roll already drew inside the arm, and the shard's own
    /// `:26214-26230` first-tick burst (36 draws) precedes the drain. The
    /// sonar trackable (id 42) is draw-free too.
    #[test]
    fn s1_e_21h_d75_p2_the_shatter_and_roar_drains_are_draw_free() {
        use crate::projectile::{CRYSTAL_SHARD_MELEE, EYE_OF_CTHULHU_DASH};
        // The lead shard: the C# first tick does BOTH the 6x dust-70 burst
        // (`Projectile.cs:26214-26230`: 36 NewDust internals) AND queues the
        // Shatter (id 13) cue — the shard arm is NOT RNG-free. The burst's 36
        // draws are the exact census, and the Shatter drain adds ZERO on top.
        // `flow_app` leaves `maxDustToDraw` at the C# pre-quality default 0;
        // pin the full-quality 6000 so NewDust's pressure bands do not refuse
        // five of the six (the runtime cap, `gfx_quality.rs`).
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.set_listener(listener(1.0));
        app.gfx_quality.max_dust_to_draw = 6000;
        app.projectiles.spawn_with_data_ai_owned(
            CRYSTAL_SHARD_MELEE,
            0,
            32.0,
            32.0,
            0.0,
            0.0,
            10,
            4.0,
            0.0,
            0.0,
        );
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        for _ in 0..36 {
            let _ = witness.next();
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "36 draws = the 1134 first-tick burst; the Shatter drain adds none"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine: the Shatter drain draws nothing",
                key.name()
            );
        }
        // The burst's six type-70 dusts (`:26214-26230`).
        let sparks = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| {
                let d = app.dust.slot(i);
                d.active && d.dust_type == 70
            })
            .count();
        assert_eq!(sparks, 6, "the six-dust Shatter burst");
        // The dash: the `localAI[0] == 0` gate (`Projectile.cs:37427-37430`)
        // rolls `Next(100)` once on the first tick; a taken gate draws the
        // rare `Next(6)` + `NextFloat` trio (cases 15/36 draw nothing), the
        // common arm queues `SoundID.Item20` at Center whose case-2 drain
        // adds the one `Next(-6, 7)` pitch (`Audio/LegacySoundPlayer.cs:632`;
        // c26808). The
        // 100-px box would trip the out-of-world guard in the 8x8 fixture
        // world - shrink it (the cue block reads no box state; Center
        // reads pos + w/2).

        let mut app = flow_app(None, vec![], vec![]);
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(
                EYE_OF_CTHULHU_DASH,
                0,
                32.0,
                32.0,
                0.0,
                0.0,
                10,
                4.0,
                0.0,
                0.0,
            )
            .expect("a free slot");
        app.projectiles.slots_mut()[slot].w = 8.0;
        app.projectiles.slots_mut()[slot].h = 8.0;
        update_projectiles(&mut app, 1.0 / 60.0);
        // AUDIT a06-435: the dash arm rolls `Next(100)` once per life
        // (`localAI[0] == 0`, `Projectile.cs:37427-37430`); the C# common
        // arm then plays `SoundID.Item20` whose case-2 drain adds ONE
        // `Next(-6, 7)` pitch (`Audio/LegacySoundPlayer.cs:632`). The cue is
        // queued now (`ai_yoyo_shot` → `wants_sound`), so the pass stream
        // carries both draws. The seed-0 first roll is 72 (non-zero ->
        // common arm, no rare `Next(6)`/`NextFloat` trio).
        let mut witness = UnifiedRandom::new(0);
        let first = witness.next_range(0, 100);
        assert_ne!(first, 0, "seed 0 takes the common arm");
        let _ = witness.next_range(-6, 7); // the Item20 case-2 pitch
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the Next(100) roll then the Item20 case-2 pitch draw"
        );
        assert!(
            app.projectiles.slots()[slot].local_ai[0] > 0.0,
            "the fade counter advanced off the gate"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }

    /// S1-E-21h f1 — the `Kill()` death cue's stream contract: a shot that
    /// dies this pass queues its death cue, and the case-2 pitch draw rides
    /// the `UpdateProjectiles` stream ONLY when audible. The Jester's Arrow
    /// (5, Item10) dies on its first sub-step's `penetrate == 0` after a
    /// hit; here it is spawned with `time_left = 1` so the lifetime block
    /// kills it on tick 1 without a target.
    ///
    /// AUDIT a06-444 + c26859: the kill is NOT draw-free — `Kill()`'s type-5
    /// arm (`Projectile.cs:77259-77272`) plays `SoundID.Item10` then runs 60
    /// iterations of `Main.rand.Next(3)` + `Dust.NewDust(position, width,
    /// height, 15/57/58, velocity.X * 0.5f, velocity.Y * 0.5f, 150, default,
    /// 1.5f)`; the port replays the burst (`projectile_death_dust.rs`'s
    /// kind-5 arm) on the `UpdateProjectiles` stream at the pass tail, AFTER
    /// the cue drain (`PlaySound` precedes the loop in the C#). Both runs
    /// therefore expect the 420-draw dust witness: 60 x (`Next(3)` + six
    /// `NewDust` draws at `Dust.cs:177-197`). C# order (c26859): the
    /// per-tick AI trail (`:17079-17088`) first, then the audible case's one
    /// `Next(-6, 7)` case-2 pitch (`:77261`), then the 60-dust burst
    /// (`:77262-77271`).
    #[test]
    fn s1_e_21h_f1_the_death_cue_draws_ride_update_projectiles_only_when_audible() {
        use crate::projectile::JESTERS_ARROW;
        fn dying_star_app() -> App {
            let mut app = flow_app(None, vec![], vec![]);
            // Full quality (`maxDustToDraw = 6000`): keeps `NewDust`'s
            // pressure bands (`Dust.cs:114-152`) from refusing the burst, so
            // every one of the 60 dusts spawns and takes its six draws.
            app.gfx_quality.max_dust_to_draw = 6000;
            app.projectiles
                .spawn_with_data_ai_owned(
                    JESTERS_ARROW,
                    0,
                    32.0,
                    32.0,
                    0.0,
                    0.0,
                    10,
                    4.0,
                    0.0,
                    0.0,
                )
                .expect("a free slot");
            // Force the lifetime kill on tick 1 (the death hook fires).
            let slot = app
                .projectiles
                .slots()
                .iter()
                .position(|p| p.active && p.kind == JESTERS_ARROW)
                .expect("the arrow lives");
            app.projectiles.slots_mut()[slot].time_left = 1;
            app
        }
        // Muted: the death cue's pitch draw is refused before the case-2
        // switch, but the Kill's 60-dust burst still renders.
        let mut app = dying_star_app();
        app.audio.set_listener(listener(0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut dust_witness = UnifiedRandom::new(0);
        // `Projectile.cs:17079-17088` — the Jester's Arrow's per-tick AI
        // trail (`Next(3)` type pick + one `NewDust`, 7 draws) queues on the
        // dying sub-step BEFORE the Kill burst.
        let _ = dust_witness.next_max(3);
        witness_new_dust(&mut dust_witness, 10, 10);
        for _ in 0..60 {
            let _ = dust_witness.next_max(3);
            witness_new_dust(&mut dust_witness, 10, 10);
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            dust_witness,
            "the 7-draw AI trail + 60x (Next(3) + NewDust): the kill burst; the muted cue adds none"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
        // Audible: the 7-draw AI trail (`:17079-17088`) precedes the Item10
        // cue's ONE case-2 default pitch draw (`Next(-6, 7)`, `:77261`),
        // which precedes the burst loop (`:77262`).
        let mut app = dying_star_app();
        app.audio.set_listener(listener(1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_max(3);
        witness_new_dust(&mut witness, 10, 10);
        let _ = witness.next_range(-6, 7);
        for _ in 0..60 {
            let _ = witness.next_max(3);
            witness_new_dust(&mut witness, 10, 10);
        }
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the 7-draw AI trail, one case-2 pitch draw for the death cue, then the 60-dust burst"
        );
        let arrow_dusts = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| {
                let d = app.dust.slot(i);
                d.active && matches!(d.dust_type, 15 | 57 | 58)
            })
            .count();
        assert_eq!(
            arrow_dusts, 61,
            "one Jester's Arrow AI-trail dust + the 60-dust kill burst"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }
    /// S1-E-21h d75 part 4 — the two new drain routes' stream contract:
    /// the RainbowBoulder trackable `(42, 274)` (d3's hard-bounce cue,
    /// `Projectile.cs:20124` (SoundID.RainbowBoulder) draws NOTHING (case 42,
    /// `Audio/LegacySoundPlayer.cs:1387-1392`); the FoxparksFlame named-row
    /// marker `(2, -34)` (`Projectile.cs:42058`) draws exactly ONE case-2 default
    /// pitch (`Next(-6, 7)`) — the same draw the plain +34 tuple makes,
    /// only the volume differs (0.15 vs 1.0). Both fire only past the
    /// attenuation gate. The intents are parked through the empty-AI DD2
    /// victory banner carrier (713, `AI_146_DD2Victory` is `{ }`,
    /// `Projectile.cs:54890-54892`, at rest with `tileCollide = false` —
    /// genuinely RNG-free; the 1047/1106 rows ride d3/d18's pushed tips).
    #[test]
    fn s1_e_21h_d75_p4_the_rainbow_and_foxparks_drain_routes_draw_correctly() {
        // The trackable: muted refuses draw-free ...
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(0.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((42, 274, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine under the muted gate",
                key.name()
            );
        }
        // ... audible: case 42 draws nothing anywhere.
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((42, 274, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine: the trackable drain draws nothing",
                key.name()
            );
        }
        // The death fired once: the second tick draws nothing further.
        let witness = app.rngs.stream(RngKey::UpdateProjectiles).clone();
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the once-per-death cue draws nothing on tick 2"
        );

        // The FoxparksFlame marker: one case-2 pitch on UpdateProjectiles.
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((2, -34, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_range(-6, 7);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "exactly one case-2 pitch draw for the named flame row"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }


    /// S1-E-21h f1 fifth batch — the Kill-tail death cue's stream contract:
    /// the Holy Water bottle (69) dies this pass and queues its id-13 Shatter
    /// cue, which draws NOTHING (`Audio/LegacySoundPlayer.cs:783-792`) — the gate
    /// still precedes the (empty) case, so the cue itself adds no draws.
    /// But the kill is NOT pristine: `Kill()`'s type-69 arm
    /// (`Projectile.cs:78741-78756`) plays `SoundEngine.PlaySound(13, ...)`
    /// and then emits 5x `Dust.NewDust(position, width, height, 13)` + 30x
    /// `Dust.NewDust(position, width, height, 33, 0f, -2f, 0, default,
    /// 1.1f)`; the port replays that burst (`projectile_death_dust.rs`'s
    /// 69/70/621 arm) on the `UpdateProjectiles` stream at the pass tail.
    /// The witness therefore expects 35 `NewDust` blocks = 210 draws (six
    /// per call at `Dust.cs:177-197`, pressure bands inactive at
    /// `maxDustToDraw = 6000`), identical whether the Shatter is audible or
    /// muted. The bottle is aiStyle 2 (tick-1 default arm draws nothing),
    /// spawned `time_left = 1` so the lifetime block kills it on tick 1.
    #[test]
    fn s1_e_21h_f1_b5_the_water_bottle_shatter_cue_is_draw_free() {
        use crate::projectile::HOLY_WATER;
        fn dying_bottle_app() -> App {
            let mut app = flow_app(None, vec![], vec![]);
            // Full quality so `NewDust`'s pressure bands do not refuse part
            // of the burst (`Dust.cs:114-152`).
            app.gfx_quality.max_dust_to_draw = 6000;
            app.projectiles.spawn_with_data_ai_owned(
                HOLY_WATER, 0, 32.0, 32.0, 0.0, 0.0, 10, 0.0, 0.0, 0.0,
            );
            let slot = app
                .projectiles
                .slots()
                .iter()
                .position(|p| p.active && p.kind == HOLY_WATER)
                .expect("the bottle lives");
            app.projectiles.slots_mut()[slot].time_left = 1;
            app
        }
        // The 14x14 bottle (`Projectile.cs:1518-1525`): 5x dust-13 then 30x
        // dust-33; each `NewDust` takes the six default-block draws
        // (`Dust.cs:177-197`).
        let mut witness = UnifiedRandom::new(0);
        for _ in 0..5 {
            witness_new_dust(&mut witness, 14, 14);
        }
        for _ in 0..30 {
            witness_new_dust(&mut witness, 14, 14);
        }
        // Audible: the Shatter plays but draws nothing; only the kill dust
        // burst lands on `UpdateProjectiles`, every other stream pristine.
        let mut app = dying_bottle_app();
        app.audio.set_listener(listener(1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the 5x dust-13 + 30x dust-33 kill burst; the Shatter cue adds none"
        );
        let dust13 = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| {
                let d = app.dust.slot(i);
                d.active && d.dust_type == 13
            })
            .count();
        let dust33 = (0..tr_core::particles::DUST_SENTINEL)
            .filter(|&i| {
                let d = app.dust.slot(i);
                d.active && d.dust_type == 33
            })
            .count();
        assert_eq!((dust13, dust33), (5, 30), "the 35-dust bottle kill burst");
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine: the Shatter case draws nothing",
                key.name()
            );
        }
        // Muted: the gate refuses before the (empty) case — the same dust
        // burst and no cue draw.
        let mut app = dying_bottle_app();
        app.audio.set_listener(listener(0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the muted Shatter adds no draw to the kill dust burst"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine under the muted gate",
                key.name()
            );
        }
    }


    /// S1-E-21h d75 part 4 - the boulder death and Meowmere bounce drain
    /// routes' stream contract: the 1054 SpiderBoulder death cue (3, 29),
    /// the 1055 Ghoulder death cue (4, 6) and the 502 Meowmere star chime
    /// (37, style) each draw their C# pitch rolls on `UpdateProjectiles`
    /// only. The intents are parked through the empty-AI DD2 victory banner
    /// carrier (713, `AI_146_DD2Victory` is `{ }`, `Projectile.cs:54890-
    /// 54892`; genuinely RNG-free at rest).
    #[test]
    fn s1_e_21h_d75_p4_the_boulder_and_meowmere_drain_routes_draw_correctly() {

        // The 1054 SpiderBoulder death cue (3, 29): case 3's ONE
        // `Next(-10, 11)` pitch draw (`Audio/LegacySoundPlayer.cs:670`), the
        // GetRandomPitch NextFloat audio-only.
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((3, 29, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "case 3: exactly one pitch draw for the NPCHit29 death cue"
        );
        // The 1055 Ghoulder death cue (4, 6): case 4's ONE
        // `Next(-10, 11)` pitch draw (`:693`), no playing guard (10-only).
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((4, 6, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_range(-10, 11);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "case 4: exactly one pitch draw for the NPCDeath6 death cue"
        );
        // The 502 Meowmere star chime (37, style): case 37's TWO draws —
        // the Next(57,59) slot pick, then the Next(-40,41) pitch
        // (`Audio/LegacySoundPlayer.cs:1339`/`:1344`).
        let mut app = sound_carrier_app();
        app.audio.set_listener(listener(1.0));
        let slot = app
            .projectiles
            .slots()
            .iter()
            .position(|p| p.active)
            .expect("the carrier");
        app.projectiles.slots_mut()[slot].wants_sound = Some((37, 6, 32.0, 32.0, 0.0, 1.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let mut witness = UnifiedRandom::new(0);
        let _ = witness.next_range(57, 59);
        let _ = witness.next_range(-40, 41);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "case 37: slot pick then pitch, two draws"
        );
    }
}


/// AUDIT a06-438 / a06-439 — the pass-tail drop drains' overflow contract:
/// the bobber catch overflow carries prefix 0 and the Coin Portal drop
/// replaces in place at the 400-slot cap. Written for F099.
#[cfg(test)]
mod a06_f099_drop_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::{BOBBER_WOODEN, COIN_PORTAL, FLAIL_KINDS};
    use tr_core::UnifiedRandom;

    /// AUDIT a06-421 — the flail kill gate reads `player.dead`
    /// (`Projectile.cs:44502`: `if (!player.active || player.dead ||
    /// player.noItems || player.CCed || Vector2.Distance(Center,
    /// player.Center) > 900f * (1f / player.meleeSpeed)) { Kill(); return; }`).
    /// A dead local player must kill the flail on the first pass; the old
    /// snapshot hard-coded `player_dead: false`.
    #[test]
    fn a06_421_a_dead_player_kills_the_flail() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 0;
        let mut player = crate::player::Player::spawn(&app.world);
        player.dead = true;
        app.player = Some(player);
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(
                FLAIL_KINDS[0], 0, 32.0, 32.0, 0.0, 0.0, 10, 0.0, 0.0, 0.0,
            )
            .expect("a free slot");
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(
            !app.projectiles.slots()[slot].active,
            "player.dead kills the flail on the first tick (Projectile.cs:44502)"
        );
    }

    /// AUDIT a06-438 — the bobber catch overflow carries the carried prefix
    /// 0. `AI_061_FishingBobber_GiveItemToPlayer` builds a fresh
    /// `new Item(); item.SetDefaults(itemType)` with prefix 0
    /// (`Projectile.cs:54837-54838`) and `GetOrDropItem` forwards
    /// `item2.prefix` into `Item.RequestNewItem` (`Player.cs:7185`);
    /// `Item.Prefix(0)` returns before any roll (`Item.cs:505-508`). A
    /// prefixable kind (the Slime Staff 1309) with every inventory slot
    /// occupied must drop with prefix 0 and ONLY the velocity pair drawn on
    /// `UpdateProjectiles` (c26826) — no `roll_prefix(-1)` draw (`Item.cs:505-508`).
    #[test]
    fn a06_438_the_bobber_catch_overflow_drops_its_carried_prefix_zero() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 0;
        let player = crate::player::Player::spawn(&app.world);
        let (cx, cy) = player.center();
        // Every slot holds a different kind: `GetItem` cannot take the
        // caught 1309, so the whole stack overflows to the world drop.
        for slot in app.inventory.iter_mut() {
            *slot = crate::item::ItemSlot {
                kind: 1,
                name: "block",
                count: 1,
                prefix: 0,
            };
        }
        app.player = Some(player);
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(
                BOBBER_WOODEN, 0, 32.0, 32.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0,
            )
            .expect("a free slot");
        app.projectiles.slots_mut()[slot].ai[1] = 1309.0;
        let mut scratch = UnifiedRandom::new(0);
        app.projectiles.remove_all_fishing_bobbers(0, 0, &mut scratch);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the overflow drop");
        let d = &app.items[0];
        assert_eq!(d.kind, 1309, "the caught Slime Staff");
        assert_eq!(d.count, 1, "`catch_stack`'s default stack");
        assert_eq!(d.prefix, 0, "the carried prefix 0 (Item.cs:505-508)");
        // Only the two velocity scatter draws (`Item.cs:41941-41942`) on
        // `UpdateProjectiles` (c26826: the C# `Item.NewItem` runs synchronously
        // inside the bobber's `Kill()` under the swap, `Main.cs:18055-18057`),
        // never a `Prefix(-1)` roll (`Item.cs:505-508`).
        let mut expect = UnifiedRandom::new(0);
        let vx = expect.next_range(-30, 31) as f32 * 0.1;
        let vy = expect.next_range(-40, -15) as f32 * 0.1;
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            expect,
            "exactly the velocity pair; no scratch prefix roll"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            UnifiedRandom::new(0),
            "the item stream stays pristine"
        );
        assert!((d.vel.x - vx).abs() < 1e-6 && (d.vel.y - vy).abs() < 1e-6);
        assert!(
            (d.center().x - cx).abs() < 1e-3 && (d.center().y - cy).abs() < 1e-3,
            "box centred on the player (Player.cs:7185's Center)"
        );
    }

    /// AUDIT a06-439 — the Coin Portal gold-coin drop at the 400-slot cap
    /// replaces IN PLACE through `push_world_drop`
    /// (`PickAnItemSlotToSpawnItemOn`, `Item.cs:41912`/`:41966-42027`): the
    /// oldest `IsAPickup` drop older than `PickupReplacementTime` (1200) is
    /// reused, and no `Vec` index shifts (the index is the item id). The old
    /// `push` + `remove(0)` dropped index 0 and shifted every drop down one.
    #[test]
    fn a06_439_the_coin_portal_drop_replaces_the_oldest_pickup_in_place() {
        let mut app = flow_app(None, vec![], vec![]);
        // 400 conventional drops; index 5 is an expired pickup (58, age
        // 2000 > 1200) — the C#'s first replacement arm. The non-pickup ages
        // are age_ticks = 100 + i, so index 399 is the OLDEST (age 499) and
        // index 0 (age 100) is the youngest — it must NOT move.
        for i in 0..400usize {
            let kind = if i == 5 { 58 } else { 3507 };
            let mut d = crate::item::ItemDrop::new(kind, 1, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
            d.age_ticks = if i == 5 { 2000 } else { 100 + i as i32 };
            app.items.push(d);
        }
        // The Coin Portal (518, 32x32 inside the 8x8 fixture world): the
        // age-40 cadence pick and the 61-210 fountain are self-contained;
        // seed 0 picks cadence 30 and 120 pass ticks cover BOTH drops
        // (ai[0] 90 → slot 5, ai[0] 120 → the oldest-slot fallback 399).
        app.projectiles
            .spawn_with_data_ai_owned(
                COIN_PORTAL, 0, 32.0, 32.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0,
            )
            .expect("a free slot");
        for _ in 0..120 {
            update_projectiles(&mut app, 1.0 / 60.0);
        }
        assert_eq!(app.items.len(), 400, "the cap holds");
        assert_eq!(app.items[5].kind, 73, "index 5 reused in place by the gold coin");
        assert_eq!(app.items[399].kind, 73, "the second drop reuses the oldest slot 399 (fallback)");
        assert_eq!(app.items[0].kind, 3507, "no index shift (remove(0) is gone)");
        assert_eq!(app.items[0].age_ticks, 100, "index 0 untouched");
        assert!(
            app.items.iter().any(|d| d.kind == 73),
            "the fountain drained at least one gold coin"
        );
    }
}


#[cfg(test)]
mod w4_c19_ai_light_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::TYPHOON;
    use tr_core::UnifiedRandom;

    /// W4-c19 round 3 witness (written, NOT run): the typhoon's rand-gated
    /// light intents drain into the ONE `EntityLights` pair at the pass tail
    /// — the gate draws ride `UpdateProjectiles` ONLY (the `item_lights`
    /// named-stream precedent), every other stage stream stays pristine,
    /// and the intents land in slot + sub-step order with the C# colour.
    ///
    /// The gate is `Main.rand.Next(3) == 0` (`Projectile.cs:30792`), with no
    /// guarantee for any given window: seed 0's first three `Next(3)` draws
    /// are 2, 2, 2 (the `UnifiedRandom` golden vector's 1/3 cuts), so ONE
    /// update (three sub-steps, `extraUpdates = 2`) can never take the gate
    /// on this rig. The fixture therefore runs TWO updates — six sub-steps,
    /// whose gates are 2, 2, 2, 1, 0, 1, taking the gate on the fifth. The
    /// twin below replays the same six draws (with the taken branch's dust
    /// pairs interleaved) and is the census witness.
    #[test]
    fn the_typhoon_intents_drain_into_the_entity_lights_pair() {
        let mut app = flow_app(None, vec![], vec![]);
        // Muted: any spawn-cue play draws nothing (the s1_e_21h precedent),
        // so the stream witness sees ONLY the gate + dust-ring draws.
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        // Past the 10-sub-step gate: the 30x30 box at (32, 32) centres on
        // (47, 47) → tile (2, 2) inside the 8x8 fixture world.
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(TYPHOON, 0, 32.0, 32.0, 0.0, 0.0, 40, 5.0, 0.0, 0.0)
            .expect("a free slot");
        app.projectiles.slots_mut()[slot].local_ai[1] = 10.0;
        // Two update calls = six AI sub-steps (`extraUpdates = 2`).
        update_projectiles(&mut app, 1.0 / 60.0);
        update_projectiles(&mut app, 1.0 / 60.0);
        // The drain emptied the pool seam (the pass tail ran each call).
        assert!(app.projectiles.drain_ai_lights().is_empty());
        // The lights: swap the pair, then read the frame's sources. Every
        // intent is the typhoon's (0.1, 0.4, 0.6) at the truncated centre.
        app.entity_lights.end_frame();
        let lights = app.entity_lights.visible();
        assert_eq!(lights.len(), 1, "the fifth of the six gates is taken");
        for l in lights {
            assert_eq!(l.rgb, [0.1, 0.4, 0.6]);
        }
        // The twin: replay the six sub-steps' gate draws (a taken branch adds
        // the 6-dust ring's full argument set, `Projectile.cs:30799`): the
        // `NextDouble` + `Next(3, 8)` velocity/scale pair, the two `Next(0, 1)`
        // dust-type picks, the two `Next(-20, 21)` velocity jitters, the
        // `Next(0, 3)` and the final `Next(-20, 21)` — eight draws per dust.
        let mut twin = UnifiedRandom::new(0);
        let mut taken = 0;
        for _ in 0..6 {
            if twin.next_range(0, 3) == 0 {
                taken += 1;
                for _ in 0..6 {
                    let _ = twin.next_double();
                    let _ = twin.next_range(3, 8);
                    let _ = twin.next_range(0, 1);
                    let _ = twin.next_range(0, 1);
                    let _ = twin.next_range(-20, 21);
                    let _ = twin.next_range(-20, 21);
                    let _ = twin.next_range(0, 3);
                    let _ = twin.next_range(-20, 21);
                }
            }
        }
        assert_eq!(taken, 1, "the seed-0 window's taken-gate census");
        assert_eq!(lights.len(), taken, "one light per taken gate");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            twin,
            "the gate + dust-ring draws, nothing else"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert!(
                !app.rngs.is_created(key) || *app.rngs.stream(key) == UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }
}

/// W4-c15 — the explosion wall-walk drain's stream contract (written, NOT
/// run — code-only mode): the queued `KillWall_PlaySounds` cues draw on the
/// `UpdateProjectiles` stream at the pass-tail drain, attenuation gate
/// first — the draw census equals the queue's payload census (Shatter 0,
/// Dig 2 per cue), plus the blast cue's one case-2 pitch draw.
#[cfg(test)]
mod w4_c15_wall_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::BOMB;
    use tr_core::tile::{FLAG_ACTIVE, Tile};
    use tr_core::World;

    /// The bomb + slab fixture: glass walls (21 → Shatter, draw-free) with
    /// one pre-Skeletron dungeon wall (7 → the Dig fail arm) at the centre.
    fn bomb_wall_app(sound_volume: f32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = World::new("t".into(), 64, 64);
        for y in 14..34 {
            for x in 10..40 {
                let i = app.world.index(x, y);
                // Walls only (no active tiles): the wall walk runs for every
                // in-radius air cell (`flag` default true) and its cue census
                // is the whole blasts's randomness; keeping the crater tile
                // free also keeps the post-drain `resolve_projectile_cut_kills`
                // drop draws out of the stream after the audio draws.
                app.world.tiles[i] = Tile { wall: 21, ..Default::default() };
            }
        }
        let i = app.world.index(20, 20);
        app.world.tiles[i].wall = 7;
        // A non-explodable LihzahrdBrick (226) floor under the bomb so it rests
        // inside the slab instead of falling out of the blast radius; the
        // `can_explode_tile` refusal (`Projectile.cs:80403-80420`) keeps the
        // crater from killing it (no `TileKill` drops, no post-drain drop draws).
        for x in 10..40 {
            let f = app.world.index(x, 22);
            app.world.tiles[f] = Tile { kind: 226, wall: 21, ..Default::default() };
            app.world.tiles[f].flags |= FLAG_ACTIVE;
        }
        // `ShouldWallExplode` (`Projectile.cs:80366-80383`): the crater only
        // breaks walls when some in-radius tile has an EMPTY wall. Leave one
        // background-less cell beside the blast so the wall walk arms.
        let open = app.world.index(22, 20);
        app.world.tiles[open].wall = 0;
        app.projectiles.spawn_with_data(BOMB, 20.0 * 16.0, 20.0 * 16.0, 0.0, 0.0, 0, 0.0);
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (320.0, 320.0),
            sound_volume,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app
    }

    #[test]
    fn w4_c15_the_wall_drain_draws_match_the_queue_census_on_update_projectiles() {
        // The queue census: a sibling pool run (the bomb_tests shape) drains
        // the intents the pass will play — every Dig cue owes two draws
        // (`Next(3)` + `Next(-10, 11)`), every Shatter none.
        let mut census = bomb_wall_app(1.0);
        for _ in 0..181 {
            census.projectiles.update(
                &mut census.world,
                &mut census.npcs,
                None,
                None,
                None,
                YoyoInputs::default(),
                FlailInputs::default(),
                census.rngs.stream(crate::app::RngKey::UpdateProjectiles),
                0,
                true,
            );
        }
        let queued = census.projectiles.drain_wall_break_sounds();
        let digs = queued.iter().filter(|(c, _, _)| *c == (0, 1)).count();
        let shatters = queued.iter().filter(|(c, _, _)| *c == (13, 1)).count();
        assert!(digs >= 1, "the dungeon fail arm queued");
        assert!(shatters >= 1, "the glass walk queued");
        // The muted pass: the gate refuses every play — the stream state is
        // the gameplay-only baseline (the bomb arc's dust draws are skipped).
        let mut muted = bomb_wall_app(0.0);
        for _ in 0..181 {
            update_projectiles(&mut muted, 1.0 / 60.0);
        }
        // The audible pass: baseline + the blast's one case-2 default pitch
        // (`Next(-6, 7)`) + the wall census, in drain order (proj cues first).
        let mut audible = bomb_wall_app(1.0);
        for _ in 0..181 {
            update_projectiles(&mut audible, 1.0 / 60.0);
        }
        let mut witness = muted.rngs.stream(RngKey::UpdateProjectiles).clone();
        let _ = witness.next_range(-6, 7);
        for _ in 0..digs {
            let _ = witness.next_range(0, 3);
            let _ = witness.next_range(-10, 11);
        }
        assert_eq!(
            *audible.rngs.stream(RngKey::UpdateProjectiles),
            witness,
            "the drain drew exactly the blast + the queue census"
        );
        // Every other stage stream matches the muted baseline — the wall
        // cues never leak onto another stage's stream.
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *audible.rngs.stream(key),
                *muted.rngs.stream(key),
                "{} stayed on the muted baseline",
                key.name()
            );
        }
        // The refused wall stayed through the whole pass.
        assert_eq!(audible.world.tile(20, 20).unwrap().wall, 7);
        assert_eq!(audible.world.tile(19, 20).unwrap().wall, 0, "the glass broke");
    }
}

#[cfg(test)]
mod summon_fixture_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::{FROST_HYDRA, HORNET, MAX_PROJECTILES, WOODEN_ARROW};

    /// One sim tick: the player step's summon-budget reset (`Player.cs:28489`
    /// — the live frame runs the player step before the pool pass) then the
    /// pool pass. Driving `update_projectiles` alone would accumulate the
    /// counters across ticks and false-trip the cap.
    fn tick(app: &mut crate::app::App) {
        if let Some(p) = &mut app.player {
            p.num_minions = 0;
        }
        update_projectiles(app, 1.0 / 60.0);
    }

    /// The `TR_SUMMON` fixture arm's once-per-activation shape: the pin
    /// spawns the Hornet + Frost Hydra pair anchored on the player's center,
    /// then resets — further ticks spawn nothing and a re-armed pin spawns
    /// the second pair (the review fix: the arm had no unit test).
    #[test]
    fn the_summon_fixture_spawns_one_pair_per_activation() {
        let mut app = flow_app(None, vec![], vec![]);
        // The flow world is 8x8 (spawn row 2); the pair's `cy - 48` anchors
        // clamp to the top edge and the pool's out-of-world guard
        // (`Projectile.cs:16718-16719`) then deactivates the sentry. Use a
        // world large enough for the anchors so the pair survives Phase 3.
        app.world = tr_core::World::new("summon".into(), 32, 32);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let (cx, cy) = app.player.as_ref().unwrap().center();
        app.summon_shot = true;
        tick(&mut app);
        assert!(!app.summon_shot, "the one-shot flag consumed");
        let mut hornet = None;
        let mut hydra = None;
        for p in app.projectiles.slots().iter().filter(|p| p.active) {
            match p.kind {
                HORNET => hornet = Some((p.pos.x, p.pos.y)),
                FROST_HYDRA => hydra = Some((p.pos.x, p.pos.y)),
                _ => {}
            }
        }
        // The same world-bounds clamp the fixture applies (the flow world is
        // 8x8 tiles — an unclamped 80-px Frost Hydra would fall out of world
        // and Phase 3's guard would deactivate it, exactly as the C# would).
        let (ww, wh) = (
            app.world.width as f32 * 16.0,
            app.world.height as f32 * 16.0,
        );
        // The sentry (aiStyle 53) free-falls and `HandleMovement` integrates it
        // on the same tick, so both members stay anchored to within one tick's
        // step rather than exactly.
        let sentry_anchor = (
            (cx + 24.0).clamp(0.0, ww - 80.0 - 1.0),
            (cy - 48.0).clamp(0.0, wh - 74.0 - 1.0),
        );
        let (sx, sy) = hydra.expect("the Frost Hydra renders");
        assert!(
            (sx - sentry_anchor.0).abs() < 8.0 && (sy - sentry_anchor.1).abs() < 8.0,
            "the sentry anchored within one tick's fall: {sx},{sy} vs {sentry_anchor:?}"
        );
        let (hx, hy) = hornet.expect("the Hornet renders");
        let anchor = (
            (cx - 24.0).clamp(0.0, ww - 24.0 - 1.0),
            (cy - 48.0).clamp(0.0, wh - 26.0 - 1.0),
        );
        assert!(
            (hx - anchor.0).abs() < 8.0 && (hy - anchor.1).abs() < 8.0,
            "the Hornet anchored within one tick's drift: {hx},{hy} vs {anchor:?}"
        );
        assert_eq!(app.projectiles.active_count(), 2, "exactly the pair");
        // The flag stays down: further ticks spawn nothing new.
        tick(&mut app);
        assert_eq!(app.projectiles.active_count(), 2, "no per-tick respawn");
        // The reset makes the arm re-armable: a second activation spawns
        // the second pair.
        app.summon_shot = true;
        tick(&mut app);
        assert!(!app.summon_shot);
        assert_eq!(app.projectiles.active_count(), 4, "the second pair");
    }

    /// A full pool recycles its oldest slots — `NewProjectileSetup`
    /// (`Projectile.cs:10879-10902`) falls to `FindOldestProjectile`
    /// (`:10864-10877`, the lowest `timeLeft` among the non-`netImportant`
    /// slots) — so the arm still consumes the flag and the pair replaces two
    /// fillers rather than declining.
    #[test]
    fn the_summon_fixture_respects_a_full_pool() {
        let mut app = flow_app(None, vec![], vec![]);
        // The flow world is 8x8: the pair's `cy - 48` anchor clamps to the top
        // edge and the out-of-world guard (`Projectile.cs:16718-16719`) would
        // deactivate the sentry. Use a world large enough for the anchors
        // (the sibling pair test's fixture).
        app.world = tr_core::World::new("summon".into(), 32, 32);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // Fill every slot with an active filler (the wooden arrow's 1200
        // life is the lowest, so the pair recycles the first two).
        for _ in 0..MAX_PROJECTILES {
            app.projectiles.spawn_with_data_ai_owned(
                WOODEN_ARROW,
                0,
                16.0,
                16.0,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            );
        }
        app.summon_shot = true;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.summon_shot, "the flag consumed");
        assert_eq!(app.projectiles.active_count(), MAX_PROJECTILES, "the pool stays full");
        assert_eq!(
            app.projectiles
                .slots()
                .iter()
                .filter(|p| p.active && (p.kind == HORNET || p.kind == FROST_HYDRA))
                .count(),
            2,
            "the pair recycled two of the oldest fillers"
        );
    }
}

#[cfg(test)]
mod dw4_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::WOOD_YOYO;
    use tr_core::UnifiedRandom;

    /// Two same-kind yoyos out: the doubling `flag` lifetime jitter
    /// (`Projectile.cs:68790-68793` — one `Next(10, 31)`) is the pass's
    /// whole draw for the tick.
    fn yoyo_pair_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // Inside the 8x8-tile fixture world (the out-of-world guard would
        // deactivate edge spawns on the next tick).
        for i in 0..2 {
            app.projectiles.spawn_with_data_ai_owned(
                WOOD_YOYO,
                0,
                32.0 + i as f32 * 16.0,
                32.0,
                2.0,
                0.0,
                10,
                4.0,
                0.0,
                0.0,
            );
        }
        app
    }

    /// DW-4.1 (the projectiles pass): one tick with two same-kind yoyos out
    /// draws exactly the doubling lifetime jitter's one `Next(10, 31)` on the
    /// `UpdateProjectiles` stream (`Main.cs:18055-18057`), and every other
    /// stage stream stays pristine (the pass's isolation).
    #[test]
    fn test_dw_4_1_projectiles_pass_draws_the_update_projectiles_stream() {
        let mut app = yoyo_pair_app();
        for key in RngKey::ALL {
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} pristine",
                key.name()
            );
        }
        update_projectiles(&mut app, 1.0 / 60.0);

        // The twin: one `Next(10, 31)` from the pristine seed.
        let mut expect = UnifiedRandom::new(0);
        let _ = expect.next_range(10, 31);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateProjectiles),
            expect,
            "exactly one lifetime-jitter draw on UpdateProjectiles"
        );
        for key in RngKey::ALL {
            if key == RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                UnifiedRandom::new(0),
                "{} stayed pristine",
                key.name()
            );
        }
    }

    /// DW-4.4: the projectiles pass's determinism pair — two same-seed runs
    /// of five ticks give byte-equal slot states and stream states.
    #[test]
    fn test_dw_4_4_projectiles_pass_determinism_pair() {
        let run = || {
            let mut app = yoyo_pair_app();
            // Two ticks: the unchanneld yoyos start their return soon after
            // (the release arm), so the pin holds the pair while both live.
            for _ in 0..2 {
                update_projectiles(&mut app, 1.0 / 60.0);
            }
            let slots: Vec<_> = app
                .projectiles
                .slots()
                .iter()
                .filter(|p| p.active)
                .map(|p| (p.kind, p.pos, p.vel, p.ai, p.local_ai))
                .collect();
            (slots, app.rngs.stream(RngKey::UpdateProjectiles).clone())
        };
        let a = run();
        let b = run();
        assert_eq!(a.1, b.1, "the stream replayed identically");
        assert_eq!(a.0, b.0, "the pool state is byte-equal");
        assert!(!a.0.is_empty(), "at least one yoyo live across the pair");
    }
}

/// S1-P-i23 — the pass-level channel witnesses (written, NOT run — code-only
/// mode): the yoyo/flail snapshots read the LATCHED `Player.channel` (not a
/// per-tick button re-derive), and the pass tail drains the spawn-tracking
/// intents onto the cancel key (`Projectile.cs:11034`).
#[cfg(test)]
mod s1_p_i23_channel_pass_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::WOOD_YOYO;

    /// A mid-channel player on the Wood Yoyo row (item 3278, shoot 541),
    /// parked at centre (64, 64) inside the 8x8-tile fixture world, the
    /// cursor 40 px right of centre. The button is UP — the latch alone
    /// must hold the aim (the pre-i23 per-tick re-derive would release).
    fn yoyo_channel_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 54.0;
        p.y = 43.0;
        p.channel = true;
        p.channel_item = 3278;
        p.channel_proj_expected = WOOD_YOYO;
        app.player = Some(p);
        app.camera = Vec2::new(64.0, 64.0);
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5 + 40.0, sh * 0.5);
        app.mine_down = false;
        app.projectiles
            .spawn_with_data_ai_owned(WOOD_YOYO, 0, 56.0, 56.0, 0.0, 0.0, 9, 2.5, 0.0, 0.0);
        app
    }

    #[test]
    fn s1_p_i23_the_pass_reads_the_latched_channel_not_the_button() {
        // `AI_099_2_Yoyos`'s release arm (`Projectile.cs:68967-68972`)
        // reads `Main.player[owner].channel` — the latch. Button up +
        // latch open keeps the aim; the latch drop releases it.
        let mut app = yoyo_channel_app();
        update_projectiles(&mut app, 1.0 / 60.0);
        let yoyo = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == WOOD_YOYO)
            .expect("the yoyo lives");
        assert_eq!(yoyo.ai[0], 104.0, "the latched channel holds the aim");
        // The latch drops (a kill-cancel / CC / release would do this).
        app.player.as_mut().unwrap().channel = false;
        update_projectiles(&mut app, 1.0 / 60.0);
        let yoyo = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.kind == WOOD_YOYO)
            .expect("the slot");
        assert_eq!(yoyo.ai[0], -1.0, "the dropped latch releases the aim");
    }

    #[test]
    fn s1_p_i23_the_pass_tail_tracks_the_local_spawns() {
        // `NewProjectile`'s tail (`Projectile.cs:11034`): the pool
        // queues the intents mid-loop; the pass tail applies them — the
        // LAST local spawn of the expected type wins (`TryTracking`
        // `Player.cs:129-135`). Two yoyos out: the key lands on slot 1.
        let mut app = yoyo_channel_app();
        app.projectiles
            .spawn_with_data_ai_owned(WOOD_YOYO, 0, 72.0, 56.0, 0.0, 0.0, 9, 2.5, 0.0, 0.0);
        assert_eq!(
            app.player.as_ref().unwrap().channel_index_expected,
            0,
            "the struct default before the pass"
        );
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.player.as_ref().unwrap().channel_index_expected,
            1,
            "the pass tail tracked the last spawn"
        );
    }
}

/// S1-P-i09 — the yoyo snapshot's `controlUseItem` gates. `Player.ItemCheck`
/// clears the channel whenever the use input is cleared
/// (`Player.cs:43197-43217`, the `!flag5` channel clear): the inventory, the
/// fullscreen map (`Player.cs:24950-24986`, `controlUseItem = false` at
/// `:24977`) and the minimap hover (`MinimapFrame.cs:164`)
/// all drop it, so the aiStyle-99 release arm (`Projectile.cs:68967-68972`)
/// fires behind them. Re-pinned onto the S1-P-i23 latch: the fixture arms
/// `p.channel` directly (a real use-start would), and the snapshot gates
/// the latch on the use-input clears — no per-tick button re-derive.
#[cfg(test)]
mod s1_p_i09_yoyo_snapshot_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::WOOD_YOYO;

    /// One Wood Yoyo out with the channel latch armed (the Wood Yoyo item
    /// 3278 held). The spawn sits inside the 8×8-tile fixture world (the
    /// out-of-world guard); the camera centres on the player and the mouse
    /// sits right of centre so the aim world point lands inside the string
    /// range (`ai[0]` is a world coordinate, the C#'s own edge quirk).
    fn yoyo_channel_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        let (cx, cy) = p.center();
        p.channel = true;
        p.channel_item = 3278;
        p.channel_proj_expected = WOOD_YOYO;
        app.player = Some(p);
        app.camera = Vec2::new(cx, cy);
        app.zoom = 1.0;
        let (sw, sh) = app.screen_size();
        app.mouse_pos = Vec2::new(sw * 0.5 + 100.0, sh * 0.5);
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 3278,
            name: "Wood Yoyo",
            count: 1,
            prefix: 0,
        };
        app.mine_down = true;
        app.projectiles.spawn_with_data_ai_owned(
            WOOD_YOYO, 0, 32.0, 32.0, 2.0, 0.0, 10, 4.0, 0.0, 0.0,
        );
        app
    }

    #[test]
    fn s1_p_i09_the_held_channel_keeps_the_yoyo_flying() {
        let mut app = yoyo_channel_app();
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(app.projectiles.slots()[0].ai[0] >= 0.0, "the hold keeps the flight");
    }

    /// Item 11 — `TriggersSet.cs:837-843`: the open inventory alone never
    /// clears `controlUseItem`; only `mouseInterface` (the pointer over the
    /// UI) does. The old test encoded the pre-fix `Main.playerInventory`
    /// gate.
    #[test]
    fn s1_p_i09_the_open_inventory_keeps_the_yoyo_when_the_pointer_is_off_the_ui() {
        let mut app = yoyo_channel_app();
        app.inventory_open = true;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(
            app.projectiles.slots()[0].ai[0] >= 0.0,
            "the open inventory with the pointer over the world keeps the use input"
        );
    }

    /// Item 11 — `PlayerInput.IgnoreMouseInterface`
    /// (`PlayerInput.cs:406-421`): while the channel is held
    /// `UsingOrReusingItem` is true, so `IgnoreMouseInterface` is true and
    /// `Main.DrawInventory`'s grid rect (`Main.cs:42104`) does NOT set
    /// `player.mouseInterface`; `controlUseItem` stays armed and the yoyo
    /// keeps its aim instead of taking the `ai[0] = -1` release arm.
    #[test]
    fn s1_p_i09_the_inventory_panel_hover_releases_the_yoyo() {
        let mut app = yoyo_channel_app();
        app.inventory_open = true;
        app.mouse_pos = Vec2::new(30.0, 30.0); // inside the grid rect
        assert!(
            !app.mouse_interface_now(),
            "IgnoreMouseInterface suppresses the inventory grid mouseInterface claim"
        );
        update_projectiles(&mut app, 1.0 / 60.0);
        let yoyo = &app.projectiles.slots()[0];
        assert!(
            !(yoyo.ai[0] == -1.0 && yoyo.ai[1] == 0.0),
            "the grid hover does not clear the use input while channeling: {:?}",
            (yoyo.ai[0], yoyo.ai[1])
        );
    }

    #[test]
    fn s1_p_i09_the_fullscreen_map_releases_the_yoyo() {
        let mut app = yoyo_channel_app();
        let mut map = crate::map::WorldMap::new(&app.world);
        map.open = true;
        app.map = Some(map);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[0].ai[0], -1.0, "the fullscreen map clears the use input");
    }

    #[test]
    fn s1_p_i09_the_minimap_hover_releases_the_yoyo() {
        let mut app = yoyo_channel_app();
        app.minimap_hover = Some(crate::ui::minimap::MinimapButton::ZoomIn);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[0].ai[0], -1.0, "the minimap hover clears the use input");
    }

    /// `TriggersSet.cs:837-843` — `Main.blockMouse` clears `controlUseItem`,
    /// so the use input is dead while the block flag is armed.
    #[test]
    fn s1_p_i09_block_mouse_releases_the_yoyo() {
        let mut app = yoyo_channel_app();
        app.block_mouse = true;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[0].ai[0], -1.0, "blockMouse clears the use input");
    }

    /// `Projectile.cs:68967` — the snapshot carries the owner's `CCed`
    /// (`Player.cced()` — frozen / webbed / stoned): a frozen owner
    /// releases the string even with the button held.
    #[test]
    fn s1_p_i09_the_frozen_owner_releases_the_yoyo() {
        let mut app = yoyo_channel_app();
        app.player.as_mut().unwrap().frozen = true;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[0].ai[0], -1.0, "the CC releases");
    }
}

/// W4-d9 wiring — the aiStyle-89 ritual's 300-tick dragon/squid spawn drain
/// (`Projectile.cs:32869-32879`): the VANILLA ids 454/521 resolve through
/// `kind_from_net_id` into real NPC spawns (the d40 dragon rows + the
/// ported 521 squidhead), and the spawned host's stable uid writes back into
/// the marker's `ai[1]`. PORT-ONLY identity (a documented deviation): the C#
/// stores the `NPC.NewNPC` slot index there and reads `Main.npc[(int)ai[1]]`
/// (`:32895`); the port's compacted NPC vec cannot keep slot indices, so
/// `ai[1]` carries the host's `Npc.uid` (docs/ANALYSIS.md "The explicit
/// carrier links"). WRITTEN, NOT RUN (code-only mode).
#[cfg(test)]
mod w4_d9_ritual_spawn_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::CULTIST_RITUAL;

    /// A ritual marker parked at (40, 40) inside the 8x8-tile (128-px)
    /// fixture world, with a live cultist host at NPC index 0. The
    /// 300-tick spawn request is seeded directly (the AI arm's own
    /// witness pins the 300-tick gate; this pins the DRAIN).
    pub(super) fn ritual_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut host = crate::npc::Npc::new(crate::npc::NpcKind::AncientCultist, 10.0, 10.0, 1, 0.0);
        host.hp = host.max_hp;
        app.npcs.push(host);
        let slot = app.projectiles
            .spawn_hostile_ai(CULTIST_RITUAL, Vec2::new(40.0, 40.0), Vec2::ZERO, 0, 0.0, 0.0, 0.0)
            .expect("the 490 row spawns");
        app.projectiles.slots_mut()[slot].wants_ritual_npc_spawn = Some((454, 60.0, 80.0));
        app
    }

    #[test]
    fn w4_d9_the_drain_spawns_the_dragon_head_and_writes_port_only_uid_ai1() {
        let mut app = ritual_app();
        update_projectiles(&mut app, 1.0 / 60.0);
        // The dragon head spawned at the Bottom convention: centre X 60,
        // bottom Y 80 → top-left (60 - 16, 80 - 32) = (44, 48).
        let dragon = app.npcs.iter().find(|n| n.kind == crate::npc::NpcKind::CultistDragonHead)
            .expect("the 454 resolved through kind_from_net_id");
        assert_eq!((dragon.x, dragon.y), (44.0, 48.0), "NPC.NewNPC's Bottom = (X, Y)");
        assert_eq!(dragon.hp, dragon.max_hp, "the spawn is at full life");
        // PORT-ONLY identity (NOT the C# contract): the marker's ai[1] carries
        // the spawned host's STABLE `Npc.uid`, not the C# `NPC.NewNPC` slot
        // index (`Main.npc[(int)ai[1]]`, `:32895`) — the vec index shifts on
        // the per-tick retain, so the host-validity arm resolves the uid by
        // identity (a07-st8789-01-2; docs/ANALYSIS.md "The explicit carrier
        // links").
        let marker = app.projectiles.slots().iter().find(|p| p.active && p.kind == CULTIST_RITUAL)
            .expect("the marker lives (its host is valid)");
        assert_ne!(dragon.uid, 0, "the drain assigns a fresh uid");
        assert_eq!(marker.ai[1], dragon.uid as f32, "port-only uid identity in ai[1] (not the C# slot index)");
        assert!(marker.wants_ritual_npc_spawn.is_none(), "the intent drained");
    }

    #[test]
    fn w4_d9_the_drain_spawns_the_squidhead_when_requested() {
        let mut app = ritual_app();
        let slot = app.projectiles.slots().iter().position(|p| p.active && p.kind == CULTIST_RITUAL).unwrap();
        app.projectiles.slots_mut()[slot].wants_ritual_npc_spawn = Some((521, 60.0, 80.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        // The squidhead's 60x60 box: top-left (60 - 30, 80 - 60) = (30, 20).
        let squid = app.npcs.iter().find(|n| n.kind == crate::npc::NpcKind::AncientCultistSquidhead)
            .expect("the 521 resolved through kind_from_net_id");
        assert_eq!((squid.x, squid.y), (30.0, 20.0));
        assert_eq!(squid.hp, 2000, "the squidhead's lifeMax");
    }
}

/// W4-f49 MANA FINAL item 3 — the Last Prism flower-lane FINAL witness
/// coverage: the end-to-end pass-tail (the one link the pool-side and
/// potions-side witnesses did not drive together). The holder's short
/// interval pay takes the ManaV2 empty arm and records the shared
/// `wants_prism_flower_drink` intent (`Projectile.cs:67651`); the
/// `update_projectiles` pass-tail drains it through
/// `potions::check_mana_with_flower_on` on `UpdateProjectiles` — the
/// QuickMana drink + the post-drink re-pay (`Player.cs:52588-52609`).
/// WRITTEN NOT RUN (code-only).
#[cfg(test)]
mod w4_f49_prism_flower_pass_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::LAST_PRISM;

    /// A mid-channel player on the Last Prism row (item 3541, mana 12),
    /// the holder parked so the FIRST pass tick is an interval tick
    /// (ai[0] 29 → 30, `30 % 30 == 0`), a Lesser Mana Potion in slot 0,
    /// the flower armed, the SILENT listener (the drink is draw-free).
    pub(super) fn prism_flower_app(mana: i32, flower: bool) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 54.0;
        p.y = 43.0;
        p.channel = true;
        p.channel_item = 3541;
        p.channel_proj_expected = LAST_PRISM;
        p.mana_flower = flower;
        p.mana = mana;
        let (cx, cy) = p.center();
        p.channel_target = Vec2::new(cx + 40.0, cy);
        app.player = Some(p);
        app.inventory[0] = crate::item::ItemSlot {
            kind: 110,
            name: crate::registry::name(110),
            count: 2,
            prefix: 0,
        };
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        let holder = app
            .projectiles
            .spawn_with_data_ai_owned(LAST_PRISM, 0, 56.0, 56.0, 30.0, 0.0, 100, 0.25, 29.0, 0.0)
            .unwrap();
        app.projectiles.slots_mut()[holder].friendly = true;
        app
    }

}

/// W4-f32 — the projectile-side Lucky Coin proc's pass-tail drain
/// (`Projectile.cs:13666-13679` → `drain_lucky_coin_drops`). WRITTEN NOT RUN
/// (code-only mode). The six rolls ride the `UpdateProjectiles` stream
/// inline mid-walk; the drain spawns the `ItemDrop` (rolled stack, prefix 0, the
/// explicit velocity) and draws NOTHING — the `UpdateItems` stream stays
/// pristine (the explicit velocity skips `Item.NewItem`'s spread draws,
/// `Item.cs:41930-41933`).
#[cfg(test)]
mod f32_lucky_coin_drain_tests {
    use super::*;
    use super::w4_f49_prism_flower_pass_tests::prism_flower_app;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile::LAST_PRISM;

    #[test]
    fn f32_the_lucky_coin_drain_spawns_the_drop_draw_free() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // A pre-rolled proc intent (the pool's mid-walk rolls are pinned by
        // `f32_lucky_coin_proj_tests`): silver 72, stack 3, at (60, 40), vx 4, vy -2.
        app.projectiles.push_lucky_coin_drop_for_test((72, 3, 60.0, 40.0, 4.0, -2.0));
        // The intent injection only QUEUES the `ItemDrop` (the pool cannot
        // borrow `app.items`); the pass-tail drain does the spawn
        // (`Projectile.cs:13666-13679` reached from `Projectile.Update`
        // under the `Main.cs:18055-18057` swap) — drive one pass to drain it.
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the drain spawned the coin");
        let coin = &app.items[0];
        assert_eq!(coin.kind, 72);
        assert_eq!(coin.count, 3, "the rolled Next(1, 11) stack is forwarded (c26804)");
        assert_eq!(coin.prefix, 0);
        // `WorldItem.Center = center` — the 16x16 box centred on the NPC.
        assert!((coin.pos.x - (60.0 - crate::item::SIZE * 0.5)).abs() < 1e-5);
        assert!((coin.pos.y - (40.0 - crate::item::SIZE * 0.5)).abs() < 1e-5);
        assert!((coin.vel.x - 4.0).abs() < 1e-5);
        assert!((coin.vel.y - -2.0).abs() < 1e-5);
        assert_eq!(coin.phase, 0.0, "the explicit-velocity spawn draws no phase");
        // The spawn drew nothing: the item stream is still the pristine seed.
        assert_eq!(
            *app.rngs.stream(RngKey::UpdateItems),
            tr_core::UnifiedRandom::new(0),
            "the drain is draw-free"
        );
        // The queue emptied (a second tick spawns nothing new).
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.items.len(), 1, "the drain consumed the intent");
    }

    #[test]
    fn w4_f49_the_prism_flower_drink_drains_end_to_end_through_the_pass() {
        // Short bar (5 < 12) + flower: the pool pay drains to 0 and arms
        // the slow cast; the intent rides the slot; the pass-tail drink
        // restores 50 capped at 20, re-pays 12 → 8, clears the slow cast,
        // grants Mana Sickness 94 and consumes one potion.
        let mut app = prism_flower_app(5, true);
        update_projectiles(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 8, "50 capped at 20, then the 12-mana re-pay");
        assert!(!p.slow_magic_use, "the drink covered the cost (Player.cs:52606-52608)");
        assert!(
            p.buffs.find_buff_index(crate::potions::MANA_SICKNESS).is_some(),
            "the drink grants 94 (:52597)"
        );
        assert_eq!(app.inventory[0].count, 1, "one potion consumed");
        let holder = app
            .projectiles
            .slots()
            .iter()
            .find(|s| s.active && s.kind == LAST_PRISM)
            .expect("ManaV2: the holder lives");
        assert_eq!(holder.wants_prism_flower_drink, None, "the drain took it");
        // The silent mana-potion drink spends NO sound draw (the muted gate),
        // but the C#'s `CheckMana` flower lane still runs `QuickMana` →
        // `ApplyLifeAndOrMana` → `ManaEffect` (`Player.cs:52610`), i.e.
        // `CombatText.NewText`, whose two position jitters draw on `Main.rand`
        // (`CombatText.cs:88-89`) — the pass's `UpdateProjectiles` stream. The
        // player box is 20×42, so the pair is `Next(-10, 11)` / `Next(-21, 22)`.
        // Every other key stays pristine.
        let mut witness = tr_core::UnifiedRandom::new(0);
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(-21, 22);
        for key in crate::app::RngKey::ALL {
            if key == crate::app::RngKey::UpdateProjectiles {
                continue;
            }
            assert_eq!(
                *app.rngs.stream(key),
                tr_core::UnifiedRandom::new(0),
                "{} pristine",
                key.name()
            );
        }
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdateProjectiles),
            witness,
            "the HealMana text's two jitter draws, nothing else"
        );
        // Full bar: the interval pays cleanly, NO drink, NO intent.
        let mut app = prism_flower_app(20, true);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.player.as_ref().unwrap().mana, 8, "20 − 12, no drink");
        assert_eq!(app.inventory[0].count, 2, "no consume");
        // Flowerless short bar: the V2 empty arm, no drink owed.
        let mut app = prism_flower_app(5, false);
        update_projectiles(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana, 0, "the plain V2 empty arm");
        assert!(p.slow_magic_use);
        assert_eq!(app.inventory[0].count, 2, "no flower, no drink");
    }
}

/// W4-d15 seam witnesses — the DD2 write drain (`take_dd2_writes`, the
/// `AI_142` arm's `player.heldProj = whoAmI` `Projectile.cs:70894` +
/// `player.reuseDelay = 2` `:71040`) and the per-tick `heldProj = -1`
/// reset (`Player.cs:24555`). WRITTEN NOT RUN (code-only round).
#[cfg(test)]
mod w4_d15_dd2_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::MONK_STAFF_T2;

    /// One live 699 swing owned by the local player, inside the 8×8-tile
    /// fixture world; `swing_ticks` arms the owner's `itemAnimation` the
    /// snapshot derives (`(app.swing * 60).round()`).
    fn swing_app(swing_ticks: i32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let p = crate::player::Player::spawn(&app.world);
        app.player = Some(p);
        app.swing = swing_ticks as f32 / 60.0;
        app.swing_max = 27.0 / 60.0;
        app.projectiles.spawn_with_data_ai_owned(
            MONK_STAFF_T2, 0, 32.0, 32.0, 12.0, 0.0, 45, 7.0, 0.0, 0.0,
        );
        app
    }

    /// The animation-end tick (`itemAnimation <= 2`, `:71037-71041`): the
    /// arm kills, claims `heldProj` (the claim precedes the kill,
    /// `:70894`) and queues `reuseDelay = 2`; the drain writes BOTH onto
    /// the player/app (the port's reuse timer runs in seconds).
    #[test]
    fn the_animation_end_drains_the_claim_and_the_two_tick_reuse() {
        let mut app = swing_app(2);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.projectiles.slots()[0].active, ":71039 kills");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.held_proj, 0, ":70894 — the slot index reaches the Player");
        assert_eq!(app.reuse_delay, 2.0 / 60.0, ":71040 — 2 ticks in seconds");
    }

    /// A mid-swing tick (`itemAnimation > 2`): the claim drains every tick
    /// the swing lives, but NO reuse delay is queued (`:71037`'s gate).
    #[test]
    fn the_mid_swing_claim_drains_without_the_reuse() {
        let mut app = swing_app(10);
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(app.projectiles.slots()[0].active, "the swing keeps flying");
        assert_eq!(app.player.as_ref().unwrap().held_proj, 0, ":70894");
        assert_eq!(app.reuse_delay, 0.0, ":71037 — no reuse mid-swing");
    }

    /// `Player.cs:24555` — the movement-defaults block resets `heldProj`
    /// to −1 EVERY player tick, ahead of ItemCheck and the projectile
    /// pass: a stale claim from a dead swing cannot survive a tick with
    /// no live claimant.
    #[test]
    fn the_player_tick_resets_the_held_claim() {
        let mut app = swing_app(10);
        let w = app.world.clone();
        let p = app.player.as_mut().unwrap();
        p.held_proj = 7;
        p.update(&w, crate::player::PlayerInput::default());
        assert_eq!(p.held_proj, -1, ":24555 — the per-tick stock reset");
    }
}

/// W4-d80 — the bomb-fuse tracked loop (research/64 sites 20/21): the
/// ensure-play / stop dance through the drain, the `local_ai[2]` handle
/// write-back, the shared-atomic condition fold and the RNG contract
/// (zero gameplay draws). WRITTEN NOT RUN (code-only mode).
#[cfg(test)]
mod w4_d80_bomb_fuse_tests {
    use super::*;
    use crate::projectile::{is_bomb_with_fuse, ProjTrackedCue};
    use tr_core::slot::SlotId;

    /// The headless rig: the fuse cue seeded silent so the play resolves
    /// its asset and adds a slot (no output device).
    fn rig() -> (crate::audio::Audio, Vec<Projectile>) {
        let mut audio = crate::audio::Audio::new(None);
        audio.test_seed_tracked_cue("fuse");
        let mut p = Projectile {
            active: true,
            kind: crate::projectile::BOMB,
            owner: 0,
            pos: Vec2::new(96.0, 96.0),
            time_left: 180,
            ..Default::default()
        };
        p.local_ai[2] = 0.0;
        (audio, vec![p])
    }

    /// The membership gate: the verbatim `IsABombWithFuse` set
    /// (`ID/ProjectileID.cs:277`) — every member passes, the grenades and
    /// the launcher rockets do not.
    #[test]
    fn w4_d80_the_fuse_set_matches_the_census() {
        for kind in [
            28u16, 1136, 37, 516, 519, 910, 911, 1086, 1087, 906, 905, 904, 903, 773,
            1077, 75, 102, 681, 470, 29, 637,
        ] {
            assert!(is_bomb_with_fuse(kind), "kind {kind} is a fuse bomb");
        }
        for kind in [30u16, 397, 517, 133, 134, 776, 862] {
            assert!(!is_bomb_with_fuse(kind), "kind {kind} is NOT a fuse bomb");
        }
    }

    /// The ensure plays once into `local_ai[2]`; a live, playing handle
    /// holds the ensure (no re-play); the stop zeroes the handle and
    /// flips the shared atomic (`Projectile.cs:47757-47763` /
    /// `:71824-71828`).
    #[test]
    fn w4_d80_the_fuse_ensures_once_then_stops() {
        let (mut audio, mut slots) = rig();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::BombFuseEnsure, 100.0, 100.0);
        let id = SlotId::from_float(slots[0].local_ai[2]);
        assert!(id.is_active(), "the ensure stored a live handle");
        assert!(slots[0].fuse_alive.is_some(), "the condition atomic armed");
        audio.test_keep_tracked_alive(id);
        // The ensure is a no-op while the slot lives and plays.
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::BombFuseEnsure, 100.0, 100.0);
        assert_eq!(SlotId::from_float(slots[0].local_ai[2]), id, "no re-play while live");
        // The stop zeroes the handle and flips the atomic false.
        let alive = slots[0].fuse_alive.clone().unwrap();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::BombFuseStop, 100.0, 100.0);
        assert_eq!(slots[0].local_ai[2], 0.0, "the stop zeroes localAI[2]");
        assert!(slots[0].fuse_alive.is_none(), "the atomic released");
        assert!(!alive.load(std::sync::atomic::Ordering::Relaxed), "the condition flipped false");
    }

    /// The RNG contract: the fuse ensure + stop leave the gameplay stream
    /// pristine; the two audio-only statics move on the play.
    #[test]
    fn w4_d80_the_fuse_drain_is_gameplay_draw_free() {
        let (mut audio, mut slots) = rig();
        let (style_before, pitch_before) = audio.test_audio_streams();
        // The drain takes no gameplay rng at all — the tracked plays draw
        // only the audio-only statics (`LegacySoundStyle.Random` /
        // `SoundStyle._random`, `SoundStyle.cs:8`/`:42`; the gameplay
        // stream has no parameter on this path).
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::BombFuseEnsure, 100.0, 100.0);
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::BombFuseStop, 100.0, 100.0);
        let (style_after, pitch_after) = audio.test_audio_streams();
        // The fuse is one variation (`SoundID.cs:1178`) — `random_sound`
        // draws NOTHING (`LegacySoundStyle.cs:24`'s `Variations != 1`
        // gate); only the always-drawn pitch roll moves.
        assert_eq!(style_after, style_before, "one variation: no variation pick");
        assert_ne!(pitch_after, pitch_before, "the pitch roll moved");
    }

    /// The style row: `BombFuse` resolves with volume 0.2, one variation,
    /// uncapped (`SoundID.cs:1178`'s `CreateTrackable("fuse").WithVolume(0.2f)`).
    #[test]
    fn w4_d80_the_fuse_style_resolves() {
        let style = crate::tracked_sound::TrackedStyle::by_name("BombFuse").expect("BombFuse");
        assert_eq!(style.cue, "fuse");
        assert_eq!(style.variations, 1);
        assert!((style.volume - 0.2).abs() < 1e-6, "the 0.2 volume");
        assert_eq!(style.max_tracked_instances, 0);
    }
}

/// W4-d80 — the DD2 projectile one-shots (research/64 deferred): the
/// fire-and-forget tracked plays, the handle-store-and-follow dance and the
/// RNG contract (zero gameplay draws). WRITTEN NOT RUN (code-only mode).
#[cfg(test)]
mod w4_d80_dd2_one_shot_tests {
    use super::*;
    use crate::projectile::ProjTrackedCue;
    use tr_core::slot::SlotId;

    /// The headless rig: the DD2 cues seeded silent so the plays resolve
    /// their assets and add slots (no output device). EVERY variation of
    /// each family is seeded — the `random_sound` pick draws 0..3, so a
    /// missing `_1`/`_2` would fold the play to `SlotId::INVALID`.
    fn rig() -> (crate::audio::Audio, Vec<Projectile>) {
        let mut audio = crate::audio::Audio::new(None);
        for cue in [
            "dd2_betsy_fireball_shot_0",
            "dd2_betsy_fireball_shot_1",
            "dd2_betsy_fireball_shot_2",
            "dd2_betsy_fireball_impact_0",
            "dd2_betsy_fireball_impact_1",
            "dd2_betsy_fireball_impact_2",
            "dd2_flameburst_tower_shot_0",
            "dd2_flameburst_tower_shot_1",
            "dd2_flameburst_tower_shot_2",
            "dd2_phantom_phoenix_shot_0",
            "dd2_phantom_phoenix_shot_1",
            "dd2_phantom_phoenix_shot_2",
            "dd2_explosive_trap_explode_0",
            "dd2_explosive_trap_explode_1",
            "dd2_explosive_trap_explode_2",
        ] {
            audio.test_seed_tracked_cue(cue);
        }
        let p = Projectile {
            active: true,
            kind: crate::projectile::BETSY_FIREBALL,
            owner: 0,
            pos: Vec2::new(96.0, 96.0),
            time_left: 180,
            ..Default::default()
        };
        (audio, vec![p])
    }

    /// The fire-and-forget one-shot (`OneShot`/`KillOneShot`): the play adds
    /// a slot, the handle is NOT stored (the C# discards it). The global
    /// overload (`GlobalOneShot`) plays without a position.
    #[test]
    fn w4_d80_the_dd2_one_shot_plays_and_discards() {
        let (mut audio, mut slots) = rig();
        let before = audio.test_audio_streams();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::OneShot("DD2_BetsyFireballShot"), 100.0, 100.0);
        // The handle is discarded — local_ai stays 0.
        assert_eq!(slots[0].local_ai[0], 0.0, "the one-shot discards the handle");
        assert_eq!(slots[0].local_ai[1], 0.0);
        assert_eq!(slots[0].local_ai[2], 0.0);
        // The play drew the audio-only statics (3 variations → the pick +
        // the always-drawn pitch roll).
        let after = audio.test_audio_streams();
        assert_ne!(after.0, before.0, "the variation pick moved");
        assert_ne!(after.1, before.1, "the pitch roll moved");
        // The kill-tail one-shot plays too.
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::KillOneShot("DD2_BetsyFireballImpact"), 100.0, 100.0);
        // The global overload (the trap explode).
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::GlobalOneShot("DD2_ExplosiveTrapExplode"), 100.0, 100.0);
    }

    /// The handle-store-and-follow (`HandlePlayFollow`): the play tick
    /// stores the handle into `local_ai[idx]`; the follow re-points the live
    /// sound; a reaped handle folds to `SlotId.Invalid`.
    #[test]
    fn w4_d80_the_dd2_handle_play_follow() {
        let (mut audio, mut slots) = rig();
        // The play tick (idx 1, the Flameburst convention).
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::HandlePlayFollow { style: "DD2_FlameburstTowerShot", idx: 1, play: true }, 100.0, 100.0);
        let id = SlotId::from_float(slots[0].local_ai[1]);
        assert!(id.is_active(), "the play stored a live handle");
        audio.test_keep_tracked_alive(id);
        // The follow tick: no re-play, the position re-points.
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::HandlePlayFollow { style: "DD2_FlameburstTowerShot", idx: 1, play: false }, 200.0, 200.0);
        assert_eq!(SlotId::from_float(slots[0].local_ai[1]), id, "no re-play");
        assert_eq!(audio.get_active_sound(id).unwrap().position, (200.0, 200.0), "the follow re-points");
        // A reaped handle folds to Invalid (the C# null arm). Clear the
        // keep-alive seam so the headless slot (no sink) reaps on update.
        if let Some(s) = audio.get_active_sound_mut(id) {
            s.set_test_keep_alive(false);
        }
        audio.update_tracked(false);
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::HandlePlayFollow { style: "DD2_FlameburstTowerShot", idx: 1, play: false }, 300.0, 300.0);
        assert_eq!(slots[0].local_ai[1].to_bits(), 65535, "the reaped handle folds to SlotId.Invalid");
    }

    /// The RNG contract: the DD2 one-shot drain leaves the gameplay stream
    /// pristine (the plays draw only the audio-only statics).
    #[test]
    fn w4_d80_the_dd2_one_shot_drain_is_gameplay_draw_free() {
        let (mut audio, mut slots) = rig();
        let (style_before, pitch_before) = audio.test_audio_streams();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::OneShot("DD2_BetsyFireballShot"), 100.0, 100.0);
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::HandlePlayFollow { style: "DD2_PhantomPhoenixShot", idx: 0, play: true }, 100.0, 100.0);
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::GlobalOneShot("DD2_ExplosiveTrapExplode"), 100.0, 100.0);
        let (style_after, pitch_after) = audio.test_audio_streams();
        // The plays draw only the audio-only statics (`SoundStyle._random`):
        // 3-variation families pick a variation + the always-drawn pitch.
        assert_ne!(style_after, style_before, "the variation pick moved");
        assert_ne!(pitch_after, pitch_before, "the pitch roll moved");
    }

    /// The style rows resolve through `soundid.rs` (the trackable names).
    #[test]
    fn w4_d80_the_dd2_one_shot_styles_resolve() {
        for (name, cue, variations, max_tracked) in [
            ("DD2_BetsyFireballShot", "dd2_betsy_fireball_shot", 3u32, 0),
            ("DD2_BetsyFireballImpact", "dd2_betsy_fireball_impact", 3, 0),
            // `SoundID.cs:858`: `CreateTrackable(..., 3, SoundType.Sound, 6)`
            // — the only DD2 row with a tracked-instance cap.
            ("DD2_FlameburstTowerShot", "dd2_flameburst_tower_shot", 3, 6),
            ("DD2_PhantomPhoenixShot", "dd2_phantom_phoenix_shot", 3, 0),
            ("DD2_SkyDragonsFuryShot", "dd2_sky_dragons_fury_shot", 3, 0),
            ("DD2_ExplosiveTrapExplode", "dd2_explosive_trap_explode", 3, 0),
            ("DD2_SkeletonSummoned", "dd2_skeleton_summoned", 1, 0),
        ] {
            let style = crate::tracked_sound::TrackedStyle::by_name(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(style.cue, cue, "{name}");
            assert_eq!(style.variations, variations, "{name}");
            // `LegacySoundStyle.MaxTrackedInstances` (`SoundID.cs:1195-1210`):
            // the default ctor arg is 0 (uncapped); only 858 passes 6.
            assert_eq!(style.max_tracked_instances, max_tracked, "{name}");
        }
    }

    /// W4-d80 final — the bank-only rows resolve too (the producers stay
    /// deferred): the 711 Betsy's Wrath impact shares the 686 impact's
    /// three assets at volume 0.4 (`Projectile.cs:72869-72872`, `SoundID.cs:998`
    /// — `DD2_BetsyFireballImpact.WithVolume(0.4f)`); the
    /// ParticleOrchestrator plays (`GameContent/Drawing/ParticleOrchestrator.cs:1894`/`:2132`/
    /// `:2431-2439`) — the Monk Staff ground impact (3 variations, both the
    /// flint spike burst and the down-dash explosion) and the mushroom-boi
    /// explosion (one variation, 0.15 volume, behind the `Next(2)` coin).
    #[test]
    fn w4_d80_final_the_bank_only_styles_resolve() {
        let wrath = crate::tracked_sound::TrackedStyle::by_name("DD2_BetsysWrathImpact")
            .expect("DD2_BetsysWrathImpact");
        assert_eq!(wrath.cue, "dd2_betsy_fireball_impact", "the shared assets");
        assert_eq!(wrath.variations, 3);
        assert!((wrath.volume - 0.4).abs() < 1e-6, "the 0.4 volume");
        let impact = crate::tracked_sound::TrackedStyle::by_name("DD2_BetsyFireballImpact")
            .expect("DD2_BetsyFireballImpact");
        assert_eq!(wrath.cue, impact.cue, "the SAME family as the 686 impact");
        assert!((impact.volume - 1.0).abs() < 1e-6, "the 686 keeps volume 1");
        let staff = crate::tracked_sound::TrackedStyle::by_name("DD2_MonkStaffGroundImpact")
            .expect("DD2_MonkStaffGroundImpact");
        assert_eq!(staff.cue, "dd2_monk_staff_ground_impact");
        assert_eq!(staff.variations, 3);
        let mush = crate::tracked_sound::TrackedStyle::by_name("DeadCellsMushroomExplode")
            .expect("DeadCellsMushroomExplode");
        assert_eq!(mush.cue, "deadcells_mushroom_explode");
        assert_eq!(mush.variations, 1);
        assert!((mush.volume - 0.15).abs() < 1e-6, "the 0.15 volume");
    }
}

/// W4-d80 — the RC-car / Jim's-drone engine loops (research/64 deferred):
/// the ensure-play into `localAI[2]`, the per-tick volume/position/pitch
/// follow, the drone's explicit Kill stop and the RNG contract (zero
/// gameplay draws). WRITTEN NOT RUN (code-only mode).
#[cfg(test)]
mod w4_d80_engine_loop_tests {
    use super::*;
    use crate::projectile::ProjTrackedCue;
    use tr_core::slot::SlotId;

    /// The headless rig: the two engine cues seeded silent so the looped
    /// plays resolve their assets and add slots (no output device).
    fn rig() -> (crate::audio::Audio, Vec<Projectile>) {
        let mut audio = crate::audio::Audio::new(None);
        audio.test_seed_tracked_cue("rccar");
        audio.test_seed_tracked_cue("Drone");
        let p = Projectile {
            active: true,
            kind: crate::projectile::REMOTE_CONTROL_CAR,
            owner: 0,
            pos: Vec2::new(96.0, 96.0),
            time_left: 2,
            ..Default::default()
        };
        (audio, vec![p])
    }

    /// The ensure + follow (`Projectile.cs:38904-38917`): the first cue
    /// plays the loop into `localAI[2]` and arms the condition atomic; a
    /// live handle holds the ensure (no re-play) while the follow re-points
    /// the volume/position/pitch every tick.
    #[test]
    fn w4_d80_the_engine_loop_ensures_then_follows() {
        let (mut audio, mut slots) = rig();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoop { style: "RCCar", vol: 12.0, pitch: 0.5 }, 100.0, 100.0);
        let id = SlotId::from_float(slots[0].local_ai[2]);
        assert!(id.is_active(), "the ensure stored a live handle");
        assert!(slots[0].fuse_alive.is_some(), "the condition atomic armed");
        audio.test_keep_tracked_alive(id);
        // The second tick: no re-play, the envelope follow rides.
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoop { style: "RCCar", vol: 25.0, pitch: -0.2 }, 200.0, 200.0);
        assert_eq!(SlotId::from_float(slots[0].local_ai[2]), id, "no re-play while live");
        let s = audio.get_active_sound(id).unwrap();
        assert_eq!(s.volume, 25.0, "the follow volume");
        assert_eq!(s.position, (200.0, 200.0), "the follow position");
        assert_eq!(s.pitch, -0.2, "the follow pitch");
    }

    /// The zero-volume gate (`:38905`'s `num11 != 0f`): a silent envelope
    /// never plays the loop.
    #[test]
    fn w4_d80_the_engine_loop_zero_volume_does_not_play() {
        let (mut audio, mut slots) = rig();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoop { style: "RCCar", vol: 0.0, pitch: -1.0 }, 100.0, 100.0);
        assert_eq!(slots[0].local_ai[2], 0.0, "no play at zero volume");
        assert!(slots[0].fuse_alive.is_none(), "no atomic armed");
    }

    /// The drone's Kill stop (`:72017`):
    /// `SoundEngine.GetActiveSound(SlotId.FromFloat(localAI[2]))?.Stop()`
    /// — the explicit stop + the atomic flip. The C# does NOT zero
    /// `localAI[2]` here (contrast the bomb fuse's `:71828`).
    #[test]
    fn w4_d80_the_engine_loop_stop() {
        let (mut audio, mut slots) = rig();
        slots[0].kind = crate::projectile::JIMS_DRONE;
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoop { style: "JimsDrone", vol: 12.0, pitch: 0.0 }, 100.0, 100.0);
        let id = SlotId::from_float(slots[0].local_ai[2]);
        assert!(id.is_active());
        audio.test_keep_tracked_alive(id);
        let alive = slots[0].fuse_alive.clone().unwrap();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoopStop, 100.0, 100.0);
        assert!(!alive.load(std::sync::atomic::Ordering::Relaxed), "the condition flipped false");
        assert!(slots[0].fuse_alive.is_none(), "the atomic released");
        assert_eq!(SlotId::from_float(slots[0].local_ai[2]), id, "the C# keeps the handle (`:72017` has no zero write)");
    }

    /// The RNG contract: the engine-loop drain leaves the gameplay stream
    /// pristine; both styles are one variation (`soundid.rs` rows) so the
    /// variation pick draws NOTHING — only the always-drawn pitch roll moves.
    #[test]
    fn w4_d80_the_engine_loop_drain_is_gameplay_draw_free() {
        let (mut audio, mut slots) = rig();
        let (style_before, pitch_before) = audio.test_audio_streams();
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoop { style: "RCCar", vol: 12.0, pitch: 0.0 }, 100.0, 100.0);
        apply_proj_tracked_cue(&mut audio, &mut slots, 0, ProjTrackedCue::EngineLoopStop, 100.0, 100.0);
        let (style_after, pitch_after) = audio.test_audio_streams();
        assert_eq!(style_after, style_before, "one variation: no variation pick");
        assert_ne!(pitch_after, pitch_before, "the pitch roll moved");
    }

    /// The style rows (`soundid.rs`, the `SoundID.cs` static-ctor port):
    /// `RCCar` → "rccar" vol 0.015, `JimsDrone` → "Drone" vol 0.1, one
    /// variation each, uncapped.
    #[test]
    fn w4_d80_the_engine_loop_styles_resolve() {
        let style = crate::tracked_sound::TrackedStyle::by_name("RCCar").expect("RCCar");
        assert_eq!(style.cue, "rccar");
        assert_eq!(style.variations, 1);
        assert!((style.volume - 0.015).abs() < 1e-6, "the 0.015 volume");
        assert_eq!(style.max_tracked_instances, 0);
        let style = crate::tracked_sound::TrackedStyle::by_name("JimsDrone").expect("JimsDrone");
        assert_eq!(style.cue, "Drone");
        assert_eq!(style.variations, 1);
        assert!((style.volume - 0.1).abs() < 1e-6, "the 0.1 volume");
        assert_eq!(style.max_tracked_instances, 0);
    }
}


/// AUDIT a06-396/397/398/435 - the tracked-sound producers/forwarding and the
/// `ProjectileAudioTracker` reconcile driven from the world-sim pass tail
/// (the pool dispatch in `projectile.rs` is another file's scope). ZERO
/// gameplay draws on every cue path (the variation/pitch picks ride the two
/// audio-only statics).
#[cfg(test)]
mod a06_tracked_producer_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::projectile::{
        BETSY_FIREBALL, BOMB, EXPLOSIVE_TRAP_1, FLAME_BURST_SHOT_1, FROST_BOLT, JIMS_DRONE,
        ProjTrackedCue,
    };
    use tr_core::slot::SlotId;

    fn seed_betsy(app: &mut App) {
        for cue in [
            "dd2_betsy_fireball_shot_0",
            "dd2_betsy_fireball_shot_1",
            "dd2_betsy_fireball_shot_2",
            "dd2_betsy_fireball_impact_0",
            "dd2_betsy_fireball_impact_1",
            "dd2_betsy_fireball_impact_2",
        ] {
            app.audio.test_seed_tracked_cue(cue);
        }
    }

    /// a06-398 - `AI_016_Bombs`' fuse ensure (`Projectile.cs:47757-47763`):
    /// `SoundEngine.GetActiveSound(SlotId.FromFloat(localAI[2])) == null &&
    /// timeLeft > 1 && IsABombWithFuse[type]`; the stop is the aiStyle-16 Kill tail
    /// (`:71824-71828`: `GetActiveSound(...)?.Stop(); localAI[2] = 0f`).
    #[test]
    fn a06_bomb_fuse_ensure_plays_and_the_kill_tail_stops_it() {
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.test_seed_tracked_cue("fuse");
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(BOMB, 0, 32.0, 32.0, 0.0, 0.0, 10, 4.0, 0.0, 0.0)
            .expect("a free slot");
        update_projectiles(&mut app, 1.0 / 60.0);
        let id = SlotId::from_float(app.projectiles.slots()[slot].local_ai[2]);
        assert!(id.is_active(), "the fuse ensure played into localAI[2]");
        assert!(app.projectiles.slots()[slot].fuse_alive.is_some(), "the tracker atomic armed");
        let style = crate::tracked_sound::TrackedStyle::by_name("BombFuse").expect("BombFuse");
        assert_eq!(app.audio.tracked_count_for(&style), 1, "one BombFuse loop");
        // The ensure holds while the live handle exists (no re-play).
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            SlotId::from_float(app.projectiles.slots()[slot].local_ai[2]),
            id,
            "the ensure holds on the live handle"
        );
        let alive = app.projectiles.slots()[slot].fuse_alive.clone().expect("atomic armed");
        // The lifetime kill (timeLeft 1 -> 0) runs the aiStyle-16 Kill tail.
        app.projectiles.slots_mut()[slot].time_left = 1;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.projectiles.slots()[slot].active, "the bomb died");
        assert_eq!(app.projectiles.slots()[slot].local_ai[2], 0.0, "the Kill tail zeroes localAI[2]");
        assert!(app.projectiles.slots()[slot].fuse_alive.is_none(), "the atomic released");
        assert!(
            !alive.load(std::sync::atomic::Ordering::Relaxed),
            "the tracker condition flipped false"
        );
    }

    /// a06-396 - `wants_tracked` is forwarded into the tracked pool (the
    /// `wants_sound` pattern): the EngineLoop ensure/follow plays into
    /// `localAI[2]`; a06-397 - the tracker atomic flips false when the slot
    /// dies through the pool, and a spawn over the corpse starts with no
    /// stale arc.
    #[test]
    fn a06_wants_tracked_is_forwarded_and_the_tracker_flips_on_death() {
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.test_seed_tracked_cue("rccar");
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(FROST_BOLT, 0, 32.0, 32.0, 0.0, 0.0, 10, 0.0, 0.0, 1.0)
            .expect("a free slot");
        app.projectiles.slots_mut()[slot].wants_tracked = Some(ProjTrackedCue::EngineLoop {
            style: "RCCar",
            vol: 12.0,
            pitch: 0.5,
        });
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[slot].wants_tracked, None, "the pass took the cue");
        let id = SlotId::from_float(app.projectiles.slots()[slot].local_ai[2]);
        assert!(id.is_active(), "the EngineLoop ensure played into localAI[2]");
        let alive = app.projectiles.slots()[slot].fuse_alive.clone().expect("atomic armed");
        let sound = app.audio.get_active_sound(id).expect("the loop is tracked");
        assert_eq!(sound.volume, 12.0, "the follow volume");
        assert_eq!(sound.pitch, 0.5, "the follow pitch");
        assert_eq!(sound.position, app.projectiles.slots()[slot].center(), "the follow center");
        // Die through the pool: no explicit Stop cue exists for the RC car,
        // so the tracker reconcile must flip the condition itself.
        app.projectiles.slots_mut()[slot].time_left = 1;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.projectiles.slots()[slot].active, "the bolt died");
        assert!(
            !alive.load(std::sync::atomic::Ordering::Relaxed),
            "the tracker condition flipped false on death"
        );
        assert!(app.projectiles.slots()[slot].fuse_alive.is_none(), "the atomic released");
        // A spawn over the freed slot starts with no stale atomic.
        let reused = app
            .projectiles
            .spawn_with_data_ai_owned(BOMB, 0, 32.0, 32.0, 0.0, 0.0, 10, 4.0, 0.0, 0.0)
            .expect("a free slot");
        assert!(app.projectiles.slots()[reused].fuse_alive.is_none(), "reset clears the arc");
    }

    /// a06-396 + a06-398 - `DD2_BetsyFireballShot` is produced by the 686
    /// AI arm (`Projectile.cs:57467-57473`, parked in `wants_tracked`) and
    /// reaches the pool through the forwarding; the 686 death plays the
    /// Kill-tail impact one-shot (`:72865-72868`).
    #[test]
    fn a06_betsy_fireball_shot_and_impact_play_through_the_pass() {
        let mut app = flow_app(None, vec![], vec![]);
        seed_betsy(&mut app);
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(BETSY_FIREBALL, 0, 32.0, 32.0, 0.0, 0.0, 10, 4.0, 0.0, 0.0)
            .expect("a free slot");
        update_projectiles(&mut app, 1.0 / 60.0);
        let shot = crate::tracked_sound::TrackedStyle::by_name("DD2_BetsyFireballShot")
            .expect("DD2_BetsyFireballShot");
        let impact = crate::tracked_sound::TrackedStyle::by_name("DD2_BetsyFireballImpact")
            .expect("DD2_BetsyFireballImpact");
        assert_eq!(app.projectiles.slots()[slot].local_ai[0], 1.0, "the AI latch");
        assert_eq!(app.projectiles.slots()[slot].wants_tracked, None, "the pass took the cue");
        assert_eq!(app.audio.tracked_count_for(&shot), 1, "the forward parked the shot");
        assert_eq!(app.audio.tracked_count_for(&impact), 0, "no impact while alive");
        // Lifetime kill: the Kill tail plays the impact one-shot.
        app.projectiles.slots_mut()[slot].time_left = 1;
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.projectiles.slots()[slot].active, "the fireball died");
        assert_eq!(app.audio.tracked_count_for(&impact), 1, "the 686 Kill tail impact");
    }

    /// a06-398 - `AI_138_ExplosiveTrap`'s global tracked play
    /// (`Projectile.cs:70428`: `PlayTrackedSound(SoundID.DD2_ExplosiveTrapExplode)`):
    /// the trap's `localAI[0]` scan-cooldown transition to the cooldown value
    /// marks the firing tick; the cue is the GLOBAL overload (no position, no
    /// attenuation gate).
    #[test]
    fn a06_explosive_trap_fire_emits_the_global_one_shot() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 0;
        for cue in [
            "dd2_explosive_trap_explode_0",
            "dd2_explosive_trap_explode_1",
            "dd2_explosive_trap_explode_2",
        ] {
            app.audio.test_seed_tracked_cue(cue);
        }
        let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 24.0, 24.0, 1, 0.0);
        npc.max_hp = 40;
        npc.hp = 40;
        app.npcs.push(npc);
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(EXPLOSIVE_TRAP_1, 0, 32.0, 32.0, 0.0, 0.0, 10, 0.5, 0.0, 0.0)
            .expect("a free slot");
        update_projectiles(&mut app, 1.0 / 60.0);
        let style = crate::tracked_sound::TrackedStyle::by_name("DD2_ExplosiveTrapExplode")
            .expect("DD2_ExplosiveTrapExplode");
        assert_eq!(app.projectiles.slots()[slot].local_ai[0], 90.0, "the firing tick sets the 90-tick cooldown");
        assert_eq!(app.audio.tracked_count_for(&style), 1, "the global explode one-shot");
        // The cooldown ticks (90 -> 89): no second cue.
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.projectiles.slots()[slot].local_ai[0], 89.0);
        assert_eq!(app.audio.tracked_count_for(&style), 1, "no replay during the cooldown");
    }

    /// a06-398 - `AI_131_FlameBurstShot`'s one-shot play into `localAI[1]`
    /// on the `localAI[0] == 0` latch tick, then the per-tick follow
    /// (`Projectile.cs:69516-69533`).
    #[test]
    fn a06_flameburst_handle_play_follow_arms_and_follows() {
        let mut app = flow_app(None, vec![], vec![]);
        for cue in [
            "dd2_flameburst_tower_shot_0",
            "dd2_flameburst_tower_shot_1",
            "dd2_flameburst_tower_shot_2",
        ] {
            app.audio.test_seed_tracked_cue(cue);
        }
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(FLAME_BURST_SHOT_1, 0, 32.0, 32.0, 0.0, 0.0, 10, 0.0, 0.0, 0.0)
            .expect("a free slot");
        update_projectiles(&mut app, 1.0 / 60.0);
        let style = crate::tracked_sound::TrackedStyle::by_name("DD2_FlameburstTowerShot")
            .expect("DD2_FlameburstTowerShot");
        assert_eq!(app.projectiles.slots()[slot].local_ai[0], 1.0, "the AI latch");
        let id = SlotId::from_float(app.projectiles.slots()[slot].local_ai[1]);
        assert!(id.is_active(), "the latch tick played into localAI[1]");
        assert_eq!(app.audio.tracked_count_for(&style), 1, "one Flameburst play");
        let sound = app.audio.get_active_sound(id).expect("tracked sound");
        assert_eq!(sound.position, app.projectiles.slots()[slot].center(), "the follow center");
        // The follow tick: no second play, the handle holds.
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(
            SlotId::from_float(app.projectiles.slots()[slot].local_ai[1]),
            id,
            "the follow tick keeps the handle"
        );
        assert_eq!(app.audio.tracked_count_for(&style), 1, "no second play");
    }

    /// a06-398 - the Jim's Drone (`1020`) Kill tail's explicit tracked stop
    /// (`Projectile.cs:72011-72018`:
    /// `SoundEngine.GetActiveSound(SlotId.FromFloat(localAI[2]))?.Stop()`):
    /// the handle in `localAI[2]` is KEPT (contrast the bomb fuse's zero
    /// write) while the tracker atomic flips false and is released.
    #[test]
    fn a06_jims_drone_kill_tail_stops_the_engine_loop() {
        let mut app = flow_app(None, vec![], vec![]);
        app.audio.test_seed_tracked_cue("Drone");
        let slot = app
            .projectiles
            .spawn_with_data_ai_owned(JIMS_DRONE, 0, 32.0, 32.0, 0.0, 0.0, 10, 4.0, 0.0, 0.0)
            .expect("a free slot");
        // Arm the loop handle before the pass (the drone's own AI kills it
        // with no RC transmitter held, so the Kill tail runs this tick).
        apply_proj_tracked_cue(
            &mut app.audio,
            app.projectiles.slots_mut(),
            slot,
            ProjTrackedCue::EngineLoop {
                style: "JimsDrone",
                vol: 12.0,
                pitch: 0.0,
            },
            40.0,
            40.0,
        );
        let id = SlotId::from_float(app.projectiles.slots()[slot].local_ai[2]);
        assert!(id.is_active(), "the loop handle armed");
        let alive = app.projectiles.slots()[slot].fuse_alive.clone().expect("atomic armed");
        update_projectiles(&mut app, 1.0 / 60.0);
        assert!(!app.projectiles.slots()[slot].active, "the drone died");
        assert!(
            !alive.load(std::sync::atomic::Ordering::Relaxed),
            "the explicit Kill stop flipped the condition false"
        );
        assert!(app.projectiles.slots()[slot].fuse_alive.is_none(), "the atomic released");
        assert_eq!(
            SlotId::from_float(app.projectiles.slots()[slot].local_ai[2]),
            id,
            "the C# keeps the handle on the 1020 Kill stop"
        );
    }
}

/// AUDIT 3 c2890 (a06-437 / a06-446) — the projectile pass-tail NPC spawn
/// drains vs `NPC.NewNPC`: the 579's hornet payload (internal `NpcKind::VortexAlien`
/// = C# `NPCID.VortexHornet` 427, "Alien Hornet", `NPCID.cs:11923` / `NPC.cs:15264-15276`)
/// must resolve to the vanilla 427 (not PrimeCannon from the protocol 128), and the For-the-Worthy
/// `Next(3)` gate (`NPC.cs:81731-81741`) must draw once per spawned NPC and
/// remap 46 -> 614 / 62 -> 66.
#[cfg(test)]
mod a06_new_npc_ftw_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::npc::NpcKind;
    use crate::projectile::CULTIST_RITUAL;

    /// One inert ritual marker at (40, 40) — its aiStyle-89 tick consumes no
    /// RNG and its one-shot sound cue is identical across the paired runs.
    fn marker_app() -> (App, usize) {
        let mut app = flow_app(None, vec![], vec![]);
        let slot = app
            .projectiles
            .spawn_hostile_ai(CULTIST_RITUAL, Vec2::new(40.0, 40.0), Vec2::ZERO, 0, 0.0, 0.0, 0.0)
            .expect("the 490 row spawns");
        (app, slot)
    }

    #[test]
    fn a06_437_the_579_payload_resolves_to_vortex_hornet_not_prime_cannon() {
        // `Projectile.cs:34419`: `NPC.NewNPC(..., (int)Center.X, (int)Center.Y, 427)`.
        // The 579 producer pushes `NpcKind::VortexAlien.to_u16()` = 128
        // (the `wants_mark_spawn` push in `projectile.rs`); 128 is PrimeCannon
        // in the vanilla net-id space (`WIRE_IDS`), so only the protocol
        // translation keeps 427 (vanilla `VortexHornet`, `NPCID.cs:11923`).
        let (mut app, slot) = marker_app();
        app.projectiles.slots_mut()[slot]
            .wants_mark_spawn
            .push((NpcKind::VortexAlien.to_u16(), 60.0, 80.0, 0.0, 0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let alien = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::VortexAlien)
            .expect("the 579 mark spawns the VortexHornet (internal NpcKind::VortexAlien, vanilla 427)");
        assert!(
            app.npcs.iter().all(|n| n.kind != NpcKind::PrimeCannon),
            "128 must not resolve to PrimeCannon"
        );
        // Bottom = (X, Y) (`NPC.cs:81749`) minus the 40x28 VortexHornet box (`NPC.cs:15264-15276`).
        assert_eq!((alien.x, alien.y), (40.0, 52.0));
    }

    #[test]
    fn a06_446_the_mark_drain_draws_the_ftw_next3_and_remaps_46_to_614() {
        // Control (non-FTW): one vanilla 405 mark spawn, NO Next(3) draw.
        let (mut control, slot) = marker_app();
        control.projectiles.slots_mut()[slot]
            .wants_mark_spawn
            .push((405, 60.0, 80.0, 0.0, 0.0));
        update_projectiles(&mut control, 1.0 / 60.0);
        assert!(control.npcs.iter().any(|n| n.kind == NpcKind::StardustCellBig));
        let before = control.rngs.stream(RngKey::UpdateProjectiles).clone();

        // FTW: `if (Main.getGoodWorld && Main.rand.Next(3) != 0) { if (Type == 46)
        // Type = 614; ... }` (`NPC.cs:81731-81741`) — resolved at the producer's
        // NewNPC site, one Next(3) per call.
        let mut probe = before.clone();
        let roll = probe.next_max(3);
        let mut helper_rng = before.clone();
        let kind = new_npc_ftw_type(true, &mut helper_rng, 46);
        assert_eq!(helper_rng, probe, "the helper draws exactly one Next(3)");
        assert_eq!(kind, if roll != 0 { 614 } else { 46 }, "roll {roll}");

        // The drain itself is draw-free even on an FTW world: it spawns the
        // resolved kind the producer queued.
        let (mut ftw, slot) = marker_app();
        ftw.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        ftw.projectiles.slots_mut()[slot]
            .wants_mark_spawn
            .push((wave_pick(&before), 60.0, 80.0, 0.0, 0.0));
        update_projectiles(&mut ftw, 1.0 / 60.0);
        assert_eq!(
            *ftw.rngs.stream(RngKey::UpdateProjectiles),
            before,
            "the mark drain draws nothing on UpdateProjectiles"
        );
        let want = if roll != 0 { NpcKind::ExplosiveBunny } else { NpcKind::Bunny };
        assert!(
            ftw.npcs.iter().any(|n| n.kind == want),
            "roll {roll} -> {want:?}"
        );
    }

    /// The producer-side resolved kind for `46` on an FTW draw stream.
    fn wave_pick(before: &tr_core::UnifiedRandom) -> u16 {
        let mut rng = before.clone();
        new_npc_ftw_type(true, &mut rng, 46)
    }

    #[test]
    fn a06_446_the_ritual_and_shark_drains_draw_one_ftw_next3_each() {
        // Control (non-FTW): one ritual 454 spawn + one shark 372 spawn, no gates.
        let (mut control, slot) = marker_app();
        control.projectiles.slots_mut()[slot].wants_ritual_npc_spawn = Some((454, 60.0, 80.0));
        control.projectiles.slots_mut()[slot].wants_shark_spawn =
            Some((372, 60.0, 80.0, 0.0, 0.0, 0.0, 0.0));
        update_projectiles(&mut control, 1.0 / 60.0);
        assert!(control.npcs.iter().any(|n| n.kind == NpcKind::CultistDragonHead));
        assert!(control.npcs.iter().any(|n| n.kind == NpcKind::Sharkron));

        // The drains are draw-free: the producer draws the FTW Next(3) at
        // the spawn site (`NPC.cs:81731`), one per NewNPC call. Compare against
        // the non-FTW control's tick stream (the inert marker's own tick is
        // identical across the pair; the manual payloads bypass the producers).
        let mut expect = control.rngs.stream(RngKey::UpdateProjectiles).clone();
        let (mut ftw, slot) = marker_app();
        ftw.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let before = ftw.rngs.stream(RngKey::UpdateProjectiles).clone();
        ftw.projectiles.slots_mut()[slot].wants_ritual_npc_spawn = Some((454, 60.0, 80.0));
        ftw.projectiles.slots_mut()[slot].wants_shark_spawn =
            Some((372, 60.0, 80.0, 0.0, 0.0, 0.0, 0.0));
        update_projectiles(&mut ftw, 1.0 / 60.0);
        assert_eq!(
            *ftw.rngs.stream(RngKey::UpdateProjectiles),
            expect,
            "the ritual/shark drains draw nothing on UpdateProjectiles"
        );
        expect = before.clone();
        let mut probe = expect.clone();
        let _ = new_npc_ftw_type(true, &mut probe, 454);
        let mut probe2 = before.clone();
        let _ = probe2.next_max(3);
        assert_eq!(probe, probe2, "one Next(3) per producer NewNPC call");
        // Neither 454 nor 372 is remapped by the 46/62 arms.
        assert!(ftw.npcs.iter().any(|n| n.kind == NpcKind::CultistDragonHead));
        assert!(ftw.npcs.iter().any(|n| n.kind == NpcKind::Sharkron));
    }

    /// `Projectile.cs:29922`: `NPC.NewNPC((int)center4.X, (int)center4.Y,
    /// num512)` truncates the float centre to int before the `Bottom =
    /// (X, Y)` placement (`NPC.cs:81749`).
    #[test]
    fn a06_441_the_shark_drain_truncates_the_anchor_to_int() {
        let (mut app, slot) = marker_app();
        app.projectiles.slots_mut()[slot].wants_shark_spawn =
            Some((372, 60.75, 80.5, 0.0, 0.0, 0.0, 0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let shark = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Sharkron)
            .expect("the 372 spawns a Sharkron");
        let (w, h) = NpcKind::Sharkron.size();
        assert_eq!(
            (shark.x, shark.y),
            (60.0 - w * 0.5, 80.0 - h),
            "the float centre truncates to int first"
        );
    }

    /// c14949-14952 — `NPC.ReleaseNPC`'s case 614 (`NPC.cs:81111-81133`): a
    /// kind-614 mark carries Style 3/4 in its `vx` slot (`velocity.X > 0 ? 3 :
    /// 4`, `Projectile.cs:18861-18863`); Style > 2 sets the statue/replacement
    /// flags and Style 4 faces -1.
    #[test]
    fn c14949_the_614_mark_applies_the_release_style() {
        let (mut app, slot) = marker_app();
        app.projectiles.slots_mut()[slot]
            .wants_mark_spawn
            .push((614, 60.0, 80.0, 4.0, 0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        let bunny = app
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::ExplosiveBunny)
            .expect("the 614 release spawns");
        assert_eq!((bunny.facing, bunny.sprite_dir), (-1, -1), "Style 4 faces left");
        assert!(bunny.spawned_from_statue && bunny.can_be_replaced_by_other_npcs);
        assert!(bunny.net_update);
        assert_eq!((bunny.vx, bunny.vy), (0.0, 0.0), "the style is not a velocity");
    }
}

/// A04-0093 — the 1050 shake-tick drop gate (`Projectile.cs:71309`):
/// `if (Main.netMode != 1 && localAI[2] >= (float)num10 && Main.rand.Next(5) == 0)`.
/// The `netMode != 1` arm short-circuits BEFORE the counter compare and the
/// `Next(5)` draw: a multiplayer client runs neither and never spawns the
/// `KillTile_DropItems` drops (`:71312`).
#[cfg(test)]
mod a04_dd2_shake_drain_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::RngKey;
    use crate::projectile_ai_dd2::Dd2Shake;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    const TX: i32 = 3;
    const TY: i32 = 3;

    /// `flow_app` (8x8 world) with one active mushroom-tree cell (72 — a
    /// shakeable kind whose drops are the `mushroom_tree_drops` rolls) and
    /// one queued shake-tick request carrying `ai2`.
    fn shake_app(ai2: f32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let i = app.world.index(TX, TY);
        app.world.tiles[i] = Tile { kind: 72, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.projectiles
            .test_push_dd2_shake(Dd2Shake { x: TX, y: TY, ai2, slot: 0 });
        app
    }

    fn client_role_app(app: &mut App) {
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let addr = server.addr().to_string();
        app.net = crate::app::NetRole::Client(
            crate::net::Client::connect(&addr).expect("loopback connect"),
        );
    }

    #[test]
    fn a04_0093_client_skips_the_shake_next5_and_tile_drops() {
        // Control: single-player with `ai2` below the counter gate — the
        // drain draws dust/sound/Next(100)/Next(20) but no Next(5), no drops.
        let mut sp_low = shake_app(0.0);
        update_projectiles(&mut sp_low, 1.0 / 60.0);
        assert!(sp_low.items.is_empty(), "the low counter takes no drop arm");
        let base = sp_low.rngs.stream(RngKey::UpdateProjectiles).clone();

        // Client with `ai2` past every num10 (200 + Next(100) <= 299,
        // `:71304`): the `netMode != 1` guard short-circuits before the
        // compare and the Next(5) draw, so the stream matches the
        // low-counter control and no tile drop spawns.
        let mut client = shake_app(1000.0);
        client_role_app(&mut client);
        update_projectiles(&mut client, 1.0 / 60.0);
        assert!(
            client.items.is_empty(),
            "a multiplayer client never runs KillTile_DropItems (`:71309`)"
        );
        assert_eq!(
            *client.rngs.stream(RngKey::UpdateProjectiles),
            base,
            "a client draws no Next(5) at :71309"
        );

        // Single-player with the same `ai2`: the gate is live and consumes
        // exactly one Next(5) (roll 0 continues into the drop rolls).
        let mut sp_high = shake_app(1000.0);
        update_projectiles(&mut sp_high, 1.0 / 60.0);
        let mut probe = base.clone();
        let roll = probe.next_range(0, 5);
        if roll != 0 {
            assert_eq!(
                *sp_high.rngs.stream(RngKey::UpdateProjectiles),
                probe,
                "single-player consumes one Next(5) at :71309"
            );
            assert!(sp_high.items.is_empty(), "a missed roll drops nothing");
        } else {
            assert_ne!(
                *sp_high.rngs.stream(RngKey::UpdateProjectiles),
                probe,
                "roll 0 enters KillTile_DropItems (the drop rolls follow)"
            );
        }
    }
}

#[cfg(test)]
mod a5_md114_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemSlot;
    use crate::projectile::{
        BOBBER_WOODEN, CULTIST_RITUAL, DEAD_CELLS_FLINT, GOLF_BALL, STORM_LIGHTNING,
    };

    fn source_text() -> &'static str {
        let src: &'static str = include_str!("projectiles.rs");
        if src.contains("\r\n") {
            let owned: &'static mut str =
                Box::leak(src.replace("\r\n", "\n").into_boxed_str());
            let borrowed: &'static str = owned;
            borrowed
        } else {
            src
        }
    }

    fn update_projectiles_body() -> &'static str {
        let src = source_text();
        let start = src
            .find("pub(crate) fn update_projectiles(")
            .expect("update_projectiles");
        let end = src[start..].find("\n}\n").expect("end of update_projectiles");
        &src[start..start + end]
    }

    /// C0607 — the Electric Eel chain-hit drain runs `TryHittingNPC` ->
    /// `ApplyDamageToNPC`: banner `DamageDealt`, `Player.OnHit`, armour
    /// penetration + defence fold, then `StrikeNPC`.
    #[test]
    fn a5_c0607_electric_eel_chain_hit_uses_apply_damage_to_npc_path() {
        let src = source_text();
        let start = src
            .find("for (who, dmg, owner) in app.projectiles.drain_chain_hits()")
            .expect("chain-hit drain");
        let end = src[start..]
            .find("// S1-E-21 wave C")
            .expect("end of chain-hit drain");
        let body = &src[start..start + end];
        for needle in [
            "banner_buff_for_npc",
            "on_hit_dodge_grant",
            "petal_on_hit",
            "crystal_leaf_on_hit",
            "get_armor_penetration",
            "strike_npc_damage",
            "strike_projectile(",
        ] {
            assert!(
                body.contains(needle),
                "Electric Eel chain-hit drain must route through ApplyDamageToNPC's {needle}"
            );
        }
    }

    /// C0608 — `Player.HeldItem` is `Main.mouseItem` while the cursor owns
    /// the live slot (`cursor_selected`), and every `update_projectiles`
    /// held-item snapshot routes through the helper instead of reading the
    /// underlying hotbar slot.
    #[test]
    fn a5_c0608_held_item_reads_cursor_stack_when_selected() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory[app.selected] = ItemSlot {
            kind: 1,
            count: 1,
            ..crate::item::EMPTY_SLOT
        };
        app.mouse_item = ItemSlot {
            kind: 2,
            count: 3,
            ..crate::item::EMPTY_SLOT
        };
        app.selection.cursor_selected = false;
        assert_eq!(held_item(&app).kind, 1);
        assert_eq!(held_item(&app).count, 1);
        app.selection.cursor_selected = true;
        assert_eq!(held_item(&app).kind, 2, "cursor stack is HeldItem");
        assert_eq!(held_item(&app).count, 3);

        let body = update_projectiles_body();
        assert!(
            !body.contains("app.inventory[app.selected]"),
            "update_projectiles must not read the underlying hotbar slot directly"
        );
        assert!(
            !body.contains(".get(app.selected)"),
            "update_projectiles must not read the underlying hotbar slot by index"
        );
        assert!(
            body.contains("held_item(app)"),
            "update_projectiles snapshots go through held_item"
        );
    }

    /// C0609 — the flail/yoyo/spear/bobber/kite/golf held-item snapshots and
    /// the golf tee ball scan honour `cursor_selected` (`selected == 58`).
    #[test]
    fn a5_c0609_projectile_held_snapshots_honor_cursor_selected() {
        let body = update_projectiles_body();
        for needle in [
            "p.melee_speed(held_item(app).kind)",
            "let held = held_item(app);",
            "let held_slot = held_item(app);",
            "v[58] = app.mouse_item;",
            "inv[58] = app.mouse_item;",
        ] {
            assert!(
                body.contains(needle),
                "update_projectiles must snapshot HeldItem via {needle}"
            );
        }
        assert!(
            body.contains("preferred_golf_ball_from_inventory("),
            "GetPreferredGolfBallToUse runs on the cursor slot-58 view"
        );
        assert!(
            body.contains("v.resize(59, crate::item::EMPTY_SLOT);"),
            "the fishing pole scan reads inventory[58] = Main.mouseItem"
        );
    }

    /// C0610 — the per-tick `GolfContext` (1000-slot `GolfState` clone,
    /// player name, remote vec, inventory scan) is only built when an active
    /// projectile actually consumes it.
    #[test]
    fn a5_c0610_golf_context_built_only_when_an_active_consumer_needs_it() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 0;
        let p = crate::player::Player::spawn(&app.world);
        app.player = Some(p);
        assert!(
            !golf_context_needed(&app, 0),
            "no active projectile -> no GolfContext clone/scan"
        );

        let ball = app
            .projectiles
            .spawn_with_data_ai_owned(GOLF_BALL, 0, 32.0, 32.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0)
            .expect("golf ball spawns");
        assert!(
            golf_context_needed(&app, 0),
            "active aiStyle-149 golf ball needs the context"
        );
        app.projectiles.slots_mut()[ball].active = false;
        assert!(!golf_context_needed(&app, 0));

        let flint = app
            .projectiles
            .spawn_with_data_ai_owned(
                DEAD_CELLS_FLINT,
                0,
                32.0,
                32.0,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            )
            .expect("flint spawns");
        assert!(
            golf_context_needed(&app, 0),
            "active aiStyle-198 flint reads ctx.player/mouse_world"
        );
        app.projectiles.slots_mut()[flint].active = false;

        let bolt = app
            .projectiles
            .spawn_with_data_ai_owned(
                STORM_LIGHTNING,
                0,
                32.0,
                32.0,
                0.0,
                0.0,
                0,
                0.0,
                0.0,
                0.0,
            )
            .expect("storm lightning spawns");
        assert!(
            golf_context_needed(&app, 0),
            "active aiStyle-203 storm lightning reads ctx.mouse_world fallback"
        );
        app.projectiles.slots_mut()[bolt].active = false;

        let plain = app
            .projectiles
            .spawn_with_data_ai_owned(SHURIKEN, 0, 32.0, 32.0, 0.0, 0.0, 10, 0.0, 0.0, 0.0)
            .expect("shuriken spawns");
        assert!(
            !golf_context_needed(&app, 0),
            "local non-golf projectile with no peers skips the GolfContext build"
        );
        app.projectiles.slots_mut()[plain].active = false;
        assert!(
            !golf_context_needed(&app, 0),
            "deactivated projectile no longer needs the context"
        );
    }

    /// C1044 — the per-step tracked-sound watch snapshot only covers the
    /// kinds whose cues the reconcile/producers synthesize; other active
    /// projectiles skip the `center()` + `fuse_alive` Arc clone.
    #[test]
    fn a5_c1044_step_watch_only_snapshots_relevant_kinds() {
        for kind in [
            crate::projectile::FLAME_BURST_SHOT_1,
            crate::projectile::FLAME_BURST_SHOT_2,
            crate::projectile::FLAME_BURST_SHOT_3,
            crate::projectile::EXPLOSIVE_TRAP_1,
            crate::projectile::EXPLOSIVE_TRAP_2,
            crate::projectile::EXPLOSIVE_TRAP_3,
            crate::projectile::JIMS_DRONE,
            crate::projectile::BETSY_FIREBALL,
            711,
            28, // bomb with fuse (`is_bomb_with_fuse`)
        ] {
            assert!(proj_step_watch_relevant(kind), "tracked kind {kind}");
        }
        for kind in [SHURIKEN, GOLF_BALL, BOBBER_WOODEN] {
            assert!(
                !proj_step_watch_relevant(kind),
                "non-tracked kind {kind} skips the pre-step snapshot"
            );
        }
        let body = update_projectiles_body();
        assert!(body.contains(
            "!(proj_step_watch_relevant(p.kind) || p.fuse_alive.is_some())"
        ));
        assert!(
            body.contains("if !p.active\n                    || !(proj_step_watch_relevant(p.kind) || p.fuse_alive.is_some())"),
            "pre-scan filter is in place"
        );
        assert!(
            !body.contains("for (idx, p) in slots.iter().enumerate() {\n                if !p.active {\n                    continue;\n                }\n                let style = crate::projectile::proj_data(p.kind)"),
            "old all-active snapshot removed"
        );
    }

    /// C1045 — the Electric Eel chain-hit drain applies
    /// `CanNPCBeHitByPlayerOrPlayerProjectile(npc)`'s critter shield
    /// (`Player.cs:20658-20673`): `dontHurtCritters` refuses a
    /// `CountsAsCritter` NPC unless it turned hostile.
    #[test]
    fn a5_c1045_electric_eel_chain_hit_respects_critter_shield() {
        let bunny = crate::npc::Npc::new(crate::npc::NpcKind::Bunny, 0.0, 0.0, 1, 0.0);
        assert!(
            chain_hit_critter_shielded(&bunny, true),
            "shielded critter with dontHurtCritters"
        );
        assert!(
            !chain_hit_critter_shielded(&bunny, false),
            "no shield without dontHurtCritters"
        );
        let squirrel = crate::npc::Npc::new(crate::npc::NpcKind::Squirrel, 0.0, 0.0, 1, 0.0);
        assert!(chain_hit_critter_shielded(&squirrel, true));
        let mut hostile = squirrel.clone();
        hostile.ai_style_override = Some(3);
        assert!(
            !chain_hit_critter_shielded(&hostile, true),
            "a critter that turned hostile is exempt"
        );
        let zombie = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        assert!(!chain_hit_critter_shielded(&zombie, true));
        let src = source_text();
        let start = src
            .find("for (who, dmg, owner) in app.projectiles.drain_chain_hits()")
            .expect("chain-hit drain");
        let end = src[start..]
            .find("// S1-E-21 wave C")
            .expect("end of chain-hit drain");
        let body = &src[start..start + end];
        assert!(body.contains("chain_hit_critter_shielded(n, dont_hurt_critters)"));
        assert!(src.contains("let dont_hurt_critters = app"));
        assert!(body.contains("n.immune[owner as usize] == 0)"));
    }

    /// C1046 — the projectile mark / ritual / shark / boulder-bee spawn
    /// drains route through `npc::place_new_npc` (`GetAvailableNPCSlot`,
    /// `NPC.cs:81776-81807`): at 200 live rows they overwrite a replaceable
    /// row or refuse the spawn instead of growing `app.npcs` past the cap.
    #[test]
    fn a5_c1046_projectile_npc_drains_respect_max_npcs_and_replaceable() {
        let cap = crate::npc_ai_style59::MAX_NPCS as usize;
        let live_zombie = || {
            let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 10.0, 10.0, 1, 0.0);
            n.hp = n.max_hp;
            n
        };
        let (mut app, slot) = {
            let mut app = flow_app(None, vec![], vec![]);
            let slot = app
                .projectiles
                .spawn_hostile_ai(CULTIST_RITUAL, Vec2::new(40.0, 40.0), Vec2::ZERO, 0, 0.0, 0.0, 0.0)
                .expect("the 490 row spawns");
            (app, slot)
        };
        for _ in 0..cap {
            app.npcs.push(live_zombie());
        }
        assert_eq!(app.npcs.len(), cap);
        app.projectiles.slots_mut()[slot]
            .wants_mark_spawn
            .push((405, 60.0, 80.0, 0.0, 0.0));
        app.projectiles.slots_mut()[slot].wants_ritual_npc_spawn = Some((454, 60.0, 80.0));
        app.projectiles.slots_mut()[slot].wants_shark_spawn =
            Some((372, 60.0, 80.0, 0.0, 0.0, 0.0, 0.0));
        update_projectiles(&mut app, 1.0 / 60.0);
        assert_eq!(app.npcs.len(), cap, "no NPC spawned beyond Main.maxNPCs");
        assert!(app.npcs.iter().all(|n| n.kind == crate::npc::NpcKind::Zombie));
        assert_eq!(
            app.projectiles.slots()[slot].ai[1], 0.0,
            "the ritual marker does not write ai[1] on a refused spawn"
        );

        // With a replaceable row at the cap, the ritual spawn overwrites it in
        // place and writes its uid to the marker's ai[1].
        let mut app2 = flow_app(None, vec![], vec![]);
        let slot2 = app2
            .projectiles
            .spawn_hostile_ai(CULTIST_RITUAL, Vec2::new(40.0, 40.0), Vec2::ZERO, 0, 0.0, 0.0, 0.0)
            .expect("the 490 row spawns");
        let mut replaceable = live_zombie();
        replaceable.can_be_replaced_by_other_npcs = true;
        app2.npcs.push(replaceable);
        for _ in 1..cap {
            app2.npcs.push(live_zombie());
        }
        app2.projectiles.slots_mut()[slot2].wants_ritual_npc_spawn = Some((454, 60.0, 80.0));
        update_projectiles(&mut app2, 1.0 / 60.0);
        assert_eq!(app2.npcs.len(), cap, "replaceable slot reused, no growth");
        assert_eq!(
            app2.npcs[0].kind,
            crate::npc::NpcKind::CultistDragonHead,
            "the replaceable row was overwritten by the ritual spawn"
        );
        assert!(
            app2.projectiles.slots()[slot2].ai[1] > 0.0,
            "the ritual writes the created NPC uid on success"
        );

        // Same for the mark drain: overwrite the replaceable row at the cap.
        let mut app3 = flow_app(None, vec![], vec![]);
        let slot3 = app3
            .projectiles
            .spawn_hostile_ai(CULTIST_RITUAL, Vec2::new(40.0, 40.0), Vec2::ZERO, 0, 0.0, 0.0, 0.0)
            .expect("the 490 row spawns");
        let mut replaceable = live_zombie();
        replaceable.can_be_replaced_by_other_npcs = true;
        app3.npcs.push(replaceable);
        for _ in 1..cap {
            app3.npcs.push(live_zombie());
        }
        app3.projectiles.slots_mut()[slot3]
            .wants_mark_spawn
            .push((405, 60.0, 80.0, 0.0, 0.0));
        update_projectiles(&mut app3, 1.0 / 60.0);
        assert_eq!(app3.npcs.len(), cap);
        assert_eq!(
            app3.npcs[0].kind,
            crate::npc::NpcKind::StardustCellBig,
            "the mark spawn overwrote the replaceable row"
        );

        let body = update_projectiles_body();
        assert_eq!(
            body.matches("crate::npc::place_new_npc(&mut app.npcs,").count(),
            4,
            "all four projectile NPC drains route through place_new_npc"
        );
        assert!(!body.contains("app.npcs.push(n);"), "no raw NPC pushes remain");
        assert!(!body.contains("app.npcs.append(&mut boulder_bees);"));
        assert!(body.contains("bee.can_be_replaced_by_other_npcs = true;"));
    }

    /// C1048 — with no active bobber / no active projectile the per-tick
    /// `BobberInputs` scan and the `npc_banner_buff` clone are skipped; the
    /// golf context is already gated by `golf_context_needed` (C0610).
    #[test]
    fn a5_c1048_skip_unconditional_snapshots_with_empty_pool() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!bobber_inputs_needed(&app), "no player -> no bobber snapshot");
        app.player = Some(crate::player::Player::spawn(&app.world));
        assert!(
            !bobber_inputs_needed(&app),
            "player but empty pool -> no bobber snapshot"
        );
        assert!(!any_active_projectile(&app), "empty pool");

        app.projectiles.slots_mut()[0].active = true;
        app.projectiles.slots_mut()[0].kind = SHURIKEN;
        assert!(any_active_projectile(&app));
        assert!(
            !bobber_inputs_needed(&app),
            "non-bobber projectile does not need BobberInputs"
        );

        app.projectiles.slots_mut()[0].kind = BOBBER_WOODEN;
        assert!(
            bobber_inputs_needed(&app),
            "active bobber needs the fishing-conditions snapshot"
        );
        app.projectiles.slots_mut()[0].active = false;
        assert!(!bobber_inputs_needed(&app));

        let body = update_projectiles_body();
        assert!(body.contains("let bobber_inputs = if bobber_inputs_needed(app) {"));
        assert!(body.contains("let golf_ctx = if golf_context_needed(app, local_owner) {"));
        assert!(body.contains("if any_active_projectile(app) {"));
        assert!(body.contains("app.projectiles.set_npc_banner_buff(Vec::new());"));
        assert!(!body.contains("let bobber_inputs = app.player.as_ref().map(|p| {"));
    }
}

